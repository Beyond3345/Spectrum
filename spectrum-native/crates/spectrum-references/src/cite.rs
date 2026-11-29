//! A citation as the open document writes it (2.8's `formatCitation`): the command the main file's packages call
//! for (`\parencite`, `\citep`, `\cite`), Typst's `@key` or `#cite(…)`, pandoc's `[@key]`, with a page, pages,
//! chapter or section locator on the last key.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::text::{escape_tex_text, re};

/// Where in the work a citation points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocatorKind {
    Page,
    Pages,
    Chapter,
    Section,
}

impl LocatorKind {
    pub const ALL: [Self; 4] = [Self::Page, Self::Pages, Self::Chapter, Self::Section];

    pub fn label(self) -> &'static str {
        match self {
            Self::Page => "Page (p.)",
            Self::Pages => "Pages (pp.)",
            Self::Chapter => "Chapter (Ch.)",
            Self::Section => "Section (§)",
        }
    }

    /// What the value box shows as an example.
    pub fn example(self) -> &'static str {
        match self {
            Self::Pages => "42--45",
            Self::Section => "3.2",
            _ => "42",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locator {
    pub kind: LocatorKind,
    pub value: String,
}

/// The document's citation syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CiteSyntax {
    Latex,
    Typst,
    Markdown,
}

impl CiteSyntax {
    pub fn from_path(path: &Path) -> Self {
        match path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .as_deref()
        {
            Some("typ") => Self::Typst,
            Some("md" | "markdown" | "qmd" | "rmd") => Self::Markdown,
            _ => Self::Latex,
        }
    }
}

static BIBLATEX: LazyLock<Regex> = LazyLock::new(|| {
    re(r"\\addbibresource\b|\\(?:usepackage|RequirePackage)(?:\s*\[[^\]]*\])?\s*\{biblatex\}")
});
static NATBIB: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\usepackage(?:\s*\[[^\]]*\])?\s*\{natbib\}"));
static RANGE: LazyLock<Regex> = LazyLock::new(|| re(r"\s*[-–—]+\s*"));

/// The main file's text without its comments.
fn without_comments(source: &str) -> String {
    source
        .lines()
        .map(|line| {
            let b = line.as_bytes();
            let mut i = 0;
            while i < b.len() {
                match b[i] {
                    b'\\' => i += 2,
                    b'%' => return &line[..i],
                    _ => i += 1,
                }
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The citation command the main file's packages call for: `\parencite`, `\citep` or `\cite`.
pub fn citation_command(main_source: &str) -> &'static str {
    let text = without_comments(main_source);
    if BIBLATEX.is_match(&text) {
        "\\parencite"
    } else if NATBIB.is_match(&text) {
        "\\citep"
    } else {
        "\\cite"
    }
}

fn typst_label(key: &str) -> String {
    if key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-'))
    {
        format!("<{key}>")
    } else {
        format!("label({})", serde_json::Value::String(key.to_owned()))
    }
}

/// The citation of `keys` (`command` for LaTeX), the locator on the last key when it has a value.
pub fn format_citation(
    syntax: CiteSyntax,
    command: &str,
    keys: &[String],
    locator: Option<&Locator>,
) -> String {
    let on = locator.filter(|l| !l.value.trim().is_empty());
    let value = on.map(|l| l.value.trim()).unwrap_or_default();
    match syntax {
        CiteSyntax::Typst => {
            let plain = |key: &String| {
                let label = typst_label(key);
                if label.starts_with('<') {
                    format!("@{key}")
                } else {
                    format!("#cite({label})")
                }
            };
            let Some(l) = on else {
                return keys.iter().map(plain).collect::<Vec<_>>().join(" ");
            };
            let word = match l.kind {
                LocatorKind::Page => "p. ",
                LocatorKind::Pages => "pp. ",
                LocatorKind::Chapter => "Ch. ",
                LocatorKind::Section => "§ ",
            };
            let supplement: String = format!("{word}{}", RANGE.replace_all(value, "–"))
                .chars()
                .flat_map(|c| {
                    let escape = matches!(
                        c,
                        '\\' | '[' | ']' | '#' | '*' | '_' | '$' | '@' | '<' | '>' | '`'
                    );
                    escape.then_some('\\').into_iter().chain([c])
                })
                .collect();
            let (last, rest) = keys
                .split_last()
                .map_or((None, &[][..]), |(l, r)| (Some(l), r));
            rest.iter()
                .map(plain)
                .chain(
                    last.map(|k| format!("#cite({}, supplement: [{supplement}])", typst_label(k))),
                )
                .collect::<Vec<_>>()
                .join(" ")
        }
        CiteSyntax::Markdown => {
            let cites = keys
                .iter()
                .map(|k| format!("@{k}"))
                .collect::<Vec<_>>()
                .join("; ");
            match on {
                Some(l) => {
                    let word = match l.kind {
                        LocatorKind::Page => "p. ",
                        LocatorKind::Pages => "pp. ",
                        LocatorKind::Chapter => "chap. ",
                        LocatorKind::Section => "sec. ",
                    };
                    format!("[{cites}, {word}{}]", RANGE.replace_all(value, "-"))
                }
                None => format!("[{cites}]"),
            }
        }
        CiteSyntax::Latex => {
            let note = on.map_or_else(String::new, |l| {
                let word = match l.kind {
                    LocatorKind::Page => "p.~",
                    LocatorKind::Pages => "pp.~",
                    LocatorKind::Chapter => "Ch.~",
                    LocatorKind::Section => "\\S~",
                };
                let dashed = escape_tex_text(&RANGE.replace_all(value, "-")).replace('-', "--");
                let mut tidy = dashed;
                while tidy.contains("---") {
                    tidy = tidy.replace("---", "--");
                }
                format!("[{word}{tidy}]")
            });
            format!("{command}{note}{{{}}}", keys.join(","))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(k: &[&str]) -> Vec<String> {
        k.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn commands_follow_the_main_files_packages() {
        assert_eq!(
            citation_command("\\usepackage[style=apa]{biblatex}"),
            "\\parencite"
        );
        assert_eq!(citation_command("\\usepackage[round]{natbib}"), "\\citep");
        assert_eq!(
            citation_command("% \\usepackage{natbib}\n\\usepackage{graphicx}"),
            "\\cite"
        );
    }

    #[test]
    fn locators_in_each_syntax() {
        let pages = Locator {
            kind: LocatorKind::Pages,
            value: "42 - 45".into(),
        };
        assert_eq!(
            format_citation(
                CiteSyntax::Latex,
                "\\parencite",
                &keys(&["Knuth1984"]),
                Some(&pages)
            ),
            "\\parencite[pp.~42--45]{Knuth1984}"
        );
        assert_eq!(
            format_citation(CiteSyntax::Latex, "\\cite", &keys(&["a", "b"]), None),
            "\\cite{a,b}"
        );
        assert_eq!(
            format_citation(CiteSyntax::Typst, "", &keys(&["a", "b c"]), None),
            "@a #cite(label(\"b c\"))"
        );
        assert_eq!(
            format_citation(
                CiteSyntax::Typst,
                "",
                &keys(&["a", "Knuth1984"]),
                Some(&pages)
            ),
            "@a #cite(<Knuth1984>, supplement: [pp. 42–45])"
        );
        let section = Locator {
            kind: LocatorKind::Section,
            value: "3.2".into(),
        };
        assert_eq!(
            format_citation(CiteSyntax::Markdown, "", &keys(&["a", "b"]), Some(&section)),
            "[@a; @b, sec. 3.2]"
        );
        assert_eq!(
            format_citation(CiteSyntax::Latex, "\\cite", &keys(&["a"]), Some(&section)),
            "\\cite[\\S~3.2]{a}"
        );
    }
}
