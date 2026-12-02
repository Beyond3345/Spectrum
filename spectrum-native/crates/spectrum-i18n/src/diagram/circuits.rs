//! spectrum-diagram: the Circuits studio (`studios/circuits*`): its tools, palette, inspector, style and commands.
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
