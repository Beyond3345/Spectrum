//! The house writers for figures and tables in LaTeX, Typst and Markdown, shared by the Insert figure and table
//! panel and the converters. A port of 2.8.1's `apps/backend/src/latex/floats.js`, output for output; the models
//! deserialise from the JSON 2.8 keeps (`floats.d.ts`).

mod figures;

mod markdown;
mod table_latex;
mod tables;
mod typst;

use serde::{Deserialize, Serialize};

pub use figures::{
    diagram_image_latex, diagram_latex, figure_latex, figure_set_latex, graphics_options,
    panel_width, placement_of, width_arg,
};
pub(crate) use figures::{graphics_path, plain_path};
pub use markdown::{figure_markdown, table_markdown};
pub use table_latex::table_latex;
pub use tables::{
    escape_cell, fit_merges, fit_part_rules, header_rows, merge_at, number_format, table_edges,
    table_notes, table_rules,
};
pub use typst::{
    figure_set_typst, figure_typst, figure_typst_include, table_typst, typst_markup,
    typst_placement, typst_text,
};

/// How an image is sized.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SizeMode {
    /// A share of the line (or of its panel): `fraction`.
    #[default]
    Line,
    /// An exact width in mm.
    Width,
    /// An exact height in mm.
    Height,
    /// A box in mm the image fits inside without stretching.
    Box,
    /// A scale of its own size.
    Scale,
}

/// An image's size; `trim` crops mm off the left, bottom, right and top.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FigureSize {
    pub mode: SizeMode,
    pub fraction: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    pub trim: Option<[f64; 4]>,
}

/// One figure, or a diagram: 2.8's `FigureOptions`, `FigureTextOptions` and the diagram options in one.
/// `width` is a share of the line; `None` is a diagram at its own size (and the whole line elsewhere).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FigureOptions {
    pub path: String,
    pub width: Option<f64>,
    pub caption: String,
    pub label: String,
    /// LaTeX's placement letters (`!htbpH`); Typst's placement comes from them too.
    pub placement: String,
    /// `figure*` across both columns.
    pub span: bool,
    /// How the image is sized; without it, `width` as a share of the line.
    pub size: Option<FigureSize>,
    /// The caption is markup of the target language already (the converter's), written as it is.
    pub markup: bool,
    /// What the image shows, for screen readers and PDF/UA (Typst).
    pub alt: String,
}

/// One image of a [`FigureSet`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FigurePanel {
    pub path: String,
    pub caption: String,
    pub label: String,
    pub alt: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FigureLayout {
    #[default]
    Row,
    Grid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FigureLabels {
    /// Sub-figures (a), (b) with subcaption.
    #[default]
    Sub,
    /// Separate figures, each with its own number.
    Separate,
    /// The one caption alone.
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FigureAlign {
    Top,
    #[default]
    Bottom,
    Centre,
}

/// Several images in one figure: in one row or a grid of columns.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FigureSet {
    pub panels: Vec<FigurePanel>,
    pub layout: FigureLayout,
    pub columns: usize,
    pub labels: FigureLabels,
    pub align: FigureAlign,
    pub size: FigureSize,
    pub caption: String,
    pub label: String,
    pub placement: String,
    pub span: bool,
    pub markup: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TableLines {
    #[default]
    Booktabs,
    Grid,
    Minimal,
    None,
}

/// tabularx and xltabular stretch to the line with X columns; xltabular also breaks across pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TableEnv {
    #[default]
    Tabular,
    Tabularx,
    Xltabular,
}

impl TableEnv {
    fn name(self) -> &'static str {
        match self {
            Self::Tabular => "tabular",
            Self::Tabularx => "tabularx",
            Self::Xltabular => "xltabular",
        }
    }
}

/// A merged block of cells: its top-left cell, and how many rows and columns it covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TableMerge {
    pub r: usize,
    pub c: usize,
    pub rows: usize,
    pub cols: usize,
}

/// A short rule under row `row` across columns `from` to `to` (both counted from 0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TablePartRule {
    pub row: usize,
    pub from: usize,
    pub to: usize,
}

/// The table tool's model.
#[allow(clippy::struct_excessive_bools, reason = "the JSON shape 2.8 keeps")]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TableModel {
    pub cells: Vec<Vec<String>>,
    pub env: TableEnv,
    /// l, c or r per column, X in tabularx and xltabular, and S for siunitx's numbers.
    pub align: Vec<String>,
    pub lines: TableLines,
    /// Edges (`table_edges`' names) whose line was turned on or off by hand.
    pub toggled: Vec<String>,
    pub header: bool,
    /// Wrap in a table environment with `\centering`, a caption and a label.
    pub float: bool,
    pub placement: String,
    /// `table*` across both columns.
    pub span: bool,
    pub caption: String,
    pub label: String,
    pub escape: bool,
    pub merges: Vec<TableMerge>,
    pub part_rules: Vec<TablePartRule>,
    /// A `\\` typed in a cell is a line break inside it, through makecell.
    pub breaks: bool,
    /// Notes under the table, one a line, through threeparttable.
    pub notes: String,
    /// Typst: the cells and caption are Typst markup already, written as they are.
    pub markup: bool,
}

/// A threeparttable note: `mark` is its `\tnote{mark}`, or empty for a plain note.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableNote {
    pub mark: String,
    pub text: String,
}

/// Where a line can go, by name: the horizontal edges top to bottom, the vertical ones left to right.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableEdges {
    pub h: Vec<String>,
    pub v: Vec<String>,
}

/// Each edge's line: 0 none, 1 single, 2 double.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableRules {
    pub h: Vec<u8>,
    pub v: Vec<u8>,
}
