//! Text from the platform: typed characters and input-method composition (Pinyin, Cantonese,
//! Japanese, the accent popover), in UTF-16 as the platform counts. A composition is typed at
//! every cursor and is one undo step; the platform's ranges are the primary cursor's, and the
//! other cursors take the same change relative to their own place (as Zed does).

use std::ops::Range;

use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window, point, px};

use super::EditorView;
use crate::{Edit, EditKind, Selection, SelectionSet, Transaction};

impl EditorView {
    /// The text being composed, as byte ranges, for the element to underline.
    pub(crate) fn marked_ranges(&self) -> &[Range<usize>] {
        &self.marked
    }

    /// The ranges a platform edit replaces at each cursor: the composition (else the
    /// selections), moved as the platform's `range_utf16` moves the primary's.
    fn targets(&self, range_utf16: Option<Range<usize>>, cx: &Context<Self>) -> Vec<Range<usize>> {
        let buffer = self.document.read(cx).buffer();
        let bases: Vec<Range<usize>> = if self.marked.is_empty() {
            self.selections.iter().map(Selection::range).collect()
        } else {
            self.marked.clone()
        };
        let Some(asked) = range_utf16 else {
            return bases;
        };
        let primary = self.selections.primary_index().min(bases.len() - 1);
        let base = buffer.range_to_utf16(bases[primary].clone());
        #[allow(clippy::cast_possible_wrap)]
        let (start, end) = (
            asked.start as isize - base.start as isize,
            asked.end as isize - base.end as isize,
        );
        let mut targets: Vec<Range<usize>> = bases
            .into_iter()
            .map(|b| {
                let b = buffer.range_to_utf16(b);
                let from = b.start.saturating_add_signed(start);
                let to = b.end.saturating_add_signed(end).max(from);
                buffer.range_from_utf16(from..to)
            })
            .collect();
        // targets that now overlap would be dropped by the document; keep the first
        targets.dedup_by(|next, kept| next.start < kept.end);
        targets
    }

    /// Replaces each target with `text`. Returns where each replacement now starts.
    fn replace_targets(
        &mut self,
        targets: &[Range<usize>],
        text: &str,
        cx: &mut Context<Self>,
    ) -> Vec<usize> {
        let mut starts = Vec::with_capacity(targets.len());
        let mut shift = 0isize;
        for t in targets {
            starts.push(t.start.saturating_add_signed(shift));
            #[allow(clippy::cast_possible_wrap)]
            {
                shift += text.len() as isize - t.len() as isize;
            }
        }
        let cursors = starts
            .iter()
            .map(|s| Selection::cursor(s + text.len()))
            .collect();
        let primary = self.selections.primary_index().min(targets.len() - 1);
        let edits = targets.iter().map(|t| Edit::new(t.clone(), text)).collect();
        let tx = Transaction::new(edits)
            .with_selections(SelectionSet::new(cursors, primary))
            .with_kind(EditKind::Insert);
        self.edit_composing(tx, cx);
        starts
    }

    /// What is composed so far stays as typed text, and the next edit is an undo step of its own.
    pub(super) fn end_composition(&mut self, cx: &mut Context<Self>) {
        if !self.marked.is_empty() {
            self.marked.clear();
            self.document.update(cx, |d, _| d.end_undo_group());
            cx.notify();
        }
    }
}

/// A UTF-16 offset into `text` as a byte offset, clamped.
fn utf16_to_byte(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        if units >= utf16 {
            return at;
        }
        units += c.len_utf16();
    }
    text.len()
}

impl EntityInputHandler for EditorView {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let buffer = self.document.read(cx).buffer();
        let range = buffer.range_from_utf16(range_utf16);
        *adjusted_range = Some(buffer.range_to_utf16(range.clone()));
        Some(buffer.slice(range).to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let primary = self.selections.primary();
        Some(UTF16Selection {
            range: self
                .document
                .read(cx)
                .buffer()
                .range_to_utf16(primary.range()),
            reversed: primary.is_reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        let primary = self
            .selections
            .primary_index()
            .min(self.marked.len().checked_sub(1)?);
        let marked = self.marked.get(primary)?.clone();
        Some(self.document.read(cx).buffer().range_to_utf16(marked))
    }

    /// The composition stays as typed text.
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.end_composition(cx);
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.marked.is_empty() && range_utf16.is_none() {
            // plain typing: smart typing may pair or step over
            self.type_keys(text, cx);
            self.typed_for_completion(text, cx);
            return;
        }
        // a committed composition, or the accent popover replacing the letter before
        let targets = self.targets(range_utf16, cx);
        self.replace_targets(&targets, text, cx);
        // macOS commits a candidate without a following unmark, so the composition ends here
        self.end_composition(cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.marked.is_empty() {
            // the whole composition is one undo step, apart from the typing before it
            self.document.update(cx, |d, _| {
                d.break_undo_group();
                d.begin_undo_group();
            });
        }
        let targets = self.targets(range_utf16, cx);
        let starts = self.replace_targets(&targets, new_text, cx);
        if new_text.is_empty() {
            // the composition was cancelled
            self.end_composition(cx);
            return;
        }
        self.marked = starts.iter().map(|s| *s..s + new_text.len()).collect();
        if let Some(selected) = new_selected_range_utf16 {
            // counted from the start of the composed text
            let (from, to) = (
                utf16_to_byte(new_text, selected.start),
                utf16_to_byte(new_text, selected.end),
            );
            let selections = starts
                .iter()
                .map(|s| Selection::new(s + from, s + to.max(from)))
                .collect();
            let primary = self.selections.primary_index();
            self.selections = SelectionSet::new(selections, primary);
        }
        cx.notify();
    }

    /// Where the candidate window goes: under the composed text, in window coordinates; the
    /// primary cursor's caret when that text is off screen.
    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let buffer = self.document.read(cx).buffer();
        let range = buffer.range_from_utf16(range_utf16);
        let start = self
            .caret_bounds(range.start, cx)
            .or_else(|| self.caret_bounds(self.selections.primary().head, cx))?;
        let end_x = self
            .caret_bounds(range.end, cx)
            .filter(|end| end.origin.y == start.origin.y)
            .map_or(start.origin.x, |end| end.origin.x);
        Some(Bounds::from_corners(
            start.origin,
            point(end_x.max(start.origin.x + px(1.)), start.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let offset = self.frame.as_ref()?.offset_at(point)?;
        Some(self.document.read(cx).buffer().offset_to_utf16(offset))
    }

    fn text_length_utf16(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<usize> {
        Some(self.document.read(cx).buffer().len_utf16())
    }

    /// The platform moves the selection (a system selection handle, the macOS input method).
    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let buffer = self.document.read(cx).buffer();
        let range = buffer.range_from_utf16(range_utf16);
        let previous = self.selections.primary();
        // the end that moved holds the cursor
        let selection = if !range.is_empty() && range.end == previous.start() {
            Selection::new(range.end, range.start)
        } else {
            Selection::new(range.start, range.end)
        };
        self.set_selections(selection.into(), cx);
    }

    /// Not in Vim's Normal and Visual modes either, where letters are commands.
    fn accepts_text_input(&self, window: &mut Window, _: &mut Context<Self>) -> bool {
        self.focus_handle.is_focused(window) && self.takes_text()
    }
}
