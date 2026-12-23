//! What both directions of a conversion share: the conversion record, title pages kept from it,
//! a preamble's commands, a .bib file's keys, where a snippet is, and the time. 2.8's
//! `convertService.js`.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde_json::Value;

use super::notes::Note;
use crate::js::regex;
use crate::latex_read::{line_at, without_comments};
use crate::tex::safe_join;

/// The record a conversion from `from` ("latex" or "typst") left in the project at root, which a
/// conversion back reads to restore what the other language has no words for. None when there is
/// none, or it came the other way.
pub(crate) fn conversion_record(root: &Path, from: &str) -> Option<Value> {
    let text = std::fs::read_to_string(root.join(".spectrum").join("conversion.json")).ok()?;
    let record: Value = serde_json::from_str(&text).ok()?;
    (record.get("version") == Some(&Value::from(1))
        && record.get("from") == Some(&Value::from(from)))
    .then_some(record)
}

/// A title page kept from the record: the text the last conversion wrote and its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeptRegion {
    pub kind: String,
    pub written: String,
    pub source: String,
}

/// A file's text with the record's title pages it still has each swapped for a token pandoc keeps
/// as a word; [`Kept::restore`] puts each source back in the converted output.
#[derive(Debug, Clone)]
pub(crate) struct Kept {
    pub text: String,
    pub regions: Vec<KeptRegion>,
}

/// The record's title pages that file's text still has (the converted one found again means it
/// wasn't edited, so its source goes back as it was).
pub(crate) fn keep_regions(text: &str, file: &str, record: Option<&Value>) -> Kept {
    // which are kept is read from the text as it came, as 2.8 filtered them before replacing any
    let original = text.to_owned();
    let mut text = text.to_owned();
    let mut regions = Vec::new();
    let pages = record
        .and_then(|r| r.get("titlePages"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for r in pages {
        let field = |k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned);
        let (Some(f), Some(written), Some(source)) =
            (field("file"), field("written"), field("source"))
        else {
            continue;
        };
        if f != file || written.is_empty() || !original.contains(&written) {
            continue;
        }
        let i = regions.len();
        text = text.replacen(&written, &format!("\n\nSPXV{i}X\n\n"), 1);
        regions.push(KeptRegion {
            kind: field("kind").unwrap_or_default(),
            written,
            source,
        });
    }
    Kept { text, regions }
}

impl Kept {
    /// The converted output with each kept source back in its token's place.
    pub(crate) fn restore(&self, output: &str) -> String {
        let mut out = output.to_owned();
        for (i, r) in self.regions.iter().enumerate() {
            let token = regex(&format!(r"(?m)^[ \t]*SPXV{i}X[ \t]*$"));
            if let Some(m) = token.find(&out) {
                out.replace_range(m.range(), &r.source);
            }
        }
        out
    }
}

/// Each title page's text in the converted file paired with its source, for the record. found: the
/// title pages in the output; sources: in the input. None paired when the counts differ.
pub(crate) fn title_pages(file: &str, sources: &[String], found: &[String]) -> Vec<Value> {
    if sources.len() != found.len() {
        return Vec::new();
    }
    found
        .iter()
        .zip(sources)
        .map(|(written, source)| {
            serde_json::json!({ "kind": "titlepage", "file": file, "written": written, "source": source })
        })
        .collect()
}

/// A LaTeX preamble's commands one to an element, a command over several lines joined up,
/// comments gone.
pub(crate) fn preamble_commands(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut open = String::new();
    for line in without_comments(text).split('\n') {
        if !open.is_empty() {
            open.push('\n');
        }
        open.push_str(line.trim());
        let mut depth = 0i32;
        let mut chars = open.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
        if depth > 0 {
            continue;
        }
        if !open.trim().is_empty() {
            out.push(open.trim().to_owned());
        }
        open.clear();
    }
    out
}

static BIB_ENTRY: LazyLock<Regex> =
    LazyLock::new(|| regex(r"@\s*([A-Za-z]+)\s*[{(]\s*([^,\s{}()]+)\s*,"));

/// The keys of a .bib file's entries.
pub(crate) fn bib_keys(text: &str) -> Vec<String> {
    BIB_ENTRY
        .captures_iter(text)
        .filter(|m| {
            !matches!(
                m[1].to_lowercase().as_str(),
                "comment" | "string" | "preamble"
            )
        })
        .map(|m| m[2].to_owned())
        .collect()
}

/// Copies files the new project keeps, and notes each one that couldn't be. A link may lead out of the
/// project, to a folder its author never saw: of what is there only the files `document` names are copied.
pub(crate) fn copy_files<'a>(
    root: &Path,
    staging: &Path,
    document: &str,
    files: impl IntoIterator<Item = &'a String>,
) -> Vec<Note> {
    let own = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let away = |rel: &str| {
        safe_join(root, rel)
            .and_then(|path| path.canonicalize().ok())
            .is_some_and(|path| !path.starts_with(&own))
    };
    let copy = |rel: &str| {
        let outside = || std::io::Error::from(std::io::ErrorKind::InvalidInput);
        let from = safe_join(root, rel).ok_or_else(outside)?;
        let to = safe_join(staging, rel).ok_or_else(outside)?;
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::copy(from, to)
    };
    let mut left = BTreeSet::new();
    let mut notes = Vec::new();
    for rel in files {
        if away(rel) && !names(document, rel) {
            // the link it was reached through
            let ends = rel.match_indices('/').map(|(at, _)| at);
            let link = ends.map(|at| &rel[..at]).find(|dir| away(dir));
            left.insert(link.unwrap_or(rel));
        } else if let Err(error) = copy(rel) {
            notes.push(Note::new(
                rel,
                None,
                format!("Spectrum couldn’t copy this file to the new project: {error}."),
            ));
        }
    }
    notes.extend(left.into_iter().map(|link| {
        Note::new(
            link,
            None,
            "This is a link to a place outside the project. Only the files there that the document names were copied.",
        )
    }));
    notes
}

/// Whether the document has the file's name, with or without its ending, as a whole name.
fn names(document: &str, rel: &str) -> bool {
    let stem = Path::new(rel).file_stem().and_then(|s| s.to_str());
    stem.is_some_and(|stem| {
        document.match_indices(stem).any(|(at, _)| {
            document[..at].ends_with(['/', '{', '"', ','])
                && document[at + stem.len()..].starts_with(['.', '}', '"', ','])
        })
    })
}

/// The line of snippet's first characters (60 at most, trimmed) in source, or None.
pub(crate) fn line_of(source: &str, snippet: &str) -> Option<usize> {
    let key: String = snippet.trim().chars().take(60).collect();
    source.find(&key).map(|at| line_at(source, at))
}

/// Now as `new Date().toISOString()`: `2026-11-29T05:03:00.123Z`.
pub(crate) fn iso_now() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = i64::try_from(now.as_secs()).unwrap_or(0);
    let (y, m, d) = civil(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        now.subsec_millis()
    )
}

/// The date of a day counted from 1970-01-01 (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Spectrum's version, as the notes and the record name it.
pub(crate) const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_title_pages_go_back_where_they_were() {
        let record = serde_json::json!({ "titlePages": [
            { "kind": "titlepage", "file": "main.tex", "written": "WRITTEN", "source": "#page[src]" },
            { "kind": "titlepage", "file": "main.tex", "written": "not in the file", "source": "\\fail" },
            { "file": "main.tex" }
        ] });
        let kept = keep_regions("a\nWRITTEN\nb", "main.tex", Some(&record));
        assert_eq!(kept.text, "a\n\n\nSPXV0X\n\n\nb");
        assert_eq!(kept.restore("x\n  SPXV0X \ny"), "x\n#page[src]\ny");
    }

    #[test]
    fn preamble_bib_lines_and_dates() {
        assert_eq!(
            preamble_commands("\\usepackage{a} % c\n\\newcommand{\\x}{\n  y}\n\n"),
            vec!["\\usepackage{a}", "\\newcommand{\\x}{\ny}"]
        );
        assert_eq!(
            bib_keys("@article{Knuth1984, x}\n@comment{no,}\n@book(Lamport1994,"),
            vec!["Knuth1984", "Lamport1994"]
        );
        assert_eq!(line_of("a\nb snippet", "  snippet "), Some(2));
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_786), (2026, 11, 29));
        assert_eq!(iso_now().len(), 24);
    }
}
