//! spectrum-diagram: the Maths & Geometry studio (`studios/maths*`: vector diagrams, the sub-tabs, the tools, the inspector and the Style).
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.
//! The inspector's rows, the tools and the palette name their labels in en-AU words, and
//! `crate::i18n::words` finds the key with those words.

mod en_au;
mod zh_cn;
mod zh_tw;

crate::area! {
    /// A string of this part of the composer.
    pub enum Key {
        /// Header sub-tab: vector diagrams.
        TabVectors,
        /// Header sub-tab: the conic and the linear transformation.
        TabConics,
        /// Header sub-tab: commutative diagrams.
        TabCommutative,
        /// The code tab's error for a figure this build doesn't draw.
        NotDrawnYet,
        /// The code tab's error for Typst or Mermaid typed over a vector diagram.
        WrittenAsTikz,
        /// The code tab's error for vector code with no drawing.
        NoDrawing,
        /// Tool: select.
        Select,
        /// Tool: a point.
        Point,
        /// Tool, part and kind: a vector.
        Vector,
        /// Palette group.
        Primitives,
        /// Palette group.
        Constructions,
        /// Palette group; an axes item's title.
        Axes,
        /// Part and kind: a segment.
        Segment,
        /// Part: a line.
        Line,
        /// Part: a line from its equation.
        FromEquation,
        /// Part: a circle.
        Circle,
        /// Part: an arc.
        Arc,
        /// Part: an angle.
        Angle,
        /// Part: a right-angle mark.
        RightAngle,
        /// Part: a polygon.
        Polygon,
        /// Part: a highlighted segment.
        Highlight,
        /// Part: equal-length ticks.
        EqualTicks,
        /// Part: a drop to an axis.
        DropToAxis,
        /// Part: drops to both axes.
        DropToBoth,
        /// Part: a text note; its title and field.
        Text,
        /// Construction.
        Midpoint,
        /// Construction.
        RatioPoint,
        /// Construction part.
        FootPerp,
        /// Construction.
        Sum,
        /// Construction.
        Difference,
        /// Construction.
        Intersection,
        /// Construction.
        ScalarMultiple,
        /// Construction part.
        Translate,
        /// Construction part.
        Reflect,
        /// Construction part.
        Parallel,
        /// Construction part.
        Perpendicular,
        /// Part: 2D axes.
        Cartesian,
        /// Command with nothing selected.
        AddPanel,
        /// Command: reverse a line.
        Reverse,
        /// Command: the angle's other side.
        OtherSide,
        /// Command: the arc's other part.
        OtherPart,
        /// Command: construct the foot.
        FootOfPerpendicular,
        /// Command: reflect in the line.
        ReflectInLine,
        /// Command: translate the vector.
        TranslateVector,
        /// Command: a parallel through the point.
        ParallelThrough,
        /// Command: a perpendicular through the point.
        PerpendicularThrough,
        /// Command.
        Turn90,
        /// Command.
        Turn45,
        /// Command.
        Turn15,
        /// Command.
        MirrorLeftRight,
        /// Command.
        MirrorTopBottom,
        /// A colour.
        Colour,
        /// A line's thickness.
        Thickness,
        /// A thickness given in pt.
        InPt,
        /// The usual thickness.
        Normal,
        /// A value left to the drawing's Style.
        AsInStyle,
        /// A TikZ thickness.
        UltraThin,
        /// A TikZ thickness.
        VeryThin,
        /// A TikZ thickness.
        Thin,
        /// A TikZ thickness.
        Semithick,
        /// A TikZ thickness.
        Thick,
        /// A TikZ thickness.
        VeryThick,
        /// A TikZ thickness.
        UltraThick,
        /// Dashes: none.
        Solid,
        /// Dashes: dashed.
        Dashed,
        /// Dashes: dotted.
        Dotted,
        /// Dashes: dash dot.
        DashDot,
        /// Dashes: custom.
        Custom,
        /// A line's dashes.
        Dashes,
        /// A custom dash's on length.
        DashOn,
        /// A custom dash's off length.
        DashOff,
        /// Opacity.
        Opacity,
        /// A label's text.
        Label,
        /// A label placed where it's clear.
        WhereClear,
        /// A line's label beside the arrow.
        BesideArrow,
        /// Where a label sits.
        LabelSits,
        /// A line's label's place along it.
        LabelAlong,
        /// A point's label's distance.
        LabelDistance,
        /// A label's size.
        TextSize,
        /// A label's colour.
        TextColour,
        /// A fill colour.
        Fill,
        /// A fill's opacity.
        FillOpacity,
        /// A label's side.
        Above,
        /// A label's side.
        AboveRight,
        /// A label's side.
        Right,
        /// A label's side.
        BelowRight,
        /// A label's side.
        Below,
        /// A label's side.
        BelowLeft,
        /// A label's side.
        Left,
        /// A label's side.
        AboveLeft,
        /// A point's name.
        Name,
        /// A point's dot.
        Dot,
        /// A ratio point's m.
        RatioM,
        /// A ratio point's n.
        RatioN,
        /// A ratio point's labels.
        RatioLabels,
        /// A choice: none.
        NoneChoice,
        /// Fold: a point's look.
        DotLook,
        /// A dot's shape.
        Filled,
        /// A dot's shape.
        Open,
        /// A dot's shape.
        Cross,
        /// A dot's shape.
        Shape,
        /// A dot's size.
        DotSize,
        /// A line's kind.
        LineThrough,
        /// A line's kind.
        Highlighted,
        /// A line's kind.
        Kind,
        /// Fold.
        DashesOpacity,
        /// A line's end tip.
        EndTip,
        /// Fold.
        LinkLook,
        /// A line's start tip.
        StartTip,
        /// A line with two tips.
        DoubleHeaded,
        /// An arrow at a line's middle.
        ArrowMiddle,
        /// A tip's size.
        TipSize,
        /// Ticks: one.
        One,
        /// Ticks: two.
        Two,
        /// Ticks: three.
        Three,
        /// A line's equal-length ticks.
        EqualLengthTicks,
        /// Axes: x's start.
        XFrom,
        /// Axes: x's end.
        XTo,
        /// Axes: y's start.
        YFrom,
        /// Axes: y's end.
        YTo,
        /// The x axis; its name.
        XAxis,
        /// The y axis; its name.
        YAxis,
        /// Axes: ticks and numbers.
        TicksNumbers,
        /// Axes: O at the origin.
        OriginO,
        /// Axes and Style: the grid.
        Grid,
        /// Fold.
        AxesLook,
        /// Axes: the ticks' step.
        Step,
        /// Axes: a tick's length.
        TickLength,
        /// Axes: the numbers' size.
        NumberSize,
        /// Axes: the tips.
        ArrowTips,
        /// Axes: the grid's colour.
        GridColour,
        /// Axes: the grid's thickness.
        GridThickness,
        /// Fold.
        SizeColour,
        /// A right-angle mark on the other side.
        OnOtherSide,
        /// A drop to both axes.
        BothAxes,
        /// A drop's axis.
        ToThe,
        /// A radius.
        Radius,
        /// An angle's double arc.
        DoubleArc,
        /// Fold.
        AngleLook,
        /// An angle's arrow.
        TurnArrow,
        /// Fold.
        EqLineLook,
        /// A panel's caption.
        Caption,
        /// A panel's shift.
        Shift,
        /// Inspector title.
        TitlePanel,
        /// Inspector title.
        TitlePoint,
        /// Inspector title.
        TitlePolygon,
        /// Inspector title.
        TitleRight,
        /// Inspector title.
        TitleDrop,
        /// Inspector title.
        TitleAngle,
        /// Inspector title.
        TitleCircle,
        /// Inspector title.
        TitleArc,
        /// Inspector title.
        TitleEqLine,
        /// Inspector title for several things.
        TitleItems,
        /// Style.
        Scale,
        /// Style.
        ArrowTip,
        /// Style.
        VectorThickness,
        /// Style.
        LineThickness,
        /// Style.
        PointSize,
        /// Style: how vector names are written.
        VectorNames,
        /// Style: bold names.
        NotationBold,
        /// Style: arrowed names.
        NotationVec,
        /// Style: long-arrowed names.
        NotationArrow,
        /// Style fold: the free points' coordinates.
        Coordinates,
        /// Style fold: the panels.
        Panels,
        /// Style: a panel's caption.
        PanelCaption,
        /// Style: a panel's shift.
        PanelShift,
    }
}
