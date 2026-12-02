//! What the completion list offers, without GPUI: Spectrum's own completions (2.8's LaTeX
//! commands, environments, labels, citations, packages and files; Typst's references and
//! definitions; Markdown's labels and maths), the language server's items merged in, and the
//! fuzzy ranking the list shows them in. Offsets are UTF-8 bytes.

mod latex;
mod typst;

use std::ops::Range;

pub use latex::{TexScan, link_external_labels, scan_tex};
pub(crate) use latex::{re, without_comments};
pub use typst::{definitions_in as typst_definitions, own_labels as typst_labels};

use crate::{Language, UserSnippet};
use spectrum_i18n::Locale;

/// What an item is, for its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompletionKind {
    Command,
    Environment,
    Label,
    Citation,
    File,
    Snippet,
    Function,
    Variable,
    Keyword,
    Unit,
    Text,
}

/// What picking an item puts in the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompletionInsert {
    Text(String),
    /// A body with tab stops (`${1}`, `${1:placeholder}`, `${0}`), laid out at the line's indent.
    Snippet(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionItem {
    /// What the list shows.
    pub label: String,
    /// What the typed text is matched against, when not the label (`/frac` for `\frac{}{}`).
    pub filter: Option<String>,
    /// Shown dimmed at the right: a symbol, a package, a file, an author and year.
    pub detail: Option<String>,
    /// Shown in the pane beside the list while the item is selected.
    pub documentation: Option<String>,
    pub kind: CompletionKind,
    pub insert: CompletionInsert,
    /// Where the item's text starts: what was typed from here to the cursor is matched and replaced.
    pub from: usize,
    /// How many bytes after the cursor it replaces too (a `}` the editor closed, a server's range).
    pub past: usize,
    /// Ranks it above (or below) items that match as well.
    pub boost: i32,
    /// From the language server, not Spectrum's own lists.
    pub server: bool,
    /// From the person's reference library (Zotero), with its item key: listed under the rest,
    /// and picking it is told with [`crate::LanguageEvent::LibraryPicked`].
    pub library: Option<String>,
}

impl CompletionItem {
    pub fn new(label: impl Into<String>, kind: CompletionKind, from: usize) -> Self {
        let label = label.into();
        Self {
            insert: CompletionInsert::Text(label.clone()),
            label,
            filter: None,
            detail: None,
            documentation: None,
            kind,
            from,
            past: 0,
            boost: 0,
            server: false,
            library: None,
        }
    }

    #[must_use]
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        self.detail = (!detail.is_empty()).then_some(detail);
        self
    }

    #[must_use]
    pub fn boost(mut self, boost: i32) -> Self {
        self.boost = boost;
        self
    }

    #[must_use]
    pub fn snippet(mut self, body: impl Into<String>) -> Self {
        self.insert = CompletionInsert::Snippet(body.into());
        self
    }

    fn filter_text(&self) -> &str {
        self.filter.as_deref().unwrap_or(&self.label)
    }
}

/// A Bib entry as the citation list shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BibKey {
    pub key: String,
    /// The first author's surname and the year, else the title shortened.
    pub detail: String,
}

/// What the project holds that completions name: each TeX file's scan, the bibliography, the
/// files and Typst's labels and definitions. Built off the UI thread by whoever reads the files.
#[derive(Clone, Debug, Default)]
pub struct ProjectWords {
    /// Every TeX file's scan; the open file's is left out and scanned as it is now.
    pub scans: Vec<TexScan>,
    pub bib: Vec<BibKey>,
    /// The project's files, `/`-separated from its root.
    pub files: Vec<String>,
    pub main_file: String,
    /// Typst `<label>`s in the project's `.typ` files, as `(file, label)`.
    pub typst_labels: Vec<(String, String)>,
    /// Typst `#let` definitions, as `(file, name, takes arguments)`.
    pub typst_defs: Vec<(String, String, bool)>,
}

/// Everything a completion request needs, owned so it can run on a background thread.
#[derive(Clone, Debug)]
pub struct CompletionRequest {
    pub text: String,
    pub cursor: usize,
    pub language: Option<Language>,
    /// The open file's project path, so its stale scan is skipped.
    pub file: String,
    /// Asked for (Ctrl-Space) rather than opened by typing: user snippets join the list.
    pub explicit: bool,
    pub snippets: Vec<UserSnippet>,
    /// The UI's language, for the items' notes.
    pub locale: Locale,
}

/// Spectrum's own completions at the cursor; empty where it has none.
pub fn complete(request: &CompletionRequest, project: &ProjectWords) -> Vec<CompletionItem> {
    let (text, cursor) = (
        request.text.as_str(),
        request.cursor.min(request.text.len()),
    );
    if !text.is_char_boundary(cursor) {
        return Vec::new();
    }
    let mut items = match request.language {
        Some(Language::Latex) => {
            latex::complete(text, cursor, project, &request.file, true, request.locale)
        }
        Some(Language::Bibtex) => {
            latex::complete(text, cursor, project, &request.file, false, request.locale)
        }
        Some(Language::Markdown) => {
            let mut items = typst::references(text, cursor, project, &request.file, true);
            if items.is_empty() {
                items = latex::complete_markdown(text, cursor, project, request.locale);
            }
            items
        }
        Some(Language::Typst) => {
            let mut items = typst::references(text, cursor, project, &request.file, false);
            if items.is_empty() {
                items = typst::definitions(text, cursor, project, &request.file, request.locale);
            }
            items
        }
        None => Vec::new(),
    };
    if request.explicit
        && let Some(language) = request.language
    {
        items.extend(snippet_items(text, cursor, language, &request.snippets));
    }
    items
}

/// The user's snippets for this kind of file, from the word before the cursor.
fn snippet_items(
    text: &str,
    cursor: usize,
    language: Language,
    snippets: &[UserSnippet],
) -> Vec<CompletionItem> {
    let from = text[..cursor]
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_alphanumeric() || *c == '_')
        .last()
        .map_or(cursor, |(at, _)| at);
    if text[..from].ends_with('\\') {
        return Vec::new();
    }
    snippets
        .iter()
        .filter(|s| !s.trigger.is_empty() && s.kinds.contains(&language))
        .map(|s| {
            let mut item = CompletionItem::new(&s.trigger, CompletionKind::Snippet, from)
                .detail(&s.name)
                .snippet(&s.body);
            item.documentation = Some(s.body.clone());
            item
        })
        .collect()
}

/// How many letters of a key are typed before the reference library is searched (2.8's Zotero completion).
pub const LIBRARY_LETTERS: usize = 3;

/// What to search the reference library for at `cursor` in a LaTeX file: where the key typed in a
/// `\cite{…}` argument starts and the key so far, once it has [`LIBRARY_LETTERS`] letters.
pub fn library_query(text: &str, cursor: usize) -> Option<(usize, &str)> {
    if cursor > text.len() || !text.is_char_boundary(cursor) {
        return None;
    }
    latex::cite_at(text, cursor).filter(|(_, typed)| typed.chars().count() >= LIBRARY_LETTERS)
}

/// A label without what tells Spectrum's and a server's apart: the backslash and empty braces.
fn same_key(label: &str) -> &str {
    let label = label.strip_prefix('\\').unwrap_or(label);
    label.find(['{', '[', ' ']).map_or(label, |at| &label[..at])
}

/// Spectrum's items first, then the server's that don't name the same thing.
pub fn merge(own: &[CompletionItem], server: &[CompletionItem]) -> Vec<CompletionItem> {
    let mut seen: std::collections::HashSet<&str> =
        own.iter().map(|item| same_key(&item.label)).collect();
    let mut items = own.to_vec();
    for item in server {
        if seen.insert(same_key(&item.label)) {
            items.push(item.clone());
        }
    }
    items
}

/// One item the list shows: which, and the bytes of its label the typed text matched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankedItem {
    pub index: usize,
    pub ranges: Vec<Range<usize>>,
}

/// The items that match what was typed before `cursor`, best first. Each item is matched with
/// the text from its own `from`; equal scores keep the given order, boosts lift.
pub fn rank(items: &[CompletionItem], text: &str, cursor: usize) -> Vec<RankedItem> {
    let mut froms: Vec<usize> = items.iter().map(|i| i.from).collect();
    froms.sort_unstable();
    froms.dedup();
    let mut found: Vec<(i64, usize, Vec<Range<usize>>)> = Vec::new();
    for from in froms {
        let Some(typed) = text.get(from..cursor).filter(|_| from <= cursor) else {
            continue;
        };
        if typed.contains('\n') {
            continue;
        }
        let group: Vec<usize> = (0..items.len())
            .filter(|&i| items[i].from == from)
            .collect();
        let labels: Vec<&str> = group.iter().map(|&i| items[i].filter_text()).collect();
        for m in spectrum_ui::fuzzy::rank(typed, &labels, false) {
            let index = group[m.index];
            let item = &items[index];
            // a match in the filter text only highlights where the filter starts with the label
            // (a library item's key, then its title and authors)
            let ranges = match &item.filter {
                Some(filter) if filter.starts_with(&item.label) => m
                    .ranges
                    .into_iter()
                    .filter(|r| r.end <= item.label.len())
                    .collect(),
                Some(_) => Vec::new(),
                None => m.ranges,
            };
            found.push((
                i64::from(m.score) + i64::from(item.boost) * 8,
                index,
                ranges,
            ));
        }
    }
    // the library's under the rest (2.8's Zotero section); stable: ties keep the caller's order
    // (Spectrum's own first)
    found.sort_by_key(|(score, index, _)| {
        (
            items[*index].library.is_some(),
            std::cmp::Reverse(*score),
            *index,
        )
    });
    found
        .into_iter()
        .map(|(_, index, ranges)| RankedItem { index, ranges })
        .collect()
}

/// What every listed command starting with the typed text has in common, when that goes further
/// than the typed text without being a whole entry (`\beg` gives `\begin{`); "/" stands for "\".
pub fn shared_start(typed: &str, labels: &[&str]) -> Option<String> {
    let starts_command = |s: &str| s.starts_with(['\\', '/']);
    if !starts_command(typed) {
        return None;
    }
    let matching: Vec<&str> = labels
        .iter()
        .copied()
        .filter(|l| starts_command(l) && l[1..].starts_with(&typed[1..]))
        .collect();
    let mut shared = (*matching.first()?).to_owned();
    for label in &matching {
        while !label.starts_with(&shared) {
            shared.pop();
        }
    }
    (shared.len() > typed.len() && !matching.contains(&shared.as_str())).then_some(shared)
}

#[cfg(test)]
mod tests;
