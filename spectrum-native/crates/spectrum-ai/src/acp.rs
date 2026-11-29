//! The bridge to local agents (Claude Code, Codex, `OpenCode` and the rest), as 2.8 speaks to them: the Agent
//! Client Protocol, JSON-RPC 2.0 with one message a line over the agent's stdin and stdout.
//!
//! Here are the transport ([`Connection`]), the session's lifecycle ([`open_session`], [`prompt`], [`cancel`],
//! [`set_option`]) and Spectrum's side of what an agent may ask for ([`SessionClient`]: its updates, permission
//! requests and questions, files and terminals, each kept inside the session's isolation). Which agents there
//! are, how each is started and signed in, and the stored transcript are sessions 6f and 6e.

mod session;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

pub use session::{
    AcpEvent, AgentFiles, Context, INTRO, Persona, SessionClient, context_blocks, outcome_of,
    persona_text, prompt_text,
};

/// ACP's "authentication required".
pub const AUTH_REQUIRED: i64 = -32000;
const METHOD_NOT_FOUND: i64 = -32601;
const INTERNAL: i64 = -32603;
/// One message a line; a longer line is no message of this protocol.
const MAX_LINE: usize = 64 * 1024 * 1024;

/// A JSON-RPC error, as an agent sends one or is sent one.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl RpcError {
    /// A refusal in words, which the agent reads.
    pub fn refused(message: impl Into<String>) -> Self {
        Self {
            code: INTERNAL,
            message: message.into(),
            data: None,
        }
    }

    pub fn method_not_found(method: &str) -> Self {
        Self {
            code: METHOD_NOT_FOUND,
            message: format!("Method not found: {method}"),
            data: None,
        }
    }
}

/// Why a request to the agent gave no answer. `Display` is what the user reads.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AcpError {
    /// The agent answered with an error.
    #[error("{}", .0.message)]
    Rpc(RpcError),
    /// It did not answer in time; the words say what was waited for.
    #[error("{0}")]
    Timeout(String),
    #[error("The agent disconnected.")]
    Disconnected,
    /// The agent asked for a sign-in: its card says Sign-in needed.
    #[error("The agent needs a sign-in. Add its API key, or copy its login, in Settings › Agents.")]
    SignIn,
    #[error("{0}")]
    Setup(String),
}

impl AcpError {
    /// The error's JSON-RPC code, when the agent sent one.
    pub fn code(&self) -> Option<i64> {
        match self {
            Self::Rpc(e) => Some(e.code),
            Self::SignIn => Some(AUTH_REQUIRED),
            _ => None,
        }
    }
}

/// Spectrum's side of a connection: what the agent asks for and tells.
pub trait AcpClient: Send + Sync + 'static {
    fn request(&self, method: String, params: Value)
    -> BoxFuture<'static, Result<Value, RpcError>>;
    fn notify(&self, method: &str, params: Value);
}

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, RpcError>>>>>;

/// A connection to an agent. Dropping it, or the agent closing its output, ends every request that waits.
pub struct Connection {
    out: mpsc::UnboundedSender<String>,
    pending: Pending,
    next: AtomicU64,
    closed: CancellationToken,
}

impl Connection {
    /// Speaks to an agent over its output (`reader`) and input (`writer`).
    pub fn open(
        reader: impl AsyncRead + Send + Unpin + 'static,
        mut writer: impl AsyncWrite + Send + Unpin + 'static,
        client: Arc<dyn AcpClient>,
    ) -> Arc<Self> {
        let (out, mut outgoing) = mpsc::unbounded_channel::<String>();
        let connection = Arc::new(Self {
            out,
            pending: Pending::default(),
            next: AtomicU64::new(1),
            closed: CancellationToken::new(),
        });
        let closed = connection.closed.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    line = outgoing.recv() => {
                        let Some(line) = line else { break };
                        if writer.write_all(line.as_bytes()).await.is_err() || writer.write_all(b"\n").await.is_err() || writer.flush().await.is_err() {
                            break;
                        }
                    }
                    () = closed.cancelled() => break,
                }
            }
            let _ = writer.shutdown().await;
        });
        let reading = Arc::downgrade(&connection);
        let (pending, closed, replies) = (
            connection.pending.clone(),
            connection.closed.clone(),
            connection.out.clone(),
        );
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader);
            let mut line = Vec::new();
            loop {
                line.clear();
                let mut limited = tokio::io::AsyncReadExt::take(&mut lines, MAX_LINE as u64);
                let read = tokio::select! {
                    read = limited.read_until(b'\n', &mut line) => read,
                    () = closed.cancelled() => break,
                };
                if !matches!(read, Ok(n) if n > 0) || reading.strong_count() == 0 {
                    break;
                }
                let Ok(message) = serde_json::from_slice::<Value>(&line) else {
                    continue;
                };
                heard(message, &pending, &replies, &client);
            }
            closed.cancel();
            // nothing waits for an answer any more
            for (_, waiting) in pending.lock().drain() {
                let _ = waiting.send(Err(RpcError {
                    code: 0,
                    message: "The agent disconnected.".into(),
                    data: None,
                }));
            }
        });
        connection
    }

    /// Asks the agent and waits for its answer, `limit` at most; `late` are the words when it does not come.
    pub async fn request(
        &self,
        method: &str,
        params: Value,
        limit: Duration,
        late: &str,
    ) -> Result<Value, AcpError> {
        if self.closed.is_cancelled() {
            return Err(AcpError::Disconnected);
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (answer, answered) = oneshot::channel();
        self.pending.lock().insert(id, answer);
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        if self.out.send(message.to_string()).is_err() {
            self.pending.lock().remove(&id);
            return Err(AcpError::Disconnected);
        }
        let waited = tokio::select! {
            waited = tokio::time::timeout(limit, answered) => waited,
            () = self.closed.cancelled() => return Err(AcpError::Disconnected),
        };
        match waited {
            Ok(Ok(Ok(result))) => Ok(result),
            Ok(Ok(Err(error))) if error.code == 0 => Err(AcpError::Disconnected),
            Ok(Ok(Err(error))) => Err(AcpError::Rpc(error)),
            Ok(Err(_)) => Err(AcpError::Disconnected),
            Err(_) => {
                self.pending.lock().remove(&id);
                Err(AcpError::Timeout(late.to_owned()))
            }
        }
    }

    /// Tells the agent something that needs no answer.
    #[allow(
        clippy::needless_pass_by_value,
        reason = "a message's parameters, as a request's are"
    )]
    pub fn notify(&self, method: &str, params: Value) {
        let _ = self
            .out
            .send(json!({ "jsonrpc": "2.0", "method": method, "params": params }).to_string());
    }

    pub fn close(&self) {
        self.closed.cancel();
    }

    pub fn is_closed(&self) -> bool {
        self.closed.is_cancelled()
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.closed.cancel();
    }
}

/// One message from the agent: an answer to a request of ours, a request of its own, or a notification.
#[allow(
    clippy::needless_pass_by_value,
    reason = "the message is taken apart here"
)]
fn heard(
    message: Value,
    pending: &Pending,
    replies: &mpsc::UnboundedSender<String>,
    client: &Arc<dyn AcpClient>,
) {
    let id = message.get("id").cloned().filter(|id| !id.is_null());
    let Some(method) = message["method"].as_str().map(str::to_owned) else {
        let Some(waiting) = id
            .as_ref()
            .and_then(Value::as_u64)
            .and_then(|id| pending.lock().remove(&id))
        else {
            return;
        };
        let answer = match message.get("error").filter(|e| !e.is_null()) {
            Some(error) => Err(RpcError {
                code: error["code"].as_i64().unwrap_or(INTERNAL),
                message: error["message"]
                    .as_str()
                    .unwrap_or("The agent reported an error.")
                    .to_owned(),
                data: error.get("data").cloned(),
            }),
            None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
        };
        let _ = waiting.send(answer);
        return;
    };
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let Some(id) = id else {
        client.notify(&method, params);
        return;
    };
    let (work, replies) = (client.request(method, params), replies.clone());
    tokio::spawn(async move {
        let reply = match work.await {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(e) => {
                json!({ "jsonrpc": "2.0", "id": id, "error": { "code": e.code, "message": e.message, "data": e.data } })
            }
        };
        let _ = replies.send(reply.to_string());
    });
}

/// How a session is opened.
#[derive(Debug, Clone, Default)]
pub struct SessionOptions {
    /// The agent's workspace, which is its working folder.
    pub cwd: PathBuf,
    /// The MCP servers it is given: Spectrum's tools server, as `{ name, command, args, env: [{ name, value }] }`.
    pub mcp_servers: Vec<Value>,
    /// The sign-in method the agent's profile names, tried before a session is asked for.
    pub auth_method: Option<String>,
    /// The agent's own id of the session to go on with, from an earlier connection.
    pub remote_id: Option<String>,
    /// Start a new session even if the old one could be loaded (a changed persona).
    pub force_new: bool,
    pub persona: Option<Persona>,
    /// The capabilities of `JetBrains`' AIR extension the agent's profile takes; none for most.
    pub air: Vec<String>,
    /// The choices made before the session started (`configId`, or `__mode`, to its value), set as it opens.
    pub preset: BTreeMap<String, String>,
}

/// A session that is open.
#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    /// The agent's id of it.
    pub remote_id: String,
    /// It went on with the earlier session; otherwise a new one was made.
    pub loaded: bool,
    /// A new session after one the agent could not load, which should hear the conversation so far.
    pub fresh: bool,
    pub capabilities: Value,
    pub agent_info: Value,
    pub auth_methods: Value,
    pub modes: Value,
    pub config_options: Value,
}

/// What Spectrum tells the agent it can do: files, terminals and forms, and to one that takes them the
/// capabilities of `JetBrains`' AIR extension.
pub fn client_capabilities(air: &[String]) -> Value {
    let mut capabilities = json!({ "fs": { "readTextFile": true, "writeTextFile": true }, "terminal": true, "elicitation": { "form": {}, "url": {} } });
    if !air.is_empty() {
        capabilities["_meta"] =
            json!({ "jetbrains": { "air": { "version": 1, "capabilities": air } } });
    }
    capabilities
}

const SHORT: Duration = Duration::from_secs(30);

fn setup(error: AcpError) -> AcpError {
    match error {
        AcpError::Rpc(e) if e.code == AUTH_REQUIRED => AcpError::SignIn,
        AcpError::Disconnected => AcpError::Disconnected,
        other => AcpError::Setup(format!(
            "Agent setup failed: {other}. Configure its API key or import a supported login in Agents."
        )),
    }
}

/// Opens a session: `initialize`, the profile's sign-in, then the earlier session loaded or resumed where the
/// agent can, else a new one, and the choices made before it started. `client` hears that a load is replaying
/// the conversation, which the transcript already holds.
pub async fn open_session(
    connection: &Connection,
    client: &SessionClient,
    options: &SessionOptions,
) -> Result<Opened, AcpError> {
    let info =
        json!({ "name": "spectrum", "title": "Spectrum", "version": env!("CARGO_PKG_VERSION") });
    let hello = json!({ "protocolVersion": 1, "clientCapabilities": client_capabilities(&options.air), "clientInfo": info });
    let initial = connection
        .request("initialize", hello, SHORT, "The agent did not initialize.")
        .await?;
    if initial["protocolVersion"] != 1 {
        return Err(AcpError::Setup(
            "This agent does not support ACP v1.".into(),
        ));
    }
    let capabilities = initial
        .get("agentCapabilities")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let mut spec = json!({ "cwd": options.cwd, "mcpServers": options.mcp_servers });
    // a persona goes in the agent's own system prompt where it takes one, on every new, loaded or resumed session
    if let Some(persona) = options.persona.as_ref().filter(|_| {
        capabilities["sessionCapabilities"]["systemPrompt"].as_bool() == Some(true)
            || capabilities["sessionCapabilities"]["systemPrompt"].is_object()
    }) {
        spec["systemPrompt"] = json!({ "mode": "append", "content": [{ "type": "text", "text": persona_text(persona) }] });
    }
    if let Some(method) = &options.auth_method {
        connection
            .request(
                "authenticate",
                json!({ "methodId": method }),
                SHORT,
                "The agent’s authentication did not finish. Configure its API key in Setup.",
            )
            .await
            .map_err(setup)?;
    }
    let can_load = capabilities["loadSession"] == true;
    let can_resume = !capabilities["sessionCapabilities"]["resume"].is_null()
        && capabilities["sessionCapabilities"]["resume"] != false;
    let mut session = None;
    if let Some(remote) = options
        .remote_id
        .as_ref()
        .filter(|_| !options.force_new && (can_load || can_resume))
    {
        let mut again = spec.clone();
        again["sessionId"] = json!(remote);
        client.set_replaying(can_load);
        client.set_remote(Some(remote.clone()));
        // one the agent no longer has (or can't load) goes on in a new session below
        let method = if can_load {
            "session/load"
        } else {
            "session/resume"
        };
        session = connection
            .request(method, again, SHORT, "The session could not be loaded.")
            .await
            .ok();
        client.set_replaying(false);
        if connection.is_closed() {
            return Err(AcpError::Disconnected);
        }
    }
    let loaded = session.is_some();
    // while a session opens, its updates may come before its id does
    if !loaded {
        client.set_remote(None);
    }
    let mut session = match session {
        Some(session) => session,
        None => connection
            .request(
                "session/new",
                spec,
                SHORT,
                "The agent did not create a session.",
            )
            .await
            .map_err(setup)?,
    };
    let remote_id = session["sessionId"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| options.remote_id.clone().filter(|_| loaded));
    let Some(remote_id) = remote_id else {
        return Err(AcpError::Setup(
            "The agent did not return a session id.".into(),
        ));
    };
    client.set_remote(Some(remote_id.clone()));
    // what was chosen before the session started, each choice the agent still offers
    if !loaded {
        for (config_id, value) in &options.preset {
            if let Some(changed) = preset(connection, &remote_id, &session, config_id, value).await
            {
                session = changed;
            }
        }
    }
    Ok(Opened {
        remote_id,
        loaded,
        fresh: !loaded && options.remote_id.is_some(),
        capabilities,
        agent_info: initial.get("agentInfo").cloned().unwrap_or(Value::Null),
        auth_methods: initial.get("authMethods").cloned().unwrap_or(Value::Null),
        modes: session.get("modes").cloned().unwrap_or(Value::Null),
        config_options: session.get("configOptions").cloned().unwrap_or(Value::Null),
    })
}

/// One choice made before the session started, set if the agent offers it and has another now: the session
/// as it then is. One it won't take is left as it is.
async fn preset(
    connection: &Connection,
    remote_id: &str,
    session: &Value,
    config_id: &str,
    value: &str,
) -> Option<Value> {
    let mut next = session.clone();
    if config_id == "__mode" {
        let modes = &session["modes"];
        let offered = modes["availableModes"]
            .as_array()
            .is_some_and(|all| all.iter().any(|m| m["id"] == value))
            && modes["currentModeId"] != value;
        if !offered {
            return None;
        }
        set_option(connection, remote_id, config_id, value)
            .await
            .ok()?;
        next["modes"]["currentModeId"] = json!(value);
        return Some(next);
    }
    let option = session["configOptions"]
        .as_array()?
        .iter()
        .find(|o| o["id"] == config_id)?;
    // a menu's choices may be in groups
    let choices = option["options"].as_array()?.iter().flat_map(|v| {
        v["options"]
            .as_array()
            .cloned()
            .unwrap_or_else(|| vec![v.clone()])
    });
    let offered =
        option["currentValue"] != value && choices.into_iter().any(|v| v["value"] == value);
    if !offered {
        return None;
    }
    let result = set_option(connection, remote_id, config_id, value)
        .await
        .ok()?;
    if result["configOptions"].is_array() {
        next["configOptions"] = result["configOptions"].clone();
    }
    Some(next)
}

/// Sends a task and waits for the turn to end, thirty minutes at most. The result carries `stopReason` and,
/// from agents that report it, `usage`.
pub async fn prompt(
    connection: &Connection,
    remote_id: &str,
    blocks: Vec<Value>,
) -> Result<Value, AcpError> {
    let params = json!({ "sessionId": remote_id, "prompt": blocks });
    let result = connection
        .request(
            "session/prompt",
            params,
            Duration::from_mins(30),
            "The agent task exceeded 30 minutes.",
        )
        .await;
    result.map_err(|e| {
        if e.code() == Some(AUTH_REQUIRED) {
            AcpError::SignIn
        } else {
            e
        }
    })
}

/// Stop: tells the agent to end the turn. The caller then ends its process if it does not.
pub fn cancel(connection: &Connection, remote_id: &str) {
    connection.notify("session/cancel", json!({ "sessionId": remote_id }));
}

/// Changes one of the session's settings: a mode (`__mode`) or one of the agent's own menus.
pub async fn set_option(
    connection: &Connection,
    remote_id: &str,
    config_id: &str,
    value: &str,
) -> Result<Value, AcpError> {
    let late = "The agent did not change its settings.";
    if config_id == "__mode" {
        return connection
            .request(
                "session/set_mode",
                json!({ "sessionId": remote_id, "modeId": value }),
                SHORT,
                late,
            )
            .await;
    }
    connection
        .request(
            "session/set_config_option",
            json!({ "sessionId": remote_id, "configId": config_id, "value": value }),
            SHORT,
            late,
        )
        .await
}
