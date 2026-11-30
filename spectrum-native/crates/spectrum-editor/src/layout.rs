//! One buffer line shaped into the rows it wraps to, and the bounded cache of shaped lines.
//!
//! A line is shaped once, whole; the wrap points come from GPUI's line wrapper (Unicode line
//! breaking, grapheme-safe) with 2.8's hanging indent and formula breaks, and the shaped line is
//! cut at them. Scrolling and a blinking cursor reuse the cache and shape nothing.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, Font, FontStyle, FontWeight, IndentAdjustment, LineFragment, Pixels, ShapedLine,
    SharedString, StrikethroughStyle, TextRun, Window, px,
};
use smallvec::SmallVec;
use spectrum_theme::EditorColours;

use crate::HighlightSpan;
use crate::display::{Expanded, formula_breaks};
use crate::style::{Face, role_style};

/// The most shaped lines kept (the plan's cap; landmine 5).
pub(crate) const SHAPED_LINE_CAP: usize = 2_000;

/// Wrapped rows sit this many columns in from the line's own indent (2.8's `CONTINUATION`).
const CONTINUATION: u32 = 4;

/// Everything shaping depends on besides the text. A change of any of it empties the cache.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub font: Font,
    pub font_size: Pixels,
    pub line_height: Pixels,
    /// The advance of a space: one column.
    pub cell: Pixels,
    /// Every glyph of the font is one cell wide.
    pub mono: bool,
    pub wrap_width: Pixels,
    pub colours: EditorColours,
}

impl Look {
    fn face(&self, face: Face) -> Font {
        let mut font = self.font.clone();
        match face {
            Face::Plain => {}
            Face::Bold => font.weight = FontWeight::BOLD,
            Face::Italic => font.style = FontStyle::Italic,
        }
        font
    }
}

#[derive(Debug)]
pub(crate) struct Row {
    pub shaped: ShapedLine,
    /// Where the row starts in the line's display text.
    start: usize,
    /// The hanging indent of a wrapped row.
    pub x: Pixels,
}

/// A line's rows. Columns are bytes of the buffer line; tabs are widened inside.
#[derive(Debug)]
pub(crate) struct LineLayout {
    pub rows: SmallVec<[Row; 1]>,
    expanded: Expanded,
    /// The line's length in buffer bytes and in display bytes.
    len: usize,
    display_len: usize,
}

impl LineLayout {
    fn row_of(&self, display: usize) -> usize {
        self.rows
            .iter()
            .rposition(|row| row.start <= display)
            .unwrap_or(0)
    }

    fn row_end(&self, row: usize) -> usize {
        self.rows
            .get(row + 1)
            .map_or(self.display_len, |next| next.start)
    }

    /// The buffer columns a row holds.
    pub fn row_columns(&self, row: usize) -> Range<usize> {
        let row = row.min(self.rows.len() - 1);
        self.expanded.to_buffer(self.rows[row].start)..self.expanded.to_buffer(self.row_end(row))
    }

    /// The row a column is on and its x from the left of the text area. A column at a wrap
    /// point belongs to the row that starts there.
    pub fn position(&self, column: usize) -> (usize, Pixels) {
        let display = self.expanded.to_display(column.min(self.len));
        let ix = self.row_of(display);
        let row = &self.rows[ix];
        (ix, row.x + row.shaped.x_for_index(display - row.start))
    }

    /// The column nearest to `x` on a row. On a wrapped row it stops before the last character,
    /// since the place after it is the start of the next row.
    pub fn column_at(&self, row: usize, x: Pixels) -> usize {
        let ix = row.min(self.rows.len() - 1);
        let row = &self.rows[ix];
        let mut local = row.shaped.closest_index_for_x(x - row.x);
        let text: &str = &row.shaped.text;
        let last_row = ix + 1 == self.rows.len();
        if !last_row && local >= text.len() {
            local = text.char_indices().next_back().map_or(0, |(at, _)| at);
        }
        self.expanded.to_buffer(row.start + local)
    }

    /// The stretches `columns` covers, as `(row, x from, x to)`. With `newline` the line break
    /// after the last row counts as one more cell, so a selected empty line shows.
    pub fn spans(
        &self,
        columns: Range<usize>,
        newline: bool,
        cell: Pixels,
    ) -> SmallVec<[(usize, Pixels, Pixels); 2]> {
        let from = self.expanded.to_display(columns.start.min(self.len));
        let to = self.expanded.to_display(columns.end.min(self.len));
        let mut spans = SmallVec::new();
        for (ix, row) in self.rows.iter().enumerate() {
            let end = self.row_end(ix);
            let last = ix + 1 == self.rows.len();
            let (a, b) = (from.max(row.start), to.min(end));
            let breaks_here = newline && last && to >= end;
            if a > b || (a == b && !breaks_here) {
                continue;
            }
            let x0 = row.x + row.shaped.x_for_index(a - row.start);
            let mut x1 = row.x + row.shaped.x_for_index(b - row.start);
            if breaks_here {
                x1 += cell;
            }
            spans.push((ix, x0, x1));
        }
        spans
    }
}

/// The coloured runs of a line's display text. Ghost text is put into `expanded` here, with a
/// faint run of its own where it stands.
fn text_runs(
    text: &str,
    line_start: usize,
    spans: &[HighlightSpan],
    ghost: Option<(usize, &str)>,
    expanded: &mut Expanded,
    look: &Look,
) -> SmallVec<[TextRun; 16]> {
    let mut runs: SmallVec<[TextRun; 16]> = SmallVec::new();
    let run = |len: usize, font: Font, color, strike: bool| TextRun {
        len,
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: strike.then_some(StrikethroughStyle {
            thickness: px(1.),
            color: Some(color),
        }),
    };
    let plain = |len: usize| run(len, look.font.clone(), look.colours.foreground, false);
    let mut at = 0;
    for span in spans {
        let start =
            expanded.to_display(span.range.start.saturating_sub(line_start).min(text.len()));
        let end = expanded.to_display(span.range.end.saturating_sub(line_start).min(text.len()));
        if end <= start || start < at {
            continue;
        }
        if start > at {
            runs.push(plain(start - at));
        }
        let style = role_style(span.role, &look.colours);
        runs.push(run(
            end - start,
            look.face(style.face),
            style.colour,
            style.strike,
        ));
        at = end;
    }
    if expanded.text.len() > at {
        runs.push(plain(expanded.text.len() - at));
    }

    if let Some((column, ghost)) = ghost.filter(|(_, ghost)| !ghost.is_empty()) {
        *expanded = std::mem::take(expanded).with_ghost(column.min(text.len()), ghost);
        if let Some(ghost) = expanded.ghost {
            // the ghost's own run goes in where it stands, splitting the run it lands in
            let faint = run(ghost.len, look.font.clone(), look.colours.gutter, false);
            let mut before = 0;
            let ix = runs
                .iter()
                .position(|r| {
                    before += r.len;
                    before > ghost.start
                })
                .unwrap_or(runs.len());
            match runs.get_mut(ix) {
                Some(split) => {
                    let tail = before - ghost.start;
                    let head = split.len - tail;
                    split.len = tail;
                    let mut first = split.clone();
                    first.len = head;
                    runs.insert(ix, faint);
                    if head > 0 {
                        runs.insert(ix, first);
                    }
                }
                None => runs.push(faint),
            }
        }
    }
    runs
}

/// Shapes one line. `spans` are the highlight spans that touch it, in buffer offsets, and
/// `line_start` is the line's own offset. `ghost` is suggested text at a column of the line.
pub(crate) fn shape_line(
    text: &str,
    line_start: usize,
    spans: &[HighlightSpan],
    ghost: Option<(usize, &str)>,
    look: &Look,
    window: &mut Window,
    cx: &App,
) -> LineLayout {
    let mut expanded = Expanded::new(text);
    let runs = text_runs(text, line_start, spans, ghost, &mut expanded, look);

    let display = SharedString::from(std::mem::take(&mut expanded.text));
    let display_len = display.len();
    let shaped = window
        .text_system()
        .shape_line(display.clone(), look.font_size, &runs, None);

    // the places rows start at, with their hanging indent: wrap points inside each stretch
    // between the ghost text's line breaks, then the breaks themselves
    let mut starts: SmallVec<[(usize, Pixels); 4]> = SmallVec::new();
    let mut from = 0;
    for &to in expanded.breaks.iter().chain([&display_len]) {
        let piece = &display[from..to];
        // a byte is never wider than a cell in a monospace font, so most lines need no wrapper
        #[allow(clippy::cast_precision_loss)]
        let fits = look.mono && look.cell * piece.len() as f32 <= look.wrap_width;
        if !fits {
            let masked = formula_breaks(piece);
            let fragments = [LineFragment::text(masked.as_deref().unwrap_or(piece))];
            let mut wrapper = cx
                .text_system()
                .line_wrapper(look.font.clone(), look.font_size);
            for boundary in wrapper.wrap_line(
                &fragments,
                look.wrap_width,
                IndentAdjustment::ExtraColumns(CONTINUATION),
            ) {
                #[allow(clippy::cast_precision_loss)]
                starts.push((from + boundary.ix, look.cell * boundary.next_indent as f32));
            }
        }
        if to < display_len {
            starts.push((to, px(0.)));
        }
        from = to;
    }

    let mut rows = SmallVec::new();
    if starts.is_empty() {
        rows.push(Row {
            shaped,
            start: 0,
            x: px(0.),
        });
    } else {
        let mut cursor = shaped.cursor();
        let (mut start, mut x) = (0, px(0.));
        for (next, indent) in starts {
            rows.push(Row {
                shaped: cursor.take_until(next),
                start,
                x,
            });
            (start, x) = (next, indent);
        }
        rows.push(Row {
            shaped: cursor.take_until(display_len),
            start,
            x,
        });
    }
    LineLayout {
        rows,
        expanded,
        len: text.len(),
        display_len,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct LayoutKey {
    pub line: usize,
    pub version: u64,
    /// The wrap width's bits.
    pub wrap: u32,
}

/// What a shaped line was made from: its text, its highlight spans and the wrap width. Two lines
/// with the same content are the same shaped line, whatever their number or buffer version.
pub(crate) fn content_key(
    text: &str,
    line_start: usize,
    spans: &[HighlightSpan],
    ghost: Option<(usize, &str)>,
    wrap: u32,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    wrap.hash(&mut hasher);
    ghost.hash(&mut hasher);
    for span in spans {
        span.range
            .start
            .saturating_sub(line_start)
            .hash(&mut hasher);
        span.range.end.saturating_sub(line_start).hash(&mut hasher);
        span.role.hash(&mut hasher);
    }
    hasher.finish()
}

/// Shaped lines, never more than [`SHAPED_LINE_CAP`]: when full, the least recently used
/// quarter goes.
///
/// A line is found by (line, buffer version, wrap width), so a frame in which nothing changed
/// shapes nothing and reads no text. After an edit every line has a new version; it is then
/// found by its content, so a keystroke reshapes only the lines it changed.
#[derive(Default)]
pub(crate) struct LayoutCache {
    lines: HashMap<LayoutKey, u64>,
    shaped: HashMap<u64, (Rc<LineLayout>, u64)>,
    tick: u64,
}

impl LayoutCache {
    pub fn get(&mut self, key: &LayoutKey) -> Option<Rc<LineLayout>> {
        let content = *self.lines.get(key)?;
        self.by_content(*key, content)
    }

    /// The shaped line with this content, now also known as `key`.
    pub fn by_content(&mut self, key: LayoutKey, content: u64) -> Option<Rc<LineLayout>> {
        self.tick += 1;
        let (layout, used) = self.shaped.get_mut(&content)?;
        *used = self.tick;
        let layout = layout.clone();
        self.index(key, content);
        Some(layout)
    }

    pub fn insert(&mut self, key: LayoutKey, content: u64, layout: Rc<LineLayout>) {
        if self.shaped.len() >= SHAPED_LINE_CAP {
            let mut stamps: Vec<u64> = self.shaped.values().map(|(_, used)| *used).collect();
            let quarter = stamps.len() / 4;
            let (_, &mut limit, _) = stamps.select_nth_unstable(quarter);
            self.shaped.retain(|_, (_, used)| *used > limit);
        }
        self.tick += 1;
        self.shaped.insert(content, (layout, self.tick));
        self.index(key, content);
    }

    fn index(&mut self, key: LayoutKey, content: u64) {
        // names from old versions pile up; they are cheap to find again by content
        if self.lines.len() >= SHAPED_LINE_CAP * 4 {
            self.lines.clear();
        }
        self.lines.insert(key, content);
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.shaped.clear();
    }

    /// Forgets which line is which, keeping the shaped lines: for a change the key does not
    /// see (ghost text). Each line is then found again by its content.
    pub fn forget_lines(&mut self) {
        self.lines.clear();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.shaped.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> Rc<LineLayout> {
        Rc::new(LineLayout {
            rows: SmallVec::new(),
            expanded: Expanded::default(),
            len: 0,
            display_len: 0,
        })
    }

    fn key(line: usize) -> LayoutKey {
        LayoutKey {
            line,
            version: 1,
            wrap: 0,
        }
    }

    #[test]
    fn the_cache_never_holds_more_than_its_cap() {
        let mut cache = LayoutCache::default();
        for line in 0..SHAPED_LINE_CAP * 5 {
            cache.insert(key(line), line as u64, empty());
            assert!(cache.len() <= SHAPED_LINE_CAP);
            assert!(cache.lines.len() <= SHAPED_LINE_CAP * 4);
        }
        assert!(cache.len() > SHAPED_LINE_CAP / 2);
    }

    #[test]
    fn the_least_recently_used_lines_go_first() {
        let mut cache = LayoutCache::default();
        for line in 0..SHAPED_LINE_CAP {
            cache.insert(key(line), line as u64, empty());
        }
        // lines 0..10 were shaped first but are on screen again
        for line in 0..10 {
            assert!(cache.get(&key(line)).is_some());
        }
        cache.insert(key(SHAPED_LINE_CAP), SHAPED_LINE_CAP as u64, empty());
        assert!((0..10).all(|line| cache.get(&key(line)).is_some()));
        assert!(cache.get(&key(10)).is_none());
        assert!(cache.get(&key(SHAPED_LINE_CAP)).is_some());
    }

    #[test]
    fn after_an_edit_a_line_is_found_by_its_content() {
        let mut cache = LayoutCache::default();
        let spans = [HighlightSpan {
            range: 10..16,
            role: crate::HighlightRole::Command,
        }];
        let content = content_key("\\begin{align*}", 10, &spans, None, 7);
        cache.insert(key(3), content, empty());
        // a line was typed above: line 4 now, a new version, and its spans moved with it
        let moved = [HighlightSpan {
            range: 25..31,
            role: crate::HighlightRole::Command,
        }];
        let after = LayoutKey {
            line: 4,
            version: 2,
            wrap: 0,
        };
        assert!(cache.get(&after).is_none());
        assert_eq!(content_key("\\begin{align*}", 25, &moved, None, 7), content);
        assert!(cache.by_content(after, content).is_some());
        assert!(cache.get(&after).is_some());
        assert_eq!(cache.len(), 1);
        // other text, other colours or another width is another shaped line
        assert_ne!(content_key("\\begin{align}", 10, &spans, None, 7), content);
        assert_ne!(content_key("\\begin{align*}", 10, &[], None, 7), content);
        assert_ne!(content_key("\\begin{align*}", 10, &spans, None, 8), content);
        let ghost = Some((3, "more"));
        assert_ne!(
            content_key("\\begin{align*}", 10, &spans, ghost, 7),
            content
        );
    }
}
