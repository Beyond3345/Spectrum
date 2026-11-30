//! Applying reviewed changes to the project, with recovery copies (2.8's `applyWorkspaceChanges`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use spectrum_git::history::{self, Reason};
use spectrum_git::merge_text;

use super::{
    Change, Mode, Result, Run, agent_hidden, changes, file_hash, hash_of, is_id, private_dir,
    read_current, refused, remove_file, safe_join, unique_id, write_atomic, write_json,
};

/// For a file the user settled in part: the text they chose (`None`: no file) in place of the whole proposal,
/// made against the project's file when its hash was `current`. It is written only while the file is still that,
/// and nothing is merged into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnChoice {
    pub bytes: Option<Vec<u8>>,
    pub current: Option<String>,
}

/// What a file holds after an apply, which may be the proposal merged with the user's own edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub path: String,
    pub bytes: Option<Vec<u8>>,
    pub merged: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct JournalFile {
    path: String,
    before: Option<String>,
    after: Option<String>,
    applied: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct Journal {
    /// prepared, partial, complete or recovered
    state: String,
    files: Vec<JournalFile>,
}

struct Write {
    rel: String,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
    merged: bool,
}

/// What applying `selected` would write: each change checked against the review and the project as it is now,
/// and merged with the user's own edits where they made some.
fn planned(
    run: &Run,
    selected: &[String],
    expected: &BTreeMap<String, Option<String>>,
    own: &BTreeMap<String, OwnChoice>,
) -> Result<Vec<Write>> {
    if run.mode != Mode::Isolated || run.busy {
        return refused("Finish the review run before applying changes.".into());
    }
    let all = changes(run)?;
    if selected.is_empty()
        || selected
            .iter()
            .any(|rel| !all.iter().any(|c| &c.path == rel))
    {
        return refused("Choose changes from this run.".into());
    }
    if selected.iter().collect::<BTreeSet<_>>().len() != selected.len() {
        return refused("Duplicate change paths.".into());
    }
    let mut writes = Vec::new();
    for rel in selected {
        // a name the reader now leaves out, from a proposal taken before it did
        if agent_hidden(rel) {
            return refused(format!(
                "“{rel}” is a name agents may not change. Nothing was applied."
            ));
        }
        let Some(change) = all.iter().find(|c| &c.path == rel) else {
            return refused("Choose changes from this run.".into());
        };
        if expected.get(rel) != Some(&change.after_hash) {
            return refused(format!(
                "“{rel}” changed after the review opened. Refresh and review it again."
            ));
        }
        let current = read_current(&run.root, rel)?;
        let now = hash_of(current.as_deref());
        let mut proposed = match &change.after_hash {
            Some(_) => Some(std::fs::read(safe_join(&run.dir.join("proposal"), rel)?)?),
            None => None,
        };
        if hash_of(proposed.as_deref()) != change.after_hash {
            return refused(format!(
                "The saved proposal for “{rel}” is damaged. Nothing was applied."
            ));
        }
        if let Some(chosen) = own.get(rel) {
            if change.binary {
                return refused(format!("“{rel}” is not text. Apply or reject it whole."));
            }
            if now != chosen.current {
                return refused(format!(
                    "“{rel}” changed in your project while you were reviewing it. Review it again."
                ));
            }
            proposed.clone_from(&chosen.bytes);
        // the user may have made the same change
        } else if now != change.before_hash && now != change.after_hash {
            let (Some(mine), Some(theirs), Some(_)) = (&current, &proposed, &change.before_hash)
            else {
                return refused(format!(
                    "“{rel}” changed in your project. Review the conflict before applying."
                ));
            };
            let original = std::fs::read(safe_join(&run.dir.join("baseline"), rel)?)?;
            let Some(merged) = merge_text(&original, mine, theirs) else {
                return refused(format!(
                    "“{rel}” has overlapping or binary changes. Keep your work and review this conflict separately."
                ));
            };
            proposed = Some(merged);
        }
        let merged = hash_of(proposed.as_deref()) != change.after_hash;
        writes.push(Write {
            rel: rel.clone(),
            before: current,
            after: proposed,
            merged,
        });
    }
    Ok(writes)
}

/// Applies the chosen changes of an isolated session to the project. `expected`: each path's proposed hash as
/// the review showed it, so a proposal that changed since is refused. A file the user changed meanwhile is
/// merged three ways with the baseline, or refused where the changes overlap. Before anything is written, the
/// files as they are and as they will be go into `apply-<id>/` with a journal, and (unless `checkpoint` is off,
/// for a review sitting that saved one before its first apply) a `before-ai` checkpoint is saved; a checkpoint
/// that fails stops the apply.
pub fn apply_changes(
    run: &Run,
    selected: &[String],
    expected: &BTreeMap<String, Option<String>>,
    own: &BTreeMap<String, OwnChoice>,
    checkpoint: bool,
) -> Result<Vec<Applied>> {
    let writes = planned(run, selected, expected, own)?;
    // a durable, complete backup, independent of what a checkpoint leaves out
    let transaction = run.dir.join(format!("apply-{}", unique_id()));
    private_dir(&transaction)?;
    let mut journal = Journal {
        state: "prepared".into(),
        files: writes
            .iter()
            .map(|w| JournalFile {
                path: w.rel.clone(),
                before: hash_of(w.before.as_deref()),
                after: hash_of(w.after.as_deref()),
                applied: false,
            })
            .collect(),
    };
    for w in &writes {
        if let Some(before) = &w.before {
            write_atomic(&safe_join(&transaction.join("before"), &w.rel)?, before)?;
        }
        if let Some(after) = &w.after {
            write_atomic(&safe_join(&transaction.join("after"), &w.rel)?, after)?;
        }
    }
    let journal_file = transaction.join("journal.json");
    write_json(&journal_file, &journal)?;
    if checkpoint {
        history::create(&run.root, "Before applying agent changes", Reason::BeforeAi)?;
    }
    let mut write_all = || -> Result<()> {
        for (i, w) in writes.iter().enumerate() {
            if hash_of(read_current(&run.root, &w.rel)?.as_deref()) != hash_of(w.before.as_deref())
            {
                return refused(format!(
                    "“{}” changed while applying. Your newer work was preserved.",
                    w.rel
                ));
            }
            let target = safe_join(&run.root, &w.rel)?;
            match &w.after {
                None => remove_file(&target)?,
                Some(after) => write_atomic(&target, after)?,
            }
            journal.files[i].applied = true;
            write_json(&journal_file, &journal)?;
        }
        Ok(())
    };
    let outcome = write_all();
    journal.state = if outcome.is_ok() {
        "complete"
    } else {
        "partial"
    }
    .into();
    write_json(&journal_file, &journal)?;
    if let Err(e) = outcome {
        return refused(format!(
            "{e} Recovery copies are saved in {}.",
            transaction.display()
        ));
    }
    Ok(writes
        .into_iter()
        .map(|w| Applied {
            path: w.rel,
            bytes: w.after,
            merged: w.merged,
        })
        .collect())
}

/// A change applied whole (a binary file) through the app's own writes: the proposal's bytes, checked against the
/// hash the review showed (`change.after_hash`; `None` for a deletion). Refused where the user changed the
/// project's file since the agent started from it, as such a file can't be merged.
pub fn proposed_file(run: &Run, change: &Change) -> Result<Option<Vec<u8>>> {
    let rel = &change.path;
    if agent_hidden(rel) {
        return refused(format!(
            "“{rel}” is a name agents may not change. Nothing was applied."
        ));
    }
    let now = hash_of(read_current(&run.root, rel)?.as_deref());
    if now != change.before_hash && now != change.after_hash {
        return refused(format!(
            "“{rel}” has overlapping or binary changes. Keep your work and review this conflict separately."
        ));
    }
    let proposed = match &change.after_hash {
        Some(_) => Some(std::fs::read(safe_join(&run.dir.join("proposal"), rel)?)?),
        None => None,
    };
    if hash_of(proposed.as_deref()) != change.after_hash {
        return refused(format!(
            "The saved proposal for “{rel}” is damaged. Nothing was applied."
        ));
    }
    Ok(proposed)
}

/// An apply that did not finish (Spectrum closed, or a file changed part-way), with the files it meant to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovery {
    pub id: String,
    pub files: Vec<String>,
}

fn is_transaction(name: &str) -> bool {
    name.strip_prefix("apply-").is_some_and(is_id)
}

fn read_journal(run: &Run, id: &str) -> Result<Journal> {
    Ok(serde_json::from_slice(&std::fs::read(
        run.dir.join(id).join("journal.json"),
    )?)?)
}

/// A journal that needs nothing more: finished, put back, or kept as it is.
fn settled(state: &str) -> bool {
    matches!(state, "complete" | "recovered" | "dismissed")
}

/// The applies of this session that need recovery.
pub fn recoveries(run: &Run) -> Result<Vec<Recovery>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&run.dir)? {
        let id = entry?.file_name().to_string_lossy().into_owned();
        if !is_transaction(&id) {
            continue;
        }
        let journal = read_journal(run, &id)?;
        if !settled(&journal.state) {
            found.push(Recovery {
                id,
                files: journal.files.into_iter().map(|f| f.path).collect(),
            });
        }
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(found)
}

/// (path, what it held before, the hash of what it holds now)
type Restore<'a> = (&'a str, Option<Vec<u8>>, Option<String>);

/// Puts back what an unfinished apply wrote. A file that has changed since is never overwritten, and a damaged
/// recovery copy restores nothing.
pub fn recover_apply(run: &Run, id: &str) -> Result<()> {
    if !is_transaction(id) {
        return refused("Invalid recovery id.".into());
    }
    let transaction = run.dir.join(id);
    let mut journal = read_journal(run, id)?;
    if settled(&journal.state) {
        return refused("This application does not need recovery.".into());
    }
    let mut restore: Vec<Restore<'_>> = Vec::new();
    for file in &journal.files {
        let current = hash_of(read_current(&run.root, &file.path)?.as_deref());
        if current == file.before {
            continue;
        }
        if current != file.after {
            return refused(format!(
                "“{}” has newer changes. Recovery will not overwrite them.",
                file.path
            ));
        }
        let before = match &file.before {
            Some(_) => Some(std::fs::read(safe_join(
                &transaction.join("before"),
                &file.path,
            )?)?),
            None => None,
        };
        if before.as_deref().map(file_hash) != file.before {
            return refused("A recovery copy is damaged. Nothing was restored.".into());
        }
        restore.push((&file.path, before, current));
    }
    for (rel, before, current) in restore.iter().rev() {
        if &hash_of(read_current(&run.root, rel)?.as_deref()) != current {
            return refused(format!(
                "“{rel}” changed during recovery. Your newer work was kept."
            ));
        }
        let target = safe_join(&run.root, rel)?;
        match before {
            None => std::fs::remove_file(&target)?,
            Some(before) => write_atomic(&target, before)?,
        }
    }
    journal.state = "recovered".into();
    Ok(write_json(&transaction.join("journal.json"), &journal)?)
}

/// Leaves the files of an unfinished apply as they are now: its journal is offered no more.
pub fn dismiss_recovery(run: &Run, id: &str) -> Result<()> {
    if !is_transaction(id) {
        return refused("Invalid recovery id.".into());
    }
    let mut journal = read_journal(run, id)?;
    journal.state = "dismissed".into();
    Ok(write_json(
        &run.dir.join(id).join("journal.json"),
        &journal,
    )?)
}
