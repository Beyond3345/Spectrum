//! Plans document edits against the tree before a file or folder moves.

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use regex::{Captures, Regex};

use super::EntryKind;
use super::tree::{hidden_name, slash_path};
use crate::{CoreError, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefUpdate {
    /// Project-relative document path after the move.
    pub path: PathBuf,
    pub before: String,
    pub after: String,
}

pub fn plan_rewrite(
    root: &Path,
    old_rel: &Path,
    new_rel: &Path,
) -> Result<Vec<RefUpdate>, CoreError> {
    plan_batch(root, &[(old_rel.to_path_buf(), new_rel.to_path_buf())])
}

pub(super) fn plain_relative(path: &Path) -> bool {
    !path.as_os_str().is_empty() && path.components().all(|p| matches!(p, Component::Normal(_)))
}

fn moved(path: &Path, moves: &[(PathBuf, PathBuf)]) -> PathBuf {
    moves
        .iter()
        .find_map(|(old, new)| {
            let rest = path.strip_prefix(old).ok()?;
            Some(if rest.as_os_str().is_empty() {
                new.clone()
            } else {
                new.join(rest)
            })
        })
        .unwrap_or_else(|| path.to_path_buf())
}

pub(super) fn project_files(root: &Path) -> Result<Vec<PathBuf>, CoreError> {
    fn walk(root: &Path, rel: &Path, files: &mut Vec<PathBuf>) -> Result<(), CoreError> {
        let dir = root.join(rel);
        let read_error = |err| CoreError::io("couldn’t list", &dir, err);
        for entry in fs::read_dir(&dir).map_err(read_error)? {
            let entry = entry.map_err(read_error)?;
            let name = entry.file_name();
            let name_text = name.to_string_lossy().to_ascii_lowercase();
            let kind = entry.file_type().map_err(read_error)?;
            if kind.is_dir()
                && !hidden_name(&name_text, EntryKind::Dir)
                && !matches!(name_text.as_str(), "build" | "_build" | ".build")
            {
                walk(root, &rel.join(name), files)?;
            } else if kind.is_file() && !hidden_name(&name_text, EntryKind::File) {
                files.push(rel.join(name));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(root, Path::new(""), &mut files)?;
    files.sort();
    Ok(files)
}

pub(super) fn plan_batch(
    root: &Path,
    moves: &[(PathBuf, PathBuf)],
) -> Result<Vec<RefUpdate>, CoreError> {
    if moves
        .iter()
        .any(|(old, new)| !plain_relative(old) || !plain_relative(new))
    {
        return Err(CoreError::refused(
            "Couldn’t update references",
            "The move goes outside the project.",
        ));
    }
    let files = project_files(root)?;
    let known: HashSet<_> = files.iter().cloned().collect();
    let patterns = Patterns::new()?;
    let mut updates = Vec::new();
    for path in files {
        let ext = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "tex" | "ltx" | "typ" | "md" | "markdown") {
            continue;
        }
        let abs = root.join(&path);
        let before = match fs::read_to_string(&abs) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => continue,
            Err(e) => return Err(CoreError::io("couldn’t read", &abs, e)),
        };
        let dest = moved(&path, moves);
        let after = match ext.as_str() {
            "tex" | "ltx" => patterns.latex(&before, moves, &known),
            "typ" => patterns.typed(&before, &path, &dest, moves, true),
            _ => patterns.typed(&before, &path, &dest, moves, false),
        };
        if after != before {
            updates.push(RefUpdate {
                path: dest,
                before,
                after,
            });
        }
    }
    Ok(updates)
}

struct Patterns {
    latex: Regex,
    typst: Regex,
    markdown: Regex,
}

impl Patterns {
    fn new() -> Result<Self, CoreError> {
        let regex = |pattern| {
            Regex::new(pattern)
                .map_err(|e| CoreError::refused("Couldn’t read references", e.to_string()))
        };
        Ok(Self {
            latex: regex(
                r"(?m)%[^\n]*|\\[\\%]|\\(?P<command>input|include|subfile|includegraphics|includestandalone|includesvg|includepdf|addbibresource|bibliography|lstinputlisting|verbatiminput)\*?\s*(?:\[[^\]\n%]*\]\s*)?\{(?P<arg>[^{}\n%]+)\}",
            )?,
            typst: regex(
                r#"//[^\n]*|(?:#?\b(?:include|import)\s+|\b(?:image|read|bibliography|csv|json|yaml|toml|xml|cbor)\s*\(\s*)"(?P<arg>[^"\n]+)""#,
            )?,
            markdown: regex(
                r#"!?\[[^\]\n]*\]\([ 	]*(?P<arg><[^>\n]+>|[^)\s]+)(?:[ 	]+(?:"[^"\n]*"|'[^'\n]*'|\([^)\n]*\)))?[ 	]*\)"#,
            )?,
        })
    }

    fn latex(&self, text: &str, moves: &[(PathBuf, PathBuf)], known: &HashSet<PathBuf>) -> String {
        replace_arguments(&self.latex, text, |caps, arg| {
            let cmd = &caps["command"];
            if cmd == "bibliography" {
                arg.split(',')
                    .map(|name| latex_path(name, cmd, moves, known))
                    .collect::<Vec<_>>()
                    .join(",")
            } else {
                latex_path(arg, cmd, moves, known)
            }
        })
    }

    fn typed(
        &self,
        text: &str,
        from: &Path,
        to: &Path,
        moves: &[(PathBuf, PathBuf)],
        typst: bool,
    ) -> String {
        let pattern = if typst { &self.typst } else { &self.markdown };
        replace_arguments(pattern, text, |_, original| {
            let angled = !typst && original.starts_with('<');
            let arg = if angled {
                &original[1..original.len() - 1]
            } else {
                original
            };
            let (name, suffix) = if typst {
                (arg, "")
            } else {
                arg.split_at(arg.find(['#', '?']).unwrap_or(arg.len()))
            };
            let root_relative = typst && name.starts_with('/');
            if name.starts_with("//") || (!typst && name.starts_with('/')) {
                return original.to_owned();
            }
            let name = if root_relative { &name[1..] } else { name };
            let base = |path: &Path| {
                if root_relative {
                    PathBuf::new()
                } else {
                    path.parent().unwrap_or(Path::new("")).to_path_buf()
                }
            };
            let Some(old) = resolve(&base(from), name) else {
                return original.to_owned();
            };
            let target = moved(&old, moves);
            if resolve(&base(to), name).as_ref() == Some(&target) {
                return original.to_owned();
            }
            let Some(next) = slash_path(&relative_path(&base(to), &target)) else {
                return original.to_owned();
            };
            let prefix = if root_relative { "/" } else { "" };
            if angled || (!typst && next.contains(char::is_whitespace)) {
                format!("<{prefix}{next}{suffix}>")
            } else {
                format!("{prefix}{next}{suffix}")
            }
        })
    }
}

fn replace_arguments(
    regex: &Regex,
    text: &str,
    mut replace: impl FnMut(&Captures<'_>, &str) -> String,
) -> String {
    regex
        .replace_all(text, |caps: &Captures<'_>| {
            let whole = &caps[0];
            let Some((whole_match, arg)) = caps.get(0).zip(caps.name("arg")) else {
                return whole.to_owned();
            };
            let start = arg.start() - whole_match.start();
            let end = arg.end() - whole_match.start();
            format!(
                "{}{}{}",
                &whole[..start],
                replace(caps, arg.as_str()),
                &whole[end..]
            )
        })
        .into_owned()
}

fn latex_path(
    raw: &str,
    cmd: &str,
    moves: &[(PathBuf, PathBuf)],
    known: &HashSet<PathBuf>,
) -> String {
    let name = raw.trim();
    let Some(path) = resolve(Path::new(""), name) else {
        return raw.to_owned();
    };
    let extensions: &[&str] = match cmd {
        "input" | "include" | "subfile" | "includestandalone" => &["tex"],
        "bibliography" | "addbibresource" => &["bib"],
        "includegraphics" => &["pdf", "png", "jpg", "jpeg", "eps", "svg"],
        "includesvg" => &["svg"],
        _ => &[],
    };
    let mut target = moved(&path, moves);
    if target == path && path.extension().is_none() && !known.contains(&path) {
        let mut targets = extensions
            .iter()
            .map(|ext| path.with_extension(ext))
            .filter(|p| known.contains(p))
            .map(|hit| {
                let mut next = moved(&hit, moves);
                if next.extension() == hit.extension() {
                    next.set_extension("");
                }
                next
            });
        if let Some(first) = targets.next()
            && targets.all(|other| other == first)
        {
            target = first;
        }
    }
    if target == path {
        return raw.to_owned();
    }
    let Some(out) = slash_path(&target) else {
        return raw.to_owned();
    };
    let start = raw.len() - raw.trim_start().len();
    format!("{}{out}{}", &raw[..start], &raw[start + name.len()..])
}

fn resolve(base: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.starts_with('@') || name.contains(['#', ':', '\\']) {
        return None;
    }
    let mut path = base.to_path_buf();
    for part in Path::new(name).components() {
        match part {
            Component::Normal(name) => path.push(name),
            Component::ParentDir if path.pop() => {}
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(path)
}

fn relative_path(base: &Path, target: &Path) -> PathBuf {
    let common = base
        .components()
        .zip(target.components())
        .take_while(|(a, b)| a == b)
        .count();
    let mut path = PathBuf::new();
    for _ in base.components().skip(common) {
        path.push("..");
    }
    path.extend(target.components().skip(common));
    if path.as_os_str().is_empty() {
        path.push(".");
    }
    path
}

/// Applies a plan after moving the files. Each document replacement is atomic. Rejects stale
/// content and links before starting; keeps a user's intervening edits intact.
pub fn apply_rewrite(root: &Path, updates: &[RefUpdate]) -> Result<(), CoreError> {
    let root = fs::canonicalize(root).map_err(|e| CoreError::io("couldn’t find", root, e))?;
    let mut files = Vec::with_capacity(updates.len());
    for update in updates {
        let path = root.join(&update.path);
        if !plain_relative(&update.path)
            || fs::canonicalize(&path).ok().as_ref() != Some(&path)
            || !fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file())
        {
            return Err(CoreError::refused(
                "Couldn’t update references",
                format!(
                    "“{}” is no longer a regular project file.",
                    update.path.display()
                ),
            ));
        }
        let before =
            fs::read_to_string(&path).map_err(|e| CoreError::io("couldn’t read", &path, e))?;
        if before != update.before {
            return Err(CoreError::refused(
                "Couldn’t update references",
                format!(
                    "“{}” changed since the move was planned.",
                    update.path.display()
                ),
            ));
        }
        files.push(path);
    }
    for (i, (path, update)) in files.iter().zip(updates).enumerate() {
        if let Err(error) = json::write_atomic(path, update.after.as_bytes()) {
            for (written, old) in files[..i].iter().zip(updates) {
                if fs::read(written).is_ok_and(|body| body == old.after.as_bytes()) {
                    let _ = json::write_atomic(written, old.before.as_bytes());
                }
            }
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn latex_rename_preserves_omissions_comments_and_spacing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        put(root, "sections/intro.tex", "");
        let before = r"\input{sections/intro}
\include{./sections/intro.tex}
\includestandalone[mode=build]{sections/intro}
% \subfile{sections/intro}
\% \subfile{ sections/intro }
\\input{sections/intro}
";
        let after = r"\input{sections/opening}
\include{sections/opening.tex}
\includestandalone[mode=build]{sections/opening}
% \subfile{sections/intro}
\% \subfile{ sections/opening }
\\input{sections/intro}
";
        put(root, "main.tex", before);
        for folder in [".git", ".spectrum", "target", "build"] {
            put(root, &format!("{folder}/ignored.tex"), before);
        }
        let from = Path::new("sections/intro.tex");
        let to = Path::new("sections/opening.tex");
        let updates = plan_rewrite(root, from, to).unwrap();
        assert_eq!(
            updates,
            [RefUpdate {
                path: "main.tex".into(),
                before: before.into(),
                after: after.into()
            }]
        );
        assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), before);
        fs::rename(root.join(from), root.join(to)).unwrap();
        apply_rewrite(root, &updates).unwrap();
        assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), after);
    }

    #[test]
    fn folder_move_updates_incoming_and_outgoing_typst_and_markdown_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        put(
            root,
            "chapters/part.typ",
            r#"#image("../assets/plot.png")
#include "sibling.typ"
#import "/chapters/sibling.typ": example
#bibliography("../refs.bib")
"#,
        );
        put(root, "chapters/sibling.typ", "");
        put(
            root,
            "main.typ",
            r#"#include "chapters/part.typ"
#import "chapters/sibling.typ": example
"#,
        );
        put(
            root,
            "chapters/readme.markdown",
            "![plot](../assets/plot.png#top) [chapter](part.typ) [site](https://example.org) [mail](mailto:name@example.org) [anchor](#heading)\n",
        );
        put(
            root,
            "index.md",
            "[chapter](chapters/part.typ?view=1#top)\n",
        );
        let from = Path::new("chapters");
        let to = Path::new("notes/drafts");
        let updates = plan_rewrite(root, from, to).unwrap();
        fs::create_dir(root.join("notes")).unwrap();
        fs::rename(root.join(from), root.join(to)).unwrap();
        apply_rewrite(root, &updates).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("notes/drafts/part.typ")).unwrap(),
            r#"#image("../../assets/plot.png")
#include "sibling.typ"
#import "/notes/drafts/sibling.typ": example
#bibliography("../../refs.bib")
"#
        );
        assert_eq!(
            fs::read_to_string(root.join("main.typ")).unwrap(),
            "#include \"notes/drafts/part.typ\"\n#import \"notes/drafts/sibling.typ\": example\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("notes/drafts/readme.markdown")).unwrap(),
            "![plot](../../assets/plot.png#top) [chapter](part.typ) [site](https://example.org) [mail](mailto:name@example.org) [anchor](#heading)\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("index.md")).unwrap(),
            "[chapter](notes/drafts/part.typ?view=1#top)\n"
        );
    }

    #[test]
    fn bibliographies_rewrite_and_ambiguous_extensionless_graphics_stay_put() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for file in ["refs/a.bib", "refs/plot.pdf", "refs/plot.png"] {
            put(root, file, "");
        }
        put(
            root,
            "main.ltx",
            r"\bibliography{refs/a, other}\addbibresource{refs/a.bib}\includegraphics[width=2cm]{refs/plot}\includegraphics{refs/plot.pdf}",
        );
        let from = Path::new("refs/a.bib");
        let to = Path::new("bib/b.bib");
        let updates = plan_rewrite(root, from, to).unwrap();
        assert!(
            updates[0]
                .after
                .starts_with(r"\bibliography{bib/b, other}\addbibresource{bib/b.bib}")
        );
        let updates = plan_rewrite(
            root,
            Path::new("refs/plot.pdf"),
            Path::new("figures/new.pdf"),
        )
        .unwrap();
        assert!(
            updates[0].after.ends_with(
                r"\includegraphics[width=2cm]{refs/plot}\includegraphics{figures/new.pdf}"
            )
        );
        put(root, "main.ltx", "Changed by the user");
        assert!(apply_rewrite(root, &updates).is_err());
        assert_eq!(
            fs::read_to_string(root.join("main.ltx")).unwrap(),
            "Changed by the user"
        );
    }
}
