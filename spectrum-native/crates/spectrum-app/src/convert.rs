//! Convert to Typst project… / Convert to LaTeX project… (2.8's `ConvertSheet.tsx`, P29/LT1/LT4): what happens, then
//! each step as it starts, then the checks and the new project to open. The source project is only read
//! (`spectrum_convert::convert_project`). Closing the sheet while it runs lets the conversion finish, and a toast
//! says so. Shown over Home (a project's menu) and over the workspace (the project switcher's menu). With the
//! quick model set up, the AI model may tidy the parts the conversion flagged (LT3, `convert/tidy.rs`).

mod tidy;

use std::path::PathBuf;

use gpui_kit::{
    AnyElement, App, Context, EventEmitter, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, div, px,
};
use spectrum_ai::LlmConfig;
use spectrum_compile::LatexEngine;
use spectrum_convert::tidy::{TOKEN_LIMIT, Tidy, TidyRequest, TidySkill, tidy_regions};
use spectrum_convert::{Checks, ConvertOptions, ConvertedProject, Target};
use spectrum_core::UserNotice;
use spectrum_i18n::research::Key;
use spectrum_i18n::{Locale, Message};

use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::{
    PillButton, SpectrumIcon, Tone, icon, locale, sheet, sheet_actions, show_notice, tr, tr_fill,
};
pub use tidy::{TidyReview, settle_change};

use crate::actions::OpenSettingsPane;
use crate::runtime::spawn_tokio;
use crate::settings::catalogue::Pane;
use crate::workspace::jyutping_compile::bundled_cjk_fonts;

/// What to convert.
#[derive(Debug, Clone)]
pub struct ConvertAsk {
    pub root: PathBuf,
    /// The document, project-relative with '/'.
    pub doc: String,
    pub to: Target,
    pub engine: LatexEngine,
    /// The app's default Typst ("" for the built-in one).
    pub typst_version: String,
}

/// What a project with this main file converts to, if anything: LaTeX to Typst, Typst to LaTeX
/// ([`target_label`] words the menu item).
pub fn target_for(main_file: &str) -> Option<Target> {
    let ext = std::path::Path::new(main_file)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "tex" | "ltx" => Some(Target::Typst),
        "typ" => Some(Target::Latex),
        _ => None,
    }
}

/// The convert menu item's words for converting to `to`.
pub fn target_label(to: Target) -> Key {
    match to {
        Target::Typst => Key::ConvertMenuToTypst,
        Target::Latex => Key::ConvertMenuToLatex,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConvertEvent {
    Close,
    Open(PathBuf),
}

pub struct ConvertView {
    ask: ConvertAsk,
    steps: Vec<String>,
    running: bool,
    /// The sheet is shown (closing it while it runs leaves the result to a toast).
    shown: bool,
    error: Option<String>,
    made: Option<(PathBuf, String, Checks)>,
    /// The quick model, when it's set up (read when the sheet opens), and the tidying skill.
    model: Option<LlmConfig>,
    skill: TidySkill,
    /// "Tidy flagged parts with the AI model", off by default.
    tidy_on: bool,
    /// What the tidying did; its `changes` are the edits not yet reviewed.
    tidy: Option<Tidy>,
    review: Option<TidyReview>,
}

impl EventEmitter<ConvertEvent> for ConvertView {}

/// One step joins the list, or takes the place of the same step's last count ("Pictures (2 of 3)").
pub fn add_step(steps: &mut Vec<String>, step: &str) {
    let head = |s: &str| s.split(" (").next().unwrap_or(s).to_owned();
    if steps.last().is_some_and(|last| head(last) == head(step)) {
        steps.pop();
    }
    steps.push(step.to_owned());
}

/// A count as a whole phrase: `one` for exactly one, else `many` with `{count}` filled.
fn plural(locale: Locale, n: usize, one: Key, many: Key) -> String {
    if n == 1 {
        one.text(locale).to_owned()
    } else {
        many.fill(locale, &[("count", &n)])
    }
}

/// A float kind's words (one, many, the kind before a colon); `None` for one this list doesn't know.
fn float_words(kind: &str) -> Option<(Key, Key, Key)> {
    Some(match kind {
        "figure" => (
            Key::ConvertFigureOne,
            Key::ConvertFigureMany,
            Key::ConvertFigures,
        ),
        "subfigure" => (
            Key::ConvertSubfigureOne,
            Key::ConvertSubfigureMany,
            Key::ConvertSubfigures,
        ),
        "table" => (
            Key::ConvertTableOne,
            Key::ConvertTableMany,
            Key::ConvertTables,
        ),
        "listing" => (
            Key::ConvertListingOne,
            Key::ConvertListingMany,
            Key::ConvertListings,
        ),
        "algorithm" => (
            Key::ConvertAlgorithmOne,
            Key::ConvertAlgorithmMany,
            Key::ConvertAlgorithms,
        ),
        "theorem" => (
            Key::ConvertTheoremOne,
            Key::ConvertTheoremMany,
            Key::ConvertTheorems,
        ),
        _ => return None,
    })
}

/// A conversion step as `spectrum_convert` names it, in the UI's words ("Pictures (2 of 3)").
pub fn step_label(step: &str, locale: Locale) -> String {
    let counted = |rest: &str, tail: &str| -> Option<(usize, usize)> {
        let (done, count) = rest.strip_suffix(tail)?.split_once(" of ")?;
        Some((done.parse().ok()?, count.parse().ok()?))
    };
    let fill = |key: Key, (done, count): (usize, usize)| {
        key.fill(locale, &[("done", &done), ("count", &count)])
    };
    match step {
        "Reading" => Key::ConvertStepReading.text(locale).to_owned(),
        "Converting" => Key::ConvertStepConverting.text(locale).to_owned(),
        "Checking" => Key::ConvertStepChecking.text(locale).to_owned(),
        _ => {
            if let Some(n) = step
                .strip_prefix("Pictures (")
                .and_then(|r| counted(r, ")"))
            {
                fill(Key::ConvertStepPictures, n)
            } else if let Some(n) = step
                .strip_prefix("Tidying (")
                .and_then(|r| counted(r, " regions)"))
            {
                fill(Key::ConvertStepTidying, n)
            } else {
                step.to_owned()
            }
        }
    }
}

/// What a tidying run did, in a line (`Tidy::summary` in the UI's words).
pub fn tidy_line(tidy: &Tidy, locale: Locale) -> String {
    let done = tidy
        .regions
        .iter()
        .filter(|r| r.result == spectrum_convert::tidy::TidyResult::Replaced)
        .count();
    let asked = tidy.regions.len();
    let parts = plural(
        locale,
        asked,
        Key::ConvertFlaggedOne,
        Key::ConvertFlaggedMany,
    );
    let kept = asked - done;
    let key = match (kept > 0, tidy.left > 0) {
        (false, false) => Key::ConvertTidied,
        (true, false) => Key::ConvertTidiedSomeKept,
        (false, true) => Key::ConvertTidiedSomeLeft,
        (true, true) => Key::ConvertTidiedKeptAndLeft,
    };
    let line = key.fill(
        locale,
        &[
            ("done", &done),
            ("parts", &parts),
            ("kept", &kept),
            ("left", &tidy.left),
        ],
    );
    match &tidy.error {
        Some(error) => Key::ConvertTidyStopped.fill(locale, &[("line", &line), ("error", error)]),
        None => line,
    }
}

/// How many missing words the sheet lists.
const LOST_SHOWN: usize = 12;

/// The checks as lines (2.8's `checkLines`): what came through of the original, each counted in both.
pub fn check_lines(checks: &Checks, locale: Locale) -> Vec<String> {
    let kept = |source: usize, kept: usize, none: Key, some: Key| {
        if source == 0 {
            none.text(locale).to_owned()
        } else {
            some.fill(locale, &[("kept", &kept), ("source", &source)])
        }
    };
    let unknown = |n: Option<usize>| {
        n.map_or_else(
            || Key::ConvertUnknown.text(locale).to_owned(),
            |n| n.to_string(),
        )
    };
    let eq = &checks.equations;
    let source = eq.source.unwrap_or(0);
    let mut equations = plural(
        locale,
        source,
        Key::ConvertEquationsOne,
        Key::ConvertEquationsMany,
    );
    if eq.output != eq.source {
        equations = Key::ConvertEquationsAfter.fill(
            locale,
            &[("equations", &equations), ("after", &unknown(eq.output))],
        );
    }
    let floats: Vec<String> = checks
        .floats_in_order()
        .into_iter()
        .filter(|(_, f)| f.source.unwrap_or(0) > 0 || f.output.unwrap_or(0) > 0)
        .map(|(kind, f)| {
            let words = float_words(kind);
            if f.output == f.source {
                let n = f.source.unwrap_or(0);
                match words {
                    Some((one, many, _)) => plural(locale, n, one, many),
                    None => format!("{n} {kind}"),
                }
            } else {
                let kinds =
                    words.map_or_else(|| kind.to_owned(), |(_, _, k)| k.text(locale).into());
                Key::ConvertFloatsBeforeAfter.fill(
                    locale,
                    &[
                        ("kinds", &kinds),
                        ("before", &unknown(f.source)),
                        ("after", &unknown(f.output)),
                    ],
                )
            }
        })
        .collect();
    let compiles = if checks.compiles {
        Key::ConvertCompiles.text(locale).to_owned()
    } else {
        let first = checks
            .diagnostics
            .iter()
            .find(|d| d.severity == "error")
            .map_or(Key::ConvertSeeLogs.text(locale), |d| d.message.as_str());
        Key::ConvertNotCompiling.fill(locale, &[("first", &first)])
    };
    let lost = &checks.words.lost;
    // never "100 per cent" with a word missing
    let percent = checks.words.coverage * 100.;
    let percent = if lost.is_empty() {
        percent.round()
    } else {
        percent.floor().min(99.)
    };
    let mut lines = vec![
        compiles,
        kept(
            checks.labels.source,
            checks.labels.kept,
            Key::ConvertNoLabels,
            Key::ConvertLabelsKept,
        ),
        kept(
            checks.references.source,
            checks.references.kept,
            Key::ConvertNoReferences,
            Key::ConvertReferencesKept,
        ),
        kept(
            checks.citations.source,
            checks.citations.kept,
            Key::ConvertNoCitations,
            Key::ConvertCitationsKept,
        ),
        equations,
        if floats.is_empty() {
            Key::ConvertNoFloats.text(locale).to_owned()
        } else {
            floats.join(Key::ConvertListSeparator.text(locale))
        },
        Key::ConvertWords.fill(locale, &[("percent", &percent)]),
    ];
    if !lost.is_empty() {
        let mut words = lost
            .iter()
            .take(LOST_SHOWN)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(Key::ConvertListSeparator.text(locale));
        if lost.len() > LOST_SHOWN {
            words.push('…');
        }
        lines.push(Key::ConvertWordsLost.fill(locale, &[("words", &words)]));
    }
    lines
}

fn names(to: Target) -> (&'static str, &'static str) {
    match to {
        Target::Typst => ("Typst", "LaTeX"),
        Target::Latex => ("LaTeX", "Typst"),
    }
}

impl ConvertView {
    /// The sheet, reading off the UI thread whether the quick model is set up (the tidying switch shows only
    /// then).
    pub fn new(ask: ConvertAsk, cx: &mut Context<Self>) -> Self {
        if let Some(paths) = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()) {
            let found = cx
                .background_executor()
                .spawn(async move { (tidy::quick_model(&paths), tidy::skill(&paths)) });
            cx.spawn(async move |this, cx| {
                let (model, skill) = found.await;
                let _ = this.update(cx, |this, cx| {
                    this.model = model;
                    this.skill = skill;
                    cx.notify();
                });
            })
            .detach();
        }
        Self {
            ask,
            steps: Vec::new(),
            running: false,
            shown: true,
            error: None,
            made: None,
            model: None,
            skill: TidySkill::default(),
            tidy_on: false,
            tidy: None,
            review: None,
        }
    }

    /// What the AI tidying did, once it ran.
    pub fn tidy(&self) -> Option<&Tidy> {
        self.tidy.as_ref()
    }

    /// Sets the quick model the tidying uses and the switch (snapshots, and a test without settings).
    pub fn set_tidy(&mut self, model: Option<LlmConfig>, on: bool, cx: &mut Context<Self>) {
        self.model = model;
        self.tidy_on = on;
        cx.notify();
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn steps(&self) -> &[String] {
        &self.steps
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The new project's folder, once made.
    pub fn made(&self) -> Option<&PathBuf> {
        self.made.as_ref().map(|(root, _, _)| root)
    }

    /// Convert: on the Tokio runtime, the steps coming back as they start.
    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        self.running = true;
        self.error = None;
        self.steps.clear();
        cx.notify();
        let Some(paths) = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()) else {
            self.running = false;
            self.error = Some(tr(cx, Key::ConvertFoldersUnknown).into());
            return;
        };
        let toolchain = crate::workspace::toolchain(cx);
        let locale = locale(cx);
        let ask = self.ask.clone();
        let (target, _) = names(ask.to);
        // the tidying, when it's on and the quick model set up
        let tidying = self
            .model
            .clone()
            .filter(|_| self.tidy_on)
            .map(|model| (model, self.skill.clone()));
        self.tidy = None;
        self.review = None;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let pump = cx.spawn(async move |this, cx| {
            while let Some(step) = rx.recv().await {
                let sent = this.update(cx, |this, cx| {
                    add_step(&mut this.steps, &step);
                    cx.notify();
                });
                if sent.is_err() {
                    break;
                }
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let made = match toolchain.await {
                None => {
                    // the steps' pump ends with the sender
                    drop(tx);
                    Err(Key::ConvertNoEngines.text(locale).to_owned())
                }
                Some(toolchain) => {
                    let options = ConvertOptions {
                        toolchain: (*toolchain).clone(),
                        engine: ask.engine,
                        typst_version: ask.typst_version.clone(),
                        font_dirs: bundled_cjk_fonts().into_iter().collect(),
                        today: chrono::Local::now().format("%Y-%m-%d").to_string(),
                    };
                    spawn_tokio(async move {
                        let on_step = move |step: &str| {
                            let _ = tx.send(step.to_owned());
                        };
                        let made = spectrum_convert::convert_project(
                            &paths, &ask.root, &ask.doc, ask.to, &options, &on_step,
                        )
                        .await
                        .map_err(|e| e.to_string())?;
                        let regions = &made.conversion.regions;
                        let Some((model, skill)) = tidying.filter(|_| !regions.is_empty()) else {
                            return Ok((made, None));
                        };
                        let request = TidyRequest {
                            root: &made.root,
                            main_file: &made.conversion.main_file,
                            regions,
                            to: ask.to,
                            options: &options,
                            skill: &skill,
                            model: &model.model,
                            token_limit: TOKEN_LIMIT,
                            conversion: Some(&made.conversion),
                        };
                        let tidy = tidy_regions(&request, &*tidy::ask(model.clone()), &on_step)
                            .await
                            .unwrap_or_else(|err| Tidy {
                                error: Some(err.to_string()),
                                ..Tidy::default()
                            });
                        Ok((made, Some(tidy)))
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
                }
            };
            pump.await;
            // the sheet closed while it ran (and its view went): a toast says how it went
            let shown = this.read_with(cx, |this, _| this.shown).unwrap_or(false);
            if shown {
                let _ = this.update(cx, |this, cx| this.finished(made, cx));
            } else {
                let _ = cx.update(|window, cx| {
                    let (notice, tone) = match made {
                        // the AI's edits are reviewed in the sheet, which is gone
                        Ok((p, Some(t))) if !t.changes.is_empty() => (
                            UserNotice::new(
                                Key::ConvertMadeToast.fill(locale, &[("name", &p.meta.name)]),
                                Key::ConvertEditsNotKept.text(locale),
                            ),
                            Tone::Success,
                        ),
                        Ok((p, _)) => (
                            UserNotice::new(
                                Key::ConvertMadeToast.fill(locale, &[("name", &p.meta.name)]),
                                "",
                            ),
                            Tone::Success,
                        ),
                        Err(err) => (
                            UserNotice::new(
                                Key::ConvertCouldntMake.fill(locale, &[("target", &target)]),
                                err,
                            ),
                            Tone::Error,
                        ),
                    };
                    show_notice(window, cx, &notice, tone);
                });
            }
        })
        .detach();
    }

    fn finished(
        &mut self,
        made: Result<(ConvertedProject, Option<Tidy>), String>,
        cx: &mut Context<Self>,
    ) {
        self.running = false;
        match made {
            Ok((p, tidy)) => {
                self.made = Some((p.root, p.meta.name, p.conversion.checks));
                self.tidy = tidy;
            }
            Err(err) => self.error = Some(err),
        }
        cx.notify();
    }

    /// Shows what a tidying did after [`Self::show_result`], without running one (snapshots).
    pub fn show_tidy(&mut self, tidy: Tidy, cx: &mut Context<Self>) {
        self.tidy = Some(tidy);
        cx.notify();
    }

    /// Shows a finished conversion's steps and result without running one (snapshots).
    pub fn show_result(
        &mut self,
        steps: &[&str],
        made: Result<(PathBuf, String, Checks), String>,
        cx: &mut Context<Self>,
    ) {
        self.steps = steps.iter().map(|s| (*s).to_owned()).collect();
        self.running = false;
        match made {
            Ok(m) => self.made = Some(m),
            Err(err) => self.error = Some(err),
        }
        cx.notify();
    }

    /// Close or Cancel: a running conversion goes on and says how it went in a toast.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.shown = false;
        cx.emit(ConvertEvent::Close);
    }

    /// The sheet's panel, for the view that shows it.
    #[allow(
        clippy::too_many_lines,
        reason = "the sheet before and after, in one place"
    )]
    pub fn sheet(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(review) = &self.review {
            return Self::review_sheet(review, cx);
        }
        let theme = cx.global::<SpectrumTheme>().clone();
        let (target, source) = names(self.ask.to);
        let hint = |text: String| {
            div()
                .px(px(20.))
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(theme.text_secondary)
                .child(text)
        };
        let log = |lines: Vec<String>| {
            div()
                .mx(px(20.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(10.))
                .border_1()
                .border_color(theme.bg_code_border)
                .bg(theme.bg_code)
                .font_family(editor_font_family())
                .text_size(px(11.5))
                .line_height(px(17.))
                .text_color(theme.text)
                .children(lines.into_iter().map(|l| div().child(l)))
        };
        let mut body = div().pb(px(4.)).flex().flex_col().gap(px(10.));
        let title: SharedString;
        let mut buttons: Vec<AnyElement> = Vec::new();
        if let Some((root, name, checks)) = &self.made {
            let locale = locale(cx);
            title = tr_fill(cx, Key::ConvertMadeTitle, &[("name", name)]).into();
            body = body.child(log(check_lines(checks, locale))).child(hint(
                tr(
                    cx,
                    if checks.ok {
                        Key::ConvertDoneAll
                    } else {
                        Key::ConvertDoneSome
                    },
                )
                .to_owned(),
            ));
            let changes = self.tidy.as_ref().is_some_and(|t| !t.changes.is_empty());
            if let Some(tidy) = &self.tidy {
                let line = tidy_line(tidy, locale);
                body = body.child(hint(if changes {
                    Key::ConvertTidyReview.fill(locale, &[("line", &line)])
                } else {
                    line
                }));
            }
            let root = root.clone();
            buttons.push(
                PillButton::secondary("convert-close", tr(cx, Key::ConvertClose))
                    .on_click(cx.listener(|this, _, _, cx| this.close(cx)))
                    .into_any_element(),
            );
            if changes {
                buttons.push(
                    PillButton::secondary("convert-review", tr(cx, Key::ConvertReviewEdits))
                        .on_click(cx.listener(|this, _, _, cx| this.open_review(cx)))
                        .into_any_element(),
                );
            }
            buttons.push(
                PillButton::primary("convert-open", tr(cx, Key::ConvertOpenNew))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(ConvertEvent::Open(root.clone()));
                    }))
                    .into_any_element(),
            );
        } else {
            title = tr_fill(cx, Key::ConvertAskTitle, &[("target", &target)]).into();
            let intro = if self.ask.to == Target::Latex {
                Key::ConvertIntroLatex
            } else {
                Key::ConvertIntro
            };
            body = body.child(hint(tr_fill(
                cx,
                intro,
                &[("target", &target), ("source", &source)],
            )));
            if let Some(row) = self.tidy_row(&theme, cx) {
                body = body.child(row);
            }
            if !self.steps.is_empty() {
                let last = self.steps.len() - 1;
                body = body.child(log(self
                    .steps
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let mark = if i < last {
                            "✓"
                        } else if self.running {
                            "…"
                        } else if self.error.is_some() {
                            "✗"
                        } else {
                            "✓"
                        };
                        format!("{mark} {}", step_label(s, locale(cx)))
                    })
                    .collect()));
            }
            buttons.push(
                PillButton::secondary(
                    "convert-cancel",
                    tr(
                        cx,
                        if self.running {
                            Key::ConvertClose
                        } else {
                            Key::ConvertCancel
                        },
                    ),
                )
                .on_click(cx.listener(|this, _, _, cx| this.close(cx)))
                .into_any_element(),
            );
            buttons.push(
                PillButton::primary(
                    "convert-go",
                    tr(
                        cx,
                        if self.running {
                            Key::ConvertConverting
                        } else {
                            Key::ConvertGo
                        },
                    ),
                )
                .disabled(self.running)
                .on_click(cx.listener(|this, _, window, cx| this.start(window, cx)))
                .into_any_element(),
            );
        }
        if let Some(err) = &self.error {
            body = body.child(
                div()
                    .px(px(20.))
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(theme.red_text())
                    .child(icon(SpectrumIcon::Logs, 12., theme.red))
                    .child(div().flex_1().min_w_0().child(err.clone())),
            );
            // no pandoc, or too old: Settings › Engines downloads it
            if err.to_lowercase().contains("pandoc") {
                body = body.child(
                    div().px(px(20.)).flex().child(
                        PillButton::secondary("convert-pandoc", tr(cx, Key::ConvertDownloadPandoc))
                            .on_click(|_, window, cx| {
                                window.dispatch_action(
                                    Box::new(OpenSettingsPane {
                                        pane: Pane::Engines,
                                    }),
                                    cx,
                                );
                            }),
                    ),
                );
            }
        }
        let this = cx.entity().downgrade();
        let dismiss = move |_: &mut Window, cx: &mut App| {
            let _ = this.update(cx, Self::close);
        };
        sheet(
            "convert-sheet",
            &theme,
            500.,
            title,
            dismiss,
            body.child(sheet_actions(buttons)),
        )
        .into_any_element()
    }
}

impl Render for ConvertView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sheet(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectrum_convert::{Count, LabelCheck, UseCheck, WordCheck};

    #[test]
    fn the_menu_offers_the_other_language_and_steps_replace_their_counts() {
        assert_eq!(target_for("main.tex"), Some(Target::Typst));
        assert_eq!(target_for("thesis/Main.LTX"), Some(Target::Typst));
        assert_eq!(target_for("main.typ"), Some(Target::Latex));
        assert_eq!(target_for("notes.md"), None);
        let mut steps = Vec::new();
        for s in [
            "Reading",
            "Pictures (1 of 3)",
            "Pictures (2 of 3)",
            "Checking",
        ] {
            add_step(&mut steps, s);
        }
        assert_eq!(steps, ["Reading", "Pictures (2 of 3)", "Checking"]);
        // shown in the UI's words; one this list doesn't know as it came
        assert_eq!(
            step_label("Pictures (2 of 3)", Locale::ZhTw),
            "圖片（2／3）"
        );
        assert_eq!(
            step_label("Tidying (1 of 4 regions)", Locale::EnAu),
            "Tidying (1 of 4 regions)"
        );
        assert_eq!(step_label("Something new", Locale::ZhTw), "Something new");
    }

    #[test]
    fn the_checks_read_as_2_8_says_them() {
        let mut checks = Checks {
            compiles: true,
            labels: LabelCheck {
                source: 4,
                kept: 4,
                ..LabelCheck::default()
            },
            references: UseCheck::default(),
            citations: UseCheck {
                source: 3,
                kept: 2,
                ..UseCheck::default()
            },
            equations: Count {
                source: Some(2),
                output: Some(2),
            },
            words: WordCheck {
                coverage: 0.987,
                ..WordCheck::default()
            },
            ..Checks::default()
        };
        checks.floats.insert(
            "figure".into(),
            Count {
                source: Some(1),
                output: Some(1),
            },
        );
        assert_eq!(
            check_lines(&checks, Locale::EnAu),
            [
                "It compiles.",
                "4 of 4 labels kept",
                "No references",
                "2 of 3 citations kept",
                "2 numbered equations",
                "1 figure",
                "99 per cent of the words",
            ]
        );
        checks.words.coverage = 0.998;
        checks.words.lost = vec!["source".into(), "bureau".into()];
        assert_eq!(
            check_lines(&checks, Locale::EnAu)[6..],
            ["99 per cent of the words", "Missing words: source, bureau"]
        );
    }

    #[test]
    fn a_reviewed_edit_is_written_only_as_it_is_accepted() {
        use spectrum_convert::tidy::FileChange;
        let change = FileChange {
            file: "main.typ".into(),
            original: "a\nb\nc\nd\n".into(),
            proposed: "a\nB\nc\nD\n".into(),
        };
        // the first change accepted is written; the second waits
        let (write, left) = settle_change(&change, Some(0), true);
        assert_eq!(write.as_deref(), Some("a\nB\nc\nd\n"));
        let left = left.unwrap();
        assert_eq!(
            (left.original.as_str(), left.proposed.as_str()),
            ("a\nB\nc\nd\n", "a\nB\nc\nD\n")
        );
        // rejected, nothing is written and nothing is left
        assert_eq!(settle_change(&left, Some(0), false), (None, None));
        // a file's changes all at once
        assert_eq!(
            settle_change(&change, None, true),
            (Some("a\nB\nc\nD\n".to_owned()), None)
        );
        assert_eq!(settle_change(&change, None, false), (None, None));
    }
}
