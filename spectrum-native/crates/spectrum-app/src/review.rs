//! Tools › Review (Blueprint 7, 2.8.1's `ReviewTab.tsx`): a row for each check with its status and its own Run,
//! Run all and Reset, the results under each row, Dismiss, Copy report and the screen reader view. The checks'
//! logic is spectrum-references' `review`; the workspace runs the source and PDF checks (it saves, compiles first
//! when the PDF is stale and reads the PDF, `workspace/review.rs`) and this panel runs Verify citations and the AI
//! review itself (`review/run.rs`). The latest results are kept per project until Spectrum quits.

mod run;
mod view;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui_kit::{App, Context, EventEmitter, FocusHandle, Focusable, Global, ScrollHandle, Task};
use spectrum_references::review::{
    AiPlan, AiReview, Finding, Group, GroupResult, Results, Severity, Verified,
};

use crate::assistant::Source;
use spectrum_i18n::research::Key as R;
use spectrum_i18n::{Locale, Message as _};
use spectrum_ui::tr;

/// One of Review's rows, in their order on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Check {
    Group(Group),
    Verify,
    Ai,
}

impl Check {
    pub const ALL: [Self; 7] = [
        Self::Group(Group::Compile),
        Self::Group(Group::References),
        Self::Verify,
        Self::Group(Group::Privacy),
        Self::Group(Group::Submission),
        Self::Group(Group::Accessibility),
        Self::Ai,
    ];

    pub fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Group(g) => group_label(g, locale),
            Self::Verify => R::ReviewVerify.text(locale),
            Self::Ai => R::ReviewAi.text(locale),
        }
    }

    /// The few words in brackets after the name (Blueprint 7's "(overfull boxes, floats)").
    pub fn brief(self, doc: &str, locale: Locale) -> &'static str {
        match self {
            Self::Group(Group::Compile) => R::ReviewBriefCompile,
            Self::Group(Group::References) if is_latex(doc) => R::ReviewBriefReferencesLatex,
            Self::Group(Group::References) => R::ReviewBriefReferences,
            Self::Verify => R::ReviewBriefVerify,
            Self::Group(Group::Privacy) => R::ReviewBriefPrivacy,
            Self::Group(Group::Submission) => R::ReviewBriefSubmission,
            Self::Group(Group::Accessibility) => R::ReviewBriefAccessibility,
            Self::Ai => R::ReviewBriefAi,
        }
        .text(locale)
    }

    /// What it checks, in a line.
    pub fn description(self, locale: Locale) -> &'static str {
        match self {
            Self::Group(Group::Compile) => R::ReviewAboutCompile,
            Self::Group(Group::References) => R::ReviewAboutReferences,
            Self::Verify => R::ReviewAboutVerify,
            Self::Group(Group::Privacy) => R::ReviewAboutPrivacy,
            Self::Group(Group::Submission) => R::ReviewAboutSubmission,
            Self::Group(Group::Accessibility) => R::ReviewAboutAccessibility,
            Self::Ai => R::ReviewAboutAi,
        }
        .text(locale)
    }

    /// The tags naming what it checks, for this document (Typst's and Markdown's read their own syntax).
    pub fn tags(self, doc: &str, accessibility_tags: bool, locale: Locale) -> Vec<&'static str> {
        let latex = is_latex(doc);
        let typst = Path::new(doc)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("typ"));
        let keys = match self {
            Self::Group(Group::Compile) => vec![
                if latex {
                    R::ReviewTagTexErrors
                } else {
                    R::ReviewTagCompileErrors
                },
                R::ReviewTagMargin,
                R::ReviewTagUnresolved,
                R::ReviewTagGlyphs,
                R::ReviewTagPageSize,
                R::ReviewTagEdge,
            ],
            Self::Group(Group::References) if typst => vec![
                R::ReviewTagTypstCites,
                R::ReviewTagDuplicateLabels,
                R::ReviewTagBibFields,
                R::ReviewTagTypstImages,
            ],
            Self::Group(Group::References) if !latex => vec![
                R::ReviewTagMarkdownCites,
                R::ReviewTagBibFields,
                R::ReviewTagImages,
                R::ReviewTagFileLinks,
            ],
            Self::Group(Group::References) => vec![
                R::ReviewTagUndefined,
                R::ReviewTagDuplicateLabels,
                R::ReviewTagBibFields,
                R::ReviewTagImages,
                R::ReviewTagUnreferenced,
            ],
            Self::Verify => vec![
                R::ReviewTagCrossref,
                R::ReviewTagArxiv,
                R::ReviewTagDetails,
                R::ReviewTagRetractions,
            ],
            Self::Group(Group::Privacy) if !latex => {
                vec![R::ReviewTagKeys, R::ReviewTagTodo, R::ReviewTagMetadata]
            }
            Self::Group(Group::Privacy) => vec![
                R::ReviewTagKeys,
                R::ReviewTagLatexTodo,
                R::ReviewTagHighlights,
                R::ReviewTagMetadata,
            ],
            Self::Group(Group::Submission) => vec![
                R::ReviewTagFonts,
                R::ReviewTagPdfVersion,
                R::ReviewTagCase,
                R::ReviewTagAbsolute,
                R::ReviewTagBookmarks,
                R::ReviewTagHeadings,
                R::ReviewTagAbstract,
            ],
            Self::Group(Group::Accessibility) => {
                let mut tags = vec![R::ReviewTagPdfTitle, R::ReviewTagNoText, R::ReviewTagLinks];
                if accessibility_tags {
                    tags.push(R::ReviewTagPdfTags);
                }
                tags
            }
            Self::Ai => vec![
                R::ReviewTagLogic,
                R::ReviewTagNotation,
                R::ReviewTagCitationNeeded,
                R::ReviewTagLines,
            ],
        };
        keys.into_iter().map(|k| k.text(locale)).collect()
    }
}

/// A group's name on its row (spectrum-references' `Group::label` stays the AI prompts' English).
pub(crate) fn group_label(group: Group, locale: Locale) -> &'static str {
    match group {
        Group::Compile => R::ReviewCompile,
        Group::References => R::ReviewReferences,
        Group::Privacy => R::ReviewPrivacy,
        Group::Accessibility => R::ReviewAccessibility,
        Group::Submission => R::ReviewSubmission,
    }
    .text(locale)
}

pub(crate) fn is_latex(doc: &str) -> bool {
    Path::new(doc)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("tex") || e.eq_ignore_ascii_case("ltx"))
}

/// The rows a document shows: a Typst or Markdown one has no Accessibility or Submission readiness.
pub fn checks_for(doc: &str) -> Vec<Check> {
    Check::ALL
        .into_iter()
        .filter(|c| {
            is_latex(doc) || !matches!(c, Check::Group(Group::Accessibility | Group::Submission))
        })
        .collect()
}

/// A row's status: Fail with errors (or a retraction), Warn with warnings, Pass with neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Pass,
    Warn,
    Fail,
    /// Not run, running, or not checked.
    Quiet,
}

pub(crate) fn tone_of(errors: usize, warnings: usize) -> Tone {
    if errors > 0 {
        Tone::Fail
    } else if warnings > 0 {
        Tone::Warn
    } else {
        Tone::Pass
    }
}

/// When the last run was, which document it read, and whether the source changed since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastRun {
    pub at: chrono::DateTime<chrono::Utc>,
    pub doc: String,
    pub changed: bool,
}

/// What Review keeps for a project while Spectrum runs.
#[derive(Debug, Clone, Default)]
struct Kept {
    results: Results,
    last: Option<LastRun>,
    anonymous: bool,
    accessibility_tags: bool,
    dismissed: HashSet<String>,
}

#[derive(Default)]
struct KeptReviews(HashMap<PathBuf, Kept>);

impl Global for KeptReviews {}

/// The AI review in progress: what it reads, the parts so far and how many came back.
struct AiProgress {
    plan: AiPlan,
    merged: Option<AiReview>,
    done: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewEvent {
    /// Run these checks (the workspace runs the groups and hands Verify citations and the AI review back).
    Run(Vec<Check>),
    /// Stop the running groups.
    Stop,
    /// A row's place: line from 1.
    Jump { file: String, line: usize },
    /// A PDF page, from 1.
    ShowPage(usize),
    /// A source line's place in the PDF.
    ShowInPdf { file: String, line: usize },
    /// Fix with AI: the Assistant, at `file` when there is one.
    Fix {
        prompt: String,
        file: Option<String>,
        line: Option<usize>,
    },
    /// Send to agent: findings to follow up in a thread.
    SendToAgent(String),
}

// independent switches of one panel, not a state machine
#[allow(clippy::struct_excessive_bools)]
pub struct ReviewPanel {
    focus_handle: FocusHandle,
    root: PathBuf,
    /// The document a run reviews (the compile target), as a project path.
    doc: Option<String>,
    source: Source,
    /// A main model is set up (or a test's).
    ai_ready: bool,
    kept: Kept,
    running: HashSet<Check>,
    /// What each running row is doing.
    steps: HashMap<Check, String>,
    /// Rows whose results show.
    open: HashSet<Check>,
    /// The AI review's report (summary, strengths, limits) shows.
    report_open: bool,
    /// The screen reader view, at this page (from 0).
    reader: Option<usize>,
    scroll: ScrollHandle,
    verify_task: Option<Task<()>>,
    ai_task: Option<Task<()>>,
    ai_cancel: Option<spectrum_ai::CancellationToken>,
    ai_progress: Option<AiProgress>,
}

impl EventEmitter<ReviewEvent> for ReviewPanel {}

impl Focusable for ReviewPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ReviewPanel {
    pub fn new(root: PathBuf, source: Source, cx: &mut Context<Self>) -> Self {
        let kept = cx
            .try_global::<KeptReviews>()
            .and_then(|k| k.0.get(&root).cloned())
            .unwrap_or_default();
        Self {
            focus_handle: cx.focus_handle(),
            root,
            doc: None,
            source,
            ai_ready: false,
            kept,
            running: HashSet::new(),
            steps: HashMap::new(),
            open: HashSet::new(),
            report_open: true,
            reader: None,
            scroll: ScrollHandle::new(),
            verify_task: None,
            ai_task: None,
            ai_cancel: None,
            ai_progress: None,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn doc(&self) -> Option<&str> {
        self.doc.as_deref()
    }

    /// The document Run reviews.
    pub fn set_doc(&mut self, doc: Option<String>, cx: &mut Context<Self>) {
        if self.doc != doc {
            self.doc = doc;
            cx.notify();
        }
    }

    pub fn ai_ready(&self) -> bool {
        self.ai_ready
    }

    pub fn set_ai_ready(&mut self, ready: bool, cx: &mut Context<Self>) {
        self.ai_ready = ready;
        cx.notify();
    }

    pub fn results(&self) -> &Results {
        &self.kept.results
    }

    pub fn last_run(&self) -> Option<&LastRun> {
        self.kept.last.as_ref()
    }

    pub fn anonymous(&self) -> bool {
        self.kept.anonymous
    }

    pub fn accessibility_tags(&self) -> bool {
        self.kept.accessibility_tags
    }

    pub fn set_anonymous(&mut self, on: bool, cx: &mut Context<Self>) {
        self.kept.anonymous = on;
        self.keep(cx);
    }

    pub fn set_accessibility_tags(&mut self, on: bool, cx: &mut Context<Self>) {
        self.kept.accessibility_tags = on;
        self.keep(cx);
    }

    pub fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    pub fn running(&self, check: Check) -> bool {
        self.running.contains(&check)
    }

    pub fn step(&self, check: Check) -> Option<&str> {
        self.steps.get(&check).map(String::as_str)
    }

    pub fn is_open(&self, check: Check) -> bool {
        self.open.contains(&check)
    }

    pub fn set_open(&mut self, check: Check, open: bool, cx: &mut Context<Self>) {
        if open {
            self.open.insert(check);
        } else {
            self.open.remove(&check);
        }
        cx.notify();
    }

    pub fn dismissed(&self) -> &HashSet<String> {
        &self.kept.dismissed
    }

    pub fn dismiss(&mut self, id: String, cx: &mut Context<Self>) {
        self.kept.dismissed.insert(id);
        self.keep(cx);
    }

    pub fn restore_dismissed(&mut self, cx: &mut Context<Self>) {
        self.kept.dismissed.clear();
        self.keep(cx);
    }

    /// Reset: every result, the last run and what was dismissed go.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        if self.is_running() {
            return;
        }
        self.kept.results = Results::default();
        self.kept.last = None;
        self.kept.dismissed.clear();
        self.open.clear();
        self.reader = None;
        self.keep(cx);
    }

    /// Scrolls the rows to their end (the AI review's points, in a snapshot).
    pub fn scroll_to_end(&self) {
        self.scroll.scroll_to_bottom();
    }

    pub fn reader_page(&self) -> Option<usize> {
        self.reader
    }

    pub fn show_reader(&mut self, page: Option<usize>, cx: &mut Context<Self>) {
        self.reader = page;
        cx.notify();
    }

    /// The source changed since the last run.
    pub fn note_change(&mut self, cx: &mut Context<Self>) {
        if let Some(last) = self.kept.last.as_mut().filter(|l| !l.changed) {
            last.changed = true;
            self.keep(cx);
        }
    }

    /// What Run all runs: every row, the AI review only with a model set up.
    pub fn run_all_checks(&self) -> Vec<Check> {
        self.doc.as_deref().map_or_else(Vec::new, |doc| {
            checks_for(doc)
                .into_iter()
                .filter(|c| *c != Check::Ai || self.ai_ready)
                .collect()
        })
    }

    /// Asks the workspace to run `checks` (the rows already running are left alone).
    pub fn run(&mut self, checks: Vec<Check>, cx: &mut Context<Self>) {
        let checks: Vec<Check> = checks
            .into_iter()
            .filter(|c| !self.running.contains(c))
            .collect();
        if checks.is_empty() || self.doc.is_none() {
            return;
        }
        // one row run on its own shows its results; Run all leaves the overview folded
        if let [one] = checks.as_slice() {
            self.open.insert(*one);
        }
        for &check in &checks {
            self.running.insert(check);
            self.steps.insert(check, tr(cx, R::ReviewSaving).into());
        }
        cx.notify();
        cx.emit(ReviewEvent::Run(checks));
    }

    /// Stop: the groups' run stops (the workspace drops it), and so do Verify citations and the AI review; an AI
    /// review in parts keeps the parts done.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if !self.is_running() {
            return;
        }
        cx.emit(ReviewEvent::Stop);
        let groups: Vec<Group> = self
            .running
            .iter()
            .filter_map(|c| match c {
                Check::Group(g) => Some(*g),
                _ => None,
            })
            .collect();
        for group in groups {
            self.group_stopped(group, cx);
        }
        if self.running.contains(&Check::Verify) {
            self.verify_task = None;
            self.kept.results.exist = Some(Err(tr(cx, R::ReviewStopped).into()));
            self.end(Check::Verify, cx);
        }
        if self.running.contains(&Check::Ai) {
            if let Some(cancel) = self.ai_cancel.take() {
                cancel.cancel();
            }
            self.ai_task = None;
            self.finish_ai(String::new(), cx);
        }
        self.keep(cx);
    }

    fn group_stopped(&mut self, group: Group, cx: &mut Context<Self>) {
        let result = self.kept.results.groups.entry(group).or_default();
        if result.waiting.take().is_some() {
            result.gap = Some(tr(cx, R::ReviewStoppedBeforePdf).into());
        }
        self.end(Check::Group(group), cx);
    }

    /// A row's run ended.
    pub(crate) fn end(&mut self, check: Check, cx: &mut Context<Self>) {
        self.running.remove(&check);
        self.steps.remove(&check);
        cx.notify();
    }

    /// What a running row is doing ("Compiling…").
    pub fn set_step(&mut self, check: Check, text: impl Into<String>, cx: &mut Context<Self>) {
        if self.running.contains(&check) {
            self.steps.insert(check, text.into());
            cx.notify();
        }
    }

    /// A group's result; `done`: its run is over (a group reading the PDF shows its source half first).
    pub fn set_group(
        &mut self,
        group: Group,
        result: GroupResult,
        done: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.running.contains(&Check::Group(group)) {
            return;
        }
        if let Some(waiting) = &result.waiting {
            self.steps.insert(Check::Group(group), waiting.clone());
        }
        self.kept.results.groups.insert(group, result);
        if done {
            self.end(Check::Group(group), cx);
        }
        self.keep(cx);
    }

    /// The run read the source: Last run is now, and the source is as it read it.
    pub fn ran(&mut self, doc: String, cx: &mut Context<Self>) {
        self.kept.last = Some(LastRun {
            at: chrono::Utc::now(),
            doc,
            changed: false,
        });
        self.keep(cx);
    }

    /// The groups' findings so far (this run's for the groups it ran), for the AI review's "Already reported".
    pub fn known_findings(&self) -> Vec<Finding> {
        Group::ALL
            .iter()
            .filter_map(|g| self.kept.results.groups.get(g))
            .flat_map(|r| r.findings.iter().cloned())
            .collect()
    }

    pub(crate) fn set_verified(
        &mut self,
        verified: Result<Verified, String>,
        cx: &mut Context<Self>,
    ) {
        self.kept.results.exist = Some(verified);
        self.verify_task = None;
        self.end(Check::Verify, cx);
        self.keep(cx);
    }

    /// The counts in a row's status: "1 error · 2 warnings", and its tone.
    pub fn group_status(&self, group: Group, locale: Locale) -> Option<(String, Tone)> {
        let result = self.kept.results.groups.get(&group)?;
        let shown: Vec<&Finding> = result
            .findings
            .iter()
            .filter(|f| !self.kept.dismissed.contains(&f.id()))
            .collect();
        let count = |s| shown.iter().filter(|f| f.severity == s).count();
        let (errors, warnings, notes) = (
            count(Severity::Error),
            count(Severity::Warning),
            count(Severity::Info),
        );
        let counts: Vec<String> = [
            (errors, R::ReviewErrorOne, R::ReviewErrorMany),
            (warnings, R::ReviewWarningOne, R::ReviewWarningMany),
            (notes, R::ReviewNoteOne, R::ReviewNoteMany),
        ]
        .into_iter()
        .filter(|(n, _, _)| *n > 0)
        .map(|(n, one, many)| count_of(n, one, many, locale))
        .collect();
        // a group with nothing found and something it couldn't check hasn't passed
        if counts.is_empty() && result.gap.is_some() {
            return Some((R::ReviewNotChecked.text(locale).into(), Tone::Quiet));
        }
        if counts.is_empty() {
            return Some((R::ReviewPass.text(locale).into(), Tone::Pass));
        }
        Some((counts.join(" · "), tone_of(errors, warnings)))
    }

    fn keep(&self, cx: &mut Context<Self>) {
        let kept = self.kept.clone();
        cx.default_global::<KeptReviews>()
            .0
            .insert(self.root.clone(), kept);
        cx.notify();
    }
}

/// "1 error" or "3 errors", in `locale`.
pub(crate) fn count_of(n: usize, one: R, many: R, locale: Locale) -> String {
    if n == 1 { one } else { many }.fill(locale, &[("count", &n)])
}
