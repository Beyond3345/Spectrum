//! Markdown (pandoc) figures and pipe tables.

use super::figures::mm;
use super::js::{one_line, trim};
use super::tables::{fit_merges, merge_at, widest};
use super::typst::percent;
use super::{FigureOptions, SizeMode, TableModel};

/// A Markdown image with its label and width: `![caption](path){#label width=80%}`.
pub fn figure_markdown(o: &FigureOptions) -> String {
    let caption = one_line(&o.caption).replace('[', "\\[").replace(']', "\\]");
    // pandoc takes a width and a height; a scale or crop has no attribute, so they stay at the line share
    let width = o.width.unwrap_or(f64::NAN);
    let size = match &o.size {
        Some(s) if s.mode == SizeMode::Width => format!("width={}", mm(s.width)),
        Some(s) if s.mode == SizeMode::Height => format!("height={}", mm(s.height)),
        Some(s) if s.mode == SizeMode::Box => {
            format!("width={} height={}", mm(s.width), mm(s.height))
        }
        Some(s) if s.mode == SizeMode::Line => format!("width={}", percent(s.fraction)),
        _ => format!("width={}", percent(width)),
    };
    let label = trim(&o.label);
    let label = if label.is_empty() {
        String::new()
    } else {
        format!("#{label} ")
    };
    format!("![{caption}]({}){{{label}{size}}}", o.path)
}

/// A Markdown pipe table, with `Table: caption {#label}` under it.
pub fn table_markdown(m: &TableModel) -> String {
    let cols = widest(m);
    let row = |cells: &[String]| {
        let cells: Vec<String> = (0..cols)
            .map(|i| one_line(cells.get(i).map_or("", String::as_str)).replace('|', "\\|"))
            .collect();
        format!("| {} |", cells.join(" | "))
    };
    // pipe tables can't merge cells: the merged text stays in its first cell and the cells it covers are left empty
    let merges = fit_merges(&m.merges, m.cells.len(), cols);
    let cells: Vec<Vec<String>> = m
        .cells
        .iter()
        .enumerate()
        .map(|(i, r)| {
            r.iter()
                .enumerate()
                .map(|(j, value)| match merge_at(&merges, i, j) {
                    Some(g) if !(g.r == i && g.c == j) => String::new(),
                    _ => value.clone(),
                })
                .collect()
        })
        .collect();
    let empty = vec![String::new(); cols];
    let header = if m.header && !cells.is_empty() {
        &cells[0]
    } else {
        &empty
    };
    let body = if m.header {
        cells.get(1..).unwrap_or_default()
    } else {
        &cells[..]
    };
    let rule = |i: usize| match m.align.get(i).map(String::as_str) {
        Some("l") => ":---",
        Some("c") => ":---:",
        Some("r" | "S") => "---:",
        _ => "---",
    };
    let mut lines = vec![
        row(header),
        format!(
            "| {} |",
            (0..cols).map(rule).collect::<Vec<_>>().join(" | ")
        ),
    ];
    lines.extend(body.iter().map(|r| row(r)));
    let (caption, label) = (trim(&m.caption), trim(&m.label));
    if m.float && (!caption.is_empty() || !label.is_empty()) {
        lines.push(String::new());
        let label = if label.is_empty() {
            String::new()
        } else {
            format!(" {{#{label}}}")
        };
        lines.push(format!("Table: {caption}{label}"));
    }
    lines.join("\n")
}
