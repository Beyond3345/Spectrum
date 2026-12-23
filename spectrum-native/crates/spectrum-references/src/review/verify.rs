//! Which `.bib` entries Verify citations checks for a document (the files it loads, else every `.bib`, 2.8's
//! `documentBib` and `checkNote`), and what each row says in words (2.8's `referenceWords.ts`).

use std::path::Path;

use super::ai::document_files;
use super::check::{CheckRow, CheckStatus};
use crate::bibtex::{BibEntry, line_of, parse_bib_entries};
use crate::dedupe::front_matter_bibliography;
use crate::project::{folder_of, normalise, project_files, read_bib, safe_join};
use crate::style_switch::{DocLanguage, detect_setup};

/// The entries to check, each with its file and line, and what was read, in words ("Read refs.bib.").
#[derive(Debug, Clone, Default)]
pub struct BibChoice {
    pub entries: Vec<(BibEntry, String, usize)>,
    pub read: String,
}

fn is_ext(p: &str, ext: &str) -> bool {
    Path::new(p)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn are(n: usize) -> &'static str {
    if n > 1 { "are" } else { "is" }
}

/// The `.bib` files `doc` names, each with the project's files it is: the one at that path (LaTeX looks in the
/// main file's folder, then the project's; Typst and Markdown in the file's own), else every one of that name,
/// as the user's own `BIBINPUTS` might find it. Blocking.
pub(crate) fn loaded_bibs(root: &Path, doc: &str, all: &[String]) -> Vec<(String, Vec<String>)> {
    let doc = normalise(doc);
    let mut named: Vec<(String, Vec<String>)> = Vec::new();
    for file in document_files(root, &doc) {
        let Some(text) = safe_join(root, &file).and_then(|p| std::fs::read_to_string(p).ok())
        else {
            continue;
        };
        let latex = !is_ext(&file, "typ") && !is_ext(&file, "md") && !is_ext(&file, "markdown");
        let (listed, from) = if latex {
            (
                detect_setup(&text, DocLanguage::Latex).bib_files,
                folder_of(&doc),
            )
        } else if is_ext(&file, "typ") {
            (
                detect_setup(&text, DocLanguage::Typst).bib_files,
                folder_of(&file),
            )
        } else {
            (
                front_matter_bibliography(&text).unwrap_or_default(),
                folder_of(&file),
            )
        };
        for name in listed {
            let name = if Path::new(&name).extension().is_some() {
                name
            } else {
                format!("{name}.bib")
            };
            let at = match name.strip_prefix('/') {
                Some(rest) => normalise(rest),
                None => normalise(&format!("{from}{name}")),
            };
            if named.iter().any(|(n, _)| *n == at) {
                continue;
            }
            let root_at = normalise(&name);
            let base = at.rsplit('/').next().unwrap_or(&at).to_lowercase();
            let hits = if all.contains(&at) {
                vec![at.clone()]
            } else if latex && all.contains(&root_at) {
                vec![root_at]
            } else {
                all.iter()
                    .filter(|f| f.rsplit('/').next().unwrap_or(f).to_lowercase() == base)
                    .cloned()
                    .collect()
            };
            named.push((at, hits));
        }
    }
    named
}

/// The `.bib` files `doc` loads ([`loaded_bibs`]), else every `.bib`; with their entries. Blocking.
pub fn verify_entries(root: &Path, doc: &str) -> BibChoice {
    let doc = normalise(doc);
    let all: Vec<String> = project_files(root)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| is_ext(p, "bib"))
        .collect();
    let named = loaded_bibs(root, &doc, &all);
    let mut bibs: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for (at, hits) in &named {
        if hits.is_empty() {
            missing.push(at.clone());
        }
        for hit in hits {
            if !bibs.contains(hit) {
                bibs.push(hit.clone());
            }
        }
    }
    let every = named.is_empty();
    if every {
        bibs.clone_from(&all);
    }
    let mut entries = Vec::new();
    for file in &bibs {
        let text = safe_join(root, file)
            .and_then(|p| read_bib(&p))
            .unwrap_or_default();
        for e in parse_bib_entries(&text) {
            let line = line_of(&text, e.at);
            entries.push((e, file.clone(), line));
        }
    }
    let mut notes = Vec::new();
    if !bibs.is_empty() {
        notes.push(format!("Read {}.", bibs.join(", ")));
    }
    if !missing.is_empty() {
        notes.push(format!(
            "{doc} loads {}, which {} not in the project.",
            missing.join(", "),
            are(missing.len())
        ));
    }
    if every {
        notes.push(if bibs.is_empty() {
            format!("{doc} loads no .bib file and the project has none.")
        } else {
            format!("{doc} loads no .bib file, so every .bib in the project was read.")
        });
    }
    if !bibs.is_empty() && entries.is_empty() {
        notes.push(format!(
            "{} {} no entries.",
            bibs.join(", "),
            if bibs.len() > 1 { "hold" } else { "holds" }
        ));
    }
    BibChoice {
        entries,
        read: notes.join(" "),
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// 2010-02-06 as 6 February 2010; a year or a month alone as it is.
pub fn date_words(date: &str) -> String {
    let mut parts = date.split('-').map(|p| p.parse::<usize>().unwrap_or(0));
    let (y, m, d) = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    );
    if y == 0 {
        return String::new();
    }
    match MONTHS.get(m.wrapping_sub(1)) {
        None => y.to_string(),
        Some(month) if d == 0 => format!("{month} {y}"),
        Some(month) => format!("{d} {month} {y}"),
    }
}

fn and_list(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The row's finding in one line: "Wakefield1998 was retracted on 6 February 2010".
pub fn check_head(row: &CheckRow) -> String {
    match row.status {
        CheckStatus::Retracted => {
            let (label, date) = row
                .retraction
                .as_ref()
                .map(|r| (r.label.to_lowercase(), r.date.as_str()))
                .unwrap_or_default();
            let how = match label.as_str() {
                "withdrawal" => "withdrawn",
                "removal" => "removed",
                "partial retraction" => "partly retracted",
                _ => "retracted",
            };
            let when = date_words(date);
            if when.is_empty() {
                format!("{} was {how}", row.key)
            } else {
                format!("{} was {how} on {when}", row.key)
            }
        }
        CheckStatus::Differs => {
            let fields: Vec<String> = row.differences.iter().map(|d| d.0.clone()).collect();
            format!(
                "{}: the {} {} from the record",
                row.key,
                and_list(&fields),
                if fields.len() > 1 {
                    "differ"
                } else {
                    "differs"
                }
            )
        }
        CheckStatus::NotFound => format!("{} was not found", row.key),
        CheckStatus::Unchecked => format!("{} could not be checked", row.key),
        CheckStatus::Found => format!("{} was found as it is", row.key),
    }
}

/// "1 retracted · 2 not found · 1 differs · 12 found", as parts.
pub fn check_counts<'a>(rows: impl IntoIterator<Item = &'a CheckRow>) -> Vec<String> {
    let statuses: Vec<CheckStatus> = rows.into_iter().map(|r| r.status).collect();
    let n = |s: CheckStatus| statuses.iter().filter(|&&x| x == s).count();
    let differs = n(CheckStatus::Differs);
    [
        (n(CheckStatus::Retracted), "retracted"),
        (n(CheckStatus::NotFound), "not found"),
        (differs, if differs == 1 { "differs" } else { "differ" }),
        (n(CheckStatus::Unchecked), "not checked"),
        (n(CheckStatus::Found), "found"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, word)| format!("{count} {word}"))
    .collect()
}

/// The rows as Copy report has them: each problem with what was read and where, the found ones as a count.
pub fn check_report<'a>(rows: impl IntoIterator<Item = &'a CheckRow>) -> Vec<String> {
    let mut out = Vec::new();
    let mut found = 0;
    for r in rows {
        if r.status == CheckStatus::Found {
            found += 1;
            continue;
        }
        out.push(format!("- {} ({}:{})", check_head(r), r.file, r.line));
        for (field, bib, record) in &r.differences {
            out.push(format!(
                "  - {field}: “{bib}” in the .bib, “{record}” in the record"
            ));
        }
        if let Some(n) = &r.retraction {
            out.push(if n.url.is_empty() {
                format!("  - {}, from {}", n.label, n.from)
            } else {
                format!("  - {}, from {}: {}", n.label, n.from, n.url)
            });
        }
        if !r.note.is_empty() {
            out.push(format!("  - {}", r.note));
        }
        if let Some(read) = &r.read {
            out.push(format!("  - Read at {}: {}", read.from, read.url));
        }
    }
    if found > 0 {
        out.push(if found == 1 {
            "- 1 entry was found as it is.".to_owned()
        } else {
            format!("- {found} entries were found as they are.")
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::check::{Notice, ReadAt};

    #[test]
    fn the_bib_a_document_loads_is_read_else_every_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let put = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        put(
            "main.tex",
            "\\addbibresource{refs.bib}\n\\addbibresource{gone.bib}\n",
        );
        put(
            "refs.bib",
            "@book{a,\n  title = {A}\n}\n\n@book{b,\n  title = {B}\n}\n",
        );
        put("other/extra.bib", "@misc{c, title = {C}}\n");
        let choice = verify_entries(root, "main.tex");
        let keys: Vec<(&str, &str, usize)> = choice
            .entries
            .iter()
            .map(|(e, f, l)| (e.key.as_str(), f.as_str(), *l))
            .collect();
        assert_eq!(keys, [("a", "refs.bib", 1), ("b", "refs.bib", 5)]);
        assert_eq!(
            choice.read,
            "Read refs.bib. main.tex loads gone.bib, which is not in the project."
        );
        put("plain.tex", "No bibliography.\n");
        let every = verify_entries(root, "plain.tex");
        assert_eq!(every.entries.len(), 3);
        assert!(
            every
                .read
                .ends_with("loads no .bib file, so every .bib in the project was read.")
        );
        put(
            "notes.md",
            "---\nbibliography: other/extra.bib\n---\n# Notes\n",
        );
        assert_eq!(verify_entries(root, "notes.md").entries.len(), 1);
    }

    #[test]
    fn rows_read_as_words() {
        assert_eq!(date_words("2010-02-06"), "6 February 2010");
        assert_eq!(date_words("2010-02"), "February 2010");
        assert_eq!(date_words("2010"), "2010");
        assert_eq!(date_words(""), "");
        let row = |status, key: &str| CheckRow {
            key: key.into(),
            file: "refs.bib".into(),
            line: 3,
            title: String::new(),
            status,
            read: None,
            record: None,
            differences: Vec::new(),
            retraction: None,
            notices: Vec::new(),
            note: String::new(),
        };
        let mut gone = row(CheckStatus::Retracted, "w98");
        gone.retraction = Some(Notice {
            label: "Retraction".into(),
            date: "2010-02-06".into(),
            from: "Crossref".into(),
            ..Notice::default()
        });
        gone.read = Some(ReadAt {
            from: "Crossref".into(),
            url: "https://doi.org/x".into(),
        });
        let mut differs = row(CheckStatus::Differs, "d1");
        differs.differences = vec![
            ("title".into(), "A".into(), "B".into()),
            ("year".into(), "1".into(), "2".into()),
        ];
        assert_eq!(check_head(&gone), "w98 was retracted on 6 February 2010");
        assert_eq!(
            check_head(&differs),
            "d1: the title and year differ from the record"
        );
        let rows = [gone, differs, row(CheckStatus::Found, "ok")];
        assert_eq!(check_counts(&rows), ["1 retracted", "1 differs", "1 found"]);
        let report = check_report(&rows);
        assert_eq!(
            report[0],
            "- w98 was retracted on 6 February 2010 (refs.bib:3)"
        );
        assert!(report.contains(&"  - title: “A” in the .bib, “B” in the record".to_owned()));
        assert_eq!(report.last().unwrap(), "- 1 entry was found as it is.");
    }
}
