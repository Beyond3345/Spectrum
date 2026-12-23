//! Presentation mode (2.8's `PdfPresentation`), for slides: a full-screen window of its own with one
//! page at a time as large as the screen allows. →, ↓, Space, Page Down, Enter and a click go on;
//! ←, ↑, Page Up and Backspace go back; Home and End go to the first and last page; Escape ends it,
//! leaving the PDF pane at the page reached. The page before stays until the next is drawn.

use crate::colour::PageColour;
use crate::engine::{DocId, PdfDoc, PdfEngine, PixelRect, RenderRequest, page_pixels};
use crate::view::{Image, PdfPanel, PdfPanelEvent, to_image};
use gpui_kit::{
    App, AppContext, Bounds, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Render, Styled, Subscription, Task, WeakEntity, Window,
    WindowBounds, WindowOptions, canvas, div, img, px,
};
use std::path::PathBuf;

/// Where a key moves the slides: by a page, or to the first or last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Move {
    By(isize),
    First,
    Last,
    End,
}

fn key_move(key: &str) -> Option<Move> {
    Some(match key {
        "right" | "down" | "pagedown" | "space" | "enter" => Move::By(1),
        "left" | "up" | "pageup" | "backspace" => Move::By(-1),
        "home" => Move::First,
        "end" => Move::Last,
        "escape" => Move::End,
        _ => return None,
    })
}

/// The page a move lands on, kept inside the PDF.
fn moved(page: usize, count: usize, by: Move) -> usize {
    let last = count.saturating_sub(1);
    match by {
        Move::By(n) => page.saturating_add_signed(n).min(last),
        Move::First => 0,
        Move::Last => last,
        Move::End => page.min(last),
    }
}

/// A page (0-based) of a PDF at a size in pixels.
type Want = (DocId, usize, (u32, u32));

pub struct PresentationView {
    focus: FocusHandle,
    engine: Option<PdfEngine>,
    path: PathBuf,
    doc: Option<PdfDoc>,
    page: usize,
    colour: PageColour,
    /// The page drawn and its image.
    shown: Option<(Want, Image)>,
    drawing: Option<Want>,
    /// What couldn't be drawn, not asked for again until something changes.
    failed: Option<Want>,
    size: Bounds<gpui_kit::Pixels>,
    panel: WeakEntity<PdfPanel>,
    opening: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
    render_task: Option<Task<()>>,
}

/// Opens presentation mode on `path` at `page` (0-based) in a full-screen window.
pub(crate) fn present(
    path: PathBuf,
    page: usize,
    colour: PageColour,
    panel: WeakEntity<PdfPanel>,
    cx: &mut App,
) {
    let bounds = cx.primary_display().map_or_else(
        || Bounds::centered(None, gpui_kit::size(px(1280.), px(800.)), cx),
        |d| d.bounds(),
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Fullscreen(bounds)),
        titlebar: None,
        focus: true,
        show: true,
        ..WindowOptions::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        cx.new(|cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            let mut subscriptions = Vec::new();
            // a compile while it shows: the new PDF, at the same page
            if let Some(panel) = panel.upgrade() {
                subscriptions.push(cx.subscribe(
                    &panel,
                    |view: &mut PresentationView, panel, event, cx| {
                        if matches!(event, PdfPanelEvent::Loaded { .. })
                            && panel.read(cx).path() == Some(view.path.as_path())
                        {
                            view.open(cx);
                        }
                    },
                ));
            }
            // however the window closes
            cx.on_release(|view: &mut PresentationView, _| view.close_doc())
                .detach();
            let mut view = PresentationView {
                focus,
                engine: PdfEngine::shared().ok(),
                path,
                doc: None,
                page,
                colour,
                shown: None,
                drawing: None,
                failed: None,
                size: Bounds::default(),
                panel,
                opening: None,
                _subscriptions: subscriptions,
                render_task: None,
            };
            view.open(cx);
            view
        })
    });
    cx.spawn(async move |_| {
        if let Err(err) = opened.await {
            tracing::warn!(%err, "presentation mode couldn't open its window");
        }
    })
    .detach();
}

impl PresentationView {
    /// Opens the PDF as it is now; the one showing stays until it is open.
    fn open(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = &self.engine else { return };
        let opening = engine.open(self.path.clone());
        self.opening = Some(cx.spawn(async move |this, cx| {
            if let Ok(doc) = opening.await {
                let _ = this.update(cx, |view, cx| {
                    view.close_doc();
                    view.page = view.page.min(doc.pages.len().saturating_sub(1));
                    view.doc = Some(doc);
                    cx.notify();
                });
            }
        }));
    }

    fn close_doc(&mut self) {
        if let (Some(engine), Some(doc)) = (&self.engine, self.doc.take()) {
            engine.close(doc.id);
        }
    }

    fn go(&mut self, by: Move, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.doc.as_ref().map_or(1, |d| d.pages.len());
        self.page = moved(self.page, count, by);
        if by == Move::End {
            let page = self.page;
            let _ = self.panel.update(cx, |p, cx| p.go_to_page(page, cx));
            window.remove_window();
            return;
        }
        cx.notify();
    }

    /// Asks for the page at the window's size when it isn't drawn or drawing.
    fn want(&mut self, scale_factor: f32, cx: &mut Context<Self>) {
        let (Some(engine), Some(doc)) = (&self.engine, &self.doc) else {
            return;
        };
        let (w, h) = (
            f32::from(self.size.size.width),
            f32::from(self.size.size.height),
        );
        if w < 1. || h < 1. {
            return;
        }
        let size = doc.pages[self.page];
        let scale = (w / size.width).min(h / size.height) * scale_factor;
        let pixels = page_pixels(size, scale);
        let want = (doc.id, self.page, pixels);
        if self.shown.as_ref().is_some_and(|(shown, _)| *shown == want)
            || self.drawing == Some(want)
            || self.failed == Some(want)
        {
            return;
        }
        self.drawing = Some(want);
        let rendering = engine.render(RenderRequest {
            doc: doc.id,
            page: self.page as u32,
            scale,
            colour: self.colour,
            rects: vec![PixelRect {
                x: 0,
                y: 0,
                width: pixels.0,
                height: pixels.1,
            }],
        });
        self.render_task = Some(cx.spawn(async move |this, cx| {
            let bitmap = rendering.await.ok().and_then(|mut b| b.pop());
            let _ = this.update(cx, |view, cx| {
                match bitmap.and_then(to_image) {
                    Some(image) => {
                        if let Some((_, old)) = view.shown.replace((want, image)) {
                            cx.drop_image(old, None);
                        }
                    }
                    None => view.failed = Some(want),
                }
                view.drawing = None;
                cx.notify();
            });
        }));
    }
}

impl Render for PresentationView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.want(window.scale_factor(), cx);
        let weak = cx.entity().downgrade();
        let measure = canvas(
            move |bounds, _, cx| {
                let _ = weak.update(cx, |view, cx| {
                    if view.size.size != bounds.size {
                        view.size = bounds;
                        cx.notify();
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        let count = self.doc.as_ref().map_or(0, |d| d.pages.len());
        let scale = window.scale_factor();
        let page = self.shown.as_ref().map(|((_, _, (w, h)), image)| {
            img(image.clone())
                .w(px(*w as f32 / scale))
                .h(px(*h as f32 / scale))
        });
        div()
            .track_focus(&self.focus)
            .size_full()
            .relative()
            // the stage is black whatever the theme, as a projector wants
            .bg(gpui_kit::black())
            .flex()
            .items_center()
            .justify_center()
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if let Some(by) = key_move(&e.keystroke.key) {
                    this.go(by, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.go(Move::By(1), window, cx)),
            )
            .child(measure)
            .children(page)
            .when(count > 0, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom(px(16.))
                        .right(px(20.))
                        .text_size(px(13.))
                        .text_color(gpui_kit::hsla(0., 0., 0.6, 1.))
                        .child(format!("{} / {count}", self.page + 1)),
                )
            })
    }
}

use gpui_kit::prelude::FluentBuilder as _;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_move_through_the_slides_and_stop_at_the_ends() {
        assert_eq!(key_move("space"), Some(Move::By(1)));
        assert_eq!(key_move("pageup"), Some(Move::By(-1)));
        assert_eq!(key_move("escape"), Some(Move::End));
        assert_eq!(key_move("a"), None);
        assert_eq!(moved(0, 5, Move::By(-1)), 0);
        assert_eq!(moved(4, 5, Move::By(1)), 4);
        assert_eq!(moved(2, 5, Move::Last), 4);
        assert_eq!(moved(2, 5, Move::First), 0);
        assert_eq!(moved(9, 5, Move::End), 4);
    }
}
