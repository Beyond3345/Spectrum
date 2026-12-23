//! One file's state through the conversion (2.8's `newState`): the constructs held as tokens
//! (blocks), the typed text standing in for an inline token, the pieces of LaTeX pandoc writes as
//! Typst, and the text kept out of every pass (held).

use std::sync::OnceLock;

use super::re::{g, re, replace};
use crate::floats::{FigureSize, TableModel};
use crate::latex_read::{environments, mask_comments};

/// An inline token's Typst: in markup and in maths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Inline {
    pub text: String,
    pub maths: String,
}

/// `\includegraphics` options as a size; natural: the image's own size, only cropped.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ImageSize {
    pub size: FigureSize,
    pub natural: bool,
}

/// The picture in a figure or a panel.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Graphic {
    /// A TikZ picture or a standalone drawing, compiled to PDF: its number in the context.
    Picture { n: usize, size: Option<ImageSize> },
    /// A standalone drawing's own PDF, or None when neither it nor its source is there.
    Standalone {
        path: Option<String>,
        size: Option<ImageSize>,
    },
    /// An image file, or None when it isn't in the project.
    Image {
        path: Option<String>,
        size: Option<ImageSize>,
    },
}

impl Graphic {
    pub(crate) fn size(&self) -> Option<&ImageSize> {
        let (Self::Picture { size, .. } | Self::Standalone { size, .. } | Self::Image { size, .. }) =
            self;
        size.as_ref()
    }
}

/// One panel of a figure: a sub-figure, a minipage or a picture.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Panel {
    pub graphics: Vec<Graphic>,
    /// What else it has, a piece.
    pub text: Option<usize>,
    pub top: bool,
    pub centre: bool,
    pub caption: Option<usize>,
    pub label: Option<String>,
}

/// How a figure's panels are labelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelLabels {
    /// Sub-figures (a), (b).
    Sub,
    /// Figures side by side, each with its own caption.
    Separate,
    /// Pictures under one caption.
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Layout {
    Single(Graphic),
    Panels {
        labels: PanelLabels,
        panels: Vec<Panel>,
        columns: usize,
    },
    /// Anything else (text, a box), a piece.
    Content(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Figure {
    pub placement: String,
    pub caption: Option<usize>,
    pub label: Option<String>,
    /// What is under it to read, a source line, each a piece.
    pub notes: Vec<usize>,
    /// A table float with no tabular.
    pub table: bool,
    pub layout: Layout,
}

/// One tabular as the table tool's model, its cells pieces.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tabular {
    /// The model without its cells.
    pub model: TableModel,
    pub cells: Vec<Vec<Option<usize>>>,
    pub widths: Option<Vec<String>>,
    pub long: bool,
    /// A tabular with no rules and no space at its sides, as Typst to LaTeX writes a `#grid`.
    pub grid: bool,
    /// An xltabular's own caption, as LaTeX.
    pub caption: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Table {
    pub float: bool,
    pub placement: String,
    pub tables: Vec<Tabular>,
    pub caption: Option<usize>,
    pub label: Option<String>,
    /// (mark, text piece)
    pub notes: Vec<(String, usize)>,
}

/// A file of the project a listing prints, from its first line to its last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CodeFile {
    pub path: String,
    pub first: Option<usize>,
    pub last: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listing {
    pub code: String,
    /// The file whose code it prints, in place of its own.
    pub file: Option<CodeFile>,
    pub language: String,
    /// The caption as LaTeX, until the pre-pass makes it a piece.
    pub caption_source: Option<String>,
    pub caption: Option<usize>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Algorithm {
    /// Whether it is a float, not pseudocode in the text.
    pub float: bool,
    /// Pseudocode in commands the converter doesn't know, as its LaTeX.
    pub source: Option<String>,
    pub placement: String,
    pub caption: Option<usize>,
    pub label: Option<String>,
    /// (Input: or Output:, text piece)
    pub inputs: Vec<(&'static str, usize)>,
    /// (level, text piece)
    pub lines: Vec<(usize, usize)>,
    pub numbered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Theorem {
    pub name: String,
    pub title: Option<usize>,
    pub label: Option<String>,
    pub body: usize,
}

/// A held construct.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BlockKind {
    Raw(String),
    Figure(Box<Figure>),
    Table(Box<Table>),
    Listing(Listing),
    Algorithm(Algorithm),
    Theorem(Theorem),
    Titlepage {
        body: usize,
    },
    Abstract {
        body: usize,
    },
    Columns {
        count: f64,
        body: usize,
    },
    /// `\maketitle`, `\tableofcontents`, `\listoffigures`, `\listoftables` or `\appendix`.
    Page(String),
    Numbering {
        style: String,
    },
    Bibliography {
        title: Option<String>,
    },
    Include {
        path: String,
    },
}

impl BlockKind {
    /// 2.8's `kind`.
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Raw(_) => "raw",
            Self::Figure(_) => "figure",
            Self::Table(_) => "table",
            Self::Listing(_) => "listing",
            Self::Algorithm(_) => "algorithm",
            Self::Theorem(_) => "theorem",
            Self::Titlepage { .. } => "titlepage",
            Self::Abstract { .. } => "abstract",
            Self::Columns { .. } => "columns",
            Self::Page(name) => name,
            Self::Numbering { .. } => "numbering",
            Self::Bibliography { .. } => "bibliography",
            Self::Include { .. } => "include",
        }
    }
}

/// The date `\maketitle` prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MetaDate {
    Today,
    None,
    Piece(usize),
}

/// The main file's title block, each part a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Meta {
    pub title: Option<usize>,
    pub author: Option<usize>,
    pub date: MetaDate,
}

/// What a region's original is in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegionSource {
    Table,
    Titlepage,
    Algorithm,
}

impl RegionSource {
    fn names(self) -> &'static [&'static str] {
        match self {
            Self::Table => &[
                "table",
                "table*",
                "tabular",
                "tabularx",
                "xltabular",
                "threeparttable",
            ],
            Self::Titlepage => &["titlepage"],
            Self::Algorithm => &["algorithm", "algorithm*", "algorithmic"],
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct State {
    pub file: String,
    pub source: String,
    /// The environments a region may come from, read once: see [`State::environments_of`].
    environments: OnceLock<[Vec<(usize, usize)>; 3]>,
    pub blocks: Vec<BlockKind>,
    pub inlines: Vec<Inline>,
    pub pieces: Vec<String>,
    pub held: Vec<String>,
    pub comments: Vec<String>,
    pub meta: Option<Meta>,
}

impl State {
    pub(crate) fn new(file: &str, source: &str) -> Self {
        Self {
            file: file.to_owned(),
            source: source.to_owned(),
            ..Self::default()
        }
    }

    /// Where the file's own tables, title pages or algorithms are, comments blanked.
    pub(crate) fn environments_of(&self, from: RegionSource) -> &[(usize, usize)] {
        let all = self.environments.get_or_init(|| {
            let masked = mask_comments(&self.source);
            [
                RegionSource::Table,
                RegionSource::Titlepage,
                RegionSource::Algorithm,
            ]
            .map(|kind| {
                environments(&masked, kind.names())
                    .iter()
                    .map(|env| (env.start, env.end))
                    .collect()
            })
        });
        &all[from as usize]
    }

    /// Holds a construct: its token, a paragraph of its own.
    pub(crate) fn block(&mut self, kind: BlockKind) -> String {
        self.blocks.push(kind);
        format!("\n\nSPXB{}X\n\n", self.blocks.len() - 1)
    }

    /// A block of Typst as it is.
    pub(crate) fn raw(&mut self, typst: impl Into<String>) -> String {
        self.block(BlockKind::Raw(typst.into()))
    }

    /// A comment inside a paragraph, a line of its own wherever pandoc puts it.
    pub(crate) fn comment(&mut self, typst: String) -> String {
        self.comments.push(typst);
        format!("SPXC{}X", self.comments.len() - 1)
    }

    /// An inline token for Typst text, which in maths is that text as content.
    pub(crate) fn inline(&mut self, text: &str) -> String {
        self.inline_maths(text, &format!("#[{text}]"))
    }

    /// An inline token with its text in markup and in maths.
    pub(crate) fn inline_maths(&mut self, text: &str, maths: &str) -> String {
        self.inlines.push(Inline {
            text: text.to_owned(),
            maths: maths.to_owned(),
        });
        format!("SPXI{}X", self.inlines.len() - 1)
    }

    /// Text kept out of every pass.
    pub(crate) fn hold(&mut self, text: &str) -> String {
        self.held.push(text.to_owned());
        format!("SPXH{}X", self.held.len() - 1)
    }

    /// text with each held token's text back.
    pub(crate) fn restore(&self, text: &str) -> String {
        replace(re!(r"SPXH(\d+)X"), text, |m| {
            match g(m, 1).parse::<usize>().ok().and_then(|n| self.held.get(n)) {
                Some(held) => self.restore(held),
                None => g(m, 0).to_owned(),
            }
        })
    }

    /// The line of a construct in its file, found by its first characters.
    pub(crate) fn line_of(&self, snippet: &str) -> Option<usize> {
        crate::service::common::line_of(&self.source, snippet)
    }
}
