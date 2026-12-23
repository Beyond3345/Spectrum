//! A LaTeX table read into the table tool's model (2.8's `tableRecord`, `tabularModel`,
//! `columnSpec` and `tableRows`).

use super::blocks::{caption_piece, command_in, figure_record, label_in, piece, rest_of, without};
use super::context::Ctx;
use super::re::{self, all, exec, g, re, span, test};
use super::some_label;
use super::state::{BlockKind, State, Table, Tabular};
use crate::floats::{TableEnv, TableLines, TableMerge, TableModel, TablePartRule, table_edges};
use crate::js::trim;
use crate::latex_read::{
    Env, brace_arg, command_args, environments, optional_arg, split_top, typst_length,
};
use crate::units::group_digits;

/// A column: its align letter (l c r, S for siunitx's numbers, X) and its Typst width.
struct Column {
    align: String,
    width: String,
}

/// A column specification as align letters and Typst widths: l c r, S for siunitx's numbers, X
/// and p{…} for widths.
fn column_spec(spec: &str) -> Vec<Column> {
    let mut s = spec.to_owned();
    for _ in 0..5 {
        if !test(re!(r"\*\s*\{"), &s) {
            break;
        }
        s = re::replace(re!(r"\*\s*\{(\d+)\}\s*\{([^{}]*)\}"), &s, |m| {
            // one more than a table may have, so tabular_model refuses it, and no more
            let times = g(m, 1).parse::<usize>().unwrap_or(crate::MAX_COLUMNS + 1);
            let longest = if s.len() > 10 * crate::MAX_COLUMNS {
                1
            } else {
                crate::MAX_COLUMNS + 1
            };
            g(m, 2).repeat(times.min(longest))
        });
    }
    let column = |align: &str, width: &str| Column {
        align: align.to_owned(),
        width: width.to_owned(),
    };
    let mut cols = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let ch = s[i..].chars().next().unwrap_or(' ');
        let after = i + ch.len_utf8();
        i = after;
        if crate::js::is_space(ch) || ch == '|' {
            continue;
        }
        match ch {
            '@' | '!' | '<' | '>' => {
                if let Some(group) = brace_arg(&s, after) {
                    i = group.end;
                }
            }
            'S' | 's' => {
                if let Some(options) = optional_arg(&s, after) {
                    i = options.end;
                }
                cols.push(column("S", "auto"));
            }
            'p' | 'm' | 'b' => {
                let group = brace_arg(&s, after);
                if let Some(group) = &group {
                    i = group.end;
                }
                let width = group.and_then(|g| typst_length(&g.arg));
                cols.push(column("l", width.as_deref().unwrap_or("auto")));
            }
            'X' => cols.push(column("X", "1fr")),
            'l' | 'c' | 'r' => cols.push(column(&ch.to_string(), "auto")),
            'L' | 'C' | 'R' => cols.push(column(&ch.to_lowercase().to_string(), "auto")),
            _ => cols.push(column("l", "auto")),
        }
    }
    cols
}

/// A rule drawn above a row: across the table, or over some columns (from, to; -1 for column 0
/// typed as 0).
#[derive(Clone, PartialEq)]
enum Rule {
    Full,
    Part(i64, i64),
}

/// A tabular's row: the rules drawn above it and its text; None for the rules below the last row.
struct Row {
    before: Vec<Rule>,
    text: Option<String>,
}

/// A tabular's body split at `\\` and `\tabularnewline` outside braces.
fn row_parts(body: &str) -> Vec<&str> {
    let b = body.as_bytes();
    let mut parts = Vec::new();
    let mut depth = 0i64;
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => {
                let double = b.get(i + 1) == Some(&b'\\');
                if depth == 0 && (double || body[i..].starts_with("\\tabularnewline")) {
                    parts.push(&body[start..i]);
                    i += if double { 2 } else { "\\tabularnewline".len() };
                    if let Some(space) = optional_arg(body, i)
                        && test(re!(r"(?i)^[\d.\s]*[a-z]+$"), &space.arg)
                    {
                        i = space.end;
                    }
                    start = i;
                    continue;
                }
                i += 1;
            }
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    parts.push(re::slice(body, start, body.len()));
    parts
}

/// A tabular's rows, each with the rules drawn above it, and the rules below the last as one more
/// row. The rules are booktabs', and the older ones read as the same.
fn table_rows(body: &str) -> Vec<Row> {
    let rule = re!(
        r"^\s*\\(toprule|midrule|bottomrule|hline|cmidrule|cline|addlinespace|morecmidrules|specialrule)(?![A-Za-z])"
    );
    let mut rows = Vec::new();
    for part in row_parts(body) {
        let mut rest = part;
        let mut rules = Vec::new();
        while let Some(m) = exec(rule, rest) {
            let name = g(&m, 1);
            let mut end = span(&m).1;
            if let Some(options) = optional_arg(rest, end) {
                end = options.end;
            }
            if let Some(sides) = exec(re!(r"^\s*\([lr]*\)"), &rest[end..]) {
                end += span(&sides).1;
            }
            let range = if matches!(name, "cmidrule" | "cline" | "specialrule") {
                brace_arg(rest, end)
            } else {
                None
            };
            if let Some(range) = &range {
                end = range.end;
            }
            if name == "specialrule" {
                for _ in 0..2 {
                    end = brace_arg(rest, end).map_or(end, |a| a.end);
                }
            }
            if matches!(
                name,
                "toprule" | "midrule" | "bottomrule" | "hline" | "specialrule"
            ) {
                rules.push(Rule::Full);
            } else if let Some(columns) = range
                .as_ref()
                .and_then(|r| exec(re!(r"^\s*(\d+)\s*-\s*(\d+)\s*$"), &r.arg))
            {
                // a rule past the last column is drawn to it
                let column = |n: usize| match g(&columns, n).parse::<i64>() {
                    Ok(n) => n.min(1000) - 1,
                    Err(_) => 999,
                };
                rules.push(Rule::Part(column(1), column(2)));
            }
            rest = &rest[end..];
        }
        rows.push(Row {
            before: rules,
            text: Some(rest.to_owned()),
        });
    }
    // the last part holds only the rules under the last row
    let last = rows.pop();
    match last {
        Some(last) if last.text.as_deref().is_some_and(|t| trim(t).is_empty()) => rows.push(Row {
            before: last.before,
            text: None,
        }),
        Some(last) => {
            rows.push(last);
            rows.push(Row {
                before: Vec::new(),
                text: None,
            });
        }
        None => {}
    }
    rows
}

/// A count LaTeX gives a merged cell, 1 for one that isn't a number.
fn count(text: &str) -> usize {
    let n = re::number(text);
    if n.is_nan() || n < 1.0 {
        1
    } else {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a count of columns, at least 1"
        )]
        let n = n.min(1000.0) as usize;
        n
    }
}

/// One row's cells as pieces, with the cells it merges.
fn row_cells(
    text: &str,
    row: usize,
    spec: &[Column],
    merges: &mut Vec<TableMerge>,
    st: &mut State,
    ctx: &mut Ctx,
) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = Vec::new();
    for raw in split_top(text, b'&') {
        let mut text = trim(raw).to_owned();
        let (mut cols, mut rows) = (1, 1);
        let starts = |text: &str, name: &str| {
            text.strip_prefix(name)
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphabetic()))
        };
        if starts(&text, "\\multicolumn")
            && let Some(multi) = command_args(&text, "\\multicolumn".len(), "mmm")
        {
            cols = count(multi.get(0));
            trim(multi.get(2)).clone_into(&mut text);
        }
        if starts(&text, "\\multirow")
            && let Some(multi) = command_args(&text, "\\multirow".len(), "omomm")
        {
            rows = count(multi.get(1));
            trim(multi.get(4)).clone_into(&mut text);
        }
        if starts(&text, "\\makecell")
            && let Some(cell) = command_args(&text, "\\makecell".len(), "om")
        {
            cell.get(1).clone_into(&mut text);
        }
        let column = out.len();
        if spec.get(column).is_some_and(|c| c.align == "S")
            && test(re!(r"^-?\d+(?:\.\d+)?$"), &text)
        {
            text = match text.strip_prefix('-') {
                Some(digits) => format!("-{}", group_digits(digits)),
                None => group_digits(&text),
            };
        }
        if let Some(inner) = exec(re!(r"^\{([\s\S]*)\}$"), &text) {
            text = g(&inner, 1).to_owned();
        }
        if cols > 1 || rows > 1 {
            merges.push(TableMerge {
                r: row,
                c: column,
                rows,
                cols,
            });
        }
        out.push((!text.is_empty()).then(|| piece(st, ctx, &text, false)));
        out.extend(std::iter::repeat_n(None, cols - 1));
    }
    out
}

/// An xltabular's rows without the header and footer rows repeated on each page, which Typst's
/// table.header does itself; with its caption row's caption and label.
fn long_rows(rows_text: &str) -> (String, Option<String>, Option<String>) {
    let first = rows_text.find("\\endfirsthead");
    let head = rows_text.find("\\endhead");
    let last_foot = rows_text.find("\\endlastfoot");
    let mut top = first
        .or(head)
        .map_or(String::new(), |at| rows_text[..at].to_owned());
    let (mut caption, mut label) = (None, None);
    if let Some(cap) = command_in(&top, "caption", "om", false) {
        caption = Some(cap.arg(1).to_owned());
        label = some_label(label_in(&top));
        // 2.8 cut to just past the row's \\, or from the second character when it has none
        let cut = top[cap.end.min(top.len())..].find("\\\\").map_or_else(
            || top.chars().next().map_or(0, char::len_utf8),
            |at| cap.end + at + 2,
        );
        top = format!("{}{}", &top[..cap.start], re::slice(&top, cut, top.len()));
    }
    let foot = last_foot.map_or("", |last| {
        let from = rows_text
            .find("\\endfoot")
            .map_or(7, |at| at + "\\endfoot".len());
        re::slice(rows_text, from, last)
    });
    let rest = match (last_foot, head) {
        (Some(last), _) => &rows_text[last + "\\endlastfoot".len()..],
        (None, Some(head)) => &rows_text[head + "\\endhead".len()..],
        (None, None) => rows_text,
    };
    let top = re::replace_first(re!(r"\\label\s*\{[^}]*\}"), &top, |_| String::new());
    (format!("{top}{rest}{foot}"), caption, label)
}

/// One tabular as the table tool's model, its cells pieces.
fn tabular_model(tab: &Env, st: &mut State, ctx: &mut Ctx) -> Tabular {
    let spec_of = match tab.name.as_str() {
        "tabularx" => "mm",
        "xltabular" => "omm",
        "tabular*" => "mom",
        _ => "om",
    };
    let args = command_args(&tab.body, 0, spec_of);
    let columns = args
        .as_ref()
        .and_then(|a| a.args.last().cloned().flatten())
        .unwrap_or_default();
    let spec = column_spec(&columns);
    ctx.too_big |= spec.len() > crate::MAX_COLUMNS;
    let mut rows_text = tab.body[args.as_ref().map_or(0, |a| a.end)..].to_owned();
    let (mut caption, mut label) = (None, None);
    if tab.name == "xltabular" {
        (rows_text, caption, label) = long_rows(&rows_text);
    }
    let rows = table_rows(&rows_text);
    let mut cells: Vec<Vec<Option<usize>>> = Vec::new();
    let mut merges = Vec::new();
    for row in &rows {
        if let Some(text) = &row.text {
            let out = row_cells(text, cells.len(), &spec, &mut merges, st, ctx);
            cells.push(out);
        }
    }
    let width = cells
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(spec.len());
    for row in &mut cells {
        row.resize(width, None);
    }
    // the rule above each row, and the header: the rows before the first rule across after the top
    let full = |i: usize| rows.get(i).is_some_and(|r| r.before.contains(&Rule::Full));
    let n = cells.len();
    let head = (1..n).find(|i| full(*i)).unwrap_or(0);
    let header = head > 0 && head <= (n.saturating_sub(1)).max(1);
    let preset = |i: usize| i == 0 || i == n || (header && i == 1);
    let toggled: Vec<String> = table_edges(n, width, header)
        .h
        .into_iter()
        .enumerate()
        .filter(|(i, _)| full(*i) != preset(*i))
        .map(|(_, edge)| edge)
        .collect();
    let mut part_rules = Vec::new();
    for i in (1..n).filter(|i| !full(*i)) {
        for rule in &rows[i].before {
            // a rule from column 0 (typed 0-…) is none the table tool can draw
            if let Rule::Part(from, to) = rule
                && let (Ok(from), Ok(to)) = (usize::try_from(*from), usize::try_from(*to))
            {
                part_rules.push(TablePartRule {
                    row: i - 1,
                    from,
                    to,
                });
            }
        }
    }
    let widths: Vec<&str> = spec.iter().map(|c| c.width.as_str()).collect();
    Tabular {
        model: TableModel {
            env: match tab.name.as_str() {
                "tabularx" => TableEnv::Tabularx,
                "xltabular" => TableEnv::Xltabular,
                _ => TableEnv::Tabular,
            },
            align: (0..width)
                .map(|i| spec.get(i).map_or("l", |c| c.align.as_str()).to_owned())
                .collect(),
            lines: TableLines::Booktabs,
            toggled,
            header,
            merges,
            part_rules,
            markup: true,
            ..TableModel::default()
        },
        widths: widths.iter().any(|w| *w != "auto").then(|| {
            (0..width)
                .map(|i| (*widths.get(i).unwrap_or(&"auto")).to_owned())
                .collect()
        }),
        long: tab.name == "xltabular",
        grid: test(re!(r"^\s*@\{\}"), &columns) && !rows.iter().any(|r| !r.before.is_empty()),
        cells,
        caption,
        label,
    }
}

/// A table, in a float or on its own: parsed into the table tool's model, its cells and caption
/// as pieces.
pub(crate) fn table_record(env: &Env, st: &mut State, ctx: &mut Ctx) -> BlockKind {
    let float = env.name.starts_with("table");
    let placement = if float {
        optional_arg(&env.body, 0)
    } else {
        None
    };
    let body = &env.body[placement.as_ref().map_or(0, |p| p.end)..];
    let placed = placement.map_or(String::new(), |p| p.arg);
    let names = ["tabular", "tabularx", "xltabular", "tabular*"];
    // a tabular on its own is read with its own \begin and \end back around it
    let tabulars = if float || env.name == "threeparttable" {
        environments(body, &names)
    } else {
        let name = &env.name;
        environments(&format!("\\begin{{{name}}}{body}\\end{{{name}}}"), &names)
    };
    if tabulars.is_empty() {
        let mut figure = figure_record(&env.body, st, ctx);
        figure.table = true;
        return BlockKind::Figure(Box::new(figure));
    }
    if let Some(second) = tabulars.get(1) {
        ctx.note(
            st,
            &format!("\\begin{{{}", second.name),
            "A float with more than one tabular: the tables follow each other under the one caption.",
        );
    }
    let mut notes = Vec::new();
    for env in environments(body, &["tablenotes"]) {
        for item in all(
            re!(r"\\item\s*(?:\[([^\]]*)\])?([\s\S]*?)(?=\\item|$)"),
            &env.body,
        ) {
            let text = piece(st, ctx, trim(g(&item, 2)), false);
            notes.push((trim(g(&item, 1)).to_owned(), text));
        }
    }
    let tables: Vec<Tabular> = tabulars
        .iter()
        .map(|tab| tabular_model(tab, st, ctx))
        .collect();
    // xltabular holds its own caption
    let own = without(body, &tabulars);
    let caption = command_in(&own, "caption", "om", true)
        .map(|c| c.arg(1).to_owned())
        .or_else(|| tables.iter().find_map(|t| t.caption.clone()));
    let label = match label_in(&own) {
        Some(label) => some_label(Some(label)),
        None => tables.iter().find_map(|t| t.label.clone()),
    };
    if float || env.name == "threeparttable" {
        let cut: Vec<_> = environments(&own, &["tablenotes"])
            .iter()
            .map(|e| (e.start, e.end))
            .collect();
        if let Some(rest) = rest_of(&own, &cut, st) {
            notes.push((String::new(), piece(st, ctx, &rest, true)));
        }
    }
    BlockKind::Table(Box::new(Table {
        float: float || caption.is_some(),
        placement: placed,
        caption: caption.map(|c| caption_piece(st, ctx, &c)),
        tables,
        label,
        notes,
    }))
}
