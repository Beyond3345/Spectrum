//! The Tools panel under the editor and the PDF: its tabs and the compile's summary; the Logs
//! tab's body is `logs.rs`, Review's is `crate::review` (session 7c), GitHub's is `crate::github` (8b).
//! Versions still says it isn't in this build.

use super::WorkspaceView;
use super::view::not_built;
use gpui_kit::{Context, IntoElement, ParentElement, Styled, Window, div, prelude::*, px};
use spectrum_compile::{CompileStatus, Severity};
use spectrum_theme::{SpectrumTheme, ToolsTab};
use spectrum_ui::{IconName, SpectrumIcon, icon, panel};

use crate::tags::{Look, tag};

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
        let logs = self.tools_tab == ToolsTab::Logs;
        let own = match self.tools_tab {
            ToolsTab::Review => self.review_panel().map(|p| p.clone().into_any_element()),
            ToolsTab::Github => self.github_panel().map(|p| p.clone().into_any_element()),
            _ => None,
        };
        let body = match own {
            Some(panel) => gpui_kit::div()
                .flex_1()
                .min_h_0()
                .child(panel)
                .into_any_element(),
            None => self.logs_body(theme, cx),
        };
        let tabs = ToolsTab::ALL.iter().enumerate().map(|(ix, &tab)| {
            let calm = theme.tools_tab(tab);
            let on = tab == self.tools_tab;
            let glyph = match tab {
                ToolsTab::Logs => SpectrumIcon::Logs,
                ToolsTab::Review => SpectrumIcon::Review,
                ToolsTab::Versions => SpectrumIcon::Checkpoint,
                ToolsTab::Github => SpectrumIcon::Github,
            };
            // Blueprint 7: each tab a `.tag` pill in its pastel, the open one on its tint
            let look = if on {
                Look::Tint(calm)
            } else {
                Look::Text(calm.text)
            };
            tag(("tools-tab", ix), "", look, theme)
                .child(icon(glyph, 11., calm.fg))
                .child(tab.name())
                .on_click(cx.listener(move |this, _, window, cx| match tab {
                    ToolsTab::Logs | ToolsTab::Review | ToolsTab::Github => {
                        this.set_tools_tab(tab, window, cx);
                    }
                    ToolsTab::Versions => not_built(window, cx, tab.name(), "its own panel"),
                }))
        });
        let hover = theme.bg_hover;
        panel(theme)
            .size_full()
            .flex()
            .flex_col()
            .child(
                // Blueprint 7's `.mk-toolbar`: the subtle bar, "Close ✕" at its end
                div()
                    .flex_none()
                    .h(px(36.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .bg(theme.bg_subtle)
                    .border_b_1()
                    .border_color(theme.border)
                    .children(tabs)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pl(px(6.))
                            .flex()
                            .justify_end()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(theme.text_secondary)
                                    .when(logs, |d| d.child(self.compile_summary())),
                            ),
                    )
                    .child(
                        div()
                            .id("tools-close")
                            .flex_none()
                            .ml(px(6.))
                            .h(px(22.))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .rounded_full()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .hover(move |s| s.bg(hover))
                            .cursor_pointer()
                            .child("Close")
                            .child(icon(IconName::Close, 11., theme.text_tertiary))
                            .on_click(cx.listener(|this, _, _, cx| this.set_tools_open(false, cx))),
                    ),
            )
            .child(body)
    }

    /// Opens the Tools panel on `tab`, as a click on its tab does; Versions still says it isn't in
    /// this build, which the palette's "Tools: Versions" row repeats rather than pretending.
    pub fn open_tools_tab(&mut self, tab: ToolsTab, window: &mut Window, cx: &mut Context<Self>) {
        match tab {
            ToolsTab::Versions => not_built(window, cx, tab.name(), "its own panel"),
            _ => self.set_tools_tab(tab, window, cx),
        }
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
