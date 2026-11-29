//! The agent workspace (Blueprint 5, session 6e): in the PDF's place, the Spectrum agent and the Local
//! agents tabs. The Spectrum agent runs `spectrum_ai::agent::run_turn` on the project and proposes
//! changes, which wait in the changes tray until the user reviews them, one hunk at a time.

pub mod handoff;
pub mod host;
pub mod hunks;
pub mod thread;
pub mod transcript;
pub mod tray;
pub mod usage;
