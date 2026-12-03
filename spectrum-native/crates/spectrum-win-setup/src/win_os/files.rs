//! Commit the verified payload with per-file replacement and rollback.

use super::{
    INVENTORY, SETUP, check_installed_path, prune_parents, registry, remove_empty_directory,
};
use crate::payload;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

pub(super) fn publish(
    stage: &Path,
    root: &Path,
    existing: &[PathBuf],
    parent: &Path,
) -> io::Result<()> {
    let mut files = Vec::new();
    collect(stage, Path::new(""), &mut files)?;
    files.sort_unstable();
    let inventory = PathBuf::from(INVENTORY);
    let mut list = fs::File::options()
        .create_new(true)
        .write(true)
        .open(stage.join(&inventory))?;
    for path in &files {
        write_path(&mut list, path)?;
    }
    if !stage.join(SETUP).is_file() {
        // Offline repair runs from the already installed copy.
        write_path(&mut list, Path::new(SETUP))?;
    }
    list.sync_all()?;
    drop(list);

    if !root.exists() {
        return payload::move_file(stage, root);
    }

    let backup = tempfile::tempdir_in(parent)?;
    let mut changes = Vec::new();
    let obsolete = existing
        .iter()
        .filter(|p| *p != Path::new(SETUP) && !files.contains(p));
    let outcome = (|| {
        for file in files.iter().chain(std::iter::once(&inventory)) {
            let target = root.join(file);
            check_installed_path(root, &target)?;
            payload::ensure_directory(
                target
                    .parent()
                    .ok_or_else(|| io::Error::other("Missing install path"))?,
            )?;
            let mut change = Change {
                target,
                backup: None,
            };
            if change.target.exists() {
                if change.target.is_dir() {
                    return Err(io::Error::new(
                        io::ErrorKind::IsADirectory,
                        format!(
                            "cannot replace directory {} with a file",
                            change.target.display()
                        ),
                    ));
                }
                let saved = backup.path().join(changes.len().to_string());
                // Clear read-only flags and rename the existing file out of the way first:
                // on Windows NTFS, renaming a running or Defender-scanned .exe/.dll on the
                // same volume succeeds where MoveFileExW(REPLACE_EXISTING) fails with os error 5.
                if let Ok(meta) = fs::metadata(&change.target) {
                    let mut perms = meta.permissions();
                    if perms.readonly() {
                        #[allow(clippy::permissions_set_readonly_false)]
                        perms.set_readonly(false);
                        let _ = fs::set_permissions(&change.target, perms);
                    }
                }
                payload::move_file(&change.target, &saved).map_err(|err| {
                    io::Error::new(
                        err.kind(),
                        format!("backing up {}: {err}", change.target.display()),
                    )
                })?;
                change.backup = Some(saved);
            }
            let target = change.target.clone();
            changes.push(change);
            payload::move_file(&stage.join(file), &target).map_err(|err| {
                io::Error::new(
                    err.kind(),
                    format!("installing {}: {err}", target.display()),
                )
            })?;
        }
        for file in obsolete {
            let target = root.join(file);
            check_installed_path(root, &target)?;
            if target.exists() {
                let saved = backup.path().join(changes.len().to_string());
                payload::move_file(&target, &saved)?;
                changes.push(Change {
                    target,
                    backup: Some(saved),
                });
            }
        }
        Ok::<(), io::Error>(())
    })();
    if let Err(error) = outcome {
        let mut restore_error = None;
        for change in changes.into_iter().rev() {
            if let Err(error) = change.rollback(root) {
                restore_error = Some(error);
            }
        }
        if let Some(restore_error) = restore_error {
            let location = backup.keep();
            return Err(io::Error::other(format!(
                "{error}. Rollback also failed ({restore_error}). Backup: {}",
                location.display()
            )));
        }
        return Err(error);
    }
    for file in existing
        .iter()
        .filter(|p| *p != Path::new(SETUP) && !files.contains(p))
    {
        prune_parents(root, &root.join(file))?;
    }
    Ok(())
}

struct Change {
    target: PathBuf,
    backup: Option<PathBuf>,
}

impl Change {
    fn rollback(self, root: &Path) -> io::Result<()> {
        if let Some(backup) = self.backup {
            payload::move_file(&backup, &self.target)
        } else {
            registry::gone(fs::remove_file(&self.target))?;
            prune_parents(root, &self.target)
        }
    }
}

fn write_path(file: &mut fs::File, path: &Path) -> io::Result<()> {
    writeln!(file, "{}", path.to_string_lossy().replace('\\', "/"))
}

fn collect(root: &Path, relative: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(root.join(relative))? {
        let entry = entry?;
        let path = relative.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            collect(root, &path, files)?;
            remove_empty_directory(&entry.path())?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}
