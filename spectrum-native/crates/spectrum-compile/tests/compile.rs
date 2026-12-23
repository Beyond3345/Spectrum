//! Real compiles of `tests/fixtures/compile` with the engines on this computer (the PATH, `MacTeX`'s texbin,
//! Homebrew). An engine that isn't installed skips its test with a line saying so.
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use spectrum_compile::{
    CancelToken, CompileEvent, CompileOutcome, CompileRequest, CompileStatus, EngineManifest,
    Engines, LatexEngine, MarkdownEngine, Runner, Severity, Toolchain, compile, find_executable,
};
use spectrum_core::AppPaths;
use tokio::sync::mpsc;

fn search_path() -> OsString {
    let path = std::env::var("PATH").unwrap_or_default();
    if cfg!(windows) {
        return path.into();
    }
    spectrum_compile::unix_search_path(&path, &std::env::var("HOME").unwrap_or_default()).into()
}

/// A project copied from the fixtures, a data folder and a "bundled" folder holding the Typst and Tectonic
/// found on this computer, as the app carries them.
struct Setup {
    dir: tempfile::TempDir,
    toolchain: Toolchain,
}

impl Setup {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        copy_dir(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/compile"),
            &project,
        );
        let bundled = dir.path().join("app");
        std::fs::create_dir_all(&bundled).unwrap();
        let path = search_path();
        for name in ["typst", "tectonic"] {
            if let Some(found) = find_executable(name, &path) {
                let to = bundled.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
                #[cfg(unix)]
                std::os::unix::fs::symlink(&found, &to).unwrap();
                #[cfg(not(unix))]
                std::fs::copy(&found, &to).unwrap();
            }
        }
        let data = dir.path().join("data");
        let paths = AppPaths::new(data.clone(), data.join("logs"), dir.path().into());
        let engines = Engines::new(
            &paths,
            Some(bundled),
            path,
            &EngineManifest::bundled().unwrap(),
        );
        let toolchain = Toolchain::new(engines, &data);
        Self { dir, toolchain }
    }

    fn project(&self) -> PathBuf {
        self.dir.path().join("project")
    }

    fn request(&self, main: &str, engine: LatexEngine) -> CompileRequest {
        let mut request = CompileRequest::new(
            self.project(),
            main.into(),
            self.dir.path().join("build").join(main),
        );
        request.engine = engine;
        // the project's own folder on this computer: without one a compile is a scratch build, which leaves no
        // PDF beside the source
        request.cache_dir = Some(self.dir.path().join("cache"));
        request
    }

    fn has(&self, program: &str) -> bool {
        let found = self.toolchain.engines.find(program).is_some();
        if !found {
            eprintln!("skipped: {program} isn't installed on this computer");
        }
        found
    }

    async fn run(&self, request: &CompileRequest) -> (CompileOutcome, Vec<CompileEvent>) {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let outcome = compile(&self.toolchain, request, Some(tx), &CancelToken::new()).await;
        let mut events = Vec::new();
        while let Ok(event) = rx.try_recv() {
            events.push(event);
        }
        (outcome, events)
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn assert_built(setup: &Setup, outcome: &CompileOutcome, pdf_name: &str) {
    assert_eq!(
        outcome.status,
        CompileStatus::Succeeded,
        "{:?}\n{}",
        outcome.error,
        outcome.log
    );
    let pdf = outcome.pdf.as_ref().unwrap();
    assert!(std::fs::read(pdf).unwrap().starts_with(b"%PDF"));
    assert_eq!(outcome.pdf_copy, Some(setup.project().join(pdf_name)));
    assert!(setup.project().join(pdf_name).is_file());
}

/// A full LaTeX document: references, an \include'd chapter, a BibTeX bibliography, SyncTeX.
async fn full_document(engine: LatexEngine) {
    let setup = Setup::new();
    if !setup.has(engine.name()) {
        return;
    }
    let (outcome, events) = setup.run(&setup.request("main.tex", engine)).await;
    assert_built(&setup, &outcome, "main.pdf");
    assert_eq!(outcome.engine, engine.name());
    assert!(outcome.synctex.as_ref().unwrap().is_file());
    assert!(events.contains(&CompileEvent::Engine(engine.name().into())));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, CompileEvent::Output(l) if l.contains("TeX")))
    );
    let unresolved: Vec<_> = outcome
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("undefined"))
        .collect();
    assert!(unresolved.is_empty(), "{unresolved:?}\n{}", outcome.log);
}

#[tokio::test]
async fn pdflatex_compiles_a_full_document() {
    full_document(LatexEngine::PdfLatex).await;
}

#[tokio::test]
async fn xelatex_compiles_a_full_document() {
    full_document(LatexEngine::XeLatex).await;
}

#[tokio::test]
async fn lualatex_compiles_a_full_document() {
    full_document(LatexEngine::LuaLatex).await;
}

#[tokio::test]
async fn latexmk_compiles_a_full_document() {
    full_document(LatexEngine::Latexmk).await;
}

#[tokio::test]
async fn tectonic_compiles_a_full_document() {
    let setup = Setup::new();
    if !setup.has("tectonic") {
        return;
    }
    let (outcome, _) = setup
        .run(&setup.request("main.tex", LatexEngine::Tectonic))
        .await;
    if outcome
        .error
        .as_deref()
        .is_some_and(|e| e.contains("server"))
    {
        eprintln!("skipped: Tectonic couldn't download its bundle (offline)");
        return;
    }
    assert_built(&setup, &outcome, "main.pdf");
    assert!(outcome.synctex.as_ref().unwrap().is_file());
}

#[tokio::test]
async fn a_chapter_compiles_its_tex_root() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let mut request = setup.request("chapters/one.tex", LatexEngine::PdfLatex);
    request.draft = true;
    let (outcome, _) = setup.run(&request).await;
    assert_built(&setup, &outcome, "main.pdf");
}

#[tokio::test]
async fn auto_picks_an_installed_engine() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let (outcome, _) = setup
        .run(&setup.request("main.tex", LatexEngine::Auto))
        .await;
    assert_built(&setup, &outcome, "main.pdf");
    assert_eq!(outcome.engine, "pdflatex");
}

#[tokio::test]
async fn errors_come_back_as_diagnostics_at_their_line() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let (outcome, _) = setup
        .run(&setup.request("broken.tex", LatexEngine::PdfLatex))
        .await;
    assert_eq!(outcome.status, CompileStatus::Failed);
    let error = outcome
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
        .unwrap();
    assert_eq!(error.path.as_deref(), Some(Path::new("broken.tex")));
    assert_eq!(error.line, Some(4));
    assert!(error.message.contains("Undefined control sequence"));
}

#[tokio::test]
async fn typst_compiles_and_reports_errors() {
    let setup = Setup::new();
    if setup.toolchain.engines.typst(None).is_none() {
        eprintln!("skipped: typst isn't installed on this computer");
        return;
    }
    let (outcome, events) = setup
        .run(&setup.request("main.typ", LatexEngine::Auto))
        .await;
    assert_built(&setup, &outcome, "main.pdf");
    assert_eq!(outcome.engine, "typst");
    assert!(outcome.synctex.is_none());
    assert!(events.contains(&CompileEvent::Engine("typst".into())));

    let (broken, _) = setup
        .run(&setup.request("broken.typ", LatexEngine::Auto))
        .await;
    assert_eq!(broken.status, CompileStatus::Failed);
    let error = &broken.diagnostics[0];
    assert_eq!(error.path.as_deref(), Some(Path::new("broken.typ")));
    assert_eq!(error.line, Some(2));
}

#[tokio::test]
async fn markdown_compiles_through_pandoc_and_latex() {
    let setup = Setup::new();
    if !setup.has("pandoc") || !setup.has("pdflatex") {
        return;
    }
    let (outcome, _) = setup
        .run(&setup.request("notes.md", LatexEngine::PdfLatex))
        .await;
    assert_built(&setup, &outcome, "notes.pdf");
    assert!(outcome.synctex.is_none());
}

#[tokio::test]
async fn markdown_compiles_through_pandoc_and_typst() {
    let setup = Setup::new();
    if !setup.has("pandoc") || setup.toolchain.engines.typst(None).is_none() {
        return;
    }
    let mut request = setup.request("notes.md", LatexEngine::Auto);
    request.markdown_engine = MarkdownEngine::Typst;
    let (outcome, _) = setup.run(&request).await;
    if let Some(error) = outcome.error.as_deref().filter(|e| e.contains("or later")) {
        eprintln!("skipped: {error}");
        return;
    }
    assert_built(&setup, &outcome, "notes.pdf");
    assert_eq!(outcome.engine, "typst");
}

#[tokio::test]
async fn a_newer_compile_cancels_the_running_one() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let runner = std::sync::Arc::new(Runner::new());
    let looping = setup.request("forever.tex", LatexEngine::PdfLatex);
    let first = {
        let (runner, toolchain) = (runner.clone(), setup.toolchain.clone());
        tokio::spawn(async move { runner.compile(&toolchain, &looping, None).await })
    };
    tokio::time::sleep(Duration::from_secs(1)).await;
    let started = std::time::Instant::now();
    let second = runner
        .compile(
            &setup.toolchain,
            &setup.request("broken.tex", LatexEngine::PdfLatex),
            None,
        )
        .await;
    let first = first.await.unwrap();
    assert_eq!(first.status, CompileStatus::Stopped);
    assert_eq!(second.status, CompileStatus::Failed);
    assert!(started.elapsed() < Duration::from_secs(30));
}

/// ai-12: an agent's draft is text nobody approved, so its compile reads the project and TeX and nothing
/// else of the user's; the user's own compile of the same text reads what the user can.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn an_agents_draft_reads_the_project_and_nothing_else_of_the_users() {
    let setup = Setup::new();
    let private = setup.dir.path().join("private.txt");
    std::fs::write(&private, "PRIVATE-NOTE\n").unwrap();
    std::fs::write(setup.project().join("own.txt"), "OWN-NOTE\n").unwrap();
    // what the document could read goes into got.txt in its build folder (Tectonic's log has no \typeout)
    let read = |file: &str| {
        format!(
            "\\openin\\r={{{file}}}\\ifeof\\r\\immediate\\write\\w{{KEPT OUT}}\\else\\read\\r to\\x\\immediate\\write\\w{{GOT \\x}}\\fi\\closein\\r\n"
        )
    };
    let lua = |file: &str| {
        format!(
            "\\immediate\\write\\w{{\\directlua{{local f = io.open([[{file}]]) tex.sprint(f and 'LUA GOT '..f:read('l') or 'LUA KEPT OUT')}}}}\n"
        )
    };
    let got = setup.dir.path().join("build/draft.tex/got.txt");
    for engine in [
        LatexEngine::PdfLatex,
        LatexEngine::XeLatex,
        LatexEngine::LuaLatex,
        LatexEngine::Tectonic,
    ] {
        if !setup.has(engine.name()) {
            continue;
        }
        let mut doc = format!(
            "\\documentclass{{article}}\\newread\\r\\newwrite\\w\\begin{{document}}\\immediate\\openout\\w=got.txt\n{}{}",
            read(&private.to_string_lossy()),
            read("own.txt")
        );
        if engine == LatexEngine::LuaLatex {
            doc.push_str(&lua(&private.to_string_lossy()));
        }
        doc.push_str("\\immediate\\closeout\\w x\\end{document}\n");
        std::fs::write(setup.project().join("draft.tex"), doc).unwrap();
        let mut request = setup.request("draft.tex", engine);
        request.cache_dir = None;
        let (own, _) = setup.run(&request).await;
        let read = std::fs::read_to_string(&got).unwrap_or_default();
        assert!(
            read.contains("GOT PRIVATE-NOTE"),
            "{engine:?}: {read} {}",
            own.log
        );
        request.trust = spectrum_compile::Trust::Untrusted;
        let (draft, _) = setup.run(&request).await;
        let read = std::fs::read_to_string(&got).unwrap_or_default();
        assert!(draft.pdf.is_some(), "{engine:?}: {}", draft.log);
        assert!(
            read.contains("GOT OWN-NOTE"),
            "{engine:?}: {read} {}",
            draft.log
        );
        assert!(!read.contains("PRIVATE-NOTE"), "{engine:?}: {read}");
    }
    // the TeX a Markdown draft is turned into is written beside the build folder, and is read
    if setup.has("pandoc") && setup.has("pdflatex") {
        let mut request = setup.request("notes.md", LatexEngine::PdfLatex);
        request.trust = spectrum_compile::Trust::Untrusted;
        let (draft, _) = setup.run(&request).await;
        assert!(draft.pdf.is_some(), "{}", draft.log);
    }
}

/// An untrusted document's Lua can't make a folder outside its build folder (TeX's restricted mode and, on a
/// Mac, the sandbox stop it); a trusted one's can. The sandbox alone is proved in `sandbox.rs`.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn an_untrusted_compile_is_confined_and_a_trusted_one_is_not() {
    let setup = Setup::new();
    if !setup.has("lualatex") {
        return;
    }
    // lfs, which TeX's own openout_any doesn't guard, so only the sandbox stands in the way
    let escape = setup.dir.path().join("escape");
    let doc = format!(
        "\\documentclass{{article}}\\begin{{document}}\\directlua{{local ok, e = lfs.mkdir([[{}]]) texio.write_nl(tostring(e))}}x\\end{{document}}\n",
        escape.display()
    );
    std::fs::write(setup.project().join("escape.tex"), doc).unwrap();
    let (confined, _) = setup
        .run(&setup.request("escape.tex", LatexEngine::LuaLatex))
        .await;
    assert!(confined.pdf.is_some(), "{}", confined.log);
    assert!(
        !escape.exists(),
        "the sandbox let a document write outside its build folder"
    );
    assert!(
        confined
            .log
            .to_lowercase()
            .contains("operation not permitted"),
        "{}",
        confined.log
    );

    let mut trusted = setup.request("escape.tex", LatexEngine::LuaLatex);
    trusted.trust = spectrum_compile::Trust::Trusted;
    let (outcome, _) = setup.run(&trusted).await;
    assert!(outcome.pdf.is_some(), "{}", outcome.log);
    assert!(escape.exists());
}

/// compile-01: a cloned repository can hold `main.pdf` as a link to any file of the user's.
#[cfg(unix)]
#[tokio::test]
async fn a_linked_pdf_never_overwrites_the_file_it_links_to() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let outside = setup.dir.path().join("outside.txt");
    std::fs::write(&outside, "the user's own").unwrap();
    std::os::unix::fs::symlink(&outside, setup.project().join("main.pdf")).unwrap();
    let (outcome, _) = setup
        .run(&setup.request("main.tex", LatexEngine::PdfLatex))
        .await;
    assert!(outcome.pdf.is_some(), "{}", outcome.log);
    let after = std::fs::read(&outside).unwrap();
    assert!(
        after == b"the user's own",
        "a file outside the project was overwritten with {} bytes",
        after.len()
    );
}

/// compile-03: Finder's name for a second copy, and a chapter in a folder with brackets.
#[tokio::test]
async fn errors_in_files_with_brackets_in_their_names_are_listed() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let bad = "Text\n\\nosuchcommand\n";
    let doc = |body: &str| {
        format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n")
    };
    let project = setup.project();
    std::fs::write(project.join("main (1).tex"), doc(bad)).unwrap();
    std::fs::create_dir_all(project.join("Draft (old)")).unwrap();
    std::fs::write(project.join("Draft (old)/one.tex"), bad).unwrap();
    std::fs::write(
        project.join("whole.tex"),
        doc("\\input{\"Draft (old)/one\"}"),
    )
    .unwrap();
    let mut seen = Vec::new();
    for main in ["main (1).tex", "whole.tex"] {
        let (outcome, _) = setup.run(&setup.request(main, LatexEngine::PdfLatex)).await;
        assert_eq!(outcome.status, CompileStatus::Failed, "{}", outcome.log);
        assert!(outcome.log.contains("Undefined control sequence"));
        let errors = outcome.diagnostics.iter();
        seen.extend(
            errors
                .filter(|d| d.severity == Severity::Error)
                .map(|d| (d.path.clone().unwrap_or_default(), d.line.unwrap_or(0))),
        );
    }
    assert_eq!(
        seen,
        [
            (PathBuf::from("main (1).tex"), 4),
            (PathBuf::from("Draft (old)/one.tex"), 2)
        ]
    );
}

/// compile-04: `pdfTeX` and `LuaTeX` break log lines at 79 bytes, not letters.
#[tokio::test]
async fn long_names_with_accents_or_chinese_keep_their_errors() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let names = [
        "第三章-线性变换与矩阵表示的基本性质及其应用.tex",
        "chapitre-deuxième-les-propriétés-générales-des-applications-linéaires-étendues.tex",
    ];
    let mut seen = Vec::new();
    for (i, name) in names.iter().enumerate() {
        std::fs::write(setup.project().join(name), "Text\n\\nosuchcommand\n").unwrap();
        let main = format!("whole{i}.tex");
        let doc = format!(
            "\\documentclass{{article}}\n\\begin{{document}}\n\\input{{{name}}}\n\\end{{document}}\n"
        );
        std::fs::write(setup.project().join(&main), doc).unwrap();
        let (outcome, _) = setup
            .run(&setup.request(&main, LatexEngine::PdfLatex))
            .await;
        let Some(error) = outcome
            .diagnostics
            .iter()
            .find(|d| d.severity == Severity::Error)
        else {
            seen.push((PathBuf::new(), 0, false));
            continue;
        };
        seen.push((
            error.path.clone().unwrap_or_default(),
            error.line.unwrap_or(0),
            error.message.contains("nosuchcommand"),
        ));
    }
    assert_eq!(
        seen,
        [
            (PathBuf::from(names[0]), 2, true),
            (PathBuf::from(names[1]), 2, true)
        ]
    );
}

/// compile-07: every pass prints over 200 kB, so the last pass is past what the log keeps.
#[tokio::test]
async fn a_long_log_still_reports_the_last_pass() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let doc = r"\documentclass{article}
\begin{document}
See \ref{there}.
\newcount\n \loop\ifnum\n<3000 \advance\n by 1 \typeout{A line of a long document's log, number \the\n, padded to be long.}\repeat
See \ref{nowhere}.
\section{There}\label{there}
\end{document}
";
    std::fs::write(setup.project().join("long.tex"), doc).unwrap();
    let (outcome, _) = setup
        .run(&setup.request("long.tex", LatexEngine::PdfLatex))
        .await;
    assert_eq!(outcome.status, CompileStatus::Succeeded);
    let warnings: Vec<&str> = outcome
        .diagnostics
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert!(
        !warnings.iter().any(|w| w.contains("there'")),
        "a warning from an early pass: {warnings:?}"
    );
    assert!(
        warnings.iter().any(|w| w.contains("nowhere")),
        "{warnings:?}"
    );
}

/// compile-07: Tectonic exits with 0 past errors, so the log is all that says so.
#[tokio::test]
async fn a_long_tectonic_log_with_an_error_at_its_end_is_a_failure() {
    let setup = Setup::new();
    if !setup.has("tectonic") {
        return;
    }
    let boxes = "\\noindent\\hbox to 1pt{An overfull box}\n\n".repeat(4000);
    let doc = format!(
        "\\documentclass{{article}}\n\\begin{{document}}\n{boxes}\\nosuchcommand\n\\end{{document}}\n"
    );
    std::fs::write(setup.project().join("long.tex"), doc).unwrap();
    let (outcome, _) = setup
        .run(&setup.request("long.tex", LatexEngine::Tectonic))
        .await;
    assert_eq!(
        outcome.status,
        CompileStatus::Failed,
        "{} bytes of log, no failure",
        outcome.log.len()
    );
}

/// compile-09: without a project cache a compile is a scratch build, which writes nothing in the project.
#[tokio::test]
async fn a_scratch_typst_build_leaves_the_projects_pdf_alone() {
    let setup = Setup::new();
    if setup.toolchain.engines.typst(None).is_none() {
        return;
    }
    let own = setup.project().join("scratch.pdf");
    std::fs::write(setup.project().join("scratch.typ"), "= Scratch\n").unwrap();
    std::fs::write(&own, "the user's own").unwrap();
    let mut request = setup.request("scratch.typ", LatexEngine::Auto);
    request.cache_dir = None;
    let (outcome, _) = setup.run(&request).await;
    assert_eq!(outcome.status, CompileStatus::Succeeded, "{}", outcome.log);
    assert!(outcome.pdf.is_some_and(|pdf| pdf.is_file()));
    assert_eq!(outcome.pdf_copy, None);
    assert_eq!(std::fs::read_to_string(&own).unwrap(), "the user's own");
}

/// compile-08: the kept Typst read the fonts when it started.
#[tokio::test]
async fn a_font_added_to_the_project_is_found_by_the_next_compile() {
    let setup = Setup::new();
    if setup.toolchain.engines.typst(None).is_none() {
        return;
    }
    let fonts = setup.project().join("fonts");
    std::fs::create_dir_all(&fonts).unwrap();
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let add = |name: &str| std::fs::copy(bundled.join(name), fonts.join(name)).unwrap();
    add("source-code-pro-latin-400-normal.ttf");
    std::fs::write(
        setup.project().join("font.typ"),
        "#set text(font: \"Fira Code\")\nHello\n",
    )
    .unwrap();
    let request = setup.request("font.typ", LatexEngine::Auto);
    let (before, _) = setup.run(&request).await;
    if !before.log.contains("unknown font family") {
        eprintln!("skipped: Fira Code is installed on this computer");
        return;
    }
    add("fira-code-latin-400-normal.ttf");
    let (after, _) = setup.run(&request).await;
    spectrum_compile::stop_typst_watch(Some(&setup.project()));
    assert!(!after.log.contains("unknown font family"), "{}", after.log);
}
