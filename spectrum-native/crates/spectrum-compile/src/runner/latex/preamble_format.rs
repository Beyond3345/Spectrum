//! A precompiled preamble for pdfLaTeX, as 2.8's `preambleFormat.js`. Every pass loads the preamble's packages
//! again, which for notes with TikZ, pgfplots, siunitx and biblatex is most of the pass. The mylatexformat package
//! dumps TeX's state at `\begin{document}` into a format file, and a pass given that format starts from there.
//!
//! A format is the preamble as it was when it was made, so it is used only while nothing it was made from has
//! changed: the preamble's text, every file TeX read while making it, the engine, the shell escape, where TeX looks
//! for files, and the names of the project's own packages and classes. And a format can't carry everything (a
//! colour set in the preamble, a file opened there for writing), so before its first use it is tried once, behind
//! the compile that asked for nothing, on a copy of the project taken then: one pass without it and one with it,
//! from the same kept files, and it is taken only when both wrote the same pages and the same kept files
//! ([`make`]). A pass with a format that ends in an error of pdfTeX's own is run again without it, and that
//! preamble is never precompiled again.

mod make;
mod pages;

use std::collections::HashMap;
use std::ffi::OsString;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use super::super::command::{PassOptions, shell_flag, slashed};
use super::super::files::MainFile;
use super::super::{CompileOutcome, CompileStatus, Job, LatexEngine};
use crate::CancelToken;
use crate::process::{Env, Exit};

/// Part of every key: raised when the rules here change, so formats made under older rules are made again.
const RULES: u32 = 2;
/// What a format that doesn't suit the pass ends in: pdfTeX's own errors, never a document's (`MiKTeX`'s own
/// words for a format it can't load: "The memory dump file could not be found.").
const FORMAT_FAULT: &str =
    r"(?i)pdfTeX error|\(pdf backend\)|Fatal format file error|memory dump file";
/// The project's own packages, classes and their kin, by name: one added later may be found before TeX's own.
const LOCAL_TEX: &str = r"(?i)\.(?:sty|cls|cfg|def|clo|fd|ldf|bbx|cbx|lbx|dbx)$";
const READY: &str = "ready";
const REFUSED: &str = "refused";
const DIFFERS: &str = "differs";

/// A format's `state.json`, beside it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct State {
    key: String,
    status: String,
    #[serde(default)]
    tries: u32,
    #[serde(default)]
    base: String,
    /// Each file TeX read for it, as it was then ([`about`]).
    #[serde(default)]
    deps: Vec<(PathBuf, String)>,
    /// The preamble's own log, for its warnings.
    #[serde(default)]
    log: String,
}

fn read_state(dir: &Path) -> Option<State> {
    serde_json::from_slice(&std::fs::read(dir.join("state.json")).ok()?).ok()
}

fn write_state(dir: &Path, state: &State) {
    let written = std::fs::create_dir_all(dir).and_then(|()| {
        std::fs::write(
            dir.join("state.json"),
            serde_json::to_vec(state).unwrap_or_default(),
        )
    });
    if let Err(error) = written {
        tracing::warn!(%error, dir = %dir.display(), "couldn't write a preamble format's state");
    }
}

/// The preamble of a main file: its text before the first `\begin{document}` outside a comment, or `None` when it
/// has none (the document begins in a file it inputs), no `\documentclass`, or names a format of its own on its
/// first line.
pub(crate) fn preamble_of(tex: &str) -> Option<&str> {
    if tex.starts_with("%&") {
        return None;
    }
    let found = crate::regex(r"(?m)^(?:[^%\n\\]|\\[^\n])*?\\begin\s*\{document\}").find(tex)?;
    let preamble = &tex[..found.start() + found.as_str().rfind(r"\begin")?];
    crate::regex(r"\\documentclass(?-u:\b)")
        .is_match(preamble)
        .then_some(preamble)
}

/// A file TeX read, as it is now: its bytes' hash inside the project, its size and time elsewhere (TeX's own tree).
fn about(file: &Path, project_root: &Path) -> String {
    if crate::paths::relative_under(project_root, file).is_some() {
        return std::fs::read(file)
            .map(|b| crate::engines::sha256_hex(&b))
            .unwrap_or_default();
    }
    std::fs::metadata(file)
        .map(|m| format!("{}:{}", m.len(), modified_nanos(&m)))
        .unwrap_or_default()
}

fn modified_nanos(meta: &std::fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos())
}

/// What a format for this compile is made from, as one hash: the preamble, the main file's name, the shell escape,
/// the pdfLaTeX on the PATH, TeX's search path and the project's own packages and classes by name.
pub(crate) fn format_key(
    preamble: &str,
    main_name: &str,
    shell: &str,
    env: &Env,
    files: &[PathBuf],
) -> String {
    let engine = crate::find_executable("pdflatex", &env.path());
    let meta = engine.as_ref().and_then(|e| std::fs::metadata(e).ok());
    let local_tex = crate::regex(LOCAL_TEX);
    let mut local: Vec<String> = files
        .iter()
        .map(|f| slashed(f))
        .filter(|f| local_tex.is_match(f))
        .collect();
    local.sort();
    let texinputs = env
        .get("TEXINPUTS")
        .map(|v| v.to_string_lossy().into_owned());
    let made_from = serde_json::json!([
        RULES,
        preamble,
        main_name,
        shell,
        engine.map(|e| e.to_string_lossy().into_owned()),
        meta.as_ref().map(std::fs::Metadata::len),
        meta.as_ref().map(|m| modified_nanos(m).to_string()),
        texinputs,
        local,
    ]);
    crate::engines::sha256_hex(made_from.to_string().as_bytes())
}

/// MiKTeX takes a format older than its own last maintenance to be stale and remakes it by its name, which for
/// one of these fails and stops the pass. So it is dated now before each use: the checks have just found it
/// current.
fn date_now(fmt: &Path) {
    let touched = std::fs::File::options()
        .write(true)
        .open(fmt)
        .and_then(|f| f.set_modified(std::time::SystemTime::now()));
    if let Err(error) = touched {
        tracing::debug!(%error, file = %fmt.display(), "couldn't date a format");
    }
}

/// A format made and checked for this key: its file (for `-fmt`, without `.fmt`) and the preamble's own log.
#[derive(Debug, Clone)]
struct Ready {
    file: PathBuf,
    state: State,
}

/// The format to use for this key, or `None`: none, or something it was made from changed.
fn ready_format(dir: &Path, key: &str, project_root: &Path) -> Option<Ready> {
    let state = read_state(dir).filter(|s| s.key == key && s.status == READY)?;
    if state
        .deps
        .iter()
        .any(|(file, was)| about(file, project_root) != *was)
    {
        return None;
    }
    let file = dir.join(&state.base);
    let mut fmt = file.clone().into_os_string();
    fmt.push(".fmt");
    date_now(Path::new(&fmt));
    Some(Ready { file, state })
}

/// The formats being made, by folder: the key each is for and its cancel.
static MAKING: LazyLock<std::sync::Mutex<HashMap<PathBuf, (String, CancelToken)>>> =
    LazyLock::new(Default::default);

fn making() -> std::sync::MutexGuard<'static, HashMap<PathBuf, (String, CancelToken)>> {
    MAKING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Stops every preamble format being made behind a compile (the app quitting).
pub fn stop_preamble_formats() {
    for (_, cancel) in making().values() {
        cancel.cancel();
    }
}

/// A compile's precompiled preamble: the format to start from, if one is ready, and what's needed to make one
/// behind the compile when none is.
#[derive(Debug)]
pub(super) struct Plan {
    dir: PathBuf,
    key: String,
    preamble: String,
    root: PathBuf,
    main_dir: PathBuf,
    main_name: String,
    base: String,
    ready: Option<Ready>,
    env: Env,
    options: PassOptions,
    /// `MiKTeX`'s own option to install a missing package without asking, as the compile's passes are given.
    miktex: bool,
    /// The document's kept build files, which both trial passes start from.
    store: PathBuf,
    #[cfg(target_os = "macos")]
    sandbox: Option<std::sync::Arc<crate::CompileSandbox>>,
}

impl Plan {
    /// For a full pdfLaTeX compile of the document as it is, with Spectrum's own passes, when the request asks
    /// for it and keeps build files: not a draft, a copy (the page colour's, Jyutping's), a Markdown document's
    /// LaTeX, Only the open chapter, nor one with a recipe or engine options of its own.
    #[allow(
        clippy::too_many_arguments,
        reason = "what buildWith hands 2.8's formatOf"
    )]
    pub(super) fn of(
        job: &Job<'_>,
        engine: LatexEngine,
        tex: &str,
        main: &MainFile,
        from_markdown: bool,
        env: &Env,
        options: &PassOptions,
        project_files: &[PathBuf],
    ) -> Option<Self> {
        let request = job.request;
        let recipe =
            crate::regex(r"(?im)^[ \t]*%[ \t]*!TEX[ \t]+(?:recipe|options)[ \t]*=[ \t]*\S")
                .is_match(tex);
        if !request.precompile
            || engine != LatexEngine::PdfLatex
            || request.draft
            || request.only_file.is_some()
            || request.source_copy.is_some()
            // an agent's draft: its format would be made with the user's reach (make.rs)
            || request.trust == super::super::Trust::Untrusted
            || from_markdown
            || recipe
        {
            return None;
        }
        let cache = request.cache_dir.as_ref()?;
        let preamble = preamble_of(tex)?;
        let main_name = main.abs.file_name()?.to_string_lossy().into_owned();
        let doc = cache.join("build-files").join(&main.rel);
        let dir = doc.join(format!("{}.format", engine.name()));
        let key = format_key(
            preamble,
            &main_name,
            shell_flag(request.trust),
            env,
            project_files,
        );
        let ready = ready_format(&dir, &key, &request.project_root);
        Some(Self {
            ready,
            key,
            preamble: preamble.to_owned(),
            root: request.project_root.clone(),
            main_dir: main.dir().to_path_buf(),
            main_name,
            base: main.base(),
            env: env.clone(),
            options: options.clone(),
            miktex: super::is_miktex(job, env, Path::new(engine.name())),
            store: doc.join(engine.name()),
            #[cfg(target_os = "macos")]
            sandbox: (request.trust != super::super::Trust::Trusted)
                .then(|| job.tools.sandbox.clone())
                .flatten(),
            dir,
        })
    }

    /// Starts the passes from the ready format (`-fmt`, before the main file), and says so in the log with the
    /// preamble's own log from when it was made.
    pub(super) fn use_in(&self, job: &mut Job<'_>, args: &mut Vec<OsString>) {
        let Some(ready) = &self.ready else {
            return;
        };
        let tmp_dir = super::super::files::sibling(&job.request.out_dir, "-tmp");
        let file = windows_safe(&ready.file, &tmp_dir);
        args.insert(
            args.len().saturating_sub(1),
            format!("-fmt={}", slashed(&file)).into(),
        );
        job.note(&format!(
            "[spectrum note] This compile starts from a format of the preamble, made when the preamble last changed. The preamble’s own log, from then:\n{}",
            ready.state.log
        ));
    }

    /// Why a pass that started from the format failed, when it ended in an error of pdfTeX's own or made no PDF:
    /// pdfTeX's fault, else the failed pass's last words. `None` when it didn't start from one or failed otherwise.
    /// The failed pass's log is dropped: the compile without the format gives its own.
    pub(super) fn failed(&self, job: &mut Job<'_>, pass: &Exit) -> Option<String> {
        self.ready.as_ref()?;
        if pass.code == Some(0) || pass.timed_out || pass.stopped || job.cancel.is_cancelled() {
            return None;
        }
        let pdf = job.request.out_dir.join(format!("{}.pdf", self.base));
        let fault = crate::regex(FORMAT_FAULT);
        let log = job.take_log();
        if !fault.is_match(&log) && pdf.is_file() {
            job.sink.log = log;
            return None;
        }
        let mut why = log
            .lines()
            .filter(|l| fault.is_match(l))
            .take(3)
            .collect::<Vec<_>>()
            .join(" ");
        if why.is_empty() {
            let words: Vec<&str> = log
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            why = words[words.len().saturating_sub(3)..].join(" ");
        }
        Some(why.chars().take(500).collect::<String>().trim().to_owned())
    }

    /// The compile again without the format (`again`, run once this preamble is refused): where that compiles, the
    /// format is never used again and the log says why; where it doesn't, the format stays as it was.
    pub(super) async fn retry(
        &self,
        why: &str,
        again: impl Future<Output = CompileOutcome>,
    ) -> CompileOutcome {
        let refused = State {
            key: self.key.clone(),
            status: REFUSED.to_owned(),
            ..State::default()
        };
        write_state(&self.dir, &refused);
        let mut outcome = again.await;
        if outcome.status != CompileStatus::Succeeded {
            if let Some(ready) = &self.ready {
                write_state(&self.dir, &ready.state);
            }
            return outcome;
        }
        let why = if why.is_empty() {
            String::new()
        } else {
            format!(" ({why})")
        };
        outcome.log = format!(
            "[spectrum note] The pass that started from the precompiled preamble failed{why}, so this compiled again without it, and that preamble won’t be precompiled again.\n{}",
            outcome.log
        );
        outcome
    }

    /// Makes and tries a format for this key behind the compile that just succeeded, unless one was used, is being
    /// made for this key, was refused or differed too often. One at a time for each document: one being made for
    /// an older preamble is stopped. The compile doesn't wait for it.
    pub(super) fn prepare(self) {
        if self.ready.is_some() {
            return;
        }
        let cancel = CancelToken::new();
        {
            let mut making = making();
            if let Some((key, old)) = making.get(&self.dir) {
                if *key == self.key {
                    return;
                }
                old.cancel();
            }
            making.insert(self.dir.clone(), (self.key.clone(), cancel.clone()));
        }
        tokio::spawn(async move {
            make::make(&self, &cancel).await;
            let mut making = making();
            if making
                .get(&self.dir)
                .is_some_and(|(_, token)| token.same(&cancel))
            {
                making.remove(&self.dir);
            }
        });
    }
}

/// `MiKTeX` stops with an internal error given a `-fmt` path with a space in it, as a Windows user folder such as
/// `C:\Users\John Smith` has: there the format goes from the run's own temp folder.
fn windows_safe(file: &Path, tmp_dir: &Path) -> PathBuf {
    if !cfg!(windows) || !file.to_string_lossy().contains(char::is_whitespace) {
        return file.to_path_buf();
    }
    let name = file.file_name().unwrap_or_default();
    let copy = tmp_dir.join("preamble").join(name);
    let with_ext = |p: &Path| {
        let mut s = p.as_os_str().to_os_string();
        s.push(".fmt");
        PathBuf::from(s)
    };
    let copied = std::fs::create_dir_all(tmp_dir.join("preamble"))
        .and_then(|()| std::fs::copy(with_ext(file), with_ext(&copy)));
    if copied.is_ok() {
        copy
    } else {
        file.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preamble_ends_at_the_first_begin_document_outside_a_comment() {
        let tex = "\\documentclass{article}\n% \\begin{document} not this\n\\usepackage{x} 5\\% \\begin{document}\nbody\n";
        assert_eq!(
            preamble_of(tex),
            Some("\\documentclass{article}\n% \\begin{document} not this\n\\usepackage{x} 5\\% ")
        );
        assert_eq!(
            preamble_of("%&myformat\n\\documentclass{a}\n\\begin{document}"),
            None
        );
        assert_eq!(preamble_of("\\input{pre}\n\\begin{document}\n"), None);
        assert_eq!(
            preamble_of("\\documentclass{article}\n\\input{body}\n"),
            None
        );
        assert_eq!(
            preamble_of("\\documentclass{a}\n\\begin {document}"),
            Some("\\documentclass{a}\n")
        );
    }

    #[test]
    fn the_key_changes_with_what_the_format_is_made_from() {
        let env = Env::default();
        let files = [PathBuf::from("main.tex"), PathBuf::from("style/my.sty")];
        let key = format_key("pre", "main.tex", "-shell-restricted", &env, &files);
        assert_eq!(
            key,
            format_key("pre", "main.tex", "-shell-restricted", &env, &files)
        );
        assert_ne!(
            key,
            format_key("pre2", "main.tex", "-shell-restricted", &env, &files)
        );
        assert_ne!(
            key,
            format_key("pre", "main.tex", "-shell-escape", &env, &files)
        );
        assert_ne!(
            key,
            format_key("pre", "main.tex", "-shell-restricted", &env, &files[..1])
        );
        // a file that isn't TeX's own kind doesn't count
        let more = [files[0].clone(), files[1].clone(), PathBuf::from("fig.png")];
        assert_eq!(
            key,
            format_key("pre", "main.tex", "-shell-restricted", &env, &more)
        );
        let mut moved = Env::default();
        moved.set("TEXINPUTS", "/elsewhere:");
        assert_ne!(
            key,
            format_key("pre", "main.tex", "-shell-restricted", &moved, &files)
        );
    }

    #[test]
    fn a_ready_format_stays_ready_until_a_file_it_read_changes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        let store = dir.path().join("format");
        std::fs::create_dir_all(&root).unwrap();
        let sty = root.join("my.sty");
        std::fs::write(&sty, "a").unwrap();
        std::fs::create_dir_all(&store).unwrap();
        std::fs::write(store.join("main.fmt"), "fmt").unwrap();
        let state = State {
            key: "k".into(),
            status: READY.into(),
            base: "main".into(),
            deps: vec![(sty.clone(), about(&sty, &root))],
            log: "preamble log".into(),
            ..State::default()
        };
        write_state(&store, &state);
        let ready = ready_format(&store, "k", &root).unwrap();
        assert_eq!(ready.file, store.join("main"));
        assert_eq!(ready.state.log, "preamble log");
        assert!(ready_format(&store, "other", &root).is_none());
        std::fs::write(&sty, "b").unwrap();
        assert!(ready_format(&store, "k", &root).is_none());
    }

    #[test]
    fn a_format_fault_is_told_from_a_document_s_error() {
        let fault = crate::regex(FORMAT_FAULT);
        assert!(fault.is_match("!pdfTeX error: pdflatex (file main): ..."));
        assert!(
            fault.is_match(
                "---! /x/main.fmt was written by tex: Fatal format file error; I'm stymied"
            )
        );
        assert!(fault.is_match("The memory dump file could not be found."));
        assert!(!fault.is_match("! Undefined control sequence."));
        crate::regex(LOCAL_TEX);
    }
}
