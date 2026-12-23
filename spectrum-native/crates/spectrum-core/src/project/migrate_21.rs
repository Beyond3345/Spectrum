//! Move projects from the pre-2.1 diagram and image layout, with a caller-owned checkpoint.

use crate::notice_text;
use crate::notices::Key as K;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde_json::Value;

use super::{read_meta, refs, write_meta};
use crate::{CoreError, json};

pub const CHECKPOINT: &str = "Before moving diagrams";

/// Migrate only existing project metadata without a current layout. The checkpoint runs before
/// any move or document edit. Returns the number of files moved.
pub fn migrate(
    root: &Path,
    checkpoint: impl FnOnce() -> Result<(), CoreError>,
) -> Result<usize, CoreError> {
    let lock = json::lock_for(&root.join(".spectrum/layout-migration"));
    let _held = lock.lock();
    // a project.json that can't be read as JSON says nothing of the layout: nothing is moved, and opening
    // the folder goes on to set the file aside (`read_meta_or_set_aside`)
    let meta = match read_meta(root) {
        Err(CoreError::Unreadable { .. }) => None,
        other => other?,
    };
    let Some(mut meta) = meta else {
        return Ok(0);
    };
    if !meta.has_valid_id()
        || meta
            .extra
            .get("layout")
            .is_some_and(|v| v.as_u64().is_some_and(|n| n >= 2))
    {
        return Ok(0);
    }
    let moves = plan(root)?;
    if !moves.is_empty() {
        let updates = refs::plan_batch(root, &moves)?;
        checkpoint()?;
        move_files(root, &moves, &updates)?;
        for (source, _) in &moves {
            for folder in source
                .ancestors()
                .skip(1)
                .take_while(|p| !p.as_os_str().is_empty())
            {
                let _ = fs::remove_dir(root.join(folder));
            }
        }
    }
    meta.extra.insert("layout".into(), Value::from(2));
    write_meta(root, &meta)?;
    Ok(moves.len())
}

fn plan(root: &Path) -> Result<Vec<(PathBuf, PathBuf)>, CoreError> {
    for name in ["figures", "images", "diagrams"] {
        match fs::symlink_metadata(root.join(name)) {
            Ok(meta) if !meta.is_dir() => return Ok(Vec::new()),
            Ok(_) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(CoreError::io("couldn’t read", &root.join(name), err)),
        }
    }
    let files = refs::project_files(root)?;
    let marker = Regex::new(
        r"(?m)^(?:%%?|//) spectrum-diagram v1 [A-Za-z0-9+/=]+ [0-9a-f]{16}[ \t]*\r?$",
    )
    .map_err(|err| CoreError::refused(notice_text(K::CouldntFindDiagrams), err.to_string()))?;
    let known: HashSet<_> = files.iter().collect();
    let mut groups: BTreeMap<_, Vec<PathBuf>> = BTreeMap::new();
    for file in &files {
        if file.parent() != Some(Path::new("figures")) {
            continue;
        }
        let ext = file
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if ext != "mmd" {
            if !matches!(ext.as_str(), "tex" | "typ") {
                continue;
            }
            let abs = root.join(file);
            match fs::read_to_string(&abs) {
                Ok(text) if marker.is_match(&text) => {}
                Ok(_) => continue,
                Err(err) if err.kind() == io::ErrorKind::InvalidData => continue,
                Err(err) => return Err(CoreError::io("couldn’t read", &abs, err)),
            }
        }
        groups
            .entry(file.with_extension(""))
            .or_default()
            .push(file.clone());
    }
    let mut moves = Vec::new();
    for (stem, mut group) in groups {
        for ext in ["pdf", "png"] {
            let mut preview = stem.as_os_str().to_os_string();
            preview.push(".");
            preview.push(ext);
            let preview = PathBuf::from(preview);
            if known.contains(&preview) {
                group.push(preview);
            }
        }
        let group: Vec<_> = group
            .into_iter()
            .filter_map(|from| {
                let to = Path::new("diagrams").join(from.file_name()?);
                Some((from, to))
            })
            .collect();
        if !group
            .iter()
            .any(|(_, to)| occupied(root, to, &HashSet::new()))
        {
            moves.extend(group);
        }
    }
    // 2.8 moved images as a set, if every destination was free after moving the diagrams.
    let vacated = moves.iter().map(|(from, _)| from.clone()).collect();
    let pictures: Vec<_> = files
        .into_iter()
        .filter_map(|from| {
            let to = Path::new("figures").join(from.strip_prefix("images").ok()?);
            Some((from, to))
        })
        .collect();
    if !pictures.iter().any(|(_, to)| occupied(root, to, &vacated)) {
        moves.extend(pictures);
    }
    Ok(moves)
}

/// Treat dangling links and non-directory ancestors as collisions as well.
fn occupied(root: &Path, path: &Path, vacated: &HashSet<PathBuf>) -> bool {
    for (depth, part) in path
        .ancestors()
        .take_while(|p| !p.as_os_str().is_empty())
        .enumerate()
    {
        if vacated.contains(part) {
            continue;
        }
        match fs::symlink_metadata(root.join(part)) {
            Ok(meta) if depth == 0 || !meta.is_dir() => return true,
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return true,
        }
    }
    false
}

fn move_files(
    root: &Path,
    moves: &[(PathBuf, PathBuf)],
    updates: &[refs::RefUpdate],
) -> Result<(), CoreError> {
    let mut finished = Vec::new();
    let result = (|| {
        for (from, to) in moves {
            let (source, target) = (root.join(from), root.join(to));
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| CoreError::io("couldn’t create", parent, e))?;
            }
            move_no_replace(&source, &target)
                .map_err(|e| CoreError::io("couldn’t move", &source, e))?;
            finished.push((source, target));
        }
        refs::apply_rewrite(root, updates)
    })();
    if result.is_err() {
        for (source, target) in finished.into_iter().rev() {
            if let Err(error) = move_no_replace(&target, &source) {
                tracing::warn!(%error, path = %target.display(), "couldn’t roll back the diagram move");
            }
        }
    }
    result
}

fn move_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    // A hard link claims the name atomically and retains the file's attributes.
    match fs::hard_link(from, to) {
        Ok(()) => {}
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::AlreadyExists | io::ErrorKind::NotFound
            ) =>
        {
            return Err(e);
        }
        // exFAT, FAT and many network shares have no hard links
        Err(_) => copy_new(from, to)?,
    }
    if let Err(error) = fs::remove_file(from) {
        let _ = fs::remove_file(to);
        return Err(error);
    }
    Ok(())
}

/// A copy of `from` at `to`, a name nothing has yet.
fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = fs::File::open(from)?;
    let mut target = fs::File::create_new(to)?;
    let copied = io::copy(&mut source, &mut target).and_then(|_| target.sync_all());
    if copied.is_err() {
        drop(target);
        let _ = fs::remove_file(to);
    }
    copied
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::ProjectMeta;

    #[test]
    fn a_volume_without_hard_links_gets_a_copy_and_never_over_a_file() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "a.tex", "drawing");
        let (from, to) = (dir.path().join("a.tex"), dir.path().join("b.tex"));
        copy_new(&from, &to).unwrap();
        assert_eq!(fs::read_to_string(&to).unwrap(), "drawing");
        fs::write(&from, "other").unwrap();
        assert_eq!(
            copy_new(&from, &to).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(&to).unwrap(), "drawing");
    }

    fn put(root: &Path, rel: &str, body: &str) {
        let file = root.join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, body).unwrap();
    }

    fn legacy(root: &Path) {
        write_meta(
            root,
            &ProjectMeta {
                id: "legacy".into(),
                ..ProjectMeta::default()
            },
        )
        .unwrap();
    }

    #[test]
    fn migrates_composer_sources_previews_and_images_after_checkpoint() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        legacy(root);
        put(
            root,
            "figures/diagram.tex",
            "% spectrum-diagram v1 e30= 0123456789abcdef\n",
        );
        put(root, "figures/diagram.pdf", "preview");
        put(root, "figures/diagram.png", "preview");
        put(root, "figures/trend.v1.mmd", "graph LR");
        put(root, "figures/trend.v1.png", "preview");
        put(root, "figures/trend.png", "unrelated image");
        put(root, "figures/manual.tex", "% hand-written");
        put(root, "images/maps/river.png", "river");
        let before = r"\input{figures/diagram}\includegraphics{figures/diagram}\includegraphics{images/maps/river.png}";
        put(root, "main.tex", before);
        let count = migrate(root, || {
            assert!(root.join("figures/diagram.tex").is_file());
            assert!(!root.join("diagrams").exists());
            assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), before);
            Ok(())
        })
        .unwrap();
        assert_eq!(count, 6);
        assert!(root.join("diagrams/diagram.tex").is_file());
        assert!(root.join("diagrams/diagram.pdf").is_file());
        assert!(root.join("diagrams/trend.v1.png").is_file());
        assert!(root.join("figures/trend.png").is_file());
        assert!(root.join("figures/manual.tex").is_file());
        assert!(root.join("figures/maps/river.png").is_file());
        assert!(!root.join("images").exists());
        assert_eq!(
            fs::read_to_string(root.join("main.tex")).unwrap(),
            r"\input{diagrams/diagram}\includegraphics{diagrams/diagram}\includegraphics{figures/maps/river.png}"
        );
        assert_eq!(migrate(root, || panic!("already migrated")).unwrap(), 0);
    }

    #[test]
    fn conflicts_leave_whole_groups_alone_and_checkpoint_failure_makes_no_move() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        legacy(root);
        put(root, "figures/occupied.mmd", "graph TD");
        put(root, "figures/occupied.png", "old preview");
        put(root, "diagrams/occupied.png", "new preview");
        put(root, "images/occupied.png", "image");
        put(root, "images/otherwise-free.png", "image");
        put(root, "figures/free.mmd", "graph LR");
        assert!(
            migrate(root, || Err(CoreError::refused(
                "Checkpoint failed",
                "test"
            )))
            .is_err()
        );
        assert!(root.join("figures/free.mmd").is_file());
        assert_eq!(migrate(root, || Ok(())).unwrap(), 1);
        assert!(root.join("diagrams/free.mmd").is_file());
        for file in [
            "figures/occupied.mmd",
            "figures/occupied.png",
            "images/occupied.png",
            "images/otherwise-free.png",
        ] {
            assert!(root.join(file).is_file(), "{file}");
        }
        assert_eq!(
            fs::read_to_string(root.join("diagrams/occupied.png")).unwrap(),
            "new preview"
        );
    }
}
