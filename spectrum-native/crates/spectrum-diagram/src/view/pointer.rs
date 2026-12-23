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
            .map(|t| t.kind)
            .or_else(|| self.session.studio()?.tool_kind(&self.tool))
            .unwrap_or(if self.tool == "select" {
                ToolKind::Select
            } else {
                ToolKind::Place
            })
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
            ToolKind::Draw => {
                let from = grid.snapped(at);
                editor.drag = Some(Drag::Draw { from, to: from });
            }
            ToolKind::Trace => {
                let at = grid.snapped(at);
                // a double-click (or a click on the last point) finishes it
                if event.click_count > 1 || editor.trace.last() == Some(&at) {
                    self.finish_trace(window, cx);
                } else {
                    editor.trace.push(at);
                    editor.trace_to = at;
                }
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
                // a handle of the one selected item, before anything under it
                let handle = match &editor.selection[..] {
                    [id] => editor.scene.item(id).and_then(|item| {
                        item.handles
                            .iter()
                            .find(|h| h.at.distance(at) <= reach * 1.6)
                            .map(|h| (id.clone(), h.id.clone(), h.at))
                    }),
                    _ => None,
                };
                if let Some((id, handle, at)) = handle {
                    editor.drag = Some(Drag::Handle { id, handle, at });
                } else if let Some((id, line)) = hit {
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
        if !editor.trace.is_empty() {
            editor.trace_to = editor.grid().snapped(editor.grid_at(event.position));
            cx.notify();
        }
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
            Drag::Draw { from, .. } => {
                editor.drag = Some(Drag::Draw {
                    from,
                    to: grid.snapped(at),
                });
            }
            Drag::Handle {
                id,
                handle,
                at: was,
            } => {
                let to = grid.snapped(at);
                if to == was {
                    return;
                }
                let gesture = Gesture::Reshape {
                    id: id.clone(),
                    handle: handle.clone(),
                    to,
                };
                if editor.session.gesture(&gesture).is_some() {
                    editor.drag = Some(Drag::Handle { id, handle, at: to });
                    self.changed(window, cx);
                }
                return;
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
        if let Drag::Connect { from, port, .. } = drag.clone() {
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
        if let Drag::Draw { from, to } = drag
            && let Some(editor) = self.editor_mut()
        {
            let tool = editor.tool.clone();
            // a click without a drag places the tool's thing where it was clicked
            let gesture = if from == to {
                Gesture::Place { tool, at: from }
            } else {
                Gesture::Draw {
                    tool,
                    points: vec![from, to],
                }
            };
            if let Some(made) = editor.session.gesture(&gesture) {
                editor.selection = made;
                // the switch's own tools stay (wire after wire); a palette part goes back to Select
                let stays = editor.session.studio().is_some_and(|s| {
                    s.tools(editor.studio_tab)
                        .iter()
                        .any(|t| t.id == editor.tool)
                });
                if !stays {
                    editor.tool = "select".into();
                }
                self.changed(window, cx);
            }
        }
        // a drag of the selection or of a handle has ended: a studio whose items take hold of what
        // they are dropped on (a circuit's wires on pins) settles them
        if matches!(drag, Drag::Move { .. } | Drag::Handle { .. }) {
            self.run_command("settle", window, cx);
        }
        if let Some(editor) = self.editor_mut() {
            editor.fields_for.clear();
        }
        cx.notify();
    }

    /// The points clicked with a point-by-point tool become its shape.
    pub(crate) fn finish_trace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let points = std::mem::take(&mut editor.trace);
        if points.len() < 2 {
            return;
        }
        let gesture = Gesture::Draw {
            tool: editor.tool.clone(),
            points,
        };
        if let Some(made) = editor.session.gesture(&gesture) {
            editor.selection = made;
            // the switch's own tools stay (wire after wire); a palette part goes back to Select
            let stays = editor.session.studio().is_some_and(|s| {
                s.tools(editor.studio_tab)
                    .iter()
                    .any(|t| t.id == editor.tool)
            });
            if !stays {
                editor.tool = "select".into();
            }
            self.changed(window, cx);
        }
        cx.notify();
    }

    /// A key over the drawing that isn't a tool's: Return or Space places the chosen part at the
    /// middle of the view, an arrow nudges the selection a step, a command's key runs it.
    fn canvas_plain_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(editor) = self.editor_mut() else {
            return false;
        };
        let keys = &event.keystroke;
        if keys.modifiers.control || keys.modifiers.platform || keys.modifiers.alt {
            return false;
        }
        if !editor.trace.is_empty() && keys.key == "enter" {
            self.finish_trace(window, cx);
            return true;
        }
        let grid = editor.grid();
        let gesture = match keys.key.as_str() {
            "enter" | "space" if editor.tool != "select" => {
                let centre = (
                    f32::from(editor.pane.size.width) / 2.,
                    f32::from(editor.pane.size.height) / 2.,
                );
                Some(Gesture::Place {
                    tool: editor.tool.clone(),
                    at: grid.snapped(editor.view.to_grid(&grid, centre)),
                })
            }
            "left" | "right" | "up" | "down" if !editor.selection.is_empty() => {
                let (dx, dy) = match keys.key.as_str() {
                    "left" => (-grid.snap, 0.),
                    "right" => (grid.snap, 0.),
                    "up" => (0., -grid.snap),
                    _ => (0., grid.snap),
                };
                Some(Gesture::Move {
                    ids: editor.selection.clone(),
                    dx,
                    dy,
                })
            }
            _ => None,
        };
        if let Some(gesture) = gesture {
            let placing = matches!(gesture, Gesture::Place { .. });
            if let Some(ids) = editor.session.gesture(&gesture) {
                editor.selection = ids;
                if placing {
                    editor.tool = "select".into();
                }
                self.changed(window, cx);
            }
            return true;
        }
        if editor.selection.is_empty() {
            return false;
        }
        let pressed = if keys.modifiers.shift {
            keys.key.to_uppercase()
        } else {
            keys.key.clone()
        };
        let Some(studio) = editor.session.studio() else {
            return false;
        };
        let command = editor.session.drawing().and_then(|drawing| {
            studio
                .commands(drawing, &editor.selection)
                .into_iter()
                .find(|c| c.key == Some(pressed.as_str()))
        });
        let Some(command) = command else {
            return false;
        };
        self.run_command(&command.id, window, cx);
        true
    }

    /// Runs one of the studio's commands on the selection (the inspector's buttons, and their keys).
    pub(crate) fn run_command(
        &mut self,
        command: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let selection = editor.selection.clone();
        if let Some(ids) = editor.session.run(&selection, command) {
            editor.selection = ids;
            editor.fields_for.clear();
            self.changed(window, cx);
        }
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

    /// A tool's key (W for a wire) and the drawing's own, answered while it has the keyboard (not
    /// one of the controls over it).
    pub(crate) fn canvas_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let overrides = self.prefs.shortcuts.clone();
        let Some(editor) = self.editor_mut() else {
            return;
        };
        if !editor.canvas_focus.is_focused(window) || !editor.session.can_draw() {
            return;
        }
        if self.canvas_plain_key(event, window, cx) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let Some(editor) = self.editor_mut() else {
            return;
        };
        if event.is_held {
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
