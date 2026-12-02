//! spectrum-diagram: the Graphs & Flow studio (`studios/graphs*`, `studios/tikzcd*`, `studios/venn*`), fletcher and Mermaid.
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
