//! Notices from spectrum-editor's keymap (why a recorded shortcut is refused).
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_cn;
mod zh_tw;
crate::area! {
    /// A string of this area.
    pub enum Key {
        /// A composer tool key the canvas keeps.
        KeptByCanvas,
        /// A tool key another tool on the same canvas has ({what}: that tool, as its label says after the colon).
        UsedOnCanvas,
        /// A shortcut macOS or Windows keeps ({system}).
        KeptBySystem,
        /// A shortcut a fixed command keeps ({what}: that command, lower case in en-AU).
        KeptFor,
        /// A Mac shortcut with no modifier.
        NeedsModifierMac,
        /// A Windows shortcut with no modifier.
        NeedsModifierWindows,
        /// Between keys pressed in turn (⎋, then ⇥).
        Then,
    }
}
