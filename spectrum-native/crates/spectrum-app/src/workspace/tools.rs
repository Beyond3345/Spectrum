//! The Tools panel under the editor and the PDF. Its Logs tab lists the last compile's errors
//! and warnings; a click goes to the line. Review, Versions and GitHub arrive with their
//! sessions, as does the rest of the Logs tab (the whole output, filters, fixes: session 3d).

use super::view::not_built;
use super::{Jump, WorkspaceView};
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, prelude::*, px};
use spectrum_compile::{CompileStatus, Diagnostic, Severity};
use spectrum_theme::{SpectrumTheme, ToolsTab};
use spectrum_ui::{SpectrumIcon, icon, panel};

/// How tall the panel is.
// ponytail: a fixed height; make it a resizable row with the per-project layout memory (L13)
pub(super) const TOOLS_HEIGHT: f32 = 210.;

fn plural(count: usize, one: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {one}s")
    }
}

impl WorkspaceView {
    /// What the Logs tab says above its list.
    pub fn compile_summary(&self) -> String {
        if self.compiling {
            return match &self.live_engine {
                Some(engine) => format!("Compiling with {engine}…"),
                None => "Compiling…".to_owned(),
            };
        }
        let Some(last) = &self.last_compile else {
            return "Not compiled yet".to_owned();
        };
        let count = |severity| {
            self.diagnostics
                .iter()
                .filter(|d| d.severity == severity)
                .count()
        };
        let found = format!(
            "{}, {}",
            plural(count(Severity::Error), "error"),
            plural(count(Severity::Warning), "warning")
        );
        match last.status {
            CompileStatus::Succeeded => format!("Compiled with {} · {found}", last.engine),
            CompileStatus::Failed => format!("{} stopped with errors · {found}", last.engine),
            CompileStatus::Stopped => "The compile was stopped".to_owned(),
            CompileStatus::TimedOut => "The compile took too long and was stopped".to_owned(),
        }
    }

    fn log_row(
        ix: usize,
        diagnostic: &Diagnostic,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // never colour alone: the word says it too
        let (label, colour) = match diagnostic.severity {
            Severity::Error => ("Error", theme.red),
            Severity::Warning => ("Warning", theme.amber),
        };
        let place = match (&diagnostic.path, diagnostic.line) {
            (Some(path), Some(line)) => format!("{}:{line}", super::compile::slashed(path)),
            (Some(path), None) => super::compile::slashed(path),
            _ => String::new(),
        };
        let target = diagnostic
            .path
            .clone()
            .zip(diagnostic.line)
            .map(|(path, line)| (path, (line as usize).saturating_sub(1)));
        let hover = theme.bg_hover;
        div()
            .id(("log", ix))
            .min_h(px(24.))
            .px(px(8.))
            .py(px(3.))
            .flex()
            .items_start()
            .gap(px(8.))
            .rounded(px(8.))
            .text_size(px(12.))
            .when(target.is_some(), |d| {
                d.cursor_pointer().hover(move |s| s.bg(hover))
            })
            .child(
                div()
                    .flex_none()
                    .w(px(62.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(div().size(px(7.)).rounded_full().bg(colour))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_secondary)
                            .child(label),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(theme.text)
                    .child(diagnostic.message.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(theme.text_tertiary)
                    .child(place),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some((path, line)) = &target {
                    this.jump_to(path, Jump::Line(*line), window, cx);
                }
            }))
    }

    pub(super) fn tools_panel(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tabs = ToolsTab::ALL.iter().enumerate().map(|(ix, &tab)| {
            let calm = theme.tools_tab(tab);
            let on = tab == ToolsTab::Logs;
            let glyph = match tab {
                ToolsTab::Logs => SpectrumIcon::Logs,
                ToolsTab::Review => SpectrumIcon::Review,
                ToolsTab::Versions => SpectrumIcon::Checkpoint,
                ToolsTab::Github => SpectrumIcon::Github,
            };
            div()
                .id(("tools-tab", ix))
                .h(px(24.))
                .px(px(9.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded_full()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(calm.text)
                .when(on, |d| d.bg(calm.active))
                .hover(move |s| s.bg(calm.hover))
                .cursor_pointer()
                .child(icon(glyph, 14., calm.fg))
                .child(tab.name())
                .on_click(move |_, window, cx| {
                    if !on {
                        not_built(window, cx, tab.name(), "its own panel");
                    }
                })
        });
        let rows: Vec<_> = self
            .diagnostics
            .iter()
            .enumerate()
            .map(|(ix, d)| Self::log_row(ix, d, theme, cx).into_any_element())
            .collect();
        let failure = self
            .last_compile
            .as_ref()
            .filter(|_| !self.compiling)
            .and_then(|last| last.error.clone());
        let empty = rows.is_empty().then(|| {
            let line = if self.compiling {
                "The errors and warnings show here when it finishes."
            } else if self.last_compile.is_none() {
                "Compile to see the errors and warnings here."
            } else {
                "No errors or warnings."
            };
            div()
                .px(px(8.))
                .py(px(6.))
                .text_size(px(12.))
                .text_color(theme.text_tertiary)
                .child(line)
        });
        let hover = theme.bg_hover;
        panel(theme)
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(36.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .border_b_1()
                    .border_color(theme.border)
                    .children(tabs)
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_secondary)
                            .child(self.compile_summary()),
                    )
                    .child(
                        div()
                            .id("tools-close")
                            .ml(px(6.))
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
                            .on_click(cx.listener(|this, _, _, cx| this.set_tools_open(false, cx))),
                    ),
            )
            .child(
                div()
                    .id("tools-logs")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(6.))
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .when_some(failure, |d, error| {
                        d.child(
                            div()
                                .px(px(8.))
                                .py(px(4.))
                                .text_size(px(12.))
                                .text_color(theme.text_secondary)
                                .child(error),
                        )
                    })
                    .children(rows)
                    .children(empty),
            )
    }

    /// The running compile's output, where the PDF is (Settings' `liveOutput`): the last lines,
    /// newest at the foot.
    pub(super) fn live_pane(lines: &[String], theme: &SpectrumTheme) -> impl IntoElement + use<> {
        let shown = &lines[lines.len().saturating_sub(120)..];
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_end()
            .overflow_hidden()
            .bg(theme.bg_code)
            .p(px(12.))
            .font_family(spectrum_theme::editor_font_family())
            .text_size(px(11.))
            .text_color(theme.text_secondary)
            .children(shown.iter().map(|line| {
                div()
                    .flex_none()
                    .w_full()
                    .truncate()
                    .child(if line.is_empty() {
                        " ".to_owned()
                    } else {
                        line.clone()
                    })
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::plural;

    #[test]
    fn counts_read_naturally() {
        assert_eq!(plural(1, "error"), "1 error");
        assert_eq!(plural(0, "warning"), "0 warnings");
    }
}
