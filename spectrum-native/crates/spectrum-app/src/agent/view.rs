//! How the agent workspace looks: Blueprint 5's card in the calm palette. The header's Spectrum Agent and
//! Local Agents tabs with the effort and cost on the right; the usage row; the start screen's tasks or the
//! transcript (messages, folded thoughts, tool cards, plans, questions, suggestions, Restore rows); the
//! changes tray; the message box with its chips, pictures, Plan and effort, and Send or Stop.

use gpui_kit::{
    AnyElement, App, Context, FontWeight, HighlightStyle, IntoElement, ParentElement, Render,
    SharedString, Styled, StyledText, Window, div, prelude::*, px,
};
use serde_json::Value;
use spectrum_theme::{RADIUS_CARD, RADIUS_CONTROL, SpectrumTheme, ToolbarSlot};
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{
    Icon, IconButton, IconName, SpectrumIcon, icon, icon_menu_button, panel, tip, tr, tr_fill,
};

use super::panel::{AgentPanel, AgentPanelEvent, Tab, effort_word};
use super::thread::{self};
use super::transcript::Item;
use crate::assistant::markdown;
use crate::tags::{Look, tag};

/// A start-screen task (2.8's `TASKS`): its skill is picked when the project has it on.
pub(super) struct StartTask {
    pub label: T,
    pub icon: SpectrumIcon,
    pub skill: &'static str,
    pub prompt: &'static str,
}

pub(super) const TASKS: [StartTask; 5] = [
    StartTask {
        label: T::TaskLiteratureSweep,
        icon: SpectrumIcon::Research,
        skill: "paper-lookup",
        prompt: "Search the literature on this project’s topic. List the most relevant papers with full references and a line on why each matters, and say which are already in the project’s bibliography.",
    },
    StartTask {
        label: T::TaskRelatedWork,
        icon: SpectrumIcon::FileText,
        skill: "spectrum-related-work",
        prompt: "Draft or improve the related work section. Group prior work by theme, cite only keys that exist in the project’s bibliography (propose entries for anything missing) and show where this project’s contribution fits.",
    },
    StartTask {
        label: T::TaskCitationAudit,
        icon: SpectrumIcon::Cite,
        skill: "citation-management",
        prompt: "Check every citation in the project: keys that are undefined, unused or duplicated, and entries with missing or wrong details such as DOIs, years and titles. Propose fixes to the bibliography.",
    },
    StartTask {
        label: T::TaskManuscriptReview,
        icon: SpectrumIcon::Review,
        skill: "peer-review",
        prompt: "Review this manuscript as a careful referee would. Summarise its contribution, then list major and minor concerns with the file and line of each. Don’t change any files.",
    },
    StartTask {
        label: T::TaskVerifyClaims,
        icon: SpectrumIcon::Check,
        skill: "spectrum-verify-claims",
        prompt: "Check the claims in the open file against the sources they cite. Run check_references on the keys first, read each source with read_source, and record every claim with record_claim, with the source’s own words for a rating that says what it says. Don’t rewrite the text.",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Apply,
    Reject,
    Plain,
}

/// Blueprint 5's small Accept / Reject: a tinted pill in the mono face; Plain is a hairline pill.
pub(super) fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    tone: Tone,
    theme: &SpectrumTheme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (hover, pressed) = (theme.bg_hover, theme.bg_selected);
    let base = div()
        .id(gpui_kit::ElementId::Name(id.into()))
        .flex_none()
        .h(px(22.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .text_size(px(11.))
        .cursor_pointer()
        .child(label.into());
    match tone {
        Tone::Apply => base
            .bg(theme.green_soft)
            .active(|s| s.opacity(0.7))
            .text_color(theme.green_text())
            .font_family(spectrum_theme::editor_font_family()),
        Tone::Reject => base
            .bg(theme.red_soft)
            .active(|s| s.opacity(0.7))
            .text_color(theme.red_text())
            .font_family(spectrum_theme::editor_font_family()),
        Tone::Plain => base
            .border_1()
            .border_color(theme.border)
            .text_color(theme.text_secondary)
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed)),
    }
}

pub(super) fn muted(
    glyph: impl Into<Icon>,
    colour: gpui_kit::Hsla,
    text: impl Into<SharedString>,
    theme: &SpectrumTheme,
) -> gpui_kit::Div {
    div()
        .flex()
        .items_start()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(theme.text_secondary)
        .child(div().flex_none().pt(px(2.)).child(icon(glyph, 13., colour)))
        .child(div().min_w_0().child(text.into()))
}

pub(super) fn card_box(theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .p(px(10.))
        .rounded(px(RADIUS_CARD))
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg_panel)
        .flex()
        .flex_col()
        .gap(px(8.))
        .text_size(px(12.))
}

fn todo_text(todo: &Value) -> String {
    todo.get("text")
        .and_then(Value::as_str)
        .map_or_else(|| todo.to_string(), str::to_owned)
}

/// "Effort: High • $0.12", or the effort alone while no answer came with its cost.
pub(crate) fn effort_status(effort: &str, spent: Option<f64>, cx: &App) -> String {
    match spent {
        Some(spent) => tr_fill(
            cx,
            T::EffortStatus,
            &[("effort", &effort), ("cost", &format!("{spent:.2}"))],
        ),
        None => tr_fill(cx, T::EffortOnly, &[("effort", &effort)]),
    }
}

impl AgentPanel {
    /// Add on a suggested to-do or line; once pressed, "Added".
    fn add_button(
        &self,
        id: String,
        text: String,
        add: fn(&mut Self, String, &mut Context<Self>),
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.added.contains(&text) {
            return muted(SpectrumIcon::Check, theme.green, tr(cx, T::Added), theme)
                .flex_none()
                .into_any_element();
        }
        button(id, tr(cx, T::Add), Tone::Plain, theme)
            .on_click(cx.listener(move |this, _, _, cx| add(this, text.clone(), cx)))
            .into_any_element()
    }

    #[allow(clippy::too_many_lines, reason = "the header's tabs, status and menus")]
    fn header(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let agent = theme.toolbar(ToolbarSlot::Agent);
        let tab = |id: &'static str, glyph: SpectrumIcon, label: T, on: bool, which: Tab| {
            tag(
                id,
                "",
                if on { Look::Tint(agent) } else { Look::Plain },
                theme,
            )
            .cursor_pointer()
            .child(icon(
                glyph,
                11.,
                if on { agent.text } else { theme.text_secondary },
            ))
            .child(tr(cx, label))
            .on_click(cx.listener(move |this, _, _, cx| this.set_tab(which, cx)))
        };
        let (word, slot) = effort_word(self.effort);
        let effort_colour = [
            theme.eff_off,
            theme.eff_low,
            theme.eff_med,
            theme.eff_high,
            theme.eff_xhigh,
            theme.eff_max,
        ][slot.min(5)];
        let spent: Option<f64> = self
            .thread
            .messages
            .iter()
            .filter_map(|m| m.meta.as_ref()?.usage?.cost)
            // none known isn't $0.00: the usage row under this has the estimate
            .reduce(|a, c| a + c);
        let status =
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(div().flex_none().size(px(7.)).rounded_full().bg(
                    if self.running.is_some() {
                        theme.amber
                    } else {
                        effort_colour
                    },
                ))
                .child(div().min_w_0().truncate().child(if self.running.is_some() {
                    tr(cx, T::Working).to_owned()
                } else {
                    effort_status(tr(cx, word), spent, cx)
                }));
        let weak = cx.entity().downgrade();
        let threads = self.threads.clone();
        let current = self.thread.id.clone();
        let (new_thread, edit_chat) = (tr(cx, T::NewThread), tr(cx, T::EditChatTitle));
        let history = icon_menu_button(
            "agent-threads",
            tr(cx, T::Threads),
            icon(IconName::Clock, 14., theme.text_secondary),
            move |menu, _, _| {
                let new = weak.clone();
                let mut menu =
                    menu.item(PopupMenuItem::new(new_thread).on_click(move |_, _, cx| {
                        let _ = new.update(cx, super::panel::AgentPanel::new_thread);
                    }));
                if !threads.is_empty() {
                    menu = menu.separator();
                }
                for t in threads.iter().take(30) {
                    let weak = weak.clone();
                    let id = t.id.clone();
                    let title = if t.edit_chat {
                        spectrum_ui::i18n::fill(edit_chat, &[("title", &t.title)])
                    } else {
                        t.title.clone()
                    };
                    menu = menu.item(PopupMenuItem::new(title).checked(t.id == current).on_click(
                        move |_, _, cx| {
                            let _ = weak.update(cx, |this, cx| this.open_thread(id.clone(), cx));
                        },
                    ));
                }
                menu
            },
        );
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
            .child(tab(
                "agent-tab-spectrum",
                SpectrumIcon::AgentSpectrum,
                T::SpectrumAgentTab,
                self.tab == Tab::Spectrum,
                Tab::Spectrum,
            ))
            .child(tab(
                "agent-tab-local",
                SpectrumIcon::Agent,
                T::LocalAgentsTab,
                self.tab == Tab::Local,
                Tab::Local,
            ))
            .child(
                // the status and the thread's controls go together, the status shortened first
                div()
                    .flex_1()
                    .flex_basis(px(170.))
                    .min_w(px(170.))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(4.))
                    .child(status)
                    .child(
                        div()
                            .id("agent-isolated")
                            .flex_none()
                            .tooltip(tip(tr(cx, T::ProposesChanges)))
                            .child(icon(IconName::Lock, 12., theme.text_tertiary)),
                    )
                    .child(div().flex_none().child(history))
                    .child(
                        IconButton::plain("agent-new", IconName::SquarePen, theme)
                            .tooltip(tr(cx, T::NewThread))
                            .on_click(cx.listener(|this, _, _, cx| this.new_thread(cx))),
                    )
                    .child(
                        IconButton::plain("agent-pdf", SpectrumIcon::LayoutPdf, theme)
                            .tooltip(tr(cx, T::BackToPdf))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(AgentPanelEvent::ShowPdf))),
                    ),
            )
    }

    /// The usage row (AG4): turns and time, tokens and cost, context; each chip's figures in its tooltip.
    fn usage_row(
        &self,
        theme: &SpectrumTheme,
        locale: spectrum_ui::Locale,
    ) -> Option<impl IntoElement + use<>> {
        let live =
            self.running
                .as_ref()
                .and_then(|r| r.live.usage)
                .map(|u| super::thread::StoredUsage {
                    input: u.input,
                    output: u.output,
                    cache_read: u.cache_read,
                    cache_write: u.cache_write,
                    context: u.context,
                    cost: u.cost,
                });
        // the turn running's model, else the thread's: a finished turn keeps its cost
        let model = self
            .running
            .as_ref()
            .map_or_else(|| self.model_now().to_owned(), |r| r.live.model.clone());
        let prices = self.prices.clone();
        let (own, currency) = self.own_prices.clone();
        let price = move |m: &str| {
            let dev = prices.as_ref().and_then(|p| p.price(m).copied());
            match super::usage::own_price(&own, currency, m) {
                Some((mut p, currency)) => {
                    p.context = dev.and_then(|d| d.context);
                    Some((p, currency))
                }
                None => dev.map(|p| (p, spectrum_core::settings::Currency::Usd)),
            }
        };
        let chips = super::usage::stats(&self.thread.messages, live, &model, &price, locale);
        if chips.is_empty() {
            return None;
        }
        Some(
            div()
                .flex_none()
                .px(px(10.))
                .py(px(4.))
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .border_b_1()
                .border_color(theme.border)
                .children(chips.into_iter().map(|c| {
                    let mut figures: Vec<String> =
                        c.rows.iter().map(|(k, v)| format!("{k}: {v}")).collect();
                    figures.extend(c.note.clone());
                    div()
                        .id(SharedString::from(format!("agent-usage-{}", c.key)))
                        .h(px(20.))
                        .px(px(7.))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .bg(theme.bg_subtle)
                        .text_size(px(10.5))
                        .whitespace_nowrap()
                        .text_color(theme.text_secondary)
                        .tooltip(tip(format!("{}\n{}", c.title, figures.join("\n"))))
                        .child(c.text.join(" · "))
                })),
        )
    }

    fn start_screen(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let name = self.context_now(cx).project_name;
        let calm = theme.toolbar(ToolbarSlot::Agent);
        div()
            // keeps its height in the scrolling thread: squeezed, its task cards were cut off at the foot
            // when a long message grew the box (860 × 520)
            .flex_shrink_0()
            .pt(px(16.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr(cx, T::StartHeading)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.text_tertiary)
                    .child(tr_fill(cx, T::WorkingOn, &[("name", &name)])),
            )
            .child(
                div()
                    .pt(px(10.))
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(6.))
                    .children(TASKS.iter().enumerate().map(|(ix, t)| {
                        div()
                            .id(SharedString::from(format!("agent-task-{ix}")))
                            .h(px(28.))
                            .px(px(11.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .rounded_full()
                            .border_1()
                            .border_color(theme.border)
                            .text_size(px(12.))
                            .text_color(theme.text_secondary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(calm.hover))
                            .child(icon(t.icon, 13., calm.fg))
                            .child(tr(cx, t.label))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.start_task(ix, window, cx);
                            }))
                    })),
            )
    }

    #[allow(clippy::too_many_lines, reason = "every kind of item")]
    pub(super) fn item(
        &self,
        ix: usize,
        item: &Item,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        Some(match item {
            Item::User { text, pictures } => {
                // "You:" in bold, however long the locale's words for it are
                let template = tr(cx, T::YouSaid);
                let you = template
                    .split_once("{text}")
                    .map_or(0, |(head, _)| head.trim_end().len());
                let you_said = tr_fill(cx, T::YouSaid, &[("text", text)]);
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(RADIUS_CONTROL))
                    .bg(theme.bg_subtle)
                    .text_size(px(13.))
                    .child(StyledText::new(you_said.clone()).with_highlights([(
                        0..you,
                        HighlightStyle {
                            font_weight: Some(FontWeight::BOLD),
                            ..HighlightStyle::default()
                        },
                    )]))
                    .when(!pictures.is_empty(), |d| {
                        d.child(
                            div()
                                .pt(px(4.))
                                .text_size(px(11.))
                                .text_color(theme.text_tertiary)
                                .child(if pictures.len() == 1 {
                                    tr(cx, T::OnePicture).to_owned()
                                } else {
                                    tr_fill(cx, T::Pictures, &[("n", &pictures.len())])
                                }),
                        )
                    })
                    .into_any_element()
            }
            Item::Assistant(text) => {
                let blocks = markdown::parsed(text);
                let copy = tr(cx, spectrum_ui::i18n::shell::Key::Copy);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .children(markdown::render(
                        &format!("agent-m{ix}"),
                        &blocks,
                        theme,
                        &|_| markdown::MathsView::Source,
                        Some(copy),
                    ))
                    .child(div().flex().child(markdown::copy_button(
                        format!("agent-m{ix}-copy"),
                        text.trim().to_owned(),
                        copy,
                        theme,
                    )))
                    .into_any_element()
            }
            Item::Thought(text) => {
                let open = self.open_thoughts.contains(&ix);
                div()
                    .id(SharedString::from(format!("agent-thought-{ix}")))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(muted(
                        if open {
                            SpectrumIcon::ChevronDown
                        } else {
                            SpectrumIcon::ChevronRight
                        },
                        theme.text_tertiary,
                        tr(cx, T::Thinking),
                        theme,
                    ))
                    .when(open, |d| {
                        d.child(
                            div()
                                .pl(px(19.))
                                .text_size(px(12.))
                                .text_color(theme.text_tertiary)
                                .child(text.clone()),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.open_thoughts.remove(&ix) {
                            this.open_thoughts.insert(ix);
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            }
            Item::Tool(card) => self.tool_card(ix, card, theme, cx),
            Item::Todo(todo) => {
                let text = todo_text(todo);
                let add = text.clone();
                card_box(theme)
                    .flex_row()
                    .items_center()
                    .child(icon(
                        SpectrumIcon::Todo,
                        13.,
                        theme.toolbar(ToolbarSlot::Agent).fg,
                    ))
                    .child(div().flex_1().min_w_0().child(tr_fill(
                        cx,
                        T::SuggestedTodo,
                        &[("text", &text)],
                    )))
                    .child(self.add_button(
                        format!("agent-todo-{ix}"),
                        add,
                        |this, add, cx| this.add_todos(vec![add], cx),
                        theme,
                        cx,
                    ))
                    .into_any_element()
            }
            Item::Instruction(line) => {
                let add = line.clone();
                card_box(theme)
                    .flex_row()
                    .items_center()
                    .child(icon(
                        SpectrumIcon::Personas,
                        13.,
                        theme.toolbar(ToolbarSlot::Agent).fg,
                    ))
                    .child(div().flex_1().min_w_0().child(tr_fill(
                        cx,
                        T::RememberLine,
                        &[("line", line)],
                    )))
                    .child(self.add_button(
                        format!("agent-remember-{ix}"),
                        add,
                        Self::remember,
                        theme,
                        cx,
                    ))
                    .into_any_element()
            }
            Item::Plan(_) | Item::Question(_) => return None,
            Item::Notice { text, error } => muted(
                if *error {
                    IconName::CircleAlert
                } else {
                    IconName::Info
                },
                if *error {
                    theme.red
                } else {
                    theme.text_tertiary
                },
                text.clone(),
                theme,
            )
            .into_any_element(),
            Item::Checkpoint(mark) => {
                let id = mark.id;
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(theme.text_secondary)
                    .child(icon(SpectrumIcon::Checkpoint, 13., theme.text_tertiary))
                    .child(div().flex_1().min_w_0().truncate().child(tr_fill(
                        cx,
                        T::CheckpointRow,
                        &[("number", &mark.number), ("label", &mark.label)],
                    )))
                    .child(
                        button(
                            format!("agent-restore-{ix}"),
                            tr(cx, T::Restore),
                            Tone::Plain,
                            theme,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(AgentPanelEvent::Restore(id));
                        })),
                    )
                    .into_any_element()
            }
        })
    }

    fn transcript(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut items =
            super::transcript::thread_items(&self.thread.messages, spectrum_ui::locale(cx));
        if let Some(running) = &self.running {
            items.extend(running.live.items.iter().cloned());
        }
        let mut out: Vec<AnyElement> = items
            .iter()
            .enumerate()
            .filter_map(|(ix, item)| self.item(ix, item, theme, cx))
            .collect();
        if let Some(running) = &self.running {
            let line = if running.stopping {
                tr(cx, T::Stopping).to_owned()
            } else if running.live.waiting.is_empty() {
                tr(cx, T::Working).to_owned()
            } else {
                running.live.waiting.clone()
            };
            out.push(
                muted(SpectrumIcon::Spinner, theme.text_tertiary, line, theme).into_any_element(),
            );
            return out;
        }
        if let Some(ask) = thread::waiting_ask(&self.thread.messages) {
            out.push(self.ask_card(&ask, theme, cx));
        }
        let last = self
            .thread
            .messages
            .last()
            .filter(|m| !m.user())
            .map(super::thread::ChatMessage::meta);
        if let Some(resume) = last.as_ref().and_then(|m| m.resume.clone()) {
            out.push(
                card_box(theme)
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(tr(cx, thread::resume_hint(&resume))),
                    )
                    .child(
                        button("agent-continue", tr(cx, T::Continue), Tone::Apply, theme)
                            .on_click(cx.listener(|this, _, _, cx| this.continue_run(cx))),
                    )
                    .into_any_element(),
            );
        }
        let (plan, open, _) = thread::plan_of(&self.thread.messages);
        if open {
            out.push(
                card_box(theme)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr(cx, T::Plan)),
                    )
                    .children(plan.iter().map(|p| {
                        let done = p.status == "completed";
                        muted(
                            if done {
                                SpectrumIcon::Check
                            } else {
                                SpectrumIcon::ChevronRight
                            },
                            if done {
                                theme.green
                            } else {
                                theme.text_tertiary
                            },
                            p.content.clone(),
                            theme,
                        )
                    }))
                    .child(
                        div().child(
                            button(
                                "agent-plan-todos",
                                tr(cx, T::PlanToTodos),
                                Tone::Plain,
                                theme,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.plan_to_todos(cx))),
                        ),
                    )
                    .into_any_element(),
            );
        }
        if self.fix_offer {
            out.push(
                div()
                    .p(px(10.))
                    .rounded(px(RADIUS_CARD))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.red_soft)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .child(icon(IconName::TriangleAlert, 14., theme.red))
                    .child(div().flex_1().min_w(px(120.)).child(tr(cx, T::BuildBroken)))
                    .child(
                        button("agent-fix", tr(cx, T::FixWithAi), Tone::Plain, theme)
                            .bg(theme.bg_panel)
                            .on_click(cx.listener(|this, _, _, cx| this.fix_with_ai(cx))),
                    )
                    .into_any_element(),
            );
        }
        out
    }
}

impl Render for AgentPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let local = self.tab == Tab::Local;
        let body: AnyElement = if local {
            self.local_body(&theme, window, cx)
        } else if let Some(review) = self.review_view(&theme, cx) {
            div().flex_1().min_h_0().child(review).into_any_element()
        } else {
            let start = (self.thread.messages.is_empty() && self.running.is_none())
                .then(|| self.start_screen(&theme, cx));
            let items = self.transcript(&theme, cx);
            let latest = self
                .running
                .as_ref()
                .and_then(|_| crate::foot::latest(&self.scroll, tr(cx, T::Latest), &theme));
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("agent-thread")
                        .debug_selector(|| "agent-thread".into())
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .px(px(12.))
                        .py(px(10.))
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .children(start)
                        .children(items),
                )
                .children(latest)
                .into_any_element()
        };
        let usage = (!local)
            .then(|| self.usage_row(&theme, spectrum_ui::locale(cx)))
            .flatten();
        let tray = (!local && self.review.is_none())
            .then(|| self.tray_bar(&theme, cx))
            .flatten();
        let composer = if local {
            Some(self.local_composer(&theme, cx))
        } else {
            (self.review.is_none()).then(|| self.composer(&theme, cx).into_any_element())
        };
        panel(&theme)
            .id("agent")
            .track_focus(&gpui_kit::Focusable::focus_handle(self, cx))
            .key_context("Agent")
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_key_down(cx.listener(super::panel::AgentPanel::review_key))
            .on_drop(cx.listener(|_, paths: &gpui_kit::ExternalPaths, _, cx| {
                Self::add_pictures(paths.paths().to_vec(), cx);
            }))
            .child(self.header(&theme, cx))
            .children(usage)
            .child(body)
            .children(tray)
            .children(composer)
    }
}
