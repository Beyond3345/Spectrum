//! What a project's menu on Home does to it (2.8's `routes/projects.js`): rename, tags, archive, duplicate,
//! remove from the list, Locate… a moved folder, and where its thumbnail is. Blocking IO: background only.
//! Moving to the Bin is the app's (the `trash` crate), then [`remove_project`].

use std::fs;
use std::path::{Path, PathBuf};

use super::{
    APP_DIR, ProjectMeta, create_project, load_registry, meta_file, read_meta, register,
    update_registry, write_meta,
};
use crate::{AppPaths, CoreError};

fn missing(root: &Path) -> CoreError {
    CoreError::refused(
        "Project folder missing",
        format!(
            "The folder for this project isn’t at {} any more. It may have been moved, renamed or deleted.",
            root.display()
        ),
    )
}

/// Reads `project.json`, lets `f` change it and writes it back, keeping the list's copy of the name, tags and
/// archived flag in step (2.8's `updateMeta` + `cacheMeta`). Returns the metadata as saved.
pub fn update_meta(
    registry_file: &Path,
    root: &Path,
    f: impl FnOnce(&mut ProjectMeta),
) -> Result<ProjectMeta, CoreError> {
    let before = read_meta(root)?.ok_or_else(|| missing(root))?;
    let mut next = before.clone();
    f(&mut next);
    next.id.clone_from(&before.id);
    next.normalise();
    if next != before {
        write_meta(root, &next)?;
    }
    if (&next.name, &next.tags, next.archived) != (&before.name, &before.tags, before.archived) {
        update_registry(registry_file, |registry| {
            if let Some(entry) = registry.projects.iter_mut().find(|p| p.id == next.id) {
                entry.name.clone_from(&next.name);
                entry.tags.clone_from(&next.tags);
                entry.archived = next.archived;
            }
        })?;
    }
    Ok(next)
}

/// Changes the name Home shows; the folder keeps its name.
pub fn rename_project(
    registry_file: &Path,
    root: &Path,
    name: &str,
) -> Result<ProjectMeta, CoreError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CoreError::refused(
            "Couldn’t rename",
            "Give the project a name.",
        ));
    }
    update_meta(registry_file, root, |m| name.clone_into(&mut m.name))
}

/// The project's tags: trimmed, empty ones dropped, each once, in the order given.
pub fn set_tags(
    registry_file: &Path,
    root: &Path,
    tags: &[String],
) -> Result<ProjectMeta, CoreError> {
    let mut clean: Vec<String> = Vec::new();
    for tag in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        if !clean.iter().any(|t| t == tag) {
            clean.push(tag.to_owned());
        }
    }
    update_meta(registry_file, root, |m| m.tags = clean)
}

pub fn set_archived(
    registry_file: &Path,
    root: &Path,
    archived: bool,
) -> Result<ProjectMeta, CoreError> {
    update_meta(registry_file, root, |m| m.archived = archived)
}

/// Forgets a project; its folder stays where it is.
pub fn remove_project(registry_file: &Path, id: &str) -> Result<(), CoreError> {
    update_registry(registry_file, |registry| {
        registry.projects.retain(|p| p.id != id);
    })
}

/// A copy of the project beside it (in the projects folder if it lives in the app's data folder), with its
/// tags, main file and file order, but not its `.spectrum` (history, chats) or its Git repository, whose
/// origin is the original's. Links are copied as links, so relative ones stay relative.
pub fn duplicate_project(
    paths: &AppPaths,
    root: &Path,
    name: Option<&str>,
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    let src = read_meta(root)?.ok_or_else(|| missing(root))?;
    let parent = match root.parent() {
        Some(p) if p != paths.data_dir => p.to_path_buf(),
        _ => paths.projects_dir.clone(),
    };
    let name = name
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map_or_else(|| format!("{} copy", src.name), str::to_owned);
    let registry = paths.registry_file();
    let (copy, _) = create_project(&registry, &parent, &name, |dest| {
        copy_tree(root, dest, true)
    })?;
    let meta = update_meta(&registry, &copy, |m| {
        m.tags.clone_from(&src.tags);
        m.main_file.clone_from(&src.main_file);
        m.file_order.clone_from(&src.file_order);
    })?;
    Ok((copy, meta))
}

fn copy_tree(from: &Path, to: &Path, top: bool) -> Result<(), CoreError> {
    let entries = fs::read_dir(from).map_err(|e| CoreError::io("couldn't read", from, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| CoreError::io("couldn't read", from, e))?;
        let name = entry.file_name();
        if top && (name == APP_DIR || name == ".git") {
            continue;
        }
        let (src, dest) = (entry.path(), to.join(&name));
        let kind = entry
            .file_type()
            .map_err(|e| CoreError::io("couldn't read", &src, e))?;
        if kind.is_dir() {
            fs::create_dir_all(&dest).map_err(|e| CoreError::io("couldn't create", &dest, e))?;
            copy_tree(&src, &dest, false)?;
        } else if kind.is_symlink() {
            copy_link(&src, &dest)?;
        } else {
            fs::copy(&src, &dest).map_err(|e| CoreError::io("couldn't copy", &src, e))?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn copy_link(src: &Path, dest: &Path) -> Result<(), CoreError> {
    let target = fs::read_link(src).map_err(|e| CoreError::io("couldn't read", src, e))?;
    std::os::unix::fs::symlink(target, dest).map_err(|e| CoreError::io("couldn't copy", src, e))
}

// ponytail: Windows needs a privilege for links, so a link is copied as what it points to; a link to a folder is skipped
#[cfg(not(unix))]
fn copy_link(src: &Path, dest: &Path) -> Result<(), CoreError> {
    if src.is_file() {
        fs::copy(src, dest).map_err(|e| CoreError::io("couldn't copy", src, e))?;
    }
    Ok(())
}

/// Locate…: points a listed project at the folder it was moved to. `refused` are the folders that can't be a
/// project (the drive, home, Desktop, Documents, Downloads, the data and projects folders, sync roots).
pub fn relocate_project(
    registry_file: &Path,
    id: &str,
    folder: &Path,
    refused: &[PathBuf],
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    const TITLE: &str = "Couldn’t use that folder";
    let root = fs::canonicalize(folder)
        .map_err(|_| CoreError::refused(TITLE, "That folder doesn’t exist."))?;
    if !root.is_dir() {
        return Err(CoreError::refused(
            TITLE,
            "That path is a file, not a folder.",
        ));
    }
    let real = |p: &PathBuf| fs::canonicalize(p).unwrap_or_else(|_| p.clone());
    if root.parent().is_none() || refused.iter().map(real).any(|r| r == root) {
        return Err(CoreError::refused(
            TITLE,
            "That folder can’t be used as a project. Choose a folder inside it.",
        ));
    }
    let registry = load_registry(registry_file)?;
    let entry = registry
        .projects
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| CoreError::refused(TITLE, "Project not found."))?;
    let found = read_meta(&root)?;
    let folder_id = found.as_ref().map(|m| m.id.as_str());
    for other in registry.projects.iter().filter(|p| p.id != id) {
        let path = real(&other.path);
        if Some(other.id.as_str()) == folder_id || path == root {
            return Err(CoreError::refused(
                TITLE,
                "That folder belongs to another project in the list.",
            ));
        }
        if path.starts_with(&root) {
            return Err(CoreError::refused(
                TITLE,
                format!(
                    "That folder contains “{}”, which is already in the project list.",
                    other.name
                ),
            ));
        }
        if root.starts_with(&path) {
            return Err(CoreError::refused(
                TITLE,
                format!(
                    "That folder is inside “{}”, which is already in the project list.",
                    other.name
                ),
            ));
        }
    }
    let own = found.filter(|m| m.id == id);
    let mut meta = own.clone().unwrap_or_else(|| ProjectMeta {
        created_at: entry.added_at.clone(),
        ..ProjectMeta::default()
    });
    id.clone_into(&mut meta.id);
    if meta.name.is_empty() {
        meta.name.clone_from(&entry.name);
    }
    meta.normalise();
    if own.as_ref() != Some(&meta) {
        write_meta(&root, &meta)?;
    }
    register(registry_file, &root, &meta)?;
    Ok((root, meta))
}

/// Where this computer keeps the project's thumbnail (2.8 writes the first page of the last PDF there).
pub fn thumbnail_target(paths: &AppPaths, id: &str) -> PathBuf {
    paths.project_cache_dir(id).join("thumbnail.png")
}

/// The project's thumbnail: this computer's, or the one 1.7.0 and earlier kept in the folder.
pub fn thumbnail_file(paths: &AppPaths, root: &Path, id: &str) -> Option<PathBuf> {
    [
        thumbnail_target(paths, id),
        root.join(APP_DIR).join("thumbnail.png"),
    ]
    .into_iter()
    .find(|f| f.is_file())
}

/// The project folder is still a project (its `project.json` is there).
pub fn is_present(root: &Path) -> bool {
    meta_file(root).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, AppPaths, PathBuf, ProjectMeta) {
        let dir = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(dir.path()).unwrap();
        let paths = AppPaths::new(base.join("data"), base.join("logs"), base.join("Spectrum"));
        let (root, meta) = create_project(
            &paths.registry_file(),
            &paths.projects_dir,
            "Paper",
            |root| {
                fs::write(
                    root.join("main.tex"),
                    "\\documentclass{article}\\begin{document}\\end{document}",
                )
                .map_err(|e| CoreError::io("write", root, e))?;
                fs::create_dir_all(root.join(".git")).map_err(|e| CoreError::io("mk", root, e))
            },
        )
        .unwrap();
        (dir, paths, root, meta)
    }

    #[test]
    fn renames_tags_and_archives_in_step_with_the_list() {
        let (_dir, paths, root, _) = setup();
        let reg = paths.registry_file();
        rename_project(&reg, &root, "  Thesis ").unwrap();
        set_tags(
            &reg,
            &root,
            &[
                " IEEE ".into(),
                "IEEE".into(),
                String::new(),
                "Draft".into(),
            ],
        )
        .unwrap();
        let meta = set_archived(&reg, &root, true).unwrap();
        assert_eq!(meta.name, "Thesis");
        assert_eq!(meta.tags, ["IEEE", "Draft"]);
        let listed = &load_registry(&reg).unwrap().projects[0];
        assert_eq!((listed.name.as_str(), listed.archived), ("Thesis", true));
        assert_eq!(listed.tags, ["IEEE", "Draft"]);
        assert!(rename_project(&reg, &root, " ").is_err());
    }

    #[test]
    fn duplicates_without_history_or_repository() {
        let (_dir, paths, root, meta) = setup();
        set_tags(&paths.registry_file(), &root, &["A".into()]).unwrap();
        let (copy, copied) = duplicate_project(&paths, &root, None).unwrap();
        assert_eq!(copied.name, "Paper copy");
        assert_ne!(copied.id, meta.id);
        assert_eq!(copied.tags, ["A"]);
        assert!(copy.join("main.tex").is_file() && !copy.join(".git").exists());
        assert_eq!(
            load_registry(&paths.registry_file())
                .unwrap()
                .projects
                .len(),
            2
        );
        remove_project(&paths.registry_file(), &copied.id).unwrap();
        assert_eq!(
            load_registry(&paths.registry_file())
                .unwrap()
                .projects
                .len(),
            1
        );
        assert!(copy.is_dir());
    }

    #[test]
    fn locates_a_moved_folder_and_refuses_others() {
        let (_dir, paths, root, meta) = setup();
        let reg = paths.registry_file();
        let moved = paths.projects_dir.join("Moved");
        fs::rename(&root, &moved).unwrap();
        assert!(!is_present(&root));
        let refused = [paths.projects_dir.clone()];
        assert!(relocate_project(&reg, &meta.id, &paths.projects_dir, &refused).is_err());
        let (at, again) = relocate_project(&reg, &meta.id, &moved, &refused).unwrap();
        assert_eq!(
            (at.as_path(), again.id.as_str()),
            (moved.as_path(), meta.id.as_str())
        );
        assert_eq!(load_registry(&reg).unwrap().projects[0].path, moved);
        let inner = moved.join("inner");
        fs::create_dir_all(&inner).unwrap();
        let err = relocate_project(&reg, "other", &inner, &refused).unwrap_err();
        assert!(err.to_string().contains("Project not found"));
        assert!(thumbnail_file(&paths, &moved, &meta.id).is_none());
    }
}

/// Resolve and validate Home's Open Existing Folder selection, before recording any metadata.
pub fn check_open_folder(
    paths: &AppPaths,
    folder: &Path,
    refused: &[PathBuf],
    home: &Path,
    sync_roots: &[crate::paths::SyncRoot],
) -> Result<PathBuf, CoreError> {
    let root = fs::canonicalize(folder).map_err(|e| CoreError::io("couldn’t find", folder, e))?;
    let reject = |detail: String| CoreError::refused("Couldn’t open the folder", detail);
    if !root.is_dir()
        || root.parent().is_none()
        || refused.iter().any(|p| real_or_original(p) == root)
    {
        return Err(reject(
            "That folder can’t be used as a project. Choose a folder inside it.".into(),
        ));
    }
    let registry = load_registry(&paths.registry_file())?;
    for entry in &registry.projects {
        let other = real_or_original(&entry.path);
        let id = &entry.id;
        if !id.is_empty()
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            && other.is_dir()
            && let Some(cloud) = legacy_cloud_folder(&paths.data_dir, id)
            && root.starts_with(&cloud)
            && !other.starts_with(&cloud)
        {
            let name = if entry.name.is_empty() {
                "a project"
            } else {
                &entry.name
            };
            return Err(reject(format!(
                "This is the cloud copy of “{name}” that Spectrum 1.10 kept in step with the project on this computer. Open “{name}” from the projects list instead."
            )));
        }
    }
    let sync_roots: Vec<_> = sync_roots
        .iter()
        .map(|sync| crate::paths::SyncRoot {
            path: real_or_original(&sync.path),
            provider: sync.provider,
        })
        .collect();
    if crate::paths::place_of(&root, &real_or_original(home), &sync_roots).is_some()
        && holds_project(
            &root,
            3,
            std::time::Instant::now() + std::time::Duration::from_secs(5),
        )
    {
        return Err(reject(
            "That folder holds other projects. Open one of them instead.".into(),
        ));
    }
    for entry in &registry.projects {
        let other = real_or_original(&entry.path);
        if other == root {
            continue;
        }
        let relation = if root.starts_with(&other) {
            "is inside"
        } else if other.starts_with(&root) {
            "contains"
        } else {
            continue;
        };
        return Err(reject(format!(
            "That folder {relation} “{}”, which is already in the project list.",
            entry.name
        )));
    }
    Ok(root)
}

fn real_or_original(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn legacy_cloud_folder(data: &Path, id: &str) -> Option<PathBuf> {
    let file = data.join("mirror").join(format!("{id}.json"));
    let record = crate::json::read_object(&file).ok()??;
    let location = Path::new(record.get("location")?.as_str()?);
    let rel = Path::new(record.get("rel")?.as_str()?);
    if !location.is_absolute() || (!rel.as_os_str().is_empty() && !super::refs::plain_relative(rel))
    {
        return None;
    }
    Some(real_or_original(&location.join(rel)))
}

fn holds_project(root: &Path, depth: u8, deadline: std::time::Instant) -> bool {
    fs::read_dir(root).is_ok_and(|entries| {
        entries
            .flatten()
            .take_while(|_| std::time::Instant::now() < deadline)
            .any(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !entry.file_type().is_ok_and(|kind| kind.is_dir())
                    || name.starts_with('.')
                    || super::tree::hidden_name(&name, super::EntryKind::Dir)
                {
                    return false;
                }
                let path = entry.path();
                read_meta(&path)
                    .ok()
                    .flatten()
                    .is_some_and(|m| m.has_valid_id())
                    || (depth > 1 && holds_project(&path, depth - 1, deadline))
            })
    })
}

#[cfg(test)]
mod open_existing_tests {
    use super::*;
    use crate::paths::{SyncProvider, SyncRoot};

    #[test]
    fn refuses_subfolders_and_parents_but_allows_siblings_and_reopening() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let paths = AppPaths::new(home.join("data"), home.join("logs"), home.join("projects"));
        let parent = home.join("work");
        let project = parent.join("paper");
        let child = project.join("figures");
        let sibling = parent.join("paper-copy");
        fs::create_dir_all(&child).unwrap();
        fs::create_dir_all(&sibling).unwrap();
        register(
            &paths.registry_file(),
            &project,
            &ProjectMeta {
                id: "one".into(),
                name: "Paper".into(),
                ..ProjectMeta::default()
            },
        )
        .unwrap();
        for (path, detail) in [(&child, "is inside"), (&parent, "contains")] {
            let result = check_open_folder(&paths, path, &[], home, &[])
                .unwrap_err()
                .notice();
            assert!(result.detail.contains(detail));
            assert!(result.detail.contains("Paper"));
        }
        for path in [project, sibling] {
            assert_eq!(
                check_open_folder(&paths, &path, &[], home, &[]).unwrap(),
                fs::canonicalize(path).unwrap()
            );
        }
    }

    #[test]
    fn cloud_project_holders_and_active_legacy_copies_are_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let paths = AppPaths::new(home.join("data"), home.join("logs"), home.join("projects"));
        let sync = home.join("Dropbox");
        let holder = sync.join("work");
        let cloud_copy = holder.join("cloud-paper");
        let local = home.join("local-paper");
        let roots = [SyncRoot {
            provider: SyncProvider::Dropbox,
            path: sync.clone(),
        }];
        fs::create_dir_all(&local).unwrap();
        let meta = ProjectMeta {
            id: "paper".into(),
            name: "Paper".into(),
            ..ProjectMeta::default()
        };
        write_meta(&cloud_copy, &meta).unwrap();
        assert!(
            check_open_folder(&paths, &holder, &[], home, &roots)
                .unwrap_err()
                .notice()
                .detail
                .contains("holds other projects")
        );
        assert!(check_open_folder(&paths, &cloud_copy, &[], home, &roots).is_ok());
        register(&paths.registry_file(), &local, &meta).unwrap();
        crate::json::write_pretty(
            &paths.data_dir.join("mirror/paper.json"),
            &serde_json::json!({"location": sync, "rel": "work/cloud-paper"}),
        )
        .unwrap();
        assert!(
            check_open_folder(&paths, &cloud_copy, &[], home, &roots)
                .unwrap_err()
                .notice()
                .detail
                .contains("cloud copy of “Paper”")
        );
        fs::remove_dir(local).unwrap();
        assert!(check_open_folder(&paths, &cloud_copy, &[], home, &roots).is_ok());
    }
}
