//! Windows: the program inside `spectrum-win-sandbox`'s worker, which grants its folders, holds it in a job
//! object and ends it when Spectrum goes. A program held to a list of hosts runs in the restricted tier, the
//! only one that can reach the gate on this computer; there only the proxy variables hold it to the gate.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use spectrum_win_sandbox::{Access, Controller, Event, Grant, Network, Request, Tier};
use std::os::windows::process::CommandExt as _;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;

use super::{Launch, Reader, SandboxError, SpawnOptions, WindowsTier, Writer, base_env};
use crate::network::Gate;

/// What a program needs of Spectrum's own environment to start at all.
const PASSED: [&str; 9] = [
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "PATHEXT",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "ProgramData",
    "OS",
];

pub(crate) enum Running {
    Worker {
        control: Arc<Mutex<Controller>>,
        exit: watch::Receiver<Exit>,
    },
    /// [`WindowsTier::Unconfined`]: a child of Spectrum's, with no console window.
    Direct(Box<tokio::process::Child>),
}

/// The program's state as the worker reports it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Exit {
    Running,
    /// Its exit code, or `None` when the worker failed or it was killed.
    Ended(Option<i32>),
}

fn refused(error: impl std::fmt::Display) -> SandboxError {
    SandboxError::Refused(format!(
        "Windows isolation could not start the program: {error}"
    ))
}

// one place for the worker's start-up, event pump and control channel, kept together on purpose
#[allow(clippy::too_many_lines)]
pub(crate) async fn spawn(
    options: &SpawnOptions,
    launch: &Launch,
    gate: Option<&Gate>,
) -> Result<(Running, Writer, Reader, Reader), SandboxError> {
    if options.windows_tier == WindowsTier::Unconfined {
        return spawn_direct(options, launch, gate);
    }
    let worker = options
        .windows_worker
        .clone()
        .ok_or(SandboxError::Unavailable)?;
    let tier = if gate.is_some() || options.windows_tier == WindowsTier::Restricted {
        Tier::RestrictedLowIntegrity
    } else {
        Tier::AppContainer
    };
    let cwd = options
        .cwd
        .clone()
        .unwrap_or_else(|| launch.workspace.clone());
    let mut request = Request::new(tier, &launch.executable, cwd);
    request.args.clone_from(&options.args);
    let home = &launch.home;
    request.env.extend(program_env(options, launch, gate));
    request.grants = vec![
        Grant::new(&launch.workspace, Access::Write),
        Grant::new(home, Access::Write),
    ];
    // read-only, and none inside another grant: the worker refuses grants that overlap
    for root in launch.roots.iter().chain([&launch.runtime_dir]) {
        let covered = request
            .grants
            .iter()
            .any(|g| root.starts_with(&g.path) || g.path.starts_with(root));
        if !covered {
            request.grants.push(Grant::new(root, Access::Runtime));
        }
    }
    request.forbidden.clone_from(&options.forbidden_roots);
    request.network = match (options.offline, gate) {
        (true, _) => Network::None,
        (false, Some(gate)) => Network::Gate { port: gate.port() },
        (false, None) => Network::Open,
    };
    let session =
        tokio::task::spawn_blocking(move || spectrum_win_sandbox::spawn(&worker, &request))
            .await
            .map_err(refused)?
            .map_err(refused)?;
    let control = Arc::new(Mutex::new(session.control));
    let (mut out_w, out_r) = tokio::io::duplex(64 * 1024);
    let (mut err_w, err_r) = tokio::io::duplex(64 * 1024);
    let (in_w, mut in_r) = tokio::io::duplex(64 * 1024);
    let (exited, exit) = watch::channel(Exit::Running);
    let runtime = tokio::runtime::Handle::current();
    // the worker's events are read on a thread of their own: its pipe blocks
    let events = session.events;
    std::thread::spawn(move || {
        let mut code = None;
        for event in events {
            match event {
                Ok(Event::Stdout { data }) => {
                    let _ = runtime.block_on(out_w.write_all(&data));
                }
                Ok(Event::Stderr { data }) => {
                    let _ = runtime.block_on(err_w.write_all(&data));
                }
                Ok(Event::Warning { message }) => tracing::warn!("Windows isolation: {message}"),
                Ok(Event::Exit {
                    code: exit_code, ..
                }) => code = i32::try_from(exit_code).ok(),
                Ok(Event::Error { message, .. }) => {
                    let _ = runtime.block_on(err_w.write_all(message.as_bytes()));
                }
                Ok(Event::Started { .. }) => {}
                Err(failure) => {
                    let _ = runtime.block_on(err_w.write_all(failure.to_string().as_bytes()));
                }
            }
        }
        let _ = exited.send(Exit::Ended(code));
    });
    let writer = control.clone();
    tokio::spawn(async move {
        let mut chunk = vec![0u8; 32 * 1024];
        loop {
            let n = in_r.read(&mut chunk).await.unwrap_or(0);
            let (writer, data) = (writer.clone(), chunk[..n].to_vec());
            let sent = tokio::task::spawn_blocking(move || {
                let mut control = writer.lock().unwrap_or_else(PoisonError::into_inner);
                if data.is_empty() {
                    control.close_stdin()
                } else {
                    control.write_stdin(&data)
                }
            })
            .await;
            if n == 0 || !matches!(sent, Ok(Ok(()))) {
                break;
            }
        }
    });
    Ok((
        Running::Worker { control, exit },
        Box::new(in_w),
        Box::new(out_r),
        Box::new(err_r),
    ))
}

/// The environment both ways start a program with: the private home's, Windows' own, then the caller's.
fn program_env(
    options: &SpawnOptions,
    launch: &Launch,
    gate: Option<&Gate>,
) -> Vec<(String, String)> {
    let home = &launch.home;
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    let mut env: Vec<(String, String)> = base_env(launch, gate)
        .into_iter()
        .map(|(k, v)| (k, v.to_string_lossy().into_owned()))
        .collect();
    env.extend(
        PASSED
            .iter()
            .filter_map(|name| std::env::var(name).ok().map(|v| ((*name).to_owned(), v))),
    );
    for (name, value) in [
        ("USERPROFILE", home.clone()),
        ("TEMP", home.join("tmp")),
        ("TMP", home.join("tmp")),
        ("APPDATA", home.join("AppData").join("Roaming")),
        ("LOCALAPPDATA", home.join("AppData").join("Local")),
    ] {
        env.push((name.to_owned(), text(value)));
    }
    env.extend(options.env.iter().cloned());
    env
}

/// A Node-based agent outside the worker: the same private home and variables, no console window, ended
/// with everything it started (`taskkill /T`) when stopped.
fn spawn_direct(
    options: &SpawnOptions,
    launch: &Launch,
    gate: Option<&Gate>,
) -> Result<(Running, Writer, Reader, Reader), SandboxError> {
    let mut command = tokio::process::Command::new(&launch.executable);
    command
        .args(&options.args)
        .current_dir(
            options
                .cwd
                .clone()
                .unwrap_or_else(|| launch.workspace.clone()),
        )
        .env_clear()
        .envs(program_env(options, launch, gate))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .kill_on_drop(true);
    let mut child = command.spawn()?;
    let (Some(stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return Err(refused("its pipes weren’t opened"));
    };
    Ok((
        Running::Direct(Box::new(child)),
        Box::new(stdin),
        Box::new(stdout),
        Box::new(stderr),
    ))
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

impl Running {
    pub(crate) async fn wait(&mut self) -> Option<i32> {
        match self {
            Self::Worker { exit, .. } => {
                let state = exit.wait_for(|s| *s != Exit::Running).await.ok()?;
                match *state {
                    Exit::Ended(code) => code,
                    Exit::Running => None,
                }
            }
            Self::Direct(child) => child.wait().await.ok().and_then(|s| s.code()),
        }
    }

    /// The worker ends the whole job at once; a direct child is ended with what it started. There is no
    /// asking first on Windows.
    pub(crate) fn kill(&mut self, _grace: Duration) {
        match self {
            Self::Worker { control, .. } => {
                let _ = control
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .kill();
            }
            Self::Direct(child) => {
                if let Some(pid) = child.id() {
                    let _ = std::process::Command::new("taskkill")
                        .args(["/T", "/F", "/PID", &pid.to_string()])
                        .creation_flags(CREATE_NO_WINDOW)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status();
                }
                let _ = child.start_kill();
            }
        }
    }
}
