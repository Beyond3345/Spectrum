//! spectrum-diagram: Annotate on any TikZ grid (`draw/annotate*`, `draw/sets.rs`, `draw/text.rs`): its tools, palette and inspector.
//!
//! Add a string as `diagram.rs` says; a template names its values `{like_this}` in every locale.

mod en_au;
mod zh_tw;

crate::area! {
    /// A string of this part of the composer.
    pub enum Key {
        /// Replace with this part's first real key.
        Placeholder,
    }
}
