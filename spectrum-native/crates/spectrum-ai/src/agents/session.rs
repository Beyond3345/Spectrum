//! A local agent at work (2.8's `agentSessionService`): a Test, which starts it in isolation and opens a
//! session without a prompt; and a session on a project, which starts it in the project's isolated copy
//! (or the project, for Direct), its persona told, the project's skills in its private home, and runs turns.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::LocalAgents;
use super::config::{TestResult, record_test, remember_options};
use super::launch::{Launch, SignIn, Where, launch_options};
use super::profiles::{Profile, policy};
use super::signin::{Outcome, TestEnd, Turn, sign_in_needed, test_result, turn_outcome};
use crate::acp::{
    self, AcpClient, AcpError, AcpEvent, Connection, Context, Opened, Persona, RpcError,
    SessionClient, SessionOptions, client_capabilities, context_blocks, persona_text, prompt_text,
};
use crate::sandbox::{AgentChild, FileHelper, spawn_agent_process};
use crate::skills::{ActiveSkill, agent_skill_folders, sync_agent_skills};
use crate::workspace::{self, Change, Mode, Run, WorkspaceError, agent_hidden, safe_join};

const SHORT: Duration = Duration::from_secs(30);

/// Answers a Test's agent: no prompt is sent, so it should ask for nothing; anything it asks is refused.
struct Refuse;

impl AcpClient for Refuse {
    fn request(&self, method: String, _: Value) -> BoxFuture<'static, Result<Value, RpcError>> {
        Box::pin(async move {
            Err(RpcError::refused(format!(
                "{method} isn’t available in a Test."
            )))
        })
    }

    fn notify(&self, _: &str, _: Value) {}
}

/// A Test's exchange over an open connection: `initialize`, the profile's sign-in, `session/new` in an empty
/// folder. How it ended, the sign-in methods offered, and the session's menus.
pub async fn test_over(
    connection: &Connection,
    cwd: &Path,
    auth_method: Option<&str>,
    air: &[String],
    limit: Duration,
) -> (TestEnd, Value, Value) {
    let hello = json!({ "protocolVersion": 1, "clientCapabilities": client_capabilities(air), "clientInfo": { "name": "spectrum", "title": "Spectrum", "version": env!("CARGO_PKG_VERSION") } });
    let initial = match connection
        .request("initialize", hello, limit, "timeout")
        .await
    {
        Ok(v) => v,
        Err(e) => return (TestEnd::Error(e), Value::Null, Value::Null),
    };
    let methods = initial["authMethods"].clone();
    if initial["protocolVersion"] != 1 {
        return (
            TestEnd::Protocol(initial["protocolVersion"].clone()),
            methods,
            initial,
        );
    }
    if let Some(method) = auth_method
        && let Err(e) = connection
            .request(
                "authenticate",
                json!({ "methodId": method }),
                limit,
                "timeout",
            )
            .await
    {
        return (TestEnd::Error(e), methods, initial);
    }
    match connection
        .request(
            "session/new",
            json!({ "cwd": cwd, "mcpServers": [] }),
            limit,
            "timeout",
        )
        .await
    {
        Ok(session) => (
            TestEnd::Session(session["sessionId"].as_str().map(str::to_owned)),
            methods,
            json!({ "initial": initial, "session": session }),
        ),
        Err(e) => (TestEnd::Error(e), methods, initial),
    }
}

/// Tests run one at a time across all agents, and a session of the same agent waits its Test out.
static TESTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn stderr_tail(child: &mut AgentChild) -> Arc<Mutex<String>> {
    let tail = Arc::new(Mutex::new(String::new()));
    if let Some(mut err) = child.stderr.take() {
        let kept = tail.clone();
        tokio::spawn(async move {
            use tokio::io::AsyncReadExt as _;
            let mut buf = [0u8; 4096];
            while let Ok(n) = err.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                let mut t = kept.lock();
                t.push_str(&String::from_utf8_lossy(&buf[..n]));
                let over = t.len().saturating_sub(12_000);
                if over > 0 {
                    let cut = t.ceil_char_boundary(over);
                    t.drain(..cut);
                }
            }
        });
    }
    tail
}

fn refused(message: impl Into<String>) -> String {
    message.into()
}

impl LocalAgents {
    /// Starts the agent exactly as a session would, in an empty folder of its private home, and asks for a
    /// session without a prompt, so no model is called. Stores what happened for the program found now.
    pub async fn test(&self, id: &str) -> Result<TestResult, String> {
        let profile = super::profiles::profile(id).ok_or("Unknown agent.")?;
        if let Some(why) = profile.unavailable() {
            return Err(why.into());
        }
        if super::adapter::changing(id) {
            return Err(format!(
                "{} is in use. Try again when it finishes.",
                profile.name
            ));
        }
        if !self.isolated() {
            return Err(refused(ISOLATION));
        }
        let _turn = TESTS.lock().await;
        let home = self.home(id).map_err(|e| e.to_string())?;
        let workspace = home
            .join("tmp")
            .join(format!("spectrum-test-{}", workspace::unique_id()));
        std::fs::create_dir_all(&workspace).map_err(|e| e.to_string())?;
        let result = self.run_test(profile, &workspace, &home).await;
        let _ = std::fs::remove_dir_all(&workspace);
        result
    }

    async fn run_test(
        &self,
        profile: &'static Profile,
        workspace: &Path,
        home: &Path,
    ) -> Result<TestResult, String> {
        let saved = self.saved(profile.id);
        let key = self.key(profile.id);
        let launch = launch_options(
            profile,
            &saved,
            self.at(
                workspace.to_path_buf(),
                home.to_path_buf(),
                Vec::new(),
                key.clone(),
                None,
            ),
        )
        .map_err(|e| e.to_string())?;
        let mut child = spawn_agent_process(launch.spawn.clone())
            .await
            .map_err(|e| e.to_string())?;
        let tail = stderr_tail(&mut child);
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("The agent couldn’t be started.".into());
        };
        let connection = Connection::open(stdout, stdin, Arc::new(Refuse));
        let exchange = test_over(
            &connection,
            workspace,
            launch.auth_method.as_deref(),
            &launch.air,
            SHORT,
        );
        let (end, methods, info) = tokio::select! {
            got = exchange => got,
            _ = child.wait() => (TestEnd::Exited(tail.lock().clone()), Value::Null, Value::Null),
        };
        // a connection that broke as the agent stopped is its stopping
        let end = match end {
            TestEnd::Error(AcpError::Disconnected) => TestEnd::Exited(tail.lock().clone()),
            other => other,
        };
        connection.close();
        child.kill();
        let mut result = test_result(&end, &methods, launch.sign_in, &launch.secrets);
        let version = info["initial"]["agentInfo"]["version"]
            .as_str()
            .or_else(|| info["agentInfo"]["version"].as_str());
        result.version = version.map(str::to_owned);
        result.program = Some(launch.program.clone());
        if result.ok {
            let session = &info["session"];
            let _ = remember_options(
                &self.data_dir,
                profile.id,
                &session["configOptions"],
                &session["modes"],
            );
        }
        record_test(
            &self.data_dir,
            profile.id,
            result.clone(),
            Some((&launch.setup, key.as_deref())),
            false,
        )
        .map_err(|e| e.to_string())?;
        Ok(result)
    }

    fn at(
        &self,
        workspace: PathBuf,
        home: PathBuf,
        forbidden: Vec<PathBuf>,
        key: Option<String>,
        on_refused: Option<crate::network::RefusedHook>,
    ) -> Where<'_> {
        Where {
            places: &self.places,
            data_dir: &self.data_dir,
            workspace,
            home,
            forbidden,
            key,
            windows_worker: self.windows_worker.clone(),
            on_refused,
        }
    }

    /// Starts a session: the project's copy (instruction files the user hasn't allowed left out), the active
    /// skills copied into the agent's private home, the agent started in isolation with its network rule, and
    /// a session opened with the persona and the choices made before it started.
    pub async fn start(&self, start: Start) -> Result<LocalSession, String> {
        let profile = super::profiles::profile(&start.agent_id).ok_or("Unknown agent.")?;
        let policy = policy(self.places.platform());
        if let Some(why) = policy.unavailable(profile) {
            return Err(why.into());
        }
        if !self.isolated() {
            return Err(refused(ISOLATION));
        }
        // a Direct choice where Direct isn't offered (Windows) works on a copy instead, with a quiet note
        let fell_back = start.mode == Mode::Direct && !policy.direct;
        let mode = if fell_back {
            Mode::Isolated
        } else {
            start.mode
        };
        // they share the private home: a session waits for that agent's Test, which is short
        drop(TESTS.lock().await);
        if super::adapter::changing(profile.id) {
            return Err(format!(
                "{}’s adapter is being changed. Try again when it finishes.",
                profile.name
            ));
        }
        let (root, dir, withheld) = (
            start.root.clone(),
            start.run_dir.clone(),
            start.withheld.clone(),
        );
        let initialised = tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(&dir)?;
            workspace::initialise(&root, &dir, mode, |files| withheld(files))
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
        let run = Run {
            root: start.root.clone(),
            dir: start.run_dir.clone(),
            mode,
            workspace: initialised.workspace,
            withheld: initialised.withheld,
            busy: false,
        };
        let home = self.home(profile.id).map_err(|e| e.to_string())?;
        let (events, inbox) = mpsc::unbounded_channel();
        let mut session = LocalSession {
            agents: self.clone(),
            profile,
            run,
            home,
            skills: start.skills,
            persona: start.persona,
            preset: start.preset,
            events,
            updates: Arc::new(Mutex::new(Vec::new())),
            live: None,
            remote_id: None,
            opened_new: false,
            fresh: false,
            notes: Vec::new(),
            seen: HashSet::new(),
            told_loopback: false,
            told_unreached: false,
            told_unconfined: false,
            last: Value::Null,
            inbox: Some(inbox),
            control: Control::default(),
        };
        if fell_back {
            session.notes_notice(super::words::DIRECT_FELL_BACK);
        }
        session.connect(false).await?;
        Ok(session)
    }
}

const ISOLATION: &str = "Native agent isolation is unavailable. Install or repair the Windows isolation worker before starting an agent.";

/// The persona as the first message of a new agent session says it, for an agent that takes no system prompt
/// of its own (one that does was told it as the session opened); `None` otherwise (AG45).
pub fn persona_in_message(
    persona: Option<&Persona>,
    opened_new: bool,
    capabilities: &Value,
) -> Option<String> {
    let system = &capabilities["sessionCapabilities"]["systemPrompt"];
    let takes_system = system.as_bool() == Some(true) || system.is_object();
    persona
        .filter(|_| opened_new && !takes_system)
        .map(persona_text)
}

/// The instruction files an isolated copy leaves out, from the project's files.
pub type Withheld = Arc<dyn Fn(&workspace::Files) -> Vec<String> + Send + Sync>;

/// The ACP `mcpServers` entry for Spectrum's tools server.
fn tools_entry(
    tools: &Path,
    workspace: &Path,
    state: &Path,
    home: &Path,
    data_dir: &Path,
    gate: Vec<(String, String)>,
) -> Vec<Value> {
    let mut env = vec![
        ("HOME".to_owned(), home.display().to_string()),
        ("TMPDIR".to_owned(), home.join("tmp").display().to_string()),
        (
            "PATH".to_owned(),
            std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into()),
        ),
        (
            "SPECTRUM_DATA_DIR".to_owned(),
            data_dir.display().to_string(),
        ),
    ];
    env.extend(gate);
    vec![json!({
        "name": "spectrum",
        "command": tools,
        "args": ["--root", workspace, "--state", state],
        "env": env.into_iter().map(|(name, value)| json!({ "name": name, "value": value })).collect::<Vec<_>>(),
    })]
}

/// What a session starts with.
pub struct Start {
    pub agent_id: String,
    /// The project.
    pub root: PathBuf,
    /// The session's own folder (`DATA_DIR/agents/runs/<id>`).
    pub run_dir: PathBuf,
    pub mode: Mode,
    pub persona: Option<Persona>,
    /// Choices made in the session bar before it started (`configId` or `__mode` → value).
    pub preset: BTreeMap<String, String>,
    /// The project's active skills, copied into the agent's private home.
    pub skills: Vec<ActiveSkill>,
    /// The instruction files the user hasn't allowed (`Instructions::withheld`).
    pub withheld: Withheld,
}

/// The agent process and its connection, kept between turns.
struct Live {
    child: AgentChild,
    connection: Arc<Connection>,
    client: SessionClient,
    opened: Opened,
    launch: Launch,
}

/// A session on a project.
#[allow(clippy::struct_excessive_bools)]
pub struct LocalSession {
    agents: LocalAgents,
    pub profile: &'static Profile,
    pub run: Run,
    home: PathBuf,
    skills: Vec<ActiveSkill>,
    persona: Option<Persona>,
    preset: BTreeMap<String, String>,
    events: mpsc::UnboundedSender<AcpEvent>,
    /// This turn's `session/update`s, for its outcome.
    updates: Arc<Mutex<Vec<Value>>>,
    live: Option<Live>,
    remote_id: Option<String>,
    opened_new: bool,
    fresh: bool,
    /// What the agent hears on its next turn ("Since your last turn").
    pub notes: Vec<String>,
    seen: HashSet<(String, Option<String>)>,
    told_loopback: bool,
    told_unreached: bool,
    told_unconfined: bool,
    /// The session's menus as last reported: `{ configOptions, modes }`.
    last: Value,
    inbox: Option<mpsc::UnboundedReceiver<AcpEvent>>,
    control: Control,
}

/// Stops the turn and answers what the agent waits on, from another task while a turn runs; it follows the
/// session's agent across a restart.
#[derive(Clone, Default)]
pub struct Control(Arc<Mutex<Option<Handle>>>);

/// The running agent's connection, client and session id.
type Handle = (Arc<Connection>, SessionClient, String);

impl Control {
    pub fn stop(&self) {
        if let Some((connection, _, remote_id)) = self.0.lock().as_ref() {
            acp::cancel(connection, remote_id);
        }
    }

    /// Cuts the running agent off, for one that didn't end its turn on [`Self::stop`]: the turn fails and
    /// the session ends its process. Nothing when no agent runs.
    pub fn close(&self) {
        if let Some((connection, ..)) = self.0.lock().as_ref() {
            connection.close();
        }
    }

    /// Answers a permission, a form or a plan the agent waits on.
    pub fn answer(&self, request_id: &str, answer: &Value) -> Result<(), String> {
        let client = self
            .0
            .lock()
            .as_ref()
            .map(|(_, client, _)| client.clone())
            .ok_or("The agent isn’t running.")?;
        client.answer(request_id, answer)
    }
}

/// A turn's request.
#[derive(Debug, Clone, Default)]
pub struct Prompt {
    pub task: String,
    pub context: Context,
    /// The persona chosen now; another than the session's starts a new agent session told the history.
    pub persona: Option<Persona>,
    /// The conversation so far, for a session that had to start anew.
    pub earlier: Option<String>,
}

/// How a turn ended, and the changes to review.
#[derive(Debug, Clone)]
pub struct TurnEnd {
    pub outcome: Outcome,
    /// The user's words for it (a sign-in, a failure).
    pub words: Option<String>,
    pub changes: Vec<Change>,
    pub usage: Value,
}

/// Writes the user's file into the agent's copy between turns, refusing a link the agent may have left.
// ponytail: checked then written, not atomic against a process the agent left running between turns; write
// through the file helper inside isolation if that ever matters
fn write_draft(workspace: &Path, rel: &str, bytes: Option<&[u8]>) -> Result<(), WorkspaceError> {
    if agent_hidden(rel) {
        return Ok(());
    }
    let target = safe_join(workspace, rel)?;
    let link = std::fs::symlink_metadata(&target).is_ok_and(|m| m.file_type().is_symlink());
    let real_ws = std::fs::canonicalize(workspace)?;
    let parent_ok = target
        .parent()
        .and_then(|p| std::fs::canonicalize(p).ok())
        .is_none_or(|p| p.starts_with(&real_ws));
    if link || !parent_ok {
        return Err(WorkspaceError::Refused(format!(
            "The agent left a link at {rel}, so its copy wasn’t brought up to date."
        )));
    }
    match bytes {
        None => match std::fs::remove_file(&target) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        },
        Some(bytes) => {
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)?;
            }
            spectrum_core::write_atomic(&target, bytes)
                .map_err(|e| WorkspaceError::Refused(e.to_string()))
        }
    }
}

impl LocalSession {
    /// The transcript's events: taken once.
    pub fn take_events(&mut self) -> Option<mpsc::UnboundedReceiver<AcpEvent>> {
        self.inbox.take()
    }

    /// How it works on the project: Isolated where Direct was chosen but isn't offered (AG53).
    pub const fn mode(&self) -> Mode {
        self.run.mode
    }

    /// The session's menus: `{ configOptions, modes }`.
    pub fn menus(&self) -> &Value {
        &self.last
    }

    /// Stop and answer from another task.
    pub fn control(&self) -> Control {
        self.control.clone()
    }

    /// Answers a permission, a form or a plan the agent waits on.
    pub fn answer(&self, request_id: &str, answer: &Value) -> Result<(), String> {
        self.live
            .as_ref()
            .ok_or("The agent isn’t running.")?
            .client
            .answer(request_id, answer)
    }

    fn disconnect(&mut self) {
        *self.control.0.lock() = None;
        if let Some(mut live) = self.live.take() {
            live.client.end_turn("The session ended.");
            live.connection.close();
            live.child.kill();
        }
    }

    /// Ends the session's agent; the session stays, and its next turn starts the agent again and goes on
    /// with the same session where the agent can (the keep-alive's end, AG34).
    pub fn stop(&mut self) {
        self.disconnect();
    }

    /// Whether the agent is connected now.
    pub fn is_connected(&self) -> bool {
        self.live
            .as_ref()
            .is_some_and(|l| !l.connection.is_closed())
    }

    /// A change the user applied (`bytes`: the file as written) or rejected (`bytes`: the project's file as it
    /// is; `None`: no file) becomes the copy's base, so the agent goes on from there and the change shows no more
    /// (AG34).
    pub async fn settle(&self, rel: &str, bytes: Option<Vec<u8>>) -> Result<(), String> {
        if self.run.mode != Mode::Isolated {
            return Ok(());
        }
        let (run, rel) = (self.run.clone(), rel.to_owned());
        tokio::task::spawn_blocking(move || {
            let ws = run.workspace.clone();
            workspace::rebase_change(
                &run,
                &rel,
                bytes.as_deref(),
                &mut |r, b| write_draft(&ws, r, b),
                None,
            )
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
    }

    fn sign_in(&self, refused: Option<SignIn>, program: &str) -> String {
        let has_model_menu = self.last["configOptions"]
            .as_array()
            .is_some_and(|o| o.iter().any(|o| o["category"] == "model"));
        let saved = self.agents.saved(self.profile.id);
        let credentials =
            self.agents.key(self.profile.id).is_some() || saved.login_copied.is_some();
        if !(has_model_menu && credentials) {
            let _ = record_test(
                &self.agents.data_dir,
                self.profile.id,
                TestResult {
                    code: "sign-in".into(),
                    refused: refused.map(|s| s.as_str().to_owned()),
                    program: Some(program.to_owned()),
                    ..TestResult::default()
                },
                None,
                true,
            );
        }
        sign_in_needed(self.profile, refused, has_model_menu, credentials)
    }

    /// Shows a refused host as a card in the transcript.
    fn refused_hook(&self) -> crate::network::RefusedHook {
        let notices = self.events.clone();
        let asked: Arc<Mutex<HashSet<String>>> = Arc::default();
        Arc::new(move |host: &str| {
            let mut seen = asked.lock();
            // ponytail: 20 hosts a session are shown; more are refused unseen, so the agent can't bury the
            // conversation in cards
            if seen.len() < 20 && seen.insert(host.to_owned()) {
                let _ = notices.send(AcpEvent::Notice(json!({ "refusedHost": host })));
            }
        })
    }

    /// What a session hears once as its agent first starts: its own server's port, its normal access.
    fn tell_at_start(&mut self, launch: &Launch) {
        if let Some(server) = launch.loopback.filter(|_| !self.told_loopback) {
            self.told_loopback = true;
            let _ = self.events.send(AcpEvent::Notice(json!({ "message": format!("{}’s own {server} may use a port on this computer (Settings › Agents › Network).", self.profile.name) })));
        }
        if launch.unconfined && !self.told_unconfined {
            self.told_unconfined = true;
            self.notes_notice(super::words::UNCONFINED);
        }
    }

    /// Spectrum's tools server (`spectrum-tools`, AG38), which the agent starts inside its own isolation:
    /// macOS only, as 2.8 had it. Its state folder is in the agent's private home; its environment names the
    /// home, Spectrum's data folder and the agent's gate.
    fn tools_server(&self, child: &AgentChild) -> Vec<Value> {
        let Some(tools) = self
            .agents
            .tools
            .clone()
            .filter(|_| policy(self.agents.places.platform()).tools)
        else {
            return Vec::new();
        };
        let run = self
            .run
            .dir
            .file_name()
            .map_or_else(|| "run".into(), |n| n.to_string_lossy().into_owned());
        let state = self.home.join("spectrum-tools").join(run);
        if let Err(e) = std::fs::create_dir_all(&state)
            .and_then(|()| std::fs::create_dir_all(self.home.join("tmp")))
        {
            let _ = self.events.send(AcpEvent::Notice(json!({ "message": format!("Spectrum’s tools aren’t available to the agent this turn: {e}") })));
            return Vec::new();
        }
        tools_entry(
            &tools,
            &self.run.workspace,
            &state,
            &self.home,
            &self.agents.data_dir,
            child.gate_env(),
        )
    }

    async fn connect(&mut self, force_new: bool) -> Result<(), String> {
        self.disconnect();
        let home = self.home.clone();
        let skills = self.skills.clone();
        let id = self.profile.id;
        let copied = tokio::task::spawn_blocking(move || {
            sync_agent_skills(&home, &skills, &agent_skill_folders(id), false)
        })
        .await
        .map_err(|e| e.to_string())?;
        if let Err(e) = copied {
            let _ = self.events.send(AcpEvent::Notice(json!({ "message": format!("The project’s skills weren’t copied for the agent: {e}") })));
        }
        let saved = self.agents.saved(id);
        let key = self.agents.key(id);
        let forbidden = if self.run.mode == Mode::Isolated {
            vec![self.run.root.clone()]
        } else {
            Vec::new()
        };
        let on_refused = self.refused_hook();
        let launch = launch_options(
            self.profile,
            &saved,
            self.agents.at(
                self.run.workspace.clone(),
                self.home.clone(),
                forbidden,
                key,
                Some(on_refused),
            ),
        )
        .map_err(|e| e.to_string())?;
        self.tell_at_start(&launch);
        let mut child = spawn_agent_process(launch.spawn.clone())
            .await
            .map_err(|e| e.to_string())?;
        let _tail = stderr_tail(&mut child);
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("The agent couldn’t be started.".into());
        };
        // the transcript, and this turn's updates kept for its outcome
        let (tx, mut rx) = mpsc::unbounded_channel::<AcpEvent>();
        let (out, updates) = (self.events.clone(), self.updates.clone());
        tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                if let AcpEvent::Update(u) = &event {
                    updates.lock().push(u.clone());
                }
                if out.send(event).is_err() {
                    break;
                }
            }
        });
        let files = Arc::new(FileHelper {
            tools: self.agents.tools.clone().unwrap_or_default(),
            session: launch.spawn.clone(),
        });
        let client =
            SessionClient::new(self.run.workspace.clone(), files, launch.spawn.clone(), tx);
        let connection = Connection::open(stdout, stdin, Arc::new(client.clone()));
        let options = SessionOptions {
            cwd: self.run.workspace.clone(),
            mcp_servers: self.tools_server(&child),
            auth_method: launch.auth_method.clone(),
            remote_id: self.remote_id.clone(),
            force_new,
            persona: self.persona.clone(),
            air: launch.air.clone(),
            preset: std::mem::take(&mut self.preset),
        };
        let opened = match acp::open_session(&connection, &client, &options).await {
            Ok(opened) => opened,
            Err(e) => {
                connection.close();
                child.kill();
                return Err(if e.code() == Some(acp::AUTH_REQUIRED) {
                    self.sign_in(launch.sign_in, &launch.program)
                } else {
                    e.to_string()
                });
            }
        };
        let version = opened.agent_info["version"].as_str().map(str::to_owned);
        let _ = record_test(
            &self.agents.data_dir,
            id,
            TestResult {
                ok: true,
                code: "ready".into(),
                version,
                program: Some(launch.program.clone()),
                ..TestResult::default()
            },
            Some((&launch.setup, self.agents.key(id).as_deref())),
            true,
        );
        let _ = remember_options(
            &self.agents.data_dir,
            id,
            &opened.config_options,
            &opened.modes,
        );
        self.last = json!({ "configOptions": opened.config_options, "modes": opened.modes });
        self.opened_new = !opened.loaded;
        self.fresh = opened.fresh;
        self.remote_id = Some(opened.remote_id.clone());
        *self.control.0.lock() =
            Some((connection.clone(), client.clone(), opened.remote_id.clone()));
        self.live = Some(Live {
            child,
            connection,
            client,
            opened,
            launch,
        });
        Ok(())
    }

    /// Runs a turn. A persona other than the session's starts a new agent session told the history (AG45):
    /// in the agent's own system prompt where it takes one, else in the first message.
    pub async fn prompt(&mut self, prompt: Prompt) -> TurnEnd {
        let mut force_new = false;
        if prompt.persona != self.persona {
            self.persona.clone_from(&prompt.persona);
            force_new = true;
        }
        if self.run.mode == Mode::Isolated {
            let run = self.run.clone();
            let refreshed = tokio::task::spawn_blocking(move || {
                let ws = run.workspace.clone();
                let withheld = run.withheld.clone();
                workspace::refresh_draft(
                    &run,
                    &mut |rel, bytes| write_draft(&ws, rel, bytes),
                    |_| withheld,
                )
            })
            .await;
            if let Ok(Err(e)) = refreshed {
                self.notes_notice(&format!(
                    "The agent’s copy wasn’t brought up to date with your project: {e}"
                ));
            }
        }
        let alive = self
            .live
            .as_ref()
            .is_some_and(|l| !l.connection.is_closed());
        if (force_new || !alive)
            && let Err(words) = self.connect(force_new).await
        {
            return TurnEnd {
                outcome: Outcome::Failed(Some(words.clone())),
                words: Some(words),
                changes: Vec::new(),
                usage: Value::Null,
            };
        }
        let Some(live) = self.live.as_ref() else {
            return TurnEnd {
                outcome: Outcome::Failed(None),
                words: Some("The agent isn’t running.".into()),
                changes: Vec::new(),
                usage: Value::Null,
            };
        };
        let persona = persona_in_message(
            self.persona.as_ref(),
            self.opened_new,
            &live.opened.capabilities,
        );
        let earlier = prompt.earlier.as_deref().filter(|_| self.fresh);
        let text = prompt_text(
            persona.as_deref(),
            self.opened_new,
            &self.notes,
            earlier,
            &prompt.task,
        );
        let (mut blocks, notice) = context_blocks(
            &live.opened.capabilities,
            &self.run.workspace,
            &prompt.context,
        );
        if let Some(n) = notice {
            let _ = self.events.send(AcpEvent::Notice(json!({ "message": n })));
        }
        blocks.insert(0, json!({ "type": "text", "text": text }));
        self.updates.lock().clear();
        let connection = live.connection.clone();
        let remote = live.opened.remote_id.clone();
        let sign_in = live.launch.sign_in;
        let program = live.launch.program.clone();
        let listed = live.launch.listed;
        let result = acp::prompt(&connection, &remote, blocks).await;
        let cancelled = matches!(&result, Ok(r) if r["stopReason"] == "cancelled");
        if result.is_ok() {
            self.notes.clear();
            self.opened_new = false;
            self.fresh = false;
        } else {
            self.disconnect();
        }
        let changes = self.take_changes().await;
        let fresh_change = changes
            .iter()
            .any(|c| !self.seen.contains(&(c.path.clone(), c.after_hash.clone())));
        self.seen = changes
            .iter()
            .map(|c| (c.path.clone(), c.after_hash.clone()))
            .collect();
        let updates = self.updates.lock().clone();
        let outcome = turn_outcome(&Turn {
            profile: self.profile,
            result: result.as_ref(),
            cancelled,
            changed: fresh_change,
            updates: &updates,
            sign_in,
        });
        let words = match &outcome {
            Outcome::SignIn => Some(self.sign_in(sign_in, &program)),
            Outcome::Completed(w) | Outcome::Failed(w) => w.clone(),
            Outcome::Interrupted(w) => Some(w.clone()),
        };
        self.tell_unreached(listed && result.is_ok());
        TurnEnd {
            outcome,
            words,
            changes,
            usage: result.map_or(Value::Null, |r| r["usage"].clone()),
        }
    }

    /// Held to its list, an agent that works asks the gate for its model at least: told once if it didn't.
    fn tell_unreached(&mut self, listed_and_ok: bool) {
        let unreached =
            listed_and_ok && self.live.as_ref().and_then(|l| l.child.gate_asked()) == Some(0);
        if unreached && !self.told_unreached {
            self.told_unreached = true;
            let _ = self.events.send(AcpEvent::Notice(json!({ "message": format!("{} is held to its list of hosts and asked for none of them in this task. If it could not reach its model, it may not work through the list: choose Any host for it in Settings › Agents.", self.profile.name) })));
        }
    }

    fn notes_notice(&self, message: &str) {
        let _ = self
            .events
            .send(AcpEvent::Notice(json!({ "message": message })));
    }

    /// The changes to review: the copy's files against the baseline (an Isolated session).
    async fn take_changes(&self) -> Vec<Change> {
        if self.run.mode != Mode::Isolated {
            return Vec::new();
        }
        let run = self.run.clone();
        let taken = tokio::task::spawn_blocking(move || {
            workspace::capture_proposal(&run)?;
            workspace::changes(&run)
        })
        .await;
        match taken {
            Ok(Ok(changes)) => changes,
            Ok(Err(e)) => {
                self.notes_notice(&format!(
                    "Spectrum couldn’t take the agent’s changes for review: {e}"
                ));
                Vec::new()
            }
            Err(_) => Vec::new(),
        }
    }

    /// Changes one of the agent's menus (its model, effort or mode), which sticks for the session and is
    /// remembered for the next: `{ configOptions, modes }` as they now are.
    pub async fn set_option(&mut self, config_id: &str, value: &str) -> Result<Value, String> {
        let alive = self
            .live
            .as_ref()
            .is_some_and(|l| !l.connection.is_closed());
        if !alive {
            self.connect(false).await?;
        }
        let live = self.live.as_ref().ok_or("The agent isn’t running.")?;
        let result = acp::set_option(&live.connection, &live.opened.remote_id, config_id, value)
            .await
            .map_err(|e| e.to_string())?;
        // an agent that took the change without repeating its menus still made it
        let mut shown = self.last.clone();
        if config_id == "__mode" {
            if shown["modes"].is_object() {
                shown["modes"]["currentModeId"] = json!(value);
            }
        } else if let Some(all) = shown["configOptions"].as_array_mut() {
            for o in all.iter_mut().filter(|o| o["id"] == config_id) {
                o["currentValue"] = json!(value);
            }
        }
        if result["configOptions"].is_array() {
            shown["configOptions"] = result["configOptions"].clone();
        }
        self.last = shown.clone();
        let _ = remember_options(
            &self.agents.data_dir,
            self.profile.id,
            &shown["configOptions"],
            &shown["modes"],
        );
        Ok(shown)
    }
}

impl Drop for LocalSession {
    fn drop(&mut self) {
        self.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tools_server_is_named_with_its_copy_state_home_and_gate() {
        let entry = tools_entry(
            Path::new("/app/spectrum-tools"),
            Path::new("/runs/r1/work"),
            Path::new("/home/a/spectrum-tools/r1"),
            Path::new("/home/a"),
            Path::new("/data"),
            vec![("HTTPS_PROXY".into(), "http://127.0.0.1:9".into())],
        );
        let e = &entry[0];
        assert_eq!(e["name"], "spectrum");
        assert_eq!(e["command"], "/app/spectrum-tools");
        assert_eq!(
            e["args"],
            json!([
                "--root",
                "/runs/r1/work",
                "--state",
                "/home/a/spectrum-tools/r1"
            ])
        );
        let env = e["env"].as_array().cloned().unwrap_or_default();
        // joined as the code joins it: `\tmp` on Windows
        let tmp = Path::new("/home/a").join("tmp").display().to_string();
        for (name, value) in [
            ("HOME", "/home/a"),
            ("TMPDIR", tmp.as_str()),
            ("SPECTRUM_DATA_DIR", "/data"),
            ("HTTPS_PROXY", "http://127.0.0.1:9"),
        ] {
            assert!(
                env.contains(&json!({ "name": name, "value": value })),
                "{name}"
            );
        }
    }
}
