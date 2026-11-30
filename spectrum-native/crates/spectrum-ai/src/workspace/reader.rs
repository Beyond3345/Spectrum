//! Reads a project for an agent's copy (2.8's `collectWorkspace`): ordinary files and folders only, within the
//! limits, without the names no agent may have.
//!
//! 2.8 ran this reader in a sandboxed process so that a link swapped in while it read could not expose a file of
//! the host. Here each file is opened without following a link, and the open handle must be an ordinary file
//! with one name whose real path is inside the project: what is read is that handle, so a path swapped before or
//! after the check changes nothing.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use super::WorkspaceError;
use super::hidden::agent_hidden_name;

/// What a workspace may hold.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_file: u64,
    pub max_project: u64,
    pub max_files: usize,
}

impl Limits {
    /// 2.8's: 50 MB a file, 500 MB and 10,000 files a project.
    pub const DEFAULT: Self = Self {
        max_file: 50 * 1024 * 1024,
        max_project: 500 * 1024 * 1024,
        max_files: 10_000,
    };
}

/// A project's files by their path from it ('/' between names).
pub type Files = BTreeMap<String, Vec<u8>>;

// 2.8's HIDDEN_ENTRIES with node_modules, .claude and .DS_Store, in lower case
pub(crate) const EXCLUDED: [&str; 16] = [
    ".spectrum",
    ".git",
    ".ds_store",
    "thumbs.db",
    "desktop.ini",
    ".compile",
    ".snapshots",
    ".synologyworkingdirectory",
    ".dropbox",
    ".dropbox.cache",
    "icon\r",
    "@eadir",
    "#recycle",
    ".spectrum-shared",
    "node_modules",
    ".claude",
];

fn refused(message: String) -> WorkspaceError {
    WorkspaceError::Refused(message)
}

/// Every file of `root` an agent's copy holds.
pub fn workspace_files(root: &Path) -> Result<Files, WorkspaceError> {
    collect(root, Limits::DEFAULT)
}

pub(crate) fn collect(root: &Path, limits: Limits) -> Result<Files, WorkspaceError> {
    let real_root = std::fs::canonicalize(root)?;
    let mut walk = Walk {
        root,
        real_root: &real_root,
        limits,
        total: 0,
        files: Files::new(),
    };
    walk.dir(root, "")?;
    Ok(walk.files)
}

struct Walk<'a> {
    root: &'a Path,
    real_root: &'a Path,
    limits: Limits,
    total: u64,
    files: Files,
}

impl Walk<'_> {
    fn dir(&mut self, dir: &Path, prefix: &str) -> Result<(), WorkspaceError> {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(dir)? {
            let name = entry?.file_name();
            let Some(name) = name.to_str() else {
                return Err(refused(format!(
                    "“{}” has a name that is not text. Agent workspaces require ordinary files and folders.",
                    name.to_string_lossy()
                )));
            };
            names.push(name.to_owned());
        }
        names.sort();
        for name in names {
            if EXCLUDED.contains(&name.to_lowercase().as_str()) || agent_hidden_name(&name) {
                continue;
            }
            let rel = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            let abs = self.root.join(&rel);
            let meta = std::fs::symlink_metadata(&abs)?;
            if let Some(link) = link_kind(&meta) {
                return Err(refused(format!(
                    "“{rel}” is a {link}. Agent workspaces require ordinary files and folders."
                )));
            }
            if meta.is_dir() {
                self.dir(&abs, &rel)?;
            } else if meta.is_file() {
                self.file(&abs, rel)?;
            } else {
                return Err(refused(format!("“{rel}” is not an ordinary file.")));
            }
        }
        Ok(())
    }

    fn file(&mut self, abs: &Path, rel: String) -> Result<(), WorkspaceError> {
        let max = self.limits.max_file;
        let file = open_no_follow(abs)?;
        let opened = file.metadata()?;
        if !opened.is_file()
            || link_kind(&opened).is_some()
            || !single_inside(&file, abs, self.real_root)?
        {
            return Err(refused(format!(
                "“{rel}” is hard-linked or not an ordinary file."
            )));
        }
        if opened.len() > max {
            return Err(refused(format!(
                "“{rel}” exceeds the 50 MB recoverable-file limit."
            )));
        }
        let mut bytes = Vec::with_capacity(usize::try_from(opened.len()).unwrap_or(0));
        file.take(max + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > max {
            return Err(refused(format!(
                "“{rel}” grew beyond the file limit while being read."
            )));
        }
        self.total += bytes.len() as u64;
        if self.total > self.limits.max_project || self.files.len() >= self.limits.max_files {
            return Err(refused(
                "This project exceeds the agent workspace limit (500 MB or 10,000 files).".into(),
            ));
        }
        self.files.insert(rel, bytes);
        Ok(())
    }
}

/// What kind of link a name is, if it is one: a symbolic link, or on Windows any reparse point (a junction, a
/// mount point, a sync app's placeholder), none of which a workspace follows.
pub(crate) fn link_kind(meta: &std::fs::Metadata) -> Option<&'static str> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Some("reparse point (a link or junction)");
        }
    }
    meta.file_type().is_symlink().then_some("symbolic link")
}

/// Opens for reading without following a link at the name itself.
#[cfg(unix)]
fn open_no_follow(abs: &Path) -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(abs)
}

#[cfg(windows)]
fn open_no_follow(abs: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    // the reparse point itself, which the caller then refuses, never what it leads to
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(abs)
}

/// Whether the open file has one name only (no hard link beside it), and that name is inside the project: the
/// real path of `abs` is under the project's and is this same file.
#[cfg(unix)]
fn single_inside(file: &File, abs: &Path, real_root: &Path) -> std::io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let opened = file.metadata()?;
    if opened.nlink() != 1 {
        return Ok(false);
    }
    let real = std::fs::canonicalize(abs)?;
    let named = std::fs::symlink_metadata(&real)?;
    Ok(real.starts_with(real_root) && named.dev() == opened.dev() && named.ino() == opened.ino())
}

#[cfg(windows)]
fn single_inside(file: &File, abs: &Path, real_root: &Path) -> std::io::Result<bool> {
    let opened = super::win::identity(file)?;
    if opened.links != 1 {
        return Ok(false);
    }
    let real = std::fs::canonicalize(abs)?;
    let named = super::win::identity(&open_no_follow(&real)?)?;
    Ok(real.starts_with(real_root) && named.volume == opened.volume && named.index == opened.index)
}

/// How many names a file on disk has, for a file about to be replaced.
#[cfg(unix)]
#[allow(
    clippy::unnecessary_wraps,
    reason = "Windows has to open the file to count"
)]
pub(crate) fn link_count(abs: &Path, meta: &std::fs::Metadata) -> std::io::Result<u64> {
    use std::os::unix::fs::MetadataExt;
    let _ = abs;
    Ok(meta.nlink())
}

#[cfg(windows)]
pub(crate) fn link_count(abs: &Path, _meta: &std::fs::Metadata) -> std::io::Result<u64> {
    Ok(u64::from(
        super::win::identity(&open_no_follow(abs)?)?.links,
    ))
}
