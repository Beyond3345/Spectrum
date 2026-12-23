//! A composer's sheets (2.8's `drawSymbols`): a studio's TeX compiled with pdfLaTeX from Settings'
//! TeX folder or the PATH, else the built-in Tectonic, with no shell escape and confined as every
//! compile is, in a folder of its own in the project's cache. The folder is named by the TeX and the
//! engine (its file and circuitikz's), so a sheet drawn before answers at once and another TeX, or
//! an updated one, draws afresh. Each sheet runs alone: the preview's compile never stops one.

use super::Compiler;
use crate::runtime::spawn_tokio;
use futures::future::BoxFuture;
use spectrum_compile::{
    CancelToken, CompileRequest, CompileStatus, LatexEngine, Toolchain, Trust, compile,
    with_tex_folder,
};
use spectrum_core::{notice_fill, notice_text};
use spectrum_diagram::format::hash_of;
use spectrum_diagram::preview::SheetOutcome;
use spectrum_diagram::studio::Sheet;
use spectrum_ui::i18n::diagram::Key as D;
use std::path::{Path, PathBuf};

/// The engines with Settings' TeX folder first on their PATH.
pub(super) fn with_folder(tools: &Toolchain, tex_folder: &str) -> Toolchain {
    let mut tools = tools.clone();
    if !tex_folder.is_empty()
        && let Some(path) = with_tex_folder(Path::new(tex_folder), tools.engines.search_path())
    {
        tools.engines = tools.engines.with_search_path(path);
    }
    tools
}

fn failed(why: impl Into<String>, log: String) -> SheetOutcome {
    SheetOutcome {
        pdf: None,
        log,
        failure: Some(why.into()),
    }
}

/// When a file last changed, as text; empty when it can't be read.
fn changed(path: &Path) -> String {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .map(|t| format!("{t:?}"))
        .unwrap_or_default()
}

/// circuitikz.sty on this TeX, by `kpsewhich`; `None` when it isn't found.
fn circuitikz(kpsewhich: &Path, search_path: &std::ffi::OsStr) -> Option<PathBuf> {
    let mut command = std::process::Command::new(kpsewhich);
    command.arg("circuitikz.sty").env("PATH", search_path);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    let output = command.output().ok()?;
    let found = String::from_utf8_lossy(&output.stdout);
    let found = found.lines().next()?.trim();
    (!found.is_empty()).then(|| PathBuf::from(found))
}

/// pdfLaTeX when TeX has it, else the built-in Tectonic, and what names it in the cache: the
/// program and when it changed, and when circuitikz did.
async fn engine_of(tools: &Toolchain) -> Option<(LatexEngine, String)> {
    let engines = &tools.engines;
    let Some(pdflatex) = engines.find("pdflatex") else {
        let tectonic = engines.tectonic()?;
        return Some((
            LatexEngine::Tectonic,
            format!("{}\n{}", tectonic.display(), changed(&tectonic)),
        ));
    };
    let mut identity = format!("{}\n{}", pdflatex.display(), changed(&pdflatex));
    if let Some(kpsewhich) = engines.find("kpsewhich") {
        let search_path = engines.search_path().to_owned();
        let found = tokio::task::spawn_blocking(move || circuitikz(&kpsewhich, &search_path))
            .await
            .ok()
            .flatten();
        if let Some(sty) = found {
            identity.push('\n');
            identity.push_str(&changed(&sty));
        }
    }
    Some((LatexEngine::PdfLatex, identity))
}

/// Draws a sheet in `<symbols>/<folder>`: `symbols.tex`, and once drawn `symbols.log` and
/// `symbols.pdf`, the PDF last so a folder holding it is whole.
async fn run(tools: &Toolchain, symbols: &Path, sheet: &Sheet) -> SheetOutcome {
    let Some((engine, identity)) = engine_of(tools).await else {
        let tex = if cfg!(windows) { "MiKTeX" } else { "MacTeX" };
        return failed(
            notice_fill(D::SymbolsNeedPdfLatex, &[("tex", &tex)]),
            String::new(),
        );
    };
    let name = if engine == LatexEngine::Tectonic {
        "Tectonic"
    } else {
        "pdfLaTeX"
    };
    let dir = symbols.join(hash_of(&format!("{identity}\n{}", sheet.key)));
    let (pdf, log) = (dir.join("symbols.pdf"), dir.join("symbols.log"));
    if pdf.is_file()
        && let Ok(log) = std::fs::read_to_string(&log)
    {
        return SheetOutcome {
            pdf: Some(pdf),
            log,
            failure: None,
        };
    }
    let written = std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(dir.join("symbols.tex"), &sheet.tex));
    if let Err(error) = written {
        return failed(
            notice_fill(D::SymbolsNotWritten, &[("why", &error)]),
            String::new(),
        );
    }
    let build = dir.join("build");
    let mut request = CompileRequest::new(dir.clone(), PathBuf::from("symbols.tex"), build.clone());
    request.engine = engine;
    // the parts' code is the diagram's, which can come from someone else
    request.trust = Trust::Untrusted;
    let compiled = compile(tools, &request, None, &CancelToken::new()).await;
    // the last pass's log, where the sheet's lines are once each
    let pass_log = compiled
        .pdf
        .as_ref()
        .and_then(|made| std::fs::read_to_string(made.with_extension("log")).ok())
        .unwrap_or(compiled.log);
    match (compiled.status, compiled.pdf) {
        (CompileStatus::TimedOut, _) => failed(notice_text(D::SymbolsTooLong), pass_log),
        (CompileStatus::Stopped, _) => failed(notice_text(D::SymbolsStopped), pass_log),
        // TeX carries on past a part's error: its page says so in the log
        (_, Some(made)) => {
            let kept = std::fs::write(&log, &pass_log).and_then(|()| std::fs::rename(&made, &pdf));
            let pdf = if kept.is_ok() {
                let _ = std::fs::remove_dir_all(&build);
                pdf
            } else {
                made
            };
            SheetOutcome {
                pdf: Some(pdf),
                log: pass_log,
                failure: None,
            }
        }
        // the log says why
        (_, None) => failed(
            notice_fill(D::EngineNoSymbolsPdf, &[("engine", &name)]),
            pass_log,
        ),
    }
}

/// [`run`] on the Tokio runtime, with the engines as the preview's compile has them.
pub(super) fn draw(compiler: &Compiler, sheet: Sheet) -> BoxFuture<'static, SheetOutcome> {
    let tools = compiler.tools.clone();
    let symbols = compiler.cache_dir.join("symbols");
    let tex_folder = compiler.tex_folder.clone();
    Box::pin(async move {
        let Some(tools) = tools.await else {
            return failed(notice_text(D::NoEnginesFound), String::new());
        };
        spawn_tokio(async move { run(&with_folder(&tools, &tex_folder), &symbols, &sheet).await })
            .await
            .unwrap_or_else(|error| {
                failed(
                    notice_fill(D::TexCouldntRun, &[("why", &error)]),
                    String::new(),
                )
            })
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;
    use spectrum_compile::{EngineManifest, Engines, find_executable};
    use spectrum_core::AppPaths;

    /// pdfLaTeX on this computer draws a sheet in the cache, a second ask reuses it, and a part
    /// TeX can't draw still leaves the others' pages. Skipped without pdfLaTeX on the PATH.
    #[test]
    fn a_sheet_is_drawn_once_in_its_own_folder() {
        let path = std::env::var_os("PATH").unwrap_or_default();
        if find_executable("pdflatex", &path).is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let paths = AppPaths::new(data.clone(), data.join("logs"), dir.path().into());
        let engines = Engines::new(&paths, None, path, &EngineManifest::bundled().unwrap());
        let tools = Toolchain::new(engines, &data);
        let sheet = Sheet {
            key: "abc".into(),
            tex: "\\documentclass{standalone}\n\\begin{document}\n\\typeout{SPECTRUM page 1}\nA \\undefined B\n\\end{document}\n".into(),
        };
        let symbols = dir.path().join("cache/symbols");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let first = runtime.block_on(run(&tools, &symbols, &sheet));
        assert_eq!(first.failure, None, "{}", first.log);
        let pdf = first.pdf.unwrap();
        assert!(pdf.is_file() && pdf.starts_with(&symbols));
        assert!(first.log.contains("SPECTRUM page 1"));
        assert_eq!(first.log.matches("SPECTRUM page 1").count(), 1);
        assert!(!pdf.with_file_name("build").exists());

        let again = runtime.block_on(run(&tools, &symbols, &sheet));
        assert_eq!(again.pdf.as_deref(), Some(pdf.as_path()));
        assert_eq!(again.log, first.log);
    }
}
