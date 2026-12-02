//! spectrum-diagram: the gallery (`view/gallery*`) and the catalogue's words from 2.8's JSON (starters' titles and blurbs, categories, symbol sets, circuit parts and their groups, flow shapes, materials).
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
