//! Notices from spectrum-git (`GitError`) and the GitHub sync notes.
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_tw;

crate::area! {
    /// A string of this area.
    pub enum Key {
        /// A checkpoint that isn’t there any more.
        CheckpointNotFound,
    }
}
