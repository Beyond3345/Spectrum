//! The Spectrum agent (2.8's `agentService.js`): the model with its tools, until it answers.
//!
//! One turn is an explicit state machine, [`Phase`]: **Plan** (the model is asked, within the step and token
//! budgets), **`ToolCall`** (its calls run, the read-only ones that follow each other at once), **Observe** (their
//! answers go back, marked as material; a question, a plan or a pause ends the turn), **Verify** (a turn that
//! changed something ends with a compile when asked to). Nothing it does is written: its changes are proposals
//! the user reviews. [`run_turn`] hears Stop through a [`CancellationToken`] and says what happens as it
//! happens through [`AgentEvent`]s.

mod build;
mod context;
mod drafts;
mod edit;
pub(crate) mod outside;
mod preview;
mod project;
mod registry;
mod search;
#[cfg(test)]
mod tests;
mod tools;
mod turn;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::future::BoxFuture;
use serde::Serialize;
use serde_json::Value;
use tokio_util::sync::CancellationToken;

use crate::{Effort, EventStream, LlmClient, LlmConfig, Message, Request, Usage};

pub use build::{
    Built, CompileJob, SharedToolchain, ToolContext, build_errors, compile, get_log, log_errors,
};
pub use context::project_context;
pub use drafts::{OpenDraft, ToolError};
pub use edit::{Replaced, apply_patch, path_from_patch, replace_exact};
pub use outside::{DATA_RULE, SKILL_RULE, skill_text, untrusted};
pub use preview::{Side, review_pdf, write_copy};
pub use project::{DocKind, main_file, project_map};
pub use registry::{
    ENGINES, Field, HOST_TOOLS, JOB_TOOLS, Kind, MAX_MEMORY_CHARS, MAX_PLAN_STEP, MAX_PLAN_STEPS,
    MAX_READ, MAX_READ_LIMIT, PLAN_TOOLS, RATINGS, SKILL_TOOLS, ToolSpec, agent_tools,
    shared_tools,
};
pub use search::{SearchQuery, search_text, suggested_todo};
pub use tools::ToolAnswer;
pub use turn::run_turn;

/// How many tool steps one turn may take.
pub const MAX_STEPS: usize = 25;
/// What any one tool answer may add to the conversation (a skill's file has its own limit).
pub const MAX_RESULT: usize = 64_000;
/// What a transcript card keeps of a step: a diff's two sides, an output's text.
pub const MAX_SHOWN: usize = 4_000;
pub(crate) const MAX_THUMB: usize = 200_000;
/// Past this many characters of conversation (about 100,000 tokens) a run starts again from the thread's text,
/// and says so.
pub const MAX_CONVERSATION: usize = 400_000;
/// Pictures: the user's with a message, and the tools' pages and figures. Each is sent again at every step, so
/// the conversation keeps the newest few, and counts one at about what a page costs in tokens.
pub const MAX_ATTACHED: usize = 4;
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const IMAGE_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/webp", "image/gif"];
pub(crate) const MAX_IMAGES: usize = 6;
pub(crate) const IMAGE_COST: usize = 6_000;
/// The message that brings the tools' pictures.
pub const TOOL_PICTURES: &str = "[Pictures from the tools]";

/// A file of the project as an agent names it: its path from the project, or why the agent may not have it
/// (outside the project, a hidden or secret name, or a link to one). For a host's own tools.
pub fn project_path(root: &Path, file: &str) -> Result<String, String> {
    drafts::project_path(root, file)
}

/// Where a turn's answers come from: a provider through [`ClientModel`], or a scripted model in a test.
pub trait Model: Send + Sync {
    fn stream(&self, request: Request) -> EventStream;
    /// What tells one model from another (endpoint and name): a kept conversation goes on only with the same.
    fn key(&self) -> String;
    /// The model's name, for the usage it reports.
    fn name(&self) -> String;
    /// Whether it reads pictures.
    fn reads_images(&self) -> BoxFuture<'_, bool>;
}

/// A provider's model.
#[derive(Clone)]
pub struct ClientModel {
    pub client: LlmClient,
    pub config: LlmConfig,
}

impl Model for ClientModel {
    fn stream(&self, request: Request) -> EventStream {
        self.client.stream(self.config.clone(), request)
    }

    fn key(&self) -> String {
        format!("{}\n{}", self.config.endpoint, self.config.model)
    }

    fn name(&self) -> String {
        self.config.model.clone()
    }

    fn reads_images(&self) -> BoxFuture<'_, bool> {
        Box::pin(self.client.reads_images(&self.config))
    }
}

/// A skill that is on in the project, for the list in the agent's instructions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillLine {
    pub id: String,
    pub description: String,
}

/// The rest of Spectrum, as a turn's tools need it. Every method has a default that offers nothing, so a host
/// gives only what it has; a tool whose part is missing is not offered to the model.
pub trait ToolHost: Send + Sync {
    /// Whether this host runs the named one of [`HOST_TOOLS`].
    fn offers(&self, _tool: &str) -> bool {
        false
    }

    /// Runs one of [`HOST_TOOLS`] with its checked input; `root` holds the project as the agent has it (with its
    /// proposals). An error is read by the model as the answer.
    fn call<'a>(
        &'a self,
        tool: &'a str,
        _input: Value,
        _root: &'a Path,
    ) -> BoxFuture<'a, Result<ToolAnswer, ToolError>> {
        Box::pin(async move { Err(format!("{tool} is not available here.").into()) })
    }

    /// A page of a PDF as a PNG, for `view_pdf_page` and `preview_figure`.
    fn render_page<'a>(
        &'a self,
        _pdf: &'a Path,
        _page: u32,
        _ppi: u32,
    ) -> BoxFuture<'a, Result<Vec<u8>, ToolError>> {
        Box::pin(async { Err("Pages cannot be drawn here.".into()) })
    }

    /// The project's open to-dos, as an agent reads them.
    fn todos(&self) -> BoxFuture<'_, Vec<Value>> {
        Box::pin(async { Vec::new() })
    }

    /// The skills on in the project.
    fn skills(&self) -> Vec<SkillLine> {
        Vec::new()
    }

    /// The user's own word on the project, last in the instructions: the approved AGENTS.md and the lines they
    /// chose to remember.
    fn project_notes(&self) -> String {
        String::new()
    }
}

/// A host with nothing to offer.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoHost;

impl ToolHost for NoHost {}

/// What an extra tool does with its input.
pub type ExtraRun = Arc<
    dyn Fn(Value, CancellationToken) -> BoxFuture<'static, Result<String, String>> + Send + Sync,
>;

/// A tool from one of the user's own MCP servers ([`crate::mcp`]), as the tool loop has it. One the server does
/// not mark read-only asks the user once in the thread before it runs.
#[derive(Clone)]
pub struct ExtraTool {
    /// `server__tool`.
    pub name: String,
    pub description: String,
    /// The tool's own JSON Schema; its server checks the input.
    pub parameters: Value,
    pub read_only: bool,
    pub server: String,
    pub tool: String,
    pub run: ExtraRun,
}

/// A picture the user sent with a message; `data` is base64.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub media_type: String,
    pub data: String,
    pub name: Option<String>,
}

/// The pictures a request brings, checked.
pub fn checked_images(images: Vec<Picture>) -> Result<Vec<Picture>, String> {
    if images.len() > MAX_ATTACHED {
        return Err(format!("Up to {MAX_ATTACHED} pictures go with a message."));
    }
    let base64 = |data: &str| {
        let body = data.trim_end_matches('=');
        !data.is_empty()
            && body
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
    };
    for image in &images {
        if !IMAGE_TYPES.contains(&image.media_type.as_str())
            || !base64(&image.data)
            || image.data.len() / 4 * 3 > MAX_IMAGE_BYTES
        {
            return Err("A picture is a PNG, JPEG, WebP or GIF of up to 5 MB.".into());
        }
    }
    Ok(images
        .into_iter()
        .map(|p| Picture {
            name: p
                .name
                .filter(|n| !n.is_empty())
                .map(|n| n.chars().take(200).collect()),
            ..p
        })
        .collect())
}

/// A picture a tool drew (a page, a figure): sent to a model that reads them, after the tools' answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolImage {
    pub media_type: String,
    /// base64.
    pub data: String,
    /// What it shows, for the line that brings it.
    pub about: String,
    /// A small one for the transcript's card, as a `data:` URL.
    pub thumb: Option<String>,
}

/// What a transcript card for a step opens to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Shown {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// (path, old text, new text)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<(String, String, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// One step of an approved plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanEntry {
    pub content: String,
    pub completed: bool,
}

/// What a turn ends with, for the user to answer. Nothing waits in this process: the user's next message is
/// the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    Question {
        question: String,
        options: Vec<String>,
    },
    Plan {
        steps: Vec<String>,
    },
    /// Ask before each file: the next file waits for the user's word.
    Next {
        path: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepStatus {
    Started,
    Done,
    Failed,
}

/// What a tool call was, for the transcript's cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub tool: String,
    pub about: Option<String>,
    pub ok: bool,
    pub ms: Option<u64>,
    pub show: Option<Shown>,
    pub paused: bool,
}

/// The turn's tokens so far. `context`: what the last model call read and wrote, which is how full the model's
/// context is now. `cost` only while every counted step reported one.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UsageTotal {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub context: u64,
    pub cost: Option<f64>,
}

/// A turn as it happens.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// The model's reasoning, as it comes.
    Thinking(String),
    /// The model's words, as they come.
    Text(String),
    /// A tool call started or finished.
    Step {
        id: String,
        status: StepStatus,
        step: Step,
    },
    /// The provider was busy: waiting, then trying again.
    Retry {
        attempt: u32,
        of: u32,
        wait_ms: u64,
    },
    Usage {
        last: Usage,
        total: UsageTotal,
        model: String,
    },
    /// A to-do the agent suggests; the user adds it if they want.
    Todo(Value),
    /// The approved plan, a step ticked.
    Plan {
        entries: Vec<PlanEntry>,
    },
    /// The turn ends with a question, a plan to approve or a file that waits.
    Question(Ask),
    /// A line the agent suggests to remember for the project.
    Instruction {
        text: String,
    },
    /// A message the user sent while the turn ran, now read by the model.
    User {
        text: String,
        steered: bool,
    },
    Notice {
        message: String,
    },
}

/// Why a turn ended before its answer; what it prepared until then is returned all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Incomplete {
    /// A model call failed.
    Failed,
    /// The step limit.
    Steps,
    /// The token budget.
    Budget,
    /// The answer stopped at the output limit.
    Cut,
    /// The user stopped it; its reply is the words it had said by then.
    Stopped,
}

/// What was said between the steps: the model's own words before step `before`, and the user's (steered).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub before: usize,
    pub text: String,
    pub user: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProposedKind {
    Created,
    Deleted,
    Modified,
}

/// One file the turn proposes to change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedChange {
    pub path: String,
    pub kind: ProposedKind,
    pub original: Option<String>,
    pub proposed: String,
    pub before_hash: Option<String>,
    pub after_hash: Option<String>,
}

/// How a turn went.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnResult {
    pub ok: bool,
    pub reply: String,
    pub changes: Vec<ProposedChange>,
    pub todos: Vec<Value>,
    pub steps: Vec<Step>,
    pub says: Vec<Said>,
    pub ms: u64,
    pub incomplete: Option<Incomplete>,
    pub usage: Option<UsageTotal>,
    /// The compile a verifying turn ended with: whether it built, and its first errors.
    pub build: Option<(bool, Vec<String>)>,
    /// Messages sent to be read between steps that came too late, handed back.
    pub unsent: Vec<String>,
    pub ask: Option<Ask>,
    pub plan: Vec<PlanEntry>,
    /// The lines suggested for the project's memory.
    pub instructions: Vec<String>,
}

/// A thread's conversation, kept by the caller from turn to turn, so a later turn has the earlier ones' tool
/// calls and answers, and the provider's cache its prefix.
#[derive(Debug, Clone, Default)]
pub struct Conversation {
    pub messages: Vec<Message>,
    /// How far each partly-read file was read.
    pub partial: HashMap<String, usize>,
    /// The model it was held with.
    pub key: String,
    pub ended: Option<Incomplete>,
    /// The files with a proposal open when the last turn ended.
    pub open: BTreeSet<String>,
    /// The tools of the user's MCP servers they allowed in this thread.
    pub mcp_allowed: HashSet<String>,
    /// The one whose permission the last turn asked for.
    pub mcp_waiting: Option<String>,
}

/// An earlier message of the thread, for a turn with no kept conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryMessage {
    pub assistant: bool,
    pub text: String,
}

/// The limits of one turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    /// Tool steps ([`MAX_STEPS`]).
    pub max_steps: usize,
    /// Tokens read and written over the whole turn; `None` for no limit, as 2.8 had none.
    pub max_tokens: Option<u64>,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            max_steps: MAX_STEPS,
            max_tokens: None,
        }
    }
}

/// One request to the agent.
#[derive(Clone, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "2.8's switches, each of them its own"
)]
pub struct Turn {
    /// The project; without one only a read-only chat is possible.
    pub project_root: Option<PathBuf>,
    /// The open file, from the project.
    pub active_path: Option<String>,
    /// What kind of request this is (`polish` when left out).
    pub task: String,
    pub prompt: String,
    pub selection: Option<String>,
    /// The log of the user's own last compile, which `get_log` answers with until the agent compiles.
    pub compile_log: Option<String>,
    pub effort: Effort,
    /// A chat that only answers: no project tools, no proposals.
    pub read_only: bool,
    pub history: Vec<HistoryMessage>,
    /// The current file's text, for a read-only chat with no selection.
    pub content: String,
    /// The user's own instructions (a persona's), already in their marked block.
    pub instructions: String,
    /// A skill picked with `/`, for this request: it goes with the request, so the instructions stay the same
    /// from turn to turn.
    pub skill_block: String,
    /// The thread's proposals not applied or rejected yet, which this turn goes on from.
    pub drafts: Vec<OpenDraft>,
    /// The project's main file and compile choices.
    pub context: ToolContext,
    pub toolchain: Option<SharedToolchain>,
    /// A turn that changed something ends with a compile (Fix with AI).
    pub verify: bool,
    /// The composer's Plan: the turn has the tools that only read, with `ask_user` and `propose_plan`.
    pub plan_first: bool,
    /// The approved plan's steps, which `step_done` ticks.
    pub plan: Vec<PlanEntry>,
    /// Approve, ask before each file: the turn ends before it changes a second new file.
    pub each_file: bool,
    /// Continue: goes on from the conversation as the last turn left it, with no new request.
    pub resume: bool,
    pub images: Vec<Picture>,
    pub cache_key: Option<String>,
    /// This run's own folder (the build, the last log, a copy of the project with the proposals); a temporary
    /// one when left out.
    pub state_dir: Option<PathBuf>,
    pub budget: Budget,
    /// The tools of the user's MCP servers that are on, in a thread.
    pub extra_tools: Vec<ExtraTool>,
}

/// The messages the user sent to be read between steps, each given once.
pub type Steer<'a> = &'a (dyn Fn() -> Vec<String> + Send + Sync);

/// Where a turn is.
#[derive(Debug)]
pub(crate) enum Phase {
    /// Ask the model, if the budgets allow.
    Plan,
    /// Run the calls it made.
    ToolCall(Vec<turn::Call>),
    /// Give their answers back and see whether the turn goes on.
    Observe(Vec<turn::Call>),
    /// The turn is over: compile what it changed if asked to, and say how it went.
    Verify(turn::End),
}
