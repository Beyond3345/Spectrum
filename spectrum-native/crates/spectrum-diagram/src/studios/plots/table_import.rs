//! `Import table…` (DC43): the tables in a project document, ready to become plot series.
//!
//! [`super::import`] reads the rows of a LaTeX `tabular`, a Typst `#table`, a Markdown pipe table
//! or a CSV/TSV file. This module finds each table in a whole document, keeps the caption of the
//! float that holds it, and offers the chosen columns as series, symbolic x ticks and bars.

use std::sync::LazyLock;

use regex::Regex;

use super::import::{
    Cell, Column, ImportError, Separator, Table, TableFormat, group, plain, split_top, tables_in,
    typst_text,
};
use super::model::PlotModel;

/// One table found in a document: its rows, as [`super::import`] read them, and its caption.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedTable {
    pub table: Table,
    pub caption: String,
}

impl ImportedTable {
    #[must_use]
    pub fn rows(&self) -> &[Vec<String>] {
        &self.table.rows
    }

    #[must_use]
    pub fn format(&self) -> TableFormat {
        self.table.format
    }

    #[must_use]
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Whether the first row names the columns: it holds words where the rows below hold numbers.
    #[must_use]
    pub fn has_header(&self) -> bool {
        self.table.has_header()
    }

    #[must_use]
    pub fn columns(&self, header: bool) -> Vec<Column> {
        self.table.columns(header)
    }

    /// Whether an x column reads as words: its labels become tick labels and one series draws bars.
    #[must_use]
    pub fn x_is_symbolic(&self, header: bool, x: usize) -> bool {
        self.columns(header).get(x).is_some_and(|column| {
            column
                .cells
                .iter()
                .any(|cell| matches!(cell, Cell::Text(_)))
        })
    }

    /// The columns a first import ticks: every column after x that holds a number.
    #[must_use]
    pub fn series_columns(&self, header: bool) -> Vec<usize> {
        self.columns(header)
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, column)| {
                column
                    .cells
                    .iter()
                    .any(|cell| matches!(cell, Cell::Number(_)))
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Appends the chosen y columns as series; a worded x becomes symbolic ticks and one series bars.
    pub fn import_into(
        &self,
        model: &mut PlotModel,
        header: bool,
        x: usize,
        ys: &[usize],
    ) -> Result<(), ImportError> {
        self.table.import_into(model, header, x, ys)
    }
}

/// The table format a document path or extension holds, if any: `.tex`, `.typ`, `.md`, `.csv`, `.tsv`.
#[must_use]
pub fn table_format(ext: &str) -> Option<TableFormat> {
    let name = ext.rsplit(['/', '\\']).next().unwrap_or(ext);
    let name = name.rsplit_once('.').map_or(name, |(_, ext)| ext);
    match name.to_ascii_lowercase().as_str() {
        "tex" | "ltx" => Some(TableFormat::Latex),
        "typ" => Some(TableFormat::Typst),
        "md" | "markdown" => Some(TableFormat::Markdown),
        "csv" => Some(TableFormat::Delimited(Separator::Comma)),
        "tsv" | "tab" => Some(TableFormat::Delimited(Separator::Tab)),
        _ => None,
    }
}

/// Every table in a document, in order, each with the caption of the float around it.
///
/// The extension picks the reader (`.tex`, `.typ`, `.md` or a CSV/TSV file); an extension that
/// holds no tables gives none. Rows that the reader rejects, such as an unclosed `tabular` or a
/// `table(` without its columns, are left out rather than half-imported.
#[must_use]
pub fn extract_tables_from_document(source: &str, ext: &str) -> Vec<ImportedTable> {
    let Some(format) = table_format(ext) else {
        return Vec::new();
    };
    match format {
        TableFormat::Latex => latex_tables(source),
        TableFormat::Typst => typst_tables(source),
        TableFormat::Markdown => markdown_tables(source),
        TableFormat::Delimited(separator) => tables_in(source, TableFormat::Delimited(separator))
            .into_iter()
            .map(|table| ImportedTable {
                table,
                caption: String::new(),
            })
            .collect(),
    }
}

struct Caption {
    /// The range of the float that holds the table, in the comment-free source.
    start: usize,
    end: usize,
    text: String,
}

static FLOAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\\begin\s*\{(table\*?|longtable|xltabular)\}")
        .unwrap_or_else(|e| unreachable!("static float pattern: {e}"))
});
static CAPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\\caption\s*(?:\[[^\]]*\])?\s*\{")
        .unwrap_or_else(|e| unreachable!("static caption pattern: {e}"))
});
static TABULAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\\begin\s*\{(tabular\*?|tabularx|xltabular|longtable|tabu|longtabu)\}")
        .unwrap_or_else(|e| unreachable!("static tabular pattern: {e}"))
});

/// LaTeX's `%` comments, with `\%` and `\\%` kept, so a commented-out table is not imported.
fn without_tex_comments(source: &str) -> String {
    let mut stripped = String::with_capacity(source.len());
    for line in source.lines() {
        let mut escaped = false;
        let mut end = line.len();
        for (index, c) in line.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            match c {
                '\\' => escaped = true,
                '%' => {
                    end = index;
                    break;
                }
                _ => {}
            }
        }
        stripped.push_str(&line[..end]);
        stripped.push('\n');
    }
    stripped
}

fn latex_caption(text: &str) -> Option<String> {
    let caption = CAPTION.find(text)?;
    let open = caption.end() - 1;
    group(&text[open..], '{').map(|(body, _)| plain(body))
}

fn latex_captions(source: &str) -> Vec<Caption> {
    FLOAT
        .captures_iter(source)
        .filter_map(|captures| {
            let begin = captures.get(0)?;
            let name = captures.get(1)?.as_str();
            let end_marker = format!(r"\end{{{name}}}");
            let close = source[begin.end()..].find(&end_marker)?;
            let end = begin.end() + close + end_marker.len();
            let text = latex_caption(&source[begin.end()..end]).unwrap_or_default();
            Some(Caption {
                start: begin.start(),
                end,
                text,
            })
        })
        .collect()
}

fn latex_tables(source: &str) -> Vec<ImportedTable> {
    let source = without_tex_comments(source);
    let captions = latex_captions(&source);
    let mut tables = Vec::new();
    for captures in TABULAR.captures_iter(&source) {
        let (Some(begin), Some(name)) = (captures.get(0), captures.get(1)) else {
            continue;
        };
        let end_marker = format!(r"\end{{{}}}", name.as_str());
        let Some(close) = source[begin.end()..].find(&end_marker) else {
            continue;
        };
        let end = begin.end() + close + end_marker.len();
        let Some(table) = tables_in(&source[begin.start()..end], TableFormat::Latex)
            .into_iter()
            .next()
        else {
            continue;
        };
        let caption = captions
            .iter()
            .find(|caption| caption.start <= begin.start() && begin.start() < caption.end)
            .map_or_else(String::new, |caption| caption.text.clone());
        tables.push(ImportedTable { table, caption });
    }
    tables
}

static TYPST_TABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)(?:^|[^\w.-])table\s*\(")
        .unwrap_or_else(|e| unreachable!("static Typst table pattern: {e}"))
});
static TYPST_FIGURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)(?:^|[^\w.-])figure\s*\(")
        .unwrap_or_else(|e| unreachable!("static Typst figure pattern: {e}"))
});

/// The range of a `name(...)` call: where its name starts, its opening parenthesis and the
/// index just past its close.
fn call_range(source: &str, found: &regex::Match<'_>, name: &str) -> Option<(usize, usize, usize)> {
    let start = found.start() + found.as_str().find(name)?;
    let open = found.start() + found.as_str().rfind('(')?;
    let (_, rest) = group(&source[open..], '(')?;
    Some((start, open, source.len() - rest.len()))
}

fn typst_caption(body: &str) -> String {
    split_top(body, ",", true)
        .into_iter()
        .find_map(|argument| {
            let rest = argument.trim().strip_prefix("caption")?;
            let rest = rest.trim_start().strip_prefix(':')?;
            Some(typst_text(rest))
        })
        .unwrap_or_default()
}

fn typst_captions(source: &str) -> Vec<Caption> {
    TYPST_FIGURE
        .find_iter(source)
        .filter_map(|found| {
            let (_, open, end) = call_range(source, &found, "figure")?;
            Some(Caption {
                start: open,
                end,
                text: typst_caption(&source[open + 1..end - 1]),
            })
        })
        .collect()
}

fn typst_tables(source: &str) -> Vec<ImportedTable> {
    let captions = typst_captions(source);
    let mut tables = Vec::new();
    let mut skip_until = 0;
    for found in TYPST_TABLE.find_iter(source) {
        if found.start() < skip_until {
            continue;
        }
        let Some((start, open, end)) = call_range(source, &found, "table") else {
            continue;
        };
        skip_until = end;
        let Some(table) = tables_in(&source[start..end], TableFormat::Typst)
            .into_iter()
            .next()
        else {
            continue;
        };
        let caption = captions
            .iter()
            .find(|caption| caption.start < open && open < caption.end)
            .map_or_else(String::new, |caption| caption.text.clone());
        tables.push(ImportedTable { table, caption });
    }
    tables
}

fn markdown_caption(lines: &[&str], last: usize) -> Option<String> {
    let next = if lines
        .get(last + 1)
        .is_some_and(|line| line.trim().is_empty())
    {
        last + 2
    } else {
        last + 1
    };
    let line = lines.get(next)?.trim();
    let rest = line
        .strip_prefix("Table:")
        .or_else(|| line.strip_prefix(':'))?;
    if rest.len() == rest.trim_start().len() {
        return None;
    }
    Some(rest.trim().to_owned())
}

fn markdown_tables(source: &str) -> Vec<ImportedTable> {
    let lines: Vec<&str> = source.lines().collect();
    let mut tables = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if !lines[index].contains('|') {
            index += 1;
            continue;
        }
        let mut last = index;
        while lines.get(last + 1).is_some_and(|line| line.contains('|')) {
            last += 1;
        }
        let block = lines[index..=last].join("\n");
        if let Some(table) = tables_in(&block, TableFormat::Markdown).into_iter().next() {
            tables.push(ImportedTable {
                table,
                caption: markdown_caption(&lines, last).unwrap_or_default(),
            });
        }
        index = last + 1;
    }
    tables
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::float_cmp, reason = "exact fixtures")]

    use super::super::model::Source;
    use super::*;

    const BOOKTABS: &str = r"\documentclass{article}
\begin{document}
\begin{table}[ht]
  \caption{Error and \emph{time}}
  \begin{tabular}{@{}l c r@{}}
    \toprule
    \textbf{Method} & RMSE & Time (s) \\
    \midrule
    Baseline & 0.42 & 1.8 \\
    \multicolumn{2}{c}{Both} & 3 \\[2pt]
    \cmidrule(lr){1-2}
    Ours & $0.19$ & \num{2.4} \\
    \bottomrule
  \end{tabular}
\end{table}
% \begin{tabular}{ll} commented & out \end{tabular}
Then \begin{tabular}{cc} 0 & 1 \\ 5 & 2 \end{tabular}.
\end{document}";

    #[test]
    fn extensions_pick_the_reader() {
        assert_eq!(table_format("report.tex"), Some(TableFormat::Latex));
        assert_eq!(table_format(".TYP"), Some(TableFormat::Typst));
        assert_eq!(table_format("notes.markdown"), Some(TableFormat::Markdown));
        assert_eq!(
            table_format("data.csv"),
            Some(TableFormat::Delimited(Separator::Comma))
        );
        assert_eq!(
            table_format("data/run.TSV"),
            Some(TableFormat::Delimited(Separator::Tab))
        );
        assert_eq!(table_format("main.rs"), None);
        assert_eq!(
            extract_tables_from_document(BOOKTABS, "rs"),
            Vec::<ImportedTable>::new()
        );
    }

    #[test]
    fn latex_booktabs_keeps_captions_comments_and_spans() {
        let tables = extract_tables_from_document(BOOKTABS, "tex");
        assert_eq!(tables.len(), 2);
        let first = &tables[0];
        assert_eq!(first.caption(), "Error and time");
        assert_eq!(first.rows()[0], ["\\textbf{Method}", "RMSE", "Time (s)"]);
        assert_eq!(first.rows()[1], ["Baseline", "0.42", "1.8"]);
        assert_eq!(first.rows()[2], ["Both", "", "3"]);
        assert_eq!(first.rows()[3], ["Ours", "$0.19$", "\\num{2.4}"]);
        assert!(first.has_header());
        assert_eq!(tables[1].caption(), "");

        let mut model = PlotModel::default();
        first.import_into(&mut model, true, 0, &[1]).unwrap();
        assert_eq!(model.series[0].points, "1, 0.42\n3, 0.19");
        assert!(model.series[0].bars);
        assert!(model.series[0].marks);
        assert_eq!(model.xticks, "1 = Baseline; 2 = Both; 3 = Ours");
        assert_eq!(model.xlabel, "Method");
        assert_eq!(model.ylabel, "RMSE");
        assert_eq!(model.series[0].source, Source::Points);

        let mut numeric = PlotModel::default();
        tables[1].import_into(&mut numeric, false, 0, &[1]).unwrap();
        assert_eq!(numeric.series[0].points, "0, 1\n5, 2");
        assert!(!numeric.series[0].bars);
        assert_eq!(numeric.xticks, "");
    }

    #[test]
    fn latex_longtables_keep_their_caption_and_multirow() {
        let source = r"\begin{longtable}{ll}
\caption{Long}\label{t}\\
h & i \\ \endhead
1 & 2 \tabularnewline
\multirow{2}{*}{Ours} & 3 \\
\end{longtable}";
        let tables = extract_tables_from_document(source, "tex");
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].caption(), "Long");
        assert_eq!(
            tables[0].rows(),
            [
                ["h".to_owned(), "i".to_owned()],
                ["1".to_owned(), "2".to_owned()],
                ["Ours".to_owned(), "3".to_owned()],
            ]
        );
    }

    #[test]
    fn typst_tables_find_figures_and_read_cells() {
        let source = r"#figure(
  table(
    columns: 2,
    table.header[*t*][*v*],
    [0], [0],
    [1], [2.1],
  ),
  caption: [Speed],
) <tab:v>
#table(columns: (auto, auto), [a], [b])
";
        let tables = extract_tables_from_document(source, "typ");
        assert_eq!(tables.len(), 2);
        assert_eq!(tables[0].caption(), "Speed");
        assert_eq!(
            tables[0].rows(),
            [
                ["t".to_owned(), "v".to_owned()],
                ["0".to_owned(), "0".to_owned()],
                ["1".to_owned(), "2.1".to_owned()],
            ]
        );
        assert_eq!(tables[1].caption(), "");
        assert_eq!(tables[1].rows(), [["a".to_owned(), "b".to_owned()]]);

        let mut model = PlotModel::default();
        tables[0].import_into(&mut model, true, 0, &[1]).unwrap();
        assert_eq!(model.series[0].points, "0, 0\n1, 2.1");
        assert_eq!(model.xlabel, "t");
        assert_eq!(model.ylabel, "v");
        assert!(!model.series[0].bars);
        assert!(!tables[0].x_is_symbolic(true, 0));
    }

    #[test]
    fn markdown_pipe_tables_keep_their_order_and_caption() {
        let source = "# Data

| Year | Sales |
| --- | ---: |
| 2021 | 10 |
| 2022 | 14 |

Table: Sales by year

A line with a | in it.";
        let tables = extract_tables_from_document(source, "md");
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].caption(), "Sales by year");
        assert_eq!(
            tables[0].rows(),
            [
                ["Year".to_owned(), "Sales".to_owned()],
                ["2021".to_owned(), "10".to_owned()],
                ["2022".to_owned(), "14".to_owned()],
            ]
        );
        assert!(tables[0].has_header());
        assert_eq!(tables[0].series_columns(true), [1]);

        let mut model = PlotModel::default();
        tables[0].import_into(&mut model, true, 0, &[1]).unwrap();
        assert_eq!(model.series[0].points, "2021, 10\n2022, 14");
        assert_eq!(model.xlabel, "Year");
        assert_eq!(model.ylabel, "Sales");
        assert!(!model.series[0].bars);
    }

    #[test]
    fn csv_and_tsv_read_quoted_cells_and_worded_x() {
        let csv = "Time,Load (kN),Note\n0,1,\"a, quoted\"\n1,2.5,\"multi\nline\"\n2,,x\n";
        let tables = extract_tables_from_document(csv, "csv");
        assert_eq!(tables.len(), 1);
        assert!(tables[0].has_header());
        assert_eq!(tables[0].rows()[1][2], "a, quoted");
        assert_eq!(tables[0].rows()[2][2], "multi\nline");
        assert_eq!(tables[0].series_columns(true), [1]);

        let mut model = PlotModel::default();
        tables[0].import_into(&mut model, true, 0, &[1]).unwrap();
        assert_eq!(model.series[0].points, "0, 1\n1, 2.5");
        assert_eq!(model.xlabel, "Time");
        assert_eq!(model.ylabel, "Load (kN)");
        assert!(!model.series[0].bars);
        assert_eq!(model.xticks, "");
        assert!(!tables[0].x_is_symbolic(true, 0));

        let tsv = "Category\tValue\nA\t3\nB\t5\n";
        let tables = extract_tables_from_document(tsv, "tsv");
        assert_eq!(tables.len(), 1);
        assert!(tables[0].x_is_symbolic(true, 0));
        let mut model = PlotModel::default();
        tables[0].import_into(&mut model, true, 0, &[1]).unwrap();
        assert_eq!(model.series[0].points, "1, 3\n2, 5");
        assert!(model.series[0].bars);
        assert_eq!(model.xticks, "1 = A; 2 = B");
        assert_eq!(model.xlabel, "Category");
    }

    #[test]
    fn empty_and_malformed_documents_hold_no_table() {
        for (source, ext) in [
            ("", "tex"),
            ("\\begin{tabular}{ll} a & b", "tex"),
            ("\\begin{tabular}{ll}\\end{tabular}", "tex"),
            ("% \\begin{tabular}{ll} a & b \\end{tabular}", "tex"),
            ("table(columns: 2, [a]", "typ"),
            ("#table(columns: 0, [a], [b])", "typ"),
            ("#table(columns: two, [a], [b])", "typ"),
            ("| a | b |", "md"),
            ("just one column\n1\n2", "csv"),
            ("just one column\n1\n2", "tsv"),
        ] {
            assert!(
                extract_tables_from_document(source, ext).is_empty(),
                "{ext}: {source:?}"
            );
        }
    }
}
