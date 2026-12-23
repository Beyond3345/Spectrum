//! What checks the text as it is written: TexLab and Tinymist (started for the project when this
//! computer has them, kept in step with every open file) and the spelling and grammar checks
//! (350 ms after typing pauses, off the UI thread). All of them answer with underlines.

use super::WorkspaceView;
use super::compile::toolchain;
use super::marks::{Mark, Note};
use crate::runtime::spawn_tokio;
use futures::FutureExt as _;
use futures::future::Shared;
use gpui_kit::{App, Context, Global, Task, Window};
use spectrum_checkers::detect::{Detector, traditional_of};
use spectrum_checkers::{
    Dialect, DocKind, DownloadedSpeller, EnglishSpeller, GrammarChecker, GrammarOptions, Lint,
    OxfordComma,
};
use std::collections::HashMap;

mod languages;
pub(super) use languages::language_runs;
use spectrum_core::settings::{self, AppSettings, EnglishGrammar};
use spectrum_editor::{Buffer, Change, PointUtf16, Squiggle, SquiggleKind};
use spectrum_i18n::shell::Key;
use spectrum_lsp::lsp_types::{
    self, DiagnosticSeverity, Position, PublishDiagnosticsParams, TextDocumentContentChangeEvent,
    Uri,
};
use spectrum_lsp::{LanguageServer, LspEvent, ServerConfig, ServerKind, file_uri};
use spectrum_ui::{show_action, tr, tr_fill};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// Typing pauses this long before the spelling and grammar checks run.
const CHECK_PAUSE: Duration = Duration::from_millis(350);

pub(super) struct Server {
    kind: ServerKind,
    handle: Arc<LanguageServer>,
    _events: Task<()>,
}

/// The server that reads a file, and what it calls the file's language.
fn language_of(rel: &Path) -> Option<(ServerKind, &'static str)> {
    match rel
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .as_deref()
    {
        Some("tex" | "ltx" | "sty" | "cls") => Some((ServerKind::TexLab, "latex")),
        Some("bib") => Some((ServerKind::TexLab, "bibtex")),
        Some("typ") => Some((ServerKind::Tinymist, "typst")),
        _ => None,
    }
}

/// One edit as the language server wants it: the replaced range in UTF-16 and the new text.
fn content_change(change: &Change) -> TextDocumentContentChangeEvent {
    let position = |p: PointUtf16| Position {
        line: u32::try_from(p.line).unwrap_or(u32::MAX),
        character: u32::try_from(p.column).unwrap_or(u32::MAX),
    };
    TextDocumentContentChangeEvent {
        range: Some(lsp_types::Range {
            start: position(change.start_utf16),
            end: position(change.old_end_utf16),
        }),
        range_length: None,
        text: change.inserted.clone(),
    }
}

/// A server's diagnostics as underlines; one with no width takes the word (or character) there.
fn lsp_marks(buffer: &Buffer, diagnostics: &[lsp_types::Diagnostic]) -> Vec<Mark> {
    let offset = |p: Position| {
        buffer.point_utf16_to_offset(PointUtf16 {
            line: p.line as usize,
            column: p.character as usize,
        })
    };
    diagnostics
        .iter()
        .filter_map(|d| {
            let (start, mut end) = (offset(d.range.start), offset(d.range.end));
            if end <= start {
                let rest = buffer.slice(start..buffer.len()).to_string();
                let word = rest
                    .find(|c: char| c.is_whitespace())
                    .unwrap_or(rest.len())
                    .max(rest.chars().next().map_or(0, char::len_utf8));
                end = start + word;
            }
            let kind = match d.severity {
                Some(DiagnosticSeverity::ERROR) | None => SquiggleKind::Error,
                Some(DiagnosticSeverity::WARNING) => SquiggleKind::Warning,
                Some(_) => SquiggleKind::Info,
            };
            (start < end).then(|| Mark {
                squiggle: Squiggle {
                    range: start..end,
                    kind,
                },
                note: Note::Message(d.message.clone()),
            })
        })
        .collect()
}

fn lint_marks(lints: Vec<Lint>, kind: SquiggleKind, len: usize) -> Vec<Mark> {
    lints
        .into_iter()
        .filter(|l| l.range.start < l.range.end && l.range.end <= len)
        .map(|l| Mark {
            squiggle: Squiggle {
                range: l.range.clone(),
                kind,
            },
            note: Note::Lint(l),
        })
        .collect()
}

/// Up to eight spelling suggestions for a word, worked out off the UI thread (Hunspell can take
/// a moment on a long word); none without the dictionaries. `lang` is a downloaded language's tag (from
/// the lint's `Spelling:<tag>` rule), English when None; Traditional Chinese offers the Traditional forms.
pub(super) fn suggestions(
    word: String,
    dialect: Dialect,
    lang: Option<String>,
    cx: &mut App,
) -> Task<Vec<String>> {
    let loading = checkers(dialect, cx);
    cx.background_executor().spawn(async move {
        let checkers = loading.await;
        match lang.as_deref() {
            Some("zh-TW") => traditional_of(&word),
            Some(tag) => checkers.other(tag).map_or_else(Vec::new, |c| {
                c.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .suggest(&word)
            }),
            None => checkers.speller.as_ref().map_or_else(Vec::new, |speller| {
                speller
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .suggest(&word)
            }),
        }
    })
}

/// The spelling and grammar checkers, loaded once per run and again for another English.
/// A downloaded dictionary; of one that isn't here or didn't open, when its folder last changed.
type Opened = Result<Arc<Mutex<DownloadedSpeller>>, Option<SystemTime>>;

pub(super) struct Checkers {
    /// `None` when the dictionaries aren't found.
    speller: Option<Mutex<EnglishSpeller>>,
    pub grammar: GrammarChecker,
    /// Which listed language each paragraph is in (session 5d).
    detector: Detector,
    /// Downloaded dictionaries, opened when first needed.
    others: Mutex<HashMap<String, Opened>>,
    data_dir: Option<PathBuf>,
}

type SharedCheckers = Shared<Task<Arc<Checkers>>>;

/// With the English they were loaded for.
struct CheckersGlobal(Dialect, SharedCheckers);

impl Global for CheckersGlobal {}

/// Where the Hunspell dictionaries are: `$SPECTRUM_DICTIONARIES`, the app bundle's Resources
/// (macOS), beside the executable, then the repository's folder when developing.
pub(crate) fn dictionaries_dir() -> Option<PathBuf> {
    let mut places: Vec<PathBuf> = std::env::var_os("SPECTRUM_DICTIONARIES")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        places.push(dir.join("../Resources/dictionaries"));
        places.push(dir.join("dictionaries"));
    }
    places.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../dictionaries"));
    places.into_iter().find(|p| p.is_dir())
}

pub(super) fn dialect(settings: &AppSettings) -> Dialect {
    settings
        .languages
        .iter()
        .find_map(|tag| Dialect::from_tag(tag))
        .unwrap_or_default()
}

pub(super) fn checkers(dialect: Dialect, cx: &mut App) -> SharedCheckers {
    if let Some(CheckersGlobal(_, found)) = cx
        .try_global::<CheckersGlobal>()
        .filter(|found| found.0 == dialect)
    {
        return found.clone();
    }
    let data_dir = cx
        .try_global::<crate::shell::Paths>()
        .map(|p| p.0.data_dir.clone());
    let task = cx
        .background_executor()
        .spawn(async move {
            let dictionaries = dictionaries_dir();
            let speller = dictionaries.as_deref().and_then(|dir| {
                EnglishSpeller::open(dir, dialect)
                    .map_err(|err| tracing::warn!(%err, "no spelling check"))
                    .ok()
            });
            if dictionaries.is_none() {
                tracing::warn!(
                    "the dictionaries folder wasn't found, so there's no spelling check"
                );
            }
            Arc::new(Checkers {
                speller: speller.map(Mutex::new),
                grammar: GrammarChecker::new(dictionaries.as_deref()),
                detector: Detector::new(),
                others: Mutex::new(HashMap::new()),
                data_dir,
            })
        })
        .shared();
    cx.set_global(CheckersGlobal(dialect, task.clone()));
    task
}

/// Sets the flag when a check's task is dropped (typing went on), so the grammar check stops
/// between paragraphs.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl WorkspaceView {
    pub(super) fn server(&self, kind: ServerKind) -> Option<&Arc<LanguageServer>> {
        self.servers
            .iter()
            .find(|s| s.kind == kind)
            .map(|s| &s.handle)
    }

    /// Takes this project's server of `kind` away (Settings is installing or removing it), for
    /// the caller to shut down; its files go without it until [`Self::start_servers`] again.
    pub(crate) fn take_server(&mut self, kind: ServerKind) -> Option<Arc<LanguageServer>> {
        let ix = self.servers.iter().position(|s| s.kind == kind)?;
        Some(self.servers.remove(ix).handle)
    }

    /// The open file's server, its URI there and its language.
    pub(super) fn doc_server(
        &self,
        ix: usize,
    ) -> Option<(&Arc<LanguageServer>, Uri, &'static str)> {
        let rel = &self.docs[ix].rel;
        let (kind, language) = language_of(rel)?;
        let uri = file_uri(&self.root.join(rel)).ok()?;
        Some((self.server(kind)?, uri, language))
    }

    /// Starts TexLab and Tinymist for the project, when it has files for them and this computer
    /// has the servers. Without one, its files go without its diagnostics.
    pub(crate) fn start_servers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted: Vec<ServerKind> = [ServerKind::TexLab, ServerKind::Tinymist]
            .into_iter()
            .filter(|kind| {
                self.server(*kind).is_none()
                    && self
                        .items
                        .iter()
                        .any(|i| language_of(&i.rel).is_some_and(|(k, _)| k == *kind))
            })
            .collect();
        if wanted.is_empty() || std::mem::replace(&mut self.servers_starting, true) {
            return;
        }
        let tools = toolchain(cx);
        let root = self.root.clone();
        // Typst Live's PDFs (session 4c): this computer's cache, never beside the source
        let live = self.cache_dir.join("live").join("$name");
        cx.spawn_in(window, async move |this, cx| {
            let Some(tools) = tools.await else { return };
            for kind in wanted {
                let config = match kind {
                    ServerKind::TexLab => tools
                        .engines
                        .built_in("texlab")
                        .or_else(|| tools.engines.find("texlab"))
                        .map(|program| ServerConfig::texlab(program, root.clone())),
                    ServerKind::Tinymist => tools.engines.tinymist().map(|program| {
                        let mut config = ServerConfig::tinymist(program, root.clone())
                            .with_env("TYPST_PACKAGE_CACHE_PATH", tools.typst_packages.clone());
                        config.settings["outputPath"] = live.to_string_lossy().into();
                        config
                    }),
                };
                let Some(config) = config else {
                    tracing::info!(?kind, "this computer doesn't have the language server");
                    continue;
                };
                match spawn_tokio(LanguageServer::start(config)).await {
                    Ok(Ok((server, events))) => {
                        let _ = this.update_in(cx, |this, window, cx| {
                            this.server_started(kind, server, events, window, cx);
                        });
                    }
                    Ok(Err(err)) => tracing::warn!(%err, ?kind, "the language server didn't start"),
                    Err(err) => tracing::warn!(%err, ?kind, "the language server didn't start"),
                }
            }
            let _ = this.update(cx, |this, _| this.servers_starting = false);
        })
        .detach();
    }

    pub(super) fn server_started(
        &mut self,
        kind: ServerKind,
        server: LanguageServer,
        mut events: tokio::sync::mpsc::UnboundedReceiver<LspEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        tracing::info!(?kind, "language server started");
        let server = Arc::new(server);
        let pump = cx.spawn_in(window, async move |this, cx| {
            while let Some(event) = events.recv().await {
                let sent = this.update_in(cx, |this, window, cx| match event {
                    LspEvent::Diagnostics(params) => this.lsp_diagnostics(&params, cx),
                    LspEvent::Failed { message } => {
                        tracing::warn!(?kind, message, "the language server stopped for good");
                        this.server_failed(kind, window, cx);
                    }
                    LspEvent::TypstWords {
                        path,
                        words,
                        chars,
                        cjk_chars,
                    } => this.typst_words(&path, words, chars, cjk_chars, cx),
                    _ => {}
                });
                if sent.is_err() {
                    break;
                }
            }
        });
        self.servers.push(Server {
            kind,
            handle: server.clone(),
            _events: pump,
        });
        for ix in 0..self.docs.len() {
            self.lsp_open(ix, cx);
        }
        // the whole project is checked from its main file, open or not
        if let Some(main) = self.compile_target().map(|m| self.root.join(m))
            && language_of(&main).is_some_and(|(k, _)| k == kind)
        {
            cx.background_executor()
                .spawn(async move {
                    let pinned = spawn_tokio(async move { server.pin_main(&main).await }).await;
                    if let Ok(Err(err)) = pinned {
                        tracing::debug!(%err, "the language server didn't take the main file");
                    }
                })
                .detach();
        }
    }

    /// The server gave up: what it said about the files goes, and the user can start it again.
    fn server_failed(&mut self, kind: ServerKind, window: &mut Window, cx: &mut Context<Self>) {
        let its = |rel: &Path| language_of(rel).is_some_and(|(k, _)| k == kind);
        self.forget_texlab(|rel| its(Path::new(rel)));
        for ix in 0..self.docs.len() {
            if its(&self.docs[ix].rel) {
                self.docs[ix].marks.lsp.clear();
                self.show_marks(ix, cx);
            }
        }
        let language = match kind {
            ServerKind::TexLab => "LaTeX",
            ServerKind::Tinymist => "Typst",
        };
        let message = tr_fill(cx, Key::CheckingStopped, &[("language", &language)]);
        let label = tr(cx, Key::StartAgain);
        let this = cx.entity().downgrade();
        show_action(window, cx, message, label, move |window, cx| {
            let _ = this.update(cx, |this, cx| {
                this.take_server(kind);
                this.start_servers(window, cx);
            });
        });
    }

    fn lsp_open(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some((server, uri, language)) = self.doc_server(ix) else {
            return;
        };
        let text = self.docs[ix].document.read(cx).buffer().text();
        server.did_open(uri, language, 1, text);
        self.docs[ix].lsp_version = 1;
    }

    pub(super) fn lsp_diagnostics(
        &mut self,
        params: &PublishDiagnosticsParams,
        cx: &mut Context<Self>,
    ) {
        self.keep_texlab(&params.uri, &params.diagnostics);
        let ix = (0..self.docs.len()).find(|&ix| {
            file_uri(&self.root.join(&self.docs[ix].rel)).is_ok_and(|uri| uri == params.uri)
        });
        let Some(ix) = ix else { return };
        // about the text before an edit: the marks there have moved with it, and the next report follows
        if params
            .version
            .is_some_and(|v| v != self.docs[ix].lsp_version)
        {
            return;
        }
        let marks = lsp_marks(
            self.docs[ix].document.read(cx).buffer(),
            &params.diagnostics,
        );
        self.docs[ix].marks.lsp = marks;
        self.show_marks(ix, cx);
    }

    /// A file was opened: the server hears of it, the last compile's marks come back, and it
    /// is checked.
    pub(super) fn doc_opened(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.lsp_open(ix, cx);
        self.give_words(ix, cx);
        if ix == 0 {
            self.reload_language_words(cx);
            self.load_project_languages(window, cx);
        }
        self.mark_compile(ix, cx);
        self.schedule_check(ix, Duration::ZERO, window, cx);
        self.start_servers(window, cx);
        self.grammar_reopened(ix, window, cx);
        self.land(window, cx);
    }

    pub(super) fn doc_edited(
        &mut self,
        ix: usize,
        changes: &[Change],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((server, uri, _)) = self.doc_server(ix)
            && self.docs[ix].lsp_version > 0
        {
            let version = self.docs[ix].lsp_version + 1;
            server.did_change(&uri, version, changes.iter().map(content_change).collect());
            self.docs[ix].lsp_version = version;
        }
        self.schedule_check(ix, CHECK_PAUSE, window, cx);
        self.insights_edited(cx);
        self.grammar_edited(ix, changes, cx);
        self.todos_edited(cx);
        self.review_edited(cx);
        self.setup_edited(ix, cx);
        self.edited = true;
        self.schedule_auto_compile(window, cx);
    }

    pub(super) fn doc_saved(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some((server, uri, _)) = self.doc_server(ix)
            && self.docs[ix].lsp_version > 0
        {
            server.did_save(&uri);
        }
        // its labels, commands and keys, for the other files' completions
        self.reload_language_words(cx);
        self.github_saved(cx);
        if self.docs[ix].rel.extension().is_some_and(|e| e == "bib") {
            self.zotero_follow(cx);
        }
    }

    pub(super) fn doc_closed(&mut self, ix: usize) {
        if let Some((server, uri, _)) = self.doc_server(ix) {
            server.did_close(&uri);
        }
    }

    /// An open file has another name: its server closes the old one and opens the new (another server's or
    /// none, by its type), and it is coloured and checked as what it is now.
    pub(super) fn doc_moved(
        &mut self,
        ix: usize,
        to: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.doc_closed(ix);
        let doc = &mut self.docs[ix];
        doc.rel = to;
        doc.lsp_version = 0;
        doc.marks.lsp.clear();
        doc.marks.spelling.clear();
        doc.marks.grammar.clear();
        let language = spectrum_editor::Language::from_path(&doc.rel);
        doc.document
            .clone()
            .update(cx, |d, cx| d.set_language(language, cx));
        self.lsp_open(ix, cx);
        self.give_words(ix, cx);
        self.mark_compile(ix, cx);
        self.schedule_check(ix, Duration::ZERO, window, cx);
        // a project's first file of its type may need its server now
        self.start_servers(window, cx);
    }

    /// Checks a file's spelling and grammar once typing has paused for `pause`.
    pub(super) fn schedule_check(
        &mut self,
        ix: usize,
        pause: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rel = &self.docs[ix].rel;
        let kind = DocKind::from_path(rel);
        let text_file = rel
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("txt"));
        let spell = self.settings.spell_check;
        let grammar = self.settings.english_grammar == EnglishGrammar::Harper;
        // plain text is checked in .txt files only, not in .bib, .sty or code
        if (kind == DocKind::Plain && !text_file) || !(spell || grammar) {
            return;
        }
        let own_set = self.own_word_set();
        let own_words = self.lang.own_words.clone();
        let options = GrammarOptions {
            dialect: dialect(&self.settings),
            oxford: match self.settings.oxford_comma {
                settings::OxfordComma::Avoid => OxfordComma::Avoid,
                settings::OxfordComma::Require => OxfordComma::Require,
                settings::OxfordComma::Off => OxfordComma::Off,
            },
            style: self.settings.grammar_style,
            ignored_rules: self.lang.ignored_rules.to_vec(),
            runs: None,
        };
        let languages = self.effective_languages();
        let loading = checkers(options.dialect, cx);
        let document = self.docs[ix].document.downgrade();
        self.docs[ix].check = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let checkers = loading.await;
            let Ok((text, version)) =
                document.read_with(cx, |d, _| (d.buffer().text(), d.document().version()))
            else {
                return;
            };
            let stop = Arc::new(AtomicBool::new(false));
            let _stop_on_drop = StopOnDrop(stop.clone());
            let len = text.len();
            let (spelling, grammar) = cx
                .background_executor()
                .spawn(async move {
                    // each paragraph in its listed language (session 5d)
                    let runs = language_runs(&checkers, &text, kind, &languages);
                    let mut spelling = if spell {
                        languages::spell_by_language(&checkers, &text, kind, &runs, &languages)
                    } else {
                        Vec::new()
                    };
                    // the user's and the project's words
                    spelling.retain(|l| {
                        !text
                            .get(l.range.clone())
                            .is_some_and(|word| super::words::is_own(word, &own_set))
                    });
                    let mut grammar_lints = Vec::new();
                    if grammar {
                        for (dialect, runs) in languages::english_runs(&runs) {
                            let options = GrammarOptions {
                                dialect,
                                runs: Some(runs),
                                ..options.clone()
                            };
                            grammar_lints.extend(
                                checkers
                                    .grammar
                                    .check(&text, kind, &options, &own_words, &stop)
                                    .lints,
                            );
                        }
                        grammar_lints.sort_by_key(|l| l.range.start);
                    }
                    let grammar = grammar_lints;
                    (spelling, grammar)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let ix = this
                    .docs
                    .iter()
                    .position(|d| d.document.downgrade() == document);
                // typed into since: the check that edit started answers instead
                let Some(ix) = ix
                    .filter(|&ix| this.docs[ix].document.read(cx).document().version() == version)
                else {
                    return;
                };
                let marks = &mut this.docs[ix].marks;
                marks.spelling = lint_marks(spelling, SquiggleKind::Spelling, len);
                marks.grammar = lint_marks(grammar, SquiggleKind::Grammar, len);
                this.show_marks(ix, cx);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectrum_editor::{Document, Edit, SelectionSet, Transaction};
    use std::time::Instant;

    #[test]
    fn edits_reach_the_server_in_utf16() {
        let mut document = Document::from_text("a 😀 b\nsecond\n");
        let at = "a 😀 ".len();
        let applied = document.apply(
            Transaction::new(vec![Edit::new(at..at + 1, "bee")]),
            &SelectionSet::default(),
            Instant::now(),
        );
        let change = content_change(&applied.changes[0]);
        let range = change.range.unwrap();
        // the emoji is two UTF-16 units
        assert_eq!((range.start.line, range.start.character), (0, 5));
        assert_eq!((range.end.line, range.end.character), (0, 6));
        assert_eq!(change.text, "bee");
    }

    #[test]
    fn server_diagnostics_become_underlines() {
        let document = Document::from_text("a 😀 \\ref{nowhere} b\n");
        let at = |line, character| Position { line, character };
        let diagnostic = |start, end, severity| lsp_types::Diagnostic {
            range: lsp_types::Range { start, end },
            severity,
            message: "Undefined reference".into(),
            ..Default::default()
        };
        let squiggles = lsp_marks(
            document.buffer(),
            &[
                diagnostic(at(0, 5), at(0, 18), Some(DiagnosticSeverity::WARNING)),
                // no width: the word there
                diagnostic(at(0, 5), at(0, 5), None),
            ],
        );
        let text = document.buffer().text();
        assert_eq!(&text[squiggles[0].squiggle.range.clone()], "\\ref{nowhere}");
        assert_eq!(squiggles[0].squiggle.kind, SquiggleKind::Warning);
        assert_eq!(
            squiggles[0].note,
            Note::Message("Undefined reference".into())
        );
        assert_eq!(&text[squiggles[1].squiggle.range.clone()], "\\ref{nowhere}");
        assert_eq!(squiggles[1].squiggle.kind, SquiggleKind::Error);
    }

    /// checkers-07, from the 3.1 audit.
    #[test]
    fn a_word_goes_to_the_listed_language_of_its_script() {
        let dictionaries = dictionaries_dir().unwrap();
        let speller = EnglishSpeller::open(&dictionaries, Dialect::default()).unwrap();
        let checkers = Checkers {
            speller: Some(Mutex::new(speller)),
            grammar: GrammarChecker::new(Some(&dictionaries)),
            detector: Detector::new(),
            others: Mutex::new(HashMap::new()),
            data_dir: None,
        };
        let marked = |text: &str, languages: &[&str]| {
            let languages: Vec<String> = languages.iter().map(|&l| l.to_owned()).collect();
            let runs = language_runs(&checkers, text, DocKind::Plain, &languages);
            languages::spell_by_language(&checkers, text, DocKind::Plain, &runs, &languages)
                .into_iter()
                .map(|l| text[l.range].to_owned())
                .collect::<Vec<_>>()
        };
        let english = "We looked at the mistaek in the second chapter of this report.";
        assert_eq!(marked(english, &["en-AU", "zh-TW"]), ["mistaek"]);
        let chinese = "我們研究了這個問題的歷史，並且提出一個新的 mistaek 方法來解決。";
        assert_eq!(marked(chinese, &["en-AU", "zh-TW"]), ["mistaek"]);
        // a word in a third script isn't English, in either paragraph
        let russian = "We looked at the слово in the second chapter of this mistaek report.";
        assert_eq!(marked(russian, &["en-AU", "ru"]), ["mistaek"]);
        // English isn't the first Latin language listed: its dictionary isn't the one to ask
        assert_eq!(
            marked(chinese, &["de", "en-AU", "zh-TW"]),
            Vec::<String>::new()
        );
    }

    /// checkers-10, from the 3.1 audit. The dictionaries are a few words each, in place of downloaded ones.
    #[test]
    fn a_downloaded_language_is_checked_by_the_rules_english_is() {
        use spectrum_checkers::catalogue::{Catalogue, downloads_dir};

        let data = tempfile::tempdir().unwrap();
        for (tag, words) in [
            (
                "ca",
                "la casa és gran i bona aquí amb del té un l'aigua col·legi",
            ),
            ("de", "der Weg ist lang und Herz Lungen usw."),
            ("he", "שלום עולם צה\"ל"),
        ] {
            let d = Catalogue::bundled().entry(tag).unwrap().download().unwrap();
            let folder = downloads_dir(data.path()).join(tag);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("dictionary.aff"), "SET UTF-8\n").unwrap();
            let words: Vec<&str> = words.split(' ').collect();
            let dic = format!("{}\n{}\n", words.len(), words.join("\n"));
            std::fs::write(folder.join("dictionary.dic"), dic).unwrap();
            let source = serde_json::json!({
                "tag": tag, "source": d.source, "commit": d.commit,
                "files": {
                    "dictionary.aff": d.files.aff.sha256(),
                    "dictionary.dic": d.files.dic.sha256(),
                    "LICENSE": d.files.licence.sha256(),
                }
            });
            std::fs::write(folder.join("source.json"), source.to_string()).unwrap();
        }
        let dictionaries = dictionaries_dir().unwrap();
        let checkers = Checkers {
            speller: Some(Mutex::new(
                EnglishSpeller::open(&dictionaries, Dialect::default()).unwrap(),
            )),
            grammar: GrammarChecker::new(Some(&dictionaries)),
            detector: Detector::new(),
            others: Mutex::new(HashMap::new()),
            data_dir: Some(data.path().to_owned()),
        };
        let marked = |text: &str, kind: DocKind, languages: &[&str]| {
            let languages: Vec<String> = languages.iter().map(|&l| l.to_owned()).collect();
            let runs = language_runs(&checkers, text, kind, &languages);
            languages::spell_by_language(&checkers, text, kind, &runs, &languages)
                .into_iter()
                .map(|l| text[l.range].to_owned())
                .collect::<Vec<_>>()
        };
        // a curly apostrophe, the supplement's names, a camelCase one and the marks that join letters; the real
        // mistakes among them are found
        let catalan = "研究 😀 L’aigua del col·legi és bonna amb LaTeX, arXiv i iPhone, i la ‘casa’ té un errror.";
        assert_eq!(
            marked(catalan, DocKind::Plain, &["ca"]),
            ["bonna", "errror"]
        );
        let german = "Der Weg ist Herz-Lungen-lang usw. und lank.";
        assert_eq!(marked(german, DocKind::Plain, &["de"]), ["lank"]);
        // a script with no capitals isn't all acronyms
        assert_eq!(
            marked("שלום עולם צה\"ל שלוום", DocKind::Plain, &["he"]),
            ["שלוום"]
        );
        // words no dictionary is asked about have no say in which language it is
        let short = "La casa és gran, NASA HTTP TCP IP PDF UTF.";
        assert_eq!(
            marked(short, DocKind::Plain, &["en-AU", "ca"]),
            Vec::<String>::new()
        );
        let offered = checkers
            .other("ca")
            .unwrap()
            .lock()
            .unwrap()
            .suggest("col·leggi");
        assert_eq!(offered, ["col·legi"]);

        // checkers-18: a dictionary that didn't open isn't opened again for every word, only once it is replaced
        let folder = downloads_dir(data.path()).join("de");
        let good = std::fs::read(folder.join("dictionary.aff")).unwrap();
        checkers.others.lock().unwrap().clear();
        std::fs::remove_file(folder.join("dictionary.aff")).unwrap();
        std::fs::create_dir(folder.join("dictionary.aff")).unwrap();
        assert!(checkers.other("de").is_none());
        assert!(
            checkers.others.lock().unwrap().contains_key("de"),
            "remembered"
        );
        std::fs::remove_dir(folder.join("dictionary.aff")).unwrap();
        std::fs::write(folder.join("dictionary.aff"), good).unwrap();
        assert!(checkers.other("de").is_some());
        // nor is one that isn't downloaded looked for in its folder again
        assert!(checkers.other("fr").is_none());
        assert!(checkers.others.lock().unwrap().contains_key("fr"));
    }

    #[test]
    fn files_go_to_their_server() {
        assert_eq!(
            language_of(Path::new("refs.bib")),
            Some((ServerKind::TexLab, "bibtex"))
        );
        assert_eq!(
            language_of(Path::new("main.typ")),
            Some((ServerKind::Tinymist, "typst"))
        );
        assert_eq!(language_of(Path::new("notes.md")), None);
    }
}
