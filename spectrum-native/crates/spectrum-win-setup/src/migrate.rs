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

/// The programs and the library 1.5.1 to 2.8.1 put beside `spectrum.exe` (`externalBin` and `resources` of
/// `src-tauri/tauri.conf.json` and `tauri.windows.conf.json` at each tag; Tauri's installer drops the target triple).
const V2_FILES: &[&str] = &[
    "node.exe",
    "texlab.exe",
    "tectonic.exe",
    "typst.exe",
    "vcruntime140.dll",
];

/// The folders of 1.5.1 to 2.8.1 that 3.x has none of, each with every name it held at its top in any of those
/// versions (`scripts/desktop.mjs` and `apps/frontend/public` at each tag). 2.x wrote nothing into its program
/// folder, and its installer left no list of its files, so a folder holding any other name isn't taken.
/// `dictionaries`, `fonts`, `skills` and `templates` aren't here: 3.x installs into them. Nor are `data` and `tex`:
/// only the top of a folder is looked at, and a person may have added a citation style or a package further down.
const V2_FOLDERS: &[(&str, &[&str])] = &[
    (
        "backend",
        &[
            "server.mjs",
            "mcp.mjs",
            "spellWorker.mjs",
            "grammarWorker.mjs",
            "latexTextWorker.mjs",
            "pylatexenc",
            "Spectrum.AgentWorker.exe",
        ],
    ),
    ("engines", &["vcruntime140.dll"]),
    (
        "frontend",
        &[
            "index.html",
            "assets",
            "agents",
            "app-icon.png",
            "custom",
            "favicon.png",
            "fluent",
            "licences",
            "theme.js",
        ],
    ),
    (
        "native",
        &[
            "harper",
            "nodehun.node",
            "hunspell.node",
            "hunspell.manifest.json",
            "typst-syntax.wasm",
            "typst-syntax.manifest.json",
        ],
    ),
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

/// The older files an upgrade took out of the way, until it is dropped: `restore` puts them back.
pub struct LegacyBackup {
    root: PathBuf,
    backup: tempfile::TempDir,
    moved: Vec<&'static str>,
    /// What 2.x installed and stays where it is, as it may hold something that isn't 2.x's, or is in use.
    pub left: Vec<&'static str>,
}

impl LegacyBackup {
    pub fn restore(self) -> io::Result<()> {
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

/// Hide only installer-owned legacy files. The caller can restore them if publishing fails. `new` is the new
/// version's payload, extracted: nothing it installs under the same name is touched.
pub fn stage_legacy(root: &Path, new: &Path) -> io::Result<LegacyBackup> {
    let parent = root
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut legacy = LegacyBackup {
        root: root.to_owned(),
        backup: tempfile::tempdir_in(parent)?,
        moved: Vec::new(),
        left: Vec::new(),
    };
    if let Err(error) = legacy.stage(new) {
        legacy.restore()?;
        return Err(error);
    }
    Ok(legacy)
}

impl LegacyBackup {
    fn stage(&mut self, new: &Path) -> io::Result<()> {
        // by its own files, before any of them goes; a 3.x folder that lost its list isn't one
        let from_v2 = holds_spectrum(&self.root)
            && [INVENTORY, VERSION_FILE]
                .iter()
                .all(|name| !self.root.join(name).exists());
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
        if !from_v2 {
            return Ok(());
        }
        let ours = |name: &str| fs::symlink_metadata(new.join(name)).is_err();
        for name in V2_FILES.iter().copied().filter(|name| ours(name)) {
            if fs::symlink_metadata(self.root.join(name))
                .is_ok_and(|meta| meta.is_file() && !is_link(&meta))
            {
                self.take(name);
            }
        }
        for (name, known) in V2_FOLDERS.iter().filter(|(name, _)| ours(name)) {
            let path = self.root.join(name);
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_dir() && !is_link(&meta) => {}
                Ok(_) => {
                    self.left.push(name);
                    continue;
                }
                Err(_) => continue,
            }
            // an error reading it leaves it too
            if only_holds(&path, known).unwrap_or(false)
                && !contains_user_data(&path, true).unwrap_or(true)
            {
                self.take(name);
            } else {
                self.left.push(name);
            }
        }
        Ok(())
    }

    /// Left-over files are only untidy, so one that can't be moved (2.x still open) stays and the upgrade goes on.
    fn take(&mut self, name: &'static str) {
        match move_file(&self.root.join(name), &self.backup.path().join(name)) {
            Ok(()) => self.moved.push(name),
            Err(_) => self.left.push(name),
        }
    }
}

/// Whether every name at the top of `folder` is one 2.x put there.
fn only_holds(folder: &Path, known: &[&str]) -> io::Result<bool> {
    for entry in fs::read_dir(folder)? {
        let name = entry?.file_name();
        if !known.iter().any(|known| name.eq_ignore_ascii_case(known)) {
            return Ok(false);
        }
    }
    Ok(true)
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

    /// 2.8.1's program folder as its installer left it (tauri.conf.json and scripts/desktop.mjs at the tag).
    fn v2_folder() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for file in [
            PROGRAM,
            "uninstall.exe",
            "node.exe",
            "texlab.exe",
            "tectonic.exe",
            "typst.exe",
            "vcruntime140.dll",
            "backend/server.mjs",
            "backend/mcp.mjs",
            "backend/Spectrum.AgentWorker.exe",
            "backend/pylatexenc/index.mjs",
            "data/opencc/STCharacters.txt",
            "data/csl/apa.csl",
            "dictionaries/en_AU.dic",
            "engines/vcruntime140.dll",
            "fonts/cjk/old-font.otf",
            "frontend/index.html",
            "frontend/assets/index.js",
            "native/harper/harper.wasm",
            "native/hunspell.node",
            "skills/manifest.json",
            "templates/manifest.json",
            "tex/xjyutping/xjyutping.sty",
        ] {
            let path = root.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, file).unwrap();
        }
        root
    }

    /// What a 3.x payload holds once extracted: some of it under 2.x's names.
    fn v3_payload() -> tempfile::TempDir {
        let new = tempfile::tempdir().unwrap();
        for file in [
            PROGRAM,
            VERSION_FILE,
            "texlab.exe",
            "tectonic.exe",
            "typst.exe",
            "vcruntime140.dll",
            "dictionaries/en_AU.dic",
            "fonts/cjk/new-font.otf",
            "skills/manifest.json",
            "templates/manifest.json",
        ] {
            let path = new.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"3.x").unwrap();
        }
        new
    }

    /// Every file under `root` with what it holds.
    fn tree(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(dir: &Path, root: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, root, out);
                } else {
                    let relative = path.strip_prefix(root).unwrap().to_owned();
                    out.push((relative, fs::read(&path).unwrap()));
                }
            }
        }
        let mut out = Vec::new();
        walk(root, root, &mut out);
        out.sort();
        out
    }

    /// B-338: an upgrade from 2.x left node.exe and its folders behind, as the list had target-triple names.
    #[test]
    fn an_upgrade_from_2_x_takes_what_only_2_x_installed() {
        let (root, new) = (v2_folder(), v3_payload());
        let before = tree(root.path());
        let backup = stage_legacy(root.path(), new.path()).unwrap();
        for gone in [
            "uninstall.exe",
            "node.exe",
            "backend",
            "engines",
            "frontend",
            "native",
        ] {
            assert!(!root.path().join(gone).exists(), "{gone}");
        }
        // what 3.x installs under the same name is its own to replace
        for kept in [
            PROGRAM,
            "texlab.exe",
            "tectonic.exe",
            "typst.exe",
            "vcruntime140.dll",
            "dictionaries/en_AU.dic",
            "fonts/cjk/old-font.otf",
            "skills/manifest.json",
            "templates/manifest.json",
            "data/csl/apa.csl",
            "tex/xjyutping/xjyutping.sty",
        ] {
            assert_eq!(fs::read(root.path().join(kept)).unwrap(), kept.as_bytes());
        }
        assert!(backup.left.is_empty(), "{:?}", backup.left);
        // the new version's list is what tells the folder from then on: a second upgrade, a repair, an uninstall
        fs::write(root.path().join(INVENTORY), b"spectrum.exe\n").unwrap();
        assert!(holds_spectrum(root.path()));
        fs::remove_file(root.path().join(INVENTORY)).unwrap();

        // the upgrade failed: all of it is back, and the folder is 2.x's again
        backup.restore().unwrap();
        assert_eq!(tree(root.path()), before);
        assert!(holds_spectrum(root.path()));

        // a later 3.x with none of these names takes 2.x's programs too
        let bare = tempfile::tempdir().unwrap();
        let backup = stage_legacy(root.path(), bare.path()).unwrap();
        for gone in [
            "texlab.exe",
            "tectonic.exe",
            "typst.exe",
            "vcruntime140.dll",
        ] {
            assert!(!root.path().join(gone).exists(), "{gone}");
        }
        for kept in ["dictionaries", "fonts", "skills", "templates"] {
            assert!(root.path().join(kept).is_dir(), "{kept}");
        }
        backup.restore().unwrap();
        assert_eq!(tree(root.path()), before);
    }

    #[test]
    fn a_2_x_folder_holding_anything_else_is_left_whole() {
        let (root, new) = (v2_folder(), v3_payload());
        let dir = root.path();
        // a file of the person's own, and a project
        fs::write(dir.join("backend/notes.txt"), b"mine").unwrap();
        fs::create_dir_all(dir.join("frontend/assets/thesis/.spectrum")).unwrap();
        fs::write(
            dir.join("frontend/assets/thesis/.spectrum/project.json"),
            b"{}",
        )
        .unwrap();
        fs::write(dir.join("my-notes.txt"), b"mine").unwrap();
        let before = tree(dir);

        let backup = stage_legacy(dir, new.path()).unwrap();
        assert_eq!(backup.left, ["backend", "frontend"]);
        drop(backup);
        assert_eq!(fs::read(dir.join("backend/notes.txt")).unwrap(), b"mine");
        assert!(dir.join("backend/server.mjs").is_file());
        assert!(
            dir.join("frontend/assets/thesis/.spectrum/project.json")
                .is_file()
        );
        assert!(dir.join("frontend/index.html").is_file());
        assert_eq!(fs::read(dir.join("my-notes.txt")).unwrap(), b"mine");
        // only what was 2.x's alone went
        let gone = ["uninstall.exe", "node.exe", "engines", "native"];
        let expected: Vec<_> = before
            .into_iter()
            .filter(|(path, _)| !gone.iter().any(|name| path.starts_with(name)))
            .collect();
        assert_eq!(tree(dir), expected);
    }

    /// Making a link needs a privilege on Windows, so this runs elsewhere.
    #[cfg(unix)]
    #[test]
    fn a_2_x_folder_that_is_a_link_is_left() {
        let (root, new) = (v2_folder(), v3_payload());
        let elsewhere = tempfile::tempdir().unwrap();
        fs::write(elsewhere.path().join("server.mjs"), b"mine").unwrap();
        fs::remove_dir_all(root.path().join("backend")).unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), root.path().join("backend")).unwrap();
        let backup = stage_legacy(root.path(), new.path()).unwrap();
        assert_eq!(backup.left, ["backend"]);
        drop(backup);
        assert!(root.path().join("backend").is_symlink());
        assert_eq!(
            fs::read(elsewhere.path().join("server.mjs")).unwrap(),
            b"mine"
        );
    }

    #[test]
    fn a_folder_that_isnt_2_x_keeps_files_with_2_x_names() {
        let new = v3_payload();
        // 3.x, with its list or (the list lost) its version file
        for marker in [INVENTORY, VERSION_FILE] {
            let root = v2_folder();
            fs::write(root.path().join(marker), b"3.1.0").unwrap();
            fs::remove_file(root.path().join("uninstall.exe")).unwrap();
            let before = tree(root.path());
            let backup = stage_legacy(root.path(), new.path()).unwrap();
            assert_eq!(backup.left, [] as [&str; 0]);
            drop(backup);
            assert_eq!(tree(root.path()), before, "{marker}");
        }
        // ours by its entry in Settings alone: not all of 2.x's own files are there to tell it by
        let root = v2_folder();
        fs::remove_dir_all(root.path().join("templates")).unwrap();
        fs::remove_file(root.path().join("uninstall.exe")).unwrap();
        let before = tree(root.path());
        drop(stage_legacy(root.path(), new.path()).unwrap());
        assert_eq!(tree(root.path()), before);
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
        let new = tempfile::tempdir().unwrap();
        drop(stage_legacy(root.path(), new.path()).unwrap());
        drop(stage_legacy(root.path(), new.path()).unwrap());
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
        let new = tempfile::tempdir().unwrap();
        let backup = stage_legacy(root.path(), new.path()).unwrap();
        assert!(!legacy.exists());
        assert!(project.join("project.json").is_file());
        backup.restore().unwrap();
        assert_eq!(fs::read(legacy).unwrap(), b"old app");
    }
}
