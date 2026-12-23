//! macOS: the program under `sandbox-exec`, leader of its own process group, and a watchdog in that group.
//!
//! The watchdog is a shell outside isolation that waits on a pipe whose other end only Spectrum holds, and kills
//! the group when it closes: when Spectrum is killed (a crash, Force Quit), when the [`super::AgentChild`] is
//! dropped, or once the program has exited and left something running. Its own output goes nowhere, so it never
//! holds the program's pipes open. What the program started that left the group (`setsid`: a detached server)
//! is found by its parents and killed with it; a line on the pipe asks for a polite end first.
//! ponytail: a detached process whose parents have all exited (a daemon, or the program ended by itself) is
//! no longer the program's in the process table and runs on; following it needs its start watched.

use std::process::Stdio;
use std::time::Duration;

use tokio::process::{Child, Command};

use super::{
    Launch, ProfileOptions, Reader, SandboxError, SpawnOptions, Writer, base_env, sandbox_profile,
};
use crate::network::Gate;

const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";
/// `$1`: the program's pid, its group's id. A line read: seconds to wait between `SIGTERM` and `SIGKILL`.
/// `left`: what descends from the program outside its group. The shell is in the group, so it ignores `SIGTERM`.
const WATCHDOG: &str = r#"trap '' TERM
read wait
left=$(/bin/ps -axo pid=,ppid=,pgid= | /usr/bin/awk -v root="$1" '
  { parent[$1] = $2; group[$1] = $3 }
  END { for (p in parent) { q = p; n = 0; while (q in parent && q != root && q + 0 > 1 && n++ < 64) q = parent[q]
        if (q == root && p != root && group[p] != root) print p } }')
if [ -n "$wait" ]; then kill -TERM -- -"$1" $left 2>/dev/null; /bin/sleep "$wait"; fi
kill -KILL $left 2>/dev/null
kill -KILL 0"#;

pub(crate) struct Running {
    child: Child,
    pid: Option<u32>,
    /// Closing it has the watchdog kill the group and what left it.
    watchdog: Option<std::fs::File>,
}

/// `SIGTERM` to a process group. The one `unsafe` call of the sandbox on a Mac.
fn terminate_group(pid: u32, signal: i32) {
    let Ok(pid) = i32::try_from(pid) else { return };
    // SAFETY: kill(2) takes two integers and touches no memory; a group that is gone is an error it returns
    unsafe {
        libc::kill(-pid, signal);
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
                .args(["-c", WATCHDOG, "sh", &group.to_string()])
                .process_group(group)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .inspect_err(|e| tracing::warn!("no watchdog for an isolated program: {e}"))
                .ok()
                // a plain file: written and closed from any thread, with or without a runtime
                .and_then(|mut dog| dog.stdin.take()?.into_owned_fd().ok())
                .map(std::fs::File::from)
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
        let pid = self.pid.take();
        if let Some(mut watchdog) = self.watchdog.take() {
            // the watchdog ends the group and what left it, politely, then for good after `grace`; if it
            // can't be told, closing the pipe has it kill at once
            use std::io::Write;
            let _ = writeln!(watchdog, "{}", grace.as_secs_f32());
        } else if let Some(pid) = pid {
            terminate_group(pid, libc::SIGTERM);
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // with no watchdog (it didn't start) nothing else ends a program still running
        if let (Some(pid), None) = (self.pid, &self.watchdog) {
            terminate_group(pid, libc::SIGKILL);
        }
    }
}
