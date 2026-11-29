//! Reads, writes and deletes in an agent's copy, done inside the agent's own isolation (2.8's `agentFile`): an
//! agent can swap a checked path for a link while the host waits on the disk, so the host never touches the
//! copy itself while the agent may be running. The helper is `spectrum-tools file <op> <path>`, which can reach
//! only what the agent can.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{SandboxError, SpawnOptions, spawn_agent_process};

/// What an agent may be handed of a file through Spectrum, and what it may write through it.
const MAX_READ: u64 = 1024 * 1024;
const MAX_WRITE: usize = 50 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOp {
    /// A text file of at most 1 MB.
    Read,
    /// At most 50 MB, through a temp file and a rename.
    Write,
    Delete,
}

impl FileOp {
    fn word(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Delete => "delete",
        }
    }
}

/// Where the helper runs: the session's isolation, with nothing of the agent's settings or keys.
#[derive(Clone)]
pub struct FileHelper {
    /// `spectrum-tools`, beside the app.
    pub tools: PathBuf,
    /// The session's workspace, home and forbidden roots (and on Windows the worker); the command, arguments
    /// and environment are the helper's own.
    pub session: SpawnOptions,
}

fn failed(message: impl Into<String>) -> SandboxError {
    SandboxError::Refused(message.into())
}

/// Runs one file operation inside isolation, given ten seconds. A read gives the file's bytes.
pub async fn agent_file(
    helper: &FileHelper,
    op: FileOp,
    file: &Path,
    content: &[u8],
) -> Result<Vec<u8>, SandboxError> {
    let s = &helper.session;
    let mut child = spawn_agent_process(SpawnOptions {
        command: helper.tools.to_string_lossy().into_owned(),
        args: vec![
            "file".into(),
            op.word().into(),
            file.to_string_lossy().into_owned(),
        ],
        workspace: s.workspace.clone(),
        home: s.home.clone(),
        forbidden_roots: s.forbidden_roots.clone(),
        offline: true,
        windows_worker: s.windows_worker.clone(),
        windows_tier: s.windows_tier,
        ..SpawnOptions::default()
    })
    .await?;
    let run = async {
        let (mut stdin, mut stdout, mut stderr) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let feed = async {
            if let Some(mut stdin) = stdin.take() {
                let _ = stdin.write_all(content).await;
                let _ = stdin.shutdown().await;
            }
        };
        let (mut output, mut error) = (Vec::new(), Vec::new());
        let out = async {
            if let Some(out) = stdout.as_mut() {
                let _ = out.take(8 * MAX_READ).read_to_end(&mut output).await;
            }
        };
        let err = async {
            if let Some(err) = stderr.as_mut() {
                let _ = err.take(4000).read_to_end(&mut error).await;
            }
        };
        tokio::join!(feed, out, err);
        (child.wait().await, output, error)
    };
    let Ok((code, output, error)) = tokio::time::timeout(Duration::from_secs(10), run).await else {
        child.kill();
        return Err(failed("The isolated file operation timed out."));
    };
    if code != Some(0) {
        let said = String::from_utf8_lossy(&error).trim().to_owned();
        return Err(failed(if said.is_empty() {
            "The isolated file operation failed.".into()
        } else {
            said
        }));
    }
    Ok(output)
}

fn read(file: &Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(file).map_err(|e| e.to_string())?;
    if meta.len() > MAX_READ {
        return Err("File exceeds 1 MB.".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(MAX_READ + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_READ || bytes.contains(&0) {
        return Err("File is too large or is not text.".into());
    }
    Ok(bytes)
}

fn write(file: &Path) -> Result<(), String> {
    let mut bytes = Vec::new();
    std::io::stdin()
        .lock()
        .take(MAX_WRITE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_WRITE {
        return Err("File exceeds 50 MB.".into());
    }
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(format!(".spectrum-agent-{}", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let done = std::fs::write(&tmp, &bytes).and_then(|()| std::fs::rename(&tmp, file));
    let _ = std::fs::remove_file(&tmp);
    done.map_err(|e| e.to_string())
}

/// The helper's side, for `spectrum-tools file <read|write|delete> <path>`: the process's exit code.
pub fn file_op_main(op: &str, file: &Path) -> i32 {
    let done = match op {
        "read" => read(file).and_then(|bytes| {
            std::io::stdout()
                .write_all(&bytes)
                .map_err(|e| e.to_string())
        }),
        "write" => write(file),
        "delete" => match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        },
        _ => Err("Usage: spectrum-tools file <read|write|delete> <path>".into()),
    };
    match done {
        Ok(()) => 0,
        Err(message) => {
            let _ = writeln!(std::io::stderr(), "{message}");
            1
        }
    }
}
