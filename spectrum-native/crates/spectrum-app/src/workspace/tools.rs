//! The Tools panel under the editor and the PDF: its tabs and the compile's summary; the Logs
//! tab's body is `logs.rs`. Review, Versions and GitHub arrive with their sessions.

use super::WorkspaceView;
use super::view::not_built;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, prelude::*, px};
use spectrum_compile::{CompileStatus, Severity};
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
            .child(self.logs_body(theme, cx))
    }

    /// The running compile's output, where the PDF is (Settings' `liveOutput`): the last lines,
    /// newest at the foot.
    pub(super) fn live_pane(
        lines: &[String],
        status: Option<String>,
        theme: &SpectrumTheme,
    ) -> impl IntoElement + use<> {
        let shown = &lines[lines.len().saturating_sub(120)..];
        let status = status.map(|line| {
            div()
                .flex_none()
                .px(px(12.))
                .py(px(6.))
                .border_b_1()
                .border_color(theme.border)
                .bg(theme.bg_panel)
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .truncate()
                .child(line)
        });
        let output = div()
            .flex_1()
            .min_h_0()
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
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .children(status)
            .child(output)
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
