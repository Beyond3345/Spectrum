//! The editor's element: lays out the lines on screen and paints them in a fixed order —
//! current line, diff tint, selections, search matches, squiggles, text, ghost text, cursors —
//! then the gutter and the scrollbar.

mod gutter;
mod hunks;

pub(crate) use hunks::buttons as hunk_buttons;

use std::ops::Range;
use std::panic::Location;
use std::rc::Rc;

use gpui::{
    App, Bounds, ContentMask, CursorStyle, DispatchPhase, Element, ElementId, ElementInputHandler,
    Entity, Focusable, GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, ScrollEvent, Style, TextAlign,
    UnderlineStyle, Window, fill, point, px, relative, size,
};
use spectrum_theme::{SidebarTab, SpectrumTheme};

use crate::view::{
    Decorations, EditorView, Frame, FrameLine, HunkKind, SquiggleKind, movement::matching_bracket,
};
use crate::{Buffer, SelectionSet};

pub(crate) struct EditorElement {
    view: Entity<EditorView>,
}

impl EditorElement {
    pub fn new(view: Entity<EditorView>) -> Self {
        Self { view }
    }
}

pub(crate) struct Prepaint {
    frame: Rc<Frame>,
    hitbox: Hitbox,
    text_hitbox: Hitbox,
}

/// Fills the stretches of the lines on screen that a byte range covers.
fn fill_range(
    frame: &Frame,
    range: &Range<usize>,
    colour: Hsla,
    radius: Pixels,
    window: &mut Window,
) {
    for_spans(frame, range, true, |bounds, _| {
        window.paint_quad(fill(bounds, colour).corner_radii(radius));
    });
}

/// Calls `f` with the rectangle of every row stretch `range` covers, and the row's line.
fn for_spans(
    frame: &Frame,
    range: &Range<usize>,
    newline: bool,
    mut f: impl FnMut(Bounds<Pixels>, (&FrameLine, usize)),
) {
    let origin = frame.text_origin();
    let from = frame
        .lines
        .partition_point(|l| l.start + line_len(l) < range.start);
    for fl in &frame.lines[from..] {
        if fl.start > range.end {
            break;
        }
        let len = line_len(fl);
        let columns =
            range.start.saturating_sub(fl.start)..range.end.saturating_sub(fl.start).min(len);
        let newline = newline && range.end > fl.start + len;
        for (row, x0, x1) in fl.layout.spans(columns, newline, frame.look.cell) {
            let y = fl.y + frame.look.line_height * row;
            f(
                Bounds::new(origin + point(x0, y), size(x1 - x0, frame.look.line_height)),
                (fl, row),
            );
        }
    }
}

fn line_len(line: &FrameLine) -> usize {
    line.layout.row_columns(line.layout.rows.len() - 1).end
}

impl Element for EditorElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let frame = self
            .view
            .update(cx, |view, cx| view.layout_frame(bounds, window, cx));
        let text = Bounds::from_corners(
            point(bounds.left() + frame.gutter.text_x, bounds.top()),
            point(
                frame.thumb.map_or(bounds.right(), |t| t.left() - px(4.)),
                bounds.bottom(),
            ),
        );
        Prepaint {
            hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
            text_hitbox: window.insert_hitbox(text, HitboxBehavior::Normal),
            frame,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        prepaint: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let frame = prepaint.frame.clone();
        let focus_handle = self.view.focus_handle(cx);
        let focused = focus_handle.is_focused(window);
        window.set_cursor_style(CursorStyle::IBeam, &prepaint.text_hitbox);
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.view.clone()),
            cx,
        );
        self.listen(prepaint, window);

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let foot = self.view.read(cx).bottom_corners;
            window.paint_quad(fill(bounds, frame.look.colours.background).corner_radii(
                gpui::Corners {
                    bottom_left: foot,
                    bottom_right: foot,
                    ..gpui::Corners::default()
                },
            ));
            let theme = cx.global::<SpectrumTheme>().clone();
            // everything under the text needs the view; the text itself needs `cx` back
            let (carets, gutter, block, replaced) = {
                let view = self.view.read(cx);
                let document = view.document().read(cx);
                let buffer = document.buffer();
                paint_under_text(&frame, view, buffer, &theme, focused, window);
                let block = view.block_cursor();
                let replaced: Vec<usize> = view
                    .hunk_blocks()
                    .iter()
                    .flat_map(|b| crate::view::replaced_lines(b, buffer))
                    .collect();
                let carets: Vec<Bounds<Pixels>> = if focused && view.cursor_visible() {
                    view.selections()
                        .iter()
                        .filter_map(|s| {
                            let at = buffer.offset_to_point(s.head);
                            let caret = frame.caret(at.line, at.column)?;
                            if !block {
                                return Some(caret);
                            }
                            // Vim's Normal mode: a block over the character, one cell on an empty line
                            let next = crate::view::movement::after(buffer, s.head);
                            let same_line =
                                next > s.head && buffer.offset_to_point(next).line == at.line;
                            let width = same_line
                                .then(|| frame.caret(at.line, at.column + (next - s.head)))
                                .flatten()
                                .filter(|n| {
                                    n.origin.y == caret.origin.y && n.origin.x > caret.origin.x
                                })
                                .map_or(frame.look.cell, |n| n.origin.x - caret.origin.x);
                            Some(Bounds::new(
                                caret.origin + point(px(1.), px(0.)),
                                size(width, caret.size.height),
                            ))
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                (
                    carets,
                    gutter::collect(&frame, view, document),
                    block,
                    replaced,
                )
            };

            let origin = frame.text_origin();
            let look = &frame.look;
            for fl in &frame.lines {
                for (ix, row) in fl.layout.rows.iter().enumerate() {
                    let at = origin + point(row.x, fl.y + look.line_height * ix);
                    if let Err(error) =
                        row.shaped
                            .paint(at, look.line_height, TextAlign::Left, None, window, cx)
                    {
                        tracing::warn!(%error, line = fl.line, "could not paint a line");
                    }
                }
            }
            hunks::paint_blocks(&frame, &replaced, &theme, window, cx);
            // a block is see-through, so the character under it still reads
            let caret_colour = if block {
                look.colours.cursor.opacity(0.4)
            } else {
                look.colours.cursor
            };
            for caret in carets {
                window.paint_quad(fill(caret, caret_colour).corner_radii(px(1.)));
            }
            gutter::paint(&frame, &gutter, &theme, window, cx);
            if let Some(thumb) = frame.thumb {
                let hovered = prepaint.hitbox.is_hovered(window);
                let colour = theme
                    .text_tertiary
                    .opacity(if hovered { 0.55 } else { 0.3 });
                window.paint_quad(fill(thumb, colour).corner_radii(thumb.size.width / 2.));
            }
        });
    }
}

impl EditorElement {
    /// The pointer and the wheel, for this frame.
    fn listen(&self, prepaint: &Prepaint, window: &mut Window) {
        let (view, hitbox) = (self.view.clone(), prepaint.hitbox.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
                view.update(cx, |view, cx| view.mouse_down(event, window, cx));
            }
        });
        let (view, hitbox, frame) = (
            self.view.clone(),
            prepaint.hitbox.clone(),
            prepaint.frame.clone(),
        );
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                let hovered = hitbox.is_hovered(window);
                let over_gutter = hovered && EditorView::over_gutter(&frame, event.position);
                view.update(cx, |view, cx| {
                    view.mouse_move(event, over_gutter, hovered && !over_gutter, cx);
                });
            }
        });
        let view = self.view.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                view.update(cx, EditorView::mouse_up);
            }
        });
        let (view, hitbox, line_height) = (
            self.view.clone(),
            prepaint.hitbox.clone(),
            prepaint.frame.look.line_height,
        );
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(window) {
                view.update(cx, |view, cx| view.scroll_wheel(event, line_height, cx));
                cx.stop_propagation();
            }
        });
    }
}

/// The layers under the text, in the plan's order.
fn paint_under_text(
    frame: &Frame,
    view: &EditorView,
    buffer: &Buffer,
    theme: &SpectrumTheme,
    focused: bool,
    window: &mut Window,
) {
    let look = &frame.look;
    let selections: &SelectionSet = view.selections();
    let Decorations {
        diff_hunks,
        search_matches,
        active_match,
        squiggles,
        ..
    } = view.decorations();
    let full_width = |fl: &FrameLine| {
        Bounds::new(
            point(frame.bounds.left(), frame.bounds.top() + fl.y),
            size(
                frame.bounds.size.width,
                look.line_height * fl.layout.rows.len(),
            ),
        )
    };

    // 1. the current line, for every cursor without a selection
    for selection in selections.iter().filter(|s| s.is_empty()) {
        if let Some(fl) = frame.line(buffer.offset_to_point(selection.head).line) {
            window.paint_quad(fill(full_width(fl), look.colours.active_line));
        }
    }
    // a jump's landed line, held then faded (asks for frames until it has gone)
    if let Some(flash) = &view.decorations().flash
        && let Some(strength) = flash.strength(std::time::Instant::now())
    {
        if let Some(fl) = frame.line(flash.line) {
            window.paint_quad(fill(full_width(fl), flash.colour.opacity(0.28 * strength)));
        }
        window.request_animation_frame();
    }
    // 2. diff hunks
    for hunk in diff_hunks {
        let colour = match hunk.kind {
            HunkKind::Added => theme.green_soft,
            HunkKind::Removed => theme.red_soft,
            HunkKind::Changed => theme.amber_soft,
        };
        for fl in frame.lines.iter().filter(|l| hunk.lines.contains(&l.line)) {
            window.paint_quad(fill(full_width(fl), colour));
        }
    }
    hunks::paint_replaced(frame, view, buffer, theme, window);
    // to-dos: words marked as to-dos in their colour, and the TODO forms in the To-dos tab's
    for mark in view.todo_marks().iter().filter(|m| m.gone.is_none()) {
        fill_range(
            frame,
            &mark.range,
            theme.todo_wash(mark.hue),
            px(2.),
            window,
        );
    }
    let todo = theme.sidebar_tab(SidebarTab::Todos).active;
    for form in view.todo_forms() {
        fill_range(frame, form, todo, px(2.), window);
    }
    // 3. selections
    let selection_colour = if focused {
        look.colours.selection
    } else {
        look.colours.selection.opacity(0.6)
    };
    for selection in selections.iter().filter(|s| !s.is_empty()) {
        fill_range(frame, &selection.range(), selection_colour, px(2.), window);
    }
    // a snippet's fields while it is filled in
    for field in view.snippet_fields() {
        fill_range(frame, field, theme.accent_soft.opacity(0.5), px(2.), window);
    }
    // 4. search matches, then the bracket pair at the cursor
    let (Some(first), Some(last)) = (frame.lines.first(), frame.lines.last()) else {
        return;
    };
    let on_screen = first.start..last.start + line_len(last);
    let from = search_matches.partition_point(|m| m.end < on_screen.start);
    for (ix, found) in search_matches.iter().enumerate().skip(from) {
        if found.start > on_screen.end {
            break;
        }
        let colour = if *active_match == Some(ix) {
            theme.orange.opacity(0.4)
        } else {
            theme.amber_soft
        };
        fill_range(frame, found, colour, px(2.), window);
    }
    let primary = selections.primary();
    if focused
        && primary.is_empty()
        && let Some((open, close)) = matching_bracket(buffer, primary.head)
    {
        for at in [open, close] {
            fill_range(frame, &(at..at + 1), theme.accent_soft, px(2.), window);
        }
    }
    // 5. squiggles, and the line under text an input method is composing
    let mut underline = |range: &Range<usize>, colour: Hsla, wavy: bool| {
        for_spans(frame, range, false, |bounds, (fl, row)| {
            let shaped = &fl.layout.rows[row].shaped;
            let baseline = (look.line_height - shaped.ascent - shaped.descent) / 2. + shaped.ascent;
            window.paint_underline(
                bounds.origin + point(px(0.), baseline + px(2.)),
                bounds.size.width,
                &UnderlineStyle {
                    thickness: px(1.),
                    color: Some(colour),
                    wavy,
                },
            );
        });
    };
    for squiggle in squiggles {
        if squiggle.range.end >= on_screen.start && squiggle.range.start <= on_screen.end {
            let colour = match squiggle.kind {
                SquiggleKind::Error | SquiggleKind::Spelling => theme.red,
                SquiggleKind::Warning => theme.amber,
                SquiggleKind::Info => theme.accent,
                SquiggleKind::Grammar => theme.teal,
            };
            underline(&squiggle.range, colour, true);
        }
    }
    for marked in view.marked_ranges() {
        underline(marked, look.colours.foreground, false);
    }
}
