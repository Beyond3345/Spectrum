//! One held construct as LaTeX, as the house style writes it.

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::assemble::Assembler;
use super::jsre::{fre, re};
use super::preamble::cjk_in;
use super::state::{AlgLine, Align, Block, Kind, Table, TitleItem};
use crate::floats::{TableEnv, table_latex};
use crate::js::{number, replace_all, round, trim};
use crate::latex_read::escape_tex_text;

static FLOAT_PLACE: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\begin\{(figure|table|algorithm)\}\[[^\]]*\]"));
static SIZE: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d*\.?\d+)(pt|em)$"));

/// The LaTeX size command nearest a Typst text size (12pt, 1.2em) in a document of base pt; empty
/// at the base size.
fn latex_size(size: Option<&str>, base: f64) -> &'static str {
    let Some(m) = SIZE.captures(trim(size.unwrap_or(""))) else {
        return "";
    };
    let pt = m[1].parse::<f64>().unwrap_or(f64::NAN) * if &m[2] == "em" { base } else { 1.0 };
    let sizes = [
        ("\\footnotesize", 8.0),
        ("\\small", 9.5),
        ("", base),
        ("\\large", 12.0),
        ("\\Large", 14.4),
        ("\\LARGE", 17.28),
        ("\\huge", 20.74),
        ("\\Huge", 24.88),
    ];
    let mut best = sizes[0];
    for s in sizes {
        if (s.1 - pt).abs() < (best.1 - pt).abs() {
            best = s;
        }
    }
    best.0
}

static DISPLAY_EDGES: LazyLock<Regex> = LazyLock::new(|| re(r"^\\\[\s*|\s*\\\]$"));
static INLINE_EDGES: LazyLock<Regex> = LazyLock::new(|| re(r"^\\\(\s*|\s*\\\)$"));
static BEGIN: LazyLock<Regex> = LazyLock::new(|| re(r"\\begin\{"));
static INNER_ENV: LazyLock<fancy_regex::Regex> =
    LazyLock::new(|| fre(r"\\begin\{(\w+\*?)\}(?:(?!\\begin\{)[\s\S])*?\\end\{\1\}"));
static ALIGNED_ENV: LazyLock<Regex> = LazyLock::new(|| re(r"\\begin\{aligned\}"));
static ALIGNS: LazyLock<Regex> = LazyLock::new(|| re(r"&|\\\\"));
static ROW_END: LazyLock<Regex> = LazyLock::new(|| re(r"\s*\\\\\s*"));
static SUPERSCRIPT: LazyLock<Regex> = LazyLock::new(|| re(r"\\textsuperscript\{([^}]*)\}"));
static FRACTION: LazyLock<Regex> = LazyLock::new(|| re(r"fr$"));
static SPACE: LazyLock<Regex> = LazyLock::new(|| re(r"^\d*\.?\d+(?:mm|cm|in|pt|em)$"));
static CHAPTERS: LazyLock<Regex> = LazyLock::new(|| re(r"^chapters/"));
static TEX_END: LazyLock<Regex> = LazyLock::new(|| re(r"\.tex$"));

fn label(label: Option<&str>) -> String {
    match label {
        Some(l) if !l.is_empty() => format!("\\label{{{l}}}"),
        _ => String::new(),
    }
}

impl Assembler<'_> {
    /// One held construct as LaTeX.
    pub(super) fn render_block(&mut self, block: &Block) -> String {
        let block_label = block.label.as_deref();
        match &block.kind {
            Kind::Raw { latex } => latex.clone(),
            Kind::Heading {
                level,
                numbered,
                title,
            } => self.heading(*level, *numbered, *title, block_label),
            Kind::Equation {
                numbered,
                tag,
                maths,
                aligned,
            } => self.equation(*numbered, *tag, *maths, *aligned, block_label),
            Kind::Figure(figure) => self.figure(figure, block_label),
            Kind::Table(table) => self.table(table, block_label),
            Kind::Listing {
                language,
                code,
                caption,
            } => self.listing(language, code, *caption, block_label),
            Kind::Algorithm {
                lines,
                caption,
                placement,
            } => self.algorithm(lines, *caption, placement, block_label),
            Kind::Theorem { name, title, body } => {
                let title = match title {
                    Some(title) => format!("[{}]", self.piece_text(Some(*title))),
                    None => String::new(),
                };
                if name == "proof" || name == "solution" {
                    self.ctx.used.add(name.clone());
                }
                let body = self.piece_text(Some(*body));
                format!(
                    "\\begin{{{name}}}{title}{}\n{body}\n\\end{{{name}}}",
                    label(block_label)
                )
            }
            Kind::Maketitle { lines } => {
                // the author lines, then the date as the last line
                let mut lines: Vec<String> =
                    lines.iter().map(|n| self.piece_text(Some(*n))).collect();
                let date = if lines.len() > 1 { lines.pop() } else { None };
                self.ctx.date_latex = Some(date.unwrap_or_default());
                self.ctx.author_latex = Some(lines.join(" \\\\ "));
                "\\maketitle".to_owned()
            }
            Kind::Titlepage { align, items } => self.title_page(align, items),
            Kind::Page { blank, body } => {
                let style = if *blank { "\\thispagestyle{empty}" } else { "" };
                let body = self.piece_text(Some(*body));
                format!("\\clearpage{style}\n{body}\n\\clearpage")
            }
            Kind::Aligned { env, body } => {
                let body = self.piece_text(Some(*body));
                format!("\\begin{{{env}}}\n{}\n\\end{{{env}}}", trim(&body))
            }
            Kind::Picture { picture, inline } => self.picture(*picture, *inline),
            Kind::Outline(kind) => format!("\\{kind}"),
            Kind::Bibliography => {
                self.ctx.bibliography_placed = true;
                if self.ctx.cites_out.is_empty() {
                    String::new()
                } else {
                    "\\printbibliography".to_owned()
                }
            }
            Kind::Appendix => "\\appendix".to_owned(),
            Kind::Numbering { style } => {
                let (page, style) = match style.as_deref() {
                    None => ("", "alph"),
                    Some("i") => ("\\clearpage\n", "roman"),
                    Some("I") => ("", "Roman"),
                    Some(_) => ("\\clearpage\n", "arabic"),
                };
                format!("{page}\\pagenumbering{{{style}}}")
            }
            Kind::Include { path } => match path.as_deref() {
                Some(path) if !path.is_empty() => {
                    let command = if CHAPTERS.is_match(path) {
                        "\\include{"
                    } else {
                        "\\input{"
                    };
                    format!("{command}{}}}", TEX_END.replace(path, ""))
                }
                _ => String::new(),
            },
            Kind::Sides { lines } => {
                let lines: Vec<String> = lines
                    .iter()
                    .map(|(left, right)| {
                        let mut line = self.piece_text(*left);
                        if right.is_some() {
                            line.push_str(" \\hfill ");
                            line.push_str(&self.piece_text(*right));
                        }
                        line
                    })
                    .collect();
                format!("{}\n", lines.join(" \\\\\n"))
            }
            Kind::Grid {
                columns,
                align,
                cells,
            } => self.grid(*columns, align, cells),
            Kind::Columns {
                widths,
                align,
                cells,
            } => self.columns(widths, align, cells),
        }
    }

    /// A drawing outside any figure, in its line or a block of its own.
    fn picture(&mut self, picture: usize, inline: bool) -> String {
        self.ctx.used.add("graphicx");
        let image = match self.ctx.pictures.get(picture) {
            Some(p) if p.ok => format!("\\includegraphics{{{}}}", p.pdf),
            p => format!(
                "\\fbox{{Picture not converted: {}}}",
                escape_tex_text(p.map_or("", |p| &p.typ))
            ),
        };
        if inline {
            image
        } else {
            format!("\\begin{{center}}\n  {image}\n\\end{{center}}")
        }
    }

    fn heading(
        &mut self,
        level: Option<usize>,
        numbered: bool,
        title: usize,
        label_name: Option<&str>,
    ) -> String {
        let names = if self.ctx.facts.report {
            [
                "chapter",
                "section",
                "subsection",
                "subsubsection",
                "paragraph",
            ]
        } else {
            [
                "section",
                "subsection",
                "subsubsection",
                "paragraph",
                "subparagraph",
            ]
        };
        let name = level
            .and_then(|l| l.min(names.len()).checked_sub(1))
            .map_or("undefined", |at| names[at]);
        let star = if numbered || !self.ctx.facts.heading_numbers {
            ""
        } else {
            "*"
        };
        let title = self.piece_text(Some(title));
        format!("\\{name}{star}{{{title}}}{}", label(label_name))
    }

    fn listing(
        &mut self,
        language: &str,
        code: &str,
        caption: Option<usize>,
        label_name: Option<&str>,
    ) -> String {
        let label_name = label_name.filter(|l| !l.is_empty());
        // listings can lose its place in Chinese, Japanese and Korean
        if cjk_in(code, "").is_some() && caption.is_none() && label_name.is_none() {
            return format!("\\begin{{verbatim}}\n{code}\n\\end{{verbatim}}");
        }
        let mut options = Vec::new();
        if !language.is_empty() {
            options.push(format!("language={language}"));
        }
        if caption.is_some() {
            options.push(format!("caption={{{}}}", self.piece_text(caption)));
        }
        if let Some(l) = label_name {
            options.push(format!("label={{{l}}}"));
        }
        let options = if options.is_empty() {
            String::new()
        } else {
            format!("[{}]", options.join(", "))
        };
        format!("\\begin{{lstlisting}}{options}\n{code}\n\\end{{lstlisting}}")
    }

    fn algorithm(
        &mut self,
        lines: &[AlgLine],
        caption: Option<usize>,
        placement: &str,
        label_name: Option<&str>,
    ) -> String {
        let mut out = vec![format!("\\begin{{algorithm}}[{placement}]")];
        let lines: Vec<String> = lines.iter().map(|l| self.algorithm_line(l)).collect();
        if caption.is_some() {
            out.push(format!("  \\caption{{{}}}", self.piece_text(caption)));
        }
        if let Some(l) = label_name.filter(|l| !l.is_empty()) {
            out.push(format!("  \\label{{{l}}}"));
        }
        out.push("  \\begin{algorithmic}[1]".to_owned());
        out.extend(lines);
        out.push("  \\end{algorithmic}".to_owned());
        out.push("\\end{algorithm}".to_owned());
        out.join("\n")
    }

    /// A plain grid as a tabular without rules.
    fn grid(&mut self, columns: usize, align: &str, cells: &[usize]) -> String {
        let mut rows = Vec::new();
        for row in cells.chunks(columns.max(1)) {
            // a cell of several lines is a tabular of its own, as \\ would end the row
            let cells: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(k, n)| {
                    let text = self.piece_text(Some(*n));
                    if text.contains("\\\\") {
                        let side = align.chars().nth(k).unwrap_or('l');
                        format!("\\begin{{tabular}}[t]{{@{{}}{side}@{{}}}}{text}\\end{{tabular}}")
                    } else {
                        text
                    }
                })
                .collect();
            rows.push(format!("  {} \\\\", cells.join(" & ")));
        }
        format!(
            "\\noindent\\begin{{tabular}}{{@{{}}{align}@{{}}}}\n{}\n\\end{{tabular}}",
            rows.join("\n")
        )
    }

    /// Columns side by side, each a minipage, which holds lists, floats and paragraphs.
    fn columns(&mut self, widths: &[f64], align: &str, cells: &[usize]) -> String {
        let mut rows = Vec::new();
        for row in cells.chunks(widths.len().max(1)) {
            let row: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(k, n)| {
                    let text = self.piece_text(Some(*n));
                    // a float can't leave a minipage, so it stays where it is
                    let text = FLOAT_PLACE.replace_all(&text, "\\begin{$1}[H]");
                    if text.contains("[H]") {
                        self.ctx.used.add("float");
                    }
                    let side = match align.chars().nth(k) {
                        Some('c') => "\\centering\n",
                        Some('r') => "\\raggedleft\n",
                        _ => "",
                    };
                    let text = if trim(&text).is_empty() {
                        "\\mbox{}"
                    } else {
                        &*text
                    };
                    format!(
                        "\\begin{{minipage}}[t]{{{}\\linewidth}}\n{side}{}\n\\end{{minipage}}",
                        number(round(widths[k] * 1000.0) / 1000.0),
                        trim(text)
                    )
                })
                .collect();
            rows.push(format!("\\noindent\n{}", row.join("\\hfill\n")));
        }
        rows.join("\n\\par\\medskip\n")
    }

    fn equation(
        &mut self,
        numbered: bool,
        tag: Option<usize>,
        maths: usize,
        aligned: bool,
        label_name: Option<&str>,
    ) -> String {
        let tex = self.piece_text(Some(maths));
        let tex = DISPLAY_EDGES.replace_all(&tex, "");
        let tex = INLINE_EDGES.replace_all(&tex, "");
        let tex = trim(&tex);
        // lines or alignment of its own, outside any cases or matrix in it, take aligned
        let mut top = tex.to_owned();
        for _ in 0..5 {
            if !BEGIN.is_match(&top) {
                break;
            }
            top = replace_all(&INNER_ENV, &top, |_| " ".to_owned());
        }
        let body = if aligned && !ALIGNED_ENV.is_match(tex) && ALIGNS.is_match(&top) {
            format!(
                "\\begin{{aligned}}\n    {}\n  \\end{{aligned}}",
                ROW_END.replace_all(tex, " \\\\\n    ")
            )
        } else {
            tex.to_owned()
        };
        if !numbered {
            return format!("\\[\n  {body}\n\\]");
        }
        let tag = tag.map_or(String::new(), |words| {
            let words = self.piece_text(Some(words));
            let words = trim(&words);
            match words.strip_prefix('(').and_then(|w| w.strip_suffix(')')) {
                Some(inside) => format!(" \\tag{{{inside}}}"),
                None => format!(" \\tag*{{{words}}}"),
            }
        });
        format!(
            "\\begin{{equation}}{}\n  {body}{tag}\n\\end{{equation}}",
            label(label_name)
        )
    }

    fn table(&mut self, table: &Table, label_name: Option<&str>) -> String {
        let mut model = table.model.clone();
        model.cells = table
            .cells
            .iter()
            .map(|row| {
                row.iter()
                    .map(|n| n.map(|n| self.piece_text(Some(n))).unwrap_or_default())
                    .collect()
            })
            .collect();
        model.caption = self.piece_text(table.caption);
        label_name.unwrap_or("").clone_into(&mut model.label);
        if !table.notes.is_empty() {
            let notes: Vec<String> = table
                .notes
                .iter()
                .map(|(mark, text)| {
                    let text = self.piece_text(Some(*text));
                    if mark.is_empty() {
                        text
                    } else {
                        format!("{mark}: {text}")
                    }
                })
                .collect();
            model.notes = notes.join("\n");
            for cell in model.cells.iter_mut().flatten() {
                *cell = SUPERSCRIPT
                    .replace_all(cell, |m: &Captures<'_>| format!("\\tnote{{{}}}", &m[1]))
                    .into_owned();
            }
            self.ctx.used.add("threeparttable");
        }
        let used = &mut self.ctx.used;
        used.add("booktabs");
        if model.align.iter().any(|a| a == "S") {
            used.add("siunitx");
        }
        match model.env {
            TableEnv::Tabularx => used.add("tabularx"),
            TableEnv::Xltabular => used.add("xltabular"),
            TableEnv::Tabular => {}
        }
        if model.merges.iter().any(|g| g.rows > 1) {
            used.add("multirow");
        }
        if model.cells.iter().flatten().any(|c| c.contains("\\\\")) {
            model.breaks = true;
            used.add("makecell");
        }
        table_latex(&model)
    }

    fn algorithm_line(&mut self, line: &AlgLine) -> String {
        let indent = format!("    {}", "  ".repeat(line.level));
        let command = line.command.as_str();
        if command == "Require" || command == "Ensure" {
            return format!("    \\{command} {}", self.piece_text(line.text));
        }
        if command.starts_with("End") {
            return format!("{indent}\\{command}");
        }
        let arg = |a: &mut Self, n: usize| a.piece_text(line.args.get(n).copied());
        let stated = match command {
            "State" => {
                let returns = if line.returns { "\\Return " } else { "" };
                format!("\\State {returns}{}", self.piece_text(line.text))
            }
            "Else" | "Repeat" | "Loop" => format!("\\{command}"),
            "Function" | "Procedure" => {
                let name = arg(self, 0);
                format!("\\{command}{{{name}}}{{{}}}", arg(self, 1))
            }
            _ => format!("\\{command}{{{}}}", arg(self, 0)),
        };
        let comment = match line.comment {
            Some(c) => format!(" \\Comment{{{}}}", self.piece_text(Some(c))),
            None => String::new(),
        };
        format!("{indent}{stated}{comment}")
    }

    fn title_page(&mut self, align: &Align, items: &[TitleItem]) -> String {
        let base = self.ctx.facts.size;
        let mut lines = Vec::new();
        for (i, item) in items.iter().enumerate() {
            match item {
                TitleItem::Space(space) if FRACTION.is_match(space) => {
                    lines.push("\\vfill".to_owned());
                }
                TitleItem::Space(space) => {
                    if SPACE.is_match(space) {
                        let star = if i == 0 { "*" } else { "" };
                        lines.push(format!("\\vspace{star}{{{space}}}"));
                    }
                }
                TitleItem::Line {
                    title,
                    size,
                    bold,
                    italic,
                    text,
                } => {
                    let text = if *title {
                        self.ctx.title_latex.clone().unwrap_or_default()
                    } else {
                        self.piece_text(*text)
                    };
                    // a bare #title() as Typst sets it, large and bold
                    let style = if *title && size.as_deref().is_none_or(str::is_empty) && !bold {
                        "\\LARGE\\bfseries".to_owned()
                    } else {
                        format!(
                            "{}{}{}",
                            latex_size(size.as_deref(), base),
                            if *bold { "\\bfseries" } else { "" },
                            if *italic { "\\itshape" } else { "" }
                        )
                    };
                    lines.push(if style.is_empty() {
                        format!("{text}\\par")
                    } else {
                        format!("{{{style} {text}\\par}}")
                    });
                }
            }
        }
        // aligned as the Typst was: across the page, and down it with \vspace*{\fill} above, and
        // below too when centred
        let across = match align.h.as_deref() {
            Some("left") => "\\raggedright",
            Some("right") => "\\raggedleft",
            _ => "\\centering",
        };
        let mut out = vec!["\\begin{titlepage}".to_owned(), format!("  {across}")];
        if align.v == "horizon" || align.v == "bottom" {
            out.push("  \\vspace*{\\fill}".to_owned());
        }
        out.extend(
            lines
                .iter()
                .filter(|l| !l.is_empty())
                .map(|l| format!("  {l}")),
        );
        if align.v == "horizon" {
            out.push("  \\vspace*{\\fill}".to_owned());
        }
        out.push("\\end{titlepage}".to_owned());
        out.join("\n")
    }
}
