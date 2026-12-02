//! spectrum-diagram: the composer's header, canvas, inspector, gallery and preview.
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_tw;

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
