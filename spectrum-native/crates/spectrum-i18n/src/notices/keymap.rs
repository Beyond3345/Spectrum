//! Notices from spectrum-editor's keymap (why a recorded shortcut is refused).
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_tw;

crate::area! {
    /// A string of this area.
    pub enum Key {
        /// A shortcut with no modifier: `{keys}` is ⌘, ⌃ or ⌥ (Ctrl or Alt on Windows).
        NeedsModifier,
    }
}
