//! The message box and what goes with it (AG3, AG8, AG10): the persona, `AGENTS.md` and skill chips, the
//! context chips, pictures, Plan, the effort menu and Send or Stop; the changes tray over it; the Local
//! agents tab's frame.

use gpui_kit::{Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px};
use spectrum_ai::{Effort, EffortLevel};
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme, ToolbarSlot};
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::input::Textarea;
use spectrum_ui::menu::{MenuButton, MenuItem};
use spectrum_ui::{IconLabel as _, IconName, PillButton, SpectrumIcon, icon, tip, tr, tr_fill};

use super::panel::{AgentPanel, effort_word};
use super::view::{Tone, button};
use crate::assistant::told;

/// A quiet chip: on (tinted) or off (hairline).
pub(super) fn chip(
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
                .active(move |s| s.bg(calm.active))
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
        let (label, added, removed) = super::tray::label(&self.tray, spectrum_ui::locale(cx));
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
                .child(
                    div()
                        .text_color(theme.green_text())
                        .child(format!("+{added}")),
                )
                .child(
                    div()
                        .text_color(theme.red_text())
                        .child(format!("−{removed}")),
                )
                .when(overlaps, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_color(theme.text_secondary)
                            .child(icon(IconName::TriangleAlert, 11., theme.amber))
                            .child(tr(cx, T::OverlapsEdits)),
                    )
                })
                .child(div().flex_1())
                .child(
                    button("agent-review", tr(cx, T::Review), Tone::Apply, theme)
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
                    .child(tr(cx, T::CompileLog))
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
                    .child(tr_fill(cx, T::OpenTodos, &[("n", &ctx.todos.len())]))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.chips.todos = !this.chips.todos;
                        cx.notify();
                    })),
            );
        }
        let (picture, remove_picture) = (tr(cx, T::Picture), tr(cx, T::RemovePicture));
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
                                .child(p.name.clone().unwrap_or_else(|| picture.into())),
                        )
                        .child(icon(IconName::Close, 10., theme.text_tertiary))
                        .icon_label(remove_picture)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if i < this.pictures.len() {
                                this.pictures.remove(i);
                            }
                            cx.notify();
                        }))
                }));
        let send = if running {
            PillButton::secondary("agent-send", tr(cx, T::Stop))
        } else {
            PillButton::primary("agent-send", tr(cx, T::Send))
        }
        .on_click(cx.listener(move |this, _, window, cx| {
            let typed = !this.input.read(cx).value().trim().is_empty();
            if running && !typed {
                this.stop(cx);
            } else {
                this.send_typed(window, cx);
            }
        }));
        let (word, slot) = effort_word(self.effort);
        let colours = [
            theme.eff_off,
            theme.eff_low,
            theme.eff_med,
            theme.eff_high,
            theme.eff_xhigh,
            theme.eff_max,
        ];
        let model_now = self.model_now().to_owned();
        let model_label = self
            .models
            .iter()
            .find(|(id, _)| *id == model_now)
            .map_or(model_now.clone(), |(_, label)| label.clone());
        let mut effort = MenuButton::new(
            "agent-effort",
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .max_w(px(220.))
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(spectrum_ui::dot(colours[slot.min(5)], 7.))
                .when(!model_label.is_empty(), |d| {
                    d.child(div().min_w_0().truncate().child(model_label))
                        .child(div().text_color(theme.text_tertiary).child("·"))
                })
                .child(div().flex_none().child(tr(cx, word)))
                .child(icon(SpectrumIcon::ChevronDown, 10., theme.text_tertiary)),
        )
        .label(tr(cx, T::ModelAndEffort))
        .max_height(420.);
        // the models, 1 to 9 choosing them while the menu is open (2.8's AgentTuning)
        if self.models.len() > 1 {
            effort = effort.heading(tr(cx, T::ModelHeading));
            for (i, (id, label)) in self.models.iter().enumerate() {
                let weak = cx.entity().downgrade();
                let id = id.clone();
                let mut item = MenuItem::new(label.clone()).checked(id == model_now);
                if let Some(key) =
                    char::from_digit(u32::try_from(i + 1).unwrap_or(0), 10).filter(|_| i < 9)
                {
                    item = item.key(key);
                }
                effort = effort.item(item.on_click(move |_, cx| {
                    let id = id.clone();
                    let _ = weak.update(cx, |this, cx| this.set_model_choice(id, cx));
                }));
            }
            effort = effort.separator();
        }
        effort = effort.heading(tr(cx, T::EffortHeading));
        let levels =
            std::iter::once(Effort::Default).chain(EffortLevel::ALL.into_iter().map(Effort::Level));
        for e in levels {
            let (word, slot) = effort_word(e);
            let weak = cx.entity().downgrade();
            effort = effort.item(
                MenuItem::new(tr(cx, word))
                    .swatch(colours[slot.min(5)])
                    .checked(e == self.effort)
                    .on_click(move |_, cx| {
                        let _ = weak.update(cx, |this, cx| this.set_effort(e, cx));
                    }),
            );
        }
        let effort = effort
            .separator()
            .item(
                MenuItem::new(tr(cx, T::ManageModels)).on_click(|window, cx| {
                    cx.set_global(crate::settings::OpenAt(
                        crate::settings::catalogue::Pane::Models,
                    ));
                    window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
                }),
            );
        let plan_on = self.plan_first;
        let pasting = cx.entity().downgrade();
        let input = Textarea::new(&self.input).on_paste(move |item, _, cx| {
            pasting
                .update(cx, |_, cx| Self::paste(item, cx))
                .unwrap_or(false)
        });
        div()
            .flex_none()
            .relative()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(self.queue_rows(theme, cx))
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
                    .child(div().flex_1().min_w_0().child(input))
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
                            .tooltip(tip(tr(cx, T::PlanTip)))
                            .child(icon(IconName::ListTodo, 11., calm.fg))
                            .child(tr(cx, T::Plan))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.plan_first = !this.plan_first;
                                cx.notify();
                            })),
                    )
                    .child(
                        chip("agent-pictures", false, theme)
                            .aria_button(tr(cx, T::AddPictures))
                            .tooltip(tip(tr(cx, T::AddPicturesTip)))
                            .child(icon(IconName::Image, 11., calm.fg))
                            .on_click(cx.listener(|_, _, window, cx| {
                                let picked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
                                    files: true,
                                    directories: false,
                                    multiple: true,
                                    prompt: Some(tr(cx, T::Add).into()),
                                });
                                cx.spawn_in(window, async move |this, cx| {
                                    if let Ok(Ok(Some(files))) = picked.await {
                                        let _ =
                                            this.update(cx, |_, cx| Self::add_pictures(files, cx));
                                    }
                                })
                                .detach();
                            })),
                    )
                    .child(div().flex_none().child(effort)),
            )
    }
}
