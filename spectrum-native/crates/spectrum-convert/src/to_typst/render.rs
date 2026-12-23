//! The house writers (2.8's `renderBlock`, `renderFigure`, `renderTable` and `pictureImage`):
//! one held construct as Typst.

use super::assemble::{Assembler, indent_rest};
use super::context::Drawn;
use super::re::{self, re, replace, test};
use super::state::{
    Algorithm, BlockKind, CodeFile, Figure, Graphic, ImageSize, Layout, Listing, Panel,
    PanelLabels, Table, Theorem,
};
use super::{commented, typst_label};
use crate::floats::{
    FigureAlign, FigureLabels, FigureLayout, FigureOptions, FigurePanel, FigureSet, FigureSize,
    SizeMode, figure_set_typst, figure_typst, table_typst, typst_markup,
};
use crate::js::{fixed, json_string, number, round};

/// A figure or table LaTeX may only put at the top or bottom of a page ([t], [b], [p]) floats
/// there in Typst too. One it may keep here ([h], [ht]) stays in place: Typst's floats always
/// move, and took a table above its chapter's heading.
fn floating(typst: String, placement: &str) -> String {
    if placement.contains(['t', 'b', 'p']) && !placement.contains(['h', 'H']) {
        re::replace_first(re!(r"\)((?: <[^>]+>)?)$"), &typst, |m| {
            format!(", placement: auto){}", re::g(m, 1))
        })
    } else {
        typst
    }
}

fn caption_arg(text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!(", caption: [{text}]")
    }
}

fn label_after(label: Option<&String>) -> String {
    label
        .filter(|l| !l.is_empty())
        .map_or(String::new(), |l| format!(" <{}>", typst_label(l)))
}

fn label_of(label: Option<&String>) -> String {
    label.map_or(String::new(), |l| typst_label(l))
}

/// The listings languages Typst knows by another name.
fn language_name(language: &str) -> String {
    let lower = language.to_lowercase();
    match lower.as_str() {
        "c++" => "cpp",
        "[sharp]c" | "c#" => "csharp",
        "[latex]tex" | "tex" => "latex",
        "matlab" | "octave" => "matlab",
        "[ansi]c" => "c",
        "[objective]c" => "objc",
        "bash" => "bash",
        "sh" => "sh",
        "[5.2]lua" => "lua",
        _ => return replace(re!(r"[^a-z0-9+#-]"), &lower, |_| String::new()),
    }
    .to_owned()
}

/// A file's code, read when Typst compiles as LaTeX read it.
fn code_of_file(file: &CodeFile, language: &str) -> String {
    let read = format!("read({})", json_string(&format!("/{}", file.path)));
    let text = if file.first.is_none() && file.last.is_none() {
        read
    } else {
        let last = file.last.map_or(String::new(), |n| format!(", {n}"));
        format!(
            "{read}.split(\"\\n\").slice({}{last}).join(\"\\n\")",
            file.first.unwrap_or(1) - 1
        )
    };
    let lang = if language.is_empty() {
        String::new()
    } else {
        format!(", lang: {}", json_string(language))
    };
    format!("raw({text}, block: true{lang})")
}

fn one_line(text: &str) -> String {
    replace(re!(r"\s*\n\s*"), text, |_| " ".to_owned())
}

impl Assembler<'_> {
    /// A picture's image: the PDF it compiled to, or a box that says it couldn't be.
    pub(super) fn picture_image(&self, graphic: &Graphic, size: Option<&ImageSize>) -> String {
        let share = match size.filter(|s| !s.natural) {
            Some(s) if s.size.mode == SizeMode::Line => {
                format!(", width: {}%", number(round(s.size.fraction * 100.0)))
            }
            Some(s) if s.size.mode == SizeMode::Width => {
                format!(", width: {}mm", fixed(s.size.width, 1))
            }
            _ => String::new(),
        };
        let path = match graphic {
            Graphic::Picture { n, .. } => {
                let picture = self.ctx.pictures.get(*n);
                let Some(pdf) = picture.filter(|p| p.ok).and_then(|p| p.pdf.as_ref()) else {
                    let tex = picture
                        .and_then(|p| p.tex.as_deref())
                        .unwrap_or("see the conversion notes");
                    return format!(
                        "rect(width: 60mm, height: 30mm, stroke: 0.5pt)[Picture not converted: {}]",
                        typst_markup(tex)
                    );
                };
                Some(pdf)
            }
            Graphic::Standalone { path, .. } | Graphic::Image { path, .. } => path.as_ref(),
        };
        match path {
            Some(path) => format!("image(\"/{path}\"{share})"),
            None => "rect(width: 60mm, height: 30mm, stroke: 0.5pt)[Missing picture]".to_owned(),
        }
    }

    /// One held construct as Typst.
    pub(super) fn render_block(&mut self, n: usize) -> String {
        let st = self.st;
        match &st.blocks[n] {
            BlockKind::Raw(typst) => typst.clone(),
            BlockKind::Figure(figure) => self.render_figure(figure),
            BlockKind::Table(table) => self.render_table(table),
            BlockKind::Listing(listing) => self.render_listing(listing),
            BlockKind::Algorithm(algorithm) => self.render_algorithm(algorithm),
            BlockKind::Theorem(theorem) => self.render_theorem(theorem),
            BlockKind::Titlepage { body } => {
                let text = self.piece_text(Some(*body));
                let lines: Vec<String> = text
                    .split("\n\n")
                    .map(|line| format!("    {}", line.replace('\n', " ")))
                    .collect();
                format!(
                    "#page(numbering: none)[\n  #align(center)[\n{}\n  ]\n]",
                    lines.join(" \\\n")
                )
            }
            BlockKind::Abstract { body } => format!(
                "#heading(numbering: none, outlined: false)[Abstract]\n{}",
                self.piece_text(Some(*body))
            ),
            BlockKind::Columns { count, body } => format!(
                "#columns({})[\n{}\n]",
                number(*count),
                self.piece_text(Some(*body))
            ),
            BlockKind::Page(name) => self.render_page(name),
            BlockKind::Numbering { style } => self.render_numbering(style),
            BlockKind::Bibliography { title } => {
                self.ctx.bibliography_placed = true;
                self.ctx.bibliography(title.as_deref())
            }
            BlockKind::Include { path } => format!("#include \"/{path}\""),
        }
    }

    fn render_page(&mut self, name: &str) -> String {
        match name {
            "maketitle" => {
                let mut lines = vec!["#title()".to_owned()];
                let shown = |text: &Option<String>| text.clone().filter(|t| !t.is_empty());
                lines.extend(shown(&self.ctx.author_text));
                lines.extend(shown(&self.ctx.date_text));
                let count = lines.len();
                let lines: Vec<String> = lines
                    .iter()
                    .enumerate()
                    .map(|(i, line)| {
                        let breaks = if i > 0 && i < count - 1 { " \\" } else { "" };
                        format!("  {}{breaks}", indent_rest(line, "  "))
                    })
                    .collect();
                format!("#align(center)[\n{}\n]", lines.join("\n"))
            }
            "tableofcontents" => "#outline(title: [Contents])".to_owned(),
            "listoffigures" => {
                "#outline(title: [List of figures], target: figure.where(kind: image))".to_owned()
            }
            "listoftables" => {
                "#outline(title: [List of tables], target: figure.where(kind: table))".to_owned()
            }
            "appendix" => {
                self.ctx.used.insert("appendix".to_owned());
                [
                    commented(
                        "#counter(heading).update(0)",
                        "appendices count again from A",
                    ),
                    commented(
                        "#set heading(numbering: \"A.1\")",
                        "Appendix A, then A.1 for its sections",
                    ),
                    commented(
                        "#show heading.where(level: 1): set heading(supplement: [Appendix])",
                        "references read Appendix A",
                    ),
                ]
                .join("\n")
            }
            _ => String::new(),
        }
    }

    fn render_numbering(&self, style: &str) -> String {
        let style = match style {
            "alph" | "Alph" => {
                return commented("#set page(numbering: none)", "the title page has no number");
            }
            "roman" => "\"i\"",
            "Roman" => "\"I\"",
            _ => "\"1\"",
        };
        let comment = if style != "\"1\"" {
            "front matter: i, ii, iii"
        } else if self.ctx.facts.report() {
            "chapter 1 starts again at 1"
        } else {
            "numbered 1, 2, 3 from here"
        };
        format!(
            "{}\n#counter(page).update(1)",
            commented(&format!("#set page(numbering: {style})"), comment)
        )
    }

    fn render_listing(&mut self, listing: &Listing) -> String {
        self.ctx.used.insert("code".to_owned());
        let longest = re!(r"`+")
            .find_iter(&listing.code)
            .map_while(Result::ok)
            .map(|m| m.as_str().len() + 1)
            .max()
            .unwrap_or(0);
        let fence = "`".repeat(longest.max(3));
        let language = language_name(&listing.language);
        let block = match &listing.file {
            Some(file) => code_of_file(file, &language),
            None => format!("{fence}{language}\n{}\n{fence}", listing.code),
        };
        let label = listing.label.as_ref().filter(|l| !l.is_empty());
        if listing.caption.is_none() && label.is_none() {
            return if listing.file.is_some() {
                format!("#{block}")
            } else {
                block
            };
        }
        let caption = listing.caption.map_or(String::new(), |n| {
            format!(",\n  caption: [{}]", self.piece_text(Some(n)))
        });
        format!(
            "#figure(\n  {}{caption},\n){}",
            indent_rest(&block, "  "),
            label_after(label)
        )
    }

    fn render_algorithm(&mut self, algorithm: &Algorithm) -> String {
        let mut lines: Vec<String> = Vec::new();
        for (i, (word, text)) in algorithm.inputs.iter().enumerate() {
            let breaks = if i + 1 < algorithm.inputs.len() {
                " \\"
            } else {
                ""
            };
            lines.push(format!(
                "*{word}* {}{breaks}",
                one_line(&self.piece_text(Some(*text)))
            ));
        }
        for (level, text) in &algorithm.lines {
            let marker = if algorithm.numbered { "+ " } else { "- " };
            #[allow(clippy::cast_precision_loss, reason = "a nesting level")]
            let indent = if *level > 0 {
                format!("#h({}em) ", number(1.5 * *level as f64))
            } else {
                String::new()
            };
            lines.push(format!(
                "{marker}{indent}{}",
                one_line(&self.piece_text(Some(*text)))
            ));
        }
        let caption = algorithm.caption.map_or(String::new(), |n| {
            format!("  caption: [{}],\n", self.piece_text(Some(n)))
        });
        let lines: Vec<String> = lines.iter().map(|l| format!("    {l}")).collect();
        format!(
            "#figure(\n  kind: \"algorithm\", supplement: [Algorithm],\n{caption}  align(start)[\n{}\n  ],\n){}",
            lines.join("\n"),
            label_after(algorithm.label.as_ref())
        )
    }

    fn render_theorem(&mut self, theorem: &Theorem) -> String {
        let body = self.piece_text(Some(theorem.body));
        let title = self.piece_text(theorem.title);
        let named = |key: &str| {
            if title.is_empty() {
                String::new()
            } else {
                format!("({key}: [{title}])")
            }
        };
        let call = match theorem.name.as_str() {
            "proof" => format!("#proof{}", named("name")),
            "solution" => "#solution".to_owned(),
            name => format!("#{name}{}", named("title")),
        };
        let body = if body.contains('\n') {
            format!("[\n{body}\n]")
        } else {
            format!("[{body}]")
        };
        format!("{call}{body}{}", label_after(theorem.label.as_ref()))
    }

    /// A figure, after its layout.
    fn render_figure(&mut self, figure: &Figure) -> String {
        let caption = self.piece_text(figure.caption);
        let label = figure.label.as_ref();
        let placement = figure.placement.as_str();
        match &figure.layout {
            Layout::Single(graphic) => floating(self.single(graphic, &caption, label), placement),
            Layout::Panels {
                labels: PanelLabels::Sub,
                panels,
                columns,
            } => floating(
                self.sub_figures(panels, *columns, &caption, label),
                placement,
            ),
            Layout::Panels {
                labels,
                panels,
                columns,
            } => {
                let panels: Vec<FigurePanel> = panels
                    .iter()
                    .map(|p| FigurePanel {
                        path: match &p.graphic {
                            Some(Graphic::Image { path, .. }) => path.clone(),
                            Some(Graphic::Picture { n, .. }) => {
                                self.ctx.pictures.get(*n).and_then(|p| p.pdf.clone())
                            }
                            _ => None,
                        }
                        .unwrap_or_default(),
                        caption: self.piece_text(p.caption),
                        label: label_of(p.label.as_ref()),
                        alt: String::new(),
                    })
                    .collect();
                let separate = *labels == PanelLabels::Separate;
                let set = figure_set_typst(&FigureSet {
                    columns: (*columns).min(panels.len()).max(1),
                    panels,
                    layout: FigureLayout::Grid,
                    labels: if separate {
                        FigureLabels::Separate
                    } else {
                        FigureLabels::None
                    },
                    align: FigureAlign::Bottom,
                    size: FigureSize {
                        mode: SizeMode::Line,
                        fraction: 1.0,
                        width: 0.0,
                        height: 0.0,
                        scale: 1.0,
                        trim: None,
                    },
                    caption,
                    label: label_of(label),
                    placement: String::new(),
                    span: false,
                    markup: true,
                });
                if separate {
                    set
                } else {
                    floating(set, placement)
                }
            }
            Layout::Content { content, table } => {
                let content = self.piece_text(Some(*content));
                let kind = if *table { "table" } else { "image" };
                let caption = if caption.is_empty() {
                    String::new()
                } else {
                    format!(",\n  caption: [{caption}]")
                };
                floating(
                    format!(
                        "#figure(\n  [\n{content}\n  ],\n  kind: {kind}{caption},\n){}",
                        label_after(label)
                    ),
                    placement,
                )
            }
        }
    }

    /// A figure of one picture.
    fn single(&self, graphic: &Graphic, caption: &str, label: Option<&String>) -> String {
        let (Graphic::Picture { size, .. }
        | Graphic::Standalone { size, .. }
        | Graphic::Image { size, .. }) = graphic;
        if let Graphic::Image {
            path: Some(path), ..
        } = graphic
        {
            // a PDF drawn in Typst, as a conversion from Typst left it: the figure's own drawing,
            // or the file it includes
            if let Some(drawn) = self.ctx.typst_sources.get(path) {
                let body = match drawn {
                    Drawn::Include(file) => format!("include \"/{file}\""),
                    Drawn::Body(body) => body.clone(),
                };
                return format!(
                    "#figure({body}{}){}",
                    caption_arg(caption),
                    label_after(label)
                );
            }
            if let Some(size) = size.as_ref().filter(|s| !s.natural) {
                return figure_typst(&FigureOptions {
                    path: path.clone(),
                    width: Some(size.size.fraction),
                    size: Some(size.size.clone()),
                    caption: caption.to_owned(),
                    label: label_of(label),
                    markup: true,
                    ..FigureOptions::default()
                });
            }
        }
        format!(
            "#figure({}{}){}",
            self.picture_image(graphic, size.as_ref()),
            caption_arg(caption),
            label_after(label)
        )
    }

    /// Sub-figures (a), (b) in a grid under one caption.
    fn sub_figures(
        &mut self,
        panels: &[Panel],
        columns: usize,
        caption: &str,
        label: Option<&String>,
    ) -> String {
        self.ctx.used.insert("subfigure".to_owned());
        let columns = columns.min(panels.len()).max(1);
        let align = if panels.iter().any(|p| p.top) {
            "top"
        } else if panels.iter().any(|p| p.centre) {
            "horizon"
        } else {
            "bottom"
        };
        let cells: Vec<String> = panels
            .iter()
            .map(|p| {
                let image = match &p.graphic {
                    Some(Graphic::Image {
                        path: Some(path), ..
                    }) => format!("image(\"/{path}\", width: 100%)"),
                    Some(graphic) => self.picture_image(graphic, None),
                    None => "rect(width: 100%, height: 30mm, stroke: 0.5pt)".to_owned(),
                };
                format!(
                    "    [#subfigure({image}{}){}],",
                    caption_arg(&self.piece_text(p.caption)),
                    label_after(p.label.as_ref())
                )
            })
            .collect();
        format!(
            "#figure(\n  grid(\n    columns: ({}), column-gutter: 1em, {}align: {align},\n{}\n  ){},\n){}",
            vec!["1fr"; columns].join(", "),
            if panels.len() > columns {
                "row-gutter: 1em, "
            } else {
                ""
            },
            cells.join("\n"),
            if caption.is_empty() {
                String::new()
            } else {
                format!(",\n  caption: [{caption}]")
            },
            label_after(label)
        )
    }

    /// A table through the table tool's writer, with its column widths, its notes under it and
    /// room to break across pages.
    fn render_table(&mut self, table: &Table) -> String {
        self.ctx.tables = true;
        let mut tables: Vec<String> = Vec::new();
        for tabular in &table.tables {
            let mut model = tabular.model.clone();
            model.cells = tabular
                .cells
                .iter()
                .map(|row| row.iter().map(|n| self.piece_text(*n)).collect())
                .collect();
            let mut typst = table_typst(&model);
            let columns = model.align.len();
            if let Some(widths) = &tabular.widths {
                typst = typst.replacen(
                    &format!("#table(columns: {columns}"),
                    &format!("#table(columns: ({})", widths.join(", ")),
                    1,
                );
            }
            // the table tool leaves out an all-left align, and a figure would then centre every cell
            if !test(re!(r"^#table\(columns: (?:\([^)]*\)|\d+), align: "), &typst) {
                typst = re::replace_first(
                    re!(r"^(#table\(columns: (?:\([^)]*\)|\d+)), "),
                    &typst,
                    |m| {
                        format!(
                            "{}, align: ({}), ",
                            re::g(m, 1),
                            vec!["left"; columns].join(", ")
                        )
                    },
                );
            }
            tables.push(typst);
        }
        let caption = self.piece_text(table.caption);
        let notes: Vec<String> = table
            .notes
            .iter()
            .map(|(mark, text)| {
                let mark = if mark.is_empty() {
                    String::new()
                } else {
                    format!("#super[{mark}] ")
                };
                format!("#text(size: 0.9em)[{mark}{}]", self.piece_text(Some(*text)))
            })
            .collect();
        let alone = tables.len() == 1 && notes.is_empty();
        if !table.float && caption.is_empty() {
            if alone && table.tables[0].grid {
                let cells: Vec<String> = table.tables[0]
                    .cells
                    .iter()
                    .flatten()
                    .map(|n| format!("[{}]", self.piece_text(*n)))
                    .collect();
                return format!(
                    "#grid(columns: {}, column-gutter: 1em, row-gutter: 0.65em, {})",
                    table.tables[0].model.align.len(),
                    cells.join(", ")
                );
            }
            tables.extend(notes);
            return tables.join("\n");
        }
        let body = if alone {
            tables[0].strip_prefix('#').unwrap_or(&tables[0]).to_owned()
        } else {
            tables.extend(notes);
            format!("[\n  {}\n], kind: table", tables.join("\n  "))
        };
        let figure = floating(
            format!(
                "#figure({body}{}){}",
                caption_arg(&caption),
                label_after(table.label.as_ref())
            ),
            &table.placement,
        );
        if table.tables.iter().any(|t| t.long) {
            format!(
                "#[\n  {}\n  {figure}\n]",
                commented(
                    "#show figure: set block(breakable: true)",
                    "this table may run across pages"
                )
            )
        } else {
            figure
        }
    }
}
