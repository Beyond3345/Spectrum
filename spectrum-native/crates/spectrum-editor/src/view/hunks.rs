//! Edits offered in place (the Assistant's suggestions): the lines an edit would replace are tinted,
//! and its new text sits in rows of its own under them (block rows: not in the buffer), with Accept
//! and Reject. Nothing changes until Accept, which is one undo step. Ghost text's Tab and Escape
//! live here too.

use std::ops::Range;
use std::rc::Rc;

use gpui::{App, Context, ShapedLine, SharedString, TextRun, Window, px};

use super::EditorView;
use crate::layout::{LineLayout, Look, shape_line};
use crate::{Bias, Buffer, Change, Transaction};
use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode};

/// An edit offered in place: `range` (whole lines; empty for lines put in at a line start) would
/// become `text` (whole lines). The range follows edits until the block is set again or removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HunkBlock {
    pub id: u64,
    pub range: Range<usize>,
    pub text: String,
}

/// A click on a block's buttons. Reject has already taken the block away; Accept leaves it to the
/// owner, who may save a checkpoint first and then calls [`EditorView::apply_hunk`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HunkEvent {
    Accept(u64),
    Reject(u64),
}

/// What happened to the ghost text other than typing past it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GhostEvent {
    /// Tab put it into the text.
    Accepted,
    /// Escape took it away.
    Dismissed,
}

/// A block's rows as shaped for one wrap width.
pub(crate) struct BlockLayout {
    pub id: u64,
    /// Each new line, wrapped as the editor wraps its own.
    pub lines: Vec<LineLayout>,
    pub accept: ShapedLine,
    pub reject: ShapedLine,
}

impl BlockLayout {
    /// Text rows and the row of buttons.
    pub fn rows(&self) -> usize {
        self.lines.iter().map(|l| l.rows.len()).sum::<usize>() + 1
    }
}

/// The blocks shaped for the last look (width, font, colours) and language.
#[derive(Default)]
pub(crate) struct BlockCache {
    key: Option<(Look, ThemeMode, ColourStyle, &'static str)>,
    shaped: Vec<Rc<BlockLayout>>,
}

#[cfg(test)]
impl BlockCache {
    pub fn first(&self) -> Option<Rc<BlockLayout>> {
        self.shaped.first().cloned()
    }
}

/// The line a block is drawn under: the last line it replaces, or the line before the place it
/// puts lines in.
pub(crate) fn anchor_line(block: &HunkBlock, buffer: &Buffer) -> usize {
    if block.range.is_empty() {
        buffer
            .offset_to_point(block.range.start)
            .line
            .saturating_sub(1)
    } else {
        buffer.offset_to_point(block.range.end - 1).line
    }
}

/// The lines a block replaces, end exclusive (empty when it only puts lines in).
pub(crate) fn replaced_lines(block: &HunkBlock, buffer: &Buffer) -> Range<usize> {
    if block.range.is_empty() {
        return 0..0;
    }
    let first = buffer.offset_to_point(block.range.start).line;
    first..anchor_line(block, buffer) + 1
}

pub(crate) fn follow_blocks(blocks: &mut [HunkBlock], changes: &[Change]) {
    for block in blocks.iter_mut() {
        let (mut start, mut end) = (block.range.start, block.range.end);
        for change in changes {
            start = change.map_offset(start, Bias::Left);
            end = change.map_offset(end, Bias::Left);
        }
        block.range = start..end.max(start);
    }
}

impl EditorView {
    /// Shows these edits in place, replacing any shown before.
    pub fn set_hunk_blocks(&mut self, blocks: Vec<HunkBlock>, cx: &mut Context<Self>) {
        self.decorations.hunks = blocks;
        self.blocks = BlockCache::default();
        // the lines blocks hang under get their true height when next drawn
        self.cache.forget_lines();
        cx.notify();
    }

    pub fn hunk_blocks(&self) -> &[HunkBlock] {
        &self.decorations.hunks
    }

    /// Takes a block away without changing the text.
    pub fn remove_hunk(&mut self, id: u64, cx: &mut Context<Self>) {
        let mut blocks = self.decorations.hunks.clone();
        blocks.retain(|b| b.id != id);
        self.set_hunk_blocks(blocks, cx);
    }

    /// Makes a block's edit, as one undo step, and takes the block away. False when there is none.
    pub fn apply_hunk(&mut self, id: u64, cx: &mut Context<Self>) -> bool {
        let Some(block) = self.decorations.hunks.iter().find(|b| b.id == id).cloned() else {
            return false;
        };
        self.remove_hunk(id, cx);
        let buffer = self.document.read(cx).buffer();
        let range = buffer.clip_range(block.range.clone());
        self.document.update(cx, |d, _| d.break_undo_group());
        self.edit(Transaction::replace(range, &block.text), cx);
        self.document.update(cx, |d, _| d.break_undo_group());
        true
    }

    /// The block the caret is on (on a line it replaces, or the line it hangs under), else the
    /// next one after the caret: what the review's A, R and E act on (AX3).
    pub fn hunk_at_cursor(&self, cx: &App) -> Option<u64> {
        let buffer = self.document.read(cx).buffer();
        let line = buffer.offset_to_point(self.selections.primary().head).line;
        let mut blocks: Vec<&HunkBlock> = self.decorations.hunks.iter().collect();
        blocks.sort_by_key(|b| b.range.start);
        blocks
            .iter()
            .find(|b| replaced_lines(b, buffer).contains(&line) || anchor_line(b, buffer) == line)
            .or_else(|| blocks.iter().find(|b| anchor_line(b, buffer) > line))
            .map(|b| b.id)
    }

    /// The review's J and K: the caret to the line the next (or previous) block hangs under, so
    /// it scrolls into view. False when there is none that way.
    pub fn step_hunk(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let (line, anchors) = {
            let buffer = self.document.read(cx).buffer();
            let line = buffer.offset_to_point(self.selections.primary().head).line;
            let mut anchors: Vec<usize> = self
                .decorations
                .hunks
                .iter()
                .map(|b| anchor_line(b, buffer))
                .collect();
            anchors.sort_unstable();
            (line, anchors)
        };
        let to = if forward {
            anchors.into_iter().find(|a| *a > line)
        } else {
            anchors.into_iter().rev().find(|a| *a < line)
        };
        to.inspect(|a| self.go_to_line(*a, cx)).is_some()
    }

    /// What a click on a block's button does: Reject takes it away, then the event goes out.
    pub fn press_hunk(&mut self, event: HunkEvent, cx: &mut Context<Self>) {
        if let HunkEvent::Reject(id) = event {
            self.remove_hunk(id, cx);
        }
        cx.emit(event);
    }

    pub fn ghost_text(&self) -> Option<&super::GhostText> {
        self.decorations.ghost.as_ref()
    }

    /// Tab with ghost text showing at the cursor: puts it in. False when there is none.
    pub(crate) fn accept_ghost(&mut self, cx: &mut Context<Self>) -> bool {
        let primary = self.selections.primary();
        let Some(ghost) = self
            .decorations
            .ghost
            .take_if(|g| primary.is_empty() && g.offset == primary.head)
        else {
            return false;
        };
        self.cache.forget_lines();
        cx.emit(GhostEvent::Accepted);
        let tx = Transaction::replace(ghost.offset..ghost.offset, &ghost.text);
        self.edit(tx, cx);
        true
    }

    /// Escape with ghost text showing: takes it away. False when there is none.
    pub(crate) fn dismiss_ghost(&mut self, cx: &mut Context<Self>) -> bool {
        if self.decorations.ghost.take().is_none() {
            return false;
        }
        self.cache.forget_lines();
        cx.emit(GhostEvent::Dismissed);
        cx.notify();
        true
    }

    /// The blocks drawn under `line`, shaped for this look.
    pub(crate) fn blocks_under(
        &mut self,
        line: usize,
        look: &Look,
        window: &mut Window,
        cx: &App,
    ) -> Vec<Rc<BlockLayout>> {
        if self.decorations.hunks.is_empty() {
            return Vec::new();
        }
        let theme = cx.global::<SpectrumTheme>();
        let accept = spectrum_ui::tr(cx, spectrum_ui::i18n::editor::Key::Accept);
        let key = Some((look.clone(), theme.mode, theme.style, accept));
        if self.blocks.key != key {
            self.blocks = BlockCache {
                key,
                shaped: Vec::new(),
            };
        }
        let buffer = self.document.read(cx).buffer();
        let under: Vec<HunkBlock> = self
            .decorations
            .hunks
            .iter()
            .filter(|b| anchor_line(b, buffer) == line)
            .cloned()
            .collect();
        under
            .into_iter()
            .map(|block| {
                if let Some(shaped) = self.blocks.shaped.iter().find(|s| s.id == block.id) {
                    return shaped.clone();
                }
                let shaped = Rc::new(shape_block(&block, look, window, cx));
                self.blocks.shaped.push(shaped.clone());
                shaped
            })
            .collect()
    }

    /// How many block rows hang under `line`.
    pub(crate) fn block_rows(
        &mut self,
        line: usize,
        look: &Look,
        window: &mut Window,
        cx: &App,
    ) -> usize {
        self.blocks_under(line, look, window, cx)
            .iter()
            .map(|b| b.rows())
            .sum()
    }
}

fn shape_block(block: &HunkBlock, look: &Look, window: &mut Window, cx: &App) -> BlockLayout {
    let text = block.text.strip_suffix('\n').unwrap_or(&block.text);
    let lines = if text.is_empty() {
        Vec::new()
    } else {
        text.split('\n')
            .map(|line| shape_line(line, 0, &[], None, look, window, cx))
            .collect()
    };
    let label = |text: &'static str, colour| {
        let run = TextRun {
            len: text.len(),
            font: look.font.clone(),
            color: colour,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window.text_system().shape_line(
            SharedString::new_static(text),
            look.font_size - px(1.),
            &[run],
            None,
        )
    };
    BlockLayout {
        id: block.id,
        lines,
        // Blueprint 5's tags: Accept in sage, Reject in dusty coral, each on its own tint
        accept: label(
            spectrum_ui::tr(cx, spectrum_ui::i18n::editor::Key::Accept),
            cx.global::<spectrum_theme::SpectrumTheme>()
                .toolbar(spectrum_theme::ToolbarSlot::Diagram)
                .text,
        ),
        reject: label(
            spectrum_ui::tr(cx, spectrum_ui::i18n::editor::Key::Reject),
            cx.global::<spectrum_theme::SpectrumTheme>()
                .toolbar(spectrum_theme::ToolbarSlot::Insert)
                .text,
        ),
    }
}
