//! A file opened from Finder or Explorer (2.8's `openFile`): the listed project it's in, or else the
//! folder around it taken as a project.

use std::fs;
use std::path::{Path, PathBuf};

use super::main_file::is_document;
use super::{load_registry, meta_file, open_folder, update_meta};
use crate::CoreError;

/// The extensions Finder and Explorer offer to open in Spectrum (2.8's `OPENABLE`): LaTeX documents,
/// bibliographies, other TeX files, Typst and Markdown. Never PDFs.
pub const OPENABLE: &[&str] = &[
    "tex", "ltx", "bib", "sty", "cls", "clo", "dtx", "ins", "bst", "bbx", "cbx", "lbx", "dbx",
    "typ", "md", "markdown",
];

/// Whether Spectrum opens a file with this name (by extension; the file needn't exist).
pub fn openable(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| OPENABLE.contains(&e.to_ascii_lowercase().as_str()))
}

fn refused(detail: impl Into<String>) -> CoreError {
    CoreError::Refused {
        title: "Couldn’t open that file".into(),
        detail: detail.into(),
    }
}

fn ext_is(path: &Path, exts: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Opens `file` with its project and returns the project's folder and the file's '/'-separated path
/// in it: the deepest listed project holding it; else the nearest folder above with a
/// `.spectrum/project.json` (a project from another computer); else, for a chapter, a `.bib`, a package
/// or a style, the nearest folder (this one or up to three above, not the home folder) holding a `.tex`
/// that compiles on its own, and for Typst or Markdown the nearest holding `main.typ` / `main.md`; else
/// the file's own folder. `refused` folders (home, Documents, the projects folder…) are never taken.
/// Blocking: call it off the UI thread.
// ponytail: 2.8 also refused 1.10's mirrored cloud copies; 3.0.0 doesn't make them
pub fn open_file(
    registry_file: &Path,
    file: &Path,
    refused_folders: &[PathBuf],
) -> Result<(PathBuf, String), CoreError> {
    if !file.is_absolute() {
        return Err(refused("Open a file using its full path."));
    }
    let file = crate::paths::real_path(file).map_err(|_| refused("That file doesn’t exist."))?;
    if !openable(&file) || !file.is_file() {
        return Err(refused(
            "Spectrum opens LaTeX, BibTeX, Typst and Markdown files.",
        ));
    }
    let relative = |root: &Path| {
        file.strip_prefix(root).ok().map(|rel| {
            rel.components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        })
    };
    let registry = load_registry(registry_file)?;
    let owner = registry
        .projects
        .iter()
        .filter(|p| file.starts_with(&p.path) && file != p.path)
        .max_by_key(|p| p.path.components().count());
    if let Some(owner) = owner
        && let Some(rel) = relative(&owner.path)
    {
        return Ok((owner.path.clone(), rel));
    }

    let own = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let carried = own.ancestors().find(|dir| meta_file(dir).is_file());
    let lone = ext_is(&file, &["typ", "md", "markdown"]);
    let folder = match carried {
        Some(dir) => dir.to_path_buf(),
        None if lone || !is_document(&file) => {
            let main = if ext_is(&file, &["typ"]) {
                Some("main.typ")
            } else if lone {
                Some("main.md")
            } else {
                None
            };
            let home = std::env::home_dir();
            own.ancestors()
                .take(4)
                .take_while(|dir| dir.parent().is_some() && Some(*dir) != home.as_deref())
                .find(|dir| holds_document(dir, main))
                .map_or_else(|| own.clone(), Path::to_path_buf)
        }
        None => own.clone(),
    };
    let canonical = |p: &Path| crate::paths::real_path(p).unwrap_or_else(|_| p.to_path_buf());
    let refused_real: Vec<PathBuf> = refused_folders.iter().map(|p| canonical(p)).collect();
    let candidates = if folder == own {
        vec![own.clone()]
    } else {
        vec![folder, own.clone()]
    };
    for candidate in candidates {
        if candidate.parent().is_none() || refused_real.contains(&candidate) {
            continue;
        }
        let (root, meta) = open_folder(registry_file, &candidate)?;
        let Some(rel) = relative(&root) else { continue };
        // a lone Typst or Markdown file (notes.md) is its folder's document, so it compiles
        if lone && meta.main_file.is_none() {
            let main = rel.clone();
            update_meta(registry_file, &root, |m| m.main_file = Some(main))?;
        }
        return Ok((root, rel));
    }
    Err(refused(format!(
        "Spectrum opens a file together with the folder it’s in, and “{}” can’t be a project. Move “{}” into a folder of its own.",
        name_of(&own),
        name_of(&file)
    )))
}

/// Whether `dir` holds `main` (case aside), or with none given, a `.tex` that compiles on its own
/// (of its first 50).
fn holds_document(dir: &Path, main: Option<&str>) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let names = entries.filter_map(Result::ok).map(|e| e.path());
    match main {
        Some(main) => names
            .into_iter()
            .any(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(main))),
        None => names
            .filter(|p| ext_is(p, &["tex", "ltx"]))
            .take(50)
            .any(|p| is_document(&p)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "\\documentclass{article}\n\\begin{document}\nHi\n\\end{document}\n";

    fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let registry = base.join("data/registry.json");
        (tmp, base, registry)
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn a_file_in_a_listed_project_opens_there() {
        let (_tmp, base, registry) = setup();
        let outer = base.join("outer");
        write(&outer.join("main.tex"), DOC);
        write(&outer.join("inner/main.tex"), DOC);
        let (outer, _) = open_folder(&registry, &outer).unwrap();
        let (inner, _) = open_folder(&registry, &outer.join("inner")).unwrap();
        let got = open_file(&registry, &inner.join("main.tex"), &[]).unwrap();
        assert_eq!(got, (inner, "main.tex".into()), "the deepest");
        let got = open_file(&registry, &outer.join("main.tex"), &[]).unwrap();
        assert_eq!(got, (outer, "main.tex".into()));
    }

    #[test]
    fn a_chapter_opens_with_its_document() {
        let (_tmp, base, registry) = setup();
        write(&base.join("thesis/main.tex"), DOC);
        write(
            &base.join("thesis/chapters/intro.tex"),
            "\\section{Intro}\n",
        );
        let (root, rel) =
            open_file(&registry, &base.join("thesis/chapters/intro.tex"), &[]).unwrap();
        assert_eq!(
            (root.clone(), rel.as_str()),
            (base.join("thesis"), "chapters/intro.tex")
        );
        let listed = load_registry(&registry).unwrap();
        assert!(listed.projects.iter().any(|p| p.path == root));
        // a document that compiles on its own is its own folder's
        write(&base.join("thesis/letters/letter.tex"), DOC);
        let (root, _) = open_file(&registry, &base.join("thesis/letters/letter.tex"), &[]).unwrap();
        assert_eq!(
            root,
            base.join("thesis"),
            "now listed: the project holding it"
        );
    }

    #[test]
    fn a_carried_project_and_lone_notes() {
        let (_tmp, base, registry) = setup();
        write(&base.join("away/.spectrum/project.json"), "{}");
        write(&base.join("away/deep/er/notes.tex"), "text");
        let (root, rel) = open_file(&registry, &base.join("away/deep/er/notes.tex"), &[]).unwrap();
        assert_eq!(
            (root, rel.as_str()),
            (base.join("away"), "deep/er/notes.tex")
        );

        write(&base.join("jottings/notes.md"), "# Notes");
        let (root, rel) = open_file(&registry, &base.join("jottings/notes.md"), &[]).unwrap();
        assert_eq!(rel, "notes.md");
        let meta = super::super::read_meta(&root).unwrap().unwrap();
        assert_eq!(meta.main_file.as_deref(), Some("notes.md"));
    }

    #[test]
    fn refuses_other_files_and_refused_folders() {
        let (_tmp, base, registry) = setup();
        write(&base.join("paper.pdf"), "%PDF");
        assert!(open_file(&registry, &base.join("paper.pdf"), &[]).is_err());
        assert!(open_file(&registry, Path::new("paper.tex"), &[]).is_err());
        write(&base.join("Documents/paper.tex"), DOC);
        let err = open_file(
            &registry,
            &base.join("Documents/paper.tex"),
            &[base.join("Documents")],
        )
        .unwrap_err();
        assert!(err.to_string().contains("can’t be a project"), "{err}");
        assert!(openable(Path::new("a/B.TEX")) && !openable(Path::new("a.pdf")));
    }
}
