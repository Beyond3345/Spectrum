//! Real compiles that keep files between them: a project's kept build files, its .aux store, Biber's record,
//! latexmk's folder, one chapter alone and a document's own recipe, with the engines on this computer. An engine
//! that isn't installed skips its test with a line saying so. (The set-up is `compile.rs`'s, without the bundled
//! engines.)
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::path::{Path, PathBuf};

use spectrum_compile::{
    CancelToken, CompileOutcome, CompileRequest, CompileStatus, EngineManifest, Engines,
    LatexEngine, Toolchain, Trust, compile, external_documents, kept_aux_labels,
};
use spectrum_core::AppPaths;

struct Setup {
    dir: tempfile::TempDir,
    toolchain: Toolchain,
}

impl Setup {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/compile");
        let project = dir.path().join("project");
        std::fs::create_dir_all(project.join("chapters")).unwrap();
        for name in ["main.tex", "refs.bib", "chapters/one.tex"] {
            std::fs::copy(fixtures.join(name), project.join(name)).unwrap();
        }
        let path = std::env::var("PATH").unwrap_or_default();
        let path = if cfg!(windows) {
            path
        } else {
            spectrum_compile::unix_search_path(&path, &std::env::var("HOME").unwrap_or_default())
        };
        let data = dir.path().join("data");
        let paths = AppPaths::new(data.clone(), data.join("logs"), dir.path().into());
        let engines = Engines::new(
            &paths,
            None,
            path.into(),
            &EngineManifest::bundled().unwrap(),
        );
        Self {
            toolchain: Toolchain::new(engines, &data),
            dir,
        }
    }

    fn project(&self) -> PathBuf {
        self.dir.path().join("project")
    }

    /// The project's own folder on this computer.
    fn cache(&self) -> PathBuf {
        self.dir.path().join("cache")
    }

    fn write(&self, name: &str, text: &str) {
        let file = self.project().join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn request(&self, main: &str, engine: LatexEngine) -> CompileRequest {
        let mut request = CompileRequest::new(
            self.project(),
            main.into(),
            self.dir.path().join("build").join(main),
        );
        request.engine = engine;
        request.cache_dir = Some(self.cache());
        request
    }

    fn has(&self, program: &str) -> bool {
        let found = self.toolchain.engines.find(program).is_some();
        if !found {
            eprintln!("skipped: {program} isn't installed on this computer");
        }
        found
    }

    async fn run(&self, request: &CompileRequest) -> CompileOutcome {
        compile(&self.toolchain, request, None, &CancelToken::new()).await
    }
}

fn passes(outcome: &CompileOutcome) -> usize {
    outcome.log.matches("This is pdfTeX").count()
}

fn assert_ok(outcome: &CompileOutcome) {
    assert_eq!(
        outcome.status,
        CompileStatus::Succeeded,
        "{:?}\n{}",
        outcome.error,
        outcome.log
    );
    // the last pass's, as the diagnostics are
    let unresolved: Vec<_> = outcome
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("undefined"))
        .collect();
    assert!(unresolved.is_empty(), "{unresolved:?}\n{}", outcome.log);
}

#[tokio::test]
async fn an_unchanged_document_is_done_in_one_pass_the_second_time() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let request = setup.request("main.tex", LatexEngine::PdfLatex);
    let first = setup.run(&request).await;
    assert_ok(&first);
    assert!(passes(&first) > 1, "{}", first.log);
    let store = setup.cache().join("build-files/main.tex/pdflatex");
    assert!(store.join(".complete").is_file());
    assert!(store.join("chapters/one.aux").is_file());
    assert!(!store.join("main.pdf").exists() && !store.join("main.log").exists());

    let second = setup.run(&request).await;
    assert_ok(&second);
    assert_eq!(passes(&second), 1, "{}", second.log);
    assert_eq!(second.pdf_copy, Some(setup.project().join("main.pdf")));

    // a build with errors isn't read back: the next compile starts from nothing
    let text = std::fs::read_to_string(setup.project().join("main.tex")).unwrap();
    setup.write(
        "main.tex",
        &text.replace(
            "\\section{Introduction}",
            "\\nosuchcommand\\section{Introduction}",
        ),
    );
    let broken = setup.run(&request).await;
    assert_eq!(broken.status, CompileStatus::Failed);
    assert!(broken.pdf.is_some());
    assert!(!store.exists());
    // its .aux is still kept, for other documents
    assert!(setup.cache().join("aux-files/main.tex/main.aux").is_file());
}

#[tokio::test]
async fn a_scratch_build_keeps_nothing_and_leaves_no_pdf_beside_the_source() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let mut request = setup.request("main.tex", LatexEngine::PdfLatex);
    request.cache_dir = None;
    let outcome = setup.run(&request).await;
    assert_ok(&outcome);
    assert!(outcome.pdf.as_ref().unwrap().is_file());
    assert_eq!(outcome.pdf_copy, None);
    assert!(!setup.project().join("main.pdf").exists());
    assert!(!setup.cache().exists());
    assert!(
        !outcome.log.contains("[spectrum warning]"),
        "{}",
        outcome.log
    );
}

#[tokio::test]
async fn recompile_from_scratch_clears_what_every_engine_kept() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let mut request = setup.request("main.tex", LatexEngine::PdfLatex);
    assert_ok(&setup.run(&request).await);
    let kept = setup.cache().join("build-files/main.tex");
    std::fs::create_dir_all(kept.join("xelatex")).unwrap();
    std::fs::write(kept.join("xelatex/main.aux"), "another engine's").unwrap();
    std::fs::write(kept.join("pdflatex/stale.toc"), "stale").unwrap();

    request.fresh = true;
    let fresh = setup.run(&request).await;
    assert_ok(&fresh);
    assert!(passes(&fresh) > 1, "{}", fresh.log);
    assert!(!kept.join("xelatex").exists());
    assert!(!kept.join("pdflatex/stale.toc").exists());
    assert!(kept.join("pdflatex/.complete").is_file());
}

#[tokio::test]
async fn a_kept_file_tex_chokes_on_compiles_again_from_scratch() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    let request = setup.request("main.tex", LatexEngine::PdfLatex);
    assert_ok(&setup.run(&request).await);
    // one cut short, as a crash or an older package version leaves it
    let store = setup.cache().join("build-files/main.tex/pdflatex");
    std::fs::write(
        store.join("main.aux"),
        "\\relax\n\\newlabel{sec:intro}{{1}{",
    )
    .unwrap();
    let outcome = setup.run(&request).await;
    assert_ok(&outcome);
    assert!(
        outcome.log.starts_with(
            "[spectrum note] A file kept from the last compile couldn’t be read, so this compiled again from scratch."
        ),
        "{}",
        outcome.log
    );
}

#[tokio::test]
async fn biber_is_skipped_while_nothing_it_reads_changes() {
    let setup = Setup::new();
    if !setup.has("pdflatex") || !setup.has("biber") {
        return;
    }
    setup.write(
        "cited.tex",
        "\\documentclass{article}\n\\usepackage[backend=biber]{biblatex}\n\\addbibresource{refs.bib}\n\\begin{document}\nSee \\cite{knuth}.\n\\printbibliography\n\\end{document}\n",
    );
    let request = setup.request("cited.tex", LatexEngine::PdfLatex);
    let note = "[spectrum note] The bibliography is unchanged, so Biber wasn’t run.";
    let first = setup.run(&request).await;
    if first.log.contains("biblatex.sty' not found") {
        eprintln!("skipped: biblatex isn't installed on this computer");
        return;
    }
    assert_ok(&first);
    assert!(!first.log.contains(note), "{}", first.log);
    assert!(
        setup
            .cache()
            .join("build-files/cited.tex/pdflatex/cited.bibrun")
            .is_file()
    );

    let second = setup.run(&request).await;
    assert_ok(&second);
    assert!(second.log.contains(note), "{}", second.log);
    assert_eq!(passes(&second), 1, "{}", second.log);

    // a .bib that changed is read again
    let bib = std::fs::read_to_string(setup.project().join("refs.bib")).unwrap();
    setup.write("refs.bib", &bib.replace("1984", "1986"));
    let third = setup.run(&request).await;
    assert_ok(&third);
    assert!(!third.log.contains(note), "{}", third.log);
}

#[tokio::test]
async fn an_external_document_is_compiled_first_and_its_labels_resolve() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    setup.write(
        "notes.tex",
        "\\documentclass{article}\n\\begin{document}\n\\section{Notes}\\label{notes:sec}\nText.\n\\end{document}\n",
    );
    let paper = "\\documentclass{article}\n\\usepackage{xr}\n\\externaldocument{notes}\n\\begin{document}\nSee Section~\\ref{notes:sec}.\n\\end{document}\n";
    setup.write("paper.tex", paper);
    assert_eq!(external_documents(paper), ["notes"]);

    let request = setup.request("paper.tex", LatexEngine::PdfLatex);
    let outcome = setup.run(&request).await;
    assert_ok(&outcome);
    assert_eq!(outcome.linked, [(PathBuf::from("notes.tex"), true)]);
    assert!(
        outcome
            .log
            .starts_with("Compiled notes.tex first for its cross-references.\n"),
        "{}",
        outcome.log
    );
    assert!(setup.project().join("notes.pdf").is_file());
    assert_eq!(
        kept_aux_labels(&setup.cache(), Path::new("notes.tex")),
        [("notes:sec".to_owned(), "1".to_owned())]
    );
    // the other document's .aux is never taken for this one's own
    assert!(!setup.cache().join("aux-files/paper.tex/notes.aux").exists());
    assert!(
        !setup
            .cache()
            .join("build-files/paper.tex/pdflatex/notes.aux")
            .exists()
    );

    // its .aux is newer than its .tex now, so it isn't compiled again
    let again = setup.run(&request).await;
    assert_ok(&again);
    assert_eq!(again.linked, []);

    // a linked document that doesn't compile is said, and the document still does
    setup.write("notes.tex", "\\documentclass{article}\n\\begin{document}\n");
    std::fs::remove_dir_all(setup.cache().join("aux-files/notes.tex")).unwrap();
    let without = setup.run(&request).await;
    assert_eq!(without.linked, [(PathBuf::from("notes.tex"), false)]);
    assert!(
        without.log.starts_with(
            "[spectrum warning] notes.tex didn’t compile, so references to it may show as ??.\n"
        ),
        "{}",
        without.log
    );
    assert!(without.pdf.is_some());
}

#[tokio::test]
async fn only_the_open_chapter_is_typeset_in_one_pass() {
    let setup = Setup::new();
    if !setup.has("pdflatex") {
        return;
    }
    setup.write(
        "thesis.tex",
        "\\documentclass{article}\n\\begin{document}\n\\include{parts/a}\n\\include{parts/b}\n\\end{document}\n",
    );
    setup.write(
        "parts/a.tex",
        "\\section{A}\\label{sec:a}\nSee Section~\\ref{sec:b}.\n",
    );
    setup.write("parts/b.tex", "\\section{B}\\label{sec:b}\nText.\n");
    let mut request = setup.request("thesis.tex", LatexEngine::PdfLatex);
    request.only_file = Some("parts/a.tex".into());

    // no kept files yet: the whole document, and the log says why
    let whole = setup.run(&request).await;
    assert_ok(&whole);
    assert_eq!(whole.only, None);
    assert!(
        whole
            .log
            .contains("[spectrum note] This compiled the whole document")
    );
    assert!(whole.log.contains("(2 pages"), "{}", whole.log);
    let beside = std::fs::read(setup.project().join("thesis.pdf")).unwrap();

    setup.write(
        "parts/a.tex",
        "\\section{A}\\label{sec:a}\\label{sec:new}\nSee Section~\\ref{sec:b}.\n",
    );
    let alone = setup.run(&request).await;
    assert_ok(&alone);
    assert_eq!(alone.only.as_deref(), Some("parts/a"));
    assert!(
        alone
            .log
            .contains("[spectrum note] Only parts/a was typeset, in one pass")
    );
    assert_eq!(passes(&alone), 1, "{}", alone.log);
    assert!(alone.log.contains("(1 page"), "{}", alone.log);
    // shown, never written over the document's PDF
    assert!(alone.pdf.as_ref().unwrap().is_file());
    assert_eq!(alone.pdf_copy, None);
    assert_eq!(
        std::fs::read(setup.project().join("thesis.pdf")).unwrap(),
        beside
    );
    // only the chapter's own .aux is kept back
    let store = setup.cache().join("build-files/thesis.tex/pdflatex");
    assert!(
        std::fs::read_to_string(store.join("parts/a.aux"))
            .unwrap()
            .contains("sec:new")
    );
    assert!(
        std::fs::read_to_string(store.join("thesis.aux"))
            .unwrap()
            .contains("parts/b.aux")
    );

    // a file that is no chapter of the document compiles it in full
    request.only_file = Some("refs.bib".into());
    let other = setup.run(&request).await;
    assert_eq!(other.only, None);
    assert!(other.log.contains("(2 pages"), "{}", other.log);
}

const RECIPE: &str = "% !TEX recipe = pdflatex; makeindex %DOC%.idx; pdflatex\n\\documentclass{article}\n\\usepackage{makeidx}\n\\makeindex\n\\begin{document}\nA word\\index{word}.\n\\printindex\n\\end{document}\n";

#[tokio::test]
async fn a_trusted_project_s_recipe_takes_the_place_of_the_passes() {
    let setup = Setup::new();
    if !setup.has("pdflatex") || !setup.has("makeindex") {
        return;
    }
    setup.write("indexed.tex", RECIPE);
    let mut request = setup.request("indexed.tex", LatexEngine::PdfLatex);
    request.trust = Trust::Trusted;
    let outcome = setup.run(&request).await;
    assert_ok(&outcome);
    for step in ["pdflatex", "makeindex indexed.idx"] {
        assert!(
            outcome
                .log
                .contains(&format!("[spectrum note] Recipe: {step}\n")),
            "{}",
            outcome.log
        );
    }
    assert_eq!(passes(&outcome), 2, "{}", outcome.log);
    // a recipe's build keeps no files of its own for the next compile
    assert!(
        !setup
            .cache()
            .join("build-files/indexed.tex/pdflatex")
            .exists()
    );

    // a draft is one pass of Spectrum's own, and the log says the recipe didn't apply
    request.draft = true;
    let draft = setup.run(&request).await;
    assert!(
        draft
            .log
            .contains("ran without the document’s “% !TEX recipe”")
    );
    assert!(!draft.log.contains("Recipe:"), "{}", draft.log);
}

/// On a Mac the sandbox confines every step, so a project that isn't trusted still gets a recipe of TeX's own
/// programs, but no other program.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn a_confined_compile_runs_a_recipe_of_tex_s_own_programs() {
    let setup = Setup::new();
    if !setup.has("pdflatex") || !setup.has("makeindex") {
        return;
    }
    setup.write("indexed.tex", RECIPE);
    let request = setup.request("indexed.tex", LatexEngine::PdfLatex);
    let outcome = setup.run(&request).await;
    assert_ok(&outcome);
    assert!(
        outcome
            .log
            .contains("[spectrum note] Recipe: makeindex indexed.idx\n"),
        "{}",
        outcome.log
    );
    assert_eq!(passes(&outcome), 2, "{}", outcome.log);

    setup.write(
        "indexed.tex",
        &RECIPE.replace("makeindex %DOC%.idx", "sh -c true"),
    );
    let refused = setup.run(&request).await;
    assert!(
        refused
            .log
            .contains("runs “sh”, which Spectrum runs only for a trusted project."),
        "{}",
        refused.log
    );
    assert!(!refused.log.contains("Recipe:"), "{}", refused.log);
}

#[tokio::test]
async fn an_untrusted_project_s_recipe_is_refused_where_compiles_aren_t_confined() {
    let mut setup = Setup::new();
    if !setup.has("pdflatex") || !setup.has("makeindex") {
        return;
    }
    // as on Windows: no sandbox around the compile
    #[cfg(target_os = "macos")]
    {
        setup.toolchain.sandbox = None;
    }
    let _ = &mut setup;
    setup.write(
        "indexed.tex",
        &format!("% !TEX options = -8bit -shell-escape\n{RECIPE}"),
    );
    let outcome = setup
        .run(&setup.request("indexed.tex", LatexEngine::PdfLatex))
        .await;
    assert_ok(&outcome);
    assert!(
        outcome.log.contains("[spectrum warning] The “% !TEX options” line asks for “-shell-escape”, which only a trusted project gets, so it was left out."),
        "{}",
        outcome.log
    );
    assert!(
        outcome.log.contains("This document’s build recipe runs only in a trusted project on this computer, whose compiles aren’t confined."),
        "{}",
        outcome.log
    );
    assert!(
        outcome
            .log
            .contains("This compile used Spectrum’s own passes instead.")
    );
    assert!(!outcome.log.contains("Recipe:"), "{}", outcome.log);
    // Spectrum's own passes ran makeindex, with the document's safe option in every pass
    assert!(
        setup
            .cache()
            .join("build-files/indexed.tex/pdflatex/indexed.ind")
            .is_file()
    );
}

#[tokio::test]
async fn latexmk_builds_in_a_folder_it_keeps() {
    let setup = Setup::new();
    if !setup.has("latexmk") || !setup.has("pdflatex") {
        return;
    }
    let request = setup.request("main.tex", LatexEngine::Latexmk);
    let first = setup.run(&request).await;
    assert_ok(&first);
    let folder = setup.cache().join("build-files/main.tex/latexmk");
    assert!(folder.join(".complete").is_file());
    assert!(folder.join("main.fdb_latexmk").is_file());
    // the PDF and SyncTeX are handed over to the compile's own build folder
    assert!(first.pdf.as_ref().unwrap().starts_with(&request.out_dir));
    assert!(
        first
            .synctex
            .as_ref()
            .unwrap()
            .starts_with(&request.out_dir)
    );
    assert_eq!(first.pdf_copy, Some(setup.project().join("main.pdf")));

    let second = setup.run(&request).await;
    assert_ok(&second);
    assert!(
        second.log.contains(
            "[spectrum note] Nothing this document reads has changed, so latexmk ran no pass."
        ),
        "{}",
        second.log
    );
    assert!(second.pdf.as_ref().unwrap().is_file());

    // a build with errors is never built on: the folder goes back to the last good one
    let good = std::fs::read(folder.join("main.aux")).unwrap();
    let text = std::fs::read_to_string(setup.project().join("main.tex")).unwrap();
    setup.write(
        "main.tex",
        &text.replace(
            "\\section{Introduction}",
            "\\nosuchcommand\\section{More}\\label{sec:more}",
        ),
    );
    let broken = setup.run(&request).await;
    assert_eq!(broken.status, CompileStatus::Failed);
    assert_eq!(std::fs::read(folder.join("main.aux")).unwrap(), good);
    assert!(
        !setup
            .cache()
            .join("build-files/main.tex/latexmk.last")
            .exists()
    );
}
