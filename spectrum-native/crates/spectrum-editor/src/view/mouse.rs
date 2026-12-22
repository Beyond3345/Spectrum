//! The pointer: clicks and drags in the text, clicks in the gutter, the wheel and the scrollbar.

use std::ops::Range;

use gpui::{
    Context, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, ScrollEvent, Window,
};

use super::movement::{line_at, word_at};
use super::{EditorView, Frame};
use crate::{Buffer, Selection, SelectionSet};

/// What a drag extends by: set by how many clicks started it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unit {
    Character,
    Word,
    Line,
}

impl Unit {
    fn range(self, buffer: &Buffer, offset: usize) -> Range<usize> {
        match self {
            Unit::Character => offset..offset,
            Unit::Word => word_at(buffer, offset),
            Unit::Line => line_at(buffer, offset),
        }
    }
}

pub(super) enum Drag {
    /// Selecting text: what the press selected, the other selections kept beside it, the unit.
    Select {
        origin: Range<usize>,
        others: Vec<Selection>,
        unit: Unit,
    },
    /// Dragging the scrollbar thumb, held this far below its top.
    Thumb { grab: Pixels },
}

impl EditorView {
    pub(crate) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(frame) = self.frame.clone() else {
            return;
        };
        window.focus(&self.focus_handle, cx);
        self.close_popovers(cx);
        if event.button == MouseButton::Right {
            let over_text =
                event.position.x - frame.bounds.left() >= frame.gutter.text_x - gpui::px(3.);
            if let Some(offset) = frame.offset_at(event.position).filter(|_| over_text)
                && self.secondary_click(offset, cx)
            {
                // Keep the workspace's general right-click menu from opening over the fix menu.
                cx.stop_propagation();
            }
            return;
        }
        if event.button != MouseButton::Left {
            return;
        }
        if let Some(thumb) = frame.thumb
            && event.position.x >= thumb.left() - gpui::px(4.)
        {
            // a press on the track brings the thumb's middle there, then it drags
            let grab = if thumb.contains(&event.position) {
                event.position.y - thumb.top()
            } else {
                thumb.size.height / 2.
            };
            self.drag = Some(Drag::Thumb { grab });
            self.drag_thumb(event.position.y, grab, &frame, cx);
            return;
        }
        if let Some((_, hunk)) = crate::element::hunk_buttons(&frame)
            .into_iter()
            .find(|(bounds, _)| bounds.contains(&event.position))
        {
            self.press_hunk(hunk, cx);
            return;
        }
        let x = event.position.x - frame.bounds.left();
        if x < frame.gutter.text_x - gpui::px(3.) {
            self.gutter_click(x, event.position.y, &frame, cx);
            return;
        }
        let Some(offset) = frame.offset_at(event.position) else {
            return;
        };
        self.document.update(cx, |d, _| d.break_undo_group());
        let buffer = self.document.read(cx).buffer();
        let unit = match event.click_count {
            0 | 1 => Unit::Character,
            2 => Unit::Word,
            _ => Unit::Line,
        };
        let mut origin = unit.range(buffer, offset);
        let mut others = Vec::new();
        if event.modifiers.alt {
            // Alt-click adds a cursor, as in 2.8
            others = self.selections.as_slice().to_vec();
        } else if event.modifiers.shift && unit == Unit::Character {
            let anchor = self.selections.primary().anchor;
            origin = anchor..anchor;
        }
        self.drag = Some(Drag::Select {
            origin,
            others,
            unit,
        });
        self.drag_select(offset, cx);
        // ⌘-click (Ctrl-click) goes to the definition, as F12 does
        if unit == Unit::Character && event.modifiers.secondary(cx) && !event.modifiers.alt {
            self.drag = None;
            cx.emit(super::LanguageEvent::Definition { offset });
        }
    }

    /// Selects from where the drag began to `offset`, by the drag's unit.
    fn drag_select(&mut self, offset: usize, cx: &mut Context<Self>) {
        let Some(Drag::Select {
            origin,
            others,
            unit,
        }) = &self.drag
        else {
            return;
        };
        let here = unit.range(self.document.read(cx).buffer(), offset);
        let active = if here.start < origin.start {
            Selection::new(origin.end, here.start)
        } else {
            Selection::new(origin.start, here.end.max(origin.end))
        };
        let mut all = others.clone();
        all.push(active);
        let primary = all.len() - 1;
        self.goal_x = None;
        self.selections_moved(SelectionSet::new(all, primary), cx);
    }

    pub(crate) fn mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        hovered_gutter: bool,
        hovered_text: bool,
        cx: &mut Context<Self>,
    ) {
        if self.gutter_hovered != hovered_gutter {
            self.gutter_hovered = hovered_gutter;
            cx.notify();
        }
        if event.pressed_button.is_none() {
            let offset = self
                .frame
                .as_ref()
                .filter(|_| hovered_text)
                .and_then(|frame| frame.offset_at(event.position));
            self.hover_moved(offset, cx);
        }
        let (Some(frame), Some(drag)) = (self.frame.clone(), &self.drag) else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            return;
        }
        match drag {
            Drag::Thumb { grab } => self.drag_thumb(event.position.y, *grab, &frame, cx),
            Drag::Select { .. } => {
                // ponytail: past the top or bottom edge the view scrolls a line per pointer
                // move, so it stops when the pointer does; add a timer if that is missed
                let line_height = frame.look.line_height;
                if event.position.y < frame.bounds.top() {
                    self.pending_scroll -= line_height;
                } else if event.position.y > frame.bounds.bottom() {
                    self.pending_scroll += line_height;
                }
                if let Some(offset) = frame.offset_at(event.position) {
                    self.drag_select(offset, cx);
                    // the drag itself must not snap the view back to the cursor
                    self.autoscroll = false;
                }
            }
        }
    }

    pub(crate) fn mouse_up(&mut self, cx: &mut Context<Self>) {
        if let Some(Drag::Select { .. }) = self.drag.take() {
            self.vim_follows_mouse(cx);
        }
    }

    pub(crate) fn scroll_wheel(
        &mut self,
        event: &ScrollEvent,
        line_height: Pixels,
        cx: &mut Context<Self>,
    ) {
        // a trackpad sends pixels (with the system's momentum); a wheel sends lines
        let delta = event.delta.pixel_delta(line_height * 3.);
        self.hide_hover(cx);
        self.scroll_by(-delta.y, cx);
    }

    fn drag_thumb(&mut self, y: Pixels, grab: Pixels, frame: &Frame, cx: &mut Context<Self>) {
        let top = (y - frame.bounds.top() - grab) * frame.thumb_scale - super::frame::TOP_PAD;
        self.pending_scroll = gpui::px(0.);
        self.set_scroll_top(top, &frame.look);
        cx.notify();
    }

    /// A click left of the text: a scope bar jumps between its ends, a chevron folds, a line
    /// number selects its line.
    fn gutter_click(&mut self, x: Pixels, y: Pixels, frame: &Frame, cx: &mut Context<Self>) {
        let Some((fl, _)) = frame.row_at(y) else {
            return;
        };
        let line = fl.line;
        let document = self.document.read(cx);
        let buffer = document.buffer();
        if let Some(level) = frame.gutter.level_at(x)
            && let Some(scope) = document.scopes().and_then(|s| s.scope(line, level))
        {
            let cursor = buffer.offset_to_point(self.selections.primary().head).line;
            let target = if cursor == scope.open_line {
                scope.close_line
            } else {
                scope.open_line
            };
            self.go_to_line(target, cx);
        } else if x >= frame.gutter.chevron.0 && x < frame.gutter.chevron.1 {
            self.toggle_fold(line, cx);
        } else if x < frame.gutter.chevron.0 {
            let range = line_at(buffer, fl.start);
            self.goal_x = None;
            self.selections_moved(Selection::new(range.start, range.end).into(), cx);
        }
    }

    /// Whether a point in window coordinates is over the gutter.
    pub(crate) fn over_gutter(frame: &Frame, position: Point<Pixels>) -> bool {
        frame.bounds.contains(&position) && position.x - frame.bounds.left() < frame.gutter.text_x
    }
}
