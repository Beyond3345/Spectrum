//! Changing the text: typing, deleting, new lines, indenting, undo and the clipboard.
//! Smart typing (closing `$`, continuing `\item`) and snippets are `typing.rs`'s.

use std::ops::Range;

use gpui::{ClipboardItem, Context};

use super::movement::{after, before, line_at, word_after, word_before};
use super::{EditorEvent, EditorView};
use crate::display::TAB_SIZE;
use crate::{Applied, Buffer, Edit, EditKind, Selection, SelectionSet, Transaction};

impl EditorView {
    /// Applies a transaction as this view and takes the selections it leaves. For a change the app makes (an
    /// AI edit, a rename, a format): the document then no longer counts as all the person's own
    /// ([`crate::SharedDocument::all_own`]).
    pub fn edit(&mut self, tx: Transaction, cx: &mut Context<Self>) -> Applied {
        let origin = Some(cx.entity_id());
        let applied = self
            .document
            .update(cx, |d, cx| d.apply(tx, &self.selections, origin, cx));
        self.edited(&applied, cx);
        applied
    }

    /// [`Self::edit`] for what the person does here themselves: typing, the clipboard, a pick from a menu.
    pub(crate) fn edit_own(&mut self, tx: Transaction, cx: &mut Context<Self>) -> Applied {
        let origin = Some(cx.entity_id());
        let applied = self
            .document
            .update(cx, |d, cx| d.apply_own(tx, &self.selections, origin, cx));
        self.edited(&applied, cx);
        applied
    }

    fn edited(&mut self, applied: &Applied, cx: &mut Context<Self>) {
        self.goal_x = None;
        self.map_typing_state(&applied.changes);
        if !applied.changes.is_empty() {
            cx.emit(EditorEvent::Edited);
        }
        self.selections_moved(applied.selections.clone(), cx);
    }

    /// Replaces, for every selection, the range `change` gives with the text it gives, and
    /// leaves a cursor after each replacement. Replacements that would overlap are dropped.
    pub(crate) fn replace_each(
        &mut self,
        kind: EditKind,
        cx: &mut Context<Self>,
        change: impl Fn(&Selection, &Buffer) -> (Range<usize>, String),
    ) {
        let buffer = self.document.read(cx).buffer();
        let mut edits: Vec<Edit> = Vec::with_capacity(self.selections.len());
        let mut cursors = Vec::with_capacity(self.selections.len());
        let (mut primary, mut end, mut shift) = (0, 0, 0isize);
        for (i, selection) in self.selections.iter().enumerate() {
            let (range, text) = change(selection, buffer);
            if range.start >= end || edits.is_empty() {
                end = range.end;
                let edit = Edit::new(range.clone(), &text);
                #[allow(clippy::cast_possible_wrap)]
                {
                    shift += edit.text().len() as isize - range.len() as isize;
                }
                cursors.push(Selection::cursor(range.end.saturating_add_signed(shift)));
                edits.push(edit);
            }
            if i == self.selections.primary_index() {
                primary = cursors.len() - 1;
            }
        }
        let tx = Transaction::new(edits)
            .with_selections(SelectionSet::new(cursors, primary))
            .with_kind(kind);
        self.edit_own(tx, cx);
    }

    /// Types `text` over every selection. The input handler and paste come through here.
    pub fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.edit_own(Transaction::insert(&self.selections, text), cx);
    }

    pub(crate) fn delete(&mut self, forward: bool, word: bool, cx: &mut Context<Self>) {
        self.delete_text(forward, word, cx);
        // the list narrows to what is left typed, or closes
        if self.is_completing() {
            self.show_completions(false, cx);
        }
    }

    fn delete_text(&mut self, forward: bool, word: bool, cx: &mut Context<Self>) {
        if !forward && !word && self.smart_backspace(cx) {
            return;
        }
        let kind = if forward {
            EditKind::DeleteForward
        } else {
            EditKind::DeleteBackward
        };
        self.replace_each(kind, cx, |s, buffer| {
            let range = if !s.is_empty() {
                s.range()
            } else if forward {
                let to = if word {
                    word_after(buffer, s.head)
                } else {
                    after(buffer, s.head)
                };
                s.head..to
            } else if word {
                word_before(buffer, s.head)..s.head
            } else {
                // in the indent, Backspace goes back one indent stop, as in 2.8
                let column = buffer.offset_to_point(s.head).column;
                let indent = buffer.slice(s.head - column..s.head).to_string();
                if column > 0 && indent.bytes().all(|b| b == b' ') {
                    s.head - ((column - 1) % TAB_SIZE + 1)..s.head
                } else {
                    before(buffer, s.head)..s.head
                }
            };
            (range, String::new())
        });
    }

    /// A line break that keeps the line's indent.
    pub(crate) fn newline(&mut self, cx: &mut Context<Self>) {
        if self.smart_newline(cx) {
            return;
        }
        self.replace_each(EditKind::Other, cx, |s, buffer| {
            let start = buffer.offset_to_point(s.start());
            let line = buffer.line(start.line).to_string();
            let indent: String = line[..start.column]
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            (s.range(), format!("\n{indent}"))
        });
    }

    /// Tab: spaces to the next indent stop at a cursor; with text selected, indents its lines.
    pub(crate) fn tab(&mut self, cx: &mut Context<Self>) {
        if self.accept_ghost(cx) || self.snippet_tab(true, cx) {
            return;
        }
        if self.selections.iter().any(|s| !s.is_empty()) {
            self.indent_lines(true, cx);
            return;
        }
        self.replace_each(EditKind::Other, cx, |s, buffer| {
            let point = buffer.offset_to_point(s.head);
            let column = buffer.slice(s.head - point.column..s.head).chars().count();
            (s.range(), " ".repeat(TAB_SIZE - column % TAB_SIZE))
        });
    }

    /// Adds or takes one indent at the start of every line a selection touches.
    pub(crate) fn indent_lines(&mut self, indent: bool, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let mut lines: Vec<usize> = self
            .selections
            .iter()
            .flat_map(|s| {
                let (first, last) = (
                    buffer.offset_to_point(s.start()),
                    buffer.offset_to_point(s.end()),
                );
                // a selection that ends at the start of a line does not include that line
                let last = last.line - usize::from(last.column == 0 && last.line > first.line);
                first.line..=last
            })
            .collect();
        lines.dedup();
        let edits = lines
            .into_iter()
            .filter_map(|line| {
                let range = buffer.line_range(line);
                if indent {
                    return (!range.is_empty())
                        .then(|| Edit::new(range.start..range.start, &" ".repeat(TAB_SIZE)));
                }
                let text = buffer.slice(range.clone()).to_string();
                let spaces = text
                    .bytes()
                    .take(TAB_SIZE)
                    .take_while(|b| *b == b' ')
                    .count();
                let remove = if text.starts_with('\t') { 1 } else { spaces };
                (remove > 0).then(|| Edit::new(range.start..range.start + remove, ""))
            })
            .collect();
        self.edit_own(Transaction::new(edits), cx);
    }

    pub(crate) fn undo(&mut self, cx: &mut Context<Self>) {
        self.snippet = None;
        let origin = Some(cx.entity_id());
        if let Some(applied) = self.document.update(cx, |d, cx| d.undo(origin, cx)) {
            self.edited(&applied, cx);
        }
    }

    pub(crate) fn redo(&mut self, cx: &mut Context<Self>) {
        self.snippet = None;
        let origin = Some(cx.entity_id());
        if let Some(applied) = self.document.update(cx, |d, cx| d.redo(origin, cx)) {
            self.edited(&applied, cx);
        }
    }

    pub(crate) fn select_all(&mut self, cx: &mut Context<Self>) {
        let len = self.document.read(cx).buffer().len();
        self.selections = Selection::new(0, len).into();
        cx.emit(EditorEvent::SelectionsChanged);
        cx.notify();
    }

    /// The selected text, one line per selection; with nothing selected, the cursor's lines
    /// (as 2.8 copied a whole line). The ranges are what Cut removes.
    fn clipboard_ranges(&self, cx: &Context<Self>) -> Vec<Range<usize>> {
        let buffer = self.document.read(cx).buffer();
        if self.selections.iter().any(|s| !s.is_empty()) {
            return self
                .selections
                .iter()
                .filter(|s| !s.is_empty())
                .map(Selection::range)
                .collect();
        }
        let mut ranges: Vec<Range<usize>> = self
            .selections
            .iter()
            .map(|s| line_at(buffer, s.head))
            .collect();
        ranges.dedup();
        ranges
    }

    pub(crate) fn copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        let ranges = self.clipboard_ranges(cx);
        let buffer = self.document.read(cx).buffer();
        // whole lines bring their own line breaks; a last line without one gets it
        let whole_lines = self.selections.iter().all(Selection::is_empty);
        let mut text = ranges
            .iter()
            .map(|r| buffer.slice(r.clone()).to_string())
            .collect::<Vec<_>>()
            .join(if whole_lines { "" } else { "\n" });
        if whole_lines && !text.ends_with('\n') {
            text.push('\n');
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        if cut {
            let edits = ranges.into_iter().map(|r| Edit::new(r, "")).collect();
            self.edit_own(Transaction::new(edits), cx);
        }
    }

    /// Pastes the clipboard's text. Copied from as many cursors as there are now, each cursor
    /// gets its own line back.
    pub(crate) fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        // a copied image file, or a screenshot, goes to Insert figure; text that comes with an
        // image (from Word, say) pastes as text, as in 2.8
        let mut text_entry = false;
        for entry in item.entries() {
            match entry {
                gpui::ClipboardEntry::ExternalPaths(paths) => {
                    let figures: Vec<_> = paths
                        .paths()
                        .iter()
                        .filter(|p| crate::insert::is_figure_file(p))
                        .cloned()
                        .collect();
                    if !figures.is_empty() {
                        cx.emit(super::ImageEvent::Files(figures));
                        return;
                    }
                }
                gpui::ClipboardEntry::String(_) => text_entry = true,
                gpui::ClipboardEntry::Image(_) => {}
            }
        }
        if !text_entry
            && let Some(image) = item.entries().iter().find_map(|e| match e {
                gpui::ClipboardEntry::Image(image) => Some(image.clone()),
                _ => None,
            })
        {
            cx.emit(super::ImageEvent::Pasted(image));
            return;
        }
        let Some(text) = item.text() else {
            return;
        };
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let lines: Vec<&str> = text.split('\n').collect();
        let count = self.selections.len();
        if count > 1 && lines.len() == count {
            let starts: Vec<usize> = self.selections.iter().map(Selection::start).collect();
            self.replace_each(EditKind::Other, cx, |s, _| {
                let at = starts.partition_point(|start| *start < s.start());
                (s.range(), lines[at].to_owned())
            });
        } else {
            self.type_text(&text, cx);
        }
        self.document.update(cx, |d, _| d.break_undo_group());
    }
}
