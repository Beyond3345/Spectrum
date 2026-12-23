use crate::payload::{is_link, move_file};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const OLD_FILES: &[&str] = &[
    "WebView2Loader.dll",
    "uninstall.exe",
    "node-x86_64-pc-windows-msvc.exe",
    "backend-x86_64-pc-windows-msvc.exe",
    "spectrum-backend-x86_64-pc-windows-msvc.exe",
    "tectonic-x86_64-pc-windows-msvc.exe",
    "typst-x86_64-pc-windows-msvc.exe",
    "texlab-x86_64-pc-windows-msvc.exe",
    "pandoc-x86_64-pc-windows-msvc.exe",
    "biber-x86_64-pc-windows-msvc.exe",
    "tinymist-x86_64-pc-windows-msvc.exe",
];

/// What Spectrum's own installers wrote as the publisher: 3.x its name, 1.5 to 2.8 (Tauri's NSIS) the
/// identifier's second part, `beyond3345`.
pub const PUBLISHER: &str = "Beyond3345";
pub(crate) const PROGRAM: &str = "spectrum.exe";
pub(crate) const INVENTORY: &str = "spectrum-install-files.txt";
pub(crate) const VERSION_FILE: &str = "spectrum-version.txt";

/// Whether the program in `root` is this Spectrum by its files, and not another vendor's of the same name: 3.x's
/// own lists, or what every Windows version from 1.5 to 2.8 had beside it.
pub fn holds_spectrum(root: &Path) -> bool {
    root.join(PROGRAM).is_file()
        && ([INVENTORY, VERSION_FILE]
            .iter()
            .any(|name| root.join(name).is_file())
            || (root.join("node.exe").is_file()
                && ["backend", "templates", "dictionaries"]
                    .iter()
                    .all(|name| root.join(name).is_dir())))
}

/// Whether an entry of Settings › Apps called Spectrum is this one's: by its publisher, or by its folder's files.
pub fn is_ours(publisher: Option<&str>, root: Option<&Path>) -> bool {
    publisher.is_some_and(|name| name.trim().eq_ignore_ascii_case(PUBLISHER))
        || root.is_some_and(holds_spectrum)
}

/// Clean the legacy install tree. Callers supply a validated installation root.
pub fn clean_legacy(root: &Path) -> io::Result<()> {
    drop(stage_legacy(root)?);
    Ok(())
}

pub(crate) struct LegacyBackup {
    root: PathBuf,
    backup: tempfile::TempDir,
    moved: Vec<&'static str>,
}

impl LegacyBackup {
    pub(crate) fn restore(self) -> io::Result<()> {
        let mut error = None;
        for name in self.moved.into_iter().rev() {
            if let Err(failed) = move_file(&self.backup.path().join(name), &self.root.join(name)) {
                error = Some(failed);
            }
        }
        if let Some(error) = error {
            let backup = self.backup.keep();
            return Err(io::Error::other(format!(
                "Could not restore older Spectrum files ({error}). Backup: {}",
                backup.display(),
            )));
        }
        Ok(())
    }
}

/// Hide only installer-owned legacy files. The caller can restore them if publishing fails.
pub(crate) fn stage_legacy(root: &Path) -> io::Result<LegacyBackup> {
    let parent = root
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut legacy = LegacyBackup {
        root: root.to_owned(),
        backup: tempfile::tempdir_in(parent)?,
        moved: Vec::new(),
    };
    if let Err(error) = legacy.stage() {
        legacy.restore()?;
        return Err(error);
    }
    Ok(legacy)
}

impl LegacyBackup {
    fn stage(&mut self) -> io::Result<()> {
        for name in OLD_FILES
            .iter()
            .copied()
            .chain(std::iter::once("resources"))
        {
            let path = self.root.join(name);
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) if !is_link(&metadata) => metadata,
                Ok(_) => continue,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            let legacy = if name == "resources" {
                metadata.is_dir() && !contains_user_data(&path, true)?
            } else {
                metadata.is_file()
            };
            if legacy {
                move_file(&path, &self.backup.path().join(name))?;
                self.moved.push(name);
            }
        }
        Ok(())
    }
}

pub(crate) fn contains_user_data(root: &Path, protect_keys: bool) -> io::Result<bool> {
    if root.join(".spectrum/project.json").is_file()
        || (protect_keys && root.join("keys.dpapi").is_file())
    {
        return Ok(true);
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let metadata = fs::symlink_metadata(entry.path())?;
        if metadata.is_dir()
            && !is_link(&metadata)
            && contains_user_data(&entry.path(), protect_keys)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// core-13: another vendor's Spectrum was taken for ours by its name alone, and its files replaced.
    #[test]
    fn another_vendors_spectrum_is_not_ours_and_every_version_of_ours_is() {
        let folder = |files: &[&str], folders: &[&str]| {
            let root = tempfile::tempdir().unwrap();
            for name in files {
                fs::write(root.path().join(name), b"MZ").unwrap();
            }
            for name in folders {
                fs::create_dir(root.path().join(name)).unwrap();
            }
            root
        };
        // any Tauri or Electron app has these
        let other = folder(
            &[PROGRAM, "uninstall.exe", "WebView2Loader.dll"],
            &["resources"],
        );
        assert!(!holds_spectrum(other.path()));
        for publisher in [None, Some(""), Some("Spectrum Inc.")] {
            assert!(!is_ours(publisher, Some(other.path())), "{publisher:?}");
        }
        let v3 = folder(&[PROGRAM, INVENTORY], &[]);
        let v2 = folder(
            &[PROGRAM, "uninstall.exe", "node.exe"],
            &["backend", "frontend", "templates", "native", "dictionaries"],
        );
        for ours in [&v3, &v2] {
            assert!(is_ours(None, Some(ours.path())));
        }
        for publisher in ["Beyond3345", "beyond3345"] {
            assert!(is_ours(Some(publisher), None));
        }
        assert!(!holds_spectrum(folder(&[INVENTORY], &[]).path()));
    }

    #[test]
    fn removes_allowlisted_artifacts_and_keeps_user_files() {
        let root = tempfile::tempdir().unwrap();
        for name in [
            "WebView2Loader.dll",
            "uninstall.exe",
            OLD_FILES[2],
            "keys.dpapi",
            "project.tex",
            "custom-x86_64-pc-windows-msvc.exe",
        ] {
            fs::write(root.path().join(name), b"example").unwrap();
        }
        fs::create_dir(root.path().join("resources")).unwrap();
        clean_legacy(root.path()).unwrap();
        clean_legacy(root.path()).unwrap();
        for name in [
            "WebView2Loader.dll",
            "uninstall.exe",
            OLD_FILES[2],
            "resources",
        ] {
            assert!(!root.path().join(name).exists(), "{name}");
        }
        for name in [
            "keys.dpapi",
            "project.tex",
            "custom-x86_64-pc-windows-msvc.exe",
        ] {
            assert!(root.path().join(name).is_file(), "{name}");
        }
    }

    #[test]
    fn rollback_restores_legacy_binaries_and_project_folders_are_preserved() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("resources/example/.spectrum");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("project.json"), b"{}").unwrap();
        let legacy = root.path().join(OLD_FILES[0]);
        fs::write(&legacy, b"old app").unwrap();
        let backup = stage_legacy(root.path()).unwrap();
        assert!(!legacy.exists());
        assert!(project.join("project.json").is_file());
        backup.restore().unwrap();
        assert_eq!(fs::read(legacy).unwrap(), b"old app");
    }
}
