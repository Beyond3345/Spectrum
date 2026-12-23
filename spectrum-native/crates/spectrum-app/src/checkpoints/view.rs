//! The Versions tab's look, in Blueprint 7's rows: a top bar with the label field and Save checkpoint, the
//! checkpoints under their days on the subtle card of Tools › GitHub, and the clean-up menu at the foot.

use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div, prelude::*, px,
};
use spectrum_i18n::research::Key as K;
use spectrum_theme::{SpectrumTheme, ToolbarSlot, ToolsTab, editor_font_family};
use spectrum_ui::input::Input;
use spectrum_ui::menu::{MenuButton, MenuItem};
use spectrum_ui::{PillButton, SpectrumIcon, field_box, icon, locale, more_dots, tr, tr_fill};

use super::{
    AGES, CheckpointsPanel, CompareKind, by_day, reason_label, summary_counts, summary_title,
};
use crate::tags::{Look, badge, hue, tag};
use spectrum_git::history::Checkpoint;

fn small(text: impl Into<SharedString>, colour: gpui_kit::Hsla) -> gpui_kit::Div {
    div()
        .px(px(4.))
        .text_size(px(11.))
        .line_height(px(15.))
        .text_color(colour)
        .child(text.into())
}

/// "+12 −3" in the plan's mono, green and red with their signs (never colour alone).
pub(super) fn counts(added: u64, removed: u64, theme: &SpectrumTheme) -> impl IntoElement + use<> {
    div()
        .flex_none()
        .flex()
        .gap(px(4.))
        .font_family(editor_font_family())
        .text_size(px(11.))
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
}

/// A line of the tab.
enum Row {
    Help,
    Error(String),
    Reading,
    Nothing,
    Day(String),
    /// A checkpoint, by its place in the list.
    Card(usize),
    /// How many there are, and the clean-up menu.
    Foot,
}

impl CheckpointsPanel {
    fn row(&self, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let list = self.list.as_deref().unwrap_or_default();
        match row {
            Row::Help => small(tr(cx, K::CheckpointHelp), theme.text_tertiary).into_any_element(),
            Row::Error(error) => small(error.clone(), theme.red_text())
                .py(px(4.))
                .into_any_element(),
            Row::Reading => div()
                .px(px(4.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icon(SpectrumIcon::Spinner, 12., theme.text_tertiary))
                .child(small(tr(cx, K::CheckpointReading), theme.text_tertiary))
                .into_any_element(),
            Row::Nothing => small(tr(cx, K::CheckpointNone), theme.text_secondary)
                .py(px(4.))
                .into_any_element(),
            Row::Day(day) => small(day.clone(), theme.text_tertiary)
                .pt(px(2.))
                .font_weight(FontWeight::SEMIBOLD)
                .into_any_element(),
            Row::Card(ix) => match list.get(*ix) {
                Some(c) => self.card(c, &theme, cx),
                None => div().into_any_element(),
            },
            Row::Foot => div()
                .px(px(4.))
                .pt(px(2.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .child(small(
                    match list.len() {
                        1 => tr(cx, K::CheckpointCountOne).to_owned(),
                        n => tr_fill(cx, K::CheckpointCountMany, &[("n", &n)]),
                    },
                    theme.text_tertiary,
                ))
                .child(Self::cleanup(&theme, cx))
                .into_any_element(),
        }
    }

    fn top_bar(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .px(px(8.))
            .pt(px(6.))
            .pb(px(2.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text)
                    .whitespace_nowrap()
                    .child(tr(cx, K::Checkpoints)),
            )
            .child(
                field_box(theme, 0.)
                    .flex_1()
                    .min_w(px(120.))
                    .max_w(px(360.))
                    .child(Input::new(&self.label).appearance(false)),
            )
            .child(
                PillButton::primary(
                    "checkpoint-save",
                    tr(
                        cx,
                        if self.busy {
                            K::CheckpointSaving
                        } else {
                            K::CheckpointSave
                        },
                    ),
                )
                .icon(SpectrumIcon::Checkpoint)
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
            )
    }

    fn menu(c: &Checkpoint, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let id = c.id;
        let me = cx.entity().downgrade();
        let act = |f: fn(&mut Self, u64, &mut Window, &mut Context<Self>)| {
            let me = me.clone();
            move |window: &mut Window, cx: &mut gpui_kit::App| {
                let _ = me.update(cx, |this, cx| f(this, id, window, cx));
            }
        };
        MenuButton::new(
            SharedString::from(format!("checkpoint-menu-{id}")),
            div()
                .px(px(4.))
                .py(px(4.))
                .child(more_dots(theme.text_tertiary)),
        )
        .label(tr(cx, K::CheckpointActions))
        .item(
            MenuItem::new(tr(cx, K::CheckpointCompareCurrent)).on_click(act(|t, id, _, cx| {
                t.show_diff(CompareKind::Current, id, cx);
            })),
        )
        .item(
            MenuItem::new(tr(cx, K::CheckpointWhatChanged)).on_click(act(|t, id, _, cx| {
                t.show_diff(CompareKind::Changes, id, cx);
            })),
        )
        .separator()
        .item(MenuItem::new(tr(cx, K::CheckpointRestoreThis)).on_click(act(Self::restore)))
        .item(MenuItem::new(tr(cx, K::CheckpointRename)).on_click(act(Self::begin_rename)))
        .item(
            MenuItem::new(tr(cx, K::CheckpointDeleteMenu))
                .destructive()
                .on_click(act(Self::delete)),
        )
        .into_any_element()
    }

    fn card(&self, c: &Checkpoint, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let calm = theme.tools_tab(ToolsTab::Versions);
        let (added, removed) = summary_counts(c);
        let summary = summary_title(c, locale(cx));
        let renaming = self
            .renaming
            .as_ref()
            .filter(|r| r.id == c.id)
            .map(|r| r.input.clone());
        let title = match renaming {
            Some(input) => field_box(theme, 0.)
                .flex_1()
                .min_w_0()
                .h(px(24.))
                .child(Input::new(&input).appearance(false))
                .into_any_element(),
            None => div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(if c.label.is_empty() {
                    summary.clone()
                } else {
                    c.label.clone()
                })
                .into_any_element(),
        };
        let when = crate::home::time_ago(&c.created_at, std::time::SystemTime::now());
        div()
            .id(SharedString::from(format!("checkpoint-{}", c.id)))
            .px(px(9.))
            .py(px(5.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .rounded(px(8.))
            .bg(theme.bg_subtle)
            .text_size(px(11.5))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(badge(format!("#{}", c.number), calm))
                    .child(title)
                    .child(Self::menu(c, theme, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(8.))
                    .gap_y(px(2.))
                    .text_color(theme.text_secondary)
                    .when(!c.label.is_empty(), |d| {
                        d.child(div().min_w_0().truncate().child(summary))
                    })
                    .child(div().flex_none().child(when))
                    .child(counts(added, removed, theme))
                    .children(
                        reason_label(c.reason)
                            .map(|label| badge(tr(cx, label), hue(theme, ToolbarSlot::Grammar))),
                    ),
            )
            .into_any_element()
    }

    fn cleanup(theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        let items: Vec<_> = AGES
            .iter()
            .map(|&(days, item, question, none_older)| {
                let me = me.clone();
                MenuItem::new(tr(cx, item))
                    .on_click(move |window, cx| {
                        let _ = me.update(cx, |this, cx| {
                            this.delete_older(days, question, none_older, window, cx);
                        });
                    })
                    .into()
            })
            .collect();
        let cleanup = tr(cx, K::CheckpointCleanup);
        MenuButton::new(
            "checkpoints-cleanup",
            tag("checkpoints-cleanup-tag", "", Look::Plain, theme)
                .child(icon(SpectrumIcon::Trash, 11., theme.text_secondary))
                .child(cleanup),
        )
        .label(cleanup)
        .items(items)
        .into_any_element()
    }
}

impl Render for CheckpointsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let mut rows = vec![Row::Help];
        rows.extend(self.error.clone().map(Row::Error));
        match &self.list {
            None if self.error.is_none() => rows.push(Row::Reading),
            Some(list) if list.is_empty() => rows.push(Row::Nothing),
            _ => {}
        }
        let list = self.list.as_deref().unwrap_or_default();
        let mut ix = 0;
        for (day, group) in by_day(list, locale(cx)) {
            rows.push(Row::Day(day));
            rows.extend((ix..ix + group.len()).map(Row::Card));
            ix += group.len();
        }
        if !list.is_empty() {
            rows.push(Row::Foot);
        }
        if rows.len() != self.rows.item_count() {
            let top = self.rows.logical_scroll_top();
            self.rows.reset(rows.len());
            self.rows.scroll_to(top);
        }
        let draw = cx.processor(move |this, ix: usize, _, cx| match rows.get(ix) {
            Some(row) => div()
                .px(px(8.))
                .pb(px(5.))
                .child(this.row(row, cx))
                .into_any_element(),
            None => div().into_any_element(),
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus_handle)
            .key_context("CheckpointsTab")
            .on_key_down(cx.listener(|this, e: &gpui_kit::KeyDownEvent, window, cx| {
                if e.keystroke.key == "escape" && this.renaming.is_some() {
                    this.finish_rename(false, window, cx);
                }
            }))
            .child(self.top_bar(&theme, cx))
            .child(
                div()
                    .id("checkpoint-rows")
                    .flex_1()
                    .min_h_0()
                    .pt(px(4.))
                    .pb(px(3.))
                    .flex()
                    .flex_col()
                    .child(gpui_kit::list(self.rows.clone(), draw).flex_1().min_h_0()),
            )
    }
}
