//! spectrum-diagram: the Circuits studio (`studios/circuits*`): its tools, palette, inspector, style and commands, and its catalogue's parts.
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.

mod en_au;
mod zh_cn;
mod zh_tw;

crate::area! {
    /// A string of this part of the composer.
    pub enum Key {
        /// The palette's tool switch.
        ToolSelect,
        /// The palette's tool switch.
        ToolWire,
        /// The palette's group of the drawing's own blocks.
        SubCircuits,
        /// A command on the selection (an inspector button).
        MakeSubCircuit,
        /// A command on the selection (an inspector button).
        ExpandSubCircuit,
        /// A command on the selection (an inspector button).
        Turn,
        /// A command on the selection (an inspector button).
        Turn45,
        /// A command on the selection (an inspector button).
        Flip,
        /// A command on the selection (an inspector button).
        FlipUpDown,
        /// Why code can't be read onto the canvas (a quiet badge).
        NotMermaid,
        /// Why code can't be read onto the canvas (a quiet badge).
        NoPicture,
        /// Why code can't be read onto the canvas (a quiet badge).
        MustBegin,
        /// Why code can't be read onto the canvas (a quiet badge).
        MustEnd,
        /// Why code can't be read onto the canvas (a quiet badge).
        OptionsNotCanvas,
        /// Why code can't be read onto the canvas (a quiet badge).
        CtikzsetNotCanvas,
        /// Why code can't be read onto the canvas (a quiet badge).
        ZapMustOpen,
        /// Why code can't be read onto the canvas (a quiet badge).
        ZapMustEnd,
        /// Why code can't be read onto the canvas (a quiet badge).
        SelfContaining,
        /// The inspector's title for what's selected.
        Items,
        /// The inspector's title for what's selected.
        TitleWire,
        /// The inspector's title for what's selected.
        TitleSubCircuit,
        /// A fold of the inspector.
        FoldMore,
        /// A fold of the inspector.
        FoldWireMarks,
        /// A fold of the inspector.
        FoldPins,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkVoltage,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkVoltageSide,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkCurrent,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkCurrentSide,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkCurrentDirection,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkFlow,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkFlowSide,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkFlowDirection,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkCurrentN,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkCurrentNSide,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkCurrentNDirection,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkFlowN,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkFlowNSide,
        /// A row of the inspector for a voltage, current or flow mark.
        MarkFlowNDirection,
        /// A row of the inspector for a voltage, current or flow mark.
        FlipPolarity,
        /// A row of the inspector.
        Text,
        /// A row of the inspector.
        Label,
        /// A row of the inspector.
        LabelSide,
        /// A row of the inspector.
        Value,
        /// A row of the inspector.
        PoleStart,
        /// A row of the inspector.
        PoleEnd,
        /// A row of the inspector.
        Mirror,
        /// A row of the inspector.
        Invert,
        /// A row of the inspector.
        SizePercent,
        /// A row of the inspector.
        Name,
        /// A row of the inspector.
        Colour,
        /// A row of the inspector.
        Black,
        /// A row of the inspector.
        Bold,
        /// A row of the inspector.
        Italic,
        /// A row of the inspector.
        FontSize,
        /// A row of the inspector.
        Rotation,
        /// A row of the inspector.
        FlipX,
        /// A row of the inspector.
        FlipY,
        /// A row of the inspector.
        LabelPins,
        /// A row of the inspector.
        LabelPinsOf,
        /// A row of the inspector.
        PinShow,
        /// A row of the inspector.
        PinNumberOf,
        /// A row of the inspector.
        Segment,
        /// A row of the inspector.
        Route,
        /// A row of the inspector.
        Arrowheads,
        /// A row of the inspector.
        LevelCm,
        /// The Style menu's rows.
        StyleSymbols,
        /// The Style menu's rows.
        StyleLogic,
        /// The Style menu's rows.
        StyleNot,
        /// The Style menu's rows.
        StyleInductors,
        /// The Style menu's rows.
        StyleResistors,
        /// The Style menu's rows.
        StyleVoltages,
        /// The Style menu's rows.
        StyleVoltageDir,
        /// The Style menu's rows.
        StyleDiodes,
        /// The Style menu's rows.
        StyleLabels,
        /// The Style menu's rows.
        StyleSi,
        /// The Style menu's rows.
        StyleLength,
        /// The Style's symbol sets rows.
        CircuitSymbols,
        /// The Style's symbol sets rows.
        SpringsDampersAndMasses,
        /// The Style's symbol sets rows.
        MechanicalSupports,
        /// The Style's symbol sets rows.
        FluidMechanics,
        /// The Style's symbol sets rows.
        ConstructionMaterials,
        /// A choice in the inspector or the Style menu.
        DefaultDirection,
        /// A choice in the inspector or the Style menu.
        Forwards,
        /// A choice in the inspector or the Style menu.
        Backwards,
        /// A choice in the inspector or the Style menu.
        None,
        /// A choice in the inspector or the Style menu.
        FilledDot,
        /// A choice in the inspector or the Style menu.
        OpenDot,
        /// A choice in the inspector or the Style menu.
        Straight,
        /// A choice in the inspector or the Style menu.
        AcrossThenUpDown,
        /// A choice in the inspector or the Style menu.
        UpDownThenAcross,
        /// A choice in the inspector or the Style menu.
        AtTheEnd,
        /// A choice in the inspector or the Style menu.
        AtTheStart,
        /// A choice in the inspector or the Style menu.
        AtBothEnds,
        /// A choice in the inspector or the Style menu.
        Script,
        /// A choice in the inspector or the Style menu.
        Footnote,
        /// A choice in the inspector or the Style menu.
        Small,
        /// A choice in the inspector or the Style menu.
        Normal,
        /// A choice in the inspector or the Style menu.
        Large,
        /// A choice in the inspector or the Style menu.
        Letters,
        /// A choice in the inspector or the Style menu.
        Pin,
        /// A choice in the inspector or the Style menu.
        Both,
        /// A choice in the inspector or the Style menu.
        Water,
        /// A choice in the inspector or the Style menu.
        Oil,
        /// A choice in the inspector or the Style menu.
        Mercury,
        /// A choice in the inspector or the Style menu.
        DefaultSide,
        /// A choice in the inspector or the Style menu.
        StyleDefault,
        /// A choice in the inspector or the Style menu.
        Above,
        /// A choice in the inspector or the Style menu.
        Below,
        /// A choice in the inspector or the Style menu.
        Left,
        /// A choice in the inspector or the Style menu.
        Right,
        /// A choice in the inspector or the Style menu.
        American,
        /// A choice in the inspector or the Style menu.
        European,
        /// A choice in the inspector or the Style menu.
        AsTheSymbols,
        /// A choice in the inspector or the Style menu.
        EuropeanIEC,
        /// A choice in the inspector or the Style menu.
        IEEE,
        /// A choice in the inspector or the Style menu.
        Triangle,
        /// A choice in the inspector or the Style menu.
        Circle,
        /// A choice in the inspector or the Style menu.
        CuteLooped,
        /// A choice in the inspector or the Style menu.
        AmericanBumps,
        /// A choice in the inspector or the Style menu.
        EuropeanFilledBox,
        /// A choice in the inspector or the Style menu.
        AmericanZigzag,
        /// A choice in the inspector or the Style menu.
        EuropeanBox,
        /// A choice in the inspector or the Style menu.
        AndAmerican,
        /// A choice in the inspector or the Style menu.
        CurvedArrowEur,
        /// A choice in the inspector or the Style menu.
        StraightArrow,
        /// A choice in the inspector or the Style menu.
        AndRaised,
        /// A choice in the inspector or the Style menu.
        CircuitikzsDefault,
        /// A choice in the inspector or the Style menu.
        RisingPotentialRP,
        /// A choice in the inspector or the Style menu.
        ElectricFieldEF,
        /// A choice in the inspector or the Style menu.
        Empty,
        /// A choice in the inspector or the Style menu.
        Filled,
        /// A choice in the inspector or the Style menu.
        OutlinedWithABar,
        /// A choice in the inspector or the Style menu.
        UprightUnlessAlong,
        /// A choice in the inspector or the Style menu.
        AlwaysUpright,
        /// A choice in the inspector or the Style menu.
        AlongThePart,
        /// A group of the parts list.
        ResistorsAndImpedances,
        /// A group of the parts list.
        CapacitorsAndInductors,
        /// A group of the parts list.
        Sources,
        /// A group of the parts list.
        Switches,
        /// A group of the parts list.
        DiodesAndThyristors,
        /// A group of the parts list.
        Transistors,
        /// A group of the parts list.
        MOSFETs,
        /// A group of the parts list.
        MUStyle,
        /// A group of the parts list.
        AmplifiersAndChips,
        /// A group of the parts list.
        Logic,
        /// A group of the parts list.
        MetersAndLamps,
        /// A group of the parts list.
        GroundSupplyAndTerminals,
        /// A group of the parts list.
        Transformers,
        /// A group of the parts list.
        Mechanical,
        /// A group of the parts list.
        Supports,
        /// A group of the parts list.
        FlowchartShapes,
        /// A group of the parts list.
        PointsAndMarks,
        /// A group of the parts list.
        PipesAndFittings,
        /// A group of the parts list.
        TanksAndManometers,
        /// A group of the parts list.
        HydrostaticsAndBuoyancy,
        /// A group of the parts list.
        ViscosityAndSurfaceTension,
        /// A group of the parts list.
        TestSpecimens,
        /// A group of the parts list.
        SectionsAndBrickwork,
        /// A group of the parts list.
        Blocks,
        /// A part on the palette, and the inspector's title when it's selected.
        Resistor,
        /// A part on the palette, and the inspector's title when it's selected.
        VariableResistor,
        /// A part on the palette, and the inspector's title when it's selected.
        Potentiometer,
        /// A part on the palette, and the inspector's title when it's selected.
        Impedance,
        /// A part on the palette, and the inspector's title when it's selected.
        ImpedanceTextInside,
        /// A part on the palette, and the inspector's title when it's selected.
        Fuse,
        /// A part on the palette, and the inspector's title when it's selected.
        Capacitor,
        /// A part on the palette, and the inspector's title when it's selected.
        PolarisedCapacitor,
        /// A part on the palette, and the inspector's title when it's selected.
        VariableCapacitor,
        /// A part on the palette, and the inspector's title when it's selected.
        CapacitorCurvedPlate,
        /// A part on the palette, and the inspector's title when it's selected.
        Inductor,
        /// A part on the palette, and the inspector's title when it's selected.
        VariableInductor,
        /// A part on the palette, and the inspector's title when it's selected.
        CentreTappedInductor,
        /// A part on the palette, and the inspector's title when it's selected.
        VoltageSource,
        /// A part on the palette, and the inspector's title when it's selected.
        CurrentSource,
        /// A part on the palette, and the inspector's title when it's selected.
        ACVoltageSource,
        /// A part on the palette, and the inspector's title when it's selected.
        ControlledVoltageSource,
        /// A part on the palette, and the inspector's title when it's selected.
        ControlledCurrentSource,
        /// A part on the palette, and the inspector's title when it's selected.
        Battery,
        /// A part on the palette, and the inspector's title when it's selected.
        Cell,
        /// A part on the palette, and the inspector's title when it's selected.
        PhotovoltaicSource,
        /// A part on the palette, and the inspector's title when it's selected.
        PhotovoltaicModule,
        /// A part on the palette, and the inspector's title when it's selected.
        DCDCConverter,
        /// A part on the palette, and the inspector's title when it's selected.
        InverterDCAC,
        /// A part on the palette, and the inspector's title when it's selected.
        SwitchNormallyOpen,
        /// A part on the palette, and the inspector's title when it's selected.
        SwitchNormallyClosed,
        /// A part on the palette, and the inspector's title when it's selected.
        PushButton,
        /// A part on the palette, and the inspector's title when it's selected.
        SwitchClosing,
        /// A part on the palette, and the inspector's title when it's selected.
        SwitchOpening,
        /// A part on the palette, and the inspector's title when it's selected.
        ChangeoverSwitch,
        /// A part on the palette, and the inspector's title when it's selected.
        Diode,
        /// A part on the palette, and the inspector's title when it's selected.
        LED,
        /// A part on the palette, and the inspector's title when it's selected.
        ZenerDiode,
        /// A part on the palette, and the inspector's title when it's selected.
        ZenerDiodeBothEndsBent,
        /// A part on the palette, and the inspector's title when it's selected.
        SchottkyDiode,
        /// A part on the palette, and the inspector's title when it's selected.
        Photodiode,
        /// A part on the palette, and the inspector's title when it's selected.
        Thyristor,
        /// A part on the palette, and the inspector's title when it's selected.
        Triac,
        /// A part on the palette, and the inspector's title when it's selected.
        NPNTransistor,
        /// A part on the palette, and the inspector's title when it's selected.
        PNPTransistor,
        /// A part on the palette, and the inspector's title when it's selected.
        NChannelJFET,
        /// A part on the palette, and the inspector's title when it's selected.
        PChannelJFET,
        /// A part on the palette, and the inspector's title when it's selected.
        NChannelIGBT,
        /// A part on the palette, and the inspector's title when it's selected.
        PChannelIGBT,
        /// A part on the palette, and the inspector's title when it's selected.
        NChannelMOSFETEnhancement,
        /// A part on the palette, and the inspector's title when it's selected.
        PChannelMOSFETEnhancement,
        /// A part on the palette, and the inspector's title when it's selected.
        NChannelMOSFETDepletion,
        /// A part on the palette, and the inspector's title when it's selected.
        PChannelMOSFETDepletion,
        /// A part on the palette, and the inspector's title when it's selected.
        NChannelMOSFETWithBulk,
        /// A part on the palette, and the inspector's title when it's selected.
        PChannelMOSFETWithBulk,
        /// A part on the palette, and the inspector's title when it's selected.
        NChannelMOSFETIEEEEnhancement,
        /// A part on the palette, and the inspector's title when it's selected.
        PChannelMOSFETIEEEEnhancement,
        /// A part on the palette, and the inspector's title when it's selected.
        NChannelMOSFETIEEEDepletion,
        /// A part on the palette, and the inspector's title when it's selected.
        PChannelMOSFETIEEEDepletion,
        /// A part on the palette, and the inspector's title when it's selected.
        NChannelIGFETEnhancement,
        /// A part on the palette, and the inspector's title when it's selected.
        PChannelIGFETEnhancement,
        /// A part on the palette, and the inspector's title when it's selected.
        NChannelIGFETDepletion,
        /// A part on the palette, and the inspector's title when it's selected.
        PChannelIGFETDepletion,
        /// A part on the palette, and the inspector's title when it's selected.
        NChannelIGFETWithBulk,
        /// A part on the palette, and the inspector's title when it's selected.
        PChannelIGFETWithBulk,
        /// A part on the palette, and the inspector's title when it's selected.
        MUNChannelMOSFETEnhancement,
        /// A part on the palette, and the inspector's title when it's selected.
        MUPChannelMOSFETEnhancement,
        /// A part on the palette, and the inspector's title when it's selected.
        MUNChannelMOSFETDepletion,
        /// A part on the palette, and the inspector's title when it's selected.
        MUPChannelMOSFETDepletion,
        /// A part on the palette, and the inspector's title when it's selected.
        MUNChannelMOSFETWithBulkEnhancement,
        /// A part on the palette, and the inspector's title when it's selected.
        MUPChannelMOSFETWithBulkEnhancement,
        /// A part on the palette, and the inspector's title when it's selected.
        MUNChannelMOSFETWithBulkDepletion,
        /// A part on the palette, and the inspector's title when it's selected.
        MUPChannelMOSFETWithBulkDepletion,
        /// A part on the palette, and the inspector's title when it's selected.
        MUIdealDiode,
        /// A part on the palette, and the inspector's title when it's selected.
        MUCurrentSourceBox,
        /// A part on the palette, and the inspector's title when it's selected.
        MUACVoltageSource,
        /// A part on the palette, and the inspector's title when it's selected.
        MUACVoltageSourceSineWithAnd,
        /// A part on the palette, and the inspector's title when it's selected.
        OpAmp,
        /// A part on the palette, and the inspector's title when it's selected.
        Amplifier,
        /// A part on the palette, and the inspector's title when it's selected.
        Buffer,
        /// A part on the palette, and the inspector's title when it's selected.
        Chip8Pins,
        /// A part on the palette, and the inspector's title when it's selected.
        ANDGate,
        /// A part on the palette, and the inspector's title when it's selected.
        ORGate,
        /// A part on the palette, and the inspector's title when it's selected.
        NOTGate,
        /// A part on the palette, and the inspector's title when it's selected.
        NANDGate,
        /// A part on the palette, and the inspector's title when it's selected.
        NORGate,
        /// A part on the palette, and the inspector's title when it's selected.
        XORGate,
        /// A part on the palette, and the inspector's title when it's selected.
        XNORGate,
        /// A part on the palette, and the inspector's title when it's selected.
        Ammeter,
        /// A part on the palette, and the inspector's title when it's selected.
        Voltmeter,
        /// A part on the palette, and the inspector's title when it's selected.
        Lamp,
        /// A part on the palette, and the inspector's title when it's selected.
        Meter,
        /// A part on the palette, and the inspector's title when it's selected.
        MeterWithAnArrow,
        /// A part on the palette, and the inspector's title when it's selected.
        Oscilloscope,
        /// A part on the palette, and the inspector's title when it's selected.
        Ground,
        /// A part on the palette, and the inspector's title when it's selected.
        ReferenceGround,
        /// A part on the palette, and the inspector's title when it's selected.
        SignalGround,
        /// A part on the palette, and the inspector's title when it's selected.
        SupplyPositive,
        /// A part on the palette, and the inspector's title when it's selected.
        SupplyNegative,
        /// A part on the palette, and the inspector's title when it's selected.
        VoltageBetweenTwoPoints,
        /// A part on the palette, and the inspector's title when it's selected.
        Terminal,
        /// A part on the palette, and the inspector's title when it's selected.
        CrossingJump,
        /// A part on the palette, and the inspector's title when it's selected.
        CrossingPlain,
        /// A part on the palette, and the inspector's title when it's selected.
        Transformer,
        /// A part on the palette, and the inspector's title when it's selected.
        TransformerWithCore,
        /// A part on the palette, and the inspector's title when it's selected.
        Spring,
        /// A part on the palette, and the inspector's title when it's selected.
        Damper,
        /// A part on the palette, and the inspector's title when it's selected.
        Mass,
        /// A part on the palette, and the inspector's title when it's selected.
        Inerter,
        /// A part on the palette, and the inspector's title when it's selected.
        ViscoelasticElement,
        /// A part on the palette, and the inspector's title when it's selected.
        MotorOrGenerator,
        /// A part on the palette, and the inspector's title when it's selected.
        GroundHatched,
        /// A part on the palette, and the inspector's title when it's selected.
        PinnedSupport,
        /// A part on the palette, and the inspector's title when it's selected.
        WallHatched,
        /// A part on the palette, and the inspector's title when it's selected.
        CeilingHatched,
        /// A part on the palette, and the inspector's title when it's selected.
        CartOnWheels,
        /// A part on the palette, and the inspector's title when it's selected.
        Process,
        /// A part on the palette, and the inspector's title when it's selected.
        StartOrEnd,
        /// A part on the palette, and the inspector's title when it's selected.
        Decision,
        /// A part on the palette, and the inspector's title when it's selected.
        InputOrOutput,
        /// A part on the palette, and the inspector's title when it's selected.
        Database,
        /// A part on the palette, and the inspector's title when it's selected.
        Ellipse,
        /// A part on the palette, and the inspector's title when it's selected.
        Point,
        /// A part on the palette, and the inspector's title when it's selected.
        OpenPoint,
        /// A part on the palette, and the inspector's title when it's selected.
        RightAngleMark,
        /// A part on the palette, and the inspector's title when it's selected.
        Axes,
        /// A part on the palette, and the inspector's title when it's selected.
        Pipe,
        /// A part on the palette, and the inspector's title when it's selected.
        PipeNarrow,
        /// A part on the palette, and the inspector's title when it's selected.
        Reducer,
        /// A part on the palette, and the inspector's title when it's selected.
        Nozzle,
        /// A part on the palette, and the inspector's title when it's selected.
        Bend90,
        /// A part on the palette, and the inspector's title when it's selected.
        Bend45,
        /// A part on the palette, and the inspector's title when it's selected.
        TeeJunction,
        /// A part on the palette, and the inspector's title when it's selected.
        Valve,
        /// A part on the palette, and the inspector's title when it's selected.
        Pump,
        /// A part on the palette, and the inspector's title when it's selected.
        Turbine,
        /// A part on the palette, and the inspector's title when it's selected.
        PressureGauge,
        /// A part on the palette, and the inspector's title when it's selected.
        SectionMarker,
        /// A part on the palette, and the inspector's title when it's selected.
        CentreLine,
        /// A part on the palette, and the inspector's title when it's selected.
        ControlVolume,
        /// A part on the palette, and the inspector's title when it's selected.
        VelocityProfileUniform,
        /// A part on the palette, and the inspector's title when it's selected.
        VelocityProfileLinear,
        /// A part on the palette, and the inspector's title when it's selected.
        VelocityProfileParabolic,
        /// A part on the palette, and the inspector's title when it's selected.
        Streamline,
        /// A part on the palette, and the inspector's title when it's selected.
        Streamtube,
        /// A part on the palette, and the inspector's title when it's selected.
        FreeSurfaceMark,
        /// A part on the palette, and the inspector's title when it's selected.
        OpenTank,
        /// A part on the palette, and the inspector's title when it's selected.
        ClosedTank,
        /// A part on the palette, and the inspector's title when it's selected.
        CylindricalTank,
        /// A part on the palette, and the inspector's title when it's selected.
        UTubeManometer,
        /// A part on the palette, and the inspector's title when it's selected.
        DifferentialManometer,
        /// A part on the palette, and the inspector's title when it's selected.
        InvertedUTubeManometer,
        /// A part on the palette, and the inspector's title when it's selected.
        InclinedManometer,
        /// A part on the palette, and the inspector's title when it's selected.
        ColumnOfThreeLiquids,
        /// A part on the palette, and the inspector's title when it's selected.
        PiezometerTube,
        /// A part on the palette, and the inspector's title when it's selected.
        Barometer,
        /// A part on the palette, and the inspector's title when it's selected.
        HydraulicJack,
        /// A part on the palette, and the inspector's title when it's selected.
        Gate,
        /// A part on the palette, and the inspector's title when it's selected.
        Hinge,
        /// A part on the palette, and the inspector's title when it's selected.
        Stop,
        /// A part on the palette, and the inspector's title when it's selected.
        PressureDistributionTriangular,
        /// A part on the palette, and the inspector's title when it's selected.
        PressureDistributionTrapezoidal,
        /// A part on the palette, and the inspector's title when it's selected.
        ResultantForce,
        /// A part on the palette, and the inspector's title when it's selected.
        FloatingBlock,
        /// A part on the palette, and the inspector's title when it's selected.
        Hydrometer,
        /// A part on the palette, and the inspector's title when it's selected.
        ShipHullSection,
        /// A part on the palette, and the inspector's title when it's selected.
        Incline,
        /// A part on the palette, and the inspector's title when it's selected.
        FixedAndMovingPlates,
        /// A part on the palette, and the inspector's title when it's selected.
        CapillaryTubeRise,
        /// A part on the palette, and the inspector's title when it's selected.
        CapillaryTubeDepression,
        /// A part on the palette, and the inspector's title when it's selected.
        ContactAngle,
        /// A part on the palette, and the inspector's title when it's selected.
        CubeBetweenPlatens,
        /// A part on the palette, and the inspector's title when it's selected.
        CylinderSpecimen,
        /// A part on the palette, and the inspector's title when it's selected.
        FlexuralTest3Point,
        /// A part on the palette, and the inspector's title when it's selected.
        FlexuralTest4Point,
        /// A part on the palette, and the inspector's title when it's selected.
        SlumpCone,
        /// A part on the palette, and the inspector's title when it's selected.
        SlumpTrue,
        /// A part on the palette, and the inspector's title when it's selected.
        SlumpShear,
        /// A part on the palette, and the inspector's title when it's selected.
        SlumpCollapse,
        /// A part on the palette, and the inspector's title when it's selected.
        TensionBar,
        /// A part on the palette, and the inspector's title when it's selected.
        ShearBlock,
        /// A part on the palette, and the inspector's title when it's selected.
        Roller,
        /// A part on the palette, and the inspector's title when it's selected.
        Platen,
        /// A part on the palette, and the inspector's title when it's selected.
        ReinforcedConcreteSection,
        /// A part on the palette, and the inspector's title when it's selected.
        SteelISection,
        /// A part on the palette, and the inspector's title when it's selected.
        SteelChannel,
        /// A part on the palette, and the inspector's title when it's selected.
        SteelAngle,
        /// A part on the palette, and the inspector's title when it's selected.
        SteelTee,
        /// A part on the palette, and the inspector's title when it's selected.
        RectangularHollowSection,
        /// A part on the palette, and the inspector's title when it's selected.
        CircularHollowSection,
        /// A part on the palette, and the inspector's title when it's selected.
        BrickworkStretcherBond,
        /// A part on the palette, and the inspector's title when it's selected.
        BrickworkEnglishBond,
        /// A part on the palette, and the inspector's title when it's selected.
        BrickworkFlemishBond,
        /// A part on the palette, and the inspector's title when it's selected.
        Block,
        /// A part on the palette, and the inspector's title when it's selected.
        Gain,
        /// A part on the palette, and the inspector's title when it's selected.
        LowPassFilter,
        /// A part on the palette, and the inspector's title when it's selected.
        HighPassFilter,
        /// A part on the palette, and the inspector's title when it's selected.
        BandPassFilter,
        /// A part on the palette, and the inspector's title when it's selected.
        AnalogueToDigitalConverter,
        /// A part on the palette, and the inspector's title when it's selected.
        DigitalSignalProcessor,
        /// A part on the palette, and the inspector's title when it's selected.
        Adder,
        /// A part on the palette, and the inspector's title when it's selected.
        Mixer,
        /// A part on the palette, and the inspector's title when it's selected.
        Oscillator,
        /// A part on the palette, and the inspector's title when it's selected.
        Antenna,
        /// A part on the palette, and the inspector's title when it's selected.
        ReceivingAntenna,
        /// A part on the palette, and the inspector's title when it's selected.
        TransmittingAntenna,
        /// A part's option, or one of its choices, in the inspector.
        LightSensitive,
        /// A part's option, or one of its choices, in the inspector.
        BodyDiode,
        /// A part's option, or one of its choices, in the inspector.
        Arrow,
        /// A part's option, or one of its choices, in the inspector.
        Shown,
        /// A part's option, or one of its choices, in the inspector.
        Hidden,
        /// A part's option, or one of its choices, in the inspector.
        GateCircle,
        /// A part's option, or one of its choices, in the inspector.
        Open,
        /// A part's option, or one of its choices, in the inspector.
        Inputs,
        /// A part's option, or one of its choices, in the inspector.
        InvertingOnTop,
        /// A part's option, or one of its choices, in the inspector.
        NonInvertingOnTop,
        /// A part's option, or one of its choices, in the inspector.
        BarInsteadOfAnArrow,
        /// A part's option, or one of its choices, in the inspector.
        PolarityDots,
        /// A part's option, or one of its choices, in the inspector.
        OutsideTheCoils,
        /// A part's option, or one of its choices, in the inspector.
        InsideTheCoils,
        /// A manometer's liquid or level in the inspector.
        Liquid,
        /// A manometer's liquid or level in the inspector.
        LevelLeftLimb,
        /// A manometer's liquid or level in the inspector.
        LevelRightLimb,
        /// A manometer's liquid or level in the inspector.
        LiquidInTheBend,
        /// A manometer's liquid or level in the inspector.
        LiquidAboveLeft,
        /// A manometer's liquid or level in the inspector.
        LiquidAboveRight,
        /// A manometer's liquid or level in the inspector.
        LiquidBelowLeft,
        /// A manometer's liquid or level in the inspector.
        LiquidBelowRight,
        /// A manometer's liquid or level in the inspector.
        LevelReservoir,
        /// A manometer's liquid or level in the inspector.
        LevelSlopingTube,
        /// A manometer's liquid or level in the inspector.
        TopLiquid,
        /// A manometer's liquid or level in the inspector.
        MiddleLiquid,
        /// A manometer's liquid or level in the inspector.
        BottomLiquid,
        /// A manometer's liquid or level in the inspector.
        FreeSurface,
        /// A manometer's liquid or level in the inspector.
        UpperInterface,
        /// A manometer's liquid or level in the inspector.
        LowerInterface,
        /// A manometer's liquid or level in the inspector.
        Level,
        /// A manometer's liquid or level in the inspector.
        LevelDish,
        /// A manometer's liquid or level in the inspector.
        LevelTube,
    }
}
