//! A project's files read as the converter reads them: project-relative POSIX paths, and a LaTeX
//! document with its `\input`s in place (2.8's `utils/texUtils.js` `inlineInputs`, and
//! `utils/pathUtils.js` `safeJoin`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::js::regex;
use crate::latex_read::without_comments;

/// A project-relative path (`chapters/one.tex`) under root, or None when it would leave it.
pub(crate) fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut out = root.to_path_buf();
    for part in rel.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            // a path of its own on Windows, only letters of a name elsewhere
            p if cfg!(windows) && p.contains(['\\', ':']) => return None,
            p => out.push(p),
        }
    }
    Some(out)
}

/// A file of the project as text, or None.
pub(crate) fn read_rel(root: &Path, rel: &str) -> Option<String> {
    std::fs::read_to_string(safe_join(root, rel)?).ok()
}

/// `path.posix.normalize`: `.` and `a/..` taken out; a path climbing out keeps its `..`.
pub(crate) fn normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            p => parts.push(p),
        }
    }
    let joined = parts.join("/");
    let out = if absolute {
        format!("/{joined}")
    } else if joined.is_empty() {
        ".".to_owned()
    } else {
        joined
    };
    if path.ends_with('/') && !out.ends_with('/') {
        format!("{out}/")
    } else {
        out
    }
}

/// `path.posix.join`.
pub(crate) fn join(a: &str, b: &str) -> String {
    let parts: Vec<&str> = [a, b].into_iter().filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return ".".to_owned();
    }
    normalize(&parts.join("/"))
}

/// `path.posix.dirname`.
pub(crate) fn dirname(path: &str) -> String {
    match path.trim_end_matches('/').rfind('/') {
        Some(0) => "/".to_owned(),
        Some(at) => path[..at].to_owned(),
        None => ".".to_owned(),
    }
}

/// `path.posix.basename(path, ext)`.
pub(crate) fn basename<'a>(path: &'a str, ext: &str) -> &'a str {
    let base = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path);
    match base.strip_suffix(ext) {
        Some(b) if !ext.is_empty() && !b.is_empty() => b,
        _ => base,
    }
}

/// Whether a name has an extension (`path.extname` isn't empty).
pub(crate) fn has_extension(name: &str) -> bool {
    let base = basename(name, "");
    base.rfind('.')
        .is_some_and(|at| at > 0 && at + 1 < base.len())
}

/// What a project listing leaves out: 2.8's `HIDDEN_ENTRIES`.
const HIDDEN: &[&str] = &[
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

/// Every file of the project, project-relative with `/`, in a stable order, without 2.8's hidden
/// entries, as its `listFilesRecursive` listed them. A linked folder's files are the project's, but
/// for a link back to a folder already read or one the project is in.
pub(crate) fn project_files(root: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    // each folder with the linked ones it was reached through
    let mut stack = vec![(root.to_path_buf(), String::new(), Vec::<PathBuf>::new())];
    let own = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    while let Some((dir, rel, through)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if HIDDEN.contains(&name.as_str()) {
                continue;
            }
            let target = || entry.path().canonicalize().ok().filter(|t| t.is_dir());
            if kind.is_dir() {
                stack.push((entry.path(), path, through.clone()));
            } else if let Some(target) = kind.is_symlink().then(target).flatten() {
                if !own.starts_with(&target) && !through.contains(&target) {
                    let through = through.iter().cloned().chain([target]).collect();
                    stack.push((entry.path(), path, through));
                }
            } else {
                out.insert(path);
            }
        }
    }
    out
}

static INPUTS: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"\\(?:input|include|subfile)\s*\{([^}]+)\}|\\(sub)?import\*?\s*\{([^}]*)\}\s*\{([^}]+)\}",
    )
});

/// The main file with its `\input`/`\include`/`\subfile`/`\import`/`\subimport` files inlined.
/// Like the compile's TEXINPUTS, a name is looked up from the main file's folder first, then the
/// project root. `strip_comments` takes TeX comments out first.
pub(crate) fn inline_inputs(root: &Path, main_file: &str, strip_comments: bool) -> String {
    let main_dir = dirname(main_file);
    let mut seen = BTreeSet::new();
    visit(
        root,
        &normalize(main_file),
        0,
        &main_dir,
        strip_comments,
        &mut seen,
    )
    .unwrap_or_default()
}

/// The text of a file another brings in: a subfile has a preamble of its own, which counts only
/// when it is compiled alone.
pub(crate) fn own_body(tex: &str) -> &str {
    static OWN: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"^(?:\s|%[^\n]*\n)*\\documentclass[\s\S]*?\\begin\s*\{document\}([\s\S]*?)(?:\\end\s*\{document\}|$)",
        )
    });
    OWN.captures(tex)
        .and_then(|m| m.get(1))
        .map_or(tex, |body| body.as_str())
}

/// One file inlined, or None when it can't be read, so the next place to look gets its turn.
fn visit(
    root: &Path,
    rel: &str,
    depth: usize,
    main_dir: &str,
    strip: bool,
    seen: &mut BTreeSet<String>,
) -> Option<String> {
    if depth > 10 || seen.contains(rel) {
        return Some(String::new());
    }
    let mut tex = read_rel(root, rel)?;
    seen.insert(rel.to_owned());
    if depth > 0 {
        tex = own_body(&tex).to_owned();
    }
    if strip {
        tex = without_comments(&tex);
    }
    let mut parts: Vec<String> = Vec::new();
    let mut last = 0;
    for m in INPUTS.captures_iter(&tex) {
        let Some(whole) = m.get(0) else { continue };
        let target = match m.get(1) {
            Some(t) => t.as_str().trim().to_owned(),
            None => join(m[3].trim(), m[4].trim()),
        };
        let name = if has_extension(&target) {
            target
        } else {
            format!("{target}.tex")
        };
        let mut child = None;
        if m.get(2).is_some() {
            child = visit(
                root,
                &join(&dirname(rel), &name),
                depth + 1,
                main_dir,
                strip,
                seen,
            );
        }
        if child.is_none() {
            child = visit(
                root,
                &join(main_dir, &name),
                depth + 1,
                main_dir,
                strip,
                seen,
            );
        }
        if child.is_none() {
            child = visit(root, &normalize(&name), depth + 1, main_dir, strip, seen);
        }
        parts.push(tex[last..whole.start()].to_owned());
        parts.push(child.unwrap_or_default());
        last = whole.end();
    }
    parts.push(tex[last..].to_owned());
    Some(parts.join("\n"))
}

/// Text without spaces at the ends of its lines or more than one blank line running, its code left as it is. code: where
/// the code of a text is.
pub(crate) fn tidy_lines(text: &str, code: impl Fn(&str) -> Vec<(usize, usize)>) -> String {
    static LINE_END_SPACE: LazyLock<Regex> = LazyLock::new(|| regex(r"(?m)[ \t]+$"));
    static BLANK_LINES: LazyLock<Regex> = LazyLock::new(|| regex(r"\n{3,}"));
    let mut out = text.to_owned();
    for (rule, with) in [(&LINE_END_SPACE, ""), (&BLANK_LINES, "\n\n")] {
        let code = code(&out);
        let tidied = rule.replace_all(&out, |m: &Captures<'_>| {
            let whole = m.get(0).map_or(0..0, |w| w.range());
            if code
                .iter()
                .any(|(from, to)| (*from..*to).contains(&whole.start))
            {
                m[0].to_owned()
            } else {
                with.to_owned()
            }
        });
        out = tidied.into_owned();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posix_paths_as_node_writes_them() {
        assert_eq!(normalize("./a/../b/c"), "b/c");
        assert_eq!(normalize("../x"), "../x");
        assert_eq!(join("", "refs.bib"), "refs.bib");
        assert_eq!(join("chapters", "../figures/a.png"), "figures/a.png");
        assert_eq!(dirname("main.tex"), ".");
        assert_eq!(dirname("chapters/one.tex"), "chapters");
        assert_eq!(basename("diagrams/x.typ", ".typ"), "x");
        assert!(has_extension("a.tex") && !has_extension("chapters/one"));
        assert!(safe_join(Path::new("/p"), "../x").is_none());
    }

    #[test]
    fn inputs_are_inlined_from_the_main_files_folder_then_the_root() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("doc/parts")).unwrap();
        std::fs::write(
            dir.path().join("doc/main.tex"),
            "A\\input{parts/one} % gone\n\\subimport{parts/}{two}\\include{top}",
        )
        .unwrap();
        std::fs::write(dir.path().join("doc/parts/one.tex"), "One").unwrap();
        std::fs::write(dir.path().join("doc/parts/two.tex"), "Two").unwrap();
        std::fs::write(dir.path().join("top.tex"), "Top").unwrap();
        assert_eq!(
            inline_inputs(dir.path(), "doc/main.tex", true),
            "A\nOne\n \n\nTwo\n\nTop\n"
        );
    }
}
