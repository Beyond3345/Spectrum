//! Review drawn in Blueprint 7's language: flat rows on the subtle surface with 8 px corners, each its name in
//! bold with a few words in brackets and its status at the right in the plan's sage (Pass), ochre (warnings) or
//! rose (errors), always with a word; a row opens onto what it checks and its results.

use std::fmt::Write as _;

use gpui_kit::{
    AnyElement, Context, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::*, px,
};
use spectrum_references::review::{
    AiFinding, AiSeverity, CheckRow, CheckStatus, Finding, Group, Severity, check_head, exist_id,
    score_line,
};
use spectrum_theme::{Calm, SpectrumTheme, ToolbarSlot, ToolsTab, editor_font_family};
use spectrum_ui::IconLabel as _;
use spectrum_ui::{Icon, IconName, SpectrumIcon, icon, sheet, toggle};

use super::{Check, ReviewEvent, ReviewPanel, Tone, checks_for, count_of, is_latex, tone_of};
use crate::tags::{Look, tag};
use spectrum_i18n::research::Key as R;
use spectrum_i18n::{Locale, Message as _};
use spectrum_ui::{tr, tr_fill};

fn calm_of(check: Check, theme: &SpectrumTheme) -> Calm {
    let slot = match check {
        Check::Group(Group::Compile) => ToolbarSlot::Insights,
        Check::Group(Group::References) => ToolbarSlot::Grammar,
        Check::Verify => ToolbarSlot::Jyutping,
        Check::Group(Group::Privacy) => ToolbarSlot::Tools,
        Check::Group(Group::Submission) => ToolbarSlot::Figure,
        Check::Group(Group::Accessibility) => ToolbarSlot::Agent,
        Check::Ai => ToolbarSlot::Assistant,
    };
    theme.toolbar(slot)
}

fn icon_of(check: Check) -> Icon {
    match check {
        Check::Group(Group::Compile) => SpectrumIcon::Compile.into(),
        Check::Group(Group::References) => SpectrumIcon::FileBib.into(),
        Check::Verify => IconName::BadgeCheck.into(),
        Check::Group(Group::Privacy) => IconName::Lock.into(),
        Check::Group(Group::Submission) => IconName::Send.into(),
        Check::Group(Group::Accessibility) => IconName::Glasses.into(),
        Check::Ai => IconName::Sparkles.into(),
    }
}

/// Blueprint 7's status colours: sage for Pass, ochre for warnings, rose for errors.
fn tone_colour(tone: Tone, theme: &SpectrumTheme) -> Hsla {
    match tone {
        Tone::Pass => theme.tools_tab(ToolsTab::Review).text,
        Tone::Warn => theme.toolbar(ToolbarSlot::Table).text,
        Tone::Fail => theme.toolbar(ToolbarSlot::Insert).text,
        Tone::Quiet => theme.text_tertiary,
    }
}

fn severity_tone(severity: Severity) -> Tone {
    match severity {
        Severity::Error => Tone::Fail,
        Severity::Warning => Tone::Warn,
        Severity::Info => Tone::Quiet,
    }
}

fn ai_tone(severity: AiSeverity) -> Tone {
    match severity {
        AiSeverity::Major => Tone::Fail,
        AiSeverity::Minor => Tone::Warn,
        AiSeverity::Note => Tone::Quiet,
    }
}

fn check_tone(status: CheckStatus, locale: Locale) -> (Tone, &'static str) {
    let (tone, word) = match status {
        CheckStatus::Retracted => (Tone::Fail, R::ReviewRetracted),
        CheckStatus::NotFound => (Tone::Fail, R::ReviewNotFound),
        CheckStatus::Differs => (Tone::Warn, R::ReviewDiffers),
        CheckStatus::Unchecked => (Tone::Quiet, R::ReviewNotChecked),
        CheckStatus::Found => (Tone::Pass, R::ReviewFound),
    };
    (tone, word.text(locale))
}

fn severity_word(severity: Severity, locale: Locale) -> &'static str {
    match severity {
        Severity::Error => R::ReviewSeverityError,
        Severity::Warning => R::ReviewSeverityWarning,
        Severity::Info => R::ReviewSeverityNote,
    }
    .text(locale)
}

/// An AI point's severity: its heading over the list (`plural`), or the word on its row.
fn ai_word(severity: AiSeverity, plural: bool, locale: Locale) -> &'static str {
    match severity {
        AiSeverity::Major => R::ReviewSeverityMajor,
        AiSeverity::Minor => R::ReviewSeverityMinor,
        AiSeverity::Note if plural => R::ReviewSeverityNotes,
        AiSeverity::Note => R::ReviewSeverityNote,
    }
    .text(locale)
}

/// Verify citations' status: "1 retracted · 2 not found" (spectrum-references' `check_counts`, in words).
fn verify_counts(rows: &[&CheckRow], locale: Locale) -> Vec<String> {
    let n = |s: CheckStatus| rows.iter().filter(|r| r.status == s).count();
    [
        (
            n(CheckStatus::Retracted),
            R::ReviewCountRetracted,
            R::ReviewCountRetracted,
        ),
        (
            n(CheckStatus::NotFound),
            R::ReviewCountNotFound,
            R::ReviewCountNotFound,
        ),
        (
            n(CheckStatus::Differs),
            R::ReviewCountDiffersOne,
            R::ReviewCountDiffersMany,
        ),
        (
            n(CheckStatus::Unchecked),
            R::ReviewCountNotChecked,
            R::ReviewCountNotChecked,
        ),
        (
            n(CheckStatus::Found),
            R::ReviewCountFound,
            R::ReviewCountFound,
        ),
    ]
    .into_iter()
    .filter(|(count, _, _)| *count > 0)
    .map(|(count, one, many)| count_of(count, one, many, locale))
    .collect()
}

fn small(text: impl Into<SharedString>, colour: Hsla) -> gpui_kit::Div {
    div()
        .text_size(px(11.))
        .text_color(colour)
        .child(text.into())
}

/// "Review’s Compile and layout check found this error: … (main.tex:4)".
fn finding_line(f: &Finding) -> String {
    let place = f.place();
    let word = match f.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "note",
    };
    if place.is_empty() {
        format!("{word}: {}", f.message)
    } else {
        format!("{word}: {} ({place})", f.message)
    }
}

fn ai_point(f: &AiFinding) -> String {
    let mut s = format!("- {} ({})", f.severity.word(), f.category);
    if f.anchored {
        let _ = write!(s, " at {}, line {}", f.file, f.line);
    }
    if !f.quote.is_empty() {
        let _ = write!(s, ", on “{}”", f.quote);
    }
    let _ = write!(s, ": {}", f.issue);
    if !f.suggestion.is_empty() {
        let _ = write!(s, " Suggested: {}", f.suggestion);
    }
    s
}

impl ReviewPanel {
    /// The status line's counts: "2 errors · 6 warnings · 3 major · 9 minor" (spectrum-references'
    /// `counts_line`, in words; the AI's only once it has reviewed).
    fn counts_line(&self, locale: Locale) -> String {
        let hidden = &self.kept.dismissed;
        let results = &self.kept.results;
        let count = |s| {
            Group::ALL
                .iter()
                .filter_map(|g| results.groups.get(g))
                .flat_map(|r| &r.findings)
                .filter(|f| f.severity == s && !hidden.contains(&f.id()))
                .count()
        };
        let mut out = vec![
            count_of(
                count(Severity::Error),
                R::ReviewErrorOne,
                R::ReviewErrorMany,
                locale,
            ),
            count_of(
                count(Severity::Warning),
                R::ReviewWarningOne,
                R::ReviewWarningMany,
                locale,
            ),
        ];
        if let Some(Ok(review)) = &results.ai {
            for (s, key) in [
                (AiSeverity::Major, R::ReviewMajorCount),
                (AiSeverity::Minor, R::ReviewMinorCount),
            ] {
                let n = review
                    .findings
                    .iter()
                    .filter(|f| f.severity == s && !hidden.contains(&f.id()))
                    .count();
                out.push(count_of(n, key, key, locale));
            }
        }
        out.join(" · ")
    }

    fn pill(
        id: impl Into<gpui_kit::ElementId>,
        label: impl Into<SharedString>,
        look: Look,
        theme: &SpectrumTheme,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        tag(id, label, look, theme)
    }

    fn top_bar(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let review = theme.tools_tab(ToolsTab::Review);
        let busy = self.is_running();
        let any = !self.kept.results.is_empty();
        let run_all = self.run_all_checks();
        let title = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text)
                    .child(tr(cx, R::ReviewTitle)),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_family(editor_font_family())
                    .text_size(px(11.))
                    .text_color(theme.text_secondary)
                    .child(
                        self.doc
                            .clone()
                            .unwrap_or_else(|| tr(cx, R::ReviewNoDocument).into()),
                    ),
            );
        let reset = Self::pill("review-reset", tr(cx, R::ReviewReset), Look::Plain, theme)
            .when(busy || !any, |d| d.opacity(0.45))
            .when(!busy && any, |d| {
                d.on_click(cx.listener(|this, _, _, cx| this.reset(cx)))
            });
        let go = if busy {
            Self::pill("review-run-all", "", Look::Tint(review), theme)
                .child(icon(IconName::Square, 10., review.fg))
                .child(tr(cx, R::ReviewStop))
                .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
        } else {
            Self::pill("review-run-all", "", Look::Tint(review), theme)
                .child(icon(IconName::Play, 10., review.fg))
                .child(tr(cx, R::ReviewRunAll))
                .when(run_all.is_empty(), |d| d.opacity(0.45))
                .when(!run_all.is_empty(), |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| {
                        this.run(run_all.clone(), cx);
                    }))
                })
        };
        div()
            .flex_none()
            .px(px(8.))
            .pt(px(6.))
            .pb(px(2.))
            .flex()
            .items_center()
            .gap(px(5.))
            .child(title)
            .child(reset)
            .child(go)
    }

    fn status_line(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let last = self.kept.last.as_ref()?;
        let iso = last.at.format("%Y-%m-%dT%H:%M:%S").to_string();
        let mut when = crate::home::time_ago(&iso, std::time::SystemTime::now());
        if when == "Just now" {
            when = "just now".into();
        }
        let mut parts = vec![tr_fill(cx, R::ReviewLastRun, &[("when", &when)])];
        if self.doc.as_deref() != Some(last.doc.as_str()) {
            parts.push(last.doc.clone());
        }
        if last.changed {
            parts.push(tr(cx, R::ReviewSourceChanged).into());
        }
        parts.push(self.counts_line(spectrum_ui::locale(cx)));
        Some(
            div()
                .flex_none()
                .px(px(8.))
                .py(px(2.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .child(parts.join(" · ")),
                )
                .child(
                    Self::pill("review-copy", "", Look::Plain, theme)
                        .child(icon(IconName::Copy, 11., theme.text_secondary))
                        .child(tr(cx, R::ReviewCopyReport))
                        .on_click(cx.listener(|this, _, window, cx| this.copy_report(window, cx))),
                )
                .into_any_element(),
        )
    }

    fn copy_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(last) = &self.kept.last else { return };
        let at = last
            .at
            .with_timezone(&chrono::Local)
            .format("%-d/%m/%Y, %-I:%M %P")
            .to_string();
        let text = self
            .kept
            .results
            .report(&last.doc, &at, &self.kept.dismissed);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
        let notice = spectrum_core::UserNotice::new(tr(cx, R::ReviewCopiedReport), "");
        spectrum_ui::show_notice(window, cx, &notice, spectrum_ui::Tone::Success);
    }

    /// The row's status: its words and tone.
    pub(crate) fn status(&self, check: Check, locale: Locale) -> Option<(String, Tone)> {
        let hidden = &self.kept.dismissed;
        let failed = || Some((R::ReviewFailed.text(locale).into(), Tone::Fail));
        let pass = || (R::ReviewPass.text(locale).into(), Tone::Pass);
        match check {
            Check::Group(g) => self.group_status(g, locale),
            Check::Verify => match self.kept.results.exist.as_ref()? {
                Err(_) => failed(),
                Ok(v) => {
                    let shown: Vec<&CheckRow> = v
                        .rows
                        .iter()
                        .filter(|r| !hidden.contains(&exist_id(r)))
                        .collect();
                    let counts = verify_counts(&shown, locale);
                    let errors = shown
                        .iter()
                        .filter(|r| r.status == CheckStatus::Retracted)
                        .count();
                    let warnings = shown
                        .iter()
                        .filter(|r| r.status != CheckStatus::Found)
                        .count();
                    Some(if counts.is_empty() {
                        pass()
                    } else {
                        (counts.join(" · "), tone_of(errors, warnings))
                    })
                }
            },
            Check::Ai => match self.kept.results.ai.as_ref()? {
                Err(_) => failed(),
                Ok(review) => {
                    let shown: Vec<&AiFinding> = review
                        .findings
                        .iter()
                        .filter(|f| !hidden.contains(&f.id()))
                        .collect();
                    let counts: Vec<String> = AiSeverity::ALL
                        .iter()
                        .filter_map(|&s| {
                            let n = shown.iter().filter(|f| f.severity == s).count();
                            (n > 0).then(|| match s {
                                AiSeverity::Note => {
                                    count_of(n, R::ReviewNoteOne, R::ReviewNoteMany, locale)
                                }
                                AiSeverity::Major => {
                                    count_of(n, R::ReviewMajorCount, R::ReviewMajorCount, locale)
                                }
                                AiSeverity::Minor => {
                                    count_of(n, R::ReviewMinorCount, R::ReviewMinorCount, locale)
                                }
                            })
                        })
                        .collect();
                    let warnings = shown
                        .iter()
                        .filter(|f| f.severity != AiSeverity::Note)
                        .count();
                    Some(if counts.is_empty() {
                        pass()
                    } else {
                        (counts.join(" · "), tone_of(0, warnings))
                    })
                }
            },
        }
    }

    fn has_result(&self, check: Check) -> bool {
        match check {
            Check::Group(g) => self.kept.results.groups.contains_key(&g),
            Check::Verify => self.kept.results.exist.is_some(),
            Check::Ai => self.kept.results.ai.is_some(),
        }
    }

    #[allow(clippy::too_many_lines, reason = "one row: its head, step and body")]
    fn row(
        &self,
        ix: usize,
        check: Check,
        doc: &str,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let calm = calm_of(check, theme);
        let running = self.running(check);
        let has = self.has_result(check);
        let open = self.is_open(check) && has;
        let blocked = check == Check::Ai && !self.ai_ready;
        let locale = spectrum_ui::locale(cx);
        let (status, tone) = if running {
            (tr(cx, R::ReviewRunning).to_owned(), Tone::Quiet)
        } else {
            self.status(check, locale)
                .unwrap_or_else(|| (tr(cx, R::ReviewNotRun).into(), Tone::Quiet))
        };
        let colour = tone_colour(tone, theme);
        let hover = theme.bg_hover;
        let action = if running {
            Self::pill(
                ("review-stop", ix),
                tr(cx, R::ReviewStop),
                Look::Plain,
                theme,
            )
            .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
        } else {
            Self::pill(("review-run", ix), tr(cx, R::ReviewRun), Look::Plain, theme)
                .when(blocked || self.doc.is_none(), |d| d.opacity(0.45))
                .when(!blocked && self.doc.is_some(), |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| this.run(vec![check], cx)))
                })
        };
        let head = div()
            .id(("review-row", ix))
            .min_h(px(30.))
            .px(px(9.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .bg(theme.bg_subtle)
            .text_size(px(11.5))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(icon(icon_of(check), 13., calm.fg))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text)
                            .child(check.label(locale)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(theme.text_secondary)
                            .child(check.brief(doc, locale)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .max_w(px(220.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(colour)
                    .when(running, |d| {
                        d.child(icon(SpectrumIcon::Spinner, 11., theme.text_tertiary))
                    })
                    .when(tone == Tone::Pass, |d| {
                        d.child(icon(SpectrumIcon::Check, 11., colour))
                    })
                    .child(div().min_w_0().truncate().child(status)),
            )
            .child(icon(
                if open {
                    SpectrumIcon::ChevronDown
                } else {
                    SpectrumIcon::ChevronRight
                },
                11.,
                theme.text_tertiary,
            ))
            .child(action)
            .on_click(cx.listener(move |this, _, _, cx| {
                let open = this.is_open(check);
                this.set_open(check, !open, cx);
            }));
        let step = self.step(check).map(|s| {
            div()
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(5.))
                .child(icon(SpectrumIcon::Spinner, 11., theme.text_tertiary))
                .child(
                    small(s.to_owned(), theme.text_tertiary)
                        .min_w_0()
                        .truncate(),
                )
        });
        let body = (self.is_open(check)).then(|| self.body(check, doc, theme, cx));
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(head)
            .children(step)
            .children(body)
            .into_any_element()
    }

    /// What the row checks, its switch, and its results.
    fn body(
        &self,
        check: Check,
        doc: &str,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let locale = spectrum_ui::locale(cx);
        let tags = check
            .tags(doc, self.kept.accessibility_tags, locale)
            .into_iter()
            .map(|t| {
                div()
                    .flex_none()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(10.5))
                    .text_color(theme.text_tertiary)
                    .child(t)
            });
        let this = cx.entity().downgrade();
        let option = match check {
            Check::Group(Group::Privacy) => {
                Some((R::ReviewDoubleBlind.text(locale), self.kept.anonymous, true))
            }
            Check::Group(Group::Accessibility) => Some((
                R::ReviewTagsOption.text(locale),
                self.kept.accessibility_tags,
                false,
            )),
            _ => None,
        }
        .map(|(label, on, privacy)| {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(small(label, theme.text_secondary).flex_1().min_w_0())
                .child(toggle(
                    if privacy {
                        "review-anonymous"
                    } else {
                        "review-tags"
                    },
                    on,
                    label,
                    move |on, _, cx| {
                        let _ = this.update(cx, |this, cx| {
                            if privacy {
                                this.set_anonymous(*on, cx);
                            } else {
                                this.set_accessibility_tags(*on, cx);
                            }
                        });
                    },
                ))
        });
        let blocked = (check == Check::Ai && !self.ai_ready)
            .then(|| small(R::ReviewNeedsModel.text(locale), theme.text_secondary));
        let results: Option<AnyElement> = match check {
            Check::Group(g) => self.group_results(g, theme, cx),
            Check::Verify => self.verify_results(theme, cx),
            Check::Ai => self.ai_results(doc, theme, cx),
        };
        div()
            .pl(px(12.))
            .pr(px(4.))
            .pb(px(4.))
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(small(check.description(locale), theme.text_secondary))
            .child(div().flex().flex_wrap().gap(px(4.)).children(tags))
            .children(option)
            .children(blocked)
            .children(results)
    }

    /// A row's actions: Fix with AI (when it can), Send to agent (when there's something to send), Dismiss.
    fn actions(
        id: &str,
        fix: Option<ReviewEvent>,
        send: Option<String>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let hover = theme.bg_hover;
        let button = |key: String, glyph: IconName, tip: &'static str| {
            div()
                .id(SharedString::from(key))
                .flex_none()
                .size(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .icon_label(tip)
                .child(icon(glyph, 12., theme.text_tertiary))
        };
        let fix = fix.map(|event| {
            Self::pill(
                SharedString::from(format!("fix-{id}")),
                "",
                Look::Plain,
                theme,
            )
            .child(icon(IconName::Sparkles, 10., theme.text_secondary))
            .child(tr(cx, R::ReviewFixWithAi))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
        });
        let send = send.map(|text| {
            button(
                format!("send-{id}"),
                IconName::Send,
                tr(cx, R::ReviewSendToAgent),
            )
            .on_click(
                cx.listener(move |_, _, _, cx| cx.emit(ReviewEvent::SendToAgent(text.clone()))),
            )
        });
        let dismiss_id = id.to_owned();
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(3.))
            .children(fix)
            .children(send)
            .child(
                button(
                    format!("dismiss-{id}"),
                    IconName::X,
                    tr(cx, R::ReviewDismiss),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.dismiss(dismiss_id.clone(), cx))),
            )
    }

    /// One finding: its severity in words, the message, its place (a jump), its actions.
    #[allow(clippy::too_many_arguments, reason = "a row's parts")]
    fn finding_row(
        id: &str,
        tone: Tone,
        word: &str,
        message: Vec<AnyElement>,
        place: Option<(String, ReviewEvent)>,
        actions: impl IntoElement,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colour = tone_colour(tone, theme);
        let hover = theme.bg_hover;
        let place = place.map(|(label, event)| {
            div()
                .id(SharedString::from(format!("at-{id}")))
                .text_size(px(11.))
                .text_color(theme.text_tertiary)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(label)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
        });
        div()
            .px(px(9.))
            .py(px(6.))
            .flex()
            .items_start()
            .gap(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .text_size(px(11.5))
            .child(
                div()
                    .flex_none()
                    .w(px(66.))
                    .pt(px(1.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(div().size(px(7.)).rounded_full().bg(colour))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_secondary)
                            .child(word.to_owned()),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .text_color(theme.text)
                    .children(message)
                    .children(place),
            )
            .child(actions)
            .into_any_element()
    }

    fn place_event(f: &Finding, locale: Locale) -> Option<(String, ReviewEvent)> {
        match (&f.file, f.page) {
            (Some(file), _) => Some((
                f.place(),
                ReviewEvent::Jump {
                    file: file.clone(),
                    line: f.line.unwrap_or(1),
                },
            )),
            (None, Some(page)) => Some((
                R::ReviewPage.fill(locale, &[("page", &page)]),
                ReviewEvent::ShowPage(page),
            )),
            _ => None,
        }
    }

    fn group_results(
        &self,
        group: Group,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let result = self.kept.results.groups.get(&group)?;
        let locale = spectrum_ui::locale(cx);
        // the AI's prompts stay in English: the row's name in them is spectrum-references' own
        let label = group.label();
        let list: Vec<&Finding> = result
            .findings
            .iter()
            .filter(|f| !self.kept.dismissed.contains(&f.id()))
            .collect();
        let fixable: Vec<&Finding> = list.iter().copied().filter(|f| f.fixable).collect();
        let mut out: Vec<AnyElement> = Vec::new();
        let mut buttons: Vec<AnyElement> = Vec::new();
        if group == Group::Accessibility && result.pages.as_ref().is_some_and(|p| !p.is_empty()) {
            buttons.push(
                Self::pill("review-reader", "", Look::Plain, theme)
                    .child(icon(IconName::ScanEye, 11., theme.text_secondary))
                    .child(tr(cx, R::ReviewScreenReader))
                    .on_click(cx.listener(|this, _, _, cx| this.show_reader(Some(0), cx)))
                    .into_any_element(),
            );
        }
        if fixable.len() > 1 {
            let prompt = format!(
                "Review’s {label} checks found these problems:\n{}\nFix them in the source and propose patches that can be applied.",
                fixable
                    .iter()
                    .map(|f| format!("- {}", finding_line(f)))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            let event = ReviewEvent::Fix {
                prompt,
                file: fixable.iter().find_map(|f| f.file.clone()),
                line: fixable.iter().find_map(|f| f.line),
            };
            buttons.push(
                Self::pill(("review-fix-all", group as usize), "", Look::Plain, theme)
                    .child(icon(IconName::Sparkles, 10., theme.text_secondary))
                    .child(tr(cx, R::ReviewFixAll))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
                    .into_any_element(),
            );
        }
        if !buttons.is_empty() {
            out.push(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .children(buttons)
                    .into_any_element(),
            );
        }
        if let Some(gap) = &result.gap {
            out.push(small(gap.clone(), theme.text_secondary).into_any_element());
        }
        if list.is_empty() && result.gap.is_none() && result.waiting.is_none() {
            out.push(
                small(tr(cx, R::ReviewNoProblems), tone_colour(Tone::Pass, theme))
                    .into_any_element(),
            );
        }
        for f in list {
            let id = f.id();
            let fix = f.fixable.then(|| ReviewEvent::Fix {
                prompt: format!(
                    "Review’s {label} check found this {}. Fix it in the source and propose a patch that can be applied.",
                    finding_line(f)
                ),
                file: f.file.clone(),
                line: f.line,
            });
            let send = format!("Review’s {label} check found this {}", finding_line(f));
            let actions = Self::actions(&id, fix, Some(send), theme, cx);
            out.push(Self::finding_row(
                &id,
                severity_tone(f.severity),
                severity_word(f.severity, locale),
                vec![div().child(f.message.clone()).into_any_element()],
                Self::place_event(f, locale),
                actions,
                theme,
                cx,
            ));
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(5.))
                .children(out)
                .into_any_element(),
        )
    }

    #[allow(
        clippy::too_many_lines,
        reason = "each row's differences, notes and fix"
    )]
    fn verify_results(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let exist = self.kept.results.exist.as_ref()?;
        let locale = spectrum_ui::locale(cx);
        let verified = match exist {
            Err(e) => {
                return Some(small(e.clone(), tone_colour(Tone::Fail, theme)).into_any_element());
            }
            Ok(v) => v,
        };
        let mut out: Vec<AnyElement> = Vec::new();
        if !verified.read.is_empty() {
            out.push(small(verified.read.clone(), theme.text_secondary).into_any_element());
        }
        let shown: Vec<&CheckRow> = verified
            .rows
            .iter()
            .filter(|r| !self.kept.dismissed.contains(&exist_id(r)))
            .collect();
        let found = shown
            .iter()
            .filter(|r| r.status == CheckStatus::Found)
            .count();
        for r in shown.iter().filter(|r| r.status != CheckStatus::Found) {
            let id = exist_id(r);
            let (tone, word) = check_tone(r.status, locale);
            let mut lines = vec![div().child(check_head(r)).into_any_element()];
            for (field, bib, record) in &r.differences {
                lines.push(
                    small(
                        R::ReviewFieldDiffers.fill(
                            locale,
                            &[("field", field), ("bib", bib), ("record", record)],
                        ),
                        theme.text_secondary,
                    )
                    .into_any_element(),
                );
            }
            if let Some(n) = &r.retraction {
                lines.push(
                    small(
                        R::ReviewRetractionFrom
                            .fill(locale, &[("label", &n.label), ("source", &n.from)]),
                        theme.text_secondary,
                    )
                    .into_any_element(),
                );
            }
            if !r.note.is_empty() {
                lines.push(small(r.note.clone(), theme.text_secondary).into_any_element());
            }
            if let Some(read) = &r.read {
                lines.push(
                    small(
                        R::ReviewReadAt.fill(locale, &[("source", &read.from)]),
                        theme.text_tertiary,
                    )
                    .into_any_element(),
                );
            }
            let fix = (r.status == CheckStatus::Differs).then(|| {
                let record = serde_json::json!({
                    "differences": r.differences,
                    "record": r.record,
                    "readAt": r.read.as_ref().map(|x| x.url.clone()),
                });
                let from = r.read.as_ref().map(|x| x.from.clone()).unwrap_or_default();
                let fields: Vec<&str> = r.differences.iter().map(|d| d.0.as_str()).collect();
                ReviewEvent::Fix {
                    prompt: format!(
                        "Review’s Verify citations check looked up the .bib entry {} ({}:{}) at {from}: {} {} from the record. What was compared, and the record:\n{}\nCorrect the entry to match the record if it is the work cited; if it is not, say so and change nothing.",
                        r.key,
                        r.file,
                        r.line,
                        fields.join(", "),
                        if fields.len() > 1 { "differ" } else { "differs" },
                        spectrum_ai::agent::untrusted(&format!("{from} record"), &record.to_string())
                    ),
                    file: Some(r.file.clone()),
                    line: Some(r.line),
                }
            });
            let actions = Self::actions(&id, fix, None, theme, cx);
            out.push(Self::finding_row(
                &id,
                tone,
                word,
                lines,
                Some((
                    format!("{}:{}", r.file, r.line),
                    ReviewEvent::Jump {
                        file: r.file.clone(),
                        line: r.line,
                    },
                )),
                actions,
                theme,
                cx,
            ));
        }
        if found > 0 {
            out.push(
                small(
                    if found == 1 {
                        R::ReviewFoundOne.text(locale).to_owned()
                    } else {
                        R::ReviewFoundMany.fill(locale, &[("count", &found)])
                    },
                    tone_colour(Tone::Pass, theme),
                )
                .into_any_element(),
            );
        } else if shown.is_empty() {
            out.push(
                small(R::ReviewNoEntries.text(locale), theme.text_tertiary).into_any_element(),
            );
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(5.))
                .children(out)
                .into_any_element(),
        )
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the points by severity, then the report"
    )]
    fn ai_results(
        &self,
        doc: &str,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ai = self.kept.results.ai.as_ref()?;
        let locale = spectrum_ui::locale(cx);
        let review = match ai {
            Err(e) => {
                return Some(small(e.clone(), tone_colour(Tone::Fail, theme)).into_any_element());
            }
            Ok(r) => r,
        };
        let shown: Vec<&AiFinding> = review
            .findings
            .iter()
            .filter(|f| !self.kept.dismissed.contains(&f.id()))
            .collect();
        let mut out: Vec<AnyElement> = Vec::new();
        if shown.len() > 1 {
            // ponytail: the first 20 points, so one answer's patches stay reviewable
            let points: Vec<String> = shown.iter().take(20).map(|f| ai_point(f)).collect();
            let fix = ReviewEvent::Fix {
                prompt: format!(
                    "A review of the paper raised these points:\n{}\nRevise the text to address them and propose patches that can be applied.",
                    points.join("\n")
                ),
                file: None,
                line: None,
            };
            let all: String = shown
                .iter()
                .map(|f| ai_point(f))
                .collect::<Vec<_>>()
                .join("\n");
            out.push(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .child(
                        Self::pill("review-ai-fix-all", "", Look::Plain, theme)
                            .child(icon(IconName::Sparkles, 10., theme.text_secondary))
                            .child(tr(cx, R::ReviewFixAll))
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(fix.clone()))),
                    )
                    .child(
                        Self::pill("review-ai-send", "", Look::Plain, theme)
                            .child(icon(IconName::Send, 10., theme.text_secondary))
                            .child(tr(cx, R::ReviewSendToAgent))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(ReviewEvent::SendToAgent(format!(
                                    "Review points to work through:\n{all}"
                                )));
                            })),
                    )
                    .into_any_element(),
            );
        }
        if shown.is_empty() {
            out.push(
                small(tr(cx, R::ReviewNoPoints), tone_colour(Tone::Pass, theme)).into_any_element(),
            );
        }
        for severity in AiSeverity::ALL {
            let list: Vec<&&AiFinding> = shown.iter().filter(|f| f.severity == severity).collect();
            if list.is_empty() {
                continue;
            }
            out.push(
                div()
                    .pt(px(4.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_tertiary)
                    .child(format!(
                        "{} · {}",
                        ai_word(severity, true, locale),
                        list.len()
                    ))
                    .into_any_element(),
            );
            for f in list {
                let id = f.id();
                let mut lines = vec![
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_none()
                                .px(px(6.))
                                .rounded(px(6.))
                                .bg(calm_of(Check::Ai, theme).active)
                                .text_size(px(10.5))
                                .text_color(calm_of(Check::Ai, theme).text)
                                .child(f.category.clone()),
                        )
                        .child(div().min_w_0().child(f.issue.clone()))
                        .into_any_element(),
                ];
                if !f.quote.is_empty() {
                    lines.push(
                        small(format!("“{}”", f.quote), theme.text_secondary)
                            .italic()
                            .into_any_element(),
                    );
                }
                if !f.suggestion.is_empty() {
                    lines
                        .push(small(f.suggestion.clone(), theme.text_secondary).into_any_element());
                }
                let place = if f.anchored {
                    if is_latex(&f.file) && is_latex(doc) {
                        let event = ReviewEvent::ShowInPdf {
                            file: f.file.clone(),
                            line: f.line,
                        };
                        lines.push(
                            div()
                                .id(SharedString::from(format!("pdf-{id}")))
                                .text_size(px(11.))
                                .text_color(theme.text_tertiary)
                                .cursor_pointer()
                                .child(tr(cx, R::ReviewShowInPdf))
                                .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
                                .into_any_element(),
                        );
                    }
                    Some((
                        format!("{}:{}", f.file, f.line),
                        ReviewEvent::Jump {
                            file: f.file.clone(),
                            line: f.line,
                        },
                    ))
                } else {
                    lines.push(
                        small(tr(cx, R::ReviewLocationNotFound), theme.text_tertiary)
                            .into_any_element(),
                    );
                    None
                };
                let fix = ReviewEvent::Fix {
                    prompt: format!(
                        "A review of the paper raised this point:\n{}\nRevise the text to address it and propose a patch that can be applied.",
                        ai_point(f)
                    ),
                    file: f.anchored.then(|| f.file.clone()),
                    line: f.anchored.then_some(f.line),
                };
                let send = format!(
                    "Review point ({}, {}): {}",
                    f.severity.word(),
                    f.category,
                    ai_point(f)
                );
                let actions = Self::actions(&id, Some(fix), Some(send), theme, cx);
                out.push(Self::finding_row(
                    &id,
                    ai_tone(f.severity),
                    ai_word(severity, false, locale),
                    lines,
                    place,
                    actions,
                    theme,
                    cx,
                ));
            }
        }
        // the report: score, summary, strengths and limits, folded on a click
        let report_open = self.report_open;
        let mut report: Vec<AnyElement> = vec![
            div()
                .id("review-ai-report")
                .flex()
                .items_center()
                .gap(px(4.))
                .pt(px(4.))
                .cursor_pointer()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_tertiary)
                .child(icon(
                    if report_open {
                        SpectrumIcon::ChevronDown
                    } else {
                        SpectrumIcon::ChevronRight
                    },
                    10.,
                    theme.text_tertiary,
                ))
                .child(tr(cx, R::ReviewReport))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.report_open = !this.report_open;
                    cx.notify();
                }))
                .into_any_element(),
        ];
        if report_open {
            let score = score_line(review);
            if !score.is_empty() {
                report.push(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .child(score)
                        .into_any_element(),
                );
            }
            if !review.summary.is_empty() {
                report.push(
                    div()
                        .text_size(px(11.5))
                        .child(review.summary.clone())
                        .into_any_element(),
                );
            }
            for (heading, list) in [
                (R::ReviewStrengths.text(locale), &review.strengths),
                (R::ReviewLimits.text(locale), &review.limits),
            ] {
                if list.is_empty() {
                    continue;
                }
                report.push(
                    small(heading, theme.text_tertiary)
                        .font_weight(FontWeight::SEMIBOLD)
                        .into_any_element(),
                );
                report.extend(list.iter().map(|s| {
                    div()
                        .text_size(px(11.5))
                        .child(format!("• {s}"))
                        .into_any_element()
                }));
            }
        }
        out.extend(report);
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(5.))
                .children(out)
                .into_any_element(),
        )
    }

    /// The screen reader view over the window: the text PDFium reads from each page, in its order.
    pub fn reader_sheet(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let at = self.reader?;
        let result = self.kept.results.groups.get(&Group::Accessibility)?;
        let pages = result.pages.as_ref()?;
        let page = pages.get(at)?;
        let theme = cx.global::<SpectrumTheme>().clone();
        let count = pages.len();
        let pdf = result
            .doc
            .rsplit_once('.')
            .map_or_else(|| result.doc.clone(), |(stem, _)| format!("{stem}.pdf"));
        let (prev_label, next_label, done_label) = (
            tr(cx, R::ReviewPrevious),
            tr(cx, R::ReviewNext),
            tr(cx, R::ReviewDone),
        );
        let page_label = tr_fill(
            cx,
            R::ReviewPageOf,
            &[("page", &(at + 1)), ("count", &count)],
        );
        let title = tr(cx, R::ReviewScreenReader);
        let nav = |id: &'static str, label: &'static str, to: Option<usize>| {
            Self::pill(id, label, Look::Plain, &theme)
                .when(to.is_none(), |d| d.opacity(0.45))
                .when_some(to, |d, to| {
                    d.on_click(cx.listener(move |this, _, _, cx| this.show_reader(Some(to), cx)))
                })
        };
        let text = if page.text.trim().is_empty() {
            small(tr(cx, R::ReviewReaderEmpty), theme.text_tertiary).into_any_element()
        } else {
            div()
                .text_size(px(12.5))
                .text_color(theme.text)
                .child(page.text.clone())
                .into_any_element()
        };
        let body = div()
            .px(px(20.))
            .pb(px(16.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(small(
                tr_fill(cx, R::ReviewReaderIntro, &[("pdf", &pdf)]),
                theme.text_secondary,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(nav("reader-prev", prev_label, at.checked_sub(1)))
                    .child(small(page_label, theme.text_secondary))
                    .child(nav(
                        "reader-next",
                        next_label,
                        (at + 1 < count).then_some(at + 1),
                    ))
                    .child(div().flex_1())
                    .child(
                        Self::pill("reader-close", done_label, Look::Plain, &theme)
                            .on_click(cx.listener(|this, _, _, cx| this.show_reader(None, cx))),
                    ),
            )
            .child(
                div()
                    .id("reader-text")
                    .max_h(px(420.))
                    .overflow_y_scroll()
                    .p(px(12.))
                    .rounded(px(12.))
                    .bg(theme.bg_subtle)
                    .child(text),
            );
        let this = cx.entity().downgrade();
        Some(
            sheet(
                "review-reader-sheet",
                &theme,
                680.,
                title,
                move |_, cx| {
                    let _ = this.update(cx, |this, cx| this.show_reader(None, cx));
                },
                body,
            )
            .into_any_element(),
        )
    }
}

impl Render for ReviewPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let doc = self.doc.clone().unwrap_or_default();
        let checks = if doc.is_empty() {
            Vec::new()
        } else {
            checks_for(&doc)
        };
        let rows: Vec<AnyElement> = checks
            .iter()
            .enumerate()
            .map(|(ix, &check)| self.row(ix, check, &doc, &theme, cx))
            .collect();
        let hidden = &self.kept.dismissed;
        let dismissed = self
            .kept
            .results
            .groups
            .values()
            .flat_map(|r| r.findings.iter().map(Finding::id))
            .chain(
                self.kept
                    .results
                    .exist
                    .iter()
                    .flatten()
                    .flat_map(|v| v.rows.iter().map(exist_id)),
            )
            .chain(
                self.kept
                    .results
                    .ai
                    .iter()
                    .flatten()
                    .flat_map(|r| r.findings.iter().map(AiFinding::id)),
            )
            .filter(|id| hidden.contains(id))
            .count();
        let restore = (dismissed > 0).then(|| {
            Self::pill("review-restore", "", Look::Plain, &theme)
                .child(icon(IconName::Undo2, 11., theme.text_secondary))
                .child(tr_fill(
                    cx,
                    if dismissed == 1 {
                        R::ReviewRestoreOne
                    } else {
                        R::ReviewRestoreMany
                    },
                    &[("count", &dismissed)],
                ))
                .on_click(cx.listener(|this, _, _, cx| this.restore_dismissed(cx)))
        });
        let empty = doc.is_empty().then(|| {
            small(tr(cx, R::ReviewEmpty), theme.text_tertiary)
                .px(px(8.))
                .py(px(6.))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus_handle)
            .key_context("Review")
            .child(self.top_bar(&theme, cx))
            .children(self.status_line(&theme, cx))
            .child(
                div()
                    .id("review-rows")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(8.))
                    .pt(px(4.))
                    .pb(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .children(empty)
                    .children(rows)
                    .children(restore.map(|r| div().flex().child(r))),
            )
    }
}
