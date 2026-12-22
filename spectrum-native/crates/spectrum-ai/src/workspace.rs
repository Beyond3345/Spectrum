//! Where an agent works (2.8's `agentWorkspace.js`), with its limits and invariants.
//!
//! Isolated: the agent has a copy of the project (`work/`) beside a snapshot of what it started from
//! (`baseline/`, `baseline.json`). When a turn ends its copy is read back as a proposal (`proposal/`,
//! `proposal.json`, every file by its SHA-256), which the user reviews; applying a change checks the proposal's
//! hash, merges three ways with what the user did meanwhile, keeps recovery copies and saves a checkpoint.
//! Direct: the agent works in the project itself, after a checkpoint that must hold every file it can reach.
//!
//! Everything here blocks on the disk: call it off the UI thread.

mod apply;
mod hidden;
pub(crate) mod reader;
mod util;
#[cfg(windows)]
#[allow(unsafe_code)]
mod win;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use spectrum_git::history::{self, Reason};

pub use apply::{
    Applied, OwnChoice, Recovery, apply_changes, dismiss_recovery, proposed_file, recover_apply,
    recoveries,
};
pub use hidden::{agent_hidden, agent_hidden_name, safe_join};
pub use reader::{Files, Limits, workspace_files};
pub use util::{file_hash, unique_id};
pub(crate) use util::{hash_of, is_id, private_dir, write_atomic, write_json};

/// Why a workspace refused. `Display` is what the user reads.
#[derive(Debug, thiserror::Error)]
pub enum WorkspaceError {
    #[error("Invalid path.")]
    InvalidPath,
    #[error("That file is a link to somewhere outside the project.")]
    LinkOutside,
    #[error("That file is a link to something that no longer exists.")]
    DanglingLink,
    /// A refusal in words: a link, a limit, a damaged proposal, a conflict.
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("A file of this agent session could not be read: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Checkpoint(#[from] spectrum_git::GitError),
}

impl WorkspaceError {
    /// A file that is not there (a proposal's file removed from the run's folder).
    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::Io(e) if e.kind() == std::io::ErrorKind::NotFound)
    }
}

pub(crate) type Result<T> = std::result::Result<T, WorkspaceError>;

pub(crate) fn refused<T>(message: String) -> Result<T> {
    Err(WorkspaceError::Refused(message))
}

/// How a session works on the project. Stored as 2.8 stored it (`review`, `direct`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// On a copy; the user applies what they want.
    #[serde(rename = "review")]
    Isolated,
    /// In the project itself, after a checkpoint.
    Direct,
}

/// A session's folders.
#[derive(Debug, Clone)]
pub struct Run {
    /// The project.
    pub root: PathBuf,
    /// The session's own folder (`baseline/`, `work/`, `proposal/`, the manifests, `apply-*`).
    pub dir: PathBuf,
    pub mode: Mode,
    /// Where the agent works: `dir/work`, or the project for a direct session.
    pub workspace: PathBuf,
    /// The instruction files the user has not allowed, which an isolated copy leaves out.
    pub withheld: Vec<String>,
    /// A turn is running: nothing is applied meanwhile.
    pub busy: bool,
}

/// What [`initialise`] made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Initialised {
    pub workspace: PathBuf,
    pub withheld: Vec<String>,
}

type Manifest = BTreeMap<String, String>;

fn manifest(run_dir: &Path, name: &str) -> Result<Manifest> {
    Ok(serde_json::from_slice(&std::fs::read(run_dir.join(name))?)?)
}

/// Makes a session's baseline, and an isolated session's copy. `withheld` names the instruction files the user
/// has not allowed among the project's files (session 6g's rule); an isolated copy leaves them out, and a direct
/// session's agent reads them in the project itself. A direct session starts only once a `before-ai` checkpoint
/// holds every file the agent can change.
pub fn initialise(
    root: &Path,
    run_dir: &Path,
    mode: Mode,
    withheld: impl FnOnce(&Files) -> Vec<String>,
) -> Result<Initialised> {
    let mut files = workspace_files(root)?;
    let withheld = withheld(&files);
    if mode == Mode::Isolated {
        for rel in &withheld {
            files.remove(rel);
        }
    }
    let base_dir = run_dir.join("baseline");
    let workspace = match mode {
        Mode::Direct => root.to_path_buf(),
        Mode::Isolated => run_dir.join("work"),
    };
    private_dir(&base_dir)?;
    if mode == Mode::Isolated {
        private_dir(&workspace)?;
    }
    for (rel, bytes) in &files {
        write_atomic(&safe_join(&base_dir, rel)?, bytes)?;
        if mode == Mode::Isolated {
            write_atomic(&safe_join(&workspace, rel)?, bytes)?;
        }
    }
    let hashes: Manifest = files
        .iter()
        .map(|(rel, bytes)| (rel.clone(), file_hash(bytes)))
        .collect();
    write_json(&run_dir.join("baseline.json"), &hashes)?;
    if mode == Mode::Direct {
        let saved = history::create(root, "Before agent direct editing", Reason::BeforeAi)?;
        // what the checkpoint couldn't hold and the agent could still change (it never reaches hidden files)
        let exposed: Vec<&String> = saved
            .skipped
            .iter()
            .filter(|rel| !agent_hidden(rel))
            .collect();
        if !exposed.is_empty() {
            let named: Vec<&str> = exposed.iter().take(3).map(|s| s.as_str()).collect();
            return refused(format!(
                "The complete project could not be backed up: {}{} couldn’t be read or are over 50 MB. Direct editing was not started: choose Isolated, or fix those files.",
                named.join(", "),
                if exposed.len() > 3 { " and others" } else { "" }
            ));
        }
    }
    Ok(Initialised {
        workspace: spectrum_core::paths::real_path(&workspace)?,
        withheld,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    Created,
    Deleted,
    Modified,
}

/// One file the agent changed, for review. A text change carries both texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub path: String,
    pub kind: ChangeKind,
    pub binary: bool,
    pub before_hash: Option<String>,
    pub after_hash: Option<String>,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposed: Option<String>,
}

/// A NUL in the first 8000 bytes, or bytes that are not UTF-8.
pub(crate) fn is_binary(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(8000)].contains(&0) || std::str::from_utf8(bytes).is_err()
}

/// The changes to review: the saved proposal against the baseline, every proposed file checked against its
/// hash. A file an isolated copy holds back (`run.withheld`) is none: what the agent writes by that name is not
/// offered, so it can never replace or delete the user's file. Empty before a proposal is taken.
///
/// A file the agent renamed by letter case only (`main.tex` to `Main.tex`, or its folder) is one file where the
/// project's disk ignores case: it is listed under the project's name, changed if its text changed, never as a
/// new file and a deleted one, which applied one after the other would delete it.
// ponytail: the rename itself is not offered, the project keeps its spelling; add a Renamed kind (rename, then
// write) if agents' case renames should reach the project
pub fn changes(run: &Run) -> Result<Vec<Change>> {
    let before = manifest(&run.dir, "baseline.json")?;
    let listed = match manifest(&run.dir, "proposal.json") {
        Ok(listed) => listed,
        Err(e) if e.is_not_found() => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let proposal = run.dir.join("proposal");
    let mut after: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
    for (rel, hash) in &listed {
        let bytes = std::fs::read(safe_join(&proposal, rel)?)?;
        if &file_hash(&bytes) != hash {
            return refused(format!(
                "The saved proposal for “{rel}” is damaged. Nothing was applied."
            ));
        }
        after.insert(rel, bytes);
    }
    let held: BTreeSet<&str> = if run.mode == Mode::Isolated {
        run.withheld.iter().map(String::as_str).collect()
    } else {
        BTreeSet::new()
    };
    let paths: BTreeSet<&str> = before
        .keys()
        .chain(listed.keys())
        .map(String::as_str)
        .collect();
    // the project's name of each such file, and the agent's
    let mut respelt: BTreeMap<&str, &str> = BTreeMap::new();
    if ignores_case(&run.root) {
        let gone = before.keys().filter(|rel| !listed.contains_key(*rel));
        let folded: BTreeMap<String, &str> =
            gone.map(|rel| (rel.to_lowercase(), rel.as_str())).collect();
        for theirs in listed.keys().filter(|rel| !before.contains_key(*rel)) {
            if let Some(ours) = folded.get(&theirs.to_lowercase()) {
                respelt.entry(ours).or_insert(theirs);
            }
        }
    }
    let mut found = Vec::new();
    for rel in paths {
        if held.contains(rel) || respelt.values().any(|theirs| *theirs == rel) {
            continue;
        }
        let theirs = respelt.get(rel).copied().unwrap_or(rel);
        let bytes = after.get(theirs);
        let next = listed.get(theirs);
        if before.get(rel) == next {
            continue;
        }
        let original = match before.get(rel) {
            Some(_) => Some(std::fs::read(safe_join(&run.dir.join("baseline"), rel)?)?),
            None => None,
        };
        let binary =
            original.as_deref().is_some_and(is_binary) || bytes.is_some_and(|b| is_binary(b));
        let text = |b: Option<&[u8]>| String::from_utf8_lossy(b.unwrap_or_default()).into_owned();
        found.push(Change {
            path: rel.to_owned(),
            kind: match (&original, bytes) {
                (None, _) => ChangeKind::Created,
                (_, None) => ChangeKind::Deleted,
                _ => ChangeKind::Modified,
            },
            binary,
            before_hash: before.get(rel).cloned(),
            after_hash: next.cloned(),
            size: bytes.map_or(0, |b| b.len() as u64),
            original: (!binary).then(|| text(original.as_deref())),
            proposed: (!binary).then(|| text(bytes.map(Vec::as_slice))),
        });
    }
    Ok(found)
}

/// Whether the disk `dir` is on takes names that differ only by letter case for one file, as a Mac's and
/// Windows' do: `dir` is found by its own name in the other case, and no second folder has that name.
fn ignores_case(dir: &Path) -> bool {
    let Ok(real) = std::fs::canonicalize(dir) else {
        return false;
    };
    let name = real.file_name().unwrap_or_default().to_string_lossy();
    let flip = |c: char| {
        if c.is_lowercase() {
            c.to_ascii_uppercase()
        } else {
            c.to_ascii_lowercase()
        }
    };
    let other: String = name.chars().map(flip).collect();
    if other == name {
        return cfg!(any(target_os = "macos", windows));
    }
    let listed = real.parent().and_then(|p| std::fs::read_dir(p).ok());
    std::fs::symlink_metadata(real.with_file_name(&other)).is_ok()
        && !listed.is_some_and(|mut l| l.any(|e| e.is_ok_and(|e| *e.file_name() == *other)))
}

/// Reads the agent's copy back as the proposal the user reviews, each file with its SHA-256.
pub fn capture_proposal(run: &Run) -> Result<()> {
    let files = workspace_files(&run.workspace)?;
    let target = run.dir.join("proposal");
    private_dir(&target)?;
    for (rel, bytes) in &files {
        write_atomic(&safe_join(&target, rel)?, bytes)?;
    }
    let hashes: Manifest = files
        .iter()
        .map(|(rel, bytes)| (rel.clone(), file_hash(bytes)))
        .collect();
    Ok(write_json(&run.dir.join("proposal.json"), &hashes)?)
}

/// The project's file as it is now, or `None` when there is none. Refused when it is not an ordinary file with
/// one name and within the size limit: such a file is never replaced.
pub fn read_current(root: &Path, rel: &str) -> Result<Option<Vec<u8>>> {
    let abs = safe_join(root, rel)?;
    let meta = match std::fs::symlink_metadata(&abs) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if !meta.is_file()
        || reader::link_kind(&meta).is_some()
        || reader::link_count(&abs, &meta)? != 1
        || meta.len() > Limits::DEFAULT.max_file
    {
        return refused(format!("“{rel}” cannot safely be replaced."));
    }
    Ok(Some(std::fs::read(&abs)?))
}

/// Writes a file of the agent's copy (`None`: removes it). While the agent may be running this goes through
/// isolation ([`crate::sandbox::agent_file`]), as the agent can swap a checked path for a link.
pub type DraftWriter<'a> = dyn FnMut(&str, Option<&[u8]>) -> Result<()> + 'a;

/// `bytes` (`None`: no file) become `rel`'s baseline and proposal once the user applied or rejected its change,
/// so the change shows no more and the agent's next one to the file is measured from there. The agent's copy is
/// written first, when it holds something else. `baseline`, for a change settled in part: what the rest of it is
/// measured from, the agent's copy holding `bytes`.
pub fn rebase_change(
    run: &Run,
    rel: &str,
    bytes: Option<&[u8]>,
    write_draft: &mut DraftWriter<'_>,
    baseline: Option<&[u8]>,
) -> Result<()> {
    let proposal = manifest(&run.dir, "proposal.json")?;
    if proposal.get(rel).cloned() != hash_of(bytes) {
        write_draft(rel, bytes)?;
    }
    let one_name = ignores_case(&run.dir);
    for (folder, held) in [("proposal", bytes), ("baseline", baseline)] {
        let file = safe_join(&run.dir.join(folder), rel)?;
        let name = format!("{folder}.json");
        let mut hashes = manifest(&run.dir, &name)?;
        // the same file under the agent's spelling (see `changes`)
        if one_name {
            hashes.retain(|path, _| path == rel || path.to_lowercase() != rel.to_lowercase());
        }
        match held {
            None => {
                remove_file(&file)?;
                hashes.remove(rel);
            }
            Some(held) => {
                write_atomic(&file, held)?;
                hashes.insert(rel.to_owned(), file_hash(held));
            }
        }
        write_json(&run.dir.join(name), &hashes)?;
    }
    Ok(())
}

/// Removes a file; one that is not there is no error.
pub(crate) fn remove_file(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// An isolated session's copy brought up to the project before a turn, for each file the agent hasn't changed:
/// the user's edits, new files and deletions since reach it. A file the agent changed keeps its change, which
/// merges with the user's on apply. An instruction file the user has not allowed leaves the copy, whatever it
/// holds by that name, and one allowed since comes back as the user's file. Returns the files withheld now,
/// which the caller keeps in `run.withheld`.
pub fn refresh_draft(
    run: &Run,
    write_draft: &mut DraftWriter<'_>,
    withheld: impl FnOnce(&Files) -> Vec<String>,
) -> Result<Vec<String>> {
    capture_proposal(run)?;
    let mut live = workspace_files(&run.root)?;
    let withheld = withheld(&live);
    let both: BTreeSet<&String> = withheld.iter().chain(&run.withheld).collect();
    for rel in both {
        let bytes = if withheld.contains(rel) {
            None
        } else {
            live.get(rel).map(Vec::as_slice)
        };
        rebase_change(run, rel, bytes, write_draft, bytes)?;
    }
    for rel in &withheld {
        live.remove(rel);
    }
    let baseline = manifest(&run.dir, "baseline.json")?;
    let proposal = manifest(&run.dir, "proposal.json")?;
    let paths: BTreeSet<&String> = live.keys().chain(baseline.keys()).collect();
    for rel in paths {
        let before = baseline.get(rel);
        let now = live.get(rel).map(Vec::as_slice);
        if before == proposal.get(rel) && before.cloned() != hash_of(now) {
            rebase_change(run, rel, now, write_draft, now)?;
        }
    }
    Ok(withheld)
}
