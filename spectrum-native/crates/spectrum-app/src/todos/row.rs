//! One to-do's row (tick box, colour dot, text or the fields editing it, note, link tag, ··· menu), a mark from the
//! source, and the label that follows the pointer while a row is dragged.

use super::view::small;
use super::{DraggedTodo, SourceTodo, TodosPanel};
use gpui_kit::base::ElementExt as _;
use gpui_kit::{
    AnyElement, App, Context, DragMoveEvent, Hsla, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled,
    Window, div, prelude::*, px, transparent_black,
};
use spectrum_core::todos::{Todo, TodoLink, group_of, ordered_groups};
use spectrum_i18n::research::Key as K;
use spectrum_theme::{SidebarTab, SpectrumTheme, editor_font_family};
use spectrum_ui::input::{Input, Textarea};
use spectrum_ui::menu::{MenuButton, MenuItem};
use spectrum_ui::{SpectrumIcon, dot, icon, more_dots, tip, tr, tr_fill};

/// What a row's menu item does to the panel, given the to-do's id.
type RowAct = dyn Fn(&mut TodosPanel, &str, &mut Window, &mut Context<TodosPanel>);

/// The label that follows the pointer while a to-do is dragged.
pub(crate) struct DragGhost(pub(crate) SharedString);

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>();
        div()
            .max_w(px(220.))
            .truncate()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(8.))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.border)
            .shadow_md()
            .text_size(px(12.))
            .text_color(theme.text)
            .child(self.0.clone())
    }
}

/// A mono place tag (Blueprint 8's `main.tex:92`).
fn tag(text: String, theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .flex_none()
        .max_w_full()
        .truncate()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .font_family(editor_font_family())
        .text_size(px(9.5))
        .text_color(theme.text_secondary)
        .child(text)
}

impl TodosPanel {
    fn tick(
        todo: &Todo,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tint = theme.sidebar_tab(SidebarTab::Todos);
        let id = todo.id.clone();
        let label = tr_fill(
            cx,
            if todo.done {
                K::TodoMarkNotDone
            } else {
                K::TodoMarkDone
            },
            &[("text", &todo.text)],
        );
        div()
            .id(SharedString::from(format!("todo-tick-{id}")))
            .flex_none()
            .mt(px(2.))
            .size(px(14.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .border_1()
            .border_color(if todo.done {
                tint.fg
            } else {
                theme.border_strong
            })
            .when(todo.done, |d| d.bg(tint.active))
            .cursor_pointer()
            .role(gpui_kit::Role::CheckBox)
            .aria_toggled(todo.done.into())
            .aria_label(label.clone())
            .tooltip(tip(label))
            .when(todo.done, |d| {
                d.child(icon(SpectrumIcon::Check, 10., tint.fg))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_done(&id, cx)))
    }

    fn row_menu(
        &self,
        todo: &Todo,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let groups = self.store.read(cx).groups().clone();
        let current = group_of(todo, &groups).to_owned();
        let kind = self.list_of(&current, todo.done, "", cx);
        let place = kind.iter().position(|t| t.id == todo.id).unwrap_or(0);
        let last = kind.len().saturating_sub(1);
        let ordered: Vec<(String, String)> = ordered_groups(&groups)
            .into_iter()
            .map(|(i, g)| (i.clone(), g.name.clone()))
            .collect();
        let has_note = todo.note.is_some();
        let me = cx.entity().downgrade();
        let id = todo.id.clone();
        let act = |f: Box<RowAct>| {
            let (me, id) = (me.clone(), id.clone());
            move |window: &mut Window, cx: &mut App| {
                let _ = me.update(cx, |this, cx| f(this, &id, window, cx));
            }
        };
        let mut menu = MenuButton::new(
            SharedString::from(format!("todo-menu-{id}")),
            more_dots(theme.text_tertiary),
        )
        .label(tr(cx, K::TodoActions))
        .item(
            MenuItem::new(tr(cx, K::TodoEdit))
                .on_click(act(Box::new(|t, id, w, cx| t.begin_edit(id, false, w, cx)))),
        );
        if !has_note {
            menu = menu.item(MenuItem::new(tr(cx, K::TodoAddNote)).on_click(act(Box::new(
                |t, id, w, cx| {
                    t.begin_edit(id, true, w, cx);
                },
            ))));
        }
        let cur = current.clone();
        let cur2 = current.clone();
        menu = menu
            .item(
                MenuItem::new(tr(cx, K::TodoSendToAgent)).on_click(act(Box::new(
                    |_, id, _, cx| {
                        cx.emit(super::TodosEvent::SendToAgent(id.to_owned()));
                    },
                ))),
            )
            .separator()
            .item(
                MenuItem::new(tr(cx, K::TodoMoveUp))
                    .disabled(place == 0)
                    .on_click(act(Box::new(move |t, id, w, cx| {
                        t.move_to(id, &cur, Some(place.saturating_sub(1)), w, cx);
                    }))),
            )
            .item(
                MenuItem::new(tr(cx, K::TodoMoveDown))
                    .disabled(place >= last)
                    .on_click(act(Box::new(move |t, id, w, cx| {
                        t.move_to(id, &cur2, Some(place + 1), w, cx);
                    }))),
            );
        if !ordered.is_empty() {
            menu = menu.separator().heading(tr(cx, K::TodoMoveTo));
            for (gid, name) in std::iter::once((String::new(), tr(cx, K::TodoNoGroup).to_owned()))
                .chain(ordered.clone())
            {
                let on = gid == current;
                menu = menu.item(MenuItem::new(name).checked(on).on_click(act(Box::new(
                    move |t, id, w, cx| {
                        if !on {
                            t.move_to(id, &gid, None, w, cx);
                        }
                    },
                ))));
            }
        }
        menu.separator().item(
            MenuItem::new(tr(cx, K::TodoDelete))
                .destructive()
                .on_click(act(Box::new(|t, id, w, cx| {
                    t.delete(&[id.to_owned()], w, cx);
                }))),
        )
    }

    /// One of your own to-dos.
    #[allow(clippy::too_many_lines, reason = "one row's parts in order")]
    pub(super) fn row(
        &self,
        todo: &Todo,
        hue: Option<usize>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = todo.id.clone();
        let editing = self.editing.as_ref().filter(|e| e.id == id);
        let colour: Hsla = theme.todo_hue(hue.unwrap_or(0));
        let hover = theme.bg_hover;
        let line_hint = self
            .drop_hint
            .as_ref()
            .filter(|(over, _)| *over == id && cx.has_active_drag())
            .map(|(_, after)| *after);
        let link = todo
            .link
            .clone()
            .filter(|l| !matches!(l, TodoLink::Other(_)));
        let label = self.link_label(todo, cx);
        let mut body = div().flex_1().min_w_0().flex().flex_col().gap(px(3.));
        if let Some(edit) = editing {
            body = body.child(
                div()
                    .h(px(26.))
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.accent)
                    .bg(theme.bg_panel)
                    .text_size(px(12.))
                    .child(Input::new(&edit.text).appearance(false)),
            );
            if let Some(note) = &edit.note {
                body = body.child(
                    div()
                        .px(px(4.))
                        .py(px(2.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.bg_panel)
                        .text_size(px(11.5))
                        .child(Textarea::new(note).appearance(false)),
                );
            }
        } else {
            let edit_id = id.clone();
            body = body.child(
                div()
                    .id(SharedString::from(format!("todo-text-{id}")))
                    .text_size(px(12.))
                    .text_color(if todo.done {
                        theme.text_tertiary
                    } else {
                        theme.text
                    })
                    .when(todo.done, Styled::line_through)
                    .child(todo.text.clone())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                            if e.click_count == 2 {
                                this.begin_edit(&edit_id, false, window, cx);
                            }
                        }),
                    ),
            );
            if let Some(note) = &todo.note {
                let full = self.opened.contains(&id);
                let (toggle, edit_note) = (id.clone(), id.clone());
                body = body.child(
                    div()
                        .id(SharedString::from(format!("todo-note-{id}")))
                        .pl(px(6.))
                        .border_l_2()
                        .border_color(theme.border)
                        .text_size(px(11.))
                        .text_color(theme.text_secondary)
                        .cursor_pointer()
                        .when(!full, |d| d.line_clamp(2).text_ellipsis())
                        .tooltip(tip(tr(
                            cx,
                            if full {
                                K::TodoShowLess
                            } else {
                                K::TodoShowWholeNote
                            },
                        )))
                        .child(note.clone())
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                                if e.click_count == 2 {
                                    this.begin_edit(&edit_note, true, window, cx);
                                } else if !this.opened.remove(&toggle) {
                                    this.opened.insert(toggle.clone());
                                }
                                cx.notify();
                            }),
                        ),
                );
            }
        }
        if let (Some(link), Some(label)) = (link.clone(), label) {
            let open_id = id.clone();
            body = body.child(
                div()
                    .id(SharedString::from(format!("todo-link-{id}")))
                    .flex()
                    .min_w_0()
                    .cursor_pointer()
                    .child(tag(label, theme))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_link(Some(open_id.clone()), link.clone(), cx);
                    })),
            );
        }
        let ghost = SharedString::from(todo.text.clone());
        let hint_id = id.clone();
        let accent = theme.accent;
        let selected = self.selection.as_deref() == Some(id.as_str());
        let bounds = self.row_bounds.clone();
        let row_id = id.clone();
        let click_id = id.clone();
        div()
            .id(SharedString::from(format!("todo-{id}")))
            .group(SharedString::from(format!("todo-row-{id}")))
            .relative()
            .flex()
            .items_start()
            .gap(px(6.))
            .px(px(4.))
            .py(px(4.))
            .rounded(px(8.))
            .border_1()
            .border_color(if selected {
                accent
            } else {
                transparent_black()
            })
            .when(selected, |d| d.bg(theme.bg_selected))
            .hover(move |s| s.bg(hover))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.click_row(&click_id, window, cx);
                }),
            )
            .on_prepaint(move |bounds_px, _, _| {
                bounds.borrow_mut().insert(row_id.clone(), bounds_px);
            })
            .child(Self::tick(todo, theme, cx))
            .child(div().flex_none().mt(px(5.)).child(dot(colour, 7.)))
            .child(body)
            .when(editing.is_none(), |d| {
                d.child(
                    div()
                        .flex_none()
                        // shown on the row the keys or the pointer are on
                        .when(!selected, Styled::invisible)
                        .group_hover(SharedString::from(format!("todo-row-{id}")), |s| {
                            s.visible()
                        })
                        .child(self.row_menu(todo, theme, cx)),
                )
            })
            .when_some(line_hint, |d, after| {
                d.child(
                    div()
                        .absolute()
                        .left(px(4.))
                        .right(px(4.))
                        .h(px(2.))
                        .rounded_full()
                        .bg(accent)
                        .when(after, |d| d.bottom(px(-1.)))
                        .when(!after, |d| d.top(px(-1.))),
                )
            })
            .when(editing.is_none(), |d| {
                d.on_drag(DraggedTodo { id: id.clone() }, move |_, _, _, cx| {
                    cx.new(|_| DragGhost(ghost.clone()))
                })
            })
            .on_drag_move(
                cx.listener(move |this, e: &DragMoveEvent<DraggedTodo>, _, cx| {
                    if !e.bounds.contains(&e.event.position) {
                        return;
                    }
                    let after = e.event.position.y > e.bounds.center().y;
                    let hint = Some((hint_id.clone(), after));
                    if this.drop_hint != hint {
                        this.drop_hint = hint;
                        cx.notify();
                    }
                }),
            )
            .into_any_element()
    }

    /// A mark found in a file: goes to its line; done once the mark is taken out.
    pub(super) fn source_row(
        ix: usize,
        todo: &SourceTodo,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hover = theme.bg_hover;
        let file = todo.file.to_string_lossy().replace('\\', "/");
        let name = file.rsplit('/').next().unwrap_or(&file).to_owned();
        let what = if todo.kind.chars().all(|c| c.is_ascii_uppercase()) {
            todo.kind.to_owned()
        } else {
            format!("\\{}", todo.kind)
        };
        let link = TodoLink::Line(spectrum_core::todos::LineLink {
            file: file.clone(),
            line: todo.line,
            ..Default::default()
        });
        div()
            .id(("todo-source", ix))
            .flex()
            .items_start()
            .gap(px(6.))
            .px(px(4.))
            .py(px(4.))
            .rounded(px(8.))
            .hover(move |s| s.bg(hover))
            .cursor_pointer()
            .tooltip(tip(tr_fill(
                cx,
                K::TodoSourceTip,
                &[("what", &what), ("file", &file), ("line", &todo.line)],
            )))
            .child(
                div()
                    .flex_none()
                    .mt(px(5.))
                    .size(px(7.))
                    .rounded(px(2.))
                    .border_1()
                    .border_color(theme.sidebar_tab(SidebarTab::Todos).fg),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(small(todo.text.clone(), theme.text).text_size(px(12.)))
                    .child(
                        div()
                            .flex()
                            .min_w_0()
                            .child(tag(format!("{name}:{}", todo.line), theme)),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.open_link(None, link.clone(), cx)))
            .into_any_element()
    }
}
