//! 1.10.4's cloud mirror, read only (2.8's `mirrorService.js`): `DATA_DIR/mirror/<project id>.json` records
//! the files a mirrored project's last sync agreed on, which Link uses as the merge's base when the two
//! histories have nothing in common. A clone's record goes into `mirror-aside`, so 1.10.4, gone back to,
//! lists the clone as an ordinary local project.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::error::{GitError, Result};
use crate::pull::Files;
use crate::repo::{open, remote_head, tree_files};
use crate::util::{key_of, sha256_hex};

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The record's `files` (key → `{ hash, rel }`), or `None` when 1.10 didn't mirror the project.
fn read_mirror(data_dir: &Path, id: &str) -> Option<serde_json::Map<String, Value>> {
    if !valid_id(id) {
        return None;
    }
    let data: Value =
        serde_json::from_slice(&fs::read(data_dir.join("mirror").join(format!("{id}.json"))).ok()?)
            .ok()?;
    let (location, rel) = (data["location"].as_str()?, data["rel"].as_str()?);
    if !Path::new(location).is_absolute() || rel.split('/').any(|p| p == "..") {
        return None;
    }
    Some(data["files"].as_object().cloned().unwrap_or_default())
}

/// The files a mirrored project's last sync agreed on, as the merge's base, only where GitHub's copy still
/// has what the record agreed on. GitHub's copy may come from a computer whose last sync was older than this
/// one's, so a file GitHub changed or lacks merges with no base: this computer's stays, GitHub's goes beside
/// it, and nothing is deleted.
pub(crate) fn mirror_base(data_dir: &Path, id: &str, root: &Path) -> Result<Option<Files>> {
    let Some(record) = read_mirror(data_dir, id) else {
        return Ok(None);
    };
    let repo = open(root)?;
    let theirs: HashMap<String, (git2::Oid, i32)> = tree_files(&repo, remote_head(&repo))?
        .into_iter()
        .map(|(rel, x)| (key_of(&rel), x))
        .collect();
    let mut base = Files::new();
    for (key, f) in &record {
        let (Some(hash), Some(rel), Some(x)) =
            (f["hash"].as_str(), f["rel"].as_str(), theirs.get(key))
        else {
            continue;
        };
        if sha256_hex(repo.find_blob(x.0)?.content()) == hash {
            base.insert(rel.to_owned(), *x);
        }
    }
    Ok(Some(base))
}

/// The project has another folder here: 1.10's record of it, if any, goes into `mirror-aside`. A record put
/// aside before keeps its place, and this one goes beside it under a name of its own.
pub(crate) fn set_mirror_aside(data_dir: &Path, id: &str) -> Result<()> {
    if read_mirror(data_dir, id).is_none() {
        return Ok(());
    }
    let (mirror, aside) = (data_dir.join("mirror"), data_dir.join("mirror-aside"));
    fs::create_dir_all(&aside).map_err(|e| GitError::io("create", &aside, e))?;
    let taken = aside.join(format!("{id}.json")).exists() || aside.join(id).exists();
    let name = if taken {
        format!("{id}-{}", crate::util::now_ms())
    } else {
        id.to_owned()
    };
    // the record first: without it 1.10.4 has nothing to mirror, whatever becomes of its base
    let record = mirror.join(format!("{id}.json"));
    fs::rename(&record, aside.join(format!("{name}.json")))
        .map_err(|e| GitError::io("move", &record, e))?;
    match fs::rename(mirror.join(id), aside.join(name)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(GitError::io("move", &mirror.join(id), e))
        }
        _ => Ok(()),
    }
}
