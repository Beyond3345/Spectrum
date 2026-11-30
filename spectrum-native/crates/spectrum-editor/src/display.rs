//! From buffer lines to what is drawn, without GPUI: how many rows each line takes (soft wrap
//! and folds), tabs as spaces, and 2.8's extra wrap points in formulas.

use std::ops::Range;

use ropey::Rope;
use smallvec::SmallVec;

/// Columns between tab stops, and the width of one indent (2.8's `INDENT`).
pub(crate) const TAB_SIZE: usize = 4;

/// Rows per line and their running total. A folded-away line has no rows.
///
/// Lines not yet shaped hold an estimate; the view writes the true count when it lays a line
/// out, so only what is on screen is ever measured.
// ponytail: the running total is rebuilt from the first changed line, O(lines) per change
// (about 10 µs at 20,000 lines); a Fenwick tree if files reach millions of lines.
#[derive(Debug, Default)]
pub(crate) struct RowIndex {
    rows: Vec<u32>,
    /// `starts[i]` is the rows above line `i`; one longer than `rows`. True below `clean`.
    starts: Vec<u32>,
    clean: usize,
}

impl RowIndex {
    pub fn new(rows: Vec<u32>) -> Self {
        Self {
            starts: vec![0; rows.len() + 1],
            rows,
            clean: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn rows(&self, line: usize) -> u32 {
        self.rows.get(line).copied().unwrap_or(0)
    }

    pub fn set(&mut self, line: usize, rows: u32) {
        if let Some(slot) = self.rows.get_mut(line)
            && *slot != rows
        {
            *slot = rows;
            self.clean = self.clean.min(line);
        }
    }

    /// Replaces the lines `old` (as they were) with `new` row counts.
    pub fn splice(&mut self, old: Range<usize>, new: impl IntoIterator<Item = u32>) {
        let old = old.start.min(self.rows.len())..old.end.min(self.rows.len());
        self.clean = self.clean.min(old.start);
        self.rows.splice(old, new);
        self.starts.resize(self.rows.len() + 1, 0);
    }

    fn refresh(&mut self) {
        for line in self.clean..self.rows.len() {
            self.starts[line + 1] = self.starts[line] + self.rows[line];
        }
        self.clean = self.rows.len();
    }

    /// The rows above `line`; for a line past the end, every row.
    pub fn rows_before(&mut self, line: usize) -> u32 {
        self.refresh();
        self.starts[line.min(self.rows.len())]
    }

    pub fn total(&mut self) -> u32 {
        self.rows_before(usize::MAX)
    }

    /// The line that holds `row` and the row's place inside it. A row past the end gives the
    /// last line that has rows.
    pub fn locate(&mut self, row: u32) -> (usize, u32) {
        self.refresh();
        // the first line whose rows end after `row`
        let line = self.starts[1..].partition_point(|&end| end <= row);
        if line < self.rows.len() {
            return (line, row - self.starts[line]);
        }
        let last = self.rows.iter().rposition(|&r| r > 0).unwrap_or(0);
        (last, self.rows(last).saturating_sub(1))
    }

    pub fn next_visible(&self, line: usize) -> Option<usize> {
        (line + 1..self.rows.len()).find(|&l| self.rows[l] > 0)
    }

    pub fn prev_visible(&self, line: usize) -> Option<usize> {
        (0..line.min(self.rows.len())).rfind(|&l| self.rows[l] > 0)
    }
}

/// The byte length of every line of `rope`, without line breaks.
pub(crate) fn line_lengths(rope: &Rope) -> Vec<usize> {
    let mut lengths = Vec::with_capacity(rope.len_lines(ropey::LineType::LF));
    let mut current = 0;
    for chunk in rope.chunks() {
        for piece in chunk.split_inclusive('\n') {
            current += piece.len();
            if piece.ends_with('\n') {
                lengths.push(current - 1);
                current = 0;
            }
        }
    }
    lengths.push(current);
    lengths
}

/// A guess at a line's rows from its length alone: `cells` is how many characters fit in a row.
/// A byte is never wider than a cell in a monospace font, so a line that fits by bytes fits.
pub(crate) fn estimate_rows(len: usize, cells: f32) -> u32 {
    if cells < 1.0 {
        return 1;
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let rows = (len as f32 / cells).ceil() as u32;
    rows.max(1)
}

/// Text shown inside a line that is not in the buffer: a suggestion, drawn faint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ghost {
    /// Where it starts in the display text, and its length there.
    pub start: usize,
    pub len: usize,
    /// The byte column of the line it stands at.
    column: usize,
}

/// A line as it is shaped: every tab is spaces up to the next stop, and ghost text stands
/// where it would be typed.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Expanded {
    pub text: String,
    /// `(byte of the tab in the line, spaces it became)` for each tab.
    tabs: SmallVec<[(usize, usize); 2]>,
    pub ghost: Option<Ghost>,
    /// Places in `text` where a row must start: after each line break of the ghost text.
    pub breaks: SmallVec<[usize; 2]>,
}

impl Expanded {
    pub fn new(line: &str) -> Self {
        if !line.contains('\t') {
            return Self {
                text: line.to_owned(),
                ..Self::default()
            };
        }
        let mut text = String::with_capacity(line.len() + 8);
        let mut tabs = SmallVec::new();
        let mut column = 0;
        for (at, ch) in line.char_indices() {
            if ch == '\t' {
                let spaces = TAB_SIZE - column % TAB_SIZE;
                text.extend(std::iter::repeat_n(' ', spaces));
                tabs.push((at, spaces));
                column += spaces;
            } else {
                text.push(ch);
                column += 1;
            }
        }
        Self {
            text,
            tabs,
            ..Self::default()
        }
    }

    /// Puts ghost text at a byte column of the line. Its line breaks become row starts; the
    /// rest of the line follows its last row.
    #[must_use]
    pub fn with_ghost(mut self, column: usize, ghost: &str) -> Self {
        let start = self.to_display(column);
        // one byte for one byte, so the break places are simple: a space where a break was
        let flat: String = ghost
            .chars()
            .map(|c| {
                if matches!(c, '\n' | '\t' | '\r') {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        self.breaks = ghost
            .match_indices('\n')
            .map(|(at, _)| start + at + 1)
            .collect();
        self.text.insert_str(start, &flat);
        self.ghost = Some(Ghost {
            start,
            len: flat.len(),
            column,
        });
        self
    }

    /// Where a byte column of the line sits in `text`. The column the ghost text stands at is
    /// in front of it.
    pub fn to_display(&self, column: usize) -> usize {
        let extra: usize = self
            .tabs
            .iter()
            .take_while(|(at, _)| *at < column)
            .map(|(_, spaces)| spaces - 1)
            .sum();
        let ghost = self
            .ghost
            .filter(|g| column > g.column)
            .map_or(0, |g| g.len);
        column + extra + ghost
    }

    /// The byte column of the line for a place in `text`; inside a tab's spaces, the nearer end.
    pub fn to_buffer(&self, mut display: usize) -> usize {
        if let Some(ghost) = self.ghost {
            if display > ghost.start + ghost.len {
                display -= ghost.len;
            } else if display > ghost.start {
                return ghost.column;
            }
        }
        let mut shift = 0;
        for &(at, spaces) in &self.tabs {
            let start = at + shift;
            if display <= start {
                break;
            }
            if display < start + spaces {
                return at + usize::from(display - start > spaces / 2);
            }
            shift += spaces - 1;
        }
        display - shift
    }
}

/// 2.8's `BREAK_BEFORE`: a long formula may wrap in front of these.
const BREAK_BEFORE: [&str; 17] = [
    "cdot", "approx", "times", "leq", "geq", "le", "ge", "neq", "pm", "mp", "to", "equiv", "simeq",
    "sim", "propto", "qquad", "quad",
];
const BREAK_BEFORE_MORE: [&str; 2] = ["implies", "iff"];

/// Long runs without spaces, such as a formula, break between terms as in 2.8: after `=`, `+`,
/// `&` and a `,` that isn't inside a number, and before `\cdot`, `\approx`, `\leq` and the like.
///
/// Returns `text` with a space standing where such a break may follow, byte for byte the same
/// length, for the line wrapper to find its break points in; `None` when there is nothing to add.
pub(crate) fn formula_breaks(text: &str) -> Option<String> {
    if text.len() <= 40 {
        return None;
    }
    let bytes = text.as_bytes();
    let mut masked: Option<Vec<u8>> = None;
    for (i, &b) in bytes.iter().enumerate() {
        let next = bytes.get(i + 1).copied();
        let after = match b {
            b'=' | b'+' | b'&' => true,
            b',' => !next.is_some_and(|n| n.is_ascii_digit()),
            _ => false,
        };
        if after && next.is_some_and(|n| n != b' ') {
            masked.get_or_insert_with(|| bytes.to_vec())[i] = b' ';
        }
        if b == b'\\' && i > 0 && bytes[i - 1].is_ascii() && bytes[i - 1] != b' ' {
            let rest = &text[i + 1..];
            let named = BREAK_BEFORE.iter().chain(&BREAK_BEFORE_MORE).any(|name| {
                rest.strip_prefix(name)
                    .is_some_and(|tail| !tail.starts_with(|c: char| c.is_ascii_alphabetic()))
            });
            // an escaped backslash (`\\`) is a line break in maths, not the start of a command
            if named && bytes[i - 1] != b'\\' {
                masked.get_or_insert_with(|| bytes.to_vec())[i - 1] = b' ';
            }
        }
    }
    // only ASCII bytes were replaced by ASCII spaces, so this is still UTF-8
    masked.and_then(|bytes| String::from_utf8(bytes).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_add_up_and_folded_lines_take_none() {
        let mut index = RowIndex::new(vec![1, 3, 0, 0, 2, 1]);
        assert_eq!(index.total(), 7);
        assert_eq!(index.rows_before(1), 1);
        assert_eq!(index.rows_before(4), 4);
        assert_eq!(index.locate(0), (0, 0));
        assert_eq!(index.locate(3), (1, 2));
        // rows 4 and 5 are line 4: the folded lines 2 and 3 are skipped
        assert_eq!(index.locate(4), (4, 0));
        assert_eq!(index.locate(6), (5, 0));
        assert_eq!(index.locate(99), (5, 0));
        assert_eq!(index.next_visible(1), Some(4));
        assert_eq!(index.prev_visible(4), Some(1));
        assert_eq!(index.prev_visible(0), None);
        assert_eq!(index.next_visible(5), None);
    }

    #[test]
    fn the_index_follows_changes() {
        let mut index = RowIndex::new(vec![1; 5]);
        index.set(2, 4);
        assert_eq!((index.total(), index.rows_before(3)), (8, 6));
        // lines 1..3 become one line of two rows
        index.splice(1..3, [2]);
        assert_eq!((index.len(), index.total()), (4, 5));
        assert_eq!(index.locate(2), (1, 1));
        // a line splits in three
        index.splice(3..4, [1, 1, 1]);
        assert_eq!((index.len(), index.total()), (6, 7));
        index.set(99, 5);
        assert_eq!(index.total(), 7);
    }

    #[test]
    fn line_lengths_match_the_buffer() {
        for text in ["", "a", "ab\n", "ab\ncde\n\nf", "我們\n😀\n"] {
            let buffer = crate::Buffer::from_text(text);
            let expected: Vec<usize> = (0..buffer.len_lines())
                .map(|l| buffer.line_range(l).len())
                .collect();
            assert_eq!(line_lengths(buffer.rope()), expected, "{text:?}");
        }
    }

    #[test]
    fn estimates_never_fall_below_one_row() {
        assert_eq!(estimate_rows(0, 80.0), 1);
        assert_eq!(estimate_rows(80, 80.0), 1);
        assert_eq!(estimate_rows(81, 80.0), 2);
        assert_eq!(estimate_rows(400, 80.0), 5);
        assert_eq!(estimate_rows(400, 0.0), 1);
    }

    #[test]
    fn tabs_become_spaces_to_the_next_stop() {
        let line = Expanded::new("\ta\tbc");
        assert_eq!(line.text, "    a   bc");
        assert_eq!(
            [0, 1, 2, 3, 5].map(|c| line.to_display(c)),
            [0, 4, 5, 8, 10]
        );
        assert_eq!(
            [0, 1, 3, 4, 5, 6, 7, 8, 10].map(|d| line.to_buffer(d)),
            [0, 0, 1, 1, 2, 2, 3, 3, 5]
        );
        let plain = Expanded::new("no tabs 我");
        assert_eq!((plain.to_display(8), plain.to_buffer(8)), (8, 8));
    }

    #[test]
    fn ghost_text_stands_in_the_line_without_being_in_it() {
        let line = Expanded::new("\tab").with_ghost(2, "XY\nZ");
        assert_eq!(line.text, "    aXY Zb");
        // the cursor's own column is in front of the ghost text; what follows is after it
        assert_eq!([0, 1, 2, 3].map(|c| line.to_display(c)), [0, 4, 5, 10]);
        assert_eq!(
            [0, 4, 5, 6, 8, 9, 10].map(|d| line.to_buffer(d)),
            [0, 1, 2, 2, 2, 2, 3]
        );
        // the row after the ghost's line break starts at its `Z`
        assert_eq!(line.breaks.as_slice(), [8]);
        let ghost = line.ghost.unwrap();
        assert_eq!(&line.text[ghost.start..ghost.start + ghost.len], "XY Z");
    }

    #[test]
    fn formulas_get_break_points_between_terms() {
        assert_eq!(formula_breaks("a=b"), None);
        let text = r"E=mc^2+\frac{1}{2}mv^2\cdot x,y=1,5\leq z\left(a&b\right)";
        let masked = formula_breaks(text).unwrap();
        assert_eq!(masked.len(), text.len());
        let marks: Vec<usize> = text
            .bytes()
            .zip(masked.bytes())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect();
        let at = |needle: &str| text.find(needle).unwrap();
        assert_eq!(
            marks,
            [
                at("=m"),
                at("+"),
                at(r"\cdot") - 1,
                at(",y"),
                at("=1"),
                at(r"\leq") - 1,
                at("&")
            ]
        );
        // spaced text is left to the ordinary rules, and `\left` is not `\le`
        assert_eq!(
            formula_breaks("a = b + c, and so on for a long while \\left( x \\right) ok"),
            None
        );
    }
}
