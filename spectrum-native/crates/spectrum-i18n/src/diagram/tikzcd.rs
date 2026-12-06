//! spectrum-diagram: the commutative diagrams (`studios/tikzcd*`): their tools, palette, commands, inspector and parse errors.
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.

mod en_au;
mod zh_cn;
mod zh_tw;

crate::area! {
    /// A string of this part of the composer.
    pub enum Key {
        /// Why typed tikz-cd can't be read onto the grid (a quiet badge).
        NeedsBegin,
        /// Why typed tikz-cd can't be read onto the grid (a quiet badge).
        OptionsOpen,
        /// Why typed tikz-cd can't be read onto the grid (a quiet badge).
        NeedsEnd,
        /// Why typed tikz-cd can't be read onto the grid (a quiet badge).
        ABraceIsntClosed,
        /// Why typed tikz-cd can't be read onto the grid (a quiet badge).
        AnOptionIsntClosed,
        /// Why typed tikz-cd can't be read onto the grid (a quiet badge).
        AQuoteIsntClosed,
        /// The palette's tool switch, its group and part, and the inspector's title.
        Select,
        /// The palette's tool switch, its group and part, and the inspector's title.
        Object,
        /// The palette's tool switch, its group and part, and the inspector's title.
        Arrow,
        /// The palette's tool switch, its group and part, and the inspector's title.
        Commutative,
        /// A command on a selected arrow (an inspector button).
        FlipLabelSide,
        /// A command on a selected arrow (an inspector button).
        ReverseArrow,
        /// A row of the inspector, its fold, or one of its choices.
        Label,
        /// A row of the inspector, its fold, or one of its choices.
        Row,
        /// A row of the inspector, its fold, or one of its choices.
        Column,
        /// A row of the inspector, its fold, or one of its choices.
        SwapLabelSide,
        /// A row of the inspector, its fold, or one of its choices.
        ArrowKind,
        /// A row of the inspector, its fold, or one of its choices.
        Plain,
        /// A row of the inspector, its fold, or one of its choices.
        Double,
        /// A row of the inspector, its fold, or one of its choices.
        MapsTo,
        /// A row of the inspector, its fold, or one of its choices.
        Equal,
        /// A row of the inspector, its fold, or one of its choices.
        Tail,
        /// A row of the inspector, its fold, or one of its choices.
        Harpoon,
        /// A row of the inspector, its fold, or one of its choices.
        Style,
        /// A row of the inspector, its fold, or one of its choices.
        HookTail,
        /// A row of the inspector, its fold, or one of its choices.
        TwoHeads,
        /// A row of the inspector, its fold, or one of its choices.
        Dashed,
        /// A row of the inspector, its fold, or one of its choices.
        Dotted,
        /// A row of the inspector, its fold, or one of its choices.
        ParallelShift,
        /// A row of the inspector, its fold, or one of its choices.
        None,
        /// A row of the inspector, its fold, or one of its choices.
        Left,
        /// A row of the inspector, its fold, or one of its choices.
        Right,
        /// A row of the inspector, its fold, or one of its choices.
        Curve,
        /// A row of the inspector, its fold, or one of its choices.
        Straight,
        /// A row of the inspector, its fold, or one of its choices.
        BendLeft,
        /// A row of the inspector, its fold, or one of its choices.
        BendRight,
        /// A row of the inspector, its fold, or one of its choices.
        LoopSide,
        /// A row of the inspector, its fold, or one of its choices.
        Above,
        /// A row of the inspector, its fold, or one of its choices.
        Below,
    }
}
