//! latexmk's own folder (2.8's `openLatexmkFolder` and `buildWith`'s `held`): latexmk builds in a folder of the
//! document's own that stays between compiles, so it runs only what a change calls for, as it does on a command
//! line. Not a draft, which draws the same files another way, nor while another compile of the document is using
//! the folder: those build from nothing in a folder of their own, as every engine does.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use super::super::files::{copy_made, sibling};
use super::super::{CompileRequest, Job, LatexEngine, Trust};
use super::kept::{self, KEPT_MARKER, Others, files_in, under};
use super::read_text;
use crate::process::Env;

/// The latexmk folders compiles are building in now.
static IN_USE: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
/// Beside latexmk's folder while a build runs in it: the folder as the last build without errors left it.
const LAST: &str = ".last";
/// Other documents' .aux files the last compile copied into latexmk's folder: `[[name, its time then]]`.
const COPIES: &str = ".spectrum-copies";

fn in_use() -> std::sync::MutexGuard<'static, BTreeSet<PathBuf>> {
    IN_USE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn nanos(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
}

/// A file as far as its size and time tell it apart: the latexmk or Biber a compile would run.
pub(super) fn about_file(file: Option<&Path>) -> String {
    let Some(file) = file else {
        return ":".to_owned();
    };
    let about = std::fs::metadata(file).ok().map_or_else(String::new, |m| {
        format!("{}:{}", m.len(), m.modified().map_or(0, nanos))
    });
    format!("{}:{about}", file.display())
}

/// With nothing changed latexmk runs nothing and says only that; the editor's warnings come from a pass's log,
/// so the last pass's is given again.
pub(super) fn note_no_pass(job: &mut Job<'_>, out_dir: &Path, base: &str) {
    if crate::regex(r"(?m)^This is \S*TeX").is_match(&job.sink.log) {
        return;
    }
    job.note(
        "[spectrum note] Nothing this document reads has changed, so latexmk ran no pass. The last pass said:",
    );
    for line in read_text(&out_dir.join(format!("{base}.log"))).lines() {
        job.note(line);
    }
}

/// latexmk's folder for a document while one compile builds in it. Dropped, the folder stays as this build left
/// it (`keep`: one without errors that ran to its end) or goes back to how the last such build left it, so a
/// Stop, an error or a crash is never built on.
#[derive(Debug)]
pub(super) struct Held {
    pub(super) dir: PathBuf,
    opened: bool,
    keep: bool,
}

impl Held {
    /// The document's folder, when this compile is latexmk's, keeps files and no other compile of the document
    /// is building in it.
    pub(super) fn claim(request: &CompileRequest, engine: LatexEngine, doc: &str) -> Option<Self> {
        let cache = request.cache_dir.as_deref()?;
        if engine != LatexEngine::Latexmk || request.draft {
            return None;
        }
        let dir = kept::kept_store(cache, doc, engine.name());
        if !in_use().insert(dir.clone()) {
            return None;
        }
        // there for the sandbox's profile, which names it as the disk does
        let _ = std::fs::create_dir_all(&dir);
        Some(Self {
            dir,
            opened: false,
            keep: false,
        })
    }

    /// What latexmk can't see change: the engine it runs, the shell escape it is given, and which TeX (the PATH,
    /// the latexmk found on it, the xjyutping and font folders); with another of any, its folder starts from
    /// nothing.
    pub(super) fn stamp(
        request: &CompileRequest,
        latexmk_engine: Option<&str>,
        env: &Env,
    ) -> String {
        let path = env.path();
        let trust = match request.trust {
            Trust::Trusted => "trusted",
            Trust::Untrusted => "untrusted",
            Trust::Normal => "",
        };
        let dirs = |dirs: &[PathBuf]| {
            dirs.iter()
                .map(|d| d.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        serde_json::json!([
            latexmk_engine.unwrap_or("pdf"),
            trust,
            path.to_string_lossy(),
            about_file(crate::find_executable("latexmk", &path).as_deref()),
            dirs(&request.tex_dirs),
            dirs(&request.font_dirs),
        ])
        .to_string()
    }

    /// The folder made ready for a compile: as its last build without errors left it when that one was built
    /// with the same things (`stamp`, which the marker holds), else empty. A copy of it is kept beside it until
    /// this build ends; one still there now is from a build that never ended (a crash), and is put back first.
    /// The other documents' .aux files the last build copied in go, unless TeX wrote over them since. The names
    /// of the files in it, for telling an error in one of them, or `None` when it is empty.
    pub(super) fn open(&mut self, stamp: &str) -> Option<Vec<String>> {
        self.opened = true;
        let dir = &self.dir;
        let last = sibling(dir, LAST);
        if last.exists() {
            let _ = std::fs::remove_dir_all(dir);
            let _ = std::fs::rename(&last, dir);
        }
        let usable = std::fs::read_to_string(dir.join(KEPT_MARKER)).is_ok_and(|s| s == stamp);
        if !usable {
            let _ = std::fs::remove_dir_all(dir);
        }
        let _ = std::fs::create_dir_all(dir);
        if !usable {
            return None;
        }
        // (a clone where the disk makes them, APFS, so a large PDF costs nothing)
        for rel in files_in(dir) {
            let to = under(&last, &rel);
            if let Some(parent) = to.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::copy(under(dir, &rel), to);
        }
        let copies: Vec<(String, u64)> =
            serde_json::from_str(&read_text(&dir.join(COPIES))).unwrap_or_default();
        for (rel, time) in copies {
            // a name of the last build's own writing, but the folder is one a document's TeX writes in
            if rel.split(['/', '\\']).any(|p| p == "..") || Path::new(&rel).is_absolute() {
                continue;
            }
            let file = under(dir, &rel);
            if std::fs::metadata(&file)
                .and_then(|m| m.modified())
                .is_ok_and(|m| nanos(m) == time)
            {
                let _ = std::fs::remove_file(file);
            }
        }
        Some(files_in(dir))
    }

    /// Notes the other documents' .aux files just copied in, taken out again before the next compile puts in
    /// those documents' newer ones.
    pub(super) fn note_copies(&self, others: &Others) {
        let copies: Vec<(&String, u64)> = others
            .iter()
            .map(|(rel, time)| (rel, time.map_or(0, nanos)))
            .collect();
        if let Ok(text) = serde_json::to_string(&copies) {
            let _ = std::fs::write(self.dir.join(COPIES), text);
        }
    }

    /// A build without errors that ran to its end: the folder stays, marked with what it was built with. What
    /// filecontents wrote goes, as it would be found before the source's new text.
    pub(super) fn keep(&mut self, stamp: &str, pass_log: &str) {
        for name in kept::filecontents(pass_log) {
            if !name.contains("..") {
                let _ = std::fs::remove_file(under(&self.dir, &name));
            }
        }
        let _ = std::fs::write(self.dir.join(KEPT_MARKER), stamp);
        self.keep = true;
    }

    /// The PDF and `SyncTeX` of this build, copied into the compile's own build folder: the folder here goes back
    /// to the last good build's after a build with errors.
    pub(super) fn hand_over(&self, run_dir: &Path, base: &str) {
        for name in [format!("{base}.pdf"), format!("{base}.synctex.gz")] {
            let _ = copy_made(&self.dir.join(&name), &run_dir.join(&name));
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if self.opened {
            let last = sibling(&self.dir, LAST);
            if self.keep {
                let _ = std::fs::remove_dir_all(last);
            } else {
                let _ = std::fs::remove_dir_all(&self.dir);
                let _ = std::fs::rename(last, &self.dir);
            }
        }
        in_use().remove(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(cache: &Path) -> CompileRequest {
        let mut request = CompileRequest::new("/p".into(), "main.tex".into(), cache.join("build"));
        request.cache_dir = Some(cache.to_path_buf());
        request
    }

    #[test]
    fn the_folder_is_one_compile_s_at_a_time_and_never_a_draft_s() {
        let dir = tempfile::tempdir().unwrap();
        let mut request = request(dir.path());
        assert!(Held::claim(&request, LatexEngine::PdfLatex, "main.tex").is_none());
        let first = Held::claim(&request, LatexEngine::Latexmk, "main.tex").unwrap();
        assert_eq!(first.dir, dir.path().join("build-files/main.tex/latexmk"));
        // a second compile of the document builds from nothing in a folder of its own
        assert!(Held::claim(&request, LatexEngine::Latexmk, "main.tex").is_none());
        drop(first);
        assert!(Held::claim(&request, LatexEngine::Latexmk, "main.tex").is_some());
        request.draft = true;
        assert!(Held::claim(&request, LatexEngine::Latexmk, "main.tex").is_none());
        request.draft = false;
        request.cache_dir = None;
        assert!(Held::claim(&request, LatexEngine::Latexmk, "main.tex").is_none());
    }

    #[test]
    fn a_build_with_errors_goes_back_to_the_last_good_one() {
        let dir = tempfile::tempdir().unwrap();
        let request = request(dir.path());
        let claim = || Held::claim(&request, LatexEngine::Latexmk, "a.tex").unwrap();

        // nothing yet: empty, and a good build stays with its stamp
        let mut held = claim();
        assert_eq!(held.open("stamp"), None);
        std::fs::write(held.dir.join("a.aux"), "good").unwrap();
        std::fs::write(held.dir.join("data.dat"), "written").unwrap();
        let folder = held.dir.clone();
        held.keep("stamp", "LaTeX Warning: Writing file `./data.dat'.");
        drop(held);
        assert_eq!(files_in(&folder), [".complete", "a.aux"]);

        // a build that fails (or is stopped) is undone
        let mut held = claim();
        assert_eq!(held.open("stamp").unwrap(), [".complete", "a.aux"]);
        std::fs::write(folder.join("a.aux"), "broken").unwrap();
        drop(held);
        assert_eq!(read_text(&folder.join("a.aux")), "good");
        assert!(!sibling(&folder, LAST).exists());

        // a crash leaves the copy beside it, which is put back first
        std::fs::rename(&folder, sibling(&folder, LAST)).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.aux"), "half").unwrap();
        let mut held = claim();
        assert!(held.open("stamp").is_some());
        assert_eq!(read_text(&folder.join("a.aux")), "good");
        drop(held);

        // built with another engine, shell escape or TeX: from nothing
        let mut held = claim();
        assert_eq!(held.open("another"), None);
        assert_eq!(files_in(&folder), Vec::<String>::new());
    }

    #[test]
    fn other_documents_copies_go_unless_tex_wrote_over_them() {
        let dir = tempfile::tempdir().unwrap();
        let request = request(dir.path());
        let mut held = Held::claim(&request, LatexEngine::Latexmk, "b.tex").unwrap();
        held.open("s");
        let folder = held.dir.clone();
        let mut others = Others::new();
        for name in ["notes.aux", "own.aux"] {
            std::fs::write(folder.join(name), "copy").unwrap();
            others.insert(
                name.to_owned(),
                std::fs::metadata(folder.join(name))
                    .unwrap()
                    .modified()
                    .ok(),
            );
        }
        others.insert("../outside.aux".to_owned(), None);
        held.note_copies(&others);
        std::fs::File::options()
            .write(true)
            .open(folder.join("own.aux"))
            .unwrap()
            .set_modified(SystemTime::now() + std::time::Duration::from_secs(5))
            .unwrap();
        held.keep("s", "");
        drop(held);

        let mut held = Held::claim(&request, LatexEngine::Latexmk, "b.tex").unwrap();
        let names = held.open("s").unwrap();
        assert_eq!(names, [".complete", ".spectrum-copies", "own.aux"]);
    }

    #[test]
    fn a_file_is_told_by_its_size_and_time() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("biber");
        std::fs::write(&file, "12345").unwrap();
        let about = about_file(Some(&file));
        assert!(about.starts_with(&format!("{}:5:", file.display())));
        assert_eq!(about_file(None), ":");
        assert!(about_file(Some(&dir.path().join("none"))).ends_with("none:"));
    }
}
