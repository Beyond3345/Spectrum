//! Confinement for every program an agent's work starts (2.8's `agentSandbox.js`): a local agent, an MCP server,
//! Spectrum's own tools server and file helper, a terminal an agent asks for.
//!
//! macOS: `sandbox-exec` with the profile of [`sandbox_profile`], in a process group of its own, with a watchdog
//! outside isolation that kills the group when Spectrum goes (a crash, Force Quit) or the program has exited.
//! Windows: `spectrum-win-sandbox`'s worker, which grants the same folders and watches Spectrum itself.
//! A program held to a list of hosts gets a gate ([`crate::network`]), the only way out its profile opens.

mod file_op;
mod profile;
#[cfg(unix)]
#[allow(unsafe_code)]
mod unix;
#[cfg(windows)]
mod windows;

use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite};

use crate::network::{Gate, GateOptions, open_gate};

pub use file_op::{FileHelper, FileOp, agent_file, file_op_main};
pub use profile::{ProfileOptions, SYSTEM_READS, developer_reads, sandbox_profile};

/// Why a program was not started, in words for the user.
#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    #[error("Native agent isolation is unavailable on this platform.")]
    Unavailable,
    #[error("“{0}” was not found. Install it or set its executable path in Agents.")]
    NotFound(String),
    #[error("Choose a specific runtime folder, not a home folder or system root.")]
    BroadRuntime,
    #[error(
        "This command is outside the approved runtime folders. Add its specific runtime folder in Setup."
    )]
    OutsideRuntime,
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

/// Which of the Windows worker's tiers a program runs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowsTier {
    /// Native programs: reads and writes only its grants.
    #[default]
    AppContainer,
    /// Every program held to a list of hosts.
    Restricted,
    /// Node-based local agents (npm shims, Spectrum's adapters) only: started with the user's normal
    /// access, outside the worker, because Node's child-process pipes can't be made inside the restricted
    /// tier without opening the user's files (DECISIONS 300, 306). Never Spectrum's own agent, its tools,
    /// MCP servers or the compilers; the sandbox token itself is never weakened for this.
    Unconfined,
}

/// What to start, and what it may reach.
#[derive(Clone, Default)]
pub struct SpawnOptions {
    /// A program by its path, or a name looked up on `PATH`.
    pub command: String,
    pub args: Vec<String>,
    /// The folder it works in (read and write): an agent's copy, or the project for a direct session.
    pub workspace: PathBuf,
    /// Its private home (read and write), with a `tmp` folder.
    pub home: PathBuf,
    /// The program whose folder is read as the runtime, when it is not the command itself.
    pub runtime_executable: Option<PathBuf>,
    /// More folders it reads (an agent's own installation, a script's folder).
    pub runtime_paths: Vec<PathBuf>,
    /// Folders it may not reach whatever else says so (the project, for an agent working on a copy).
    pub forbidden_roots: Vec<PathBuf>,
    /// Where it starts; the workspace when left out.
    pub cwd: Option<PathBuf>,
    /// More environment variables, over the ones isolation sets.
    pub env: Vec<(String, String)>,
    /// No network at all.
    pub offline: bool,
    /// Held to a list of hosts, or going through the user's proxy: a gate is opened for it. `None`: any public
    /// HTTPS host, and nothing on this computer.
    pub gate: Option<GateOptions>,
    /// macOS: ports on this computer it may also reach (see [`ProfileOptions::local_ports`]).
    pub local_ports: Vec<u16>,
    /// macOS: see [`ProfileOptions::loopback`].
    pub loopback: bool,
    pub spectrum_ports: Vec<u16>,
    /// Windows: `spectrum-win-sandbox.exe`, and the tier to run in.
    pub windows_worker: Option<PathBuf>,
    pub windows_tier: WindowsTier,
}

/// Whether programs can be isolated here: always on a Mac, on Windows when the worker is there.
pub fn isolation_available(windows_worker: Option<&Path>) -> bool {
    if cfg!(target_os = "macos") {
        return true;
    }
    cfg!(windows) && windows_worker.is_some_and(Path::is_file)
}

fn executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    meta.is_file()
}

/// The program a command names, as its real path: the command itself when it is a path, else the first on
/// `env_path`. On Windows a name without an extension finds `.exe`, `.cmd` or `.bat`, never npm's extensionless
/// shell shim, which Windows can't start.
pub fn resolve_executable(
    command: &str,
    env_path: &std::ffi::OsStr,
) -> Result<PathBuf, SandboxError> {
    let named = Path::new(command);
    let suffixes: &[&str] = if cfg!(windows) && named.extension().is_none() {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    let folders: Vec<PathBuf> = if named.is_absolute() {
        vec![PathBuf::new()]
    } else {
        std::env::split_paths(env_path)
            .filter(|dir| !dir.as_os_str().is_empty())
            .collect()
    };
    for folder in folders {
        for suffix in suffixes {
            let mut candidate = folder.join(named).into_os_string();
            candidate.push(suffix);
            let candidate = PathBuf::from(candidate);
            if executable_file(&candidate)
                && let Ok(real) = std::fs::canonicalize(&candidate)
            {
                return Ok(real);
            }
        }
    }
    Err(SandboxError::NotFound(command.to_owned()))
}

type Reader = Box<dyn AsyncRead + Send + Sync + Unpin>;
type Writer = Box<dyn AsyncWrite + Send + Sync + Unpin>;

/// An isolated program. Dropping it ends the program and everything it started.
pub struct AgentChild {
    pub stdin: Option<Writer>,
    pub stdout: Option<Reader>,
    pub stderr: Option<Reader>,
    #[cfg(unix)]
    inner: unix::Running,
    #[cfg(windows)]
    inner: windows::Running,
    gate: Option<Gate>,
}

impl std::fmt::Debug for AgentChild {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentChild")
            .field("gate", &self.gate)
            .finish_non_exhaustive()
    }
}

impl AgentChild {
    /// Waits for it to end: its exit code, or `None` when a signal ended it. What it left running in its group
    /// is ended too.
    pub async fn wait(&mut self) -> Option<i32> {
        self.inner.wait().await
    }

    /// Asks it to stop, then stops it and what it started 1.5 s later.
    pub fn kill(&mut self) {
        self.inner.kill(Duration::from_millis(1500));
    }

    /// The proxy variables of its gate, for a program it starts with an environment of its own choosing
    /// (Spectrum's tools server); empty without a gate.
    pub fn gate_env(&self) -> Vec<(String, String)> {
        self.gate.as_ref().map(Gate::env).unwrap_or_default()
    }

    /// How many times its gate was asked for anything; `None` without a gate.
    pub fn gate_asked(&self) -> Option<usize> {
        self.gate.as_ref().map(Gate::asked)
    }
}

/// Starts a program inside isolation.
pub async fn spawn_agent_process(options: SpawnOptions) -> Result<AgentChild, SandboxError> {
    if !cfg!(any(target_os = "macos", windows)) {
        return Err(SandboxError::Unavailable);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let executable = resolve_executable(&options.command, &path)?;
    let runtime = options
        .runtime_executable
        .clone()
        .unwrap_or_else(|| executable.clone());
    let runtime_dir = runtime.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut roots = Vec::new();
    for root in &options.runtime_paths {
        roots.push(std::fs::canonicalize(root)?);
    }
    let home_var = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    for root in roots.iter().chain([&runtime_dir]) {
        let broad = root.parent().is_none()
            || root == Path::new("/Users")
            || home_var
                .as_deref()
                .is_some_and(|home| root == home || home.parent() == Some(root));
        if broad {
            return Err(SandboxError::BroadRuntime);
        }
    }
    let workspace = std::fs::canonicalize(&options.workspace)?;
    let home = std::fs::canonicalize(&options.home)?;
    let mut approved = vec![workspace.clone(), home.clone(), runtime_dir.clone()];
    approved.extend(roots.iter().cloned());
    if cfg!(target_os = "macos") {
        approved.extend(SYSTEM_READS.iter().map(PathBuf::from));
        approved.extend(developer_reads().iter().cloned());
    }
    if !approved.iter().any(|root| executable.starts_with(root)) {
        return Err(SandboxError::OutsideRuntime);
    }
    // the user's proxy is never reached by the process itself: through a gate it goes on there
    let gate = match (&options.gate, options.offline) {
        (Some(gate), false) => Some(open_gate(gate.clone()).await?),
        _ => None,
    };
    let launch = Launch {
        executable,
        runtime_dir,
        roots,
        workspace,
        home,
        path,
    };
    #[cfg(unix)]
    let (inner, stdin, stdout, stderr) = unix::spawn(&options, &launch, gate.as_ref())?;
    #[cfg(windows)]
    let (inner, stdin, stdout, stderr) = windows::spawn(&options, &launch, gate.as_ref()).await?;
    Ok(AgentChild {
        stdin: Some(stdin),
        stdout: Some(stdout),
        stderr: Some(stderr),
        inner,
        gate,
    })
}

/// What a platform's spawn is given, worked out and checked.
pub(crate) struct Launch {
    pub(crate) executable: PathBuf,
    pub(crate) runtime_dir: PathBuf,
    pub(crate) roots: Vec<PathBuf>,
    pub(crate) workspace: PathBuf,
    pub(crate) home: PathBuf,
    pub(crate) path: std::ffi::OsString,
}

/// The environment of an isolated program before the caller's own variables: a private home, its temp and
/// config folders there, and its gate.
pub(crate) fn base_env(launch: &Launch, gate: Option<&Gate>) -> Vec<(String, std::ffi::OsString)> {
    let home = &launch.home;
    let mut env: Vec<(String, std::ffi::OsString)> = vec![
        (
            "PATH".into(),
            if launch.path.is_empty() {
                "/usr/bin:/bin".into()
            } else {
                launch.path.clone()
            },
        ),
        ("HOME".into(), home.clone().into()),
        ("TMPDIR".into(), home.join("tmp").into()),
        ("XDG_CONFIG_HOME".into(), home.join(".config").into()),
        ("XDG_DATA_HOME".into(), home.join(".local/share").into()),
        ("XDG_CACHE_HOME".into(), home.join(".cache").into()),
        ("LANG".into(), "en_US.UTF-8".into()),
        ("TERM".into(), "dumb".into()),
    ];
    // only a courtesy: a program that ignores or changes them reaches nothing, as the profile opens the gate alone
    if let Some(gate) = gate {
        env.extend(gate.env().into_iter().map(|(k, v)| (k, v.into())));
    }
    env
}
