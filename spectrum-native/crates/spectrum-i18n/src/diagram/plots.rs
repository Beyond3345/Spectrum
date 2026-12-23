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
        /// A series' kind.
        KindFunction,
        /// A series' kind.
        KindPoints,
        /// A series' kind.
        KindFit,
        /// A series' kind.
        KindData,
        /// A series' kind.
        KindParametric,
        /// A series' kind.
        KindPolar,
        /// A series' kind.
        KindPiecewise,
        /// A series' kind.
        KindSignal,
        /// A series' kind.
        KindQuiver,
        /// A series' kind.
        KindSurface,
        /// A series' kind.
        KindHistogram,
        /// A function's formula.
        ExprFunction,
        /// A curve's x.
        ExprX,
        /// A curve's y.
        ExprY,
        /// A polar curve's radius.
        ExprPolar,
        /// A surface's height.
        ExprSurface,
        /// A field's x part.
        ArrowAcross,
        /// A field's y part.
        ArrowUp,
        /// The start of a range.
        XFrom,
        /// The end of a range.
        XTo,
        /// The start of a range.
        YFrom,
        /// The end of a range.
        YTo,
        /// The start of a range.
        TFrom,
        /// The end of a range.
        TTo,
        /// The start of a field's range.
        XYFrom,
        /// The end of a field's range.
        XYTo,
        /// How many points a curve is drawn with.
        Samples,
        /// The same for each piece.
        SamplesPiece,
        /// The same along a surface's side.
        SamplesSide,
        /// How many arrows along a field's side.
        ArrowsSide,
        /// A field's switch.
        OneLength,
        /// Note under it.
        OneLengthHint,
        /// The box for points.
        PointsLabel,
        /// Note under it.
        PointsHint,
        /// Follows it when some lines can't be read.
        LinesLeftOut,
        /// The box for a histogram's data.
        ValuesLabel,
        /// Note under it.
        ValuesHint,
        /// A histogram's bins.
        Bins,
        /// The box for a piecewise function.
        PiecesLabel,
        /// Note under it.
        PiecesHint,
        /// Under a formula nothing can be drawn from ({formula}: as typed).
        FormulaUnread,
        /// A fit's series.
        ThroughPoints,
        /// A fit's switch, and an axes style.
        ThroughOrigin,
        /// Note where there is no series of points.
        PointsFirst,
        /// What an empty end of a fit's range is.
        PointsRange,
        /// Note under a fit.
        FitEquation,
        /// Note under a fit that can't be worked out.
        FitNeedsPoints,
        /// A data series' file.
        DataFileLabel,
        /// On the canvas, for a series of a data file with none chosen.
        NoFileChosen,
        /// On the canvas, for a series whose file has no numbers in its columns.
        NoNumbersInFile,
        /// A data file's column.
        XColumn,
        /// A data file's column.
        YColumn,
        /// How a data file's columns are separated.
        SplitBy,
        /// A separator.
        Commas,
        /// A separator.
        Semicolons,
        /// A separator.
        Tabs,
        /// A separator.
        Spaces,
        /// A data file's column.
        ErrorColumn,
        /// A signal's shape.
        Waveform,
        /// A waveform.
        Sine,
        /// A waveform.
        Square,
        /// A waveform.
        Triangle,
        /// A waveform.
        Sawtooth,
        /// A waveform.
        Pulse,
        /// A waveform.
        Rectified,
        /// A waveform.
        Step,
        /// A signal's size.
        Amplitude,
        /// A signal's period.
        Period,
        /// A step's size.
        StepHeight,
        /// When a step comes.
        StepAt,
        /// A pulse train's duty cycle.
        Duty,
        /// A series' legend entry.
        LegendLatex,
        /// A function's switch.
        Breaks,
        /// Note under it.
        BreaksHint,
        /// A switch of a series of points.
        Smooth,
        /// Note under it.
        SmoothHint,
        /// A series' switch.
        Bars,
        /// A series' switch.
        Stems,
        /// The shape of a series' marks.
        MarkShape,
        /// A series' line.
        NoLine,
        /// A choice left to pgfplots.
        Auto,
        /// A mark.
        FilledCircle,
        /// A mark.
        OpenCircle,
        /// A mark.
        Cross,
        /// A mark.
        Plus,
        /// A mark.
        FilledSquare,
        /// A mark.
        OpenSquare,
        /// A mark.
        FilledTriangle,
        /// A mark.
        OpenTriangle,
        /// A mark.
        FilledDiamond,
        /// A mark.
        OpenDiamond,
        /// The axes in the inspector's menu, and their style.
        Axes,
        /// Fold: the axes' less used fields.
        AxesFold,
        /// A surface's third axis.
        ZLabel,
        /// A legend's place.
        TopLeft,
        /// A legend's place.
        TopRight,
        /// A legend's place.
        BottomLeft,
        /// A legend's place.
        BottomRight,
        /// A legend's place.
        OutsideRight,
        /// A legend's place.
        BelowRow,
        /// The plot's size.
        WidthCm,
        /// The plot's size.
        HeightCm,
        /// An axes switch.
        Equal,
        /// Note under it.
        EqualHint,
        /// An axes switch.
        XReverse,
        /// An axes switch.
        Bw,
        /// Note under it.
        BwHint,
        /// An axes style.
        AxesBox,
        /// An axes style.
        AxesSketch,
        /// An axis' scale.
        XScale,
        /// Under the x scale: a series starts at 0 or below.
        LogStartHint,
        /// An axis' scale.
        YScale,
        /// A scale.
        Linear,
        /// A scale.
        Logarithmic,
        /// Where the ticks are.
        XTicks,
        /// Where the ticks are.
        YTicks,
        /// Note under them.
        TicksHint,
        /// Tick numbers.
        Decimals,
        /// Tick numbers.
        Plain,
        /// Note under it.
        PlainHint,
        /// Tick numbers.
        Comma,
        /// Note under the siunitx switch.
        SiUnitsHint,
        /// Fold: an annotation's less used fields.
        LabelFold,
        /// Note under a shaded area.
        AreaHint,
        /// Note where no annotation but a line or an area can show.
        NoFunctionHint,
        /// What an empty end of a surface's y range is.
        AsX,
        /// Button.
        AddSeries,
        /// Button.
        AddAnnotation,
        /// A series in a choice.
        SeriesKind,
        /// A part of a group in the inspector's menu.
        AnnotationAt,
        InPanel,
        /// The group itself in that menu.
        AllPanels,
        /// A group's field.
        GroupColumns,
    }
}
