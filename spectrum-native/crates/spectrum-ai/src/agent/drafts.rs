//! The Spectrum agent's proposals: each file it changed, as it was and as it now proposes it, so later edits
//! build on earlier ones. Nothing here is written into the project; the user reviews every change.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::registry::{MAX_READ, MAX_READ_LIMIT};
use crate::workspace::{agent_hidden, safe_join};

/// The largest file read into memory; a page of a bigger one would cost all of it, each time.
const MAX_FILE: u64 = 32 * 1024 * 1024;

/// A proposal the thread still holds open, which a turn goes on from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenDraft {
    pub path: String,
    /// `None`: the file is new.
    pub original: Option<String>,
    pub proposed: String,
    pub deleted: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Draft {
    pub(crate) original: Option<String>,
    pub(crate) content: String,
    pub(crate) deleted: bool,
}

/// What a tool says when it cannot do what was asked; the model reads it as the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolError {
    pub message: String,
    /// A pause, not a failure: the step's card says nothing went wrong.
    pub paused: bool,
}

impl From<String> for ToolError {
    fn from(message: String) -> Self {
        Self {
            message,
            paused: false,
        }
    }
}

impl From<&str> for ToolError {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

/// `rel` as a path from the project with '/' between its names.
pub(crate) fn slashed(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// `abs` (inside `root`) as the disk has it, from root and '/'-separated: links followed, and each name as stored
/// where the file system ignores case; the parts that don't exist yet as given.
fn on_disk_rel(root: &Path, abs: &Path) -> std::io::Result<String> {
    let real_root = std::fs::canonicalize(root)?;
    let mut missing: Vec<String> = Vec::new();
    let mut probe = abs;
    loop {
        match std::fs::canonicalize(probe) {
            Ok(found) => {
                let mut parts = vec![slashed(found.strip_prefix(&real_root).unwrap_or(&found))];
                parts.extend(missing.into_iter().rev());
                parts.retain(|p| !p.is_empty());
                return Ok(parts.join("/"));
            }
            Err(e) => {
                let (Some(name), Some(parent)) = (probe.file_name(), probe.parent()) else {
                    return Err(e);
                };
                missing.push(name.to_string_lossy().into_owned());
                probe = parent;
            }
        }
    }
}

const UNAVAILABLE: &str = "This path is not available to the agent.";

/// A file of the project as the agent names it: inside the project, and never a hidden or secret name, as
/// named or as the file it reaches (through a link, or by a name the disk takes for a hidden one).
pub(crate) fn project_path(root: &Path, file: &str) -> Result<String, String> {
    let abs = safe_join(root, file).map_err(|e| e.to_string())?;
    let lexical_root = crate::workspace::safe_join(root, "").map_err(|e| e.to_string())?;
    let rel = slashed(abs.strip_prefix(&lexical_root).unwrap_or(&abs));
    if agent_hidden(&rel) || on_disk_rel(root, &abs).map_or(true, |real| agent_hidden(&real)) {
        return Err(UNAVAILABLE.into());
    }
    Ok(rel)
}

#[derive(Debug)]
pub(crate) struct Proposals {
    pub(crate) root: PathBuf,
    pub(crate) drafts: BTreeMap<String, Draft>,
    /// The files this turn changed.
    pub(crate) changed: BTreeSet<String>,
    /// The files with a proposal open when the turn began.
    before: BTreeSet<String>,
    /// Counts the proposals, so a copy of the project or a build is known to be of these ones.
    pub(crate) version: u64,
    /// How far the run has read each file it read only part of, so a rewrite from a cut-off read never drops
    /// the rest.
    pub(crate) partial: HashMap<String, usize>,
    /// Ask before each file: once the turn has changed one file it had no proposal for, the next such file waits.
    pub(crate) each_file: bool,
    /// The file that waits.
    pub(crate) next_file: Option<String>,
}

impl Proposals {
    pub(crate) fn new(
        root: &Path,
        open: &[OpenDraft],
        partial: HashMap<String, usize>,
        each_file: bool,
    ) -> Self {
        let mut drafts = BTreeMap::new();
        for d in open.iter().take(200) {
            // a path outside the project is left out
            if let Ok(rel) = project_path(root, &d.path) {
                drafts.insert(
                    rel,
                    Draft {
                        original: d.original.clone(),
                        content: d.proposed.clone(),
                        deleted: d.deleted,
                    },
                );
            }
        }
        let before = drafts.keys().cloned().collect();
        Self {
            root: root.to_path_buf(),
            drafts,
            changed: BTreeSet::new(),
            before,
            version: 0,
            partial,
            each_file,
            next_file: None,
        }
    }

    pub(crate) fn path(&self, file: &str) -> Result<String, String> {
        project_path(&self.root, file)
    }

    fn on_disk(&self, rel: &str) -> std::io::Result<String> {
        let file = safe_join(&self.root, rel).map_err(std::io::Error::other)?;
        if std::fs::metadata(&file)?.len() > MAX_FILE {
            return Err(std::io::Error::other(format!(
                "{rel} is over {} MB, too large to read. Find what you need in it with search_text.",
                MAX_FILE / 1024 / 1024
            )));
        }
        std::fs::read_to_string(file)
    }

    /// The file as the agent has it now.
    pub(crate) fn current(&self, rel: &str) -> Result<String, String> {
        match self.drafts.get(rel) {
            Some(draft) if draft.deleted => Err(format!("{rel} is deleted in your proposals.")),
            Some(draft) => Ok(draft.content.clone()),
            None => self.on_disk(rel).map_err(|e| e.to_string()),
        }
    }

    /// A part of a file, by characters: from `offset` or the start of `line`, `limit` long.
    pub(crate) fn read(
        &mut self,
        rel: &str,
        offset: Option<usize>,
        line: Option<usize>,
        limit: Option<usize>,
    ) -> Result<String, String> {
        let content = self.current(rel)?;
        let count = content.chars().count();
        // a line to start at, as a search or a compile error names one
        let start = match line.filter(|l| *l > 0) {
            Some(1) => 0,
            Some(line) => content
                .match_indices('\n')
                .nth(line - 2)
                .map_or(count, |(i, _)| content[..=i].chars().count()),
            None => offset.unwrap_or(0),
        };
        let from = start.min(count);
        let to = count.min(
            from + limit
                .filter(|l| *l > 0)
                .unwrap_or(MAX_READ)
                .min(MAX_READ_LIMIT),
        );
        // read in order from the start, the file is whole once its end is reached
        let had = self.partial.get(rel).copied().unwrap_or(0);
        let seen = if from <= had { to.max(had) } else { had };
        if seen < count {
            self.partial.insert(rel.to_owned(), seen);
        } else {
            self.partial.remove(rel);
        }
        let mut text: String = content.chars().skip(from).take(to - from).collect();
        if to < count {
            let _ = write!(
                text,
                "\n[Characters {from} to {to} of {}. Read on with read_file {{ path, offset: {to} }}. Until you have read it all, change this file with edit_file, not propose_patch.]",
                count
            );
        }
        Ok(text)
    }

    fn draft_of(&mut self, rel: &str) -> Result<&mut Draft, ToolError> {
        if rel.is_empty() {
            return Err("Invalid path.".into());
        }
        if !self.drafts.contains_key(rel) {
            let original = match self.on_disk(rel) {
                Ok(text) => Some(text),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(e.to_string().into()),
            };
            let content = original.clone().unwrap_or_default();
            self.drafts.insert(
                rel.to_owned(),
                Draft {
                    original,
                    content,
                    deleted: false,
                },
            );
        }
        self.drafts
            .get_mut(rel)
            .ok_or_else(|| "Invalid path.".into())
    }

    fn file_gate(&mut self, rel: &str) -> Result<(), ToolError> {
        let fresh = |c: &String| !self.before.contains(c);
        if !self.each_file
            || self.before.contains(rel)
            || self.changed.contains(rel)
            || !self.changed.iter().any(fresh)
        {
            return Ok(());
        }
        self.next_file.get_or_insert_with(|| rel.to_owned());
        Err(ToolError {
            message: format!(
                "The user reviews each file’s changes before the next file: {rel} waits for their word. Your turn ends here."
            ),
            paused: true,
        })
    }

    pub(crate) fn propose(&mut self, rel: &str, next: String) -> Result<(), ToolError> {
        self.file_gate(rel)?;
        let draft = self.draft_of(rel)?;
        draft.content = next;
        draft.deleted = false;
        self.changed.insert(rel.to_owned());
        self.version += 1;
        Ok(())
    }

    pub(crate) fn remove(&mut self, rel: &str) -> Result<(), ToolError> {
        self.file_gate(rel)?;
        let draft = self.draft_of(rel)?;
        if draft.original.is_none() {
            // a file only the agent proposed: the proposal is taken back, as there is nothing to delete
            let never = draft.content.is_empty();
            self.drafts.remove(rel);
            if never && !self.changed.contains(rel) {
                return Err(format!("There is no file {rel}.").into());
            }
            self.changed.remove(rel);
        } else {
            draft.content = String::new();
            draft.deleted = true;
            self.changed.insert(rel.to_owned());
        }
        self.version += 1;
        Ok(())
    }

    /// The files under a folder, with the ones proposed.
    pub(crate) fn list(&self, dir: Option<&str>) -> Result<Value, String> {
        let base = match dir.filter(|d| !d.is_empty()) {
            Some(dir) => self.path(dir)?,
            None => String::new(),
        };
        let prefix = if base.is_empty() {
            String::new()
        } else {
            format!("{base}/")
        };
        let mut files: BTreeSet<String> = super::project::visible_files(&self.root)
            .into_iter()
            .filter(|f| f.starts_with(&prefix))
            .collect();
        for (rel, draft) in &self.drafts {
            if draft.deleted {
                files.remove(rel);
            } else if draft.original.is_none() && rel.starts_with(&prefix) {
                files.insert(rel.clone());
            }
        }
        let listed: Vec<&str> = files.iter().map(|rel| &rel[prefix.len()..]).collect();
        Ok(json!({ "files": listed }))
    }

    /// The proposals this turn changed, which are what the user reviews.
    pub(crate) fn finished(&self) -> Vec<(&String, &Draft)> {
        let real = |(rel, d): &(&String, &Draft)| {
            self.changed.contains(*rel) && (d.deleted || Some(&d.content) != d.original.as_ref())
        };
        self.drafts.iter().filter(real).collect()
    }

    /// A copy of the project at `work` with the proposals written over it, which is what a compile, a search and
    /// the map read once there is a proposal. The copy leaves out what no agent may read, and keeps a link a link.
    /// ponytail: copied again for each new proposal that is then compiled or searched (a clone on APFS, a real
    /// copy on other disks); copying only what changed is the step after, for a project with large figures
    pub(crate) fn sync_copy(&self, work: &Path) -> std::io::Result<()> {
        let _ = std::fs::remove_dir_all(work);
        copy_tree(&self.root, work, "")?;
        let real = std::fs::canonicalize(work)?;
        for (rel, draft) in &self.drafts {
            let file = work.join(rel);
            // never through a link in the copy to somewhere else
            let Some(parent) = file.parent() else {
                continue;
            };
            std::fs::create_dir_all(parent)?;
            if !std::fs::canonicalize(parent)?.starts_with(&real) {
                continue;
            }
            if std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_dir()) {
                std::fs::remove_dir_all(&file)?;
            } else {
                let _ = std::fs::remove_file(&file);
            }
            if !draft.deleted {
                std::fs::write(&file, &draft.content)?;
            }
        }
        Ok(())
    }
}

fn copy_tree(from: &Path, to: &Path, prefix: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let rel = if prefix.is_empty() {
            name.to_string_lossy().into_owned()
        } else {
            format!("{prefix}/{}", name.to_string_lossy())
        };
        if agent_hidden(&rel) {
            continue;
        }
        let (source, target) = (entry.path(), to.join(&name));
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(&source)?, &target)?;
        } else if kind.is_dir() {
            copy_tree(&source, &target, &rel)?;
        } else {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_page_is_cut_by_characters_and_a_huge_file_isnt_read() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.tex"), "一二\n三四\n五六").unwrap();
        std::fs::File::create(dir.path().join("log.csv"))
            .unwrap()
            .set_len(MAX_FILE + 1)
            .unwrap();
        let mut p = Proposals::new(dir.path(), &[], HashMap::new(), false);
        assert!(
            p.read("a.tex", Some(1), None, Some(3))
                .unwrap()
                .starts_with("二\n三\n[")
        );
        assert_eq!(
            p.read("a.tex", None, Some(1), None).unwrap(),
            "一二\n三四\n五六"
        );
        assert_eq!(p.read("a.tex", None, Some(3), None).unwrap(), "五六");
        assert_eq!(p.read("a.tex", None, Some(9), None).unwrap(), "");
        let err = p.read("log.csv", Some(5), None, None).unwrap_err();
        assert!(err.contains("search_text"), "{err}");
    }
}
