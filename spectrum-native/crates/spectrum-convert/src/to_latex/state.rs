//! What the pre-pass holds for one Typst file (its blocks, tokens and pieces) and for the whole
//! conversion (the facts, the pictures, the notes).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::{Arc, LazyLock, OnceLock};

use regex::Regex;

use super::facts::Facts;
use super::jsre::re;
use super::preamble::{Cjk, Letters};
use crate::floats::{FigureAlign, FigureSize, TableModel};
use crate::regions::RegionDraft;
use crate::service::Note;
use crate::service::common::line_of;
use crate::typst_read::{
    Node, SyntaxKind, args_of, expression_ends, find_all, parse_typst, string_of,
};

/// An alignment, `center + horizon` or `right`: across the page left, center, right or none
/// given, and down it top, horizon or bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Align {
    pub h: Option<String>,
    pub v: String,
}

/// A line of a title page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TitleItem {
    /// A `#v(…)`, with its length.
    Space(String),
    /// The title itself or a text piece, with the size and weight a `#text` gives.
    Line {
        title: bool,
        size: Option<String>,
        bold: bool,
        italic: bool,
        text: Option<usize>,
    },
}

/// One image of several: its path, its caption's piece and its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Panel {
    pub path: String,
    pub caption: Option<usize>,
    pub label: String,
}

/// What a figure shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Layout {
    Image {
        path: String,
        size: Option<FigureSize>,
    },
    Sub {
        panels: Vec<Panel>,
        columns: usize,
        align: FigureAlign,
    },
    Separate {
        panels: Vec<Panel>,
        columns: usize,
    },
    /// A drawing Typst compiles: its number in the conversion's pictures.
    Picture {
        picture: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Figure {
    pub layout: Layout,
    /// The float it is in: `figure`, or `table` or `algorithm` for a picture of one.
    pub env: &'static str,
    pub caption: Option<usize>,
    pub placement: String,
}

/// A table in the table tool's model, its cells, caption and notes pieces still.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Table {
    pub model: TableModel,
    pub cells: Vec<Vec<Option<usize>>>,
    pub caption: Option<usize>,
    /// Each note's mark and its text's piece.
    pub notes: Vec<(String, usize)>,
}

/// One line of pseudocode: an algpseudocode command with its pieces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AlgLine {
    pub command: String,
    pub level: usize,
    pub text: Option<usize>,
    pub args: Vec<usize>,
    pub comment: Option<usize>,
    pub returns: bool,
}

/// A held construct.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    Raw {
        latex: String,
    },
    Heading {
        /// None for a level that isn't a whole number from 1.
        level: Option<usize>,
        numbered: bool,
        title: usize,
    },
    Equation {
        numbered: bool,
        /// What stands in the number's place.
        tag: Option<usize>,
        maths: usize,
        aligned: bool,
    },
    Figure(Figure),
    Table(Box<Table>),
    Listing {
        language: String,
        code: String,
        caption: Option<usize>,
    },
    Algorithm {
        lines: Vec<AlgLine>,
        caption: Option<usize>,
        placement: String,
    },
    Theorem {
        name: String,
        title: Option<usize>,
        body: usize,
    },
    Maketitle {
        lines: Vec<usize>,
    },
    Titlepage {
        align: Align,
        items: Vec<TitleItem>,
    },
    Page {
        blank: bool,
        body: usize,
    },
    /// A picture in the middle or on the right: `center` or `flushright`.
    Aligned {
        env: &'static str,
        body: usize,
    },
    Picture {
        picture: usize,
        inline: bool,
    },
    /// `tableofcontents`, `listoffigures` or `listoftables`.
    Outline(&'static str),
    Bibliography,
    Appendix,
    Numbering {
        style: Option<String>,
    },
    Include {
        path: Option<String>,
    },
    Sides {
        lines: Vec<(Option<usize>, Option<usize>)>,
    },
    Grid {
        columns: usize,
        align: String,
        cells: Vec<usize>,
    },
    /// A grid whose cells hold blocks, side by side: each column's share of the line.
    Columns {
        widths: Vec<f64>,
        align: String,
        cells: Vec<usize>,
    },
}

impl Kind {
    /// The kind's name, as 2.8's records had it.
    #[cfg(test)]
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Raw { .. } => "raw",
            Self::Heading { .. } => "heading",
            Self::Equation { .. } => "equation",
            Self::Figure(_) => "figure",
            Self::Table(_) => "table",
            Self::Listing { .. } => "listing",
            Self::Algorithm { .. } => "algorithm",
            Self::Theorem { .. } => "theorem",
            Self::Maketitle { .. } => "maketitle",
            Self::Titlepage { .. } => "titlepage",
            Self::Page { .. } => "page",
            Self::Aligned { env, .. } => env,
            Self::Picture { .. } => "picture",
            Self::Outline(kind) => kind,
            Self::Bibliography => "bibliography",
            Self::Appendix => "appendix",
            Self::Numbering { .. } => "numbering",
            Self::Include { .. } => "include",
            Self::Sides { .. } => "sides",
            Self::Grid { .. } => "grid",
            Self::Columns { .. } => "columns",
        }
    }
}

/// A held construct with the label after it and the line it starts on (None for one from a
/// function's expansion, or with no line of its own).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Block {
    pub kind: Kind,
    pub label: Option<String>,
    pub line: Option<usize>,
}

impl From<Kind> for Block {
    fn from(kind: Kind) -> Self {
        Self {
            kind,
            label: None,
            line: None,
        }
    }
}

/// A paragraph of a file's body: where it is in pandoc's input and in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Paragraph {
    pub start: usize,
    pub end: usize,
    pub from: usize,
    pub to: usize,
}

/// One Typst file's pre-pass.
#[derive(Debug, Clone)]
pub(crate) struct State {
    pub file: String,
    pub source: Arc<str>,
    /// Where each embedded expression of the source ends, read once: see [`State::expression_end`].
    ends: OnceLock<HashMap<usize, usize>>,
    pub blocks: Vec<Block>,
    pub inlines: Vec<String>,
    /// Each piece's markup, which pandoc writes on its own and its construct puts in its place.
    pub pieces: Vec<String>,
    pub comments: Vec<String>,
    /// Past the preamble's rules and definitions.
    pub body: bool,
    /// How deep in the document's own functions' expansions.
    pub depth: usize,
    /// How deep in the document's own values, which 2.8 followed without end.
    pub values: usize,
    /// In a cell, a caption or a title, which can hold no environment such as `center`.
    pub in_line: bool,
    pub paragraphs: Vec<Paragraph>,
    pub body_node: Option<(usize, usize, SyntaxKind)>,
    pub title_piece: Option<usize>,
    pub header_piece: Option<(char, usize)>,
    pub footer_piece: Option<(char, usize)>,
}

impl State {
    pub(crate) fn new(file: &str, source: Arc<str>) -> Self {
        Self {
            file: file.to_owned(),
            source,
            ends: OnceLock::new(),
            blocks: Vec::new(),
            inlines: Vec::new(),
            pieces: Vec::new(),
            comments: Vec::new(),
            body: false,
            depth: 0,
            values: 0,
            in_line: false,
            paragraphs: Vec::new(),
            body_node: None,
            title_piece: None,
            header_piece: None,
            footer_piece: None,
        }
    }

    /// A construct held as a paragraph of its own.
    pub(crate) fn block(&mut self, record: impl Into<Block>) -> String {
        self.blocks.push(record.into());
        format!("\n\nSPXB{}X\n\n", self.blocks.len() - 1)
    }

    /// A comment inside a paragraph, a line of its own wherever pandoc puts it.
    pub(crate) fn comment(&mut self, latex: String) -> String {
        self.comments.push(latex);
        format!("SPXC{}X", self.comments.len() - 1)
    }

    /// A token pandoc reads as a word in markup, and as a string in maths.
    pub(crate) fn inline(&mut self, latex: impl Into<String>) -> String {
        self.inlines.push(latex.into());
        format!("SPXI{}X", self.inlines.len() - 1)
    }

    /// A construct that stays in its paragraph, as an equation does in LaTeX.
    pub(crate) fn inline_block(&mut self, record: impl Into<Block>) -> String {
        self.blocks.push(record.into());
        format!("SPXB{}X", self.blocks.len() - 1)
    }

    /// Whether node is one of this file's own (not from a function's expansion).
    pub(crate) fn owns(&self, node: &Node) -> bool {
        Arc::ptr_eq(node.source(), &self.source)
    }

    /// The end of the expression embedded at the `#` at i in the file.
    pub(crate) fn expression_end(&self, i: usize) -> usize {
        let ends = self
            .ends
            .get_or_init(|| expression_ends(&parse_typst(&self.source)));
        ends.get(&i).copied().unwrap_or(i + 1)
    }

    /// The line of a node in its file; None for one from a function's expansion.
    pub(crate) fn line_at(&self, node: &Node) -> Option<usize> {
        self.owns(node)
            .then(|| self.source[..node.start].split('\n').count())
    }

    /// Whether node is the first of the file's body.
    pub(crate) fn is_body_node(&self, node: &Node) -> bool {
        self.owns(node) && self.body_node == Some((node.start, node.end, node.kind))
    }
}

/// What LaTeX can't have, which Typst compiles into a picture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Picture {
    /// A figure's own drawing, or an expression in the text.
    pub body: Option<String>,
    /// A file a figure includes.
    pub include: Option<String>,
    /// The Typst file it is in.
    pub file: String,
    /// What it is, for the notes; None for a figure's drawing.
    pub what: Option<String>,
    pub pdf: String,
    pub typ: String,
    pub ok: bool,
    /// The LaTeX document (without `.tex`) that draws it, for a composer's flowchart.
    pub standalone: Option<String>,
}

/// What a PDF with a standalone LaTeX document beside it was drawn from: the TikZ a figure held,
/// or the document to include; each with the preamble lines it needs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TexSource {
    pub picture: Option<String>,
    pub standalone: Option<String>,
    pub preamble: Vec<String>,
}

/// The LaTeX class and options a conversion back keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceClass {
    pub name: String,
    pub options: Vec<String>,
}

/// What the converted document uses, in the order first used.
#[derive(Debug, Clone, Default)]
pub(crate) struct Used(Vec<String>);

impl Used {
    pub(crate) fn add(&mut self, name: impl Into<String>) {
        let name = name.into();
        if !self.0.contains(&name) {
            self.0.push(name);
        }
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.0.iter().any(|u| u == name)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

/// One conversion: the facts of the preamble and everything the files' pre-passes and writers
/// share.
#[allow(
    clippy::struct_excessive_bools,
    reason = "separate facts, one to a field"
)]
#[derive(Debug, Clone, Default)]
pub(crate) struct Ctx {
    pub facts: Facts,
    /// The main file.
    pub main: String,
    /// Every label of the document, in the order first met.
    pub labels: Vec<String>,
    pub bib_keys: HashSet<String>,
    pub used: Used,
    pub pictures: Vec<Picture>,
    /// The keys cited in the output.
    pub cites_out: Vec<String>,
    pub notes: Vec<Note>,
    /// A table or a grid is too big to convert ([`crate::MAX_COLUMNS`]).
    pub too_big: bool,
    /// The project's files, which an `#include` must be one of.
    pub files: BTreeSet<String>,
    pub tex_sources: BTreeMap<String, TexSource>,
    /// Code in a sentence as the LaTeX it came from had it: its text and the `\verb` or
    /// `\lstinline`.
    pub inline_code: HashMap<String, String>,
    pub source_class: Option<SourceClass>,
    /// A typed quantity, number or angle was found.
    pub units: bool,
    pub bibliography_placed: bool,
    pub has_bibliography: bool,
    pub bib_style: String,
    pub bib_file: String,
    pub title_latex: Option<String>,
    pub author_latex: Option<String>,
    pub date_latex: Option<String>,
    pub pdf_title: String,
    /// The LaTeX holds text only a CJK font can write.
    pub cjk: Option<Cjk>,
    pub letters: Letters,
    pub regions: Vec<RegionDraft>,
    /// Reading a file the document imports, of which only the definitions count.
    pub importing: bool,
    /// The head and the foot of every page, at its left, centre or right: `L`, `C`, `R`.
    pub header_latex: Option<(char, String)>,
    pub footer_latex: Option<(char, String)>,
}

impl Ctx {
    pub(crate) fn has_label(&self, name: &str) -> bool {
        self.labels.iter().any(|l| l == name)
    }

    /// Something approximated or left out, at the line of snippet in the file.
    pub(crate) fn note(&mut self, st: &State, snippet: &str, text: impl Into<String>) {
        self.notes
            .push(Note::new(&st.file, line_of(&st.source, snippet), text));
    }

    /// The converted file an `#include` of target in st's file names, when the project has it.
    pub(crate) fn include(&self, st: &State, target: &str) -> Option<String> {
        let rel = typst_path(target, &st.file);
        self.files.contains(&rel).then(|| out_path(&rel))
    }
}

/// A path a Typst file names, project-relative: from the root with a leading `/`, else from the
/// file's folder.
pub(crate) fn typst_path(name: &str, from: &str) -> String {
    match name.strip_prefix('/') {
        Some(rest) => crate::tex::normalize(rest),
        None => crate::tex::join(&crate::tex::dirname(from), name),
    }
}

/// Code of the file `from` that means the same in a file anywhere in the project: the files it
/// reads named from the root.
pub(crate) fn rooted(node: &Node, from: &str) -> String {
    let base = node.start;
    let mut out = String::with_capacity(node.text().len());
    let mut last = 0;
    let names = find_all(node, &mut |n, parent| {
        n.is(SyntaxKind::Str)
            && parent.is_some_and(|p| match p.kind {
                SyntaxKind::ModuleInclude | SyntaxKind::ModuleImport => true,
                SyntaxKind::Args => READS.is_match(&p.source()[..p.start]) && first_in(p, n),
                _ => false,
            })
    });
    for name in names {
        let Some(path) = string_of(Some(name)).filter(|p| !p.starts_with(['/', '@'])) else {
            continue;
        };
        let path = typst_path(&path, from)
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        out.push_str(&node.text()[last..name.start - base]);
        let _ = write!(out, "\"/{path}\"");
        last = name.end - base;
    }
    out.push_str(&node.text()[last..]);
    out
}

/// Typst's functions whose first argument is a file.
static READS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?:^|\.\.|[^\w.-])(?:image|read|csv|json|yaml|toml|xml|cbor|plugin|bibliography)$")
});

/// Whether node is the first positional argument of args.
fn first_in(args: &Node, node: &Node) -> bool {
    args_of(Some(args))
        .0
        .iter()
        .find(|a| a.name.is_none())
        .and_then(|a| a.value)
        .is_some_and(|v| v.start == node.start)
}

/// A Typst file's converted one: `chapters/a.typ` as `chapters/a.tex`.
pub(crate) fn out_path(rel: &str) -> String {
    let cut = rel.len().saturating_sub(4);
    let stem = match rel.get(cut..) {
        Some(end) if end.eq_ignore_ascii_case(".typ") => &rel[..cut],
        _ => rel,
    };
    format!("{stem}.tex")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typst_read::parse_typst;

    // convert-b-08
    #[test]
    fn the_files_a_drawing_reads_are_named_from_the_root() {
        let read = |code: &str| {
            let root = parse_typst(&format!("#{code}"));
            rooted(&root.children[1], "chapters/one.typ")
        };
        assert_eq!(
            read("grid(image(\"a.png\", alt: \"b.png\"), image(\"../c.png\"), [\"d.png\"])"),
            "grid(image(\"/chapters/a.png\", alt: \"b.png\"), image(\"/c.png\"), [\"d.png\"])"
        );
        assert_eq!(
            read("table(..csv(\"d.csv\").flatten(), image(\"/e.png\"), read-me(\"f\"))"),
            "table(..csv(\"/chapters/d.csv\").flatten(), image(\"/e.png\"), read-me(\"f\"))"
        );
        assert_eq!(read("include \"g.typ\""), "include \"/chapters/g.typ\"");
    }
}
