//! The agent workspace (Blueprint 5, session 6e): in the PDF's place, the Spectrum agent and the Local
//! agents tabs. The Spectrum agent runs `spectrum_ai::agent::run_turn` on the project and proposes
//! changes, which wait in the changes tray until the user reviews them, one hunk at a time.

mod cards;
mod changes;
mod compare;
mod composer;
pub mod handoff;
pub mod host;
pub mod hunks;
mod local;
mod local_form;
mod local_history;
mod local_recover;
mod local_review;
mod outside;
mod panel;
mod queue;
mod review;
mod run;
pub mod thread;
pub mod transcript;
pub mod tray;
mod turns;
pub mod usage;
pub(crate) mod view;

pub(crate) use panel::{effort_of, effort_word};

pub use panel::{
    AgentContext, AgentContextFn, AgentPanel, AgentPanelEvent, ApplyRequest, Dot, Write,
};
