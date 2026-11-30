//! The regions of a converted document that Spectrum's rules could not place well, marked for the
//! optional AI tidying (the conversion design's section 9): a title page beyond the title page
//! rule, a CV header, an unknown environment, a paragraph with an unknown command and an
//! approximated table. Each goes between two comment lines,
//! `// spectrum:region r3 start kind=titlepage` and `// spectrum:region r3 end` (`%` in LaTeX),
//! and its original source goes into the conversion record. 2.8's `services/convert/regions.js`:
//! the shared part here; each direction flags its own held constructs (`to_typst`, `to_latex`).

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::js::regex;

/// A region longer than this (in lines, on either side) isn't marked.
pub(crate) const REGION_LINES: usize = 60;

/// How the notes name a region's kind.
pub(crate) fn kind_name(kind: &str) -> &'static str {
    match kind {
        "titlepage" => "title page",
        "cv-header" => "CV header",
        "unknown-environment" => "unknown environment",
        "unknown-command" => "paragraph with an unknown command",
        "table-layout" => "table",
        _ => "region",
    }
}

/// A marker anywhere in a line; one that starts its line is a region's.
pub(crate) static MARKER: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"[ \t]*(?://|%) spectrum:region (r\d+) (?:start kind=([a-z-]+)|end)[ \t]*")
});
static WHOLE_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"^[ \t]*(?://|%) spectrum:region (r\d+) (?:start kind=([a-z-]+)|end)[ \t]*$")
});
static MARKER_ID: LazyLock<Regex> = LazyLock::new(|| regex(r"spectrum:region r\d+"));

/// What a converted text is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Typst,
    Latex,
}

/// A region's start (with its kind) or end marker line.
pub(crate) fn marker_line(format: Format, id: &str, kind: Option<&str>) -> String {
    let comment = if format == Format::Typst { "//" } else { "%" };
    match kind {
        Some(kind) => format!("{comment} spectrum:region {id} start kind={kind}"),
        None => format!("{comment} spectrum:region {id} end"),
    }
}

/// A region as a pass marks it: numbered in the order marked, numbered again in file order by
/// [`finish_regions`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RegionDraft {
    pub id: String,
    pub kind: String,
    /// The source file.
    pub src: String,
    pub line: Option<usize>,
    pub original: String,
}

/// A new region in drafts: its id.
pub(crate) fn new_region(
    drafts: &mut Vec<RegionDraft>,
    kind: &str,
    src: &str,
    line: Option<usize>,
    original: String,
) -> String {
    let id = format!("r{}", drafts.len() + 1);
    drafts.push(RegionDraft {
        id: id.clone(),
        kind: kind.to_owned(),
        src: src.to_owned(),
        line,
        original,
    });
    id
}

/// A region as the converted files hold it, for the conversion record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    pub id: String,
    pub kind: String,
    /// The converted file it is in.
    pub file: String,
    /// Where it came from: `file:line`.
    pub from: String,
    pub original: String,
}

/// One converted file for [`finish_regions`]: its source, its output path and its text, which is
/// replaced.
pub(crate) struct RegionFile<'a> {
    pub src: &'a str,
    pub out: &'a str,
    pub text: &'a mut String,
}

/// The regions as the converted files hold them, numbered r1, r2, … in file order: one that starts
/// and ends a line of its own, inside no other and at most [`REGION_LINES`] long on both sides. Any
/// other region's markers are taken out.
pub(crate) fn finish_regions(files: &mut [RegionFile<'_>], drafts: &[RegionDraft]) -> Vec<Region> {
    let draft = |src: &str, id: &str| drafts.iter().find(|d| d.src == src && d.id == id);
    let mut regions = Vec::new();
    for file in files.iter_mut() {
        let lines: Vec<&str> = file.text.split('\n').collect();
        let mut drop = std::collections::BTreeSet::new();
        let mut rename = std::collections::BTreeMap::new();
        let mut open: Option<(String, usize)> = None;
        for (i, line) in lines.iter().enumerate() {
            let Some(m) = MARKER.captures(line) else {
                continue;
            };
            let id = m[1].to_owned();
            let own = WHOLE_MARKER.is_match(line) && draft(file.src, &id).is_some();
            if m.get(2).is_some() {
                if open.is_some() || !own {
                    drop.insert(i);
                } else {
                    open = Some((id, i));
                }
                continue;
            }
            let Some((open_id, at)) = open.take_if(|(o, _)| *o == id && own) else {
                drop.insert(i);
                continue;
            };
            let Some(d) = draft(file.src, &open_id) else {
                continue;
            };
            if i - at - 1 <= REGION_LINES
                && i - at > 1
                && d.original.split('\n').count() <= REGION_LINES
            {
                let new_id = format!("r{}", regions.len() + 1);
                rename.insert(at, new_id.clone());
                rename.insert(i, new_id.clone());
                let from = match d.line {
                    Some(line) => format!("{}:{line}", d.src),
                    None => d.src.clone(),
                };
                regions.push(Region {
                    id: new_id,
                    kind: d.kind.clone(),
                    file: file.out.to_owned(),
                    from,
                    original: d.original.clone(),
                });
            } else {
                drop.insert(at);
                drop.insert(i);
            }
        }
        if let Some((_, at)) = open {
            drop.insert(at);
        }
        let out: Vec<String> = lines
            .iter()
            .enumerate()
            .filter_map(|(i, line)| {
                if let Some(id) = rename.get(&i) {
                    Some(
                        MARKER_ID
                            .replace(line, format!("spectrum:region {id}").as_str())
                            .into_owned(),
                    )
                } else if drop.contains(&i) {
                    let kept = MARKER.replace(line, "").into_owned();
                    (!kept.trim().is_empty()).then_some(kept)
                } else {
                    Some((*line).to_owned())
                }
            })
            .collect();
        *file.text = out.join("\n");
    }
    regions
}

/// A region as `conversion/notes.md` lists it.
pub(crate) fn region_note(r: &Region) -> crate::service::Note {
    let (file, line) = match r.from.rfind(':') {
        Some(at) => (r.from[..at].to_owned(), r.from[at + 1..].parse().ok()),
        None => (r.from.clone(), None),
    };
    let name = kind_name(&r.kind);
    let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "An"
    } else {
        "A"
    };
    crate::service::Note::new(
        file,
        line,
        format!(
            "{article} {name} the rules only approximated, marked {} in {} for tidying by hand or with the AI model.",
            r.id, r.file
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_are_numbered_in_file_order_and_stray_markers_go() {
        let mut drafts = Vec::new();
        let a = new_region(
            &mut drafts,
            "unknown-command",
            "main.tex",
            Some(4),
            "\\x{a}".into(),
        );
        let b = new_region(
            &mut drafts,
            "titlepage",
            "main.tex",
            Some(9),
            "\\begin{titlepage}".into(),
        );
        assert_eq!((a.as_str(), b.as_str()), ("r1", "r2"));
        let mut text = [
            marker_line(Format::Typst, &b, Some("titlepage")),
            "Title".into(),
            marker_line(Format::Typst, &b, None),
            format!(
                "Text {}",
                marker_line(Format::Typst, &a, Some("unknown-command"))
            ),
            marker_line(Format::Typst, &a, None),
        ]
        .join("\n");
        let mut files = [RegionFile {
            src: "main.tex",
            out: "main.typ",
            text: &mut text,
        }];
        let regions = finish_regions(&mut files, &drafts);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].from, "main.tex:9");
        assert_eq!(
            text,
            "// spectrum:region r1 start kind=titlepage\nTitle\n// spectrum:region r1 end\nText"
        );
        assert_eq!(
            region_note(&regions[0]).text,
            "A title page the rules only approximated, marked r1 in main.typ for tidying by hand or with the AI model."
        );
    }
}
