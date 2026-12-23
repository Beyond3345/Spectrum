//! The composer window's root view (Blueprint 9): the gallery for a new diagram, then one diagram
//! with its header, the studio's palette, the canvas or the code, the compiled preview and the
//! inspector. `actions.rs`, `pointer.rs` and `saving.rs` hold what it does; the other files here
//! draw its parts.

mod actions;
mod canvas;
mod gallery;
mod header;
mod import_table;
mod panels;
mod pointer;
mod preview_pane;
mod saving;
mod sheets;
#[cfg(test)]
mod tests;
mod widgets;

use crate::format::DiagramLanguage;
use crate::preview::{Preview, PreviewCompiler};
use crate::scene::{Pt, Scene, Viewport};
use crate::session::{Session, Tab};
use crate::studio::{ComposerDefaults, Studios};
use futures::future::Shared;
use gallery::Gallery;
use gpui_kit::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyBinding,
    ParentElement, Pixels, Point, Render, Styled, Subscription, Task, Window, div, prelude::*, px,
};
use import_table::DataFile;
use serde_json::Value;
use spectrum_core::settings::{AppSettings, ComposerGrid};
use spectrum_editor::{EditorView, SharedDocument};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::color_picker::ColorPickerState;
use spectrum_ui::input::{InputState, TextareaState};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

gpui_kit::actions!(
    composer,
    [
        Undo,
        Redo,
        Copy,
        Cut,
        Paste,
        Duplicate,
        DeleteSelection,
        SelectAll,
        Cancel,
        NextItem,
        PreviousItem,
        SaveDiagram,
        CompileDiagram,
        CreateDiagram,
        NextStarter,
        PreviousStarter,
    ]
);

/// The window's key context; the canvas has its own, so its keys never reach a field or the code.
pub const KEY_CONTEXT: &str = "Composer";
const CANVAS_CONTEXT: &str = "ComposerCanvas";
const GALLERY_CONTEXT: &str = "ComposerGallery";

/// Cmd on a Mac, Ctrl elsewhere.
#[cfg(target_os = "macos")]
macro_rules! keys {
    ($rest:literal) => {
        concat!("cmd-", $rest)
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! keys {
    ($rest:literal) => {
        concat!("ctrl-", $rest)
    };
}

/// The composer's keys: Save and Compile anywhere in its window, the rest over the drawing.
pub fn bind_keys(cx: &mut App) {
    let canvas = Some(CANVAS_CONTEXT);
    let gallery = Some(GALLERY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new(keys!("s"), SaveDiagram, Some(KEY_CONTEXT)),
        KeyBinding::new(keys!("enter"), CompileDiagram, Some(KEY_CONTEXT)),
        KeyBinding::new(keys!("z"), Undo, canvas),
        KeyBinding::new(keys!("shift-z"), Redo, canvas),
        KeyBinding::new(keys!("y"), Redo, canvas),
        KeyBinding::new(keys!("c"), Copy, canvas),
        KeyBinding::new(keys!("x"), Cut, canvas),
        KeyBinding::new(keys!("v"), Paste, canvas),
        KeyBinding::new(keys!("d"), Duplicate, canvas),
        KeyBinding::new(keys!("a"), SelectAll, canvas),
        KeyBinding::new("delete", DeleteSelection, canvas),
        KeyBinding::new("backspace", DeleteSelection, canvas),
        KeyBinding::new("escape", Cancel, canvas),
        KeyBinding::new("tab", NextItem, canvas),
        KeyBinding::new("shift-tab", PreviousItem, canvas),
        KeyBinding::new("enter", CreateDiagram, gallery),
        KeyBinding::new("down", NextStarter, gallery),
        KeyBinding::new("up", PreviousStarter, gallery),
    ]);
}

/// What the app gives a composer window.
#[derive(Clone)]
pub struct ComposerOptions {
    /// The project's folder.
    pub root: PathBuf,
    /// The app's settings file, for the canvas's look, the tool keys and Recently used.
    pub settings_file: Option<PathBuf>,
    pub studios: Studios,
    pub compiler: Arc<dyn PreviewCompiler>,
    /// The project's Typst version, for a fletcher import line; empty for the built-in.
    pub typst_version: String,
    /// The open document is Typst: its own diagrams come first in the gallery.
    pub typst_document: bool,
    /// Spectrum's built-in Typst is there, which a Typst diagram's preview needs.
    pub typst_built_in: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComposerEvent {
    /// A diagram file was made, written or deleted: the project's files changed.
    Saved(String),
    /// Insert as figure: the saved diagram, for the editor's Insert figure to pick (it reads what
    /// the document has to load from the file itself).
    Insert {
        rel: String,
        language: DiagramLanguage,
    },
    /// The gear: Settings › Diagram composer.
    OpenSettings,
    /// The file the window shows changed (`None`: the gallery), for its title.
    Showing(Option<String>),
}

/// What Settings › Diagram composer gives the canvas and the gallery.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Prefs {
    pub grid: ComposerGrid,
    pub every: u32,
    pub dark: bool,
    pub minimap: bool,
    pub recent: Vec<String>,
    pub styles_off: Vec<String>,
    /// The Diagram shortcuts as changed in Settings.
    pub shortcuts: BTreeMap<String, String>,
    pub defaults: ComposerDefaults,
}

impl Prefs {
    fn from_settings(settings: &AppSettings) -> Self {
        Self {
            grid: settings.composer_grid,
            every: settings.composer_grid_every,
            dark: settings.composer_dark,
            minimap: settings.composer_minimap,
            recent: settings.composer_recent.clone(),
            styles_off: settings.composer_styles_off.clone(),
            shortcuts: settings.shortcuts.clone(),
            defaults: ComposerDefaults::from_settings(settings),
        }
    }
}

/// What a drag on the canvas is doing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Drag {
    Pan {
        from: Point<Pixels>,
        pan: (f32, f32),
    },
    /// The selection, moved so far by this many grid units from where the drag began.
    Move {
        from: Pt,
        moved: (f32, f32),
    },
    Marquee {
        from: Pt,
        to: Pt,
        kept: Vec<String>,
    },
    Connect {
        from: String,
        port: Option<String>,
        start: Pt,
        to: Pt,
    },
    /// A drawing tool's line from where it was pressed, both ends snapped.
    Draw {
        from: Pt,
        to: Pt,
    },
    /// A handle of the selected item, last dragged to `at`.
    Handle {
        id: String,
        handle: String,
        at: Pt,
    },
}

/// The file on disk against what this window last read or wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Disk {
    InStep,
    ChangedOutside,
    DeletedOutside,
}

/// An inspector field's text box, and which field of what it is for.
pub(crate) struct FieldInput {
    pub id: String,
    pub input: Entity<InputState>,
    /// A value typed here that Return or leaving the box hasn't taken yet.
    pub typed: Option<String>,
    /// What a colour's box was left with, when it isn't one.
    pub refused: Option<String>,
}

/// One open diagram.
// each flag is its own state of the window, not a mode to fold into an enum
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Editor {
    pub rel: String,
    pub session: Session,
    pub tab: Tab,
    pub studio_tab: usize,
    pub selection: Vec<String>,
    pub tool: String,
    pub scene: Scene,
    pub view: Viewport,
    /// The canvas pane on screen, measured as it is painted; empty until then.
    pub pane: Bounds<Pixels>,
    pub fitted: bool,
    pub drag: Option<Drag>,
    /// The points clicked so far with a point-by-point tool, and where the pointer is.
    pub trace: Vec<Pt>,
    pub trace_to: Pt,
    /// The drawing has the keyboard: when its keys and the tool keys answer.
    pub canvas_focus: FocusHandle,
    pub code: Entity<SharedDocument>,
    pub code_view: Entity<EditorView>,
    pub find: Entity<InputState>,
    /// The inspector's text boxes, and what they were made for (the selection and its fields).
    pub fields: Vec<FieldInput>,
    /// Its boxes of several lines, and the wells of its colours, by field.
    pub areas: Vec<(String, Entity<TextareaState>)>,
    pub wells: Vec<(String, Entity<ColorPickerState>)>,
    /// The project's data files, once a field asked for one.
    pub data: Option<Vec<DataFile>>,
    pub data_task: Option<Task<()>>,
    /// The data files the canvas has asked for.
    data_read: std::collections::HashSet<String>,
    pub fields_for: String,
    /// The selection the boxes were made for: a value still in one of them is its.
    pub fields_of: Vec<String>,
    pub field_subscriptions: Vec<Subscription>,
    /// The inspector's folds the user opened or closed, by name; the others open when something
    /// in them is set.
    pub folds: BTreeMap<String, bool>,
    pub clipboard: Option<Value>,
    pub preview: Preview,
    pub preview_open: bool,
    pub log_open: bool,
    /// The file's text as this window last read or wrote it.
    pub on_disk: String,
    pub disk: Disk,
    /// The hand-edit banner: shown on opening an edited file, and from the first keystroke in Code.
    pub edited_note: bool,
    /// Deleted here: nothing saves it back.
    pub gone: bool,
    /// The text a closing window kept in a copy beside the file: it isn't kept twice.
    pub kept: Option<String>,
    /// The save being written, until it is done.
    pub saving: Option<Shared<Task<bool>>>,
    pub reparse_task: Option<Task<()>>,
    pub commit_task: Option<Task<()>>,
    pub refresh_task: Option<Task<()>>,
    pub compile_task: Option<Task<()>>,
    pub compile_run: u64,
    pub _subscriptions: Vec<Subscription>,
}

pub(crate) enum Screen {
    Gallery(Box<Gallery>),
    Loading(String),
    Failed { rel: String, why: String },
    Editor(Box<Editor>),
}

type OpenDocument = Box<dyn Fn(&App) -> Option<(String, String)>>;

pub struct ComposerView {
    focus_handle: FocusHandle,
    pub(crate) options: ComposerOptions,
    pub(crate) prefs: Prefs,
    pub(crate) screen: Screen,
    /// The tool a new drawing opens with, when the gallery found it through one of its symbols.
    pub(crate) first_tool: Option<String>,
    pub(crate) thumbs: widgets::Thumbs,
    /// Asks for the editor's document as it is there, unsaved changes and all: Import table… lists
    /// its tables first. Set by the app through `ComposerView::set_open_document`.
    pub(crate) open_document: Option<OpenDocument>,
    /// The packages and TikZ libraries the project's preamble loads, for the Symbol sets rows' clash
    /// notes (DC24); `None` until the app has read them.
    pub(crate) project_loads: Option<(HashSet<String>, HashSet<String>)>,
    /// The Import table… sheet, while it is open.
    import: Option<import_table::ImportSheet>,
    /// Bumped whenever the sheet opens or closes, so an older scan never lands in a newer sheet.
    import_scan: u64,
    load: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ComposerEvent> for ComposerView {}

impl Focusable for ComposerView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ComposerView {
    /// `file`: the diagram to open (a path in the project with `/`), or `None` for the gallery.
    pub fn new(
        options: ComposerOptions,
        file: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        crate::i18n::set_locale(spectrum_ui::locale(cx));
        let settings = options
            .settings_file
            .as_ref()
            .and_then(|file| spectrum_core::settings::load_app_settings(file).ok())
            .unwrap_or_default();
        options.studios.use_settings(&settings);
        let mut view = Self {
            focus_handle: cx.focus_handle(),
            prefs: Prefs::from_settings(&settings),
            screen: Screen::Loading(String::new()),
            options,
            first_tool: None,
            thumbs: widgets::Thumbs::default(),
            open_document: None,
            project_loads: None,
            import: None,
            import_scan: 0,
            load: None,
            // a window closed, a project left or the app quitting: what isn't saved is written
            _subscriptions: vec![
                cx.on_release(|this: &mut Self, _| {
                    this.flush();
                }),
                cx.on_app_quit(|this: &mut Self, _| {
                    this.flush();
                    async {}
                }),
            ],
        };
        // the close button: a diagram that can't be written or kept stays open, and says so
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            this.update(cx, |this, cx| this.flush_or_say(window, cx))
                .unwrap_or(true)
        });
        match file {
            Some(rel) => view.open(rel, window, cx),
            None => view.show_gallery(window, cx),
        }
        view
    }

    /// The diagram shown, as a path in the project.
    pub fn file(&self) -> Option<&str> {
        match &self.screen {
            Screen::Editor(editor) => Some(&editor.rel),
            Screen::Loading(rel) | Screen::Failed { rel, .. } if !rel.is_empty() => Some(rel),
            _ => None,
        }
    }

    /// The window's title: the file's name, or the gallery's.
    pub fn title(&self) -> String {
        self.file().map_or_else(
            || crate::i18n::t(spectrum_ui::i18n::diagram::gallery::Key::DrawADiagram).to_owned(),
            |rel| crate::files::name_of(rel).to_owned(),
        )
    }

    /// How to ask for the project document open in the editor (its path from the root and its text,
    /// unsaved changes and all; none open: `None`). Import table… asks each time it opens, and
    /// lists its tables first.
    pub fn set_open_document(
        &mut self,
        document: impl Fn(&App) -> Option<(String, String)> + 'static,
    ) {
        self.open_document = Some(Box::new(document));
    }

    /// The packages and TikZ libraries the project's preamble loads (empty for a project that isn't
    /// LaTeX), so each Symbol sets row says whether it clashes with them.
    pub fn set_project_loads(
        &mut self,
        packages: HashSet<String>,
        libraries: HashSet<String>,
        cx: &mut Context<Self>,
    ) {
        self.project_loads = Some((packages, libraries));
        cx.notify();
    }

    /// Settings changed in the app: the canvas, tool keys and defaults follow.
    pub fn use_settings(&mut self, settings: &AppSettings, cx: &mut Context<Self>) {
        self.prefs = Prefs::from_settings(settings);
        self.options.studios.use_settings(settings);
        cx.notify();
    }

    pub(crate) fn editor(&self) -> Option<&Editor> {
        match &self.screen {
            Screen::Editor(editor) => Some(editor),
            _ => None,
        }
    }

    pub(crate) fn editor_mut(&mut self) -> Option<&mut Editor> {
        match &mut self.screen {
            Screen::Editor(editor) => Some(editor),
            _ => None,
        }
    }

    /// Selects these items of the open drawing (the ones it has), as a click on each would.
    pub fn select(&mut self, ids: &[String], cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            editor.selection = ids.iter().filter(|id| editor.shows(id)).cloned().collect();
            editor.fields_for.clear();
        }
        cx.notify();
    }

    /// The open diagram's session, for tests and the app.
    pub fn session(&self) -> Option<&Session> {
        self.editor().map(|e| &e.session)
    }

    /// Draw or Code, while a diagram is open.
    pub fn tab(&self) -> Option<Tab> {
        self.editor().map(|e| e.tab)
    }

    /// The status line of the preview ("Compiling…", "Couldn’t compile"), and whether it has a
    /// picture: for tests.
    pub fn preview_state(&self) -> Option<(Option<String>, bool)> {
        let editor = self.editor()?;
        let stale = editor.preview.source.as_deref() != Some(editor.on_disk.as_str());
        Some((
            editor.preview.status_line(stale),
            editor.preview.pdf.is_some(),
        ))
    }
}

impl Render for ComposerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // the studios' labels follow the UI's language (Settings can change it while open)
        crate::i18n::set_locale(spectrum_ui::locale(cx));
        let theme = cx.global::<SpectrumTheme>().clone();
        let failed = match &self.screen {
            Screen::Failed { rel, why } => Some((rel.clone(), why.clone())),
            _ => None,
        };
        let body = if let Some((rel, why)) = failed {
            Self::failed(&theme, &rel, &why, cx).into_any_element()
        } else if matches!(self.screen, Screen::Gallery(_)) {
            self.gallery(&theme, window, cx).into_any_element()
        } else if matches!(self.screen, Screen::Editor(_)) {
            self.editing(&theme, window, cx).into_any_element()
        } else {
            div().flex_1().into_any_element()
        };
        let overlay = self.import_sheet(&theme, cx);
        div()
            .id("composer")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_save))
            .on_action(cx.listener(Self::on_compile))
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .bg(theme.bg_app)
            .text_color(theme.text)
            .text_size(px(12.))
            .child(self.header(&theme, window, cx))
            .child(body)
            .children(overlay)
    }
}
