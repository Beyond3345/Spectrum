//! A LaTeX table: tabular, tabularx or xltabular, with booktabs or ruled lines, merged cells, S columns and notes.

use std::sync::LazyLock;

use super::figures::{label_line, latex_label, placed, placement_of};
use super::tables::{
    escape_cell, fit_merges, fit_part_rules, free_runs, header_rows, is_number, merge_at,
    number_format, table_notes, table_rules,
};
use super::{TableEnv, TableLines, TableModel};
use crate::js::{fancy, one_line, trim};

// a \\ and the [ or * that opens its next line, but not a typed length: \\[2pt]
static AFTER_BREAK: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy(r"(\\\\\s*)(?=[\[*])(?!\[\s*-?[0-9.]+\s*(?:pt|mm|cm|in|ex|em|bp|pc|sp)\s*\])")
});

fn indented(lines: &[String]) -> impl Iterator<Item = String> + '_ {
    lines.iter().map(|line| format!("    {line}"))
}

/// The table's LaTeX.
#[allow(
    clippy::too_many_lines,
    reason = "one writer, kept in the order of 2.8's"
)]
pub fn table_latex(m: &TableModel) -> String {
    let cols = m.align.len();
    let rows = m.cells.len();
    let mut align = m.align.clone();
    // tabularx and xltabular need a column that takes up the rest of the width: the last one that isn't numbers
    if m.env != TableEnv::Tabular
        && !align.iter().any(|a| a == "X")
        && let Some(j) = align.iter().rposition(|a| a != "S").or(cols.checked_sub(1))
    {
        align[j] = "X".into();
    }
    let merges = fit_merges(&m.merges, rows, cols);
    let rules = table_rules(m, Some(cols));
    let (h, v) = (&rules.h, &rules.v);
    let booktabs = m.lines == TableLines::Booktabs;
    // the header row and merged cells are text, not numbers to line up
    let formats: Vec<String> = align
        .iter()
        .enumerate()
        .map(|(j, a)| {
            if a == "S" {
                number_format(&m.cells, j, |r| {
                    (m.header && r == 0) || merge_at(&merges, r, j).is_some()
                })
            } else {
                String::new()
            }
        })
        .collect();
    let bar = |on: u8| if on > 0 { "|" } else { "" };
    let mut spec = String::new();
    for (j, a) in align.iter().enumerate() {
        spec.push_str(bar(v[j]));
        if a == "S" && !formats[j].is_empty() {
            spec.push_str("S[table-format=");
            spec.push_str(&formats[j]);
            spec.push(']');
        } else {
            spec.push_str(a);
        }
    }
    spec.push_str(bar(v[cols]));
    let latex = |value: &str| {
        if m.escape {
            escape_cell(&one_line(value))
        } else {
            one_line(value)
        }
    };
    let text = |value: &str| {
        let t = latex(value);
        if m.breaks && t.contains("\\\\") {
            // \\ there would take a [V] after it as a length and a * as its star, as a row's does
            let t = AFTER_BREAK.replace_all(&t, "$1{}");
            format!("\\makecell{{{t}}}")
        } else {
            t
        }
    };

    // a cell's LaTeX, or None where a \multicolumn to its left takes it in
    let cell = |r: usize, j: usize| -> Option<String> {
        let merge = merge_at(&merges, r, j);
        if merge.is_some_and(|g| j != g.c) {
            return None;
        }
        let top = merge.is_none_or(|g| r == g.r);
        let mut body = if top {
            text(m.cells[r].get(j).map_or("", String::as_str))
        } else {
            String::new()
        };
        if let Some(g) = merge {
            if g.rows > 1 && top {
                body = format!("\\multirow{{{}}}{{*}}{{{body}}}", g.rows);
            }
            if g.cols > 1 {
                let left = if j == 0 { bar(v[0]) } else { "" };
                return Some(format!(
                    "\\multicolumn{{{}}}{{{left}c{}}}{{{body}}}",
                    g.cols,
                    bar(v[j + g.cols])
                ));
            }
        }
        // text in an S column goes in braces, or siunitx tries to read it as a number
        if align.get(j).is_some_and(|a| a == "S") && !body.is_empty() && !is_number(trim(&body)) {
            body = format!("{{{body}}}");
        }
        Some(body)
    };
    let row_line = |r: usize| {
        let line = (0..m.cells[r].len())
            .filter_map(|j| cell(r, j))
            .collect::<Vec<_>>()
            .join(" & ");
        // \\ (and \toprule, \midrule) would take a leading [1] as its optional argument, and a * as its star
        let guard = if line.starts_with(['[', '*']) {
            "{}"
        } else {
            ""
        };
        format!("{guard}{line} \\\\")
    };
    let part = |a: usize, b: usize, trim: &str| {
        if booktabs {
            format!("\\cmidrule{trim}{{{}-{}}}", a + 1, b + 1)
        } else {
            format!("\\cline{{{}-{}}}", a + 1, b + 1)
        }
    };
    let part_rules = fit_part_rules(&m.part_rules, rows, cols);
    // the rules between row i - 1 and row i: booktabs' are heavier at the top and bottom, a double line is \hline
    // twice, and a rule that would cut through a cell merged down the rows stops either side of it
    let rule = |i: usize| -> Vec<String> {
        let mut out = Vec::new();
        let (runs, full) = free_runs(&merges, i, cols);
        let hline = "\\hline".repeat(usize::from(h[i]));
        if h[i] > 0 {
            if i == 0 {
                out.push(if booktabs { "\\toprule".into() } else { hline });
            } else if i == rows {
                out.push(if booktabs {
                    "\\bottomrule".into()
                } else {
                    hline
                });
            } else if full {
                out.push(if booktabs { "\\midrule".into() } else { hline });
            } else if !runs.is_empty() {
                out.push(
                    runs.iter()
                        .map(|&(a, b)| part(a, b, ""))
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
        }
        // a short rule where there is no rule across already
        if h[i] == 0 && i > 0 {
            let short: Vec<String> = part_rules
                .iter()
                .filter(|p| p.row == i - 1)
                .map(|p| part(p.from, p.to, "(lr)"))
                .collect();
            if !short.is_empty() {
                out.push(short.join(" "));
            }
        }
        out
    };
    let caption = latex(&m.caption);

    if m.env == TableEnv::Xltabular {
        // a long table: the caption and header open it, the header repeats on each page, and each page but the last
        // says it goes on
        let first = header_rows(m, &merges);
        let mut head = rule(0);
        for r in 0..first {
            head.push(row_line(r));
            head.extend(rule(r + 1));
        }
        let mut body = Vec::new();
        for r in first..rows {
            body.push(row_line(r));
            if r + 1 < rows {
                body.extend(rule(r + 1));
            }
        }
        let mut inside = Vec::new();
        if m.float {
            let label = trim(&m.label);
            let label = if label.is_empty() {
                String::new()
            } else {
                format!("\\label{{{}}}", latex_label(label))
            };
            inside.push(format!("\\caption{{{caption}}}{label} \\\\"));
        }
        inside.extend(head.iter().cloned());
        inside.push("\\endfirsthead".into());
        inside.extend(head);
        inside.push("\\endhead".into());
        inside.push(format!(
            "\\multicolumn{{{cols}}}{{r}}{{\\emph{{Continued on the next page}}}} \\\\"
        ));
        inside.push("\\endfoot".into());
        inside.extend(rule(rows));
        inside.push("\\endlastfoot".into());
        inside.extend(body);
        let mut out = vec![format!("\\begin{{xltabular}}{{\\linewidth}}{{{spec}}}")];
        out.extend(indented(&inside));
        out.push("\\end{xltabular}".into());
        return out.join("\n");
    }

    let mut lines = rule(0);
    for r in 0..rows {
        lines.push(row_line(r));
        lines.extend(rule(r + 1));
    }
    let mut tabular = vec![if m.env == TableEnv::Tabularx {
        format!("\\begin{{tabularx}}{{\\linewidth}}{{{spec}}}")
    } else {
        format!("\\begin{{tabular}}{{{spec}}}")
    }];
    tabular.extend(indented(&lines));
    tabular.push(format!("\\end{{{}}}", m.env.name()));
    let notes = table_notes(&m.notes);
    let mut note_lines = Vec::new();
    if !notes.is_empty() {
        note_lines.push("\\begin{tablenotes}".into());
        note_lines.push("    \\small".into());
        for n in &notes {
            let mark = if n.mark.is_empty() {
                String::new()
            } else {
                format!("[{}]", n.mark)
            };
            let text = if m.escape {
                escape_cell(&n.text)
            } else {
                n.text.clone()
            };
            note_lines.push(format!("    \\item{mark} {text}"));
        }
        note_lines.push("\\end{tablenotes}".into());
    }
    // threeparttable keeps the notes, and the caption, to the table's own width
    let inner = |captioned: Vec<String>| -> Vec<String> {
        let mut all = captioned;
        all.extend(tabular.iter().cloned());
        if notes.is_empty() {
            return all;
        }
        all.extend(note_lines.iter().cloned());
        let mut out = vec!["\\begin{threeparttable}".to_string()];
        out.extend(indented(&all));
        out.push("\\end{threeparttable}".into());
        out
    };
    // on its own, not inline in the paragraph around it, and without its indent pushing tabularx into the margin
    if !m.float {
        let mut out = vec!["\\begin{center}".to_string()];
        out.extend(indented(&inner(Vec::new())));
        out.push("\\end{center}".into());
        return out.join("\n");
    }
    let star = if m.span { "*" } else { "" };
    let mut captioned = vec![format!("\\caption{{{caption}}}")];
    captioned.extend(label_line(&m.label, ""));
    let mut out = vec![
        format!(
            "\\begin{{table{star}}}{}",
            placed(&placement_of(&m.placement, m.span))
        ),
        "    \\centering".into(),
    ];
    out.extend(indented(&inner(captioned)));
    out.push(format!("\\end{{table{star}}}"));
    out.join("\n")
}
