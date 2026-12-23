//! A local agent's changes reviewed hunk by hunk (2.8's `HunkReview` for a session): each file's changes against
//! the file as it is now, each applied or rejected by itself, a deleted file whole. What is written goes through
//! the workspace (a "Before AI changes" checkpoint before the first), a binary file's bytes too; a file settled whole becomes the base of
//! the agent's copy, applied or rejected, so the agent goes on from there (AG34).

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::ElementExt as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, div, prelude::*, px,
};
use spectrum_ai::workspace::{Change, ChangeKind};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme};
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::{tr, tr_fill};

use super::hunks::{self, Choice};
use super::panel::{AgentPanel, AgentPanelEvent, ApplyRequest, Write};
use super::transcript::Item;
use super::view::{Tone, button};
use crate::memo::{Memo, memo};

/// One file under review: what is left of its change, and the file as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalFile {
    pub path: String,
    pub deleted: bool,
    /// A binary file, applied or rejected whole: its size in bytes.
    pub binary: Option<u64>,
    pub original: String,
    pub proposed: String,
    pub current: Option<String>,
}

impl LocalFile {
    /// What a write of this file was worked out from: its text as the review has it (a binary file isn't compared).
    fn base(&self) -> Option<String> {
        self.binary
            .is_none()
            .then(|| self.current.clone().unwrap_or_default())
    }

    fn review(&self) -> hunks::Review {
        hunks::review(
            &self.original,
            self.current.as_deref().unwrap_or_default(),
            &self.proposed,
        )
    }

    /// [`Self::review`] as it is drawn, kept between redraws.
    fn shown(&self) -> Rc<hunks::Review> {
        thread_local!(static KEPT: Memo<Rc<hunks::Review>> = RefCell::default());
        memo(
            &KEPT,
            (&self.original, &self.current, &self.proposed),
            || Rc::new(self.review()),
        )
    }

    /// Nothing left to review.
    fn done(&self) -> bool {
        if self.deleted || self.binary.is_some() {
            return false;
        }
        let r = self.review();
        r.hunks.is_empty() && r.eol.is_none()
    }
}

/// The files of a turn's changes to review, text against the project's files as they are now.
pub fn files_of(changes: &[Change], current: impl Fn(&str) -> Option<String>) -> Vec<LocalFile> {
    changes
        .iter()
        .map(|c| LocalFile {
            path: c.path.clone(),
            deleted: c.kind == ChangeKind::Deleted,
            binary: c.binary.then_some(c.size),
            original: c.original.clone().unwrap_or_default(),
            proposed: c.proposed.clone().unwrap_or_default(),
            current: if c.binary { None } else { current(&c.path) },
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
    /// Review: the changes taken apart, against the open files' text, the others read off the UI thread.
    pub(super) fn local_review_open(&mut self, cx: &mut Context<Self>) {
        let changes = self.local.changes.clone();
        let texts = (self.context)(cx).open_texts(cx);
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let files = cx
                .background_spawn(async move {
                    files_of(&changes, |rel| {
                        let open = texts.get(rel).cloned();
                        open.or_else(|| std::fs::read_to_string(root.join(rel)).ok())
                    })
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

    /// Shows a turn's changes under review without an agent (snapshots).
    pub fn show_local_review(&mut self, changes: Vec<Change>, cx: &mut Context<Self>) {
        self.local.changes = changes;
        self.local_review_open(cx);
    }

    /// Writes what a choice gave; a file settled whole becomes the base of the agent's copy, once written.
    #[allow(
        clippy::option_option,
        reason = "nothing to write, a file to write, or a deletion"
    )]
    fn local_settle(
        &mut self,
        ix: usize,
        write: Option<Option<String>>,
        left: Option<super::local_review::LocalFile>,
        cx: &mut Context<Self>,
    ) {
        let Some(file) = self.local.review.as_ref().and_then(|f| f.get(ix)).cloned() else {
            return;
        };
        let whole = left.is_none();
        // the review goes on from the choice at once; the change itself stays until it is written
        if let Some(files) = &mut self.local.review {
            match left {
                Some(left) => files[ix] = left,
                None => drop(files.remove(ix)),
            }
        }
        match write {
            Some(content) => {
                // the copy's base: the file as the project holds it now
                let now = content.clone().map(String::into_bytes);
                let settled = whole.then(|| (file.path.clone(), now));
                let write = Write {
                    base: file.base(),
                    path: file.path,
                    content,
                };
                self.local_write(vec![write], Vec::new(), settled.into_iter().collect(), cx);
            }
            None if whole => {
                self.local_done(&file.path, file.current.map(String::into_bytes), cx);
            }
            None => {}
        }
        cx.notify();
    }

    /// The workspace wrote (or didn't write) the oldest apply still waiting.
    pub fn local_applied(&mut self, result: Result<(), String>, cx: &mut Context<Self>) {
        let Some(settled) = self.local.applying.pop_front() else {
            return;
        };
        match result {
            Ok(()) => {
                for (path, now) in settled {
                    self.local_done(&path, now, cx);
                }
            }
            Err(err) => {
                tracing::warn!(%err, "change not applied");
                // the changes stay, the next write saves its checkpoint again, and an open review is read
                // again from the files as they are
                self.local.review_written = false;
                if self.local.review.is_some() {
                    self.local_review_open(cx);
                }
            }
        }
        cx.notify();
    }

    /// Apply all: the turn's changes through the workspace, which saves a checkpoint first; a binary file's bytes
    /// read off the UI thread first, each checked as the engine checks them. What was applied becomes the base of
    /// the agent's copy (AG34).
    pub(super) fn local_apply(&mut self, cx: &mut Context<Self>) {
        // one Apply all at a time: the changes stay listed until the workspace has written them
        if !self.local.applying.is_empty() {
            return;
        }
        self.local.review = None;
        let (binary, text): (Vec<Change>, Vec<Change>) = self
            .local
            .changes
            .iter()
            .cloned()
            .partition(|c| c.binary && c.kind != ChangeKind::Deleted);
        let mut writes: Vec<Write> = text
            .into_iter()
            .filter_map(|c| {
                let content = match (c.kind, c.proposed) {
                    (ChangeKind::Deleted, _) => None,
                    (_, Some(text)) => Some(text),
                    _ => return None,
                };
                // the agent started from `original`: what was typed or synced since is kept by the workspace
                let base = (!c.binary).then(|| c.original.unwrap_or_default());
                Some(Write {
                    path: c.path,
                    content,
                    base,
                })
            })
            .collect();
        let session = self.local_session().filter(|_| !binary.is_empty());
        let Some(session) = session else {
            self.local_apply_writes(writes, Vec::new(), cx);
            return;
        };
        let read = crate::runtime::spawn_tokio(async move {
            let run = session.lock().await.run.clone();
            tokio::task::spawn_blocking(move || {
                binary
                    .into_iter()
                    .map(|c| {
                        let bytes = spectrum_ai::workspace::proposed_file(&run, &c)
                            .map_err(|e| e.to_string());
                        (c, bytes)
                    })
                    .collect::<Vec<_>>()
            })
            .await
        });
        cx.spawn(async move |this, cx| {
            // nothing read: the text changes are still applied, the binary files stay listed
            let read = read.await.ok().and_then(Result::ok).unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                let mut bytes = Vec::new();
                for (change, read) in read {
                    match read {
                        Ok(Some(b)) => bytes.push((change.path, b)),
                        Ok(None) => writes.push(Write {
                            path: change.path,
                            content: None,
                            base: None,
                        }),
                        // left to review
                        Err(text) => this.local.items.push(Item::Notice { text, error: true }),
                    }
                }
                this.local_apply_writes(writes, bytes, cx);
            });
        })
        .detach();
    }

    fn local_apply_writes(
        &mut self,
        writes: Vec<Write>,
        bytes: Vec<(String, Vec<u8>)>,
        cx: &mut Context<Self>,
    ) {
        if !(writes.is_empty() && bytes.is_empty()) {
            // settled once written: a failed write leaves them listed
            let settled = writes
                .iter()
                .map(|w| (w.path.clone(), w.content.clone().map(String::into_bytes)))
                .chain(bytes.iter().map(|(p, b)| (p.clone(), Some(b.clone()))))
                .collect();
            self.local.applying.push_back(settled);
            cx.emit(AgentPanelEvent::Apply(ApplyRequest {
                writes,
                bytes,
                checkpoint: true,
                local: true,
            }));
        }
        cx.notify();
    }

    /// Writes through the workspace, a checkpoint before this review's first write; `settled`: the files this
    /// settles whole, each with the project's file as it then is.
    fn local_write(
        &mut self,
        writes: Vec<Write>,
        bytes: Vec<(String, Vec<u8>)>,
        settled: Vec<(String, Option<Vec<u8>>)>,
        cx: &mut Context<Self>,
    ) {
        let checkpoint = !self.local.review_written;
        self.local.review_written = true;
        self.local.applying.push_back(settled);
        cx.emit(AgentPanelEvent::Apply(ApplyRequest {
            writes,
            bytes,
            checkpoint,
            local: true,
        }));
    }

    /// A file settled whole: out of the review, and `now` (the project's file as it now is) the base of the copy.
    fn local_done(&mut self, path: &str, now: Option<Vec<u8>>, cx: &mut Context<Self>) {
        if let Some(files) = &mut self.local.review {
            files.retain(|f| f.path != path);
        }
        self.local.changes.retain(|c| c.path != path);
        if let Some(session) = self.local_session() {
            let path = path.to_owned();
            cx.background_spawn(crate::runtime::spawn_tokio(async move {
                let _ = session.lock().await.settle(&path, now).await;
            }))
            .detach();
        }
        if self.local.review.as_ref().is_some_and(Vec::is_empty) {
            self.local.review = None;
            self.local.review_written = false;
        }
        cx.notify();
    }

    /// A binary file, whole: the agent's bytes written through the workspace (Apply), or the project's file kept
    /// (Reject); read off the UI thread, each checked as the engine checks them.
    fn local_binary(&mut self, path: String, apply: bool, cx: &mut Context<Self>) {
        let Some(change) = self.local.changes.iter().find(|c| c.path == path).cloned() else {
            return;
        };
        let Some(session) = self.local_session() else {
            return;
        };
        let read = crate::runtime::spawn_tokio(async move {
            let run = session.lock().await.run.clone();
            tokio::task::spawn_blocking(move || {
                if apply {
                    spectrum_ai::workspace::proposed_file(&run, &change)
                } else {
                    spectrum_ai::workspace::read_current(&run.root, &change.path)
                }
                .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let read = match read.await {
                Ok(Ok(read)) => read,
                Ok(Err(e)) => Err(e),
                Err(e) => Err(e.to_string()),
            };
            let _ = this.update(cx, |this, cx| match read {
                Ok(bytes) if apply => {
                    let (writes, files) = match &bytes {
                        Some(b) => (Vec::new(), vec![(path.clone(), b.clone())]),
                        None => (
                            vec![Write {
                                path: path.clone(),
                                content: None,
                                base: None,
                            }],
                            Vec::new(),
                        ),
                    };
                    if let Some(files) = &mut this.local.review {
                        files.retain(|f| f.path != path);
                    }
                    this.local_write(writes, files, vec![(path, bytes)], cx);
                    cx.notify();
                }
                Ok(bytes) => this.local_done(&path, bytes, cx),
                Err(text) => {
                    this.local.items.push(Item::Notice { text, error: true });
                    cx.notify();
                }
            });
        })
        .detach();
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
        if file.binary.is_some() && !file.deleted {
            self.local_binary(file.path, apply, cx);
            return;
        }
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
        // deleted, binary, or only its line endings changed: a row of its own
        let whole = files
            .get(fi)
            .is_some_and(|f| f.deleted || f.binary.is_some() || f.shown().hunks.is_empty());
        match key {
            "j" | "down" | "k" | "up" => {
                self.local.review_cursor = if matches!(key, "j" | "down") {
                    places[(at + 1).min(places.len() - 1)]
                } else {
                    places[at.saturating_sub(1)]
                };
                self.local.reveal.set(true);
            }
            "a" | "r" => {
                self.local.review_cursor = (fi, hi);
                if whole {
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
                .child(tr(cx, T::LocalReviewKeys)),
        );
        for (fi, f) in files.iter().enumerate() {
            let r = f.shown();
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
                .child(
                    div()
                        .text_color(theme.text_tertiary)
                        .child(match (f.deleted, f.binary) {
                            (true, _) => tr(cx, T::KindDelete).to_owned(),
                            (false, Some(size)) => tr_fill(
                                cx,
                                T::Binary,
                                &[("size", &size_words(size, spectrum_ui::locale(cx)))],
                            ),
                            (false, None) => format!("+{added} −{removed}"),
                        }),
                )
                .child(
                    button(
                        SharedString::from(format!("agent-local-file-apply-{fi}")),
                        tr(cx, T::Apply),
                        Tone::Apply,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.local_file(fi, true, cx))),
                )
                .child(
                    button(
                        SharedString::from(format!("agent-local-file-reject-{fi}")),
                        tr(cx, T::Reject),
                        Tone::Reject,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.local_file(fi, false, cx))),
                );
            let whole =
                cursor == Some((fi, 0)) && (f.deleted || f.binary.is_some() || r.hunks.is_empty());
            let reveal = || crate::foot::reveal(&self.local.scroll, &self.local.reveal);
            let mut card = div()
                .rounded(px(RADIUS_CARD))
                .border_1()
                .border_color(if whole { theme.accent } else { theme.border })
                .when(whole, |d| d.on_prepaint(reveal()))
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(head);
            if !f.deleted && f.binary.is_none() {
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
                                d.border_l_2()
                                    .border_color(theme.accent)
                                    .on_prepaint(reveal())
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
                                    .child(
                                        div()
                                            .flex_1()
                                            .child(hunks::place_in(h, spectrum_ui::locale(cx))),
                                    )
                                    .when(h.base.is_some(), |d| d.child(tr(cx, T::OverlapsEdits)))
                                    .child(
                                        button(
                                            SharedString::from(format!(
                                                "agent-local-hunk-apply-{fi}-{hi}"
                                            )),
                                            tr(cx, T::Apply),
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
                                            tr(cx, T::Reject),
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
                            .children(
                                gone.iter()
                                    .map(|l| line(l, "−", theme.red_text(), theme.red_soft)),
                            )
                            .children(
                                h.lines
                                    .iter()
                                    .map(|l| line(l, "+", theme.green_text(), theme.green_soft)),
                            ),
                    );
                }
            }
            out = out.child(card.child(spectrum_ui::corners(RADIUS_CARD, theme.bg_panel)));
        }
        Some(out.into_any_element())
    }
}

/// "12 KB", "3.4 MB".
#[allow(clippy::cast_precision_loss, reason = "a size to read")]
fn size_words(size: u64, locale: spectrum_ui::i18n::Locale) -> String {
    match size {
        0..1024 => spectrum_ui::i18n::Message::fill(T::Bytes, locale, &[("n", &size)]),
        1024..1_048_576 => format!("{} KB", size.div_ceil(1024)),
        _ => format!("{:.1} MB", size as f64 / 1_048_576.),
    }
}

/// Every place J and K stop at, as (file, hunk): each hunk, a deleted or binary file once.
fn local_places(files: &[LocalFile]) -> Vec<(usize, usize)> {
    files
        .iter()
        .enumerate()
        .flat_map(|(f, file)| {
            let n = if file.deleted || file.binary.is_some() {
                1
            } else {
                file.shown().hunks.len().max(1)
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
            binary: None,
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
    fn a_binary_file_is_reviewed_whole() {
        let change = Change {
            path: "figure.png".into(),
            kind: ChangeKind::Modified,
            binary: true,
            before_hash: Some("a".into()),
            after_hash: Some("b".into()),
            size: 2048,
            original: None,
            proposed: None,
        };
        let files = files_of(&[change], |_| panic!("a binary file isn't read as text"));
        assert_eq!(files[0].binary, Some(2048));
        assert!(!files[0].done());
        assert_eq!(size_words(2048, spectrum_ui::i18n::Locale::EnAu), "2 KB");
    }

    #[test]
    fn the_users_own_edits_stay() {
        let f = file("a\nb\n", "a\nB\n", "x\nb\n");
        let (write, left) = choose(&f, Some(0), None);
        assert_eq!(write, Some(Some("x\nB\n".into())));
        assert_eq!(left, None);
    }

    const BEFORE: &str = "a\nb\nc\nd\ne\n";

    fn change(kind: ChangeKind, proposed: Option<&str>) -> Change {
        Change {
            path: "one.tex".into(),
            kind,
            binary: false,
            before_hash: Some(spectrum_ai::workspace::file_hash(BEFORE.as_bytes())),
            after_hash: proposed.map(|p| spectrum_ai::workspace::file_hash(p.as_bytes())),
            size: 0,
            original: Some(BEFORE.into()),
            proposed: Some(proposed.unwrap_or_default().into()),
        }
    }

    fn agent(t: &mut crate::workspace::tests::Loop<'_>) -> gpui_kit::Entity<AgentPanel> {
        t.update(|w, window, cx| w.set_agent_open(true, window, cx));
        t.cx.run_until_parked();
        t.update(|w, _, _| w.agent())
            .unwrap_or_else(|| panic!("the agent opens"))
    }

    /// ai-02
    #[gpui_kit::test]
    fn apply_all_keeps_what_was_typed_while_the_agent_worked(cx: &mut gpui_kit::TestAppContext) {
        let mut t = crate::workspace::tests::open(&[("one.tex", BEFORE)], cx);
        let panel = agent(&mut t);
        t.type_in("one.tex", "typed ");
        t.pause();
        t.cx.update(|_, cx| {
            panel.update(cx, |p, cx| {
                p.local.changes = vec![change(ChangeKind::Modified, Some("a\nb\nc\nd\nE\n"))];
                p.local_apply(cx);
            });
        });
        t.pause();
        assert_eq!(t.text("one.tex"), "typed a\nb\nc\nd\nE\n");
    }

    /// panels-02
    #[gpui_kit::test]
    fn a_hunk_applied_keeps_what_is_typed_and_not_saved(cx: &mut gpui_kit::TestAppContext) {
        let mut t = crate::workspace::tests::open(&[("one.tex", BEFORE)], cx);
        let panel = agent(&mut t);
        t.type_in("one.tex", "typed ");
        t.cx.update(|_, cx| {
            panel.update(cx, |p, cx| {
                let c = change(ChangeKind::Modified, Some("a\nb\nc\nd\nE\n"));
                p.show_local_review(vec![c], cx);
            });
        });
        t.cx.run_until_parked();
        t.cx.update(|_, cx| panel.update(cx, |p, cx| p.local_hunk(0, 0, true, cx)));
        t.pause();
        assert_eq!(t.text("one.tex"), "typed a\nb\nc\nd\nE\n");
    }

    /// panels-02: typed (and saved) while the review is open.
    #[gpui_kit::test]
    fn a_hunk_applied_keeps_what_was_typed_during_the_review(cx: &mut gpui_kit::TestAppContext) {
        let mut t = crate::workspace::tests::open(&[("one.tex", BEFORE)], cx);
        let panel = agent(&mut t);
        t.cx.update(|_, cx| {
            panel.update(cx, |p, cx| {
                let c = change(ChangeKind::Modified, Some("a\nb\nc\nd\nE\n"));
                p.show_local_review(vec![c], cx);
            });
        });
        t.cx.run_until_parked();
        t.type_in("one.tex", "typed ");
        t.pause();
        t.cx.update(|_, cx| panel.update(cx, |p, cx| p.local_hunk(0, 0, true, cx)));
        t.pause();
        assert_eq!(t.text("one.tex"), "typed a\nb\nc\nd\nE\n");
    }

    /// panels-04
    #[gpui_kit::test(iterations = 5)]
    fn two_quick_accepts_both_stay(cx: &mut gpui_kit::TestAppContext) {
        two_accepts(false, cx);
    }

    #[gpui_kit::test]
    fn two_slow_accepts_both_stay(cx: &mut gpui_kit::TestAppContext) {
        two_accepts(true, cx);
    }

    fn two_accepts(slow: bool, cx: &mut gpui_kit::TestAppContext) {
        let mut t = crate::workspace::tests::open(&[("one.tex", BEFORE)], cx);
        let panel = agent(&mut t);
        t.cx.update(|_, cx| {
            panel.update(cx, |p, cx| {
                let c = change(ChangeKind::Modified, Some("A\nb\nc\nd\nE\n"));
                p.show_local_review(vec![c], cx);
            });
        });
        t.cx.run_until_parked();
        t.cx.update(|_, cx| panel.update(cx, |p, cx| p.local_hunk(0, 0, true, cx)));
        if slow {
            t.pause();
        }
        t.cx.update(|_, cx| panel.update(cx, |p, cx| p.local_hunk(0, 0, true, cx)));
        t.pause();
        assert_eq!(t.text("one.tex"), "A\nb\nc\nd\nE\n");
    }

    /// panels-05
    #[cfg(unix)]
    #[gpui_kit::test]
    fn a_change_that_could_not_be_written_is_still_there(cx: &mut gpui_kit::TestAppContext) {
        use std::os::unix::fs::PermissionsExt as _;
        let mut t =
            crate::workspace::tests::open(&[("main.tex", "x\n"), ("ch/one.tex", BEFORE)], cx);
        t.update(|w, window, cx| w.close_tab(std::path::Path::new("ch/one.tex"), window, cx));
        t.pause();
        let panel = agent(&mut t);
        let folder = t.root.join("ch");
        let mode = |m| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(m));
        mode(0o555).unwrap_or_else(|e| panic!("{e}"));
        t.cx.update(|_, cx| {
            panel.update(cx, |p, cx| {
                let mut c = change(ChangeKind::Modified, Some("a\nb\nc\nd\nE\n"));
                c.path = "ch/one.tex".into();
                p.local.changes = vec![c];
                p.local_apply(cx);
            });
        });
        t.pause();
        mode(0o755).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(t.disk("ch/one.tex"), BEFORE, "the write failed");
        let left = t.cx.read(|cx| {
            let p = panel.read(cx);
            p.local.changes.len() + p.local.review.as_ref().map_or(0, Vec::len)
        });
        assert_eq!(left, 1, "the change is gone though nothing was written");
    }
}
