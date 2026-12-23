//! Tools › Review in the workspace (session 7c): the panel, made when the tab first shows, and the run of its
//! groups. A run saves, reads the source off the UI thread and shows the source half at once; the groups that
//! read the PDF compile first when the last compile isn't this document's or the source is newer than its PDF
//! (never a false all-clear: what couldn't be checked says why), then read the PDF with PDFium. Verify citations
//! and the AI review run in the panel beside them. Fix with AI hands off to the Assistant, Send to agent to the agent workspace.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gpui_kit::{AppContext, Context, Entity, Subscription, Task, Window};
use spectrum_ai::assistant::Ask;
use spectrum_compile::CompileStatus;
use spectrum_i18n::research::Key as R;
use spectrum_lsp::lsp_types::{Diagnostic as LspDiagnostic, NumberOrString};
use spectrum_references::review::{
    Group, GroupResult, PdfFacts, PdfFont, PdfPage, ReviewInput, TexlabDiagnostic, document_files,
    review_gaps, run_review,
};
use spectrum_theme::ToolsTab;
use spectrum_ui::tr;

use super::compile::slashed;
use super::{CompileAsk, Jump, WorkspaceView};
use crate::review::{Check, ReviewEvent, ReviewPanel};

/// How often a run looks whether the compile it waits for has finished.
const COMPILE_POLL: Duration = Duration::from_millis(200);

/// The panel and its run.
#[derive(Default)]
pub(super) struct Review {
    panel: Option<(Entity<ReviewPanel>, Subscription)>,
    /// The groups' runs, one for each press of Run (a check waiting for its compile goes on while another
    /// is run); dropping them stops them.
    tasks: Vec<Task<()>>,
    /// TexLab's diagnostics for every project file, by project path, for References and assets.
    texlab: HashMap<String, Vec<TexlabDiagnostic>>,
    /// A model check for the AI review's Run.
    ready_task: Option<Task<()>>,
}

/// What the run reads from the workspace once the files are saved.
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts of one moment"
)]
struct Snapshot {
    /// The last compile was this document's, nothing was typed since, and it left a log.
    compiled_here: bool,
    log: String,
    failed: bool,
    pdf: Option<PathBuf>,
    diagnostics: HashMap<String, Vec<TexlabDiagnostic>>,
    anonymous: bool,
    tags: bool,
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The PDF is newer than every file the document reads and every `.bib`. Blocking.
fn pdf_is_fresh(root: &Path, doc: &str, pdf: &Path) -> bool {
    let Some(built) = modified(pdf) else {
        return false;
    };
    let bibs = spectrum_core::project::scan_tree(root)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| {
            e.rel
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("bib"))
        })
        .map(|e| e.rel);
    document_files(root, doc)
        .into_iter()
        .map(PathBuf::from)
        .chain(bibs)
        .filter_map(|rel| modified(&root.join(rel)))
        .all(|t| t <= built)
}

fn facts_of(f: spectrum_pdf::PdfFacts) -> PdfFacts {
    PdfFacts {
        version: f.version,
        encrypted: f.encrypted,
        title: f.title,
        author: f.author,
        lang: f.lang,
        outline: f.outline,
        tagged: f.tagged,
        // pdfium-render has no safe way into the structure tree's alt text
        figures_without_alt: None,
        fonts: f.fonts.map(|fonts| {
            fonts
                .into_iter()
                .map(|x| PdfFont {
                    name: x.name,
                    embedded: x.embedded,
                    type3: x.type3,
                })
                .collect()
        }),
        pages: f
            .pages
            .into_iter()
            .map(|p| PdfPage {
                width: f64::from(p.width),
                height: f64::from(p.height),
                chars: p.chars,
                small_chars: p.small_chars,
                outside: p.outside,
                text: p.text,
            })
            .collect(),
    }
}

fn texlab_of(d: &LspDiagnostic) -> TexlabDiagnostic {
    TexlabDiagnostic {
        line: d.range.start.line as usize + 1,
        col: d.range.start.character as usize + 1,
        end_line: d.range.end.line as usize + 1,
        end_col: d.range.end.character as usize + 1,
        message: d.message.clone(),
        code: match &d.code {
            Some(NumberOrString::String(s)) => s.clone(),
            Some(NumberOrString::Number(n)) => n.to_string(),
            None => String::new(),
        },
    }
}

/// `found`'s findings for `group`, with the gap the group has.
fn result_of(
    group: Group,
    doc: &str,
    found: &[spectrum_references::review::Finding],
    gap: Option<String>,
) -> GroupResult {
    GroupResult {
        doc: doc.to_owned(),
        findings: found.iter().filter(|f| f.group == group).cloned().collect(),
        gap,
        ..GroupResult::default()
    }
}

impl WorkspaceView {
    pub fn tools_tab(&self) -> ToolsTab {
        self.tools_tab
    }

    /// Shows a Tools tab (Versions arrives with session 8's panel).
    pub fn set_tools_tab(&mut self, tab: ToolsTab, window: &mut Window, cx: &mut Context<Self>) {
        self.tools_tab = tab;
        self.tools_open = true;
        if tab == ToolsTab::Review {
            self.ensure_review(window, cx);
        }
        if tab == ToolsTab::Github {
            self.ensure_github(window, cx);
        }
        if tab == ToolsTab::Versions {
            self.ensure_checkpoints(window, cx);
        }
        cx.notify();
    }

    pub fn review_panel(&self) -> Option<&Entity<ReviewPanel>> {
        self.review.panel.as_ref().map(|(p, _)| p)
    }

    pub(super) fn ensure_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let doc = self.compile_target().map(|d| slashed(&d));
        if let Some(panel) = self.review_panel().cloned() {
            panel.update(cx, |p, cx| p.set_doc(doc, cx));
            return;
        }
        let (root, source) = (self.root.clone(), self.source(cx));
        let panel = cx.new(|cx| ReviewPanel::new(root, source, cx));
        panel.update(cx, |p, cx| p.set_doc(doc, cx));
        let subscription = cx.subscribe_in(&panel, window, Self::on_review_event);
        self.review.panel = Some((panel, subscription));
        self.check_review_model(cx);
    }

    /// Whether the AI review can run: a test's model, or a main model set up in Settings (read off the UI thread).
    pub(super) fn check_review_model(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.review_panel().cloned() else {
            return;
        };
        if self.assistant_source.is_some() {
            panel.update(cx, |p, cx| p.set_ai_ready(true, cx));
            return;
        }
        let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
        let check = cx.background_spawn(async move {
            let paths = paths?;
            let settings =
                spectrum_core::settings::load_app_settings(&paths.settings_file()).ok()?;
            let keys = spectrum_core::keystore::KeyStore::new(
                spectrum_core::keystore::SystemSecretStore::new(&paths),
            );
            let config =
                spectrum_ai::role_config(&settings, spectrum_ai::ModelRole::Main, &keys).ok()?;
            Some(!config.api_key.is_empty() || spectrum_ai::is_local_model(&config.endpoint))
        });
        self.review.ready_task = Some(cx.spawn(async move |_, cx| {
            let ready = check.await.unwrap_or(false);
            panel.update(cx, |p, cx| p.set_ai_ready(ready, cx));
        }));
    }

    /// The Review panel's screen reader view, over the window.
    pub(super) fn review_reader(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let panel = self.review_panel()?.clone();
        panel.update(cx, |p, cx| p.reader_sheet(cx))
    }

    /// An edit in Spectrum: the last run's source has changed.
    // ponytail: edits made outside Spectrum aren't noticed; compare times with the last run if that matters
    pub(super) fn review_edited(&mut self, cx: &mut Context<Self>) {
        if let Some(panel) = self.review_panel().cloned() {
            panel.update(cx, ReviewPanel::note_change);
        }
    }

    /// TexLab's diagnostics for one file (any project file, open or not).
    pub(super) fn keep_texlab(
        &mut self,
        uri: &spectrum_lsp::lsp_types::Uri,
        diagnostics: &[LspDiagnostic],
    ) {
        // ponytail: every project file's URI built to find this one; a map if projects grow to thousands of files
        let Some(rel) = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .find(|i| spectrum_lsp::file_uri(&self.root.join(&i.rel)).is_ok_and(|u| &u == uri))
            .map(|i| slashed(&i.rel))
        else {
            return;
        };
        if diagnostics.is_empty() {
            self.review.texlab.remove(&rel);
        } else {
            self.review
                .texlab
                .insert(rel, diagnostics.iter().map(texlab_of).collect());
        }
    }

    /// Drops what the language server said about the files `gone` names.
    pub(super) fn forget_texlab(&mut self, gone: impl Fn(&str) -> bool) {
        self.review.texlab.retain(|rel, _| !gone(rel));
    }

    pub(super) fn on_review_event(
        &mut self,
        panel: &Entity<ReviewPanel>,
        event: &ReviewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ReviewEvent::Run(checks) => self.run_review(panel.clone(), checks, window, cx),
            ReviewEvent::Stop => self.review.tasks.clear(),
            ReviewEvent::Jump { file, line } => {
                self.jump_to(
                    Path::new(file),
                    Jump::Line(line.saturating_sub(1)),
                    window,
                    cx,
                );
            }
            ReviewEvent::ShowPage(page) => self.show_review_page(*page, cx),
            ReviewEvent::ShowInPdf { file, line } => {
                self.jump_to(
                    Path::new(file),
                    Jump::Line(line.saturating_sub(1)),
                    window,
                    cx,
                );
                if self.open_file.as_deref() == Some(Path::new(file)) {
                    self.show_in_pdf(window, cx);
                }
            }
            ReviewEvent::Fix { prompt, file, line } => {
                if let Some(file) = file {
                    let line = line.unwrap_or(1).saturating_sub(1);
                    self.jump_to(Path::new(file), Jump::Line(line), window, cx);
                }
                self.hand_to_assistant(prompt.clone(), file.clone(), window, cx);
            }
            ReviewEvent::SendToAgent(text) => self.review_to_agent(text, window, cx),
        }
    }

    /// Opens the Assistant and sends `prompt`, once `file` (when given) is the open one so its text goes too.
    fn hand_to_assistant(
        &mut self,
        prompt: String,
        file: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_assistant_open(true, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            // a file that isn't open yet is read first (jump_to): wait a moment for it
            for _ in 0..25 {
                let open = this
                    .update(cx, |this, _| {
                        file.as_deref()
                            .is_none_or(|f| this.active().is_some_and(|d| d.rel == Path::new(f)))
                    })
                    .unwrap_or(true);
                if open {
                    break;
                }
                cx.background_executor().timer(COMPILE_POLL / 2).await;
            }
            // sent outside the workspace's update: the Assistant reads the workspace for its context
            if let Ok(Some(panel)) = this.update(cx, |this, _| this.assistant()) {
                panel.update(cx, |p, cx| p.send(Ask::Chat(prompt), cx));
            }
        })
        .detach();
    }

    /// A PDF page from a row: scrolled to in the PDF pane.
    fn show_review_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.show_pdf_pane(cx);
        let colour = cx.global::<spectrum_theme::SpectrumTheme>().accent_soft;
        let spot = spectrum_pdf::PageBox {
            page: page.saturating_sub(1),
            x: 0.,
            y: 0.,
            width: 0.,
            height: 0.,
        };
        self.pdf.update(cx, |pdf, cx| {
            pdf.pulse(vec![spot], colour, Duration::from_millis(400), cx);
        });
    }

    fn snapshot(&self, doc: &Path, panel: &Entity<ReviewPanel>, cx: &gpui_kit::App) -> Snapshot {
        let last = self.last_compile.as_ref();
        let compiled_here = last.is_some_and(|l| {
            l.doc == doc && !matches!(l.status, CompileStatus::Stopped | CompileStatus::TimedOut)
        }) && !self.edited
            && !self.compiling
            && !self.log.is_empty();
        let p = panel.read(cx);
        Snapshot {
            compiled_here,
            log: self.log.clone(),
            failed: last.is_some_and(|l| l.status == CompileStatus::Failed),
            pdf: last.and_then(|l| l.pdf.clone()),
            diagnostics: self.review.texlab.clone(),
            anonymous: p.anonymous(),
            tags: p.accessibility_tags(),
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the run in order: save, source, compile, PDF"
    )]
    fn run_review(
        &mut self,
        panel: Entity<ReviewPanel>,
        checks: &[Check],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.compile_target() else {
            for &check in checks {
                panel.update(cx, |p, cx| p.end(check, cx));
            }
            return;
        };
        let doc_s = slashed(&doc);
        panel.update(cx, |p, cx| p.set_doc(Some(doc_s.clone()), cx));
        let groups: Vec<Group> = checks
            .iter()
            .filter_map(|c| match c {
                Check::Group(g) => Some(*g),
                _ => None,
            })
            .collect();
        let (verify, ai) = (checks.contains(&Check::Verify), checks.contains(&Check::Ai));
        let saved = self.save_all(window, cx);
        let root = self.root.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            saved.await;
            if verify {
                panel.update(cx, ReviewPanel::start_verify);
            }
            let Ok(snap) = this.update(cx, |this, cx| this.snapshot(&doc, &panel, cx)) else {
                return;
            };
            let (anonymous, tags) = (snap.anonymous, snap.tags);
            let step = |key: R, list: &[Group], cx: &mut gpui_kit::AsyncWindowContext| {
                panel.update(cx, |p, cx| {
                    for &g in list {
                        p.set_step(Check::Group(g), tr(cx, key), cx);
                    }
                });
            };
            step(R::ReviewReadingSource, &groups, cx);
            // the source half: the log only while it is this source's own
            let (source, fresh) = {
                let (root, doc_s, snap_log, pdf) = (
                    root.clone(),
                    doc_s.clone(),
                    snap.log.clone(),
                    snap.pdf.clone(),
                );
                let diagnostics = snap.diagnostics.clone();
                let compiled_here = snap.compiled_here;
                let failed = snap.failed;
                cx.background_spawn(async move {
                    let fresh = compiled_here
                        && (failed
                            || pdf
                                .as_deref()
                                .is_some_and(|p| pdf_is_fresh(&root, &doc_s, p)));
                    let log = if fresh { snap_log.as_str() } else { "" };
                    let input = ReviewInput::read(&root, &doc_s, log, fresh && failed, None).map(
                        |mut input| {
                            input.diagnostics = diagnostics;
                            input.anonymous = anonymous;
                            input.accessibility_tags = tags;
                            input
                        },
                    );
                    (input.map(|i| run_review(&i)), fresh)
                })
                .await
            };
            let source = match source {
                Ok(found) => found,
                Err(e) => {
                    panel.update(cx, |p, cx| {
                        for &g in &groups {
                            let result = GroupResult {
                                doc: doc_s.clone(),
                                gap: Some(e.to_string()),
                                ..GroupResult::default()
                            };
                            p.set_group(g, result, true, cx);
                        }
                    });
                    return;
                }
            };
            let pdf_groups: Vec<Group> = groups
                .iter()
                .copied()
                .filter(|g| g.needs_pdf(anonymous))
                .collect();
            panel.update(cx, |p, cx| {
                for &g in &groups {
                    let mut result = result_of(g, &doc_s, &source, None);
                    let waits = pdf_groups.contains(&g);
                    if waits {
                        result.waiting = Some(
                            tr(
                                cx,
                                if fresh {
                                    R::ReviewReadingPdf
                                } else {
                                    R::ReviewCompilingForPdf
                                },
                            )
                            .into(),
                        );
                    }
                    p.set_group(g, result, !waits, cx);
                }
                if !groups.is_empty() {
                    p.ran(doc_s.clone(), cx);
                }
                if ai {
                    // what the checks found, this run's source half in place of those groups' earlier results
                    let mut known: Vec<_> = p
                        .known_findings()
                        .into_iter()
                        .filter(|f| !groups.contains(&f.group))
                        .collect();
                    known.extend(source.iter().filter(|f| groups.contains(&f.group)).cloned());
                    p.start_ai(known, cx);
                }
            });
            if pdf_groups.is_empty() {
                return;
            }

            // the PDF half: compile first when the PDF isn't this source's
            if !fresh {
                // another compile running: wait for it, then see whether it was this one
                loop {
                    let Ok(busy) = this.update(cx, |this, _| this.compiling) else {
                        return;
                    };
                    if !busy {
                        break;
                    }
                    cx.background_executor().timer(COMPILE_POLL).await;
                }
                let _ = this.update_in(cx, |this, window, cx| {
                    this.compile_with(
                        CompileAsk {
                            doc: Some(doc.clone()),
                            whole: true,
                            checked: true,
                            ..CompileAsk::default()
                        },
                        window,
                        cx,
                    );
                });
                step(R::ReviewCompiling, &pdf_groups, cx);
                loop {
                    cx.background_executor().timer(COMPILE_POLL).await;
                    let Ok(busy) = this.update(cx, |this, _| this.compiling) else {
                        return;
                    };
                    if !busy {
                        break;
                    }
                }
                let stopped = this
                    .update(cx, |this, _| {
                        this.last_compile
                            .as_ref()
                            .is_some_and(|l| l.doc == doc && l.status == CompileStatus::Stopped)
                    })
                    .unwrap_or(true);
                if stopped {
                    panel.update(cx, |p, cx| {
                        for &g in &pdf_groups {
                            let gap = Some(tr(cx, R::ReviewCompileStopped).into());
                            p.set_group(g, result_of(g, &doc_s, &source, gap), true, cx);
                        }
                    });
                    return;
                }
            }
            let Ok(snap) = this.update(cx, |this, cx| this.snapshot(&doc, &panel, cx)) else {
                return;
            };
            step(R::ReviewReadingPdf, &pdf_groups, cx);
            // no compile of this document (no engine, a syntax error it stopped at): Compile first, never an old log
            let here = snap.compiled_here;
            let failed = here && snap.failed;
            let pdf = snap.pdf.filter(|_| here);
            let log = if here {
                snap.log.clone()
            } else {
                String::new()
            };
            let (facts, pdf_error) = match (&pdf, failed) {
                (Some(pdf), false) => {
                    let read = match spectrum_pdf::PdfEngine::shared() {
                        Ok(engine) => engine.facts(pdf.clone()).await,
                        Err(e) => Err(e),
                    };
                    match read {
                        Ok(f) => (Some(facts_of(f)), None),
                        Err(e) => (None, Some(e.to_string())),
                    }
                }
                _ => (None, None),
            };
            let reviewed_s = doc_s.clone();
            let (found, gaps) = {
                let (root, reviewed_s) = (root.clone(), reviewed_s.clone());
                let diagnostics = snap.diagnostics.clone();
                cx.background_spawn(async move {
                    match ReviewInput::read(&root, &reviewed_s, &log, failed, facts) {
                        Ok(mut input) => {
                            input.diagnostics = diagnostics;
                            input.anonymous = anonymous;
                            input.accessibility_tags = tags;
                            let gaps = review_gaps(&input, pdf_error.as_deref());
                            (run_review(&input), Some((gaps, input.pdf)))
                        }
                        Err(_) => (Vec::new(), None),
                    }
                })
                .await
            };
            panel.update(cx, |p, cx| {
                for &g in &pdf_groups {
                    let mut result = match &gaps {
                        Some((gaps, _)) => {
                            let gap = gaps.iter().find(|(x, _)| *x == g).map(|(_, s)| s.clone());
                            result_of(g, &reviewed_s, &found, gap)
                        }
                        None => result_of(
                            g,
                            &reviewed_s,
                            &source,
                            Some(tr(cx, R::ReviewProjectUnreadable).into()),
                        ),
                    };
                    if g == Group::Accessibility {
                        result.pages = gaps
                            .as_ref()
                            .and_then(|(_, pdf)| pdf.as_ref())
                            .map(|pdf| pdf.pages.clone());
                    }
                    p.set_group(g, result, true, cx);
                }
            });
        });
        self.review.tasks.push(task);
    }
}
