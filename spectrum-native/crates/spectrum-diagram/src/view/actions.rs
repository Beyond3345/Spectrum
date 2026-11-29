//! What the composer does (2.8's `ComposerApp.tsx` Editor): opening a file, keeping the code pane
//! and the canvas in step with the session, the canvas's mouse and keys, saving as you go, the
//! preview's compiles, Insert, Export and Delete. File IO and compiles run off the UI thread.

use super::{
    Cancel, CompileDiagram, ComposerEvent, ComposerView, Copy, Cut, DeleteSelection, Disk, Drag,
    Duplicate, Editor, Paste, Redo, SaveDiagram, Screen, SelectAll, Undo,
};
use crate::files::{self, Saved};
use crate::format::DiagramLanguage;
use crate::preview::{Preview, PreviewJob, PreviewStatus, draw_page, page_png};
use crate::scene::{Gesture, Pt, Rect, Viewport};
use crate::session::{Session, Tab};
use crate::studio::{CodeContext, FieldValue, ToolKind};
use gpui_kit::{
    AppContext as _, Context, Focusable as _, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent, Task, Window,
};
use spectrum_core::UserNotice;
use spectrum_editor::{
    DocumentEvent, Edit, EditorView, Language, SelectionSet, SharedDocument, Transaction, keymap,
};
use spectrum_ui::input::InputState;
use spectrum_ui::{Tone, show_notice};
use std::path::Path;
use std::time::Duration;

/// How long typing rests before the code is read back onto the canvas (the plan's ~250 ms).
const REPARSE_PAUSE: Duration = Duration::from_millis(250);
/// A change to the drawing becomes an undo step once it has rested this long (2.8's).
const COMMIT_PAUSE: Duration = Duration::from_millis(400);
/// Saved and compiled this long after the last change (2.8's).
const REFRESH_PAUSE: Duration = Duration::from_millis(700);
/// The preview's picture, in pixels per point: sharp on a 2× screen at the pane's size.
const PREVIEW_SCALE: f32 = 3.;
/// A click this close to a line picks it, in pixels.
const REACH: f32 = 5.;

const MAC: bool = cfg!(target_os = "macos");

/// Replaces a document's text, changing only what differs so the cursor stays where it can. The
/// change carries no origin: it is the program's, not typing.
fn set_text(document: &gpui_kit::Entity<SharedDocument>, new: &str, cx: &mut gpui_kit::App) {
    let old = document.read(cx).buffer().text();
    if old == new {
        return;
    }
    let mut prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(prefix) || !new.is_char_boundary(prefix) {
        prefix -= 1;
    }
    let mut suffix = old[prefix..]
        .bytes()
        .rev()
        .zip(new[prefix..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(old.len() - suffix) || !new.is_char_boundary(new.len() - suffix) {
        suffix -= 1;
    }
    let edit = Edit::new(prefix..old.len() - suffix, &new[prefix..new.len() - suffix]);
    document.update(cx, |d, cx| {
        d.apply(
            Transaction::new(vec![edit]),
            &SelectionSet::default(),
            None,
            cx,
        );
    });
}

fn local(position: Point<Pixels>, editor: &Editor) -> (f32, f32) {
    let at = position - editor.pane.origin;
    (f32::from(at.x), f32::from(at.y))
}

impl Editor {
    fn grid_at(&self, position: Point<Pixels>) -> Pt {
        self.view.to_grid(&self.grid(), local(position, self))
    }

    pub(crate) fn grid(&self) -> crate::scene::GridSpec {
        match (self.session.studio(), self.session.drawing()) {
            (Some(studio), Some(drawing)) => studio.grid(drawing),
            _ => crate::scene::GridSpec::default(),
        }
    }

    fn tool_kind(&self) -> ToolKind {
        self.session
            .studio()
            .and_then(|s| {
                s.tools(self.studio_tab)
                    .into_iter()
                    .find(|t| t.id == self.tool)
            })
            .map_or(
                if self.tool == "select" {
                    ToolKind::Select
                } else {
                    ToolKind::Place
                },
                |t| t.kind,
            )
    }

    /// The whole drawing in the pane.
    pub(crate) fn fit(&mut self) {
        let size = (
            f32::from(self.pane.size.width),
            f32::from(self.pane.size.height),
        );
        self.view = Viewport::fit(&self.grid(), self.scene.bounds(), size);
    }
}

impl ComposerView {
    pub(crate) fn show_gallery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let gallery = super::gallery::Gallery::new(self, window, cx);
        self.screen = Screen::Gallery(Box::new(gallery));
        cx.emit(ComposerEvent::Showing(None));
        cx.notify();
    }

    /// Opens a diagram file of the project in this window.
    pub fn open(&mut self, rel: String, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = Screen::Loading(rel.clone());
        cx.emit(ComposerEvent::Showing(Some(rel.clone())));
        let root = self.options.root.clone();
        let path = rel.clone();
        let read = cx.background_spawn(async move { files::read(&root, &path) });
        self._load = Some(cx.spawn_in(window, async move |this, cx| {
            let read = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match read {
                    Ok(text) => this.loaded(rel, &text, window, cx),
                    Err(why) => this.screen = Screen::Failed { rel, why },
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn loaded(&mut self, rel: String, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let language = DiagramLanguage::from_path(Path::new(&rel));
        let context = CodeContext {
            typst_version: self.options.typst_version.clone(),
        };
        let session = Session::open(text, language, &self.options.studios, context);
        let code = cx.new(|cx| {
            SharedDocument::new(session.code(), Language::from_path(Path::new(&rel)), cx)
        });
        let code_view = cx.new(|cx| EditorView::new(code.clone(), window, cx));
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Find a part…"));
        let subscriptions = vec![
            cx.subscribe_in(&code, window, Self::on_code_event),
            cx.subscribe(&find, |_, _, _: &spectrum_ui::input::InputEvent, cx| {
                cx.notify()
            }),
        ];
        let tool = self
            .first_tool
            .take()
            .unwrap_or_else(|| "select".to_owned());
        let studio_tab = match (session.studio(), session.drawing()) {
            (Some(studio), Some(drawing)) => studio.tab_of(drawing),
            _ => 0,
        };
        let editor = Editor {
            tab: session.first_tab(),
            studio_tab,
            selection: Vec::new(),
            tool,
            scene: session.scene(),
            view: Viewport::default(),
            pane: gpui_kit::Bounds::default(),
            fitted: false,
            drag: None,
            hover: false,
            canvas_focus: cx.focus_handle(),
            code,
            code_view,
            find,
            fields: Vec::new(),
            fields_for: String::new(),
            field_subscriptions: Vec::new(),
            clipboard: None,
            preview: Preview::default(),
            preview_open: true,
            log_open: false,
            on_disk: text.to_owned(),
            disk: Disk::InStep,
            edited_note: session.edited_by_hand(),
            gone: false,
            saving: false,
            reparse_task: None,
            commit_task: None,
            refresh_task: None,
            compile_task: None,
            compile_run: 0,
            _subscriptions: subscriptions,
            session,
            rel,
        };
        self.screen = Screen::Editor(Box::new(editor));
        // the first picture, of the file as it is
        self.compile(window, cx);
    }

    /// The session changed: the canvas's scene, the code pane and the timers follow.
    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        editor.scene = editor.session.scene();
        let known: Vec<String> = editor
            .selection
            .iter()
            .filter(|id| editor.scene.item(id).is_some())
            .cloned()
            .collect();
        editor.selection = known;
        let (document, code) = (editor.code.clone(), editor.session.code().to_owned());
        editor.commit_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COMMIT_PAUSE).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(editor) = this.editor_mut() {
                    editor.session.commit();
                }
                cx.notify();
            });
        }));
        set_text(&document, &code, cx);
        self.schedule_refresh(window, cx);
        cx.notify();
    }

    fn schedule_refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let task = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(REFRESH_PAUSE).await;
            let _ = this.update_in(cx, |this, window, cx| this.refresh(window, cx));
        });
        if let Some(editor) = self.editor_mut() {
            editor.refresh_task = Some(task);
        }
    }

    /// Typing in the Code tab: the session takes the text, and reads it back once it rests.
    fn on_code_event(
        &mut self,
        document: &gpui_kit::Entity<SharedDocument>,
        event: &DocumentEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // a change with no origin is this view's own (the drawing wrote the code)
        let DocumentEvent::Edited {
            origin: Some(_), ..
        } = event
        else {
            return;
        };
        let text = document.read(cx).buffer().text();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let was_drawn = !editor.session.edited_by_hand();
        editor.session.type_code(&text);
        if was_drawn {
            editor.edited_note = true;
        }
        editor.reparse_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REPARSE_PAUSE).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(editor) = this.editor_mut() {
                    if editor.session.reparse() {
                        editor.scene = editor.session.scene();
                        editor.fields_for.clear();
                    }
                }
                cx.notify();
            });
        }));
        self.schedule_refresh(window, cx);
        cx.notify();
    }

    pub(crate) fn set_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        editor.tab = tab;
        editor.drag = None;
        match tab {
            Tab::Code => editor.code_view.focus_handle(cx).focus(window, cx),
            Tab::Draw => editor.canvas_focus.focus(window, cx),
        }
        cx.notify();
    }

    pub(crate) fn pick_tool(&mut self, tool: &str, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            tool.clone_into(&mut editor.tool);
            editor.drag = None;
        }
        cx.notify();
    }

    // ─── the canvas's mouse ───

    pub(crate) fn canvas_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        editor.canvas_focus.focus(window, cx);
        let at = editor.grid_at(event.position);
        let grid = editor.grid();
        let can_draw = editor.session.can_draw();
        // the middle button, or a drawing that can't be changed, pans
        if event.button == MouseButton::Middle || !can_draw {
            editor.drag = Some(Drag::Pan {
                from: event.position,
                pan: editor.view.pan,
            });
            return;
        }
        let reach = REACH / editor.view.scale(&grid);
        let hit = editor.scene.hit(at, reach).map(|i| (i.id.clone(), i.line));
        match editor.tool_kind() {
            ToolKind::Place => {
                let gesture = Gesture::Place {
                    tool: editor.tool.clone(),
                    at: grid.snapped(at),
                };
                if let Some(placed) = editor.session.gesture(&gesture) {
                    editor.selection = placed;
                }
                // the tool goes back, as after placing a shape in 2.8
                editor.tool = "select".into();
                self.changed(window, cx);
            }
            ToolKind::Connect => {
                if let Some((id, false)) = hit {
                    let port = editor.scene.item(&id).and_then(|item| {
                        item.ports
                            .iter()
                            .find(|p| p.at.distance(at) <= reach * 2.)
                            .map(|p| p.id.clone())
                    });
                    editor.drag = Some(Drag::Connect {
                        from: id,
                        port,
                        start: at,
                        to: at,
                    });
                }
            }
            ToolKind::Select => match hit {
                Some((id, line)) => {
                    if event.modifiers.shift {
                        match editor.selection.iter().position(|s| *s == id) {
                            Some(ix) => {
                                editor.selection.remove(ix);
                            }
                            None => editor.selection.push(id),
                        }
                    } else if !editor.selection.contains(&id) {
                        editor.selection = vec![id];
                    }
                    if !line {
                        editor.drag = Some(Drag::Move {
                            from: grid.snapped(at),
                            moved: (0., 0.),
                        });
                    }
                    editor.fields_for.clear();
                }
                None => {
                    let kept = if event.modifiers.shift {
                        editor.selection.clone()
                    } else {
                        Vec::new()
                    };
                    editor.selection.clone_from(&kept);
                    editor.drag = Some(Drag::Marquee {
                        from: at,
                        to: at,
                        kept,
                    });
                }
            },
        }
        cx.notify();
    }

    pub(crate) fn canvas_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        editor.hover = true;
        let Some(drag) = editor.drag.clone() else {
            return;
        };
        if event.pressed_button.is_none() {
            // the button came up outside the window
            editor.drag = None;
            cx.notify();
            return;
        }
        let at = editor.grid_at(event.position);
        let grid = editor.grid();
        match drag {
            Drag::Pan { from, pan } => {
                let by = event.position - from;
                editor.view.pan = (pan.0 + f32::from(by.x), pan.1 + f32::from(by.y));
            }
            Drag::Move { from, moved } => {
                let to = grid.snapped(at);
                let (dx, dy) = (to.x - from.x - moved.0, to.y - from.y - moved.1);
                if dx == 0. && dy == 0. {
                    return;
                }
                let ids: Vec<String> = editor
                    .selection
                    .iter()
                    .filter(|id| editor.scene.item(id).is_some_and(|i| !i.line))
                    .cloned()
                    .collect();
                if editor
                    .session
                    .gesture(&Gesture::Move { ids, dx, dy })
                    .is_some()
                {
                    editor.drag = Some(Drag::Move {
                        from,
                        moved: (moved.0 + dx, moved.1 + dy),
                    });
                    self.changed(window, cx);
                }
                return;
            }
            Drag::Marquee { from, kept, .. } => {
                let mut selection = kept.clone();
                for id in editor.scene.inside(Rect::spanning(from, at)) {
                    if !selection.contains(&id) {
                        selection.push(id);
                    }
                }
                editor.selection = selection;
                editor.drag = Some(Drag::Marquee { from, to: at, kept });
            }
            Drag::Connect {
                from, port, start, ..
            } => {
                editor.drag = Some(Drag::Connect {
                    from,
                    port,
                    start,
                    to: at,
                });
            }
        }
        cx.notify();
    }

    pub(crate) fn canvas_up(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let Some(drag) = editor.drag.take() else {
            return;
        };
        if let Drag::Connect { from, port, .. } = drag {
            let at = editor.grid_at(event.position);
            let grid = editor.grid();
            let reach = REACH / editor.view.scale(&grid);
            let target = editor.scene.hit(at, reach).filter(|i| !i.line).map(|item| {
                let port = item
                    .ports
                    .iter()
                    .find(|p| p.at.distance(at) <= reach * 2.)
                    .map(|p| p.id.clone());
                (item.id.clone(), port)
            });
            if let Some((to, to_port)) = target {
                let gesture = Gesture::Connect {
                    from,
                    to,
                    from_port: port,
                    to_port,
                };
                if let Some(made) = editor.session.gesture(&gesture) {
                    editor.selection = made;
                    editor.tool = "select".into();
                    self.changed(window, cx);
                }
            }
        }
        if let Some(editor) = self.editor_mut() {
            editor.fields_for.clear();
        }
        cx.notify();
    }

    /// The wheel pans; with Cmd or Ctrl held (and a pinch) it zooms about the pointer.
    pub(crate) fn canvas_scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let zooming = event.modifiers.secondary(cx) || event.modifiers.control;
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let (dx, dy) = match event.delta {
            ScrollDelta::Pixels(by) => (f32::from(by.x), f32::from(by.y)),
            ScrollDelta::Lines(by) => (by.x * 20., by.y * 20.),
        };
        if zooming {
            editor
                .view
                .zoom_about(local(event.position, editor), (dy / 240.).exp());
        } else {
            editor.view.pan = (editor.view.pan.0 + dx, editor.view.pan.1 + dy);
        }
        cx.notify();
    }

    /// A tool's key (W for a wire), answered only while the pointer is over the drawing.
    pub(crate) fn canvas_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let overrides = self.prefs.shortcuts.clone();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        if event.is_held || !editor.hover || !editor.session.can_draw() {
            return;
        }
        let Some(pressed) = keymap::from_keystroke(&event.keystroke, MAC) else {
            return;
        };
        let Some(studio) = editor.session.studio() else {
            return;
        };
        let tool = studio.tools(editor.studio_tab).into_iter().find(|tool| {
            tool.key.is_some_and(|id| {
                keymap::canonical(&keymap::shortcut_key(&overrides, id, MAC), MAC) == pressed
            })
        });
        if let Some(tool) = tool {
            editor.tool = tool.id;
            cx.stop_propagation();
            cx.notify();
        }
    }

    pub(crate) fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            let centre = (
                f32::from(editor.pane.size.width) / 2.,
                f32::from(editor.pane.size.height) / 2.,
            );
            editor.view.zoom_about(centre, factor);
        }
        cx.notify();
    }

    pub(crate) fn fit(&mut self, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            editor.fit();
        }
        cx.notify();
    }

    // ─── the selection's keys and menu ───

    pub(crate) fn on_undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        self.step(true, window, cx);
    }

    pub(crate) fn on_redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        self.step(false, window, cx);
    }

    pub(crate) fn step(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let stepped = if back {
            editor.session.undo()
        } else {
            editor.session.redo()
        };
        if stepped {
            editor.selection.clear();
            editor.fields_for.clear();
            self.changed(window, cx);
        }
    }

    pub(crate) fn on_copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        self.copy(cx);
    }

    pub(crate) fn copy(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self.editor_mut() else {
            return false;
        };
        let Some(clip) = editor.session.copy(&editor.selection) else {
            return false;
        };
        editor.clipboard = Some(clip);
        cx.notify();
        true
    }

    pub(crate) fn on_cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if self.copy(cx) {
            self.remove(window, cx);
        }
    }

    pub(crate) fn on_paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        let clip = self.editor().and_then(|e| e.clipboard.clone());
        self.paste(clip, window, cx);
    }

    pub(crate) fn paste(
        &mut self,
        clip: Option<serde_json::Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(editor), Some(clip)) = (self.editor_mut(), clip) else {
            return;
        };
        let ids = editor.session.paste(&clip);
        if !ids.is_empty() {
            editor.selection = ids;
            editor.fields_for.clear();
            self.changed(window, cx);
        }
    }

    pub(crate) fn on_duplicate(
        &mut self,
        _: &Duplicate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let clip = self.editor().and_then(|e| e.session.copy(&e.selection));
        self.paste(clip, window, cx);
    }

    pub(crate) fn on_delete(
        &mut self,
        _: &DeleteSelection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remove(window, cx);
    }

    pub(crate) fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let ids = std::mem::take(&mut editor.selection);
        if editor.session.remove(&ids) {
            editor.fields_for.clear();
            self.changed(window, cx);
        } else if let Some(editor) = self.editor_mut() {
            editor.selection = ids;
        }
    }

    pub(crate) fn on_select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            editor.selection = editor.scene.items.iter().map(|i| i.id.clone()).collect();
            editor.fields_for.clear();
        }
        cx.notify();
    }

    pub(crate) fn on_cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            editor.tool = "select".into();
            editor.selection.clear();
            editor.drag = None;
            editor.fields_for.clear();
        }
        cx.notify();
    }

    /// An inspector field changed.
    pub(crate) fn set_field(
        &mut self,
        field: &str,
        value: &FieldValue,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let selection = editor.selection.clone();
        if editor.session.set_field(&selection, field, value) {
            self.changed(window, cx);
        }
    }

    pub(crate) fn set_style(
        &mut self,
        field: &str,
        value: &FieldValue,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .editor_mut()
            .is_some_and(|e| e.session.set_style(field, value))
        {
            self.changed(window, cx);
        }
    }

    /// Redraw from the canvas: the code as the drawing writes it, replacing hand edits.
    pub(crate) fn redraw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            editor.session.redraw();
            editor.edited_note = false;
            editor.tab = Tab::Draw;
            self.changed(window, cx);
        }
    }

    // ─── saving as you go ───

    pub(crate) fn on_save(&mut self, _: &SaveDiagram, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh(window, cx);
    }

    pub(crate) fn on_compile(
        &mut self,
        _: &CompileDiagram,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.compile(window, cx);
    }

    /// Saves what's here, only over the text the file was opened or last saved as. `overwrite`:
    /// over whatever is on disk now (or the file made again). Resolves to whether it's saved.
    pub fn save(
        &mut self,
        overwrite: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let root = self.options.root.clone();
        let Some(editor) = self.editor_mut() else {
            return Task::ready(true);
        };
        if editor.gone {
            return Task::ready(true);
        }
        if !overwrite
            && (!editor.session.is_changed() || editor.disk != Disk::InStep || editor.saving)
        {
            return Task::ready(!editor.session.is_changed());
        }
        let text = editor.session.file_text();
        if !overwrite && text == editor.on_disk {
            editor.session.mark_saved();
            return Task::ready(true);
        }
        editor.saving = true;
        let rel = editor.rel.clone();
        let base = (!overwrite).then(|| editor.on_disk.clone());
        let write = {
            let (rel, text) = (rel.clone(), text.clone());
            cx.background_spawn(async move { files::save(&root, &rel, &text, base.as_deref()) })
        };
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let written = write.await;
            this.update_in(cx, |this, window, cx| {
                let Some(editor) = this.editor_mut().filter(|e| e.rel == rel) else {
                    return false;
                };
                editor.saving = false;
                let saved = match written {
                    Ok(Saved::Written) => {
                        editor.disk = Disk::InStep;
                        // typed on while it was being written: the next save takes that
                        if editor.session.file_text() == text {
                            editor.session.mark_saved();
                        }
                        editor.on_disk = text;
                        cx.emit(ComposerEvent::Saved(rel));
                        true
                    }
                    Ok(Saved::ChangedOutside) => {
                        editor.disk = Disk::ChangedOutside;
                        false
                    }
                    Ok(Saved::DeletedOutside) => {
                        editor.disk = Disk::DeletedOutside;
                        false
                    }
                    Err(why) => {
                        let notice =
                            UserNotice::new(format!("Couldn’t save {}", files::name_of(&rel)), why);
                        show_notice(window, cx, &notice, Tone::Error);
                        false
                    }
                };
                cx.notify();
                saved
            })
            .unwrap_or(false)
        })
    }

    /// Save, and for TikZ and Typst compile the preview too.
    pub(crate) fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mermaid = self
            .editor()
            .is_some_and(|e| e.session.language() == DiagramLanguage::Mermaid);
        if mermaid {
            self.save(false, window, cx).detach();
        } else {
            self.compile(window, cx);
        }
    }

    /// Saves, then compiles the saved file; a newer compile stops the one before.
    pub(crate) fn compile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let compiler = self.options.compiler.clone();
        let typst_version = self.options.typst_version.clone();
        let root = self.options.root.clone();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        if editor.gone || editor.session.language() == DiagramLanguage::Mermaid {
            return;
        }
        editor.compile_run += 1;
        let mine = editor.compile_run;
        editor.preview.status = PreviewStatus::Compiling;
        let job = PreviewJob {
            root,
            rel: editor.rel.clone(),
            language: editor.session.language(),
            typst_version,
        };
        let saving = self.save(false, window, cx);
        let task = cx.spawn_in(window, async move |this, cx| {
            let saved = saving.await;
            let ready = this
                .update(cx, |this, cx| {
                    let editor = this.editor_mut().filter(|e| e.compile_run == mine)?;
                    if !saved {
                        // nothing new to compile: the last picture stands
                        editor.preview.status = if editor.preview.pdf.is_some() {
                            PreviewStatus::Ok
                        } else {
                            PreviewStatus::Idle
                        };
                        cx.notify();
                        return None;
                    }
                    Some(editor.on_disk.clone())
                })
                .ok()
                .flatten();
            let Some(source) = ready else {
                return;
            };
            let outcome = compiler.compile(job).await;
            if outcome.stopped {
                return;
            }
            let page = match &outcome.pdf {
                Some(pdf) => draw_page(pdf, PREVIEW_SCALE).await.ok(),
                None => None,
            };
            let _ = this.update(cx, |this, cx| {
                let Some(editor) = this.editor_mut().filter(|e| e.compile_run == mine) else {
                    return;
                };
                let drawn = outcome.pdf.is_some();
                editor.preview.take(outcome, source);
                if drawn {
                    editor.preview.page = page;
                }
                cx.notify();
            });
        });
        if let Some(editor) = self.editor_mut() {
            editor.compile_task = Some(task);
        }
        cx.notify();
    }

    /// Keep this version, or Save it again: over whatever is on disk now.
    pub(crate) fn keep_mine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saving = self.save(true, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if saving.await {
                let _ = this.update_in(cx, |this, window, cx| this.refresh(window, cx));
            }
        })
        .detach();
    }

    /// Open the changed file: what's on disk replaces what's here.
    pub(crate) fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(rel) = self.file().map(str::to_owned) {
            self.open(rel, window, cx);
        }
    }

    /// The window is closing: what isn't saved is written now, and a save the file refused
    /// (changed outside) is kept beside it.
    pub fn flush(&mut self) {
        let root = self.options.root.clone();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        self_stop(editor);
        if editor.gone || !editor.session.is_changed() {
            return;
        }
        let text = editor.session.file_text();
        match files::save(&root, &editor.rel, &text, Some(&editor.on_disk)) {
            Ok(Saved::Written) => {
                editor.on_disk = text;
                editor.session.mark_saved();
            }
            Ok(_) | Err(_) => {
                let when = chrono::Local::now().format("%Y-%m-%d %H%M%S").to_string();
                let copy = files::conflict_copy(&editor.rel, &when);
                if let Err(error) = files::create(&root, &copy, &text) {
                    tracing::error!(%error, file = %copy, "couldn't keep the unsaved diagram");
                }
            }
        }
    }

    // ─── Insert, Export, Delete ───

    /// Insert as figure: saved first, then handed to the editor's Insert figure.
    pub(crate) fn insert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let (rel, language) = (editor.rel.clone(), editor.session.language());
        if language == DiagramLanguage::Mermaid {
            let notice = UserNotice::new(
                "Mermaid diagrams can’t be inserted in this build yet",
                "They go in as a picture, which Graphs & Flow draws.",
            );
            show_notice(window, cx, &notice, Tone::Info);
            return;
        }
        let saving = self.save(false, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if !saving.await {
                return;
            }
            let _ = this.update_in(cx, |_, window, cx| {
                cx.emit(ComposerEvent::Insert { rel, language });
                let notice = UserNotice::new("The figure is ready in Insert figure.", "");
                show_notice(window, cx, &notice, Tone::Success);
            });
        })
        .detach();
    }

    /// Export the last good preview as a PDF or a PNG image, where the user says.
    pub(crate) fn export(&mut self, png: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let Some(pdf) =
            editor.preview.pdf.clone().filter(|_| {
                editor.preview.exportable(&editor.on_disk) && !editor.session.is_changed()
            })
        else {
            let notice = UserNotice::new(
                "Compile the current diagram successfully before exporting.",
                "",
            );
            show_notice(window, cx, &notice, Tone::Info);
            return;
        };
        let name = format!(
            "{}.{}",
            files::stem_of(&editor.rel),
            if png { "png" } else { "pdf" }
        );
        let asked = cx.prompt_for_new_path(&self.options.root, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(to))) = asked.await else {
                return;
            };
            let written = if png {
                match page_png(&pdf).await {
                    Ok(bytes) => std::fs::write(&to, bytes).map_err(|e| e.to_string()),
                    Err(why) => Err(why),
                }
            } else {
                std::fs::copy(&pdf, &to)
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            };
            let _ = this.update_in(cx, |_, window, cx| {
                let (notice, tone) = match written {
                    Ok(()) => (
                        UserNotice::new(format!("Exported {name}."), ""),
                        Tone::Success,
                    ),
                    Err(why) => (
                        UserNotice::new(format!("Couldn’t export {name}"), why),
                        Tone::Error,
                    ),
                };
                show_notice(window, cx, &notice, tone);
            });
        })
        .detach();
    }

    /// Delete this diagram, after asking: its file, the PDF or PNG made from it beside it, and its
    /// folder when nothing else is left there. Then the gallery, for a diagram that is wanted.
    pub(crate) fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rel) = self.editor().map(|e| e.rel.clone()) else {
            return;
        };
        let root = self.options.root.clone();
        let planning = {
            let (root, rel) = (root.clone(), rel.clone());
            cx.background_spawn(async move { files::delete_plan(&root, &rel) })
        };
        let bin = if cfg!(windows) { "Recycle Bin" } else { "Bin" };
        cx.spawn_in(window, async move |this, cx| {
            let plan = planning.await;
            let view = this.clone();
            let _ = this.update_in(cx, |_, window, cx| {
                let name = files::name_of(&rel).to_owned();
                spectrum_ui::confirm(
                    window,
                    cx,
                    format!("Delete “{name}”?"),
                    files::delete_message(&plan, bin),
                    "Delete".into(),
                    move |window, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.delete_now(plan.clone(), window, cx);
                        });
                    },
                );
            });
        })
        .detach();
    }

    fn delete_now(&mut self, plan: files::DeletePlan, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.options.root.clone();
        self.options.compiler.stop();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        editor.gone = true;
        self_stop(editor);
        let (rel, name) = (editor.rel.clone(), files::name_of(&editor.rel).to_owned());
        let deleting = cx.background_spawn(async move { files::delete(&root, &plan) });
        cx.spawn_in(window, async move |this, cx| {
            let deleted = deleting.await;
            let _ = this.update_in(cx, |this, window, cx| match deleted {
                Ok(()) => {
                    cx.emit(ComposerEvent::Saved(rel));
                    show_notice(
                        window,
                        cx,
                        &UserNotice::new(format!("Deleted {name}."), ""),
                        Tone::Success,
                    );
                    this.show_gallery(window, cx);
                }
                Err(why) => {
                    if let Some(editor) = this.editor_mut() {
                        editor.gone = false;
                    }
                    let notice = UserNotice::new(format!("Couldn’t delete {name}"), why);
                    show_notice(window, cx, &notice, Tone::Error);
                }
            });
        })
        .detach();
    }

    /// The canvas controls change Settings › Diagram composer, which every canvas follows.
    pub(crate) fn change_prefs(
        &mut self,
        change: impl FnOnce(&mut super::Prefs),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.prefs);
        let prefs = self.prefs.clone();
        if let Some(file) = self.options.settings_file.clone() {
            cx.background_spawn(async move {
                let saved = spectrum_core::settings::update_app_settings(&file, |s| {
                    s.composer_grid = prefs.grid;
                    s.composer_dark = prefs.dark;
                    s.composer_minimap = prefs.minimap;
                    s.composer_recent = prefs.recent;
                });
                if let Err(error) = saved {
                    tracing::warn!(%error, "couldn't keep the composer's settings");
                }
            })
            .detach();
        }
        cx.notify();
    }
}

/// Drops the timers and the compile of a diagram that is closing or gone.
fn self_stop(editor: &mut Editor) {
    editor.reparse_task = None;
    editor.commit_task = None;
    editor.refresh_task = None;
    editor.compile_task = None;
}
