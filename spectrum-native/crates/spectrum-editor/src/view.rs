// the `_blink` task is held to keep it running; assigning another cancels it
#![allow(clippy::used_underscore_binding)]

//! The editor view: one document, this view's own selections, scroll position, folds and
//! decorations. The drawing is `element.rs`; this file is state and the API other crates use.

mod actions;
mod completion;
mod edit;
mod find;
mod find_bar;
mod frame;
mod go_to_line;
mod hunks;
mod input;
mod language;
mod lines;
mod modal;
mod mouse;
pub(crate) mod movement;
mod preview;
#[cfg(test)]
mod tests;
mod todo_marks;
mod typing;

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Pixels, Render,
    Subscription, Task, Window, div, prelude::*, px,
};
use spectrum_theme::cursor_blink_interval;

use crate::display::{RowIndex, estimate_rows, line_lengths};
use crate::element::EditorElement;
use crate::layout::{LayoutCache, Look};
use crate::model::{DocumentEvent, SharedDocument};
use crate::{Bias, Change, FoldRange, HighlightSpan, Selection, SelectionSet};

pub use actions::init;
pub(crate) use frame::{Frame, FrameLine, Gutter};
pub(crate) use hunks::{BlockLayout, replaced_lines};
pub use hunks::{GhostEvent, HunkBlock, HunkEvent};
pub use language::{
    FixAction, FixItem, FixKind, FixMenu, HOVER_DELAY, HoverInfo, HoverKind, HoverSection,
    LanguageEvent,
};
pub use modal::KeyMode;
pub use movement::Motion;
pub use preview::{MATHS_PREVIEW_DELAY, PreviewEvent};
pub use todo_marks::{TodoGone, TodoMark};
pub use typing::TypingSettings;

/// The key context editor bindings live in.
pub const KEY_CONTEXT: &str = "Editor";
/// The same in Standard mode, for the keys Vim and Emacs must not see (`Editor && standard`).
const STANDARD_CONTEXT: &str = "Editor standard";

/// An image pasted or dropped on the editor, for the Insert figure tool (2.8 sent it there rather
/// than into the text). A drop has already put the cursor where it landed.
#[derive(Clone, Debug)]
pub enum ImageEvent {
    /// A screenshot or copied picture, without text.
    Pasted(gpui::Image),
    /// Image files dropped, or copied in the file manager and pasted.
    Files(Vec<std::path::PathBuf>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorEvent {
    /// This view changed the text.
    Edited,
    SelectionsChanged,
}

/// What an underline under a range of text says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SquiggleKind {
    Error,
    Warning,
    Info,
    Spelling,
    Grammar,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Squiggle {
    pub range: Range<usize>,
    pub kind: SquiggleKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HunkKind {
    Added,
    Removed,
    Changed,
}

/// Lines (end exclusive) to tint as part of a diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffHunk {
    pub lines: Range<usize>,
    pub kind: HunkKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerKind {
    Error,
    Warning,
    Info,
    Todo,
}

/// A dot in the gutter beside a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineMarker {
    pub line: usize,
    pub kind: MarkerKind,
}

/// A suggestion drawn at `offset` in a faint colour; it is not in the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhostText {
    pub offset: usize,
    pub text: String,
}

/// What other crates lay over the text. Offsets follow edits until their owner sets them again.
#[derive(Default)]
pub(crate) struct Decorations {
    pub diff_hunks: Vec<DiffHunk>,
    pub search_matches: Vec<Range<usize>>,
    pub active_match: Option<usize>,
    pub squiggles: Vec<Squiggle>,
    pub markers: Vec<LineMarker>,
    pub ghost: Option<GhostText>,
    pub hunks: Vec<HunkBlock>,
    pub flash: Option<LineFlash>,
}

/// A line lit after a jump to it, held then faded (2.8's landed-line highlight).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LineFlash {
    pub line: usize,
    pub colour: gpui::Hsla,
    pub started: std::time::Instant,
    pub hold: std::time::Duration,
}

/// How long a flash takes to fade after its hold.
const FLASH_FADE: std::time::Duration = std::time::Duration::from_millis(600);

impl LineFlash {
    /// How much of its colour shows at `now`: whole while held, then fading; `None` once gone.
    pub(crate) fn strength(&self, now: std::time::Instant) -> Option<f32> {
        let since = now.saturating_duration_since(self.started);
        let fading = since.saturating_sub(self.hold);
        if fading.is_zero() {
            return Some(1.);
        }
        (fading < FLASH_FADE).then(|| 1. - fading.as_secs_f32() / FLASH_FADE.as_secs_f32())
    }
}

/// The line at the top of the view and how far it is scrolled past, so text above that is
/// measured later never moves what is on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ScrollAnchor {
    pub line: usize,
    pub offset: Pixels,
}

/// The highlight spans last asked for: the screen and the overscan around it.
#[derive(Default)]
pub(crate) struct Highlights {
    stamp: Option<(u64, u64)>,
    lines: Range<usize>,
    spans: Vec<HighlightSpan>,
}

impl Highlights {
    /// Makes sure the spans cover `line`, asking for `screen` lines from it when they don't.
    fn cover(&mut self, line: usize, screen: usize, document: &SharedDocument) {
        let buffer = document.buffer();
        let stamp = Some((buffer.version(), document.syntax_epoch()));
        if self.stamp == stamp && self.lines.contains(&line) {
            return;
        }
        let ask = line..line + screen.max(1);
        self.spans = document
            .syntax()
            .map(|syntax| syntax.highlight(buffer, ask.clone()))
            .unwrap_or_default();
        self.lines = ask.start.saturating_sub(crate::HIGHLIGHT_OVERSCAN)
            ..(ask.end + crate::HIGHLIGHT_OVERSCAN).min(buffer.len_lines());
        self.stamp = stamp;
    }

    /// The spans that touch a byte range.
    fn touching(&self, range: &Range<usize>) -> &[HighlightSpan] {
        let from = self.spans.partition_point(|s| s.range.end <= range.start);
        let to = self.spans.partition_point(|s| s.range.start < range.end);
        &self.spans[from..to.max(from)]
    }
}

// independent flags of the view's state, not a state machine
#[allow(clippy::struct_excessive_bools)]
pub struct EditorView {
    document: Entity<SharedDocument>,
    selections: SelectionSet,
    focus_handle: FocusHandle,

    rows: RowIndex,
    /// The folds that are closed, by start line.
    folded: Vec<FoldRange>,
    pub(crate) bottom_corners: Pixels,
    cache: LayoutCache,
    highlights: Highlights,
    look: Option<Look>,
    gutter: Gutter,
    /// The buffer version and how many scope bars the gutter has room for.
    levels: (Option<u64>, u8),
    /// The width and the lines on screen at the last layout.
    width: Pixels,
    screen_lines: usize,
    frame: Option<Rc<Frame>>,

    anchor: ScrollAnchor,
    pending_scroll: Pixels,
    autoscroll: bool,

    cursor_visible: bool,
    _blink: Task<()>,
    /// The x each cursor aims for while moving up and down.
    goal_x: Option<Vec<Pixels>>,
    /// The text an input method is composing, at every cursor (the primary's first).
    marked: Vec<Range<usize>>,
    /// Closers the editor added after an opener, which typing the closer steps over.
    closed_brackets: Vec<usize>,
    snippet: Option<typing::SnippetSession>,
    find: find::Find,
    go_to_line: Option<(Entity<go_to_line::GoToLineBar>, Subscription)>,
    /// Escape was the last key: Tab now leaves the editor.
    escaped: bool,
    todos: todo_marks::TodoState,
    maths: preview::MathsPreview,
    completion: completion::CompletionState,
    language: language::LanguageState,
    drag: Option<mouse::Drag>,
    gutter_hovered: bool,
    decorations: Decorations,
    /// Vim's state while Vim's keys are on; Emacs' mark and prefix.
    vim: Option<crate::vim::Vim>,
    emacs: modal::Emacs,
    blocks: hunks::BlockCache,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<EditorEvent> for EditorView {}
impl EventEmitter<HunkEvent> for EditorView {}
impl EventEmitter<GhostEvent> for EditorView {}
impl EventEmitter<ImageEvent> for EditorView {}

impl Focusable for EditorView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EditorView {
    pub fn new(
        document: Entity<SharedDocument>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // the highlight queries, compiled once a project is open rather than behind Projects Home
        static WARM_UP: std::sync::Once = std::sync::Once::new();
        WARM_UP.call_once(|| {
            cx.background_spawn(async { crate::syntax::warm_up() })
                .detach();
        });
        let focus_handle = cx.focus_handle();
        let view = cx.entity().downgrade();
        let subscriptions = vec![
            // Vim and Emacs see every key before the key bindings do
            cx.intercept_keystrokes(move |event, window, cx| {
                if let Some(view) = view.upgrade() {
                    view.update(cx, |this, cx| this.intercept(&event.keystroke, window, cx));
                }
            }),
            cx.subscribe(&document, Self::on_document_event),
            cx.on_focus(&focus_handle, window, |this, _, cx| this.restart_blink(cx)),
            cx.on_blur(&focus_handle, window, |this, _, cx| {
                this.end_composition(cx);
                this.document.update(cx, |d, _| d.break_undo_group());
                this._blink = Task::ready(());
                this.cursor_visible = false;
                this.close_popovers(cx);
                cx.notify();
            }),
        ];
        let lines = document.read(cx).buffer().len_lines();
        let mut this = Self {
            document,
            selections: SelectionSet::default(),
            focus_handle,
            rows: RowIndex::new(vec![1; lines]),
            bottom_corners: Pixels::ZERO,
            folded: Vec::new(),
            cache: LayoutCache::default(),
            highlights: Highlights::default(),
            look: None,
            gutter: Gutter::default(),
            levels: (None, 3),
            width: px(800.),
            screen_lines: 60,
            frame: None,
            anchor: ScrollAnchor {
                line: 0,
                offset: -frame::TOP_PAD,
            },
            pending_scroll: px(0.),
            autoscroll: false,
            cursor_visible: false,
            _blink: Task::ready(()),
            goal_x: None,
            marked: Vec::new(),
            closed_brackets: Vec::new(),
            snippet: None,
            find: find::Find::default(),
            go_to_line: None,
            escaped: false,
            todos: todo_marks::TodoState::default(),
            maths: preview::MathsPreview::default(),
            completion: completion::CompletionState::default(),
            language: language::LanguageState::default(),
            drag: None,
            gutter_hovered: false,
            decorations: Decorations::default(),
            vim: None,
            emacs: modal::Emacs::default(),
            blocks: hunks::BlockCache::default(),
            _subscriptions: subscriptions,
        };
        this.rescan_todos(cx);
        this
    }

    pub fn document(&self) -> &Entity<SharedDocument> {
        &self.document
    }

    pub fn selections(&self) -> &SelectionSet {
        &self.selections
    }

    pub(crate) fn decorations(&self) -> &Decorations {
        &self.decorations
    }

    pub(crate) fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    pub(crate) fn gutter_hovered(&self) -> bool {
        self.gutter_hovered
    }

    /// Replaces the selections (clipped to the text), scrolls the primary into view and opens
    /// any fold a cursor landed in.
    /// Puts `text` at the primary cursor in place of its selection, laid out as `layout` says, as
    /// one undo step; `select` (found in what went in) is then selected, else the cursor goes after
    /// it. The Insert menu and the figure and table tools use this. Returns what went in, where.
    pub fn insert_at_cursor(
        &mut self,
        text: &str,
        layout: crate::insert::InsertLayout,
        select: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Range<usize> {
        let primary = self.selections.primary().range();
        let doc = self.document.read(cx).buffer().text();
        let text = &crate::buffer::normalise(text);
        let (range, insert) =
            crate::insert::layout_insert(&doc, primary.start, primary.end, text, layout);
        let start = range.start;
        let end = start + insert.len();
        let selection = select
            .filter(|s| !s.is_empty())
            .and_then(|s| insert.find(s).map(|at| start + at..start + at + s.len()))
            .map_or_else(
                || SelectionSet::cursor(end),
                |r| SelectionSet::new(vec![Selection::new(r.start, r.end)], 0),
            );
        self.document.update(cx, |d, _| d.break_undo_group());
        let tx = crate::Transaction::new(vec![crate::Edit::new(range, &insert)])
            .with_selections(selection)
            .with_kind(crate::EditKind::Other);
        self.edit_own(tx, cx);
        self.document.update(cx, |d, _| d.break_undo_group());
        cx.notify();
        start..end
    }

    fn dropped(
        &mut self,
        paths: &gpui::ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let figures: Vec<_> = paths
            .paths()
            .iter()
            .filter(|p| crate::insert::is_figure_file(p))
            .cloned()
            .collect();
        if figures.is_empty() {
            return;
        }
        // the figure goes where it was dropped
        if let Some(offset) = self
            .frame
            .as_ref()
            .and_then(|f| f.offset_at(window.mouse_position()))
        {
            self.set_selections(SelectionSet::cursor(offset), cx);
        }
        cx.emit(ImageEvent::Files(figures));
    }

    pub fn set_selections(&mut self, mut selections: SelectionSet, cx: &mut Context<Self>) {
        selections.clip(self.document.read(cx).buffer());
        self.goal_x = None;
        self.selections_moved(selections, cx);
    }

    fn selections_moved(&mut self, selections: SelectionSet, cx: &mut Context<Self>) {
        if selections != self.selections {
            self.selections = selections;
            cx.emit(EditorEvent::SelectionsChanged);
        }
        // a closer is stepped over only while a cursor stays on its line, as in CodeMirror
        if !self.closed_brackets.is_empty() {
            let buffer = self.document.read(cx).buffer();
            let line_of = |at: usize| buffer.offset_to_point(at.min(buffer.len())).line;
            let lines: Vec<_> = self.selections.iter().map(|s| line_of(s.head)).collect();
            self.closed_brackets
                .retain(|at| lines.contains(&line_of(*at)));
        }
        self.reveal_cursors(cx);
        self.completion_follows_cursor(cx);
        self.close_fixes(cx);
        self.schedule_maths_preview(cx);
        self.autoscroll = true;
        self.restart_blink(cx);
        cx.notify();
    }

    /// Puts the cursor at the start of `line` (0-based) and scrolls there.
    pub fn go_to_line(&mut self, line: usize, cx: &mut Context<Self>) {
        let start = self.document.read(cx).buffer().line_range(line).start;
        self.set_selections(SelectionSet::cursor(start), cx);
    }

    /// The window rectangle of the caret at `offset`, when that line is on screen: where a
    /// popover (completion, hover, input method) goes.
    pub fn caret_bounds(&self, offset: usize, cx: &App) -> Option<gpui::Bounds<Pixels>> {
        let point = self.document.read(cx).buffer().offset_to_point(offset);
        self.frame.as_ref()?.caret(point.line, point.column)
    }

    /// Lights `line` in `colour` for `hold`, then fades it: where a jump from the PDF landed.
    pub fn flash_line(
        &mut self,
        line: usize,
        colour: gpui::Hsla,
        hold: std::time::Duration,
        cx: &mut Context<Self>,
    ) {
        self.decorations.flash = Some(LineFlash {
            line,
            colour,
            started: std::time::Instant::now(),
            hold,
        });
        cx.notify();
    }

    /// Rounds the editor's bottom corners, where a rounded panel ends with it.
    pub fn set_bottom_corners(&mut self, radius: Pixels) {
        self.bottom_corners = radius;
    }

    pub fn set_diff_hunks(&mut self, hunks: Vec<DiffHunk>, cx: &mut Context<Self>) {
        self.decorations.diff_hunks = hunks;
        cx.notify();
    }

    /// The find bar's matches (sorted) and which one is current.
    pub fn set_search_matches(
        &mut self,
        matches: Vec<Range<usize>>,
        active: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        self.decorations.search_matches = matches;
        self.decorations.active_match = active;
        cx.notify();
    }

    pub fn set_squiggles(&mut self, squiggles: Vec<Squiggle>, cx: &mut Context<Self>) {
        self.decorations.squiggles = squiggles;
        cx.notify();
    }

    pub fn set_line_markers(&mut self, markers: Vec<LineMarker>, cx: &mut Context<Self>) {
        self.decorations.markers = markers;
        cx.notify();
    }

    /// Shows suggested text at an offset, pushing the text after it along; its lines after the
    /// first take rows of their own. `None` takes it away.
    pub fn set_ghost_text(&mut self, ghost: Option<GhostText>, cx: &mut Context<Self>) {
        self.decorations.ghost = ghost;
        // the line it stands in has the same number and version as before
        self.cache.forget_lines();
        cx.notify();
    }

    /// The line (0-based) at the top of the view, for a preview that follows the scroll.
    pub fn top_line(&self) -> usize {
        self.anchor.line
    }

    /// Scrolls by `delta` pixels (down is positive) at the next frame.
    pub fn scroll_by(&mut self, delta: Pixels, cx: &mut Context<Self>) {
        self.pending_scroll += delta;
        cx.notify();
    }

    fn restart_blink(&mut self, cx: &mut Context<Self>) {
        self.cursor_visible = true;
        self._blink = match cursor_blink_interval(cx) {
            None => Task::ready(()),
            Some(interval) => cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(interval).await;
                    let alive = this.update(cx, |this, cx| {
                        this.cursor_visible = !this.cursor_visible;
                        cx.notify();
                    });
                    if alive.is_err() {
                        break;
                    }
                }
            }),
        };
    }

    fn on_document_event(
        &mut self,
        _: Entity<SharedDocument>,
        event: &DocumentEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            DocumentEvent::Edited { changes, origin } => {
                if *origin != Some(cx.entity_id()) {
                    self.close_popovers(cx);
                    self.selections = self.selections.map(changes);
                    self.map_typing_state(changes);
                    cx.emit(EditorEvent::SelectionsChanged);
                }
                self.follow(changes, cx);
                self.follow_todo_marks(changes, origin.is_some(), cx);
                self.rescan_todos(cx);
                self.schedule_maths_preview(cx);
                if self.is_finding() {
                    self.search_again(cx);
                }
            }
            DocumentEvent::Parsed => self.cache.clear(),
            DocumentEvent::FoldsChanged => self.refold(cx),
        }
        cx.notify();
    }

    /// Carries everything this view holds by position through `changes`.
    fn follow(&mut self, changes: &[Change], cx: &mut Context<Self>) {
        let map = |offset: usize, bias: Bias| {
            changes
                .iter()
                .fold(offset, |at, change| change.map_offset(at, bias))
        };
        let map_range =
            |range: &Range<usize>| map(range.start, Bias::Right)..map(range.end, Bias::Left);
        let cells = self.cells();
        // the find bar may have found them again already, in the text as it is now
        let found_again = self.found_in(self.document.read(cx).buffer().version());
        let d = &mut self.decorations;
        for range in d.search_matches.iter_mut().filter(|_| !found_again) {
            *range = map_range(range);
        }
        for squiggle in &mut d.squiggles {
            squiggle.range = map_range(&squiggle.range);
        }
        d.squiggles.retain(|s| s.range.start < s.range.end);
        if let Some(ghost) = &mut d.ghost {
            ghost.offset = map(ghost.offset, Bias::Right);
        }
        hunks::follow_blocks(&mut d.hunks, changes);

        let document = self.document.read(cx);
        let buffer = document.buffer();
        for change in changes {
            let (first, old_last, new_last) = (
                change.start_point.line,
                change.old_end_point.line,
                change.new_end_point.line,
            );
            // the changed lines are measured again when drawn; here they get a guess
            self.rows.splice(
                first..old_last + 1,
                (first..=new_last).map(|line| estimate_rows(buffer.line_range(line).len(), cells)),
            );
            // text typed at the very start of a line pushes that line down with the rest
            let pushes = change.start_point.column == 0 && change.removed.is_empty();
            let moved = |line: &mut usize| {
                if *line > old_last || (*line == first && pushes) {
                    *line = *line + new_last - old_last;
                } else if *line > first {
                    *line = first;
                }
            };
            moved(&mut self.anchor.line);
            for marker in &mut d.markers {
                moved(&mut marker.line);
            }
            for hunk in &mut d.diff_hunks {
                moved(&mut hunk.lines.start);
                moved(&mut hunk.lines.end);
            }
            for fold in &mut self.folded {
                fold.hidden = change.map_offset(fold.hidden.start, Bias::Right)
                    ..change.map_offset(fold.hidden.end, Bias::Left);
                moved(&mut fold.start_line);
                moved(&mut fold.end_line);
            }
        }
        if self.rows.len() != buffer.len_lines() {
            tracing::error!("row index lost track of the lines; rebuilding");
            self.rebuild_rows(cx);
        } else if !self.folded.is_empty() {
            self.folded.retain(|f| f.hidden.start < f.hidden.end);
            self.hide_folded(cx);
        }
    }

    /// Moves what typing keeps by position (a composition, closers to step over, a snippet's
    /// fields) through changes. This view's own edits do it at once, in `edited`, because the
    /// document's event only arrives after the code that made the edit has set them anew.
    fn map_typing_state(&mut self, changes: &[Change]) {
        let map = |offset: usize, bias: Bias| {
            changes
                .iter()
                .fold(offset, |at, change| change.map_offset(at, bias))
        };
        for marked in &mut self.marked {
            *marked = map(marked.start, Bias::Left)..map(marked.end, Bias::Right);
        }
        for at in &mut self.closed_brackets {
            *at = map(*at, Bias::Right);
        }
        if let Some(snippet) = &mut self.snippet {
            snippet.map(changes);
        }
    }

    /// How many characters fit in a row, for guessing a line's rows before it is shaped.
    fn cells(&self) -> f32 {
        self.look
            .as_ref()
            .map_or(0.0, |look| look.wrap_width / look.cell)
    }

    /// Guesses every line's rows afresh: after the wrap width or the folds change.
    fn rebuild_rows(&mut self, cx: &App) {
        let cells = self.cells();
        let rope = self.document.read(cx).buffer().rope();
        self.rows = RowIndex::new(
            line_lengths(rope)
                .into_iter()
                .map(|len| estimate_rows(len, cells))
                .collect(),
        );
        self.hide_folded(cx);
    }

    /// The lines a closed fold hides: those wholly inside its hidden range.
    fn hidden_lines(fold: &FoldRange, buffer: &crate::Buffer) -> Range<usize> {
        let end = buffer.offset_to_point(fold.hidden.end);
        // a closing `\end{…}` or `}` keeps its line; a fold without one hides its last line too
        let whole = fold.hidden.end == buffer.line_range(end.line).end;
        fold.start_line + 1..end.line + usize::from(whole)
    }

    fn hide_folded(&mut self, cx: &App) {
        let buffer = self.document.read(cx).buffer();
        for fold in &self.folded {
            for line in Self::hidden_lines(fold, buffer) {
                self.rows.set(line, 0);
            }
        }
    }

    pub fn is_folded(&self, line: usize) -> bool {
        self.folded.iter().any(|f| f.start_line == line)
    }

    /// Closes or opens the fold that starts on `line`, if there is one.
    pub fn toggle_fold(&mut self, line: usize, cx: &mut Context<Self>) {
        if let Some(at) = self.folded.iter().position(|f| f.start_line == line) {
            self.folded.remove(at);
        } else if let Some(fold) = self
            .document
            .read(cx)
            .folds()
            .iter()
            .find(|f| f.start_line == line)
        {
            self.folded.push(fold.clone());
            // a cursor inside goes to the end of the line that stays
            let buffer = self.document.read(cx).buffer();
            let hidden = Self::hidden_lines(fold, buffer);
            let stay = buffer.line_range(line).end;
            let moved = self
                .selections
                .iter()
                .map(|s| {
                    let inside = |offset| hidden.contains(&buffer.offset_to_point(offset).line);
                    Selection::new(
                        if inside(s.anchor) { stay } else { s.anchor },
                        if inside(s.head) { stay } else { s.head },
                    )
                })
                .collect();
            self.selections = SelectionSet::new(moved, self.selections.primary_index());
        }
        self.rebuild_rows(cx);
        cx.notify();
    }

    pub fn fold_all(&mut self, cx: &mut Context<Self>) {
        self.folded = self.document.read(cx).folds().to_vec();
        self.rebuild_rows(cx);
        self.set_selections(self.selections.clone(), cx);
    }

    pub fn unfold_all(&mut self, cx: &mut Context<Self>) {
        self.folded.clear();
        self.rebuild_rows(cx);
        cx.notify();
    }

    /// Keeps closed the folds that still exist after the document found its folds again.
    fn refold(&mut self, cx: &mut Context<Self>) {
        if self.folded.is_empty() {
            return;
        }
        let folds = self.document.read(cx).folds().clone();
        self.folded = folds
            .iter()
            .filter(|f| self.is_folded(f.start_line))
            .cloned()
            .collect();
        self.rebuild_rows(cx);
    }

    /// Opens every fold a cursor is inside, so a cursor is never somewhere unseen.
    fn reveal_cursors(&mut self, cx: &mut Context<Self>) {
        if self.folded.is_empty() {
            return;
        }
        let buffer = self.document.read(cx).buffer();
        let lines: Vec<usize> = self
            .selections
            .iter()
            .map(|s| buffer.offset_to_point(s.head).line)
            .collect();
        let before = self.folded.len();
        self.folded.retain(|fold| {
            let hidden = Self::hidden_lines(fold, buffer);
            !lines.iter().any(|line| hidden.contains(line))
        });
        if self.folded.len() != before {
            self.rebuild_rows(cx);
        }
    }
}

impl Render for EditorView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Vim starts in Normal mode as soon as its keys are chosen
        match (KeyMode::get(cx), self.vim.is_some()) {
            (KeyMode::Vim, false) => self.vim = Some(crate::vim::Vim::default()),
            (KeyMode::Standard | KeyMode::Emacs, true) => self.vim = None,
            _ => {}
        }
        let editor = actions::bind(
            div()
                .size_full()
                .track_focus(&self.focus_handle)
                .key_context(if KeyMode::get(cx) == KeyMode::Standard {
                    STANDARD_CONTEXT
                } else {
                    KEY_CONTEXT
                }),
            cx,
        )
        .child(EditorElement::new(cx.entity()));
        // the find bar sits outside the editor's key context, so its keys never edit the text
        div()
            .relative()
            .size_full()
            .on_drop(
                cx.listener(|this, paths: &gpui::ExternalPaths, window, cx| {
                    this.dropped(paths, window, cx);
                }),
            )
            .child(editor)
            .children(self.maths_popover(cx))
            .children(self.completion_popover(cx))
            .children(self.language_popover(cx))
            .children(
                self.mode_indicator(cx)
                    .map(|pill| div().absolute().bottom(px(8.)).right(px(20.)).child(pill)),
            )
            .children(self.go_to_line.as_ref().map(|(bar, _)| {
                div()
                    .absolute()
                    .top(px(8.))
                    .left(px(8.))
                    .right(px(20.))
                    .flex()
                    .justify_end()
                    .child(bar.clone())
            }))
            .children(
                self.find
                    .bar
                    .clone()
                    // right-aligned, and no wider than the pane (a narrow pane wraps its rows)
                    .map(|bar| {
                        div()
                            .absolute()
                            .top(px(8.))
                            .left(px(8.))
                            .right(px(20.))
                            .flex()
                            .justify_end()
                            .child(bar)
                    }),
            )
    }
}
