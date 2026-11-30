//! Move to this computer (2.8's `projectCopy.js` and its move-here route): a project still used in a sync
//! app's folder is copied into the projects folder, compared file by file, and listed there. The folder in
//! the sync app's folder stays as it is, as another computer may still use it. A copy is either whole or
//! not there at all. Blocking.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use spectrum_core::paths::{SyncRoot, place_of};
use spectrum_core::project::{make_unique_folder, sanitise_folder_name, update_registry};

use crate::error::{GitError, Result};
use crate::util::hex;

/// 1.10's presence in the project, which each computer writes for itself.
const EXCLUDE: &str = ".spectrum/open";
const META: &str = ".spectrum/project.json";
/// Explorer, TeX and the Bin stop at 260 characters, the last one the end of the string.
const MAX_WINDOWS_PATH: usize = 259;

fn refused<T>(why: String) -> Result<T> {
    Err(GitError::Refused(why))
}

fn hash_file(file: &Path) -> Result<String> {
    let mut f = fs::File::open(file).map_err(|e| GitError::io("read", file, e))?;
    let (mut hash, mut buf) = (Sha256::new(), vec![0u8; 1 << 16]);
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| GitError::io("read", file, e))?;
        if n == 0 {
            return Ok(hex(&hash.finalize()));
        }
        hash.update(&buf[..n]);
    }
}

/// Every file under `root` but the excluded, '/'-separated with its size. A link anywhere stops it, as sync
/// apps don't carry links.
fn files_in(root: &Path, rel: &str, found: &mut Vec<(String, u64)>) -> Result<()> {
    let dir = if rel.is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel)
    };
    for entry in fs::read_dir(&dir).map_err(|e| GitError::io("list", &dir, e))? {
        let entry = entry.map_err(|e| GitError::io("list", &dir, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let item = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        if item == EXCLUDE {
            continue;
        }
        let kind = entry
            .file_type()
            .map_err(|e| GitError::io("read", &entry.path(), e))?;
        if kind.is_symlink() {
            return refused(format!(
                "“{item}” is a symbolic link, which sync apps don’t copy. Put what it points to in its place, then try again."
            ));
        }
        if kind.is_dir() {
            files_in(root, &item, found)?;
        } else if kind.is_file() {
            let size = entry
                .metadata()
                .map_err(|e| GitError::io("read", &entry.path(), e))?
                .len();
            found.push((item, size));
        }
    }
    Ok(())
}

/// Windows `MAX_PATH` counts UTF-16 code units (`WCHAR`), not UTF-8 bytes.
fn windows_path_len(path: &Path) -> usize {
    path.to_string_lossy().encode_utf16().count()
}

/// The project at `from` copied to the new, empty folder `to`, project.json last (so a computer that finds
/// the folder before the rest has arrived doesn't take it for the whole project), then every file's size
/// and SHA-256 compared. On any failure `to` is removed again.
fn copy_project(from: &Path, to: &Path, windows: bool) -> Result<usize> {
    let mut files = Vec::new();
    files_in(from, "", &mut files)?;
    if windows
        && let Some((rel, _)) = files
            .iter()
            .find(|(rel, _)| windows_path_len(&to.join(rel)) > MAX_WINDOWS_PATH)
    {
        return refused(format!(
            "“{rel}” would have a path of {} characters there, more than Windows allows ({MAX_WINDOWS_PATH}). Shorten its name or its folders’ names, then try again.",
            windows_path_len(&to.join(rel))
        ));
    }
    // project.json last
    files.sort_by_key(|(rel, _)| rel == META);
    for (rel, size) in &files {
        let (src, dest) = (from.join(rel), to.join(rel));
        if let Some(dir) = dest.parent() {
            fs::create_dir_all(dir).map_err(|e| GitError::io("create", dir, e))?;
        }
        // never over a file
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest)
            .map_err(|e| GitError::io("write", &dest, e))?;
        let mut input = fs::File::open(&src).map_err(|e| GitError::io("read", &src, e))?;
        std::io::copy(&mut input, &mut out).map_err(|e| GitError::io("copy", &src, e))?;
        out.sync_all()
            .map_err(|e| GitError::io("write", &dest, e))?;
        drop(out);
        let copied = fs::metadata(&dest)
            .map_err(|e| GitError::io("read", &dest, e))?
            .len();
        if copied != *size || hash_file(&src)? != hash_file(&dest)? {
            return refused(format!("“{rel}” didn’t copy correctly. Try again."));
        }
    }
    Ok(files.len())
}

/// Where a moved project went, and where it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub root: PathBuf,
    pub files: usize,
    /// The sync app whose folder it was in, and the folder left there.
    pub left_in: String,
    pub left: PathBuf,
}

/// Move to this computer: the project `id` at `root` copied into `parent` (the projects folder) and its
/// entry in `registry_file` pointed at the copy. Refused when `root` isn't in a sync app's folder, or
/// `parent` is in one too. The caller makes sure nothing is compiling or writing the project meanwhile.
pub fn move_here(
    root: &Path,
    id: &str,
    parent: &Path,
    registry_file: &Path,
    home: &Path,
    sync_roots: &[SyncRoot],
) -> Result<Moved> {
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(place) = place_of(root, home, sync_roots) else {
        return refused(format!("“{name}” is already on this computer."));
    };
    if !parent.is_absolute() {
        return refused("The location must be a full folder path.".into());
    }
    fs::create_dir_all(parent).map_err(|e| GitError::io("create", parent, e))?;
    let parent = fs::canonicalize(parent).map_err(|e| GitError::io("open", parent, e))?;
    if let Some(there) = place_of(&parent, home, sync_roots) {
        return refused(format!(
            "The folder new projects go in is in {} too. Choose another one in Settings › Projects first.",
            there.provider.label()
        ));
    }
    let target = make_unique_folder(&parent, &sanitise_folder_name(&name))?;
    let done = copy_project(root, &target, cfg!(windows)).and_then(|files| {
        let moved = update_registry(registry_file, |registry| {
            registry
                .projects
                .iter_mut()
                .find(|p| p.id == id)
                .map(|p| p.path.clone_from(&target))
                .is_some()
        })?;
        if moved {
            Ok(files)
        } else {
            refused(format!("“{name}” isn’t in the list of projects."))
        }
    });
    match done {
        Ok(files) => Ok(Moved {
            root: target,
            files,
            left_in: place.provider.label().to_owned(),
            left: root.to_path_buf(),
        }),
        Err(err) => {
            let _ = fs::remove_dir_all(&target);
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectrum_core::paths::SyncProvider;
    use spectrum_core::project::{ProjectMeta, load_registry, read_meta, register};

    fn write(root: &Path, rel: &str, bytes: &[u8]) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    #[test]
    fn a_project_in_a_sync_apps_folder_is_copied_whole_checked_and_listed_from_its_new_place() {
        let dir = tempfile::tempdir().unwrap();
        let tmp = fs::canonicalize(dir.path()).unwrap();
        let (drive, projects, registry) = (
            tmp.join("Dropbox"),
            tmp.join("Spectrum"),
            tmp.join("data/registry.json"),
        );
        let roots = [SyncRoot {
            path: drive.clone(),
            provider: SyncProvider::Dropbox,
        }];
        let root = drive.join("Thesis");
        write(
            &root,
            ".spectrum/project.json",
            br#"{"id":"p1","name":"Thesis","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z"}"#,
        );
        write(&root, "main.tex", b"\\documentclass{article}\n");
        write(&root, "figures/plot.png", &vec![7u8; 200_000]);
        write(&root, ".spectrum/history/index.json", b"{}");
        write(&root, ".spectrum/open/abc.json", b"{}");
        let meta: ProjectMeta = read_meta(&root).unwrap().unwrap();
        fs::create_dir_all(registry.parent().unwrap()).unwrap();
        register(&registry, &root, &meta).unwrap();

        let moved = move_here(&root, "p1", &projects, &registry, &tmp, &roots).unwrap();
        assert_eq!(moved.root, projects.join("Thesis"));
        assert_eq!(moved.left_in, "Dropbox");
        assert_eq!(moved.files, 4);
        assert_eq!(
            fs::read(moved.root.join("figures/plot.png")).unwrap(),
            vec![7u8; 200_000]
        );
        assert!(moved.root.join(".spectrum/history/index.json").exists());
        assert!(
            !moved.root.join(".spectrum/open").exists(),
            "each computer's own"
        );
        // the copy in the sync app's folder stays as it is
        assert!(root.join("main.tex").exists() && root.join(".spectrum/open/abc.json").exists());
        assert_eq!(
            load_registry(&registry).unwrap().projects[0].path,
            moved.root
        );

        // already here; and never into another sync folder
        let again = move_here(&moved.root, "p1", &projects, &registry, &tmp, &roots);
        assert!(
            matches!(again, Err(GitError::Refused(m)) if m.contains("already on this computer"))
        );
        let into = move_here(&root, "p1", &drive.join("Other"), &registry, &tmp, &roots);
        assert!(matches!(into, Err(GitError::Refused(m)) if m.contains("in Dropbox too")));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stops_the_move_and_nothing_is_left_behind() {
        let dir = tempfile::tempdir().unwrap();
        let tmp = fs::canonicalize(dir.path()).unwrap();
        let roots = [SyncRoot {
            path: tmp.join("Drive"),
            provider: SyncProvider::OneDrive,
        }];
        let root = tmp.join("Drive/Paper");
        write(
            &root,
            ".spectrum/project.json",
            br#"{"id":"p1","name":"Paper"}"#,
        );
        write(&root, "main.tex", b"x");
        std::os::unix::fs::symlink("main.tex", root.join("zz-link.tex")).unwrap();
        let registry = tmp.join("registry.json");
        let err = move_here(&root, "p1", &tmp.join("Here"), &registry, &tmp, &roots).unwrap_err();
        assert!(err.to_string().contains("symbolic link"), "{err}");
        assert_eq!(fs::read_dir(tmp.join("Here")).unwrap().count(), 0);

        // not in the list: the copy is taken away again
        fs::remove_file(root.join("zz-link.tex")).unwrap();
        let err = move_here(&root, "p1", &tmp.join("Here"), &registry, &tmp, &roots).unwrap_err();
        assert!(err.to_string().contains("isn’t in the list"), "{err}");
        assert_eq!(fs::read_dir(tmp.join("Here")).unwrap().count(), 0);
    }

    #[test]
    fn windows_path_limit_counts_utf16_not_utf8_bytes() {
        // 100 CJK characters = 300 UTF-8 bytes (> 259) but only 100 UTF-16 code units (< 259).
        let cjk = "論".repeat(100);
        let p = PathBuf::from(format!("C:\\Users\\test\\{cjk}.tex"));
        assert!(p.as_os_str().len() > MAX_WINDOWS_PATH);
        assert!(windows_path_len(&p) <= MAX_WINDOWS_PATH);
    }
}
