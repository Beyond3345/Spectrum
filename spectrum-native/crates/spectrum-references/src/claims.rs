//! The claims ledger (2.8's `claimsLedger.js` reading side and `claims.ts`): what a claims check recorded, one
//! file a claim in `.spectrum/research/claims/<id>.json` so two computers' ledgers join, each with its rating
//! and the evidence found for it. The agent's `record_claim` writes them; Research lists, copies and deletes.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use spectrum_core::notices::references::Key as K;

use crate::error::RefError;

/// How well the source bears a claim out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rating {
    Supported,
    Partly,
    Unsupported,
    NeedsSource,
    NotCheckable,
}

impl Rating {
    /// The ones to look at first.
    pub const ORDER: [Self; 5] = [
        Self::Unsupported,
        Self::NeedsSource,
        Self::Partly,
        Self::NotCheckable,
        Self::Supported,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Supported => "Supported",
            Self::Partly => "Partly supported",
            Self::Unsupported => "Unsupported",
            Self::NeedsSource => "Needs a source",
            Self::NotCheckable => "Not checkable",
        }
    }

    fn rank(self) -> usize {
        Self::ORDER.iter().position(|r| *r == self).unwrap_or(0)
    }
}

/// Where a quote was found: the full text (on a page) or the abstract only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadIn {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(rename = "where")]
    pub place: String,
}

impl ReadIn {
    /// "Full text, page 2" or "Abstract only".
    pub fn line(&self) -> String {
        if self.kind == "abstract" {
            "Abstract only".into()
        } else {
            match self.page {
                Some(p) => format!("Full text, page {p}"),
                None => "Full text".into(),
            }
        }
    }

    /// Whether `place` is an address to open rather than a PDF in the project.
    pub fn is_link(&self) -> bool {
        let p = self.place.to_ascii_lowercase();
        p.starts_with("http://") || p.starts_with("https://")
    }
}

/// One claim checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimRow {
    pub id: String,
    pub text: String,
    pub file: String,
    pub line: u32,
    #[serde(default)]
    pub keys: Vec<String>,
    pub rating: Rating,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<ReadIn>,
    pub created_at: String,
}

fn folder(root: &Path) -> PathBuf {
    root.join(".spectrum").join("research").join("claims")
}

/// A claim's own file.
pub(crate) fn claim_file(root: &Path, id: &str) -> PathBuf {
    folder(root).join(format!("{id}.json"))
}

/// The ledger, oldest first; half-written or hand-broken files, and copies not named by their id, are passed by.
pub fn list_claims(root: &Path) -> Vec<ClaimRow> {
    let mut out: Vec<ClaimRow> = std::fs::read_dir(folder(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let row: ClaimRow =
                serde_json::from_str(&std::fs::read_to_string(entry.path()).ok()?).ok()?;
            (name == format!("{}.json", row.id)).then_some(row)
        })
        .collect();
    out.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    out
}

pub fn delete_claim(root: &Path, id: &str) -> Result<(), RefError> {
    let valid = (1..=64).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !valid {
        return Err(RefError::Invalid("Invalid id.".into()));
    }
    let file = folder(root).join(format!("{id}.json"));
    match std::fs::remove_file(&file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(RefError::io(K::CouldntDeleteFile, &file, e))
        }
        _ => Ok(()),
    }
}

/// By file and line; the ones with a problem first when `worst`.
pub fn ordered(claims: &[ClaimRow], worst: bool) -> Vec<ClaimRow> {
    let mut out = claims.to_vec();
    out.sort_by(|a, b| {
        let by_rating = if worst {
            a.rating.rank().cmp(&b.rating.rank())
        } else {
            std::cmp::Ordering::Equal
        };
        by_rating
            .then_with(|| a.file.cmp(&b.file))
            .then(a.line.cmp(&b.line))
    });
    out
}

/// "2 unsupported · 1 needs a source · 3 supported"
pub fn ledger_counts(claims: &[ClaimRow]) -> Vec<String> {
    Rating::ORDER
        .iter()
        .map(|r| (claims.iter().filter(|c| c.rating == *r).count(), r))
        .filter(|(n, _)| *n > 0)
        .map(|(n, r)| format!("{n} {}", r.label().to_lowercase()))
        .collect()
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The ledger as a Markdown table, every row with its evidence (Copy as table).
pub fn ledger_markdown(claims: &[ClaimRow]) -> String {
    let mut lines = vec![
        "| Where | Claim | Keys | Rating | Quote | Read in | Note | Checked |".to_owned(),
        "| --- | --- | --- | --- | --- | --- | --- | --- |".to_owned(),
    ];
    for c in ordered(claims, false) {
        let read = c
            .read
            .as_ref()
            .map(|r| format!("{}, {}", r.line(), r.place))
            .unwrap_or_default();
        lines.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            cell(&format!("{}:{}", c.file, c.line)),
            cell(&c.text),
            cell(&c.keys.join(", ")),
            c.rating.label(),
            cell(
                &c.quote
                    .as_ref()
                    .map(|q| format!("“{q}”"))
                    .unwrap_or_default()
            ),
            cell(&read),
            cell(c.note.as_deref().unwrap_or("")),
            c.created_at.chars().take(10).collect::<String>()
        ));
    }
    lines.join("\n") + "\n"
}

/// A to-do's text for a claim to revisit (its link is the claim's file and line).
pub fn claim_todo(c: &ClaimRow) -> String {
    let text = if c.text.chars().count() > 120 {
        format!("{}…", c.text.chars().take(119).collect::<String>())
    } else {
        c.text.clone()
    };
    let note = c
        .note
        .as_deref()
        .map(|n| format!(" {n}"))
        .unwrap_or_default();
    format!("{}: “{text}”{note}", c.rating.label())
        .chars()
        .take(2000)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, rating: Rating, file: &str, line: u32, at: &str) -> ClaimRow {
        ClaimRow {
            id: id.into(),
            text: format!("claim {id}"),
            file: file.into(),
            line,
            keys: vec!["k".into()],
            rating,
            quote: None,
            note: None,
            read: None,
            created_at: at.into(),
        }
    }

    #[test]
    fn reads_orders_counts_and_deletes_2_8s_ledger() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let claims = folder(dir.path());
        std::fs::create_dir_all(&claims).unwrap_or_else(|e| panic!("{e}"));
        // as 2.8 wrote one
        std::fs::write(claims.join("a1.json"), r#"{"id":"a1","text":"PMOS was the first MOS logic.","file":"main.tex","line":12,"keys":["Jaeger2023"],"rating":"supported","createdAt":"2026-01-02T00:00:00.000Z","quote":"PMOS was the first MOS technology used for logic.","read":{"kind":"full text","page":3,"where":"research/papers/jaeger.pdf"}}"#).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(claims.join("b2.json"), r#"{"id":"b2","text":"CMOS halves static dissipation.","file":"main.tex","line":4,"keys":[],"rating":"needs-source","createdAt":"2026-01-01T00:00:00.000Z"}"#).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(
            claims.join("copy.json"),
            r#"{"id":"b2","text":"x","file":"f","line":1,"rating":"partly","createdAt":"2026"}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(claims.join("bad.json"), "{").unwrap_or_else(|e| panic!("{e}"));
        let list = list_claims(dir.path());
        assert_eq!(
            list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["b2", "a1"]
        );
        assert_eq!(
            list[1].read.as_ref().map(ReadIn::line).as_deref(),
            Some("Full text, page 3")
        );
        assert_eq!(ledger_counts(&list), ["1 needs a source", "1 supported"]);
        let md = ledger_markdown(&list);
        assert!(
            md.contains("| main.tex:4 | CMOS halves static dissipation. |  | Needs a source |"),
            "{md}"
        );
        assert_eq!(
            claim_todo(&list[0]),
            "Needs a source: “CMOS halves static dissipation.”"
        );
        delete_claim(dir.path(), "a1").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(list_claims(dir.path()).len(), 1);
        assert!(delete_claim(dir.path(), "../x").is_err());
    }

    #[test]
    fn problems_first() {
        let list = [
            row("1", Rating::Supported, "a.tex", 1, "1"),
            row("2", Rating::Unsupported, "b.tex", 9, "2"),
            row("3", Rating::Partly, "a.tex", 5, "3"),
        ];
        let ids = |v: Vec<ClaimRow>| v.into_iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(ordered(&list, true)), ["2", "3", "1"]);
        assert_eq!(ids(ordered(&list, false)), ["1", "3", "2"]);
    }
}
