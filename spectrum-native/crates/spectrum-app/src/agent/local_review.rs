//! A local agent's changes reviewed hunk by hunk (2.8's `HunkReview` for a session): each file's changes against
//! the file as it is now, each applied or rejected by itself, a deleted file whole. What is written goes through
//! the workspace (a "Before AI changes" checkpoint before the first); a file settled whole becomes the base of
//! the agent's copy, applied or rejected, so the agent goes on from there (AG34).

use gpui_kit::{
    AnyElement, AppContext as _, Context, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, div, prelude::*, px,
};
use spectrum_ai::workspace::{Change, ChangeKind};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme};

use super::hunks::{self, Choice};
use super::panel::{AgentPanel, AgentPanelEvent, ApplyRequest};
use super::view::{Tone, button};

/// One file under review: what is left of its change, and the file as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalFile {
    pub path: String,
    pub deleted: bool,
    pub original: String,
    pub proposed: String,
    pub current: Option<String>,
}

impl LocalFile {
    fn review(&self) -> hunks::Review {
        hunks::review(
            &self.original,
            self.current.as_deref().unwrap_or_default(),
            &self.proposed,
        )
    }

    /// Nothing left to review.
    fn done(&self) -> bool {
        if self.deleted {
            return false;
        }
        let r = self.review();
        r.hunks.is_empty() && r.eol.is_none()
    }
}

/// The files of a turn's changes that can be reviewed in text; the project's files read as they are now.
pub fn files_of(changes: &[Change], current: impl Fn(&str) -> Option<String>) -> Vec<LocalFile> {
    changes
        .iter()
        .filter(|c| !c.binary)
        .map(|c| LocalFile {
            path: c.path.clone(),
            deleted: c.kind == ChangeKind::Deleted,
            original: c.original.clone().unwrap_or_default(),
            proposed: c.proposed.clone().unwrap_or_default(),
            current: current(&c.path),
        })
        .collect()
}

/// A choice on one file: what to write to the project (`Some(None)` deletes), and the file left to review
/// (`None` once settled whole).
#[allow(
    clippy::option_option,
    reason = "nothing to write, a file to write, or a deletion"
)]
pub fn choose(
    file: &LocalFile,
    apply: Option<usize>,
    reject: Option<usize>,
) -> (Option<Option<String>>, Option<LocalFile>) {
    let r = file.review();
    let settled = hunks::settle(
        &r,
        &Choice {
            apply: apply.into_iter().collect(),
            reject: reject.into_iter().collect(),
            ..Choice::default()
        },
    );
    let mut left = file.clone();
    if let Some(content) = &settled.content {
        left.current = Some(content.clone());
    }
    left.original = settled.original;
    left.proposed = settled.proposed;
    (settled.content.map(Some), (!left.done()).then_some(left))
}

impl AgentPanel {
    /// Review: the changes taken apart, the project's files read off the UI thread.
    pub(super) fn local_review_open(&mut self, cx: &mut Context<Self>) {
        let changes = self.local.changes.clone();
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let files = cx
                .background_spawn(async move {
                    files_of(&changes, |rel| std::fs::read_to_string(root.join(rel)).ok())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.local.review = Some(files);
                this.local.review_cursor = (0, 0);
                cx.notify();
            });
        })
        .detach();
    }

    /// Writes what a choice gave, then makes a file settled whole the base of the agent's copy.
    #[allow(
        clippy::option_option,
        clippy::needless_pass_by_value,
        reason = "nothing to write, a file to write, or a deletion"
    )]
    fn local_settle(
        &mut self,
        ix: usize,
        write: Option<Option<String>>,
        left: Option<super::local_review::LocalFile>,
        cx: &mut Context<Self>,
    ) {
        let Some(files) = &mut self.local.review else {
            return;
        };
        let Some(file) = files.get(ix).cloned() else {
            return;
        };
        if let Some(content) = &write {
            let checkpoint = !self.local.review_written;
            self.local.review_written = true;
            cx.emit(AgentPanelEvent::Apply(ApplyRequest {
                writes: vec![(file.path.clone(), content.clone())],
                checkpoint,
            }));
        }
        if let Some(left) = left {
            files[ix] = left;
        } else {
            {
                files.remove(ix);
                // the copy's base: the file as the project holds it now
                let now = match &write {
                    Some(content) => content.clone(),
                    None => file.current.clone(),
                };
                self.local.changes.retain(|c| c.path != file.path);
                if let Some(session) = self.local_session() {
                    let path = file.path.clone();
                    cx.background_spawn(crate::runtime::spawn_tokio(async move {
                        let _ = session
                            .lock()
                            .await
                            .settle(&path, now.map(String::into_bytes))
                            .await;
                    }))
                    .detach();
                }
            }
        }
        if self.local.review.as_ref().is_some_and(Vec::is_empty) {
            self.local.review = None;
            self.local.review_written = false;
        }
        cx.notify();
    }

    fn local_hunk(&mut self, ix: usize, hunk: usize, apply: bool, cx: &mut Context<Self>) {
        let Some(file) = self.local.review.as_ref().and_then(|f| f.get(ix)).cloned() else {
            return;
        };
        let (write, left) = if apply {
            choose(&file, Some(hunk), None)
        } else {
            choose(&file, None, Some(hunk))
        };
        self.local_settle(ix, write, left, cx);
    }

    /// A whole file: every change applied (a deletion to the Bin) or rejected.
    fn local_file(&mut self, ix: usize, apply: bool, cx: &mut Context<Self>) {
        let Some(file) = self.local.review.as_ref().and_then(|f| f.get(ix)).cloned() else {
            return;
        };
        if file.deleted {
            let write = apply.then_some(None);
            self.local_settle(ix, write, None, cx);
            return;
        }
        let r = file.review();
        let all: Vec<usize> = (0..r.hunks.len()).collect();
        let settled = hunks::settle(
            &r,
            &Choice {
                apply: if apply { all.clone() } else { Vec::new() },
                reject: if apply { Vec::new() } else { all },
                eol: r.eol.map(|_| apply),
                ..Choice::default()
            },
        );
        self.local_settle(ix, settled.content.map(Some), None, cx);
    }

    /// J K move, A applies and R rejects the hunk under the cursor (a deleted file whole), as in the
    /// Spectrum agent's review. False when the key isn't one of them or there is no review.
    pub(super) fn local_review_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(files) = &self.local.review else {
            return false;
        };
        let places = local_places(files);
        let Some(&(fi, hi)) = places
            .iter()
            .find(|p| **p >= self.local.review_cursor)
            .or(places.last())
        else {
            return false;
        };
        let at = places.iter().position(|p| *p == (fi, hi)).unwrap_or(0);
        let deleted = files.get(fi).is_some_and(|f| f.deleted);
        match key {
            "j" | "down" => self.local.review_cursor = places[(at + 1).min(places.len() - 1)],
            "k" | "up" => self.local.review_cursor = places[at.saturating_sub(1)],
            "a" | "r" => {
                self.local.review_cursor = (fi, hi);
                if deleted {
                    self.local_file(fi, key == "a", cx);
                } else {
                    self.local_hunk(fi, hi, key == "a", cx);
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// The review in the changes card's place.
    #[allow(
        clippy::too_many_lines,
        reason = "each file, its hunks and their buttons"
    )]
    pub(super) fn local_review_view(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let files = self.local.review.as_ref()?;
        let places = local_places(files);
        let cursor = places
            .iter()
            .find(|p| **p >= self.local.review_cursor)
            .or(places.last())
            .copied();
        let mut out = div().flex().flex_col().gap(px(8.)).child(
            div()
                .text_size(px(11.))
                .text_color(theme.text_tertiary)
                .child("J K to move · A apply · R reject"),
        );
        for (fi, f) in files.iter().enumerate() {
            let r = f.review();
            let (added, removed) = hunks::count(&r.hunks);
            let head = div()
                .px(px(10.))
                .py(px(6.))
                .bg(theme.bg_subtle)
                .border_b_1()
                .border_color(theme.border)
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(120.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(f.path.clone()),
                )
                .child(div().text_color(theme.text_tertiary).child(if f.deleted {
                    "Delete".to_owned()
                } else {
                    format!("+{added} −{removed}")
                }))
                .child(
                    button(
                        SharedString::from(format!("agent-local-file-apply-{fi}")),
                        "Apply",
                        Tone::Apply,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.local_file(fi, true, cx))),
                )
                .child(
                    button(
                        SharedString::from(format!("agent-local-file-reject-{fi}")),
                        "Reject",
                        Tone::Reject,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.local_file(fi, false, cx))),
                );
            let mut card = div()
                .rounded(px(RADIUS_CARD))
                .border_1()
                .border_color(if f.deleted && cursor == Some((fi, 0)) {
                    theme.accent
                } else {
                    theme.border
                })
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(head);
            if !f.deleted {
                for (hi, h) in r.hunks.iter().enumerate() {
                    let gone = r.mine[h.start.min(r.mine.len())..h.end.min(r.mine.len())].to_vec();
                    let line = |text: &str, sign: &str, colour, bg| {
                        div()
                            .px(px(8.))
                            .bg(bg)
                            .text_color(colour)
                            .font_family(spectrum_theme::editor_font_family())
                            .text_size(px(11.))
                            .child(format!("{sign} {}", text.trim_end_matches(['\n', '\r'])))
                    };
                    card = card.child(
                        div()
                            .border_b_1()
                            .border_color(theme.border)
                            .when(cursor == Some((fi, hi)), |d| {
                                d.border_l_2().border_color(theme.accent)
                            })
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .px(px(10.))
                                    .py(px(4.))
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(11.))
                                    .text_color(theme.text_tertiary)
                                    .child(div().flex_1().child(hunks::place(h)))
                                    .when(h.base.is_some(), |d| d.child("overlaps your edits"))
                                    .child(
                                        button(
                                            SharedString::from(format!(
                                                "agent-local-hunk-apply-{fi}-{hi}"
                                            )),
                                            "Apply",
                                            Tone::Apply,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.local_hunk(fi, hi, true, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        button(
                                            SharedString::from(format!(
                                                "agent-local-hunk-reject-{fi}-{hi}"
                                            )),
                                            "Reject",
                                            Tone::Reject,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.local_hunk(fi, hi, false, cx);
                                            }),
                                        ),
                                    ),
                            )
                            .children(gone.iter().map(|l| line(l, "−", theme.red, theme.red_soft)))
                            .children(
                                h.lines
                                    .iter()
                                    .map(|l| line(l, "+", theme.green, theme.green_soft)),
                            ),
                    );
                }
            }
            out = out.child(card);
        }
        Some(out.into_any_element())
    }
}

/// Every place J and K stop at, as (file, hunk): each hunk, a deleted file once.
fn local_places(files: &[LocalFile]) -> Vec<(usize, usize)> {
    files
        .iter()
        .enumerate()
        .flat_map(|(f, file)| {
            let n = if file.deleted {
                1
            } else {
                file.review().hunks.len().max(1)
            };
            (0..n).map(move |h| (f, h))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn j_and_k_stop_at_each_hunk_and_a_deleted_file_once() {
        let two = file("a\nb\nc\nd\ne\n", "A\nb\nc\nd\nE\n", "a\nb\nc\nd\ne\n");
        let mut gone = file("x\n", "", "x\n");
        gone.deleted = true;
        assert_eq!(
            local_places(&[two, gone]),
            [(0, 0), (0, 1), (1, 0)],
            "two hunks, then the deletion"
        );
    }

    fn file(original: &str, proposed: &str, current: &str) -> LocalFile {
        LocalFile {
            path: "a.tex".into(),
            deleted: false,
            original: original.into(),
            proposed: proposed.into(),
            current: Some(current.into()),
        }
    }

    #[test]
    fn hunks_apply_and_reject_one_at_a_time() {
        let f = file("a\nb\nc\nd\ne\n", "A\nb\nc\nd\nE\n", "a\nb\nc\nd\ne\n");
        assert_eq!(f.review().hunks.len(), 2);
        let (write, left) = choose(&f, Some(0), None);
        assert_eq!(write, Some(Some("A\nb\nc\nd\ne\n".into())));
        let left = left.unwrap_or_else(|| panic!("one hunk is left"));
        assert_eq!(left.review().hunks.len(), 1);
        // the last one rejected: nothing written, nothing left
        let (write, left) = choose(&left, None, Some(0));
        assert_eq!((write, left), (None, None));
    }

    #[test]
    fn the_users_own_edits_stay() {
        let f = file("a\nb\n", "a\nB\n", "x\nb\n");
        let (write, left) = choose(&f, Some(0), None);
        assert_eq!(write, Some(Some("x\nB\n".into())));
        assert_eq!(left, None);
    }
}
