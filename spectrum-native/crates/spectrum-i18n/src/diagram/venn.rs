//! spectrum-diagram: the Venn diagram (`studios/venn*`): its colours, regions and inspector rows.
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.

mod en_au;
mod zh_cn;
mod zh_tw;

crate::area! {
    /// A string of this part of the composer.
    pub enum Key {
        /// The Venn diagram's name.
        VennDiagram,
        /// A shading colour.
        Grey,
        /// A shading colour.
        Blue,
        /// A shading colour.
        Red,
        /// A shading colour.
        Green,
        /// A region of the diagram, as the inspector names it.
        AOnly,
        /// A region of the diagram, as the inspector names it.
        BOnly,
        /// A region of the diagram, as the inspector names it.
        COnly,
        /// A region of the diagram, as the inspector names it.
        AAndBOnly,
        /// A region of the diagram, as the inspector names it.
        ABAndC,
        /// A region of the diagram, as the inspector names it.
        AAndCOnly,
        /// A region of the diagram, as the inspector names it.
        BAndCOnly,
        /// A region of the diagram, as the inspector names it.
        OutsideEverySet,
        /// A region of the diagram, as the inspector names it.
        Outside,
        /// A region of the diagram, as the inspector names it.
        RegionOnly,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        Sets,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        Two,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        Three,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        FirstSetsNameA,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        SecondSetsNameB,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        ThirdSetsNameC,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        DrawTheUniversalSet,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        ItsName,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        Shading,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        Shade,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        CountIn,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        RegionTwo,
        /// A row of the inspector, or one of its choices ({name}: a region's name).
        RegionThree,
    }
}
