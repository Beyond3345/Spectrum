//! Notices from spectrum-compile (`CompileError`, engine downloads, SyncTeX).
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_tw;

crate::area! {
    /// A string of this area.
    pub enum Key {
        /// A program the compile needs is missing: the title.
        NotAvailable,
    }
}
