//! Drawing the Insights panel in Blueprint 8's look: the Insights-blue title with the to-dos tag,
//! a scrolling row of tabs, the stat tiles and section bars, the lists, and the footer.

use super::{
    InsightsEvent, InsightsPanel, Report, Row, Tab, Texcount, estimate_note, grouped,
    heading_numbers, metadata_text, problems_sentence, read_minutes, with_numbers,
};
use crate::tags::badge;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Div, FontWeight, Hsla, IntoElement, ParentElement,
    Render, SharedString, Stateful, Styled, Window, div, linear_color_stop, linear_gradient,
    prelude::*, px,
};
use spectrum_core::UserNotice;
use spectrum_editor::Language;
use spectrum_i18n::Message;
use spectrum_i18n::research::Key as K;
use spectrum_theme::{SidebarTab, SpectrumTheme, ToolbarSlot, editor_font_family};
use spectrum_ui::{
    IconName, SpectrumIcon, Tone, icon, locale, pane_bar, panel, show_notice, tr, tr_fill,
};
use std::collections::HashMap;

fn label_text(text: impl Into<SharedString>, size: f32, colour: Hsla) -> gpui_kit::Div {
    div()
        .text_size(px(size))
        .text_color(colour)
        .child(text.into())
}

/// A pill button in the plan's control style.
fn pill(
    id: &'static str,
    glyph: AnyElement,
    label: &'static str,
    theme: &SpectrumTheme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (hover, pressed) = (theme.bg_hover, theme.bg_selected);
    div()
        .id(id)
        .flex_none()
        .h(px(24.))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded_full()
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.text)
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .cursor_pointer()
        .child(glyph)
        .child(label)
}

fn section_title(text: &'static str, theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.text_secondary)
        .child(text)
}

impl InsightsPanel {
    fn count(report: &Report, tab: Tab) -> usize {
        let i = &report.insights;
        match tab {
            Tab::Overview => 0,
            Tab::Headings => i.headings.len(),
            Tab::Figures => i.figures.len(),
            Tab::Tables => i.tables.len(),
            Tab::Equations => i.equations.len(),
            Tab::Labels => i.labels.len(),
            Tab::Citations => i.citations.len(),
            Tab::Todos => i.todos.len(),
        }
    }

    fn tab_count(&self, report: &Report, tab: Tab) -> usize {
        match (&self.todos, tab) {
            (Some(list), Tab::Todos) => list.items.len(),
            _ => Self::count(report, tab),
        }
    }

    fn header(&self, theme: &SpectrumTheme, cx: &App) -> impl IntoElement {
        let calm = theme.toolbar(ToolbarSlot::Insights);
        let todos = self
            .todos
            .as_ref()
            .map(|t| t.open)
            .or_else(|| self.report.as_ref().map(|r| r.insights.todos.len()));
        pane_bar(theme)
            .gap(px(6.))
            .child(icon(SpectrumIcon::Insights, 14., calm.fg))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(calm.text)
                    .child(tr(cx, K::InsightsTitle)),
            )
            .children(todos.map(|n| {
                let tint = theme.sidebar_tab(SidebarTab::Todos);
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(7.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .bg(tint.active)
                    .text_color(tint.text)
                    .font_family(editor_font_family())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(10.5))
                    .child(icon(SpectrumIcon::Todo, 11., tint.fg))
                    .child(tr_fill(cx, K::InsightsOpenCount, &[("n", &n)]))
            }))
    }

    fn tabs(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let calm = theme.toolbar(ToolbarSlot::Insights);
        let report = self.report.clone();
        let pills = Tab::ALL.iter().enumerate().map(|(ix, &tab)| {
            let on = tab == self.tab;
            let count = report
                .as_deref()
                .filter(|_| tab != Tab::Overview)
                .map(|r| self.tab_count(r, tab));
            div()
                .id(("insights-tab", ix))
                .flex_none()
                .h(px(24.))
                .px(px(9.))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded_full()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if on { calm.text } else { theme.text_secondary })
                .when(on, |d| d.bg(calm.active))
                .hover(move |s| s.bg(calm.hover))
                .cursor_pointer()
                .whitespace_nowrap()
                .child(tr(cx, tab.title()))
                .children(count.map(|n| {
                    div()
                        .text_size(px(10.5))
                        .font_family(editor_font_family())
                        .text_color(if on { calm.text } else { theme.text_tertiary })
                        .child(n.to_string())
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.set_tab(tab, cx)))
        });
        let fade = theme.bg_panel;
        div()
            .flex_none()
            .relative()
            .h(px(36.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .id("insights-tabs")
                    .size_full()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .overflow_x_scroll()
                    .track_scroll(&self.tabs_scroll)
                    .children(pills)
                    .child(div().flex_none().w(px(16.))),
            )
            // the row scrolls under a fade at its right edge
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .h_full()
                    .w(px(20.))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(fade.opacity(0.), 0.),
                        linear_color_stop(fade, 1.),
                    )),
            )
    }

    /// Blueprint 8's tile.
    fn tile(value: String, label: &'static str, theme: &SpectrumTheme) -> impl IntoElement {
        div()
            .flex_grow(1.)
            // four across at the default width, two by two in a narrow pane
            .flex_basis(px(90.))
            .min_w(px(90.))
            .py(px(6.))
            .px(px(4.))
            .rounded(px(8.))
            .bg(theme.bg_subtle)
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text)
                    .child(value),
            )
            .child(label_text(label, 9.5, theme.text_tertiary))
    }

    fn tiles(tiles: Vec<(String, &'static str)>, theme: &SpectrumTheme) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(tiles.into_iter().map(|(v, l)| Self::tile(v, l, theme)))
    }

    /// The words of the document: texcount's, Tinymist's, Markdown's own, or the source estimate.
    fn word_count(&self, report: &Report, cx: &App) -> (super::Words, String) {
        let words = report.insights.words.clone();
        let doc = report.doc.to_string_lossy().replace('\\', "/");
        match (report.insights.language, &report.texcount) {
            (Some(Language::Latex), Some(Texcount::Counted(counted))) => (
                counted.clone(),
                tr_fill(cx, K::InsightsCountedTexcount, &[("doc", &doc)]),
            ),
            (Some(Language::Latex), Some(other)) => (words, estimate_note(other, locale(cx))),
            (Some(Language::Typst), _) => {
                match self.typst_words.as_ref().filter(|w| w.doc == report.doc) {
                    Some(t) => (
                        super::Words {
                            words: t.words,
                            in_text: t.words,
                            ..words
                        },
                        if t.cjk_chars > 0 {
                            tr_fill(
                                cx,
                                K::InsightsCountedTinymistCjk,
                                &[
                                    ("doc", &doc),
                                    ("chars", &grouped(t.chars)),
                                    ("cjk", &grouped(t.cjk_chars)),
                                ],
                            )
                        } else {
                            tr_fill(
                                cx,
                                K::InsightsCountedTinymist,
                                &[("doc", &doc), ("chars", &grouped(t.chars))],
                            )
                        },
                    ),
                    None => (words, tr(cx, K::InsightsEstimatedTypst).to_owned()),
                }
            }
            _ => (
                words,
                tr_fill(cx, K::InsightsCountedProse, &[("doc", &doc)]),
            ),
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "Blueprint 8's overview, top to bottom"
    )]
    fn overview(&self, report: &Report, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let i = &report.insights;
        let (words, note) = self.word_count(report, cx);
        let mut body = div().flex().flex_col().gap(px(10.)).child(Self::tiles(
            vec![
                (grouped(words.words), tr(cx, K::InsightsWords)),
                (grouped(i.citations.len()), tr(cx, K::InsightsTabCitations)),
                (grouped(i.equations.len()), tr(cx, K::InsightsTabEquations)),
                (
                    tr_fill(
                        cx,
                        K::InsightsReadMinutes,
                        &[("n", &read_minutes(words.words))],
                    ),
                    tr(cx, K::InsightsReadTime),
                ),
            ],
            &theme,
        ));
        // the section bars: each top-level heading's words
        let max = i.sections.iter().map(|s| s.words).max().unwrap_or(0).max(1);
        let numbers = Self::numbers(report);
        let hues = [
            ToolbarSlot::Insights,
            ToolbarSlot::Grammar,
            ToolbarSlot::Assistant,
        ];
        let bars = i.sections.iter().enumerate().map(|(ix, s)| {
            let number = s
                .heading
                .label
                .as_ref()
                .and_then(|l| report.compiled.labels.get(l))
                .or_else(|| {
                    i.headings
                        .iter()
                        .position(|h| h == &s.heading)
                        .and_then(|h| numbers.get(&h))
                })
                .map(|p| p.number.clone())
                .filter(|n| !n.is_empty());
            let title = match number {
                Some(n) => format!("{n} {}", s.heading.text),
                None => s.heading.text.clone(),
            };
            let fill = theme.toolbar(hues[ix % hues.len()]).fg;
            #[allow(clippy::cast_precision_loss, reason = "a bar's share")]
            let share = s.words as f32 / max as f32;
            let (target, at_line) = (s.heading.file.clone(), s.heading.line);
            let hover = theme.bg_hover;
            let bar = div()
                .id(("insights-bar", ix))
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(2.))
                .rounded(px(6.))
                .hover(move |st| st.bg(hover))
                .cursor_pointer()
                .child(
                    div()
                        .w(px(92.))
                        .flex_none()
                        .truncate()
                        .text_size(px(11.))
                        .text_color(theme.text_secondary)
                        .child(title),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(24.))
                        .h(px(6.))
                        .rounded_full()
                        .bg(theme.bg_subtle)
                        .child(
                            div()
                                .h_full()
                                .w(gpui_kit::relative(share))
                                .rounded_full()
                                .bg(fill),
                        ),
                )
                .child(label_text(grouped(s.words), 10., theme.text_tertiary).flex_none())
                .on_click(cx.listener(move |_, _, _, cx| Self::jump(&target, at_line, cx)));
            self.rows.row(bar, &theme, cx)
        });
        body = body.when(!i.sections.is_empty(), |b| {
            b.child(div().flex().flex_col().gap(px(4.)).children(bars))
        });
        body = body.child(Self::tiles(
            vec![
                (grouped(i.headings.len()), tr(cx, K::InsightsTabHeadings)),
                (grouped(i.figures.len()), tr(cx, K::InsightsTabFigures)),
                (grouped(i.tables.len()), tr(cx, K::InsightsTabTables)),
                (grouped(i.labels.len()), tr(cx, K::InsightsTabLabels)),
            ],
            &theme,
        ));
        if let Some(problems) = problems_sentence(i.problems, locale(cx)) {
            body = body.child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(icon(
                        IconName::TriangleAlert,
                        13.,
                        theme.toolbar(ToolbarSlot::Figure).fg,
                    ))
                    .child(
                        label_text(
                            tr_fill(cx, K::InsightsFound, &[("problems", &problems)]),
                            11.,
                            theme.text_secondary,
                        )
                        .flex_1()
                        .min_w_0(),
                    ),
            );
        }
        // the word counts in detail
        let detail: Vec<(&str, Option<usize>)> = vec![
            (tr(cx, K::InsightsWordsInText), Some(words.in_text)),
            (tr(cx, K::InsightsWordsInHeadings), Some(words.in_headers)),
            (tr(cx, K::InsightsWordsOutsideText), words.outside_text),
            (tr(cx, K::InsightsInlineMaths), Some(words.maths_inline)),
            (tr(cx, K::InsightsDisplayedMaths), Some(words.maths_display)),
        ];
        body = body
            .child(section_title(tr(cx, K::InsightsWords), &theme))
            .child(Self::kv(
                // "Words outside text" on one line; the values are numbers
                130.,
                detail
                    .into_iter()
                    .filter_map(|(l, v)| v.map(|v| (l, grouped(v))))
                    .collect(),
                &theme,
            ))
            .child(label_text(note, 10.5, theme.text_tertiary));
        body = body.child(Self::metadata(report, &theme, cx));
        // Blueprint 8's foot: the first to-dos
        let todos: Vec<AnyElement> = match &self.todos {
            Some(list) => list
                .items
                .iter()
                .take(3)
                .enumerate()
                .map(|(ix, t)| {
                    self.rows
                        .row(
                            Self::listed_row(("insights-todo", ix), t, &theme, cx),
                            &theme,
                            cx,
                        )
                        .into_any_element()
                })
                .collect(),
            None => i
                .todos
                .iter()
                .take(3)
                .enumerate()
                .map(|(ix, t)| {
                    self.rows
                        .row(
                            Self::todo_row(("insights-todo", ix), t, &theme, cx),
                            &theme,
                            cx,
                        )
                        .into_any_element()
                })
                .collect(),
        };
        body = body.when(!todos.is_empty(), |b| {
            b.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .pt(px(6.))
                    .border_t_1()
                    .border_color(theme.border)
                    .children(todos),
            )
        });
        body.into_any_element()
    }

    /// Labels in a column `label` wide, each with its value.
    fn kv(
        label: f32,
        rows: Vec<(&'static str, String)>,
        theme: &SpectrumTheme,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .children(rows.into_iter().map(|(l, v)| {
                div()
                    .flex()
                    .gap(px(8.))
                    .text_size(px(11.))
                    .child(
                        div()
                            .w(px(label))
                            .flex_none()
                            .text_color(theme.text_tertiary)
                            .child(l),
                    )
                    .child(div().flex_1().min_w_0().text_color(theme.text).child(v))
            }))
    }

    fn metadata(report: &Report, theme: &SpectrumTheme, cx: &App) -> impl IntoElement {
        let meta = &report.insights.metadata;
        let labels = &report.compiled.labels;
        let shown = |s: &str| {
            let s = with_numbers(s, labels);
            if s.is_empty() { "—".to_owned() } else { s }
        };
        let copied = metadata_text(meta, labels);
        let copied_note = tr(cx, K::InsightsCopiedMetadata);
        let abstract_text = with_numbers(&meta.abstract_text, labels);
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(section_title(tr(cx, K::InsightsSubmissionMetadata), theme))
                    .child(
                        pill(
                            "insights-copy",
                            icon(IconName::Copy, 12., theme.text_secondary).into_any_element(),
                            tr(cx, K::InsightsCopy),
                            theme,
                        )
                        .on_click(move |_, window, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                            let notice = UserNotice::new(copied_note, "");
                            show_notice(window, cx, &notice, Tone::Success);
                        }),
                    ),
            )
            .child(Self::kv(
                96.,
                vec![
                    (tr(cx, K::InsightsMetaTitle), shown(&meta.title)),
                    (
                        tr(cx, K::InsightsMetaAuthors),
                        shown(&meta.authors.join("; ")),
                    ),
                    (
                        tr(cx, K::InsightsMetaKeywords),
                        shown(&meta.keywords.join("; ")),
                    ),
                    (tr(cx, K::InsightsMetaDate), shown(&meta.date)),
                ],
                theme,
            ))
            .child(
                div()
                    .p(px(8.))
                    .rounded(px(8.))
                    .bg(theme.bg_subtle)
                    .text_size(px(11.))
                    .text_color(if abstract_text.is_empty() {
                        theme.text_tertiary
                    } else {
                        theme.text_secondary
                    })
                    .child(if abstract_text.is_empty() {
                        tr(cx, K::InsightsNoAbstract).to_owned()
                    } else {
                        abstract_text
                    }),
            )
    }

    /// Each heading's number and page: by its label, else from the contents.
    fn numbers(report: &Report) -> HashMap<usize, super::Place> {
        let headings = &report.insights.headings;
        if report.insights.language == Some(Language::Typst) {
            // Typst lists every heading in order
            if headings.len() == report.compiled.headings.len() {
                return report
                    .compiled
                    .headings
                    .iter()
                    .enumerate()
                    .map(|(ix, (_, p))| (ix, p.clone()))
                    .collect();
            }
            return HashMap::new();
        }
        heading_numbers(headings, &report.compiled.headings)
    }

    /// A to-do from the project's list: its colour's dot (a mark in the source keeps the figure tint), its text
    /// and its place tag.
    fn listed_row(
        id: (&'static str, usize),
        todo: &super::ListedTodo,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let dot = todo.hue.map_or_else(
            || theme.toolbar(ToolbarSlot::Figure).fg,
            |h| theme.todo_hue(h),
        );
        let hover = theme.bg_hover;
        let link = todo.link.clone();
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(4.))
            .py(px(3.))
            .rounded(px(6.))
            .hover(move |s| s.bg(hover))
            .cursor_pointer()
            .child(div().flex_none().size(px(7.)).rounded_full().bg(dot))
            .child(
                label_text(todo.text.clone(), 11., theme.text)
                    .flex_1()
                    .min_w_0(),
            )
            .children(todo.tag.clone().map(|tag| {
                div()
                    .flex_none()
                    .max_w(px(140.))
                    .truncate()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .font_family(editor_font_family())
                    .text_size(px(9.5))
                    .text_color(theme.text_secondary)
                    .child(tag)
            }))
            .on_click(cx.listener(move |_, _, _, cx| {
                if let Some(link) = link.clone() {
                    cx.emit(InsightsEvent::OpenTodo(link));
                }
            }))
    }

    fn todo_row(
        id: (&'static str, usize),
        todo: &Row,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (file, line) = (todo.file.clone(), todo.line);
        let place = format!("{}:{}", file.to_string_lossy().replace('\\', "/"), line + 1);
        let dot = theme.toolbar(ToolbarSlot::Figure).fg;
        let hover = theme.bg_hover;
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(4.))
            .py(px(3.))
            .rounded(px(6.))
            .hover(move |s| s.bg(hover))
            .cursor_pointer()
            .child(div().flex_none().size(px(7.)).rounded_full().bg(dot))
            .child(
                label_text(todo.text.clone(), 11., theme.text)
                    .flex_1()
                    .min_w_0(),
            )
            .child(
                div()
                    .flex_none()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .font_family(editor_font_family())
                    .text_size(px(9.5))
                    .text_color(theme.text_secondary)
                    .child(place),
            )
            .on_click(cx.listener(move |_, _, _, cx| Self::jump(&file, line, cx)))
    }

    #[allow(clippy::too_many_lines, reason = "the rows of every list tab")]
    fn list(&self, report: &Report, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let tab = self.tab;
        if self.tab_count(report, tab) == 0 {
            return label_text(
                tab.empty().map_or("", |k| tr(cx, k)),
                12.,
                theme.text_tertiary,
            )
            .py(px(24.))
            .w_full()
            .flex()
            .justify_center()
            .into_any_element();
        }
        let i = &report.insights;
        let hover = theme.bg_hover;
        let (not_in_bib, once, no_caption) = (
            tr(cx, K::InsightsNotInBib),
            tr(cx, K::InsightsCitedOnce),
            tr(cx, K::InsightsNoCaption),
        );
        let loc = locale(cx);
        let row_base = move |id: (&'static str, usize)| {
            div()
                .id(id)
                .flex()
                .items_start()
                .gap(px(8.))
                .px(px(6.))
                .py(px(5.))
                .rounded(px(8.))
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
        };
        let mono = |text: String, colour: Hsla| {
            div()
                .flex_none()
                .font_family(editor_font_family())
                .text_size(px(10.5))
                .text_color(colour)
                .child(text)
        };
        let rows: Vec<AnyElement> = match tab {
            Tab::Citations => i
                .citations
                .iter()
                .enumerate()
                .map(|(ix, c)| {
                    let (file, line) = (c.file.clone(), c.line);
                    let row = row_base(("insights-cite", ix))
                        .child(
                            label_text(c.key.clone(), 12., theme.text)
                                .flex_1()
                                .min_w_0(),
                        )
                        .when(c.missing, |d| {
                            d.child(badge(not_in_bib, theme.toolbar(ToolbarSlot::Insert)))
                        })
                        .child(mono(
                            if c.count == 1 {
                                once.to_owned()
                            } else {
                                K::InsightsCitedTimes.fill(loc, &[("n", &c.count)])
                            },
                            theme.text_tertiary,
                        ))
                        .on_click(cx.listener(move |_, _, _, cx| Self::jump(&file, line, cx)));
                    self.rows.row(row, &theme, cx).into_any_element()
                })
                .collect(),
            Tab::Todos if self.todos.is_some() => self
                .todos
                .iter()
                .flat_map(|l| l.items.iter())
                .enumerate()
                .map(|(ix, t)| {
                    self.rows
                        .row(
                            Self::listed_row(("insights-todos", ix), t, &theme, cx),
                            &theme,
                            cx,
                        )
                        .into_any_element()
                })
                .collect(),
            Tab::Todos => i
                .todos
                .iter()
                .enumerate()
                .map(|(ix, t)| {
                    self.rows
                        .row(
                            Self::todo_row(("insights-todos", ix), t, &theme, cx),
                            &theme,
                            cx,
                        )
                        .into_any_element()
                })
                .collect(),
            _ => {
                let list = match tab {
                    Tab::Headings => &i.headings,
                    Tab::Figures => &i.figures,
                    Tab::Tables => &i.tables,
                    Tab::Equations => &i.equations,
                    _ => &i.labels,
                };
                let numbers = if tab == Tab::Headings {
                    Self::numbers(report)
                } else {
                    HashMap::new()
                };
                let min_level = list.iter().filter_map(|r| r.level).min().unwrap_or(0);
                list.iter()
                    .enumerate()
                    .map(|(ix, row)| {
                        let at = row
                            .label
                            .as_ref()
                            .and_then(|l| report.compiled.labels.get(l))
                            .or_else(|| numbers.get(&ix))
                            .cloned()
                            .unwrap_or_default();
                        let text = with_numbers(&row.text, &report.compiled.labels);
                        let indent = row
                            .level
                            .map_or(0., |l| f32::from(l.saturating_sub(min_level)) * 14.);
                        let (file, line) = (row.file.clone(), row.line);
                        let row = row_base(("insights-row", ix))
                            .pl(px(6. + indent))
                            .when(!at.number.is_empty(), |d| {
                                d.child(mono(at.number.clone(), theme.text_secondary))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .child(if text.is_empty() {
                                        label_text(no_caption, 12., theme.text_tertiary)
                                    } else {
                                        label_text(text, 12., theme.text)
                                    })
                                    .children(
                                        row.label
                                            .clone()
                                            .filter(|_| tab != Tab::Labels)
                                            .map(|l| mono(l, theme.text_tertiary)),
                                    ),
                            )
                            .children(row.flag.filter(|_| tab == Tab::Labels).map(|f| {
                                badge(f.title().text(loc), theme.toolbar(ToolbarSlot::Figure))
                            }))
                            .when(!at.page.is_empty(), |d| {
                                d.child(mono(
                                    K::InsightsPage.fill(loc, &[("page", &at.page)]),
                                    theme.text_tertiary,
                                ))
                            })
                            .on_click(cx.listener(move |_, _, _, cx| Self::jump(&file, line, cx)));
                        self.rows.row(row, &theme, cx).into_any_element()
                    })
                    .collect()
            }
        };
        div().flex().flex_col().children(rows).into_any_element()
    }

    fn footer(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let (line, stale) = match self.report.as_deref() {
            Some(r) if r.compiled.at.is_none() => (tr(cx, K::InsightsCompileForNumbers), false),
            Some(r) => (tr(cx, K::InsightsNumbersFromCompile), r.stale),
            None => ("", false),
        };
        let amber = theme.toolbar(ToolbarSlot::Table);
        let glyph = if self.busy {
            icon(SpectrumIcon::Spinner, 12., theme.text_secondary).into_any_element()
        } else {
            icon(SpectrumIcon::Refresh, 12., theme.text_secondary).into_any_element()
        };
        div()
            .flex_none()
            .px(px(10.))
            .py(px(7.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.bg_subtle)
            .rounded_b(px(spectrum_ui::PANEL_CORNER))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(label_text(line, 10.5, theme.text_tertiary))
                    .when(stale, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(icon(IconName::Clock, 11., amber.fg))
                                .child(label_text(
                                    tr(cx, K::InsightsSourceChanged),
                                    10.5,
                                    amber.text,
                                )),
                        )
                    }),
            )
            .child(
                pill(
                    "insights-refresh",
                    glyph,
                    tr(
                        cx,
                        if self.busy {
                            K::InsightsCounting
                        } else {
                            K::InsightsRefresh
                        },
                    ),
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.busy {
                        this.refresh_pressed(cx);
                    }
                })),
            )
    }
}

impl Render for InsightsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        self.rows.begin(window);
        let body = match self.report.clone() {
            Some(report) if self.tab == Tab::Overview => self.overview(&report, cx),
            Some(report) => self.list(&report, cx),
            None => label_text(
                tr(
                    cx,
                    if self.no_document {
                        K::InsightsNoDocument
                    } else {
                        K::InsightsReading
                    },
                ),
                12.,
                theme.text_tertiary,
            )
            .py(px(24.))
            .into_any_element(),
        };
        self.rows.end(&self.focus_handle, window, cx);
        panel(&theme)
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus_handle)
            .key_context("Insights")
            .on_key_down(cx.listener(|this, e, window, cx| {
                let _ = this.rows.on_key(e, &this.focus_handle, window, cx);
            }))
            .child(self.header(&theme, cx))
            .child(self.tabs(&theme, cx))
            .child(
                div()
                    .id("insights-body")
                    .track_scroll(&self.rows.scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(12.))
                    .text_size(px(11.5))
                    .child(body),
            )
            .child(self.footer(&theme, cx))
    }
}
