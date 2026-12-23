//! spectrum-diagram: the Graphs & Flow studio (`studios/graphs*`): its tabs, shapes, palette, inspector and commands.
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.

mod en_au;
mod zh_cn;
mod zh_tw;

crate::area! {
    /// A string of this part of the composer.
    pub enum Key {
        /// The header's sub-tab.
        TabFlowchart,
        /// The header's sub-tab.
        TabAutomata,
        /// The header's sub-tab.
        TabBlocks,
        /// Why the drawing can't be written or read (a quiet badge).
        NotYet,
        /// Why the drawing can't be written or read (a quiet badge).
        MermaidUnread,
        /// Why the drawing can't be written or read (a quiet badge).
        BraceOpen,
        /// Why the drawing can't be written or read (a quiet badge).
        NeedsBegin,
        /// Why the drawing can't be written or read (a quiet badge).
        NeedsEnd,
        /// Why the drawing can't be written or read (a quiet badge).
        EndOwnLine,
        /// Why the drawing can't be written or read (a quiet badge).
        NeedsDiagram,
        /// Why the drawing can't be written or read (a quiet badge).
        NeedsClosing,
        /// The inspector's title for what's selected.
        Items,
        /// The inspector's title for what's selected.
        Box,
        /// The inspector's title for what's selected.
        Arrow,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Process,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Rounded,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Decision,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Terminal,
        /// A shape on the palette, in the inspector's Shape and as its title.
        InputOutput,
        /// A shape on the palette, in the inspector's Shape and as its title.
        ManualStep,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Connector,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Ellipse,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Text,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Maths,
        /// A shape on the palette, in the inspector's Shape and as its title.
        State,
        /// A shape on the palette, in the inspector's Shape and as its title.
        AcceptingState,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Cylinder,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Document,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Operator,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Stack,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Container,
        /// A shape on the palette, in the inspector's Shape and as its title.
        ManualInput,
        /// A shape on the palette, in the inspector's Shape and as its title.
        OffPage,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Gain,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Takeoff,
        /// A shape on the palette, in the inspector's Shape and as its title.
        Swimlane,
        /// A group of the palette.
        Labels,
        /// A group of the palette.
        DataIO,
        /// The palette's tool switch.
        Select,
        /// The palette's tool switch.
        Connect,
        /// A row of the inspector, or one of its choices.
        Label,
        /// A row of the inspector, or one of its choices.
        Shape,
        /// A row of the inspector, or one of its choices.
        WidthCm,
        /// A row of the inspector, or one of its choices.
        HeightCm,
        /// A row of the inspector, or one of its choices.
        WrapTheText,
        /// A row of the inspector, or one of its choices.
        StartArrow,
        /// A row of the inspector, or one of its choices.
        Repeated,
        /// A row of the inspector, or one of its choices.
        Cells,
        /// A row of the inspector, or one of its choices.
        Points,
        /// A row of the inspector, or one of its choices.
        TitleBand,
        /// A row of the inspector, or one of its choices.
        Top,
        /// A row of the inspector, or one of its choices.
        Right,
        /// A row of the inspector, or one of its choices.
        Bottom,
        /// A row of the inspector, or one of its choices.
        Left,
        /// A row of the inspector, or one of its choices.
        None,
        /// A row of the inspector, or one of its choices.
        FromAbove,
        /// A row of the inspector, or one of its choices.
        FromTheRight,
        /// A row of the inspector, or one of its choices.
        FromBelow,
        /// A row of the inspector, or one of its choices.
        FromTheLeft,
        /// A row of the inspector, or one of its choices.
        LoopSide,
        /// A row of the inspector, or one of its choices.
        Route,
        /// A row of the inspector, or one of its choices.
        Straight,
        /// A row of the inspector, or one of its choices.
        RightAngled,
        /// A row of the inspector, or one of its choices.
        Curved,
        /// A row of the inspector, or one of its choices.
        BentToOneSide,
        /// A row of the inspector, or one of its choices.
        LabelAlongTheArrow,
        /// A row of the inspector, or one of its choices.
        JunctionSign,
        /// A row of the inspector, or one of its choices.
        Arrowheads,
        /// A row of the inspector, or one of its choices.
        AtTheEnd,
        /// A row of the inspector, or one of its choices.
        AtTheStart,
        /// A row of the inspector, or one of its choices.
        BothEnds,
        /// A row of the inspector, or one of its choices.
        LabelSits,
        /// A row of the inspector, or one of its choices.
        OnTheLine,
        /// A row of the inspector, or one of its choices.
        OnTheLeft,
        /// A row of the inspector, or one of its choices.
        OnTheRight,
        /// A row of the inspector: a box's fill colour.
        Fill,
        /// A row of the inspector: the colour of an outline or an arrow.
        LineColour,
        /// A row of the inspector: a label's colour, when only labels are picked.
        TextColour,
        /// The colour with none chosen.
        Black,
        /// A row of the inspector.
        Dashes,
        /// Dashes: none.
        Solid,
        /// Dashes: dashed.
        Dashed,
        /// Dashes: dotted.
        Dotted,
        /// A row of the inspector: how thick the line is.
        Thickness,
        /// Thickness: the usual.
        Thin,
        /// Thickness: thick.
        Thick,
        /// Thickness: very thick.
        VeryThick,
        /// A command on the selection (an inspector button).
        TurnLeft,
        /// A command on the selection (an inspector button).
        TurnRight,
        /// A command on the selection (an inspector button).
        FlipHorizontally,
        /// A command on the selection (an inspector button).
        FlipVertically,
        /// A command on the selection (an inspector button).
        AlignHorizontally,
        /// A command on the selection (an inspector button).
        AlignVertically,
        /// A command on the selection (an inspector button).
        DistributeHorizontally,
        /// A command on the selection (an inspector button).
        DistributeVertically,
        /// Why a Mermaid diagram couldn't be drawn: its CLI isn't installed.
        MermaidNoCli,
        /// Another reason.
        MermaidNotRun,
        /// Another; `why` is what the CLI said.
        MermaidCliSaid,
        /// Another.
        MermaidTimedOut,
        /// Another.
        MermaidBadSvg,
        /// Another.
        MermaidTooLarge,
        /// Another.
        MermaidScale,
        /// Another.
        MermaidPngUnread,
    }
}
