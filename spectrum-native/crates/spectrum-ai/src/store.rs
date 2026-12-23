//! What skills, memory and `AGENTS.md`'s approvals share: their error, JSON files and folder renames.

use serde_json::Value;
use spectrum_core::UserNotice;
use std::io;
use std::path::Path;

/// Why a skill, a remembered line or an instruction file's approval couldn't be changed. Display is user copy.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// What the user asked for can't be done, and why (2.8's 4xx messages).
    #[error("{0}")]
    Refused(String),
    #[error("Spectrum couldn’t read or write a file: {0}")]
    Io(#[from] io::Error),
    #[error("{0}")]
    Core(#[from] spectrum_core::CoreError),
}

impl StoreError {
    pub fn notice(&self) -> UserNotice {
        match self {
            Self::Core(err) => err.notice(),
            Self::Io(err) => UserNotice::new(
                spectrum_core::notice_text(spectrum_core::notices::Key::FileProblem),
                err.to_string(),
            ),
            other @ Self::Refused(_) => UserNotice::new(other.to_string(), ""),
        }
    }
}

pub(crate) fn refused<T>(message: impl Into<String>) -> Result<T, StoreError> {
    Err(StoreError::Refused(message.into()))
}

/// A JSON file's value; `Null` when it is missing or broken (2.8's `readJson(..).catch(() => ...)`).
pub(crate) fn read_json(path: &Path) -> Value {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null)
}

pub(crate) fn write_json(path: &Path, value: &Value) -> Result<(), StoreError> {
    let text = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    spectrum_core::write_atomic(path, &text)?;
    Ok(())
}

/// A folder renamed over another, retried for a few seconds while a virus scanner on Windows still holds a
/// file just copied into it.
pub(crate) fn rename_dir(from: &Path, to: &Path) -> io::Result<()> {
    let mut wait = 100;
    loop {
        if to.exists() {
            std::fs::remove_dir_all(to)?;
        }
        match std::fs::rename(from, to) {
            Err(err) if wait < 3200 && err.kind() == io::ErrorKind::PermissionDenied => {
                std::thread::sleep(std::time::Duration::from_millis(wait));
                wait *= 2;
            }
            other => return other,
        }
    }
}

/// Whether `path` is there, a link included (not followed).
pub(crate) fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}
