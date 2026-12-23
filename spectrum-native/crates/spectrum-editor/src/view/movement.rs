//! Where a cursor goes: by character (a whole grapheme), word, row, line, page and document.

use std::ops::Range;

use gpui::{Context, Pixels, Window};
use unicode_segmentation::UnicodeSegmentation;

use super::EditorView;
use crate::{Buffer, Selection, SelectionSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    WordLeft,
    WordRight,
    /// The start of the row; on a line's first row, its first character, then column 0.
    LineStart,
    LineEnd,
    PageUp,
    PageDown,
    DocumentStart,
    DocumentEnd,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Space,
    Word,
    Punctuation,
}

/// The class of a character by its first part: an accent or a joined emoji goes with it.
fn class(character: &str) -> Class {
    let ch = character.chars().next().unwrap_or(' ');
    if ch.is_whitespace() {
        Class::Space
    } else if ch.is_alphanumeric() || ch == '_' {
        Class::Word
    } else {
        Class::Punctuation
    }
}

/// The offset one grapheme before `offset`; at the start of a line, the end of the line above.
pub(crate) fn before(buffer: &Buffer, offset: usize) -> usize {
    let point = buffer.offset_to_point(offset);
    if point.column == 0 {
        return offset.saturating_sub(1);
    }
    let line = buffer.line(point.line).to_string();
    let start = offset - point.column;
    line[..point.column]
        .grapheme_indices(true)
        .next_back()
        .map_or(start, |(at, _)| start + at)
}

/// The offset one grapheme after `offset`; at the end of a line, the start of the line below.
pub(crate) fn after(buffer: &Buffer, offset: usize) -> usize {
    let point = buffer.offset_to_point(offset);
    let line = buffer.line(point.line).to_string();
    match line[point.column..].graphemes(true).next() {
        Some(grapheme) => offset + grapheme.len(),
        None => (offset + 1).min(buffer.len()),
    }
}

/// The end of the word (or run of punctuation) after `offset`, past any white space before it;
/// at the end of a line, the start of the next.
pub(crate) fn word_after(buffer: &Buffer, offset: usize) -> usize {
    let point = buffer.offset_to_point(offset);
    let line = buffer.line(point.line).to_string();
    let rest = &line[point.column..];
    let mut chars = rest
        .grapheme_indices(true)
        .skip_while(|(_, c)| class(c) == Class::Space);
    let Some((_, first)) = chars.next() else {
        return if rest.is_empty() {
            (offset + 1).min(buffer.len())
        } else {
            offset + rest.len()
        };
    };
    let end = chars
        .find(|(_, c)| class(c) != class(first))
        .map_or(rest.len(), |(at, _)| at);
    offset + end
}

/// The start of the word before `offset`: [`word_after`] mirrored.
pub(crate) fn word_before(buffer: &Buffer, offset: usize) -> usize {
    let point = buffer.offset_to_point(offset);
    let line = buffer.line(point.line).to_string();
    let head = &line[..point.column];
    let start = offset - point.column;
    let mut chars = head
        .grapheme_indices(true)
        .rev()
        .skip_while(|(_, c)| class(c) == Class::Space);
    let Some((first_at, first)) = chars.next() else {
        return if head.is_empty() {
            offset.saturating_sub(1)
        } else {
            start
        };
    };
    let mut word_start = first_at;
    for (at, c) in chars {
        if class(c) != class(first) {
            break;
        }
        word_start = at;
    }
    start + word_start
}

/// The word, run of punctuation or run of spaces at `offset`: what a double click selects.
pub(crate) fn word_at(buffer: &Buffer, offset: usize) -> Range<usize> {
    let point = buffer.offset_to_point(offset);
    let line = buffer.line(point.line).to_string();
    let start = offset - point.column;
    // the character under the pointer, or the one before it at the end of the line
    let Some((at, ch)) = line
        .grapheme_indices(true)
        .find(|(i, c)| point.column < i + c.len())
        .or_else(|| line.grapheme_indices(true).next_back())
    else {
        return offset..offset;
    };
    let kind = class(ch);
    let from = line[..at]
        .grapheme_indices(true)
        .rev()
        .take_while(|(_, c)| class(c) == kind)
        .last()
        .map_or(at, |(i, _)| i);
    let to = line[at..]
        .grapheme_indices(true)
        .find(|(_, c)| class(c) != kind)
        .map_or(line.len(), |(i, _)| at + i);
    start + from..start + to
}

/// A whole line with its line break: what a triple click selects.
pub(crate) fn line_at(buffer: &Buffer, offset: usize) -> Range<usize> {
    let range = buffer.line_range(buffer.offset_to_point(offset).line);
    range.start..(range.end + 1).min(buffer.len())
}

/// The bracket matching the one beside `offset` (after it first, then before), as the two
/// brackets' offsets. An escaped `\{` is not a bracket.
// ponytail: counts brackets in the text within 20,000 bytes each way, comments included; use
// the syntax tree if a bracket inside a comment ever pairs wrongly.
pub(crate) fn matching_bracket(buffer: &Buffer, offset: usize) -> Option<(usize, usize)> {
    const REACH: usize = 20_000;
    const PAIRS: [(u8, u8); 3] = [(b'(', b')'), (b'[', b']'), (b'{', b'}')];
    let from = buffer.clip(offset.saturating_sub(REACH));
    let to = buffer.clip((offset + REACH).min(buffer.len()));
    let text = buffer.slice(from..to).to_string();
    let bytes = text.as_bytes();
    let escaped = |at: usize| {
        let slashes = bytes[..at]
            .iter()
            .rev()
            .take_while(|&&b| b == b'\\')
            .count();
        slashes % 2 == 1
    };
    let local = offset - from;
    [local, local.wrapping_sub(1)].into_iter().find_map(|at| {
        let here = *bytes.get(at)?;
        if escaped(at) {
            return None;
        }
        let (open, close) = *PAIRS.iter().find(|(o, c)| here == *o || here == *c)?;
        let forward = here == open;
        let mut depth = 0usize;
        let mut walk: Box<dyn Iterator<Item = usize>> = if forward {
            Box::new(at..bytes.len())
        } else {
            Box::new((0..=at).rev())
        };
        walk.find(|&i| {
            let b = bytes[i];
            if (b != open && b != close) || escaped(i) {
                return false;
            }
            if (b == open) == forward {
                depth += 1;
            } else {
                depth -= 1;
            }
            depth == 0
        })
        .map(|other| (from + at.min(other), from + at.max(other)))
    })
}

impl EditorView {
    /// Moves every cursor; with `extend` the selections grow instead of collapsing.
    pub fn move_cursors(
        &mut self,
        motion: Motion,
        extend: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let vertical = matches!(
            motion,
            Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown
        );
        let goals = self
            .goal_x
            .take()
            .filter(|g| vertical && g.len() == self.selections.len());
        let mut new_goals = Vec::with_capacity(self.selections.len());
        let mut moved = Vec::with_capacity(self.selections.len());
        for (i, selection) in self.selections.clone().iter().enumerate() {
            let goal = goals.as_ref().map(|g| g[i]);
            let (head, goal) = if !extend && !selection.is_empty() && motion == Motion::Left {
                (selection.start(), None)
            } else if !extend && !selection.is_empty() && motion == Motion::Right {
                (selection.end(), None)
            } else {
                self.motion_target(selection.head, motion, goal, window, cx)
            };
            new_goals.push(goal);
            moved.push(Selection::new(
                if extend { selection.anchor } else { head },
                head,
            ));
        }
        let selections = SelectionSet::new(moved, self.selections.primary_index());
        self.document.update(cx, |d, _| d.break_undo_group());
        self.selections_moved(selections, cx);
        if vertical {
            self.goal_x = new_goals.into_iter().collect();
        }
    }

    /// Where `motion` takes a cursor at `head`, and the x to keep aiming for when it moved by row.
    pub(super) fn motion_target(
        &mut self,
        head: usize,
        motion: Motion,
        goal: Option<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (usize, Option<Pixels>) {
        let document = self.document.clone();
        let buffer = document.read(cx).buffer().clone();
        let point = buffer.offset_to_point(head);
        let line_start = head - point.column;
        let rows = match motion {
            Motion::Left => return (before(&buffer, head), None),
            Motion::Right => return (after(&buffer, head), None),
            Motion::WordLeft => return (word_before(&buffer, head), None),
            Motion::WordRight => return (word_after(&buffer, head), None),
            Motion::DocumentStart => return (0, None),
            Motion::DocumentEnd => return (buffer.len(), None),
            Motion::LineStart | Motion::LineEnd => 0,
            Motion::Up => -1,
            Motion::Down => 1,
            #[allow(clippy::cast_possible_wrap)]
            Motion::PageUp => -(self.screen_lines.saturating_sub(3).max(1) as isize),
            #[allow(clippy::cast_possible_wrap)]
            Motion::PageDown => self.screen_lines.saturating_sub(3).max(1) as isize,
        };
        let look = self.look(window, cx);
        let layout = self.layout_line(point.line, &look, window, cx);
        let (row, x) = layout.position(point.column);
        match motion {
            Motion::LineStart => {
                let columns = layout.row_columns(row);
                let text = buffer.line(point.line).to_string();
                let indent = text.len() - text.trim_start().len();
                let target = if row == 0 && point.column != indent {
                    indent
                } else {
                    columns.start
                };
                return (line_start + target, None);
            }
            Motion::LineEnd => {
                let last = row + 1 == layout.rows.len();
                let end = layout.row_columns(row).end;
                // the place after a wrapped row's last character is the next row's start
                let target = if last {
                    end
                } else {
                    before(&buffer, line_start + end) - line_start
                };
                return (line_start + target.max(point.column.min(end)), None);
            }
            _ => {}
        }
        let goal = goal.unwrap_or(x);
        let (mut line, mut row) = (point.line, row);
        let mut layout = layout;
        for _ in 0..rows.unsigned_abs() {
            if rows > 0 {
                if row + 1 < layout.rows.len() {
                    row += 1;
                } else if let Some(next) = self.rows.next_visible(line) {
                    line = next;
                    layout = self.layout_line(line, &look, window, cx);
                    row = 0;
                } else {
                    return (buffer.len(), Some(goal));
                }
            } else if row > 0 {
                row -= 1;
            } else if let Some(previous) = self.rows.prev_visible(line) {
                line = previous;
                layout = self.layout_line(line, &look, window, cx);
                row = layout.rows.len() - 1;
            } else {
                return (0, Some(goal));
            }
        }
        let column = layout.column_at(row, goal);
        (buffer.line_range(line).start + column, Some(goal))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_take_whole_graphemes_and_cross_lines() {
        // a family emoji is one grapheme of 25 bytes; é here is e + a combining accent
        let buffer = Buffer::from_text("a👨‍👩‍👧‍👦e\u{301}\nb");
        let family = "👨‍👩‍👧‍👦".len();
        assert_eq!(after(&buffer, 0), 1);
        assert_eq!(after(&buffer, 1), 1 + family);
        assert_eq!(after(&buffer, 1 + family), 4 + family);
        assert_eq!(after(&buffer, 4 + family), 5 + family);
        assert_eq!(after(&buffer, buffer.len()), buffer.len());
        assert_eq!(before(&buffer, 5 + family), 4 + family);
        assert_eq!(before(&buffer, 4 + family), 1 + family);
        assert_eq!(before(&buffer, 1 + family), 1);
        assert_eq!(before(&buffer, 0), 0);
    }

    #[test]
    fn word_moves_stop_at_word_and_punctuation_ends() {
        let buffer = Buffer::from_text("  \\begin{align*} x\nnext");
        let stops: Vec<usize> = std::iter::successors(Some(0), |&at| {
            let next = word_after(&buffer, at);
            (next != at).then_some(next)
        })
        .collect();
        // "  \" | "begin" | "{" | "align" | "*}" | " x" | line break | "next"
        assert_eq!(stops, [0, 3, 8, 9, 14, 16, 18, 19, 23]);
        let back: Vec<usize> = std::iter::successors(Some(buffer.len()), |&at| {
            let previous = word_before(&buffer, at);
            (previous != at).then_some(previous)
        })
        .collect();
        assert_eq!(back, [23, 19, 18, 17, 14, 9, 8, 3, 2, 0]);
    }

    #[test]
    fn a_double_click_takes_the_word_under_it() {
        let buffer = Buffer::from_text("\\emph{word}  two\n\n我們 x");
        assert_eq!(word_at(&buffer, 7), 6..10);
        assert_eq!(word_at(&buffer, 6), 6..10);
        assert_eq!(word_at(&buffer, 5), 5..6);
        assert_eq!(word_at(&buffer, 11), 11..13);
        assert_eq!(word_at(&buffer, 16), 13..16);
        assert_eq!(word_at(&buffer, 17), 17..17);
        assert_eq!(word_at(&buffer, 18), 18..24);
        assert_eq!(line_at(&buffer, 3), 0..17);
        assert_eq!(line_at(&buffer, 20), 18..buffer.len());
    }

    #[test]
    fn brackets_pair_across_nesting_and_skip_escapes() {
        let buffer = Buffer::from_text(r"\frac{a_{1}}{\{b\}} (x]");
        assert_eq!(matching_bracket(&buffer, 5), Some((5, 11)));
        // just after a closing bracket pairs backwards
        assert_eq!(matching_bracket(&buffer, 12), Some((12, 18)));
        assert_eq!(matching_bracket(&buffer, 11), Some((5, 11)));
        assert_eq!(matching_bracket(&buffer, 8), Some((8, 10)));
        // `\{` and `\}` are text; an unclosed bracket has no partner
        assert_eq!(matching_bracket(&buffer, 14), None);
        assert_eq!(matching_bracket(&buffer, 20), None);
        assert_eq!(matching_bracket(&buffer, 0), None);
    }
}
