//! What a document's files hold (2.8.1's `insights.ts`): headings, floats, equations, labels,
//! citations, to-dos and the submission details, each with where it is, read from the editor's
//! syntax tree and outline. Pure and blocking: the panel runs it on the background executor.

use super::{latex, markdown, typst};
use spectrum_editor::{Buffer, Language, OutlineItem, OutlineKind, Syntax, includes, todos};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// One thing the document holds, where it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub file: PathBuf,
    /// From 0.
    pub line: usize,
    /// As a list shows it; a `\ref` waits in it for [`with_numbers`].
    pub text: String,
    /// The label that names it, for its number and page.
    pub label: Option<String>,
    /// A heading's (LaTeX: `\part` 0 … `\subparagraph` 6; Typst and Markdown: its `=` or `#`).
    pub level: Option<u8>,
    /// `\section*`: no number of its own.
    pub starred: bool,
    /// A label never referred to, or defined more than once.
    pub flag: Option<Flag>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    Unused,
    Duplicate,
}

impl Flag {
    /// The flag's badge.
    pub fn title(self) -> spectrum_i18n::research::Key {
        use spectrum_i18n::research::Key as K;
        match self {
            Flag::Unused => K::InsightsFlagUnused,
            Flag::Duplicate => K::InsightsFlagDuplicate,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Citation {
    pub key: String,
    pub count: usize,
    /// Where it is first cited.
    pub file: PathBuf,
    pub line: usize,
    /// No `.bib` in the project has it.
    pub missing: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    pub title: String,
    pub authors: Vec<String>,
    pub keywords: Vec<String>,
    pub date: String,
    pub abstract_text: String,
}

/// Word counts. `outside_text` is texcount's own (captions and the like).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    pub words: usize,
    pub in_text: usize,
    pub in_headers: usize,
    pub outside_text: Option<usize>,
    pub maths_inline: usize,
    pub maths_display: usize,
}

/// A top-level heading's words, for Blueprint 8's bars.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Section {
    pub heading: Row,
    pub words: usize,
}

/// What the labels, references and citations say is wrong (2.8 asked TexLab; see DECISIONS).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Problems {
    /// References to no label.
    pub unresolved: usize,
    /// Keys cited that no `.bib` has.
    pub missing: usize,
    /// Labels defined more than once.
    pub twice: usize,
    /// Labels never referred to.
    pub unused: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Insights {
    pub language: Option<Language>,
    pub headings: Vec<Row>,
    pub figures: Vec<Row>,
    pub tables: Vec<Row>,
    pub equations: Vec<Row>,
    pub labels: Vec<Row>,
    pub citations: Vec<Citation>,
    pub todos: Vec<Row>,
    pub metadata: Metadata,
    pub problems: Problems,
    pub sections: Vec<Section>,
    /// Counted in the source: Markdown's prose, else an estimate for when texcount and Tinymist
    /// have nothing.
    pub words: Words,
    /// The files read, in reading order.
    pub files: Vec<PathBuf>,
}

/// A file of the document as the scanners see it.
pub(super) struct File {
    pub rel: PathBuf,
    pub text: String,
    pub buffer: Buffer,
    pub syntax: Syntax,
    /// Where the document reads it: the lines of the include chain that reach it (2.8's
    /// `readingKeys`), `[]` for the document itself.
    pub key: Vec<usize>,
}

impl File {
    pub(super) fn outline(&self) -> Vec<OutlineItem> {
        self.syntax.outline(&self.buffer)
    }

    pub(super) fn line_of(&self, offset: usize) -> usize {
        self.buffer.offset_to_point(offset).line
    }

    pub(super) fn row(&self, offset: usize, text: String, label: Option<String>) -> Row {
        Row {
            file: self.rel.clone(),
            line: self.line_of(offset),
            text,
            label,
            ..Row::default()
        }
    }
}

/// What the scanners collect beside the rows.
#[derive(Default)]
pub(super) struct Refs {
    /// Every reference's label (`\ref`, `@sec`).
    pub referred: HashSet<String>,
    /// References' places, for the count of those naming no label.
    pub references: Vec<String>,
}

/// The document `doc` and the files it pulls in: `read` gives a file's text (the editor's for an
/// open one), `files` the project's files. `.bib` files in `files` are read for the cited keys.
pub fn scan(
    doc: &Path,
    files: &HashSet<PathBuf, impl std::hash::BuildHasher>,
    read: &mut dyn FnMut(&Path) -> Option<String>,
) -> Insights {
    let Some(language) = Language::from_path(doc) else {
        return Insights::default();
    };
    let chain = match language {
        Language::Markdown => markdown::chain(doc, files, read),
        _ => chain(language, doc, files, read),
    };
    let mut refs = Refs::default();
    let mut out = match language {
        Language::Latex => latex::scan(&chain, &mut refs),
        Language::Typst => typst::scan(&chain, &mut refs),
        Language::Markdown => markdown::scan(&chain, &mut refs),
        Language::Bibtex => Insights::default(),
    };
    out.language = Some(language);
    out.files = chain.iter().map(|f| f.rel.clone()).collect();
    for file in &chain {
        for todo in todos(language, &file.buffer) {
            out.todos.push(Row {
                text: todo.text,
                label: Some(todo.kind.to_owned()),
                ..file.row(todo.offset, String::new(), None)
            });
        }
    }
    in_reading_order(&chain, &mut out);
    let bib = bib_keys(files, read);
    flag(&mut out, &refs, bib.as_ref());
    out
}

/// The document and the files it pulls in, each once, in the order they are read, each with its
/// reading key.
fn chain(
    language: Language,
    doc: &Path,
    files: &HashSet<PathBuf, impl std::hash::BuildHasher>,
    read: &mut dyn FnMut(&Path) -> Option<String>,
) -> Vec<File> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![(doc.to_path_buf(), Vec::new())];
    // depth first, children in their order: pushed last first
    while let Some((rel, key)) = stack.pop() {
        if key.len() > 20 || !seen.insert(rel.clone()) {
            continue;
        }
        let Some(text) = read(&rel) else { continue };
        let file = parsed(
            rel.clone(),
            &text,
            Language::from_path(&rel).unwrap_or(language),
            key,
        );
        let mut children: Vec<_> = includes(language, &file.text)
            .into_iter()
            .filter_map(|include| {
                spectrum_editor::resolve_include(language, &rel, doc, &include.name, files).map(
                    |child| {
                        let mut key = file.key.clone();
                        key.push(file.line_of(include.offset));
                        (child, key)
                    },
                )
            })
            .collect();
        children.reverse();
        stack.extend(children);
        out.push(file);
    }
    out
}

pub(super) fn parsed(rel: PathBuf, text: &str, language: Language, key: Vec<usize>) -> File {
    let buffer = Buffer::from_text(text);
    let mut syntax = Syntax::new(language, &buffer);
    syntax.parse(&buffer);
    // the buffer's text has LF line ends; offsets are into it
    let text = buffer.text();
    File {
        rel,
        text,
        buffer,
        syntax,
        key,
    }
}

/// Each list sorted into the order the document reads it: a file's rows where it is pulled in.
fn in_reading_order(chain: &[File], out: &mut Insights) {
    let keys: HashMap<&Path, &[usize]> = chain
        .iter()
        .map(|f| (f.rel.as_path(), f.key.as_slice()))
        .collect();
    let at = |file: &Path, line: usize| -> Vec<usize> {
        let mut key = keys
            .get(file)
            .map_or_else(|| vec![usize::MAX], |k| k.to_vec());
        key.push(line);
        key
    };
    for list in [
        &mut out.headings,
        &mut out.figures,
        &mut out.tables,
        &mut out.equations,
        &mut out.labels,
        &mut out.todos,
    ] {
        list.sort_by_cached_key(|row| at(&row.file, row.line));
    }
    out.sections
        .sort_by_cached_key(|s| at(&s.heading.file, s.heading.line));
    out.citations.sort_by_cached_key(|c| at(&c.file, c.line));
    // one row a key, where it is first cited
    let mut merged: Vec<Citation> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for citation in std::mem::take(&mut out.citations) {
        if let Some(&ix) = index.get(&citation.key) {
            merged[ix].count += citation.count;
        } else {
            index.insert(citation.key.clone(), merged.len());
            merged.push(citation);
        }
    }
    out.citations = merged;
}

/// The keys of the project's `.bib` files, from their outline; `None` when it has none.
fn bib_keys(
    files: &HashSet<PathBuf, impl std::hash::BuildHasher>,
    read: &mut dyn FnMut(&Path) -> Option<String>,
) -> Option<HashSet<String>> {
    let bibs: Vec<_> = files
        .iter()
        .filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("bib")))
        .collect();
    if bibs.is_empty() {
        return None;
    }
    let mut keys = HashSet::new();
    for bib in bibs {
        let Some(text) = read(bib) else { continue };
        let file = parsed(bib.clone(), &text, Language::Bibtex, Vec::new());
        keys.extend(
            file.outline()
                .into_iter()
                .filter(|i| i.kind == OutlineKind::Entry)
                .map(|i| i.title),
        );
    }
    Some(keys)
}

/// Unused and duplicate labels, missing citations and references to no label.
fn flag(out: &mut Insights, refs: &Refs, bib: Option<&HashSet<String>>) {
    let mut defined: HashMap<&str, usize> = HashMap::new();
    for row in &out.labels {
        *defined.entry(row.text.as_str()).or_default() += 1;
    }
    let twice: HashSet<String> = defined
        .iter()
        .filter(|&(_, &n)| n > 1)
        .map(|(&k, _)| k.to_owned())
        .collect();
    let defined: HashSet<String> = defined.into_keys().map(str::to_owned).collect();
    let mut unused = 0;
    for row in &mut out.labels {
        row.flag = if twice.contains(&row.text) {
            Some(Flag::Duplicate)
        } else if refs.referred.contains(&row.text) {
            None
        } else {
            unused += 1;
            Some(Flag::Unused)
        };
    }
    let mut missing = 0;
    if let Some(bib) = bib {
        for citation in &mut out.citations {
            citation.missing = !bib.contains(&citation.key);
            missing += usize::from(citation.missing);
        }
    }
    out.problems = Problems {
        unresolved: refs
            .references
            .iter()
            .filter(|r| !defined.contains(*r))
            .count(),
        missing,
        twice: twice.len(),
        unused,
    };
}

/// Words in `text`: a Chinese or Japanese character is one, as texcount counts them, else a run of
/// letters and digits that may hold an apostrophe or hyphen (2.8's `wordsIn`).
pub(super) fn words_in(text: &str) -> usize {
    let cjk = |c: char| matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x2ffff);
    let mut count = 0;
    let mut in_word = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if cjk(c) {
            count += 1;
            in_word = false;
        } else if c.is_alphanumeric() {
            if !in_word {
                count += 1;
                in_word = true;
            }
        } else if in_word
            && matches!(c, '\'' | '’' | '-')
            && chars
                .peek()
                .is_some_and(|n| n.is_alphanumeric() && !cjk(*n))
        {
            // joins the word
        } else {
            in_word = false;
        }
    }
    count
}

/// Collapses white space and cuts at 90 characters.
pub(super) fn shortened(text: &str) -> String {
    let text = collapse(text);
    if text.chars().count() > 90 {
        let cut: String = text.chars().take(89).collect();
        format!("{cut}…")
    } else {
        text
    }
}

pub(super) fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How long the document takes to read, at 230 words a minute.
pub fn read_minutes(words: usize) -> usize {
    words.div_ceil(230)
}

/// A label's number and page from the last compile.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    pub number: String,
    pub page: String,
}

/// Marks a reference's keys in text for [`with_numbers`]: `\u{1}n:keys\u{1}` (or `p` for a page).
pub(super) fn ref_mark(page: bool, keys: &str) -> String {
    format!("\u{1}{}:{keys}\u{1}", if page { 'p' } else { 'n' })
}

/// The text with each reference's number (or page) from the last compile, `?` for one it hasn't
/// seen (2.8's `withNumbers`).
pub fn with_numbers<S: std::hash::BuildHasher>(
    text: &str,
    labels: &HashMap<String, Place, S>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('\u{1}') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('\u{1}') else {
            rest = after;
            break;
        };
        let mark = &after[..end];
        let (page, keys) = mark.split_at(mark.find(':').unwrap_or(0).min(mark.len()));
        let keys = keys.strip_prefix(':').unwrap_or(keys);
        let shown: Vec<&str> = keys
            .split(',')
            .map(|key| {
                labels
                    .get(key.trim())
                    .map(|p| if page == "p" { &p.page } else { &p.number })
                    .filter(|s| !s.is_empty())
                    .map_or("?", String::as_str)
            })
            .collect();
        out.push_str(&shown.join(", "));
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The submission details as plain text, the way a submission form asks for them.
pub fn metadata_text<S: std::hash::BuildHasher>(
    meta: &Metadata,
    labels: &HashMap<String, Place, S>,
) -> String {
    with_numbers(
        &[
            format!("Title: {}", meta.title),
            format!("Authors: {}", meta.authors.join("; ")),
            format!("Keywords: {}", meta.keywords.join("; ")),
            format!("Date: {}", meta.date),
            String::new(),
            "Abstract".to_owned(),
            meta.abstract_text.clone(),
        ]
        .join("\n"),
        labels,
    )
}

/// Each heading's number and page from the last compile's contents entries, for the headings
/// without a label: the numbered entries in order against the unstarred headings at their levels,
/// and only when the levels agree (2.8's `headingNumbers`). Indexes into `headings`.
pub fn heading_numbers(headings: &[Row], toc: &[(String, Place)]) -> HashMap<usize, Place> {
    const LEVELS: [&str; 4] = ["chapter", "section", "subsection", "subsubsection"];
    let level_name = |level: Option<u8>| {
        level
            .and_then(|l| usize::from(l).checked_sub(1))
            .and_then(|i| LEVELS.get(i))
            .copied()
    };
    let numbered: Vec<_> = toc
        .iter()
        .filter(|(level, place)| !place.number.is_empty() && LEVELS.contains(&level.as_str()))
        .collect();
    let levels: HashSet<&str> = numbered.iter().map(|(l, _)| l.as_str()).collect();
    let rows: Vec<_> = headings
        .iter()
        .enumerate()
        .filter(|(_, r)| !r.starred && level_name(r.level).is_some_and(|l| levels.contains(l)))
        .collect();
    let agree = rows.len() == numbered.len()
        && rows
            .iter()
            .zip(&numbered)
            .all(|((_, r), (l, _))| level_name(r.level) == Some(l.as_str()));
    if !agree {
        return HashMap::new();
    }
    rows.into_iter()
        .zip(numbered)
        .map(|((ix, _), (_, place))| (ix, place.clone()))
        .collect()
}
