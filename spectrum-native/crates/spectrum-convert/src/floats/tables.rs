//! What the table writers share: merged cells, rules, notes, S-column formats and LaTeX escaping.

use std::sync::LazyLock;

use regex::Regex;

use super::{TableEdges, TableLines, TableMerge, TableModel, TableNote, TablePartRule, TableRules};
use crate::js::{WS, is_space, regex, trim};

/// The merge that covers cell (r, c), if any.
pub fn merge_at(merges: &[TableMerge], r: usize, c: usize) -> Option<TableMerge> {
    merges
        .iter()
        .copied()
        .find(|g| r >= g.r && r < g.r + g.rows && c >= g.c && c < g.c + g.cols)
}

/// The merges cut down to a grid of rows by cols; one shrunk to a single cell is no longer a merge.
pub fn fit_merges(merges: &[TableMerge], rows: usize, cols: usize) -> Vec<TableMerge> {
    merges
        .iter()
        .filter(|g| g.r < rows && g.c < cols)
        .map(|g| TableMerge {
            rows: g.rows.min(rows - g.r),
            cols: g.cols.min(cols - g.c),
            ..*g
        })
        .filter(|g| g.rows > 1 || g.cols > 1)
        .collect()
}

/// The part rules that still fit a grid of rows by cols.
pub fn fit_part_rules(rules: &[TablePartRule], rows: usize, cols: usize) -> Vec<TablePartRule> {
    rules
        .iter()
        .filter(|p| p.row < rows && p.from < cols)
        .map(|p| TablePartRule {
            to: p.to.min(cols - 1),
            ..*p
        })
        .collect()
}

// a plain number siunitx reads: a sign, digits with a decimal point, and an exponent. A comma is left as text, since
// siunitx would read 7,790 as 7.790.
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^[-+\x{2212}]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][-+]?[0-9]+)?$"));

pub(super) fn is_number(text: &str) -> bool {
    NUMBER.is_match(text)
}

/// An S column's table-format from its numbers: -4.1 for -1234.5, or '' when it has none or one has an exponent.
pub fn number_format(cells: &[Vec<String>], column: usize, skip: impl Fn(usize) -> bool) -> String {
    let mut sign = false;
    let mut whole = 1;
    let mut decimals = 0;
    let mut any = false;
    for (r, row) in cells.iter().enumerate() {
        let text = trim(row.get(column).map_or("", String::as_str));
        if skip(r) || !is_number(text) {
            continue;
        }
        if text.contains(['e', 'E']) {
            return String::new();
        }
        any = true;
        sign |= text.starts_with(['-', '\u{2212}']);
        let unsigned = text.strip_prefix(['-', '+', '\u{2212}']).unwrap_or(text);
        let (int, dec) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        whole = whole.max(int.len());
        decimals = decimals.max(dec.len());
    }
    if any {
        format!("{}{whole}.{decimals}", if sign { "-" } else { "" })
    } else {
        String::new()
    }
}

/// The rows the header takes: the first, and as many more as a cell merged down from it reaches. 0 without a header.
pub fn header_rows(m: &TableModel, merges: &[TableMerge]) -> usize {
    if !m.header || m.cells.is_empty() {
        return 0;
    }
    let mut rows = 1;
    let mut grew = true;
    while grew {
        grew = false;
        for g in merges {
            if g.r < rows && g.r + g.rows > rows {
                rows = g.r + g.rows;
                grew = true;
            }
        }
    }
    rows.min(m.cells.len())
}

/// Runs of columns [from, to] that a rule between row i - 1 and row i can cross without cutting a merged cell,
/// and whether nothing is cut at all.
pub(super) fn free_runs(
    merges: &[TableMerge],
    i: usize,
    cols: usize,
) -> (Vec<(usize, usize)>, bool) {
    let blocked: Vec<usize> = merges
        .iter()
        .filter(|g| g.r < i && g.r + g.rows > i)
        .flat_map(|g| g.c..g.c + g.cols)
        .collect();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for c in 0..cols {
        if blocked.contains(&c) {
            continue;
        }
        match runs.last_mut() {
            Some(last) if last.1 + 1 == c => last.1 = c,
            _ => runs.push((c, c)),
        }
    }
    (runs, blocked.is_empty())
}

static NOTE: LazyLock<Regex> = LazyLock::new(|| {
    regex(&format!(
        r"^(?:\[([^\]{WS}]{{1,3}})\]|([A-Za-z0-9*]{{1,3}})[:)])[{WS}]+([^\n\r\x{{2028}}\x{{2029}}]*)$"
    ))
});

/// threeparttable's notes: `a: text`, `a) text` or `[a] text` is the note for `\tnote{a}`; any other line is a
/// plain note.
pub fn table_notes(notes: &str) -> Vec<TableNote> {
    notes
        .split('\n')
        .map(trim)
        .filter(|line| !line.is_empty())
        .map(|line| match NOTE.captures(line) {
            Some(m) => TableNote {
                mark: m
                    .get(1)
                    .or_else(|| m.get(2))
                    .map_or("", |g| g.as_str())
                    .into(),
                text: m.get(3).map_or("", |g| g.as_str()).into(),
            },
            None => TableNote {
                mark: String::new(),
                text: line.into(),
            },
        })
        .collect()
}

// < > | print as ¡ ¿ — in pdfLaTeX's default font encoding
fn escaped(ch: char) -> Option<&'static str> {
    Some(match ch {
        '&' => "\\&",
        '%' => "\\%",
        '#' => "\\#",
        '_' => "\\_",
        '~' => "\\textasciitilde{}",
        '^' => "\\textasciicircum{}",
        '<' => "\\textless{}",
        '>' => "\\textgreater{}",
        '|' => "\\textbar{}",
        _ => return None,
    })
}

// a key, label, URL or path: a_b there is part of the name, not text to escape
static KEYED: LazyLock<Regex> = LazyLock::new(|| {
    regex(&format!(
        r"^\\(?:[A-Za-z]*ref|label|[cC]ite[A-Za-z]*|url|href|includegraphics)\*?(?:[{WS}]*\[[^\]]*\])*[{WS}]*\{{[^}}]*\}}"
    ))
});

/// & % # _ ~ ^ < > | outside maths ($…$, $$…$$, \(…\)) become their escaped forms, and so does a $ that can't open
/// maths ($5). Commands (\textbf, \&), braces, the keys of \ref, \cite, \url and the like, and a ~ tie before a
/// command (Table~\ref) are left as they are.
pub fn escape_cell(text: &str) -> String {
    let mut out = String::new();
    let mut math = false;
    // maths a single $ opened, where $$ closes it and opens the next
    let mut single = false;
    let mut i = 0;
    while let Some(ch) = text[i..].chars().next() {
        let next = text[i + ch.len_utf8()..].chars().next();
        if ch == '\\' {
            if let Some(keyed) = KEYED.find(&text[i..]) {
                out.push_str(keyed.as_str());
                i += keyed.end();
                continue;
            }
            if matches!(next, Some('(' | ')')) {
                math = next == Some('(');
            }
            out.push('\\');
            i += 1;
            if let Some(n) = next {
                out.push(n);
                i += n.len_utf8();
            }
        } else if ch == '$' {
            // $$ opens or closes display maths as a pair
            let pair = next == Some('$') && !(math && single);
            let len = if pair { 2 } else { 1 };
            let open_end = i + len;
            let close = text[open_end..]
                .find(if pair { "$$" } else { "$" })
                .map(|p| p + open_end);
            // pandoc's rule for money: no closing $, a space inside either $, or a digit straight after the closing one
            let money = !math
                && close.is_none_or(|close| {
                    text[open_end..].chars().next().is_some_and(is_space)
                        || text[..close].chars().next_back().is_some_and(is_space)
                        || text[close + len..].starts_with(|c: char| c.is_ascii_digit())
                });
            out.push_str(match (money, pair) {
                (true, true) => "\\$\\$",
                (true, false) => "\\$",
                (false, true) => "$$",
                (false, false) => "$",
            });
            if !money {
                math = !math;
                single = math && !pair;
            }
            i += len;
        } else {
            if ch == '~' && next == Some('\\') {
                out.push('~');
            } else {
                match escaped(ch) {
                    Some(e) if !math => out.push_str(e),
                    _ => out.push(ch),
                }
            }
            i += ch.len_utf8();
        }
    }
    out
}

/// Where a line can go, by name: the horizontal edges top to bottom ('top', 'head' under a header row, 'under-2'
/// under the second row, 'bottom') and the vertical ones left to right ('left', 'after-1' after the first column,
/// 'right').
pub fn table_edges(rows: usize, cols: usize, header: bool) -> TableEdges {
    TableEdges {
        h: (0..=rows)
            .map(|i| match i {
                0 => "top".into(),
                _ if i == rows => "bottom".into(),
                1 if header => "head".into(),
                _ => format!("under-{i}"),
            })
            .collect(),
        v: (0..=cols)
            .map(|j| match j {
                0 => "left".into(),
                _ if j == cols => "right".into(),
                _ => format!("after-{j}"),
            })
            .collect(),
    }
}

/// The line each preset draws at an edge: 0 none, 1 single, 2 double.
fn preset(lines: TableLines, edge: &str) -> u8 {
    match lines {
        TableLines::Booktabs | TableLines::Minimal => {
            u8::from(matches!(edge, "top" | "head" | "bottom"))
        }
        // a line under every row, so the header's is double
        TableLines::Grid => {
            if edge == "head" {
                2
            } else {
                1
            }
        }
        TableLines::None => 0,
    }
}

/// The widest row's length, at least 1.
pub(super) fn widest(m: &TableModel) -> usize {
    m.cells.iter().map(Vec::len).max().unwrap_or(0).max(1)
}

/// Each edge's line, 0 none, 1 single or 2 double: the preset's, unless turned on or off by hand. Booktabs rules
/// take no vertical lines. cols: the widest row's length when `None`.
pub fn table_rules(m: &TableModel, cols: Option<usize>) -> TableRules {
    let edges = table_edges(m.cells.len(), cols.unwrap_or_else(|| widest(m)), m.header);
    let line = |edge: &String| {
        let p = preset(m.lines, edge);
        if m.toggled.contains(edge) {
            u8::from(p == 0)
        } else {
            p
        }
    };
    TableRules {
        h: edges.h.iter().map(line).collect(),
        v: edges
            .v
            .iter()
            .map(|edge| {
                if m.lines == TableLines::Booktabs {
                    0
                } else {
                    line(edge)
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(is_number("-1234.5"));
        assert!(!is_number("7,790"));
        assert_eq!(table_notes("a: x").len(), 1);
        assert!(KEYED.is_match("\\ref{a_b}"));
    }
}
