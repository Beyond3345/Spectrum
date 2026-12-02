//! spectrum-diagram: the Form presets (`studios/form*`: Mohr's circle, gate, manometer, tank, floating, conic, transformation).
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
