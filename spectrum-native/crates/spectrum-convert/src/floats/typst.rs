//! Typst figures and tables.

use std::sync::LazyLock;

use regex::{NoExpand, Regex};

use super::figures::{mm, or, per_row};
use super::tables::{
    fit_merges, fit_part_rules, free_runs, header_rows, merge_at, table_notes, table_rules, widest,
};
use super::{
    FigureAlign, FigureLabels, FigureOptions, FigureSet, FigureSize, SizeMode, TableLines,
    TableModel,
};
use crate::js::{WS, fancy, is_space, json_string, number, one_line, regex, round, trim};

/// Each character that would start markup escaped: \ [ ] # $ @ <, a backtick and /, and * and _ unless inside a word.
fn escape_markup(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let word = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_some_and(char::is_ascii_alphanumeric)
    };
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let escape = match c {
            '\\' | '[' | ']' | '#' | '$' | '@' | '<' | '`' | '/' => true,
            '*' | '_' => !word(i.checked_sub(1)) || !word(Some(i + 1)),
            _ => false,
        };
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A list or heading marker at the start (- + = or 1.) escaped.
fn escape_marker(text: &str) -> String {
    let end = if text.starts_with(['-', '+', '=']) {
        Some(1)
    } else {
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        (digits > 0 && text[digits..].starts_with('.')).then_some(digits + 1)
    };
    match end {
        Some(end) if text[end..].chars().next().is_none_or(is_space) => {
            format!("{}\\{}", &text[..end - 1], &text[end - 1..])
        }
        _ => text.into(),
    }
}

/// Typst's content text on one line, each character that would start markup escaped so it stays text: \ [ ] # $ @
/// <, a backtick and / (// starts a comment), * and _ unless inside a word (`snake_case` is text, *Total bold), and a list or
/// heading marker at the start.
pub fn typst_markup(text: &str) -> String {
    escape_marker(&escape_markup(&one_line(text)))
}

// $…$ or $$…$$ maths, by pandoc's rule as escape_cell's: no space just inside either $ and no digit after ($5 and $6)
static MATHS: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy(&format!(
        r"\$\$[^{WS}](?:[^$]*?[^{WS}])?\$\$(?![0-9])|\$[^{WS}$](?:[^$]*?[^{WS}$])?\$(?![0-9])"
    ))
});

/// Typst maths as written, its \ escapes and linebreaks kept ($a \/ b$ is a slash, not a fraction), [ and ] escaped,
/// and a \ just before the closing $ doubled, so it can't escape that $ and leave the maths open.
fn typst_maths(maths: &str) -> String {
    let mut out = String::with_capacity(maths.len() + 2);
    for c in maths.chars() {
        if c == '[' || c == ']' {
            out.push('\\');
        }
        out.push(c);
    }
    let body = out.trim_end_matches('$');
    if body.len() < out.len() && (body.len() - body.trim_end_matches('\\').len()) % 2 == 1 {
        out.insert(body.len(), '\\');
    }
    out
}

/// A caption's or cell's Typst text: `typst_markup`, but its maths kept as maths. markup: the text is Typst markup
/// already (the converter's), written as it is.
pub fn typst_text(text: &str, markup: bool) -> String {
    if markup {
        return trim(text).into();
    }
    let line = one_line(text);
    // a typed ~ is a character, ~50%, where Typst has a space that doesn't break; as in
    // `escape_cell`, one before a command is LaTeX's tie
    let typed = |text: &str| {
        let text = escape_markup(text).replace('~', "\\~");
        text.replace("\\~\\\\", "~\\\\")
    };
    let mut out = String::new();
    let mut at = 0;
    for found in MATHS.find_iter(&line) {
        // ponytail: a pattern that hits fancy-regex's backtrack limit leaves the rest as text
        let Ok(found) = found else { break };
        out.push_str(&typed(&line[at..found.start()]));
        out.push_str(&typst_maths(found.as_str()));
        at = found.end();
    }
    out.push_str(&typed(&line[at..]));
    escape_marker(&out)
}

/// Typst's placement for LaTeX's letters: t the top, b the bottom, both or p either (auto), and h, H or none in the
/// text, where Typst leaves a figure. span: across both columns, scope: "parent", which only floats, so auto when in
/// the text was chosen.
pub fn typst_placement(letters: &str, span: bool) -> String {
    let (t, b, p) = (
        letters.contains('t'),
        letters.contains('b'),
        letters.contains('p'),
    );
    let place = if letters.contains('H') {
        ""
    } else if (t && b) || p {
        "auto"
    } else if t {
        "top"
    } else if b {
        "bottom"
    } else {
        ""
    };
    if span {
        format!(
            ", placement: {}, scope: \"parent\"",
            if place.is_empty() { "auto" } else { place }
        )
    } else if place.is_empty() {
        String::new()
    } else {
        format!(", placement: {place}")
    }
}

fn typst_float(body: &str, caption: &str, label: &str, markup: bool, place: &str) -> String {
    let caption = if trim(caption).is_empty() {
        String::new()
    } else {
        format!(", caption: [{}]", typst_text(caption, markup))
    };
    format!("#figure({body}{caption}{place}){}", typst_label(label))
}

fn typst_label(label: &str) -> String {
    let label = trim(label);
    if label.is_empty() {
        String::new()
    } else {
        // a space or any other mark ends a label's name in Typst
        let name = label.replace(
            |c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')),
            "-",
        );
        format!(" <{}>", name.trim_end_matches([':', '.']))
    }
}

// a project file's path from Typst's root, the project's folder, so a chapter in a subfolder finds it too
fn typst_path(path: &str) -> String {
    json_string(&format!("/{}", path.trim_start_matches('/')))
}

pub(super) fn percent(fraction: f64) -> String {
    if fraction.is_nan() {
        return "NaN%".into();
    }
    format!("{}%", number(round(fraction.clamp(0.0, 1.0) * 100.0)))
}

/// A Typst image at a size: Typst can't crop, so a trim is left out; a scale reflows, so the text makes room. alt:
/// what it shows, read by screen readers, which PDF/UA-1 export needs.
fn typst_image(path: &str, size: Option<&FigureSize>, fraction: f64, alt: &str) -> String {
    let fallback = FigureSize {
        fraction,
        scale: 1.0,
        ..FigureSize::default()
    };
    let s = size.unwrap_or(&fallback);
    let args = match s.mode {
        SizeMode::Width => format!("width: {}", mm(s.width)),
        SizeMode::Height => format!("height: {}", mm(s.height)),
        SizeMode::Box => format!(
            "width: {}, height: {}, fit: \"contain\"",
            mm(s.width),
            mm(s.height)
        ),
        SizeMode::Scale => String::new(),
        SizeMode::Line => format!("width: {}", percent(s.fraction)),
    };
    let alt = one_line(alt);
    let described = if alt.is_empty() {
        String::new()
    } else {
        format!(
            ", alt: \"{}\"",
            alt.replace('\\', "\\\\").replace('"', "\\\"")
        )
    };
    let args = if args.is_empty() {
        args
    } else {
        format!(", {args}")
    };
    let image = format!("image({}{args}{described})", typst_path(path));
    if s.mode == SizeMode::Scale {
        format!(
            "scale({}%, reflow: true, {image})",
            number(round(or(s.scale, 1.0) * 100.0))
        )
    } else {
        image
    }
}

/// A Typst figure: `#figure(image("/path", width: 80%), caption: [caption]) <label>`.
pub fn figure_typst(o: &FigureOptions) -> String {
    let image = typst_image(&o.path, o.size.as_ref(), o.width.unwrap_or(1.0), &o.alt);
    typst_float(
        &image,
        &o.caption,
        &o.label,
        o.markup,
        &typst_placement(&o.placement, o.span),
    )
}

/// Several images in a Typst grid. Sub-figures are the house `#subfigure`, each with its own label, so
/// @fig:measured prints Figure 1a; separate figures are a figure each in the grid, each with its own label.
pub fn figure_set_typst(f: &FigureSet) -> String {
    let n = per_row(f);
    let align = match f.align {
        FigureAlign::Top => "top",
        FigureAlign::Centre => "horizon",
        FigureAlign::Bottom => "bottom",
    };
    let grid = |cells: Vec<String>| {
        format!(
            "grid(columns: {n}, gutter: 1em, align: {align}, {})",
            cells.join(", ")
        )
    };
    // a label attaches to the figure before it in markup, so each cell is markup holding its labelled figure
    let labelled = |func: &str| -> Vec<String> {
        f.panels
            .iter()
            .map(|p| {
                let image = typst_image(&p.path, Some(&f.size), 1.0, &p.alt);
                format!(
                    "[#{func}({image}, caption: [{}]){}]",
                    typst_text(&p.caption, f.markup),
                    typst_label(&p.label)
                )
            })
            .collect()
    };
    if f.labels == FigureLabels::Separate {
        return format!("#{}", grid(labelled("figure")));
    }
    let cells = if f.labels == FigureLabels::Sub {
        labelled("subfigure")
    } else {
        f.panels
            .iter()
            .map(|p| typst_image(&p.path, Some(&f.size), 1.0, &p.alt))
            .collect()
    };
    typst_float(
        &grid(cells),
        &f.caption,
        &f.label,
        f.markup,
        &typst_placement(&f.placement, f.span),
    )
}

/// A Typst diagram file included as a figure: `#figure(include "/diagrams/x.typ", caption: [caption]) <label>`.
pub fn figure_typst_include(o: &FigureOptions) -> String {
    typst_float(
        &format!("include {}", typst_path(&o.path)),
        &o.caption,
        &o.label,
        o.markup,
        &typst_placement(&o.placement, o.span),
    )
}

fn typst_align(align: Option<&String>) -> &'static str {
    match align.map(String::as_str) {
        Some("c") => "center",
        Some("r" | "S") => "right",
        _ => "left",
    }
}

/// A Typst table, its header row as table.header when the model has one. Typst draws every line unless told
/// otherwise, so any other set is stroke: none and a table.hline or table.vline per line, booktabs' heavier at the
/// top and bottom. Merged cells are table.cell with a colspan and rowspan, and a line stops either side of a cell
/// merged across it.
#[allow(
    clippy::too_many_lines,
    reason = "one writer, kept in the order of 2.8's"
)]
pub fn table_typst(m: &TableModel) -> String {
    let cols = widest(m);
    let rows = m.cells.len();
    let merges = fit_merges(&m.merges, rows, cols);
    let cell = |r: usize, c: usize| -> Option<String> {
        let merge = merge_at(&merges, r, c);
        if merge.is_some_and(|g| r != g.r || c != g.c) {
            return None;
        }
        let content = format!(
            "[{}]",
            typst_cell(m.cells[r].get(c).map_or("", String::as_str), m)
        );
        let Some(g) = merge else { return Some(content) };
        let mut spans = Vec::new();
        if g.cols > 1 {
            spans.push(format!("colspan: {}", g.cols));
        }
        if g.rows > 1 {
            spans.push(format!("rowspan: {}", g.rows));
        }
        Some(format!("table.cell({}){content}", spans.join(", ")))
    };
    let row = |r: usize| {
        (0..cols)
            .filter_map(|c| cell(r, c))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut parts = vec![format!("columns: {cols}")];
    let align: Vec<&str> = (0..cols).map(|i| typst_align(m.align.get(i))).collect();
    if align.iter().any(|a| *a != "left") {
        parts.push(format!("align: ({})", align.join(", ")));
    }
    let rules = table_rules(m, Some(cols));
    let (h, v) = (&rules.h, &rules.v);
    let short = fit_part_rules(&m.part_rules, rows, cols);
    let booktabs = m.lines == TableLines::Booktabs;
    if booktabs || h.contains(&0) || v.contains(&0) || !merges.is_empty() || !short.is_empty() {
        let weight = |y: usize| {
            if !booktabs {
                ""
            } else if y == 0 || y == rows {
                ", stroke: 0.08em"
            } else {
                ", stroke: 0.05em"
            }
        };
        let hline = |y: usize, from: usize, to: usize, stroke: &str| {
            let range = if from > 0 || to + 1 < cols {
                format!(", start: {from}, end: {}", to + 1)
            } else {
                String::new()
            };
            format!("table.hline(y: {y}{range}{stroke})")
        };
        parts.push("stroke: none".into());
        for (y, &n) in h.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let runs = if y == 0 || y == rows {
                vec![(0, cols - 1)]
            } else {
                free_runs(&merges, y, cols).0
            };
            parts.extend(runs.iter().map(|&(a, b)| hline(y, a, b, weight(y))));
        }
        let stroke = if booktabs { ", stroke: 0.03em" } else { "" };
        parts.extend(
            short
                .iter()
                .filter(|p| h[p.row + 1] == 0)
                .map(|p| hline(p.row + 1, p.from, p.to, stroke)),
        );
        parts.extend(
            v.iter()
                .enumerate()
                .filter(|(_, n)| **n > 0)
                .map(|(x, _)| format!("table.vline(x: {x})")),
        );
    }
    // the header holds every row a cell merged down from its first row reaches
    let header = header_rows(m, &merges);
    if header > 0 {
        let head: Vec<String> = (0..header).map(row).filter(|r| !r.is_empty()).collect();
        parts.push(format!("table.header({})", head.join(", ")));
    }
    parts.extend((header..rows).map(row).filter(|r| !r.is_empty()));
    let table = format!("table({})", parts.join(", "));
    // notes go under the table, inside the figure with it, a lettered one with its letter raised as \tnote{a} is
    // ponytail: the notes are as wide as the column, not the table as threeparttable's are; a box the table's width if wanted
    let notes = if m.markup {
        Vec::new()
    } else {
        table_notes(&m.notes)
    };
    let notes_block = if notes.is_empty() {
        String::new()
    } else {
        let items: Vec<String> = notes
            .iter()
            .map(|n| {
                let mark = if n.mark.is_empty() {
                    String::new()
                } else {
                    format!("#super[{}] ", typst_markup(&n.mark))
                };
                format!("{mark}{}", typst_text(&n.text, false))
            })
            .collect();
        format!(
            "#block(width: 100%, align(left, text(size: 0.85em)[{}]))",
            items.join(" \\ ")
        )
    };
    if !m.float {
        return if notes_block.is_empty() {
            format!("#{table}")
        } else {
            format!("#{table}\n{notes_block}")
        };
    }
    let body = if notes_block.is_empty() {
        table
    } else {
        format!("[#{table}\n{notes_block}]")
    };
    typst_float(
        &body,
        &m.caption,
        &m.label,
        m.markup,
        &typst_placement(&m.placement, m.span),
    )
}

static TNOTE: LazyLock<Regex> = LazyLock::new(|| regex(r"\\\\tnote\{([^{}]*)\}"));
static BREAK: LazyLock<Regex> = LazyLock::new(|| regex(&format!(r"[{WS}]*\\\\\\\\[{WS}]*")));

/// A cell's Typst text: a \tnote{a} its note's raised letter, and with line breaks on, each \\ Typst's line break.
fn typst_cell(text: &str, m: &TableModel) -> String {
    if m.markup {
        return typst_text(text, true);
    }
    // typst_text doubles each backslash: \tnote{a} is \\tnote{a} by then, and \\ four of them
    let cell = TNOTE
        .replace_all(&typst_text(text, false), "#super[${1}]")
        .into_owned();
    if m.breaks {
        BREAK.replace_all(&cell, NoExpand(" \\ ")).into_owned()
    } else {
        cell
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(MATHS.is_match("$x$").unwrap_or(false));
        assert!(TNOTE.is_match("\\\\tnote{a}"));
        assert!(BREAK.is_match(" \\\\\\\\ "));
    }
}
