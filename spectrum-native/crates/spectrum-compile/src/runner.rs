//! Compile jobs: a LaTeX document with Tectonic, pdfLaTeX, `XeLaTeX`, `LuaLaTeX` or Latexmk (or Auto), a Typst
//! document, or Markdown through pandoc and LaTeX or Typst, as 2.8's `compileService.js`, `typstService.js` and
//! `markdownService.js` ran them. Output streams as it comes; a newer compile cancels the one running.

mod command;
pub(crate) mod files;
mod latex;
mod markdown;
mod typst;

pub(crate) use files::new_dir;
pub use latex::{page_colour_lines, stop_preamble_formats};
pub use markdown::traditional_chinese;
pub use typst::{ExportOutcome, TypstExport, export_typst, stop_typst_watch};

use spectrum_core::notice_text;
use spectrum_core::notices::compile::Key as K;
use std::path::{Path, PathBuf};

use tokio::sync::mpsc;

use crate::process::LogSink;
use crate::{CancelToken, Diagnostic, Engines};

pub use latex::{external_documents, kept_aux_labels};

/// The LaTeX engine a compile asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LatexEngine {
    /// A `% !TEX program` comment's engine, else pdfLaTeX or `XeLaTeX` by the preamble, falling back to what is
    /// installed, and to `XeLaTeX` when pdfLaTeX can't load the document's fonts.
    #[default]
    Auto,
    PdfLatex,
    XeLatex,
    LuaLatex,
    Latexmk,
    Tectonic,
}

impl LatexEngine {
    /// The program's name, as settings store it (`pdflatex`, `tectonic`, `auto`).
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::PdfLatex => "pdflatex",
            Self::XeLatex => "xelatex",
            Self::LuaLatex => "lualatex",
            Self::Latexmk => "latexmk",
            Self::Tectonic => "tectonic",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::Auto,
            Self::PdfLatex,
            Self::XeLatex,
            Self::LuaLatex,
            Self::Latexmk,
            Self::Tectonic,
        ]
        .into_iter()
        .find(|e| e.name() == name)
    }

    /// pdfLaTeX, `XeLaTeX` and `LuaLaTeX`, which Spectrum runs pass by pass with BibTeX or Biber between.
    fn multi_pass(self) -> bool {
        matches!(self, Self::PdfLatex | Self::XeLatex | Self::LuaLatex)
    }
}

/// What a Markdown document's PDF is made with after pandoc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MarkdownEngine {
    #[default]
    Latex,
    Typst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BibTool {
    /// A `% !BIB program` comment's, else Biber for biblatex and BibTeX otherwise.
    #[default]
    Auto,
    Bibtex,
    Biber,
}

/// How far a compile is trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trust {
    /// TeX's restricted shell escape, and on a Mac the compile sandbox.
    #[default]
    Normal,
    /// Trust this project: full shell escape, TeX writes anywhere, no sandbox.
    Trusted,
    /// An agent's draft: no shell escape at all.
    Untrusted,
}

/// One compile.
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent compile switches"
)]
pub struct CompileRequest {
    pub project_root: PathBuf,
    /// The main file, relative to the project (`chapters/thesis.tex`, `main.typ`, `notes.md`).
    pub main_file: PathBuf,
    /// The build folder this compile owns (emptied first): the engine's files, the PDF and `SyncTeX` are left
    /// here. Its siblings `<out_dir>-tmp` and `<out_dir>-md` hold temp files and pandoc's output.
    pub out_dir: PathBuf,
    pub engine: LatexEngine,
    pub markdown_engine: MarkdownEngine,
    pub bib_tool: BibTool,
    pub trust: Trust,
    /// Stop at the first error.
    pub halt_on_error: bool,
    /// One pass, images as boxes.
    pub draft: bool,
    /// The project's Typst pin (or the app's default); `None` is the built-in Typst.
    pub typst_version: Option<String>,
    /// The document's `sys.inputs`.
    pub typst_inputs: Vec<(String, String)>,
    /// This computer's own folder for the project (`<cache>/<project id>`): each document's kept build files
    /// (`build-files/<doc>/<engine>`), its last good `.aux` (`aux-files/<doc>`) and preamble formats. `None` is a
    /// scratch build that keeps nothing (a preview, the warm-up).
    pub cache_dir: Option<PathBuf>,
    /// Recompile from scratch: the document's kept build files are cleared first.
    pub fresh: bool,
    /// Only the open chapter: this project file, when the document `\include`s it, is typeset alone with
    /// `\includeonly` (one pass, the PDF beside the source left as the last full compile's).
    pub only_file: Option<PathBuf>,
    /// Compile with page colour: `#rrggbb` for the PDF's pages, unless the document sets its own.
    pub page_colour: Option<String>,
    /// Precompile the preamble (a pdfLaTeX format, remade when the preamble changes).
    pub precompile: bool,
    /// A copy of the main file TeX runs instead (Jyutping's auto mode, the page colour's, a preview), whose
    /// folders TeX searches first; the log and `SyncTeX` are given back as the project's files.
    pub source_copy: Option<SourceCopy>,
    /// More folders for TeX's and Lua's inputs (the xjyutping folders), after the document's own.
    pub tex_dirs: Vec<PathBuf>,
    /// More font folders for `XeLaTeX`/`LuaLaTeX` (the bundled CJK fonts).
    pub font_dirs: Vec<PathBuf>,
    /// The engine latexmk runs (`XeLaTeX` or `LuaLaTeX`); `None` is pdfLaTeX.
    pub latexmk_engine: Option<LatexEngine>,
}

/// A copy of a document made for one compile: its folder and main file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceCopy {
    pub root: PathBuf,
    pub main: PathBuf,
}

impl CompileRequest {
    pub fn new(project_root: PathBuf, main_file: PathBuf, out_dir: PathBuf) -> Self {
        Self {
            project_root,
            main_file,
            out_dir,
            engine: LatexEngine::Auto,
            markdown_engine: MarkdownEngine::Latex,
            bib_tool: BibTool::Auto,
            trust: Trust::Normal,
            halt_on_error: false,
            draft: false,
            typst_version: None,
            typst_inputs: Vec::new(),
            cache_dir: None,
            fresh: false,
            only_file: None,
            page_colour: None,
            precompile: false,
            source_copy: None,
            tex_dirs: Vec::new(),
            font_dirs: Vec::new(),
            latexmk_engine: None,
        }
    }
}

/// What every compile on this computer shares.
#[derive(Debug, Clone)]
pub struct Toolchain {
    pub engines: Engines,
    /// Typst's package cache (`DATA_DIR/typst/packages`).
    pub typst_packages: PathBuf,
    /// More `--font-path` folders for Typst after the project's `fonts/` (the bundled CJK fonts).
    pub typst_fonts: Vec<PathBuf>,
    /// pandoc's default citation style (2.8's `data/csl/apa.csl`).
    pub csl: Option<PathBuf>,
    /// Spectrum's pandoc filter for `@fig:x` cross-references (2.8's `data/pandoc/crossref.lua`).
    pub crossref_filter: Option<PathBuf>,
    /// The engine downloads' manifest, for Biber downloaded when a Tectonic compile needs it; `None` downloads
    /// nothing.
    pub manifest: Option<std::sync::Arc<crate::EngineManifest>>,
    /// The Mac's compile sandbox; `None` runs every compile unconfined (Windows, for now).
    #[cfg(target_os = "macos")]
    pub sandbox: Option<std::sync::Arc<crate::CompileSandbox>>,
}

impl Toolchain {
    pub fn new(engines: Engines, data_dir: &Path) -> Self {
        Self {
            engines,
            typst_packages: data_dir.join("typst").join("packages"),
            typst_fonts: Vec::new(),
            csl: None,
            crossref_filter: None,
            manifest: None,
            #[cfg(target_os = "macos")]
            sandbox: std::env::var_os("HOME").map(|home| {
                std::sync::Arc::new(crate::CompileSandbox::new(
                    data_dir.to_path_buf(),
                    home.into(),
                ))
            }),
        }
    }

    /// Writes Spectrum's pandoc files (2.8's APA 7 style and the `@fig:` cross-reference filter)
    /// into `dir` when they aren't there as this build has them, and uses them. A file that can't
    /// be written is left out: Markdown then compiles with pandoc's own style and no numbers.
    #[must_use]
    pub fn with_pandoc_data(mut self, dir: &Path) -> Self {
        let write = |name: &str, text: &str| {
            let path = dir.join(name);
            if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
                return Some(path);
            }
            std::fs::create_dir_all(dir)
                .and_then(|()| std::fs::write(&path, text))
                .map_err(|err| tracing::warn!(%err, name, "pandoc's file wasn't written"))
                .ok()
                .map(|()| path)
        };
        self.csl = write("apa.csl", APA_CSL);
        self.crossref_filter = write("crossref.lua", CROSSREF_LUA);
        // the style's licence (CC BY-SA 3.0) goes with it
        let _ = write("apa.csl.LICENSE.txt", CSL_LICENCE);
        self
    }
}

const APA_CSL: &str = include_str!("../../../assets/pandoc/apa.csl");
const CROSSREF_LUA: &str = include_str!("../../../assets/pandoc/crossref.lua");
const CSL_LICENCE: &str = include_str!("../../../assets/pandoc/CC-BY-SA-3.0.txt");

/// What a running compile reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileEvent {
    /// The engine a compile (or Auto's retry) is running.
    Engine(String),
    /// One line of output, as it came.
    Output(String),
    /// What a step outside the engine is doing ("Downloading Biber (12 MB)… 40%"); empty when it's done.
    Status(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompileStatus {
    /// A PDF, and the engine exited without errors.
    Succeeded,
    /// Errors; `pdf` may still be there (TeX carries on past errors).
    Failed,
    Stopped,
    TimedOut,
}

#[derive(Debug, Clone)]
pub struct CompileOutcome {
    pub status: CompileStatus,
    /// The engine that ran (`pdflatex`, `typst`, …), which Auto and Markdown decide.
    pub engine: String,
    pub exit_code: Option<i32>,
    /// Errors first. Paths are the project's files where the log's names can be matched to one.
    pub diagnostics: Vec<Diagnostic>,
    /// The fresh PDF in the build folder.
    pub pdf: Option<PathBuf>,
    /// The copy beside the source (`chapters/thesis.pdf`); `None` when it couldn't be written (open in another
    /// program on Windows), which the log says.
    pub pdf_copy: Option<PathBuf>,
    /// `<out_dir>/<main>.synctex.gz` (LaTeX only), for [`crate::SynctexStore::keep`].
    pub synctex: Option<PathBuf>,
    /// The output, up to 200 kB.
    pub log: String,
    /// What to tell the user when there's no PDF or the compile didn't run.
    pub error: Option<String>,
    /// The built-in Tectonic needs Spectrum's Biber for this document, and it isn't downloaded.
    pub biber_missing: bool,
    /// Documents this one `\externaldocument`s, compiled first because their `.aux` was stale: each with whether it
    /// compiled.
    pub linked: Vec<(PathBuf, bool)>,
    /// The chapter typeset alone (Only the open chapter), as the document `\include`s it.
    pub only: Option<String>,
    /// The copy of the document `SyncTeX` names files under (hand it to `SynctexStore::keep(.., copy)`).
    pub synctex_copy: Option<PathBuf>,
}

impl CompileOutcome {
    pub(crate) fn failed(engine: &str, error: impl Into<String>, log: String) -> Self {
        Self {
            status: CompileStatus::Failed,
            engine: engine.to_owned(),
            exit_code: None,
            diagnostics: Vec::new(),
            pdf: None,
            pdf_copy: None,
            synctex: None,
            log,
            error: Some(error.into()),
            biber_missing: false,
            linked: Vec::new(),
            only: None,
            synctex_copy: None,
        }
    }

    /// A compile that didn't run, and why (the caller found a reason before it started).
    pub fn refused(engine: &str, error: impl Into<String>) -> Self {
        Self::failed(engine, error, String::new())
    }

    pub fn stopped(engine: &str, log: String) -> Self {
        Self {
            status: CompileStatus::Stopped,
            ..Self::failed(engine, notice_text(K::CompileStopped), log)
        }
    }

    /// A compile stopped at its time limit, or because it printed without end.
    fn timed_out(engine: &str, sink: &mut LogSink) -> Self {
        let log = std::mem::take(&mut sink.log);
        if sink.is_full() {
            return Self::failed(engine, notice_text(K::CompilePrintsTooMuch), log);
        }
        Self {
            status: CompileStatus::TimedOut,
            ..Self::failed(engine, notice_text(K::CompileTimedOut), log)
        }
    }
}

/// Runs a project's compiles one at a time: a new one cancels the one running (killing its programs) and starts
/// once it has wound down.
#[derive(Debug, Default)]
pub struct Runner {
    current: std::sync::Mutex<Option<CancelToken>>,
    slot: tokio::sync::Mutex<()>,
    /// Cancelled by [`Runner::close`].
    closed: CancelToken,
}

impl Runner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Cancels the compile running, if any.
    pub fn cancel(&self) {
        if let Some(token) = self.lock().as_ref() {
            token.cancel();
        }
    }

    /// The project closed or the app is quitting: the compile running is cancelled, and one on its way here doesn't
    /// start.
    pub fn close(&self) {
        self.closed.cancel();
        self.cancel();
    }

    /// Waits for the compile running to wind down.
    pub async fn idle(&self) {
        drop(self.slot.lock().await);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<CancelToken>> {
        self.current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub async fn compile(
        &self,
        toolchain: &Toolchain,
        request: &CompileRequest,
        events: Option<mpsc::UnboundedSender<CompileEvent>>,
    ) -> CompileOutcome {
        let token = self.begin();
        self.compile_begun(token, toolchain, request, events).await
    }

    /// The compile about to be prepared, for [`Runner::compile_begun`]: [`Runner::cancel`] and a newer compile
    /// stop it from here on. The one running is cancelled.
    pub fn begin(&self) -> CancelToken {
        let token = CancelToken::new();
        if let Some(old) = self.lock().replace(token.clone()) {
            old.cancel();
        }
        // looked at once the token is in place, so a close either finds the token or is seen here
        if self.closed.is_cancelled() {
            token.cancel();
        }
        token
    }

    /// Runs the compile `token` stands for ([`Runner::begin`]).
    pub async fn compile_begun(
        &self,
        token: CancelToken,
        toolchain: &Toolchain,
        request: &CompileRequest,
        events: Option<mpsc::UnboundedSender<CompileEvent>>,
    ) -> CompileOutcome {
        let _slot = self.slot.lock().await;
        let outcome = compile(toolchain, request, events, &token).await;
        // a later compile may have put its own token there already
        let mut current = self.lock();
        if current.as_ref().is_some_and(|t| t.same(&token)) {
            *current = None;
        }
        outcome
    }
}

/// Runs one compile to its end, a cancel or a time limit.
pub async fn compile(
    toolchain: &Toolchain,
    request: &CompileRequest,
    events: Option<mpsc::UnboundedSender<CompileEvent>>,
    cancel: &CancelToken,
) -> CompileOutcome {
    let mut job = Job {
        tools: toolchain,
        request,
        sink: LogSink::new(events),
        cancel,
    };
    let main = match files::main_file(&request.project_root, &request.main_file) {
        Ok(main) => main,
        Err(error) => return CompileOutcome::failed(request.engine.name(), error, String::new()),
    };
    match files::kind_of(&main.abs) {
        files::Kind::Typst => typst::compile(&mut job, &main, None).await,
        files::Kind::Markdown => markdown::compile(&mut job, &main).await,
        files::Kind::Latex => latex::compile_with_links(&mut job, request.engine, &main).await,
    }
}

/// A compile as it runs: its request, its log and its cancel.
struct Job<'a> {
    tools: &'a Toolchain,
    request: &'a CompileRequest,
    sink: LogSink,
    cancel: &'a CancelToken,
}

impl Job<'_> {
    fn root(&self) -> &Path {
        &self.request.project_root
    }

    /// A line for the log alone (`[spectrum note] …`), streamed like the engine's.
    fn note(&mut self, text: &str) {
        self.sink.line(text);
    }

    fn take_log(&mut self) -> String {
        std::mem::take(&mut self.sink.log)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pandoc_data_is_written_once_and_used() {
        let data = tempfile::tempdir().unwrap();
        let paths = spectrum_core::AppPaths::new(
            data.path().to_path_buf(),
            data.path().join("logs"),
            data.path().join("projects"),
        );
        let manifest = crate::EngineManifest::bundled().unwrap();
        let engines = Engines::new(&paths, None, std::ffi::OsString::new(), &manifest);
        let dir = data.path().join("pandoc");
        let tools = Toolchain::new(engines.clone(), data.path()).with_pandoc_data(&dir);
        let csl = tools.csl.clone().unwrap();
        assert!(
            std::fs::read_to_string(&csl)
                .unwrap()
                .contains("American Psychological Association")
        );
        assert!(tools.crossref_filter.unwrap().is_file());
        // an edited copy is put back as this build has it
        std::fs::write(&csl, "x").unwrap();
        let again = Toolchain::new(engines, data.path()).with_pandoc_data(&dir);
        assert_eq!(
            std::fs::read_to_string(again.csl.unwrap()).unwrap(),
            APA_CSL
        );
    }
}
