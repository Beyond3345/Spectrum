//! Reviewing the agent's changes (AG21–AG25; 2.8's `HunkReview`): each file's changes against the file as it
//! is now, grouped under the headings they come under, each applied, rejected or edited by itself (J K to
//! move, A R E), Apply all and Reject all. Where the user changed the same lines since, the hunk offers Keep
//! mine, Use the agent's, Take both or Edit. A change of line endings is its own row; a file the agent
//! would delete goes to the Bin, whole. Every write goes through the workspace, after the sitting's
//! "Before AI changes" checkpoint.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::ElementExt as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, KeyDownEvent,
    ParentElement, ScrollHandle, SharedString, Styled, Window, div, prelude::*, px,
};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme};
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::input::{Textarea, TextareaState};
use spectrum_ui::{IconName, tr, tr_fill};

use crate::actions::ApplyHunkEdit;

use super::hunks::{self, Choice, Hunk, Review};
use super::panel::AgentPanel;
use super::tray::{ChangeKind, TrayChange};
use super::view::{Tone, button};

struct FileReview {
    path: String,
    kind: ChangeKind,
    review: Review,
    sections: Vec<String>,
}

/// A hunk being edited: its file, its index and the editor.
struct Editing {
    path: String,
    hunk: usize,
    input: Entity<TextareaState>,
}

pub(super) struct ReviewState {
    files: Vec<FileReview>,
    /// The hunk J and K move between: (file, hunk).
    cursor: (usize, usize),
    /// The list, and whether it has yet to show the cursor's row.
    scroll: ScrollHandle,
    reveal: Rc<Cell<bool>>,
    editing: Option<Editing>,
}

fn file_review(c: &TrayChange) -> FileReview {
    let review = c.review();
    FileReview {
        sections: hunks::sections(&c.path, &review),
        path: c.path.clone(),
        kind: c.kind,
        review,
    }
}

/// Where hunk `ix` of `old` is in `new`: the nearest one that puts the same lines in the same lines' place, else
/// (the user changed those since) the only one that puts the same lines in.
fn same_hunk(old: &Review, ix: usize, new: &Review) -> Option<usize> {
    let was = old.hunks.get(ix)?;
    let lines = |r: &Review, h: &Hunk| r.mine[h.start..h.end].to_vec();
    let from = lines(old, was);
    let puts = || (0..new.hunks.len()).filter(|i| new.hunks[*i].lines == was.lines);
    let same = puts()
        .filter(|i| lines(new, &new.hunks[*i]) == from)
        .min_by_key(|i| i.abs_diff(ix));
    same.or_else(|| {
        let mut alike = puts().filter(|_| !was.lines.is_empty());
        alike.next().filter(|_| alike.next().is_none())
    })
}

impl ReviewState {
    pub fn new(tray: &[TrayChange], _cx: &App) -> Self {
        Self {
            files: tray.iter().map(file_review).collect(),
            cursor: (0, 0),
            scroll: ScrollHandle::new(),
            reveal: Rc::default(),
            editing: None,
        }
    }

    /// The tray changed (an apply, the user's edits): the review follows it, the cursor kept in range, and a
    /// hunk being edited stays open while it is still there.
    pub fn sync(&mut self, tray: &[TrayChange]) {
        let had = std::mem::replace(&mut self.files, tray.iter().map(file_review).collect());
        self.editing = self.editing.take().and_then(|editing| {
            let of = |files: &[FileReview]| files.iter().position(|f| f.path == editing.path);
            let (old, new) = (&had[of(&had)?], &self.files[of(&self.files)?]);
            let hunk = same_hunk(&old.review, editing.hunk, &new.review)?;
            Some(Editing { hunk, ..editing })
        });
        let file = self.cursor.0.min(self.files.len().saturating_sub(1));
        let last = self
            .files
            .get(file)
            .map_or(0, |f| f.review.hunks.len().saturating_sub(1));
        self.cursor = (file, self.cursor.1.min(last));
    }

    /// Every hunk in order, as (file, hunk).
    fn places(&self) -> Vec<(usize, usize)> {
        self.files
            .iter()
            .enumerate()
            .flat_map(|(f, r)| (0..r.review.hunks.len().max(1)).map(move |h| (f, h)))
            .collect()
    }

    fn step(&mut self, by: isize) {
        let places = self.places();
        let at = places.iter().position(|p| *p == self.cursor).unwrap_or(0);
        let next = at
            .saturating_add_signed(by)
            .min(places.len().saturating_sub(1));
        if let Some(p) = places.get(next) {
            self.cursor = *p;
            self.reveal.set(true);
        }
    }
}

impl AgentPanel {
    fn hunk_choice(&mut self, file: usize, choice: &Choice, cx: &mut Context<Self>) {
        let Some(f) = self.review.as_ref().and_then(|r| r.files.get(file)) else {
            return;
        };
        let path = f.path.clone();
        let settled = hunks::settle(&f.review, choice);
        let base = f.review.mine.concat();
        let left = Some((settled.original, settled.proposed));
        match settled.content {
            Some(content) => {
                let every = Self::every_apply(cx);
                self.write_change(path, Some(content), base, left, every, cx);
            }
            None => self.settle_change(&path, left, cx),
        }
    }

    /// Apply a hunk, with other lines than the agent's when given (Take both, an edit).
    pub fn apply_hunk(
        &mut self,
        file: usize,
        hunk: usize,
        lines: Option<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        let mut choice = Choice {
            apply: vec![hunk],
            ..Choice::default()
        };
        if let Some(lines) = lines {
            choice.lines.insert(hunk, lines);
        }
        self.hunk_choice(file, &choice, cx);
    }

    pub fn reject_hunk(&mut self, file: usize, hunk: usize, cx: &mut Context<Self>) {
        self.hunk_choice(
            file,
            &Choice {
                reject: vec![hunk],
                ..Choice::default()
            },
            cx,
        );
    }

    fn eol_choice(&mut self, file: usize, apply: bool, cx: &mut Context<Self>) {
        self.hunk_choice(
            file,
            &Choice {
                eol: Some(apply),
                ..Choice::default()
            },
            cx,
        );
    }

    /// A deletion, whole: to the Bin, or the file kept.
    fn settle_deletion(&mut self, file: usize, apply: bool, cx: &mut Context<Self>) {
        let Some((path, base)) = self
            .review
            .as_ref()
            .and_then(|r| r.files.get(file))
            .map(|f| (f.path.clone(), f.review.mine.concat()))
        else {
            return;
        };
        if apply {
            let every = Self::every_apply(cx);
            self.write_change(path, None, base, None, every, cx);
        } else {
            self.settle_change(&path, None, cx);
        }
    }

    fn begin_edit(
        &mut self,
        file: usize,
        hunk: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((path, text)) = self.review.as_ref().and_then(|r| {
            let f = r.files.get(file)?;
            Some((
                f.path.clone(),
                hunks::edit_text(&f.review.hunks.get(hunk)?.lines),
            ))
        }) else {
            return;
        };
        let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 14));
        input.update(cx, |i, cx| {
            i.set_value(text, window, cx);
            i.focus(window, cx);
        });
        if let Some(r) = &mut self.review {
            r.cursor = (file, hunk);
            r.editing = Some(Editing { path, hunk, input });
        }
        cx.notify();
    }

    fn save_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        let Some(review) = &mut self.review else {
            return;
        };
        let Some(editing) = review.editing.take() else {
            return;
        };
        let Some(file) = review.files.iter().position(|f| f.path == editing.path) else {
            return;
        };
        let f = &review.files[file];
        let Some(h) = f.review.hunks.get(editing.hunk) else {
            return;
        };
        let lines = hunks::edited_lines(&f.review, h, &editing.input.read(cx).value());
        self.apply_hunk(file, editing.hunk, Some(lines), cx);
    }

    /// J K move, A applies, R rejects, E edits the hunk under the cursor.
    pub(super) fn review_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = &event.keystroke;
        let Some(review) = &mut self.review else {
            // a local agent's review: only while the panel itself has focus, not its message box
            if !keys.modifiers.modified()
                && self.focus_handle.is_focused(window)
                && self.local_review_key(&keys.key, cx)
            {
                cx.stop_propagation();
            }
            return;
        };
        if review.editing.is_some() {
            // the edit's own keys: Escape puts it away, ⌘/Ctrl-Return applies it ([`ApplyHunkEdit`]); focus
            // goes back to the review so its keys work again (2.8's closeEdit)
            if keys.key != "escape" || keys.modifiers.modified() {
                return;
            }
            review.editing = None;
            window.focus(&self.focus_handle, cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if keys.modifiers.modified() {
            return;
        }
        let (file, hunk) = review.cursor;
        let deleted = review
            .files
            .get(file)
            .is_some_and(|f| f.kind == ChangeKind::Deleted);
        // a row of its own when nothing else changed
        let endings = review
            .files
            .get(file)
            .is_some_and(|f| f.review.hunks.is_empty() && f.review.eol.is_some());
        match event.keystroke.key.as_str() {
            "j" | "down" => review.step(1),
            "k" | "up" => review.step(-1),
            "a" if deleted => self.settle_deletion(file, true, cx),
            "r" if deleted => self.settle_deletion(file, false, cx),
            "a" | "r" if endings => self.eol_choice(file, keys.key == "a", cx),
            "a" => self.apply_hunk(file, hunk, None, cx),
            "r" => self.reject_hunk(file, hunk, cx),
            "e" if !deleted && !endings => self.begin_edit(file, hunk, window, cx),
            "escape" => self.close_review(cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The review in the transcript's place.
    #[allow(
        clippy::too_many_lines,
        reason = "a file's rows: deletion, line endings, hunks"
    )]
    pub(super) fn review_view(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let review = self.review.as_ref()?;
        let (label, added, removed) = super::tray::label(&self.tray, spectrum_ui::locale(cx));
        let renames = super::tray::renames(&self.tray);
        let mut list = div()
            .id("agent-review-list")
            .debug_selector(|| "agent-review-list".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&review.scroll)
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(10.));
        for (fi, f) in review.files.iter().enumerate() {
            let (a, r) = hunks::count(&f.review.hunks);
            let moved = renames.iter().find(|(new, _)| *new == f.path);
            let kind = match (f.kind, moved) {
                (_, Some(_)) => T::KindMoved,
                (ChangeKind::Created, _) => T::KindNew,
                (ChangeKind::Modified, _) => T::KindChanged,
                (ChangeKind::Deleted, _) => T::KindDelete,
            };
            let open = f.path.clone();
            // a file that goes, or whose line endings alone change, is one row to the keys
            let whole = review.cursor == (fi, 0) && f.review.hunks.is_empty();
            let mut card = div()
                .flex_none()
                .rounded(px(RADIUS_CARD))
                .border_1()
                .border_color(if whole { theme.accent } else { theme.border })
                .overflow_hidden()
                .flex()
                .flex_col()
                .when(whole, |d| {
                    d.on_prepaint(crate::foot::reveal(&review.scroll, &review.reveal))
                })
                .child(
                    div()
                        .id(SharedString::from(format!("agent-review-file-{fi}")))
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
                        .cursor_pointer()
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(super::panel::AgentPanelEvent::OpenFile(open.clone()));
                        }))
                        .child(
                            div()
                                .text_size(px(10.))
                                .px(px(6.))
                                .rounded_full()
                                .bg(match f.kind {
                                    ChangeKind::Created => theme.green_soft,
                                    ChangeKind::Modified => theme.accent_soft,
                                    ChangeKind::Deleted => theme.red_soft,
                                })
                                .whitespace_nowrap()
                                .child(tr(cx, kind)),
                        )
                        .child(div().min_w_0().font_weight(FontWeight::SEMIBOLD).child(
                            match moved {
                                Some((_, old)) => format!("{old} → {}", f.path),
                                None => f.path.clone(),
                            },
                        ))
                        .child(
                            div()
                                .text_color(theme.text_tertiary)
                                .child(format!("+{a} −{r}")),
                        ),
                );
            if f.kind == ChangeKind::Deleted {
                card = card.child(
                    div()
                        .p(px(10.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(140.))
                                .text_color(theme.text_secondary)
                                .child(tr(
                                    cx,
                                    if cfg!(windows) {
                                        T::WouldDeleteRecycleBin
                                    } else {
                                        T::WouldDeleteBin
                                    },
                                )),
                        )
                        .child(
                            button(
                                format!("agent-bin-{fi}"),
                                tr(
                                    cx,
                                    if cfg!(windows) {
                                        T::MoveToRecycleBin
                                    } else {
                                        T::MoveToBin
                                    },
                                ),
                                Tone::Apply,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.settle_deletion(fi, true, cx);
                                },
                            )),
                        )
                        .child(
                            button(
                                format!("agent-keep-{fi}"),
                                tr(cx, T::KeepTheFile),
                                Tone::Reject,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.settle_deletion(fi, false, cx);
                                },
                            )),
                        ),
                );
                list = list.child(card);
                continue;
            }
            if let Some((from, to)) = f.review.eol {
                card = card.child(
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .border_b_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(140.))
                                .text_color(theme.text_secondary)
                                .child(tr_fill(
                                    cx,
                                    T::LineEndings,
                                    &[("from", &from.name()), ("to", &to.name())],
                                )),
                        )
                        .child(
                            button(
                                format!("agent-eol-a-{fi}"),
                                tr(cx, T::Apply),
                                Tone::Apply,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.eol_choice(fi, true, cx);
                                },
                            )),
                        )
                        .child(
                            button(
                                format!("agent-eol-r-{fi}"),
                                tr(cx, T::Reject),
                                Tone::Reject,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.eol_choice(fi, false, cx);
                                },
                            )),
                        ),
                );
            }
            let mut heading = String::new();
            for (hi, h) in f.review.hunks.iter().enumerate() {
                let section = f.sections.get(hi).cloned().unwrap_or_default();
                if !section.is_empty() && section != heading {
                    card = card.child(
                        div()
                            .px(px(10.))
                            .pt(px(6.))
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_tertiary)
                            .child(section.clone()),
                    );
                }
                heading = section;
                let editing = review
                    .editing
                    .as_ref()
                    .filter(|e| e.path == f.path && e.hunk == hi)
                    .map(|e| e.input.clone());
                card = card.child(self.hunk_view(
                    fi,
                    hi,
                    h,
                    f,
                    review.cursor == (fi, hi),
                    editing,
                    theme,
                    cx,
                ));
            }
            list = list.child(card.child(spectrum_ui::corners(RADIUS_CARD, theme.bg_panel)));
        }
        let header = div()
            .flex_none()
            .px(px(10.))
            .py(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(120.))
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr(cx, T::ReviewChanges)),
                    )
                    .child(
                        div()
                            .text_color(theme.text_tertiary)
                            .child(format!("{label} +{added} −{removed}")),
                    ),
            )
            .child(
                button(
                    "agent-compare-pdf",
                    tr(
                        cx,
                        if self.compare.is_some() {
                            T::Changes
                        } else {
                            T::PdfBeforeAfter
                        },
                    ),
                    Tone::Plain,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_compare(cx))),
            )
            .child(
                button("agent-apply-all", tr(cx, T::ApplyAll), Tone::Apply, theme)
                    .on_click(cx.listener(|this, _, _, cx| this.settle_all(true, cx))),
            )
            .child(
                button(
                    "agent-reject-all",
                    tr(cx, T::RejectAll),
                    Tone::Reject,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| this.settle_all(false, cx))),
            )
            .child(
                button("agent-review-done", tr(cx, T::Done), Tone::Plain, theme)
                    .on_click(cx.listener(|this, _, _, cx| this.close_review(cx))),
            );
        let keys = div()
            .flex_none()
            .px(px(10.))
            .py(px(4.))
            .text_size(px(11.))
            .text_color(theme.text_tertiary)
            .child(tr(cx, T::ReviewKeys));
        Some(
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(header)
                .child(match self.compare_view(theme, cx) {
                    Some(compare) => compare,
                    None => list.into_any_element(),
                })
                .child(keys)
                .into_any_element(),
        )
    }

    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "one hunk's card"
    )]
    fn hunk_view(
        &self,
        fi: usize,
        hi: usize,
        h: &Hunk,
        f: &FileReview,
        focused: bool,
        editing: Option<Entity<TextareaState>>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let line = |sign: &'static str, text: &str, bg, fg| {
            div()
                .px(px(10.))
                .py(px(1.))
                .bg(bg)
                .text_color(fg)
                .font_family(spectrum_theme::editor_font_family())
                .text_size(px(11.5))
                .child(format!("{sign} {}", text.trim_end_matches(['\n', '\r'])))
        };
        let overlap = h.base.is_some();
        let id = |part: &str| SharedString::from(format!("agent-{part}-{fi}-{hi}"));
        let mut actions = div().flex().flex_wrap().gap(px(4.));
        if editing.is_some() {
            actions = actions
                .child(
                    button(id("save"), tr(cx, T::ApplyEdit), Tone::Apply, theme)
                        .on_click(cx.listener(|this, _, window, cx| this.save_edit(window, cx))),
                )
                .child(
                    button(
                        id("cancel"),
                        tr(cx, spectrum_ui::i18n::ui::Key::Cancel),
                        Tone::Plain,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Some(r) = &mut this.review {
                            r.editing = None;
                        }
                        window.focus(&this.focus_handle, cx);
                        cx.notify();
                    })),
                );
        } else if overlap {
            let both = hunks::both(&f.review, h);
            actions = actions
                .child(
                    button(id("mine"), tr(cx, T::KeepMine), Tone::Plain, theme)
                        .on_click(cx.listener(move |this, _, _, cx| this.reject_hunk(fi, hi, cx))),
                )
                .child(
                    button(id("theirs"), tr(cx, T::UseTheAgents), Tone::Apply, theme).on_click(
                        cx.listener(move |this, _, _, cx| this.apply_hunk(fi, hi, None, cx)),
                    ),
                )
                .child(
                    button(id("both"), tr(cx, T::TakeBoth), Tone::Plain, theme).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.apply_hunk(fi, hi, Some(both.clone()), cx);
                        }),
                    ),
                )
                .child(
                    button(id("edit"), tr(cx, T::Edit), Tone::Plain, theme).on_click(
                        cx.listener(move |this, _, window, cx| this.begin_edit(fi, hi, window, cx)),
                    ),
                );
        } else {
            actions = actions
                .child(
                    button(id("apply"), tr(cx, T::Accept), Tone::Apply, theme).on_click(
                        cx.listener(move |this, _, _, cx| this.apply_hunk(fi, hi, None, cx)),
                    ),
                )
                .child(
                    button(id("reject"), tr(cx, T::Reject), Tone::Reject, theme)
                        .on_click(cx.listener(move |this, _, _, cx| this.reject_hunk(fi, hi, cx))),
                )
                .child(
                    button(id("edit"), tr(cx, T::Edit), Tone::Plain, theme).on_click(
                        cx.listener(move |this, _, window, cx| this.begin_edit(fi, hi, window, cx)),
                    ),
                );
        }
        let removed: Vec<_> = f.review.mine[h.start..h.end.min(f.review.mine.len())]
            .iter()
            .map(|l| line("−", l, theme.red_soft, theme.text).into_any_element())
            .collect();
        let body = match editing {
            Some(input) => div()
                .p(px(8.))
                .key_context("AgentEdit")
                .on_action(
                    cx.listener(|this, _: &ApplyHunkEdit, window, cx| this.save_edit(window, cx)),
                )
                .child(Textarea::new(&input))
                .into_any_element(),
            None => div()
                .flex()
                .flex_col()
                .children(removed)
                .children(
                    h.lines
                        .iter()
                        .map(|l| line("+", l, theme.green_soft, theme.text)),
                )
                .into_any_element(),
        };
        div()
            .id(id("hunk"))
            .border_t_1()
            .border_color(theme.border)
            .debug_selector(move || format!("agent-hunk-{fi}-{hi}"))
            .when_some(self.review.as_ref().filter(|_| focused), |d, r| {
                d.border_l_2()
                    .border_color(theme.accent)
                    .on_prepaint(crate::foot::reveal(&r.scroll, &r.reveal))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(r) = &mut this.review {
                    r.cursor = (fi, hi);
                }
                cx.notify();
            }))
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
                            .child(format!(
                                "{} · {}",
                                name_of(&f.path),
                                hunks::place_in(h, spectrum_ui::locale(cx))
                            )),
                    )
                    .child(actions),
            )
            .when(overlap, |d| {
                d.child(
                    div()
                        .mx(px(10.))
                        .mb(px(4.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(11.))
                        .text_color(theme.text_secondary)
                        .child(spectrum_ui::icon(IconName::TriangleAlert, 11., theme.amber))
                        .child(div().min_w_0().flex_1().child(tr(cx, T::YouChangedToo))),
                )
            })
            .child(body)
            .into_any_element()
    }
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
