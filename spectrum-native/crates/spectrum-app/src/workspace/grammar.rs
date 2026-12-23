//! Check grammar in the PDF's place (session 5d): `CheckGrammar` (⇧⌘; / Shift+Ctrl+;), the toolbar's Grammar
//! button and the palette show or hide the panel, which checks the open file each paragraph in its listed
//! language. English goes to Harper (or LanguageTool, if chosen); other languages to LanguageTool when it's on
//! this computer, started locally for the check. Fixes go through the editor (one undo step each); Ignore rule
//! writes 2.8's files (`.spectrum/grammar.json` for Harper, `languageToolIgnored` in `.spectrum/settings.json`).

use super::checks::{Checkers, checkers, dialect};
use super::marks::{Mark, Note};
use super::{Jump, WorkspaceView};
use crate::actions::CheckGrammar;
use crate::grammar::{
    Coverage, CoverageState, Engine, GrammarEvent, GrammarPanel, GrammarResult, Issue, State,
};
use crate::runtime::spawn_tokio;
use gpui_kit::{AppContext, Context, Entity, Subscription, Task, WeakEntity, Window};
use spectrum_checkers::catalogue::{Catalogue, DictionaryState, dictionary_state};
use spectrum_checkers::detect::LanguageRuns;
use spectrum_checkers::install::{LanguageToolPins, installed_java, languagetool_folder};
use spectrum_checkers::{
    Dialect, DocKind, GrammarOptions, GrammarReport, LanguageTool, LanguageToolOptions, Lint,
    OxfordComma, ServerError, languagetool_on,
};
use spectrum_core::settings::{self, EnglishGrammar};
use spectrum_editor::{Change, Edit, SharedDocument, Squiggle, SquiggleKind, Transaction};
use spectrum_i18n::research::Key;
use spectrum_ui::tr;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A file edited during a check is checked again up to this size; a longer one keeps its results.
const RECHECK_BYTES: usize = 200_000;

/// What checks a language's grammar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Route {
    Harper(Dialect),
    /// LanguageTool's code; English falls back to Harper when LanguageTool can't check.
    LanguageTool {
        code: String,
        english: Option<Dialect>,
    },
    None,
}

/// As 2.8: LanguageTool for a language it reads that Harper doesn't (or English, if chosen), else Harper for
/// English, else nothing.
pub(super) fn route(tag: &str, english_grammar: EnglishGrammar) -> Route {
    let english = Dialect::from_tag(tag);
    let code = Catalogue::bundled()
        .entry(tag)
        .and_then(|e| e.language_tool.clone());
    match (code, english) {
        (Some(code), None) => Route::LanguageTool {
            code,
            english: None,
        },
        (Some(code), Some(d)) if english_grammar == EnglishGrammar::LanguageTool => {
            Route::LanguageTool {
                code,
                english: Some(d),
            }
        }
        (_, Some(d)) => Route::Harper(d),
        (None, None) => Route::None,
    }
}

/// The checked file, and the check running.
pub(super) struct Grammar {
    panel: Entity<GrammarPanel>,
    open: bool,
    rel: Option<PathBuf>,
    document: Option<WeakEntity<SharedDocument>>,
    cancel: Arc<AtomicBool>,
    task: Task<()>,
    _subscription: Subscription,
}

/// The project closed: the check ends with it.
impl Drop for Grammar {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// The settings a check reads.
#[derive(Clone)]
struct Ask {
    text: String,
    kind: DocKind,
    languages: Vec<String>,
    english_grammar: EnglishGrammar,
    harper: GrammarOptions,
    own_words: Arc<Vec<String>>,
    root: PathBuf,
    data_dir: Option<PathBuf>,
}

/// LanguageTool's ignored rules by language, from `languageToolIgnored` (`{ "de:RULE": true }`).
pub(super) fn languagetool_ignored(root: &Path) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let Ok(project) = settings::read_project_settings(root) else {
        return out;
    };
    if let Some(map) = project
        .extra
        .get("languageToolIgnored")
        .and_then(|v| v.as_object())
    {
        for (key, on) in map {
            if let (Some((lang, rule)), true) = (key.split_once(':'), on == true) {
                out.entry(lang.to_owned())
                    .or_default()
                    .push(rule.to_owned());
            }
        }
    }
    out
}

/// Ignores a LanguageTool rule for its language in this project (one key per rule, so two computers merge).
pub(super) fn ignore_languagetool_rule(root: &Path, lang: &str, rule: &str) -> std::io::Result<()> {
    let key = format!(
        "{}:{}",
        lang.chars().take(20).collect::<String>(),
        rule.chars().take(200).collect::<String>()
    );
    settings::update_project_settings(root, |s| {
        let entry = s
            .extra
            .entry("languageToolIgnored".to_owned())
            .or_insert_with(|| serde_json::json!({}));
        if !entry.is_object() {
            *entry = serde_json::json!({});
        }
        if let Some(map) = entry.as_object_mut() {
            map.insert(key, serde_json::Value::Bool(true));
        }
    })
    .map(|_| ())
    .map_err(|e| std::io::Error::other(e.to_string()))
}

/// What Harper files as style; shown only with style suggestions (LanguageTool's are filtered the same way).
fn is_style(kind: &str) -> bool {
    matches!(
        kind,
        "Style" | "Readability" | "Enhancement" | "Redundancy" | "Formatting"
    )
}

fn harper_check(
    checkers: &Checkers,
    ask: &Ask,
    dialect: Dialect,
    runs: Vec<std::ops::Range<usize>>,
    cancel: &AtomicBool,
) -> (Vec<Lint>, usize, usize) {
    let options = GrammarOptions {
        dialect,
        runs: Some(runs),
        ..ask.harper.clone()
    };
    let report = checkers
        .grammar
        .check(&ask.text, ask.kind, &options, &ask.own_words, cancel);
    (report.lints, report.parts, report.done)
}

/// The whole check: detection and Harper off the UI thread, LanguageTool on the Tokio runtime.
#[allow(clippy::too_many_lines)]
async fn check(
    checkers: Arc<Checkers>,
    ask: Ask,
    cancel: Arc<AtomicBool>,
    server: Arc<spectrum_checkers::LocalServer>,
    background: gpui_kit::BackgroundExecutor,
) -> GrammarResult {
    let (runs, lt_ignored, lt_on) = {
        let (checkers, ask) = (checkers.clone(), ask.clone());
        background
            .spawn(async move {
                let runs =
                    super::checks::language_runs(&checkers, &ask.text, ask.kind, &ask.languages);
                let on = ask.data_dir.as_deref().is_some_and(languagetool_on);
                (runs, languagetool_ignored(&ask.root), on)
            })
            .await
    };
    let mut result = GrammarResult::default();
    let mut found: Vec<(Lint, String, Engine)> = Vec::new();
    for lang in runs.languages() {
        let pieces = runs.runs_of(&lang);
        let mut coverage = Coverage {
            lang: lang.clone(),
            engine: None,
            pieces: pieces.len(),
            parts: 0,
            done: 0,
            state: CoverageState::NoChecker,
            message: String::new(),
            fallback: None,
        };
        let mut harper = match route(&lang, ask.english_grammar) {
            Route::None => None,
            Route::Harper(d) => Some(d),
            Route::LanguageTool { code, english } => {
                let checked = languagetool_check(
                    &ask,
                    &runs,
                    &lang,
                    code,
                    &lt_ignored,
                    lt_on,
                    &server,
                    &cancel,
                )
                .await;
                match checked {
                    Ok((lints, parts, done, failure)) => {
                        let cancelled = done < parts && failure.is_none();
                        coverage.engine = Some(Engine::LanguageTool);
                        (coverage.parts, coverage.done) = (parts, done);
                        coverage.state = if let Some(message) = failure {
                            coverage.message = message;
                            CoverageState::Failed
                        } else if cancelled {
                            // the note says it, in the UI's words, from `done` and `parts`
                            coverage.message.clear();
                            CoverageState::Cancelled
                        } else {
                            CoverageState::Checked
                        };
                        found.extend(
                            lints
                                .into_iter()
                                .map(|l| (l, lang.clone(), Engine::LanguageTool)),
                        );
                        // English LanguageTool failed on still goes to Harper
                        match (coverage.state, english) {
                            (CoverageState::Failed, Some(d)) => {
                                coverage.fallback =
                                    Some((CoverageState::Failed, coverage.message.clone()));
                                Some(d)
                            }
                            _ => None,
                        }
                    }
                    Err((state, message)) => {
                        if let Some(d) = english {
                            coverage.fallback = Some((state, message));
                            Some(d)
                        } else {
                            coverage.engine = Some(Engine::LanguageTool);
                            coverage.state = state;
                            coverage.message = message;
                            None
                        }
                    }
                }
            }
        };
        if let Some(d) = harper.take() {
            let (checkers, ask, cancel) = (checkers.clone(), ask.clone(), cancel.clone());
            let (lints, parts, done) = background
                .spawn(async move { harper_check(&checkers, &ask, d, pieces, &cancel) })
                .await;
            coverage.engine = Some(Engine::Harper);
            (coverage.parts, coverage.done) = (parts, done);
            coverage.state = if done < parts {
                coverage.message.clear();
                CoverageState::Cancelled
            } else {
                CoverageState::Checked
            };
            found.extend(lints.into_iter().map(|l| (l, lang.clone(), Engine::Harper)));
        }
        result.coverage.push(coverage);
    }
    let style = ask.harper.style;
    found.retain(|(l, _, engine)| {
        *engine == Engine::Harper
            || matches!(l.rule.as_str(), "OxfordComma" | "NoOxfordComma")
            || style
            || !is_style(&l.kind)
    });
    found.sort_by_key(|(l, _, _)| l.range.start);
    result.issues = found
        .into_iter()
        .enumerate()
        .map(|(id, (lint, lang, engine))| Issue {
            id,
            lint,
            lang,
            engine,
        })
        .collect();
    result
}

/// Whether a dictionary here spells `lang`, so LanguageTool leaves its spelling alone.
fn spelt(data: &Path, lang: &str) -> bool {
    Catalogue::bundled().entry(lang).is_some_and(|e| {
        matches!(
            dictionary_state(data, e),
            DictionaryState::Bundled | DictionaryState::Downloaded
        )
    })
}

/// `work`'s result, or `None` as soon as the check is cancelled: `work` is dropped then, and with it the
/// request under way or the server still starting.
async fn unless_cancelled<T>(work: impl Future<Output = T>, cancel: &AtomicBool) -> Option<T> {
    let cancelled = async {
        // ponytail: looks at the flag ten times a second; a token if Harper ever takes one too
        while !cancel.load(Ordering::Relaxed) {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    };
    tokio::select! {
        done = work => Some(done),
        () = cancelled => None,
    }
}

/// One language's runs through the local LanguageTool: `(lints, parts, done, failure)`, or why it couldn't
/// check at all.
#[allow(clippy::too_many_arguments)]
async fn languagetool_check(
    ask: &Ask,
    runs: &LanguageRuns,
    lang: &str,
    code: String,
    ignored: &HashMap<String, Vec<String>>,
    on: bool,
    server: &Arc<spectrum_checkers::LocalServer>,
    cancel: &Arc<AtomicBool>,
) -> Result<(Vec<Lint>, usize, usize, Option<String>), (CoverageState, String)> {
    if !on {
        return Err((CoverageState::Off, String::new()));
    }
    let Some(data) = ask.data_dir.clone() else {
        return Err((CoverageState::Off, String::new()));
    };
    let pins = LanguageToolPins::bundled();
    let options = LanguageToolOptions {
        language: code,
        disabled_rules: ignored.get(lang).cloned().unwrap_or_default(),
        spelt: spelt(&data, lang),
        style: ask.harper.style,
        runs: Some(runs.runs_of(lang)),
    };
    let (server, cancel, text, kind) = (server.clone(), cancel.clone(), ask.text.clone(), ask.kind);
    let answer = spawn_tokio(async move {
        let work = async {
            let java = installed_java(&data, &pins);
            let url = server
                .ensure(java.as_deref(), &languagetool_folder(&data, &pins))
                .await?;
            let report = LanguageTool::new(url)
                .check(&text, kind, &options, &cancel)
                .await;
            server.touch().await;
            Ok::<_, ServerError>(report)
        };
        unless_cancelled(work, &cancel)
            .await
            .unwrap_or_else(|| Ok(GrammarReport::default()))
    })
    .await;
    match answer {
        Ok(Ok(report)) => Ok((report.lints, report.parts, report.done, report.failure)),
        Ok(Err(ServerError::NotDownloaded)) => Err((CoverageState::NotDownloaded, String::new())),
        Ok(Err(err)) => Err((CoverageState::Failed, err.words())),
        Err(err) => Err((CoverageState::Failed, err.to_string())),
    }
}

/// The project's own language list (`.spectrum/settings.json` › `language.languages`, 2.8's format, so it
/// travels with the project), or None when it uses the user's.
pub fn project_languages(root: &Path) -> Option<Vec<String>> {
    let project = settings::read_project_settings(root).ok()?;
    let list = project.language?.get("languages")?.as_array()?.clone();
    Some(
        list.into_iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
    )
}

/// Gives the project its own list (Some) or back to the user's (None).
pub fn set_project_languages(root: &Path, list: Option<Vec<String>>) -> std::io::Result<()> {
    settings::update_project_settings(root, |s| {
        let mut language = s
            .language
            .take()
            .filter(serde_json::Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}));
        language["languages"] = list.map_or(serde_json::Value::Null, |l| serde_json::json!(l));
        let empty = language
            .as_object()
            .is_some_and(|m| m.values().all(serde_json::Value::is_null));
        s.language = (!empty).then_some(language);
    })
    .map(|_| ())
    .map_err(|e| std::io::Error::other(e.to_string()))
}

impl WorkspaceView {
    /// The language list in effect: the project's own, else the user's.
    pub fn effective_languages(&self) -> Vec<String> {
        Catalogue::bundled().listed(
            self.project_languages
                .as_ref()
                .unwrap_or(&self.settings.languages),
        )
    }

    /// Reads the project's own list again (on open, and when Settings changes); the checks run again when it
    /// changed.
    pub(super) fn load_project_languages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let read = cx
            .background_executor()
            .spawn(async move { project_languages(&root) });
        cx.spawn_in(window, async move |this, cx| {
            let list = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.project_languages != list {
                    this.project_languages = list;
                    this.recheck_with_new_words(window, cx);
                }
            });
        })
        .detach();
    }

    pub fn grammar_open(&self) -> bool {
        self.grammar.as_ref().is_some_and(|g| g.open)
    }

    pub fn grammar(&self) -> Option<&Entity<GrammarPanel>> {
        self.grammar.as_ref().map(|g| &g.panel)
    }

    /// Shows the grammar panel in the PDF's place and checks the open file, or the PDF again.
    pub fn set_grammar_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.grammar.is_none() {
            if !open {
                return;
            }
            let panel = cx.new(GrammarPanel::new);
            let subscription = cx.subscribe_in(&panel, window, |this, _, event, window, cx| {
                this.grammar_event(event, window, cx);
            });
            self.grammar = Some(Grammar {
                panel,
                open: false,
                rel: None,
                document: None,
                cancel: Arc::new(AtomicBool::new(false)),
                task: Task::ready(()),
                _subscription: subscription,
            });
        }
        if open && self.insights_open() {
            self.set_insights_open(false, window, cx);
        }
        if let Some(g) = &mut self.grammar {
            g.open = open;
        }
        if open {
            self.show_pdf_pane(cx);
            self.run_grammar_check(window, cx);
        } else {
            self.stop_grammar(cx);
        }
        cx.notify();
    }

    pub(super) fn on_check_grammar(
        &mut self,
        _: &CheckGrammar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_grammar_open(!self.grammar_open(), window, cx);
    }

    /// The panel closed: the check stops and its underlines go.
    fn stop_grammar(&mut self, cx: &mut Context<Self>) {
        let Some(g) = &mut self.grammar else { return };
        g.cancel.store(true, Ordering::Relaxed);
        g.task = Task::ready(());
        let rel = g.rel.take();
        if let Some(ix) = rel.and_then(|rel| self.docs.iter().position(|d| d.rel == rel)) {
            self.docs[ix].marks.panel.clear();
            self.show_marks(ix, cx);
        }
    }

    fn checked_doc(&self) -> Option<usize> {
        let g = self.grammar.as_ref()?;
        // the text that was checked, not its file: closed and opened again, it is another
        let document = g.document.as_ref()?.upgrade()?;
        self.docs.iter().position(|d| d.document == document)
    }

    /// The panel's issues as the checked file's underlines.
    fn show_grammar_marks(&mut self, cx: &mut Context<Self>) {
        let (Some(ix), Some(panel)) = (self.checked_doc(), self.grammar().cloned()) else {
            return;
        };
        let len = self.docs[ix].document.read(cx).buffer().len();
        self.docs[ix].marks.panel = panel
            .read(cx)
            .issues()
            .iter()
            .filter(|i| i.lint.range.start < i.lint.range.end && i.lint.range.end <= len)
            .map(|i| Mark {
                squiggle: Squiggle {
                    range: i.lint.range.clone(),
                    kind: SquiggleKind::Grammar,
                },
                note: Note::Lint(i.lint.clone()),
            })
            .collect();
        self.show_marks(ix, cx);
    }

    /// Checks the open file (again), stopping a check under way.
    pub(super) fn run_grammar_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_grammar(cx);
        let Some(panel) = self.grammar().cloned() else {
            return;
        };
        let languages = self.effective_languages();
        let Some(doc) = self.active() else {
            panel.update(cx, |p, cx| {
                p.start(String::new(), languages, None, State::Unsupported, cx);
            });
            return;
        };
        let rel = doc.rel.clone();
        let file = rel
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let kind = DocKind::from_path(&rel);
        let plain_text = rel
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("txt"));
        let document = doc.document.clone();
        if kind == DocKind::Plain && !plain_text {
            panel.update(cx, |p, cx| {
                p.start(file, languages, None, State::Unsupported, cx);
            });
            return;
        }
        let (text, version) = {
            let d = document.read(cx);
            (d.buffer().text(), d.document().version())
        };
        let english_grammar = self.settings.english_grammar;
        let uses_lt = languages
            .iter()
            .any(|t| matches!(route(t, english_grammar), Route::LanguageTool { .. }));
        let ask = Ask {
            text,
            kind,
            languages: languages.clone(),
            english_grammar,
            harper: GrammarOptions {
                dialect: dialect(&self.settings),
                oxford: match self.settings.oxford_comma {
                    settings::OxfordComma::Avoid => OxfordComma::Avoid,
                    settings::OxfordComma::Require => OxfordComma::Require,
                    settings::OxfordComma::Off => OxfordComma::Off,
                },
                style: self.settings.grammar_style,
                ignored_rules: self.lang.ignored_rules.to_vec(),
                runs: None,
            },
            own_words: self.lang.own_words.clone(),
            root: self.root.clone(),
            data_dir: cx
                .try_global::<crate::shell::Paths>()
                .map(|p| p.0.data_dir.clone()),
        };
        let (style, oxford) = (self.settings.grammar_style, self.settings.oxford_comma);
        panel.update(cx, |p, cx| {
            p.set_rules(style, oxford, cx);
            p.start(
                file,
                languages,
                Some(document.clone()),
                State::Checking {
                    languagetool: uses_lt,
                },
                cx,
            );
        });
        let loading = checkers(ask.harper.dialect, cx);
        let server = crate::languages::server(cx);
        let cancel = Arc::new(AtomicBool::new(false));
        let background = cx.background_executor().clone();
        let weak_doc = document.downgrade();
        let task_cancel = cancel.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            let checkers = loading.await;
            let result = check(checkers, ask, task_cancel, server, background).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(panel) = this.grammar().cloned() else {
                    return;
                };
                let now = weak_doc.upgrade().map(|d| {
                    let d = d.read(cx);
                    (d.document().version(), d.buffer().len())
                });
                let edited = now.is_some_and(|(v, _)| v != version);
                let languagetool = result
                    .coverage
                    .iter()
                    .any(|c| c.engine == Some(Engine::LanguageTool) && c.done > 0);
                if edited && !languagetool && now.is_some_and(|(_, len)| len <= RECHECK_BYTES) {
                    this.run_grammar_check(window, cx);
                    return;
                }
                panel.update(cx, |p, cx| p.finish(result, edited, cx));
                this.show_grammar_marks(cx);
            });
        });
        if let Some(g) = &mut self.grammar {
            g.rel = Some(rel);
            g.document = Some(document.downgrade());
            g.cancel = cancel;
            g.task = task;
        }
    }

    /// The checked file is open again after its tab was closed: its issues are of a text that is gone, so
    /// it is checked again.
    pub(super) fn grammar_reopened(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rel = &self.docs[ix].rel;
        let checked = self.grammar.as_ref().and_then(|g| g.rel.as_ref());
        if self.grammar_open()
            && checked == Some(rel)
            && self.open_file.as_ref() == Some(rel)
            && self.checked_doc().is_none()
        {
            self.run_grammar_check(window, cx);
        }
    }

    /// The checked file was edited: the list and its underlines follow.
    pub(super) fn grammar_edited(&mut self, ix: usize, changes: &[Change], cx: &mut Context<Self>) {
        if !self.grammar_open() || self.checked_doc() != Some(ix) {
            return;
        }
        if let Some(panel) = self.grammar().cloned() {
            panel.update(cx, |p, cx| p.follow(changes, cx));
            self.show_grammar_marks(cx);
        }
    }

    fn grammar_event(&mut self, event: &GrammarEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.grammar().cloned() else {
            return;
        };
        // its tab was closed: opened, it is checked again
        if matches!(event, GrammarEvent::Select(_) | GrammarEvent::Apply(..))
            && self.checked_doc().is_none()
            && let Some(rel) = self.grammar.as_ref().and_then(|g| g.rel.clone())
        {
            self.open(&rel, window, cx);
            return;
        }
        match event {
            GrammarEvent::Select(id) => {
                let (Some(issue), Some(ix)) =
                    (panel.read(cx).issue(*id).cloned(), self.checked_doc())
                else {
                    return;
                };
                let rel = self.docs[ix].rel.clone();
                panel.update(cx, |p, cx| p.set_active(Some(*id), cx));
                self.jump_to(&rel, Jump::Range(issue.lint.range), window, cx);
            }
            GrammarEvent::Apply(id, k) => {
                let (Some(issue), Some(ix)) =
                    (panel.read(cx).issue(*id).cloned(), self.checked_doc())
                else {
                    return;
                };
                let Some(fix) = issue.lint.suggestions.get(*k) else {
                    return;
                };
                let range = issue.lint.range.clone();
                let edit = match fix {
                    spectrum_checkers::Fix::Replace(text) => Edit::new(range, text),
                    spectrum_checkers::Fix::Remove => Edit::new(range, ""),
                    spectrum_checkers::Fix::InsertAfter(text) => {
                        Edit::new(range.end..range.end, text)
                    }
                };
                panel.update(cx, |p, cx| p.drop_issues(&[*id], cx));
                self.docs[ix]
                    .editor
                    .update(cx, |e, cx| e.edit(Transaction::new(vec![edit]), cx));
                self.show_grammar_marks(cx);
            }
            GrammarEvent::IgnoreRule(id) => self.ignore_grammar_rule(*id, window, cx),
            GrammarEvent::Recheck => self.run_grammar_check(window, cx),
            GrammarEvent::Cancel => {
                // its task ends here; what it waits for sees the flag
                if let Some(g) = &mut self.grammar {
                    g.cancel.store(true, Ordering::Relaxed);
                    g.task = Task::ready(());
                }
                panel.update(cx, |p, cx| p.fail(State::Cancelled, cx));
            }
            GrammarEvent::Close => self.set_grammar_open(false, window, cx),
            GrammarEvent::OpenSettings => {
                cx.set_global(crate::settings::OpenAt(
                    crate::settings::catalogue::Pane::Language,
                ));
                window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
            }
            GrammarEvent::DownloadLanguageTool => {
                crate::languages::download_languagetool(cx);
                let notice = spectrum_core::UserNotice::new(
                    tr(cx, Key::GrammarDownloadingLanguageTool),
                    tr(cx, Key::GrammarDownloadingWhere),
                );
                spectrum_ui::show_notice(window, cx, &notice, spectrum_ui::Tone::Info);
            }
            GrammarEvent::SetStyle(on) => {
                let on = *on;
                self.save_grammar_setting(move |s| s.grammar_style = on, window, cx);
            }
            GrammarEvent::SetOxford(oxford) => {
                let oxford = *oxford;
                self.save_grammar_setting(move |s| s.oxford_comma = oxford, window, cx);
            }
        }
    }

    /// A footer switch: saved to settings, then the file is checked again with it.
    fn save_grammar_setting(
        &mut self,
        f: impl Fn(&mut settings::AppSettings) + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut next = self.settings.clone();
        f(&mut next);
        if let Some(file) = cx
            .try_global::<crate::shell::Paths>()
            .map(|p| p.0.settings_file())
        {
            crate::saving::save_or_say(cx, move || {
                settings::update_app_settings(&file, |s| f(s)).map_err(|e| e.notice())
            });
        }
        self.use_settings(next, window, cx);
        self.run_grammar_check(window, cx);
    }

    fn ignore_grammar_rule(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.grammar().cloned() else {
            return;
        };
        let Some(issue) = panel.read(cx).issue(id).cloned() else {
            return;
        };
        // LanguageTool's rules are ignored for their language only
        let same: Vec<usize> = panel
            .read(cx)
            .issues()
            .iter()
            .filter(|i| {
                i.lint.rule == issue.lint.rule
                    && i.engine == issue.engine
                    && (issue.engine == Engine::Harper || i.lang == issue.lang)
            })
            .map(|i| i.id)
            .collect();
        panel.update(cx, |p, cx| p.drop_issues(&same, cx));
        self.show_grammar_marks(cx);
        let root = self.root.clone();
        let saved = cx.background_executor().spawn(async move {
            match issue.engine {
                Engine::Harper => super::words::ignore_rule(&root, &issue.lint.rule),
                Engine::LanguageTool => {
                    ignore_languagetool_rule(&root, &issue.lang, &issue.lint.rule)
                }
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let done = saved.await;
            let _ = this.update_in(cx, |this, window, cx| match done {
                Ok(()) => this.recheck_with_new_words(window, cx),
                Err(err) => {
                    let notice = spectrum_core::UserNotice::new(
                        tr(cx, Key::GrammarCouldntSave),
                        err.to_string(),
                    );
                    spectrum_ui::show_notice(window, cx, &notice, spectrum_ui::Tone::Error);
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_language_goes_to_its_checker() {
        use EnglishGrammar::{Harper, LanguageTool as Languagetool};
        assert_eq!(route("en-AU", Harper), Route::Harper(Dialect::EnAu));
        assert_eq!(
            route("en-GB", Languagetool),
            Route::LanguageTool {
                code: "en-GB".into(),
                english: Some(Dialect::EnGb)
            }
        );
        assert_eq!(
            route("de", Harper),
            Route::LanguageTool {
                code: "de-DE".into(),
                english: None
            }
        );
        assert_eq!(route("ko", Harper), Route::None);
        assert_eq!(route("zh-TW", Harper), Route::None);
    }

    #[test]
    fn languagetool_rules_are_ignored_per_language_in_2_8s_key() {
        let dir = tempfile::tempdir().unwrap();
        ignore_languagetool_rule(dir.path(), "de", "DE_CASE").unwrap();
        ignore_languagetool_rule(dir.path(), "de", "COMMA").unwrap();
        ignore_languagetool_rule(dir.path(), "fr", "FR_X").unwrap();
        let mut ignored = languagetool_ignored(dir.path());
        ignored.get_mut("de").unwrap().sort();
        assert_eq!(ignored["de"], ["COMMA", "DE_CASE"]);
        assert_eq!(ignored["fr"], ["FR_X"]);
        let stored = std::fs::read_to_string(dir.path().join(".spectrum/settings.json")).unwrap();
        assert!(stored.contains("\"de:DE_CASE\": true"), "{stored}");
    }

    #[test]
    fn a_projects_own_list_round_trips_in_2_8s_key() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(project_languages(dir.path()), None);
        let list = vec!["en-GB".to_owned(), "de".to_owned()];
        set_project_languages(dir.path(), Some(list.clone())).unwrap();
        assert_eq!(project_languages(dir.path()), Some(list));
        let stored = std::fs::read_to_string(dir.path().join(".spectrum/settings.json")).unwrap();
        assert!(stored.contains("\"languages\""), "{stored}");
        set_project_languages(dir.path(), None).unwrap();
        assert_eq!(project_languages(dir.path()), None);
    }

    /// checkers-11
    #[test]
    fn languagetool_spells_what_no_dictionary_here_does() {
        let data = tempfile::tempdir().unwrap();
        assert!(spelt(data.path(), "en-AU"), "bundled");
        assert!(!spelt(data.path(), "de"), "not downloaded");
    }

    /// checkers-12: a server that never answers.
    #[test]
    fn a_cancelled_check_lets_go_of_what_it_waits_for() {
        crate::runtime::init().unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let (alive, gone) = std::sync::mpsc::channel::<()>();
        crate::runtime::spawn_detached(async move {
            let work = async {
                let _alive = alive;
                std::future::pending::<()>().await;
            };
            assert_eq!(unless_cancelled(work, &flag).await, None);
        });
        let wait = std::time::Duration::from_millis(300);
        assert_eq!(
            gone.recv_timeout(wait),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        );
        cancel.store(true, Ordering::Relaxed);
        assert_eq!(
            gone.recv_timeout(std::time::Duration::from_secs(5)),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected),
            "the work is dropped"
        );
    }
}
