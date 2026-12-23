//! LLM providers, assistant edits, agent loop, MCP and ACP.
//!
//! The streaming model client: [`LlmClient::stream`] sends a [`Request`] to the provider an
//! [`LlmConfig`] names (see [`role_config`] for the four model roles) and yields [`StreamEvent`]s. Run it on
//! Tokio (from GPUI, through `spectrum_app::runtime::spawn_tokio`).
//!
//! The agent engine: [`agent`] (the Spectrum agent's turn and its tools), [`workspace`] (where an agent works:
//! the isolated copy and its proposal, or the project after a checkpoint), [`sandbox`] and [`network`] (what a
//! program an agent's work starts may reach), [`mcp`] (the user's MCP servers, and Spectrum's own tools server)
//! and [`acp`] (the bridge to local agents).
//!
//! The user's own word (session 6g): [`personas`], [`skills`] (bundled, own, sharing, an agent's home),
//! [`memory`] (lines remembered per project) and [`instructions`] (`AGENTS.md` and other agents' files).

pub mod acp;
pub mod agent;
pub mod agents;
pub mod assistant;
mod client;
mod connection_test;
mod endpoint;
mod error;
pub mod instructions;
pub mod mcp;
pub mod memory;
pub mod network;
mod ollama;
mod output;
pub mod personas;
mod presets;
mod prices;
mod provider;
mod roles;
pub mod sandbox;
pub mod skills;
mod store;
mod tools_main;
mod types;
pub mod web_search;
pub mod workspace;

pub use client::{EventStream, LlmClient, LlmConfig};
pub use connection_test::{ConnectionTest, test_connection};
pub use endpoint::normalize_chat_endpoint;
pub use error::LlmError;
pub use ollama::LiveModels;
pub use presets::{
    Api, Effort, EffortLevel, Model, Preset, Recommended, Region, effort_for, note_words,
    ollama_model, preset, preset_for_endpoint, presets,
};
pub use prices::{Price, PriceCache, PriceList, is_local_model, normalize_model_id, prices_of};
pub use provider::{
    AnthropicMessages, BodyParts, ChatCompletions, LlmProvider, OpenAiResponses, StreamParser,
    provider,
};
pub use roles::{ModelRole, model_choices, role_config, role_config_refs};
pub use store::StoreError;
pub use tokio_util::sync::CancellationToken;
pub use tools_main::tools_main;
pub use types::{
    AssistantMessage, Message, Part, Replay, Request, StopReason, StreamEvent, Tool, ToolCall,
    Usage,
};
