//! A Typst document, as 2.8's `compileTypst`: a project's compile goes through a `typst watch` kept between
//! compiles ([`watch`]), a scratch build (and whatever the watcher can't vouch for) through one `typst compile`.
//! [`export`] writes the other formats.

mod export;
mod on_exit;
mod watch;

use spectrum_core::notices::compile::Key as K;
use spectrum_core::{notice_fill, notice_text};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

pub use export::{ExportOutcome, TypstExport, export_typst};
pub use watch::stop_typst_watch;

use super::command::DEFAULT_LIMIT;
use super::files::{self, MainFile};
use super::{CompileEvent, CompileOutcome, CompileRequest, CompileStatus, Job, Toolchain};
use crate::parse_typst_diagnostics;
use crate::process::{self, Env, Spawn};

/// `--font-path` for the project's `fonts/` folder, then Spectrum's fonts, each only when it is there.
fn font_args(root: &Path, more: &[PathBuf]) -> Vec<OsString> {
    std::iter::once(root.join("fonts"))
        .chain(more.iter().cloned())
        .filter(|dir| dir.is_dir())
        .flat_map(|dir| [OsString::from("--font-path"), dir.into_os_string()])
        .collect()
}

/// What every Typst run of a document shares: the project as `--root` (Typst reads nothing outside it), short
/// diagnostics, the fonts and the inputs.
fn common_args(root: &Path, fonts: Vec<OsString>, inputs: &[(String, String)]) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        "--root".into(),
        root.into(),
        "--diagnostic-format".into(),
        "short".into(),
    ];
    args.extend(fonts);
    for (key, value) in inputs {
        args.push("--input".into());
        args.push(format!("{key}={value}").into());
    }
    args
}

/// Typst's arguments for one compile: [`common_args`], then the input (`-`: standard input) and the PDF.
fn compile_args(common: Vec<OsString>, input: &Path, pdf: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["compile".into()];
    args.extend(common);
    args.push(input.into());
    args.push(pdf.into());
    args
}

/// The line that gives the pages Compile with page colour's `#rrggbb` (anything else gives none).
pub(super) fn page_fill(colour: &str) -> Option<String> {
    crate::regex(r"^#[0-9a-fA-F]{6}$")
        .is_match(colour)
        .then(|| format!("#set page(fill: rgb(\"{colour}\"))\n"))
}

/// 2.8's `typstInput`: with a page colour, a document that sets the pages' fill and includes the main file, so
/// the document's own `set page()` keeps the colour unless it gives a fill of its own; errors still name the
/// document's files and lines.
fn coloured_source(main: &MainFile, colour: Option<&str>) -> Option<String> {
    let fill = page_fill(colour?)?;
    let include = serde_json::to_string(&format!("/{}", main.rel)).ok()?;
    Some(format!("{fill}#include {include}\n"))
}

/// The Typst a request runs (its pin, else the built-in one) and its environment, or what to tell the user.
fn setup(tools: &Toolchain, request: &CompileRequest) -> Result<(PathBuf, Env), String> {
    let pinned = request.typst_version.as_deref().filter(|v| !v.is_empty());
    let Some(executable) = tools.engines.typst(pinned) else {
        return Err(match pinned {
            Some(v) => notice_fill(K::TypstNotInstalled, &[("version", &v)]),
            None => notice_text(K::TypstMissing).to_owned(),
        });
    };
    let mut env = Env::safe_system();
    env.set("PATH", tools.engines.search_path());
    env.set("TYPST_PACKAGE_CACHE_PATH", &tools.typst_packages);
    Ok((executable, env))
}

/// Text compiled in the document's place, as a file the kept Typst can watch: `.spectrum/compile/<document>.typ`,
/// inside the project because Typst reads nothing outside `--root`. Written only when it changed, so an unchanged
/// document isn't compiled again.
fn kept_source(root: &Path, main_rel: &str, text: &str) -> std::io::Result<PathBuf> {
    let name = if main_rel.to_lowercase().ends_with(".typ") {
        main_rel.to_owned()
    } else {
        format!("{main_rel}.typ")
    };
    let file = root
        .join(spectrum_core::project::APP_DIR)
        .join("compile")
        .join(name);
    // a link there (a cloned project can bring one to any file) is never the kept text: it is replaced
    let kept = !file.is_symlink() && std::fs::read_to_string(&file).ok().as_deref() == Some(text);
    if !kept {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if !files::folder_in_project(root, &file) {
            return Err(std::io::Error::other(
                "the kept source isn’t in the project",
            ));
        }
        files::replace_file(&file, |to| std::fs::write(to, text))?;
    }
    Ok(file)
}

/// Every file in the font folders, with its size and time.
type Fonts = Vec<(PathBuf, u64, Option<SystemTime>)>;

fn fonts_in(folders: impl IntoIterator<Item = PathBuf>) -> Fonts {
    let mut found = Vec::new();
    let mut folders: Vec<PathBuf> = folders.into_iter().collect();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(entry.path());
            } else if let Ok(meta) = std::fs::metadata(entry.path()) {
                found.push((entry.path(), meta.len(), meta.modified().ok()));
            }
        }
    }
    found.sort();
    found
}

/// Stops the project's kept Typst when it can't know the fonts there are now: it reads them once, when it starts.
/// Compiling from scratch starts a new one whatever changed (a font installed on the computer).
fn stop_with_old_fonts(job: &Job<'_>) {
    static SEEN: LazyLock<Mutex<HashMap<PathBuf, Fonts>>> = LazyLock::new(Mutex::default);
    let root = job.root();
    let folders = job.tools.typst_fonts.iter().cloned();
    let fonts = fonts_in(folders.chain([root.join("fonts")]));
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    let changed = seen.get(root) != Some(&fonts);
    if changed {
        seen.insert(root.to_path_buf(), fonts);
    }
    if changed || job.request.fresh {
        watch::stop_typst_watch(Some(root));
    }
}

/// The kept watcher's answer for a project's compile, or `None` to compile once in a fresh Typst.
async fn watched(
    job: &Job<'_>,
    main: &MainFile,
    source: Option<&str>,
    executable: &Path,
    env: &Env,
    common: &[OsString],
) -> Option<watch::Watched> {
    let cache = job.request.cache_dir.as_ref()?;
    let root = job.root();
    let input = match source {
        None => main.abs.clone(),
        Some(text) => kept_source(root, &main.rel, text).ok()?,
    };
    stop_with_old_fonts(job);
    let mut args = common.to_vec();
    args.push(input.into());
    watch::compile(
        watch::Spec {
            root,
            executable,
            args,
            cwd: main.dir(),
            env,
            dir: &cache.join("typst-watch"),
        },
        job.cancel,
    )
    .await
}

/// Compiles `main` (or `source`, a Markdown document's Typst, in its place). A request with a `cache_dir` goes
/// through the project's kept `typst watch` and gets its PDF beside the main file.
pub(super) async fn compile(
    job: &mut Job<'_>,
    main: &MainFile,
    source: Option<String>,
) -> CompileOutcome {
    let request = job.request;
    let (executable, env) = match setup(job.tools, request) {
        Ok(found) => found,
        Err(error) => return CompileOutcome::failed("typst", error, String::new()),
    };
    let root = request.project_root.as_path();
    let out_dir = request.out_dir.as_path();
    if let Err(error) = files::fresh_dir(out_dir) {
        return CompileOutcome::failed("typst", error, String::new());
    }
    let base = main.base();
    let built = out_dir.join(format!("{base}.pdf"));
    // Markdown's Typst comes with its page colour already
    let source = source.or_else(|| coloured_source(main, request.page_colour.as_deref()));
    let common = common_args(
        root,
        font_args(root, &job.tools.typst_fonts),
        &request.typst_inputs,
    );
    job.sink.event(CompileEvent::Engine("typst".to_owned()));
    let code = match watched(job, main, source.as_deref(), &executable, &env, &common).await {
        Some(watch::Watched::Stopped) => return CompileOutcome::stopped("typst", job.take_log()),
        Some(watch::Watched::TimedOut) => {
            let seconds = DEFAULT_LIMIT.as_secs();
            let note = notice_fill(K::TypstStoppedAfter, &[("seconds", &seconds)]);
            job.note(&format!("\n[spectrum] {note}"));
            return CompileOutcome::timed_out("typst", &mut job.sink);
        }
        Some(watch::Watched::Done { code, log, pdf }) => {
            for line in log.lines() {
                job.sink.line(line);
            }
            if let Some(pdf) = pdf
                && let Err(e) = std::fs::write(&built, pdf)
            {
                let warning = notice_fill(K::PdfNotWritten, &[("error", &e)]);
                job.note(&format!("[spectrum warning] {warning}"));
            }
            Some(code)
        }
        None => {
            let input = if source.is_some() {
                PathBuf::from("-")
            } else {
                main.abs.clone()
            };
            let exit = process::run(
                Spawn {
                    program: &executable,
                    args: compile_args(common, &input, &built),
                    cwd: main.dir(),
                    env: &env,
                    limit: DEFAULT_LIMIT,
                    stdin: source.map(String::into_bytes),
                    profile: None,
                },
                &mut job.sink,
                job.cancel,
            )
            .await;
            let exit = match exit {
                Ok(exit) => exit,
                Err(err) => {
                    return CompileOutcome::failed(
                        "typst",
                        notice_fill(K::TypstFailed, &[("error", &err)]),
                        job.take_log(),
                    );
                }
            };
            if exit.stopped {
                return CompileOutcome::stopped("typst", job.take_log());
            }
            if exit.timed_out {
                return CompileOutcome::timed_out("typst", &mut job.sink);
            }
            exit.code
        }
    };
    if crate::regex(r"(?i)failed to (?:download|load) package").is_match(&job.sink.log) {
        job.note(&format!(
            "\n[spectrum] {}",
            notice_text(K::TypstPackageNote)
        ));
    }
    let diagnostics = parse_typst_diagnostics(&job.sink.log, root, main.dir());
    if !built.is_file() {
        let mut outcome = CompileOutcome::failed("typst", notice_text(K::NoPdf), job.take_log());
        outcome.diagnostics = diagnostics;
        outcome.exit_code = code;
        return outcome;
    }
    // a scratch build's PDF stays in its build folder, as a LaTeX one's does
    let pdf_copy = if request.cache_dir.is_none() {
        None
    } else {
        match files::copy_pdf(root, &built, &main.dir().join(format!("{base}.pdf"))) {
            Ok(copy) => Some(copy),
            Err(warning) => {
                job.note(&warning);
                None
            }
        }
    };
    CompileOutcome {
        status: if code == Some(0) {
            CompileStatus::Succeeded
        } else {
            CompileStatus::Failed
        },
        engine: "typst".to_owned(),
        exit_code: code,
        diagnostics,
        pdf: Some(built),
        pdf_copy,
        synctex: None,
        log: job.take_log(),
        error: None,
        biber_missing: false,
        linked: Vec::new(),
        only: None,
        synctex_copy: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typst_flags_match_2_8() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("fonts")).unwrap();
        let fonts = font_args(dir.path(), &[dir.path().join("missing")]);
        let args = compile_args(
            common_args(Path::new("/p"), fonts, &[("draft".into(), "true".into())]),
            Path::new("/p/main.typ"),
            Path::new("/b/main.pdf"),
        );
        let fonts_dir = dir.path().join("fonts").into_os_string();
        let expected: Vec<OsString> = vec![
            "compile".into(),
            "--root".into(),
            "/p".into(),
            "--diagnostic-format".into(),
            "short".into(),
            "--font-path".into(),
            fonts_dir,
            "--input".into(),
            "draft=true".into(),
            "/p/main.typ".into(),
            "/b/main.pdf".into(),
        ];
        assert_eq!(args, expected);
    }

    #[test]
    fn page_colour_wraps_the_document() {
        let main = MainFile {
            abs: PathBuf::from("/p/ch/a.typ"),
            rel: "ch/a.typ".into(),
        };
        assert_eq!(
            coloured_source(&main, Some("#fdf6e3")).as_deref(),
            Some("#set page(fill: rgb(\"#fdf6e3\"))\n#include \"/ch/a.typ\"\n")
        );
        assert_eq!(coloured_source(&main, Some("red\")) #x")), None);
        assert_eq!(coloured_source(&main, None), None);
    }

    #[test]
    fn kept_source_is_written_only_when_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let file = kept_source(dir.path(), "notes.md", "a").unwrap();
        assert_eq!(file, dir.path().join(".spectrum/compile/notes.md.typ"));
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        kept_source(dir.path(), "notes.md", "a").unwrap();
        assert_eq!(
            std::fs::metadata(&file).unwrap().modified().unwrap(),
            before
        );
        assert_eq!(
            kept_source(dir.path(), "main.typ", "b").unwrap(),
            dir.path().join(".spectrum/compile/main.typ")
        );
    }

    /// compile-01: a cloned project can hold the kept source, or its folder, as a link to anything of the user's.
    #[cfg(unix)]
    #[test]
    fn a_linked_kept_source_is_replaced_and_never_written_through() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let (root, outside) = (dir.path().join("project"), dir.path().join("outside"));
        let kept = root.join(".spectrum/compile");
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("own.txt"), "the user's own").unwrap();
        symlink(outside.join("own.txt"), kept.join("main.typ")).unwrap();
        let file = kept_source(&root, "main.typ", "= New\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(outside.join("own.txt")).unwrap(),
            "the user's own"
        );
        assert!(!file.is_symlink());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "= New\n");
        // the same text as the linked file holds is still no reason to keep the link
        std::fs::remove_file(&file).unwrap();
        symlink(outside.join("own.txt"), &file).unwrap();
        assert!(
            !kept_source(&root, "main.typ", "the user's own")
                .unwrap()
                .is_symlink()
        );
        // a folder that leads out of the project
        std::fs::remove_dir_all(&kept).unwrap();
        symlink(&outside, &kept).unwrap();
        assert!(kept_source(&root, "main.typ", "= New\n").is_err());
        assert!(!outside.join("main.typ").exists());
    }
}
