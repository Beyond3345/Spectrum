//! Compare with current / What changed: the changed files on the left with their status, the selected
//! file's lines on the right (the GitHub copy comparison's rows), and Restore this file. Drawn over the
//! workspace, which asks the panel for it.

use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};
use spectrum_git::history::ChangeStatus;
use spectrum_i18n::research::Key as K;
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::{PillButton, SpectrumIcon, icon, sheet, sheet_actions, tr, tr_fill};

use super::view::counts;
use super::{CheckpointsPanel, CompareKind, FileView, can_restore};
use crate::github::CompareLine;

fn note(text: impl Into<SharedString>, theme: &SpectrumTheme) -> AnyElement {
    div()
        .p(px(12.))
        .text_size(px(12.))
        .text_color(theme.text_secondary)
        .child(text.into())
        .into_any_element()
}

fn lines(lines: &[CompareLine], theme: &SpectrumTheme, cx: &App) -> AnyElement {
    let row = |mark: &'static str, text: String, bg: Option<gpui_kit::Hsla>, colour| {
        div()
            .flex()
            .gap(px(8.))
            .px(px(10.))
            .when_some(bg, gpui_kit::Styled::bg)
            .text_color(colour)
            .child(div().flex_none().w(px(10.)).child(mark))
            .child(div().min_w_0().child(if text.is_empty() {
                " ".to_owned()
            } else {
                text
            }))
    };
    if lines.is_empty() {
        return note(tr(cx, K::CheckpointSameText), theme);
    }
    div()
        .flex()
        .flex_col()
        .py(px(6.))
        .font_family(editor_font_family())
        .text_size(px(11.5))
        .line_height(px(17.))
        .children(lines.iter().map(|line| match line {
            CompareLine::Same(t) => row(" ", t.clone(), None, theme.text_secondary),
            CompareLine::Removed(t) => row("−", t.clone(), Some(theme.red_soft), theme.text),
            CompareLine::Added(t) => row("+", t.clone(), Some(theme.green_soft), theme.text),
            CompareLine::Gap(n) => row(
                "⋯",
                if *n == 1 {
                    tr(cx, K::CheckpointSameLineOne).to_owned()
                } else {
                    tr_fill(cx, K::CheckpointSameLines, &[("n", n)])
                },
                None,
                theme.text_tertiary,
            ),
        }))
        .into_any_element()
}

fn file_body(view: &FileView, theme: &SpectrumTheme, cx: &App) -> AnyElement {
    match view {
        FileView::Loading => note(tr(cx, K::CheckpointReadingFile), theme),
        FileView::Lines(l) => lines(l, theme, cx),
        FileView::Binary => note(tr(cx, K::CheckpointBinary), theme),
        FileView::Untracked => note(tr(cx, K::CheckpointUntracked), theme),
        FileView::Failed(err) => note(err.clone(), theme),
    }
}

fn status(status: ChangeStatus, theme: &SpectrumTheme, cx: &App) -> AnyElement {
    let (label, fg, bg) = match status {
        ChangeStatus::Added => (
            K::CheckpointStatusAdded,
            theme.green_text(),
            theme.green_soft,
        ),
        ChangeStatus::Removed => (K::CheckpointStatusRemoved, theme.red_text(), theme.red_soft),
        ChangeStatus::Modified => (
            K::CheckpointStatusChanged,
            theme.amber_text(),
            theme.amber_soft,
        ),
        ChangeStatus::Untracked => (
            K::CheckpointStatusNotTracked,
            theme.text_secondary,
            theme.bg_subtle,
        ),
    };
    let label = tr(cx, label);
    div()
        .flex_none()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(6.))
        .bg(bg)
        .text_color(fg)
        .font_family(editor_font_family())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(10.5))
        .whitespace_nowrap()
        .child(label)
        .into_any_element()
}

impl CheckpointsPanel {
    /// The selected file's bar: its path, the sides, its counts and Restore this file.
    fn file_bar(
        &self,
        f: &spectrum_git::history::FileChange,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let Some(diff) = &self.diff else {
            return div();
        };
        let number = diff.checkpoint.number;
        let (left, right) = match (diff.kind, &diff.previous) {
            (CompareKind::Current, _) => (
                format!("#{number}"),
                tr(cx, K::CheckpointCurrent).to_owned(),
            ),
            (CompareKind::Changes, Some(p)) => (format!("#{}", p.number), format!("#{number}")),
            (CompareKind::Changes, None) => {
                (tr(cx, K::CheckpointBefore).to_owned(), format!("#{number}"))
            }
        };
        let ok = can_restore(diff.kind, f) && !self.busy;
        div()
            .flex_none()
            .px(px(10.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(editor_font_family())
                    .text_size(px(11.5))
                    .text_color(theme.text)
                    .child(f.path.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(format!("{left} → {right}")),
            )
            .when(!f.binary, |d| {
                d.child(counts(f.added as u64, f.removed as u64, theme))
            })
            .child(
                PillButton::secondary("checkpoint-restore-file", tr(cx, K::CheckpointRestoreFile))
                    .disabled(!ok)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.restore_file(window, cx);
                    })),
            )
    }

    /// The comparison sheet, while one is open.
    pub fn diff_sheet(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let diff = self.diff.as_ref()?;
        let theme = cx.global::<SpectrumTheme>().clone();
        let number = diff.checkpoint.number;
        let title = match diff.kind {
            CompareKind::Current => tr_fill(cx, K::CheckpointCompareTitle, &[("number", &number)]),
            CompareKind::Changes => tr_fill(cx, K::CheckpointChangesTitle, &[("number", &number)]),
        };
        let files = diff.files.as_ref();
        let selected = diff.selected.as_ref().and_then(|s| {
            files
                .and_then(|f| f.as_ref().ok())
                .and_then(|f| f.iter().find(|c| &c.path == s))
        });
        // the sheet fits a short window: its top gap, title and Done take about 230 px
        let tall = (f32::from(window.viewport_size().height) - 230.).clamp(160., 420.);
        let body: AnyElement = match files {
            None => note(tr(cx, K::CheckpointReadingOne), &theme),
            Some(Err(err)) => note(err.clone(), &theme),
            Some(Ok(list)) if list.is_empty() => note(
                tr(
                    cx,
                    match diff.kind {
                        CompareKind::Current => K::CheckpointNoDifferences,
                        CompareKind::Changes => K::CheckpointNoFileChanges,
                    },
                ),
                &theme,
            ),
            Some(Ok(list)) => {
                let file_rows = list.iter().enumerate().map(|(ix, f)| {
                    let on = diff.selected.as_ref() == Some(&f.path);
                    let path = f.path.clone();
                    div()
                        .id(("checkpoint-file", ix))
                        .px(px(8.))
                        .py(px(4.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .when(on, |d| d.bg(theme.bg_selected))
                        .hover(|s| s.bg(theme.bg_hover))
                        .child(icon(SpectrumIcon::FileText, 12., theme.text_tertiary))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.))
                                .text_color(theme.text)
                                .child(f.path.clone()),
                        )
                        .child(status(f.status, &theme, cx))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_file(path.clone(), cx);
                        }))
                });
                let file_rows: Vec<_> = file_rows.collect();
                let view = file_body(&diff.view, &theme, cx);
                let bar = selected.map(|f| self.file_bar(f, &theme, cx));
                div()
                    .mx(px(20.))
                    .h(px(tall))
                    .flex()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(theme.bg_code_border)
                    .overflow_hidden()
                    .child(
                        div()
                            .id("checkpoint-files")
                            .flex_none()
                            .w(px(220.))
                            .p(px(4.))
                            .overflow_y_scroll()
                            .border_r_1()
                            .border_color(theme.border)
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .children(file_rows),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .bg(theme.bg_code)
                            .children(bar)
                            .child(
                                div()
                                    .id("checkpoint-lines")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .child(view),
                            ),
                    )
                    .child(spectrum_ui::corners(10., theme.bg_panel))
                    .into_any_element()
            }
        };
        let this = cx.entity().downgrade();
        let dismiss = move |_: &mut Window, cx: &mut App| {
            let _ = this.update(cx, Self::close_diff);
        };
        // the sheet keeps 32 px from each side of a narrow window
        let width = (f32::from(window.viewport_size().width) - 64.).clamp(480., 920.);
        let done = PillButton::secondary("checkpoint-diff-close", tr(cx, K::CheckpointDone))
            .on_click(cx.listener(|this, _, _, cx| this.close_diff(cx)))
            .into_any_element();
        let body = div()
            .flex()
            .flex_col()
            .child(body)
            .child(sheet_actions([done]));
        Some(sheet("checkpoint-diff", &theme, width, title, dismiss, body).into_any_element())
    }
}
