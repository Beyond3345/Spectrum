//! User-facing errors and notices from the libraries: spectrum-core, spectrum-compile,
//! spectrum-checkers, spectrum-references and spectrum-ai (`UserNotice` titles, details, actions).
//! `Key` is spectrum-core's; each other library has its own module (`notices::references::Key`, …).
//! The libraries word them through `spectrum_core::notice_text` / `notice_fill`, in the UI's locale.
//!
//! Add a string: a variant in `Key` (a doc line saying where it shows), its words in `en_au.rs`, and
//! in `zh_tw.rs` (until it is translated there, end that match with `_ => return None` and en-AU's
//! words show). A template names its values `{like_this}`; every locale keeps the same names. The
//! terms and style: `GLOSSARY.md`.

mod en_au;
mod zh_tw;

// one table per library, so each can be translated on its own
pub mod ai;
pub mod checkers;
pub mod compile;
pub mod git;
pub mod keymap;
pub mod references;

crate::area! {
    /// A string of this area.
    pub enum Key {
        /// A key the provider turned down: the title.
        InvalidApiKey,
        /// A key the provider turned down: what to do.
        InvalidApiKeyDetail,
        /// The home folder is missing: the title.
        NoHomeFolder,
        /// The home folder is missing: the detail.
        NoHomeFolderDetail,
    }
}
