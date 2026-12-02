//! Notices from spectrum-checkers (language names, dictionary installs, LanguageTool).
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_tw;

crate::area! {
    /// A string of this area.
    pub enum Key {
        /// The language name of en-AU.
        LangEnAu,
    }
}
