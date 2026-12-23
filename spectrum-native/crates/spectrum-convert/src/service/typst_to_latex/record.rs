//! The record a Typst to LaTeX conversion leaves in the new project (`.spectrum/conversion.json`),
//! which a conversion back reads to restore what LaTeX has no words for. Its keys are 2.8's, in
//! 2.8's order.

use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};

use super::Converted;
use crate::latex_read::environments;
use crate::regions::Region;
use crate::service::checks::{Checks, WordCheck};
use crate::service::common::{APP_VERSION, iso_now, title_pages};
use crate::to_latex::{Ctx, Kind, Picture};
use crate::typst_read::{expression_ends, parse_typst};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Source<'a> {
    main_file: &'a str,
    report: bool,
    bibliography: &'a str,
    packages: Vec<&'a str>,
}

#[derive(Debug, Serialize)]
struct FilePair<'a> {
    from: &'a str,
    to: &'a str,
}

#[derive(Debug, Serialize)]
struct RecordPicture<'a> {
    pdf: Option<&'a str>,
    source: &'a str,
    from: &'a str,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<&'a str>,
}

/// A title page as written, paired with its source.
#[derive(Debug, Serialize, Deserialize)]
struct TitlePage {
    kind: String,
    file: String,
    written: String,
    source: String,
}

/// A number as JavaScript writes it: a whole one without its `.0`.
struct JsNumber(f64);

impl Serialize for JsNumber {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a whole number, checked to be one"
    )]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0.fract() == 0.0 && self.0.abs() < 1e15 {
            serializer.serialize_i64(self.0 as i64)
        } else {
            serializer.serialize_f64(self.0)
        }
    }
}

/// The word check as 2.8 wrote it.
struct WordsAsWritten<'a>(&'a WordCheck);

impl Serialize for WordsAsWritten<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("coverage", &JsNumber(self.0.coverage))?;
        map.serialize_entry("lowestSection", &self.0.lowest_section.map(JsNumber))?;
        map.serialize_entry("lost", &self.0.lost)?;
        map.end()
    }
}

/// The floats by kind, in 2.8's order.
struct FloatsAsWritten<'a>(&'a Checks);

impl Serialize for FloatsAsWritten<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.floats_in_order())
    }
}

/// The checks with their keys in 2.8's order.
struct ChecksAsWritten<'a>(&'a Checks);

impl Serialize for ChecksAsWritten<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let c = self.0;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("compiles", &c.compiles)?;
        map.serialize_entry("diagnostics", &c.diagnostics)?;
        map.serialize_entry("labels", &c.labels)?;
        map.serialize_entry("references", &c.references)?;
        map.serialize_entry("citations", &c.citations)?;
        map.serialize_entry("equations", &c.equations)?;
        map.serialize_entry("floats", &FloatsAsWritten(c))?;
        map.serialize_entry("words", &WordsAsWritten(&c.words))?;
        if let Some(undefined) = c.undefined_references {
            map.serialize_entry("undefinedReferences", &undefined)?;
        }
        map.serialize_entry("ok", &c.ok)?;
        map.end()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Record<'a> {
    version: u8,
    from: &'static str,
    to: &'static str,
    spectrum: &'static str,
    converted_at: String,
    source: Source<'a>,
    files: Vec<FilePair<'a>>,
    pictures: Vec<RecordPicture<'a>>,
    title_pages: Vec<TitlePage>,
    regions: &'a [Region],
    checks: ChecksAsWritten<'a>,
}

/// One file's title pages: the ones kept from the last record, the other way round, else each
/// Typst title page with the LaTeX written for it.
fn file_title_pages(file: &Converted, text: &str) -> Vec<TitlePage> {
    if !file.kept.regions.is_empty() {
        return file
            .kept
            .regions
            .iter()
            .map(|r| TitlePage {
                kind: r.kind.clone(),
                file: file.out.clone(),
                written: r.source.clone(),
                source: r.written.clone(),
            })
            .collect();
    }
    let ends = expression_ends(&parse_typst(text));
    let mut sources = Vec::new();
    for block in &file.state.blocks {
        let (Kind::Titlepage { .. }, Some(line)) = (&block.kind, block.line.filter(|l| *l > 0))
        else {
            continue;
        };
        let start: usize = text.split('\n').take(line - 1).map(|l| l.len() + 1).sum();
        let source = text
            .get(start..)
            .and_then(|rest| rest.find('#'))
            .and_then(|at| text.get(start + at..*ends.get(&(start + at))?))
            .filter(|s| !s.is_empty());
        match source {
            Some(source) => sources.push(source.to_owned()),
            None => return Vec::new(),
        }
    }
    let found: Vec<String> = environments(&file.latex, &["titlepage"])
        .iter()
        .map(|e| file.latex[e.start..e.end].to_owned())
        .collect();
    title_pages(&file.out, &sources, &found)
        .into_iter()
        .filter_map(|page| serde_json::from_value(page).ok())
        .collect()
}

impl<'a> Record<'a> {
    /// The record of a conversion: doc and its files as converted, with each one's Typst.
    pub(super) fn new(
        doc: &'a str,
        bibliography: &'a str,
        files: &'a [Converted],
        texts: &[String],
        ctx: &'a Ctx,
        regions: &'a [Region],
        checks: &'a Checks,
    ) -> Self {
        Self {
            version: 1,
            from: "typst",
            to: "latex",
            spectrum: APP_VERSION,
            converted_at: iso_now(),
            source: Source {
                main_file: doc,
                report: ctx.facts.report,
                bibliography,
                packages: ctx.facts.packages.iter().map(|p| p.from.as_str()).collect(),
            },
            files: files
                .iter()
                .map(|f| FilePair {
                    from: &f.src,
                    to: &f.out,
                })
                .collect(),
            pictures: ctx
                .pictures
                .iter()
                .map(|p| RecordPicture {
                    pdf: p.ok.then_some(p.pdf.as_str()),
                    source: &p.typ,
                    from: &p.file,
                    kind: if p.include.is_some() {
                        "include"
                    } else {
                        "drawing"
                    },
                    body: if p.include.is_some() {
                        None
                    } else {
                        p.body.as_deref()
                    },
                })
                .collect(),
            title_pages: files
                .iter()
                .zip(texts)
                .flat_map(|(file, text)| file_title_pages(file, text))
                .collect(),
            regions,
            checks: ChecksAsWritten(checks),
        }
    }
}

/// A picture as `conversion/notes.md` lists it: what it is, where it came from and its source.
pub(super) fn picture_line(p: &Picture) -> String {
    let pdf = if p.ok { p.pdf.as_str() } else { "Not compiled" };
    let from = match (&p.include, &p.what) {
        (Some(include), _) => include.clone(),
        (None, Some(what)) if !what.is_empty() => format!("{what} in {}", p.file),
        _ => format!("the drawing in a figure of {}", p.file),
    };
    format!("{pdf}, from {from}. Its source is {}.", p.typ)
}
