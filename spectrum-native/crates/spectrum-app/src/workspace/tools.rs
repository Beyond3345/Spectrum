//! The Tools panel under the editor and the PDF: its tabs and the compile's summary; the Logs
//! tab's body is `logs.rs`, Review's is `crate::review` (session 7c), GitHub's is `crate::github` (8b).
//! Versions' is `crate::checkpoints` (11g-3).

use super::WorkspaceView;
use gpui_kit::{App, Context, IntoElement, ParentElement, Styled, Window, div, prelude::*, px};
use spectrum_compile::{CompileStatus, Severity};
use spectrum_i18n::research::Key;
use spectrum_theme::{SpectrumTheme, ToolsTab};
use spectrum_ui::{IconName, SpectrumIcon, icon, panel, tr, tr_fill};

use crate::tags::{Look, tag};

/// How tall the panel is.
// ponytail: a fixed height; make it a resizable row with the per-project layout memory (L13)
pub(super) const TOOLS_HEIGHT: f32 = 210.;

/// A count as a whole phrase: `one` for exactly one, else `many` with `{count}` filled.
fn plural(cx: &App, count: usize, one: Key, many: Key) -> String {
    if count == 1 {
        tr(cx, one).to_owned()
    } else {
        tr_fill(cx, many, &[("count", &count)])
    }
}

/// A Tools tab's name in the UI's words.
fn tab_name(cx: &App, tab: ToolsTab) -> &'static str {
    match tab {
        ToolsTab::Logs => tr(cx, Key::ToolsTabLogs),
        ToolsTab::Review => tr(cx, Key::ToolsTabReview),
        ToolsTab::Versions => tr(cx, Key::Versions),
        ToolsTab::Github => tab.name(),
    }
}

impl WorkspaceView {
    /// What the Logs tab says above its list.
    pub fn compile_summary(&self, cx: &App) -> String {
        if self.compiling {
            return match &self.live_engine {
                Some(engine) => tr_fill(cx, Key::LogsCompilingWith, &[("engine", engine)]),
                None => tr(cx, Key::LogsCompiling).to_owned(),
            };
        }
        let Some(last) = &self.last_compile else {
            return tr(cx, Key::LogsNotCompiled).to_owned();
        };
        let count = |severity| {
            self.diagnostics
                .iter()
                .filter(|d| d.severity == severity)
                .count()
        };
        let errors = plural(
            cx,
            count(Severity::Error),
            Key::LogsErrorsOne,
            Key::LogsErrorsMany,
        );
        let warnings = plural(
            cx,
            count(Severity::Warning),
            Key::LogsWarningsOne,
            Key::LogsWarningsMany,
        );
        let found = tr_fill(
            cx,
            Key::LogsFound,
            &[("errors", &errors), ("warnings", &warnings)],
        );
        let engine = &last.engine;
        let args: [(&str, &dyn std::fmt::Display); 2] = [("engine", engine), ("found", &found)];
        match last.status {
            CompileStatus::Succeeded => tr_fill(cx, Key::LogsCompiledWith, &args),
            CompileStatus::Failed => tr_fill(cx, Key::LogsStoppedWithErrors, &args),
            CompileStatus::Stopped => tr(cx, Key::LogsCompileStopped).to_owned(),
            CompileStatus::TimedOut => tr(cx, Key::LogsCompileTimedOut).to_owned(),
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
            ToolsTab::Versions => self
                .checkpoints_panel()
                .map(|p| p.clone().into_any_element()),
            ToolsTab::Logs => None,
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
                .whitespace_nowrap()
                .child(icon(glyph, 11., calm.fg))
                .child(tab_name(cx, tab))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_tools_tab(tab, window, cx);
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
                    .rounded_t(px(spectrum_ui::PANEL_CORNER))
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
                                    .when(logs, |d| d.child(self.compile_summary(cx))),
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
                            .child(tr(cx, Key::ToolsClose))
                            .child(icon(IconName::Close, 11., theme.text_tertiary))
                            .on_click(cx.listener(|this, _, _, cx| this.set_tools_open(false, cx))),
                    ),
            )
            .child(body)
    }

    /// Opens the Tools panel on `tab`, as a click on its tab does (the palette's "Tools: …" rows).
    pub fn open_tools_tab(&mut self, tab: ToolsTab, window: &mut Window, cx: &mut Context<Self>) {
        self.set_tools_tab(tab, window, cx);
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
