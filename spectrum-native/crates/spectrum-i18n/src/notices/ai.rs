//! Notices from spectrum-ai (`LlmError`, provider errors, Test connection, presets, skills, memory, instructions, MCP, ACP); never `agents::words`.
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_tw;

crate::area! {
    /// A string of this area.
    pub enum Key {
        /// The assistant was stopped.
        Stopped,
    }
}
