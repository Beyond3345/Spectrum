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
pub mod tikzcd;
pub mod venn;

crate::area! {
    /// A string of this area.
    pub enum Key {
        /// The preview pane's title.
        CompiledPreview,
        /// The preview pane before the first compile.
        PreviewEmpty,
        /// The header's grid menu.
        Grid,
    }
}
