//! Tools › Logs (2.8's `LogsTab.tsx`, Blueprint 7): what the compile is doing while it runs, the last
//! compile's errors, warnings and bad boxes in groups with a filter, each row going to its line, Biber's
//! download when Tectonic needs it, and the whole log. Fix with AI (one finding, or all) is a task for the
//! Spectrum agent, which compiles its fix on its copy before offering it (D5).

use super::{Jump, WorkspaceView};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, Styled, div, prelude::*, px,
    uniform_list,
};
use spectrum_compile::{Diagnostic, DiagnosticKind, Severity, compile_status};
use spectrum_i18n::research::Key;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{SpectrumIcon, icon, tr, tr_fill};

/// Which of the last compile's findings the Logs tab lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogFilter {
    #[default]
    All,
    Errors,
    Warnings,
    Boxes,
}

/// The group a finding is listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    Error,
    Warning,
    BadBox,
}

/// 2.8's words for Fix with AI: one finding in its file's language and place, else all errors (or, with none,
/// the warnings).
pub(super) fn fix_prompt(
    finding: Option<&Diagnostic>,
    errors: bool,
    main: Option<&std::path::Path>,
) -> String {
    let Some(d) = finding else {
        return if errors {
            "Diagnose the errors in the compile log and fix them. Ignore warnings. Propose patches that can be applied.".into()
        } else {
            "Fix the warnings in the compile log (overfull/underfull boxes, undefined references and citations). Propose patches that can be applied.".into()
        };
    };
    let file = d
        .path
        .as_deref()
        .or(main)
        .map(super::compile::slashed)
        .unwrap_or_default();
    let language = spectrum_ai::agent::DocKind::of(&file)
        .unwrap_or(spectrum_ai::agent::DocKind::Latex)
        .name();
    let place: Vec<String> = [
        d.path.as_deref().map(super::compile::slashed),
        d.line.map(|l| format!("line {l}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let severity = if d.severity == Severity::Error {
        "error"
    } else {
        "warning"
    };
    let place = if place.is_empty() {
        String::new()
    } else {
        format!(" ({})", place.join(", "))
    };
    format!(
        "Fix this {language} {severity}: {}{place}. Propose a patch that can be applied.",
        d.message
    )
}

pub(super) fn group_of(d: &Diagnostic) -> Group {
    match (d.severity, d.kind) {
        (Severity::Error, _) => Group::Error,
        (_, DiagnosticKind::BadBox) => Group::BadBox,
        _ => Group::Warning,
    }
}

impl Group {
    fn heading(self) -> Key {
        match self {
            Self::Error => Key::LogsGroupErrors,
            Self::Warning => Key::LogsGroupWarnings,
            Self::BadBox => Key::LogsGroupBoxes,
        }
    }

    fn label(self) -> Key {
        match self {
            Self::Error => Key::LogsLabelError,
            Self::Warning => Key::LogsLabelWarning,
            Self::BadBox => Key::LogsLabelBox,
        }
    }

    fn shown_by(self, filter: LogFilter) -> bool {
        matches!(
            (filter, self),
            (LogFilter::All, _)
                | (LogFilter::Errors, Self::Error)
                | (LogFilter::Warnings, Self::Warning)
                | (LogFilter::Boxes, Self::BadBox)
        )
    }
}

/// How many of each group.
pub(super) fn counts(diagnostics: &[Diagnostic]) -> [usize; 3] {
    let mut n = [0; 3];
    for d in diagnostics {
        n[match group_of(d) {
            Group::Error => 0,
            Group::Warning => 1,
            Group::BadBox => 2,
        }] += 1;
    }
    n
}

impl WorkspaceView {
    pub fn log_filter(&self) -> LogFilter {
        self.log_filter
    }

    pub fn set_log_filter(&mut self, filter: LogFilter, cx: &mut Context<Self>) {
        self.log_filter = filter;
        cx.notify();
    }

    /// The whole log shows in place of the list.
    pub fn shows_raw_log(&self) -> bool {
        self.raw_log
    }

    pub fn set_raw_log(&mut self, on: bool, cx: &mut Context<Self>) {
        self.raw_log = on;
        cx.notify();
    }

    /// The last compile's whole output.
    pub fn compile_log(&self) -> &str {
        &self.log
    }

    /// What the running compile is doing (2.8's status line): a download Spectrum runs, else the engine's output.
    pub fn compile_status_line(&self, cx: &gpui_kit::App) -> Option<String> {
        if !self.compiling {
            return None;
        }
        if !self.live_status.is_empty() {
            return Some(self.live_status.clone());
        }
        Some(match &self.live_engine {
            Some(engine) => compile_status(engine, &self.live),
            None => tr(cx, Key::LogsStarting).to_owned(),
        })
    }

    fn log_row(
        ix: usize,
        diagnostic: &Diagnostic,
        interpreted: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let group = group_of(diagnostic);
        // never colour alone: the word says it too
        let colour = match group {
            Group::Error => theme.red,
            Group::Warning => theme.amber,
            Group::BadBox => theme.text_tertiary,
        };
        let place = match (&diagnostic.path, diagnostic.line, diagnostic.column) {
            (Some(path), Some(line), Some(col)) if interpreted => {
                format!("{}:{line}:{}", super::compile::slashed(path), col + 1)
            }
            (Some(path), Some(line), _) => format!("{}:{line}", super::compile::slashed(path)),
            (Some(path), None, _) => super::compile::slashed(path),
            // the log doesn't say which file: a guess would jump to the wrong place
            (None, Some(line), _) => tr_fill(cx, Key::LogsLine, &[("line", &line)]),
            _ => String::new(),
        };
        let target = diagnostic
            .path
            .clone()
            .zip(diagnostic.line)
            .map(|(path, _)| (path, diagnostic.clone()));
        let hover = theme.bg_hover;
        // Blueprint 7's rows: the subtle surface, 8 px corners
        div()
            .id(("log", ix))
            .min_h(px(28.))
            .px(px(9.))
            .py(px(6.))
            .flex()
            .items_start()
            .gap(px(8.))
            .rounded(px(8.))
            .bg(theme.bg_subtle)
            .text_size(px(12.))
            .when(target.is_some(), |d| {
                d.cursor_pointer().hover(move |s| s.bg(hover))
            })
            .child(
                div()
                    .flex_none()
                    .min_w(px(62.))
                    .pt(px(1.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(div().size(px(7.)).rounded_full().bg(colour))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .whitespace_nowrap()
                            .text_color(theme.text_secondary)
                            .child(tr(cx, group.label())),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_color(theme.text)
                            .child(diagnostic.display_message(interpreted).into_owned()),
                    )
                    .when_some(diagnostic.context.clone(), |d, ctx| {
                        d.child(
                            div()
                                .text_size(px(11.))
                                .font_family(spectrum_theme::editor_font_family())
                                .text_color(theme.text_tertiary)
                                .truncate()
                                .child(ctx),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .max_w(px(180.))
                    .truncate()
                    .text_color(theme.text_tertiary)
                    .child(place),
            )
            .when(group != Group::BadBox, |d| {
                let finding = diagnostic.clone();
                d.child(
                    div()
                        .id(("log-fix", ix))
                        .flex_none()
                        .text_color(theme.text_secondary)
                        .hover(gpui_kit::Styled::underline)
                        .whitespace_nowrap()
                        .child(tr(cx, Key::LogsFixWithAi))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.fix_with_ai(Some(&finding), window, cx);
                        })),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some((path, diag)) = &target {
                    this.jump_to(path, Jump::Diagnostic(diag.clone()), window, cx);
                }
            }))
    }

    /// Fix with AI: one finding (“Fix this LaTeX error: …”) or all of them, as a task for the Spectrum agent.
    pub(super) fn fix_with_ai(
        &mut self,
        finding: Option<&Diagnostic>,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let prompt = fix_prompt(
            finding,
            counts(&self.diagnostics)[0] > 0,
            self.main_file.as_deref(),
        );
        self.set_agent_open(true, window, cx);
        if let Some(agent) = &self.agent {
            agent.panel.update(cx, |p, cx| {
                p.take_task(&prompt, "", None, false, None, window, cx);
            });
        }
    }

    fn pill(
        id: &'static str,
        label: String,
        on: bool,
        theme: &SpectrumTheme,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let (hover, pressed) = (theme.bg_hover, theme.bg_selected);
        div()
            .id(id)
            .h(px(22.))
            .px(px(9.))
            .flex()
            .items_center()
            .rounded_full()
            .whitespace_nowrap()
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .border_1()
            .border_color(theme.border)
            .when(on, |d| d.bg(theme.bg_selected).text_color(theme.text))
            .when(!on, |d| {
                d.text_color(theme.text_secondary)
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
            })
            .child(label)
    }

    /// The Logs tab's body.
    #[allow(
        clippy::too_many_lines,
        reason = "the tab top to bottom: filters, status, notices, list or log"
    )]
    pub(super) fn logs_body(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let [errors, warnings, boxes] = counts(&self.diagnostics);
        let count = |key, n: usize| tr_fill(cx, key, &[("count", &n)]);
        let filters = [
            (
                LogFilter::All,
                "log-all",
                count(Key::LogsFilterAll, self.diagnostics.len()),
            ),
            (
                LogFilter::Errors,
                "log-errors",
                count(Key::LogsFilterErrors, errors),
            ),
            (
                LogFilter::Warnings,
                "log-warnings",
                count(Key::LogsFilterWarnings, warnings),
            ),
            (
                LogFilter::Boxes,
                "log-boxes",
                count(Key::LogsFilterBoxes, boxes),
            ),
        ];
        let bar = div()
            .flex_none()
            .px(px(8.))
            .py(px(4.))
            .flex()
            .items_center()
            .gap(px(4.))
            .children(filters.into_iter().map(|(filter, id, label)| {
                Self::pill(id, label, !self.raw_log && self.log_filter == filter, theme).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.raw_log = false;
                        this.set_log_filter(filter, cx);
                    }),
                )
            }))
            .child(div().flex_1())
            .when(errors + warnings > 0, |d| {
                d.child(
                    Self::pill(
                        "log-fix-all",
                        tr(cx, Key::LogsFixAllWithAi).to_owned(),
                        false,
                        theme,
                    )
                    .on_click(
                        cx.listener(|this, _, window, cx| this.fix_with_ai(None, window, cx)),
                    ),
                )
            })
            .when(!self.raw_log, |d| {
                d.child(
                    Self::pill(
                        "log-original",
                        tr(cx, Key::LogsOriginal).to_owned(),
                        !self.log_interpreted,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.log_interpreted = !this.log_interpreted;
                        cx.notify();
                    })),
                )
            })
            .child(
                Self::pill(
                    "log-raw",
                    tr(cx, Key::LogsFullLog).to_owned(),
                    self.raw_log,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    let on = !this.raw_log;
                    this.set_raw_log(on, cx);
                })),
            );

        let status = self.compile_status_line(cx).map(|line| {
            div()
                .flex_none()
                .mx(px(8.))
                .my(px(2.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(icon(SpectrumIcon::Spinner, 12., theme.text_tertiary))
                .child(line)
        });
        let last = self.last_compile.as_ref().filter(|_| !self.compiling);
        let failure = last.and_then(|l| l.error.clone()).map(|error| {
            div()
                .px(px(8.))
                .py(px(4.))
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(error)
        });
        let biber = self.biber_card("download-biber", theme, cx);

        let body: AnyElement = if self.raw_log {
            let lines: Vec<String> = self.log.lines().map(str::to_owned).collect();
            if lines.is_empty() {
                Self::empty_line(tr(cx, Key::LogsRawEmpty), theme).into_any_element()
            } else {
                let colour = theme.text_secondary;
                uniform_list("raw-log", lines.len(), move |range, _, _| {
                    range
                        .map(|ix| {
                            div()
                                .px(px(8.))
                                .h(px(16.))
                                .whitespace_nowrap()
                                .text_color(colour)
                                .child(if lines[ix].is_empty() {
                                    " ".to_owned()
                                } else {
                                    lines[ix].clone()
                                })
                        })
                        .collect()
                })
                .flex_1()
                .font_family(spectrum_theme::editor_font_family())
                .text_size(px(11.))
                .into_any_element()
            }
        } else {
            let mut rows: Vec<AnyElement> = Vec::new();
            for group in [Group::Error, Group::Warning, Group::BadBox] {
                if !group.shown_by(self.log_filter) {
                    continue;
                }
                let found: Vec<_> = self
                    .diagnostics
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| group_of(d) == group)
                    .collect();
                if found.is_empty() {
                    continue;
                }
                rows.push(
                    div()
                        .px(px(8.))
                        .pt(px(6.))
                        .pb(px(2.))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_tertiary)
                        .child(format!("{} · {}", tr(cx, group.heading()), found.len()))
                        .into_any_element(),
                );
                let interpreted = self.log_interpreted;
                rows.extend(found.into_iter().map(|(ix, d)| {
                    Self::log_row(ix, d, interpreted, theme, cx).into_any_element()
                }));
            }
            if rows.is_empty() {
                let line = if self.compiling {
                    Key::LogsEmptyCompiling
                } else if self.last_compile.is_none() {
                    Key::LogsEmptyNever
                } else if self.diagnostics.is_empty() {
                    Key::LogsEmptyClean
                } else {
                    Key::LogsEmptyFiltered
                };
                rows.push(Self::empty_line(tr(cx, line), theme).into_any_element());
            }
            div()
                .id("tools-logs")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(8.))
                .pb(px(8.))
                .flex()
                .flex_col()
                .gap(px(5.))
                .children(failure)
                .children(rows)
                .into_any_element()
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(bar)
            .children(status)
            .children(biber)
            .child(body)
            .into_any_element()
    }

    /// After a Tectonic compile that needed Biber and couldn't get it (offline, say): one button
    /// downloads it and compiles again. In Logs and over the PDF, as 2.8's `BiberNotice`.
    pub(super) fn biber_card(
        &self,
        id: &'static str,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::Div> {
        let last = self.last_compile.as_ref().filter(|_| !self.compiling)?;
        if !last.biber_missing {
            return None;
        }
        let busy = self.is_downloading_biber();
        Some(
            div()
                .mx(px(6.))
                .my(px(4.))
                .p(px(10.))
                .rounded(px(12.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.bg_panel)
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(10.))
                .text_size(px(12.))
                .child(icon(SpectrumIcon::Download, 14., theme.amber))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(160.))
                        .text_color(theme.text)
                        .child(tr(cx, Key::LogsBiberNeeded)),
                )
                .child(
                    Self::pill(
                        id,
                        tr(
                            cx,
                            if busy {
                                Key::LogsBiberDownloading
                            } else {
                                Key::LogsBiberDownload
                            },
                        )
                        .to_owned(),
                        false,
                        theme,
                    )
                    .when(!busy, |d| {
                        d.on_click(
                            cx.listener(|this, _, window, cx| this.download_biber(window, cx)),
                        )
                    }),
                ),
        )
    }

    fn empty_line(line: &'static str, theme: &SpectrumTheme) -> impl IntoElement + use<> {
        div()
            .px(px(8.))
            .py(px(6.))
            .text_size(px(12.))
            .text_color(theme.text_tertiary)
            .child(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn finding(severity: Severity, kind: DiagnosticKind) -> Diagnostic {
        Diagnostic {
            path: Some(PathBuf::from("main.tex")),
            line: Some(3),
            column: None,
            severity,
            message: "x".into(),
            kind,
            context: None,
        }
    }

    #[test]
    fn findings_fall_into_their_groups() {
        let all = [
            finding(Severity::Error, DiagnosticKind::General),
            finding(Severity::Warning, DiagnosticKind::BadBox),
            finding(Severity::Warning, DiagnosticKind::UndefinedReference),
            finding(Severity::Warning, DiagnosticKind::BadBox),
        ];
        assert_eq!(counts(&all), [1, 1, 2]);
        assert!(Group::BadBox.shown_by(LogFilter::All));
        assert!(Group::BadBox.shown_by(LogFilter::Boxes));
        assert!(!Group::Warning.shown_by(LogFilter::Boxes));
    }

    #[test]
    fn fix_with_ai_reads_as_2_8s() {
        let mut d = finding(Severity::Error, DiagnosticKind::General);
        d.message = "Undefined control sequence".into();
        d.path = Some("ch/intro.tex".into());
        d.line = Some(12);
        assert_eq!(
            fix_prompt(Some(&d), true, None),
            "Fix this LaTeX error: Undefined control sequence (ch/intro.tex, line 12). Propose a patch that can be applied."
        );
        assert!(fix_prompt(None, false, None).starts_with("Fix the warnings"));
    }
}
