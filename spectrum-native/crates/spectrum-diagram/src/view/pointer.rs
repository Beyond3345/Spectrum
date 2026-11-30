//! The canvas's mouse, wheel and tool keys: a click or a drag becomes a gesture for the studio, a
//! selection, a marquee or a pan.

use super::{ComposerView, Drag, Editor};
use crate::scene::{Gesture, Pt, Rect};
use crate::studio::ToolKind;
use gpui_kit::{
    Context, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, ScrollDelta, ScrollEvent, Window,
};
use spectrum_editor::keymap;

/// A click this close to a line picks it, in pixels.
const REACH: f32 = 5.;

const MAC: bool = cfg!(target_os = "macos");

fn local(position: Point<Pixels>, editor: &Editor) -> (f32, f32) {
    let at = position - editor.pane.origin;
    (f32::from(at.x), f32::from(at.y))
}

impl Editor {
    fn grid_at(&self, position: Point<Pixels>) -> Pt {
        self.view.to_grid(&self.grid(), local(position, self))
    }

    fn tool_kind(&self) -> ToolKind {
        self.session
            .studio()
            .and_then(|s| {
                s.tools(self.studio_tab)
                    .into_iter()
                    .find(|t| t.id == self.tool)
            })
            .map_or(
                if self.tool == "select" {
                    ToolKind::Select
                } else {
                    ToolKind::Place
                },
                |t| t.kind,
            )
    }
}

impl ComposerView {
    pub(crate) fn canvas_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        editor.canvas_focus.focus(window, cx);
        let at = editor.grid_at(event.position);
        let grid = editor.grid();
        let can_draw = editor.session.can_draw();
        // the middle button, or a drawing that can't be changed, pans
        if event.button == MouseButton::Middle || !can_draw {
            editor.drag = Some(Drag::Pan {
                from: event.position,
                pan: editor.view.pan,
            });
            return;
        }
        let reach = REACH / editor.view.scale(&grid);
        let hit = editor.scene.hit(at, reach).map(|i| (i.id.clone(), i.line));
        match editor.tool_kind() {
            ToolKind::Place => {
                let gesture = Gesture::Place {
                    tool: editor.tool.clone(),
                    at: grid.snapped(at),
                };
                if let Some(placed) = editor.session.gesture(&gesture) {
                    editor.selection = placed;
                }
                // the tool goes back, as after placing a shape in 2.8
                editor.tool = "select".into();
                self.changed(window, cx);
            }
            ToolKind::Connect => {
                if let Some((id, false)) = hit {
                    let port = editor.scene.item(&id).and_then(|item| {
                        item.ports
                            .iter()
                            .find(|p| p.at.distance(at) <= reach * 2.)
                            .map(|p| p.id.clone())
                    });
                    editor.drag = Some(Drag::Connect {
                        from: id,
                        port,
                        start: at,
                        to: at,
                    });
                }
            }
            ToolKind::Select => {
                if let Some((id, line)) = hit {
                    if event.modifiers.shift {
                        match editor.selection.iter().position(|s| *s == id) {
                            Some(ix) => {
                                editor.selection.remove(ix);
                            }
                            None => editor.selection.push(id),
                        }
                    } else if !editor.selection.contains(&id) {
                        editor.selection = vec![id];
                    }
                    if !line {
                        editor.drag = Some(Drag::Move {
                            from: grid.snapped(at),
                            moved: (0., 0.),
                        });
                    }
                    editor.fields_for.clear();
                } else {
                    let kept = if event.modifiers.shift {
                        editor.selection.clone()
                    } else {
                        Vec::new()
                    };
                    editor.selection.clone_from(&kept);
                    editor.drag = Some(Drag::Marquee {
                        from: at,
                        to: at,
                        kept,
                    });
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn canvas_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        editor.hover = true;
        let Some(drag) = editor.drag.clone() else {
            return;
        };
        if event.pressed_button.is_none() {
            // the button came up outside the window
            editor.drag = None;
            cx.notify();
            return;
        }
        let at = editor.grid_at(event.position);
        let grid = editor.grid();
        match drag {
            Drag::Pan { from, pan } => {
                let by = event.position - from;
                editor.view.pan = (pan.0 + f32::from(by.x), pan.1 + f32::from(by.y));
            }
            Drag::Move { from, moved } => {
                let to = grid.snapped(at);
                let (dx, dy) = (to.x - from.x - moved.0, to.y - from.y - moved.1);
                if dx == 0. && dy == 0. {
                    return;
                }
                let ids: Vec<String> = editor
                    .selection
                    .iter()
                    .filter(|id| editor.scene.item(id).is_some_and(|i| !i.line))
                    .cloned()
                    .collect();
                if editor
                    .session
                    .gesture(&Gesture::Move { ids, dx, dy })
                    .is_some()
                {
                    editor.drag = Some(Drag::Move {
                        from,
                        moved: (moved.0 + dx, moved.1 + dy),
                    });
                    self.changed(window, cx);
                }
                return;
            }
            Drag::Marquee { from, kept, .. } => {
                let mut selection = kept.clone();
                for id in editor.scene.inside(Rect::spanning(from, at)) {
                    if !selection.contains(&id) {
                        selection.push(id);
                    }
                }
                editor.selection = selection;
                editor.drag = Some(Drag::Marquee { from, to: at, kept });
            }
            Drag::Connect {
                from, port, start, ..
            } => {
                editor.drag = Some(Drag::Connect {
                    from,
                    port,
                    start,
                    to: at,
                });
            }
        }
        cx.notify();
    }

    pub(crate) fn canvas_up(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let Some(drag) = editor.drag.take() else {
            return;
        };
        if let Drag::Connect { from, port, .. } = drag {
            let at = editor.grid_at(event.position);
            let grid = editor.grid();
            let reach = REACH / editor.view.scale(&grid);
            let target = editor.scene.hit(at, reach).filter(|i| !i.line).map(|item| {
                let port = item
                    .ports
                    .iter()
                    .find(|p| p.at.distance(at) <= reach * 2.)
                    .map(|p| p.id.clone());
                (item.id.clone(), port)
            });
            if let Some((to, to_port)) = target {
                let gesture = Gesture::Connect {
                    from,
                    to,
                    from_port: port,
                    to_port,
                };
                if let Some(made) = editor.session.gesture(&gesture) {
                    editor.selection = made;
                    editor.tool = "select".into();
                    self.changed(window, cx);
                }
            }
        }
        if let Some(editor) = self.editor_mut() {
            editor.fields_for.clear();
        }
        cx.notify();
    }

    /// The wheel pans; with Cmd or Ctrl held (and a pinch) it zooms about the pointer.
    pub(crate) fn canvas_scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let zooming = event.modifiers.secondary(cx) || event.modifiers.control;
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let (dx, dy) = match event.delta {
            ScrollDelta::Pixels(by) => (f32::from(by.x), f32::from(by.y)),
            ScrollDelta::Lines(by) => (by.x * 20., by.y * 20.),
        };
        if zooming {
            editor
                .view
                .zoom_about(local(event.position, editor), (dy / 240.).exp());
        } else {
            editor.view.pan = (editor.view.pan.0 + dx, editor.view.pan.1 + dy);
        }
        cx.notify();
    }

    /// A tool's key (W for a wire), answered only while the pointer is over the drawing.
    pub(crate) fn canvas_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let overrides = self.prefs.shortcuts.clone();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        if event.is_held || !editor.hover || !editor.session.can_draw() {
            return;
        }
        let Some(pressed) = keymap::from_keystroke(&event.keystroke, MAC) else {
            return;
        };
        let Some(studio) = editor.session.studio() else {
            return;
        };
        let tool = studio.tools(editor.studio_tab).into_iter().find(|tool| {
            tool.key.is_some_and(|id| {
                keymap::canonical(&keymap::shortcut_key(&overrides, id, MAC), MAC) == pressed
            })
        });
        if let Some(tool) = tool {
            editor.tool = tool.id;
            cx.stop_propagation();
            cx.notify();
        }
    }

    pub(crate) fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            let centre = (
                f32::from(editor.pane.size.width) / 2.,
                f32::from(editor.pane.size.height) / 2.,
            );
            editor.view.zoom_about(centre, factor);
        }
        cx.notify();
    }

    pub(crate) fn fit(&mut self, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_mut() {
            editor.fit();
        }
        cx.notify();
    }
}
