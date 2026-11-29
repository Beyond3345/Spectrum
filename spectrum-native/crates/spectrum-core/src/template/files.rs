//! A template's files as 2.8's `templateService.js` sees them: the listing, what a template keeps of a
//! project, copies, the hashes 2.8 stores, and the swap that replaces a template's folder whole.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;
use std::sync::LazyLock;

use regex::{Regex, RegexBuilder};
use sha1::{Digest, Sha1};

use crate::{CoreError, json, random};

/// 2.8's `HIDDEN_ENTRIES` (as `project::tree`'s): never part of a template or its hashes. Kept apart from
/// `scan_tree`, which also hides TeX's build files: these hashes must come out as 2.8's do.
const HIDDEN: [&str; 14] = [
    ".spectrum",
    ".git",
    ".DS_Store",
    "Thumbs.db",
    "desktop.ini",
    ".compile",
    ".snapshots",
    ".SynologyWorkingDirectory",
    ".dropbox",
    ".dropbox.cache",
    "Icon\r",
    "@eaDir",
    "#recycle",
    ".spectrum-shared",
];

/// What a compile or another editor leaves beside the sources.
static BUILD_LEFTOVER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    RegexBuilder::new(
        r"\.(aux|log|out|toc|lof|lot|fls|fdb_latexmk|synctex(\.gz)?|bbl|blg|bcf|run\.xml|xdv|nav|snm|vrb)$",
    )
    .case_insensitive(true)
    .build()
    .ok()
});

/// A file under a folder: its '/'-separated path and whether it is a link.
pub(super) struct Item {
    pub rel: String,
    pub link: bool,
}

/// Every file under `dir` but the hidden ones, sorted by path (2.8's `listFilesRecursive`). A link is a
/// file and never followed.
pub(super) fn list_files(dir: &Path) -> Result<Vec<Item>, CoreError> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<Item>) -> Result<(), CoreError> {
        for entry in fs::read_dir(dir).map_err(|e| CoreError::io("couldn't list", dir, e))? {
            let entry = entry.map_err(|e| CoreError::io("couldn't list", dir, e))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if HIDDEN.contains(&name.as_str()) {
                continue;
            }
            let rel = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            let kind = entry
                .file_type()
                .map_err(|e| CoreError::io("couldn't read", &entry.path(), e))?;
            if kind.is_dir() {
                walk(&entry.path(), &rel, out)?;
            } else {
                out.push(Item {
                    rel,
                    link: kind.is_symlink(),
                });
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out)?;
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(out)
}

/// The compiled PDF beside the main file (`main.pdf` for `main.tex`, `main.typ` or `main.md`).
fn compiled_pdf(main: &str) -> Option<String> {
    let dot = main.rfind('.')?;
    let ext = main[dot + 1..].to_ascii_lowercase();
    matches!(ext.as_str(), "tex" | "typ" | "md").then(|| format!("{}.pdf", &main[..dot]))
}

/// The files of `src` a template keeps: not links, build leftovers or the main file's compiled PDF; a
/// `.bbl` stays when there's no `.bib` (arXiv sources ship one), and so does anything in `keep` (the
/// template's own files).
pub(super) fn template_files(
    src: &Path,
    main: &str,
    keep: &BTreeSet<String>,
) -> Result<Vec<String>, CoreError> {
    let files = list_files(src)?;
    let has_bib = files
        .iter()
        .any(|f| f.rel.to_ascii_lowercase().ends_with(".bib"));
    let pdf = compiled_pdf(main);
    let leftover_re = BUILD_LEFTOVER.as_ref();
    Ok(files
        .into_iter()
        .filter(|f| {
            let bbl = f.rel.to_ascii_lowercase().ends_with(".bbl");
            let leftover = pdf.as_deref() == Some(f.rel.as_str())
                || (leftover_re.is_some_and(|re| re.is_match(&f.rel)) && (has_bib || !bbl));
            !f.link && (!leftover || keep.contains(&f.rel))
        })
        .map(|f| f.rel)
        .collect())
}

/// Copies what [`template_files`] keeps of `src` into `dest` (made if need be).
pub(super) fn copy_template_files(
    src: &Path,
    dest: &Path,
    main: &str,
    keep: &BTreeSet<String>,
) -> Result<(), CoreError> {
    fs::create_dir_all(dest).map_err(|e| CoreError::io("couldn't create", dest, e))?;
    for rel in template_files(src, main, keep)? {
        let to = dest.join(&rel);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(|e| CoreError::io("couldn't create", dir, e))?;
        }
        fs::copy(src.join(&rel), &to).map_err(|e| CoreError::io("couldn't copy", &to, e))?;
    }
    Ok(())
}

/// Copies every file and folder of `src` into `dest` (2.8's `copyDir`), passing links by.
pub(crate) fn copy_dir(src: &Path, dest: &Path) -> Result<(), CoreError> {
    fs::create_dir_all(dest).map_err(|e| CoreError::io("couldn't create", dest, e))?;
    for entry in fs::read_dir(src).map_err(|e| CoreError::io("couldn't list", src, e))? {
        let entry = entry.map_err(|e| CoreError::io("couldn't list", src, e))?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        let kind = entry
            .file_type()
            .map_err(|e| CoreError::io("couldn't read", &from, e))?;
        if kind.is_symlink() {
            tracing::warn!(path = %from.display(), "a link was passed by");
        } else if kind.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| CoreError::io("couldn't copy", &to, e))?;
        }
    }
    Ok(())
}

fn read(dir: &Path, rel: &str) -> Result<Vec<u8>, CoreError> {
    let path = dir.join(rel);
    fs::read(&path).map_err(|e| CoreError::io("couldn't read", &path, e))
}

/// A folder's files as one SHA-1 (2.8's `folderHash`, `shippedHash` in the manifest), so seeding can tell
/// when an update changed a shipped template.
pub fn folder_hash(dir: &Path) -> Result<String, CoreError> {
    let mut hash = Sha1::new();
    for item in list_files(dir)? {
        hash.update(format!("{}\0", item.rel));
        hash.update(read(dir, &item.rel)?);
        hash.update(b"\0");
    }
    Ok(random::hex(&hash.finalize()))
}

/// A working copy's content as one SHA-1 (2.8's `draftHash`, `templateHash` in project.json), so Done can
/// tell edits, in the app or not, from a compile.
pub(super) fn draft_hash(
    root: &Path,
    main: &str,
    keep: &BTreeSet<String>,
) -> Result<String, CoreError> {
    let mut hash = Sha1::new();
    hash.update(format!("{main}\0"));
    for rel in template_files(root, main, keep)? {
        hash.update(format!("{rel}\0"));
        hash.update(read(root, &rel)?);
        hash.update(b"\0");
    }
    Ok(random::hex(&hash.finalize()))
}

/// Each file's SHA-1 by path (the manifest's `files`, which 2.8's template sharing compares).
pub(super) fn file_hashes(dir: &Path) -> Result<BTreeMap<String, String>, CoreError> {
    list_files(dir)?
        .into_iter()
        .map(|item| {
            let digest = Sha1::digest(read(dir, &item.rel)?);
            Ok((item.rel, random::hex(&digest)))
        })
        .collect()
}

/// The files a template has now, kept through a save whatever they are; none for a template that's gone.
pub(super) fn own_files(dir: &Path) -> BTreeSet<String> {
    list_files(dir)
        .map(|items| items.into_iter().map(|i| i.rel).collect())
        .unwrap_or_default()
}

/// Replaces `<parent>/<id>` with a folder `fill` builds beside it, so the template is always the old copy
/// or the new one, never part of each.
// ponytail: a crash between the two renames leaves the old copy as .<id>-…-old, as 2.8; put it back at
// start if that bites
pub(super) fn replace_folder(
    parent: &Path,
    id: &str,
    fill: impl FnOnce(&Path) -> Result<(), CoreError>,
) -> Result<(), CoreError> {
    let root = parent.join(id);
    let staged = parent.join(format!(".{id}-{}", random::uuid_v4()?));
    let old = parent.join(format!(".{id}-{}-old", random::uuid_v4()?));
    let swapped = fill(&staged).and_then(|()| {
        match json::rename_over(&root, &old) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => {
                return Err(CoreError::io("couldn't move", &root, err));
            }
            _ => {}
        }
        json::rename_over(&staged, &root).map_err(|e| CoreError::io("couldn't move", &root, e))
    });
    if let Err(err) = swapped {
        let _ = json::rename_over(&old, &root);
        let _ = fs::remove_dir_all(&staged);
        return Err(err);
    }
    // the new copy is in place: an old one Windows still holds is only clutter
    if let Err(err) = fs::remove_dir_all(&old)
        && err.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(%err, path = %old.display(), "couldn't remove a template's old copy");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    #[test]
    fn keeps_sources_and_drops_leftovers() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for rel in [
            "main.tex",
            "main.pdf",
            "main.aux",
            "main.bbl",
            "refs.bib",
            "figs/a.pdf",
            ".git/HEAD",
            ".spectrum/project.json",
            ".DS_Store",
        ] {
            put(root, rel, rel);
        }
        let none = BTreeSet::new();
        assert_eq!(
            template_files(root, "main.tex", &none).unwrap(),
            ["figs/a.pdf", "main.tex", "refs.bib"]
        );
        // a template's own files stay whatever they are; with no .bib the .bbl stays
        fs::remove_file(root.join("refs.bib")).unwrap();
        let keep = BTreeSet::from(["main.pdf".to_owned()]);
        assert_eq!(
            template_files(root, "main.tex", &keep).unwrap(),
            ["figs/a.pdf", "main.bbl", "main.pdf", "main.tex"]
        );
        // a Typst main file is a source, its PDF a leftover (2.8 dropped main.typ itself)
        put(root, "main.typ", "x");
        assert!(
            template_files(root, "main.typ", &none)
                .unwrap()
                .contains(&"main.typ".to_owned())
        );
        assert!(
            !template_files(root, "main.typ", &none)
                .unwrap()
                .contains(&"main.pdf".to_owned())
        );
    }

    #[test]
    fn hashes_follow_content_not_build_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        put(root, "main.tex", "a");
        put(root, "b/c.tex", "c");
        let none = BTreeSet::new();
        let before = draft_hash(root, "main.tex", &none).unwrap();
        let folder = folder_hash(root).unwrap();
        assert_eq!(folder.len(), 40);
        put(root, "main.log", "compiled");
        assert_eq!(draft_hash(root, "main.tex", &none).unwrap(), before);
        put(root, "main.tex", "b");
        assert_ne!(draft_hash(root, "main.tex", &none).unwrap(), before);
        // 2.8's folderHash of { "b/c.tex": "c", "main.log": "compiled", "main.tex": "a" } before the edit
        put(root, "main.tex", "a");
        let mut expected = Sha1::new();
        for (rel, text) in [
            ("b/c.tex", "c"),
            ("main.log", "compiled"),
            ("main.tex", "a"),
        ] {
            expected.update(format!("{rel}\0{text}\0"));
        }
        assert_eq!(
            folder_hash(root).unwrap(),
            random::hex(&expected.finalize())
        );
        assert_ne!(folder_hash(root).unwrap(), folder);
        assert_eq!(file_hashes(root).unwrap().len(), 3);
    }

    #[test]
    fn replacing_swaps_the_whole_folder() {
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path();
        put(parent, "t/old.tex", "old");
        replace_folder(parent, "t", |staged| {
            put(staged, "new.tex", "new");
            Ok(())
        })
        .unwrap();
        assert!(parent.join("t/new.tex").exists() && !parent.join("t/old.tex").exists());
        let failed = replace_folder(parent, "t", |staged| {
            put(staged, "half.tex", "");
            Err(CoreError::TemplateNotFound)
        });
        assert!(failed.is_err());
        assert!(parent.join("t/new.tex").exists());
        assert_eq!(fs::read_dir(parent).unwrap().count(), 1);
    }
}
