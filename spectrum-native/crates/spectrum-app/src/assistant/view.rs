//! How the Assistant panel looks: the calm card of Blueprint 5. A header with the lavender
//! Assistant mark, quick-action pills, the thread (the user's messages in tinted bubbles, answers as
//! Markdown) and the message box with the selection chip and Send/Stop.

use gpui_kit::base::ElementExt as _;
use gpui_kit::{
    AnyElement, ClickEvent, Context, FontWeight, HighlightStyle, IntoElement, ParentElement,
    Pixels, Render, SharedString, Styled, StyledText, Window, div, prelude::*, px,
};
use spectrum_ai::assistant::{Ask, LANGUAGES, QuickAction};
use spectrum_ai::{Effort, EffortLevel};
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme, ToolbarSlot};
use spectrum_ui::IconLabel as _;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::input::Textarea;
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{
    Icon, IconButton, IconName, PillButton, SpectrumIcon, fit_hint, icon, menu_button, panel, tr,
    tr_fill,
};

use super::{AssistantEvent, AssistantPanel, Entry, markdown};
use crate::tags::{Look, tag};

/// A quiet pill with a line icon and a label.
fn pill(
    id: impl Into<SharedString>,
    glyph: impl Into<Icon>,
    label: &'static str,
    theme: &SpectrumTheme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let calm = theme.toolbar(ToolbarSlot::Assistant);
    div()
        .id(gpui_kit::ElementId::Name(id.into()))
        .flex()
        .items_center()
        .gap(px(5.))
        .h(px(26.))
        .px(px(10.))
        .rounded_full()
        .border_1()
        .border_color(theme.border)
        .text_size(px(12.))
        .text_color(theme.text_secondary)
        .cursor_pointer()
        .hover(move |s| s.bg(calm.hover))
        .active(move |s| s.bg(calm.active))
        .child(icon(glyph, 13., calm.fg))
        .child(label)
}

/// Under this height the panel is short: the header, the actions, the review bar and the message box alone
/// take about 400.
const SHORT: Pixels = px(480.);

impl AssistantPanel {
    /// Blueprint 5's `.mk-toolbar`: the panel's tabs as `.tag` pills on the subtle bar, the effort and
    /// what the chat has cost on the right, then New chat and close.
    fn header(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let hover = theme.bg_hover;
        let lavender = theme.toolbar(ToolbarSlot::Assistant);
        let status = self.effort.map(|effort| {
            let effort = match effort {
                Effort::Default => T::EffortDefault,
                Effort::Fast => T::EffortFast,
                Effort::Level(level) => match level {
                    EffortLevel::None => T::EffortNone,
                    EffortLevel::Minimal => T::EffortMinimal,
                    EffortLevel::Low => T::EffortLow,
                    EffortLevel::Medium => T::EffortMed,
                    EffortLevel::High => T::EffortHigh,
                    EffortLevel::Xhigh => T::EffortXhigh,
                    EffortLevel::Max => T::EffortMax,
                },
            };
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(
                    div()
                        .flex_none()
                        .size(px(7.))
                        .rounded_full()
                        .bg(theme.green),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(crate::agent::view::effort_status(
                            tr(cx, effort),
                            self.spent,
                            cx,
                        )),
                )
        });
        div()
            .flex_none()
            .min_h(px(36.))
            .px(px(8.))
            .py(px(5.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .bg(theme.bg_subtle)
            .rounded_t(px(spectrum_ui::PANEL_CORNER))
            .border_b_1()
            .border_color(theme.border)
            .child(
                // in a narrow panel the effort, History, New chat and close go under the tabs, as the agent's do
                tag("assistant-tab", "", Look::Tint(lavender), theme)
                    .child(icon(SpectrumIcon::Assistant, 11., lavender.text))
                    .child(
                        div()
                            .debug_selector(|| "assistant-tab-label".into())
                            .child(tr(cx, T::Assistant)),
                    ),
            )
            .child(
                tag("references-tab", "", Look::Plain, theme)
                    .cursor_pointer()
                    .child(icon(SpectrumIcon::Cite, 11., theme.text_secondary))
                    .child(
                        div()
                            .debug_selector(|| "references-tab-label".into())
                            .child(tr(cx, T::ReferencesHelper)),
                    )
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AssistantEvent::ShowReferences))),
            )
            .child(
                div()
                    .ml_auto()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .children(status)
                    .child(self.history_menu(theme, cx))
                    .child(
                        IconButton::plain("assistant-new", IconName::SquarePen, theme)
                            .tooltip(tr(cx, T::NewChat))
                            .on_click(cx.listener(|this, _, _, cx| this.new_chat(cx))),
                    )
                    .child(
                        div()
                            .id("assistant-close")
                            .size(px(22.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .text_size(px(15.))
                            .text_color(theme.text_tertiary)
                            .hover(move |s| s.bg(hover))
                            .cursor_pointer()
                            .child("×")
                            .icon_label(tr(cx, T::Close))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(AssistantEvent::Close))),
                    ),
            )
    }

    fn actions(theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let quick = |id, glyph: IconName, label, action: QuickAction| {
            pill(id, glyph, tr(cx, label), theme).on_click(cx.listener(
                move |this, _: &ClickEvent, window, cx| this.quick(action.clone(), window, cx),
            ))
        };
        let this = cx.entity().downgrade();
        let translate = menu_button(
            "assistant-translate",
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(icon(
                    IconName::Languages,
                    13.,
                    theme.toolbar(ToolbarSlot::Assistant).fg,
                ))
                .child(tr(cx, T::Translate))
                .child(icon(SpectrumIcon::ChevronDown, 11., theme.text_tertiary)),
            move |menu, _, cx| {
                let project = this.upgrade().is_some_and(|p| p.read(cx).translate_project);
                let menu = LANGUAGES.iter().fold(menu, |menu, language| {
                    let this = this.clone();
                    menu.item(
                        PopupMenuItem::new(*language).on_click(move |_, window, cx| {
                            let action = QuickAction::Translate((*language).to_owned());
                            let _ = this.update(cx, |p, cx| p.quick(action, window, cx));
                        }),
                    )
                });
                let scope = |label: T, whole: bool| {
                    let this = this.clone();
                    PopupMenuItem::new(tr(cx, label))
                        .checked(project == whole)
                        .on_click(move |_, _, cx| {
                            let _ = this.update(cx, |p, cx| {
                                p.translate_project = whole;
                                cx.notify();
                            });
                        })
                };
                menu.separator()
                    .label(tr(cx, T::Scope))
                    .item(scope(T::ScopeSelection, false))
                    .item(scope(T::ScopeProject, true))
            },
        );
        div()
            .flex_none()
            .px(px(10.))
            .py(px(8.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(quick(
                "assistant-polish",
                IconName::Sparkles,
                T::Polish,
                QuickAction::Polish,
            ))
            .child(quick(
                "assistant-rewrite",
                IconName::PenLine,
                T::Rewrite,
                QuickAction::Rewrite,
            ))
            .child(quick(
                "assistant-restructure",
                IconName::ListTree,
                T::Restructure,
                QuickAction::Restructure,
            ))
            .child(translate)
            .child(
                pill(
                    "assistant-explain",
                    SpectrumIcon::Logs,
                    tr(cx, T::ExplainErrors),
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| this.send(Ask::ExplainLog, cx))),
            )
    }

    fn entry(&self, ix: usize, e: &Entry, theme: &SpectrumTheme, cx: &gpui_kit::App) -> AnyElement {
        if e.user {
            // Blueprint 5: the whole width, on the subtle surface, "You:" in bold, however long the
            // locale's words for it are
            let you = tr(cx, T::YouSaid)
                .split_once("{text}")
                .map_or(0, |(head, _)| head.trim_end().len());
            return div()
                .px(px(10.))
                .py(px(8.))
                .rounded(px(RADIUS_CONTROL))
                .bg(theme.bg_subtle)
                .text_size(px(13.))
                .child(
                    StyledText::new(tr_fill(cx, T::YouSaid, &[("text", &e.text)])).with_highlights(
                        [(
                            0..you,
                            HighlightStyle {
                                font_weight: Some(FontWeight::BOLD),
                                ..HighlightStyle::default()
                            },
                        )],
                    ),
                )
                .into_any_element();
        }
        let muted = |glyph: Icon, colour, text: SharedString| {
            div()
                .flex()
                .items_start()
                .gap(px(6.))
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(div().pt(px(2.)).child(icon(glyph, 13., colour)))
                .child(text)
        };
        if e.error {
            return muted(
                IconName::CircleAlert.into(),
                theme.red,
                e.text.clone().into(),
            )
            .into_any_element();
        }
        let maths = |tex: &str| self.maths_view(tex, theme);
        let copy = tr(cx, spectrum_ui::i18n::shell::Key::Copy);
        let done = self.running.as_ref().is_none_or(|r| r.entry != ix);
        let thinking = e.text.is_empty() && self.running.as_ref().is_some_and(|r| r.entry == ix);
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_size(px(13.))
            .children(markdown::render(
                &format!("m{ix}"),
                &e.blocks,
                theme,
                &maths,
                Some(copy),
            ))
            .when(thinking, |d| {
                d.child(muted(
                    SpectrumIcon::Spinner.into(),
                    theme.text_tertiary,
                    tr(cx, T::ThinkingNow).into(),
                ))
            })
            .when(e.preparing, |d| {
                d.child(muted(
                    SpectrumIcon::Spinner.into(),
                    theme.text_tertiary,
                    tr(cx, T::PreparingChanges).into(),
                ))
            })
            .when(e.cut, |d| {
                d.child(muted(
                    IconName::TriangleAlert.into(),
                    theme.amber,
                    tr(cx, T::CutOff).into(),
                ))
            })
            .when_some(e.note.clone(), |d, note| {
                d.child(muted(SpectrumIcon::Check.into(), theme.green, note.into()))
            })
            .when(done && !e.prose.trim().is_empty(), |d| {
                d.child(div().flex().child(markdown::copy_button(
                    format!("m{ix}-copy"),
                    e.prose.trim().to_owned(),
                    copy,
                    theme,
                )))
            })
            .into_any_element()
    }

    /// After an answer with changes: the chat can go on in the Spectrum agent (2.8's suggestion card).
    fn continue_card(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.chats.thread.id.clone();
        let offered = self
            .entries
            .last()
            .is_some_and(|e| !e.user && e.note.is_some());
        (offered && !id.is_empty() && self.running.is_none()).then(|| {
            pill(
                "assistant-continue",
                IconName::Send,
                tr(cx, T::ContinueInAgent),
                theme,
            )
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(AssistantEvent::ContinueInAgent(id.clone()));
            }))
            .into_any_element()
        })
    }

    fn fix_card(theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .p(px(10.))
            .rounded(px(12.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.red_soft)
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.))
            .child(icon(IconName::TriangleAlert, 14., theme.red))
            .child(div().flex_1().child(tr(cx, T::DoesNotBuild)))
            .child(
                pill(
                    "assistant-fix",
                    IconName::Wrench,
                    tr(cx, T::FixWithAi),
                    theme,
                )
                .bg(theme.bg_panel)
                .on_click(cx.listener(|this, _, _, cx| this.send(Ask::FixLog, cx))),
            )
    }

    fn composer(
        &self,
        short: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let running = self.running.is_some();
        let selection = (self.selection)(cx);
        let calm = theme.toolbar(ToolbarSlot::Assistant);
        let use_selection = self.use_selection;
        let hint = tr(cx, T::AssistantPlaceholder);
        // Blueprint 5's Send: a Calm Slate pill (Stop, quiet, while an answer comes)
        let send = if running {
            PillButton::secondary("assistant-send", tr(cx, T::Stop))
        } else {
            PillButton::primary("assistant-send", tr(cx, T::Send))
        }
        .on_click(cx.listener(move |this, _, window, cx| {
            if running {
                this.stop(cx);
            } else {
                this.send_typed(window, cx);
            }
        }));
        div()
            .flex_none()
            .relative()
            .p(px(8.))
            .border_t_1()
            .border_color(theme.border)
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(self.slash_menu(theme, cx))
            .when(!short, |d| d.child(self.told_chips(theme, cx)))
            .when_some(selection, |d, label| {
                d.child(
                    div()
                        .id("assistant-selection")
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .self_start()
                        .h(px(22.))
                        .px(px(8.))
                        .rounded_full()
                        .text_size(px(11.))
                        .cursor_pointer()
                        .when(use_selection, |d| d.bg(calm.active).text_color(theme.text))
                        .when(!use_selection, |d| {
                            d.border_1()
                                .border_color(theme.border)
                                .text_color(theme.text_tertiary)
                        })
                        .child(icon(
                            if use_selection {
                                SpectrumIcon::Check
                            } else {
                                SpectrumIcon::FileText
                            },
                            11.,
                            calm.fg,
                        ))
                        .child(label)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.use_selection = !this.use_selection;
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .on_prepaint(fit_hint(&self.input, hint))
                            .child(Textarea::new(&self.input).aria_label(hint)),
                    )
                    .child(
                        div()
                            .debug_selector(|| "assistant-send-button".into())
                            .child(send),
                    ),
            )
            .child(div().flex().child(self.model_menu(theme, cx)))
    }
}

impl Render for AssistantPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let empty = self.entries.is_empty().then(|| {
            div()
                .pt(px(12.))
                .text_size(px(12.))
                .text_color(theme.text_tertiary)
                .child(tr(cx, T::AssistantEmpty))
        });
        let entries: Vec<AnyElement> = self
            .entries
            .iter()
            .enumerate()
            .map(|(ix, e)| {
                let row = self.entry(ix, e, &theme, cx);
                if !(e.review && self.running.is_none()) {
                    return row;
                }
                // under the note of the answer whose edits wait in the editor
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(6.))
                    .child(row)
                    .child(
                        pill(
                            SharedString::from(format!("assistant-review-{ix}")),
                            SpectrumIcon::LayoutSplit,
                            tr(cx, T::ReviewSideBySide),
                            &theme,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(AssistantEvent::ReviewEdits(ix));
                        })),
                    )
                    .into_any_element()
            })
            .collect();
        // a short panel (a small window, or Tools open under it) scrolls the actions and the persona, AGENTS.md
        // and Memory chips with the thread, so the message box and Send stay in view
        let short = self.short;
        let this = cx.entity().downgrade();
        let latest = self
            .is_running()
            .then(|| crate::foot::latest(&self.scroll, tr(cx, T::Latest), &theme))
            .flatten();
        panel(&theme)
            .id("assistant")
            .debug_selector(|| "assistant-panel".into())
            .track_focus(&self.focus_handle)
            .key_context("Assistant")
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_prepaint(move |bounds, window, cx| {
                let now = bounds.size.height < SHORT;
                if now != short {
                    window.defer(cx, move |_, cx| {
                        let _ = this.update(cx, |p, cx| {
                            p.short = now;
                            cx.notify();
                        });
                    });
                }
            })
            .child(self.header(&theme, cx))
            .when(!short, |d| d.child(Self::actions(&theme, cx)))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("assistant-thread")
                            .debug_selector(|| "assistant-thread".into())
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .px(px(12.))
                            .pb(px(10.))
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .when(short, |d| d.child(Self::actions(&theme, cx)))
                            .children(empty)
                            .children(entries)
                            .children(self.continue_card(&theme, cx))
                            .when(self.fix_offer, |d| d.child(Self::fix_card(&theme, cx)))
                            .when(short, |d| d.child(self.told_chips(&theme, cx))),
                    )
                    .when(short, |d| d.child(crate::foot::fade(&self.scroll, &theme)))
                    .children(latest),
            )
            .children(self.review_bar(&theme, window, cx))
            .child(self.composer(short, &theme, cx))
    }
}
