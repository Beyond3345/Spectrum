//! Extract and type document tables, then map selected columns to plot series.

use std::sync::LazyLock;

use regex::Regex;

use crate::format::js_number;
use crate::studios::kit::escape_tex;
use crate::units::units_as_text;

use super::eval::number;
use super::model::{MAX_SERIES, PlotModel, Series, Source};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Separator {
    Comma,
    Tab,
    Semicolon,
    Space,
}

impl Separator {
    pub(crate) fn from_model(key: &str) -> Option<Self> {
        match key {
            "comma" => Some(Self::Comma),
            "tab" => Some(Self::Tab),
            "semicolon" => Some(Self::Semicolon),
            "space" => Some(Self::Space),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Comma => "comma",
            Self::Tab => "tab",
            Self::Semicolon => "semicolon",
            Self::Space => "space",
        }
    }

    fn delimiter(self) -> char {
        match self {
            Self::Comma => ',',
            Self::Tab => '\t',
            Self::Semicolon => ';',
            Self::Space => ' ',
        }
    }

    pub fn detect(text: &str) -> Self {
        let line = first_line(text);
        if delimited(line, Self::Tab)
            .first()
            .is_some_and(|r| r.len() > 1)
        {
            Self::Tab
        } else if semicolon_line(line) {
            Self::Semicolon
        } else {
            Self::Comma
        }
    }
}

pub fn separator_of(file: &str) -> Option<Separator> {
    let extension = file.rsplit_once('.')?.1;
    if extension.eq_ignore_ascii_case("csv") {
        Some(Separator::Comma)
    } else if extension.eq_ignore_ascii_case("tsv") {
        Some(Separator::Tab)
    } else {
        None
    }
}

fn first_line(text: &str) -> &str {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with(['#', '%']))
        .unwrap_or_default()
}

fn semicolon_line(line: &str) -> bool {
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    let (mut semicolons, mut commas) = (0, 0);
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => semicolons += 1,
            ',' if !quoted && !chars.peek().is_some_and(char::is_ascii_digit) => commas += 1,
            _ => {}
        }
    }
    semicolons > commas
}

pub fn is_semicolon_csv(file: &str, text: &str) -> bool {
    separator_of(file) == Some(Separator::Comma) && semicolon_line(first_line(text))
}

pub fn columns_of(file: &str, text: &str) -> Vec<String> {
    let separator = if is_semicolon_csv(file, text) {
        Separator::Semicolon
    } else {
        separator_of(file).unwrap_or(Separator::Space)
    };
    let mut columns = delimited(first_line(text), separator)
        .pop()
        .unwrap_or_default();
    columns.retain(|c| !c.is_empty());
    if separator_of(file) == Some(Separator::Comma) && columns.len() < 2 {
        return Vec::new();
    }
    if columns
        .iter()
        .all(|c| cell_number(c, separator == Separator::Semicolon).is_some())
    {
        return (0..columns.len()).map(|i| i.to_string()).collect();
    }
    columns
}

pub(crate) fn delimited(text: &str, separator: Separator) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    if separator == Separator::Space {
        return text
            .lines()
            .map(|row| row.split_whitespace().map(str::to_owned).collect())
            .collect();
    }
    let mut chars = text.chars().peekable();
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut field_started = false;
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if !field_started && cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
                field_started = true;
            }
            c if quoted => cell.push(c),
            c if c == separator.delimiter() => {
                row.push(cell.trim().to_owned());
                cell.clear();
                field_started = false;
            }
            '\n' | '\r' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(cell.trim().to_owned());
                rows.push(std::mem::take(&mut row));
                cell.clear();
                field_started = false;
            }
            c => {
                cell.push(c);
                field_started |= !c.is_whitespace();
            }
        }
    }
    if field_started || !cell.is_empty() || !row.is_empty() {
        row.push(cell.trim().to_owned());
        rows.push(row);
    }
    rows
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableFormat {
    Latex,
    Typst,
    Markdown,
    Delimited(Separator),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Empty,
    Number(f64),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub label: String,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub rows: Vec<Vec<String>>,
    pub format: TableFormat,
}

impl Table {
    pub fn has_header(&self) -> bool {
        self.rows.first().is_some_and(|head| {
            head.iter().enumerate().any(|(i, cell)| {
                self.number(cell).is_none()
                    && self.rows[1..]
                        .iter()
                        .any(|row| row.get(i).is_some_and(|value| self.number(value).is_some()))
            })
        })
    }

    fn number(&self, text: &str) -> Option<f64> {
        cell_number(
            text,
            self.format == TableFormat::Delimited(Separator::Semicolon),
        )
    }

    pub fn columns(&self, header: bool) -> Vec<Column> {
        let width = self.rows.iter().map(Vec::len).max().unwrap_or(0);
        let (head, body) = if header {
            self.rows
                .split_first()
                .map_or((&[][..], &[][..]), |(head, body)| (head.as_slice(), body))
        } else {
            (&[][..], self.rows.as_slice())
        };
        (0..width)
            .map(|i| {
                let label = head.get(i).map_or_else(String::new, |cell| {
                    if self.format == TableFormat::Latex {
                        latex_label(cell)
                    } else {
                        escape_tex(&plain(cell), "%&#_")
                    }
                });
                let cells = body
                    .iter()
                    .map(|row| {
                        let value = row.get(i).map_or("", String::as_str);
                        if let Some(n) = self.number(value) {
                            Cell::Number(n)
                        } else {
                            let text = plain(value);
                            if text.is_empty() {
                                Cell::Empty
                            } else {
                                Cell::Text(text)
                            }
                        }
                    })
                    .collect();
                Column { label, cells }
            })
            .collect()
    }

    /// Import selected y columns without consuming the untouched placeholder series.
    pub fn import_into(
        &self,
        model: &mut PlotModel,
        header: bool,
        x: usize,
        ys: &[usize],
    ) -> Result<(), ImportError> {
        let columns = self.columns(header);
        let Some(x_column) = columns.get(x) else {
            return Err(ImportError::Column);
        };
        if ys.is_empty() || ys.iter().any(|&y| y >= columns.len() || y == x) {
            return Err(ImportError::Column);
        }
        let untouched = matches!(model.series.as_slice(), [s] if *s == Series::new(&s.id));
        let existing = if untouched {
            &[][..]
        } else {
            model.series.as_slice()
        };
        if existing.len().saturating_add(ys.len()) > MAX_SERIES {
            return Err(ImportError::TooManySeries);
        }
        let symbolic = x_column.cells.iter().any(|c| matches!(c, Cell::Text(_)));
        let mut series = Vec::new();
        let mut next = 1;
        for &y in ys {
            let column = &columns[y];
            let points = x_column
                .cells
                .iter()
                .zip(&column.cells)
                .enumerate()
                .filter_map(|(i, (x, y))| {
                    let Cell::Number(y) = y else {
                        return None;
                    };
                    let x = if symbolic {
                        (i + 1).to_string()
                    } else if let Cell::Number(x) = x {
                        js_number(*x)
                    } else {
                        return None;
                    };
                    Some(format!("{x}, {}", js_number(*y)))
                })
                .collect::<Vec<_>>();
            if points.is_empty() {
                return Err(ImportError::NoNumbers(y + 1));
            }
            let id = loop {
                let id = format!("s{next}");
                next += 1;
                if !existing.iter().any(|series| series.id == id) {
                    break id;
                }
            };
            series.push(Series {
                source: Source::Points,
                points: points.join("\n"),
                legend: if ys.len() > 1 {
                    column.label.clone()
                } else {
                    String::new()
                },
                marks: true,
                bars: symbolic && ys.len() == 1,
                ..Series::new(id)
            });
        }
        let fresh = |s: &str| matches!(s, "" | "$x$" | "$y$");
        if fresh(&model.xlabel) && !x_column.label.is_empty() {
            model.xlabel.clone_from(&x_column.label);
        }
        if let [y] = *ys
            && fresh(&model.ylabel)
            && !columns[y].label.is_empty()
        {
            model.ylabel.clone_from(&columns[y].label);
        }
        if symbolic {
            // Retain each source row's label verbatim, including a formatted numeric label in a mixed column.
            model.xticks = self
                .rows
                .iter()
                .skip(usize::from(header))
                .enumerate()
                .map(|(i, row)| {
                    let label = row
                        .get(x)
                        .map_or_else(String::new, |cell| plain(cell).replace(';', ","));
                    format!("{} = {}", i + 1, escape_tex(&label, "%&#_"))
                })
                .collect::<Vec<_>>()
                .join("; ");
        }
        if untouched {
            model.series.clear();
        }
        model.series.extend(series);
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ImportError {
    /// No x column, or no series column apart from it.
    Column,
    /// More than nine series.
    TooManySeries,
    /// A column (from 1) with no numbers paired with the x column's.
    NoNumbers(usize),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use spectrum_ui::i18n::diagram::plots::Key;
        f.write_str(&match self {
            Self::Column => crate::i18n::t(Key::ImportColumns).to_owned(),
            Self::TooManySeries => crate::i18n::t(Key::ImportTooMany).to_owned(),
            Self::NoNumbers(n) => crate::i18n::tf(Key::ImportNoNumbers, &[("n", n)]),
        })
    }
}

pub fn tables_in(text: &str, format: TableFormat) -> Vec<Table> {
    let rows = match format {
        TableFormat::Delimited(sep) => vec![delimited(text, sep)],
        TableFormat::Latex => latex_rows(text),
        TableFormat::Typst => typst_rows(text),
        TableFormat::Markdown => markdown_rows(text),
    };
    rows.into_iter()
        .filter_map(|mut rows| {
            rows.retain(|row| row.iter().any(|cell| !cell.trim().is_empty()));
            (rows.iter().any(|row| row.len() >= 2)).then_some(Table { rows, format })
        })
        .collect()
}

fn cell_number(cell: &str, comma: bool) -> Option<f64> {
    let mut value: String = plain(cell).chars().filter(|c| !c.is_whitespace()).collect();
    if value.starts_with(['−', '–']) {
        value.replace_range(..'−'.len_utf8(), "-");
    }
    if value.ends_with('%') {
        value.pop();
    }
    if comma {
        value = value.replacen(',', ".", 1);
    }
    if value
        .trim_start_matches(['+', '-'])
        .starts_with(|c: char| c == '.' || c.is_ascii_digit())
        && !value.contains(['x', 'X'])
    {
        number(&value)
    } else {
        None
    }
}

static SCIENTIFIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\\times\s*10\s*\^\s*\{?\s*([-+]?\d+)\s*\}?")
        .unwrap_or_else(|e| unreachable!("static scientific notation pattern: {e}"))
});
static COMMAND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\\[A-Za-z]+\*?\s*(?:\[[^\]]*\])?\s*\{([^{}]*)\}")
        .unwrap_or_else(|e| unreachable!("static command pattern: {e}"))
});
static BARE_COMMAND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\\[A-Za-z]+\*?").unwrap_or_else(|e| unreachable!("static command pattern: {e}"))
});
static LATEX_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\\(?:textbf|textit|emph|textsc|mbox|makecell)\s*\{([^{}]*)\}|\\(?:bfseries|itshape)\s*",
    )
    .unwrap_or_else(|e| unreachable!("static label pattern: {e}"))
});

fn latex_label(cell: &str) -> String {
    LATEX_LABEL.replace_all(cell, "$1").trim().into()
}

/// A row cell wrapped in \multirow[..]{n}[..]{width}[..]{text}: its text, as 2.8 read it.
fn multirow_text(cell: &str) -> Option<String> {
    let rest = cell.strip_prefix(r"\multirow")?;
    let rest = if rest.trim_start().starts_with('[') {
        group(rest, '[')?.1
    } else {
        rest
    };
    let (_, rest) = group(rest, '{')?;
    let rest = if rest.trim_start().starts_with('[') {
        group(rest, '[')?.1
    } else {
        rest
    };
    let (_, rest) = group(rest, '{')?;
    let rest = if rest.trim_start().starts_with('[') {
        group(rest, '[')?.1
    } else {
        rest
    };
    group(rest, '{').map(|(text, _)| text.trim().to_owned())
}

pub(crate) fn plain(cell: &str) -> String {
    let cell = units_as_text(cell);
    let mut text = SCIENTIFIC.replace_all(&cell, "e$1").into_owned();
    while let std::borrow::Cow::Owned(next) = COMMAND.replace_all(&text, "$1") {
        text = next;
    }
    let text = BARE_COMMAND.replace_all(&text, "");
    let mut chars = text.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(',' | ';' | ':' | '!' | ' ') => out.push(' '),
                Some(c) => out.push(c),
                None => {}
            },
            '~' => out.push(' '),
            '{' | '}' | '$' => {}
            _ => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn markdown_rows(text: &str) -> Vec<Vec<Vec<String>>> {
    let lines: Vec<_> = text.lines().collect();
    let mut tables = Vec::new();
    let split = |line: &str| {
        let line = line.trim().strip_prefix('|').unwrap_or(line.trim());
        let line = if line.ends_with(r"\|") {
            line
        } else {
            line.strip_suffix('|').unwrap_or(line)
        };
        split_top(line, "|", false)
            .into_iter()
            .map(|c| c.trim().replace(r"\|", "|"))
            .collect::<Vec<_>>()
    };
    for (i, line) in lines.iter().enumerate().skip(1) {
        let divider = split(line);
        if lines[i - 1].contains('|')
            && line.contains('|')
            && divider.iter().all(|c| {
                let d = c.trim_matches(':');
                !d.is_empty() && d.bytes().all(|b| b == b'-')
            })
        {
            let body = lines[i + 1..]
                .iter()
                .take_while(|line| line.contains('|'))
                .map(|line| split(line));
            tables.push(std::iter::once(split(lines[i - 1])).chain(body).collect());
        }
    }
    tables
}

static TABULAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\\begin\s*\{(tabular\*?|tabularx|xltabular|longtable|tabu|longtabu)\}")
        .unwrap_or_else(|e| unreachable!("static tabular pattern: {e}"))
});
static RULE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*\\(?:toprule|midrule|bottomrule|hline|cline|cmidrule|addlinespace|specialrule|endfirsthead|endhead|endfoot|endlastfoot|rowcolor|noalign)\b\s*(?:\([lr]*\))?\s*(?:\[[^\]]*\])?\s*(?:\{[^{}]*\}\s*){0,3}")
    .unwrap_or_else(|e| unreachable!("static booktabs pattern: {e}"))
});

fn latex_rows(text: &str) -> Vec<Vec<Vec<String>>> {
    let stripped: String = text
        .split_inclusive('\n')
        .map(|line| {
            let parts = split_top(line, "%", false);
            if parts.len() > 1 {
                format!("{}\n", parts[0])
            } else {
                line.into()
            }
        })
        .collect();
    TABULAR
        .captures_iter(&stripped)
        .filter_map(|captures| {
            let name = captures.get(1)?.as_str();
            let rest = &stripped[captures.get(0)?.end()..];
            let (body, _) = rest.split_once(&format!(r"\end{{{name}}}"))?;
            let mut body = body.trim_start();
            let spec = match name {
                "tabular*" => "{[{",
                "tabularx" => "{{",
                "xltabular" => "[{{",
                _ => "[{",
            };
            for c in spec.chars() {
                if body.starts_with(c) {
                    body = group(body, c)?.1.trim_start();
                } else if c == '{' {
                    return None;
                }
            }
            let body = body.replace(r"\tabularnewline", r"\\");
            let rows = split_top(&body, r"\\", false)
                .into_iter()
                .filter_map(|row| {
                    let mut row = row.trim_start().trim_start_matches('*').trim_start();
                    if row.starts_with('[') {
                        row = group(row, '[')?.1;
                    }
                    while let Some(rule) = RULE.find(row) {
                        row = &row[rule.end()..];
                    }
                    let start = row.trim_start();
                    if row.trim().is_empty()
                        || start.starts_with(r"\caption")
                        || start.starts_with(r"\label")
                    {
                        return None;
                    }
                    let mut cells = Vec::new();
                    for cell in split_top(row, "&", false) {
                        let cell = cell.trim();
                        if let Some(rest) = cell.strip_prefix(r"\multicolumn")
                            && let Some((span, rest)) = group(rest, '{')
                            && let Some((_, rest)) = group(rest, '{')
                            && let Some((value, _)) = group(rest, '{')
                        {
                            cells.push(value.trim().into());
                            let n = span.trim().parse::<usize>().unwrap_or(1).clamp(1, 256);
                            cells.extend(std::iter::repeat_n(String::new(), n - 1));
                        } else if let Some(text) = multirow_text(cell) {
                            cells.push(text);
                        } else {
                            cells.push(cell.into());
                        }
                    }
                    Some(cells)
                })
                .collect();
            Some(rows)
        })
        .collect()
}

static TYPST_TABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)(?:^|[^\w.-])table\s*\(")
        .unwrap_or_else(|e| unreachable!("static Typst table pattern: {e}"))
});

fn typst_rows(text: &str) -> Vec<Vec<Vec<String>>> {
    TYPST_TABLE
        .find_iter(text)
        .filter_map(|found| {
            let (body, _) = group(&text[found.end() - 1..], '(')?;
            let args = split_top(body, ",", true);
            let width = args
                .iter()
                .find_map(|arg| {
                    arg.trim()
                        .strip_prefix("columns")?
                        .trim_start()
                        .strip_prefix(':')
                })?
                .trim();
            let width = if let Some((items, _)) = group(width, '(') {
                split_top(items, ",", true)
                    .into_iter()
                    .filter(|x| !x.trim().is_empty())
                    .count()
            } else {
                width.parse().ok()?
            };
            if !(1..=256).contains(&width) {
                return None;
            }
            let mut cells = Vec::new();
            for arg in args {
                typst_cell(arg, &mut cells, 0);
            }
            Some(cells.chunks(width).map(<[String]>::to_vec).collect())
        })
        .collect()
}

fn typst_cell(cell: &str, cells: &mut Vec<String>, depth: u8) {
    let cell = cell.trim();
    if depth >= 32 || cell.is_empty() || split_top(cell, ":", true).len() > 1 {
        return;
    }
    if let Some(mut rest) = cell
        .strip_prefix("table.header")
        .or_else(|| cell.strip_prefix("table.footer"))
    {
        if let Some((args, _)) = group(rest, '(') {
            for arg in split_top(args, ",", true) {
                typst_cell(arg, cells, depth + 1);
            }
        } else {
            while let Some((body, after)) = group(rest, '[') {
                cells.push(typst_text(body));
                rest = after;
            }
        }
    } else if let Some(rest) = cell.strip_prefix("table.cell") {
        let Some((body, after)) = group(rest, '(') else {
            return;
        };
        let args = split_top(body, ",", true);
        let span = args
            .iter()
            .find_map(|arg| {
                arg.trim()
                    .strip_prefix("colspan")?
                    .trim_start()
                    .strip_prefix(':')?
                    .trim()
                    .parse::<usize>()
                    .ok()
            })
            .unwrap_or(1)
            .clamp(1, 256);
        let content = args
            .iter()
            .find(|arg| split_top(arg, ":", true).len() == 1 && !arg.trim().is_empty())
            .copied()
            .unwrap_or(after);
        cells.push(typst_text(content));
        cells.extend(std::iter::repeat_n(String::new(), span - 1));
    } else if !cell.starts_with("table.hline") && !cell.starts_with("table.vline") {
        cells.push(typst_text(cell));
    }
}

pub(crate) fn typst_text(text: &str) -> String {
    let text = text.trim();
    if let Ok(value) = serde_json::from_str::<String>(text) {
        return value;
    }
    let text = group(text, '[').map_or(text, |(text, _)| text);
    text.trim_matches(['*', '_', '$'])
        .trim()
        .replace("#linebreak()", " ")
}

/// Split at a top-level separator, respecting nested groups and escaped characters.
pub(crate) fn split_top<'a>(text: &'a str, sep: &str, typst: bool) -> Vec<&'a str> {
    let mut walk = Delimiters::new(typst);
    let mut parts = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        if walk.at_top() && text[i..].starts_with(sep) {
            parts.push(&text[start..i]);
            start = i + sep.len();
            for _ in 1..sep.chars().count() {
                chars.next();
            }
        } else {
            walk.push(c);
        }
    }
    parts.push(&text[start..]);
    parts
}

pub(crate) fn group(text: &str, open: char) -> Option<(&str, &str)> {
    let text = text.trim_start();
    let rest = text.strip_prefix(open)?;
    let mut walk = Delimiters::new(open != '{');
    walk.push(open);
    for (i, c) in rest.char_indices() {
        walk.push(c);
        if walk.at_top() {
            return Some((&rest[..i], &rest[i + c.len_utf8()..]));
        }
    }
    None
}

struct Delimiters {
    stack: Vec<char>,
    all: bool,
    quoted: bool,
    escaped: bool,
}

impl Delimiters {
    fn new(all: bool) -> Self {
        Self {
            stack: Vec::new(),
            all,
            quoted: false,
            escaped: false,
        }
    }

    fn at_top(&self) -> bool {
        self.stack.is_empty() && !self.quoted && !self.escaped
    }

    fn push(&mut self, c: char) {
        if self.escaped {
            self.escaped = false;
        } else if c == '\\' {
            self.escaped = true;
        } else if self.all && c == '"' && self.stack.last() != Some(&']') {
            self.quoted = !self.quoted;
        } else if !self.quoted {
            if self.stack.last() == Some(&c) {
                self.stack.pop();
            } else if c == '{' {
                self.stack.push('}');
            } else if self.all && c == '(' {
                self.stack.push(')');
            } else if self.all && c == '[' {
                self.stack.push(']');
            }
        }
    }
}
