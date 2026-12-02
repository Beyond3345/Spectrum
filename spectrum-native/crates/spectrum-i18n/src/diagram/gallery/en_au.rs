//! English (Australia): every key, the words the others fall back to.

use super::Key;

#[allow(clippy::match_same_arms, clippy::too_many_lines)] // strings that read the same; one table
pub(super) fn text(key: Key) -> &'static str {
    match key {
        Key::SearchPlaceholder => "Search diagrams and symbols",
        Key::NeedsTypst => "Needs Spectrum’s built-in Typst",
        Key::Diagrams => "Diagrams",
        Key::RecentlyUsed => "Recently used",
        Key::Standard => "Standard",
        Key::All => "All",
        Key::StarterUnreadable => "This starter’s drawing couldn’t be read.",
        Key::AlreadyExists => "There’s already a {rel}. Choose another name.",
        Key::NameHelp => {
            "Use letters, digits, - and _ only, starting with a letter or digit, so your document can find the file."
        }
        Key::SymbolIn => "{label}, in {starter}",
        Key::NotBuilt => {
            "{studio} isn’t in this build yet: this starter opens as code, ready to compile and insert."
        }
        Key::Name => "Name",
        Key::Create => "Create",
        Key::Symbols => "Symbols",
        Key::NoMatch => "No diagram or symbol matches “{query}”",
        Key::DrawADiagram => "Draw a diagram",
        Key::PresetResistance => "Resistance looking in",
        Key::PresetCurrent => "Current arrow",
        Key::PresetLoop => "Loop current",
        Key::PresetMesh => "Mesh current marker",
        Key::PresetFrame => "Frame",
        Key::PresetHighlight => "Highlight",
        Key::PresetCentroid => "Centroid C",
        Key::PresetCentreOfPressure => "Centre of pressure CP",
        Key::PresetCentreOfGravity => "Centre of gravity G",
        Key::PresetCentreOfBuoyancy => "Centre of buoyancy B",
        Key::PresetMetacentre => "Metacentre M",
        Key::PatternDashes => "Dashes",
        Key::PatternDots => "Dots",
        Key::PatternHatching => "Hatching",
        Key::PatternCrossHatching => "Cross hatching",
        Key::PatternStipple => "Stipple",
        Key::MaterialWater => "Water",
        Key::MaterialSeawater => "Seawater",
        Key::MaterialOil => "Oil",
        Key::MaterialMercury => "Mercury",
        Key::MaterialAir => "Air",
        Key::MaterialConcrete => "Concrete",
        Key::CategoryEngineering => "Engineering",
        Key::GroupEngineeringElectrical => "Electrical and electronics",
        Key::GroupEngineeringDigital => "Digital and computer architecture",
        Key::GroupEngineeringSignals => "Signals and control",
        Key::GroupEngineeringMechanical => "Mechanical and structures",
        Key::CategoryPhysics => "Physics",
        Key::GroupPhysicsMechanics => "Mechanics and fluids",
        Key::GroupPhysicsWaves => "Waves and acoustics",
        Key::GroupPhysicsThermodynamics => "Thermodynamics",
        Key::GroupPhysicsElectromagnetism => "Electromagnetism",
        Key::GroupPhysicsOptics => "Optics",
        Key::GroupPhysicsAstronomy => "Astronomy and relativity",
        Key::GroupPhysicsQuantum => "Quantum, particle and solid state",
        Key::CategoryMathematics => "Mathematics",
        Key::GroupMathematicsPlots => "Plots and analysis",
        Key::GroupMathematicsStatistics => "Statistics and probability",
        Key::GroupMathematicsGeometry => "Geometry and vectors",
        Key::GroupMathematicsAlgebra => "Algebra and category theory",
        Key::GroupMathematicsDiscrete => "Discrete maths",
        Key::CategoryComputing => "Computing",
        Key::GroupComputingSoftware => "Software and automata",
        Key::GroupComputingLearning => "Machine learning",
        Key::CategoryOthers => "Others",
        Key::GroupOthersGeneral => "General drawing",
        Key::GroupOthersFlowcharts => "Flowcharts and block diagrams",
        Key::GroupOthersPlanning => "Planning",
        Key::GroupOthersCharts => "Charts",
        Key::GroupOthersImages => "Images",
        Key::GroupOthersChemistry => "Chemistry and life sciences",
        Key::TitleCircuit => "Circuit",
        Key::BlurbCircuit => {
            "Resistors, sources, switches, transistors and op amps, wired on a grid"
        }
        Key::BlurbGeneralDrawing => {
            "Every symbol on one canvas: circuits, logic, supports, pipes and tanks, test specimens, flowchart shapes, points and marks, lines and arrows"
        }
        Key::TitleLogic => "Logic schematic",
        Key::BlurbLogic => {
            "AND, OR, NOT and the other gates, with supplies and terminals, wired on a grid"
        }
        Key::TitleInvertingAmplifier => "Inverting amplifier",
        Key::BlurbInvertingAmplifier => "An op amp with its gain, −Rf/R1, written beside it",
        Key::TitleNonInvertingAmplifier => "Non-inverting amplifier",
        Key::BlurbNonInvertingAmplifier => "An op amp with its gain, 1 + Rf/R1, written beside it",
        Key::TitleVoltageFollower => "Voltage follower",
        Key::BlurbVoltageFollower => "An op amp buffer with a gain of 1",
        Key::TitleSummingAmplifier => "Summing amplifier",
        Key::BlurbSummingAmplifier => "An op amp adding two inputs",
        Key::TitleIntegrator => "Integrator",
        Key::BlurbIntegrator => "An op amp with a capacitor in its feedback",
        Key::TitleDifferentiator => "Differentiator",
        Key::BlurbDifferentiator => "An op amp with a capacitor at its input",
        Key::TitleDifferenceAmplifier => "Difference amplifier",
        Key::BlurbDifferenceAmplifier => "An op amp giving (R2/R1)(v2 − v1)",
        Key::TitleHalfWaveRectifier => "Half-wave rectifier",
        Key::BlurbHalfWaveRectifier => "A diode, a smoothing capacitor and a load",
        Key::TitleCentreTapRectifier => "Centre-tap rectifier",
        Key::BlurbCentreTapRectifier => "Two diodes on a centre-tapped secondary, smoothed",
        Key::TitleBridgeRectifier => "Bridge rectifier",
        Key::BlurbBridgeRectifier => "Four diodes in a bridge, smoothed",
        Key::TitleCommonEmitter => "Transistor amplifier stage",
        Key::BlurbCommonEmitter => "A common-emitter stage biased by a divider",
        Key::TitleHybridPi => "Small-signal model",
        Key::BlurbHybridPi => "The hybrid-π model of a transistor",
        Key::TitleAstable555 => "555 astable",
        Key::BlurbAstable555 => "A 555 oscillating, with its frequency written beside it",
        Key::TitleMonostable555 => "555 monostable",
        Key::BlurbMonostable555 => "A 555 one-shot, with its pulse length written beside it",
        Key::TitleBuckConverter => "Buck converter",
        Key::BlurbBuckConverter => "A step-down converter, with M(D) written beside it",
        Key::TitleBoostConverter => "Boost converter",
        Key::BlurbBoostConverter => "A step-up converter, with M(D) written beside it",
        Key::TitleBuckBoostConverter => "Buck-boost converter",
        Key::BlurbBuckBoostConverter => "An inverting converter, with M(D) written beside it",
        Key::TitleRcLadder => "RC ladder",
        Key::BlurbRcLadder => "Three RC low-pass stages in a row",
        Key::TitleBlockDiagram => "Block diagram",
        Key::BlurbBlockDiagram => "Blocks, adders and signals on wires with arrowheads",
        Key::TitleMassSpringDamper => "Mass, spring and damper",
        Key::BlurbMassSpringDamper => "Springs, dampers and masses from a wall",
        Key::TitlePlot => "Plot",
        Key::BlurbPlot => "Functions and data from the project, on axes",
        Key::TitleCommutative => "Commutative diagram",
        Key::BlurbCommutative => "Maths objects on a grid, with labelled arrows",
        Key::TitleFlowchart => "Flowchart",
        Key::BlurbFlowchart => "Boxes and arrows, compiled with your document’s fonts",
        Key::TitleFlowchartTypst => "Flowchart in Typst",
        Key::BlurbFlowchartTypst => "Boxes and arrows for a Typst document",
        Key::TitleMermaid => "Mermaid diagram",
        Key::BlurbMermaid => "Flowcharts, class and state diagrams, written as text",
        Key::TitleSequence => "Sequence diagram",
        Key::BlurbSequence => "Messages between people or systems over time, written as text",
        Key::TitleGantt => "Gantt chart",
        Key::BlurbGantt => "Tasks and milestones on a timeline, written as text",
        Key::TitleSignalSketch => "Signal sketch",
        Key::BlurbSignalSketch => {
            "Square, triangle, sawtooth, pulse and other waveforms on sketched axes"
        }
        Key::TitleSlopeField => "Vector and slope field",
        Key::BlurbSlopeField => "Arrows on a grid from two expressions in x and y",
        Key::TitleStressStrain => "Stress–strain curve",
        Key::BlurbStressStrain => {
            "Yield, ultimate strength and fracture marked, with an unloading line and the area under the curve"
        }
        Key::TitleGradingCurve => "Grading curve",
        Key::BlurbGradingCurve => {
            "Percent passing against sieve size on a log axis, inside a grading envelope"
        }
        Key::TitleVenn => "Venn diagram",
        Key::BlurbVenn => "Two or three sets, with regions shaded and counted",
        Key::TitleStateMachine => "State machine",
        Key::BlurbStateMachine => {
            "States, accepting states, a start arrow and labelled transitions"
        }
        Key::TitleStateMachineTypst => "State machine in Typst",
        Key::BlurbStateMachineTypst => "States and transitions for a Typst document",
        Key::TitleModelArchitecture => "Model architecture",
        Key::BlurbModelArchitecture => "Layers, operators and vectors, with blocks repeated ×N",
        Key::TitleDecisionFlowchart => "Decision flowchart",
        Key::BlurbDecisionFlowchart => {
            "Start, an input, a yes-or-no question that loops back, and the end"
        }
        Key::TitleFeedbackLoop => "Feedback loop",
        Key::BlurbFeedbackLoop => {
            "A summing junction with its signs, a gain, a plant and a takeoff point back through H(s)"
        }
        Key::TitleSwimlane => "Swimlane process",
        Key::BlurbSwimlane => "Each step in the lane of who does it",
        Key::TitleModelArchitectureTypst => "Model architecture in Typst",
        Key::BlurbModelArchitectureTypst => {
            "Layers and operators in a block repeated ×N, for a Typst document"
        }
        Key::TitleCommutativeSquare => "Commutative square",
        Key::BlurbCommutativeSquare => "Four objects and the two ways round, f then h and g then k",
        Key::TitlePullback => "Pullback",
        Key::BlurbPullback => "P with its maps p₁ and p₂, and the one arrow u from any X",
        Key::TitleExactSequence => "Short exact sequence",
        Key::BlurbExactSequence => "0 → A → B → C → 0, with f and g",
        Key::TitleStructure => "Structure (beams, trusses, frames)",
        Key::BlurbStructure => {
            "Supports and loads on beams, trusses and frames, solved: reactions, shear force and bending moment diagrams"
        }
        Key::TitleCantilever => "Cantilever",
        Key::BlurbCantilever => "Fixed at one end, a point load and a moment at the other",
        Key::TitleOverhangingBeam => "Overhanging beam",
        Key::BlurbOverhangingBeam => {
            "A uniform load between the supports and a point load on the overhang"
        }
        Key::TitleProppedCantilever => "Propped cantilever",
        Key::BlurbProppedCantilever => {
            "Fixed at one end and on a roller at the other, indeterminate"
        }
        Key::TitleTwoSpanBeam => "Two-span beam",
        Key::BlurbTwoSpanBeam => "A continuous beam over three supports, indeterminate",
        Key::TitleHingedBeam => "Beam with an internal hinge",
        Key::BlurbHingedBeam => "A Gerber beam: fixed, hinged and on a roller",
        Key::TitleTriangularLoad => "Triangular load",
        Key::BlurbTriangularLoad => "A simply supported beam under a linearly varying load",
        Key::TitlePrattTruss => "Pratt truss",
        Key::BlurbPrattTruss => "Diagonals in tension, with a section cut placed",
        Key::TitleHoweTruss => "Howe truss",
        Key::BlurbHoweTruss => "Diagonals in compression, with a section cut placed",
        Key::TitleWarrenTruss => "Warren truss",
        Key::BlurbWarrenTruss => "Triangles without verticals, with a section cut placed",
        Key::TitlePortalFrame => "Portal frame",
        Key::BlurbPortalFrame => "Fixed feet, a sideways load and a load along the beam",
        Key::TitleThreeHingedFrame => "Three-hinged frame",
        Key::BlurbThreeHingedFrame => "Pinned feet and a hinged ridge, snow on plan and wind",
        Key::TitleInclinedMember => "Inclined member",
        Key::BlurbInclinedMember => "A sloping beam under a load along its length",
        Key::TitleMohr => "Mohr’s circle",
        Key::BlurbMohr => {
            "Principal stresses and maximum shear from σx, σy and τxy, with stress elements"
        }
        Key::TitleNormalCurve => "Normal curve",
        Key::BlurbNormalCurve => {
            "The standard normal density with its upper tail shaded beyond z = 1.645"
        }
        Key::TitleBodeMagnitude => "Bode magnitude plot",
        Key::BlurbBodeMagnitude => {
            "Gain in dB against frequency on a log axis, with the asymptotes and the corner"
        }
        Key::TitleDampedOscillation => "Damped oscillation",
        Key::BlurbDampedOscillation => "A decaying cosine inside its exponential envelope",
        Key::TitlePolarRose => "Polar rose",
        Key::BlurbPolarRose => "r = cos 3t, three petals on equal axes",
        Key::TitleLissajous => "Lissajous figure",
        Key::BlurbLissajous => "x = sin 3t against y = sin 2t on equal axes",
        Key::TitleConicSections => "Conics",
        Key::BlurbConicSections => "An ellipse, a hyperbola and a parabola with their equations",
        Key::TitlePhasePortrait => "Phase portrait",
        Key::BlurbPhasePortrait => {
            "The field of a damped oscillator with a trajectory spiralling in"
        }
        Key::TitleMermaidEr => "Entity–relationship diagram",
        Key::BlurbMermaidEr => "Tables, their keys and how they relate, written as text",
        Key::TitleMermaidPie => "Pie chart",
        Key::BlurbMermaidPie => "Shares of a whole, written as text",
        Key::TitleMermaidXychart => "Bar and line chart",
        Key::BlurbMermaidXychart => "Bars and a line over categories, written as text",
        Key::TitleMermaidMindmap => "Mind map",
        Key::BlurbMermaidMindmap => "Ideas branching from one centre, written as text",
        Key::TitleMermaidTimeline => "Timeline",
        Key::BlurbMermaidTimeline => "Events by period, written as text",
        Key::TitleMermaidGitgraph => "Git graph",
        Key::BlurbMermaidGitgraph => "Commits, branches and merges, written as text",
        Key::TitleGate => "Hydrostatic force on a gate",
        Key::BlurbGate => {
            "The resultant force, centre of pressure and stop force on a gate, with its pressure prism"
        }
        Key::TitleManometer => "Manometer",
        Key::BlurbManometer => {
            "U-tube, differential, inverted or multi-fluid, with the pressure difference"
        }
        Key::TitleTank => "Accelerating tank",
        Key::BlurbTank => {
            "The tilted free surface under an acceleration, with θ, the depths and pressures"
        }
        Key::TitleFloating => "Floating body and stability",
        Key::BlurbFloating => {
            "Draught, G, B and M of a floating block, with the metacentric height"
        }
        Key::TitleConic => "Conic section",
        Key::BlurbConic => {
            "From its equation or its own numbers: classified, with foci, vertices, directrix, asymptotes and turned axes"
        }
        Key::TitleTransformation => "Linear transformation",
        Key::BlurbTransformation => {
            "A 2×2 matrix on the unit square or a grid, with the images of e₁ and e₂, the determinant and the eigenvectors"
        }
        Key::TitleVectors => "Vector diagram",
        Key::BlurbVectors => {
            "Points, vectors, midpoints and projections on axes, kept exact as points move"
        }
        Key::TitleVectorLine => "Line through two points",
        Key::BlurbVectorLine => {
            "A line through U and V with position vectors u and v and direction d = v − u"
        }
        Key::TitleVectorRatio => "Dividing a segment in a ratio",
        Key::BlurbVectorRatio => "M on AB with AM : MB = 1 : 2, and the vectors a, b and m from O",
        Key::TitleVectorMidpoints => "Midpoints of a triangle",
        Key::BlurbVectorMidpoints => {
            "PQ joins the midpoints of OA and OB, parallel to AB and half as long"
        }
        Key::TitleVectorProjections => "Projections",
        Key::BlurbVectorProjections => {
            "The projection of b onto a in three panels: acute, right and obtuse"
        }
        Key::TitleVectorFreeBody => "Free-body diagram on a block",
        Key::BlurbVectorFreeBody => {
            "A block with its weight, the normal reaction, a pull and friction"
        }
        Key::TitleVectorTriangleLaw => "Triangle law",
        Key::BlurbVectorTriangleLaw => "b drawn from the tip of a, and the resultant a + b",
        Key::TitleVectorParallelogramLaw => "Parallelogram law",
        Key::BlurbVectorParallelogramLaw => {
            "a and b from one point, the dashed sides and the diagonal a + b"
        }
        Key::TitleVectorForcePolygon => "Force polygon",
        Key::BlurbVectorForcePolygon => {
            "Four forces head to tail and the resultant closing the polygon"
        }
        Key::TitleVectorPositionIj => "Position vectors with i and j",
        Key::BlurbVectorPositionIj => "P(3, 2) with r = 3i + 2j and the unit vectors i and j",
        Key::TitleVectorCevians => "Medians of a triangle",
        Key::BlurbVectorCevians => {
            "The medians meeting at the centroid G, each side’s halves ticked alike"
        }
        Key::TitleVectorAngle => "Angle between two vectors",
        Key::BlurbVectorAngle => "θ between a and b, with cos θ from their dot product",
        Key::TitleVectorEqline => "Line from its equation",
        Key::BlurbVectorEqline => "2x + 3y − 6 = 0 with its intercepts and its normal n",
        Key::TitleVectorScalarMultiples => "Scalar multiples",
        Key::BlurbVectorScalarMultiples => {
            "v with 2v, −v and ½v beside it, following v as it moves"
        }
        Key::ShapeRectangle => "Rectangle",
        Key::ShapeRounded => "Rounded rectangle",
        Key::ShapeCircle => "Circle",
        Key::ShapeEllipse => "Ellipse",
        Key::ShapeDiamond => "Diamond",
        Key::ShapeParallelogram => "Parallelogram",
        Key::ShapeState => "State",
        Key::ShapeAccepting => "Accepting state",
        Key::ShapeCylinder => "Cylinder (data store)",
        Key::ShapeDocument => "Document",
        Key::ShapeTrapezium => "Trapezium (manual step)",
        Key::ShapeOperator => "Operator circle",
        Key::ShapeStack => "Vector stack",
        Key::ShapeContainer => "Container",
        Key::ShapeTerminal => "Terminal (start or end)",
        Key::ShapeManualInput => "Manual input",
        Key::ShapeOffPage => "Off-page connector",
        Key::ShapeGain => "Gain (block diagram)",
        Key::ShapeTakeoff => "Takeoff point",
        Key::ShapeSwimlane => "Swimlane",
    }
}
