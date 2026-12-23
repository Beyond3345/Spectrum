//! macOS: the program under `sandbox-exec`, leader of its own process group, and a watchdog in that group.
//!
//! The watchdog is a shell outside isolation that waits on a pipe whose other end only Spectrum holds, and kills
//! the group when it closes: when Spectrum is killed (a crash, Force Quit), when the [`super::AgentChild`] is
//! dropped, or once the program has exited and left something running. Its own output goes nowhere, so it never
//! holds the program's pipes open.

use std::process::Stdio;
use std::time::Duration;

use tokio::process::{Child, ChildStdin, Command};

use super::{
    Launch, ProfileOptions, Reader, SandboxError, SpawnOptions, Writer, base_env, sandbox_profile,
};
use crate::network::Gate;

const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";
const WATCHDOG: &str = "read x; kill -KILL 0";

pub(crate) struct Running {
    child: Child,
    pid: Option<u32>,
    /// Closing it has the watchdog kill the group.
    watchdog: Option<ChildStdin>,
}

/// `SIGTERM` to a process group. The one `unsafe` call of the sandbox on a Mac.
fn terminate_group(pid: u32) {
    let Ok(pid) = i32::try_from(pid) else { return };
    // SAFETY: kill(2) takes two integers and touches no memory; a group that is gone is an error it returns
    unsafe {
        libc::kill(-pid, libc::SIGTERM);
    }
}

pub(crate) fn spawn(
    options: &SpawnOptions,
    launch: &Launch,
    gate: Option<&Gate>,
) -> Result<(Running, Writer, Reader, Reader), SandboxError> {
    let profile = sandbox_profile(&ProfileOptions {
        workspace: launch.workspace.clone(),
        home: launch.home.clone(),
        runtime_dir: launch.runtime_dir.clone(),
        runtime_paths: launch.roots.clone(),
        forbidden_roots: options.forbidden_roots.clone(),
        offline: options.offline,
        gate_port: gate.map(Gate::port),
        local_ports: options.local_ports.clone(),
        loopback: options.loopback,
        // the profile's last rule wins, and the program's own gate is Spectrum's too
        spectrum_ports: spectrum_core::net::own_ports()
            .into_iter()
            .filter(|port| Some(*port) != gate.map(Gate::port))
            .collect(),
    });
    let mut command = Command::new(SANDBOX_EXEC);
    command
        .arg("-p")
        .arg(profile)
        .arg(&launch.executable)
        .args(&options.args)
        .current_dir(options.cwd.as_deref().unwrap_or(&launch.workspace))
        .env_clear()
        .envs(base_env(launch, gate))
        .envs(options.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut child = command.spawn()?;
    let pid = child.id();
    // joins the program's group, so the group's id is never another's while the watchdog lives; a program that
    // has ended already has no group to join, and nothing to kill
    let watchdog = pid
        .and_then(|pid| i32::try_from(pid).ok())
        .and_then(|group| {
            Command::new("/bin/sh")
                .args(["-c", WATCHDOG])
                .process_group(group)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()
                .and_then(|mut dog| dog.stdin.take())
        });
    let pipes = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let (Some(stdin), Some(stdout), Some(stderr)) = pipes else {
        return Err(SandboxError::Refused(
            "The program’s pipes could not be opened.".into(),
        ));
    };
    let running = Running {
        child,
        pid,
        watchdog,
    };
    Ok((running, Box::new(stdin), Box::new(stdout), Box::new(stderr)))
}

impl Running {
    pub(crate) async fn wait(&mut self) -> Option<i32> {
        let status = self.child.wait().await.ok();
        // once it has exited, what it left in its group goes too; the group's id may then be another's
        self.watchdog = None;
        self.pid = None;
        status.and_then(|s| s.code())
    }

    pub(crate) fn kill(&mut self, grace: Duration) {
        if let Some(pid) = self.pid.take() {
            terminate_group(pid);
        }
        if let Some(watchdog) = self.watchdog.take() {
            // a thread, not a task: a session is also dropped on the window's thread, which has no runtime;
            // if none can start, the watchdog is dropped, and kills, at once
            let _ = std::thread::Builder::new().spawn(move || {
                std::thread::sleep(grace);
                drop(watchdog);
            });
        }
    }
}
