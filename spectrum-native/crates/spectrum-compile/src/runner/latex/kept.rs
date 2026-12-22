//! What a compile keeps for the document's next one, in this computer's own folder for the project (2.8's
//! `keptStore`, `auxStore`, `copyKept`, `keepBuild`, `keepAux`): its build files per engine, as TeX reads them
//! back, so a document whose labels, headings, citations and index haven't changed is done in one pass; and its
//! last good `.aux`, for other documents' `\externaldocument`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::super::command::slashed;
use super::super::files::MainFile;
use super::super::{CompileOutcome, CompileRequest, Job, LatexEngine};
use super::latexmk::Held;
use super::{FromMarkdown, read_text};

/// What Biber read to make the kept .bbl (`biber_reads`), kept beside it as `<main>.bibrun`; never one of the
/// files a pass is taken to have changed.
pub(super) const BIB_RECORD: &str = ".bibrun";
/// Written last, so a store a crash left half copied isn't read.
pub(super) const KEPT_MARKER: &str = ".complete";

/// `base/rel`, `rel` written with `/` (a document's path in the project).
pub(super) fn under(base: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .filter(|part| !part.is_empty())
        .fold(base.to_path_buf(), |path, part| path.join(part))
}

/// Each document's .aux from its last good compile (`<cache>/aux-files/chapters/thesis.tex/thesis.aux`), for
/// other documents' `\externaldocument` to read. Not `aux`: AUX is a device name on Windows, which Explorer and
/// `OneDrive` can't handle as a folder.
pub(super) fn aux_store(cache: &Path, doc: &str) -> PathBuf {
    under(&cache.join("aux-files"), doc)
}

/// Everything kept of a document's builds, whatever the engine (what Recompile from scratch clears).
pub(super) fn doc_store(cache: &Path, doc: &str) -> PathBuf {
    under(&cache.join("build-files"), doc)
}

/// A document's kept build files for one engine.
pub(super) fn kept_store(cache: &Path, doc: &str, engine: &str) -> PathBuf {
    doc_store(cache, doc).join(engine)
}

/// Every file the build wrote but the PDF, `SyncTeX` and the logs, as packages keep lists of their own (listings'
/// .lol, algorithm's .loa, the acronyms' .acn); Biber's log has the time in it, so every compile would look
/// changed.
fn kept_file(rel: &str) -> bool {
    let lower = rel.to_lowercase();
    ![".pdf", ".log", ".blg", ".ilg", ".glg", ".synctex.gz"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// The files under `dir`, each from it, with `/`. Only regular files: a compile confined to its folders can't
/// read a private file, but it can leave a link to one, which a copy made here, unconfined, would read.
pub(super) fn files_in(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, rel: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let rel = rel.join(entry.file_name());
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => walk(&entry.path(), &rel, out),
                Ok(kind) if kind.is_file() => out.push(slashed(&rel)),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, Path::new(""), &mut out);
    out.sort();
    out
}

/// The files a pass may change that TeX reads back, with their bytes, to tell whether another pass is due.
pub(super) fn kept_files(out_dir: &Path) -> BTreeMap<String, Vec<u8>> {
    files_in(out_dir)
        .into_iter()
        .filter(|rel| kept_file(rel) && !rel.ends_with(BIB_RECORD))
        .filter_map(|rel| {
            let bytes = std::fs::read(under(out_dir, &rel)).ok()?;
            Some((rel, bytes))
        })
        .collect()
}

/// The .aux with the `\include`d chapters' .aux files it `\@input`s.
pub(super) fn aux_with_inputs(out_dir: &Path, rel: &str) -> String {
    fn visit(out_dir: &Path, rel: &str, seen: &mut Vec<String>, text: &mut String) {
        if seen.iter().any(|s| s == rel) || rel.split(['/', '\\']).any(|p| p == "..") {
            return;
        }
        seen.push(rel.to_owned());
        let own = read_text(&out_dir.join(rel));
        text.push_str(&own);
        for c in crate::regex(r"\\@input\{([^}]+)\}").captures_iter(&own) {
            visit(out_dir, &c[1], seen, text);
        }
    }
    let mut text = String::new();
    visit(out_dir, rel, &mut Vec::new(), &mut text);
    text
}

/// What filecontents wrote, as the last pass's log names it: kept, TeX would find it before the source's new
/// text, and before a project file of the same name ("Writing file `./data.dat'", "File `data.dat' already
/// exists on the system").
pub(super) fn filecontents(log: &str) -> Vec<String> {
    crate::regex(
        r"(?:Writing(?: or overwriting)? file|File) `(?:\./)?([^']+)'(?:\.| already exists)",
    )
    .captures_iter(log)
    .map(|c| c[1].to_owned())
    .collect()
}

/// An error in one of the kept files `names`: one that names it (with -file-line-error, at its path in the
/// output folder, a drive letter's colon and all, or in quotes, as biblatex's "File 'main.bbl' not created by
/// biblatex"), or a file cut short ending in the middle of an argument just after TeX opened it, which TeX puts
/// down to the main file ("./main.tex:1: File ended while scanning use of \@newl@bel" after "(./main.aux)"). An
/// ordinary error just after hyperref opens main.out isn't one.
pub(super) fn kept_file_failed(log: &str, names: &[String]) -> bool {
    let log = log.replace('\\', "/");
    let lines: Vec<&str> = log.split('\n').collect();
    let at = |line: &str| {
        names
            .iter()
            .any(|rel| line.contains(&format!("/{rel}:")) || line.contains(&format!("'{rel}'")))
    };
    let located = crate::regex(r":\d+: ");
    lines.iter().enumerate().any(|(i, line)| {
        (located.is_match(line) && at(line))
            || (line.contains("File ended while scanning")
                && lines[i.saturating_sub(3)..=i]
                    .iter()
                    .any(|l| names.iter().any(|rel| l.contains(rel.as_str()))))
    })
}

/// Copies the document's kept build files into the build folder: their names, or `None` when there are none from
/// a compile that succeeded.
pub(super) fn copy_kept(store: &Path, out_dir: &Path) -> Option<Vec<String>> {
    if !store.join(KEPT_MARKER).exists() {
        return None;
    }
    let mut names = Vec::new();
    for rel in files_in(store) {
        if rel == KEPT_MARKER {
            continue;
        }
        let to = under(out_dir, &rel);
        if let Some(parent) = to.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // the compile still goes ahead, from what was copied
        if std::fs::copy(under(store, &rel), &to).is_err() {
            break;
        }
        names.push(rel);
    }
    Some(names)
}

/// Other documents' kept .aux files in the build folder: where each copy went, and its time then.
pub(super) type Others = BTreeMap<String, Option<SystemTime>>;

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// A copy of another document's .aux that TeX hasn't written over (one it wrote over is this document's own).
fn untouched(others: &Others, out_dir: &Path, rel: &str) -> bool {
    others
        .get(rel)
        .is_some_and(|then| *then == modified(&under(out_dir, rel)))
}

/// Other documents' kept .aux go into the build folder, where TeX looks first, for `\externaldocument` to find.
/// The document's own came from its kept files, if any. ponytail: a document in a parent folder
/// (`\externaldocument{../notes}`) isn't reached; a per-run TEXINPUTS folder would reach it.
pub(super) fn copy_other_aux(
    cache: &Path,
    root: &Path,
    main_dir: &Path,
    doc: &str,
    project_files: &[PathBuf],
    out_dir: &Path,
) -> Others {
    let mut others = Others::new();
    for file in project_files {
        let item = slashed(file);
        if !item.to_lowercase().ends_with(".tex") || item == doc {
            continue;
        }
        let folder = root.join(file.parent().unwrap_or(Path::new("")));
        let Some(at) = crate::paths::relative_under(main_dir, &folder) else {
            continue;
        };
        let auxes = aux_store(cache, &item);
        let own_name = format!(
            "{}.aux",
            file.file_stem().unwrap_or_default().to_string_lossy()
        );
        for aux in files_in(&auxes) {
            // as keep_aux lists it
            let rel = slashed(&at.join(&aux));
            let dest = under(out_dir, &rel);
            // two documents can leave an .aux of the same name (one's \include'd chapter, another's own): its
            // own wins
            if aux != own_name && dest.exists() {
                continue;
            }
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::copy(under(&auxes, &aux), &dest).is_ok() {
                others.insert(rel, modified(&dest));
            }
        }
    }
    others
}

/// Replaces the document's kept build files with this build's own (not other documents' copies, nor what
/// filecontents wrote), the marker last. ponytail: two compiles of one document finishing at once can mix their
/// files; the next compile's reruns, or its second go from scratch, put that right.
pub(super) fn keep_build(out_dir: &Path, store: &Path, others: &Others, log: &str) {
    let written = filecontents(log);
    let _ = std::fs::remove_dir_all(store);
    if std::fs::create_dir_all(store).is_err() {
        return;
    }
    for rel in files_in(out_dir) {
        if !kept_file(&rel) || written.contains(&rel) || untouched(others, out_dir, &rel) {
            continue;
        }
        let to = under(store, &rel);
        if let Some(parent) = to.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // without its marker a store half copied is never read
        if std::fs::copy(under(out_dir, &rel), &to).is_err() {
            return;
        }
    }
    let _ = std::fs::write(store.join(KEPT_MARKER), "");
}

/// Replaces the document's kept .aux with this build's, `\include`d chapters' too, but not other documents'.
pub(super) fn keep_aux(out_dir: &Path, store: &Path, others: &Others) {
    let _ = std::fs::remove_dir_all(store);
    for rel in files_in(out_dir) {
        if !rel.to_lowercase().ends_with(".aux") || untouched(others, out_dir, &rel) {
            continue;
        }
        let to = under(store, &rel);
        if let Some(parent) = to.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::copy(under(out_dir, &rel), &to);
    }
}

/// What one build reads back and keeps: nothing for a scratch build (no cache folder), the engine's kept build
/// files for pdfLaTeX, `XeLaTeX` and `LuaLaTeX` running Spectrum's own passes, latexmk's own folder, and for every
/// engine the .aux files other documents read. ponytail: Tectonic chooses its own passes from nothing.
pub(super) struct Keeping<'a> {
    cache: Option<&'a Path>,
    doc: &'a str,
    /// The engine's kept build files, for Spectrum's own passes only.
    store: Option<PathBuf>,
    held: Option<Held>,
    stamp: String,
    names: Option<Vec<String>>,
    others: Others,
}

impl<'a> Keeping<'a> {
    /// Before the first pass: the document's kept build files go into the emptied build folder (latexmk's folder
    /// is made ready instead). Recompile from scratch first clears what any engine kept of the document (a file
    /// a virus scanner still holds is left: none of it is copied in, and the next keep clears it again).
    pub(super) fn open(
        request: &'a CompileRequest,
        doc: &'a str,
        engine: LatexEngine,
        multi_pass: bool,
        mut held: Option<Held>,
        stamp: String,
        out_dir: &Path,
    ) -> Self {
        let cache = request.cache_dir.as_deref();
        if let Some(cache) = cache.filter(|_| request.fresh) {
            let _ = std::fs::remove_dir_all(doc_store(cache, doc));
        }
        let store = cache
            .filter(|_| multi_pass)
            .map(|cache| kept_store(cache, doc, engine.name()));
        let names = match (&mut held, &store) {
            (Some(held), _) => held.open(&stamp),
            (None, Some(store)) if !request.fresh => copy_kept(store, out_dir),
            _ => None,
        };
        Self {
            cache,
            doc,
            store,
            held,
            stamp,
            names,
            others: Others::new(),
        }
    }

    /// The build started from files a compile without errors kept (the other chapters' numbers among them).
    pub(super) fn has_kept(&self) -> bool {
        self.names.is_some()
    }

    pub(super) fn in_latexmk_folder(&self) -> bool {
        self.held.is_some()
    }

    /// Other documents' kept .aux, after the document's own so one of the same name doesn't take its place.
    pub(super) fn bring_others(
        &mut self,
        root: &Path,
        main_dir: &Path,
        project_files: &[PathBuf],
        out_dir: &Path,
    ) {
        let Some(cache) = self.cache else {
            return;
        };
        self.others = copy_other_aux(cache, root, main_dir, self.doc, project_files, out_dir);
        if let Some(held) = &self.held {
            held.note_copies(&self.others);
        }
    }

    /// A pass's error is in one of the files the build started from.
    pub(super) fn failed(&self, pass_log: &str) -> bool {
        self.names
            .as_ref()
            .is_some_and(|names| kept_file_failed(pass_log, names))
    }

    /// No PDF came out: a store Windows still holds is only reused, and a kept file TeX can't read compiles
    /// again from scratch, so the store goes.
    pub(super) fn forget(&self) {
        if let Some(store) = &self.store {
            let _ = std::fs::remove_dir_all(store);
        }
    }

    /// latexmk's PDF and `SyncTeX`, into the compile's own build folder.
    pub(super) fn hand_over(&self, run_dir: &Path, base: &str) {
        if let Some(held) = &self.held {
            held.hand_over(run_dir, base);
        }
    }

    /// After a build that made a PDF. Only a build without errors (`ok`) is read back; after one with errors the
    /// next compile starts from nothing. A draft leaves the last full compile's: its .idx kept beside the old
    /// .ind would keep makeindex from running again. A chapter alone (`only`) leaves the kept files as the last
    /// full compile made them, but for the chapter's own .aux (a label added in it is there for the next
    /// compile): the main .aux of such a pass would carry on what it was missing, as biblatex notes there that
    /// it asked for Biber, and asks again in every later pass until the .bbl changes, which the right .bbl never
    /// does.
    pub(super) fn keep(
        &mut self,
        out_dir: &Path,
        only: Option<&str>,
        ok: bool,
        draft: bool,
        pass_log: &str,
    ) {
        let Some(cache) = self.cache else {
            return;
        };
        if let Some(only) = only {
            if let Some(store) = self.store.as_ref().filter(|_| ok && !only.contains("..")) {
                let aux = format!("{only}.aux");
                let _ = std::fs::copy(under(out_dir, &aux), under(store, &aux));
            }
        } else {
            if let Some(store) = self.store.as_ref().filter(|_| !draft) {
                if ok {
                    keep_build(out_dir, store, &self.others, pass_log);
                } else {
                    let _ = std::fs::remove_dir_all(store);
                }
            }
            keep_aux(out_dir, &aux_store(cache, self.doc), &self.others);
        }
        if let Some(held) = self.held.as_mut().filter(|_| ok) {
            held.keep(&self.stamp, pass_log);
        }
    }
}

/// The labels of a document's last good compile, each with its printed number (`\newlabel{sec:x}{{1.2}{3}…}`),
/// read from its kept .aux and its `\include`d chapters': what `\ref{notes:` completes from in a document that
/// `\externaldocument`s it. `cache_dir` is the project's (`CompileRequest::cache_dir`), `doc_rel` the document
/// from the project's folder.
pub fn kept_aux_labels(cache_dir: &Path, doc_rel: &Path) -> Vec<(String, String)> {
    let store = aux_store(cache_dir, &slashed(doc_rel));
    let base = doc_rel.file_stem().unwrap_or_default().to_string_lossy();
    let aux = aux_with_inputs(&store, &format!("{base}.aux"));
    crate::regex(r"\\newlabel\{([^{}]+)\}\{\{((?:[^{}]|\{[^{}]*\})*)\}")
        .captures_iter(&aux)
        // cleveref's and biblatex's own
        .filter(|c| !c[1].contains('@'))
        .map(|c| (c[1].to_owned(), c[2].to_owned()))
        .collect()
}

/// A kept file TeX choked on (one from an older package version, say) never locks the document out: the compile
/// goes again once from scratch, and its log says so.
pub(super) async fn again_from_scratch(
    job: &mut Job<'_>,
    engine: LatexEngine,
    main: &MainFile,
    markdown: FromMarkdown<'_>,
) -> CompileOutcome {
    let request = CompileRequest {
        fresh: true,
        ..job.request.clone()
    };
    job.sink.log.clear();
    job.note(
        "[spectrum note] A file kept from the last compile couldn’t be read, so this compiled again from scratch.\n",
    );
    let mut again = Job {
        tools: job.tools,
        request: &request,
        sink: std::mem::take(&mut job.sink),
        cancel: job.cancel,
    };
    let outcome = Box::pin(super::build_with(&mut again, engine, main, markdown)).await;
    job.sink = again.sink;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_files_skip_outputs_and_aux_inputs_are_followed() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path();
        std::fs::create_dir_all(out.join("chapters")).unwrap();
        std::fs::write(
            out.join("main.aux"),
            "\\@input{chapters/one.aux}\n\\citation{a}\n",
        )
        .unwrap();
        std::fs::write(
            out.join("chapters/one.aux"),
            "\\citation{b}\n\\@input{main.aux}",
        )
        .unwrap();
        for skipped in [
            "main.pdf",
            "main.log",
            "main.synctex.gz",
            "main.blg",
            "main.bibrun",
        ] {
            std::fs::write(out.join(skipped), "x").unwrap();
        }
        let kept: Vec<_> = kept_files(out).into_keys().collect();
        assert_eq!(kept, ["chapters/one.aux", "main.aux"]);
        let aux = aux_with_inputs(out, "main.aux");
        assert!(aux.contains("\\citation{a}") && aux.contains("\\citation{b}"));
    }

    #[test]
    fn an_error_in_a_kept_file_is_told_from_an_ordinary_one() {
        let names = ["main.aux".to_owned(), "main.bbl".to_owned()];
        // at its path in the output folder, a drive letter's colon and all
        assert!(kept_file_failed(
            "C:\\Users\\a\\build\\main.aux:3: Undefined control sequence.",
            &names
        ));
        assert!(kept_file_failed(
            "/b/out/main.bbl:12: Missing } inserted.",
            &names
        ));
        // biblatex's, in quotes
        assert!(kept_file_failed(
            "./main.tex:12: Package biblatex Error: File 'main.bbl' not created by biblatex.",
            &names
        ));
        // cut short just after TeX opened it, put down to the main file
        assert!(kept_file_failed(
            "(./main.aux)\n\n./main.tex:1: File ended while scanning use of \\@newl@bel.",
            &names
        ));
        // an ordinary error, even just after hyperref opens main.out
        assert!(!kept_file_failed(
            "(/b/out/main.out) (/b/out/main.out)\n./main.tex:9: Undefined control sequence.",
            &["main.out".to_owned()]
        ));
        assert!(!kept_file_failed(
            "./main.tex:4: Undefined control sequence.",
            &names
        ));
        assert!(!kept_file_failed(
            "/b/out/main.aux:3: Undefined control sequence.",
            &[]
        ));
    }

    #[test]
    fn filecontents_files_are_named_by_the_log() {
        let log = "LaTeX Warning: Writing file `./data.dat'.\nLaTeX Warning: Writing or overwriting file `./a/b.csv'.\nLaTeX Warning: File `old.dat' already exists on the system.\nFile `x.png' not found.";
        assert_eq!(filecontents(log), ["data.dat", "a/b.csv", "old.dat"]);
    }

    #[test]
    fn a_store_is_read_only_with_its_marker_and_keeps_no_copies_or_filecontents() {
        let dir = tempfile::tempdir().unwrap();
        let (out, store) = (dir.path().join("out"), dir.path().join("store"));
        std::fs::create_dir_all(out.join("chapters")).unwrap();
        for (name, text) in [
            ("main.aux", "own"),
            ("main.toc", "toc"),
            ("main.pdf", "pdf"),
            ("main.log", "log"),
            ("main.bibrun", "record"),
            ("data.dat", "written"),
            ("notes.aux", "another document's"),
            ("chapters/one.aux", "chapter"),
        ] {
            std::fs::write(out.join(name), text).unwrap();
        }
        // compile-02: a link a confined compile left is never read by the copy, which isn't confined
        #[cfg(unix)]
        std::os::unix::fs::symlink(out.join("main.log"), out.join("chapters/two.aux")).unwrap();
        let mut others = Others::new();
        others.insert("notes.aux".into(), modified(&out.join("notes.aux")));
        keep_build(
            &out,
            &store,
            &others,
            "LaTeX Warning: Writing file `./data.dat'.",
        );
        assert_eq!(
            files_in(&store),
            [
                ".complete",
                "chapters/one.aux",
                "main.aux",
                "main.bibrun",
                "main.toc"
            ]
        );

        let next = dir.path().join("next");
        let names = copy_kept(&store, &next).unwrap();
        assert_eq!(
            names,
            ["chapters/one.aux", "main.aux", "main.bibrun", "main.toc"]
        );
        assert_eq!(read_text(&next.join("chapters/one.aux")), "chapter");
        // a store a crash left half copied
        std::fs::remove_file(store.join(KEPT_MARKER)).unwrap();
        assert_eq!(copy_kept(&store, &dir.path().join("none")), None);
    }

    #[test]
    fn other_documents_aux_go_in_and_only_the_document_s_own_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let (cache, root, out) = (
            dir.path().join("cache"),
            dir.path().join("project"),
            dir.path().join("out"),
        );
        // notes.tex's own .aux and its chapter's; a document in a parent folder isn't reached
        let notes = aux_store(&cache, "docs/notes.tex");
        std::fs::create_dir_all(notes.join("parts")).unwrap();
        std::fs::write(notes.join("notes.aux"), "\\newlabel{notes:a}{{1}{1}}").unwrap();
        std::fs::write(notes.join("parts/p.aux"), "chapter").unwrap();
        let top = aux_store(&cache, "top.tex");
        std::fs::create_dir_all(&top).unwrap();
        std::fs::write(top.join("top.aux"), "top").unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let files = [
            PathBuf::from("docs/main.tex"),
            PathBuf::from("docs/notes.tex"),
            PathBuf::from("top.tex"),
            PathBuf::from("docs/refs.bib"),
        ];
        let others = copy_other_aux(
            &cache,
            &root,
            &root.join("docs"),
            "docs/main.tex",
            &files,
            &out,
        );
        assert_eq!(
            others.keys().collect::<Vec<_>>(),
            ["notes.aux", "parts/p.aux"]
        );
        assert!(!out.join("top.aux").exists());

        // TeX writes the document's own, and writes over one of the copies
        std::fs::write(out.join("main.aux"), "own").unwrap();
        std::fs::remove_file(out.join("parts/p.aux")).unwrap();
        std::fs::write(out.join("parts/p.aux"), "its own now").unwrap();
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::options()
            .write(true)
            .open(out.join("parts/p.aux"))
            .unwrap()
            .set_modified(later)
            .unwrap();
        let store = aux_store(&cache, "docs/main.tex");
        keep_aux(&out, &store, &others);
        assert_eq!(files_in(&store), ["main.aux", "parts/p.aux"]);
    }

    #[test]
    fn kept_labels_come_with_their_numbers() {
        let dir = tempfile::tempdir().unwrap();
        let store = aux_store(dir.path(), "chapters/notes.tex");
        std::fs::create_dir_all(store.join("parts")).unwrap();
        std::fs::write(
            store.join("notes.aux"),
            "\\relax\n\\newlabel{sec:intro}{{1}{1}{Introduction}{section.1}{}}\n\\newlabel{sec:intro@cref}{{[section][1][]1}{[1][1][]1}}\n\\@input{parts/p.aux}\n\\newlabel{eq:e}{{{2.1}}{3}}\n",
        )
        .unwrap();
        std::fs::write(store.join("parts/p.aux"), "\\newlabel{fig:f}{{1.2}{4}}\n").unwrap();
        assert_eq!(
            kept_aux_labels(dir.path(), Path::new("chapters/notes.tex")),
            [
                ("sec:intro".to_owned(), "1".to_owned()),
                ("eq:e".to_owned(), "{2.1}".to_owned()),
                ("fig:f".to_owned(), "1.2".to_owned()),
            ]
        );
        assert_eq!(
            kept_aux_labels(dir.path(), Path::new("none.tex")),
            Vec::new()
        );
    }
}
