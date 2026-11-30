#![allow(
    clippy::too_many_lines,
    reason = "GPUI element trees read top to bottom"
)]
//! Insert table (Blueprint 13B): an editable grid with rules you click between rows and columns,
//! each column's alignment (siunitx S for numbers), merges, short rules, line breaks in cells,
//! notes, caption and label, and rows pasted from a spreadsheet or a CSV file.

use super::figure::placement_box;
use super::model::{
    default_align, parse_delimited, paste_cells, table_packages, table_title, with_merge,
};
use super::widgets::{chip, field, note, tick};
use super::{FloatsContext, FloatsPanel, Generated, InsertRequest};
use gpui_kit::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, ParentElement, Styled, Window, div,
    prelude::*, px,
};
use spectrum_convert::floats::{
    TableEnv, TableLines, TableMerge, TableModel, TablePartRule, fit_merges, fit_part_rules,
    merge_at, placement_of, table_edges, table_latex, table_markdown, table_rules, table_typst,
};
use spectrum_editor::Language;
use spectrum_theme::{SpectrumTheme, ToolbarSlot, editor_font_family};
use spectrum_ui::input::{Input, InputEvent, InputState, Sizable as _};

#[allow(clippy::struct_excessive_bools)]
pub(super) struct TableTool {
    cells: Vec<Vec<Entity<InputState>>>,
    env: TableEnv,
    /// Chosen alignments; a column without one gets the environment's default.
    chosen: Vec<Option<String>>,
    lines: TableLines,
    /// Edges whose line was turned on or off by hand, against the preset.
    toggled: Vec<String>,
    header: bool,
    escape: bool,
    merges: Vec<TableMerge>,
    part_rules: Vec<TablePartRule>,
    breaks: bool,
    notes_on: bool,
    notes: Entity<InputState>,
    caption: Entity<InputState>,
    label: Entity<InputState>,
    float: bool,
    placement: String,
    span: bool,
    /// The cell last edited: what the merge and rule buttons act on.
    at: (usize, usize),
    /// Paste CSV found no text on the clipboard.
    paste_hint: bool,
}

fn text(state: &Entity<InputState>, cx: &App) -> String {
    state.read(cx).value().to_string()
}

impl TableTool {
    pub(super) fn new(window: &mut Window, cx: &mut Context<FloatsPanel>) -> Self {
        let field = |window: &mut Window, cx: &mut Context<FloatsPanel>, placeholder: &str| {
            let placeholder = placeholder.to_owned();
            let state = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe(&state, |_, _, _: &InputEvent, cx| cx.notify())
                .detach();
            state
        };
        let mut tool = Self {
            cells: Vec::new(),
            env: TableEnv::Tabular,
            chosen: Vec::new(),
            lines: TableLines::Booktabs,
            toggled: Vec::new(),
            header: true,
            escape: true,
            merges: Vec::new(),
            part_rules: Vec::new(),
            breaks: false,
            notes_on: false,
            notes: field(
                window,
                cx,
                "a: A note under the table, matched by \\tnote{a}",
            ),
            caption: field(window, cx, "What the table shows."),
            label: field(window, cx, "tab:name"),
            float: true,
            placement: "H".into(),
            span: false,
            at: (0, 0),
            paste_hint: false,
        };
        tool.cells = (0..3)
            .map(|_| (0..3).map(|_| Self::cell(window, cx)).collect())
            .collect();
        tool
    }

    fn cell(window: &mut Window, cx: &mut Context<FloatsPanel>) -> Entity<InputState> {
        let state = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(
            &state,
            window,
            |this: &mut FloatsPanel, state, event: &InputEvent, window, cx| {
                let tool = &mut this.table;
                let Some(at) = tool.position(state) else {
                    return;
                };
                match event {
                    InputEvent::Focus => tool.at = at,
                    // rows copied from Numbers or Excel come as tabs: they fill the grid from here
                    InputEvent::Change => {
                        let typed = text(state, cx);
                        if typed.contains('\t') {
                            tool.at = at;
                            state.update(cx, |s, cx| s.set_value("", window, cx));
                            tool.paste_rows(&typed, window, cx);
                        }
                    }
                    InputEvent::PressEnter { .. } => {
                        if at.0 + 1 == tool.cells.len() {
                            tool.add_row(window, cx);
                        }
                        let below = tool.cells[at.0 + 1][at.1].clone();
                        below.update(cx, |s, cx| s.focus(window, cx));
                    }
                    InputEvent::Blur => {}
                }
                cx.notify();
            },
        )
        .detach();
        state
    }

    fn position(&self, state: &Entity<InputState>) -> Option<(usize, usize)> {
        self.cells
            .iter()
            .enumerate()
            .find_map(|(r, row)| row.iter().position(|c| c == state).map(|c| (r, c)))
    }

    fn cols(&self) -> usize {
        self.cells.first().map_or(0, Vec::len)
    }

    fn add_row(&mut self, window: &mut Window, cx: &mut Context<FloatsPanel>) {
        let row = (0..self.cols()).map(|_| Self::cell(window, cx)).collect();
        self.cells.push(row);
    }

    fn add_col(&mut self, window: &mut Window, cx: &mut Context<FloatsPanel>) {
        for r in 0..self.cells.len() {
            let cell = Self::cell(window, cx);
            self.cells[r].push(cell);
        }
    }

    /// Rows from the clipboard into the grid from the cell last edited, growing it to fit.
    pub(super) fn paste_rows(
        &mut self,
        typed: &str,
        window: &mut Window,
        cx: &mut Context<FloatsPanel>,
    ) {
        if typed.trim().is_empty() {
            return;
        }
        // a cell is one line; a quoted line break becomes a space
        let block: Vec<Vec<String>> = parse_delimited(typed)
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|c| c.split_whitespace().collect::<Vec<_>>().join(" "))
                    .collect()
            })
            .collect();
        let (r, c) = (
            self.at.0.min(self.cells.len() - 1),
            self.at.1.min(self.cols() - 1),
        );
        let values = paste_cells(&self.values(cx), r, c, &block);
        while self.cells.len() < values.len() {
            self.add_row(window, cx);
        }
        while self.cols() < values.first().map_or(0, Vec::len) {
            self.add_col(window, cx);
        }
        for (row, cells) in values.iter().zip(&self.cells) {
            for (value, cell) in row.iter().zip(cells) {
                if text(cell, cx) != *value {
                    let value = value.clone();
                    cell.update(cx, |s, cx| s.set_value(value, window, cx));
                }
            }
        }
    }

    pub(super) fn fill(
        &mut self,
        rows: &str,
        align: &[&str],
        caption: &str,
        window: &mut Window,
        cx: &mut Context<FloatsPanel>,
    ) {
        self.at = (0, 0);
        self.paste_rows(rows, window, cx);
        self.chosen = align.iter().map(|a| Some((*a).to_owned())).collect();
        if align.contains(&"X") {
            self.env = TableEnv::Tabularx;
        }
        let caption = caption.to_owned();
        self.caption
            .update(cx, |s, cx| s.set_value(caption, window, cx));
    }

    fn values(&self, cx: &App) -> Vec<Vec<String>> {
        self.cells
            .iter()
            .map(|row| row.iter().map(|c| text(c, cx)).collect())
            .collect()
    }

    fn model(&self, context: &FloatsContext, cx: &App) -> TableModel {
        let latex = context.latex();
        let markdown = context.language == Some(Language::Markdown);
        let env = if latex { self.env } else { TableEnv::Tabular };
        let long = env == TableEnv::Xltabular;
        let cells = self.values(cx);
        let cols = self.cols();
        let align = (0..cols)
            .map(|c| {
                self.chosen
                    .get(c)
                    .cloned()
                    .flatten()
                    .filter(|a| (a != "X" || env != TableEnv::Tabular) && (a != "S" || latex))
                    .unwrap_or_else(|| default_align(env, c).to_owned())
            })
            .collect();
        let (caption, auto_label) = table_title(&text(&self.caption, cx), &cells);
        let typed_label = text(&self.label, cx).trim().to_owned();
        TableModel {
            merges: fit_merges(&self.merges, cells.len(), cols),
            part_rules: fit_part_rules(&self.part_rules, cells.len(), cols),
            cells,
            env,
            align,
            lines: self.lines,
            toggled: self.toggled.clone(),
            header: self.header,
            float: self.float,
            placement: self.placement.clone(),
            span: self.span && !long,
            caption,
            label: if typed_label.is_empty() {
                auto_label
            } else {
                typed_label
            },
            escape: self.escape,
            breaks: !markdown && self.breaks,
            notes: if !markdown && self.notes_on && !long {
                text(&self.notes, cx)
            } else {
                String::new()
            },
            markup: false,
        }
    }

    pub(super) fn generated(&self, context: &FloatsContext, cx: &App) -> Generated {
        let model = self.model(context, cx);
        let text = match context.language {
            Some(Language::Typst) => table_typst(&model),
            Some(Language::Markdown) => table_markdown(&model),
            _ => table_latex(&model),
        };
        let mut request = InsertRequest {
            done: "Inserted the table.".into(),
            ..InsertRequest::default()
        };
        if context.latex() {
            request.packages = table_packages(&model)
                .iter()
                .map(|p| (*p).to_owned())
                .collect();
            if model.float
                && model.env != TableEnv::Xltabular
                && placement_of(&model.placement, model.span) == "H"
            {
                request.packages.push("float".into());
            }
        }
        Generated {
            text,
            request,
            problem: context
                .language
                .is_none()
                .then(|| "Open a document in the editor to insert into it.".to_owned()),
        }
    }

    /// The table's controls in the panel's top bar: Paste CSV, the environment and the line preset.
    pub(super) fn top_controls(
        &self,
        context: &FloatsContext,
        theme: &SpectrumTheme,
        cx: &mut Context<FloatsPanel>,
    ) -> AnyElement {
        let tint = theme.toolbar(ToolbarSlot::Table).text;
        let env = |e: TableEnv| match e {
            TableEnv::Tabular => "tabular",
            TableEnv::Tabularx => "tabularx",
            TableEnv::Xltabular => "xltabular",
        };
        let entity = cx.entity().downgrade();
        let env_menu = spectrum_ui::menu_button(
            "table-env",
            div()
                .text_size(px(10.5))
                .font_family(editor_font_family())
                .text_color(theme.text)
                .child(format!("Env: {} ▾", env(self.env))),
            move |mut menu, _, _| {
                for e in [TableEnv::Tabular, TableEnv::Tabularx, TableEnv::Xltabular] {
                    let entity = entity.clone();
                    menu = menu.item(spectrum_ui::menu::PopupMenuItem::new(env(e)).on_click(
                        move |_, _, cx| {
                            let _ = entity.update(cx, |this, cx| {
                                this.table.env = e;
                                cx.notify();
                            });
                        },
                    ));
                }
                menu
            },
        );
        let preset = |lines: TableLines, label: &'static str| {
            let on = self.lines == lines;
            chip(
                label,
                if on {
                    format!("Preset: {label}")
                } else {
                    label.to_owned()
                },
                on,
                tint,
                theme,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.table.lines = lines;
                this.table.toggled.clear();
                cx.notify();
            }))
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(
                chip("paste-csv", "Paste CSV / Excel", false, tint, theme).on_click(cx.listener(
                    |this, _, window, cx| {
                        match cx.read_from_clipboard().and_then(|item| item.text()) {
                            Some(typed) => this.table.paste_rows(&typed, window, cx),
                            None => this.table.paste_hint = true,
                        }
                        cx.notify();
                    },
                )),
            )
            .when(context.latex(), |d| d.child(env_menu))
            .when(context.language != Some(Language::Markdown), |d| {
                d.child(preset(TableLines::Booktabs, "Booktabs"))
                    .child(preset(TableLines::Grid, "Grid"))
                    .child(preset(TableLines::Minimal, "Minimal"))
                    .child(preset(TableLines::None, "None"))
            })
            .into_any_element()
    }

    fn block(&self) -> TableMerge {
        let (r, c) = (
            self.at.0.min(self.cells.len() - 1),
            self.at.1.min(self.cols() - 1),
        );
        let merges = fit_merges(&self.merges, self.cells.len(), self.cols());
        merge_at(&merges, r, c).unwrap_or(TableMerge {
            r,
            c,
            rows: 1,
            cols: 1,
        })
    }

    fn merge_by(&mut self, rows: usize, cols: usize) {
        let block = self.block();
        if block.r + block.rows + rows > self.cells.len()
            || block.c + block.cols + cols > self.cols()
        {
            return;
        }
        let fitted = fit_merges(&self.merges, self.cells.len(), self.cols());
        self.merges = with_merge(
            &fitted,
            TableMerge {
                rows: block.rows + rows,
                cols: block.cols + cols,
                ..block
            },
        );
        self.at = (block.r, block.c);
    }

    fn toggle_short_rule(&mut self) {
        let block = self.block();
        let rule = TablePartRule {
            row: block.r + block.rows - 1,
            from: block.c,
            to: block.c + block.cols - 1,
        };
        if let Some(i) = self.part_rules.iter().position(|p| *p == rule) {
            self.part_rules.remove(i);
        } else {
            self.part_rules.push(rule);
        }
    }

    /// The current cell's line above or below (`vertical`: before or after), as 2.8's buttons.
    fn flip_at(&mut self, vertical: bool, after: bool) {
        let edges = table_edges(self.cells.len(), self.cols(), self.header);
        let (r, c) = (
            self.at.0.min(self.cells.len() - 1),
            self.at.1.min(self.cols() - 1),
        );
        let (list, i) = if vertical {
            (&edges.v, c)
        } else {
            (&edges.h, r)
        };
        if let Some(edge) = list.get(i + usize::from(after)).cloned() {
            self.flip(&edge);
        }
    }

    fn flip(&mut self, edge: &str) {
        if let Some(i) = self.toggled.iter().position(|e| e == edge) {
            self.toggled.remove(i);
        } else {
            self.toggled.push(edge.to_owned());
        }
    }

    pub(super) fn left(
        &self,
        context: &FloatsContext,
        theme: &SpectrumTheme,
        cx: &mut Context<FloatsPanel>,
    ) -> impl IntoElement + use<> {
        let tint = theme.toolbar(ToolbarSlot::Table).text;
        let markdown = context.language == Some(Language::Markdown);
        let latex = context.latex();
        let model = self.model(context, cx);
        let (rows, cols) = (self.cells.len(), self.cols());
        let edges = table_edges(rows, cols, self.header);
        let rules = table_rules(&model, Some(cols));
        let at = (self.at.0.min(rows - 1), self.at.1.min(cols - 1));
        let merges = model.merges.clone();
        let hover = tint.opacity(0.35);
        let action = |id: &'static str,
                      label: &'static str,
                      on: bool,
                      f: fn(&mut TableTool, &mut Window, &mut Context<FloatsPanel>),
                      cx: &mut Context<FloatsPanel>| {
            chip(id, label, on, tint, theme).on_click(cx.listener(move |this, _, window, cx| {
                f(&mut this.table, window, cx);
                cx.notify();
            }))
        };
        // a rule between rows (or along the top and bottom): click to turn it on or off
        let h_rule = |i: usize, cx: &mut Context<FloatsPanel>| {
            let line = rules.h.get(i).copied().unwrap_or(0);
            let edge = edges.h[i].clone();
            let thick = if line == 0 {
                0.
            } else if i == 0 || i == rows || line == 2 {
                3.
            } else {
                2.
            };
            div()
                .id(("h-rule", i))
                .h(px(7.))
                .flex()
                .items_center()
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(div().w_full().h(px(thick)).bg(tint))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.table.flip(&edge);
                    cx.notify();
                }))
        };
        let v_rule = |r: usize, j: usize, cx: &mut Context<FloatsPanel>| {
            let on = rules.v.get(j).copied().unwrap_or(0) > 0;
            let edge = edges.v[j].clone();
            div()
                .id(("v-rule", r * 1000 + j))
                .flex_none()
                .w(px(7.))
                .flex()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(div().h_full().w(px(if on { 2. } else { 0. })).bg(tint))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.table.flip(&edge);
                    cx.notify();
                }))
        };
        let choices: Vec<&'static str> = {
            let mut c = vec!["l", "c", "r"];
            if model.env != TableEnv::Tabular {
                c.push("X");
            }
            if latex {
                c.push("S");
            }
            c
        };
        let align_bar = div()
            .flex()
            .bg(theme.bg_app)
            .border_b_1()
            .border_color(theme.border)
            .children((0..cols).map(|c| {
                let current = model.align[c].clone();
                div()
                    .flex_1()
                    .min_w_0()
                    .py(px(4.))
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .items_center()
                    .gap(px(2.))
                    .text_size(px(9.5))
                    .text_color(theme.text_secondary)
                    .when(c > 0, |d| d.border_l_1().border_color(theme.border))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(format!("Col {}:", c + 1)),
                    )
                    .children(choices.iter().map(|letter| {
                        let on = current == *letter;
                        let colour = if *letter == "S" { theme.green } else { tint };
                        let shown = match *letter {
                            "S" if on => "S (siunitx)".to_owned(),
                            "X" if on => "X (Fill)".to_owned(),
                            other => other.to_uppercase(),
                        };
                        let letter = (*letter).to_owned();
                        div()
                            .id(("align", c * 10 + shown.len()))
                            .px(px(3.))
                            .rounded(px(4.))
                            .cursor_pointer()
                            .when(on, |d| {
                                d.bg(colour.opacity(0.16))
                                    .text_color(colour)
                                    .font_weight(FontWeight::BOLD)
                            })
                            .child(shown)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let chosen = &mut this.table.chosen;
                                chosen.resize(chosen.len().max(c + 1), None);
                                chosen[c] = Some(letter.clone());
                                cx.notify();
                            }))
                    }))
            }));
        let mut grid = div()
            .flex()
            .flex_col()
            .rounded(px(10.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_subtle)
            .overflow_hidden()
            .when(!markdown, |d| d.child(align_bar));
        for r in 0..rows {
            if !markdown {
                grid = grid.child(h_rule(r, cx));
            }
            let mut row = div().flex().bg(theme.bg_panel);
            for c in 0..cols {
                let merge = merge_at(&merges, r, c);
                // a cell inside a merge across: its block's first cell takes its place
                if merge.is_some_and(|g| g.r == r && g.c != c) {
                    continue;
                }
                if !markdown {
                    row = row.child(v_rule(r, c, cx));
                }
                let span = merge.filter(|g| g.r == r).map_or(1, |g| g.cols);
                let covered = merge.is_some_and(|g| g.r != r);
                let at = self.at == (r, c);
                let numbers = model.align[c] == "S";
                let head = self.header && r == 0;
                #[allow(clippy::cast_precision_loss, reason = "a handful of columns")]
                let grow = span as f32;
                row = row.child(
                    div()
                        .flex_grow(grow)
                        .flex_basis(px(0.))
                        .flex_shrink(1.)
                        .min_w(px(48.))
                        .h(px(30.))
                        .px(px(6.))
                        .flex()
                        .items_center()
                        .text_size(px(11.))
                        .when(head, |d| d.font_weight(FontWeight::BOLD))
                        .when(numbers && !head, |d| d.font_family(editor_font_family()))
                        .when(at, |d| {
                            d.border_1().border_color(tint).bg(tint.opacity(0.07))
                        })
                        .when(covered, |d| {
                            d.bg(theme.bg_subtle)
                                .text_color(theme.text_tertiary)
                                .child("merged")
                        })
                        .when(!covered, |d| {
                            let input = Input::new(&self.cells[r][c]).appearance(false).xsmall();
                            d.child(if numbers && !head {
                                input.text_right()
                            } else {
                                input
                            })
                        }),
                );
            }
            if !markdown {
                row = row.child(v_rule(r, cols, cx));
            }
            grid = grid.child(row);
        }
        if !markdown {
            grid = grid.child(h_rule(rows, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .child(action("add-row", "+ Row", false, TableTool::add_row, cx))
                    .child(action("add-col", "+ Col", false, TableTool::add_col, cx))
                    .child(action(
                        "remove-row",
                        "− Row",
                        false,
                        |t, _, _| {
                            if t.cells.len() > 1 {
                                t.cells.pop();
                            }
                        },
                        cx,
                    ))
                    .child(action(
                        "remove-col",
                        "− Col",
                        false,
                        |t, _, _| {
                            if t.cols() > 1 {
                                for row in &mut t.cells {
                                    row.pop();
                                }
                            }
                        },
                        cx,
                    ))
                    .when(!markdown, |d| {
                        d.child(action(
                            "merge-right",
                            "Merge (\\multicolumn)",
                            false,
                            |t, _, _| t.merge_by(0, 1),
                            cx,
                        ))
                        .child(action(
                            "merge-down",
                            "Merge down (\\multirow)",
                            false,
                            |t, _, _| t.merge_by(1, 0),
                            cx,
                        ))
                        .child(action(
                            "unmerge",
                            "Unmerge",
                            false,
                            |t, _, _| {
                                let block = t.block();
                                t.merges.retain(|g| !(g.r == block.r && g.c == block.c));
                            },
                            cx,
                        ))
                        .child(action(
                            "short-rule",
                            "Short rule (\\cmidrule)",
                            false,
                            |t, _, _| t.toggle_short_rule(),
                            cx,
                        ))
                        // the current cell's lines from the keyboard (2.8's Above/Below/Before/After)
                        .child(action(
                            "line-above",
                            "Line above",
                            rules.h.get(at.0).is_some_and(|l| *l > 0),
                            |t, _, _| t.flip_at(false, false),
                            cx,
                        ))
                        .child(action(
                            "line-below",
                            "Line below",
                            rules.h.get(at.0 + 1).is_some_and(|l| *l > 0),
                            |t, _, _| t.flip_at(false, true),
                            cx,
                        ))
                        .when(self.lines != TableLines::Booktabs, |d| {
                            d.child(action(
                                "line-before",
                                "Line before",
                                rules.v.get(at.1).is_some_and(|l| *l > 0),
                                |t, _, _| t.flip_at(true, false),
                                cx,
                            ))
                            .child(action(
                                "line-after",
                                "Line after",
                                rules.v.get(at.1 + 1).is_some_and(|l| *l > 0),
                                |t, _, _| t.flip_at(true, true),
                                cx,
                            ))
                        })
                        .child(action(
                            "breaks",
                            "Line break (makecell)",
                            self.breaks,
                            |t, _, _| t.breaks = !t.breaks,
                            cx,
                        ))
                    })
                    .child(div().flex_1())
                    .when(!markdown, |d| {
                        d.child(
                            div()
                                .text_size(px(10.))
                                .text_color(theme.text_tertiary)
                                .child("Click between rows/cols to toggle rules"),
                        )
                    }),
            )
            .child(grid)
            .when(self.paste_hint, |d| {
                d.child(note(
                    theme,
                    "Copy rows from Excel, Numbers or a CSV file, then paste them into a cell.",
                    false,
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(tick(
                                "header-row",
                                "Header row",
                                self.header,
                                theme,
                                cx.listener(|this, _, _, cx| {
                                    this.table.header = !this.table.header;
                                    cx.notify();
                                }),
                            ))
                            .when(!markdown, |d| {
                                d.child(tick(
                                    "escape",
                                    div()
                                        .flex()
                                        .gap(px(3.))
                                        .child("Escape special chars")
                                        .child(super::widgets::code(theme, "% & _ #")),
                                    self.escape,
                                    theme,
                                    cx.listener(|this, _, _, cx| {
                                        this.table.escape = !this.table.escape;
                                        cx.notify();
                                    }),
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(3.))
                            .items_center()
                            .text_size(px(10.))
                            .text_color(theme.text_tertiary)
                            .child("LaTeX / Typst")
                            .child(super::widgets::code(theme, "#table"))
                            .child("/ Markdown pipe"),
                    ),
            )
    }

    pub(super) fn right(
        &self,
        context: &FloatsContext,
        theme: &SpectrumTheme,
        cx: &mut Context<FloatsPanel>,
    ) -> impl IntoElement + use<> {
        let latex = context.latex();
        let markdown = context.language == Some(Language::Markdown);
        let typst = context.language == Some(Language::Typst);
        let long = latex && self.env == TableEnv::Xltabular;
        let auto = table_title(&text(&self.caption, cx), &self.values(cx)).1;
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                field(
                    theme,
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(3.))
                        .items_center()
                        .child("Caption (placed above table per")
                        .child(super::widgets::code(theme, "LATEX_STYLE.md"))
                        .child(")"),
                )
                .child(Input::new(&self.caption).appearance(false).xsmall()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(
                        field(theme, "Label")
                            .flex_1()
                            .min_w(px(140.))
                            .font_family(editor_font_family())
                            .child(Input::new(&self.label).appearance(false).xsmall())
                            .when(
                                text(&self.label, cx).trim().is_empty() && !auto.is_empty(),
                                |d| {
                                    d.child(
                                        div()
                                            .text_size(px(9.5))
                                            .text_color(theme.text_tertiary)
                                            .truncate()
                                            .child(format!("Automatic: {auto}")),
                                    )
                                },
                            ),
                    )
                    .when(latex, |d| {
                        d.child(
                            field(theme, "Multi-page")
                                .flex_1()
                                .min_w(px(140.))
                                .child(tick(
                                    "multi-page",
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap(px(3.))
                                        .child(super::widgets::code(theme, "xltabular"))
                                        .child("repeats header"),
                                    long,
                                    theme,
                                    cx.listener(|this, _, _, cx| {
                                        this.table.env = if this.table.env == TableEnv::Xltabular {
                                            TableEnv::Tabularx
                                        } else {
                                            TableEnv::Xltabular
                                        };
                                        cx.notify();
                                    }),
                                )),
                        )
                    }),
            )
            .when(!markdown && !long, |d| {
                d.child(
                    field(
                        theme,
                        tick(
                            "notes",
                            div()
                                .flex()
                                .gap(px(3.))
                                .child("Table notes")
                                .when(latex, |d| {
                                    d.child(super::widgets::code(theme, "threeparttable"))
                                }),
                            self.notes_on,
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.table.notes_on = !this.table.notes_on;
                                cx.notify();
                            }),
                        ),
                    )
                    .when(self.notes_on, |d| {
                        d.child(Input::new(&self.notes).appearance(false).xsmall())
                    }),
                )
            })
            .when(!markdown && !long, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .items_start()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(140.))
                                .px(px(8.))
                                .py(px(6.))
                                .rounded(px(8.))
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.bg_subtle)
                                .child(tick(
                                    "float",
                                    "In a float with its caption and label",
                                    self.float,
                                    theme,
                                    cx.listener(|this, _, _, cx| {
                                        this.table.float = !this.table.float;
                                        cx.notify();
                                    }),
                                )),
                        )
                        .when(self.float, |d| {
                            d.child(placement_box(
                                &self.placement,
                                self.span,
                                typst,
                                "table*",
                                ToolbarSlot::Table,
                                theme,
                                cx,
                                |this| (&mut this.table.placement, &mut this.table.span),
                            ))
                        }),
                )
            })
    }
}

#[cfg(test)]
mod tests;
