//! Text from the platform: typed characters and input-method composition, in UTF-16 as the
//! platform counts. Enough here for typing and a single composition; session 2d completes and
//! hand-tests it (Cantonese, Pinyin, Japanese; compositions at several cursors).

use std::ops::Range;

use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window};

use super::EditorView;
use crate::{Edit, EditKind, Selection, SelectionSet, Transaction};

impl EditorView {
    /// The text being composed, as a byte range, for the element to underline.
    pub(crate) fn marked_range(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    /// Replaces one range with `text` and leaves the cursor after it.
    fn replace_range(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) -> usize {
        let edit = Edit::new(range.clone(), text);
        let end = range.start + edit.text().len();
        let tx = Transaction::new(vec![edit])
            .with_selections(SelectionSet::cursor(end))
            .with_kind(EditKind::Insert);
        self.edit(tx, cx);
        end
    }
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
        let marked = self.marked.clone()?;
        Some(self.document.read(cx).buffer().range_to_utf16(marked))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.marked.take().is_some() {
            self.document.update(cx, |d, _| d.end_undo_group());
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let buffer = self.document.read(cx).buffer();
        let range = range_utf16
            .map(|r| buffer.range_from_utf16(r))
            .or_else(|| self.marked.clone());
        match range {
            Some(range) => {
                self.replace_range(range, text, cx);
            }
            None => self.type_text(text, cx),
        }
        self.unmark_text(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let buffer = self.document.read(cx).buffer();
        let range = range_utf16
            .map(|r| buffer.range_from_utf16(r))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selections.primary().range());
        if self.marked.is_none() {
            // the whole composition is one undo step
            self.document.update(cx, |d, _| d.begin_undo_group());
        }
        let start = range.start;
        let end = self.replace_range(range, new_text, cx);
        self.marked = (end > start).then_some(start..end);
        if self.marked.is_none() {
            self.document.update(cx, |d, _| d.end_undo_group());
        }
        if let Some(selected) = new_selected_range_utf16 {
            // counted from the start of the composed text
            let buffer = self.document.read(cx).buffer();
            let base = buffer.offset_to_utf16(start);
            let selected = buffer.range_from_utf16(base + selected.start..base + selected.end);
            self.selections = Selection::new(selected.start, selected.end).into();
        }
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let start = self
            .document
            .read(cx)
            .buffer()
            .utf16_to_offset(range_utf16.start);
        self.caret_bounds(start, cx)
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
}
