//! What the system says of proxies: `scutil --proxy` on macOS, and the login shell's proxy variables.
//! The shell is read once per run, as 2.8 did; `scutil` each time it is asked.

use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Brackets the shell's environment in its output, apart from anything its rc files print.
const MARK: &str = "__SPECTRUM_PROXY__";

/// The eight proxy names kept from the shell's environment.
const SHELL_VARS: [&str; 8] = [
    "HTTPS_PROXY",
    "https_proxy",
    "ALL_PROXY",
    "all_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "NO_PROXY",
    "no_proxy",
];

/// `scutil --proxy` as it answers now (given 3 s), or `""` (not macOS, or no answer).
pub fn read_system_proxies() -> String {
    if !cfg!(target_os = "macos") {
        return String::new();
    }
    run_within("/usr/sbin/scutil", &["--proxy"], 3).unwrap_or_default()
}

/// The login shell's proxy variables (`$SHELL -ilc env`, given 4 s, its process group stopped after), which
/// an app started from the Finder doesn't have. Empty on Windows.
pub fn login_shell_variables() -> BTreeMap<String, String> {
    static READ: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    READ.get_or_init(|| {
        if cfg!(windows) {
            return BTreeMap::new();
        }
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        // works in sh, bash, zsh and fish; env prints every variable, of which only the proxy ones are kept
        let script = format!("printf '%s' {MARK}; /usr/bin/env; printf '%s' {MARK}");
        let out = run_within(&shell, &["-ilc", &script], 4).unwrap_or_default();
        out.split(MARK)
            .nth(1)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once('='))
            .filter(|(k, v)| SHELL_VARS.contains(k) && !v.is_empty())
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect()
    })
    .clone()
}

/// A program's output, read for at most `secs` seconds. On Unix it runs in its own process group, which is
/// stopped afterwards, so a job a shell's rc files leave running doesn't outlive it.
fn run_within(program: &str, args: &[&str], secs: u64) -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;

    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let mut buf = [0; 4096];
        // ends at the end of output, or when the group is stopped
        while let Ok(n @ 1..) = stdout.read(&mut buf) {
            out.extend_from_slice(&buf[..n]);
            // the shell's env is complete at the second mark, whatever its rc files left running
            if String::from_utf8_lossy(&out).matches(MARK).count() >= 2 {
                break;
            }
        }
        let _ = tx.send(String::from_utf8_lossy(&out).into_owned());
    });
    let out = rx.recv_timeout(Duration::from_secs(secs)).ok();
    #[cfg(unix)]
    {
        let _ = Command::new("/bin/kill")
            .args(["-KILL", &format!("-{}", child.id())])
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
    out
}
