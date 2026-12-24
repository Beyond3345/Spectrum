//! One program of a compile, as 2.8's `runSpawn`: in its own process group (on Windows its own tree, with no
//! console window), its output streamed line by line, stopped with everything it started on a time limit, a
//! cancel, or when the compile is dropped.

#[cfg(unix)]
mod unix;

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, watch};

use spectrum_core::notice_text;
use spectrum_core::notices::compile::Key as K;

use crate::{CompileError, CompileEvent};

/// Windows' `CREATE_NO_WINDOW`: every child process gets it, or each would flash a console window.
#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A compile's log is kept to this many bytes; every line still streams. Past it, the middle goes: the start says
/// what ran, and the end holds the last pass, which the errors and warnings are read from.
pub(crate) const MAX_LOG_BYTES: usize = 500_000;
const LOG_HEAD: usize = 100_000;
const LOG_TAIL: usize = 300_000;

/// A compile that prints more than this is stopped: it is in a loop.
const MAX_OUTPUT_BYTES: usize = 200_000_000;

/// A longer line comes in pieces, so output without a line break can't fill the memory.
const MAX_LINE_BYTES: usize = 64 * 1024;

/// Lines read and not yet taken, at most: past it the program waits.
const LINES_WAITING: usize = 1024;

/// Stops a compile: [`CancelToken::cancel`] from anywhere, and every program it runs is killed with what it
/// started.
#[derive(Debug, Clone)]
pub struct CancelToken {
    sender: std::sync::Arc<watch::Sender<bool>>,
}

impl Default for CancelToken {
    fn default() -> Self {
        Self::new()
    }
}

impl CancelToken {
    pub fn new() -> Self {
        Self {
            sender: std::sync::Arc::new(watch::channel(false).0),
        }
    }

    pub fn cancel(&self) {
        self.sender.send_replace(true);
    }

    pub fn is_cancelled(&self) -> bool {
        *self.sender.borrow()
    }

    /// The same token (a clone of it), not just one in the same state.
    pub(crate) fn same(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.sender, &other.sender)
    }

    /// Returns once it is cancelled.
    pub async fn cancelled(&self) {
        let mut receiver = self.sender.subscribe();
        // the sender lives as long as self, so this only returns once cancelled
        let _ = receiver.wait_for(|stopped| *stopped).await;
    }
}

/// The environment a compile's programs get, with Windows' case-blind names (`Path`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Env(Vec<(OsString, OsString)>);

impl Env {
    /// This process's environment without any key, token, secret, password or credential: a document reads
    /// them with `kpsewhich -var-value` or Lua's `os.getenv`, and a filter or plot as easily.
    pub(crate) fn safe_system() -> Self {
        Self(
            std::env::vars_os()
                .filter(|(name, _)| !secret_name(name))
                .collect(),
        )
    }

    fn same(a: &OsStr, b: &OsStr) -> bool {
        if cfg!(windows) {
            a.to_string_lossy()
                .eq_ignore_ascii_case(&b.to_string_lossy())
        } else {
            a == b
        }
    }

    pub(crate) fn get(&self, name: &str) -> Option<&OsStr> {
        self.0
            .iter()
            .find(|(k, _)| Self::same(k, OsStr::new(name)))
            .map(|(_, v)| v.as_os_str())
    }

    pub(crate) fn set(&mut self, name: &str, value: impl Into<OsString>) {
        let value = value.into();
        match self
            .0
            .iter_mut()
            .find(|(k, _)| Self::same(k, OsStr::new(name)))
        {
            Some(slot) => slot.1 = value,
            None => self.0.push((name.into(), value)),
        }
    }

    pub(crate) fn path(&self) -> OsString {
        self.get("PATH")
            .map(OsStr::to_os_string)
            .unwrap_or_default()
    }

    pub(crate) fn without_secrets(&self) -> impl Iterator<Item = &(OsString, OsString)> {
        self.0.iter().filter(|(name, _)| !secret_name(name))
    }
}

fn secret_name(name: &OsStr) -> bool {
    let upper = name.to_string_lossy().to_uppercase();
    ["KEY", "TOKEN", "SECRET", "PASSWORD", "CREDENTIAL"]
        .iter()
        .any(|word| upper.contains(word))
}

/// Gives a Windows child no console window; nothing elsewhere.
pub fn no_window(command: &mut tokio::process::Command) {
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    #[cfg(not(windows))]
    let _ = command;
}

/// Kills a process group (Unix: the child was its leader) or, on Windows, the tree under the process.
pub fn kill_group(pid: u32) {
    #[cfg(unix)]
    unix::kill_group(pid);
    #[cfg(windows)]
    drop(taskkill(pid));
}

/// Windows has no process groups: taskkill walks the tree down from the child, so only while it still runs.
#[cfg(windows)]
fn taskkill(pid: u32) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("taskkill")
        .args(["/pid", &pid.to_string(), "/t", "/f"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
}

/// Ends `child`, and what it starts from now on, when the job is dropped or this program ends in any way.
#[cfg(windows)]
pub(crate) fn ending_job(child: &tokio::process::Child) -> Option<spectrum_core::EndingJob> {
    spectrum_core::EndingJob::holding(child)
        .inspect_err(|e| tracing::warn!("a program isn't tied to Spectrum: {e}"))
        .ok()
}

/// Kills the group when dropped, so a compile future dropped mid-pass leaves nothing running; also when this
/// program ends with the group still running: on a Mac or Linux when it exits (`unix::kill_at_exit`), on Windows
/// however it ends ([`ending_job`]).
struct GroupGuard {
    pid: Option<u32>,
    #[cfg(windows)]
    job: Option<spectrum_core::EndingJob>,
}

impl GroupGuard {
    fn new(child: &tokio::process::Child) -> Self {
        let pid = child.id();
        #[cfg(unix)]
        if let Some(pid) = pid {
            unix::kill_at_exit(pid);
        }
        Self {
            pid,
            #[cfg(windows)]
            job: ending_job(child),
        }
    }

    /// Kills the program and what it started; the program is still waited for.
    fn kill(&mut self) {
        #[cfg(windows)]
        if self.job.take().is_some() {
            self.pid = None;
        }
        if let Some(pid) = self.pid {
            kill_group(pid);
        }
    }

    /// The program ended by itself: what it left running goes too. Its number may be another's by now, which
    /// taskkill would end.
    fn ended(mut self) {
        if cfg!(windows) {
            self.pid = None;
        }
    }
}

impl Drop for GroupGuard {
    fn drop(&mut self) {
        // on Windows the job, dropped next, ends them all
        #[cfg(windows)]
        if self.job.is_some() {
            return;
        }
        if let Some(pid) = self.pid.take() {
            #[cfg(unix)]
            {
                kill_group(pid);
                unix::ended(pid);
            }
            // waited for: the child, which is dropped next, ends at once, and what it started can't be found after
            #[cfg(windows)]
            let _ = taskkill(pid).and_then(|mut done| done.wait());
        }
    }
}

/// The log of a compile: each line goes to the window as it comes, and into the kept log, whose middle is left out
/// past [`MAX_LOG_BYTES`].
#[derive(Debug)]
pub(crate) struct LogSink {
    events: Option<mpsc::UnboundedSender<CompileEvent>>,
    pub(crate) log: String,
    /// What the compile may still print.
    room: usize,
}

impl Default for LogSink {
    fn default() -> Self {
        Self::new(None)
    }
}

impl LogSink {
    pub(crate) fn new(events: Option<mpsc::UnboundedSender<CompileEvent>>) -> Self {
        Self {
            events,
            log: String::new(),
            room: MAX_OUTPUT_BYTES,
        }
    }

    /// Whether the compile printed more than [`MAX_OUTPUT_BYTES`].
    pub(crate) fn is_full(&self) -> bool {
        self.room == 0
    }

    /// One line of output (or of Spectrum's own, `[spectrum note] ...`).
    pub(crate) fn line(&mut self, text: &str) {
        if let Some(events) = &self.events {
            let _ = events.send(CompileEvent::Output(text.to_owned()));
        }
        self.room = self.room.saturating_sub(text.len() + 1);
        self.log.push_str(text);
        self.log.push('\n');
        if self.log.len() > MAX_LOG_BYTES {
            self.leave_out_the_middle();
        }
    }

    fn leave_out_the_middle(&mut self) {
        let log = &self.log;
        let head = log.floor_char_boundary(LOG_HEAD);
        let head = log[..head].rfind('\n').map_or(head, |at| at + 1);
        let tail = log.ceil_char_boundary(log.len() - LOG_TAIL);
        // a line longer than the whole tail is cut inside
        let tail = log[tail..log.len() - 1]
            .find('\n')
            .map_or(tail, |at| tail + at + 1);
        // where the last pass began, so the log's reader still knows the passes apart
        let (mut ended, mut began) = (None, None);
        for line in log[head..tail].lines() {
            if crate::log_parser::starts_pass(line) {
                began = Some((ended, line));
            } else if crate::log_parser::ends_pass(line) {
                ended = Some(line);
            }
        }
        let mut kept =
            "[spectrum note] This log is very long, so its middle is left out here.\n".to_owned();
        for line in began
            .into_iter()
            .flat_map(|(ended, began)| ended.into_iter().chain([began]))
        {
            kept.push_str(&line[..line.floor_char_boundary(1000)]);
            kept.push('\n');
        }
        self.log.replace_range(head..tail, &kept);
    }

    pub(crate) fn event(&self, event: CompileEvent) {
        if let Some(events) = &self.events {
            let _ = events.send(event);
        }
    }
}

/// One program to run.
pub(crate) struct Spawn<'a> {
    pub(crate) program: &'a Path,
    pub(crate) args: Vec<OsString>,
    pub(crate) cwd: &'a Path,
    pub(crate) env: &'a Env,
    pub(crate) limit: Duration,
    pub(crate) stdin: Option<Vec<u8>>,
    /// macOS: the sandbox-exec profile the program and what it starts run under.
    pub(crate) profile: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Exit {
    /// `None` when it was killed.
    pub(crate) code: Option<i32>,
    /// Killed at its time limit, or because it printed too much ([`LogSink::is_full`]).
    pub(crate) timed_out: bool,
    pub(crate) stopped: bool,
}

/// Runs one program to its end, a time limit or a cancel. `program` that is a bare name is looked up on the
/// environment's PATH first (on Windows never in the working folder), so a missing one is
/// [`CompileError::NotFound`].
pub(crate) async fn run(
    spawn: Spawn<'_>,
    sink: &mut LogSink,
    cancel: &CancelToken,
) -> Result<Exit, CompileError> {
    if cancel.is_cancelled() {
        return Ok(Exit {
            code: None,
            timed_out: false,
            stopped: true,
        });
    }
    let program = resolve(spawn.program, spawn.env)?;
    let mut command = command_for(&program, spawn.args, spawn.profile);
    command
        .current_dir(working_dir(spawn.cwd))
        .env_clear()
        .envs(spawn.env.without_secrets().map(|(k, v)| (k, v)))
        .stdin(if spawn.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
    no_window(&mut command);
    let mut child = command.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            CompileError::NotFound(name_of(spawn.program))
        } else {
            CompileError::io("couldn't start", &program, e)
        }
    })?;
    // after the child, so it is dropped before it
    let mut guard = GroupGuard::new(&child);
    if let (Some(input), Some(mut pipe)) = (spawn.stdin, child.stdin.take()) {
        // a program that never reads it closes the pipe first
        tokio::spawn(async move {
            let _ = pipe.write_all(&input).await;
        });
    }
    let (tx, mut rx) = mpsc::channel(LINES_WAITING);
    let readers = [
        child
            .stdout
            .take()
            .map(|out| tokio::spawn(lines(out, tx.clone()))),
        child
            .stderr
            .take()
            .map(|err| tokio::spawn(lines(err, tx.clone()))),
    ];
    drop(tx);

    let deadline = tokio::time::sleep(spawn.limit);
    tokio::pin!(deadline);
    let (mut timed_out, mut stopped) = (false, false);
    let status = loop {
        tokio::select! {
            Some(line) = rx.recv() => {
                sink.line(&line);
                if sink.is_full() && !timed_out {
                    timed_out = true;
                    guard.kill();
                }
            }
            status = child.wait() => break status,
            () = &mut deadline, if !timed_out => {
                timed_out = true;
                guard.kill();
            }
            () = cancel.cancelled(), if !stopped => {
                stopped = true;
                guard.kill();
            }
        }
    };
    // what it left running would hold the pipes open; the output still drains into the log
    guard.ended();
    let drain = async {
        while let Some(line) = rx.recv().await {
            sink.line(&line);
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(2), drain).await;
    for reader in readers.into_iter().flatten() {
        reader.abort();
    }
    let status = status.map_err(|e| CompileError::io("couldn't wait for", &program, e))?;
    if timed_out && sink.is_full() {
        sink.line(&format!(
            "\n[spectrum] {}",
            notice_text(K::CompilePrintsTooMuch)
        ));
    } else if timed_out {
        sink.line(&format!(
            "\n[spectrum] {} was stopped after {}s.",
            name_of(spawn.program),
            spawn.limit.as_secs()
        ));
    }
    Ok(Exit {
        code: if timed_out || stopped {
            None
        } else {
            status.code()
        },
        timed_out,
        stopped: stopped && !timed_out,
    })
}

async fn lines(stream: impl AsyncRead + Unpin, tx: mpsc::Sender<String>) {
    let send = async |line: &[u8]| {
        let text = String::from_utf8_lossy(line);
        tx.send(text.trim_end_matches(['\n', '\r']).to_owned())
            .await
            .is_ok()
    };
    let mut reader = BufReader::new(stream);
    let mut buf = Vec::new();
    loop {
        let read = reader.fill_buf().await.unwrap_or_default();
        if read.is_empty() {
            if !buf.is_empty() {
                send(&buf).await;
            }
            return;
        }
        let ends = read.iter().position(|b| *b == b'\n').map(|at| at + 1);
        let n = ends.unwrap_or(read.len());
        buf.extend_from_slice(&read[..n]);
        reader.consume(n);
        while let Some(at) = next_file(&buf) {
            if !send(&buf[..at]).await {
                return;
            }
            buf.drain(..=at);
        }
        if ends.is_none() {
            if buf.len() > MAX_LINE_BYTES {
                // never inside a letter
                let at = (buf.len() - 4..buf.len())
                    .rev()
                    .find(|at| buf[*at] & 0xC0 != 0x80)
                    .unwrap_or(buf.len());
                if !send(&buf[..at]).await {
                    return;
                }
                buf.drain(..at);
            }
            continue;
        }
        if let Some(end) = broken_letter(&buf) {
            buf.truncate(end);
        } else {
            if !send(&buf).await {
                return;
            }
            buf.clear();
        }
    }
}

/// The space before the next file or page in a line of the files TeX opens and the pages it writes, once the line
/// has TeX's usual width. TeX was asked not to break its lines, and this one can go on for a whole pass: taken
/// in pieces, it says how far the compile is, and can be read in the log.
fn next_file(line: &[u8]) -> Option<usize> {
    let first = line.iter().find(|b| **b != b' ')?;
    if !b"()[<{".contains(first) {
        return None;
    }
    let from = crate::log_parser::wrapped::WIDTH;
    let rest = line.get(from..)?;
    let opens = |next: &[u8]| match next {
        [b' ', b'(', b'/' | b'"', ..] | [b' ', b'(', b'.', b'/', ..] => true,
        [b' ', b'(', drive, b':', ..] => drive.is_ascii_alphabetic(),
        [b' ', b'[', page, ..] => page.is_ascii_digit(),
        _ => false,
    };
    (0..rest.len())
        .find(|at| opens(&rest[*at..]))
        .map(|at| from + at)
}

/// Where a line ends that pdfTeX or `LuaTeX` broke inside a letter, as they break lines at 79 bytes
/// (`log_parser::wrapped`).
fn broken_letter(line: &[u8]) -> Option<usize> {
    let line = line.strip_suffix(b"\n")?;
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let n = line.len();
    let half = |k: usize| {
        std::str::from_utf8(&line[n - k..])
            .is_err_and(|e| e.valid_up_to() == 0 && e.error_len().is_none())
    };
    (n > 0 && n.is_multiple_of(crate::log_parser::wrapped::WIDTH) && (1..=3).any(half)).then_some(n)
}

fn name_of(program: &Path) -> String {
    program.file_stem().map_or_else(
        || program.display().to_string(),
        |s| s.to_string_lossy().into_owned(),
    )
}

fn resolve(program: &Path, env: &Env) -> Result<PathBuf, CompileError> {
    if program.is_absolute() {
        return Ok(program.to_path_buf());
    }
    crate::engines::find_executable(&program.to_string_lossy(), &env.path())
        .ok_or_else(|| CompileError::NotFound(name_of(program)))
}

#[cfg(target_os = "macos")]
const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

fn command_for(
    program: &Path,
    args: Vec<OsString>,
    profile: Option<&str>,
) -> tokio::process::Command {
    if let Some(profile) = profile {
        #[cfg(target_os = "macos")]
        {
            let mut command = tokio::process::Command::new(SANDBOX_EXEC);
            command.arg("-p").arg(profile).arg(program).args(args);
            return command;
        }
        #[cfg(not(target_os = "macos"))]
        let _ = profile;
    }
    #[cfg(windows)]
    if is_batch(program) {
        let mut command = tokio::process::Command::new(
            std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into()),
        );
        command.raw_arg(batch_line(program, &args));
        return command;
    }
    let mut command = tokio::process::Command::new(program);
    command.args(args);
    command
}

/// `CreateProcess` needs the extended-length form for a working folder beyond `MAX_PATH`.
pub(crate) fn working_dir(cwd: &Path) -> PathBuf {
    if cfg!(windows) && cwd.as_os_str().len() >= 248 && !cwd.to_string_lossy().starts_with(r"\\?\")
    {
        let text = cwd.to_string_lossy();
        return match text.strip_prefix(r"\\") {
            Some(unc) => PathBuf::from(format!(r"\\?\UNC\{unc}")),
            None => PathBuf::from(format!(r"\\?\{text}")),
        };
    }
    cwd.to_path_buf()
}

#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows only; tested everywhere")
)]
fn is_batch(program: &Path) -> bool {
    program
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd"))
}

/// cmd.exe reads its own command line: each argument quoted, then its specials caret-escaped, `%` too
/// (cross-spawn's way, as 2.8 ran a batch file). Passed verbatim after `/d /s /c`.
/// ponytail: a batch file that turns on delayed expansion still expands !name! in its arguments
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows only; tested everywhere")
)]
fn batch_line(program: &Path, args: &[OsString]) -> String {
    let escape = |s: &str| {
        let mut out = String::with_capacity(s.len());
        for c in s.chars() {
            if "()][%!^\"`<>&|;, *?".contains(c) {
                out.push('^');
            }
            out.push(c);
        }
        out
    };
    let parts: Vec<String> = std::iter::once(escape(&program.to_string_lossy()))
        .chain(
            args.iter()
                .map(|a| escape(&format!("\"{}\"", a.to_string_lossy()))),
        )
        .collect();
    format!("/d /s /c \"{}\"", parts.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_never_reach_a_compile() {
        let mut env = Env::default();
        env.set("PATH", "/bin");
        env.set("OPENAI_API_KEY", "x");
        env.set("GITHUB_TOKEN", "x");
        env.set("db_password", "x");
        env.set("TEXINPUTS", ".:");
        let kept: Vec<_> = env
            .without_secrets()
            .map(|(k, _)| k.to_string_lossy().into_owned())
            .collect();
        assert_eq!(kept, ["PATH", "TEXINPUTS"]);
        env.set("PATH", "/usr/bin");
        assert_eq!(env.path(), OsString::from("/usr/bin"));
    }

    /// compile-07: the end is what the errors are read from, so it is the middle that goes.
    #[test]
    fn log_keeps_its_cap_its_start_and_its_end_but_streams_every_line() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut sink = LogSink::new(Some(tx));
        sink.line("first");
        sink.line(&"é".repeat(MAX_LOG_BYTES));
        assert!(sink.log.len() <= MAX_LOG_BYTES);
        sink.line("after");
        assert!(sink.log.starts_with("first\n"));
        assert!(sink.log.ends_with("é\nafter\n"));
        let mut count = 0;
        while rx.try_recv().is_ok() {
            count += 1;
        }
        assert_eq!(count, 3);
    }

    /// compile-07: a last pass longer than what is kept still counts as the last one.
    #[test]
    fn a_long_logs_last_pass_is_still_known() {
        let mut sink = LogSink::default();
        for pass in 1..=3 {
            sink.line("This is pdfTeX, Version 3.14 (TeX Live)");
            sink.line(&format!("Pass {pass} begins."));
            for n in 0..20_000 {
                sink.line(&format!("A line of pass {pass}, number {n}, of the log."));
            }
            sink.line(&format!("Pass {pass} ends."));
            sink.line("Transcript written on main.log.");
        }
        assert!(sink.log.len() <= MAX_LOG_BYTES);
        assert_eq!(sink.log.matches("its middle is left out").count(), 1);
        let last = crate::last_pass(&sink.log).join("\n");
        assert!(last.contains("Pass 3 ends.") && !last.contains("Pass 1 begins."));
    }

    #[test]
    fn batch_files_go_through_cmd_escaped() {
        assert!(is_batch(Path::new(r"C:\x\latexmk.BAT")));
        assert!(!is_batch(Path::new("pdflatex.exe")));
        let line = batch_line(
            Path::new(r"C:\Program Files\x.cmd"),
            &["a b".into(), "100%".into()],
        );
        assert_eq!(
            line,
            r#"/d /s /c "C:\Program^ Files\x.cmd ^"a^ b^" ^"100^%^"""#
        );
    }

    #[test]
    fn long_working_folders_get_the_extended_prefix_on_windows() {
        let long = format!(r"C:\{}", "a".repeat(260));
        let expected = if cfg!(windows) {
            format!(r"\\?\{long}")
        } else {
            long.clone()
        };
        assert_eq!(working_dir(Path::new(&long)), PathBuf::from(expected));
        assert_eq!(working_dir(Path::new("/short")), PathBuf::from("/short"));
    }

    #[tokio::test]
    async fn a_letter_broken_over_two_lines_is_whole_again() {
        let out = |bytes: Vec<u8>| async move {
            let (tx, mut rx) = mpsc::channel(LINES_WAITING);
            lines(bytes.as_slice(), tx).await;
            let mut all = Vec::new();
            while let Some(line) = rx.recv().await {
                all.push(line);
            }
            all
        };
        // as pdfTeX breaks it: 79 bytes to a line, whatever they are
        let text = format!("x{}", "变é".repeat(60));
        let broken: Vec<u8> = text.as_bytes().chunks(79).collect::<Vec<_>>().join(&b'\n');
        let got = out(broken).await;
        assert_eq!(got.concat(), text);
        // a line of files and pages comes in pieces, each before a file or a page; a message doesn't
        let files = "(./main.tex (/texmf/article.cls) (/texmf/a.sty) (/texmf/b.sty) (/texmf/c.sty (x) [y] z";
        let pages = " [1] [2] (./main.aux)";
        assert_eq!(
            out(format!("{files}{pages}\n").into_bytes()).await,
            [files, "[1] [2] (./main.aux)"]
        );
        let said = format!("LaTeX Warning: {}{pages}", "x".repeat(80));
        assert_eq!(out(said.clone().into_bytes()).await, [said]);
        // other half letters stay as they are, and nothing is lost at the end
        assert_eq!(out(b"caf\xe9\nb".to_vec()).await, ["caf\u{fffd}", "b"]);
        let mut cut = vec![b'x'; 78];
        cut.extend(b"\xe5\n");
        assert_eq!(out(cut).await, [format!("{}\u{fffd}", "x".repeat(78))]);
    }

    #[cfg(unix)]
    fn env_with_path() -> Env {
        let mut env = Env::default();
        env.set("PATH", "/bin:/usr/bin");
        env
    }

    /// compile-14: a loop that prints is stopped, and output without a line break comes in pieces.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_program_that_prints_without_end_is_stopped() {
        let env = env_with_path();
        for program in ["yes", "yes | tr -d '\\n'"] {
            let (tx, mut rx) = mpsc::unbounded_channel();
            let mut sink = LogSink::new(Some(tx));
            sink.room = 1_000_000;
            let started = std::time::Instant::now();
            let exit = run(
                Spawn {
                    program: Path::new("sh"),
                    args: vec!["-c".into(), program.into()],
                    cwd: Path::new("/"),
                    env: &env,
                    limit: Duration::from_secs(20),
                    stdin: None,
                    profile: None,
                },
                &mut sink,
                &CancelToken::new(),
            )
            .await
            .unwrap();
            assert!(exit.timed_out && sink.is_full(), "{program}");
            assert!(started.elapsed() < Duration::from_secs(15), "{program}");
            assert!(sink.log.contains(notice_text(K::CompilePrintsTooMuch)));
            while let Ok(CompileEvent::Output(line)) = rx.try_recv() {
                assert!(line.len() <= 2 * MAX_LINE_BYTES);
            }
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn output_streams_line_by_line_with_the_exit_code() {
        let env = env_with_path();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut sink = LogSink::new(Some(tx));
        let exit = run(
            Spawn {
                program: Path::new("sh"),
                args: vec!["-c".into(), "echo one; echo two >&2; cat; exit 3".into()],
                cwd: Path::new("/"),
                env: &env,
                limit: Duration::from_secs(10),
                stdin: Some(b"three\n".to_vec()),
                profile: None,
            },
            &mut sink,
            &CancelToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(exit.code, Some(3));
        let mut lines = Vec::new();
        while let Ok(CompileEvent::Output(line)) = rx.try_recv() {
            lines.push(line);
        }
        lines.sort();
        assert_eq!(lines, ["one", "three", "two"]);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_missing_program_is_not_found() {
        let env = env_with_path();
        let err = run(
            Spawn {
                program: Path::new("no-such-engine"),
                args: vec![],
                cwd: Path::new("/"),
                env: &env,
                limit: Duration::from_secs(1),
                stdin: None,
                profile: None,
            },
            &mut LogSink::default(),
            &CancelToken::new(),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, CompileError::NotFound(name) if name == "no-such-engine"));
    }

    /// compile-15: the helper a dropped compile's program started, here `ping` under `cmd`, holds its output
    /// file for as long as it runs.
    #[cfg(windows)]
    #[tokio::test]
    async fn dropping_a_run_ends_what_its_program_started() {
        let dir = tempfile::tempdir().unwrap();
        let held = dir.path().join("held.txt");
        let parent = dir.path().join("parent.cmd");
        std::fs::write(
            &parent,
            "@cmd /d /c \"ping -n 60 127.0.0.1 > held.txt\"\r\n",
        )
        .unwrap();
        let env = Env::safe_system();
        let (mut sink, cancel) = (LogSink::default(), CancelToken::new());
        let run = run(
            Spawn {
                program: &parent,
                args: vec![],
                cwd: dir.path(),
                env: &env,
                limit: Duration::from_mins(1),
                stdin: None,
                profile: None,
            },
            &mut sink,
            &cancel,
        );
        assert!(
            tokio::time::timeout(Duration::from_secs(3), run)
                .await
                .is_err()
        );
        let mut removed = Ok(());
        for _ in 0..20 {
            removed = std::fs::remove_file(&held);
            if removed.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(removed.is_ok(), "ping runs on: {removed:?}");
    }

    /// Whether a process is still alive (a zombie counts as gone).
    #[cfg(unix)]
    fn alive(pid: &str) -> bool {
        std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", pid])
            .output()
            .is_ok_and(|o| {
                let stat = String::from_utf8_lossy(&o.stdout);
                !stat.trim().is_empty() && !stat.trim().starts_with('Z')
            })
    }

    #[cfg(unix)]
    async fn grandchild_after(
        script: &str,
        limit: Duration,
        cancel_after: Option<Duration>,
    ) -> (Exit, String) {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("pid");
        let env = env_with_path();
        let cancel = CancelToken::new();
        if let Some(after) = cancel_after {
            let cancel = cancel.clone();
            tokio::spawn(async move {
                tokio::time::sleep(after).await;
                cancel.cancel();
            });
        }
        let started = std::time::Instant::now();
        let exit = run(
            Spawn {
                program: Path::new("sh"),
                args: vec![
                    "-c".into(),
                    format!("{script} echo $! > '{}'; wait", pid_file.display()).into(),
                ],
                cwd: dir.path(),
                env: &env,
                limit,
                stdin: None,
                profile: None,
            },
            &mut LogSink::default(),
            &cancel,
        )
        .await
        .unwrap();
        assert!(started.elapsed() < Duration::from_secs(10));
        let pid = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .to_owned();
        (exit, pid)
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn cancel_kills_the_whole_process_group() {
        let (exit, pid) = grandchild_after(
            "sleep 30 &",
            Duration::from_secs(60),
            Some(Duration::from_millis(300)),
        )
        .await;
        assert!(exit.stopped && !exit.timed_out && exit.code.is_none());
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            !alive(&pid),
            "the grandchild sleep {pid} outlived the cancel"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn the_time_limit_kills_the_whole_process_group() {
        let (exit, pid) = grandchild_after("sleep 30 &", Duration::from_millis(300), None).await;
        assert!(exit.timed_out && !exit.stopped);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(!alive(&pid));
    }

    /// Starts a program and exits with it running; run by the test below in a program of its own.
    #[cfg(unix)]
    #[test]
    #[ignore = "run by a_program_that_exits_leaves_nothing_running"]
    fn exits_with_a_program_running() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.spawn(grandchild_after("sleep 30 &", Duration::from_mins(1), None));
        std::thread::sleep(Duration::from_secs(1));
        let pids: Vec<String> = unix::RUNNING
            .lock()
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect();
        println!("left as it exits: {}", pids.join(" "));
        // as the app's quit does: nothing is dropped
        std::process::exit(0);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_exits_leaves_nothing_running() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "process::tests::exits_with_a_program_running",
                "--nocapture",
            ])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let pid = text
            .lines()
            .find_map(|l| {
                l.split_once("left as it exits: ")
                    .map(|(_, pid)| pid.trim())
            })
            .filter(|pid| pid.parse::<u32>().is_ok())
            .unwrap_or_else(|| panic!("{text}"));
        std::thread::sleep(Duration::from_millis(200));
        assert!(!alive(pid), "{pid} runs on");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn dropping_a_run_kills_its_group() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("pid");
        let env = env_with_path();
        let script = format!("sleep 30 & echo $! > '{}'; wait", pid_file.display());
        let cancel = CancelToken::new();
        let mut sink = LogSink::default();
        let fut = run(
            Spawn {
                program: Path::new("sh"),
                args: vec!["-c".into(), script.into()],
                cwd: dir.path(),
                env: &env,
                limit: Duration::from_secs(60),
                stdin: None,
                profile: None,
            },
            &mut sink,
            &cancel,
        );
        let _ = tokio::time::timeout(Duration::from_millis(400), fut).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        let pid = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .to_owned();
        assert!(!alive(&pid));
    }
}
