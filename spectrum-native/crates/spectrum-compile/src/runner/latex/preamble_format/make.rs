//! Making and trying a format behind a compile, as 2.8's `make` in `preambleFormat.js`: in a temp folder of its
//! own, on a copy of the project, inside the compile's confinement; Spectrum itself then copies the format into
//! the document's kept files in the cache.
//! ponytail: runs at normal priority (2.8 lowered it); renice the passes if a background make is ever felt

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{
    DIFFERS, Plan, READY, REFUSED, State, about, date_now, preamble_of, read_state, write_state,
};
use crate::CancelToken;
use crate::process::{self, Env, Exit, LogSink, Spawn};
use crate::runner::command::{build_args, pass_limit, shell_flag, slashed};
use crate::runner::latex::{kept_files, read_text};
use crate::runner::{LatexEngine, files};

/// Tries before a format that differs is given up for that preamble (a page that holds the time or a random number
/// differs between any two passes).
const TRIES: u32 = 2;
/// A file this size or smaller is copied; a larger one (a figure, a data set) is linked to.
const COPIED_UP_TO: u64 = 2 * 1024 * 1024;

/// Never fails; returns when done or stopped.
pub(super) async fn make(plan: &Plan, cancel: &CancelToken) {
    let state = read_state(&plan.dir).filter(|s| s.key == plan.key);
    // (one that is ready and wasn't used is out of date: a file it was made from changed)
    if state
        .as_ref()
        .is_some_and(|s| s.status == REFUSED || (s.status == DIFFERS && s.tries >= TRIES))
    {
        return;
    }
    let build_root = std::env::temp_dir().join("spectrum-build");
    let work = match files::new_dir(&build_root, "format-") {
        Ok(work) => work,
        Err(error) => {
            tracing::warn!(%error, "couldn't make a folder to precompile a preamble in");
            return;
        }
    };
    if let Err(error) = try_format(plan, cancel, &work, state.as_ref()).await {
        tracing::warn!(%error, "couldn't precompile a preamble");
    }
    let _ = std::fs::remove_dir_all(&work);
}

#[allow(clippy::too_many_lines, reason = "2.8's make, step by step")]
async fn try_format(
    plan: &Plan,
    cancel: &CancelToken,
    work: &Path,
    state: Option<&State>,
) -> std::io::Result<()> {
    let [made, without, with_format, tmp, copy] =
        ["format", "plain", "with-format", "tmp", "project"].map(|n| work.join(n));
    for dir in [&made, &without, &with_format, &tmp] {
        std::fs::create_dir_all(dir)?;
    }
    // the project as it is now, which the format is made from and tried on: the preamble this key is for, or
    // nothing
    copy_of(&plan.root, &copy)?;
    let from =
        copy.join(crate::paths::relative_under(&plan.root, &plan.main_dir).unwrap_or_default());
    if preamble_of(&read_text(&from.join(&plan.main_name))) != Some(plan.preamble.as_str()) {
        return Ok(());
    }
    let mut env = plan.env.clone();
    // the copy's folders before the project's own, wherever TeX looks
    let sep = if cfg!(windows) { ";" } else { ":" };
    for var in ["TEXINPUTS", "BIBINPUTS", "BSTINPUTS"] {
        let own = env
            .get(var)
            .map(|v| v.to_string_lossy().into_owned())
            .unwrap_or_default();
        env.set(var, [slashed(&from), slashed(&copy), own].join(sep));
    }
    let profile = confine(plan, &mut env, work, &tmp).await;
    let run = |args: Vec<OsString>| run_pdflatex(args, &from, &env, profile.as_deref(), cancel);
    let first: Vec<OsString> = if plan.miktex {
        vec!["--enable-installer".into()]
    } else {
        Vec::new()
    };

    // the preamble, dumped at \begin{document}, under the document's own job name (packages name files after it)
    let mut dump_args = first.clone();
    dump_args.extend(
        [
            "-ini".to_owned(),
            "-interaction=nonstopmode".to_owned(),
            "-file-line-error".to_owned(),
            "-recorder".to_owned(),
            shell_flag(plan.options.trust).to_owned(),
            format!("-jobname={}", plan.base),
            format!("-output-directory={}", slashed(&made)),
            "&pdflatex".to_owned(),
            "mylatexformat.ltx".to_owned(),
            format!("./{}", plan.main_name),
        ]
        .map(OsString::from),
    );
    let Some((dump, dump_log)) = run(dump_args).await else {
        return Ok(());
    };
    if dump.stopped || cancel.is_cancelled() {
        return Ok(());
    }
    let fmt_name = format!("{}.fmt", plan.base);
    let fls = read_text(&made.join(format!("{}.fls", plan.base)));
    let wrote: Vec<String> = crate::regex(r"(?m)^OUTPUT (.*)$")
        .captures_iter(&fls)
        .filter_map(|c| {
            Path::new(c[1].trim())
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .collect();
    // a file opened in the preamble (an index, an image's PDF object) is open no longer in a pass that starts after
    let log_name = format!("{}.log", plan.base);
    if dump.code != Some(0)
        || !wrote.contains(&fmt_name)
        || wrote.iter().any(|n| *n != fmt_name && *n != log_name)
    {
        write_state(
            &plan.dir,
            &State {
                key: plan.key.clone(),
                status: REFUSED.into(),
                ..State::default()
            },
        );
        return Ok(());
    }
    let deps = deps_of(plan, &fls, &from, &made, &copy);

    // the same pass twice from the document's kept files, without the format and with it
    let made_file = made.join(&plan.base);
    date_now(&made.join(&fmt_name));
    for (folder, fmt) in [(&without, None), (&with_format, Some(&made_file))] {
        if plan.store.is_dir() {
            copy_dir(&plan.store, folder)?;
        }
        let mut args = first.clone();
        args.extend(build_args(
            LatexEngine::PdfLatex,
            &slashed(folder),
            &format!("./{}", plan.main_name),
            &plan.options,
        ));
        if let Some(fmt) = fmt {
            args.insert(
                args.len().saturating_sub(1),
                format!("-fmt={}", slashed(fmt)).into(),
            );
        }
        let ran = run(args).await;
        if cancel.is_cancelled() || ran.is_none_or(|(exit, _)| exit.stopped) {
            return Ok(());
        }
    }
    let pdf = |dir: &Path| std::fs::read(dir.join(format!("{}.pdf", plan.base))).ok();
    let same = kept_files(&without) == kept_files(&with_format)
        && match (pdf(&without), pdf(&with_format)) {
            (Some(a), Some(b)) => super::pages::same_pages(&a, &b),
            _ => false,
        };
    if !same {
        let tries = state.filter(|s| s.status == DIFFERS).map_or(0, |s| s.tries) + 1;
        write_state(
            &plan.dir,
            &State {
                key: plan.key.clone(),
                status: DIFFERS.into(),
                tries,
                ..State::default()
            },
        );
        return Ok(());
    }
    let _ = std::fs::remove_dir_all(&plan.dir);
    std::fs::create_dir_all(&plan.dir)?;
    std::fs::copy(made.join(&fmt_name), plan.dir.join(&fmt_name))?;
    write_state(
        &plan.dir,
        &State {
            key: plan.key.clone(),
            status: READY.into(),
            tries: 0,
            base: plan.base.clone(),
            deps,
            log: preamble_log(&dump_log),
        },
    );
    Ok(())
}

/// Every file TeX read for the format (but the main file and what it made), each as it was then: the project's by
/// where it is in the project.
fn deps_of(
    plan: &Plan,
    fls: &str,
    from: &Path,
    made: &Path,
    copy: &Path,
) -> Vec<(PathBuf, String)> {
    let main = from.join(&plan.main_name);
    let mut seen = HashSet::new();
    let mut deps = Vec::new();
    for c in crate::regex(r"(?m)^INPUT (.*)$").captures_iter(fls) {
        let read = crate::paths::resolve(from, Path::new(c[1].trim()));
        if read == main
            || crate::paths::relative_under(made, &read).is_some()
            || !seen.insert(read.clone())
        {
            continue;
        }
        if let Some(rel) = crate::paths::relative_under(copy, &read) {
            deps.push((plan.root.join(rel), about(&read, copy)));
        } else {
            let was = about(&read, &plan.root);
            deps.push((read, was));
        }
    }
    deps
}

/// The preamble's own log, for its warnings: without the pass's banner and the dump's own lines, so the editor
/// reads it with the pass that follows it.
pub(super) fn preamble_log(log: &str) -> String {
    let without_banner = crate::regex(r"(?m)^This is .*\r?\n").replace(log, "");
    let before_dump = without_banner
        .split("Beginning to dump on file")
        .next()
        .unwrap_or_default();
    before_dump.chars().take(100_000).collect()
}

async fn run_pdflatex(
    args: Vec<OsString>,
    cwd: &Path,
    env: &Env,
    profile: Option<&str>,
    cancel: &CancelToken,
) -> Option<(Exit, String)> {
    let mut sink = LogSink::new(None);
    let exit = process::run(
        Spawn {
            program: Path::new("pdflatex"),
            args,
            cwd,
            env,
            limit: pass_limit(LatexEngine::PdfLatex),
            stdin: None,
            profile,
        },
        &mut sink,
        cancel,
    )
    .await
    .ok()?;
    Some((exit, sink.log))
}

/// The make's confinement on a Mac, as the compile's: it writes only its own folder.
#[cfg(target_os = "macos")]
async fn confine(plan: &Plan, env: &mut Env, work: &Path, tmp: &Path) -> Option<String> {
    let sandbox = plan.sandbox.clone()?;
    let search_path = env.path();
    let request = crate::sandbox::ConfineRequest {
        build: work,
        tmp,
        search_path: &search_path,
        tectonic: false,
        root: &plan.root,
        runs: Vec::new(),
        project_only: None,
    };
    sandbox.apply(env, request).await.ok().flatten()
}

#[cfg(not(target_os = "macos"))]
#[allow(clippy::unused_async, reason = "the Mac's version is async")]
async fn confine(_plan: &Plan, _env: &mut Env, _work: &Path, _tmp: &Path) -> Option<String> {
    None
}

/// `root`'s folders and files in `to`: small files as copies, which an edit saved later doesn't reach, the rest as
/// links.
fn copy_of(root: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let (dirs, files) = files::project_entries(root);
    for dir in dirs {
        std::fs::create_dir_all(to.join(dir))?;
    }
    for file in files {
        let (source, target) = (root.join(&file), to.join(&file));
        let big = std::fs::metadata(&source).is_ok_and(|m| m.len() > COPIED_UP_TO);
        if big && link(&source, &target).is_ok() {
            continue;
        }
        let _ = std::fs::copy(&source, &target);
    }
    Ok(())
}

#[cfg(unix)]
fn link(source: &Path, target: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(source, target)
}

#[cfg(windows)]
fn link(source: &Path, target: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(source, target)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preamble_s_log_loses_the_banner_and_the_dump() {
        let log = "This is pdfTeX, Version 3.14\n entering extended mode\n(./main.tex\nPackage x Warning: careful\nBeginning to dump on file main.fmt\n (format=main 2026.11.29)\n";
        assert_eq!(
            preamble_log(log),
            " entering extended mode\n(./main.tex\nPackage x Warning: careful\n"
        );
    }
}
