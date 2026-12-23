//! The user's own MCP servers, for the Spectrum agent (2.8's `mcpServers.js`), and Spectrum's own tools server
//! for local agents ([`server`]).
//!
//! A server is a program the user typed (stdio) or an address (Streamable HTTP), added off and started only
//! when the user checks it in Settings › Agents or a turn of the agent needs it while it is on. A program runs
//! inside the agents' isolation (its own home and an empty folder, never the project) and reaches only the
//! hosts the user listed for it, through the gate, or any public HTTPS host when the user chose that. It is
//! stopped after a few minutes unused. Its tools reach the model as `server__tool`, their answers marked as
//! material; a tool the server does not mark read-only asks the user first. The list of tools is pinned when
//! the user checks it: a server whose tools change gives none until it is checked again. Its environment
//! variables (an API key) are kept where the API keys are, given to its process alone and hidden from what it
//! says; changing one switches it off until it is checked again.

mod config;
mod outside;
mod server;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use rmcp::model::{CallToolRequestParams, ClientCapabilities, ClientConfig, Implementation, Tool};
use rmcp::service::RunningService;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use crate::agent::ExtraTool;
use crate::agents::WINDOWS_WORKER;
use crate::agents::discover::Places;
use crate::agents::launch::is_node;
use crate::network::{GateOptions, host_allowed};
use crate::sandbox::{AgentChild, SpawnOptions, WindowsTier, spawn_agent_process};

pub use config::{McpServer, NewServer, VariableStore, port_refused, variable_refused};
pub use outside::{ContextFn, OUTSIDE_TOOLS, Offer, OutsideTools};
pub use server::{ToolsServer, serve_main};

const IDLE: Duration = Duration::from_mins(5);
const CALL: Duration = Duration::from_secs(60);
const START: Duration = Duration::from_secs(30);

/// Why a server could not be changed, checked or used. `Display` is what the user reads.
#[derive(Debug, thiserror::Error)]
pub enum McpError {
    /// What the user gave is not right.
    #[error("{0}")]
    Invalid(String),
    #[error("No such server.")]
    NotFound,
    /// The server failed. `refused`: the hosts it asked for that the gate refused, which Settings offers to
    /// allow; `details`: the program's own words.
    #[error("{message}")]
    Failed {
        message: String,
        refused: Vec<String>,
        details: String,
    },
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

/// A tool as Check shows it to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolInfo {
    pub name: String,
    pub description: String,
    pub read_only: bool,
}

type Client = RunningService<RoleClient, ClientConfig>;

fn client_info() -> ClientConfig {
    ClientConfig::new(
        ClientCapabilities::default(),
        Implementation::new("spectrum", env!("CARGO_PKG_VERSION")),
    )
}

/// The client of the servers reached by URL: rmcp's own settings, through the proxy in use (FR3).
static URL_CLIENT: spectrum_core::net::SharedClient = spectrum_core::net::SharedClient::new(|b| {
    b.pool_max_idle_per_host(0)
        .redirect(same_origin_redirects())
});

/// rmcp's default: only a same-origin 307 or 308 is followed (each keeps the method and body, and no
/// session id or header goes to another host), at most 10.
pub(crate) fn same_origin_redirects() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        let keeps_body = matches!(
            attempt.status(),
            reqwest::StatusCode::TEMPORARY_REDIRECT | reqwest::StatusCode::PERMANENT_REDIRECT
        );
        let same_origin = attempt
            .previous()
            .first()
            .is_some_and(|first| first.origin() == attempt.url().origin());
        if !keeps_body || !same_origin {
            attempt.stop()
        } else if attempt.previous().len() > 10 {
            attempt.error("more than 10 redirects")
        } else {
            attempt.follow()
        }
    })
}

/// What a server's process said and was refused, for the words of a failure.
#[derive(Default)]
struct Said {
    /// Its variables' values, hidden from what it says.
    secrets: Vec<String>,
    /// The hosts the gate refused this process: what a failure names first.
    asked: Arc<Mutex<Vec<String>>>,
    stderr: Arc<Mutex<String>>,
}

/// A server that is running.
struct Running {
    client: Client,
    /// The program, for a stdio server; ending it ends everything it started.
    child: Mutex<Option<AgentChild>>,
    said: Said,
    /// Counts its uses, so only a server unused since is stopped.
    uses: Mutex<u64>,
}

/// What a value under 6 characters would blank is ordinary words, so those are left in what a server says.
fn hide(text: &str, values: &[String]) -> String {
    values
        .iter()
        .filter(|v| v.chars().count() >= 6)
        .fold(text.to_owned(), |t, v| t.replace(v.as_str(), "[hidden]"))
}

fn read_only(tool: &Tool) -> bool {
    tool.annotations.as_ref().and_then(|a| a.read_only_hint) == Some(true)
}

/// What pins a server's tools: their names, descriptions, inputs and annotations.
fn hash_of(tools: &[Tool]) -> String {
    let listed: Vec<Value> = tools
        .iter()
        .map(|t| json!({ "name": t.name, "description": t.description, "inputSchema": *t.input_schema, "annotations": t.annotations }))
        .collect();
    crate::workspace::file_hash(
        Sha256::digest(Value::Array(listed).to_string().as_bytes()).as_slice(),
    )
}

/// The user's MCP servers on this computer.
pub struct McpServers {
    data_dir: PathBuf,
    variables: Arc<dyn VariableStore>,
    /// Windows: `spectrum-win-sandbox.exe`. Without it no stdio server starts.
    windows_worker: Option<PathBuf>,
    running: tokio::sync::Mutex<HashMap<String, Arc<Running>>>,
    /// name → the hosts it asked for and was refused, since Spectrum started.
    refused: Arc<Mutex<HashMap<String, Vec<String>>>>,
}

impl McpServers {
    /// `data_dir`: Spectrum's data folder, where `mcp-servers.json` is and each server's home is made.
    pub fn new(data_dir: PathBuf, variables: Arc<dyn VariableStore>) -> Arc<Self> {
        Arc::new(Self {
            data_dir,
            variables,
            windows_worker: Places::system().beside(WINDOWS_WORKER),
            running: tokio::sync::Mutex::new(HashMap::new()),
            refused: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    fn file(&self) -> PathBuf {
        self.data_dir.join("mcp-servers.json")
    }

    /// The servers, as they are used: hosts cleaned, variables and ports checked as they are read, so one saved
    /// by hand, or Spectrum's own since, is never used.
    pub fn list(&self) -> Vec<McpServer> {
        config::read(&self.file(), &spectrum_core::net::own_ports())
    }

    fn find(&self, name: &str) -> Result<(Vec<McpServer>, usize), McpError> {
        let servers = self.list();
        let at = servers
            .iter()
            .position(|s| s.name == name)
            .ok_or(McpError::NotFound)?;
        Ok((servers, at))
    }

    fn save(&self, servers: &[McpServer]) -> Result<(), McpError> {
        Ok(config::write(&self.file(), servers)?)
    }

    /// Adds a server, off.
    pub fn add(&self, new: NewServer) -> Result<(), McpError> {
        let mut servers = self.list();
        let server = new.checked().map_err(McpError::Invalid)?;
        if servers.iter().any(|s| s.name == server.name) {
            return Err(McpError::Invalid(format!(
                "There is a server named “{}” already.",
                server.name
            )));
        }
        servers.push(server);
        self.save(&servers)
    }

    pub async fn remove(&self, name: &str) -> Result<(), McpError> {
        self.stop(name).await;
        self.refused.lock().remove(name);
        let _ = config::keep_variables(&self.data_dir, &*self.variables, name, &BTreeMap::new());
        let servers: Vec<McpServer> = self.list().into_iter().filter(|s| s.name != name).collect();
        self.save(&servers)
    }

    /// Off stops it; on needs a checked list of tools.
    pub async fn set_on(&self, name: &str, on: bool) -> Result<(), McpError> {
        let (mut servers, at) = self.find(name)?;
        if on && servers[at].tools.is_none() {
            return Err(McpError::Invalid(
                "Check the server first, to see its tools.".into(),
            ));
        }
        if !on {
            self.stop(name).await;
        }
        servers[at].on = on;
        self.save(&servers)
    }

    /// Where a server may connect: its hosts, or any host, and the ports on this computer it may reach. A
    /// running one hears a changed list at its next connection; any host, back to a list, or changed ports
    /// start it again.
    pub async fn set_network(
        &self,
        name: &str,
        hosts: Option<&[String]>,
        any_host: Option<bool>,
        ports: Option<&[i64]>,
    ) -> Result<(), McpError> {
        let (mut servers, at) = self.find(name)?;
        let was = (servers[at].any_host, servers[at].ports.clone());
        if let Some(ports) = ports {
            servers[at].ports = config::checked_ports(ports, &spectrum_core::net::own_ports())
                .map_err(McpError::Invalid)?;
        }
        if let Some(hosts) = hosts {
            servers[at].hosts = config::host_list(hosts).map_err(McpError::Invalid)?;
        }
        servers[at].any_host = any_host.unwrap_or(was.0);
        if (servers[at].any_host, &servers[at].ports) != (was.0, &was.1) {
            self.stop(name).await;
        }
        self.save(&servers)
    }

    /// Sets or removes a server's environment variables (`None` removes one). The values go to the key store,
    /// the names to the list; the server is stopped and switched off until it is checked again.
    pub async fn set_variables(
        &self,
        name: &str,
        changes: &BTreeMap<String, Option<String>>,
    ) -> Result<(), McpError> {
        let (mut servers, at) = self.find(name)?;
        let mut values = config::variables_of(&self.data_dir, &*self.variables, &servers[at]);
        config::change_variables(&mut values, changes).map_err(McpError::Invalid)?;
        self.stop(name).await;
        let why = config::keep_variables(&self.data_dir, &*self.variables, name, &values)?;
        let server = &mut servers[at];
        server.tools = None;
        server.on = false;
        server.env = values.keys().cloned().collect();
        server.env_why = why;
        self.save(&servers)
    }

    /// The hosts a server was refused that its list still leaves out: what Settings offers to allow.
    pub fn refused_hosts(&self, server: &McpServer) -> Vec<String> {
        if server.any_host {
            return Vec::new();
        }
        let asked = self
            .refused
            .lock()
            .get(&server.name)
            .cloned()
            .unwrap_or_default();
        asked
            .into_iter()
            .filter(|host| !host_allowed(host, &server.hosts))
            .collect()
    }

    pub async fn stop(&self, name: &str) {
        if let Some(run) = self.running.lock().await.remove(name) {
            end(&run);
        }
    }

    pub async fn stop_all(&self) {
        for (_, run) in self.running.lock().await.drain() {
            end(&run);
        }
    }

    /// How a stdio server is started: its own home and an empty folder, never the project. `asked` gets the
    /// hosts its gate refuses.
    ///
    /// Windows has no gate for one: only the restricted tier reaches a gate, and there a program also reaches
    /// every port of this computer and may read what every account here may. An `AppContainer` reaches public
    /// addresses only and reads only its folders, which is what Settings says of it, as in 2.8. The user's proxy
    /// is on the gate's far side, so a server there connects without it.
    fn spawn_options(
        self: &Arc<Self>,
        server: &McpServer,
        env: &BTreeMap<String, String>,
        asked: &Arc<Mutex<Vec<String>>>,
        windows: bool,
    ) -> SpawnOptions {
        let dir = self.data_dir.join("mcp").join(&server.name);
        // a script or folder the command line names is read where it is (the folder that holds it, read-only)
        let mut named: Vec<PathBuf> = Vec::new();
        for arg in server
            .args
            .iter()
            .map(Path::new)
            .filter(|a| a.is_absolute() && a.exists())
        {
            if let Some(parent) = arg.parent().filter(|p| !named.iter().any(|n| n == p)) {
                named.push(parent.to_path_buf());
            }
        }
        // its own list, as it is at each connection
        let gate = if windows {
            None
        } else if server.any_host {
            spectrum_core::net::current_proxy()
                .is_some()
                .then(GateOptions::default)
        } else {
            let (servers, name) = (self.clone(), server.name.clone());
            let (seen, refused, told) = (asked.clone(), self.refused.clone(), server.name.clone());
            Some(GateOptions {
                hosts: Some(Arc::new(move || {
                    servers
                        .list()
                        .into_iter()
                        .find(|s| s.name == name)
                        .map(|s| s.hosts)
                        .unwrap_or_default()
                })),
                on_refused: Some(Arc::new(move |host: &str| {
                    seen.lock().push(host.to_owned());
                    // the first 20 it asks for are kept to offer
                    let mut all = refused.lock();
                    let list = all.entry(told.clone()).or_default();
                    if list.len() < 20 && !list.iter().any(|h| h == host) {
                        list.push(host.to_owned());
                    }
                })),
                ..GateOptions::default()
            })
        };
        let gate = gate.map(|g| GateOptions {
            proxy: Some(Arc::new(spectrum_core::net::current_proxy)),
            ..g
        });
        let mut args = server.args.clone();
        if windows && is_node(Path::new(&server.command)) {
            // Node looks at every folder above its script to find its real path, which isolation refuses there
            args.splice(
                0..0,
                ["--preserve-symlinks", "--preserve-symlinks-main"].map(str::to_owned),
            );
        }
        SpawnOptions {
            command: server.command.clone(),
            args,
            workspace: dir.join("work"),
            home: dir.join("home"),
            runtime_paths: named,
            env: env.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            gate,
            local_ports: server.ports.clone(),
            windows_worker: self.windows_worker.clone(),
            windows_tier: WindowsTier::AppContainer,
            ..SpawnOptions::default()
        }
    }

    /// Starts a stdio server inside isolation.
    async fn start_program(self: &Arc<Self>, server: &McpServer) -> Result<Running, McpError> {
        let env = config::variables_of(&self.data_dir, &*self.variables, server);
        let asked = Arc::new(Mutex::new(Vec::new()));
        let options = self.spawn_options(server, &env, &asked, cfg!(windows));
        std::fs::create_dir_all(options.home.join("tmp"))?;
        std::fs::create_dir_all(&options.workspace)?;
        let mut child = spawn_agent_process(options)
            .await
            .map_err(|e| McpError::Invalid(e.to_string()))?;
        let stderr = Arc::new(Mutex::new(String::new()));
        if let Some(err) = child.stderr.take() {
            let kept = stderr.clone();
            tokio::spawn(async move {
                crate::output::read_text(err, |more| {
                    let mut text = kept.lock();
                    text.push_str(more);
                    crate::output::keep_end(&mut text, 4000);
                })
                .await;
            });
        }
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(McpError::Invalid(
                "The server’s pipes could not be opened.".into(),
            ));
        };
        let said = Said {
            secrets: env.into_values().collect(),
            asked,
            stderr,
        };
        match tokio::time::timeout(START, client_info().serve((stdout, stdin))).await {
            Ok(Ok(client)) => Ok(Running {
                client,
                child: Mutex::new(Some(child)),
                said,
                uses: Mutex::new(0),
            }),
            Ok(Err(error)) => {
                child.kill();
                // what it printed as it ended arrives after its exit: wait for it, a second at most
                let _ = tokio::time::timeout(Duration::from_secs(1), child.wait()).await;
                tokio::time::sleep(Duration::from_millis(50)).await;
                Err(said.failure(server, &error.to_string()))
            }
            Err(_) => {
                child.kill();
                Err(said.failure(server, "It did not answer within 30 seconds."))
            }
        }
    }

    /// The running server, started if it is not.
    async fn started(self: &Arc<Self>, server: &McpServer) -> Result<Arc<Running>, McpError> {
        let mut running = self.running.lock().await;
        let run = match running.get(&server.name) {
            Some(run) if !run.client.is_closed() => run.clone(),
            _ => {
                let run = Arc::new(match &server.url {
                    Some(url) => {
                        let transport = StreamableHttpClientTransport::with_client(
                            URL_CLIENT.get(),
                            StreamableHttpClientTransportConfig::with_uri(url.as_str()),
                        );
                        let client = tokio::time::timeout(START, client_info().serve(transport))
                            .await
                            .map_err(|_| "It did not answer within 30 seconds.".to_owned())
                            .and_then(|c| c.map_err(|e| e.to_string()))
                            .map_err(|why| McpError::Failed {
                                message: format!(
                                    "“{}” did not answer as an MCP server: {why}",
                                    server.name
                                ),
                                refused: Vec::new(),
                                details: why,
                            })?;
                        Running {
                            client,
                            child: Mutex::new(None),
                            said: Said::default(),
                            uses: Mutex::new(0),
                        }
                    }
                    None => self.start_program(server).await?,
                });
                running.insert(server.name.clone(), run.clone());
                run
            }
        };
        drop(running);
        // stopped after a few minutes unused
        let used = {
            let mut uses = run.uses.lock();
            *uses += 1;
            *uses
        };
        let (servers, name, watched) = (self.clone(), server.name.clone(), run.clone());
        tokio::spawn(async move {
            tokio::time::sleep(IDLE).await;
            if *watched.uses.lock() == used {
                let mut running = servers.running.lock().await;
                if running
                    .get(&name)
                    .is_some_and(|now| Arc::ptr_eq(now, &watched))
                {
                    running.remove(&name);
                    end(&watched);
                }
            }
        });
        Ok(run)
    }

    async fn failed(&self, server: &McpServer, run: &Running, why: &str) -> McpError {
        self.stop(&server.name).await;
        end(run);
        run.said.failure(server, why)
    }

    /// Starts the server and lists its tools, pinning them: what Check in Settings shows the user.
    pub async fn check(self: &Arc<Self>, name: &str) -> Result<Vec<ToolInfo>, McpError> {
        let (mut servers, at) = self.find(name)?;
        let run = self.started(&servers[at]).await?;
        // a server that ends while it is asked is a failure too
        let tools = match run.client.list_all_tools().await {
            Ok(tools) => tools,
            Err(error) => return Err(self.failed(&servers[at], &run, &error.to_string()).await),
        };
        servers[at].tools = Some(hash_of(&tools));
        self.save(&servers)?;
        let shown = |t: &Tool| ToolInfo {
            name: t.name.to_string(),
            description: hide(
                &t.description
                    .as_deref()
                    .unwrap_or_default()
                    .chars()
                    .take(300)
                    .collect::<String>(),
                &run.said.secrets,
            ),
            read_only: read_only(t),
        };
        Ok(tools.iter().map(shown).collect())
    }

    /// One call of a server's tool, given a minute: its text, with what the gate refused the server meanwhile.
    async fn call(
        self: Arc<Self>,
        server: McpServer,
        tool: String,
        input: Value,
        cancel: CancellationToken,
    ) -> Result<String, String> {
        let before = self
            .refused
            .lock()
            .get(&server.name)
            .cloned()
            .unwrap_or_default();
        // what the call was refused, said with its answer so the user hears why it came up short
        let told = |servers: &Self| {
            let now = servers
                .refused
                .lock()
                .get(&server.name)
                .cloned()
                .unwrap_or_default();
            let hosts: Vec<String> = now.into_iter().filter(|h| !before.contains(h)).collect();
            if hosts.is_empty() {
                return String::new();
            }
            let (s, them) = if hosts.len() > 1 {
                ("s", "them")
            } else {
                ("", "it")
            };
            format!(
                "\n[Spectrum’s isolation refused “{}” the host{s} {}. The user can allow {them} for this server in Settings › Agents › MCP servers.]",
                server.name,
                hosts.join(", ")
            )
        };
        let run = self.started(&server).await.map_err(|e| e.to_string())?;
        let params = CallToolRequestParams::new(tool)
            .with_arguments(input.as_object().cloned().unwrap_or_default());
        let answered = tokio::select! {
            answered = tokio::time::timeout(CALL, run.client.call_tool(params)) => answered,
            () = cancel.cancelled() => return Err("Stopped by the user before this finished.".into()),
        };
        let result = match answered {
            Ok(Ok(result)) => result,
            Ok(Err(error)) => {
                return Err(hide(&error.to_string(), &run.said.secrets) + &told(&self));
            }
            Err(_) => {
                return Err("The tool did not answer within a minute.".to_owned() + &told(&self));
            }
        };
        let parts: Vec<String> = result
            .content
            .iter()
            .map(|c| {
                c.as_text().map_or_else(
                    || "[content that is not text]".to_owned(),
                    |t| t.text.clone(),
                )
            })
            .collect();
        let text = hide(&parts.join("\n"), &run.said.secrets);
        if result.is_error == Some(true) {
            return Err(if text.is_empty() {
                "The tool failed.".to_owned()
            } else {
                text
            } + &told(&self));
        }
        Ok(text + &told(&self))
    }

    /// The tools of the servers that are on, as the tool loop has them, and why a server gave none (it failed,
    /// or its tools changed).
    pub async fn server_tools(self: &Arc<Self>) -> (Vec<ExtraTool>, Vec<String>) {
        let (mut tools, mut notes) = (Vec::new(), Vec::new());
        for server in self.list().into_iter().filter(|s| s.on) {
            let listed = match self.started(&server).await {
                Ok(run) => run
                    .client
                    .list_all_tools()
                    .await
                    .map(|tools| (run, tools))
                    .map_err(|e| e.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let (run, listed) = match listed {
                Ok(found) => found,
                Err(why) => {
                    notes.push(why);
                    continue;
                }
            };
            if Some(hash_of(&listed)) != server.tools {
                notes.push(format!("The MCP server “{}” changed its tools since you checked it, so the agent was given none of them. Check it again in Settings › Agents.", server.name));
                continue;
            }
            let plain = |name: &str| {
                (1..=40).contains(&name.len())
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            };
            for t in listed.iter().filter(|t| plain(&t.name)) {
                let about: String = t
                    .description
                    .as_deref()
                    .unwrap_or_default()
                    .chars()
                    .take(1000)
                    .collect();
                let (servers, config, tool) = (self.clone(), server.clone(), t.name.to_string());
                tools.push(ExtraTool {
                    name: format!("{}__{}", server.name.replace('-', "_"), t.name),
                    description: format!(
                        "From the user’s MCP server “{}”: {}",
                        server.name,
                        hide(&about, &run.said.secrets)
                    ),
                    parameters: Value::Object((*t.input_schema).clone()),
                    read_only: read_only(t),
                    server: server.name.clone(),
                    tool: t.name.to_string(),
                    run: Arc::new(move |input, cancel| {
                        Box::pin(
                            servers
                                .clone()
                                .call(config.clone(), tool.clone(), input, cancel),
                        )
                    }),
                });
            }
        }
        (tools, notes)
    }
}

fn end(run: &Running) {
    run.client.cancellation_token().cancel();
    if let Some(mut child) = run.child.lock().take() {
        child.kill();
    }
}

impl Said {
    /// Why a server's process failed: the hosts the gate refused it first, as a program that cannot download
    /// what it runs (npx, uvx) says only its own long error, then that error.
    fn failure(&self, server: &McpServer, why: &str) -> McpError {
        let said = self.stderr.lock().trim().to_owned();
        let details = hide(if said.is_empty() { why } else { &said }, &self.secrets);
        let mut asked: Vec<String> = Vec::new();
        for host in self
            .asked
            .lock()
            .iter()
            .filter(|h| !host_allowed(h, &server.hosts))
        {
            if !asked.contains(host) {
                asked.push(host.clone());
            }
        }
        let name = &server.name;
        let message = if asked.is_empty() {
            let last: String = details
                .lines()
                .last()
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect();
            format!("“{name}” did not start as an MCP server: {last}")
        } else {
            let (are, them) = if asked.len() > 1 {
                ("they are", "them")
            } else {
                ("it is", "it")
            };
            format!(
                "“{name}” stopped before it gave its tools. It asked for {}, which Spectrum’s isolation refused as {are} not on its list. Allow {them} for this server in Settings › Agents › MCP servers and check it again.",
                asked.join(", ")
            )
        };
        let tail = details
            .chars()
            .rev()
            .take(4000)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        McpError::Failed {
            message,
            refused: asked,
            details: tail,
        }
    }
}
