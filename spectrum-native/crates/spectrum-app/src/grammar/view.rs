//! Drawing the grammar panel in the plan's calm look, as Blueprint 8 draws Insights: the Grammar-teal title
//! row, a scrolling list of issue cards (kind, message, the sentence with the issue tinted, fixes as pills),
//! the notes on what wasn't checked, and a footer with the two house rules.

use super::{
    GrammarEvent, GrammarPanel, NoteAction, State, coverage_notes, fix_label, kind_label,
    rule_label,
};
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, HighlightStyle, Hsla, IntoElement, ParentElement, Render,
    SharedString, Stateful, Styled, StyledText, Window, div, prelude::*, px,
};
use spectrum_checkers::catalogue::{language_name, names_list};
use spectrum_core::settings::OxfordComma;
use spectrum_i18n::research::Key;
use spectrum_theme::{SpectrumTheme, ToolbarSlot};
use spectrum_ui::{IconButton, SpectrumIcon, icon, locale, pane_bar, panel, tr, tr_fill};

fn text(t: impl Into<SharedString>, size: f32, colour: Hsla) -> gpui_kit::Div {
    div().text_size(px(size)).text_color(colour).child(t.into())
}

/// A small pill: tinted for a fix, quiet for Ignore.
fn pill(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    fix: bool,
    theme: &SpectrumTheme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let calm = theme.toolbar(ToolbarSlot::Grammar);
    let (bg, fg, hover, pressed) = if fix {
        (calm.active, calm.text, calm.hover, calm.fg.opacity(0.25))
    } else {
        (
            theme.bg_panel,
            theme.text_secondary,
            theme.bg_hover,
            theme.bg_selected,
        )
    };
    div()
        .id(id.into())
        .flex_none()
        .max_w_full()
        .h(px(24.))
        .px(px(9.))
        .flex()
        .items_center()
        .rounded_full()
        .border_1()
        .border_color(if fix { calm.active } else { theme.border })
        .bg(bg)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .cursor_pointer()
        .child(div().truncate().child(label.into()))
}

const OXFORD: [(OxfordComma, Key); 3] = [
    (OxfordComma::Avoid, Key::GrammarOxfordFlag),
    (OxfordComma::Require, Key::GrammarOxfordRequire),
    (OxfordComma::Off, Key::GrammarOxfordOff),
];

impl GrammarPanel {
    fn header(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let calm = theme.toolbar(ToolbarSlot::Grammar);
        let langs: Vec<String> = if self.coverage.is_empty() {
            self.languages.clone()
        } else {
            self.coverage.iter().map(|c| c.lang.clone()).collect()
        };
        let file = if self.file.is_empty() {
            tr(cx, Key::GrammarThisFile)
        } else {
            self.file.as_str()
        };
        let checking = matches!(self.state, State::Checking { .. });
        pane_bar(theme)
            .gap(px(6.))
            .child(icon(SpectrumIcon::Grammar, 14., calm.fg))
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(calm.text)
                    .whitespace_nowrap()
                    .child(tr(cx, Key::GrammarTitle)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(format!("{} · {file}", names_list(&langs))),
            )
            .child(
                IconButton::plain("grammar-again", SpectrumIcon::Refresh, theme)
                    .tooltip(tr(cx, Key::GrammarCheckAgain))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        if !checking {
                            cx.emit(GrammarEvent::Recheck);
                        }
                    })),
            )
            .child(
                IconButton::plain("grammar-close", spectrum_ui::IconName::Close, theme)
                    .tooltip(tr(cx, Key::GrammarCloseShowPdf))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(GrammarEvent::Close))),
            )
    }

    fn message(line: impl Into<SharedString>, theme: &SpectrumTheme) -> gpui_kit::Div {
        div()
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(text(line, 11.5, theme.text_secondary))
    }

    #[allow(clippy::too_many_lines)]
    fn body(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let calm = theme.toolbar(ToolbarSlot::Grammar);
        let file = if self.file.is_empty() {
            tr(cx, Key::GrammarThisFile)
        } else {
            self.file.as_str()
        };
        let mut out: Vec<AnyElement> = Vec::new();
        match &self.state {
            State::Checking { languagetool } => {
                let line = if *languagetool {
                    tr(cx, Key::GrammarCheckingLanguageTool).to_owned()
                } else {
                    tr_fill(cx, Key::GrammarCheckingFile, &[("file", &file)])
                };
                let row = Self::message(line, theme)
                    .child(icon(SpectrumIcon::Spinner, 12., theme.text_tertiary))
                    .when(*languagetool, |d| {
                        d.child(
                            pill("grammar-cancel", tr(cx, Key::GrammarCancel), false, theme)
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(GrammarEvent::Cancel))),
                        )
                    });
                out.push(row.into_any_element());
                return out;
            }
            State::Cancelled => {
                out.push(
                    Self::message(tr(cx, Key::GrammarCancelled), theme)
                        .child(
                            pill(
                                "grammar-again-text",
                                tr(cx, Key::GrammarCheckAgain),
                                false,
                                theme,
                            )
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(GrammarEvent::Recheck))),
                        )
                        .into_any_element(),
                );
                return out;
            }
            State::Unsupported => {
                out.push(
                    text(tr(cx, Key::GrammarUnsupported), 11.5, theme.text_secondary)
                        .into_any_element(),
                );
                return out;
            }
            State::Error(error) => {
                out.push(text(error.clone(), 11.5, theme.red_text()).into_any_element());
                return out;
            }
            State::Done => {}
        }
        if self.changed {
            out.push(
                Self::message(tr(cx, Key::GrammarFileChanged), theme)
                    .child(
                        pill(
                            "grammar-changed",
                            tr(cx, Key::GrammarCheckAgain),
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(GrammarEvent::Recheck))),
                    )
                    .into_any_element(),
            );
        }
        let checked = self
            .coverage
            .iter()
            .any(|c| c.state == super::CoverageState::Checked);
        let many = {
            let mut langs: Vec<&str> = self
                .coverage
                .iter()
                .filter(|c| c.state == super::CoverageState::Checked)
                .map(|c| c.lang.as_str())
                .collect();
            langs.dedup();
            langs.len() > 1
        };
        if self.issues.is_empty() && checked {
            out.push(
                div()
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon(SpectrumIcon::Check, 13., calm.fg))
                    .child(text(
                        tr_fill(cx, Key::GrammarNoIssues, &[("file", &file)]),
                        11.5,
                        theme.text_secondary,
                    ))
                    .into_any_element(),
            );
        }
        if !self.issues.is_empty() {
            let n = self.issues.len();
            out.push(
                div()
                    .flex()
                    .child(
                        div()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(calm.active)
                            .text_color(calm.text)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if n == 1 {
                                tr(cx, Key::GrammarIssuesOne).to_owned()
                            } else {
                                tr_fill(cx, Key::GrammarIssuesMany, &[("count", &n)])
                            }),
                    )
                    .into_any_element(),
            );
        }
        for issue in self.listed() {
            let card = self.card(issue, many, theme, cx);
            out.push(self.rows.row(card, theme, cx).into_any_element());
        }
        for (k, note) in coverage_notes(&self.coverage, locale(cx))
            .into_iter()
            .enumerate()
        {
            let action = note.action.map(|a| {
                let (label, event) = match a {
                    NoteAction::OpenSettings => {
                        (Key::GrammarOpenSettings, GrammarEvent::OpenSettings)
                    }
                    NoteAction::DownloadLanguageTool => (
                        Key::GrammarDownloadLanguageTool,
                        GrammarEvent::DownloadLanguageTool,
                    ),
                };
                pill(("grammar-note", k), tr(cx, label), false, theme)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
            });
            out.push(
                div()
                    .p(px(9.))
                    .rounded(px(10.))
                    .bg(theme.bg_subtle)
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(text(note.text, 11., theme.text_secondary))
                    .children(note.details.map(|d| text(d, 10.5, theme.text_tertiary)))
                    .children(action.map(|a| div().flex().child(a)))
                    .into_any_element(),
            );
        }
        out
    }

    #[allow(clippy::too_many_lines, reason = "one issue's card, top to bottom")]
    fn card(
        &self,
        issue: &super::Issue,
        many: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let calm = theme.toolbar(ToolbarSlot::Grammar);
        let id = issue.id;
        let active = self.active == Some(id);
        let locale = locale(cx);
        let mut kind = kind_label(&issue.lint.kind, locale).to_owned();
        if many {
            kind = format!("{kind} · {}", language_name(&issue.lang));
        }
        let excerpt = self
            .excerpt(&issue.lint.range, cx)
            .map(|(before, hit, after)| {
                // one wrapping line of text with the issue tinted, so it never runs past the card
                let hit = if hit.is_empty() { " ".to_owned() } else { hit };
                let range = before.len()..before.len() + hit.len();
                div()
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(
                        StyledText::new(format!("{before}{hit}{after}")).with_highlights([(
                            range,
                            HighlightStyle {
                                color: Some(theme.text),
                                background_color: Some(calm.active),
                                ..HighlightStyle::default()
                            },
                        )]),
                    )
            });
        let fixes = if issue.lint.fixable {
            issue
                .lint
                .suggestions
                .iter()
                .take(3)
                .enumerate()
                .map(|(k, fix)| {
                    pill(
                        ("grammar-fix", id * 4 + k),
                        fix_label(fix, locale),
                        true,
                        theme,
                    )
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(GrammarEvent::Apply(id, k))))
                    .into_any_element()
                })
                .collect::<Vec<_>>()
        } else {
            issue
                .lint
                .suggestions
                .first()
                .map(|fix| {
                    text(
                        tr_fill(
                            cx,
                            Key::GrammarSuggested,
                            &[("fix", &fix_label(fix, locale))],
                        ),
                        10.5,
                        theme.text_tertiary,
                    )
                    .into_any_element()
                })
                .into_iter()
                .collect()
        };
        let rule = rule_label(&issue.lint.rule);
        div()
            .id(("grammar-issue", id))
            .p(px(10.))
            .rounded(px(12.))
            .border_1()
            .border_color(if active { calm.fg } else { theme.border })
            .bg(theme.bg_panel)
            .flex()
            .flex_col()
            .gap(px(5.))
            .cursor_pointer()
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(GrammarEvent::Select(id))))
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(calm.text)
                    .child(kind),
            )
            .child(text(issue.lint.message.clone(), 12., theme.text))
            .children(excerpt)
            .child(
                div()
                    .pt(px(2.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(5.))
                    .children(fixes)
                    .child(div().flex_1())
                    .child(
                        pill(
                            ("grammar-ignore", id),
                            tr(cx, Key::GrammarIgnore),
                            false,
                            theme,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.drop_issues(&[id], cx))),
                    )
                    .child(
                        pill(
                            ("grammar-ignore-rule", id),
                            tr(cx, Key::GrammarIgnoreRule),
                            false,
                            theme,
                        )
                        .tooltip(spectrum_ui::tip(tr_fill(
                            cx,
                            Key::GrammarStopFlagging,
                            &[("rule", &rule)],
                        )))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(GrammarEvent::IgnoreRule(id));
                        })),
                    ),
            )
    }

    fn footer(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let style = self.style;
        let selected = OXFORD.iter().position(|(o, _)| *o == self.oxford);
        let this = cx.entity().downgrade();
        div()
            .flex_none()
            .px(px(10.))
            .py(px(7.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(12.))
            .gap_y(px(6.))
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.bg_subtle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(spectrum_ui::toggle(
                        "grammar-style",
                        style,
                        tr(cx, Key::GrammarIncludeStyle),
                        cx.listener(|_, on: &bool, _, cx| cx.emit(GrammarEvent::SetStyle(*on))),
                    ))
                    .child(
                        text(
                            tr(cx, Key::GrammarStyleSuggestions),
                            11.,
                            theme.text_secondary,
                        )
                        .whitespace_nowrap(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        text(tr(cx, Key::GrammarSerialComma), 11., theme.text_secondary)
                            .whitespace_nowrap(),
                    )
                    .child(spectrum_ui::choice_menu(
                        "grammar-oxford",
                        theme,
                        OXFORD
                            .iter()
                            .map(|(_, l)| SharedString::from(tr(cx, *l)))
                            .collect(),
                        selected,
                        move |ix, _, cx| {
                            if let Some((oxford, _)) = OXFORD.get(ix) {
                                let _ = this
                                    .update(cx, |_, cx| cx.emit(GrammarEvent::SetOxford(*oxford)));
                            }
                        },
                    )),
            )
    }
}

impl Render for GrammarPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        self.rows.begin(window);
        let body = self.body(&theme, cx);
        self.rows.end(&self.focus_handle, window, cx);
        panel(&theme)
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus_handle)
            .key_context("Grammar")
            .on_key_down(cx.listener(Self::on_key))
            .child(self.header(&theme, cx))
            .child(
                div()
                    .id("grammar-body")
                    .track_scroll(&self.rows.scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(body),
            )
            .child(self.footer(&theme, cx))
    }
}
