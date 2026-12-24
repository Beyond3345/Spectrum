//! 2.8's Typst kept running: a project's document compiles through a `typst watch` kept between compiles, whose
//! incremental compile rebuilds a long document in a fraction of a fresh `typst compile`'s time. The watcher
//! compiles each change to a file the document uses (listed in its `--deps` file) moments after it lands. A
//! compile asked for takes the watcher's latest result when that began after every one of those files last
//! changed, or waits for the one the change starts; whatever it can't tell (no list yet, a change the watcher
//! didn't take up, a watcher that stopped) compiles once in a fresh Typst. One watcher a project, for the document
//! last compiled; it stops on [`stop_typst_watch`], when another document, Typst or set of inputs compiles, and
//! after 10 minutes without a compile.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use regex::Regex;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, ChildStderr};
use tokio::sync::watch as signal;

use crate::CancelToken;
use crate::process::{self, Env};
use crate::runner::command::DEFAULT_LIMIT;

const IDLE: Duration = Duration::from_mins(10);
/// A change the watcher hasn't begun compiling this long after it was made, it never will.
const NOTICE_MS: f64 = 500.0;
/// A compile that began this soon after a file changed may have read the file before the change.
const MARGIN_MS: f64 = 50.0;
/// A compile's diagnostics follow its status line at once: this long without more ends them.
const QUIET: Duration = Duration::from_millis(30);
/// After its first compile Typst sets a watch on each file the document read, one at a time, and hears no change
/// until it is done (2.8 measured 3 to 5 s for 663 files). A change missed within this long of that compile is put
/// down to that, and the watcher is kept.
const WARM_MS: f64 = 2000.0;
const WARM_PER_INPUT_MS: f64 = 15.0;

static STATUS: LazyLock<Regex> = LazyLock::new(|| {
    crate::regex(
        r"^\[[^\]]*\] (?:(compiling) \.\.\.|compiled (successfully|with warnings|with errors))",
    )
});
static WATCHERS: LazyLock<Mutex<HashMap<PathBuf, Arc<Watcher>>>> = LazyLock::new(Mutex::default);
static NEXT: AtomicU64 = AtomicU64::new(0);

/// A project's compile for the watcher.
pub(super) struct Spec<'a> {
    pub(super) root: &'a Path,
    pub(super) executable: &'a Path,
    /// Typst's arguments after `watch`, the input last.
    pub(super) args: Vec<OsString>,
    pub(super) cwd: &'a Path,
    pub(super) env: &'a Env,
    /// Where the watchers keep their PDF and deps file (each in a folder of its own).
    pub(super) dir: &'a Path,
}

/// What the watcher made of the files as they are now.
#[derive(Debug)]
pub(super) enum Watched {
    Stopped,
    TimedOut,
    /// Its output, and the PDF unless it had errors.
    Done {
        code: i32,
        log: String,
        pdf: Option<Vec<u8>>,
    },
}

#[derive(Debug, Clone)]
struct Last {
    /// `successfully`, `with warnings` or `with errors`
    outcome: String,
    started_at: f64,
    finished_at: f64,
    log: String,
    /// Which compile this was.
    n: u64,
}

#[derive(Debug, Default)]
struct State {
    compiling: bool,
    started_at: f64,
    last: Option<Last>,
    exited: bool,
    first_done: Option<f64>,
    missed: Option<f64>,
    inputs: usize,
    /// Bumped by each compile asked for, so the idle timer knows it is stale.
    used: u64,
}

struct Watcher {
    key: String,
    dir: PathBuf,
    pdf: PathBuf,
    deps: PathBuf,
    cwd: PathBuf,
    state: Mutex<State>,
    changes: signal::Sender<u64>,
    /// One compile at a time asks this watcher.
    turn: tokio::sync::Mutex<()>,
    child: Mutex<Option<Child>>,
    /// Ends it with this program, a crash or a forced quit included; elsewhere `on_exit` does, at a normal exit.
    #[cfg(windows)]
    _job: Option<spectrum_core::EndingJob>,
}

enum Change {
    /// The deps file isn't written yet (just after the compile's output).
    Pending,
    /// Can't tell.
    Unknown,
    /// The latest time a file the last compile used changed (ms since the epoch).
    At(f64),
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn epoch_ms(time: SystemTime) -> f64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

fn now_ms() -> f64 {
    epoch_ms(SystemTime::now())
}

fn modified_ms(path: &Path) -> Option<f64> {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .map(epoch_ms)
}

fn ms(duration_ms: f64) -> Duration {
    Duration::from_secs_f64(duration_ms.max(0.0) / 1000.0)
}

/// A whole PDF ends with `%%EOF` (and maybe white space).
fn complete_pdf(bytes: &[u8]) -> bool {
    let tail = &bytes[bytes.len().saturating_sub(32)..];
    let text: String = tail.iter().map(|&b| char::from(b)).collect();
    text.trim_end().ends_with("%%EOF")
}

/// Stops the kept Typst of the project at `root`, or with `None` every one (the app quitting, a Typst version
/// being installed or removed). Call it when a project closes. It returns once each is told to stop.
pub fn stop_typst_watch(root: Option<&Path>) {
    let stopping: Vec<Arc<Watcher>> = {
        let mut map = lock(&WATCHERS);
        let roots: Vec<PathBuf> = map
            .keys()
            .filter(|k| root.is_none_or(|r| k.as_path() == r))
            .cloned()
            .collect();
        roots.iter().filter_map(|r| map.remove(r)).collect()
    };
    for watcher in stopping {
        watcher.kill();
    }
}

impl Watcher {
    fn kill(&self) {
        if let Some(child) = lock(&self.child).as_mut() {
            let _ = child.start_kill();
        }
    }

    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut lock(&self.state));
        self.changes.send_modify(|n| *n = n.wrapping_add(1));
    }

    /// The compile whose output was being collected has ended.
    fn finish(&self, collected: &mut Option<Vec<String>>, outcome: &str) {
        let Some(lines) = collected.take() else {
            return;
        };
        let log = lines.join("\n").trim_matches('\n').to_owned();
        self.update(|s| {
            let now = now_ms();
            s.compiling = false;
            s.first_done.get_or_insert(now);
            let n = s.last.as_ref().map_or(0, |l| l.n + 1);
            s.last = Some(Last {
                outcome: outcome.to_owned(),
                started_at: s.started_at,
                finished_at: now,
                log,
                n,
            });
        });
    }

    fn last_change(&self, last: &Last) -> Change {
        let written = modified_ms(&self.deps).is_some_and(|m| m >= last.started_at - MARGIN_MS);
        if !written {
            return if now_ms() < last.finished_at + NOTICE_MS {
                Change::Pending
            } else {
                Change::Unknown
            };
        }
        let inputs: Vec<String> = std::fs::read(&self.deps)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| {
                v.get("inputs")?.as_array().map(|list| {
                    list.iter()
                        .filter_map(|i| i.as_str().map(str::to_owned))
                        .collect()
                })
            })
            .unwrap_or_default();
        if inputs.is_empty() {
            return Change::Unknown;
        }
        lock(&self.state).inputs = inputs.len();
        let mut latest: f64 = 0.0;
        for input in inputs {
            // gone, at a time this can't know
            let Some(at) = modified_ms(&self.cwd.join(input)) else {
                return Change::Unknown;
            };
            // a file system that keeps whole seconds (FAT) may have rounded the time down by up to 2 s
            let rounded = if at % 1000.0 == 0.0 { 2000.0 } else { 0.0 };
            latest = latest.max(at + rounded);
        }
        Change::At(latest)
    }
}

/// Takes the watcher out of the list (if it is still the project's) and stops it.
fn stop(root: &Path, watcher: &Arc<Watcher>) {
    {
        let mut map = lock(&WATCHERS);
        if map.get(root).is_some_and(|w| Arc::ptr_eq(w, watcher)) {
            map.remove(root);
        }
    }
    watcher.kill();
}

/// Stops every watcher as the program exits. It only tries the locks, so a thread holding one can't hold up the exit.
#[cfg(unix)]
pub(super) fn stop_at_exit() {
    let Ok(map) = WATCHERS.try_lock() else {
        return;
    };
    for watcher in map.values() {
        if let Ok(mut child) = watcher.child.try_lock()
            && let Some(child) = child.as_mut()
        {
            let _ = child.start_kill();
        }
    }
}

/// Removes watchers' folders a day old: each quit leaves the last one's, and no watcher runs so long unused. Were
/// one in use, its next compile would only run in a fresh Typst.
fn sweep(dir: &Path) {
    const OLD_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let ours = name
            .to_str()
            .and_then(|n| n.split_once('-'))
            .is_some_and(|(pid, n)| pid.parse::<u32>().is_ok() && n.parse::<u64>().is_ok());
        let folder = entry.path();
        if !ours || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let used = [
            folder.clone(),
            folder.join("out.pdf"),
            folder.join("deps.json"),
        ]
        .iter()
        .filter_map(|p| modified_ms(p))
        .fold(0.0, f64::max);
        if used > 0.0 && now_ms() - used > OLD_MS {
            let _ = std::fs::remove_dir_all(&folder);
        }
    }
}

fn start(spec: &Spec<'_>, key: String) -> std::io::Result<Arc<Watcher>> {
    static SWEPT: std::sync::Once = std::sync::Once::new();
    SWEPT.call_once(|| {
        let dir = spec.dir.to_path_buf();
        tokio::task::spawn_blocking(move || sweep(&dir));
    });
    #[cfg(unix)]
    super::on_exit::register();
    let dir = spec.dir.join(format!(
        "{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let pdf = dir.join("out.pdf");
    let deps = dir.join("deps.json");
    let mut command = tokio::process::Command::new(spec.executable);
    command
        .arg("watch")
        .args(&spec.args)
        .arg("--deps")
        .arg(&deps)
        .arg(&pdf)
        .current_dir(process::working_dir(spec.cwd))
        .env_clear()
        .envs(spec.env.without_secrets().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    process::no_window(&mut command);
    let mut child = command.spawn()?;
    #[cfg(windows)]
    let job = process::ending_job(&child);
    let Some(stderr) = child.stderr.take() else {
        let _ = child.start_kill();
        return Err(std::io::Error::other("no output pipe"));
    };
    let watcher = Arc::new(Watcher {
        key,
        dir,
        pdf,
        deps,
        cwd: spec.cwd.to_path_buf(),
        state: Mutex::default(),
        changes: signal::channel(0).0,
        turn: tokio::sync::Mutex::new(()),
        child: Mutex::new(Some(child)),
        #[cfg(windows)]
        _job: job,
    });
    tokio::spawn(read(spec.root.to_path_buf(), Arc::clone(&watcher), stderr));
    Ok(watcher)
}

/// One line of output (without its line break), or `None` at its end. `buf` keeps what a cancelled read had.
async fn next_line(reader: &mut BufReader<ChildStderr>, buf: &mut Vec<u8>) -> Option<String> {
    match reader.read_until(b'\n', buf).await {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            let line = String::from_utf8_lossy(buf)
                .trim_end_matches(['\n', '\r'])
                .to_owned();
            buf.clear();
            Some(line)
        }
    }
}

/// Follows the watcher's output: each compile's output starts with `watching …` and `writing to …`, then
/// `compiling ...`, then those two lines again before its status and diagnostics.
async fn read(root: PathBuf, watcher: Arc<Watcher>, stderr: ChildStderr) {
    let mut reader = BufReader::new(stderr);
    let mut buf = Vec::new();
    let mut collected: Option<Vec<String>> = None;
    let mut outcome = String::new();
    loop {
        let next = if collected.is_some() {
            if let Ok(next) = tokio::time::timeout(QUIET, next_line(&mut reader, &mut buf)).await {
                next
            } else {
                watcher.finish(&mut collected, &outcome);
                continue;
            }
        } else {
            next_line(&mut reader, &mut buf).await
        };
        let Some(line) = next else { break };
        let status = STATUS.captures(&line);
        let compiling = status.as_ref().is_some_and(|c| c.get(1).is_some());
        if compiling || line.starts_with("watching ") || line.starts_with("writing to ") {
            watcher.finish(&mut collected, &outcome);
            if compiling {
                watcher.update(|s| {
                    s.compiling = true;
                    s.started_at = now_ms();
                });
            }
        } else if let Some(said) = status.and_then(|c| c.get(2)) {
            said.as_str().clone_into(&mut outcome);
            collected = Some(Vec::new());
        } else if let Some(lines) = collected.as_mut() {
            lines.push(line);
        }
    }
    tracing::debug!(root = %root.display(), "typst watch ended");
    watcher.update(|s| s.exited = true);
    stop(&root, &watcher);
    let child = lock(&watcher.child).take();
    if let Some(mut child) = child {
        let _ = child.start_kill();
        let _ = child.wait().await;
    }
    let _ = std::fs::remove_dir_all(&watcher.dir);
}

/// The project's watcher's compile of the files as they are now, or `None` to compile in a fresh Typst.
pub(super) async fn compile(spec: Spec<'_>, cancel: &CancelToken) -> Option<Watched> {
    if cancel.is_cancelled() {
        return Some(Watched::Stopped);
    }
    let key = format!(
        "{:?}",
        (
            spec.executable,
            &spec.args,
            spec.cwd,
            spec.env.get("TYPST_PACKAGE_CACHE_PATH")
        )
    );
    let watcher = {
        let mut map = lock(&WATCHERS);
        match map.get(spec.root) {
            Some(w) if w.key == key && !lock(&w.state).exited => Arc::clone(w),
            other => {
                // another document, Typst version, inputs or fonts
                if let Some(old) = other {
                    old.kill();
                }
                map.remove(spec.root);
                match start(&spec, key) {
                    Ok(w) => {
                        map.insert(spec.root.to_path_buf(), Arc::clone(&w));
                        w
                    }
                    Err(e) => {
                        tracing::warn!("typst watch couldn't start: {e}");
                        return None;
                    }
                }
            }
        }
    };
    let _turn = watcher.turn.lock().await;
    let result = settle(spec.root, &watcher, cancel).await;
    idle_timer(spec.root, &watcher);
    result
}

/// Stops the watcher after [`IDLE`] without another compile.
fn idle_timer(root: &Path, watcher: &Arc<Watcher>) {
    let used = {
        let mut state = lock(&watcher.state);
        state.used += 1;
        state.used
    };
    let weak: Weak<Watcher> = Arc::downgrade(watcher);
    let root = root.to_path_buf();
    tokio::spawn(async move {
        tokio::time::sleep(IDLE).await;
        if let Some(watcher) = weak.upgrade()
            && lock(&watcher.state).used == used
        {
            stop(&root, &watcher);
        }
    });
}

async fn settle(root: &Path, watcher: &Arc<Watcher>, cancel: &CancelToken) -> Option<Watched> {
    let deadline = Instant::now() + DEFAULT_LIMIT;
    let mut changes = watcher.changes.subscribe();
    loop {
        if cancel.is_cancelled() {
            stop(root, watcher);
            return Some(Watched::Stopped);
        }
        let (exited, compiling, last) = {
            let s = lock(&watcher.state);
            (s.exited, s.compiling, s.last.clone())
        };
        if exited {
            return None;
        }
        let now = Instant::now();
        if now >= deadline {
            stop(root, watcher);
            return Some(Watched::TimedOut);
        }
        let mut wait = deadline - now;
        if let (false, Some(last)) = (compiling, last) {
            match watcher.last_change(&last) {
                Change::Unknown => return None,
                // a time ahead of this computer's clock (a sync app's) can't be compared; by a millisecond it is
                // only one Spectrum wrote just now (the page colour's file)
                Change::At(at) if at > now_ms() + 1.0 => return None,
                Change::At(at) if last.started_at > at + MARGIN_MS => {
                    if last.outcome == "with errors" {
                        return Some(Watched::Done {
                            code: 1,
                            log: last.log,
                            pdf: None,
                        });
                    }
                    let pdf = std::fs::read(&watcher.pdf).ok();
                    // a compile begun meanwhile may have been writing it: that one's result, then
                    let moved = {
                        let s = lock(&watcher.state);
                        s.compiling || s.last.as_ref().map(|l| l.n) != Some(last.n)
                    };
                    if moved {
                        continue;
                    }
                    // ponytail: one that began writing before its output said so is caught only by the PDF's end
                    return pdf.filter(|b| complete_pdf(b)).map(|pdf| Watched::Done {
                        code: 0,
                        log: last.log,
                        pdf: Some(pdf),
                    });
                }
                Change::Pending => wait = Duration::from_millis(15),
                Change::At(at) => {
                    let now = now_ms();
                    if now > at + NOTICE_MS {
                        // It missed a change, and this compile runs in a fresh Typst. While it was still setting
                        // its watches that says nothing against it: it is kept, and hears the next change. One
                        // that had its time and didn't hear a change since is deaf (its folder was replaced): a new
                        // one next time
                        let deaf = {
                            let mut s = lock(&watcher.state);
                            #[allow(clippy::cast_precision_loss, reason = "a count of files")]
                            let warm = s.first_done.unwrap_or(0.0)
                                + WARM_MS.max(s.inputs as f64 * WARM_PER_INPUT_MS);
                            if now < warm {
                                s.missed = Some(at);
                                false
                            } else {
                                s.missed != Some(at)
                            }
                        };
                        if deaf {
                            stop(root, watcher);
                        }
                        return None;
                    }
                    wait = wait.min(ms(at + NOTICE_MS - now));
                }
            }
        }
        tokio::select! {
            _ = changes.changed() => {}
            () = tokio::time::sleep(wait.max(Duration::from_millis(10))) => {}
            () = cancel.cancelled() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sweep_takes_only_watchers_folders_left_a_day_ago() {
        let dir = tempfile::tempdir().unwrap();
        let old = SystemTime::now() - Duration::from_hours(25);
        let age = |path: &Path| {
            let file = std::fs::File::open(path).unwrap();
            file.set_modified(old).unwrap();
        };
        for name in ["12-0", "12-1", "34-0", "notes", "12-x"] {
            let folder = dir.path().join(name);
            std::fs::create_dir(&folder).unwrap();
            std::fs::write(folder.join("out.pdf"), "%PDF").unwrap();
            if name != "12-1" {
                age(&folder.join("out.pdf"));
            }
            if name != "34-0" {
                age(&folder);
            }
        }
        sweep(dir.path());
        let left = |name: &str| dir.path().join(name).is_dir();
        assert!(!left("12-0"), "a day old");
        assert!(left("12-1"), "its PDF is new");
        assert!(left("34-0"), "the folder is new");
        assert!(left("notes") && left("12-x"), "not a watcher's");
    }

    #[test]
    fn status_lines_and_pdf_ends() {
        let c = STATUS.captures("[19:04:00] compiled with errors").unwrap();
        assert_eq!(&c[2], "with errors");
        assert!(
            STATUS
                .captures("[19:04:00] compiling ...")
                .unwrap()
                .get(1)
                .is_some()
        );
        assert!(
            STATUS
                .captures("[19:04:01] compiled successfully in 745.58 µs")
                .is_some()
        );
        assert!(complete_pdf(b"%PDF-1.7 ... %%EOF\n"));
        assert!(!complete_pdf(b"%PDF-1.7 ... obj"));
        assert!(!complete_pdf(b""));
    }
}
