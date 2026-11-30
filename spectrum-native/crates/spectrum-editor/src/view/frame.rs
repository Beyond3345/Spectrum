//! Laying out one frame: only the lines on screen are shaped, starting at the scroll anchor.

use std::rc::Rc;

use gpui::{Bounds, Context, Pixels, Window, point, px, size};
use spectrum_theme::SpectrumTheme;

use super::{BlockLayout, EditorView, ScrollAnchor};
use crate::MAX_SCOPE_DEPTH;
use crate::layout::{LayoutKey, LineLayout, Look, content_key, shape_line};

/// A line height between 2.8's 1.5 and the mockup's 1.65 (the size is Settings', 13 px by default).
const LINE_HEIGHT: f32 = 1.6;
/// Space above the first line and to the right of the text (2.8's `.cm-content` padding).
pub(crate) const TOP_PAD: Pixels = px(8.);
const RIGHT_PAD: Pixels = px(24.);
/// The last line can be scrolled up to this share of the view's height from the bottom.
const OVERSCROLL: f32 = 0.45;
/// The caret keeps this many lines from the top and bottom edge when it scrolls the view.
const SCROLL_MARGIN_LINES: f32 = 2.0;

/// A scope bar's width and the distance from one bar to the next (the plan: 2–2.5 px rails,
/// 2–3 px apart), before they are snapped to whole device pixels.
const BAR_WIDTH: f32 = 2.5;
const BAR_PITCH: f32 = 5.0;
pub(crate) const THUMB_WIDTH: Pixels = px(6.);

/// Where the gutter's columns are, as x from the editor's left edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Gutter {
    /// Centre of the diagnostic dots.
    pub dot_x: Pixels,
    /// Line numbers end here.
    pub number_right: Pixels,
    /// The fold chevron's column, from and to.
    pub chevron: (Pixels, Pixels),
    /// The scope bars' column; bar `level` starts at `bars.0 + (level - 1) * bar_pitch`.
    pub bars: (Pixels, Pixels),
    pub bar_width: Pixels,
    pub bar_pitch: Pixels,
    /// The text starts here.
    pub text_x: Pixels,
}

impl Gutter {
    /// `scale` is the display's device pixels per pixel: bars are whole device pixels wide and
    /// start on one, so they stay crisp at 100%, 125%, 150% and 200%.
    fn new(cell: Pixels, lines: usize, levels: u8, scale: f32) -> Self {
        let snap = |v: f32| px((v * scale).round() / scale);
        let digits = lines.max(1).ilog10() as usize + 1;
        let number_right = px(12.) + cell * digits.max(3);
        let chevron = (number_right + px(2.), number_right + px(13.));
        let bar_width = px((BAR_WIDTH * scale).floor().max(2.) / scale);
        let bar_pitch = snap(BAR_PITCH);
        let bars_from = snap(f32::from(chevron.1 + px(2.)));
        let bars = (bars_from, bars_from + bar_pitch * f32::from(levels));
        Self {
            dot_x: px(6.),
            number_right,
            chevron,
            bars,
            bar_width,
            bar_pitch,
            text_x: bars.1 + px(6.),
        }
    }

    /// The scope bar at `x`, 1 for the outermost, if `x` is in the bars' column.
    pub fn level_at(&self, x: Pixels) -> Option<u8> {
        let gap = self.bar_pitch - self.bar_width;
        if x < self.bars.0 - gap / 2. || x >= self.bars.1 {
            return None;
        }
        let level = ((x - self.bars.0 + gap / 2.) / self.bar_pitch).floor();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some((level.max(0.) as u8 + 1).min(MAX_SCOPE_DEPTH))
    }
}

pub(crate) struct FrameLine {
    pub line: usize,
    /// The line's offset in the buffer.
    pub start: usize,
    /// Its top, from the top of the editor.
    pub y: Pixels,
    pub layout: Rc<LineLayout>,
    /// Suggested edits drawn in rows of their own under the line's text.
    pub blocks: Vec<Rc<BlockLayout>>,
}

impl FrameLine {
    /// The line's rows with the block rows under it.
    pub fn total_rows(&self) -> usize {
        self.layout.rows.len() + self.blocks.iter().map(|b| b.rows()).sum::<usize>()
    }
}

/// One laid-out frame: what the element paints and what the mouse is tested against.
pub(crate) struct Frame {
    pub bounds: Bounds<Pixels>,
    pub look: Look,
    pub gutter: Gutter,
    pub lines: Vec<FrameLine>,
    /// The scrollbar thumb, when the text is taller than the view.
    pub thumb: Option<Bounds<Pixels>>,
    /// Pixels of text per pixel of scrollbar track.
    pub thumb_scale: f32,
}

impl Frame {
    pub fn line(&self, line: usize) -> Option<&FrameLine> {
        let at = self.lines.partition_point(|l| l.line < line);
        self.lines.get(at).filter(|l| l.line == line)
    }

    pub fn text_origin(&self) -> gpui::Point<Pixels> {
        point(self.bounds.left() + self.gutter.text_x, self.bounds.top())
    }

    /// The caret rectangle at a line and column, in window coordinates.
    pub fn caret(&self, line: usize, column: usize) -> Option<Bounds<Pixels>> {
        let fl = self.line(line)?;
        let (row, x) = fl.layout.position(column);
        #[allow(clippy::cast_precision_loss)]
        let y = fl.y + self.look.line_height * row as f32;
        // a 2 px caret centred on the gap between two glyphs
        Some(Bounds::new(
            self.text_origin() + point(x - px(1.), y),
            size(px(2.), self.look.line_height),
        ))
    }

    /// The line and row under a y in window coordinates, clamped to the lines on screen.
    pub fn row_at(&self, y: Pixels) -> Option<(&FrameLine, usize)> {
        let y = y - self.bounds.top();
        let at = self.lines.partition_point(|l| l.y <= y).saturating_sub(1);
        let fl = self.lines.get(at)?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let row = (((y - fl.y) / self.look.line_height).floor().max(0.) as usize)
            .min(fl.layout.rows.len() - 1);
        Some((fl, row))
    }

    /// The buffer offset nearest a point in window coordinates.
    pub fn offset_at(&self, position: gpui::Point<Pixels>) -> Option<usize> {
        let (fl, row) = self.row_at(position.y)?;
        let x = position.x - self.text_origin().x;
        Some(fl.start + fl.layout.column_at(row, x))
    }
}

impl EditorView {
    /// The font, sizes and colours for this frame. A change of wrap width guesses every line's
    /// rows again; any change empties the shaped-line cache.
    fn prepare(&mut self, width: Pixels, window: &mut Window, cx: &mut Context<Self>) -> Look {
        let theme = cx.global::<SpectrumTheme>();
        let colours = theme.editor();
        let font = theme.editor_prefs().font.font();
        let font_size = px(theme.editor_prefs().font.size());
        let text_system = window.text_system();
        let font_id = text_system.resolve_font(&font);
        let advance = |ch| {
            text_system
                .advance(font_id, font_size, ch)
                .map_or(font_size * 0.6, |a| a.width)
        };
        let cell = advance(' ');
        let document = self.document.read(cx);
        let version = document.buffer().version();
        if self.levels.0 != Some(version) {
            // room for three bars at least, so the text does not shift as scopes are typed
            let deepest = document.scopes().map_or(0, crate::ScopeMap::max_depth);
            self.levels = (Some(version), deepest.max(3));
        }
        let gutter = Gutter::new(
            cell,
            document.buffer().len_lines(),
            self.levels.1,
            window.scale_factor(),
        );
        let look = Look {
            font,
            font_size,
            line_height: (font_size * LINE_HEIGHT).round(),
            cell,
            mono: advance('i') == advance('m'),
            wrap_width: (width - gutter.text_x - RIGHT_PAD - THUMB_WIDTH).max(cell * 20.),
            colours,
        };
        self.gutter = gutter;
        self.width = width;
        if self.look.as_ref() != Some(&look) {
            let rewrap = self.look.as_ref().map(|l| l.wrap_width) != Some(look.wrap_width);
            self.cache.clear();
            self.look = Some(look.clone());
            if rewrap {
                self.rebuild_rows(cx);
            }
        }
        look
    }

    /// The look of the last frame, or one made for the last known width: so a key pressed
    /// before the first frame can still move by rows.
    pub(crate) fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Look {
        match &self.look {
            Some(look) => look.clone(),
            None => self.prepare(self.width, window, cx),
        }
    }

    /// The shaped rows of a line, from the cache when this version of it was shaped before.
    pub(crate) fn layout_line(
        &mut self,
        line: usize,
        look: &Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Rc<LineLayout> {
        let document = self.document.read(cx);
        let buffer = document.buffer();
        let key = LayoutKey {
            line,
            version: buffer.version(),
            wrap: f32::from(look.wrap_width).to_bits(),
        };
        if let Some(layout) = self.cache.get(&key) {
            return layout;
        }
        self.highlights.cover(line, self.screen_lines, document);
        let range = buffer.line_range(line);
        let text = buffer.slice(range.clone()).to_string();
        let spans = self.highlights.touching(&range);
        let ghost = self
            .decorations
            .ghost
            .as_ref()
            .filter(|ghost| (range.start..=range.end).contains(&ghost.offset))
            .map(|ghost| (ghost.offset - range.start, ghost.text.as_str()));
        let content = content_key(&text, range.start, spans, ghost, key.wrap);
        let layout = if let Some(layout) = self.cache.by_content(key, content) {
            layout
        } else {
            let layout = Rc::new(shape_line(
                &text,
                range.start,
                spans,
                ghost,
                look,
                window,
                cx,
            ));
            self.cache.insert(key, content, layout.clone());
            layout
        };
        let rows = layout.rows.len() + self.block_rows(line, look, window, cx);
        #[allow(clippy::cast_possible_truncation)]
        self.rows.set(line, rows as u32);
        layout
    }

    fn line_height_of(
        &mut self,
        line: usize,
        look: &Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Pixels {
        let rows = self.layout_line(line, look, window, cx).rows.len()
            + self.block_rows(line, look, window, cx);
        #[allow(clippy::cast_precision_loss)]
        let rows = rows as f32;
        look.line_height * rows
    }

    /// The scroll position as pixels from the top of the text, by the row index.
    fn scroll_top(&mut self, look: &Look) -> Pixels {
        #[allow(clippy::cast_precision_loss)]
        let above = self.rows.rows_before(self.anchor.line) as f32;
        look.line_height * above + self.anchor.offset
    }

    /// Scrolls to a position in pixels. Lines in between that were never shaped count by guess.
    pub(crate) fn set_scroll_top(&mut self, top: Pixels, look: &Look) {
        if top <= px(0.) {
            self.anchor = ScrollAnchor {
                line: self.rows.locate(0).0,
                offset: top.max(-TOP_PAD),
            };
            return;
        }
        let row = (top / look.line_height).floor();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (line, within) = self.rows.locate(row as u32);
        #[allow(clippy::cast_precision_loss)]
        let offset = look.line_height * within as f32 + (top - look.line_height * row);
        self.anchor = ScrollAnchor { line, offset };
    }

    /// Moves the anchor by `delta`, measuring each line it passes so nothing on screen jumps.
    fn scroll_walk(
        &mut self,
        delta: Pixels,
        height: Pixels,
        look: &Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if delta.abs() > height * 2. {
            // a long way: go by the row index's guesses rather than shape every line passed
            let top = self.scroll_top(look) + delta;
            self.set_scroll_top(top, look);
            return;
        }
        let ScrollAnchor {
            mut line,
            mut offset,
        } = self.anchor;
        offset += delta;
        while offset < px(0.) {
            let Some(previous) = self.rows.prev_visible(line) else {
                offset = offset.max(-TOP_PAD);
                break;
            };
            line = previous;
            offset += self.line_height_of(line, look, window, cx);
        }
        loop {
            let line_height = self.line_height_of(line, look, window, cx);
            if offset < line_height {
                break;
            }
            let Some(next) = self.rows.next_visible(line) else {
                break;
            };
            offset -= line_height;
            line = next;
        }
        self.anchor = ScrollAnchor { line, offset };
    }

    /// Keeps the anchor on a line that exists and is not folded away, and the view inside the
    /// text: the last line stops [`OVERSCROLL`] of the height from the bottom.
    fn clamp_scroll(&mut self, height: Pixels, look: &Look) {
        let last = self.rows.len().saturating_sub(1);
        if self.anchor.line > last || self.rows.rows(self.anchor.line) == 0 {
            let line = self.anchor.line.min(last);
            self.anchor = ScrollAnchor {
                line: self
                    .rows
                    .prev_visible(line + 1)
                    .or_else(|| self.rows.next_visible(line))
                    .unwrap_or(0),
                offset: px(0.),
            };
        }
        #[allow(clippy::cast_precision_loss)]
        let text_height = look.line_height * self.rows.total() as f32;
        let max = (text_height - height * (1. - OVERSCROLL)).max(-TOP_PAD);
        if self.scroll_top(look) > max {
            self.set_scroll_top(max, look);
        }
    }

    fn visible_lines(
        &mut self,
        height: Pixels,
        look: &Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<FrameLine> {
        let mut lines = Vec::with_capacity(self.screen_lines);
        let mut line = self.anchor.line;
        let mut y = -self.anchor.offset;
        loop {
            let layout = self.layout_line(line, look, window, cx);
            let blocks = self.blocks_under(line, look, window, cx);
            let start = self.document.read(cx).buffer().line_range(line).start;
            let fl = FrameLine {
                line,
                start,
                y,
                layout,
                blocks,
            };
            #[allow(clippy::cast_precision_loss)]
            let line_height = look.line_height * fl.total_rows() as f32;
            lines.push(fl);
            y += line_height;
            match self.rows.next_visible(line) {
                Some(next) if y < height => line = next,
                _ => break,
            }
        }
        lines
    }

    /// Scrolls so the primary cursor is on screen. Returns whether the anchor moved.
    fn reveal_primary(
        &mut self,
        height: Pixels,
        lines: &[FrameLine],
        look: &Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let head = self.selections.primary().head;
        let cursor = self.document.read(cx).buffer().offset_to_point(head);
        let scroll_top = self.scroll_top(look);
        #[allow(clippy::cast_precision_loss)]
        let top = if let Some(fl) = lines.iter().find(|l| l.line == cursor.line) {
            fl.y + look.line_height * fl.layout.position(cursor.column).0
        } else {
            let layout = self.layout_line(cursor.line, look, window, cx);
            let rows =
                self.rows.rows_before(cursor.line) as usize + layout.position(cursor.column).0;
            look.line_height * rows - scroll_top
        };
        let margin = if height > look.line_height * 8. {
            look.line_height * SCROLL_MARGIN_LINES
        } else {
            px(0.)
        };
        let delta = if top < margin {
            top - margin
        } else if top + look.line_height > height - margin {
            top + look.line_height - (height - margin)
        } else {
            return false;
        };
        let before = self.anchor;
        self.set_scroll_top(scroll_top + delta, look);
        self.clamp_scroll(height, look);
        self.anchor != before
    }

    /// Lays out the frame for `bounds`: resolves scrolling, shapes the lines on screen and
    /// keeps the result for the mouse and the input method.
    pub(crate) fn layout_frame(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Rc<Frame> {
        let look = self.prepare(bounds.size.width, window, cx);
        let height = bounds.size.height;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            self.screen_lines = (height / look.line_height).ceil().max(1.) as usize + 1;
        }

        self.clamp_scroll(height, &look);
        let delta = std::mem::take(&mut self.pending_scroll);
        if delta != px(0.) {
            self.scroll_walk(delta, height, &look, window, cx);
            self.clamp_scroll(height, &look);
        }
        let mut lines = self.visible_lines(height, &look, window, cx);
        // a far jump lands by guessed rows; the lines it shows are then measured, so try again
        for _ in 0..3 {
            if !self.autoscroll || !self.reveal_primary(height, &lines, &look, window, cx) {
                break;
            }
            lines = self.visible_lines(height, &look, window, cx);
        }
        self.autoscroll = false;

        #[allow(clippy::cast_precision_loss)]
        let text_height = look.line_height * self.rows.total() as f32 + height * OVERSCROLL;
        let (thumb, thumb_scale) = if text_height > height + px(1.) {
            let thumb_height = (height * (height / text_height)).max(px(28.));
            let scale = (text_height - height) / (height - thumb_height).max(px(1.));
            let y = (self.scroll_top(&look) + TOP_PAD) / scale;
            let origin = point(bounds.right() - THUMB_WIDTH - px(3.), bounds.top() + y);
            (
                Some(Bounds::new(origin, size(THUMB_WIDTH, thumb_height))),
                scale,
            )
        } else {
            (None, 1.)
        };

        let frame = Rc::new(Frame {
            bounds,
            look,
            gutter: self.gutter,
            lines,
            thumb,
            thumb_scale,
        });
        self.frame = Some(frame.clone());
        frame
    }
}
