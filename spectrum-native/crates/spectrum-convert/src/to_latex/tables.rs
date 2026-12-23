//! A Typst table into the table tool's model: its cells pieces, its rules from `table.hline` (at
//! `y:` or between rows, from start to end), `table.header`'s rows as the header, `table.cell`'s
//! spans as merges, and right-aligned numbers as S columns.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::constructs::body_of;
use super::emit::{PieceOf, line_piece};
use super::facts::listed;
use super::jsre::re;
use super::state::{Ctx, Kind, State, Table};
use super::values::{columns, written_out};
use crate::floats::{TableEnv, TableLines, TableMerge, TableModel, TablePartRule, table_edges};
use crate::js::trim;
use crate::typst_read::{Call, CallArg, Node, SyntaxKind, call_of, markup_of};

/// The figure a table is in: its caption's piece, its placement and the notes under it.
#[derive(Debug, Clone)]
pub(crate) struct Float {
    pub caption: Option<usize>,
    pub placement: String,
    pub notes: Vec<(String, usize)>,
}

/// A rule under a row: right across, or from one column to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    Full,
    Part(usize, usize),
}

/// A cell as placed: its node and its markup.
struct Cell<'a> {
    node: Option<&'a Node>,
    markup: String,
}

/// The table's cells as its arguments place them, with its merges, rules and header rows.
struct Layout<'a> {
    cols: usize,
    grid: Vec<Vec<Option<Cell<'a>>>>,
    taken: HashSet<usize>,
    merges: Vec<TableMerge>,
    /// By the edge they are on, in the order first ruled.
    rules: Vec<(usize, Vec<Rule>)>,
    header: usize,
    slot: usize,
    /// Only Typst can tell where a cell goes.
    unread: bool,
    too_big: bool,
}

/// No table is longer than this, nor has more cells, where one cell says how far it goes; a typo's isn't worth the
/// memory.
const MAX_ROWS: usize = 10_000;
const MAX_CELLS: usize = 100_000;

static TABLE_PART: LazyLock<Regex> =
    LazyLock::new(|| re(r"^table\.(hline|vline|header|footer|cell)$"));
static ALIGN_WORD: LazyLock<Regex> = LazyLock::new(|| re(r"^\w+"));
static MINUS: LazyLock<Regex> = LazyLock::new(|| re(r"^\\?-"));
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| re(r"^-?\d{1,3}(?:,\d{3})*(?:\.\d+)?$|^-?\d+(?:\.\d+)?$"));

impl<'a> Layout<'a> {
    fn free(&mut self) -> usize {
        while self.taken.contains(&self.slot) {
            self.slot += 1;
        }
        self.slot
    }

    fn row_of_next(&mut self) -> usize {
        self.free() / self.cols
    }

    /// Where a cell goes that names its column, its row or both, as Typst finds it: the first free
    /// row of its column, the first free column of its row. None when Typst would refuse it.
    fn named_place(&self, x: Option<usize>, y: Option<usize>) -> Option<usize> {
        if x.is_some_and(|x| x >= self.cols) || y.is_some_and(|y| y >= MAX_ROWS) {
            return None;
        }
        let is_free = |at: &usize| !self.taken.contains(at);
        match (x, y) {
            (Some(x), Some(y)) => Some(y * self.cols + x).filter(is_free),
            (Some(x), None) => (0..MAX_ROWS).map(|r| r * self.cols + x).find(is_free),
            (None, Some(y)) => (0..self.cols).map(|c| y * self.cols + c).find(is_free),
            (None, None) => None,
        }
    }

    /// Starts a row, as a header, a footer and what follows a header do.
    fn new_row(&mut self) {
        self.slot = self.free().div_ceil(self.cols) * self.cols;
    }

    fn place(&mut self, at: usize, node: Option<&'a Node>, colspan: usize, rowspan: usize) {
        let (r, c) = (at / self.cols, at % self.cols);
        for i in 0..rowspan {
            for j in 0..colspan {
                self.taken.insert((r + i) * self.cols + c + j);
            }
        }
        while self.grid.len() < r + rowspan {
            self.grid.push((0..self.cols).map(|_| None).collect());
        }
        let markup = match (markup_of(node), node) {
            (Some(markup), _) => trim(markup.text()).to_owned(),
            (None, Some(node)) => trim(&format!("#{}", node.text())).to_owned(),
            (None, None) => String::new(),
        };
        if let Some(slot) = self.grid.get_mut(r).and_then(|row| row.get_mut(c)) {
            *slot = Some(Cell { node, markup });
        }
        if colspan > 1 || rowspan > 1 {
            self.merges.push(TableMerge {
                r,
                c,
                rows: rowspan,
                cols: colspan,
            });
        }
    }

    fn visit(&mut self, items: &[CallArg<'a>]) {
        for item in items.iter().filter(|a| a.name.is_none()) {
            let sub = call_of(item.value);
            let part = sub.as_ref().and_then(|s| {
                let name = s.name.as_deref()?;
                Some(TABLE_PART.captures(name)?[1].to_owned())
            });
            let (Some(sub), Some(part)) = (sub, part) else {
                let at = self.free();
                self.place(at, item.value, 1, 1);
                continue;
            };
            let number = |name: &str| {
                sub.named(name)
                    .filter(|n| n.is(SyntaxKind::Int))
                    .and_then(|n| n.text().parse::<usize>().ok())
            };
            match part.as_str() {
                "hline" => {
                    // end: none, as end left out, runs to the last column
                    let edge = number("y").unwrap_or_else(|| self.row_of_next());
                    let start = number("start").unwrap_or(0);
                    let end = number("end").unwrap_or(self.cols);
                    let rule = if start == 0 && end >= self.cols {
                        Rule::Full
                    } else if let Some(to) = end.min(self.cols).checked_sub(1) {
                        Rule::Part(start, to)
                    } else {
                        // a rule that ends before the first column draws nothing
                        continue;
                    };
                    match self.rules.iter_mut().find(|(e, _)| *e == edge) {
                        Some((_, list)) => list.push(rule),
                        None => self.rules.push((edge, vec![rule])),
                    }
                }
                "header" | "footer" => {
                    self.new_row();
                    self.visit(&sub.args);
                    if part == "header" {
                        self.header = self.header.max(self.grid.len());
                        self.slot = self.slot.max(self.header * self.cols);
                    }
                }
                "cell" => {
                    let set = |name: &str| {
                        sub.named(name)
                            .is_some_and(|n| !matches!(n.kind, SyntaxKind::Auto | SyntaxKind::Int))
                    };
                    let (x, y) = (number("x"), number("y"));
                    let (colspan, rowspan) = (number("colspan"), number("rowspan"));
                    let at = if x.is_none() && y.is_none() {
                        Some(self.free())
                    } else {
                        self.named_place(x, y)
                    };
                    let rows = rowspan.unwrap_or(1).max(1).saturating_add(match at {
                        Some(at) => at / self.cols,
                        None => y.unwrap_or(0),
                    });
                    // this one cell would make it so, not the rows written before it
                    if rows > self.grid.len() + 1
                        && (rows > MAX_ROWS || rows.saturating_mul(self.cols) > MAX_CELLS)
                    {
                        self.too_big = true;
                        return;
                    }
                    match at {
                        Some(at)
                            // Typst refuses a cell wider than the table
                            if colspan.unwrap_or(1) <= self.cols
                                && !["x", "y", "colspan", "rowspan"].into_iter().any(set) =>
                        {
                            self.place(
                                at,
                                body_of(&sub, 0),
                                colspan.unwrap_or(1),
                                rowspan.unwrap_or(1),
                            );
                        }
                        _ => self.unread = true,
                    }
                }
                _ => {}
            }
        }
    }

    /// The rules that stop short of the edges, each under its row.
    fn part_rules(&self) -> Vec<TablePartRule> {
        let mut out = Vec::new();
        for (edge, list) in &self.rules {
            if *edge == 0 || self.full(*edge) {
                continue;
            }
            for rule in list {
                if let Rule::Part(from, to) = *rule {
                    out.push(TablePartRule {
                        row: edge - 1,
                        from,
                        to,
                    });
                }
            }
        }
        out
    }

    fn full(&self, edge: usize) -> bool {
        self.rules
            .iter()
            .any(|(e, list)| *e == edge && list.contains(&Rule::Full))
    }
}

/// A cell's markup with its minus sign a plain one.
fn plain(cell: &Cell<'_>) -> String {
    MINUS.replace(&cell.markup, "-").into_owned()
}

/// Each column's alignment, as its first word: one for all, or one a column.
fn column_aligns(align: Option<&Node>, cols: usize) -> Vec<String> {
    let word = |node: Option<&Node>| {
        ALIGN_WORD
            .find(node.map_or("", Node::text))
            .map_or("left", |m| m.as_str())
            .to_owned()
    };
    match align {
        Some(a) if a.is(SyntaxKind::Array) => {
            listed(a).into_iter().map(|n| word(Some(n))).collect()
        }
        _ => vec![word(align); cols],
    }
}

/// A Typst table as the table tool's model, or None when only Typst can tell its columns or its
/// cells. float: the figure it is in.
pub(crate) fn table_record(
    call: &Call<'_>,
    float: Option<Float>,
    st: &mut State,
    ctx: &mut Ctx,
) -> Option<Kind> {
    let written = written_out(call, &ctx.facts)?;
    let call = &call_of(Some(&written))?;
    let mut widths = columns(call.named("columns"), ctx)?;
    if widths.is_empty() {
        // no columns at all is one column, as Typst lays it out
        widths.push("auto".to_owned());
    }
    let cols = widths.len();
    let aligns = column_aligns(call.named("align"), cols);
    let mut layout = Layout {
        cols,
        grid: Vec::new(),
        taken: HashSet::new(),
        merges: Vec::new(),
        rules: Vec::new(),
        header: 0,
        slot: 0,
        unread: false,
        too_big: false,
    };
    layout.visit(&call.args);
    ctx.too_big |= layout.too_big;
    if layout.unread || layout.too_big {
        return None;
    }
    let (grid, header) = (&layout.grid, layout.header);
    let rows = grid.len();
    let body = &grid[header.min(rows)..];
    // a right-aligned column of numbers lines up on the decimal point, an S column
    let numeric = |j: usize| {
        aligns.get(j).map(String::as_str) == Some("right")
            && body
                .iter()
                .all(|row| row[j].as_ref().is_none_or(|c| NUMBER.is_match(&plain(c))))
    };
    let align: Vec<String> = widths
        .iter()
        .enumerate()
        .map(|(j, w)| {
            if w.ends_with("fr") {
                "X"
            } else if numeric(j) && body.iter().any(|row| row[j].is_some()) {
                "S"
            } else {
                match aligns.get(j).map(String::as_str) {
                    Some("center") => "c",
                    Some("right" | "end") => "r",
                    _ => "l",
                }
            }
            .to_owned()
        })
        .collect();
    let mut cells = Vec::with_capacity(rows);
    for (r, row) in grid.iter().enumerate() {
        let mut out = Vec::with_capacity(cols);
        for (j, cell) in row.iter().enumerate() {
            out.push(match cell {
                None => None,
                Some(placed) if align[j] == "S" && r >= header => {
                    let markup = plain(placed).replace(',', "");
                    (!markup.is_empty()).then(|| line_piece(st, ctx, PieceOf::Text(&markup)))
                }
                Some(placed) => {
                    (!placed.markup.is_empty()).then(|| line_piece(st, ctx, placed.node.into()))
                }
            });
        }
        cells.push(out);
    }
    let preset = |i: usize| i == 0 || i == rows || (header > 0 && i == 1);
    let toggled: Vec<String> = table_edges(rows, cols, header > 0)
        .h
        .into_iter()
        .enumerate()
        .filter(|(i, _)| layout.full(*i) != preset(*i))
        .map(|(_, edge)| edge)
        .collect();
    ctx.used.add("table");
    let booktabs = call.named("stroke").is_some_and(|s| s.is(SyntaxKind::None));
    let model = TableModel {
        env: if align.iter().any(|a| a == "X") {
            TableEnv::Tabularx
        } else {
            TableEnv::Tabular
        },
        align,
        lines: if booktabs {
            TableLines::Booktabs
        } else {
            TableLines::Grid
        },
        toggled: if booktabs { toggled } else { Vec::new() },
        header: header > 0,
        float: float.is_some(),
        placement: float
            .as_ref()
            .map_or_else(|| "ht".to_owned(), |f| f.placement.clone()),
        merges: layout.merges.clone(),
        part_rules: layout.part_rules(),
        ..TableModel::default()
    };
    let (caption, notes) = float.map(|f| (f.caption, f.notes)).unwrap_or_default();
    Some(Kind::Table(Box::new(Table {
        model,
        cells,
        caption,
        notes,
    })))
}
