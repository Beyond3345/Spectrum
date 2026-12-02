//! spectrum-diagram: the Form presets (`studios/form*`: Mohr's circle, gate, manometer, tank, floating, conic, transformation, Venn).
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.
//! The presets' fields name their labels in en-AU words, and `studios::form::words` finds the key
//! with those words, so every label a preset shows needs a key here with the same en-AU words.

mod en_au;
mod zh_tw;

crate::area! {
    /// A string of this part of the composer.
    pub enum Key {
        /// The code tab's error for a form preset this build doesn't have.
        NoSuchForm,
        /// The code tab's error for a form's code typed with no drawing.
        FormFromGallery,
        /// The fold holding the names a figure draws.
        Names,
        /// Style menu: the bending moment convention.
        MomentDiagrams,
        /// Style menu: moments drawn on the tension side.
        TensionSide,
        /// Style menu: positive moments drawn up.
        PositiveUp,
        /// Style menu: Mohr's circle's shear axis convention.
        ShearAxis,
        /// Style menu: τ positive downward.
        TauDown,
        /// Style menu: clockwise shear plotted above.
        ClockwiseAbove,
        /// Style menu: τ positive upward.
        TauUp,
        /// Style menu: write units with siunitx.
        SiUnits,
        /// A choice: none.
        NoneChoice,
        /// Mohr's circle: the stress unit.
        StressUnit,
        /// Mohr's circle: the rotation angle.
        RotationTheta,
        /// Mohr's circle: a three-dimensional stress state.
        ThreeD,
        /// Mohr's circle: which stress elements to draw.
        StressElements,
        /// Mohr's circle: the original element only.
        Original,
        /// Mohr's circle: the original and rotated elements.
        OriginalRotated,
        /// Mohr's circle: every element.
        AllElements,
        /// Mohr's circle: the x face's point's name.
        XFacePoint,
        /// Mohr's circle: the y face's point's name.
        YFacePoint,
        /// Mohr's circle: the centre's name.
        TheCentre,
        /// Gate: its shape.
        Gate,
        /// Gate: rectangular.
        Rectangle,
        /// Gate: circular.
        Circle,
        /// Gate: its length along the plane.
        LengthAlongGate,
        /// A body's width.
        Width,
        /// Gate: its angle to the horizontal.
        AngleToHorizontal,
        /// Gate: the depth of its top edge.
        TopEdgeDepth,
        /// Gate: the fluid.
        Fluid,
        /// Gate: where it is hinged; also the hinge's name.
        Hinge,
        /// Gate: hinged at the top edge.
        HingeTop,
        /// Gate: hinged at the bottom edge.
        HingeBottom,
        /// Gate: fluid on the other side too.
        OtherSide,
        /// Gate: the other side's fluid.
        OtherSideFluid,
        /// Gate: the other fluid's depth at the gate's foot.
        OtherDepth,
        /// Gate: the stop's name.
        Stop,
        /// A fluid.
        Water,
        /// A fluid.
        Seawater,
        /// A fluid.
        Oil,
        /// A fluid.
        Glycerin,
        /// A fluid.
        Mercury,
        /// A fluid.
        Air,
        /// A fluid's relative density.
        RelativeDensity,
        /// The figure's look.
        Look,
        /// The figure's look: tinted.
        LookSlides,
        /// The figure's look: black and white.
        LookExam,
        /// Write the results under the figure.
        WriteResults,
        /// Write the working under the figure.
        WriteWorking,
        /// Manometer: the heights' unit.
        HeightsIn,
        /// Manometer: the start's name.
        Start,
        /// Manometer: what the start is.
        StartIs,
        /// Manometer: an end in a pipe or tank.
        PipePoint,
        /// Manometer: an end open to the atmosphere.
        OpenEnd,
        /// Manometer: a column's fluid.
        Column,
        /// A height.
        Height,
        /// Manometer: which way a column goes.
        Going,
        /// Manometer: down a column.
        GoingDown,
        /// Manometer: up a column.
        GoingUp,
        /// Manometer: the end's name.
        End,
        /// Manometer: what the end is.
        EndIs,
        /// Manometer: atmospheric pressure.
        Atmospheric,
        /// Tank: its length.
        Length,
        /// Tank: the liquid's depth at rest.
        DepthAtRest,
        /// Tank, floating body: the liquid.
        Liquid,
        /// Tank: its acceleration.
        Acceleration,
        /// Tank: the acceleration's angle.
        AccelerationAngle,
        /// Floating body: its shape.
        Body,
        /// Floating body: a box.
        Block,
        /// Floating body: an upright cylinder.
        Cylinder,
        /// Floating body: its relative density.
        BodyDensity,
        /// Floating body: G at mid-height.
        Uniform,
        /// Floating body: G above the base.
        Kg,
        /// Floating body: the centre of gravity's name.
        Gravity,
        /// Floating body: the centre of buoyancy's name.
        Buoyancy,
        /// Floating body: the metacentre's name.
        Metacentre,
        /// Conic: how it is given.
        GivenAs,
        /// Conic: by its general equation.
        General,
        /// Conic: by its own numbers.
        StandardForm,
        /// Conic: A.
        CoeffA,
        /// Conic: B.
        CoeffB,
        /// Conic: C.
        CoeffC,
        /// Conic: D.
        CoeffD,
        /// Conic: E.
        CoeffE,
        /// Conic: F.
        CoeffF,
        /// Conic: which kind.
        Conic,
        /// Conic: an ellipse.
        Ellipse,
        /// Conic: a hyperbola.
        Hyperbola,
        /// Conic: a parabola.
        Parabola,
        /// Conic: the centre or vertex's x.
        CentreX,
        /// Conic: the centre or vertex's y.
        CentreY,
        /// Conic: which way it opens.
        Opens,
        /// Conic: opens left and right.
        LeftRight,
        /// Conic: opens up and down.
        UpDown,
        /// Conic: opens to the right.
        ToRight,
        /// Conic: opens to the left.
        ToLeft,
        /// Conic: opens upwards.
        Upwards,
        /// Conic: opens downwards.
        Downwards,
        /// Conic: its turn.
        TurnedBy,
        /// A figure's title.
        Title,
        /// Conic: draw the foci.
        Foci,
        /// Conic: draw the vertices.
        Vertices,
        /// Conic: draw the directrix.
        Directrix,
        /// Conic: draw the asymptotes.
        Asymptotes,
        /// Conic: draw the turned axes; their names.
        TurnedAxes,
        /// Conic: coordinates beside the names.
        CoordinatesBeside,
        /// Numbers on the axes.
        AxisNumbers,
        /// Conic: the turned axes U and V.
        UvUpper,
        /// Conic: the turned axes u and v.
        UvLower,
        /// Conic: the turned axes as typed.
        Typed,
        /// Conic: the first turned axis's name.
        FirstAxis,
        /// Conic: the second turned axis's name.
        SecondAxis,
        /// Conic: the centre's name.
        Centre,
        /// Conic: a vertex's name.
        FirstVertex,
        /// Conic: a vertex's name.
        SecondVertex,
        /// Conic: a focus's name.
        FirstFocus,
        /// Conic: a focus's name.
        SecondFocus,
        /// Conic: the parabola's vertex's name.
        Vertex,
        /// Conic: the parabola's focus's name.
        Focus,
        /// The matrix's or the universal set's name.
        ItsName,
        /// Transformation: what is drawn before and after.
        BeforeAfter,
        /// Transformation: the unit square.
        UnitSquare,
        /// Transformation: the unit square on a grid.
        UnitSquareGrid,
        /// Transformation: the images of e₁ and e₂.
        BasisImages,
        /// Transformation: eigenvectors; their names.
        Eigenvectors,
        /// Transformation: the basis vectors' names.
        BasisVectors,
        /// Venn: how many sets.
        Sets,
        /// Venn: two sets.
        Two,
        /// Venn: three sets.
        Three,
        /// Venn: the first set's name.
        FirstSet,
        /// Venn: the second set's name.
        SecondSet,
        /// Venn: the third set's name.
        ThirdSet,
        /// Venn: draw the universal set.
        Universe,
        /// Venn: the shading colour.
        Shading,
        /// Venn: grey shading.
        Grey,
        /// Venn: blue shading.
        Blue,
        /// Venn: red shading.
        Red,
        /// Venn: green shading.
        Green,
        /// Venn: shade a region ({region} is one below).
        ShadeRegion,
        /// Venn: a region's count or text.
        RegionText,
        /// Venn: a region.
        OnlyA,
        /// Venn: a region.
        OnlyB,
        /// Venn: a region.
        OnlyC,
        /// Venn: a region.
        OnlyAB,
        /// Venn: a region.
        OnlyAC,
        /// Venn: a region.
        OnlyBC,
        /// Venn: a region.
        AllABC,
        /// Venn: the region outside every set.
        Outside,
    }
}
