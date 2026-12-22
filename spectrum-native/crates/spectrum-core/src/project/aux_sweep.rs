//! Tidies the TeX working files another compiler (`TeXShop`, VS Code's LaTeX Workshop, latexmk in a
//! terminal) leaves beside the sources into `<project>/.spectrum/tex-build/<rel-path>`, on project open and on an
//! explicit refresh, never while a compile runs (the caller's part). Setting `autoTidyAuxFiles`.
//!
//! A file is moved only when it ends in a working-file extension and a `.tex` with its stem sits beside
//! it, so a data file that happens to end in `.log` or `.out` stays. Skipped: files changed in the last
//! 2 s (a compiler may still be writing), locked or in use, links, and files Git tracks. A `.bbl` is a
//! working file only in a project with a `.bib`: without one it is the paper's reference list (arXiv
//! sources ship `main.bbl` alone), which stays, and one an earlier sweep took comes back.

mod git_index;

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::APP_DIR;
use super::tree::{EntryKind, hidden_name, slash_path};
use crate::CoreError;

/// The working files swept, longest first so `.synctex.gz` wins over a shorter match.
const AUX_EXTENSIONS: [&str; 23] = [
    ".fdb_latexmk",
    ".synctex.gz",
    ".run.xml",
    ".aux",
    ".log",
    ".bbl",
    ".blg",
    ".bcf",
    ".fls",
    ".out",
    ".toc",
    ".lof",
    ".lot",
    ".idx",
    ".ind",
    ".ilg",
    ".glo",
    ".gls",
    ".glg",
    ".nav",
    ".snm",
    ".vrb",
    ".xdv",
];

/// Files changed more recently than this may still be being written.
const SETTLE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    /// Changed in the last 2 s.
    Recent,
    /// Locked or in use: another program holds it, or the move failed.
    Locked,
    Symlink,
    /// Git tracks it (or the repository's index couldn't be read, so it might).
    Tracked,
}

/// What a sweep did, by paths from the project's folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SweepReport {
    pub moved: Vec<PathBuf>,
    pub skipped: Vec<(PathBuf, SkipReason)>,
}

/// Where the swept files go. Not `aux`: that's a Windows device name, which Windows can't create
/// and OneDrive refuses to sync even from a Mac.
pub fn aux_dir(root: &Path) -> PathBuf {
    root.join(APP_DIR).join(TEX_BUILD)
}

const TEX_BUILD: &str = "tex-build";
/// The folder 3.0.0's first builds swept into, moved to [`aux_dir`] by the next sweep.
const LEGACY_AUX: &str = "aux";

/// Moves a `.spectrum/aux` left by an earlier build into `.spectrum/tex-build` and removes it, so a
/// project in OneDrive stops failing to sync. A file already in `tex-build` is newer and kept; the
/// old copy is a stale build file and goes. Returns how many files moved.
fn migrate_legacy_aux(root: &Path) -> usize {
    let legacy = root.join(APP_DIR).join(LEGACY_AUX);
    match fs::symlink_metadata(&legacy) {
        Ok(meta) if meta.is_dir() => {}
        _ => return 0,
    }
    let target = aux_dir(root);
    let mut moved = 0;
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let Ok(entries) = fs::read_dir(legacy.join(&rel)) else {
            continue;
        };
        for entry in entries.flatten() {
            let rel = rel.join(entry.file_name());
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                stack.push(rel);
            } else if kind.is_file() && !target.join(&rel).exists() {
                let to = target.join(&rel);
                if to.parent().is_some_and(|p| fs::create_dir_all(p).is_ok())
                    && fs::rename(legacy.join(&rel), &to).is_ok()
                {
                    moved += 1;
                }
            }
        }
    }
    if let Err(err) = fs::remove_dir_all(&legacy) {
        tracing::warn!(%err, dir = %legacy.display(), "couldn't remove the old .spectrum/aux folder");
    } else {
        tracing::info!(moved, "moved .spectrum/aux to .spectrum/tex-build");
    }
    moved
}

/// Moves stray TeX working files into `.spectrum/tex-build/<rel-path>`, replacing older copies there, after
/// moving any `.spectrum/aux` an earlier build left (a name that breaks OneDrive). Blocking:
/// call it off the UI thread, and not while a compile runs.
pub fn sweep_external_aux(root: &Path) -> Result<SweepReport, CoreError> {
    migrate_legacy_aux(root);
    sweep_at(root, SystemTime::now())
}

fn sweep_at(root: &Path, now: SystemTime) -> Result<SweepReport, CoreError> {
    let (mut found, mut has_bib) = (Vec::new(), false);
    walk(root, Path::new(""), &mut found, &mut has_bib)?;
    if !has_bib {
        found.retain(|rel| !is_bbl(rel));
        put_back_bbl(root);
    }
    let mut report = SweepReport::default();
    if found.is_empty() {
        return Ok(report);
    }
    let tracked = git_index::tracked_under(root);
    for rel in found {
        let file = root.join(&rel);
        let skip = |reason| (rel.clone(), reason);
        let Ok(meta) = fs::symlink_metadata(&file) else {
            continue;
        };
        let is_tracked = match &tracked {
            Some(set) => slash_path(&rel).is_none_or(|p| set.contains(&p)),
            None => true,
        };
        if meta.file_type().is_symlink() {
            report.skipped.push(skip(SkipReason::Symlink));
        } else if is_tracked {
            report.skipped.push(skip(SkipReason::Tracked));
        } else if meta
            .modified()
            .is_ok_and(|m| now.duration_since(m).unwrap_or_default() < SETTLE)
        {
            report.skipped.push(skip(SkipReason::Recent));
        } else if locked(&file) {
            report.skipped.push(skip(SkipReason::Locked));
        } else {
            let target = aux_dir(root).join(&rel);
            let moved = target
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::rename(&file, &target));
            match moved {
                Ok(()) => report.moved.push(rel),
                Err(err) => {
                    tracing::debug!(%err, file = %file.display(), "aux file not moved");
                    report.skipped.push(skip(SkipReason::Locked));
                }
            }
        }
    }
    if !report.moved.is_empty() {
        tracing::info!(
            moved = report.moved.len(),
            "tidied TeX working files into .spectrum/tex-build"
        );
    }
    Ok(report)
}

fn is_bbl(rel: &Path) -> bool {
    rel.extension().is_some_and(|e| e == "bbl")
}

/// Puts each `.bbl` in `tex-build` back beside its `.tex` where no `.bbl` is: 3.1.0 swept a paper's own
/// reference list away with the working files, and the compile never looks in `tex-build`.
fn put_back_bbl(root: &Path) {
    let aux = aux_dir(root);
    let mut stack = vec![PathBuf::new()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(aux.join(&dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let rel = dir.join(entry.file_name());
            let home = root.join(&rel);
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => stack.push(rel),
                Ok(kind)
                    if kind.is_file()
                        && is_bbl(&rel)
                        && home.with_extension("tex").is_file()
                        && fs::symlink_metadata(&home).is_err() =>
                {
                    let back = fs::rename(aux.join(&rel), &home);
                    tracing::info!(file = %rel.display(), ok = back.is_ok(), "a swept .bbl put back");
                }
                _ => {}
            }
        }
    }
}

/// Working files under `rel`, not looking inside the app's folder, `.git`, build folders or links; `has_bib`
/// is set when a `.bib` is among the files.
fn walk(
    root: &Path,
    rel: &Path,
    out: &mut Vec<PathBuf>,
    has_bib: &mut bool,
) -> Result<(), CoreError> {
    let dir = root.join(rel);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound && !rel.as_os_str().is_empty() => {
            return Ok(());
        }
        Err(err) => return Err(CoreError::io("couldn't list", &dir, err)),
    };
    let entries: Vec<_> = entries.filter_map(Result::ok).collect();
    let names: HashSet<String> = entries
        .iter()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if !hidden_name(&name, EntryKind::Dir) {
                walk(root, &rel.join(&name), out, has_bib)?;
            }
        } else if name.to_ascii_lowercase().ends_with(".bib") {
            *has_bib = true;
        } else if let Some(stem) = AUX_EXTENSIONS.iter().find_map(|ext| name.strip_suffix(ext))
            && !stem.is_empty()
            && names.contains(&format!("{stem}.tex"))
        {
            out.push(rel.join(&name));
        }
    }
    Ok(())
}

/// Whether another program holds the file: a lock on it, or (Windows) an open handle that refuses sharing.
fn locked(file: &Path) -> bool {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
    match options.open(file) {
        Ok(handle) => handle.try_lock().is_err(),
        Err(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: Duration = Duration::from_secs(60);

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (rel, text) in [
            ("main.tex", "x"),
            ("main.aux", "new aux"),
            ("main.synctex.gz", "sync"),
            ("main.log", "log"),
            ("chapters/intro.tex", "x"),
            ("chapters/intro.aux", "intro"),
            ("data/run.log", "not TeX's"),
            ("notes.bbl", "no notes.tex beside it"),
            (".spectrum/tex-build/main.aux", "stale"),
            ("node_modules/x/main.tex", "x"),
            ("node_modules/x/main.aux", "left"),
        ] {
            let file = dir.path().join(rel);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, text).unwrap();
        }
        dir
    }

    fn sweep(root: &Path) -> SweepReport {
        let mut report = sweep_at(root, SystemTime::now() + OLD).unwrap();
        report.moved.sort();
        report
    }

    #[test]
    fn moves_working_files_beside_their_tex_and_replaces_stale_copies() {
        let dir = project();
        let root = dir.path();
        let report = sweep(root);
        let moved: Vec<_> = report
            .moved
            .iter()
            .map(|p| slash_path(p).unwrap())
            .collect();
        assert_eq!(
            moved,
            [
                "chapters/intro.aux",
                "main.aux",
                "main.log",
                "main.synctex.gz"
            ]
        );
        assert_eq!(report.skipped, []);
        assert_eq!(
            fs::read_to_string(aux_dir(root).join("main.aux")).unwrap(),
            "new aux"
        );
        assert!(aux_dir(root).join("chapters/intro.aux").is_file());
        assert!(!root.join("main.aux").exists());
        for kept in [
            "main.tex",
            "data/run.log",
            "notes.bbl",
            "node_modules/x/main.aux",
        ] {
            assert!(root.join(kept).exists(), "{kept} stays");
        }
        assert_eq!(
            sweep(root),
            SweepReport::default(),
            "nothing left the second time"
        );
    }

    #[test]
    fn skips_files_changed_in_the_last_two_seconds() {
        let dir = project();
        let report = sweep_at(dir.path(), SystemTime::now()).unwrap();
        assert_eq!(report.moved, Vec::<PathBuf>::new());
        assert!(report.skipped.iter().all(|(_, r)| *r == SkipReason::Recent));
        assert_eq!(report.skipped.len(), 4);
    }

    #[test]
    fn skips_locked_files() {
        let dir = project();
        let held = fs::File::open(dir.path().join("main.log")).unwrap();
        held.lock().unwrap();
        let report = sweep(dir.path());
        assert_eq!(
            report.skipped,
            [(PathBuf::from("main.log"), SkipReason::Locked)]
        );
        assert!(dir.path().join("main.log").exists());
        assert_eq!(report.moved.len(), 3);
    }

    #[cfg(unix)]
    #[test]
    fn skips_links() {
        let dir = project();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("real.aux"), "x").unwrap();
        std::os::unix::fs::symlink(outside.path().join("real.aux"), dir.path().join("link.aux"))
            .unwrap();
        fs::write(dir.path().join("link.tex"), "x").unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("linked-dir")).unwrap();
        let report = sweep(dir.path());
        assert_eq!(
            report.skipped,
            [(PathBuf::from("link.aux"), SkipReason::Symlink)]
        );
        assert!(outside.path().join("real.aux").exists());
    }

    #[test]
    fn skips_files_git_tracks() {
        let dir = project();
        git_index::tests::write_index(
            &dir.path().join(".git"),
            2,
            &["chapters/intro.aux", "main.tex"],
        );
        let report = sweep(dir.path());
        assert_eq!(
            report.skipped,
            [(
                PathBuf::from("chapters").join("intro.aux"),
                SkipReason::Tracked
            )]
        );
        assert_eq!(report.moved.len(), 3);
        assert!(dir.path().join("chapters/intro.aux").exists());
    }

    #[test]
    fn a_project_inside_a_bigger_repository_is_matched_by_its_prefix() {
        let outer = tempfile::tempdir().unwrap();
        let dir = project();
        let root = outer.path().join("papers/thesis");
        fs::create_dir_all(root.parent().unwrap()).unwrap();
        fs::rename(dir.path(), &root).unwrap();
        git_index::tests::write_index(
            &outer.path().join(".git"),
            4,
            &["papers/thesis/main.log", "papers/thesis/main.tex"],
        );
        let report = sweep(&root);
        assert_eq!(
            report.skipped,
            [(PathBuf::from("main.log"), SkipReason::Tracked)]
        );
    }

    #[test]
    fn an_unreadable_index_moves_nothing() {
        let dir = project();
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        fs::write(dir.path().join(".git/index"), b"DIRC\0\0\0\x09garbage").unwrap();
        let report = sweep(dir.path());
        assert_eq!(report.moved, Vec::<PathBuf>::new());
        assert!(
            report
                .skipped
                .iter()
                .all(|(_, r)| *r == SkipReason::Tracked)
        );
    }

    #[test]
    fn an_old_aux_folder_moves_into_tex_build_and_goes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let old = root.join(APP_DIR).join(LEGACY_AUX);
        fs::create_dir_all(old.join("chapters")).unwrap();
        fs::write(old.join("main.log"), "old log").unwrap();
        fs::write(old.join("chapters/intro.aux"), "intro").unwrap();
        fs::write(old.join("main.bbl"), "old bbl").unwrap();
        fs::create_dir_all(aux_dir(root)).unwrap();
        fs::write(aux_dir(root).join("main.bbl"), "newer bbl").unwrap();
        assert_eq!(migrate_legacy_aux(root), 2);
        assert!(!old.exists(), "the aux folder is gone");
        assert_eq!(
            fs::read_to_string(aux_dir(root).join("main.log")).unwrap(),
            "old log"
        );
        assert!(aux_dir(root).join("chapters/intro.aux").is_file());
        assert_eq!(
            fs::read_to_string(aux_dir(root).join("main.bbl")).unwrap(),
            "newer bbl"
        );
        // nothing to do the second time, and a project without one is left alone
        assert_eq!(migrate_legacy_aux(root), 0);
        sweep_external_aux(root).unwrap();
        assert!(!old.exists());
    }

    /// core-03: arXiv sources ship `main.bbl` and no `.bib`.
    #[test]
    fn a_bbl_with_no_bib_in_the_project_stays() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("main.tex"), "\\bibliography{refs}").unwrap();
        fs::write(root.join("main.bbl"), "\\begin{thebibliography}{1}").unwrap();
        assert_eq!(sweep(root).moved, Vec::<PathBuf>::new());
        assert!(root.join("main.bbl").exists());
    }

    /// B-023: a `.bbl` 3.1.0 swept from a project with no `.bib` comes back beside its `.tex`; one BibTeX
    /// made from a `.bib` is still a working file.
    #[test]
    fn a_swept_bbl_comes_back_when_the_project_has_no_bib() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for (rel, text) in [
            ("main.tex", "x"),
            ("ch/two.tex", "x"),
            ("ch/two.bbl", "its own"),
            (".spectrum/tex-build/main.bbl", "swept"),
            (".spectrum/tex-build/main.aux", "aux"),
            (".spectrum/tex-build/ch/two.bbl", "older"),
            (".spectrum/tex-build/gone.bbl", "no gone.tex"),
        ] {
            fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
            fs::write(root.join(rel), text).unwrap();
        }
        assert_eq!(sweep(root), SweepReport::default());
        assert_eq!(fs::read_to_string(root.join("main.bbl")).unwrap(), "swept");
        assert_eq!(
            fs::read_to_string(root.join("ch/two.bbl")).unwrap(),
            "its own"
        );
        assert!(aux_dir(root).join("main.aux").exists() && !root.join("gone.bbl").exists());

        fs::write(root.join("ch/Refs.BIB"), "@book{a}").unwrap();
        assert_eq!(
            sweep(root).moved,
            [PathBuf::from("ch/two.bbl"), PathBuf::from("main.bbl")]
        );
        assert_eq!(sweep(root), SweepReport::default(), "and they stay swept");
    }
}
