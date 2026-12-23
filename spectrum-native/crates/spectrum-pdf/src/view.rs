//! `PdfPanel`: the PDF pane. A continuous column of pages ([`Layout`]) drawn from cached tiles
//! that the PDFium thread renders at zoom × the screen's scale factor; scrolling and zoom never
//! wait for it. Undrawn pages show their paper colour; a zoom shows the old tiles stretched until
//! sharp ones arrive; a reload keeps the old document on screen until the new one's visible tiles
//! are ready (no white flash).
//!
//! A double-click on a page is reported in the page's points ([`PdfPanelEvent::DoubleClicked`],
//! for the jump to the source) and [`PdfPanel::pulse`] marks where a source line landed with
//! rectangles that fade. Session 4c: links, Find, the page box and page keys (`nav`, `find`), the
//! Contents / Pages sidebar (`sidebar`), two-page view and presentation mode.

mod find;
mod marks;
mod nav;
mod sidebar;
mod toolbar;

pub use find::CloseFind;
pub use marks::NoteMark;
pub use sidebar::SidebarTab;

use crate::cache::{DEFAULT_BUDGET, Focus, TileCache, TileKey};
use crate::colour::PageColour;
use crate::engine::{Bitmap, DocId, PdfDoc, PdfEngine, PdfError, RenderRequest, page_pixels};
use crate::layout::{Layout, MAX_ZOOM, MIN_ZOOM, WantedTile, Zoom};
use crate::nav::{OutlineEntry, PdfLink, PdfTarget};
use crate::text::{PageBox, TextLine};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle,
    Focusable, Hsla, InteractiveElement, IntoElement, KeyBinding, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, PinchEvent, Pixels, Point, Render, RenderImage,
    ScrollDelta, ScrollEvent, ScrollHandle, Styled, Subscription, Task, TouchPhase, Window, canvas,
    div, img, point, prelude::*, px, rgb,
};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::PANEL_CORNER;
use spectrum_ui::input::{InputEvent, InputState};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

gpui_kit::actions!(
    pdf,
    [
        ZoomIn,
        ZoomOut,
        FitWidth,
        FitPage,
        NextPage,
        PreviousPage,
        FirstPage,
        LastPage,
        Find,
        Copy,
        SelectAll
    ]
);

/// What the app adds to the PDF pane's bar (Download, Live, the document's name): drawn at its
/// right, before the ··· menu; told whether a PDF shows. Never read the panel in it (it is drawing).
pub type Accessory = Rc<dyn Fn(bool, &mut Window, &mut App) -> AnyElement>;

/// What the pane shows while there is no PDF and nothing went wrong (the app's Compile button, or that a
/// compile is running). Never read the panel in it (it is drawing).
pub type Empty = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// 2.8's shortcuts in the `PdfPanel` context: Cmd (Ctrl) = / − to zoom, 0 fit width, 9 fit page,
/// F to find; Page Up / Down, Home and End go through the pages.
pub fn bind_keys(cx: &mut App) {
    #[cfg(target_os = "macos")]
    macro_rules! keys {
        ($k:literal) => {
            concat!("cmd-", $k)
        };
    }
    #[cfg(not(target_os = "macos"))]
    macro_rules! keys {
        ($k:literal) => {
            concat!("ctrl-", $k)
        };
    }
    let ctx = Some("PdfPanel");
    cx.bind_keys([
        KeyBinding::new(keys!("="), ZoomIn, ctx),
        KeyBinding::new(keys!("+"), ZoomIn, ctx),
        KeyBinding::new(keys!("-"), ZoomOut, ctx),
        KeyBinding::new(keys!("0"), FitWidth, ctx),
        KeyBinding::new(keys!("9"), FitPage, ctx),
        KeyBinding::new(keys!("f"), Find, ctx),
        KeyBinding::new(keys!("c"), Copy, ctx),
        KeyBinding::new(keys!("a"), SelectAll, ctx),
        KeyBinding::new("pagedown", NextPage, ctx),
        KeyBinding::new("pageup", PreviousPage, ctx),
        KeyBinding::new("home", FirstPage, ctx),
        KeyBinding::new("end", LastPage, ctx),
        KeyBinding::new("escape", CloseFind, Some("PdfFind")),
    ]);
}

pub enum PdfPanelEvent {
    /// A PDF is showing (first open or a finished reload).
    Loaded { pages: usize },
    /// Opening or reloading failed; a shown PDF stays.
    Failed(PdfError),
    /// The zoom changed (for the per-project layout memory).
    ZoomChanged(Zoom),
    /// Two-page view or the sidebar changed (also kept with the layout).
    LayoutChanged,
    /// The page in view changed (0-based): each document's PDF reopens at its page.
    PageChanged { page: usize, count: usize },
    /// A double-click on a page (0-based), in points from its top left: SyncTeX's inverse jump.
    DoubleClicked { page: usize, x: f32, y: f32 },
    /// A source heading in Contents was clicked (its index in `set_source_contents`).
    SourceHeading(usize),
    /// A link into another document (`\externaldocument`) was clicked.
    DocumentLink,
    /// The menu's Add a note here: page 0-based, the point in PDF points from its top left.
    AddNote { page: usize, x: f32, y: f32 },
    /// The menu's Add to-do here (page 0-based).
    AddTodo { page: usize },
    /// The menu's Send page to agent: page 0-based, the spot in PDF points from its top left.
    SendToAgent { page: usize, x: f32, y: f32 },
    /// The Notes list's Send to agent (every note) or a note's own: the notes, in page order.
    SendNotesToAgent(Vec<NoteMark>),
    /// A note's × in the Notes list.
    RemoveNotes(Vec<String>),
    /// Notes' Clear all (the app asks first).
    ClearNotes(Vec<String>),
}

/// How long a pulse takes to fade once its time is up (2.8's half second).
const FADE: Duration = Duration::from_millis(500);

/// Where a source line landed: rectangles that show for `hold`, then fade.
struct Pulse {
    boxes: Vec<PageBox>,
    colour: Hsla,
    started: Instant,
    hold: Duration,
    _task: Task<()>,
}

impl Pulse {
    /// 1 while it holds, down to 0 through the fade.
    fn strength(&self) -> f32 {
        let over = self.started.elapsed().saturating_sub(self.hold);
        1. - (over.as_secs_f32() / FADE.as_secs_f32()).min(1.)
    }
}

/// After a pinch or ⌘-scroll stops this long, pages are drawn at the new scale.
const SETTLE: Duration = Duration::from_millis(150);
/// Lines of a mouse wheel notch.
const LINE: f32 = 20.;

pub(crate) type Image = Arc<RenderImage>;

struct Job {
    keys: Vec<TileKey>,
    _task: Task<()>,
}

// independent flags of the view (sidebar, spread, link under the mouse), not a state machine
#[allow(clippy::struct_excessive_bools)]
pub struct PdfPanel {
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
    engine: Result<PdfEngine, PdfError>,
    shown: Option<PdfDoc>,
    /// A reload waiting for its visible tiles.
    pending: Option<PdfDoc>,
    error: Option<PdfError>,
    zoom: Zoom,
    colour: PageColour,
    scroll: Point<f32>,
    viewport: Bounds<Pixels>,
    cache: TileCache<Image>,
    jobs: HashMap<u64, Job>,
    next_job: u64,
    failed: HashSet<TileKey>,
    settling: Option<Task<()>>,
    /// Centre the column across the view at the next layout (a PDF wider than the view
    /// starts in its middle rather than at its left edge).
    recentre: bool,
    opening_task: Option<Task<()>>,
    pulse: Option<Pulse>,

    /// Two-page view.
    spread: bool,
    /// A place to scroll to at the next layout.
    target: Option<PdfTarget>,
    page_input: Entity<InputState>,
    /// What the page box was last set to (so typing in it isn't overwritten).
    shown_page_text: Option<String>,
    last_page: Option<usize>,
    /// The shown document's links, by page, read as pages come into view.
    links: HashMap<usize, Vec<PdfLink>>,
    links_doc: Option<DocId>,
    over_link: bool,
    find: Option<find::Find>,
    sidebar_open: bool,
    sidebar_tab: SidebarTab,
    /// The sidebar's width as last drawn (0 when hidden), for the pane's whole width.
    sidebar_shown: f32,
    outline: Vec<OutlineEntry>,
    source_contents: Vec<(String, usize)>,
    thumbs: HashMap<usize, Image>,
    thumbs_doc: Option<(DocId, PageColour, u32)>,
    thumb_jobs: HashMap<usize, Task<()>>,
    thumb_scroll: ScrollHandle,
    accessory: Option<Accessory>,
    empty: Option<Empty>,
    /// The text selection, notes and the right-click menu's place.
    marks: marks::Marks,
}

impl PdfPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let release = cx.on_release(|this: &mut Self, cx| {
            let mut images = this.cache.clear();
            images.extend(this.thumbs.drain().map(|(_, image)| image));
            drop_textures(images, cx);
            if let Ok(engine) = &this.engine {
                for doc in this.shown.iter().chain(&this.pending) {
                    engine.close(doc.id);
                }
            }
        });
        let page_input = cx.new(|cx| InputState::new(window, cx));
        let typed = cx.subscribe_in(
            &page_input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.page_typed(true, window, cx),
                InputEvent::Blur => this.page_typed(false, window, cx),
                _ => {}
            },
        );
        Self {
            focus_handle: cx.focus_handle(),
            _subscriptions: vec![release, typed],
            spread: false,
            target: None,
            page_input,
            shown_page_text: None,
            last_page: None,
            links: HashMap::new(),
            links_doc: None,
            over_link: false,
            find: None,
            sidebar_open: false,
            sidebar_tab: SidebarTab::Contents,
            sidebar_shown: 0.,
            outline: Vec::new(),
            source_contents: Vec::new(),
            thumbs: HashMap::new(),
            thumbs_doc: None,
            thumb_jobs: HashMap::new(),
            thumb_scroll: ScrollHandle::new(),
            accessory: None,
            empty: None,
            marks: marks::Marks::default(),
            engine: PdfEngine::shared(),
            shown: None,
            pending: None,
            error: None,
            zoom: Zoom::FitWidth,
            colour: PageColour::White,
            scroll: Point::default(),
            viewport: Bounds::default(),
            cache: TileCache::new(DEFAULT_BUDGET),
            jobs: HashMap::new(),
            next_job: 0,
            failed: HashSet::new(),
            settling: None,
            recentre: true,
            opening_task: None,
            pulse: None,
        }
    }

    /// Opens a PDF, or reloads it after a compile: the PDF showing stays until the new one's
    /// pages are drawn, at the same scroll position and zoom.
    pub fn open(&mut self, path: impl Into<PathBuf>, cx: &mut Context<Self>) {
        self.open_at(path, None, cx);
    }

    /// Opens another document's PDF at `page` (0-based): it shows as soon as it is read, in place
    /// of the one showing, at the page it was left at. `None` is [`PdfPanel::open`]'s reload.
    pub fn open_at(
        &mut self,
        path: impl Into<PathBuf>,
        page: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let Ok(engine) = &self.engine else { return };
        let engine = engine.clone();
        let opening = engine.open(path);
        self.opening_task = Some(cx.spawn(async move |this, cx| {
            let result = opening.await;
            let opened = result.as_ref().ok().map(|doc| doc.id);
            let updated = this.update(cx, |panel, cx| {
                if let (Some(page), Ok(_)) = (page, &result) {
                    // another document: no waiting to swap, and its own page
                    if let Some(old) = panel.shown.take() {
                        panel.forget(old.id, cx);
                    }
                    if let Some(old) = panel.pending.take() {
                        panel.forget(old.id, cx);
                    }
                    panel.target = Some(PdfTarget { page, y: None });
                }
                panel.opened(result, cx);
            });
            if updated.is_err()
                && let Some(id) = opened
            {
                engine.close(id);
            }
        }));
    }

    /// Clears the pane: no PDF shows (a document with none yet).
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.opening_task = None;
        for doc in [self.shown.take(), self.pending.take()]
            .into_iter()
            .flatten()
        {
            self.forget(doc.id, cx);
        }
        self.error = None;
        self.outline.clear();
        self.drop_thumbs(cx);
        cx.notify();
    }

    /// What the bar shows at its right before the ··· menu (the app's Download, Live and the like).
    pub fn set_accessory(&mut self, accessory: Accessory, cx: &mut Context<Self>) {
        self.accessory = Some(accessory);
        cx.notify();
    }

    /// What the pane shows while there is no PDF.
    pub fn set_empty(&mut self, empty: Empty, cx: &mut Context<Self>) {
        self.empty = Some(empty);
        cx.notify();
    }

    pub fn spread(&self) -> bool {
        self.spread
    }

    /// Two-page view on or off.
    pub fn set_spread(&mut self, spread: bool, cx: &mut Context<Self>) {
        if spread != self.spread {
            // the page being read stays in view
            if let Some((page, _)) = self.page() {
                self.target = Some(PdfTarget { page, y: None });
            }
            self.spread = spread;
            cx.emit(PdfPanelEvent::LayoutChanged);
            cx.notify();
        }
    }

    /// Presentation mode from the page being read, in a full-screen window of its own.
    pub fn present(&mut self, cx: &mut Context<Self>) {
        let (Some(doc), Some((page, _))) = (&self.shown, self.page()) else {
            return;
        };
        let weak = cx.entity().downgrade();
        crate::presentation::present(doc.path.clone(), page, self.colour, weak, cx);
    }

    /// A PDF began showing: its bookmarks are read and Find looks through it again.
    fn became_shown(&mut self, cx: &mut Context<Self>) {
        if let Some(doc) = &self.shown {
            cx.emit(PdfPanelEvent::Loaded {
                pages: doc.pages.len(),
            });
        }
        self.read_outline(cx);
        if self.find.is_some() {
            self.search_soon(Duration::ZERO, cx);
        }
    }

    fn opened(&mut self, result: Result<PdfDoc, PdfError>, cx: &mut Context<Self>) {
        match result {
            Ok(doc) if self.shown.is_none() => {
                self.shown = Some(doc);
                self.error = None;
                self.became_shown(cx);
            }
            Ok(doc) => {
                if let Some(old) = self.pending.replace(doc) {
                    self.forget(old.id, cx);
                }
            }
            Err(e) => {
                cx.emit(PdfPanelEvent::Failed(e.clone()));
                self.error = Some(e);
            }
        }
        cx.notify();
    }

    /// Closes a document and drops its tiles and queued renders.
    fn forget(&mut self, doc: DocId, cx: &mut Context<Self>) {
        if let Ok(engine) = &self.engine {
            engine.close(doc);
        }
        self.jobs
            .retain(|_, job| job.keys.iter().all(|k| k.doc != doc));
        drop_textures(self.cache.retain(|k| k.doc != doc), cx);
    }

    pub fn set_page_colour(&mut self, colour: PageColour, cx: &mut Context<Self>) {
        if colour != self.colour {
            self.colour = colour;
            cx.notify();
        }
    }

    pub fn zoom(&self) -> Zoom {
        self.zoom
    }

    pub fn set_zoom(&mut self, zoom: Zoom, cx: &mut Context<Self>) {
        self.zoom_about(zoom, None, cx);
    }

    /// The page in view (0-based) and the page count, once a PDF shows.
    pub fn page(&self) -> Option<(usize, usize)> {
        let layout = self.layout(self.shown.as_ref()?);
        Some((
            layout.page_at(self.scroll.y + self.view_size().1 / 3.),
            layout.pages.len(),
        ))
    }

    /// The PDF showing.
    pub fn path(&self) -> Option<&std::path::Path> {
        self.shown.as_ref().map(|doc| doc.path.as_path())
    }

    /// A page's text as lines (page 0-based), read on the PDFium thread; `None` with no PDF.
    pub fn page_lines(
        &self,
        page: usize,
    ) -> Option<impl Future<Output = Result<Vec<TextLine>, PdfError>> + Send + 'static> {
        let engine = self.engine.as_ref().ok()?;
        Some(engine.lines(self.shown.as_ref()?.id, page as u32))
    }

    /// How a page (0-based) is turned and cropped; `None` with no PDF, or a page that can't be read.
    pub fn page_frame(
        &self,
        page: usize,
    ) -> impl Future<Output = Option<crate::PageFrame>> + Send + use<> {
        let frame = self.engine.as_ref().ok().zip(self.shown.as_ref());
        let frame = frame.map(|(engine, doc)| engine.frame(doc.id, page as u32));
        async move { frame?.await.ok() }
    }

    /// Scrolls to the first of `boxes` and marks them all in `colour` for `hold`, then lets them
    /// fade: where a line of the source landed (SyncTeX's forward jump). No boxes clears it.
    pub fn pulse(
        &mut self,
        boxes: Vec<PageBox>,
        colour: Hsla,
        hold: Duration,
        cx: &mut Context<Self>,
    ) {
        let Some(first) = boxes.first().copied() else {
            self.pulse = None;
            cx.notify();
            return;
        };
        self.reveal(first, cx);
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(hold).await;
            let frames = FADE.as_millis() / 16;
            for _ in 0..=frames {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
            let _ = this.update(cx, |panel, cx| {
                panel.pulse = None;
                cx.notify();
            });
        });
        self.pulse = Some(Pulse {
            boxes,
            colour,
            started: Instant::now(),
            hold,
            _task: task,
        });
        cx.notify();
    }

    /// The boxes being pulsed now.
    pub fn pulsing(&self) -> &[PageBox] {
        self.pulse.as_ref().map_or(&[], |p| p.boxes.as_slice())
    }

    /// Scrolls a box on a page into view, a third of the way down; one already in view stays
    /// still, as 2.8's scrollIntoView did.
    fn reveal(&mut self, b: PageBox, cx: &mut Context<Self>) {
        self.target = None;
        if let Some(doc) = &self.shown
            && let Some(page) = self.layout(doc).pages.get(b.page).copied()
        {
            let scale = self.scale_now();
            let (top, bottom) = (page.y + b.y * scale, page.y + (b.y + b.height) * scale);
            let (_, h) = self.view_size();
            if top < self.scroll.y || bottom > self.scroll.y + h {
                self.scroll.y = top - h / 3.;
            }
        }
        cx.notify();
    }

    /// The page and point (in its points, from its top left) under a window position.
    fn point_on_page(&self, at: Point<Pixels>) -> Option<(usize, f32, f32)> {
        let doc = self.shown.as_ref()?;
        let layout = self.layout(doc);
        let origin = self.viewport.origin;
        let (x, y) = (
            f32::from(at.x - origin.x) + self.scroll.x,
            f32::from(at.y - origin.y) + self.scroll.y,
        );
        let page = layout.page_at_point(x, y)?;
        let b = layout.pages[page];
        Some((page, (x - b.x) / layout.scale, (y - b.y) / layout.scale))
    }

    fn on_mouse_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        if self.select_down(e, cx) {
            return;
        }
        if e.click_count == 2
            && let Some((page, x, y)) = self.point_on_page(e.position)
        {
            cx.emit(PdfPanelEvent::DoubleClicked { page, x, y });
        }
    }

    fn on_mouse_up(&mut self, e: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let selected = self.select_up();
        if e.click_count == 1
            && !selected
            && let Some(link) = self.link_at(e.position).cloned()
        {
            self.follow(link, cx);
        }
    }

    fn on_mouse_move(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.select_move(e, cx);
        let over = self.link_at(e.position).is_some();
        if over != self.over_link {
            self.over_link = over;
            cx.notify();
        }
    }

    /// Bytes of tiles held now and at most so far.
    pub fn cache_bytes(&self) -> (usize, usize) {
        (self.cache.bytes(), self.cache.peak())
    }

    /// Frees every tile and its GPU texture: call when the pane is hidden or the window
    /// minimised. Pages redraw when it shows again.
    pub fn release_textures(&mut self, cx: &mut Context<Self>) {
        self.jobs.clear();
        drop_textures(self.cache.clear(), cx);
        self.drop_thumbs(cx);
    }

    fn view_size(&self) -> (f32, f32) {
        let s = self.viewport.size;
        (f32::from(s.width), f32::from(s.height))
    }

    /// The pane's whole width: the pages and the sidebar beside them.
    fn pane_width(&self) -> f32 {
        self.view_size().0 + self.sidebar_shown
    }

    fn layout(&self, doc: &PdfDoc) -> Layout {
        Layout::with_spread(&doc.pages, self.zoom, self.view_size(), self.spread)
    }

    /// Changes the zoom keeping the spot under `anchor` (viewport-relative; the middle when
    /// `None`) still.
    #[allow(clippy::many_single_char_names)]
    fn zoom_about(&mut self, zoom: Zoom, anchor: Option<Point<f32>>, cx: &mut Context<Self>) {
        self.target = None;
        let (w, h) = self.view_size();
        let gesture = anchor.is_some();
        let anchor = anchor.unwrap_or(point(w / 2., h / 2.));
        if let Some(doc) = &self.shown {
            let before = self.layout(doc);
            let (x, y) = (self.scroll.x + anchor.x, self.scroll.y + anchor.y);
            let i = before.page_at(y);
            let b = before.pages[i];
            let (fx, fy) = ((x - b.x) / b.w, (y - b.y) / b.h);
            self.zoom = zoom;
            let a = self.layout(doc).pages[i];
            self.scroll = point(a.x + fx * a.w - anchor.x, a.y + fy * a.h - anchor.y);
            self.recentre = !gesture;
        } else {
            self.zoom = zoom;
        }
        cx.emit(PdfPanelEvent::ZoomChanged(zoom));
        cx.notify();
    }

    fn scale_now(&self) -> f32 {
        self.shown.as_ref().map_or(1., |doc| self.layout(doc).scale)
    }

    fn step(&mut self, steps: i32, cx: &mut Context<Self>) {
        let zoom = Zoom::stepped(self.scale_now(), steps);
        self.zoom_about(zoom, None, cx);
    }

    /// A pinch or ⌘-scroll: zoom live, draw sharp tiles once it stops.
    fn gesture_zoom(&mut self, factor: f32, at: Point<Pixels>, cx: &mut Context<Self>) {
        let scale = (self.scale_now() * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let origin = self.viewport.origin;
        let anchor = point(f32::from(at.x - origin.x), f32::from(at.y - origin.y));
        self.zoom_about(Zoom::Scale(scale), Some(anchor), cx);
        self.settling = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let _ = this.update(cx, |panel, cx| {
                // 2.8 keeps a pinched zoom to two decimals
                if let Zoom::Scale(s) = panel.zoom {
                    panel.zoom = Zoom::Scale((s * 100.).round() / 100.);
                }
                panel.settling = None;
                cx.notify();
            });
        }));
    }

    fn on_scroll(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let delta = e.delta.pixel_delta(px(LINE));
        let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
        if e.modifiers.platform || e.modifiers.control {
            // a Windows touchpad pinch arrives as Ctrl + wheel; ⌘ + wheel zooms with a mouse
            let per = if matches!(e.delta, ScrollDelta::Lines(_)) {
                0.05 / LINE
            } else {
                0.01
            };
            self.gesture_zoom((dy * per).exp(), e.position, cx);
        } else {
            self.target = None;
            self.scroll.x -= dx;
            self.scroll.y -= dy;
            cx.notify();
        }
    }

    fn on_pinch(&mut self, e: &PinchEvent, _: &mut Window, cx: &mut Context<Self>) {
        if e.phase != TouchPhase::Cancelled {
            self.gesture_zoom(1. + e.delta, e.position, cx);
        }
    }

    /// Keeps the scroll inside the column.
    fn clamp_scroll(&mut self, layout: &Layout) {
        let (w, h) = self.view_size();
        self.scroll.x = self.scroll.x.clamp(0., (layout.width - w).max(0.));
        self.scroll.y = self.scroll.y.clamp(0., (layout.height - h).max(0.));
    }

    fn focus(&self, page: usize, bucket: u32) -> Option<Focus> {
        Some(Focus {
            // While a reload is rendering in the background, focus the incoming document so its
            // tiles evict the stale document's tiles instead of evicting each other.
            doc: self.pending.as_ref().or(self.shown.as_ref())?.id,
            page: page as u32,
            scale: bucket,
            colour: self.colour,
        })
    }

    /// Asks the PDFium thread for the tiles `doc` needs here and isn't drawing yet. Returns
    /// whether every tile in view is cached.
    fn request(
        &mut self,
        doc: &PdfDoc,
        layout: &Layout,
        bucket: u32,
        cx: &mut Context<Self>,
    ) -> bool {
        let Ok(engine) = &self.engine else {
            return false;
        };
        let size = self.view_size();
        let wanted = layout.wanted((self.scroll.x, self.scroll.y), size, bucket);
        let key = |t: &WantedTile| TileKey {
            doc: doc.id,
            page: t.page,
            scale: bucket,
            colour: self.colour,
            tile: t.tile,
        };
        let bytes = wanted
            .iter()
            .map(|t| t.rect.width as usize * t.rect.height as usize * 4)
            .sum();
        self.cache.want(wanted.iter().map(key).collect(), bytes);
        let busy: HashSet<TileKey> = self.jobs.values().flat_map(|j| j.keys.clone()).collect();
        let in_view = layout.visible(self.scroll.y, self.scroll.y + size.1);
        let mut ready = true;
        let mut by_page: Vec<(u32, Vec<WantedTile>)> = Vec::new();
        for t in &wanted {
            let k = key(t);
            if self.cache.contains(&k) || self.failed.contains(&k) {
                continue;
            }
            if in_view.contains(&(t.page as usize)) {
                ready = false;
            }
            if busy.contains(&k) {
                continue;
            }
            match by_page.iter_mut().find(|(p, _)| *p == t.page) {
                Some((_, tiles)) => tiles.push(*t),
                None => by_page.push((t.page, vec![*t])),
            }
        }
        for (page, tiles) in by_page {
            let keys: Vec<TileKey> = tiles.iter().map(key).collect();
            let rendering = engine.render(RenderRequest {
                doc: doc.id,
                page,
                scale: bucket as f32 / 1000.,
                colour: self.colour,
                rects: tiles.iter().map(|t| t.rect).collect(),
            });
            self.next_job += 1;
            let id = self.next_job;
            let job_keys = keys.clone();
            let task = cx.spawn(async move |this, cx| {
                let result = rendering.await;
                let _ = this.update(cx, |panel, cx| panel.rendered(id, &job_keys, result, cx));
            });
            self.jobs.insert(id, Job { keys, _task: task });
        }
        // renders for tiles no longer wanted are dropped, which cancels them
        let wanted_keys: HashSet<TileKey> = wanted.iter().map(key).collect();
        self.jobs.retain(|_, job| {
            job.keys
                .iter()
                .any(|k| k.doc != doc.id || wanted_keys.contains(k))
        });
        ready
    }

    fn rendered(
        &mut self,
        id: u64,
        keys: &[TileKey],
        result: Result<Vec<Bitmap>, PdfError>,
        cx: &mut Context<Self>,
    ) {
        self.jobs.remove(&id);
        match result {
            Ok(bitmaps) => {
                let page = self.page().map_or(0, |(p, _)| p);
                let focus = keys.first().and_then(|k| self.focus(page, k.scale));
                let mut evicted = Vec::new();
                for (key, bitmap) in keys.iter().zip(bitmaps) {
                    let bytes = bitmap.bgra.len();
                    let Some(image) = to_image(bitmap) else {
                        continue;
                    };
                    let focus = focus.unwrap_or(Focus {
                        doc: key.doc,
                        page: key.page,
                        scale: key.scale,
                        colour: key.colour,
                    });
                    evicted.extend(self.cache.insert(*key, image, bytes, focus));
                }
                drop_textures(evicted, cx);
            }
            Err(PdfError::Closed) => {}
            Err(e) => {
                tracing::warn!("PDF page didn't render: {e}");
                self.failed.extend(keys.iter().copied());
            }
        }
        cx.notify();
    }
}

/// Frees pictures no longer shown from the windows' atlases, which GPUI leaves to the app.
///
/// A window under update is temporarily absent from App's window map. Defer until it is
/// back so page swaps, zoom and hides remove the images from that window's atlas too.
pub fn drop_textures(images: Vec<Image>, cx: &mut gpui_kit::App) {
    if !images.is_empty() {
        cx.defer(move |cx| {
            for image in images {
                cx.drop_image(image, None);
            }
        });
    }
}

pub(crate) fn to_image(bitmap: Bitmap) -> Option<Image> {
    let buffer = image::RgbaImage::from_raw(bitmap.rect.width, bitmap.rect.height, bitmap.bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

/// The pane's message (no PDF yet, or why it can't show): wraps in a narrow pane rather than running off its edges.
fn message_box<E: IntoElement>(message: E, theme: &SpectrumTheme) -> impl IntoElement + use<E> {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(16.))
        .child(
            div()
                .w_full()
                .max_w(px(360.))
                .text_center()
                .text_size(px(13.))
                .text_color(theme.text_secondary)
                .child(message),
        )
}

fn paper(colour: PageColour) -> Hsla {
    let [r, g, b] = colour.paper();
    rgb(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)).into()
}

impl EventEmitter<PdfPanelEvent> for PdfPanel {}

impl Focusable for PdfPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PdfPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let scale_factor = window.scale_factor();
        let weak = cx.entity().downgrade();
        // the pane's size, measured at prepaint; a change redraws
        let measure = canvas(
            move |bounds, _, cx| {
                let _ = weak.update(cx, |panel, cx| {
                    if panel.viewport.size != bounds.size {
                        // a notify while painting is lost with the frame: ask once it's drawn
                        let me = cx.entity().downgrade();
                        cx.defer(move |cx| {
                            let _ = me.update(cx, |_, cx| cx.notify());
                        });
                    }
                    panel.viewport = bounds;
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();

        let mut pages = Vec::new();
        let message = self.what_went_wrong(cx);
        let empty = (self.shown.is_none() && message.is_none())
            .then(|| message_box(self.nothing_open(window, cx), &theme));
        if let Some(mut doc) = self.shown.clone()
            && self.viewport.size.width > px(0.)
        {
            let mut layout = self.layout(&doc);
            if std::mem::take(&mut self.recentre) {
                self.scroll.x = (layout.width - self.view_size().0) / 2.;
            }
            self.apply_target(&layout);
            self.clamp_scroll(&layout);
            let bucket = layout.bucket(scale_factor);
            if self.settling.is_none() {
                if let Some(next) = self.pending.clone() {
                    let next_layout = self.layout(&next);
                    if self.request(&next, &next_layout, bucket, cx) {
                        // the reload's pages in view are drawn: show it in one frame
                        self.pending = None;
                        self.shown = Some(next.clone());
                        self.failed.clear();
                        self.forget(doc.id, cx);
                        self.became_shown(cx);
                        (doc, layout) = (next, next_layout);
                        self.clamp_scroll(&layout);
                        self.request(&doc, &layout, bucket, cx);
                    }
                } else {
                    self.request(&doc, &layout, bucket, cx);
                }
            }
            let (_, h) = self.view_size();
            self.want_links(layout.visible(self.scroll.y, self.scroll.y + h), cx);
            self.want_letters(layout.visible(self.scroll.y, self.scroll.y + h), cx);
            pages = self.draw_pages(&doc, &layout, bucket, &theme);
            self.sync_page_box(window, cx);
        }
        let sidebar_width = sidebar::sidebar_width(self.pane_width());
        let sidebar = (self.sidebar_open && self.shown.is_some())
            .then(|| self.sidebar_panel(sidebar_width, window, &theme, cx));
        self.sidebar_shown = if sidebar.is_some() { sidebar_width } else { 0. };
        let find_bar = self.find_bar(&theme, window, cx);
        div()
            .id("pdf-panel")
            .track_focus(&self.focus_handle)
            .key_context("PdfPanel")
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &FitWidth, _, cx| this.set_zoom(Zoom::FitWidth, cx)))
            .on_action(cx.listener(|this, _: &FitPage, _, cx| this.set_zoom(Zoom::FitPage, cx)))
            .on_action(cx.listener(|this, _: &NextPage, _, cx| this.page_by(1, cx)))
            .on_action(cx.listener(|this, _: &PreviousPage, _, cx| this.page_by(-1, cx)))
            .on_action(cx.listener(|this, _: &FirstPage, _, cx| this.page_to_end(false, cx)))
            .on_action(cx.listener(|this, _: &LastPage, _, cx| this.page_to_end(true, cx)))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.copy_selection(cx)))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.select_page(None, cx)))
            .on_action(cx.listener(|this, _: &Find, window, cx| {
                if this.shown.is_some() {
                    this.open_find(window, cx);
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.bg_panel)
            .rounded(px(PANEL_CORNER))
            .child(self.toolbar(&theme, window, cx))
            .child(
                div().flex_1().min_h_0().flex().children(sidebar).child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(
                            div()
                                .id("pdf-pages")
                                .relative()
                                .size_full()
                                .overflow_hidden()
                                .bg(theme.bg_subtle)
                                .rounded_br(px(PANEL_CORNER))
                                .when(self.sidebar_shown == 0., |d| d.rounded_bl(px(PANEL_CORNER)))
                                .when(self.over_link, Styled::cursor_pointer)
                                .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                                .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                                .on_mouse_move(cx.listener(Self::on_mouse_move))
                                .on_scroll(cx.listener(Self::on_scroll))
                                .on_pinch(cx.listener(Self::on_pinch))
                                .child(measure)
                                .children(pages)
                                .when_some(message, |d, text| d.child(message_box(text, &theme)))
                                .children(empty)
                                .map(|d| Self::with_page_menu(d, cx)),
                        )
                        .children(find_bar),
                ),
            )
    }
}

impl PdfPanel {
    fn what_went_wrong(&self, cx: &App) -> Option<String> {
        let locale = spectrum_ui::locale(cx);
        match (&self.engine, &self.shown) {
            (Err(e), _) => Some(e.message(locale)),
            (Ok(_), None) => self.error.as_ref().map(|e| e.message(locale)),
            (Ok(_), Some(_)) => None,
        }
    }

    /// What the pane says with no PDF open.
    fn nothing_open(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        match self.empty.clone() {
            Some(draw) => draw(window, cx),
            None => {
                spectrum_ui::tr(cx, spectrum_ui::i18n::pdf::Key::CompileToSee).into_any_element()
            }
        }
    }

    /// The pages in view: paper, then any tiles held for them (other scales or colours first,
    /// stretched), then this scale's tiles on top.
    #[allow(clippy::many_single_char_names)]
    fn draw_pages(
        &mut self,
        doc: &PdfDoc,
        layout: &Layout,
        bucket: u32,
        theme: &SpectrumTheme,
    ) -> Vec<gpui_kit::AnyElement> {
        let (_, h) = self.view_size();
        let paper = paper(self.colour);
        let dark = theme.is_dark();
        let mut out = Vec::new();
        for i in layout.visible(self.scroll.y, self.scroll.y + h) {
            let b = layout.pages[i];
            let (x, y) = (b.x - self.scroll.x, b.y - self.scroll.y);
            let mut tiles: Vec<(TileKey, Image)> = self
                .cache
                .page_tiles(doc.id, i as u32)
                .map(|(k, v)| (*k, v.clone()))
                .collect();
            tiles.sort_by_key(|(k, _)| (k.scale == bucket && k.colour == self.colour, k.scale));
            let mut page = div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(b.w))
                .h(px(b.h))
                .bg(paper)
                .rounded(px(2.))
                .shadow_sm()
                .overflow_hidden()
                .when(dark, |d| d.border_1().border_color(theme.border));
            for (key, image) in tiles {
                self.cache.get(&key);
                let (pw, ph) = page_pixels(doc.pages[i], key.scale as f32 / 1000.);
                let (fx, fy) = (b.w / pw as f32, b.h / ph as f32);
                let r = image.size(0);
                let (tx, ty) = (
                    key.tile.0 * crate::layout::TILE,
                    key.tile.1 * crate::layout::TILE,
                );
                page = page.child(
                    img(image)
                        .absolute()
                        .left(px(tx as f32 * fx))
                        .top(px(ty as f32 * fy))
                        .w(px(r.width.0 as f32 * fx))
                        .h(px(r.height.0 as f32 * fy)),
                );
            }
            if let Some(find) = &self.find {
                for (n, found) in find.matches.iter().enumerate() {
                    let current = n == find.current;
                    for mark in found.iter().filter(|m| m.page == i) {
                        page = page.child(
                            div()
                                .absolute()
                                .left(px(mark.x * layout.scale - 1.))
                                .top(px(mark.y * layout.scale - 1.))
                                .w(px(mark.width * layout.scale + 2.))
                                .h(px(mark.height * layout.scale + 2.))
                                .rounded(px(2.))
                                .bg(theme.amber.opacity(if current { 0.45 } else { 0.22 }))
                                .when(current, |d| d.border_1().border_color(theme.amber)),
                        );
                    }
                }
            }
            for mark in self.page_marks(i, layout.scale, theme) {
                page = page.child(mark);
            }
            if let Some(pulse) = &self.pulse {
                let strength = pulse.strength();
                for mark in pulse.boxes.iter().filter(|m| m.page == i) {
                    // a little air round the line, as 2.8's highlight had
                    page = page.child(
                        div()
                            .absolute()
                            .left(px(mark.x * layout.scale - 2.))
                            .top(px(mark.y * layout.scale - 2.))
                            .w(px(mark.width * layout.scale + 4.))
                            .h(px(mark.height * layout.scale + 4.))
                            .rounded(px(3.))
                            .bg(pulse.colour.opacity(0.28 * strength))
                            .border_1()
                            .border_color(pulse.colour.opacity(0.85 * strength)),
                    );
                }
            }
            out.push(page.into_any_element());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{TestAppContext, size};

    struct AtlasProbe(Option<Image>);

    impl Render for AtlasProbe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().children(self.0.iter().cloned().map(|image| img(image).size(px(8.))))
        }
    }

    #[gpui_kit::test]
    fn eviction_clears_the_atlas_of_the_window_being_updated(cx: &mut TestAppContext) {
        let pixels = image::RgbaImage::from_pixel(8, 8, image::Rgba([255; 4]));
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
        let window = cx.open_window(size(px(32.), px(32.)), |_, _| {
            AtlasProbe(Some(image.clone()))
        });
        window
            .update(cx, |probe, window, cx| {
                let evicted = probe.0.take().unwrap();
                assert!(window.has_image_atlas_entry(&evicted));
                // The old synchronous call misses the active window.
                cx.drop_image(evicted.clone(), None);
                assert!(window.has_image_atlas_entry(&evicted));
                drop_textures(vec![evicted], cx);
                cx.notify();
            })
            .unwrap();
        window
            .update(cx, |_, window, _| {
                assert!(!window.has_image_atlas_entry(&image));
            })
            .unwrap();
    }
}
