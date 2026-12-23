//! LanguageTool on this computer, as 2.8's `languageToolService.js`: started by the first check that needs it, on a
//! free port that answers this computer only, and stopped after 10 minutes without a check, by [`LocalServer::stop`],
//! and when Spectrum quits (the child is killed when dropped). Nothing goes to LanguageTool's servers.

use spectrum_core::notices::checkers::Key as K;
use spectrum_core::{notice_fill, notice_text};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tokio::io::{AsyncBufReadExt as _, AsyncRead, BufReader};

/// Stopped after this long without a check.
pub const IDLE: Duration = Duration::from_mins(10);
const READY: Duration = Duration::from_secs(120);

/// Why the server isn't answering. Display is the user copy.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum ServerError {
    #[error("LanguageTool is not downloaded yet.")]
    NotDownloaded,
    #[error("LanguageTool couldn’t start ({0}).")]
    Spawn(String),
    #[error("{message}")]
    Stopped {
        message: String,
        /// Its last lines of output, for Diagnostic details.
        details: String,
    },
    #[error("LanguageTool took too long to start.")]
    TooSlow,
}

impl ServerError {
    /// The user copy (Display) in the UI's language; Display stays English for the logs.
    pub fn words(&self) -> String {
        match self {
            Self::NotDownloaded => notice_text(K::LtNotDownloaded).to_owned(),
            Self::Spawn(error) => notice_fill(K::LtCouldntStart, &[("error", error)]),
            Self::Stopped { message, .. } => message.clone(),
            Self::TooSlow => notice_text(K::LtTooSlowToStart).to_owned(),
        }
    }
}

struct Running {
    child: tokio::process::Child,
    url: String,
    lines: Arc<Mutex<VecDeque<String>>>,
    /// No isolated program (an agent, an MCP server) may reach the server.
    _own: spectrum_core::net::OwnPort,
}

#[derive(Default)]
struct State {
    running: Option<Running>,
    last_use: Option<Instant>,
    /// Why the last server stopped, until another starts.
    stopped: Option<ServerError>,
}

/// One local LanguageTool server per app. Methods need a Tokio runtime.
pub struct LocalServer {
    state: tokio::sync::Mutex<State>,
    /// For a status read from the UI thread without waiting.
    running: Mutex<bool>,
    idle: Duration,
    weak: Weak<Self>,
}

/// A free port on 127.0.0.1.
fn free_port() -> std::io::Result<u16> {
    Ok(std::net::TcpListener::bind(("127.0.0.1", 0))?
        .local_addr()?
        .port())
}

fn keep_lines(
    stream: impl AsyncRead + Unpin + Send + 'static,
    lines: Arc<Mutex<VecDeque<String>>>,
) {
    tokio::spawn(async move {
        let mut reader = BufReader::new(stream).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            if line.trim().is_empty() {
                continue;
            }
            let mut kept = lines.lock();
            kept.push_back(line);
            while kept.len() > 20 {
                kept.pop_front();
            }
        }
    });
}

/// A client that never goes through a proxy: the server is on this computer.
pub(crate) fn local_client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

impl LocalServer {
    pub fn new() -> Arc<Self> {
        Self::with_idle(IDLE)
    }

    /// With another idle time (tests).
    pub fn with_idle(idle: Duration) -> Arc<Self> {
        Arc::new_cyclic(|weak| Self {
            state: tokio::sync::Mutex::new(State::default()),
            running: Mutex::new(false),
            idle,
            weak: weak.clone(),
        })
    }

    /// Whether a server is running now.
    pub fn is_running(&self) -> bool {
        *self.running.lock()
    }

    /// Why the last server stopped by itself, if it did.
    pub async fn stopped(&self) -> Option<ServerError> {
        self.state.lock().await.stopped.clone()
    }

    /// The server's address once it answers, starting it with `java` (from `installed_java`) in `folder` if it
    /// isn't running. `java` None: not downloaded.
    pub async fn ensure(&self, java: Option<&Path>, folder: &Path) -> Result<String, ServerError> {
        let mut state = self.state.lock().await;
        state.last_use = Some(Instant::now());
        if let Some(running) = &mut state.running {
            if matches!(running.child.try_wait(), Ok(None)) {
                return Ok(running.url.clone());
            }
            let details = running
                .lines
                .lock()
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
            state.running = None;
            *self.running.lock() = false;
            state.stopped = Some(ServerError::Stopped {
                message: notice_text(K::LtStopped).into(),
                details,
            });
        }
        let java = java.ok_or(ServerError::NotDownloaded)?;
        let running = start(java, folder).await?;
        let url = running.url.clone();
        state.running = Some(running);
        state.stopped = None;
        *self.running.lock() = true;
        drop(state);
        self.watch_idle();
        Ok(url)
    }

    /// Notes a check, so the idle time starts again.
    pub async fn touch(&self) {
        self.state.lock().await.last_use = Some(Instant::now());
    }

    /// Stops the server, if it runs; it starts again with the next check.
    pub async fn stop(&self) {
        let mut state = self.state.lock().await;
        if let Some(mut running) = state.running.take() {
            let _ = running.child.start_kill();
            let _ = tokio::time::timeout(Duration::from_secs(3), running.child.wait()).await;
        }
        *self.running.lock() = false;
    }

    fn watch_idle(&self) {
        let weak = self.weak.clone();
        let idle = self.idle;
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(idle / 4 + Duration::from_millis(10)).await;
                let Some(server) = weak.upgrade() else { return };
                let mut state = server.state.lock().await;
                if state.running.is_none() {
                    return;
                }
                if state.last_use.is_some_and(|t| t.elapsed() >= idle) {
                    drop(state);
                    server.stop().await;
                    return;
                }
                state.last_use.get_or_insert_with(Instant::now);
            }
        });
    }
}

async fn start(java: &Path, folder: &Path) -> Result<Running, ServerError> {
    let port = free_port().map_err(|e| ServerError::Spawn(e.to_string()))?;
    let own = spectrum_core::net::own_port(port);
    let mut classpath = PathBuf::from(folder).join("jars").into_os_string();
    classpath.push(if cfg!(windows) { "\\*" } else { "/*" });
    let mut command = tokio::process::Command::new(java);
    command
        .arg("-Xmx1g")
        .arg("-cp")
        .arg(classpath)
        .args([
            "org.languagetool.server.HTTPServer",
            "--port",
            &port.to_string(),
        ])
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    spectrum_compile::no_window(&mut command);
    let mut child = command
        .spawn()
        .map_err(|e| ServerError::Spawn(e.to_string()))?;
    let lines = Arc::new(Mutex::new(VecDeque::new()));
    if let Some(out) = child.stdout.take() {
        keep_lines(out, lines.clone());
    }
    if let Some(err) = child.stderr.take() {
        keep_lines(err, lines.clone());
    }
    let url = format!("http://127.0.0.1:{port}");
    let client = local_client();
    let deadline = Instant::now() + READY;
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            // give the readers a moment to keep its last words
            tokio::time::sleep(Duration::from_millis(50)).await;
            return Err(ServerError::Stopped {
                message: status.code().map_or_else(
                    || notice_text(K::LtStoppedSignal).to_owned(),
                    |code| notice_fill(K::LtStoppedCode, &[("code", &code)]),
                ),
                details: lines.lock().iter().cloned().collect::<Vec<_>>().join("\n"),
            });
        }
        let answered = client
            .get(format!("{url}/v2/languages"))
            .timeout(Duration::from_secs(2))
            .send()
            .await
            .is_ok_and(|r| r.status().is_success());
        if answered {
            return Ok(Running {
                child,
                url,
                lines,
                _own: own,
            });
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let _ = child.start_kill();
    Err(ServerError::TooSlow)
}
