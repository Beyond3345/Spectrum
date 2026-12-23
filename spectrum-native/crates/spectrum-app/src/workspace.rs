//! The project workspace (plan Blueprint 1): title bar with the Compile button, the 268 px
//! sidebar (tab strip, file list, Outline), the editor and the PDF side by side and resizable,
//! and the Tools panel below them. The writing loop lives in the submodules: open files
//! (`documents`), Compile (`compile`), the jumps between source and PDF (`jump`) and the checks
//! (`checks`). File IO runs on the background executor; the folder is watched for outside changes.

mod agent;
mod assistant;
mod checkpoints;
mod checks;
mod compile;
mod compile_menu;
mod compile_settings;
mod composer;
mod convert;
mod disk_change;
mod documents;
mod file_order;
mod files;
mod github;
mod grammar;
mod import_offer;
mod inserting;
mod insights;
mod jump;
mod jyutping;
pub(crate) mod jyutping_compile;
mod language;
mod library;
mod logs;
mod lsp_items;
mod marks;
mod md_preview;
mod md_text;
mod outline;
mod pdf_extras;
mod preview;
mod references;
mod rename;
mod review;
mod sidebar;
mod suggest;
mod syntax_check;
mod text_search;
mod todos;
mod told;
mod tools;
mod tree_drag;
mod usages;
mod view;
mod words;

#[cfg(test)]
pub(crate) mod tests;

use crate::actions::{MoveFileToBin, NewFile, NewFolder, RefreshFiles, RenameFile, ToggleSidebar};
use crate::file_ops;
use crate::locale::per_os;
use documents::OpenDoc;
use files::{FileItem, TreeKey, TreeMove, ancestors, file_items, tree_key};
use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Global, KeyDownEvent,
    ScrollHandle, Subscription, Task, Window,
};
use spectrum_compile::{Diagnostic, Runner, SynctexStore};
use spectrum_core::project::{self, TreeEntry};
use spectrum_core::settings::CompileDefaults;
use spectrum_core::watcher::{FsEvent, ProjectWatcher};
use spectrum_core::{AppSettings, UserNotice};
use spectrum_editor::OutlineItem;
use spectrum_i18n::Message as _;
use spectrum_i18n::shell::Key as K;
use spectrum_pdf::{PageColour, PdfPanel, PdfPanelEvent};
use spectrum_theme::{SidebarTab, SpectrumTheme};
use spectrum_ui::input::{InputEvent, InputState};
use spectrum_ui::{PaletteItem, Tone, confirm, show_notice, show_undo};
use spectrum_ui::{tr, tr_fill};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub(crate) use checks::dictionaries_dir;
pub use compile::{CompileAsk, LastCompile, set_toolchain};
pub(crate) use compile::{close_all, engines_dir, forget_toolchain, latex_engine, toolchain};
pub use compile_settings::MenuInfo;
pub use documents::Preview;
pub use files::FileKind;
pub(crate) use grammar::{project_languages, set_project_languages};
pub use import_offer::{IMPORT_SKILL, offer_import_tidy};
pub use jump::Jump;
pub use logs::LogFilter;
pub(crate) use preview::draw_pdf_page;
pub use syntax_check::SyntaxFinding;
pub use text_search::SearchSwitch;
pub use usages::Usage;
pub(crate) use words::{add_word, read_words, remove_word, user_dictionary};

/// What the workspace shows beside the sidebar (2.8's Editor / Split / PDF, Cmd/Ctrl+1 2 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    Editor,
    #[default]
    Split,
    Pdf,
}

pub enum WorkspaceEvent {
    /// Back to Home.
    ShowProjects,
    /// The project switcher picked another project, or Home at a folder.
    Switch(crate::switcher::SwitchTo),
    /// Something done by itself in the background failed: a notice.
    Failed(UserNotice),
}

/// Which folders are open in each project's Files tree, kept while the app runs so a project
/// opened again shows its tree as it was left.
// ponytail: in memory only; save it with the per-project layout (row L13) when that lands
#[derive(Default)]
struct ExpandedFolders(HashMap<PathBuf, HashSet<PathBuf>>);

impl Global for ExpandedFolders {}

/// What the sidebar's name field is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum NameFor {
    NewFile,
    NewFolder,
    Rename(PathBuf),
}

struct Naming {
    what: NameFor,
    input: Entity<InputState>,
    _subscription: Subscription,
}

// independent view flags (loaded, sidebar, outline, compiling), not a state machine
#[allow(clippy::struct_excessive_bools)]
pub struct WorkspaceView {
    focus_handle: FocusHandle,
    tree_focus: FocusHandle,
    root: PathBuf,
    name: String,
    items: Vec<FileItem>,
    /// Each folder's dragged order (`project.json`'s `fileOrder`, F7).
    file_order: file_order::FileOrder,
    /// The row a drag over the tree is on, and what a drop there would do.
    tree_drop: Option<(PathBuf, tree_drag::DropHint)>,
    loaded: bool,
    /// A file asked for before the project was read (Finder, Explorer); it opens in the main file's place.
    open_first: Option<PathBuf>,
    open_file: Option<PathBuf>,
    /// The tree's cursor: the row picked by a click or the arrow keys.
    selected: Option<PathBuf>,
    /// Open folders in the Files tree (all start closed).
    expanded: HashSet<PathBuf>,
    /// The Files pane's name filter (F16).
    filter: Entity<InputState>,
    tree_scroll: ScrollHandle,
    tab: SidebarTab,
    sidebar_open: bool,
    /// The sidebar | editor-and-PDF split, so the sidebar's width can be set (tests, the narrow sweep).
    panes: Entity<spectrum_ui::resizable::ResizableState>,
    /// The editor | PDF split, its width kept per project (2.8's layout `split`).
    split: Entity<spectrum_ui::resizable::ResizableState>,
    /// The editor-and-PDF / Tools-drawer vertical split, so Logs/Review can be dragged taller.
    tools_split: Entity<spectrum_ui::resizable::ResizableState>,
    /// The Outline docked at the sidebar's foot is expanded.
    outline_open: bool,
    /// A compile is running (Compile shows its progress ring).
    compiling: bool,
    /// A compile someone asked for has just worked: the task that takes the button's tick away.
    just_compiled: Option<Task<()>>,
    naming: Option<Naming>,
    watcher: Option<ProjectWatcher>,
    /// Reads the project, then follows the watcher; dropped with the view.
    load_task: Option<Task<()>>,
    /// The root as the watcher may spell it (`/private/var/…` for `/var/…`).
    real_root: Option<PathBuf>,

    /// The open text files, in tab order; `open_file` names the one showing.
    docs: Vec<OpenDoc>,
    /// Shown in the editor's place when the open file isn't text.
    preview: Option<Preview>,
    /// A jump waiting for its file to be read.
    pending_jump: Option<(PathBuf, Jump)>,
    /// The pending jump came from the PDF: its line is lit when it lands.
    flash_landing: bool,
    /// ⇧F12's list under the editor, while it is open.
    usages: Option<Vec<usages::Usage>>,
    /// The last "couldn't find it" a jump showed, so it isn't said twice running.
    jump_notice: Option<String>,
    /// The open file's headings, for the Outline.
    outline: Vec<OutlineItem>,
    outline_task: Task<()>,
    /// The files the open file pulls in, read for the Outline.
    outline_includes: Task<()>,
    /// A Typst document's heading numbers from its last compile, in order (2.8's `numberTypstOutline`).
    typst_numbers: Option<(PathBuf, Vec<String>)>,
    typst_numbers_task: Task<()>,

    view: ViewMode,
    tools_open: bool,
    /// The Tools panel's open tab.
    tools_tab: spectrum_theme::ToolsTab,
    /// Tools › Review and its run (session 7c).
    review: review::Review,
    /// Compile's menu is showing.
    compile_menu: bool,
    compile_menu_keys: compile_menu::MenuKeys,
    /// What the compile menu read from disk when it opened.
    menu_info: compile_settings::MenuInfo,
    /// How often the folder was scanned, for tests.
    #[cfg(test)]
    scans: usize,
    /// The folder is being scanned, and whether it must be again (`true`): it changed meanwhile.
    scanning: Option<bool>,
    menu_task: Task<()>,
    /// The project's own compile choices, as kept in its settings file.
    project_compile: serde_json::Map<String, serde_json::Value>,
    /// Only the open chapter (until the project closes).
    chapter_only: bool,
    /// Recompile all: the documents still to compile, last first.
    recompile_queue: Vec<PathBuf>,
    /// The syntax check before compiling and its question (LS7).
    syntax: syntax_check::SyntaxCheck,
    /// Logs' Download Biber, while it runs.
    biber_download: Option<Task<()>>,
    /// The Logs tab's filter and its open sections.
    log_filter: logs::LogFilter,
    raw_log: bool,
    /// Whether the Logs list shows interpreted error messages (true) or original TeX messages.
    log_interpreted: bool,
    log_lines: logs::LogLines,
    /// Finds the last compile's diagnostics' exact places.
    locate_task: Task<()>,
    /// The maths and figure previews.
    previews: preview::Previews,
    pdf: Entity<PdfPanel>,
    /// The document whose PDF shows, which SyncTeX's files are kept by.
    pdf_doc: Option<PathBuf>,

    /// The project's main file: what Compile builds.
    main_file: Option<PathBuf>,
    project_id: String,
    /// This computer's own files for the project (build folders, SyncTeX).
    cache_dir: PathBuf,
    settings: AppSettings,
    /// The app's compile defaults with the project's own choices over them.
    options: CompileDefaults,
    runner: Arc<Runner>,
    synctex: Option<Arc<SynctexStore>>,
    /// Counts compiles, so one that a newer compile stopped doesn't show its result.
    compile_id: u64,
    compile_task: Option<Task<()>>,
    auto_compile: Task<()>,
    /// Edited since the last compile began.
    edited: bool,
    /// The running compile's output and engine.
    live: Vec<String>,
    live_engine: Option<String>,
    /// What a step outside the engine is doing (a Biber download), for the status line.
    live_status: String,
    diagnostics: Vec<Diagnostic>,
    last_compile: Option<LastCompile>,
    /// The last compile's whole output (the Logs tab of session 3d shows it).
    log: String,
    servers: Vec<checks::Server>,
    servers_starting: bool,
    /// What the language requests need (project words, own words) and the ones in flight.
    lang: language::LanguageGlue,
    /// The title bar's Spectrum mark, drawn for the text colour it was made with.
    mark: Option<(gpui_kit::Hsla, Arc<gpui_kit::Image>)>,
    _subscriptions: Vec<Subscription>,
    /// The header's project switcher list, read when the workspace opens.
    switcher: Option<std::rc::Rc<crate::switcher::SwitcherData>>,
    /// The project is a working copy of this template (Edit template in the gallery).
    template_draft: Option<String>,
    /// Save as template… / Save as new template…, while open.
    save_template: Option<(Entity<crate::save_template::SaveTemplateView>, Subscription)>,
    /// Insert figure / Insert table, while open, and its subscription (session 2f).
    floats: Option<(Entity<crate::insert::FloatsPanel>, Subscription)>,
    /// Insert is showing. Closed, the panel is kept with what was typed into it until something is inserted.
    floats_open: bool,
    /// The Diagram Composer's windows, and the files Edit diagram is offered for.
    composers: composer::Composers,
    /// Packages being added after an insert.
    package_task: Task<()>,
    /// The Assistant panel and the edits it offers, made when first opened.
    assistant: Option<assistant::Assistant>,
    /// The agent workspace in the PDF's place, made when first opened (session 6e).
    agent: Option<agent::Agent>,
    agent_model: Option<std::sync::Arc<dyn spectrum_ai::agent::Model>>,
    assistant_source: Option<crate::assistant::Source>,
    /// The Project instructions sheet, while open (session 6g).
    instructions_sheet: Option<(
        Entity<crate::instructions::sheet::InstructionsSheet>,
        Subscription,
    )>,
    /// Research and the Reference Helper (session 7b).
    refs: references::Refs,
    /// The PDF pane's memory, documents, Live and Markdown preview (session 4c).
    extras: pdf_extras::PdfExtras,
    /// Document insights in the PDF's place (session 11d).
    insights: Option<insights::Insights>,
    /// Tools › GitHub, the sync banners and their sheets (session 8b).
    github: github::GitHubGlue,
    /// Tools › Versions and the compile's checkpoint (11g-3).
    checkpoints: checkpoints::CheckpointsGlue,
    /// Search's In text under the Files tree (F17/F18).
    text_search: text_search::TextSearch,
    /// Convert to Typst / LaTeX project…'s sheet (P29).
    convert: Option<(Entity<crate::convert::ConvertView>, Subscription)>,
    /// The project was just imported: offer to tidy it with the agent (IM11).
    import_offer: bool,
    jyutping: jyutping::Open,
    /// Files and folders being renamed, moved (with where to) or put in the Bin: until the tabs have
    /// followed, a save of one would bring the old file back, so it waits (`release`).
    held: Vec<(PathBuf, Option<PathBuf>)>,
    /// An open file changed on disk while it had unsaved changes here: which to keep.
    /// Files that changed on disk with unsaved text here, each asked about; the sheet shows the first.
    disk_ask: Vec<disk_change::DiskAsk>,
    /// Check grammar in the PDF's place, and the project's own language list (session 5d).
    grammar: Option<grammar::Grammar>,
    project_languages: Option<Vec<String>>,
    /// The to-dos, their tab and the PDF's notes (session 11c).
    todos: todos::Todos,
}

impl EventEmitter<WorkspaceEvent> for WorkspaceView {}

impl Focusable for WorkspaceView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// What opening a project reads before the first frame shows its files.
struct Opened {
    name: Option<String>,
    id: Option<String>,
    main_file: Option<String>,
    /// The main file's PDF from an earlier compile, beside it.
    pdf: Option<PathBuf>,
    settings: AppSettings,
    /// The project's own compile choices (`.spectrum/settings.json`).
    compile: Option<serde_json::Value>,
    real_root: Option<PathBuf>,
    tree: Result<Vec<TreeEntry>, UserNotice>,
    order: file_order::FileOrder,
    watcher: Option<(
        ProjectWatcher,
        std::sync::mpsc::Receiver<spectrum_core::watcher::FsEvent>,
    )>,
}

/// Moves other compilers' TeX working files into `.spectrum/tex-build` (`project::aux_dir`) when the setting is on (N7). Blocking;
/// never while a compile runs (the caller's part).
fn tidy_aux(root: &Path, settings_file: Option<&Path>) {
    let on = settings_file.is_none_or(|file| {
        spectrum_core::settings::load_app_settings(file).is_ok_and(|s| s.auto_tidy_aux_files)
    });
    if on && let Err(err) = project::sweep_external_aux(root) {
        tracing::warn!(%err, "can't tidy the project's TeX working files");
    }
}

fn open_project(root: &Path, settings_file: Option<&Path>) -> Opened {
    tidy_aux(root, settings_file);
    let meta = project::read_meta(root).ok().flatten();
    let tree = project::scan_tree(root).map_err(|e| e.notice());
    // one renamed or deleted outside the app is looked for again
    let stored = meta.as_ref().and_then(|m| m.main_file.clone());
    let stored = stored.filter(|main| root.join(main).is_file());
    let main_file = stored.or_else(|| {
        let ignore: [String; 0] = [];
        project::detect_main_file(root, &ignore).ok().flatten()
    });
    // 2.8's watch waited 300 ms
    let watcher = match ProjectWatcher::new(root, Duration::from_millis(300)) {
        Ok(w) => Some(w),
        Err(err) => {
            tracing::warn!(%err, "can't watch the project; the file list won't follow outside changes");
            None
        }
    };
    let pdf = main_file
        .as_ref()
        .map(|main| root.join(main).with_extension("pdf"))
        .filter(|pdf| pdf.is_file());
    let settings = settings_file
        .and_then(|file| spectrum_core::settings::load_app_settings(file).ok())
        .unwrap_or_default();
    let compile = spectrum_core::settings::read_project_settings(root)
        .ok()
        .and_then(|s| s.compile);
    Opened {
        id: meta
            .as_ref()
            .map(|m| m.id.clone())
            .filter(|id| !id.is_empty()),
        order: meta
            .as_ref()
            .map(|m| file_order::from_meta(&m.file_order))
            .unwrap_or_default(),
        name: meta.map(|m| m.name),
        pdf,
        settings,
        compile,
        real_root: std::fs::canonicalize(root).ok(),
        main_file,
        tree,
        watcher,
    }
}

impl WorkspaceView {
    /// The split kept as it's dragged, and a closed project's compile, agent and kept Typst stopped with it.
    fn layout_subscriptions(
        split: &Entity<spectrum_ui::resizable::ResizableState>,
        cx: &mut Context<Self>,
    ) -> [Subscription; 2] {
        [
            cx.subscribe(
                split,
                |this, _, _: &spectrum_ui::resizable::ResizablePanelEvent, cx| {
                    this.remember_view(cx);
                },
            ),
            cx.on_release(|this: &mut Self, cx| {
                this.runner.close();
                if let Some(agent) = this.agent() {
                    agent.update(cx, crate::agent::AgentPanel::leave);
                }
                spectrum_compile::stop_typst_watch(Some(&this.root));
            }),
        ]
    }

    /// The Files pane's filter input (F16) and the re-render each change of its text asks for.
    fn filter_input(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<InputState>, Subscription) {
        let placeholder = tr(cx, K::FilterFiles);
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let sub = cx.subscribe_in(&filter, window, Self::filter_changed);
        (filter, sub)
    }

    /// A change of the Files pane's filter text: the rows are filtered as it is typed, and the text is
    /// searched at a pause in the typing (F17).
    fn filter_changed(
        this: &mut Self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::Change = event {
            this.search_text(std::time::Duration::from_millis(250), window, cx);
            cx.notify();
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one field per line, in the view's order"
    )]
    pub fn new(root: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let expanded = cx
            .try_global::<ExpandedFolders>()
            .and_then(|m| m.0.get(&root).cloned())
            .unwrap_or_default();
        let pdf = cx.new(|cx| PdfPanel::new(window, cx));
        let split = cx.new(|_| spectrum_ui::resizable::ResizableState::default());
        let [kept_split, released] = Self::layout_subscriptions(&split, cx);
        let (filter, filter_sub) = Self::filter_input(window, cx);
        let subscriptions = vec![
            kept_split,
            released,
            filter_sub,
            cx.subscribe_in(
                &pdf,
                window,
                |this, _, event: &PdfPanelEvent, window, cx| match event {
                    PdfPanelEvent::DoubleClicked { page, x, y } => {
                        this.jump_from_pdf(*page, *x, *y, window, cx);
                    }
                    PdfPanelEvent::Loaded { pages } => tracing::info!(pages, "PDF loaded"),
                    PdfPanelEvent::Failed(err) => tracing::warn!(%err, "the PDF didn't load"),
                    other => this.on_pdf_event(other, window, cx),
                },
            ),
            cx.observe_global::<SpectrumTheme>(Self::colour_pages),
        ];
        // until the project's own id is read: a folder that was never a project keeps this one
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        root.hash(&mut hasher);
        let project_id = format!("folder-{:016x}", hasher.finish());
        let cache_dir = Self::cache_dir(&root, &project_id, cx);
        let todos = todos::Todos::new(&root, window, cx);
        let mut this = Self {
            real_root: None,
            docs: Vec::new(),
            preview: None,
            pending_jump: None,
            flash_landing: false,
            usages: None,
            jump_notice: None,
            outline: Vec::new(),
            outline_task: Task::ready(()),
            outline_includes: Task::ready(()),
            typst_numbers: None,
            typst_numbers_task: Task::ready(()),
            view: ViewMode::default(),
            tools_open: false,
            tools_tab: spectrum_theme::ToolsTab::Logs,
            review: review::Review::default(),
            compile_menu: false,
            compile_menu_keys: compile_menu::MenuKeys::new(cx),
            menu_info: compile_settings::MenuInfo::default(),
            #[cfg(test)]
            scans: 0,
            scanning: None,
            menu_task: Task::ready(()),
            project_compile: serde_json::Map::new(),
            chapter_only: false,
            recompile_queue: Vec::new(),
            syntax: syntax_check::SyntaxCheck::default(),
            biber_download: None,
            log_filter: logs::LogFilter::All,
            raw_log: false,
            log_interpreted: true,
            log_lines: logs::LogLines::default(),
            locate_task: Task::ready(()),
            previews: preview::Previews::default(),
            pdf,
            pdf_doc: None,
            main_file: None,
            project_id,
            cache_dir,
            settings: AppSettings::default(),
            options: CompileDefaults::default(),
            runner: compile::new_runner(cx),
            synctex: None,
            compile_id: 0,
            compile_task: None,
            auto_compile: Task::ready(()),
            edited: false,
            live: Vec::new(),
            live_engine: None,
            live_status: String::new(),
            diagnostics: Vec::new(),
            last_compile: None,
            log: String::new(),
            servers: Vec::new(),
            servers_starting: false,
            lang: language::LanguageGlue::default(),
            mark: None,
            _subscriptions: subscriptions,
            focus_handle,
            tree_focus: cx.focus_handle().tab_index(0).tab_stop(true),
            root,
            name,
            items: Vec::new(),
            file_order: file_order::FileOrder::new(),
            tree_drop: None,
            loaded: false,
            open_first: None,
            open_file: None,
            selected: None,
            expanded,
            filter,
            tree_scroll: ScrollHandle::new(),
            tab: SidebarTab::Files,
            sidebar_open: true,
            panes: cx.new(|_| spectrum_ui::resizable::ResizableState::default()),
            split,
            tools_split: cx.new(|_| spectrum_ui::resizable::ResizableState::default()),
            outline_open: true,
            compiling: false,
            just_compiled: None,
            naming: None,
            watcher: None,
            load_task: None,
            switcher: None,
            template_draft: None,
            save_template: None,
            floats: None,
            floats_open: false,
            composers: composer::Composers::default(),
            package_task: Task::ready(()),
            assistant: None,
            agent: None,
            agent_model: None,
            assistant_source: None,
            instructions_sheet: None,
            refs: references::Refs::default(),
            extras: pdf_extras::PdfExtras::default(),
            insights: None,
            github: github::GitHubGlue::default(),
            checkpoints: checkpoints::CheckpointsGlue::default(),
            text_search: text_search::TextSearch::default(),
            convert: None,
            import_offer: false,
            jyutping: None,
            held: Vec::new(),
            disk_ask: Vec::new(),
            grammar: None,
            project_languages: None,
            todos,
        };
        this.import_offer = import_offer::take(&this.root, cx);
        this.load(window, cx);
        this.load_switcher(cx);
        this
    }

    fn load_switcher(&self, cx: &mut Context<Self>) {
        let Some(paths) = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()) else {
            return;
        };
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let (data, draft) = cx
                .background_executor()
                .spawn(async move {
                    let draft = project::read_meta(&root)
                        .ok()
                        .flatten()
                        .and_then(|m| m.template_draft);
                    (crate::switcher::SwitcherData::load(&paths, &root), draft)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.template_draft = draft;
                this.switcher = Some(std::rc::Rc::new(data));
                cx.notify();
            });
        })
        .detach();
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Marks a compile as running or finished; Compile shows a progress ring while it runs.
    pub fn set_compiling(&mut self, compiling: bool, cx: &mut Context<Self>) {
        self.compiling = compiling;
        cx.notify();
    }

    /// Settings changed (the Settings window): what the workspace reads from them applies now; the
    /// checks run again when what they check changed.
    pub fn use_settings(
        &mut self,
        settings: AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let checks = |s: &AppSettings| {
            (
                s.spell_check,
                s.languages.clone(),
                s.english_grammar,
                s.grammar_style,
                s.oxford_comma,
            )
        };
        let recheck = checks(&self.settings) != checks(&settings);
        if self.settings.interpret_log_errors != settings.interpret_log_errors {
            self.log_interpreted = settings.interpret_log_errors;
            self.list_logs();
        }
        self.settings = settings;
        self.composers_use_settings(cx);
        self.todo_settings(cx);
        self.colour_pages(cx);
        if recheck {
            self.recheck_with_new_words(window, cx);
        }
        // Settings may have given the project its own language list (session 5d)
        self.load_project_languages(window, cx);
        cx.notify();
    }

    /// The PDF's pages in Settings' colour for the theme showing (light or dark).
    /// The paper the PDF pane shows: the page colour Settings give for the light or dark look.
    pub(super) fn paper(&self, cx: &App) -> PageColour {
        if cx.global::<SpectrumTheme>().is_dark() {
            PageColour::from(self.settings.pdf_page_dark)
        } else if self.compiles_with_page_colour() {
            // the colour is in the PDF itself: tinting it again would double it
            PageColour::White
        } else {
            PageColour::from(self.settings.pdf_page_light)
        }
    }

    pub(super) fn colour_pages(&mut self, cx: &mut Context<Self>) {
        let colour = self.paper(cx);
        self.pdf
            .update(cx, |pdf, cx| pdf.set_page_colour(colour, cx));
    }

    fn cache_dir(root: &Path, id: &str, cx: &App) -> PathBuf {
        cx.try_global::<crate::shell::Paths>().map_or_else(
            || root.join(".spectrum").join("cache"),
            |paths| paths.0.project_cache_dir(id),
        )
    }

    pub fn view_mode(&self) -> ViewMode {
        self.view
    }

    /// Editor only, editor and PDF, or PDF only.
    pub fn set_view_mode(&mut self, view: ViewMode, window: &mut Window, cx: &mut Context<Self>) {
        self.view = view;
        if view == ViewMode::Editor {
            // nothing shows them: their GPU textures go until the pane is back
            self.pdf.update(cx, PdfPanel::release_textures);
        } else if view == ViewMode::Pdf {
            let focus = self.pdf.focus_handle(cx);
            focus.focus(window, cx);
        }
        cx.notify();
    }

    pub fn tools_open(&self) -> bool {
        self.tools_open
    }

    /// Shows or hides the Tools panel under the editor and the PDF.
    pub fn set_tools_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.tools_open = open;
        cx.notify();
    }

    /// The PDF pane.
    pub fn pdf(&self) -> &Entity<PdfPanel> {
        &self.pdf
    }

    /// The open file's headings, as the Outline lists them.
    pub fn outline(&self) -> &[OutlineItem] {
        &self.outline
    }

    /// The open file changed: its headings are read again (after `pause`, while typing).
    fn refresh_outline_after(
        &mut self,
        pause: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.outline_task = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let _ = this.update(cx, |this, cx| {
                this.outline = this
                    .active()
                    .and_then(|doc| {
                        let state = doc.document.read(cx);
                        state.syntax().map(|syntax| syntax.outline(state.buffer()))
                    })
                    .unwrap_or_default();
                this.whole_outline(cx);
                this.outline_from_server(cx);
                cx.notify();
            });
        });
    }

    fn refresh_outline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_outline_after(Duration::from_millis(250), window, cx);
    }

    /// Another file shows in the editor's place (or none).
    fn active_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_open_file(window, cx);
        self.outline.clear();
        self.refresh_outline_after(Duration::ZERO, window, cx);
        cx.notify();
    }

    pub fn project_name(&self) -> &str {
        &self.name
    }

    /// The settings file the aux sweep reads, when the shell has set the app's folders.
    fn settings_file(cx: &App) -> Option<PathBuf> {
        cx.try_global::<crate::shell::Paths>()
            .map(|p| p.0.settings_file())
    }

    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let settings = Self::settings_file(cx);
        let task = cx.spawn_in(window, async move |this, cx| {
            let opened = cx
                .background_executor()
                .spawn(async move { open_project(&root, settings.as_deref()) })
                .await;
            let events = this
                .update_in(cx, |this, window, cx| this.opened(opened, window, cx))
                .ok()
                .flatten();
            // ponytail: every change rescans the whole tree (a few ms for a thesis); patch the list per
            // event if projects with tens of thousands of files show up
            if let Some(events) = events {
                use futures::StreamExt as _;
                let mut events = events;
                while let Some(event) = events.next().await {
                    let seen = this.update_in(cx, |this, window, cx| {
                        this.on_fs_event(&event, window, cx);
                        this.refresh(window, cx);
                    });
                    if seen.is_err() {
                        break;
                    }
                }
            }
        });
        self.load_task = Some(task);
    }

    fn opened(
        &mut self,
        opened: Opened,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<futures::channel::mpsc::UnboundedReceiver<FsEvent>> {
        if let Some(name) = opened.name {
            self.name = name;
        }
        if let Some(id) = opened.id {
            self.cache_dir = Self::cache_dir(&self.root, &id, cx);
            self.project_id = id;
        }
        self.real_root = opened.real_root;
        self.options =
            compile::compile_options(&opened.settings.compile_defaults, opened.compile.as_ref());
        self.project_compile = opened
            .compile
            .as_ref()
            .and_then(serde_json::Value::as_object)
            .cloned()
            .unwrap_or_default();
        // ponytail: Windows' ANSI code page isn't read yet, so a SyncTeX file naming a path in
        // it (non-UTF-8 TeX on a non-ASCII path) gives no jump; pass GetACP() when core has it
        self.synctex = Some(Arc::new(SynctexStore::new(
            self.root.clone(),
            self.cache_dir.join("synctex"),
            None,
        )));
        self.settings = opened.settings;
        self.colour_pages(cx);
        self.main_file = opened.main_file.map(PathBuf::from);
        self.todo_settings(cx);
        self.read_view_memory(window, cx);
        self.set_tree(opened.tree.map(|t| (t, opened.order)), window, cx);
        let asked = self.open_first.take();
        let asked = asked.filter(|rel| self.items.iter().any(|i| &i.rel == rel && !i.is_dir()));
        if let Some(first) = asked.or_else(|| self.main_file.clone()) {
            self.open(&first, window, cx);
        }
        if let Some(main) = self.main_file.clone() {
            // the PDF of an earlier compile shows until the next one
            if let Some(pdf) = opened.pdf {
                self.pdf_doc = Some(main);
                self.pdf.update(cx, |panel, cx| panel.open(pdf, cx));
            }
        }
        // the engines are looked for now, so the first compile doesn't wait for them
        drop(compile::toolchain(cx));
        self.start_servers(window, cx);
        self.github_opened(window, cx);
        let (watcher, rx) = opened.watcher?;
        self.watcher = Some(watcher);
        // the watcher's channel blocks, so a plain thread waits on it and wakes the UI; it ends when
        // the watcher (and so its sender) is dropped with this view
        let (tx, events) = futures::channel::mpsc::unbounded();
        let spawned = std::thread::Builder::new()
            .name("spectrum-watch".into())
            .spawn(move || {
                while let Ok(event) = rx.recv() {
                    if tx.unbounded_send(event).is_err() {
                        break;
                    }
                }
            });
        if let Err(err) = spawned {
            tracing::warn!(%err, "can't start the file watch thread");
            return None;
        }
        Some(events)
    }

    fn set_tree(
        &mut self,
        tree: Result<(Vec<TreeEntry>, file_order::FileOrder), UserNotice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match tree {
            Ok((entries, order)) => {
                self.items = file_items(&entries, &order);
                self.file_order = order;
                self.loaded = true;
                self.note_conflicts();
                self.scan_todos(cx);
                self.read_documents(window, cx);
                self.find_diagrams(cx);
                let exists = |p: &Option<PathBuf>| {
                    p.as_ref()
                        .is_none_or(|p| self.items.iter().any(|i| &i.rel == p))
                };
                // an open file that went stays in its tab, marked deleted
                let open_tab = self
                    .open_file
                    .as_ref()
                    .is_some_and(|f| self.doc_index(f).is_some());
                if !exists(&self.open_file) && !open_tab {
                    self.open_file = None;
                    self.preview = None;
                }
                if !exists(&self.selected) {
                    self.selected = None;
                }
            }
            Err(notice) => show_notice(window, cx, &notice, Tone::Error),
        }
        cx.notify();
    }

    /// Rescans the folder off the UI thread (and reads the to-dos again: a pull may have brought others).
    /// One scan at a time: what is asked during one is answered by a single scan after it, so a pull of a
    /// thousand files takes a few and an older tree never replaces a newer one.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(again) = &mut self.scanning {
            *again = true;
            return;
        }
        self.scanning = Some(false);
        self.todos.store.update(cx, crate::todos::TodoStore::load);
        #[cfg(test)]
        {
            self.scans += 1;
        }
        let root = self.root.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            let tree = cx
                .background_executor()
                .spawn(async move {
                    let tree = project::scan_tree(&root).map_err(|e| e.notice())?;
                    Ok((tree, file_order::read(&root)))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let again = this.scanning.take() == Some(true);
                this.set_tree(tree, window, cx);
                if again {
                    this.refresh(window, cx);
                }
            });
        });
        task.detach();
    }

    /// Whether `rel` is an open folder in the Files tree.
    pub fn is_expanded(&self, rel: &Path) -> bool {
        self.expanded.contains(rel)
    }

    /// Opens or closes a folder in the Files tree.
    pub fn set_expanded(&mut self, rel: &Path, open: bool, cx: &mut Context<Self>) {
        let changed = if open {
            self.expanded.insert(rel.to_path_buf())
        } else {
            // the cursor doesn't stay on a row that is now hidden
            if self
                .selected
                .as_ref()
                .is_some_and(|s| s != rel && s.starts_with(rel))
            {
                self.selected = Some(rel.to_path_buf());
            }
            self.expanded.remove(rel)
        };
        if changed {
            self.remember_expanded(cx);
            cx.notify();
        }
    }

    /// Set as main file: Compile builds this document from now on, and the project's `project.json`
    /// remembers the choice (`mainFile`), as 2.8's project page does.
    pub fn set_main_file(&mut self, rel: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if !files::is_main_document(rel) {
            return;
        }
        self.main_file = Some(rel.to_path_buf());
        self.setup_of_new_main(cx);
        cx.notify();
        let root = self.root.clone();
        let stored = compile::slashed(rel);
        let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
        let task = cx.spawn_in(window, async move |this, cx| {
            let saved = cx
                .background_executor()
                .spawn(async move {
                    let Some(paths) = paths else {
                        return Ok(());
                    };
                    spectrum_core::project::update_meta(&paths.registry_file(), &root, |m| {
                        m.main_file = Some(stored);
                    })
                    .map(|_| ())
                    .map_err(|e| e.notice())
                })
                .await;
            let _ = this.update_in(cx, |_, window, cx| {
                if let Err(notice) = saved {
                    show_notice(window, cx, &notice, Tone::Error);
                }
                cx.notify();
            });
        });
        task.detach();
    }

    /// Save checkpoint: writes the open files, then saves a manual checkpoint of the project (2.8's
    /// Save checkpoint, also ⇧⌘S), unlabelled; see `save_checkpoint_as`.
    pub fn save_checkpoint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_checkpoint_as(String::new(), window, cx);
    }

    /// Save as template… (the project menu, P30) and a working copy's Save as new template… (T4):
    /// saves the open files, then the sheet Home uses. A working copy's starts as "‹its name› copy"
    /// in its template's section, and carries on as the new template's working copy.
    pub fn begin_save_as_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::save_template::{SaveTemplateEvent, SaveTemplateView};
        let Some(paths) = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()) else {
            return;
        };
        let saved = self.save_all(window, cx);
        let draft = self.template_draft.clone();
        let name = match draft {
            Some(_) => tr_fill(cx, K::NameCopy, &[("name", &self.name)]),
            None => self.name.clone(),
        };
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            saved.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let view = cx.new(|cx| {
                    SaveTemplateView::new(paths, root, &name, draft.as_deref(), window, cx)
                });
                let sub = cx.subscribe_in(
                    &view,
                    window,
                    |this, _, event: &SaveTemplateEvent, _, cx| {
                        // a working copy is now the new template's
                        if let SaveTemplateEvent::Saved(t) = event
                            && this.template_draft.is_some()
                        {
                            this.name.clone_from(&t.label);
                            this.template_draft = Some(t.id.clone());
                        }
                        this.save_template = None;
                        cx.notify();
                    },
                );
                this.save_template = Some((view, sub));
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_template_view(&self) -> Option<&Entity<crate::save_template::SaveTemplateView>> {
        self.save_template.as_ref().map(|(v, _)| v)
    }

    /// Opens the folders holding `rel`.
    fn reveal(&mut self, rel: &Path, cx: &mut Context<Self>) {
        let before = self.expanded.len();
        self.expanded.extend(ancestors(rel));
        if self.expanded.len() != before {
            self.remember_expanded(cx);
        }
    }

    fn remember_expanded(&self, cx: &mut Context<Self>) {
        cx.default_global::<ExpandedFolders>()
            .0
            .insert(self.root.clone(), self.expanded.clone());
    }

    /// The paths of the rows the Files tree shows, top to bottom.
    pub fn visible_rows(&self, cx: &App) -> Vec<PathBuf> {
        files::filter_visible(&self.items, &self.expanded, &self.filter.read(cx).value())
            .into_iter()
            .map(|ix| self.items[ix].rel.clone())
            .collect()
    }

    /// The tree's cursor.
    pub fn selected(&self) -> Option<&Path> {
        self.selected.as_deref()
    }

    /// The file open in the editor slot.
    pub fn open_file(&self) -> Option<&Path> {
        self.open_file.as_deref()
    }

    /// Arrows, Home, End and Enter on the Files tree (2.8's keys).
    fn on_tree_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if self.naming.is_some() || k.modifiers.modified() {
            return;
        }
        let Some(key) = TreeKey::from_key(&k.key) else {
            return;
        };
        cx.stop_propagation();
        let Some(step) = tree_key(
            &self.items,
            &self.expanded,
            &self.filter.read(cx).value(),
            self.selected.as_deref(),
            key,
        ) else {
            return;
        };
        match step {
            TreeMove::Select(rel) => {
                if let Some(row) = self.visible_rows(cx).iter().position(|r| *r == rel) {
                    self.tree_scroll.scroll_to_item(row);
                }
                self.selected = Some(rel);
                cx.notify();
            }
            TreeMove::Expand(rel) => self.set_expanded(&rel, true, cx),
            TreeMove::Collapse(rel) => self.set_expanded(&rel, false, cx),
            TreeMove::Open(rel) => self.open(&rel, window, cx),
        }
    }

    /// Quick Open's list: every file, by its `/`-separated path, with its line icon.
    /// Quick Open's places: the project's files, then the open document's outline headings
    /// (2.8's Go to a file or heading). A heading's place is its file and line.
    pub fn quick_open_items(
        &self,
        theme: &SpectrumTheme,
        locale: spectrum_i18n::Locale,
    ) -> (Vec<(PathBuf, Option<usize>)>, Vec<PaletteItem>) {
        let files = self.items.iter().filter(|i| !i.is_dir()).map(|i| {
            let detail = match i.kind {
                FileKind::Source => K::KindSource,
                FileKind::Bibliography => K::KindBibliography,
                FileKind::Diagram => K::KindDiagram,
                FileKind::Image => K::KindImage,
                FileKind::Other | FileKind::Folder => K::KindFile,
            }
            .text(locale);
            let path = i
                .rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            (
                (i.rel.clone(), None),
                PaletteItem {
                    label: path.into(),
                    detail: detail.into(),
                    shortcut: None,
                    icon: Some(sidebar::glyph(theme, i, false)),
                },
            )
        });
        let open = self.active().map(|d| d.rel.clone());
        let headings = self
            .outline
            .iter()
            .filter(|o| o.kind == spectrum_editor::OutlineKind::Heading)
            .filter_map(|o| {
                let file = o.file.clone().or_else(|| open.clone())?;
                let name = file.file_name()?.to_string_lossy().into_owned();
                Some((
                    (file, Some(o.line)),
                    PaletteItem {
                        label: o.title.clone().into(),
                        detail: K::HeadingAt
                            .fill(locale, &[("file", &name), ("line", &(o.line + 1))])
                            .into(),
                        shortcut: None,
                        icon: Some((
                            spectrum_ui::SpectrumIcon::Outline.into(),
                            theme.text_tertiary,
                        )),
                    },
                ))
            });
        files.chain(headings).unzip()
    }

    /// Opens a Quick Open place: a file, or a heading's line in its file.
    pub fn go_to_place(
        &mut self,
        (rel, line): &(PathBuf, Option<usize>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match line {
            Some(line) => self.jump_to(rel, jump::Jump::Line(*line), window, cx),
            None => self.open(rel, window, cx),
        }
    }

    fn selected_item(&self) -> Option<&FileItem> {
        let sel = self.selected.as_ref()?;
        self.items.iter().find(|i| &i.rel == sel)
    }

    fn begin_naming(&mut self, what: NameFor, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_open = true;
        self.tab = SidebarTab::Files;
        let (text, placeholder) = match &what {
            NameFor::NewFile => (String::new(), tr(cx, K::FileNamePlaceholder)),
            NameFor::NewFolder => (String::new(), tr(cx, K::FolderNamePlaceholder)),
            NameFor::Rename(rel) => (
                rel.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                tr(cx, K::NewNamePlaceholder),
            ),
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(text)
        });
        input.update(cx, |i, cx| i.focus(window, cx));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    let name = input.read(cx).value().to_string();
                    this.finish_naming(&name, window, cx);
                }
                InputEvent::Blur => this.cancel_naming(window, cx),
                _ => {}
            },
        );
        self.naming = Some(Naming {
            what,
            input,
            _subscription: sub,
        });
        cx.notify();
    }

    fn cancel_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.naming.take().is_some() {
            self.tree_focus.focus(window, cx);
            cx.notify();
        }
    }

    fn finish_naming(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.naming.take() else {
            return;
        };
        self.tree_focus.focus(window, cx);
        cx.notify();
        let name = name.trim().to_owned();
        if name.is_empty() {
            return;
        }
        let new_file = match naming.what {
            NameFor::NewFile => true,
            NameFor::NewFolder => false,
            NameFor::Rename(from) => {
                let to = from.with_file_name(&name);
                if from != to {
                    self.move_path(from, to, None, window, cx);
                }
                return;
            }
        };
        let near = self.selected_item().map(|i| (i.rel.clone(), i.is_dir()));
        let root = self.root.clone();
        let target = file_ops::sibling_path(near.as_ref().map(|(p, d)| (p.as_path(), *d)), &name);
        let task = cx.spawn_in(window, async move |this, cx| {
            let job_target = target.clone();
            let done = cx
                .background_executor()
                .spawn(async move {
                    if new_file {
                        file_ops::create_file(&root, &job_target)
                    } else {
                        file_ops::create_folder(&root, &job_target)
                    }
                    .map(|_| ())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match done {
                Ok(()) => {
                    if new_file {
                        this.show_file(&target, window, cx);
                    }
                    this.reveal(&target, cx);
                    this.selected = Some(target);
                    this.refresh(window, cx);
                }
                Err(notice) => show_notice(window, cx, &notice, Tone::Error),
            });
        });
        task.detach();
    }

    fn move_selected_to_bin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        let entity = cx.entity().downgrade();
        let name = item.label.clone();
        let message = tr(
            cx,
            if item.is_dir() {
                per_os(K::FolderToBin, K::FolderToRecycleBin)
            } else {
                per_os(K::PutBackFromBinLater, K::PutBackFromRecycleBinLater)
            },
        );
        let title = tr_fill(
            cx,
            per_os(K::MoveToBinAsk, K::MoveToRecycleBinAsk),
            &[("name", &name)],
        );
        let button = tr(cx, per_os(K::MoveToBinButton, K::MoveToRecycleBinButton));
        spectrum_ui::confirm(
            window,
            cx,
            title,
            message.into(),
            button.into(),
            move |window, cx| {
                let _ = entity.update(cx, |this, cx| this.bin(item.rel.clone(), window, cx));
            },
        );
    }

    fn bin(&mut self, rel: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        // what goes to the Bin, and what Undo brings back, has the last typing
        let saved = self.save_all(window, cx);
        self.held.push((rel.clone(), None));
        let task = cx.spawn_in(window, async move |this, cx| {
            saved.await;
            let job = rel.clone();
            let done = cx
                .background_executor()
                .spawn(async move { file_ops::move_to_bin_with_undo(&root, &job) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let shown = rel
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                this.held.retain(|(held, _)| *held != rel);
                if done.is_err() {
                    // still here: what was typed meanwhile is saved
                    this.save_all(window, cx).detach();
                }
                match done {
                    Ok(binned) => {
                        // its tab (and those of files inside a folder) goes with it
                        while let Some(ix) = this.docs.iter().position(|d| d.rel.starts_with(&rel))
                        {
                            this.drop_doc(ix, window, cx);
                        }
                        this.refresh(window, cx);
                        if binned.can_undo() {
                            let entity = cx.entity().downgrade();
                            // Undo is a Fn: the copy is taken out of here on its one click
                            let binned = RefCell::new(Some(binned));
                            let message = tr_fill(
                                cx,
                                per_os(K::MovedToBin, K::MovedToRecycleBin),
                                &[("name", &shown)],
                            );
                            show_undo(window, cx, message, move |window, cx| {
                                let Some(binned) = binned.borrow_mut().take() else {
                                    return;
                                };
                                let _ = entity.update(cx, |_, cx| {
                                    Self::restore_binned(binned, window, cx);
                                });
                            });
                        } else if binned.moved_to_bin() {
                            // the disk wouldn't hold a copy for Undo, but the item is in the Bin
                            let notice = UserNotice::new(
                                tr_fill(
                                    cx,
                                    per_os(K::MovedToBin, K::MovedToRecycleBin),
                                    &[("name", &shown)],
                                ),
                                "",
                            );
                            show_notice(window, cx, &notice, Tone::Success);
                        } else {
                            // a link goes for good: only the link is lost
                            let notice =
                                UserNotice::new(tr_fill(cx, K::Deleted, &[("name", &shown)]), "");
                            show_notice(window, cx, &notice, Tone::Success);
                        }
                    }
                    Err(failure) if failure.no_bin => {
                        this.offer_permanent_delete(
                            rel.clone(),
                            shown,
                            &failure.notice,
                            window,
                            cx,
                        );
                    }
                    Err(failure) => show_notice(window, cx, &failure.notice, Tone::Error),
                }
            });
        });
        task.detach();
    }

    /// The Bin refused the item (no Bin on that volume, or the Trash tools are unavailable): the
    /// user chooses whether to delete it for good, with the reason in the question.
    fn offer_permanent_delete(
        &mut self,
        rel: PathBuf,
        shown: String,
        failure: &UserNotice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entity = cx.entity().downgrade();
        let root = self.root.clone();
        let title = tr_fill(cx, K::DeletePermanentlyAsk, &[("name", &shown)]);
        let detail = tr_fill(
            cx,
            per_os(K::CantBinDeleteDetail, K::CantRecycleDeleteDetail),
            &[("reason", &failure.detail)],
        );
        let button = tr(cx, K::DeletePermanently);
        confirm(
            window,
            cx,
            title,
            detail,
            button.into(),
            move |window, cx| {
                let _ = entity.update(cx, |_, cx| {
                    Self::delete_for_good(rel.clone(), shown.clone(), root.clone(), window, cx);
                });
            },
        );
    }

    fn delete_for_good(
        rel: PathBuf,
        shown: String,
        root: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let task = cx.spawn_in(window, async move |this, cx| {
            let job = rel.clone();
            let done = cx
                .background_executor()
                .spawn(async move { file_ops::delete_permanently(&root, &job) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match done {
                Ok(()) => {
                    while let Some(ix) = this.docs.iter().position(|d| d.rel.starts_with(&rel)) {
                        this.drop_doc(ix, window, cx);
                    }
                    this.refresh(window, cx);
                    let notice = UserNotice::new(tr_fill(cx, K::Deleted, &[("name", &shown)]), "");
                    show_notice(window, cx, &notice, Tone::Success);
                }
                Err(notice) => show_notice(window, cx, &notice, Tone::Error),
            });
        });
        task.detach();
    }

    /// The toast's Undo: puts the copy back where the file was, then shows the tree again.
    fn restore_binned(binned: file_ops::Binned, window: &mut Window, cx: &mut Context<Self>) {
        let task = cx.spawn_in(window, async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { binned.restore() })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match done {
                Ok(rel) => {
                    let shown = rel
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    this.selected = Some(rel.clone());
                    this.reveal(&rel, cx);
                    this.refresh(window, cx);
                    let notice = UserNotice::new(tr_fill(cx, K::PutBack, &[("name", &shown)]), "");
                    show_notice(window, cx, &notice, Tone::Success);
                }
                Err(notice) => show_notice(window, cx, &notice, Tone::Error),
            });
        });
        task.detach();
    }

    /// Sets the sidebar's width (kept between 200 and 440 px), as a drag of its edge would.
    pub fn set_sidebar_width(&mut self, width: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.panes.update(cx, |p, cx| {
            p.resize_panel(0, gpui_kit::px(width), window, cx);
        });
    }

    fn on_toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }

    fn on_new_file(&mut self, _: &NewFile, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_naming(NameFor::NewFile, window, cx);
    }

    fn on_new_folder(&mut self, _: &NewFolder, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_naming(NameFor::NewFolder, window, cx);
    }

    fn on_rename(&mut self, _: &RenameFile, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.selected_item() {
            let rel = item.rel.clone();
            self.begin_naming(NameFor::Rename(rel), window, cx);
        }
    }

    fn on_bin(&mut self, _: &MoveFileToBin, window: &mut Window, cx: &mut Context<Self>) {
        self.move_selected_to_bin(window, cx);
    }

    /// Refresh asked for: tidies the TeX working files (unless a compile runs), then rescans.
    fn on_refresh(&mut self, _: &RefreshFiles, window: &mut Window, cx: &mut Context<Self>) {
        if self.compiling {
            self.refresh(window, cx);
            return;
        }
        let root = self.root.clone();
        let settings = Self::settings_file(cx);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .spawn(async move { tidy_aux(&root, settings.as_deref()) })
                .await;
            let _ = this.update_in(cx, WorkspaceView::refresh);
        })
        .detach();
    }
}
