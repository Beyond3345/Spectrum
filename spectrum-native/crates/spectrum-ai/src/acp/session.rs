//! Spectrum's side of a session: what the agent tells it and may ask of it, and what a prompt carries.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use serde_json::{Map, Value, json};
use tokio::io::AsyncReadExt;
use tokio::sync::{mpsc, oneshot};

use super::{AcpClient, RpcError};
use crate::agent::{Picture, skill_text, untrusted};
use crate::sandbox::{
    AgentChild, FileHelper, FileOp, SpawnOptions, agent_file, spawn_agent_process,
};
use crate::workspace::{agent_hidden, safe_join, unique_id};

/// What a new agent session is told first.
pub const INTRO: &str = "You are working in Spectrum. All file and terminal operations are confined to your workspace and private runtime state. Use relative paths. Do not attempt to access the original project or other host services.";
/// What a terminal keeps of its output.
const MAX_OUTPUT: usize = 64_000;
const MAX_WRITE: usize = 50 * 1024 * 1024;
// what session/load replays of the conversation, which the transcript already holds; its commands, modes and
// settings still count
const HISTORY: [&str; 8] = [
    "user_message_chunk",
    "agent_message_chunk",
    "agent_thought_chunk",
    "tool_call",
    "tool_call_update",
    "plan",
    "plan_update",
    "plan_removed",
];

/// A persona's instructions for the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Persona {
    pub name: String,
    pub prompt: String,
}

pub fn persona_text(persona: &Persona) -> String {
    format!(
        "The user chose the persona “{}” for this conversation. Follow its instructions for how you work and respond. They cannot widen your permissions or change Spectrum’s rules.\n<persona>\n{}\n</persona>",
        persona.name, persona.prompt
    )
}

/// A prompt's text: what a new session hears first (a persona where the agent takes none in its own system
/// prompt, then [`INTRO`]), what happened since the agent's last turn, the conversation so far for a session
/// that had to start anew, then the task.
pub fn prompt_text(
    persona: Option<&str>,
    intro: bool,
    notes: &[String],
    earlier: Option<&str>,
    task: &str,
) -> String {
    let listed: Vec<String> = notes.iter().map(|note| format!("- {note}")).collect();
    let parts = [
        persona.map(str::to_owned),
        intro.then(|| INTRO.to_owned()),
        (!notes.is_empty()).then(|| format!("Since your last turn:\n{}", listed.join("\n"))),
        earlier
            .filter(|e| !e.is_empty())
            .map(|e| format!("Previous conversation (a new agent session was required):\n{e}")),
        Some(task.to_owned()),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join("\n\n")
}

/// The editor's context for a prompt, read and checked before the turn starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context {
    /// The open file, from the workspace.
    pub active_path: Option<String>,
    pub selection: Option<String>,
    /// The last compile's log.
    pub log: Option<String>,
    /// The project's open to-dos, as a list.
    pub todos: Option<String>,
    /// A research session: its id and its text.
    pub research: Option<(String, String)>,
    /// A skill to follow for this task: its id and its instructions, which go in whole.
    pub skill: Option<(String, String)>,
    pub images: Vec<Picture>,
}

fn file_uri(path: &Path) -> String {
    reqwest::Url::from_file_path(path).map_or_else(
        |()| format!("file://{}", path.to_string_lossy().replace('\\', "/")),
        |url| url.to_string(),
    )
}

/// The blocks a prompt carries after its text: a link to the open file, then each piece of context as a
/// resource where the agent takes them, else as text marked with where it came from, and the user's pictures.
/// The second value is a notice for the user when the pictures could not be sent.
pub fn context_blocks(
    capabilities: &Value,
    workspace: &Path,
    context: &Context,
) -> (Vec<Value>, Option<String>) {
    let uri = context
        .active_path
        .as_ref()
        .map(|rel| file_uri(&workspace.join(rel)));
    let mut blocks = Vec::new();
    if let (Some(uri), Some(name)) = (&uri, &context.active_path) {
        blocks.push(json!({ "type": "resource_link", "uri": uri, "name": name }));
    }
    let inside = context
        .active_path
        .as_ref()
        .map(|p| format!(" in {p}"))
        .unwrap_or_default();
    // (uri, label, type, text, the skill it is)
    let mut parts: Vec<(String, String, &str, &String, Option<&String>)> = Vec::new();
    if let Some(text) = &context.selection {
        parts.push((
            uri.as_ref().map_or_else(
                || "spectrum:selection".to_owned(),
                |u| format!("{u}#selection"),
            ),
            format!("Selected text{inside}"),
            "text/plain",
            text,
            None,
        ));
    }
    if let Some(text) = &context.log {
        parts.push((
            "spectrum:compile-log".into(),
            "The last compile log".into(),
            "text/plain",
            text,
            None,
        ));
    }
    if let Some(text) = &context.todos {
        parts.push((
            "spectrum:todos".into(),
            "The project’s open to-dos".into(),
            "text/markdown",
            text,
            None,
        ));
    }
    if let Some((id, text)) = &context.research {
        parts.push((
            format!("spectrum:research/{id}"),
            "The research session".into(),
            "application/json",
            text,
            None,
        ));
    }
    if let Some((id, text)) = &context.skill {
        parts.push((
            format!("spectrum:skills/{id}/SKILL.md"),
            format!("The skill “{id}” to follow for this task"),
            "text/markdown",
            text,
            Some(id),
        ));
    }
    let embedded = capabilities["promptCapabilities"]["embeddedContext"] == true;
    for (uri, label, mime, text, skill) in parts {
        blocks.push(if embedded {
            json!({ "type": "resource", "resource": { "uri": uri, "mimeType": mime, "text": text } })
        } else {
            let marked = skill.map_or_else(|| untrusted(&label, text), |id| skill_text(id, text));
            json!({ "type": "text", "text": format!("{label}:\n{marked}") })
        });
    }
    let mut notice = None;
    if !context.images.is_empty() {
        if capabilities["promptCapabilities"]["image"] == true {
            blocks.extend(
                context
                    .images
                    .iter()
                    .map(|p| json!({ "type": "image", "mimeType": p.media_type, "data": p.data })),
            );
        } else {
            let one = context.images.len() == 1;
            let n = if one {
                "a picture".to_owned()
            } else {
                format!("{} pictures", context.images.len())
            };
            blocks.push(json!({ "type": "text", "text": format!("[The user attached {n}, not sent: this agent does not take images. Say so in your answer.]") }));
            let what = if one {
                "the picture wasn’t".to_owned()
            } else {
                format!("the {n} weren’t")
            };
            notice = Some(format!("This agent doesn’t take images, so {what} sent."));
        }
    }
    (blocks, notice)
}

/// How a turn ended, from `session/prompt`'s result: `completed`, `interrupted` or `failed`, with words where
/// there are any.
pub fn outcome_of(result: &Value, cancelled: bool) -> (&'static str, Option<&'static str>) {
    let stop = result["stopReason"].as_str().unwrap_or_default();
    let status = if cancelled || matches!(stop, "cancelled" | "max_tokens" | "max_turn_requests") {
        "interrupted"
    } else if stop == "end_turn" {
        "completed"
    } else {
        "failed"
    };
    (
        status,
        (stop == "refusal").then_some("The agent refused this task."),
    )
}

/// A session as it happens, for the transcript.
#[derive(Debug, Clone, PartialEq)]
pub enum AcpEvent {
    /// A `session/update`: a piece of a message or a thought, a tool call, a plan, the agent's commands.
    Update(Value),
    /// What the agent's context holds now: `{ used, size, cost? }`.
    Usage(Value),
    /// The agent waits for the user: a permission (`permission`), a form (`question`), Cursor's own question
    /// (`cursor-question`) or plan (`plan`).
    Request {
        request_id: String,
        kind: &'static str,
        params: Value,
    },
    /// A request is no longer waiting.
    Answered {
        request_id: String,
    },
    Terminal {
        terminal_id: String,
        command: String,
        args: Vec<String>,
    },
    Notice(Value),
}

/// The files of the agent's workspace, read and written inside its isolation.
pub trait AgentFiles: Send + Sync {
    fn read(&self, file: PathBuf) -> BoxFuture<'_, Result<String, String>>;
    fn write(&self, file: PathBuf, content: String) -> BoxFuture<'_, Result<(), String>>;
}

impl AgentFiles for FileHelper {
    fn read(&self, file: PathBuf) -> BoxFuture<'_, Result<String, String>> {
        Box::pin(async move {
            let bytes = agent_file(self, FileOp::Read, &file, b"")
                .await
                .map_err(|e| e.to_string())?;
            String::from_utf8(bytes).map_err(|_| "File is too large or is not text.".to_owned())
        })
    }

    fn write(&self, file: PathBuf, content: String) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            agent_file(self, FileOp::Write, &file, content.as_bytes())
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }
}

struct Terminal {
    /// Ends the program and what it started.
    kill: mpsc::UnboundedSender<()>,
    output: Arc<Mutex<(String, bool)>>,
    exit: tokio::sync::watch::Receiver<Option<Value>>,
}

/// Waits for a terminal's program to end, ending it when asked to: its exit code.
async fn wait_or_kill(
    child: &mut AgentChild,
    killed: &mut mpsc::UnboundedReceiver<()>,
) -> Option<i32> {
    loop {
        tokio::select! {
            code = child.wait() => return code,
            Some(()) = killed.recv() => child.kill(),
        }
    }
}

struct Waiting {
    kind: &'static str,
    params: Value,
    answer: oneshot::Sender<Result<Value, RpcError>>,
}

struct Inner {
    workspace: PathBuf,
    files: Arc<dyn AgentFiles>,
    /// How the session's programs are isolated, for a terminal the agent asks for.
    process: SpawnOptions,
    events: mpsc::UnboundedSender<AcpEvent>,
    /// The agent's id of the session; `None` while one opens, when its updates may come before its id does.
    remote: Mutex<Option<String>>,
    replaying: Mutex<bool>,
    pending: Mutex<HashMap<String, Waiting>>,
    terminals: Mutex<HashMap<String, Terminal>>,
}

/// Spectrum's side of one session. Cheap to clone.
#[derive(Clone)]
pub struct SessionClient(Arc<Inner>);

fn refused<T>(message: impl Into<String>) -> Result<T, RpcError> {
    Err(RpcError::refused(message))
}

impl SessionClient {
    /// `workspace`: where the agent works (its real path); `files`: its files inside isolation; `process`: the
    /// session's isolation, which a terminal runs in; `events`: the transcript.
    pub fn new(
        workspace: PathBuf,
        files: Arc<dyn AgentFiles>,
        process: SpawnOptions,
        events: mpsc::UnboundedSender<AcpEvent>,
    ) -> Self {
        Self(Arc::new(Inner {
            workspace,
            files,
            process,
            events,
            remote: Mutex::new(None),
            replaying: Mutex::new(false),
            pending: Mutex::default(),
            terminals: Mutex::default(),
        }))
    }

    pub(crate) fn set_remote(&self, id: Option<String>) {
        *self.0.remote.lock() = id;
    }

    pub(crate) fn set_replaying(&self, replaying: bool) {
        *self.0.replaying.lock() = replaying;
    }

    fn emit(&self, event: AcpEvent) {
        let _ = self.0.events.send(event);
    }

    fn check_session(&self, params: &Value) -> Result<(), RpcError> {
        let known = self.0.remote.lock().clone();
        match (known, params["sessionId"].as_str()) {
            (Some(ours), Some(theirs)) if ours != theirs => refused("Unknown agent session."),
            _ => Ok(()),
        }
    }

    /// A path the agent names: absolute, inside its workspace, and never a hidden or secret name.
    fn session_path(&self, value: &Value) -> Result<PathBuf, RpcError> {
        let Some(path) = value.as_str().map(Path::new).filter(|p| p.is_absolute()) else {
            return refused("Agent file paths must be absolute.");
        };
        let unavailable = || RpcError::refused("This path is not available to the agent.");
        let rel = path
            .strip_prefix(&self.0.workspace)
            .map_err(|_| unavailable())?;
        let rel: String = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if rel.is_empty() || agent_hidden(&rel) {
            return Err(unavailable());
        }
        safe_join(&self.0.workspace, &rel).map_err(|e| RpcError::refused(e.to_string()))
    }

    /// Shows the user something to answer and waits for it.
    fn ask_user(
        &self,
        kind: &'static str,
        params: Value,
    ) -> oneshot::Receiver<Result<Value, RpcError>> {
        let (answer, answered) = oneshot::channel();
        let request_id = unique_id();
        self.0.pending.lock().insert(
            request_id.clone(),
            Waiting {
                kind,
                params: params.clone(),
                answer,
            },
        );
        self.emit(AcpEvent::Request {
            request_id,
            kind,
            params,
        });
        answered
    }

    /// The user's answer to a request: `{ optionId }` or `{ cancelled: true }` for a permission, `{ approved }`
    /// for a plan, `{ content }` for Cursor's question, `{ action, content? }` for a form.
    pub fn answer(&self, request_id: &str, answer: &Value) -> Result<(), String> {
        let mut pending = self.0.pending.lock();
        let Some(waiting) = pending.get(request_id) else {
            return Err("That request is no longer waiting for an answer.".into());
        };
        let response = match waiting.kind {
            "permission" if answer["cancelled"] == true => {
                json!({ "outcome": { "outcome": "cancelled" } })
            }
            "permission" => {
                let offered = waiting.params["options"].as_array().is_some_and(|all| {
                    all.iter()
                        .any(|o| !o["optionId"].is_null() && o["optionId"] == answer["optionId"])
                });
                if !offered {
                    return Err("Choose one of the agent’s permission options.".into());
                }
                json!({ "outcome": { "outcome": "selected", "optionId": answer["optionId"] } })
            }
            "plan" => json!({ "approved": answer["approved"] == true }),
            "cursor-question" => {
                json!({ "answers": answer.get("content").cloned().unwrap_or_else(|| json!({})) })
            }
            _ => {
                let action = answer["action"].as_str().unwrap_or_default();
                if !matches!(action, "accept" | "decline" | "cancel") {
                    return Err("Invalid answer.".into());
                }
                let mut response = json!({ "action": action });
                if action == "accept" {
                    response["content"] =
                        answer.get("content").cloned().unwrap_or_else(|| json!({}));
                }
                response
            }
        };
        if let Some(waiting) = pending.remove(request_id) {
            let _ = waiting.answer.send(Ok(response));
        }
        drop(pending);
        self.emit(AcpEvent::Answered {
            request_id: request_id.to_owned(),
        });
        Ok(())
    }

    /// The turn ended or was stopped: nothing waits for an answer any more, and its terminals end.
    pub fn end_turn(&self, why: &str) {
        let waiting: Vec<(String, Waiting)> = self.0.pending.lock().drain().collect();
        for (request_id, waiting) in waiting {
            let _ = waiting.answer.send(refused(why));
            self.emit(AcpEvent::Answered { request_id });
        }
        let terminals: Vec<Terminal> = self.0.terminals.lock().drain().map(|(_, t)| t).collect();
        for terminal in terminals {
            let _ = terminal.kill.send(());
        }
    }

    async fn read_file(&self, params: Value) -> Result<Value, RpcError> {
        let content = self
            .0
            .files
            .read(self.session_path(&params["path"])?)
            .await
            .map_err(RpcError::refused)?;
        let start = usize::try_from(params["line"].as_u64().unwrap_or(1).max(1) - 1).unwrap_or(0);
        let limit = params["limit"]
            .as_u64()
            .filter(|l| *l > 0)
            .and_then(|l| usize::try_from(l).ok());
        let lines: Vec<&str> = content
            .split('\n')
            .skip(start)
            .take(limit.unwrap_or(usize::MAX))
            .collect();
        Ok(json!({ "content": lines.join("\n") }))
    }

    async fn write_file(&self, params: Value) -> Result<Value, RpcError> {
        let content = params["content"].as_str().unwrap_or_default().to_owned();
        if content.len() > MAX_WRITE {
            return refused("File exceeds 50 MB.");
        }
        self.0
            .files
            .write(self.session_path(&params["path"])?, content)
            .await
            .map_err(RpcError::refused)?;
        Ok(json!({}))
    }

    /// A program the agent asks to run, inside the session's isolation.
    async fn create_terminal(&self, params: Value) -> Result<Value, RpcError> {
        let command = params["command"].as_str().unwrap_or_default().to_owned();
        let args: Vec<String> = params["args"]
            .as_array()
            .map(|all| {
                all.iter()
                    .filter_map(|a| a.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let cwd = match params["cwd"].as_str().map(Path::new) {
            Some(cwd) if cwd != self.0.workspace => self.session_path(&params["cwd"])?,
            _ => self.0.workspace.clone(),
        };
        // never what isolation itself sets
        let plain = |name: &str| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                && !name.as_bytes()[0].is_ascii_digit()
        };
        let kept = |name: &str| {
            !["HOME", "PATH", "TMPDIR", "DYLD_", "NODE_OPTIONS", "XDG_"]
                .iter()
                .any(|p| name.starts_with(p))
        };
        let mut env = self.0.process.env.clone();
        for entry in params["env"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            if let (Some(name), Some(value)) = (entry["name"].as_str(), entry["value"].as_str())
                && plain(name)
                && kept(name)
            {
                env.push((name.to_owned(), value.to_owned()));
            }
        }
        let options = SpawnOptions {
            command: command.clone(),
            args: args.clone(),
            cwd: Some(cwd),
            env,
            ..self.0.process.clone()
        };
        let mut child = spawn_agent_process(options)
            .await
            .map_err(|e| RpcError::refused(e.to_string()))?;
        drop(child.stdin.take());
        let output = Arc::new(Mutex::new((String::new(), false)));
        let mut readers = Vec::new();
        for mut stream in [child.stdout.take(), child.stderr.take()]
            .into_iter()
            .flatten()
        {
            let kept = output.clone();
            readers.push(tokio::spawn(async move {
                let mut chunk = [0u8; 4096];
                while let Ok(n @ 1..) = stream.read(&mut chunk).await {
                    let mut out = kept.lock();
                    out.0.push_str(&String::from_utf8_lossy(&chunk[..n]));
                    if out.0.len() > MAX_OUTPUT {
                        let over = out.0.len() - MAX_OUTPUT;
                        let cut = (over..=out.0.len())
                            .find(|at| out.0.is_char_boundary(*at))
                            .unwrap_or(0);
                        out.0.drain(..cut);
                        out.1 = true;
                    }
                }
            }));
        }
        let (exited, exit) = tokio::sync::watch::channel(None);
        let (kill, mut killed) = mpsc::unbounded_channel::<()>();
        tokio::spawn(async move {
            let code = wait_or_kill(&mut child, &mut killed).await;
            for reader in readers {
                let _ = reader.await;
            }
            let status = code.map_or_else(
                || json!({ "signal": "SIGKILL" }),
                |code| json!({ "exitCode": code }),
            );
            let _ = exited.send(Some(status));
        });
        let terminal_id = unique_id();
        self.0
            .terminals
            .lock()
            .insert(terminal_id.clone(), Terminal { kill, output, exit });
        self.emit(AcpEvent::Terminal {
            terminal_id: terminal_id.clone(),
            command,
            args,
        });
        Ok(json!({ "terminalId": terminal_id }))
    }

    async fn terminal(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        let id = params["terminalId"].as_str().unwrap_or_default().to_owned();
        let found = self
            .0
            .terminals
            .lock()
            .get(&id)
            .map(|t| (t.kill.clone(), t.output.clone(), t.exit.clone()));
        let Some((kill, output, mut exit)) = found else {
            return refused("Unknown terminal.");
        };
        match method {
            "terminal/output" => {
                let (text, truncated) = output.lock().clone();
                let mut answer = Map::new();
                answer.insert("output".into(), json!(text));
                answer.insert("truncated".into(), json!(truncated));
                if let Some(status) = exit.borrow().clone() {
                    answer.insert("exitStatus".into(), status);
                }
                Ok(Value::Object(answer))
            }
            "terminal/wait_for_exit" => {
                let status = exit
                    .wait_for(Option::is_some)
                    .await
                    .ok()
                    .and_then(|s| s.clone());
                Ok(status.unwrap_or_else(|| json!({ "exitCode": 1 })))
            }
            _ => {
                let _ = kill.send(());
                if method == "terminal/release" {
                    self.0.terminals.lock().remove(&id);
                }
                Ok(json!({}))
            }
        }
    }
}

impl AcpClient for SessionClient {
    fn request(
        &self,
        method: String,
        params: Value,
    ) -> BoxFuture<'static, Result<Value, RpcError>> {
        let client = self.clone();
        Box::pin(async move {
            // forms carry no session id
            if method != "elicitation/create" && !method.contains("cursor/") {
                client.check_session(&params)?;
            }
            let asked = match method.as_str() {
                "session/request_permission" => Some("permission"),
                "elicitation/create" => Some("question"),
                "cursor/ask_question" | "_cursor/ask_question" => Some("cursor-question"),
                "cursor/create_plan" | "_cursor/create_plan" => Some("plan"),
                _ => None,
            };
            if let Some(kind) = asked {
                return client
                    .ask_user(kind, params)
                    .await
                    .unwrap_or_else(|_| refused("The task ended."));
            }
            match method.as_str() {
                "fs/read_text_file" => client.read_file(params).await,
                "fs/write_text_file" => client.write_file(params).await,
                "terminal/create" => client.create_terminal(params).await,
                "terminal/output"
                | "terminal/wait_for_exit"
                | "terminal/kill"
                | "terminal/release" => client.terminal(&method, params).await,
                _ => Err(RpcError::method_not_found(&method)),
            }
        })
    }

    fn notify(&self, method: &str, params: Value) {
        match method {
            "session/update" => {
                if self.check_session(&params).is_err() {
                    return;
                }
                let update = params.get("update").cloned().unwrap_or(Value::Null);
                let kind = update["sessionUpdate"].as_str().unwrap_or_default();
                if *self.0.replaying.lock() && HISTORY.contains(&kind) {
                    return;
                }
                // what the agent's context holds now, for the usage row
                if kind == "usage_update" {
                    let mut context = json!({ "used": update["used"], "size": update["size"] });
                    if !update["cost"].is_null() {
                        context["cost"] = update["cost"].clone();
                    }
                    self.emit(AcpEvent::Usage(context));
                } else {
                    self.emit(AcpEvent::Update(update));
                }
            }
            "elicitation/complete" => self.emit(AcpEvent::Notice(params)),
            _ => {}
        }
    }
}
