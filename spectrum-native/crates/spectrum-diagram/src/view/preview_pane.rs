//! The compiled preview under the canvas (Blueprint 9's "Compiled Preview … Show the log ▾" bar,
//! and 2.8's `Preview.tsx` under it): the PDF's page fitted to the pane, or why it didn't compile
//! with each error's line a button into the code. The last good picture stays while a new compile
//! runs. The bar folds the pane away.

use super::widgets::tag_button;
use super::{ComposerView, Editor};
use crate::format::DiagramLanguage;
use crate::preview::PreviewStatus;
use crate::session::Tab;
use gpui_kit::{
    AnyElement, Context, FontWeight, ImageSource, IntoElement, ObjectFit, ParentElement, Styled,
    StyledImage, div, img, prelude::*, px,
};
use spectrum_editor::{Selection, SelectionSet};
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::{IconName, SpectrumIcon, icon};

const PANE_HEIGHT: f32 = 190.;

impl ComposerView {
    /// A click on an error's line: the Code tab, with that line selected.
    fn jump_to(&mut self, line: usize, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        self.set_tab(Tab::Code, window, cx);
        let Some(editor) = self.editor() else {
            return;
        };
        let (document, view) = (editor.code.clone(), editor.code_view.clone());
        let buffer = document.read(cx).buffer().clone();
        let line = line.clamp(1, buffer.len_lines().max(1)) - 1;
        let range = buffer.line_range(line);
        view.update(cx, |v, cx| {
            let line = Selection::new(range.start, range.end);
            v.set_selections(SelectionSet::new(vec![line], 0), cx);
        });
    }

    /// The bar: the fold, the title, how the compile stands and Show the log.
    fn preview_bar(
        editor: &Editor,
        stale: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let preview = &editor.preview;
        let troubled = preview.troubled();
        let status = preview.status_line(stale);
        let hint = match editor.session.language() {
            DiagramLanguage::Typst => "live, through Typst",
            _ => "live, through your document’s TeX",
        };
        let chevron = if editor.preview_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronUp
        };
        let mut bar = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(34.))
            .px(px(12.))
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.bg_subtle)
            .text_size(px(11.5))
            .text_color(theme.text_secondary)
            .child(
                div()
                    .id("preview-fold")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(editor) = this.editor_mut() {
                            editor.preview_open = !editor.preview_open;
                        }
                        cx.notify();
                    }))
                    .child(icon(chevron, 12., theme.text_tertiary))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::BOLD)
                            .child("Compiled Preview"),
                    )
                    .child(match &status {
                        Some(status) => div()
                            .min_w_0()
                            .truncate()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_color(if troubled {
                                theme.red
                            } else {
                                theme.text_secondary
                            })
                            .when(preview.status == PreviewStatus::Compiling, |d| {
                                d.child(icon(SpectrumIcon::Spinner, 12., theme.text_tertiary))
                            })
                            .child(status.clone()),
                        None => div()
                            .min_w_0()
                            .truncate()
                            .text_color(theme.text_tertiary)
                            .child(format!("({hint})")),
                    }),
            );
        if !preview.log.is_empty() {
            bar = bar.child(
                div()
                    .id("preview-log")
                    .flex_none()
                    .cursor_pointer()
                    .text_color(theme.text_tertiary)
                    .hover(|s| s.text_color(theme.text))
                    .child(if editor.log_open {
                        "Hide the log ▴"
                    } else {
                        "Show the log ▾"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(editor) = this.editor_mut() {
                            editor.log_open = !editor.log_open;
                            editor.preview_open |= editor.log_open;
                        }
                        cx.notify();
                    })),
            );
        }
        bar
    }

    /// What went wrong, each error's line a way into the code; then the log when asked for.
    fn preview_notes(
        editor: &Editor,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let preview = &editor.preview;
        let troubled = preview.troubled();
        // what went wrong, each error's line a way into the code; then the log when asked for
        let mut notes: Vec<AnyElement> = Vec::new();
        if preview.status == PreviewStatus::Failed && preview.errors.is_empty() {
            notes.push(
                div()
                    .text_color(theme.red)
                    .child(
                        preview
                            .failure
                            .clone()
                            .unwrap_or_else(|| "No PDF was produced.".to_owned()),
                    )
                    .into_any_element(),
            );
        }
        if troubled {
            for (ix, error) in preview.errors.iter().enumerate() {
                let mut card = div()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .bg(theme.red_soft)
                    .child(icon(IconName::CircleX, 13., theme.red))
                    .child(div().flex_1().min_w_0().child(error.message.clone()));
                if let Some(line) = error.line {
                    card = card.child(tag_button(
                        theme,
                        ("error-line", ix),
                        format!("line {line}"),
                        false,
                        cx.listener(move |this, _, window, cx| this.jump_to(line, window, cx)),
                    ));
                }
                notes.push(card.into_any_element());
            }
        }
        if editor.log_open {
            notes.push(
                div()
                    .p(px(8.))
                    .rounded(px(8.))
                    .bg(theme.bg_code)
                    .border_1()
                    .border_color(theme.bg_code_border)
                    .font_family(editor_font_family())
                    .text_size(px(10.5))
                    .text_color(theme.text_secondary)
                    .child(preview.log.clone())
                    .into_any_element(),
            );
        }
        notes
    }

    pub(super) fn preview_pane(
        editor: &Editor,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if editor.session.language() == DiagramLanguage::Mermaid {
            return None;
        }
        let preview = &editor.preview;
        let stale = preview.source.as_deref() != Some(editor.on_disk.as_str())
            || editor.session.is_changed();
        let bar = Self::preview_bar(editor, stale, theme, cx);
        if !editor.preview_open {
            return Some(bar.into_any_element());
        }

        let notes = Self::preview_notes(editor, theme, cx);
        let picture = match &preview.page {
            Some(page) => {
                // drawn on white, as it prints; dimmed while it is not the diagram as it stands
                let dim = stale || preview.status != PreviewStatus::Ok;
                img(ImageSource::Render(page.image.clone()))
                    .max_w_full()
                    .max_h_full()
                    .w(px(page.width * 1.5))
                    .h(px(page.height * 1.5))
                    .object_fit(ObjectFit::Contain)
                    .when(dim, |i| i.opacity(0.45))
                    .into_any_element()
            }
            None if preview.status == PreviewStatus::Idle => div()
                .text_size(px(11.5))
                .text_color(theme.text_tertiary)
                .child("The compiled diagram shows here.")
                .into_any_element(),
            None => div().into_any_element(),
        };
        let pane = div()
            .flex()
            .flex_none()
            .h(px(PANE_HEIGHT))
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .when(!notes.is_empty(), |d| {
                d.child(
                    div()
                        .id("preview-notes")
                        .w_1_2()
                        .h_full()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(10.))
                        .border_r_1()
                        .border_color(theme.border)
                        .text_size(px(11.5))
                        .children(notes),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .p(px(12.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .child(picture),
            );
        Some(
            div()
                .flex()
                .flex_none()
                .flex_col()
                .child(bar)
                .child(pane)
                .into_any_element(),
        )
    }
}
