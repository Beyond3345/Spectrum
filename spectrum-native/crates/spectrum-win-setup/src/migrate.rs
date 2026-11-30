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
