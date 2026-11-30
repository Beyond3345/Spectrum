//! The outline of a whole document: the files a LaTeX or Typst file pulls in (2.8.1's
//! `documentOutline` and `typstDocumentOutline`), and float numbers in reading order.

use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::{Language, OutlineItem, OutlineKind};

#[allow(
    clippy::unwrap_used,
    reason = "constant patterns, checked by the tests"
)]
static LATEX_INPUT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\\(?:input|include|subfile)\s*\{([^}]+)\}|\\(?:sub)?import\*?\s*\{([^}]*)\}\s*\{([^}]+)\}",
    )
    .unwrap()
});
#[allow(
    clippy::unwrap_used,
    reason = "a constant pattern, checked by the tests"
)]
static TYPST_INCLUDE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"#include\s+"([^"]+)""#).unwrap());

/// A file pulled in: where in the including file, and the name as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Include {
    pub offset: usize,
    pub name: String,
}

/// A LaTeX line without its `%` comment (`\%` stays).
fn latex_code(line: &str) -> &str {
    let mut slashes = 0;
    for (i, b) in line.bytes().enumerate() {
        if b == b'%' && slashes % 2 == 0 {
            return &line[..i];
        }
        slashes = if b == b'\\' { slashes + 1 } else { 0 };
    }
    line
}

/// A Typst line without its comments; `block` carries a `/* */` over lines.
fn typst_code(line: &str, block: &mut bool) -> String {
    let mut out = String::new();
    let mut rest = line;
    loop {
        if *block {
            let Some(end) = rest.find("*/") else {
                return out;
            };
            *block = false;
            rest = &rest[end + 2..];
            continue;
        }
        let open = rest.find("/*");
        match rest.find("//") {
            Some(c) if open.is_none_or(|o| c < o) => {
                out.push_str(&rest[..c]);
                return out;
            }
            _ => {}
        }
        let Some(open) = open else {
            out.push_str(rest);
            return out;
        };
        out.push_str(&rest[..open]);
        *block = true;
        rest = &rest[open + 2..];
    }
}

/// The files `text` pulls in, in order: LaTeX's `\input`, `\include`, `\subfile` and `\import`;
/// Typst's `#include "…"` (outside raw blocks and comments).
pub fn includes(language: Language, text: &str) -> Vec<Include> {
    let mut out = Vec::new();
    let mut offset = 0;
    let (mut fence, mut block) = (false, false);
    for line in text.split('\n') {
        match language {
            Language::Latex => {
                for c in LATEX_INPUT.captures_iter(latex_code(line)) {
                    let name = c.get(1).map_or_else(
                        || {
                            let dir = c.get(2).map_or("", |m| m.as_str().trim());
                            let dir = dir.trim_end_matches('/');
                            let file = c.get(3).map_or("", |m| m.as_str().trim());
                            if dir.is_empty() {
                                file.to_owned()
                            } else {
                                format!("{dir}/{file}")
                            }
                        },
                        |m| m.as_str().trim().to_owned(),
                    );
                    out.push(Include {
                        offset: offset + c.get(0).map_or(0, |m| m.start()),
                        name,
                    });
                }
            }
            Language::Typst => {
                if line.trim_start().starts_with("```") {
                    fence = !fence;
                }
                if !fence {
                    let code = typst_code(line, &mut block);
                    for c in TYPST_INCLUDE.captures_iter(&code) {
                        // where the line has it, as 2.8 did: the code lost its comments
                        out.push(Include {
                            offset: offset + line.find(&c[0]).unwrap_or(0),
                            name: c[1].to_owned(),
                        });
                    }
                }
            }
            Language::Markdown | Language::Bibtex => return out,
        }
        offset += line.len() + 1;
    }
    out
}

/// `a/./b/../c` as `a/c`; a `..` past the root is dropped.
pub(crate) fn normalise(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(p) => out.push(p),
            Component::ParentDir => {
                out.pop();
            }
            _ => {}
        }
    }
    out
}

/// The quoted string at `pos` on its line in Typst (`#include`, `image`, `read`…), without its
/// quotes: 2.8's `typstPathAt`; resolve it with [`resolve_include`].
pub fn typst_string_at(text: &str, pos: usize) -> Option<&str> {
    let pos = pos.min(text.len());
    let start = text[..pos].rfind('\n').map_or(0, |i| i + 1);
    let end = text[pos..].find('\n').map_or(text.len(), |i| pos + i);
    let line = &text[start..end];
    let mut from = 0;
    while let Some(open) = line[from..].find('"').map(|i| from + i) {
        let close = open + 1 + line[open + 1..].find(['"', '\\'])?;
        if line.as_bytes()[close] == b'\\' {
            // an escape: 2.8's pattern skips strings that hold one
            from = close + 1 + line[close + 1..].find('"')? + 1;
            continue;
        }
        if close > open + 1 && start + open <= pos && pos <= start + close + 1 {
            return Some(&line[open + 1..close]);
        }
        from = close + 1;
    }
    None
}

/// The project file an include names, if the project has it. LaTeX names are looked up from the
/// main file's folder, then the root, `.tex` added unless written; Typst's from the including
/// file's folder, or the root for a name starting with `/`.
pub fn resolve_include<S: std::hash::BuildHasher>(
    language: Language,
    including: &Path,
    main: &Path,
    name: &str,
    files: &HashSet<PathBuf, S>,
) -> Option<PathBuf> {
    #[allow(clippy::single_match_else, reason = "two languages")]
    match language {
        Language::Typst => {
            let path = match name.strip_prefix('/') {
                Some(rooted) => normalise(Path::new(rooted)),
                None => normalise(&including.parent().unwrap_or(Path::new("")).join(name)),
            };
            files.contains(&path).then_some(path)
        }
        _ => {
            let dir = main.parent().unwrap_or(Path::new(""));
            let name = name.strip_prefix("./").unwrap_or(name);
            let mut tries = vec![
                dir.join(format!("{name}.tex")),
                PathBuf::from(format!("{name}.tex")),
            ];
            if name.to_ascii_lowercase().ends_with(".tex") {
                tries.extend([dir.join(name), PathBuf::from(name)]);
            }
            tries
                .into_iter()
                .map(|p| normalise(&p))
                .find(|p| files.contains(p))
        }
    }
}

/// One file's outline with the outlines of the files it pulls in spliced in where they are
/// pulled in, as `file` items. `outline_of` gives a file's own outline and includes (once each:
/// a file pulled in twice, or pulling itself in, is read once).
pub fn document_outline(
    root: &Path,
    own: Vec<OutlineItem>,
    root_includes: Vec<(usize, PathBuf)>,
    mut outline_of: impl FnMut(&Path) -> Option<(Vec<OutlineItem>, Vec<(usize, PathBuf)>)>,
) -> Vec<OutlineItem> {
    let mut seen = HashSet::from([root.to_path_buf()]);
    let mut out = Vec::new();
    splice(own, root_includes, &mut seen, &mut outline_of, &mut out);
    // a float sits one level below the heading before it, across files too
    let mut level = 0;
    for item in &mut out {
        match item.kind {
            OutlineKind::Heading => level = item.level,
            OutlineKind::Float => item.level = level + 1,
            OutlineKind::Entry => {}
        }
    }
    out
}

type OutlineOf<'a> = dyn FnMut(&Path) -> Option<(Vec<OutlineItem>, Vec<(usize, PathBuf)>)> + 'a;

fn splice(
    items: Vec<OutlineItem>,
    mut includes: Vec<(usize, PathBuf)>,
    seen: &mut HashSet<PathBuf>,
    outline_of: &mut OutlineOf<'_>,
    out: &mut Vec<OutlineItem>,
) {
    includes.sort_by_key(|(at, _)| *at);
    let mut includes = includes.into_iter().peekable();
    for item in items {
        while let Some((_, file)) = includes.next_if(|(at, _)| *at < item.range.start) {
            pull_in(&file, seen, outline_of, out);
        }
        out.push(item);
    }
    for (_, file) in includes {
        pull_in(&file, seen, outline_of, out);
    }
}

fn pull_in(
    file: &Path,
    seen: &mut HashSet<PathBuf>,
    outline_of: &mut OutlineOf<'_>,
    out: &mut Vec<OutlineItem>,
) {
    if !seen.insert(file.to_path_buf()) {
        return;
    }
    let Some((items, includes)) = outline_of(file) else {
        return;
    };
    let items = items
        .into_iter()
        .map(|mut i| {
            i.file.get_or_insert_with(|| file.to_path_buf());
            i
        })
        .collect();
    splice(items, includes, seen, outline_of, out);
}

/// Numbers the floats in reading order, each kind counted on its own ("Figure: x" becomes
/// "Figure 2: x"). In a LaTeX document with chapters the numbers start again in each chapter and
/// read "3.2", as the report and book classes number them.
pub fn number_floats(items: &mut [OutlineItem], language: Language) {
    let chapters = language == Language::Latex
        && items
            .iter()
            .any(|i| i.kind == OutlineKind::Heading && i.level == 1);
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut chapter = 0;
    for item in items {
        match item.kind {
            OutlineKind::Heading if chapters && item.level == 1 => {
                chapter += 1;
                counts.clear();
            }
            OutlineKind::Float => {
                let Some((kind, caption)) = item.title.split_once(": ") else {
                    continue;
                };
                // already numbered by the last compile (TexLab's "Figure 2: …"): counted, kept
                if let Some((name, _)) = kind.split_once(' ') {
                    *counts.entry(name.to_owned()).or_default() += 1;
                    continue;
                }
                let n = counts.entry(kind.to_owned()).or_default();
                *n += 1;
                let number = if chapters {
                    format!("{chapter}.{n}")
                } else {
                    n.to_string()
                };
                item.title = format!("{kind} {number}: {caption}");
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Buffer, Syntax};

    fn outline(language: Language, text: &str) -> Vec<OutlineItem> {
        let buffer = Buffer::from_text(text);
        let mut syntax = Syntax::new(language, &buffer);
        syntax.parse(&buffer);
        syntax.outline(&buffer)
    }

    #[test]
    fn the_quoted_string_under_a_click() {
        let text = "#import \"lib.typ\": f\n#image(\"fig/a.png\", alt: \"a \\\"b\\\"\") \"x\"";
        let at = |needle: &str| typst_string_at(text, text.find(needle).unwrap());
        assert_eq!(at("lib.typ"), Some("lib.typ"));
        assert_eq!(at("a.png"), Some("fig/a.png"));
        assert_eq!(at("alt"), None);
        assert_eq!(at("\"x\""), Some("x"));
        assert_eq!(at("#import"), None);
        let files: HashSet<PathBuf> = ["chapters/fig/a.png", "lib.typ"]
            .iter()
            .map(PathBuf::from)
            .collect();
        assert_eq!(
            resolve_include(
                Language::Typst,
                Path::new("chapters/one.typ"),
                Path::new("main.typ"),
                "fig/a.png",
                &files
            ),
            Some(PathBuf::from("chapters/fig/a.png"))
        );
    }

    #[test]
    fn latex_includes_skip_comments() {
        let text = "\\input{a}\n% \\input{old}\n\\include{chapters/one} 50\\% \\subfile{b}\n\\import{dir/}{c.tex}";
        let got: Vec<_> = includes(Language::Latex, text)
            .into_iter()
            .map(|i| i.name)
            .collect();
        assert_eq!(got, ["a", "chapters/one", "b", "dir/c.tex"]);
        assert_eq!(includes(Language::Latex, text)[1].offset, 24);
    }

    #[test]
    fn typst_includes_skip_raw_and_comments() {
        let text = "#include \"a.typ\"\n// #include \"x.typ\"\n```\n#include \"y.typ\"\n```\n/* #include \"z.typ\" */ #include \"../b.typ\"";
        let got: Vec<_> = includes(Language::Typst, text)
            .into_iter()
            .map(|i| i.name)
            .collect();
        assert_eq!(got, ["a.typ", "../b.typ"]);
    }

    #[test]
    fn includes_resolve_as_the_compile_does() {
        let files: HashSet<PathBuf> = [
            "paper/main.tex",
            "paper/intro.tex",
            "outro.tex",
            "doc/ch/a.typ",
            "b.typ",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        let main = Path::new("paper/main.tex");
        let latex = |name| resolve_include(Language::Latex, main, main, name, &files);
        assert_eq!(latex("intro"), Some("paper/intro.tex".into()));
        assert_eq!(latex("./intro.tex"), Some("paper/intro.tex".into()));
        assert_eq!(latex("outro"), Some("outro.tex".into()));
        assert_eq!(latex("missing"), None);
        let typst = |name| {
            resolve_include(
                Language::Typst,
                Path::new("doc/main.typ"),
                Path::new("doc/main.typ"),
                name,
                &files,
            )
        };
        assert_eq!(typst("ch/a.typ"), Some("doc/ch/a.typ".into()));
        assert_eq!(typst("../b.typ"), Some("b.typ".into()));
        assert_eq!(typst("/b.typ"), Some("b.typ".into()));
    }

    #[test]
    fn the_outline_follows_the_includes_in_place() {
        let main = "\\section{One}\n\\input{a}\n\\section{Three}\n\\input{a}\n\\input{self}";
        let a = "\\section{Two}\n\\begin{figure}\n\\caption{Pic}\n\\end{figure}";
        let own = outline(Language::Latex, main);
        let inc = |text: &str, from: &Path| -> Vec<(usize, PathBuf)> {
            includes(Language::Latex, text)
                .into_iter()
                .map(|i| (i.offset, from.with_file_name(format!("{}.tex", i.name))))
                .collect()
        };
        let root = Path::new("main.tex");
        let got = document_outline(root, own, inc(main, root), |p| match p.to_str()? {
            "a.tex" => Some((outline(Language::Latex, a), inc(a, p))),
            "self.tex" => Some((outline(Language::Latex, main), vec![(0, root.into())])),
            _ => None,
        });
        let titles: Vec<_> = got
            .iter()
            .map(|i| (i.title.as_str(), i.file.clone()))
            .collect();
        assert_eq!(
            titles,
            [
                ("One", None),
                ("Two", Some("a.tex".into())),
                ("Figure: Pic", Some("a.tex".into())),
                ("Three", None),
                ("One", Some("self.tex".into())),
                ("Three", Some("self.tex".into())),
            ]
        );
        assert_eq!(got[2].level, got[1].level + 1);
    }

    #[test]
    fn floats_are_numbered_by_kind() {
        let text = "\\section{A}\n\\begin{figure}\\caption{x}\\end{figure}\n\\begin{table}\\caption{t}\\end{table}\n\\begin{figure}\\caption{y}\\begin{subfigure}{1cm}\\caption{sub}\\end{subfigure}\\end{figure}";
        let mut items = outline(Language::Latex, text);
        number_floats(&mut items, Language::Latex);
        let titles: Vec<_> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["A", "Figure 1: x", "Table 1: t", "Figure 2: y"]);

        let text = "\\chapter{A}\n\\begin{figure}\\caption{x}\\end{figure}\n\\chapter{B}\n\\begin{figure}\\caption{y}\\end{figure}";
        let mut items = outline(Language::Latex, text);
        number_floats(&mut items, Language::Latex);
        assert_eq!(items[1].title, "Figure 1.1: x");
        assert_eq!(items[3].title, "Figure 2.1: y");

        let text = "= A\n#figure(image(\"a.png\"), caption: [x])\n#figure(table(columns: 1)[a], caption: [t])\n= B\n#figure(image(\"b.png\"), caption: [y])";
        let mut items = outline(Language::Typst, text);
        number_floats(&mut items, Language::Typst);
        let titles: Vec<_> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            titles,
            ["A", "Figure 1: x", "Table 1: t", "B", "Figure 2: y"]
        );
        // numbered already (TexLab's after a compile): kept, and counted for the ones after
        let mut items = outline(Language::Typst, text);
        items[1].title = "Figure 1: x".into();
        number_floats(&mut items, Language::Typst);
        assert_eq!(items[1].title, "Figure 1: x");
        assert_eq!(items[4].title, "Figure 2: y");
    }
}
