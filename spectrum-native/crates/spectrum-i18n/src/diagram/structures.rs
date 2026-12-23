//! spectrum-diagram: the Structures & Mechanics studio (`studios/structures*`): its tabs, tools, palette, inspector, Style and live solver.
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.

mod en_au;
mod zh_cn;
mod zh_tw;

crate::area! {
    /// A string of this part of the composer.
    pub enum Key {
        /// The header's sub-tab.
        TabBeams,
        /// The header's sub-tab.
        TabMohr,
        /// The header's sub-tab.
        TabFluid,
        /// Why the drawing can't be written or read (a quiet badge).
        NotYet,
        /// Why the drawing can't be written or read (a quiet badge).
        OnlyTikz,
        /// Why the drawing can't be written or read (a quiet badge).
        FromDrawing,
        /// The solver's line at the inspector's foot ({status}: what the solve found; {reactions}: the support reactions).
        LiveSolver,
        /// The solver's line at the inspector's foot ({status}: what the solve found; {reactions}: the support reactions).
        LiveSolverWith,
        /// What the solve found (also written in en-AU into the code's heading).
        SolveEmpty,
        /// What the solve found (also written in en-AU into the code's heading).
        SolveOnBar,
        /// What the solve found (also written in en-AU into the code's heading).
        SolveUnstable,
        /// What the solve found (also written in en-AU into the code's heading).
        SolveUnbalanced,
        /// What the solve found (also written in en-AU into the code's heading).
        SolveIndeterminate,
        /// What the solve found (also written in en-AU into the code's heading).
        SolveDeterminate,
        /// What the solve found (also written in en-AU into the code's heading).
        EiUsed,
        /// What the solve found (also written in en-AU into the code's heading).
        RelativeEiUsed,
        /// What the solve found (also written in en-AU into the code's heading).
        RelativeEaUsed,
        /// What the solve found (also written in en-AU into the code's heading).
        ANode,
        /// What the solve found (also written in en-AU into the code's heading).
        NodeNamed,
        /// What the solve found (also written in en-AU into the code's heading).
        MemberNamed,
        /// What the solve found (also written in en-AU into the code's heading).
        Sideways,
        /// What the solve found (also written in en-AU into the code's heading).
        UpAndDown,
        /// What the solve found (also written in en-AU into the code's heading).
        ByTurning,
        /// A note beside the solver's status.
        LoadOnNothing,
        /// A note beside the solver's status.
        MomentOnHinge,
        /// The deflected shape is drawn without values: some beam has no EI entered.
        DeflectionNeedsEi,
        /// The inspector's title for what's selected.
        Parts,
        /// The inspector's title for what's selected.
        TrussBar,
        /// The inspector's title for what's selected.
        Beam,
        /// The inspector's title for what's selected.
        Support,
        /// The inspector's title for what's selected.
        PointLoad,
        /// The inspector's title for what's selected.
        Moment,
        /// The inspector's title for what's selected.
        DistributedLoad,
        /// The inspector's title for what's selected.
        Dimension,
        /// The inspector's title for what's selected.
        Label,
        /// The inspector's title for what's selected.
        Angle,
        /// The inspector's title for what's selected.
        SectionCut,
        /// The inspector's title for what's selected.
        Joint,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        PositionX,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        Sag,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        Stiffness,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        Settlement,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        ValueIn,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        WStart,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        WEnd,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        FromX,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        ToX,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        Offset,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        JointX,
        /// A row of the inspector with its unit ({unit}: kN, m, kN/m…).
        JointY,
        /// A row or fold of the inspector.
        StartReleased,
        /// A row or fold of the inspector.
        EndReleased,
        /// A row of the inspector with its unit ({unit}: kN m²).
        EIOf,
        /// A row or fold of the inspector.
        EARelative,
        /// A row or fold of the inspector.
        Drawn,
        /// A row or fold of the inspector.
        Straight,
        /// A row or fold of the inspector.
        Parabola,
        /// A row or fold of the inspector.
        SBend,
        /// A row or fold of the inspector.
        Bend,
        /// A row or fold of the inspector.
        ShowItsAxis,
        /// A row or fold of the inspector.
        SagsLabel,
        /// A row or fold of the inspector.
        Type,
        /// A row or fold of the inspector.
        Turned,
        /// A row or fold of the inspector.
        SquareToMember,
        /// A row or fold of the inspector.
        PushesTowards,
        /// A row or fold of the inspector.
        Clockwise,
        /// A row or fold of the inspector.
        PerPlanLength,
        /// A row or fold of the inspector.
        Measures,
        /// A row or fold of the inspector.
        Across,
        /// A row or fold of the inspector.
        Up,
        /// A row or fold of the inspector.
        Along,
        /// A row or fold of the inspector.
        Text,
        /// A row or fold of the inspector.
        From,
        /// A row or fold of the inspector.
        To,
        /// A row or fold of the inspector.
        KeepOtherSide,
        /// A row or fold of the inspector.
        Letter,
        /// A row or fold of the inspector.
        InternalHinge,
        /// A row or fold of the inspector.
        ShearRelease,
        /// A row or fold of the inspector.
        TurnBy,
        /// A row or fold of the inspector.
        ColourAndThickness,
        /// A row or fold of the inspector.
        Thickness,
        /// A row or fold of the inspector.
        Normal,
        /// A row or fold of the inspector.
        InPt,
        /// A row or fold of the inspector.
        ThicknessPt,
        /// A row or fold of the inspector.
        Colour,
        /// A row or fold of the inspector.
        Pin,
        /// A row or fold of the inspector.
        Roller,
        /// A row or fold of the inspector.
        Fixed,
        /// A row or fold of the inspector.
        Guided,
        /// A row or fold of the inspector.
        Spring,
        /// A row or fold of the inspector.
        TurningSpring,
        /// The Style's rows, folds and choices.
        AutoSolvedDiagrams,
        /// The Style's rows, folds and choices.
        DiagramColours,
        /// The Style's rows, folds and choices.
        UnitsAndNumbers,
        /// The Style's rows, folds and choices.
        AxialAFD,
        /// The Style's rows, folds and choices.
        ShearSFD,
        /// The Style's rows, folds and choices.
        BendingBMD,
        /// The Style's rows, folds and choices.
        AxialForcesFill,
        /// The Style's rows, folds and choices.
        ShearForcesFill,
        /// The Style's rows, folds and choices.
        BendingMomentsFill,
        /// The Style's rows, folds and choices.
        FillOpacity,
        /// The Style's rows, folds and choices.
        Cut,
        /// The Style's rows, folds and choices.
        Shows,
        /// The Style's rows, folds and choices.
        Loading,
        /// The Style's rows, folds and choices.
        FreeBody,
        /// The Style's rows, folds and choices.
        FreeBodyDiagrams,
        /// The Style's rows, folds and choices.
        MemberForces,
        /// The Style's rows, folds and choices.
        JointFreeBody,
        /// The Style's rows, folds and choices.
        SectionFreeBody,
        /// The Style's rows, folds and choices.
        Deflection,
        /// The Style's rows, folds and choices.
        NotDrawn,
        /// The Style's rows, folds and choices.
        Fitted,
        /// The Style's rows, folds and choices.
        TrueFactor,
        /// The Style's rows, folds and choices.
        DeflectionFactor,
        /// The Style's rows, folds and choices.
        XAtZeroShear,
        /// The Style's rows, folds and choices.
        MomentsDrawn,
        /// The Style's rows, folds and choices.
        TensionSide,
        /// The Style's rows, folds and choices.
        PositiveUp,
        /// The Style's rows, folds and choices.
        ConvertTo,
        /// The Style's rows, folds and choices.
        RelabelAs,
        /// The Style's rows, folds and choices.
        SignificantFigures,
        /// The Style's rows, folds and choices.
        SiunitxUnits,
        /// The Style's rows, folds and choices.
        JointLetters,
        /// The Style's rows, folds and choices.
        WidthOnThePageCm,
        /// The Style's rows, folds and choices.
        GridStep,
        /// The Style's rows, folds and choices.
        KNAndM,
        /// The Style's rows, folds and choices.
        NAndMm,
        /// The Style's rows, folds and choices.
        KipAndFt,
        /// The Style's rows, folds and choices.
        LbAndIn,
        /// The palette's tool switch, groups and parts.
        Select,
        /// The palette's tool switch, groups and parts.
        Truss,
        /// The palette's tool switch, groups and parts.
        TemplatesCantileverFrame,
        /// The palette's tool switch, groups and parts.
        SupportsDragToNode,
        /// The palette's tool switch, groups and parts.
        LoadsReleases,
        /// The palette's tool switch, groups and parts.
        Members,
        /// The palette's tool switch, groups and parts.
        DimensionsNotes,
        /// The palette's tool switch, groups and parts.
        PointForce,
        /// The palette's tool switch, groups and parts.
        UniformUDL,
        /// The palette's tool switch, groups and parts.
        LinearLoad,
        /// The palette's tool switch, groups and parts.
        Moment2,
        /// The palette's tool switch, groups and parts.
        Moment3,
        /// The palette's tool switch, groups and parts.
        ReleasedEnd,
        /// The palette's tool switch, groups and parts.
        BentBeam,
        /// The palette's tool switch, groups and parts.
        Dimension2,
        /// The palette's tool switch, groups and parts.
        Dimension3,
        /// The palette's tool switch, groups and parts.
        Dimension4,
        /// The palette's tool switch, groups and parts.
        Axes,
        /// A command on the selection (an inspector button).
        Turn90,
        /// A command on the selection (an inspector button).
        TurnBack90,
        /// A command on the selection (an inspector button).
        MirrorLeftToRight,
        /// A command on the selection (an inspector button).
        MirrorTopToBottom,
    }
}
