//! The transcript's cards: a tool call (its kind, title, time and status, opening to its output or diff),
//! and the plan or question waiting for the user (AG16, AG17).

use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div,
    prelude::*, px,
};
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme};
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::input::Textarea;
use spectrum_ui::{Icon, IconName, SpectrumIcon, icon, tr, tr_fill};

use super::panel::AgentPanel;
use super::thread::StoredAsk;
use super::transcript::{Card, CardStatus};
use super::view::{Tone, button, card_box};

impl AgentPanel {
    pub(super) fn tool_card(
        &self,
        ix: usize,
        c: &Card,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.open_thoughts.contains(&ix);
        let (glyph, colour): (Icon, _) = match c.status {
            CardStatus::Running => (SpectrumIcon::Spinner.into(), theme.text_tertiary),
            CardStatus::Done => (SpectrumIcon::Check.into(), theme.green),
            CardStatus::Failed => (IconName::CircleAlert.into(), theme.red),
        };
        let kind: Icon = match c.kind {
            "read" => SpectrumIcon::FileText.into(),
            "edit" => IconName::PenLine.into(),
            "delete" => SpectrumIcon::Trash.into(),
            "search" => SpectrumIcon::Search.into(),
            "execute" => SpectrumIcon::Compile.into(),
            "fetch" => SpectrumIcon::Download.into(),
            _ => SpectrumIcon::Tools.into(),
        };
        let has_body = c.body.text.is_some() || c.body.diff.is_some();
        let body = open.then(|| {
            let mut d = div()
                .px(px(10.))
                .pb(px(8.))
                .flex()
                .flex_col()
                .font_family(spectrum_theme::editor_font_family())
                .text_size(px(11.));
            if let Some((path, old, new)) = &c.body.diff {
                d = d.child(div().text_color(theme.text_tertiary).child(path.clone()));
                for h in super::hunks::hunks_of(old, new) {
                    let before = old
                        .lines()
                        .skip(h.start)
                        .take(h.end - h.start)
                        .map(|l| div().px(px(4.)).bg(theme.red_soft).child(format!("− {l}")));
                    d = d.children(before).children(h.lines.iter().map(|l| {
                        div()
                            .px(px(4.))
                            .bg(theme.green_soft)
                            .child(format!("+ {}", l.trim_end()))
                    }));
                }
            }
            if let Some(text) = &c.body.text {
                let shown: String = text.chars().take(4000).collect();
                d = d.child(div().text_color(theme.text_secondary).child(shown));
            }
            d
        });
        div()
            .id(SharedString::from(format!("agent-card-{ix}")))
            .rounded(px(RADIUS_CONTROL))
            .border_1()
            .border_color(theme.border)
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .when(has_body, gpui_kit::Styled::cursor_pointer)
                    .child(icon(kind, 12., theme.text_tertiary))
                    .child(div().flex_1().min_w_0().truncate().child(c.title.clone()))
                    .children(c.ms.map(|ms| {
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(super::usage::duration(ms, spectrum_ui::locale(cx)))
                    }))
                    .child(icon(glyph, 12., colour)),
            )
            .children(body)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open_thoughts.remove(&ix) {
                    this.open_thoughts.insert(ix);
                }
                cx.notify();
            }))
            .into_any_element()
    }

    #[allow(clippy::too_many_lines, reason = "the plan's and the question's cards")]
    pub(super) fn ask_card(
        &self,
        ask: &StoredAsk,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match ask {
            StoredAsk::Plan { steps, .. } => {
                let mut card = card_box(theme).child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr(cx, T::ReviewPlan)),
                );
                if let Some(editing) = &self.plan.editing {
                    card = card.child(Textarea::new(editing));
                } else {
                    for (i, step) in steps.iter().enumerate() {
                        let on = !self.plan.unticked.contains(&i);
                        card = card.child(
                            div()
                                .id(SharedString::from(format!("agent-plan-{i}")))
                                .flex()
                                .items_start()
                                .gap(px(6.))
                                .cursor_pointer()
                                .child(
                                    div()
                                        .flex_none()
                                        .mt(px(2.))
                                        .size(px(12.))
                                        .rounded(px(3.))
                                        .border_1()
                                        .border_color(theme.border_strong)
                                        .when(on, |d| d.bg(theme.accent))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(on, |d| {
                                            d.child(icon(SpectrumIcon::Check, 9., theme.bg_panel))
                                        }),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .when(!on, |d| {
                                            d.line_through().text_color(theme.text_tertiary)
                                        })
                                        .child(format!("{}. {step}", i + 1)),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !this.plan.unticked.remove(&i) {
                                        this.plan.unticked.insert(i);
                                    }
                                    cx.notify();
                                })),
                        );
                    }
                }
                let steps = steps.clone();
                let editing = self.plan.editing.is_some();
                card.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .child(
                            button(
                                "agent-plan-run",
                                tr(cx, T::ApproveAndRun),
                                Tone::Apply,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.approve_plan(false, cx))),
                        )
                        .child(
                            button(
                                "agent-plan-each",
                                tr(cx, T::ApproveEachFile),
                                Tone::Plain,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.approve_plan(true, cx))),
                        )
                        .when(!editing, |d| {
                            d.child(
                                button(
                                    "agent-plan-edit",
                                    tr(cx, T::EditAsText),
                                    Tone::Plain,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.edit_plan(&steps, window, cx);
                                    },
                                )),
                            )
                        })
                        .child(
                            button(
                                "agent-plan-more",
                                tr(cx, T::KeepPlanning),
                                Tone::Plain,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.plan_first = true;
                                    this.dismiss_ask(cx);
                                    this.focus_input(window, cx);
                                },
                            )),
                        ),
                )
                .into_any_element()
            }
            StoredAsk::Question {
                question, options, ..
            } => card_box(theme)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(question.clone()),
                )
                .child(div().flex().flex_wrap().gap(px(6.)).children(
                    options.iter().enumerate().map(|(i, o)| {
                        let answer = o.clone();
                        div()
                            .id(SharedString::from(format!("agent-choice-{i}")))
                            .px(px(9.))
                            .py(px(3.))
                            .rounded_full()
                            .border_1()
                            .border_color(theme.border)
                            .cursor_pointer()
                            .hover({
                                let h = theme.bg_hover;
                                move |s| s.bg(h)
                            })
                            .child(o.clone())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.answer_ask(&answer, window, cx);
                            }))
                    }),
                ))
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap(px(6.))
                        .child(div().flex_1().min_w_0().child(Textarea::new(&self.answer)))
                        .child(
                            button("agent-answer", tr(cx, T::Answer), Tone::Apply, theme).on_click(
                                cx.listener(|this, _, window, cx| {
                                    let text = this.answer.read(cx).value().to_string();
                                    this.answer_ask(&text, window, cx);
                                }),
                            ),
                        )
                        .child(
                            button("agent-dismiss", tr(cx, T::Cancel), Tone::Plain, theme)
                                .on_click(cx.listener(|this, _, _, cx| this.dismiss_ask(cx))),
                        ),
                )
                .into_any_element(),
            StoredAsk::Next { path, .. } => card_box(theme)
                .child(tr_fill(cx, T::NextFileReady, &[("path", path)]))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .child(
                            button("agent-next", tr(cx, T::GoOn), Tone::Apply, theme).on_click(
                                cx.listener(|this, _, window, cx| this.answer_ask("", window, cx)),
                            ),
                        )
                        .child(
                            button("agent-next-stop", tr(cx, T::StopHere), Tone::Plain, theme)
                                .on_click(cx.listener(|this, _, _, cx| this.dismiss_ask(cx))),
                        ),
                )
                .into_any_element(),
        }
    }
}
