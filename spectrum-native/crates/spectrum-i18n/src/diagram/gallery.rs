//! spectrum-diagram: the gallery (`view/gallery*`) and the catalogue's words from 2.8's JSON (starters' titles and blurbs, categories, symbol sets, circuit parts and their groups, flow shapes, materials).
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.

mod en_au;
mod zh_cn;
mod zh_hk;
mod zh_tw;

crate::area! {
    zh_hk;
    /// A string of this part of the composer.
    pub enum Key {
        /// The gallery's search field.
        SearchPlaceholder,
        /// A Typst starter's card when Spectrum's Typst isn't built in.
        NeedsTypst,
        /// The heading over the starters a search found.
        Diagrams,
        /// A gallery view and its heading.
        RecentlyUsed,
        /// A gallery view and its heading.
        Standard,
        /// A gallery view.
        All,
        /// Creating from a starter whose drawing can't be read.
        StarterUnreadable,
        /// Creating a file whose name is taken.
        AlreadyExists,
        /// Under the name field when the name isn't one a document can find.
        NameHelp,
        /// A symbol a search found, and the starter it opens in.
        SymbolIn,
        /// The footer when the chosen starter's studio isn't in this build.
        NotBuilt,
        /// The footer's name field.
        Name,
        /// The footer's button.
        Create,
        /// The heading over the symbols a search found.
        Symbols,
        /// A search that found nothing.
        NoMatch,
        /// The gallery's title.
        DrawADiagram,
        /// An annotate preset.
        PresetResistance,
        /// An annotate preset.
        PresetCurrent,
        /// An annotate preset.
        PresetLoop,
        /// An annotate preset.
        PresetMesh,
        /// An annotate preset.
        PresetFrame,
        /// An annotate preset.
        PresetHighlight,
        /// An annotate preset.
        PresetCentroid,
        /// An annotate preset.
        PresetCentreOfPressure,
        /// An annotate preset.
        PresetCentreOfGravity,
        /// An annotate preset.
        PresetCentreOfBuoyancy,
        /// An annotate preset.
        PresetMetacentre,
        /// A fill pattern.
        PatternDashes,
        /// A fill pattern.
        PatternDots,
        /// A fill pattern.
        PatternHatching,
        /// A fill pattern.
        PatternCrossHatching,
        /// A fill pattern.
        PatternStipple,
        /// A material.
        MaterialWater,
        /// A material.
        MaterialSeawater,
        /// A material.
        MaterialOil,
        /// A material.
        MaterialMercury,
        /// A material.
        MaterialAir,
        /// A material.
        MaterialConcrete,
        /// A gallery category.
        CategoryEngineering,
        /// A group of Engineering.
        GroupEngineeringElectrical,
        /// A group of Engineering.
        GroupEngineeringDigital,
        /// A group of Engineering.
        GroupEngineeringSignals,
        /// A group of Engineering.
        GroupEngineeringMechanical,
        /// A gallery category.
        CategoryPhysics,
        /// A group of Physics.
        GroupPhysicsMechanics,
        /// A group of Physics.
        GroupPhysicsWaves,
        /// A group of Physics.
        GroupPhysicsThermodynamics,
        /// A group of Physics.
        GroupPhysicsElectromagnetism,
        /// A group of Physics.
        GroupPhysicsOptics,
        /// A group of Physics.
        GroupPhysicsAstronomy,
        /// A group of Physics.
        GroupPhysicsQuantum,
        /// A gallery category.
        CategoryMathematics,
        /// A group of Mathematics.
        GroupMathematicsPlots,
        /// A group of Mathematics.
        GroupMathematicsStatistics,
        /// A group of Mathematics.
        GroupMathematicsGeometry,
        /// A group of Mathematics.
        GroupMathematicsAlgebra,
        /// A group of Mathematics.
        GroupMathematicsDiscrete,
        /// A gallery category.
        CategoryComputing,
        /// A group of Computing.
        GroupComputingSoftware,
        /// A group of Computing.
        GroupComputingLearning,
        /// A gallery category.
        CategoryOthers,
        /// A group of Others.
        GroupOthersGeneral,
        /// A group of Others.
        GroupOthersFlowcharts,
        /// A group of Others.
        GroupOthersPlanning,
        /// A group of Others.
        GroupOthersCharts,
        /// A group of Others.
        GroupOthersImages,
        /// A group of Others.
        GroupOthersChemistry,
        /// A starter's title.
        TitleCircuit,
        /// A starter's line on its card.
        BlurbCircuit,
        /// A starter's line on its card.
        BlurbGeneralDrawing,
        /// A starter's title.
        TitleLogic,
        /// A starter's line on its card.
        BlurbLogic,
        /// A starter's title.
        TitleInvertingAmplifier,
        /// A starter's line on its card.
        BlurbInvertingAmplifier,
        /// A starter's title.
        TitleNonInvertingAmplifier,
        /// A starter's line on its card.
        BlurbNonInvertingAmplifier,
        /// A starter's title.
        TitleVoltageFollower,
        /// A starter's line on its card.
        BlurbVoltageFollower,
        /// A starter's title.
        TitleSummingAmplifier,
        /// A starter's line on its card.
        BlurbSummingAmplifier,
        /// A starter's title.
        TitleIntegrator,
        /// A starter's line on its card.
        BlurbIntegrator,
        /// A starter's title.
        TitleDifferentiator,
        /// A starter's line on its card.
        BlurbDifferentiator,
        /// A starter's title.
        TitleDifferenceAmplifier,
        /// A starter's line on its card.
        BlurbDifferenceAmplifier,
        /// A starter's title.
        TitleHalfWaveRectifier,
        /// A starter's line on its card.
        BlurbHalfWaveRectifier,
        /// A starter's title.
        TitleCentreTapRectifier,
        /// A starter's line on its card.
        BlurbCentreTapRectifier,
        /// A starter's title.
        TitleBridgeRectifier,
        /// A starter's line on its card.
        BlurbBridgeRectifier,
        /// A starter's title.
        TitleCommonEmitter,
        /// A starter's line on its card.
        BlurbCommonEmitter,
        /// A starter's title.
        TitleHybridPi,
        /// A starter's line on its card.
        BlurbHybridPi,
        /// A starter's title.
        TitleAstable555,
        /// A starter's line on its card.
        BlurbAstable555,
        /// A starter's title.
        TitleMonostable555,
        /// A starter's line on its card.
        BlurbMonostable555,
        /// A starter's title.
        TitleBuckConverter,
        /// A starter's line on its card.
        BlurbBuckConverter,
        /// A starter's title.
        TitleBoostConverter,
        /// A starter's line on its card.
        BlurbBoostConverter,
        /// A starter's title.
        TitleBuckBoostConverter,
        /// A starter's line on its card.
        BlurbBuckBoostConverter,
        /// A starter's title.
        TitleRcLadder,
        /// A starter's line on its card.
        BlurbRcLadder,
        /// A starter's title.
        TitleBlockDiagram,
        /// A starter's line on its card.
        BlurbBlockDiagram,
        /// A starter's title.
        TitleMassSpringDamper,
        /// A starter's line on its card.
        BlurbMassSpringDamper,
        /// A starter's title.
        TitlePlot,
        /// A starter's line on its card.
        BlurbPlot,
        /// A starter's title.
        TitleCommutative,
        /// A starter's line on its card.
        BlurbCommutative,
        /// A starter's title.
        TitleFlowchart,
        /// A starter's line on its card.
        BlurbFlowchart,
        /// A starter's title.
        TitleFlowchartTypst,
        /// A starter's line on its card.
        BlurbFlowchartTypst,
        /// A starter's title.
        TitleMermaid,
        /// A starter's line on its card.
        BlurbMermaid,
        /// A starter's title.
        TitleSequence,
        /// A starter's line on its card.
        BlurbSequence,
        /// A starter's title.
        TitleGantt,
        /// A starter's line on its card.
        BlurbGantt,
        /// A starter's title.
        TitleSignalSketch,
        /// A starter's line on its card.
        BlurbSignalSketch,
        /// A starter's title.
        TitleSlopeField,
        /// A starter's line on its card.
        BlurbSlopeField,
        /// A starter's title.
        TitleStressStrain,
        /// A starter's line on its card.
        BlurbStressStrain,
        /// A starter's title.
        TitleGradingCurve,
        /// A starter's line on its card.
        BlurbGradingCurve,
        /// A starter's title.
        TitleVenn,
        /// A starter's line on its card.
        BlurbVenn,
        /// A starter's title.
        TitleStateMachine,
        /// A starter's line on its card.
        BlurbStateMachine,
        /// A starter's title.
        TitleStateMachineTypst,
        /// A starter's line on its card.
        BlurbStateMachineTypst,
        /// A starter's title.
        TitleModelArchitecture,
        /// A starter's line on its card.
        BlurbModelArchitecture,
        /// A starter's title.
        TitleDecisionFlowchart,
        /// A starter's line on its card.
        BlurbDecisionFlowchart,
        /// A starter's title.
        TitleFeedbackLoop,
        /// A starter's line on its card.
        BlurbFeedbackLoop,
        /// A starter's title.
        TitleSwimlane,
        /// A starter's line on its card.
        BlurbSwimlane,
        /// A starter's title.
        TitleModelArchitectureTypst,
        /// A starter's line on its card.
        BlurbModelArchitectureTypst,
        /// A starter's title.
        TitleCommutativeSquare,
        /// A starter's line on its card.
        BlurbCommutativeSquare,
        /// A starter's title.
        TitlePullback,
        /// A starter's line on its card.
        BlurbPullback,
        /// A starter's title.
        TitleExactSequence,
        /// A starter's line on its card.
        BlurbExactSequence,
        /// A starter's title.
        TitleStructure,
        /// A starter's line on its card.
        BlurbStructure,
        /// A starter's title.
        TitleCantilever,
        /// A starter's line on its card.
        BlurbCantilever,
        /// A starter's title.
        TitleOverhangingBeam,
        /// A starter's line on its card.
        BlurbOverhangingBeam,
        /// A starter's title.
        TitleProppedCantilever,
        /// A starter's line on its card.
        BlurbProppedCantilever,
        /// A starter's title.
        TitleTwoSpanBeam,
        /// A starter's line on its card.
        BlurbTwoSpanBeam,
        /// A starter's title.
        TitleHingedBeam,
        /// A starter's line on its card.
        BlurbHingedBeam,
        /// A starter's title.
        TitleTriangularLoad,
        /// A starter's line on its card.
        BlurbTriangularLoad,
        /// A starter's title.
        TitlePrattTruss,
        /// A starter's line on its card.
        BlurbPrattTruss,
        /// A starter's title.
        TitleHoweTruss,
        /// A starter's line on its card.
        BlurbHoweTruss,
        /// A starter's title.
        TitleWarrenTruss,
        /// A starter's line on its card.
        BlurbWarrenTruss,
        /// A starter's title.
        TitlePortalFrame,
        /// A starter's line on its card.
        BlurbPortalFrame,
        /// A starter's title.
        TitleThreeHingedFrame,
        /// A starter's line on its card.
        BlurbThreeHingedFrame,
        /// A starter's title.
        TitleInclinedMember,
        /// A starter's line on its card.
        BlurbInclinedMember,
        /// A starter's title.
        TitleMohr,
        /// A starter's line on its card.
        BlurbMohr,
        /// A starter's title.
        TitleNormalCurve,
        /// A starter's line on its card.
        BlurbNormalCurve,
        /// A starter's title.
        TitleBodeMagnitude,
        /// A starter's line on its card.
        BlurbBodeMagnitude,
        /// A starter's title.
        TitleDampedOscillation,
        /// A starter's line on its card.
        BlurbDampedOscillation,
        /// A starter's title.
        TitlePolarRose,
        /// A starter's line on its card.
        BlurbPolarRose,
        /// A starter's title.
        TitleLissajous,
        /// A starter's line on its card.
        BlurbLissajous,
        /// A starter's title.
        TitleConicSections,
        /// A starter's line on its card.
        BlurbConicSections,
        /// A starter's title.
        TitlePhasePortrait,
        /// A starter's line on its card.
        BlurbPhasePortrait,
        /// A starter's title.
        TitleMermaidEr,
        /// A starter's line on its card.
        BlurbMermaidEr,
        /// A starter's title.
        TitleMermaidPie,
        /// A starter's line on its card.
        BlurbMermaidPie,
        /// A starter's title.
        TitleMermaidXychart,
        /// A starter's line on its card.
        BlurbMermaidXychart,
        /// A starter's title.
        TitleMermaidMindmap,
        /// A starter's line on its card.
        BlurbMermaidMindmap,
        /// A starter's title.
        TitleMermaidTimeline,
        /// A starter's line on its card.
        BlurbMermaidTimeline,
        /// A starter's title.
        TitleMermaidGitgraph,
        /// A starter's line on its card.
        BlurbMermaidGitgraph,
        /// A starter's title.
        TitleGate,
        /// A starter's line on its card.
        BlurbGate,
        /// A starter's title.
        TitleManometer,
        /// A starter's line on its card.
        BlurbManometer,
        /// A starter's title.
        TitleTank,
        /// A starter's line on its card.
        BlurbTank,
        /// A starter's title.
        TitleFloating,
        /// A starter's line on its card.
        BlurbFloating,
        /// A starter's title.
        TitleConic,
        /// A starter's line on its card.
        BlurbConic,
        /// A starter's title.
        TitleTransformation,
        /// A starter's line on its card.
        BlurbTransformation,
        /// A starter's title.
        TitleVectors,
        /// A starter's line on its card.
        BlurbVectors,
        /// A starter's title.
        TitleVectorLine,
        /// A starter's line on its card.
        BlurbVectorLine,
        /// A starter's title.
        TitleVectorRatio,
        /// A starter's line on its card.
        BlurbVectorRatio,
        /// A starter's title.
        TitleVectorMidpoints,
        /// A starter's line on its card.
        BlurbVectorMidpoints,
        /// A starter's title.
        TitleVectorProjections,
        /// A starter's line on its card.
        BlurbVectorProjections,
        /// A starter's title.
        TitleVectorFreeBody,
        /// A starter's line on its card.
        BlurbVectorFreeBody,
        /// A starter's title.
        TitleVectorTriangleLaw,
        /// A starter's line on its card.
        BlurbVectorTriangleLaw,
        /// A starter's title.
        TitleVectorParallelogramLaw,
        /// A starter's line on its card.
        BlurbVectorParallelogramLaw,
        /// A starter's title.
        TitleVectorForcePolygon,
        /// A starter's line on its card.
        BlurbVectorForcePolygon,
        /// A starter's title.
        TitleVectorPositionIj,
        /// A starter's line on its card.
        BlurbVectorPositionIj,
        /// A starter's title.
        TitleVectorCevians,
        /// A starter's line on its card.
        BlurbVectorCevians,
        /// A starter's title.
        TitleVectorAngle,
        /// A starter's line on its card.
        BlurbVectorAngle,
        /// A starter's title.
        TitleVectorEqline,
        /// A starter's line on its card.
        BlurbVectorEqline,
        /// A starter's title.
        TitleVectorScalarMultiples,
        /// A starter's line on its card.
        BlurbVectorScalarMultiples,
        /// A flowchart shape.
        ShapeRectangle,
        /// A flowchart shape.
        ShapeRounded,
        /// A flowchart shape.
        ShapeCircle,
        /// A flowchart shape.
        ShapeEllipse,
        /// A flowchart shape.
        ShapeDiamond,
        /// A flowchart shape.
        ShapeParallelogram,
        /// A flowchart shape.
        ShapeState,
        /// A flowchart shape.
        ShapeAccepting,
        /// A flowchart shape.
        ShapeCylinder,
        /// A flowchart shape.
        ShapeDocument,
        /// A flowchart shape.
        ShapeTrapezium,
        /// A flowchart shape.
        ShapeOperator,
        /// A flowchart shape.
        ShapeStack,
        /// A flowchart shape.
        ShapeContainer,
        /// A flowchart shape.
        ShapeTerminal,
        /// A flowchart shape.
        ShapeManualInput,
        /// A flowchart shape.
        ShapeOffPage,
        /// A flowchart shape.
        ShapeGain,
        /// A flowchart shape.
        ShapeTakeoff,
        /// A flowchart shape.
        ShapeSwimlane,
    }
}
