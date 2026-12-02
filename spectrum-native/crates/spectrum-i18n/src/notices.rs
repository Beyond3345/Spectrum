//! User-facing errors and notices from the libraries: spectrum-core, spectrum-compile,
//! spectrum-checkers, spectrum-references and spectrum-ai (`UserNotice` titles, details, actions).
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
