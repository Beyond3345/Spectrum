//! Documents that cross-reference each other (2.8's `compileWithLinks` and `staleLinks`), and the one chapter of
//! Only the open chapter (`includedAs`).

use spectrum_core::notice_fill;
use spectrum_core::notices::compile::Key as K;
use std::path::{Path, PathBuf};

use super::super::command::without_comments;
use super::super::files::{self, MainFile};
use super::super::{CompileOutcome, CompileRequest, Job, LatexEngine};
use super::kept::aux_store;
use super::{compile_document, read_text};
use crate::paths::{canonical, resolve};

/// The documents a LaTeX document reads labels from, by the names it writes: `\externaldocument` and
/// `\externalcitedocument` (xr, xr-hyper) and `\zexternaldocument` (zref-xr), with an optional `*` and
/// `[options]`. Comments don't count. xr adds `.aux` to the name, so the document is the name plus `.tex`.
pub fn external_documents(tex: &str) -> Vec<String> {
    crate::regex(
        r"\\(?:z?externaldocument|externalcitedocument)\*?\s*(?:\[[^\]]*\]\s*)*\{([^}]+)\}",
    )
    .captures_iter(&without_comments(tex))
    .map(|c| c[1].trim().to_owned())
    .collect()
}

/// The project's .tex files `main` `\externaldocument`s whose kept .aux is missing or older than the .tex.
fn stale_links(root: &Path, main: &MainFile, cache: &Path) -> Vec<MainFile> {
    let own = canonical(&main.abs);
    let mut stale: Vec<MainFile> = Vec::new();
    for name in external_documents(&read_text(&main.abs)) {
        let file = if name.to_lowercase().ends_with(".tex") {
            name
        } else {
            format!("{name}.tex")
        };
        // by the name on disk ({Notes} finds notes.tex on macOS), so it's the same document (and store) as the
        // file
        let Some(target) = files::project_file(root, &resolve(main.dir(), Path::new(&file))) else {
            continue;
        };
        // a leading '-' would be read as an engine option
        if canonical(&target.abs) == own
            || stale.iter().any(|s| s.rel == target.rel)
            || files::starts_with_dash(&target.abs)
        {
            continue;
        }
        let time = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
        // ponytail: only the target's own .tex time counts, so edits only in its \input files don't make it
        // stale; compare its inputs too if that bites
        let aux = time(&aux_store(cache, &target.rel).join(format!("{}.aux", target.base())));
        if aux.is_none_or(|aux| time(&target.abs).is_some_and(|source| source > aux)) {
            stale.push(target);
        }
    }
    stale
}

/// Compiles a document after the documents it cross-references, when their .aux is missing or old. One level
/// only, so two documents that reference each other don't loop. A scratch build keeps no .aux and compiles the
/// document alone.
pub(in crate::runner) async fn compile_with_links(
    job: &mut Job<'_>,
    engine: LatexEngine,
    main: &MainFile,
) -> CompileOutcome {
    let request = job.request;
    let targets = request
        .cache_dir
        .as_deref()
        .map(|cache| stale_links(&request.project_root, main, cache))
        .unwrap_or_default();
    let mut linked = Vec::new();
    let mut notes = Vec::new();
    for target in targets {
        if job.cancel.is_cancelled() {
            break;
        }
        // in a build folder of its own, which goes afterwards. From scratch is for the document asked for, as
        // its copy is
        let out_dir = files::sibling(&request.out_dir, "-linked");
        let linked_request = CompileRequest {
            main_file: PathBuf::from(&target.rel),
            out_dir: out_dir.clone(),
            fresh: false,
            source_copy: None,
            ..request.clone()
        };
        let mut first = Job {
            tools: job.tools,
            request: &linked_request,
            sink: std::mem::take(&mut job.sink),
            cancel: job.cancel,
        };
        let ok = compile_document(&mut first, engine, &target, None)
            .await
            .pdf
            .is_some();
        job.sink = first.sink;
        // its output was shown as it came; the log kept is the document's own
        job.sink.log.clear();
        for dir in [files::sibling(&out_dir, "-tmp"), out_dir] {
            let _ = std::fs::remove_dir_all(dir);
        }
        notes.push(if ok {
            notice_fill(K::LinkedFirst, &[("file", &target.rel)])
        } else {
            format!(
                "[spectrum warning] {}",
                notice_fill(K::LinkedFailed, &[("file", &target.rel)])
            )
        });
        linked.push((PathBuf::from(&target.rel), ok));
    }
    let mut outcome = compile_document(job, engine, main, None).await;
    if !linked.is_empty() {
        outcome.log = format!("{}\n{}", notes.join("\n"), outcome.log);
        outcome.linked = linked;
    }
    outcome
}

/// Only the open chapter: `\includeonly` for the chapter the editor has open (`only_file`), where the document
/// `\include`s it and its kept files hold the other chapters' numbers from a compile without errors (`kept`). One
/// pass, no bibliography or index run, and the PDF beside the source stays the last full compile's (a chapter
/// alone is not the document). Anything else compiles in full, and the log says so: another engine's passes, a
/// recipe, from scratch, no kept files yet, a file that is no chapter of this document. `input` is the file as
/// the engine is given it.
pub(super) fn only_chapter(
    job: &mut Job<'_>,
    tex: &str,
    main_dir: &Path,
    input: &str,
    kept: bool,
) -> Option<String> {
    let file = resolve(&job.request.project_root, job.request.only_file.as_ref()?);
    let plain = !input.contains(['\\', '{', '}', '%', '#', '&', '~', '^', '$']);
    let only = (kept && plain)
        .then(|| included_as(tex, main_dir, &file))
        .flatten();
    match &only {
        Some(only) => job.note(&format!("[spectrum note] Only {only} was typeset, in one pass, with the other chapters’ numbers as the last full compile left them. The PDF beside the source is still that compile’s, and a citation or index entry added since waits for the next full compile (biblatex asking for Biber again here means only that).")),
        None => job.note("[spectrum note] This compiled the whole document: Only the open chapter needs the open file to be one the document \\include’s, and the numbers a full compile keeps."),
    }
    only
}

/// The name `tex` (the main file's text) `\include`s the file `abs` by, as written (`\includeonly` takes the
/// same), or `None`: not one of its `\include`s, or a name TeX would read as more than a name.
pub(super) fn included_as(tex: &str, main_dir: &Path, abs: &Path) -> Option<String> {
    let tex = without_comments(tex);
    for c in crate::regex(r"\\include\s*\{([^}]+)\}").captures_iter(&tex) {
        let name = &c[1];
        let trimmed = name.trim();
        let file = if trimmed.to_lowercase().ends_with(".tex") {
            trimmed.to_owned()
        } else {
            format!("{trimmed}.tex")
        };
        if resolve(main_dir, Path::new(&file)) == abs {
            let odd = name.contains(['\\', '{', '}', '%', '#', '&', '~', '^', '$', ','])
                || name.contains(char::is_whitespace);
            return (!odd).then(|| name.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_documents_are_named_as_written() {
        let tex = "\\usepackage{xr-hyper}\n\\externaldocument{notes}\n% \\externaldocument{commented}\n\\externaldocument[N-]{ chapters/other }\n\\externaldocument*[A-][nocite]{a.tex}\n\\zexternaldocument*{z}\n\\externalcitedocument {cited}\n100\\% \\externaldocument{kept}\n";
        assert_eq!(
            external_documents(tex),
            ["notes", "chapters/other", "a.tex", "z", "cited", "kept"]
        );
        assert_eq!(
            external_documents("\\documentclass{article}"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_included_chapter_is_named_as_the_document_writes_it() {
        let dir = Path::new("/p/thesis");
        let tex = "\\include{chapters/one}\n\\include {chapters/two.tex}\n% \\include{chapters/three}\n\\include{ch 4}\n\\includegraphics{chapters/five}\n\\includeonly{chapters/six}\n\\input{chapters/seven}";
        let at = |rel: &str| included_as(tex, dir, &dir.join(rel));
        assert_eq!(at("chapters/one.tex").as_deref(), Some("chapters/one"));
        assert_eq!(at("chapters/two.tex").as_deref(), Some("chapters/two.tex"));
        // commented out, a name with a space, and what isn't an \include
        assert_eq!(at("chapters/three.tex"), None);
        assert_eq!(at("ch 4.tex"), None);
        assert_eq!(at("chapters/five.tex"), None);
        assert_eq!(at("chapters/six.tex"), None);
        assert_eq!(at("chapters/seven.tex"), None);
        // the main file itself, or a file elsewhere
        assert_eq!(at("main.tex"), None);
        assert_eq!(
            included_as(
                "\\include{../shared/intro}",
                dir,
                Path::new("/p/shared/intro.tex")
            )
            .as_deref(),
            Some("../shared/intro")
        );
    }

    #[test]
    fn linked_documents_are_stale_without_a_newer_kept_aux() {
        let dir = tempfile::tempdir().unwrap();
        let (root, cache) = (dir.path().join("project"), dir.path().join("cache"));
        std::fs::create_dir_all(root.join("chapters")).unwrap();
        std::fs::write(
            root.join("main.tex"),
            "\\externaldocument{notes}\\externaldocument{notes.tex}\\externaldocument{main}\\externaldocument{chapters/done}\\externaldocument{gone}\\externaldocument{../outside}\\externaldocument{-x}",
        )
        .unwrap();
        for name in ["notes.tex", "chapters/done.tex", "-x.tex"] {
            std::fs::write(root.join(name), "x").unwrap();
        }
        std::fs::write(dir.path().join("outside.tex"), "x").unwrap();
        let done = aux_store(&cache, "chapters/done.tex");
        std::fs::create_dir_all(&done).unwrap();
        std::fs::write(done.join("done.aux"), "").unwrap();
        std::fs::File::options()
            .write(true)
            .open(done.join("done.aux"))
            .unwrap()
            .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
            .unwrap();
        let main = files::main_file(&root, Path::new("main.tex")).unwrap();
        let stale: Vec<String> = stale_links(&root, &main, &cache)
            .into_iter()
            .map(|t| t.rel)
            .collect();
        assert_eq!(stale, ["notes.tex"]);

        // edited since its .aux was kept
        std::fs::File::options()
            .write(true)
            .open(root.join("chapters/done.tex"))
            .unwrap()
            .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(120))
            .unwrap();
        assert_eq!(stale_links(&root, &main, &cache).len(), 2);
    }
}
