//! The message box and what goes with it (AG3, AG8, AG10): the persona, `AGENTS.md` and skill chips, the
//! context chips, pictures, Plan, the effort menu and Send or Stop; the changes tray over it; the Local
//! agents tab's frame.

use gpui_kit::{
    Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px,
};
use spectrum_ai::{Effort, EffortLevel};
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::Textarea;
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{IconName, PillButton, SpectrumIcon, icon, menu_button, tip};

use super::panel::{AgentPanel, effort_word};
use super::view::{Tone, button};
use crate::assistant::told;

/// A quiet chip: on (tinted) or off (hairline).
fn chip(
    id: impl Into<SharedString>,
    on: bool,
    theme: &SpectrumTheme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let calm = theme.toolbar(ToolbarSlot::Agent);
    div()
        .id(gpui_kit::ElementId::Name(id.into()))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .h(px(22.))
        .px(px(8.))
        .max_w(px(220.))
        .rounded_full()
        .text_size(px(11.))
        .cursor_pointer()
        .when(on, |d| d.bg(calm.active).text_color(theme.text))
        .when(!on, |d| {
            d.border_1()
                .border_color(theme.border)
                .text_color(theme.text_tertiary)
                .hover(move |s| s.bg(calm.hover))
        })
}

impl AgentPanel {
    /// The changes tray: "3 files, +12 −4" and Review (AG21).
    pub(super) fn tray_bar(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if self.tray.is_empty() {
            return None;
        }
        let (label, added, removed) = super::tray::label(&self.tray);
        let overlaps = self.tray.iter().any(super::tray::TrayChange::overlaps);
        Some(
            div()
                .flex_none()
                .mx(px(8.))
                .mt(px(6.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(RADIUS_CONTROL))
                .bg(theme.bg_subtle)
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .child(icon(
                    IconName::FileDiff,
                    13.,
                    theme.toolbar(ToolbarSlot::Agent).fg,
                ))
                .child(div().child(label))
                .child(div().text_color(theme.green).child(format!("+{added}")))
                .child(div().text_color(theme.red).child(format!("−{removed}")))
                .when(overlaps, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_color(theme.text_secondary)
                            .child(icon(IconName::TriangleAlert, 11., theme.amber))
                            .child("overlaps your edits"),
                    )
                })
                .child(div().flex_1())
                .child(
                    button("agent-review", "Review", Tone::Apply, theme)
                        .on_click(cx.listener(|this, _, window, cx| this.open_review(window, cx))),
                ),
        )
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the message box and everything that goes with it"
    )]
    pub(super) fn composer(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let running = self.running.is_some();
        let ctx = self.context_now(cx);
        let first = !self
            .thread
            .messages
            .iter()
            .any(super::thread::ChatMessage::user);
        let calm = theme.toolbar(ToolbarSlot::Agent);
        let chips = self.chips;
        let mut context = div().flex().flex_wrap().gap(px(4.));
        if let Some(path) = &ctx.active_path {
            context = context.child(
                chip("agent-chip-file", chips.file, theme)
                    .child(icon(SpectrumIcon::FileText, 11., calm.fg))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(path.rsplit('/').next().unwrap_or(path).to_owned()),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.chips.file = !this.chips.file;
                        cx.notify();
                    })),
            );
        }
        if let Some((_, label)) = &ctx.selection {
            context = context.child(
                chip("agent-chip-selection", chips.selection, theme)
                    .child(icon(SpectrumIcon::Editor, 11., calm.fg))
                    .child(div().min_w_0().truncate().child(label.clone()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.chips.selection = !this.chips.selection;
                        cx.notify();
                    })),
            );
        }
        if !ctx.compile_log.is_empty() {
            context = context.child(
                chip("agent-chip-log", chips.log, theme)
                    .child(icon(SpectrumIcon::Logs, 11., calm.fg))
                    .child("Compile log")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.chips.log = !this.chips.log;
                        cx.notify();
                    })),
            );
        }
        if first && !ctx.todos.is_empty() {
            context = context.child(
                chip("agent-chip-todos", chips.todos, theme)
                    .child(icon(SpectrumIcon::Todo, 11., calm.fg))
                    .child(format!("{} open to-dos", ctx.todos.len()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.chips.todos = !this.chips.todos;
                        cx.notify();
                    })),
            );
        }
        let pictures =
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.))
                .children(self.pictures.iter().enumerate().map(|(i, p)| {
                    chip(format!("agent-picture-{i}"), true, theme)
                        .child(icon(IconName::Image, 11., calm.fg))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .child(p.name.clone().unwrap_or_else(|| "Picture".into())),
                        )
                        .child(icon(IconName::Close, 10., theme.text_tertiary))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if i < this.pictures.len() {
                                this.pictures.remove(i);
                            }
                            cx.notify();
                        }))
                }));
        let send = if running {
            PillButton::secondary("agent-send", "Stop")
        } else {
            PillButton::primary("agent-send", "Send")
        }
        .on_click(cx.listener(move |this, _, window, cx| {
            let typed = !this.input.read(cx).value().trim().is_empty();
            if running && !typed {
                this.stop(cx);
            } else {
                this.send_typed(window, cx);
            }
        }));
        let weak = cx.entity().downgrade();
        let (word, slot) = effort_word(self.effort);
        let effort_colour = [
            theme.eff_off,
            theme.eff_low,
            theme.eff_med,
            theme.eff_high,
            theme.eff_xhigh,
            theme.eff_max,
        ][slot.min(5)];
        let effort = menu_button(
            "agent-effort",
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(spectrum_ui::dot(effort_colour, 7.))
                .child(word)
                .child(icon(SpectrumIcon::ChevronDown, 10., theme.text_tertiary)),
            move |menu, _, cx| {
                let theme = cx.global::<SpectrumTheme>().clone();
                let colours = [
                    theme.eff_off,
                    theme.eff_low,
                    theme.eff_med,
                    theme.eff_high,
                    theme.eff_xhigh,
                    theme.eff_max,
                ];
                let mut menu = menu;
                let levels = std::iter::once(Effort::Default)
                    .chain(EffortLevel::ALL.into_iter().map(Effort::Level));
                for e in levels {
                    let (word, slot) = effort_word(e);
                    let weak = weak.clone();
                    let colour = colours[slot.min(5)];
                    menu = menu.item(
                        PopupMenuItem::element(move |_, _| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(spectrum_ui::dot(colour, 7.))
                                .child(word)
                        })
                        .on_click(move |_, _, cx| {
                            let _ = weak.update(cx, |this, cx| this.set_effort(e, cx));
                        }),
                    );
                }
                menu.separator()
                    .item(
                        PopupMenuItem::new("Manage models…").on_click(|_, window, cx| {
                            cx.set_global(crate::settings::OpenAt(
                                crate::settings::catalogue::Pane::Models,
                            ));
                            window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
                        }),
                    )
            },
        );
        let plan_on = self.plan_first;
        div()
            .flex_none()
            .relative()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(told::slash_menu(self, theme, cx))
            .child(told::chips(self, theme, cx))
            .child(context)
            .when(!self.pictures.is_empty(), |d| d.child(pictures))
            // Send beside the box, as in Blueprint 5
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(6.))
                    .child(div().flex_1().min_w_0().child(Textarea::new(&self.input)))
                    .child(send),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        chip("agent-plan-switch", plan_on, theme)
                            .tooltip(tip("Plan before editing: the agent reads, then asks you to approve a plan"))
                            .child(icon(IconName::ListTodo, 11., calm.fg))
                            .child("Plan")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.plan_first = !this.plan_first;
                                cx.notify();
                            })),
                    )
                    .child(
                        chip("agent-pictures", false, theme)
                            .tooltip(tip("Add pictures (up to 4), or drop them here"))
                            .child(icon(IconName::Image, 11., calm.fg))
                            .on_click(cx.listener(|_, _, window, cx| {
                                let picked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
                                    files: true,
                                    directories: false,
                                    multiple: true,
                                    prompt: Some("Add".into()),
                                });
                                cx.spawn_in(window, async move |this, cx| {
                                    if let Ok(Ok(Some(files))) = picked.await {
                                        let _ = this.update(cx, |_, cx| Self::add_pictures(files, cx));
                                    }
                                })
                                .detach();
                            })),
                    )
                    .child(div().flex_none().child(effort)),
            )
    }

    pub(super) fn local_frame(theme: &SpectrumTheme) -> impl IntoElement {
        div()
            .flex_1()
            .min_h_0()
            .p(px(20.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .child(icon(SpectrumIcon::Agent, 28., theme.text_tertiary))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_secondary)
                    .child("Local agents aren’t in this build yet"),
            )
            .child(
                div()
                    .max_w(px(320.))
                    .text_size(px(12.))
                    .text_color(theme.text_tertiary)
                    .text_center()
                    .child("Claude Code, Codex, Gemini CLI and the other agents on this computer will work here, in an isolated copy of the project."),
            )
    }
}
