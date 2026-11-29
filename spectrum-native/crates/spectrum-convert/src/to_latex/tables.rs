//! A Typst table into the table tool's model: its cells pieces, its rules from `table.hline` (at
//! `y:` or between rows, from start to end), `table.header`'s rows as the header, `table.cell`'s
//! spans as merges, and right-aligned numbers as S columns.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::constructs::body_of;
use super::emit::{PieceOf, piece};
use super::facts::listed;
use super::jsre::re;
use super::state::{Ctx, Kind, State, Table};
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
}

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

    fn place(&mut self, node: Option<&'a Node>, colspan: usize, rowspan: usize) {
        let at = self.free();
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
                self.place(item.value, 1, 1);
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
                    self.visit(&sub.args);
                    if part == "header" {
                        self.header = self.header.max(self.row_of_next());
                    }
                }
                "cell" => self.place(
                    body_of(&sub, 0),
                    number("colspan").unwrap_or(1),
                    number("rowspan").unwrap_or(1),
                ),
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

/// Each column's width: `columns: 3`, or `(1fr, auto, 1fr)`; one column for anything else.
fn column_widths(columns: Option<&Node>) -> Vec<String> {
    let widths: Vec<String> = match columns {
        Some(c) if c.is(SyntaxKind::Int) => {
            vec!["auto".to_owned(); c.text().parse().unwrap_or(1)]
        }
        Some(c) if c.is(SyntaxKind::Array) => {
            listed(c).iter().map(|w| w.text().to_owned()).collect()
        }
        _ => Vec::new(),
    };
    if widths.is_empty() {
        // no columns at all is one column, as Typst lays it out
        vec!["auto".to_owned()]
    } else {
        widths
    }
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

/// A Typst table as the table tool's model. float: the figure it is in.
pub(crate) fn table_record(
    call: &Call<'_>,
    float: Option<Float>,
    st: &mut State,
    ctx: &mut Ctx,
) -> Kind {
    let widths = column_widths(call.named("columns"));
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
    };
    layout.visit(&call.args);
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
                    (!markup.is_empty()).then(|| piece(st, ctx, PieceOf::Text(&markup)))
                }
                Some(placed) => {
                    (!placed.markup.is_empty()).then(|| piece(st, ctx, placed.node.into()))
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
    Kind::Table(Box::new(Table {
        model,
        cells,
        caption,
        notes,
    }))
}
