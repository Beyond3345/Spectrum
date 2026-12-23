//! Compile: the project's main file through `spectrum-compile`'s runner on the Tokio runtime,
//! with the engine the project (or the app's defaults) names. A new compile stops the one
//! running; its output streams into the PDF's place when Settings ask for it; the PDF reloads
//! in the pane and the log's diagnostics go to the editors and the Logs list.

use super::marks::{Owner, compile_squiggles};
use super::{ViewMode, WorkspaceView};
use crate::runtime::spawn_tokio;
use crate::shell::Paths;
use futures::FutureExt as _;
use futures::future::Shared;
use gpui_kit::{App, AppContext as _, AsyncApp, Context, Global, Task, WeakEntity, Window};
use spectrum_compile::{
    BibTool, CompileEvent, CompileOutcome, CompileRequest, CompileStatus, Diagnostic,
    EngineManifest, Engines, LatexEngine, MarkdownEngine, Runner, Severity, Toolchain, Trust,
    bundled_dir, system_search_path, tectonic_online, warm_up_tectonic, with_tex_folder,
};
use spectrum_core::settings::{self, CompileDefaults, CompileEngine, LiveOutput};
use spectrum_core::{AppPaths, UserNotice};
use spectrum_i18n::shell::Key as K;
use spectrum_ui::{Tone, show_notice, tr, tr_fill};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

/// The open projects' runners, for quitting: a window being updated can't be asked for its workspace.
#[derive(Default)]
struct Runners(Vec<Weak<Runner>>);

impl Global for Runners {}

/// A project's own runner.
pub(super) fn new_runner(cx: &mut App) -> Arc<Runner> {
    let runner = Arc::new(Runner::new());
    let all = &mut cx.default_global::<Runners>().0;
    all.retain(|r| r.strong_count() > 0);
    all.push(Arc::downgrade(&runner));
    runner
}

/// The app is quitting: every project's compile is cancelled and none starts after. The runners, to wait for.
pub(crate) fn close_all(cx: &mut App) -> Vec<Arc<Runner>> {
    let all = std::mem::take(&mut cx.default_global::<Runners>().0);
    let open: Vec<_> = all.iter().filter_map(Weak::upgrade).collect();
    for runner in &open {
        runner.close();
    }
    open
}

/// Lines of live output kept for the PDF's place.
const LIVE_LINES: usize = 400;

/// Files' texts, read once (`None`: couldn't be).
type Sources = std::collections::HashMap<PathBuf, Option<String>>;

fn source_text<'a>(rel: &Path, cache: &'a mut Sources, root: &Path) -> Option<&'a str> {
    cache
        .entry(rel.to_path_buf())
        .or_insert_with(|| std::fs::read_to_string(root.join(rel)).ok())
        .as_deref()
}

fn scan_missing_char(
    files: &[PathBuf],
    ch: char,
    cache: &mut Sources,
    root: &Path,
) -> Vec<(PathBuf, u32, u32, String)> {
    let mut found = Vec::new();
    for rel in files {
        let Some(text) = source_text(rel, cache, root) else {
            continue;
        };
        let lines: Vec<&str> = text
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .collect();
        for (line_num, col_num, byte_range) in spectrum_compile::find_char_occurrences(text, ch) {
            let line_text = lines
                .get((line_num as usize).saturating_sub(1))
                .copied()
                .unwrap_or("");
            let snippet = spectrum_compile::format_char_context(line_text, byte_range, ch);
            found.push((rel.clone(), line_num, col_num, snippet));
        }
    }
    found
}

/// Fills in exact file, line, column, and readable context snippets for diagnostics when TeX
/// omitted them (especially `Missing character:` warnings) or only reported the line number.
fn locate(
    mut diagnostics: Vec<Diagnostic>,
    mut cache: Sources,
    scan_files: &[PathBuf],
    root: &Path,
) -> Vec<Diagnostic> {
    use std::collections::HashMap;

    // Pass 1: locate `Missing character:` warnings that have no file or line.
    let mut project_hits: HashMap<char, Vec<(PathBuf, u32, u32, String)>> = HashMap::new();
    let mut char_cursor: HashMap<char, usize> = HashMap::new();
    // Pass 2 counter for multiple missing chars on the same (path, line).
    let mut line_char_cursor: HashMap<(PathBuf, u32, char), usize> = HashMap::new();

    for d in &mut diagnostics {
        if let Some(ch) = d.missing_char() {
            if d.path.is_none() || d.line.is_none() {
                let hits = project_hits
                    .entry(ch)
                    .or_insert_with(|| scan_missing_char(scan_files, ch, &mut cache, root));
                if !hits.is_empty() {
                    let idx = char_cursor.entry(ch).or_insert(0);
                    let pick = (*idx).min(hits.len() - 1);
                    *idx += 1;
                    let (rel, line_num, col_num, snippet) = &hits[pick];
                    d.path = Some(rel.clone());
                    d.line = Some(*line_num);
                    d.column = Some(*col_num);
                    if d.context.is_none() && !snippet.is_empty() {
                        d.context = Some(snippet.clone());
                    }
                }
                continue;
            }

            // Already has path + line: pinpoint exact column & snippet on that line.
            if let (Some(rel), Some(line_num)) = (d.path.clone(), d.line)
                && let Some(text) = source_text(&rel, &mut cache, root)
                && let Some(line_text) = text
                    .split('\n')
                    .nth((line_num as usize).saturating_sub(1))
                    .map(|l| l.strip_suffix('\r').unwrap_or(l))
            {
                let occs = spectrum_compile::find_char_occurrences(line_text, ch);
                if !occs.is_empty() {
                    let idx = line_char_cursor.entry((rel, line_num, ch)).or_insert(0);
                    let pick = (*idx).min(occs.len() - 1);
                    *idx += 1;
                    let (_, col_num, ref byte_range) = occs[pick];
                    d.column = Some(col_num);
                    if d.context.is_none() {
                        let snippet = spectrum_compile::format_char_context(
                            line_text,
                            byte_range.clone(),
                            ch,
                        );
                        if !snippet.is_empty() {
                            d.context = Some(snippet);
                        }
                    }
                }
            }
            continue;
        }

        // General LaTeX diagnostic with path + line but no column: pinpoint token column.
        if d.column.is_none()
            && let (Some(rel), Some(line_num)) = (d.path.as_deref(), d.line)
            && let Some(text) = source_text(rel, &mut cache, root)
            && let Some(line_text) = text
                .split('\n')
                .nth((line_num as usize).saturating_sub(1))
                .map(|l| l.strip_suffix('\r').unwrap_or(l))
            && let Some(byte_range) = d.pinpoint_in_line(line_text)
            && let Ok(col) = u32::try_from(line_text[..byte_range.start].chars().count())
        {
            d.column = Some(col);
        }
    }
    diagnostics
}

pub(crate) type SharedToolchain = Shared<Task<Option<Arc<Toolchain>>>>;

/// This computer's engines, found once per run (the search PATH takes up to four seconds).
struct Toolchains(SharedToolchain);

impl Global for Toolchains {}

/// Uses `toolchain` for every compile: tests hand in the engines they found.
pub fn set_toolchain(toolchain: Toolchain, cx: &mut App) {
    cx.set_global(Toolchains(Task::ready(Some(Arc::new(toolchain))).shared()));
}

/// The engines Spectrum carries (beside the executable, or `$SPECTRUM_ENGINES` when developing),
/// the downloaded ones and the system's.
fn find_toolchain(paths: Option<AppPaths>) -> Option<Arc<Toolchain>> {
    let paths = match paths.map_or_else(AppPaths::system, Ok) {
        Ok(paths) => paths,
        Err(err) => {
            tracing::error!(%err, "can't find the app's folders, so no engines");
            return None;
        }
    };
    let manifest = match EngineManifest::bundled() {
        Ok(manifest) => manifest,
        Err(err) => {
            tracing::error!(%err, "can't read the engines list");
            return None;
        }
    };
    let engines = Engines::new(&paths, engines_dir(), system_search_path(), &manifest);
    let mut tools =
        Toolchain::new(engines, &paths.data_dir).with_pandoc_data(&paths.data_dir.join("pandoc"));
    // Biber is downloaded when a Tectonic compile needs it; Typst finds the bundled CJK fonts
    tools.manifest = Some(Arc::new(manifest));
    tools
        .typst_fonts
        .extend(super::jyutping_compile::bundled_cjk_fonts());
    #[cfg(target_os = "macos")]
    if let Some(sandbox) = &tools.sandbox {
        sandbox.set_tectonic_gate(spectrum_compile::TectonicGate(Box::new(|| {
            Box::pin(tectonic_gate())
        })));
    }
    Some(Arc::new(tools))
}

/// Behind the user's proxy: the port of the one gate every confined Tectonic downloads through, to its hosts
/// and on through the proxy, opened the first time one needs it (2.8's `tectonicGate`); `None` without a proxy.
#[cfg(target_os = "macos")]
async fn tectonic_gate() -> Option<u16> {
    use spectrum_ai::network::{Gate, GateOptions, open_gate};
    static GATE: tokio::sync::OnceCell<Gate> = tokio::sync::OnceCell::const_new();
    spectrum_core::net::current_proxy()?;
    let gate = GATE
        .get_or_try_init(|| {
            open_gate(GateOptions {
                hosts: Some(Arc::new(|| {
                    spectrum_compile::TECTONIC_HOSTS.map(str::to_owned).to_vec()
                })),
                proxy: Some(Arc::new(spectrum_core::net::current_proxy)),
                ..GateOptions::default()
            })
        })
        .await
        .inspect_err(|err| tracing::warn!(%err, "couldn't open Tectonic's gate"))
        .ok()?;
    Some(gate.port())
}

/// Finds the engines again at the next compile (after a download).
pub(crate) fn forget_toolchain(cx: &mut App) {
    if cx.has_global::<Toolchains>() {
        cx.remove_global::<Toolchains>();
    }
}

/// The folder of the engines Spectrum carries: `$SPECTRUM_ENGINES` when developing, else beside the executable.
pub(crate) fn engines_dir() -> Option<PathBuf> {
    std::env::var_os("SPECTRUM_ENGINES")
        .map(PathBuf::from)
        .or_else(bundled_dir)
}

pub(crate) fn toolchain(cx: &mut App) -> SharedToolchain {
    if let Some(found) = cx.try_global::<Toolchains>() {
        return found.0.clone();
    }
    let paths = cx.try_global::<Paths>().map(|p| p.0.clone());
    let data = paths.as_ref().map(|p| p.data_dir.clone());
    let task = cx
        .background_executor()
        .spawn(async move { find_toolchain(paths) })
        .shared();
    cx.set_global(Toolchains(task.clone()));
    // the built-in Tectonic's first compiles download for minutes: the templates warm it up behind
    let found = task.clone();
    cx.spawn(async move |_| {
        if let (Some(tools), Some(data)) = (found.await, data) {
            let warmed = spawn_tokio(async move {
                let marker = data.join("engines").join("tectonic-warm-up.json");
                warm_up_tectonic(&tools, latex_templates(), marker, tectonic_online).await
            })
            .await;
            tracing::info!(state = ?warmed, "Tectonic warm-up");
        }
    })
    .detach();
    task
}

/// The built-in LaTeX templates (their folders and main files), as the templates' manifest lists them.
fn latex_templates() -> Vec<(PathBuf, PathBuf)> {
    let seed = std::env::var_os("SPECTRUM_TEMPLATES")
        .map(PathBuf::from)
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            let dir = exe.parent()?;
            [dir.join("../Resources/templates"), dir.join("templates")]
                .into_iter()
                .find(|d| d.join("manifest.json").is_file())
        })
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../templates"));
    let manifest: serde_json::Value = std::fs::read(seed.join("manifest.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let plain = |s: &str, ext: bool| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || (ext && c == '.'))
    };
    manifest["templates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let id = t["id"].as_str()?;
            let main = t["mainFile"].as_str()?;
            (plain(id, false) && plain(main, true) && main.to_ascii_lowercase().ends_with(".tex"))
                .then(|| (seed.join(id), PathBuf::from(main)))
        })
        .collect()
}

/// How the last compile ended, for the Logs list's heading.
#[derive(Debug, Clone)]
pub struct LastCompile {
    pub status: CompileStatus,
    pub engine: String,
    pub error: Option<String>,
    /// The document it built.
    pub doc: PathBuf,
    /// The built-in Tectonic needed Spectrum's Biber and it isn't downloaded (Logs offers it).
    pub biber_missing: bool,
    /// The chapter typeset alone (Only the open chapter).
    pub only: Option<String>,
    /// Documents compiled first for their cross-references, and whether each compiled.
    pub linked: Vec<(PathBuf, bool)>,
    /// The PDF it made, in the build folder.
    pub pdf: Option<PathBuf>,
}

/// What a compile is asked to do.
#[derive(Debug, Clone, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent switches of one compile"
)]
pub struct CompileAsk {
    /// Another document than the compile target, compiled once.
    pub doc: Option<PathBuf>,
    /// Started by a pause in typing: says nothing when it fails, no syntax check.
    pub auto: bool,
    /// Recompile from scratch: the document's kept build files go first.
    pub fresh: bool,
    /// The whole document even when Only the open chapter is on.
    pub whole: bool,
    /// The syntax check has passed or was answered "Compile anyway".
    pub checked: bool,
    /// Recompile all: the documents to build after this one, the next one last.
    pub then: Vec<PathBuf>,
}

/// A project's own compile choices over the app's defaults (2.8's `effectiveCompile`): halt on
/// error, the syntax check and the preamble format stay the app's.
pub(super) fn compile_options(
    defaults: &CompileDefaults,
    project: Option<&serde_json::Value>,
) -> CompileDefaults {
    let Some(own) = project.and_then(serde_json::Value::as_object) else {
        return defaults.clone();
    };
    let mut options = defaults.clone();
    for (key, value) in own {
        if value.is_null() || ["haltOnError", "syntaxCheck", "precompile"].contains(&key.as_str()) {
            continue;
        }
        // a choice of the wrong type is passed over, the others kept
        let Ok(serde_json::Value::Object(mut merged)) = serde_json::to_value(&options) else {
            break;
        };
        merged.insert(key.clone(), value.clone());
        if let Ok(next) = serde_json::from_value(serde_json::Value::Object(merged)) {
            options = next;
        }
    }
    options
}

pub(super) const ENGINES: [(CompileEngine, &str); 6] = [
    (CompileEngine::Auto, "Automatic"),
    (CompileEngine::PdfLatex, "pdfLaTeX"),
    (CompileEngine::XeLatex, "XeLaTeX"),
    (CompileEngine::LuaLatex, "LuaLaTeX"),
    (CompileEngine::Latexmk, "Latexmk"),
    (CompileEngine::Tectonic, "Tectonic"),
];

pub(crate) fn latex_engine(engine: CompileEngine) -> LatexEngine {
    match engine {
        CompileEngine::Auto => LatexEngine::Auto,
        CompileEngine::PdfLatex => LatexEngine::PdfLatex,
        CompileEngine::XeLatex => LatexEngine::XeLatex,
        CompileEngine::LuaLatex => LatexEngine::LuaLatex,
        CompileEngine::Latexmk => LatexEngine::Latexmk,
        CompileEngine::Tectonic => LatexEngine::Tectonic,
    }
}

/// Whether Settings show this engine's output in the PDF's place while it runs.
fn shows_live(live: &LiveOutput, engine: &str, markdown: bool) -> bool {
    if markdown {
        return live.markdown;
    }
    match engine {
        "tectonic" => live.tectonic,
        "pdflatex" => live.pdflatex,
        "xelatex" => live.xelatex,
        "lualatex" => live.lualatex,
        "latexmk" => live.latexmk,
        _ => false,
    }
}

/// A file that compiles to a PDF of its own.
pub(super) fn is_document(rel: &Path) -> bool {
    matches!(
        rel.extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .as_deref(),
        Some("tex" | "ltx" | "typ" | "md" | "markdown")
    )
}

/// A Markdown document's Mermaid blocks are drawn before its compile, so pandoc puts in their
/// pictures; a warning for each Mermaid couldn't draw.
async fn draw_markdown_mermaid(request: &CompileRequest) -> Vec<Diagnostic> {
    if !is_markdown(&request.main_file) {
        return Vec::new();
    }
    let (root, main) = (request.project_root.clone(), request.main_file.clone());
    tokio::task::spawn_blocking(move || {
        super::md_preview::draw_mermaid(
            &root,
            &main,
            &spectrum_diagram::studios::graphs::mermaid::draw_png,
        )
    })
    .await
    .unwrap_or_default()
}

fn is_markdown(rel: &Path) -> bool {
    matches!(
        rel.extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .as_deref(),
        Some("md" | "markdown")
    )
}

/// A project path as SyncTeX and the logs name it: with `/`.
pub(super) fn slashed(rel: &Path) -> String {
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

impl WorkspaceView {
    /// The document Compile builds: the project's main file, else the open file when it is one.
    pub fn compile_target(&self) -> Option<PathBuf> {
        let listed = |rel: &PathBuf| self.items.iter().any(|i| &i.rel == rel && !i.is_dir());
        // PDF follows the open file: Compile builds the document whose PDF shows (PDF15)
        let showing = self
            .pdf_doc
            .clone()
            .filter(|d| self.settings.pdf_follows_file && is_document(d));
        showing
            .filter(listed)
            .or_else(|| self.main_file.clone().filter(listed))
            .or_else(|| self.open_file.clone().filter(|f| is_document(f)))
    }

    pub fn is_compiling(&self) -> bool {
        self.compiling
    }

    /// How the last compile ended.
    pub fn last_compile(&self) -> Option<&LastCompile> {
        self.last_compile.as_ref()
    }

    /// The last compile's errors and warnings, errors first.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// The engine LaTeX documents compile with.
    pub fn engine(&self) -> CompileEngine {
        self.options.engine
    }

    /// Chooses the project's LaTeX engine (kept in its `.spectrum/settings.json`, as 2.8 did).
    pub fn set_engine(&mut self, engine: CompileEngine, cx: &mut Context<Self>) {
        self.compile_menu = false;
        self.set_compile_option("engine", serde_json::to_value(engine).ok(), cx);
    }

    /// A request for `main` with this project's choices and no extras.
    pub(super) fn compile_request(&self, main: &Path) -> CompileRequest {
        self.request(main, &CompileAsk::default())
    }

    fn request(&self, main: &Path, ask: &CompileAsk) -> CompileRequest {
        let out_dir = self.cache_dir.join("build").join(main);
        let mut request = CompileRequest::new(self.root.clone(), main.to_path_buf(), out_dir);
        request.cache_dir = Some(self.cache_dir.clone());
        request.fresh = ask.fresh;
        request.precompile = self.options.precompile;
        request.page_colour = self.page_colour();
        // the open chapter, when it isn't the document itself (the runner checks the document \include's it)
        request.only_file = self
            .open_file
            .clone()
            .filter(|f| self.chapter_only && !ask.fresh && !ask.whole && f.as_path() != main)
            .filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("tex")));
        let o = &self.options;
        request.engine = latex_engine(o.engine);
        request.markdown_engine = match o.markdown_engine {
            settings::MarkdownEngine::Latex => MarkdownEngine::Latex,
            settings::MarkdownEngine::Typst => MarkdownEngine::Typst,
        };
        request.bib_tool = match o.bib_tool {
            settings::BibTool::Auto => BibTool::Auto,
            settings::BibTool::Bibtex => BibTool::Bibtex,
            settings::BibTool::Biber => BibTool::Biber,
        };
        request.halt_on_error = o.halt_on_error;
        request.draft = o.draft;
        request.typst_version = Some(o.typst_version.clone()).filter(|v| !v.is_empty());
        request
    }

    /// Compiles the main file. A compile already running is stopped first. `auto`: started by
    /// a pause in typing, so it says nothing when it fails.
    pub fn compile(&mut self, auto: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.compile_with(
            CompileAsk {
                auto,
                ..CompileAsk::default()
            },
            window,
            cx,
        );
    }

    /// Compiles as `ask` says: the compile target or another document, from scratch, the whole
    /// document. A non-automatic LaTeX compile is checked for syntax errors first (`syntax_check.rs`).
    #[allow(
        clippy::needless_pass_by_value,
        reason = "callers build the ask in place"
    )]
    pub fn compile_with(&mut self, ask: CompileAsk, window: &mut Window, cx: &mut Context<Self>) {
        let auto = ask.auto;
        if self.waits_for_move(auto, window, cx) {
            return;
        }
        let Some(main) = ask.doc.clone().or_else(|| self.compile_target()) else {
            if !auto {
                let notice =
                    UserNotice::new(tr(cx, K::CmNoDocument), tr(cx, K::CmNoDocumentDetail));
                show_notice(window, cx, &notice, Tone::Info);
            }
            return;
        };
        if !auto
            && !ask.checked
            && self.options.syntax_check
            && !self.syntax_check_passes(&main, &ask, window, cx)
        {
            return;
        }
        self.compile_id += 1;
        let id = self.compile_id;
        // a compile of its own ends a Recompile all it stops
        self.recompile_queue.clone_from(&ask.then);
        self.compiling = true;
        self.just_compiled = None;
        self.edited = false;
        self.live.clear();
        self.live_engine = None;
        self.live_status.clear();
        self.compile_menu = false;
        cx.notify();

        let saved = self.save_all(window, cx);
        let toolchain = toolchain(cx);
        let runner = self.runner.clone();
        // from here on Stop finds it, while its files are saved and the engines looked for as well
        let begun = runner.begin();
        let store = self.synctex.clone();
        let tex_folder = self.settings.tex_folder.clone();
        let paths = cx.try_global::<Paths>().map(|p| p.0.clone());
        let (project_id, root) = (self.project_id.clone(), self.root.clone());
        let plain = self.request(&main, &ask);
        let jyutping = super::jyutping_compile::JyutpingAsk::new(self, cx);
        let job_main = main.clone();
        let layout = self.old_layout_move(&main);
        self.compile_task = Some(cx.spawn_in(window, async move |this, cx| {
            saved.await;
            // a project from before 2.1: its diagrams and images go to the new folders first (CE52)
            let moved = cx.background_executor().spawn(layout).await;
            let _ = this.update_in(cx, |this, window, cx| this.layout_moved(moved, window, cx));
            let ready = tokio::select! {
                found = toolchain => Some(found),
                () = begun.cancelled() => None,
            };
            let Some(toolchain) = ready else {
                let stopped = CompileOutcome::stopped(plain.engine.name(), String::new());
                let _ = this.update_in(cx, |this, window, cx| {
                    this.compiled(id, &job_main, stopped, auto, window, cx);
                });
                return;
            };
            let Some(toolchain) = toolchain else {
                let _ = this.update_in(cx, Self::engines_unreadable);
                return;
            };
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<CompileEvent>();
            let pump = cx.spawn({
                let this = this.clone();
                async move |cx| Self::pump_events(this, id, rx, cx).await
            });
            let outcome = spawn_tokio(async move {
                let mut request = plain;
                if let Some(paths) = &paths
                    && spectrum_compile::is_trusted(paths, &project_id, &root)
                {
                    request.trust = Trust::Trusted;
                }
                let mut tools = (*toolchain).clone();
                // Settings' TeX folder goes first on the PATH
                if !tex_folder.is_empty()
                    && let Some(path) =
                        with_tex_folder(Path::new(&tex_folder), tools.engines.search_path())
                {
                    tools.engines = tools.engines.with_search_path(path);
                }
                // Jyutping: the xjyutping folders and fonts, and the engine or auto mode's copy it needs
                let prepared = match jyutping.prepare(&mut request, &tools) {
                    Ok(prepared) => prepared,
                    Err(error) => {
                        return CompileOutcome::refused(request.engine.name(), error);
                    }
                };
                let mermaid = tokio::select! {
                    drawn = draw_markdown_mermaid(&request) => drawn,
                    () = begun.cancelled() => Vec::new(),
                };
                let mut outcome = runner
                    .compile_begun(begun, &tools, &request, Some(tx))
                    .await;
                outcome.diagnostics.extend(mermaid);
                // SyncTeX's file is kept before any jump can ask for it
                if let (Some(store), Some(built)) = (&store, &outcome.synctex) {
                    let main = request.project_root.join(&request.main_file);
                    let cwd = main.parent().unwrap_or(&request.project_root);
                    let copy = outcome.synctex_copy.as_deref();
                    if let Err(err) = store.keep(&slashed(&request.main_file), built, cwd, copy) {
                        tracing::warn!(%err, "can't keep the SyncTeX file");
                    }
                }
                prepared.finish(&mut outcome);
                outcome
            })
            .await;
            pump.await;
            let _ = this.update_in(cx, |this, window, cx| match outcome {
                Ok(outcome) => this.compiled(id, &job_main, outcome, auto, window, cx),
                Err(err) => {
                    tracing::error!(%err, "the compile didn't run");
                    this.compiling = this.compile_id != id;
                    cx.notify();
                }
            });
        }));
    }

    /// Stops the compile running, and Recompile all with it.
    pub fn stop_compile(&mut self, cx: &mut Context<Self>) {
        self.recompile_queue.clear();
        self.runner.cancel();
        cx.notify();
    }

    fn engines_unreadable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.compiling = false;
        let notice = UserNotice::new(
            tr(cx, K::CmCouldntCompile),
            tr(cx, spectrum_i18n::settings::Key::EnginesUnreadable),
        );
        show_notice(window, cx, &notice, Tone::Error);
        cx.notify();
    }

    /// Hands a compile's events to the workspace as they come.
    async fn pump_events(
        this: WeakEntity<Self>,
        id: u64,
        mut rx: tokio::sync::mpsc::UnboundedReceiver<CompileEvent>,
        cx: &mut AsyncApp,
    ) {
        // a chatty engine prints thousands of lines: one redraw for each batch
        while let Some(first) = rx.recv().await {
            let mut batch = vec![first];
            while batch.len() < 256
                && let Ok(next) = rx.try_recv()
            {
                batch.push(next);
            }
            let sent = this.update(cx, |this, cx| this.compile_events(id, batch, cx));
            if sent.is_err() {
                break;
            }
        }
    }

    fn compile_events(&mut self, id: u64, events: Vec<CompileEvent>, cx: &mut Context<Self>) {
        if id != self.compile_id {
            return;
        }
        for event in events {
            match event {
                CompileEvent::Engine(engine) => self.live_engine = Some(engine),
                CompileEvent::Output(line) => self.live.push(line),
                CompileEvent::Status(text) => self.live_status = text,
            }
        }
        if self.live.len() > LIVE_LINES {
            let extra = self.live.len() - LIVE_LINES;
            self.live.drain(..extra);
        }
        cx.notify();
    }

    /// The compile's output to show where the PDF is, when it runs and Settings ask for it.
    pub(super) fn live_output(&self) -> Option<&[String]> {
        let engine = self.live_engine.as_deref()?;
        let markdown = self.compile_target().is_some_and(|m| is_markdown(&m));
        (self.compiling && shows_live(&self.settings.live_output, engine, markdown))
            .then_some(self.live.as_slice())
    }

    fn compiled(
        &mut self,
        id: u64,
        main: &Path,
        outcome: CompileOutcome,
        auto: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // a newer compile stopped this one and shows its own result
        if id != self.compile_id {
            return;
        }
        self.compiling = false;
        let errors = outcome
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        tracing::info!(
            engine = %outcome.engine,
            status = ?outcome.status,
            errors,
            pdf = ?outcome.pdf,
            "compiled {}",
            main.display()
        );
        self.set_diagnostics(outcome.diagnostics);
        self.locate_diagnostics(main, cx);
        for ix in 0..self.docs.len() {
            self.mark_compile(ix, cx);
        }
        if let Some(pdf) = &outcome.pdf {
            self.pdf_doc = Some(main.to_path_buf());
            self.pdf.update(cx, |panel, cx| panel.open(pdf.clone(), cx));
            self.read_typst_numbers(main.to_path_buf(), cx);
        }
        // a failed compile with errors opens Logs (D4), as does one Settings ask to open it for
        let has_errors = errors > 0 || outcome.biber_missing;
        let failed = matches!(
            outcome.status,
            CompileStatus::Failed | CompileStatus::TimedOut
        );
        if failed && !auto {
            let detail = outcome.error.clone().unwrap_or_else(|| {
                if errors == 1 {
                    tr(cx, K::CmOneErrorInLog).to_owned()
                } else {
                    tr_fill(cx, K::CmErrorsInLog, &[("n", &errors)])
                }
            });
            let notice = UserNotice::new(tr(cx, K::CmNotClean), detail);
            show_notice(window, cx, &notice, Tone::Error);
            if self.settings.open_logs_on_fail || has_errors {
                self.tools_open = true;
            }
        }
        self.last_compile = Some(LastCompile {
            status: outcome.status,
            engine: outcome.engine,
            error: outcome.error,
            doc: main.to_path_buf(),
            biber_missing: outcome.biber_missing,
            only: outcome.only,
            linked: outcome.linked,
            pdf: outcome.pdf.clone(),
        });
        self.set_log(outcome.log);
        self.refresh_insights(cx);
        if outcome.status == CompileStatus::Succeeded {
            // a compile while typing says nothing: it would tick every few seconds
            if !auto {
                self.just_compiled = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(spectrum_ui::TICK).await;
                    let _ = this.update(cx, |this, cx| {
                        this.just_compiled = None;
                        cx.notify();
                    });
                }));
            }
            let as_you_type = (self.options.auto_compile - 0.3).abs() < f64::EPSILON;
            self.checkpoint_after_compile(auto, as_you_type, window, cx);
        }
        // Recompile all: the next document in line
        if let Some(next) = self.recompile_queue.pop() {
            let then = std::mem::take(&mut self.recompile_queue);
            self.compile_with(
                CompileAsk {
                    doc: Some(next),
                    whole: true,
                    checked: true,
                    then,
                    ..CompileAsk::default()
                },
                window,
                cx,
            );
            return;
        }
        // edits made while it ran are owed another (2.8's autoWaiting)
        if self.edited {
            self.schedule_auto_compile(window, cx);
        }
        cx.notify();
    }

    /// Underlines the last compile's diagnostics in one open file.
    pub(super) fn mark_compile(&mut self, ix: usize, cx: &mut Context<Self>) {
        let doc = &self.docs[ix];
        let squiggles = compile_squiggles(
            doc.document.read(cx).buffer(),
            &self.diagnostics,
            &doc.rel,
            self.settings.underline_box_warnings,
        );
        self.docs[ix].marks.compile = squiggles;
        self.show_marks(ix, cx);
    }

    /// [`locate`], off the UI thread; the marks and Logs follow when it is done.
    fn locate_diagnostics(&mut self, main: &Path, cx: &mut Context<Self>) {
        let needs_work = self.diagnostics.iter().any(|d| {
            d.missing_char().is_some()
                || (d.path.is_some() && d.line.is_some() && d.column.is_none())
        });
        if !needs_work {
            return;
        }
        // open buffers win over disk
        let open: Vec<_> = self
            .docs
            .iter()
            .map(|d| {
                let rope = d.document.read(cx).buffer().rope().clone();
                (d.rel.clone(), rope)
            })
            .collect();
        // Ordered list of TeX-like project files for scanning unlocated `Missing character:` warnings.
        let mut scan_files: Vec<PathBuf> = self
            .items
            .iter()
            .filter(|i| {
                !i.is_dir()
                    && i.rel
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|ext| {
                            matches!(
                                ext.to_ascii_lowercase().as_str(),
                                "tex" | "ltx" | "sty" | "cls" | "bib"
                            )
                        })
            })
            .map(|i| i.rel.clone())
            .collect();
        scan_files.sort_by(|a, b| (a != main, a).cmp(&(b != main, b)));
        let (id, root) = (self.compile_id, self.root.clone());
        let diagnostics = self.diagnostics.clone();
        let located = cx.background_spawn(async move {
            let sources = open
                .into_iter()
                .map(|(rel, rope)| (rel, Some(rope.to_string())))
                .collect();
            locate(diagnostics, sources, &scan_files, &root)
        });
        self.locate_task = cx.spawn(async move |this, cx| {
            let located = located.await;
            let _ = this.update(cx, |this, cx| {
                if this.compile_id != id {
                    return;
                }
                this.set_diagnostics(located);
                for ix in 0..this.docs.len() {
                    this.mark_compile(ix, cx);
                }
                cx.notify();
            });
        });
    }

    /// Everything underlined in an open file: the compile's, the language server's and the checks'.
    pub fn squiggles(&self, rel: &Path) -> Vec<spectrum_editor::Squiggle> {
        self.doc_index(rel)
            .map(|ix| self.docs[ix].marks.merged())
            .unwrap_or_default()
    }

    /// Whose diagnostics a Typst file shows: Tinymist's when the project is on the Typst inside
    /// it, else the compile's; both elsewhere.
    pub(super) fn marks_owner(&self, ix: usize) -> Owner {
        static TYPST: std::sync::LazyLock<(String, String)> = std::sync::LazyLock::new(|| {
            spectrum_compile::EngineManifest::bundled()
                .map(|m| (m.typst.built_in, m.tinymist.typst))
                .unwrap_or_default()
        });
        let typst = spectrum_editor::Language::from_path(&self.docs[ix].rel)
            == Some(spectrum_editor::Language::Typst);
        if !typst || self.server(spectrum_lsp::ServerKind::Tinymist).is_none() {
            return Owner::Both;
        }
        let (built_in, inside) = &*TYPST;
        let project = Some(self.options.typst_version.as_str())
            .filter(|v| !v.is_empty())
            .unwrap_or(built_in);
        if project == inside {
            Owner::Server
        } else {
            Owner::Compile
        }
    }

    /// Hands a file's merged underlines and gutter dots to its editor.
    pub(super) fn show_marks(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.docs[ix].marks.owner = self.marks_owner(ix);
        let doc = &self.docs[ix];
        let (squiggles, markers) = (
            doc.marks.merged(),
            doc.marks.markers(doc.document.read(cx).buffer()),
        );
        doc.editor.update(cx, |editor, cx| {
            editor.set_squiggles(squiggles, cx);
            editor.set_line_markers(markers, cx);
        });
    }

    /// Auto compile (2.8): the chosen pause after the last edit, one second at least for
    /// "as you type" unless the document is Typst.
    pub(super) fn schedule_auto_compile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let seconds = self.options.auto_compile;
        if seconds <= 0. {
            return;
        }
        let typst = self
            .compile_target()
            .is_some_and(|m| m.extension().is_some_and(|e| e == "typ"));
        let as_you_type = (seconds - 0.3).abs() < f64::EPSILON;
        let pause = if as_you_type && !typst { 1. } else { seconds };
        self.auto_compile = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs_f64(pause))
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.compiling {
                    // it starts when the one running ends
                    this.edited = true;
                } else if this.edited {
                    this.compile(true, window, cx);
                }
            });
        });
    }

    /// The view the PDF pane needs to be seen in after a compile asked from the editor alone.
    pub(super) fn show_pdf_pane(&mut self, cx: &mut Context<Self>) {
        if self.view == ViewMode::Editor {
            self.view = ViewMode::Split;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_projects_choices_go_over_the_defaults() {
        let defaults = CompileDefaults::default();
        assert_eq!(compile_options(&defaults, None), defaults);
        let own = json!({
            "engine": "xelatex", "autoCompile": 2, "haltOnError": true, "draft": "yes", "bibTool": null
        });
        let options = compile_options(&defaults, Some(&own));
        assert_eq!(options.engine, CompileEngine::XeLatex);
        assert!((options.auto_compile - 2.).abs() < f64::EPSILON);
        assert!(!options.halt_on_error, "halt on error is the app's");
        assert!(!options.draft, "a wrong type is passed over");
    }

    #[test]
    fn live_output_follows_the_engine_and_documents_are_known() {
        let live = LiveOutput::default();
        assert!(shows_live(&live, "tectonic", false));
        assert!(!shows_live(&live, "pdflatex", false));
        assert!(
            !shows_live(&live, "tectonic", true),
            "Markdown has its own switch"
        );
        assert!(!shows_live(&live, "typst", false));
        assert!(is_document(Path::new("chapters/One.TEX")) && is_document(Path::new("a.typ")));
        assert!(!is_document(Path::new("refs.bib")));
        assert_eq!(
            slashed(&Path::new("chapters").join("one.tex")),
            "chapters/one.tex"
        );
    }
}
