//! spectrum-diagram: the composer's frame (header, canvas, palette and inspector frames, preview,
//! saving, sheets, table import); each studio and the gallery have a submodule of their own.
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_tw;

pub mod annotate;
pub mod circuits;
pub mod form;
pub mod gallery;
pub mod graphs;
pub mod maths;
pub mod plots;
pub mod structures;

crate::area! {
    /// A string of this part of the composer.
    pub enum Key {
        /// The preview pane's title.
        CompiledPreview,
        /// The preview pane before the first compile.
        PreviewEmpty,
        /// The header's grid menu.
        Grid,
        /// A studio's name.
        StudioCircuits,
        /// A studio's name.
        StudioStructures,
        /// A studio's name.
        StudioMaths,
        /// A studio's name.
        StudioPlots,
        /// A studio's name.
        StudioGraphs,
    }
}
