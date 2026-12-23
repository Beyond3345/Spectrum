//! A diagram's files in its project (2.8's `ComposerApp.tsx`: saving over what was opened, the
//! name a new one can take, what Delete takes with it). All of it blocks: call it off the UI
//! thread.

use crate::format::DIAGRAM_FOLDER;
use crate::i18n::{t, tf};
use spectrum_core::write_atomic;
use spectrum_ui::i18n::diagram::Key;
use std::collections::HashSet;
use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

fn abs(root: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

pub(crate) fn name_of(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel)
}

fn folder_of(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(folder, _)| folder)
}

pub(crate) fn stem_of(rel: &str) -> &str {
    let name = name_of(rel);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// The names taken in the diagrams folder, without extensions and in lower case.
pub(crate) fn taken_names(root: &Path) -> HashSet<String> {
    fs::read_dir(root.join(DIAGRAM_FOLDER))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            Some(stem_of(&name).to_lowercase()).filter(|s| !s.is_empty())
        })
        .collect()
}

pub(crate) fn read(root: &Path, rel: &str) -> Result<String, String> {
    fs::read_to_string(abs(root, rel)).map_err(|e| match e.kind() {
        ErrorKind::NotFound => t(Key::NoLongerInProject).to_owned(),
        ErrorKind::InvalidData => t(Key::NotUtf8).to_owned(),
        _ => e.to_string(),
    })
}

/// A new diagram's file, never over one that is there. `Ok(false)`: the name is taken.
pub(crate) fn create(root: &Path, rel: &str, text: &str) -> Result<bool, String> {
    let path = abs(root, rel);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    match fs::File::create_new(&path) {
        Ok(mut file) => file
            .write_all(text.as_bytes())
            .map(|()| true)
            .map_err(|e| e.to_string()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

/// What a save found on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Saved {
    Written,
    /// The file isn't the text it was opened or last saved as: nothing written.
    ChangedOutside,
    /// The file is gone: nothing written.
    DeletedOutside,
}

/// Saves `text`, only over the text the file was opened or last saved as (`base`); `None` writes
/// over whatever is there, or makes the file again.
pub(crate) fn save(
    root: &Path,
    rel: &str,
    text: &str,
    base: Option<&str>,
) -> Result<Saved, String> {
    let path = abs(root, rel);
    if let Some(base) = base {
        match fs::read_to_string(&path) {
            Ok(on_disk) if on_disk == base => {}
            Ok(_) => return Ok(Saved::ChangedOutside),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Saved::DeletedOutside),
            Err(e) => return Err(e.to_string()),
        }
    }
    write_atomic(&path, text.as_bytes())
        .map(|()| Saved::Written)
        .map_err(|e| e.to_string())
}

/// Where a save that was refused is kept beside the file when the window closes (2.8's
/// `conflictCopyPath`): `amp (conflicted copy 2026-11-30 141502).tex`.
pub(crate) fn conflict_copy(rel: &str, when: &str) -> String {
    let name = name_of(rel);
    let (stem, ext) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    let folder = folder_of(rel);
    let slash = if folder.is_empty() { "" } else { "/" };
    format!("{folder}{slash}{stem} (conflicted copy {when}){ext}")
}

/// Keeps `text` beside `rel` under its conflict name, or the next free one when another file has
/// that name. The file it made.
pub(crate) fn keep_copy(root: &Path, rel: &str, text: &str, when: &str) -> Result<String, String> {
    let mut copy = conflict_copy(rel, when);
    let mut n = 1;
    while !create(root, &copy, text)? {
        n += 1;
        copy = conflict_copy(rel, &format!("{when} {n}"));
    }
    Ok(copy)
}

/// What deleting a diagram takes: its file, the PDF or PNG made from it beside it, and its folder
/// when nothing else is left there; and the documents that still take it in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DeletePlan {
    pub files: Vec<String>,
    /// The folder, when the files are all that is in it.
    pub folder: Option<String>,
    /// Documents still naming it, which won't compile until that line is removed.
    pub users: Vec<String>,
}

fn walk(root: &Path, folder: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            walk(root, &path, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            out.push(
                rel.components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/"),
            );
        }
    }
}

/// `text` names `stem` as a file: `diagrams/amp`, not `diagrams/amp-2`.
fn names(text: &str, stem: &str) -> bool {
    text.match_indices(stem).any(|(at, _)| {
        text[at + stem.len()..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '-'))
    })
}

pub(crate) fn delete_plan(root: &Path, rel: &str) -> DeletePlan {
    let folder = folder_of(rel);
    let slash = if folder.is_empty() { "" } else { "/" };
    let stem = format!("{folder}{slash}{}", stem_of(rel));
    let mut files = vec![rel.to_owned()];
    // the compiled preview, and a Mermaid diagram's image for the document
    for made in [format!("{stem}.pdf"), format!("{stem}.png")] {
        if made != rel && abs(root, &made).is_file() {
            files.push(made);
        }
    }
    let emptied = !folder.is_empty()
        && fs::read_dir(abs(root, folder)).is_ok_and(|entries| {
            entries.flatten().all(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                files.contains(&format!("{folder}/{name}"))
            })
        });
    let mut all = Vec::new();
    walk(root, root, &mut all);
    all.sort();
    let inside = format!("{folder}/");
    // a document still taking it in would stop compiling
    let users = all
        .into_iter()
        .filter(|path| {
            let lower = path.to_lowercase();
            [".tex", ".ltx", ".typ", ".md", ".markdown"]
                .iter()
                .any(|ext| lower.ends_with(ext))
                && (folder.is_empty() || !path.starts_with(&inside))
        })
        .filter(|path| fs::read_to_string(abs(root, path)).is_ok_and(|text| names(&text, &stem)))
        .collect();
    DeletePlan {
        files,
        folder: emptied.then(|| folder.to_owned()),
        users,
    }
}

/// The question Delete asks, in 2.8's words; the files go to the Bin here, where 2.8 deleted them
/// for good.
pub(crate) fn delete_message(plan: &DeletePlan, bin: &str) -> String {
    let listed = match plan.files.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => tf(
            Key::ListAnd,
            &[("rest", &rest.join(t(Key::ListComma))), ("last", last)],
        ),
        None => String::new(),
    };
    let folder = plan
        .folder
        .as_ref()
        .map(|f| tf(Key::EmptiedFolder, &[("folder", f)]))
        .unwrap_or_default();
    let mut message = tf(
        Key::DeleteMoves,
        &[("files", &listed), ("folder", &folder), ("bin", &bin)],
    );
    if !plan.users.is_empty() {
        let still = if plan.users.len() == 1 {
            Key::StillIncludedOne
        } else {
            Key::StillIncludedMany
        };
        message.push_str(&tf(
            still,
            &[("users", &plan.users.join(t(Key::ListComma)))],
        ));
    }
    message
}

/// The system Bin. On a Mac the file goes there directly, as 2.8 did with macOS's own `trash`: the `trash` crate's
/// default asks Finder to delete it, which a signed app may do only with the Apple events entitlement and the
/// user's leave to control Finder. What it costs: Finder may not offer Put Back.
fn system_bin() -> trash::TrashContext {
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut bin = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos as _};
        bin.set_delete_method(DeleteMethod::NsFileManager);
    }
    bin
}

/// Moves a file or folder to the system Bin: the one way every part of the app does it.
pub fn to_system_bin(path: &Path) -> Result<(), trash::Error> {
    system_bin().delete(path)
}

/// Moves the plan's files to the Bin, then its folder if nothing was put there meanwhile.
pub(crate) fn delete(root: &Path, plan: &DeletePlan) -> Result<(), String> {
    for file in &plan.files {
        let path = abs(root, file);
        if path.exists() {
            to_system_bin(&path).map_err(|e| e.to_string())?;
        }
    }
    if let Some(folder) = &plan.folder {
        // anything put in the folder meanwhile keeps it
        let _ = fs::remove_dir(abs(root, folder));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// settings-02: asking Finder needs an entitlement and the user's leave.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_bin_is_reached_without_finder() {
        use trash::macos::{DeleteMethod, TrashContextExtMacos as _};
        assert!(matches!(
            system_bin().delete_method(),
            DeleteMethod::NsFileManager
        ));
    }

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (rel, text) in [
            ("main.tex", "\\includestandalone{diagrams/amp}\n"),
            ("notes.md", "see diagrams/amp-2 later\n"),
            ("diagrams/amp.tex", "one\n"),
            ("diagrams/amp.pdf", "%PDF"),
            ("diagrams/amp-2.tex", "two\n"),
        ] {
            let path = abs(dir.path(), rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    #[test]
    fn names_and_paths() {
        assert_eq!(
            (
                name_of("diagrams/amp.tex"),
                stem_of("diagrams/amp.tex"),
                folder_of("amp.tex")
            ),
            ("amp.tex", "amp", "")
        );
        let dir = project();
        let taken = taken_names(dir.path());
        assert!(taken.contains("amp") && taken.contains("amp-2") && taken.len() == 2);
        assert_eq!(
            conflict_copy("diagrams/amp.tex", "2026-11-30 141502"),
            "diagrams/amp (conflicted copy 2026-11-30 141502).tex"
        );
    }

    #[test]
    fn a_new_diagram_never_replaces_one() {
        let dir = project();
        assert_eq!(create(dir.path(), "diagrams/amp.tex", "new"), Ok(false));
        assert_eq!(read(dir.path(), "diagrams/amp.tex").unwrap(), "one\n");
        assert_eq!(
            create(dir.path(), "figures/new/plot-1.tex", "new"),
            Ok(true)
        );
        assert_eq!(read(dir.path(), "figures/new/plot-1.tex").unwrap(), "new");
    }

    #[test]
    fn a_save_only_goes_over_the_text_it_knows() {
        let dir = project();
        let rel = "diagrams/amp.tex";
        assert_eq!(
            save(dir.path(), rel, "mine\n", Some("one\n")),
            Ok(Saved::Written)
        );
        fs::write(abs(dir.path(), rel), "theirs\n").unwrap();
        assert_eq!(
            save(dir.path(), rel, "mine again\n", Some("mine\n")),
            Ok(Saved::ChangedOutside)
        );
        assert_eq!(read(dir.path(), rel).unwrap(), "theirs\n");
        assert_eq!(
            save(dir.path(), rel, "kept\n", None),
            Ok(Saved::Written),
            "Keep this version"
        );
        fs::remove_file(abs(dir.path(), rel)).unwrap();
        assert_eq!(
            save(dir.path(), rel, "x", Some("kept\n")),
            Ok(Saved::DeletedOutside)
        );
        assert_eq!(
            save(dir.path(), rel, "again\n", None),
            Ok(Saved::Written),
            "Save it again"
        );
    }

    #[test]
    fn delete_takes_the_picture_and_names_who_still_uses_it() {
        let dir = project();
        // a long project: the documents before the one that uses it don't hide it
        for n in 0..70 {
            fs::write(dir.path().join(format!("a{n}.tex")), "x").unwrap();
        }
        let plan = delete_plan(dir.path(), "diagrams/amp.tex");
        assert_eq!(plan.files, ["diagrams/amp.tex", "diagrams/amp.pdf"]);
        assert_eq!(plan.folder, None, "amp-2 is still there");
        assert_eq!(plan.users, ["main.tex"], "notes.md names amp-2, not amp");
        assert_eq!(
            delete_message(&plan, "Bin"),
            "This moves diagrams/amp.tex and diagrams/amp.pdf to the Bin. main.tex still includes it, and won’t compile until that line is removed."
        );
        fs::remove_file(abs(dir.path(), "diagrams/amp.tex")).unwrap();
        fs::remove_file(abs(dir.path(), "diagrams/amp.pdf")).unwrap();
        let last = delete_plan(dir.path(), "diagrams/amp-2.tex");
        assert_eq!(last.folder.as_deref(), Some("diagrams"));
        assert!(
            delete_message(&last, "Bin")
                .contains("and the diagrams/ folder, which has nothing else in it")
        );
    }
}
