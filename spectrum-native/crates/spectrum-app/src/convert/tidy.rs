//! The Convert sheet's AI tidying (LT3, 2.8's `convertTidy.js` and the sheet's "Review the AI's edits…"): the
//! switch, off by default and only with the quick model set up; the run after the conversion
//! (`spectrum_convert::tidy`), its line; and the review of its edits, which reach the new project only as
//! each is accepted. The review takes each file apart into its changes as the agent's review does
//! (`agent::hunks`), each accepted or rejected by itself; the first accept saves the checkpoint "Before AI
//! tidying" in the new project.

use futures::StreamExt as _;
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};
use spectrum_ai::{Effort, LlmClient, LlmConfig, Message, ModelRole, Request, StreamEvent};
use spectrum_convert::tidy::{Ask, AskFuture, FileChange, TidySkill};
use spectrum_core::AppPaths;
use spectrum_i18n::Message as _;
use spectrum_i18n::research::Key;
use spectrum_theme::{RADIUS_CARD, SpectrumTheme};
use spectrum_ui::{PillButton, Tone, sheet, sheet_actions, show_notice, toggle, tr};

use super::ConvertView;
use crate::agent::hunks::{self, Choice};

const SKILL: &str = "spectrum-convert-tidy";
const CHECKPOINT_LABEL: &str = "Before AI tidying";

/// The quick model (Settings › Models), when it's set up: a key, or a local server that takes none.
/// Blocking: the settings file and the keychain.
pub(super) fn quick_model(paths: &AppPaths) -> Option<LlmConfig> {
    let settings = spectrum_core::settings::load_app_settings(&paths.settings_file()).ok()?;
    let keys = spectrum_core::keystore::KeyStore::new(
        spectrum_core::keystore::SystemSecretStore::new(paths),
    );
    spectrum_ai::role_config(&settings, ModelRole::Fast, &keys)
        .ok()
        .filter(|c| !c.api_key.is_empty() || spectrum_ai::is_local_model(&c.endpoint))
}

/// The tidying skill: the user's copy when they have it, else the one Spectrum ships. Blocking.
pub(super) fn skill(paths: &AppPaths) -> TidySkill {
    let text = crate::instructions::skill_store(paths)
        .read_file(SKILL, "SKILL.md")
        .ok()
        .or_else(|| {
            std::fs::read_to_string(
                crate::instructions::skills_dir()
                    .join(SKILL)
                    .join("SKILL.md"),
            )
            .ok()
        })
        .unwrap_or_default();
    TidySkill::parse(&text)
}

/// One call to the quick model, at temperature 0 and as little thinking as it allows.
pub(super) fn ask(config: LlmConfig) -> Box<Ask> {
    let client = LlmClient::new();
    Box::new(move |system: String, user: String| -> AskFuture {
        let mut request = Request::new(system, vec![Message::user(user)]);
        request.effort = Effort::Fast;
        request.temperature = Some(0.0);
        let mut stream = client.stream(config.clone(), request);
        Box::pin(async move {
            let mut text = String::new();
            while let Some(event) = stream.next().await {
                match event {
                    StreamEvent::TextDelta(t) => text.push_str(&t),
                    StreamEvent::Error(e) => return Err(e.words()),
                    StreamEvent::Stop { .. } => break,
                    _ => {}
                }
            }
            Ok(text)
        })
    })
}

/// What accepting or rejecting one change of a file (`hunk`), or all of them, comes to: the file to write
/// into the new project, if anything was accepted, and what is left to review (`None` once nothing is).
pub fn settle_change(
    change: &FileChange,
    hunk: Option<usize>,
    accept: bool,
) -> (Option<String>, Option<FileChange>) {
    let review = hunks::review(&change.original, &change.original, &change.proposed);
    let picked: Vec<usize> = match hunk {
        Some(ix) => vec![ix],
        None => (0..review.hunks.len()).collect(),
    };
    let choice = Choice {
        apply: if accept { picked.clone() } else { Vec::new() },
        reject: if accept { Vec::new() } else { picked },
        eol: hunk.is_none().then_some(accept),
        ..Choice::default()
    };
    let settled = hunks::settle(&review, &choice);
    let left = (settled.original != settled.proposed).then(|| FileChange {
        file: change.file.clone(),
        original: settled.original,
        proposed: settled.proposed,
    });
    (settled.content, left)
}

/// A file in the review as it is, and for one being settled what that comes to (`settle_change`).
type Settled = (FileChange, Option<(Option<String>, Option<FileChange>)>);

/// The files to write for `plan`: path, the text it must still have, the new text.
fn writes_of(plan: &[Settled]) -> Vec<(String, String, String)> {
    let accepted = plan.iter().filter_map(|(change, settled)| {
        let content = settled.as_ref()?.0.clone()?;
        Some((change.file.clone(), change.original.clone(), content))
    });
    accepted.collect()
}

/// What is left to review once the first `written` of the plan's writes are made: a file whose write
/// wasn't made stays as it was, so accepting again starts from what is on disk.
fn left_after(plan: Vec<Settled>, written: usize) -> Vec<FileChange> {
    let mut nth = 0;
    let mut left = Vec::new();
    for (change, settled) in plan {
        match settled {
            None => left.push(change),
            Some((None, rest)) => left.extend(rest),
            Some((Some(_), rest)) => {
                nth += 1;
                if nth <= written {
                    left.extend(rest);
                } else {
                    left.push(change);
                }
            }
        }
    }
    left
}

/// Writes the accepted files into the new project; how many were written, and what stopped it. Every file is
/// looked at before any is written, so one edited since stops it with nothing changed, and each is written whole.
fn write_accepted(
    root: &std::path::Path,
    writes: &[(String, String, String)],
    locale: spectrum_i18n::Locale,
) -> (usize, Result<(), spectrum_core::UserNotice>) {
    for (rel, was, _) in writes {
        // the new project may have been opened and edited since
        if std::fs::read_to_string(root.join(rel)).ok().as_deref() != Some(was.as_str()) {
            let notice = spectrum_core::UserNotice::new(
                Key::ConvertChangedSince.fill(locale, &[("file", rel)]),
                Key::ConvertEditLeftOut.text(locale),
            );
            return (0, Err(notice));
        }
    }
    for (written, (rel, _, text)) in writes.iter().enumerate() {
        if let Err(err) = spectrum_core::write_atomic(&root.join(rel), text.as_bytes()) {
            let notice = spectrum_core::UserNotice::new(
                Key::ConvertCouldntWrite.fill(locale, &[("file", rel)]),
                err.words(),
            );
            return (written, Err(notice));
        }
    }
    (writes.len(), Ok(()))
}

/// The review of the AI's edits.
#[derive(Debug, Clone, Default)]
pub struct TidyReview {
    pub files: Vec<FileChange>,
    /// The checkpoint was saved (the first accept saves it).
    checkpointed: bool,
    /// A write is under way.
    busy: bool,
}

impl ConvertView {
    /// "Review the AI's edits…".
    pub fn open_review(&mut self, cx: &mut Context<Self>) {
        let files = self
            .tidy
            .as_ref()
            .map(|t| t.changes.clone())
            .unwrap_or_default();
        if !files.is_empty() {
            self.review = Some(TidyReview {
                files,
                ..TidyReview::default()
            });
            cx.notify();
        }
    }

    /// The edits left to review.
    pub fn review_files(&self) -> Option<&[FileChange]> {
        self.review.as_ref().map(|r| r.files.as_slice())
    }

    fn close_review(&mut self, cx: &mut Context<Self>) {
        let left = self.review.take().map(|r| r.files).unwrap_or_default();
        if let Some(tidy) = &mut self.tidy {
            tidy.changes = left;
        }
        cx.notify();
    }

    /// Accepts or rejects one change of a file, or all of its changes (`hunk` None), or every file's
    /// (`file` None). An accepted change is written into the new project, after the checkpoint.
    pub fn settle(
        &mut self,
        file: Option<usize>,
        hunk: Option<usize>,
        accept: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.made().cloned() else {
            return;
        };
        let Some(review) = &mut self.review else {
            return;
        };
        if review.busy {
            return;
        }
        let picked: Vec<usize> = match file {
            Some(f) if f < review.files.len() => vec![f],
            Some(_) => return,
            None => (0..review.files.len()).collect(),
        };
        let files = review.files.iter().enumerate();
        let plan: Vec<Settled> = files
            .map(|(ix, change)| {
                let settled = picked
                    .contains(&ix)
                    .then(|| settle_change(change, hunk, accept));
                (change.clone(), settled)
            })
            .collect();
        let writes = writes_of(&plan);
        if writes.is_empty() {
            review.files = left_after(plan, 0);
            if review.files.is_empty() {
                self.close_review(cx);
            }
            cx.notify();
            return;
        }
        review.busy = true;
        let checkpoint = !review.checkpointed;
        let locale = spectrum_ui::locale(cx);
        cx.notify();
        let task = cx.background_executor().spawn(async move {
            if checkpoint {
                spectrum_git::history::create(
                    &root,
                    CHECKPOINT_LABEL,
                    spectrum_git::history::Reason::BeforeAi,
                )
                .map_err(|e| e.notice())?;
            }
            Ok(write_accepted(&root, &writes, locale))
        });
        cx.spawn_in(window, async move |this, cx| {
            let done = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(review) = &mut this.review else {
                    return;
                };
                review.busy = false;
                match done {
                    // the files that were written are settled, also when a later one stopped it
                    Ok((written, stopped)) => {
                        review.checkpointed = true;
                        review.files = left_after(plan, written);
                        if review.files.is_empty() {
                            this.close_review(cx);
                        }
                        if let Err(notice) = stopped {
                            show_notice(window, cx, &notice, Tone::Error);
                        }
                    }
                    // no checkpoint: nothing was written
                    Err(notice) => show_notice(window, cx, &notice, Tone::Error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The switch on the sheet before converting: shown only with the quick model set up.
    pub(super) fn tidy_row(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.model.as_ref()?;
        let badge = div()
            .flex_none()
            .px(px(6.))
            .rounded_full()
            .bg(theme.amber_soft)
            .text_color(theme.text_secondary)
            .text_size(px(10.))
            .whitespace_nowrap()
            .child(tr(cx, Key::ConvertExperimental));
        Some(
            div()
                .mx(px(20.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(RADIUS_CARD))
                .border_1()
                .border_color(theme.border)
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr(cx, Key::ConvertTidySwitch))
                                .child(badge),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(theme.text_secondary)
                                .child(tr(cx, Key::ConvertTidyHelp)),
                        ),
                )
                .child(toggle(
                    "convert-tidy",
                    self.tidy_on,
                    tr(cx, Key::ConvertTidySwitch),
                    cx.listener(|this, on: &bool, _, cx| {
                        if !this.running {
                            this.tidy_on = *on;
                            cx.notify();
                        }
                    }),
                ))
                .into_any_element(),
        )
    }

    /// The review of the AI's edits, in the sheet's place: each file's changes, each accepted or rejected.
    #[allow(clippy::too_many_lines, reason = "the review sheet in one place")]
    pub(super) fn review_sheet(review: &TidyReview, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let line = |sign: &'static str, text: &str, bg| {
            div()
                .px(px(10.))
                .py(px(1.))
                .bg(bg)
                .text_color(theme.text)
                .font_family(spectrum_theme::editor_font_family())
                .text_size(px(11.5))
                .child(format!("{sign} {}", text.trim_end_matches(['\n', '\r'])))
        };
        let (accept_label, reject_label) = (tr(cx, Key::ConvertAccept), tr(cx, Key::ConvertReject));
        let button = |id: SharedString, label: &'static str, accept: bool| {
            div()
                .id(id)
                .flex_none()
                .h(px(22.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .text_size(px(11.))
                .cursor_pointer()
                .bg(if accept {
                    theme.green_soft
                } else {
                    theme.red_soft
                })
                .text_color(if accept {
                    theme.green_text()
                } else {
                    theme.red_text()
                })
                .whitespace_nowrap()
                .child(label)
        };
        let mut list = div()
            .id("convert-review-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(20.))
            .flex()
            .flex_col()
            .gap(px(10.));
        for (fi, change) in review.files.iter().enumerate() {
            let r = hunks::review(&change.original, &change.original, &change.proposed);
            let (added, removed) = hunks::count(&r.hunks);
            let mut card = div()
                .flex_none()
                .rounded(px(RADIUS_CARD))
                .border_1()
                .border_color(theme.border)
                .overflow_hidden()
                .child(
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .bg(theme.bg_subtle)
                        .text_size(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(120.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(change.file.clone()),
                        )
                        .child(
                            div()
                                .text_color(theme.text_tertiary)
                                .child(format!("+{added} −{removed}")),
                        ),
                );
            for (hi, h) in r.hunks.iter().enumerate() {
                let id = |part: &str| SharedString::from(format!("convert-{part}-{fi}-{hi}"));
                let removed = r.mine[h.start..h.end.min(r.mine.len())]
                    .iter()
                    .map(|l| line("−", l, theme.red_soft));
                card = card.child(
                    div()
                        .border_t_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .px(px(10.))
                                .py(px(5.))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(90.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(hunks::place_in(h, spectrum_ui::locale(cx))),
                                )
                                .child(button(id("accept"), accept_label, true).on_click(
                                    cx.listener(move |this, _, window, cx| {
                                        this.settle(Some(fi), Some(hi), true, window, cx);
                                    }),
                                ))
                                .child(button(id("reject"), reject_label, false).on_click(
                                    cx.listener(move |this, _, window, cx| {
                                        this.settle(Some(fi), Some(hi), false, window, cx);
                                    }),
                                )),
                        )
                        .children(removed)
                        .children(h.lines.iter().map(|l| line("+", l, theme.green_soft))),
                );
            }
            list = list.child(card.child(spectrum_ui::corners(RADIUS_CARD, theme.bg_panel)));
        }
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .px(px(20.))
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(theme.text_secondary)
                    .child(tr(cx, Key::ConvertReviewHelp)),
            )
            .child(list)
            .child(sheet_actions([
                PillButton::secondary("convert-review-reject-all", tr(cx, Key::ConvertRejectAll))
                    .disabled(review.busy)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.settle(None, None, false, window, cx);
                    }))
                    .into_any_element(),
                PillButton::secondary("convert-review-accept-all", tr(cx, Key::ConvertAcceptAll))
                    .disabled(review.busy)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.settle(None, None, true, window, cx);
                    }))
                    .into_any_element(),
                PillButton::primary("convert-review-done", tr(cx, Key::ConvertDone))
                    .on_click(cx.listener(|this, _, _, cx| this.close_review(cx)))
                    .into_any_element(),
            ]));
        let this = cx.entity().downgrade();
        let dismiss = move |_: &mut Window, cx: &mut App| {
            let _ = this.update(cx, Self::close_review);
        };
        sheet(
            "convert-review",
            &theme,
            560.,
            tr(cx, Key::ConvertReviewTitle),
            dismiss,
            body,
        )
        .into_any_element()
    }
}

#[cfg(all(test, unix))]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    /// convert-b-29, patterns-03: the second of two accepted files can't be written.
    #[test]
    fn an_accept_that_stops_half_way_can_be_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("sub")).unwrap();
        let change = |file: &str, was: &str| {
            std::fs::write(root.join(file), was).unwrap();
            FileChange {
                file: file.to_owned(),
                original: was.to_owned(),
                proposed: was.replace("old", "new"),
            }
        };
        let files = vec![change("a.tex", "a old\n"), change("sub/b.tex", "b old\n")];
        let read = |file: &str| std::fs::read_to_string(root.join(file)).unwrap();
        let accept_all = |files: &[FileChange]| {
            let plan: Vec<Settled> = files
                .iter()
                .map(|c| (c.clone(), Some(settle_change(c, None, true))))
                .collect();
            let (written, done) =
                write_accepted(root, &writes_of(&plan), spectrum_i18n::Locale::EnAu);
            (left_after(plan, written), done)
        };
        // neither the file nor its folder can be written
        let locked = |folder, file| {
            for (path, mode) in [("sub", folder), ("sub/b.tex", file)] {
                std::fs::set_permissions(root.join(path), std::fs::Permissions::from_mode(mode))
                    .unwrap();
            }
        };
        locked(0o555, 0o444);
        let (left, done) = accept_all(&files);
        locked(0o755, 0o644);
        assert!(done.is_err(), "the second file couldn't be written");
        assert_eq!(
            (read("a.tex"), read("sub/b.tex")),
            ("a new\n".into(), "b old\n".into())
        );
        assert_eq!(
            left,
            files[1..],
            "the first is settled, the second still waits"
        );
        let (left, done) = accept_all(&left);
        assert_eq!(done, Ok(()), "accepting again");
        assert_eq!(read("sub/b.tex"), "b new\n");
        assert_eq!(left, Vec::new());
        // one edited since stops it before anything is written
        let files = vec![change("a.tex", "a2 old\n"), change("sub/b.tex", "b2 old\n")];
        std::fs::write(root.join("sub/b.tex"), "edited\n").unwrap();
        let (left, done) = accept_all(&files);
        assert!(done.is_err());
        assert_eq!((read("a.tex"), left), ("a2 old\n".into(), files));
    }
}
