//! spectrum-diagram: the Plots & Data studio (`studios/plots*`: the sub-tabs, tools, inspector, Style, table import and code errors).
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.
//! The inspector's rows, the tools and the sub-tabs name their labels in en-AU words, and
//! `crate::i18n::words` finds the key with those words.

mod en_au;
mod zh_cn;
mod zh_hk;
mod zh_tw;

crate::area! {
    zh_hk;
    /// A string of this part of the composer.
    pub enum Key {
        /// Header sub-tab.
        TabCurve,
        /// Header sub-tab.
        TabBode,
        /// Header sub-tab: several plots in a grid.
        TabGroup,
        /// Header sub-tab.
        TabSurface,
        /// The code tab's error for Mermaid typed over a plot.
        WrittenAs,
        /// The code tab's error.
        GroupplotUnclosed,
        /// The code tab's error.
        AxisUnclosed,
        /// The code tab's error.
        NoAxis,
        /// The code tab's error.
        NoSemicolon,
        /// The code tab's error.
        OptionsUnclosed,
        /// The code tab's error.
        LilaqUnclosed,
        /// The code tab's error.
        NoLilaq,
        /// The code tab's error for a series Typst can't sample ({id} is its id).
        NotSampled,
        /// Table import: the columns chosen can't make a plot.
        ImportColumns,
        /// Table import: too many series.
        ImportTooMany,
        /// Table import: a column with no numbers.
        ImportNoNumbers,
        /// Tool.
        Select,
        /// Tool: a reference line.
        Guide,
        /// Tool and annotation kind.
        Tangent,
        /// Tool and annotation kind.
        Secant,
        /// Tool: a shaded area.
        Area,
        /// Tool: a label on the curve.
        Callout,
        /// Inspector title: a series.
        Series,
        /// A series in a choice.
        SeriesN,
        /// A function's series in a choice.
        SeriesFunction,
        /// Inspector title: an annotation.
        Annotation,
        /// An annotation's kind.
        Kind,
        /// Annotation kind.
        PointDrops,
        /// Annotation kind.
        ReferenceLine,
        /// Annotation kind.
        ShadedArea,
        /// Annotation kind.
        CurveLabel,
        /// An annotation's curve.
        On,
        /// An area down to the x axis.
        XAxisZero,
        /// What an area goes down to.
        DownTo,
        /// A guide's direction; a series' line.
        Line,
        /// A vertical guide.
        UpDownAt,
        /// A horizontal guide.
        AcrossAt,
        /// The end of a range.
        To,
        /// The start of a range.
        From,
        /// An annotation's label.
        LabelLatex,
        /// Where an annotation's label goes.
        LabelGoes,
        /// A label's place.
        AboveRight,
        /// A label's place.
        Above,
        /// A label's place.
        Below,
        /// A label's place.
        Left,
        /// A label's place.
        Right,
        /// A colour.
        Colour,
        /// A series' expression.
        Expression,
        /// A series' legend entry.
        Legend,
        /// A series' line.
        Solid,
        /// A series' line.
        Dashed,
        /// A series' line.
        Dotted,
        /// A series' line.
        DashDot,
        /// A choice: none.
        NoneChoice,
        /// Fold: a series' look.
        Look,
        /// A series' markers.
        ShowMarkers,
        /// The plot's title.
        Title,
        /// The x axis' label.
        XLabel,
        /// The y axis' label.
        YLabel,
        /// The x axis' range.
        XMin,
        /// The x axis' range.
        XMax,
        /// The y axis' range.
        YMin,
        /// The y axis' range.
        YMax,
        /// The plot's grid.
        Grid,
        /// Grid: major lines.
        Major,
        /// Grid: major and minor lines.
        Both,
        /// Write units with siunitx.
        SiUnits,
    }
}
