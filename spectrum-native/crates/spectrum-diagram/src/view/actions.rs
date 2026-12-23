//! What the composer does (2.8's `ComposerApp.tsx` Editor): opening a file, keeping the code pane
//! and the canvas in step with the session, the canvas's mouse and keys, saving as you go, the
//! preview's compiles, Insert, Export and Delete. File IO and compiles run off the UI thread.

use super::{
    Cancel, ComposerEvent, ComposerView, Copy, Cut, DeleteSelection, Disk, Duplicate, Editor,
    NextItem, Paste, PreviousItem, Redo, Screen, SelectAll, Undo,
};
use crate::files::{self};
use crate::format::DiagramLanguage;
use crate::preview::Preview;
use crate::scene::Viewport;
use crate::session::{Session, Tab};
use crate::studio::{CodeContext, FieldValue};
use gpui_kit::{AppContext as _, Bounds, Context, Focusable as _, Pixels, Window};
use spectrum_editor::{
    DocumentEvent, Edit, EditorView, Language, SelectionSet, SharedDocument, Transaction,
};
use spectrum_ui::input::InputState;
use std::path::Path;
use std::time::Duration;

/// How long typing rests before the code is read back onto the canvas (the plan's ~250 ms).
const REPARSE_PAUSE: Duration = Duration::from_millis(250);
/// A change to the drawing becomes an undo step once it has rested this long (2.8's).
const COMMIT_PAUSE: Duration = Duration::from_millis(400);
/// Saved and compiled this long after the last change (2.8's).
const REFRESH_PAUSE: Duration = Duration::from_millis(700);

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

impl Editor {
    pub(crate) fn grid(&self) -> crate::scene::GridSpec {
        match (self.session.studio(), self.session.drawing()) {
            (Some(studio), Some(drawing)) => studio.grid(drawing),
            _ => crate::scene::GridSpec::default(),
        }
    }

    /// Whether the drawing has this part. One that draws nothing (a formula half typed) still has
    /// its fields.
    pub(crate) fn shows(&self, id: &str) -> bool {
        self.scene.item(id).is_some()
            || self
                .session
                .studio()
                .zip(self.session.drawing())
                .is_some_and(|(s, d)| s.inspector(d, &[id.to_owned()]).is_some())
    }

    /// The tab has parts to place.
    pub(crate) fn has_parts(&self) -> bool {
        self.session
            .studio()
            .zip(self.session.drawing())
            .is_some_and(|(s, d)| !s.palette(d, self.studio_tab).is_empty())
    }

    /// The whole drawing in the pane.
    pub(crate) fn fit(&mut self) {
        self.view = self.whole();
    }

    fn whole(&self) -> Viewport {
        let size = (
            f32::from(self.pane.size.width),
            f32::from(self.pane.size.height),
        );
        Viewport::fit(&self.grid(), self.scene.bounds(), size)
    }

    /// The canvas's place on screen, as it was just measured. A drawing just opened is fitted to
    /// it, and one still fitted stays so when the pane changes (a banner over it, the window's
    /// size). Whether the view changed.
    pub(crate) fn measured(&mut self, pane: Bounds<Pixels>) -> bool {
        let whole = !self.fitted || self.view == self.whole();
        let resized = self.pane.size != pane.size;
        self.pane = pane;
        if !(whole && resized && pane.size.width > gpui_kit::px(0.)) {
            return false;
        }
        self.fitted = true;
        self.fit();
        true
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
        self.load = Some(cx.spawn_in(window, async move |this, cx| {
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
        let find = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(crate::i18n::t(spectrum_ui::i18n::diagram::Key::FindAPart))
        });
        let subscriptions = vec![
            cx.subscribe_in(&code, window, Self::on_code_event),
            cx.subscribe(&find, |_, _, _: &spectrum_ui::input::InputEvent, cx| {
                cx.notify();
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
            trace: Vec::new(),
            trace_to: crate::scene::Pt::default(),
            canvas_focus: cx.focus_handle().tab_index(0).tab_stop(true),
            code,
            code_view,
            find,
            fields: Vec::new(),
            areas: Vec::new(),
            wells: Vec::new(),
            data: None,
            data_task: None,
            data_read: std::collections::HashSet::new(),
            fields_for: String::new(),
            fields_of: Vec::new(),
            field_subscriptions: Vec::new(),
            folds: std::collections::BTreeMap::new(),
            clipboard: None,
            preview: Preview::default(),
            preview_open: true,
            log_open: false,
            on_disk: text.to_owned(),
            disk: Disk::InStep,
            edited_note: session.edited_by_hand(),
            gone: false,
            kept: None,
            saving: None,
            reparse_task: None,
            commit_task: None,
            refresh_task: None,
            compile_task: None,
            compile_run: 0,
            _subscriptions: subscriptions,
            session,
            rel,
        };
        // the keys go to what the window shows, without a click first
        if editor.session.drawable() {
            editor.canvas_focus.focus(window, cx);
        } else {
            editor.code_view.focus_handle(cx).focus(window, cx);
        }
        self.screen = Screen::Editor(Box::new(editor));
        self.ask_sheets(cx);
        // the first picture, of the file as it is
        self.compile(window, cx);
    }

    /// The session changed: the canvas's scene, the code pane and the timers follow.
    pub(super) fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        editor.scene = editor.session.scene();
        let known: Vec<String> = editor
            .selection
            .iter()
            .filter(|id| editor.shows(id))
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
        self.ask_sheets(cx);
        self.ask_data(false, cx);
        cx.notify();
    }

    fn schedule_refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let task = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(REFRESH_PAUSE).await;
            let _ = this.update_in(cx, super::ComposerView::refresh);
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
                let Some(editor) = this.editor_mut() else {
                    return;
                };
                // what the canvas did just before is a step of its own, and so is the typing
                editor.session.commit();
                if editor.session.reparse() {
                    editor.session.commit();
                    editor.scene = editor.session.scene();
                    editor.fields_for.clear();
                    this.ask_sheets(cx);
                    this.ask_data(false, cx);
                }
                cx.notify();
            });
        }));
        self.schedule_refresh(window, cx);
        cx.notify();
    }

    /// Shows the canvas or the code.
    pub fn set_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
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

    /// A tool or a part picked: the keys go to the drawing, where Return places it.
    pub(crate) fn pick_tool(&mut self, tool: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            editor.canvas_focus.focus(window, cx);
            tool.clone_into(&mut editor.tool);
            editor.drag = None;
            editor.trace.clear();
        }
        cx.notify();
    }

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
        let clip = self.editor_mut().and_then(|e| e.session.copy(&e.selection));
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
        self.rest();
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

    pub(crate) fn on_next_item(&mut self, _: &NextItem, _: &mut Window, cx: &mut Context<Self>) {
        self.select_beside(true, cx);
    }

    pub(crate) fn on_previous_item(
        &mut self,
        _: &PreviousItem,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_beside(false, cx);
    }

    /// The item after the selected one, or before it. Past the last the key goes on to the
    /// window's next control, so the drawing doesn't hold the keyboard.
    fn select_beside(&mut self, after: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_mut() else {
            return cx.propagate();
        };
        let items = &editor.scene.items;
        let at = editor
            .selection
            .last()
            .and_then(|id| items.iter().position(|i| i.id == *id));
        let next = match (at, after) {
            (Some(at), true) => at.checked_add(1),
            (Some(at), false) => at.checked_sub(1),
            (None, true) => Some(0),
            (None, false) => items.len().checked_sub(1),
        };
        let Some(item) = next.and_then(|at| items.get(at)) else {
            editor.selection.clear();
            editor.fields_for.clear();
            cx.notify();
            return cx.propagate();
        };
        editor.selection = vec![item.id.clone()];
        editor.fields_for.clear();
        cx.notify();
    }

    pub(crate) fn on_cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            editor.tool = "select".into();
            editor.selection.clear();
            editor.drag = None;
            editor.trace.clear();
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
