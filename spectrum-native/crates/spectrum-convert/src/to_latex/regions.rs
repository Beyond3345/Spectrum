//! The Typst to LaTeX half of the regions (2.8's `regions.js`): the held constructs the rules only
//! approximated, and the Typst pandoc writes without its look, each between region markers for
//! tidying by hand or with the AI model.

use std::sync::LazyLock;

use regex::Regex;

use super::jsre::{fre, re};
use super::state::{Block, Ctx, Kind, State};
use crate::floats::TableLines;
use crate::js::{is_match, trim};
use crate::latex_read::line_at;
use crate::regions::{Format, REGION_LINES, marker_line, new_region};

// what the title page rule writes itself, in a Typst title block; any other call is beyond it
static TITLE_RULE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(?:page|align|v|text|title|linebreak|emph|strong)$"));
static CALLS: LazyLock<Regex> = LazyLock::new(|| re(r"#([A-Za-z][\w.-]*)"));
static LABEL: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*<[A-Za-z0-9_:.-]+>"));
static RIGHT_CELL: LazyLock<Regex> = LazyLock::new(|| re(r",\s*align\(\s*right"));
static COLUMNS: LazyLock<Regex> = LazyLock::new(|| re(r"columns:\s*\(([^)]*)\)"));
static LINES_OR_FILL: LazyLock<Regex> = LazyLock::new(|| re(r"table\.vline|\bfill\s*:"));

/// The Typst call that starts on the record's line, one of names, with its label: its source and
/// its line.
fn typst_original(record: &Block, st: &State, names: &[&str]) -> Option<(String, usize)> {
    let line = record.line.filter(|l| *l > 0)?;
    let source: &str = &st.source;
    let line_start: usize = source.split('\n').take(line - 1).map(|l| l.len() + 1).sum();
    let rest = source.get(line_start..)?;
    let line_text = rest.split('\n').next().unwrap_or("");
    let at = names
        .iter()
        .filter_map(|name| line_text.find(&format!("#{name}(")))
        .min()?;
    let end = st.expression_end(line_start + at);
    let after: String = source.get(end..)?.chars().take(200).collect();
    let label = LABEL.find(&after).map_or(0, |m| m.end());
    Some((source[line_start + at..end + label].to_owned(), line))
}

/// The kind of region a held record makes, with its original and its line, or None when the
/// rules wrote it exactly.
fn flagged(record: &Block, st: &State) -> Option<(&'static str, String, usize)> {
    match &record.kind {
        Kind::Sides { .. } => {
            let (original, line) = typst_original(record, st, &["grid"])?;
            Some(("cv-header", original, line))
        }
        Kind::Grid { cells, .. } => {
            // two cells, the second on the right: a CV header in columns other than (1fr, auto),
            // which became a tabular
            let (original, line) = typst_original(record, st, &["grid"])?;
            (cells.len() == 2 && RIGHT_CELL.is_match(&original)).then_some((
                "cv-header",
                original,
                line,
            ))
        }
        Kind::Titlepage { .. } => {
            // the rule keeps its alignment, across and down the page
            let (original, line) = typst_original(record, st, &["page", "align"])?;
            CALLS
                .captures_iter(&original)
                .any(|m| !TITLE_RULE.is_match(&m[1]))
                .then_some(("titlepage", original, line))
        }
        Kind::Table(table) => {
            // grid lines, colour, or columns in proportion (2fr, 1fr) or of a length, which
            // become X or l columns
            let (original, line) = typst_original(record, st, &["figure", "table"])?;
            let sized = COLUMNS.captures(&original).is_some_and(|m| {
                m[1].split(',')
                    .map(trim)
                    .any(|w| !w.is_empty() && w != "auto" && w != "1fr")
            });
            (table.model.lines == TableLines::Grid || sized || LINES_OR_FILL.is_match(&original))
                .then_some(("table-layout", original, line))
        }
        _ => None,
    }
}

/// A held record's LaTeX, between region markers when the rules only approximated it.
pub(super) fn region(record: &Block, text: String, st: &State, ctx: &mut Ctx) -> String {
    let Some((kind, original, line)) = flagged(record, st) else {
        return text;
    };
    let id = new_region(&mut ctx.regions, kind, &st.file, Some(line), original);
    format!(
        "{}\n{text}\n{}",
        marker_line(Format::Latex, &id, Some(kind)),
        marker_line(Format::Latex, &id, None)
    )
}

static FUNCTION: LazyLock<Regex> =
    LazyLock::new(|| re(r"^#let\s+([A-Za-z_][\w-]*)\s*\([^)]*\)\s*=\s*([\s\S]*)$"));
static LOOK: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b(?:fill|stroke|inset|radius|size|weight)\s*:"));
static CALLS_MORE: LazyLock<fancy_regex::Regex> =
    LazyLock::new(|| fre(r"(?:^|[^\w#.-])(?!h\()[a-z][\w.-]*\("));
static HEADER: LazyLock<Regex> =
    LazyLock::new(|| re(r"^#align\(\s*center\s*\)\[\s*#text\(\s*size:"));
static NOT_PROSE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^#(?:let|set|show|import)\s|```|title\(\)"));

/// pandoc's input for one Typst file with each paragraph that calls one of the document's own
/// functions with a look pandoc cannot write (a box, a fill, a stroke, a size), and each centred
/// block that starts with a large line of text (a CV header), between region markers held as
/// blocks. A paragraph that is only the call is an unknown environment, one with text around it
/// an unknown command. Only the body is marked, not the pieces after it.
pub(crate) fn mark_typst_input(input: &str, st: &mut State, ctx: &mut Ctx) -> String {
    let functions: Vec<String> = ctx
        .facts
        .definitions
        .iter()
        .filter_map(|d| {
            let m = FUNCTION.captures(d)?;
            (LOOK.is_match(&m[2]) || is_match(&CALLS_MORE, &m[2])).then(|| m[1].to_owned())
        })
        .collect();
    let calls = (!functions.is_empty()).then(|| {
        let names: Vec<String> = functions.iter().map(|f| regex::escape(f)).collect();
        fre(&format!(r"#({})(?![\w-])[(\[]", names.join("|")))
    });
    let mut out = String::with_capacity(input.len());
    let mut last = 0;
    for p in st.paragraphs.clone() {
        let Some(original) = st.source.get(p.from..p.to).map(str::to_owned) else {
            continue;
        };
        if NOT_PROSE.is_match(&original) || original.split('\n').count() > REGION_LINES {
            continue;
        }
        let name = calls.as_ref().and_then(|calls| {
            let m = calls.captures(&original).ok().flatten()?;
            Some(m.get(1)?.as_str().to_owned())
        });
        let kind = match &name {
            Some(name) => {
                let alone = re(&format!(
                    r"^#{}(?:\([^\n]*?\))?(?:\[[\s\S]*\])+$",
                    regex::escape(name)
                ));
                if alone.is_match(&original) {
                    "unknown-environment"
                } else {
                    "unknown-command"
                }
            }
            None if HEADER.is_match(&original) => "cv-header",
            None => continue,
        };
        let line = line_at(&st.source, p.from);
        let id = new_region(&mut ctx.regions, kind, &st.file, Some(line), original);
        let mut start = marker_line(Format::Latex, &id, Some(kind));
        if let Some(name) = &name {
            start.extend([
                "\n% TODO(spectrum): #",
                name,
                " is a function of this document; its text was kept without its look.",
            ]);
        }
        out.push_str(&input[last..p.start]);
        out.push_str(&st.block(Kind::Raw { latex: start }));
        out.push_str(&input[p.start..p.end]);
        out.push_str(&st.block(Kind::Raw {
            latex: marker_line(Format::Latex, &id, None),
        }));
        last = p.end;
    }
    out.push_str(&input[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::to_latex::prepare_typst;

    #[test]
    fn a_documents_own_looks_and_a_cv_header_are_marked_in_pandocs_input() {
        let mut ctx = Ctx {
            main: "main.typ".to_owned(),
            ..Ctx::default()
        };
        let source = "#let callout(body) = block(fill: luma(235), body)\n#let kbd(key) = box(stroke: 0.5pt, raw(key))\n#let plain(body) = [#body]\n\n#callout[Wear a hat.]\n\nPress #kbd(\"S\") to save, #plain[as ever].\n\n#align(center)[\n  #text(size: 20pt)[Your Name]\n]\n\n#plain[Nothing to mark.]\n";
        let mut prepared = prepare_typst(source, &mut ctx, "main.typ");
        let marked = mark_typst_input(&prepared.input, &mut prepared.state, &mut ctx);
        let found: Vec<(&str, &str, Option<usize>)> = ctx
            .regions
            .iter()
            .map(|r| (r.id.as_str(), r.kind.as_str(), r.line))
            .collect();
        assert_eq!(
            found,
            [
                ("r1", "unknown-environment", Some(5)),
                ("r2", "unknown-command", Some(7)),
                ("r3", "cv-header", Some(9))
            ]
        );
        assert_eq!(ctx.regions[0].original, "#callout[Wear a hat.]");
        let markers: Vec<&str> = prepared
            .state
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                Kind::Raw { latex } => Some(latex.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            markers[0],
            "% spectrum:region r1 start kind=unknown-environment\n% TODO(spectrum): #callout is a function of this document; its text was kept without its look."
        );
        assert_eq!(markers.len(), 6);
        // the markers and the name set in the middle (B-339)
        assert_eq!(marked.matches("SPXB").count(), 7);
    }

    #[test]
    fn a_table_with_grid_lines_and_a_title_page_beyond_the_rule_are_flagged() {
        let mut ctx = Ctx {
            main: "main.typ".to_owned(),
            ..Ctx::default()
        };
        let source = "#set document(title: [T])\n#align(center)[\n  #v(1fr)\n  #title()\n  #line(length: 60%)\n]\n\n#table(columns: 2, [a], [b])\n\n#table(columns: 2, stroke: none, [a], [b]) <tab:plain>\n";
        let prepared = prepare_typst(source, &mut ctx, "main.typ");
        let flags: Vec<Option<(&str, String, usize)>> = prepared
            .state
            .blocks
            .iter()
            .map(|b| flagged(b, &prepared.state))
            .collect();
        assert_eq!(
            flags[0].as_ref().map(|f| (f.0, f.2)),
            Some(("titlepage", 2))
        );
        assert_eq!(
            flags[1],
            Some(("table-layout", "#table(columns: 2, [a], [b])".to_owned(), 8))
        );
        assert_eq!(flags[2], None);
        let text = region(
            &prepared.state.blocks[1],
            "TABLE".to_owned(),
            &prepared.state,
            &mut ctx,
        );
        assert_eq!(
            text,
            "% spectrum:region r1 start kind=table-layout\nTABLE\n% spectrum:region r1 end"
        );
    }

    #[test]
    fn a_long_document_reads_its_source_once() {
        use std::fmt::Write as _;
        // B-168: 2,000 tables took minutes, as each parsed the whole document again
        let mut source = String::new();
        for i in 0..2000 {
            let _ = writeln!(source, "#table(columns: 2, [a{i}], [b])\n");
        }
        let mut ctx = Ctx {
            main: "main.typ".to_owned(),
            ..Ctx::default()
        };
        let state = prepare_typst(&source, &mut ctx, "main.typ").state;
        let started = std::time::Instant::now();
        for (i, block) in state.blocks.iter().enumerate() {
            let (_, original, line) = flagged(block, &state).expect("a table with grid lines");
            assert_eq!(original, format!("#table(columns: 2, [a{i}], [b])"));
            assert_eq!(line, 2 * i + 1);
        }
        assert_eq!(state.blocks.len(), 2000);
        assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    }
}
