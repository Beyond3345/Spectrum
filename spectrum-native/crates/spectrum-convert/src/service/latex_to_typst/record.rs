//! The record a LaTeX to Typst conversion leaves in the new project
//! (`.spectrum/conversion.json`), which a conversion back reads to restore what Typst has no
//! words for: 2.8's format, its keys in 2.8's order.

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::Value;

use crate::ConvertError;
use crate::regions::Region;
use crate::service::checks::{CheckMessage, Checks, Count, LabelCheck, UseCheck};
use crate::service::common::{APP_VERSION, iso_now};
use crate::to_typst::re::{all, g, opt, re};
use crate::to_typst::{Facts, Picture};

/// A title page's text in the converted file paired with its source: the converted one found
/// again on the way back means it wasn't edited, so its source goes back as it was.
#[derive(Serialize)]
pub(super) struct TitlePage {
    pub kind: String,
    pub file: String,
    pub written: String,
    pub source: String,
}

/// What the record is written from.
pub(super) struct RecordInput<'a> {
    pub doc: &'a str,
    pub facts: &'a Facts,
    pub bib_files: &'a [String],
    /// Each file's source and converted paths.
    pub files: Vec<(&'a str, &'a str)>,
    pub pictures: &'a [Picture],
    /// The whole LaTeX document, comments gone.
    pub whole: &'a str,
    pub title_pages: Vec<TitlePage>,
    pub regions: &'a [Region],
    pub checks: &'a Checks,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record<'a> {
    version: u8,
    from: &'a str,
    to: &'a str,
    spectrum: &'a str,
    converted_at: String,
    source: Source<'a>,
    files: Vec<Converted<'a>>,
    pictures: Vec<PictureRecord<'a>>,
    /// Code in a sentence, which Typst writes as `text` for `\verb` and `\lstinline` alike.
    inline_code: Vec<InlineCode<'a>>,
    title_pages: Vec<TitlePage>,
    regions: &'a [Region],
    checks: ChecksRecord<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Source<'a> {
    main_file: &'a str,
    class: &'a str,
    options: &'a [String],
    bibliography: &'a [String],
    bibliography_style: Option<&'a str>,
}

#[derive(Serialize)]
struct Converted<'a> {
    from: &'a str,
    to: &'a str,
}

#[derive(Serialize)]
struct PictureRecord<'a> {
    pdf: Option<&'a str>,
    source: Option<&'a str>,
    from: String,
    kind: Option<&'a str>,
}

#[derive(Serialize)]
struct InlineCode<'a> {
    text: &'a str,
    latex: &'a str,
}

/// The checks as 2.8's JSON had them: the floats in its order, a whole number without a point.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChecksRecord<'a> {
    compiles: bool,
    diagnostics: &'a [CheckMessage],
    labels: &'a LabelCheck,
    references: &'a UseCheck,
    citations: &'a UseCheck,
    equations: Count,
    floats: Floats<'a>,
    words: Words<'a>,
    ok: bool,
}

struct Floats<'a>(&'a Checks);

impl Serialize for Floats<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let floats = self.0.floats_in_order();
        let mut map = serializer.serialize_map(Some(floats.len()))?;
        for (kind, count) in floats {
            map.serialize_entry(kind, &count)?;
        }
        map.end()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Words<'a> {
    coverage: Number,
    lowest_section: Option<Number>,
    lost: &'a [String],
}

/// A number as JavaScript writes it: 1, not 1.0.
struct Number(f64);

impl Serialize for Number {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0.fract() == 0.0 && self.0.abs() < 1e15 {
            #[allow(clippy::cast_possible_truncation, reason = "a whole number below 1e15")]
            let whole = self.0 as i64;
            serializer.serialize_i64(whole)
        } else {
            serializer.serialize_f64(self.0)
        }
    }
}

/// The record as the file's text and as JSON.
pub(super) fn record_of(input: RecordInput<'_>) -> Result<(String, Value), ConvertError> {
    // \verb and \lstinline in LaTeX, with their text: what a conversion back puts in place of
    // `text`
    let inline_code = all(
        re!(
            r"\\(?:verb\*?|lstinline(?:\[[^\]]*\])?)([^\sA-Za-z{])([^\n]*?)\1|\\lstinline(?:\[[^\]]*\])?\{([^{}\n]*)\}"
        ),
        input.whole,
    );
    let checks = input.checks;
    let record = Record {
        version: 1,
        from: "latex",
        to: "typst",
        spectrum: APP_VERSION,
        converted_at: iso_now(),
        source: Source {
            main_file: input.doc,
            class: &input.facts.klass,
            options: &input.facts.options,
            bibliography: input.bib_files,
            bibliography_style: input.facts.bib_style.as_deref(),
        },
        files: input
            .files
            .iter()
            .map(|(from, to)| Converted { from, to })
            .collect(),
        pictures: input
            .pictures
            .iter()
            .map(|p| PictureRecord {
                pdf: p.pdf.as_deref().filter(|_| p.ok),
                source: p.tex.as_deref(),
                from: match p.line {
                    Some(line) => format!("{}:{line}", p.file),
                    None => p.file.clone(),
                },
                kind: if p.standalone.is_some() {
                    Some("standalone")
                } else {
                    p.env.as_deref()
                },
            })
            .collect(),
        inline_code: inline_code
            .iter()
            .map(|m| InlineCode {
                text: opt(m, 2).unwrap_or_else(|| g(m, 3)),
                latex: g(m, 0),
            })
            .collect(),
        title_pages: input.title_pages,
        regions: input.regions,
        checks: ChecksRecord {
            compiles: checks.compiles,
            diagnostics: &checks.diagnostics,
            labels: &checks.labels,
            references: &checks.references,
            citations: &checks.citations,
            equations: checks.equations,
            floats: Floats(checks),
            words: Words {
                coverage: Number(checks.words.coverage),
                lowest_section: checks.words.lowest_section.map(Number),
                lost: &checks.words.lost,
            },
            ok: checks.ok,
        },
    };
    let failed = |e: serde_json::Error| ConvertError::Tool(format!("The conversion record: {e}"));
    Ok((
        serde_json::to_string_pretty(&record).map_err(failed)?,
        serde_json::to_value(&record).map_err(failed)?,
    ))
}
