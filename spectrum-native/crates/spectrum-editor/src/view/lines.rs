//! Commands on whole lines and on the selections themselves, for 2.8's shortcut table: comment,
//! move, duplicate and delete lines, wrap in `\textbf` and kin, add cursors and matches, go to the
//! matching bracket. Each is one undo step.

use std::ops::Range;

use gpui::{Context, Window};

use super::EditorView;
use super::movement::{Motion, matching_bracket, word_at};
use crate::{Buffer, Edit, EditKind, Language, Selection, SelectionSet, Transaction};

/// The lines each selection touches (a selection ending at a line's start leaves that line
/// out), merged where they meet, as (first, last) inclusive.
pub(crate) fn line_blocks(buffer: &Buffer, selections: &SelectionSet) -> Vec<(usize, usize)> {
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    for s in selections {
        let first = buffer.offset_to_point(s.start());
        let last = buffer.offset_to_point(s.end());
        let last = last.line - usize::from(last.column == 0 && last.line > first.line);
        match blocks.last_mut() {
            Some(b) if first.line <= b.1 + 1 => b.1 = b.1.max(last),
            _ => blocks.push((first.line, last)),
        }
    }
    blocks
}

/// The bytes of lines `first..=last`, with the line break after them when there is one.
fn block_range(buffer: &Buffer, (first, last): (usize, usize)) -> Range<usize> {
    let start = buffer.line_range(first).start;
    let end = if last + 1 < buffer.len_lines() {
        buffer.line_range(last + 1).start
    } else {
        buffer.len()
    };
    start..end
}

/// Moves a selection by `delta` bytes.
fn shifted(s: &Selection, delta: isize) -> Selection {
    Selection::new(
        s.anchor.saturating_add_signed(delta),
        s.head.saturating_add_signed(delta),
    )
}

/// How each language comments: a line prefix, or an opening and closing pair.
fn comment_tokens(language: Option<Language>) -> Option<(&'static str, Option<&'static str>)> {
    match language? {
        Language::Latex | Language::Bibtex => Some(("%", None)),
        Language::Typst => Some(("//", None)),
        Language::Markdown => Some(("<!--", Some("-->"))),
    }
}

#[allow(clippy::cast_possible_wrap)]
fn len(text: &str) -> isize {
    text.len() as isize
}

impl EditorView {
    /// 2.8's `deleteLine`: removes every line a selection touches.
    pub(crate) fn delete_lines(&mut self, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let edits = line_blocks(buffer, &self.selections)
            .into_iter()
            .map(|block| {
                let mut range = block_range(buffer, block);
                // the last line takes the break before it instead
                if range.end == buffer.len() && range.start > 0 && block.1 + 1 >= buffer.len_lines()
                {
                    range.start -= 1;
                }
                Edit::new(range, "")
            })
            .collect();
        self.edit_own(Transaction::new(edits), cx);
    }

    /// `selectLine`: the whole lines the selections touch, their line breaks too.
    pub(crate) fn select_line(&mut self, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let head = self.selections.primary().head;
        let lines: Vec<Selection> = line_blocks(buffer, &self.selections)
            .into_iter()
            .map(|block| block_range(buffer, block))
            .map(|r| Selection::new(r.start, r.end))
            .collect();
        let primary = lines.iter().rposition(|l| l.start() <= head).unwrap_or(0);
        self.set_selections(SelectionSet::new(lines, primary), cx);
    }

    /// `moveLineUp` / `moveLineDown`: each block of lines trades places with the line beside it.
    pub(crate) fn move_lines(&mut self, up: bool, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let blocks = line_blocks(buffer, &self.selections);
        let last_line = buffer.len_lines() - 1;
        if blocks
            .iter()
            .any(|b| (up && b.0 == 0) || (!up && b.1 >= last_line))
        {
            return;
        }
        let mut edits = Vec::new();
        let mut deltas = Vec::new();
        for (first, last) in blocks {
            let block = buffer.slice(buffer.line_range(first).start..buffer.line_range(last).end);
            let block = block.to_string();
            let (other_line, span) = if up {
                (
                    first - 1,
                    buffer.line_range(first - 1).start..buffer.line_range(last).end,
                )
            } else {
                (
                    last + 1,
                    buffer.line_range(first).start..buffer.line_range(last + 1).end,
                )
            };
            let other = buffer.line(other_line).to_string();
            let other = other.trim_end_matches('\n');
            let (text, delta) = if up {
                (format!("{block}\n{other}"), -(len(other) + 1))
            } else {
                (format!("{other}\n{block}"), len(other) + 1)
            };
            deltas.push((span.start..buffer.line_range(last).end, delta, 0));
            edits.push(Edit::new(span, &text));
        }
        let selections = self.selections_through(&deltas);
        self.edit_own(Transaction::new(edits).with_selections(selections), cx);
    }

    /// `copyLineUp` / `copyLineDown`: each block of lines is repeated; the selections go with the
    /// copy below when duplicating down.
    pub(crate) fn duplicate_lines(&mut self, up: bool, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let mut edits = Vec::new();
        let mut deltas = Vec::new();
        for (first, last) in line_blocks(buffer, &self.selections) {
            let lines = buffer.line_range(first).start..buffer.line_range(last).end;
            let block = buffer.slice(lines.clone()).to_string();
            if up {
                edits.push(Edit::new(lines.start..lines.start, &format!("{block}\n")));
                deltas.push((lines, 0, len(&block) + 1));
            } else {
                edits.push(Edit::new(lines.end..lines.end, &format!("\n{block}")));
                deltas.push((lines, len(&block) + 1, len(&block) + 1));
            }
        }
        let selections = self.selections_through(&deltas);
        self.edit_own(Transaction::new(edits).with_selections(selections), cx);
    }

    /// The selections, each moved by its own block's delta plus the text the blocks before it
    /// added. `blocks`: (the block's bytes, how far its selections move, bytes it adds).
    fn selections_through(&self, blocks: &[(Range<usize>, isize, isize)]) -> SelectionSet {
        let moved = self.selections.iter().map(|s| {
            let total: isize = blocks
                .iter()
                .map(|(range, own, added)| {
                    if range.end < s.start() {
                        *added
                    } else if range.start <= s.start() {
                        *own
                    } else {
                        0
                    }
                })
                .sum();
            shifted(s, total)
        });
        SelectionSet::new(moved.collect(), self.selections.primary_index())
    }

    /// `toggleComment`: line comments on or off for every line a selection touches (off when all
    /// of them already have one); Markdown wraps the lines in `<!-- -->`.
    pub(crate) fn toggle_comment(&mut self, cx: &mut Context<Self>) {
        let Some((open, close)) = comment_tokens(self.language(cx)) else {
            return;
        };
        let buffer = self.document.read(cx).buffer();
        let blocks = line_blocks(buffer, &self.selections);
        let mut edits = Vec::new();
        for (first, last) in blocks {
            let lines: Vec<(usize, String)> = (first..=last)
                .map(|l| (buffer.line_range(l).start, buffer.line(l).to_string()))
                .collect();
            if let Some(close) = close {
                let start = lines[0].0;
                let end = buffer.line_range(last).end;
                let text = buffer.slice(start..end).to_string();
                let trimmed = text.trim();
                if trimmed.starts_with(open) && trimmed.ends_with(close) {
                    let lead = text.len() - text.trim_start().len();
                    let o = start + lead;
                    let o_len =
                        open.len() + usize::from(text[lead + open.len()..].starts_with(' '));
                    let c = start + text.trim_end().len() - close.len();
                    let c_len = close.len() + usize::from(text[..c - start].ends_with(' '));
                    edits.push(Edit::new(o..o + o_len, ""));
                    edits.push(Edit::new(c + close.len() - c_len..c + close.len(), ""));
                } else {
                    edits.push(Edit::new(start..start, &format!("{open} ")));
                    edits.push(Edit::new(end..end, &format!(" {close}")));
                }
                continue;
            }
            let indent = |t: &str| t.len() - t.trim_start_matches([' ', '\t']).len();
            let filled: Vec<&(usize, String)> =
                lines.iter().filter(|(_, t)| !t.trim().is_empty()).collect();
            let all = !filled.is_empty()
                && filled
                    .iter()
                    .all(|(_, t)| t.trim_start_matches([' ', '\t']).starts_with(open));
            let column = filled.iter().map(|(_, t)| indent(t)).min().unwrap_or(0);
            for (start, text) in filled {
                if all {
                    let at = start + indent(text);
                    let rest = &text[indent(text) + open.len()..];
                    let n = open.len() + usize::from(rest.starts_with(' '));
                    edits.push(Edit::new(at..at + n, ""));
                } else {
                    let at = start + column;
                    edits.push(Edit::new(at..at, &format!("{open} ")));
                }
            }
        }
        self.edit_own(Transaction::new(edits), cx);
    }

    /// 2.8's `wrapIn`: each selection becomes `\cmd{…}` with its text still selected; a cursor
    /// gets `\cmd{}` with the cursor inside.
    pub(crate) fn wrap_in(&mut self, command: &str, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let mut edits = Vec::new();
        let mut selections = Vec::new();
        let mut shift = 0isize;
        for s in &self.selections {
            let text = buffer.slice(s.range()).to_string();
            let start = s.start().saturating_add_signed(shift) + command.len() + 2;
            selections.push(Selection::new(start, start + text.len()));
            shift += len(command) + 3;
            edits.push(Edit::new(s.range(), &format!("\\{command}{{{text}}}")));
        }
        let primary = self.selections.primary_index();
        let tx = Transaction::new(edits)
            .with_selections(SelectionSet::new(selections, primary))
            .with_kind(EditKind::Other);
        self.edit_own(tx, cx);
    }

    /// `selectNextOccurrence`: with a cursor, selects its word; then adds the next match of the
    /// primary selection's text (wrapping round), as ⌘D does.
    pub(crate) fn select_next_match(&mut self, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let primary = self.selections.primary();
        if self.selections.iter().all(Selection::is_empty) {
            let word = word_at(buffer, primary.head);
            if !word.is_empty() {
                self.set_selections(Selection::new(word.start, word.end).into(), cx);
            }
            return;
        }
        let needle = buffer.slice(primary.range()).to_string();
        let text = buffer.text();
        let last = self
            .selections
            .iter()
            .map(Selection::end)
            .max()
            .unwrap_or(0);
        let taken = |at: usize| {
            self.selections
                .iter()
                .any(|s| at < s.end() && s.start() < at + needle.len())
        };
        let found = text[last..]
            .match_indices(&needle)
            .map(|(i, _)| i + last)
            .chain(text.match_indices(&needle).map(|(i, _)| i))
            .find(|at| !taken(*at));
        if let Some(at) = found {
            let mut selections = self.selections.clone();
            selections.add(Selection::new(at, at + needle.len()));
            self.set_selections(selections, cx);
        }
    }

    /// `selectSelectionMatches`: every match of the primary selection's text (or the word at the
    /// cursor) becomes a selection.
    pub(crate) fn select_all_matches(&mut self, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let primary = self.selections.primary();
        let range = if primary.is_empty() {
            word_at(buffer, primary.head)
        } else {
            primary.range()
        };
        if range.is_empty() {
            return;
        }
        let needle = buffer.slice(range.clone()).to_string();
        let text = buffer.text();
        let all: Vec<Selection> = text
            .match_indices(&needle)
            .map(|(at, _)| Selection::new(at, at + needle.len()))
            .collect();
        let primary = all
            .iter()
            .position(|s| s.start() == range.start)
            .unwrap_or(0);
        self.set_selections(SelectionSet::new(all, primary), cx);
    }

    /// `addCursorAbove` / `addCursorBelow`: a cursor a row up or down from each selection's head.
    pub(crate) fn add_cursors(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let motion = if down { Motion::Down } else { Motion::Up };
        let mut selections = self.selections.clone();
        for s in &self.selections.clone() {
            let (head, _) = self.motion_target(s.head, motion, None, window, cx);
            selections.add(Selection::cursor(head));
        }
        self.set_selections(selections, cx);
    }

    /// `cursorMatchingBracket`: to the bracket that pairs with the one beside the cursor.
    pub(crate) fn go_to_matching_bracket(&mut self, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let head = self.selections.primary().head;
        if let Some((open, close)) = matching_bracket(buffer, head) {
            let to = if head == open || head == open + 1 {
                close
            } else {
                open
            };
            self.set_selections(SelectionSet::cursor(to), cx);
        }
    }
}
