//! What a conversion back to LaTeX reads from the project and its record: the LaTeX each
//! picture's PDF was drawn from, and the class the document had.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::js::{number, round, trim};
use crate::latex_read::environments;
use crate::service::common::preamble_commands;
use crate::tex::read_rel;
use crate::to_latex::{Facts, SourceClass, TexSource, latex_paper, re};

static STANDALONE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s*\\documentclass\s*(?:\[[^\]]*\])?\s*\{standalone\}"));
static NOT_FOR_FIGURE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\\documentclass|^\\setlength\s*\{\\(?:textwidth|linewidth)\}"));
static FIRST_ENV: LazyLock<Regex> = LazyLock::new(|| re(r"^\\begin\{([A-Za-z]+\*?)\}"));
static POINTS: LazyLock<Regex> = LazyLock::new(|| re(r"^\d+pt$"));
static PAPER: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:a4|a5|letter)paper$"));

const BEGIN: &str = "\\begin{document}";

/// A path with its extension (of three letters, any case) swapped: `a.TEX` as `a.pdf`; None when
/// it doesn't end with `from`.
pub(super) fn swap_extension(path: &str, from: &str, to: &str) -> Option<String> {
    let cut = path.len().checked_sub(from.len())?;
    path.get(cut..)
        .filter(|end| end.eq_ignore_ascii_case(from))
        .map(|_| format!("{}{to}", &path[..cut]))
}

/// What each PDF with a standalone LaTeX document beside it was drawn from, for a figure that
/// shows the PDF: the TikZ a figure held, which the record says the converter took out of it, or
/// the document to include; each with the preamble lines it needs. The TikZ is the file's as it
/// is now, edits and all.
pub(super) fn tex_sources(
    root: &Path,
    files: &BTreeSet<String>,
    record: Option<&Value>,
) -> BTreeMap<String, TexSource> {
    let mut out = BTreeMap::new();
    let taken_pictures = record
        .and_then(|r| r.get("pictures"))
        .and_then(Value::as_array);
    for tex in files {
        let Some(pdf) = swap_extension(tex, ".tex", ".pdf").filter(|pdf| files.contains(pdf))
        else {
            continue;
        };
        let text = read_rel(root, tex).unwrap_or_default();
        let (Some(begin), Some(end)) = (text.find(BEGIN), text.rfind("\\end{document}")) else {
            continue;
        };
        if !STANDALONE.is_match(&text) || end < begin {
            continue;
        }
        let body = trim(&text[begin + BEGIN.len()..end]);
        let preamble: Vec<String> = preamble_commands(&text[..begin])
            .into_iter()
            .filter(|c| !NOT_FOR_FIGURE.is_match(c))
            .collect();
        let whole = FIRST_ENV.captures(body).is_some_and(|m| {
            let env = &m[1];
            environments(body, &[env]).len() == 1 && body.ends_with(&format!("\\end{{{env}}}"))
        });
        let taken = taken_pictures.is_some_and(|pictures| {
            pictures.iter().any(|p| {
                let kind = p.get("kind").and_then(Value::as_str).unwrap_or("");
                p.get("source").and_then(Value::as_str) == Some(tex)
                    && !kind.is_empty()
                    && kind != "standalone"
            })
        });
        let source = if taken && whole {
            TexSource {
                picture: Some(body.to_owned()),
                standalone: None,
                preamble,
            }
        } else {
            TexSource {
                picture: None,
                standalone: swap_extension(tex, ".tex", ""),
                preamble,
            }
        };
        out.insert(pdf, source);
    }
    out
}

/// The LaTeX class and options the record has, with the size and paper the Typst sets now; None
/// when the Typst no longer agrees on chapters (an article made a report, or the other way), so
/// the Typst decides.
pub(super) fn source_class(source: Option<&Value>, facts: &Facts) -> Option<SourceClass> {
    let source = source?;
    let class = source
        .get("class")
        .and_then(Value::as_str)
        .filter(|c| !c.is_empty())?;
    if matches!(class, "report" | "book") != facts.report {
        return None;
    }
    let size = format!("{}pt", number(round(facts.size)));
    let paper = latex_paper(&facts.paper).unwrap_or_else(|| "a4paper".to_owned());
    let mut options: Vec<String> = source
        .get("options")
        .and_then(Value::as_array)
        .map(|options| {
            options
                .iter()
                .filter_map(Value::as_str)
                .map(|o| {
                    if POINTS.is_match(o) {
                        size.clone()
                    } else if PAPER.is_match(o) {
                        paper.clone()
                    } else {
                        o.to_owned()
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    if size != "10pt" && !options.contains(&size) {
        options.insert(0, size);
    }
    for (option, on) in [
        ("landscape", facts.landscape),
        ("twocolumn", facts.two_columns),
    ] {
        if on && !options.iter().any(|o| o == option) {
            options.push(option.to_owned());
        }
    }
    Some(SourceClass {
        name: class.to_owned(),
        options,
    })
}

/// A figure's body as markup for a page of its own: content as it is, code (`rect(…)`, a call)
/// as `#code`.
pub(super) fn content_of_body(body: &str) -> String {
    let v = trim(body);
    if v.starts_with('[') {
        let mut inside = v.chars();
        inside.next();
        inside.next_back();
        inside.as_str().to_owned()
    } else {
        format!("#{v}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::to_latex::typst_facts;

    #[test]
    fn a_pictures_tikz_and_the_class_come_from_the_record() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("diagrams")).unwrap();
        let tikz = "\\begin{tikzpicture}\n  \\draw (0,0) -- (1,1);\n\\end{tikzpicture}";
        for name in ["a", "b"] {
            std::fs::write(
                dir.path().join(format!("diagrams/{name}.tex")),
                format!(
                    "\\documentclass[tikz]{{standalone}}\n\\usepackage{{tikz}} % drawing\n\\begin{{document}}\n{tikz}\n\\end{{document}}\n"
                ),
            )
            .unwrap();
        }
        let files: BTreeSet<String> = [
            "diagrams/a.tex",
            "diagrams/a.pdf",
            "diagrams/b.tex",
            "diagrams/b.pdf",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let record =
            serde_json::json!({ "pictures": [{ "source": "diagrams/a.tex", "kind": "tikz" }] });
        let sources = tex_sources(dir.path(), &files, Some(&record));
        assert_eq!(sources["diagrams/a.pdf"].picture.as_deref(), Some(tikz));
        assert_eq!(sources["diagrams/a.pdf"].preamble, ["\\usepackage{tikz}"]);
        assert_eq!(
            sources["diagrams/b.pdf"].standalone.as_deref(),
            Some("diagrams/b")
        );

        let mut facts = typst_facts();
        facts.size = 12.0;
        let source =
            serde_json::json!({ "class": "article", "options": ["11pt", "a4paper", "twoside"] });
        let class = source_class(Some(&source), &facts).unwrap();
        assert_eq!(class.options, ["12pt", "a4paper", "twoside"]);
        facts.report = true;
        assert!(source_class(Some(&source), &facts).is_none());
        assert_eq!(content_of_body(" [a #b] "), "a #b");
        assert_eq!(content_of_body("rect(width: 1mm)"), "#rect(width: 1mm)");
    }
}
