//! Document insights (plan Blueprint 8, 2.8.1's `InsightsPanel.tsx`), in the PDF's place: what the
//! document and the files it pulls in hold, with the numbers and pages its last compile gave each
//! label, word counts (texcount, Tinymist, or the source), the submission details and the to-dos.
//! The scan and the counts run on the background executor; a click on a row jumps to its line.

mod counts;
mod latex;
mod markdown;
mod scan;
mod typst;
mod view;

#[cfg(test)]
mod tests;

pub(crate) use counts::typst_compiled;
pub use counts::{Compiled, Texcount, Why, parse_headings, parse_labels, parse_texcount};
pub(crate) use markdown::includes as markdown_includes;
pub use scan::{
    Citation, Flag, Insights, Metadata, Place, Problems, Row, Section, Words, heading_numbers,
    metadata_text, read_minutes, scan, with_numbers,
};

use crate::rows::RowKeys;
use gpui_kit::{
    App, AppContext, Context, EventEmitter, FocusHandle, Focusable, ScrollHandle, Task,
};
use spectrum_compile::Toolchain;
use spectrum_editor::Language;
use spectrum_i18n::research::Key as K;
use spectrum_i18n::{Locale, Message};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// The panel's tabs, Overview first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Overview,
    Headings,
    Figures,
    Tables,
    Equations,
    Labels,
    Citations,
    Todos,
}

impl Tab {
    pub const ALL: [Tab; 8] = [
        Tab::Overview,
        Tab::Headings,
        Tab::Figures,
        Tab::Tables,
        Tab::Equations,
        Tab::Labels,
        Tab::Citations,
        Tab::Todos,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Headings => "Headings",
            Tab::Figures => "Figures",
            Tab::Tables => "Tables",
            Tab::Equations => "Equations",
            Tab::Labels => "Labels",
            Tab::Citations => "Citations",
            Tab::Todos => "To-dos",
        }
    }

    /// The tab's name as the panel shows it.
    pub fn title(self) -> K {
        match self {
            Tab::Overview => K::InsightsTabOverview,
            Tab::Headings => K::InsightsTabHeadings,
            Tab::Figures => K::InsightsTabFigures,
            Tab::Tables => K::InsightsTabTables,
            Tab::Equations => K::InsightsTabEquations,
            Tab::Labels => K::InsightsTabLabels,
            Tab::Citations => K::InsightsTabCitations,
            Tab::Todos => K::Todos,
        }
    }

    fn empty(self) -> Option<K> {
        Some(match self {
            Tab::Overview => return None,
            Tab::Headings => K::InsightsNoHeadings,
            Tab::Figures => K::InsightsNoFigures,
            Tab::Tables => K::InsightsNoTables,
            Tab::Equations => K::InsightsNoEquations,
            Tab::Labels => K::InsightsNoLabels,
            Tab::Citations => K::InsightsNothingCited,
            Tab::Todos => K::InsightsNoTodos,
        })
    }
}

/// Tinymist's count of the words in the PDF of the document it compiled last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypstWords {
    /// The document, from the project's folder.
    pub doc: PathBuf,
    pub words: usize,
    pub chars: usize,
    pub cjk_chars: usize,
}

/// What a refresh reads.
pub struct Request {
    /// The document: the main file, else the open document.
    pub doc: PathBuf,
    /// The project's files.
    pub files: HashSet<PathBuf>,
    /// The open files' text, newer than what's on disk.
    pub open: HashMap<PathBuf, String>,
    /// An open file has unsaved edits (the numbers are then out of date).
    pub dirty: bool,
    /// The engines, for texcount and Typst; `None` counts in the source alone.
    pub tools: Option<Arc<Toolchain>>,
    /// The project's Typst version, if it pins one.
    pub typst_version: Option<String>,
}

/// One refresh's findings.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub doc: PathBuf,
    pub insights: Insights,
    /// LaTeX only.
    pub texcount: Option<Texcount>,
    pub compiled: Compiled,
    /// The source changed since the compile that numbered it, or it has never compiled.
    pub stale: bool,
}

/// A to-do as Insights lists it, from the project's to-dos (the To-dos tab's store): yours first, then the marks in
/// the source.
#[derive(Debug, Clone, PartialEq)]
pub struct ListedTodo {
    pub text: String,
    /// Where it points (`main.tex:92`, `Page 3`), as its tag shows.
    pub tag: Option<String>,
    /// Its colour on the to-do wheel; `None` for a mark in the source.
    pub hue: Option<usize>,
    pub link: Option<spectrum_core::todos::TodoLink>,
}

/// The project's open to-dos: how many, and each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TodoList {
    pub open: usize,
    pub items: Vec<ListedTodo>,
}

pub enum InsightsEvent {
    /// A row was clicked: its file and line (from 0).
    Jump { file: PathBuf, line: usize },
    /// A to-do from the list was clicked: open what it links to.
    OpenTodo(spectrum_core::todos::TodoLink),
    /// Refresh was pressed: the owner sends a new [`Request`].
    Refresh,
}

pub struct InsightsPanel {
    focus_handle: FocusHandle,
    /// The keys of the rows that go to a place, top to bottom.
    rows: RowKeys,
    root: PathBuf,
    cache_dir: PathBuf,
    tab: Tab,
    report: Option<Arc<Report>>,
    /// No document to look at.
    no_document: bool,
    busy: bool,
    typst_words: Option<TypstWords>,
    /// The project's to-dos; the scan's own source marks until given.
    todos: Option<TodoList>,
    tabs_scroll: ScrollHandle,
    /// What texcount or Typst last said, and of what: not asked again while that is the same on disk.
    asked: Option<Arc<Asked>>,
    /// The refresh under way, and the latest asked for since: one at a time, as a dropped one's texcount or
    /// Typst would run on beside the next's.
    task: Option<Task<()>>,
    next: Option<Request>,
}

/// What the tools read: they see the saved files, never the editor's text.
#[derive(Debug, PartialEq, Eq)]
struct AskedOf {
    doc: PathBuf,
    tool: Option<PathBuf>,
    labels: Vec<String>,
    /// Each file with its time and size.
    files: Vec<(PathBuf, Option<(SystemTime, u64)>)>,
}

#[derive(Debug)]
struct Asked {
    of: AskedOf,
    texcount: Option<Texcount>,
    compiled: Compiled,
}

impl EventEmitter<InsightsEvent> for InsightsPanel {}

impl Focusable for InsightsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl InsightsPanel {
    /// `cache_dir`: the project's own folder of the app cache, where the compile keeps each
    /// document's last good `.aux`.
    pub fn new(root: PathBuf, cache_dir: PathBuf, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            rows: RowKeys::default(),
            root,
            cache_dir,
            tab: Tab::Overview,
            report: None,
            no_document: false,
            busy: false,
            typst_words: None,
            todos: None,
            tabs_scroll: ScrollHandle::new(),
            asked: None,
            task: None,
            next: None,
        }
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        if let Some(ix) = Tab::ALL.iter().position(|&t| t == tab) {
            self.tabs_scroll.scroll_to_item(ix);
        }
        cx.notify();
    }

    pub fn report(&self) -> Option<&Report> {
        self.report.as_deref()
    }

    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// Tinymist's latest word count (it counts the PDF of the document it compiles).
    pub fn set_typst_words(&mut self, words: Option<TypstWords>, cx: &mut Context<Self>) {
        self.typst_words = words;
        cx.notify();
    }

    /// The project's open to-dos (yours and the marks in its files), which the header, the Overview's foot and the
    /// To-dos tab list.
    pub fn set_todos(&mut self, todos: TodoList, cx: &mut Context<Self>) {
        if self.todos.as_ref() != Some(&todos) {
            self.todos = Some(todos);
            cx.notify();
        }
    }

    pub fn todos(&self) -> Option<&TodoList> {
        self.todos.as_ref()
    }

    /// There is no document to look at (no main file and no document open).
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        // one under way ends by itself, and is not shown
        self.next = None;
        self.report = None;
        self.no_document = true;
        self.busy = false;
        cx.notify();
    }

    /// Reads the document again: the scan, then texcount or Typst's numbers, off the UI thread.
    /// One at a time: the latest asked for meanwhile follows.
    pub fn refresh(&mut self, request: Request, cx: &mut Context<Self>) {
        self.busy = true;
        self.no_document = false;
        cx.notify();
        if self.task.is_some() {
            self.next = Some(request);
            return;
        }
        let (root, cache, asked) = (
            self.root.clone(),
            self.cache_dir.clone(),
            self.asked.clone(),
        );
        let work = cx.background_spawn(async move { gather(&root, &cache, request, asked) });
        self.task = Some(cx.spawn(async move |this, cx| {
            let (report, asked) = work.await;
            let _ = this.update(cx, |this, cx| {
                this.task = None;
                this.asked = asked;
                if !this.no_document {
                    this.report = Some(Arc::new(report));
                    this.busy = false;
                }
                if let Some(next) = this.next.take() {
                    this.refresh(next, cx);
                }
                cx.notify();
            });
        }));
    }

    /// Refresh, pressed: the tools are asked again whatever they said last.
    fn refresh_pressed(&mut self, cx: &mut Context<Self>) {
        self.asked = None;
        cx.emit(InsightsEvent::Refresh);
    }

    fn jump(file: &Path, line: usize, cx: &mut Context<Self>) {
        cx.emit(InsightsEvent::Jump {
            file: file.to_path_buf(),
            line,
        });
    }
}

/// The scan and the counts, blocking.
fn gather(
    root: &Path,
    cache: &Path,
    request: Request,
    last: Option<Arc<Asked>>,
) -> (Report, Option<Arc<Asked>>) {
    let Request {
        doc,
        files,
        open,
        dirty,
        tools,
        typst_version,
    } = request;
    let mut read = |rel: &Path| {
        open.get(rel)
            .cloned()
            .or_else(|| std::fs::read_to_string(root.join(rel)).ok())
    };
    let insights = scan(&doc, &files, &mut read);
    let mut report = Report {
        doc: doc.clone(),
        ..Report::default()
    };
    // what the compile read: the document's files and the project's .bib files
    let mut read_by_compile = insights.files.clone();
    read_by_compile.extend(
        files
            .iter()
            .filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("bib")))
            .cloned(),
    );
    let on_disk = |rel: &PathBuf| {
        let meta = std::fs::metadata(root.join(rel)).ok();
        let at = meta.and_then(|m| Some((m.modified().ok()?, m.len())));
        (rel.clone(), at)
    };
    let mut asked = None;
    match insights.language {
        Some(Language::Latex) => {
            let texcount = tools.as_ref().and_then(|t| t.engines.find("texcount"));
            let of = AskedOf {
                doc: doc.clone(),
                tool: texcount.clone(),
                labels: Vec::new(),
                files: insights.files.iter().map(on_disk).collect(),
            };
            let said = last.filter(|l| l.of == of).unwrap_or_else(|| {
                let inlined: String = insights
                    .files
                    .iter()
                    .filter_map(|f| read(f))
                    .collect::<Vec<_>>()
                    .join("\n");
                Arc::new(Asked {
                    of,
                    texcount: Some(counts::texcount(texcount.as_deref(), root, &doc, &inlined)),
                    compiled: Compiled::default(),
                })
            });
            report.texcount.clone_from(&said.texcount);
            asked = Some(said);
            report.compiled = counts::latex_compiled(cache, &doc);
        }
        Some(Language::Typst) => {
            let labels: Vec<String> = insights.labels.iter().map(|r| r.text.clone()).collect();
            let typst = tools.as_ref().and_then(|t| {
                t.engines
                    .typst(typst_version.as_deref())
                    .or_else(|| t.engines.typst(None))
            });
            let (fonts, packages) = tools
                .as_ref()
                .map(|t| (t.typst_fonts.clone(), t.typst_packages.clone()))
                .unwrap_or_default();
            // the PDF too: its time is part of what is reported
            let mut read_by_typst = read_by_compile.clone();
            read_by_typst.push(doc.with_extension("pdf"));
            let of = AskedOf {
                doc: doc.clone(),
                tool: typst.clone(),
                labels,
                files: read_by_typst.iter().map(on_disk).collect(),
            };
            let said = last.filter(|l| l.of == of).unwrap_or_else(|| {
                let compiled = counts::typst_compiled(
                    typst.as_deref(),
                    root,
                    &doc,
                    &of.labels,
                    &fonts,
                    &packages,
                );
                Arc::new(Asked {
                    of,
                    texcount: None,
                    compiled,
                })
            });
            report.compiled = said.compiled.clone();
            asked = Some(said);
        }
        _ => {}
    }
    report.stale = dirty || counts::stale(report.compiled.at, root, &read_by_compile);
    report.insights = insights;
    (report, asked)
}

/// "1 reference to no label, 2 citations not in the .bib and 3 labels never referred to".
pub fn problems_sentence(problems: Problems, locale: Locale) -> Option<String> {
    let parts: Vec<String> = [
        (
            problems.unresolved,
            K::InsightsProblemUnresolvedOne,
            K::InsightsProblemUnresolvedMany,
        ),
        (
            problems.missing,
            K::InsightsProblemMissingOne,
            K::InsightsProblemMissingMany,
        ),
        (
            problems.twice,
            K::InsightsProblemTwiceOne,
            K::InsightsProblemTwiceMany,
        ),
        (
            problems.unused,
            K::InsightsProblemUnusedOne,
            K::InsightsProblemUnusedMany,
        ),
    ]
    .into_iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| {
        if n == 1 {
            one.text(locale).to_owned()
        } else {
            many.fill(locale, &[("n", &n)])
        }
    })
    .collect();
    match parts.as_slice() {
        [] => None,
        [one] => Some(one.clone()),
        [rest @ .., last] => Some(K::InsightsListLast.fill(
            locale,
            &[
                ("rest", &rest.join(K::InsightsListJoin.text(locale))),
                ("last", last),
            ],
        )),
    }
}

/// Why a LaTeX count is an estimate: texcount is missing, or what it said when it failed.
pub fn estimate_note(texcount: &Texcount, locale: Locale) -> String {
    match texcount {
        Texcount::Counted(_) => String::new(),
        Texcount::Missing if cfg!(windows) => K::InsightsEstimateWindows.text(locale).to_owned(),
        Texcount::Missing => K::InsightsEstimateMac.text(locale).to_owned(),
        Texcount::Failed(why) => {
            let why = match why {
                Why::Said(said) => said.clone(),
                Why::TimedOut => K::InsightsTexcountTimedOut.text(locale).to_owned(),
                Why::Unread(name) => K::InsightsTexcountUnread.fill(locale, &[("name", name)]),
                Why::Failed => K::InsightsTexcountFailed.text(locale).to_owned(),
            };
            let note = if cfg!(windows) {
                K::InsightsEstimateFailedWindows
            } else {
                K::InsightsEstimateFailed
            };
            note.fill(locale, &[("why", &why)])
        }
    }
}

/// A count as the panel shows it: `4,280`.
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
