//! spectrum-diagram: the annotate canvas (`draw/annotate*`): marking up an image with arrows,
//! boxes and labels.
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.

mod en_au;
mod zh_cn;
mod zh_tw;

crate::area! {
    /// A string of this part of the composer.
    pub enum Key {
        /// The palette group of annotate's tools.
        Annotate,
        /// A tool.
        LineOrArrow,
        /// A tool and a selection's title.
        Rectangle,
        /// A tool and a selection's title.
        Ellipse,
        /// A tool, a selection's title and a mark.
        Cross,
        /// A tool and a selection's title.
        LiquidOrSolid,
        /// A tool and a selection's title.
        HatchedBoundary,
        /// A tool and a selection's title.
        Dimension,
        /// A tool and a selection's title.
        FreeSurface,
        /// A tool and a selection's title.
        Point,
        /// A tool and a selection's title.
        Leader,
        /// A selection's title.
        Arrow,
        /// A selection's title and the dash row's label.
        Line,
        /// A selection's title.
        Annotation,
        /// A leader with no words, on the canvas.
        TextPlaceholder,
        /// A row: a dimension's words, and where they sit.
        Text,
        /// A row: a point's letter.
        Letter,
        /// A row: a leader's words.
        Words,
        /// A row.
        Colour,
        /// The colour row's default.
        Black,
        /// A row.
        Width,
        /// A row.
        Arrowheads,
        /// The bend row.
        BendNone,
        /// The bend row.
        BendLeft,
        /// The bend row.
        BendRight,
        /// A row.
        HatchOtherSide,
        /// A row.
        Measures,
        /// A row.
        Mark,
        /// A row.
        LetterSide,
        /// A row.
        Arrowhead,
        /// A row.
        ArrowheadSize,
        /// The cross's size row.
        Size,
        /// A row.
        Fill,
        /// The Drawn as row's default.
        TintAsSlides,
        /// A row.
        DrawnAs,
        /// A row.
        Outline,
        /// A row.
        RoundedCorners,
        /// A row.
        LightFill,
        /// A row.
        LoopArrow,
        /// The fold of a closed shape's extras.
        Extras,
        /// An option.
        None,
        /// An arrowheads option.
        AtTheEnd,
        /// An arrowheads option.
        AtTheStart,
        /// An arrowheads option.
        AtBothEnds,
        /// An arrowhead: TikZ's tip name.
        Latex,
        /// An arrowhead: TikZ's tip name.
        Stealth,
        /// An arrowhead.
        OpenTriangle,
        /// An arrowhead.
        Plain,
        /// An arrowhead size.
        Small,
        /// An arrowhead size.
        Medium,
        /// An arrowhead size.
        Large,
        /// A line option.
        Solid,
        /// A line option.
        Dashed,
        /// A line option.
        Dotted,
        /// A line option.
        DashDot,
        /// A width option.
        ThinAsCircuit,
        /// A width option.
        Semithick,
        /// A width option.
        Thick,
        /// A width option.
        VeryThick,
        /// A loop option.
        Clockwise,
        /// A loop option.
        Anticlockwise,
        /// A measures option.
        BetweenEnds,
        /// A measures option.
        Across,
        /// A measures option.
        UpAndDown,
        /// A text option.
        BesideLine,
        /// A text option.
        InAGap,
        /// A mark option.
        Dot,
        /// A letter side option.
        Right,
        /// A letter side option.
        Left,
        /// A letter side option.
        Above,
        /// A letter side option.
        Below,
    }
}
