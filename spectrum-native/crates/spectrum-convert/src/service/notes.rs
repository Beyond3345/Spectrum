//! `conversion/notes.md`: the checks, the pictures kept as PDF and every rule that was
//! approximated, with its file and line. 2.8's `convertService.js` "The notes".

use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::checks::{Checks, Count, UseCheck};
use super::common::APP_VERSION;
use crate::ConvertError;

/// Something the conversion approximated or left out, where it is in the source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub file: String,
    pub line: Option<usize>,
    pub text: String,
}

impl Note {
    pub(crate) fn new(
        file: impl Into<String>,
        line: Option<usize>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            file: file.into(),
            line,
            text: text.into(),
        }
    }
}

/// `n word` or `n words`.
pub(crate) fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// The first 20 words of a list, and how many more.
fn some_words(lost: &[String]) -> String {
    let shown = lost.iter().take(20).cloned().collect::<Vec<_>>().join(", ");
    if lost.len() > 20 {
        format!("{shown} and {} more", lost.len() - 20)
    } else {
        shown
    }
}

/// The note that words of the original are missing from the conversion, which the word check found.
pub(crate) fn lost_note(lost: &[String], doc: &str, from: &str, to: &str) -> Note {
    Note::new(
        doc,
        None,
        format!(
            "The {to} lacks {} the {from} has: {}. Check that no text was left out.",
            if lost.len() == 1 { "a word" } else { "words" },
            some_words(lost)
        ),
    )
}

/// What `write_notes` writes about.
pub(crate) struct NotesInput<'a> {
    pub from: &'a str,
    pub to: &'a str,
    pub source: &'a str,
    pub out: &'a str,
    pub checks: &'a Checks,
    pub notes: &'a [Note],
    pub pictures: &'a [String],
    /// The user's own date.
    pub today: &'a str,
}

fn of(c: &UseCheck) -> String {
    if c.source == 0 {
        "none to keep".to_owned()
    } else {
        format!("{} of {} kept", c.kept, c.source)
    }
}

fn shown(n: Option<usize>) -> String {
    n.map_or_else(|| "unknown".to_owned(), |n| n.to_string())
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a share between 0 and 1, as a per cent"
)]
fn per_cent(x: f64) -> i64 {
    crate::js::round(x * 100.0) as i64
}

/// The Floats cell: each kind with its counts.
fn floats_cell(checks: &Checks, from: &str, to: &str) -> String {
    let floats: Vec<String> = checks
        .floats_in_order()
        .into_iter()
        .filter(|(_, f)| f.source.unwrap_or(0) > 0 || f.output.unwrap_or(0) > 0)
        .map(|(kind, f): (&str, Count)| {
            if f.output == f.source {
                plural(f.source.unwrap_or(0), kind)
            } else {
                format!(
                    "{kind}: {} in the {from}, {} in the {to}",
                    shown(f.source),
                    shown(f.output)
                )
            }
        })
        .collect();
    if floats.is_empty() {
        "none".to_owned()
    } else {
        floats.join(", ")
    }
}

/// The Words cell.
fn words_cell(checks: &Checks) -> String {
    let w = &checks.words;
    let mut words = format!("{} per cent of the words", per_cent(w.coverage));
    if let Some(lowest) = w.lowest_section {
        let _ = write!(
            words,
            ", at least {} per cent in each section",
            per_cent(lowest)
        );
    }
    if !w.lost.is_empty() {
        let _ = write!(words, "; missing: {}", some_words(&w.lost));
    }
    words
}

/// The Compiles cell.
fn compiles_cell(checks: &Checks) -> String {
    if !checks.compiles {
        return format!(
            "no: {}",
            checks
                .diagnostics
                .iter()
                .find(|d| d.severity == "error")
                .map_or("see the compile log", |d| d.message.as_str())
        );
    }
    if checks.diagnostics.is_empty() {
        "yes, with no errors or warnings".to_owned()
    } else {
        format!("yes, with {}", plural(checks.diagnostics.len(), "warning"))
    }
}

/// The text of `conversion/notes.md`.
pub(crate) fn notes_text(input: &NotesInput<'_>) -> String {
    let NotesInput {
        from,
        to,
        source,
        out,
        checks,
        notes,
        pictures,
        today,
    } = input;
    let floats = floats_cell(checks, from, to);
    let words = words_cell(checks);
    let compiles = compiles_cell(checks);
    let missing = |label: &str, list: &[String]| {
        if list.is_empty() {
            String::new()
        } else {
            format!(" ({label}: {})", list.join(", "))
        }
    };
    let equations = if checks.equations.output == checks.equations.source {
        shown(checks.equations.source)
    } else {
        format!(
            "{} in the {from}, {} in the {to}",
            shown(checks.equations.source),
            shown(checks.equations.output)
        )
    };
    let labels = if checks.labels.source == 0 {
        "none to keep".to_owned()
    } else {
        format!("{} of {} kept", checks.labels.kept, checks.labels.source)
    };
    let mut lines = vec![
        "# Conversion notes".to_owned(),
        String::new(),
        format!(
            "Spectrum {APP_VERSION} converted this project from {from} ({source}) to {to} ({out}) on {today}. The original project was not changed.",
        ),
        String::new(),
        "## Checks".to_owned(),
        String::new(),
        "| Check | Result |".to_owned(),
        "| --- | --- |".to_owned(),
        format!("| Compiles | {compiles} |"),
        format!(
            "| Labels | {labels}{} |",
            missing("missing", &checks.labels.missing)
        ),
        format!(
            "| References | {}{} |",
            of(&checks.references),
            missing("lost", &checks.references.lost)
        ),
        format!(
            "| Citations | {}{} |",
            of(&checks.citations),
            missing("lost", &checks.citations.lost)
        ),
        format!("| Numbered equations | {equations} |"),
        format!("| Floats | {floats} |"),
        format!("| Words | {words} |"),
    ];
    if !checks.diagnostics.is_empty() {
        lines.extend([
            String::new(),
            "### Compile messages".to_owned(),
            String::new(),
        ]);
        for d in &checks.diagnostics {
            let at = d.line.map(|l| format!(" line {l}")).unwrap_or_default();
            lines.push(format!(
                "- {}{at}: {}",
                d.file.as_deref().unwrap_or("undefined"),
                d.message
            ));
        }
    }
    if !pictures.is_empty() {
        lines.extend([
            String::new(),
            "## Pictures kept as PDF".to_owned(),
            String::new(),
        ]);
        lines.extend(pictures.iter().map(|p| format!("- {p}")));
    }
    if !notes.is_empty() {
        lines.extend([
            String::new(),
            "## Approximations and things to check".to_owned(),
            String::new(),
        ]);
        for n in *notes {
            let at = n.line.map(|l| format!(" line {l}")).unwrap_or_default();
            lines.push(format!("- {}{at}: {}", n.file, n.text));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

/// Writes `conversion/notes.md` into staging.
pub(crate) fn write_notes(staging: &Path, input: &NotesInput<'_>) -> Result<(), ConvertError> {
    let dir = staging.join("conversion");
    std::fs::create_dir_all(&dir).map_err(|e| ConvertError::write("conversion/notes.md", e))?;
    std::fs::write(dir.join("notes.md"), notes_text(input))
        .map_err(|e| ConvertError::write("conversion/notes.md", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::checks::WordCheck;

    #[test]
    fn notes_list_the_checks_pictures_and_approximations() {
        let mut checks = Checks {
            compiles: true,
            words: WordCheck {
                coverage: 1.0,
                lowest_section: Some(1.0),
                lost: Vec::new(),
            },
            ..Checks::default()
        };
        checks.floats.insert(
            "table".into(),
            Count {
                source: Some(2),
                output: Some(2),
            },
        );
        let text = notes_text(&NotesInput {
            from: "LaTeX",
            to: "Typst",
            source: "main.tex",
            out: "main.typ",
            checks: &checks,
            notes: &[Note::new("main.tex", Some(3), "Something.")],
            pictures: &["diagrams/converted-1.pdf, from …".to_owned()],
            today: "2026-11-29",
        });
        assert!(text.contains("| Compiles | yes, with no errors or warnings |"));
        assert!(text.contains("| Floats | 2 tables |"));
        assert!(text.contains(
            "| Words | 100 per cent of the words, at least 100 per cent in each section |"
        ));
        assert!(text.contains("- main.tex line 3: Something."));
        assert!(text.contains("## Pictures kept as PDF\n\n- diagrams/converted-1.pdf"));
        assert_eq!(
            lost_note(&["a".into()], "main.tex", "LaTeX", "Typst").text,
            "The Typst lacks a word the LaTeX has: a. Check that no text was left out."
        );
    }
}
