//! Notices from spectrum-references (`RefError`, Zotero, lookups, sources, dedupe).
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_tw;

crate::area! {
    /// A string of this area.
    pub enum Key {
        /// A prompt waiting in Zotero was cancelled.
        Cancelled,
    }
}
