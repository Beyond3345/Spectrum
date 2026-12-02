//! The sidebar's To-dos tab (2.8.1's `TodosList.tsx`, drawn in Blueprint 8's language): an add box with + and
//! the group new ones go in, a search, Open / Done / All with counts, then your own to-dos (tick, edit in place,
//! a note, move, delete, the line, page or reference each links to): those in no group first, then each group
//! under its folding title with its own menu; starter groups and New group; then the marks found in the files.
//! The model is [`TodoStore`]; the workspace opens links and keeps the editor's highlights.

mod nav;
mod row;
mod store;
#[cfg(test)]
mod tests;
mod view;

pub(crate) use row::DragGhost;
pub use store::{ScanFiles, SourceTodo, StoreEvent, TodoStore};

use gpui_kit::{
    AppContext, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels,
    ScrollHandle, Subscription, Window,
};
use spectrum_core::todos::{
    self as core, Placement, Show, Todo, TodoGroup, TodoLink, group_of, move_group, new_group,
    place_at, sort_todos,
};
use spectrum_i18n::research::Key as K;
use spectrum_ui::input::{InputEvent, InputState, TextareaState};
use spectrum_ui::{show_undo, tr, tr_fill};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

pub enum TodosEvent {
    /// Open what a to-do links to (`id`: the to-do, for its live highlight; none for a source mark).
    Open { id: Option<String>, link: TodoLink },
    /// The row menu's Send to agent (TD14).
    SendToAgent(String),
}

/// A to-do being edited in place: its text, and its note when it has one or one was asked for.
struct Editing {
    id: String,
    text: Entity<InputState>,
    note: Option<Entity<TextareaState>>,
}

/// A group's name being typed: `id` empty for a new group.
struct Naming {
    id: String,
    input: Entity<InputState>,
}

/// A to-do being dragged.
#[derive(Clone)]
pub(crate) struct DraggedTodo {
    pub id: String,
}

/// What folds besides the groups: the marks found in the files (an id never has a colon).
const SOURCE: &str = ":source";

pub struct TodosPanel {
    focus_handle: FocusHandle,
    store: Entity<TodoStore>,
    add_input: Entity<InputState>,
    search: Entity<InputState>,
    show: Show,
    /// The group new to-dos go in (`""` none).
    add_to: String,
    folded: HashSet<String>,
    editing: Option<Editing>,
    /// Notes shown in full.
    opened: HashSet<String>,
    naming: Option<Naming>,
    /// While dragging: the row under the pointer and whether the to-do lands after it.
    drop_hint: Option<(String, bool)>,
    /// The row the keyboard's cursor is on; the list's focus ring follows it.
    selection: Option<String>,
    /// The list's scroll, to bring the cursor's row into view.
    list_scroll: ScrollHandle,
    /// Each row's bounds from its last paint, by to-do id.
    row_bounds: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    placement: Placement,
    /// The add field's placeholder as last set (it names the group chosen).
    add_placeholder: String,
    /// The main file, which page links name as "Page 3".
    main_file: Option<String>,
    subscriptions: Vec<Subscription>,
}

impl EventEmitter<TodosEvent> for TodosPanel {}

impl Focusable for TodosPanel {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TodosPanel {
    pub fn new(store: Entity<TodoStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let add_placeholder = tr(cx, K::TodoAddPlaceholder);
        let add_input = cx.new(|cx| InputState::new(window, cx).placeholder(add_placeholder));
        let search_placeholder = tr(cx, K::TodoSearchPlaceholder);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(search_placeholder));
        let subscriptions = vec![
            cx.observe(&store, |_, _, cx| cx.notify()),
            cx.subscribe_in(&add_input, window, |this, _, e: &InputEvent, window, cx| {
                if matches!(e, InputEvent::PressEnter { .. }) {
                    this.submit(window, cx);
                }
            }),
            cx.subscribe(&search, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            focus_handle: cx.focus_handle(),
            store,
            add_input,
            search,
            show: Show::Open,
            add_to: String::new(),
            folded: HashSet::new(),
            editing: None,
            opened: HashSet::new(),
            naming: None,
            drop_hint: None,
            selection: None,
            list_scroll: ScrollHandle::new(),
            row_bounds: Rc::default(),
            placement: Placement::Added,
            add_placeholder: add_placeholder.into(),
            main_file: None,
            subscriptions,
        }
    }

    pub fn store(&self) -> &Entity<TodoStore> {
        &self.store
    }

    pub fn set_placement(&mut self, placement: Placement) {
        self.placement = placement;
    }

    pub fn set_main_file(&mut self, main: Option<String>) {
        self.main_file = main;
    }

    pub fn show(&self) -> Show {
        self.show
    }

    pub fn set_show(&mut self, show: Show, cx: &mut Context<Self>) {
        self.show = show;
        cx.notify();
    }

    /// Types into the search (tests and the palette).
    pub fn set_search(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        cx.notify();
    }

    fn needle(&self, cx: &gpui_kit::App) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }

    /// Adds what the box holds to the group chosen.
    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.add_input.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.add_input
            .update(cx, |i, cx| i.set_value("", window, cx));
        if self.show == Show::Done {
            self.show = Show::Open;
        }
        self.folded.remove(&self.add_to);
        let group = Some(self.add_to.clone()).filter(|g| !g.is_empty());
        let placement = self.placement;
        self.store
            .update(cx, |s, cx| s.add(&text, None, group, placement, cx));
        cx.notify();
    }

    /// A to-do by id.
    fn todo(&self, id: &str, cx: &gpui_kit::App) -> Option<Todo> {
        self.store
            .read(cx)
            .mine()
            .iter()
            .find(|t| t.id == id)
            .cloned()
    }

    fn save(&self, todo: Todo, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| s.save(todo, cx));
    }

    pub fn toggle_done(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(mut todo) = self.todo(id, cx) {
            todo.done = !todo.done;
            self.save(todo.touched(), cx);
        }
    }

    /// Deletes to-dos (one, or every done one shown), with Undo.
    pub fn delete(&mut self, ids: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let gone = self.store.update(cx, |s, cx| s.remove(ids, cx));
        if gone.is_empty() {
            return;
        }
        let message = if gone.len() == 1 {
            tr(cx, K::TodoDeletedOne).to_owned()
        } else {
            tr_fill(cx, K::TodoDeletedMany, &[("n", &gone.len())])
        };
        let store = self.store.downgrade();
        show_undo(window, cx, message, move |_, cx| {
            let _ = store.update(cx, |s, cx| {
                for todo in &gone {
                    s.save(todo.clone(), cx);
                }
            });
        });
    }

    /// The to-dos of one kind (open or done) in a list, in order, without `except`.
    fn list_of(&self, group: &str, done: bool, except: &str, cx: &gpui_kit::App) -> Vec<Todo> {
        let store = self.store.read(cx);
        let mut list: Vec<Todo> = store
            .mine()
            .iter()
            .filter(|t| group_of(t, store.groups()) == group && t.done == done && t.id != except)
            .cloned()
            .collect();
        sort_todos(&mut list);
        list
    }

    /// Puts a to-do in a group (or none, `""`) at a place among its kind there (default the end); only its own
    /// order changes unless its neighbours are too close. Says where it went, with Undo.
    pub fn move_to(
        &mut self,
        id: &str,
        group: &str,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(todo) = self.todo(id, cx) else {
            return;
        };
        let list = self.list_of(group, todo.done, id, cx);
        let at = index.unwrap_or(list.len()).min(list.len());
        let orders = place_at(&list, at, id, core::now_ms());
        let groups = self.store.read(cx).groups().clone();
        for t in &list {
            if let Some(order) = orders.get(&t.id) {
                let mut moved = t.clone();
                moved.order = Some(*order);
                self.save(moved.touched(), cx);
            }
        }
        let current = group_of(&todo, &groups).to_owned();
        let mut moved = todo.clone();
        moved.group = Some(group.to_owned()).filter(|g| !g.is_empty());
        moved.order = orders.get(id).copied().or(moved.order);
        let name = groups.get(group).map(|g| g.name.as_str());
        let args: [(&str, &dyn std::fmt::Display); 4] = [
            ("text", &todo.text),
            ("place", &(at + 1)),
            ("count", &(list.len() + 1)),
            ("group", &name.unwrap_or_default()),
        ];
        let said = match (group == current, name.filter(|_| !group.is_empty())) {
            (true, None) => tr_fill(cx, K::TodoMovedPlace, &args),
            (true, Some(_)) => tr_fill(cx, K::TodoMovedPlaceIn, &args),
            (false, None) => tr_fill(cx, K::TodoMovedToNoGroup, &args),
            (false, Some(_)) => tr_fill(cx, K::TodoMovedTo, &args),
        };
        self.save(moved.touched(), cx);
        let store = self.store.downgrade();
        show_undo(window, cx, said, move |_, cx| {
            let _ = store.update(cx, |s, cx| s.save(todo.clone(), cx));
        });
    }

    /// Opens what a to-do links to.
    pub fn open_link(&mut self, id: Option<String>, link: TodoLink, cx: &mut Context<Self>) {
        cx.emit(TodosEvent::Open { id, link });
    }

    pub fn begin_edit(
        &mut self,
        id: &str,
        note: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(todo) = self.todo(id, cx) else {
            return;
        };
        let text = cx.new(|cx| InputState::new(window, cx).default_value(todo.text.clone()));
        let note = (note || todo.note.is_some()).then(|| {
            cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(2, 8)
                    .placeholder(tr(cx, K::TodoNotePlaceholder))
                    .default_value(todo.note.clone().unwrap_or_default())
            })
        });
        let focus_note = note.is_some() && todo.note.is_none();
        let mut subs = vec![cx.subscribe_in(
            &text,
            window,
            |this, _, e: &InputEvent, window, cx| match e {
                InputEvent::PressEnter { .. } => this.finish_edit(true, window, cx),
                InputEvent::Blur => Self::blurred(window, cx),
                _ => {}
            },
        )];
        if let Some(note) = &note {
            subs.push(cx.subscribe_in(
                note,
                window,
                |this, _, e: &InputEvent, window, cx| match e {
                    InputEvent::PressEnter {
                        secondary: true, ..
                    } => this.finish_edit(true, window, cx),
                    InputEvent::Blur => Self::blurred(window, cx),
                    _ => {}
                },
            ));
        }
        if let (true, Some(note)) = (focus_note, &note) {
            note.update(cx, |n, cx| n.focus(window, cx));
        } else {
            text.update(cx, |t, cx| t.focus(window, cx));
        }
        self.subscriptions.extend(subs);
        self.editing = Some(Editing {
            id: id.to_owned(),
            text,
            note,
        });
        cx.notify();
    }

    /// Clicking away saves, once neither field has the focus.
    fn blurred(window: &mut Window, cx: &mut Context<Self>) {
        cx.defer_in(window, |this, window, cx| {
            let Some(edit) = &this.editing else {
                return;
            };
            let focused = edit.text.read(cx).focus_handle(cx).is_focused(window)
                || edit
                    .note
                    .as_ref()
                    .is_some_and(|n| n.read(cx).focus_handle(cx).is_focused(window));
            if !focused {
                this.finish_edit(true, window, cx);
            }
        });
    }

    /// Ends an edit: `keep` saves what changed (a to-do emptied keeps its text); Escape puts both back.
    pub fn finish_edit(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.editing.take() else {
            return;
        };
        if let Some(todo) = self.todo(&edit.id, cx).filter(|_| keep) {
            let typed = edit.text.read(cx).value();
            let text = typed.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut next = todo.clone();
            if !text.is_empty() {
                next.text = text;
            }
            if let Some(note) = &edit.note {
                next = core::with_note(next, &note.read(cx).value());
            }
            if next.text != todo.text || next.note != todo.note {
                self.save(next.touched(), cx);
            }
        }
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub fn begin_naming(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = self
            .store
            .read(cx)
            .groups()
            .get(id)
            .map(|g| g.name.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr(cx, K::TodoGroupNamePlaceholder))
                .default_value(name)
        });
        input.update(cx, |i, cx| i.focus(window, cx));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this, _, e: &InputEvent, window, cx| match e {
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    this.finish_naming(true, window, cx);
                }
                _ => {}
            },
        );
        self.subscriptions.push(sub);
        self.naming = Some(Naming {
            id: id.to_owned(),
            input,
        });
        cx.notify();
    }

    /// A group made from the name typed, or the one being renamed renamed; a name another group has is refused
    /// (the field stays open to change it).
    pub fn finish_naming(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.naming.as_ref() else {
            return;
        };
        let name = core::group_name(&naming.input.read(cx).value());
        let id = naming.id.clone();
        if keep && !name.is_empty() && !self.name_group(&name, &id, window, cx) {
            return;
        }
        self.naming = None;
        cx.notify();
    }

    /// Makes or renames a group; false when another group has the name.
    pub fn name_group(
        &mut self,
        name: &str,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (groups, mine) = {
            let s = self.store.read(cx);
            (s.groups().clone(), s.mine().to_vec())
        };
        let name = core::group_name(name);
        if name.is_empty() || groups.get(id).is_some_and(|g| g.name == name) {
            return true;
        }
        if let Some(other) = core::group_named(&groups, &name).filter(|o| o != id) {
            let notice = spectrum_core::UserNotice::new(
                tr_fill(cx, K::TodoGroupExists, &[("name", &groups[&other].name)]),
                tr(cx, K::TodoChooseAnotherName),
            );
            spectrum_ui::show_notice(window, cx, &notice, spectrum_ui::Tone::Error);
            return false;
        }
        let change = if let Some(g) = groups.get(id) {
            (id.to_owned(), TodoGroup { name, ..g.clone() })
        } else {
            let Ok(new_id) = core::new_id() else {
                return false;
            };
            let taken = core::loose_hues(&mine, &groups);
            (new_id, new_group(&groups, &name, &taken))
        };
        self.store.update(cx, |s, cx| {
            s.change_groups(BTreeMap::from([(change.0, Some(change.1))]), cx);
        });
        true
    }

    pub fn move_group(&mut self, id: &str, by: isize, cx: &mut Context<Self>) {
        let changes = move_group(self.store.read(cx).groups(), id, by);
        if !changes.is_empty() {
            self.store.update(cx, |s, cx| s.change_groups(changes, cx));
        }
    }

    pub fn colour_group(&mut self, id: &str, hue: usize, cx: &mut Context<Self>) {
        let Some(g) = self.store.read(cx).groups().get(id).cloned() else {
            return;
        };
        let g = TodoGroup {
            hue: u32::try_from(hue).ok(),
            ..g
        };
        self.store.update(cx, |s, cx| {
            s.change_groups(BTreeMap::from([(id.to_owned(), Some(g))]), cx);
        });
    }

    /// Deletes a group, with Undo; its to-dos keep its id, so they show in no group until it comes back.
    pub fn delete_group(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(old) = self.store.read(cx).groups().get(id).cloned() else {
            return;
        };
        self.store.update(cx, |s, cx| {
            s.change_groups(BTreeMap::from([(id.to_owned(), None)]), cx);
        });
        if self.add_to == id {
            self.add_to.clear();
        }
        let store = self.store.downgrade();
        let id = id.to_owned();
        let message = tr_fill(cx, K::TodoGroupDeleted, &[("name", &old.name)]);
        show_undo(window, cx, message, move |_, cx| {
            let _ = store.update(cx, |s, cx| {
                s.change_groups(BTreeMap::from([(id.clone(), Some(old.clone()))]), cx);
            });
        });
    }

    /// A drop on a zone (`""` the top, else a group): before or after the row the pointer was over, or at the
    /// end of the group.
    fn dropped(
        &mut self,
        dragged: &DraggedTodo,
        zone: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hint = self.drop_hint.take();
        let Some(todo) = self.todo(&dragged.id, cx) else {
            return;
        };
        let groups = self.store.read(cx).groups().clone();
        let current = group_of(&todo, &groups).to_owned();
        let to = if zone == current {
            current.clone()
        } else {
            match core::drop_group(Some(zone), &current, &groups) {
                Some(to) => to,
                None => return,
            }
        };
        let list = self.list_of(&to, todo.done, &todo.id, cx);
        let ids: Vec<&str> = list.iter().map(|t| t.id.as_str()).collect();
        let (over, after) = hint.map_or((None, false), |(o, a)| (Some(o), a));
        let over_kind = over.as_deref().and_then(|o| self.todo(o, cx));
        let index = match over_kind {
            // over a row of the other kind: the end of its own kind, or the start
            Some(t) if t.done != todo.done => {
                if todo.done {
                    0
                } else {
                    ids.len()
                }
            }
            _ => core::drop_index(&ids, over.as_deref(), after),
        };
        if to == current {
            if over.as_deref() == Some(todo.id.as_str()) {
                return;
            }
            let was = self
                .list_of(&current, todo.done, "", cx)
                .iter()
                .position(|t| t.id == todo.id);
            if was == Some(index) {
                return;
            }
        }
        self.move_to(&todo.id, &to, Some(index), window, cx);
    }

    /// Escape: ends a drag (it lands nowhere), an edit (put back) or a group's name.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if cx.has_active_drag() {
            self.drop_hint = None;
            cx.stop_active_drag(window);
            cx.notify();
            return true;
        }
        if self.editing.is_some() {
            self.finish_edit(false, window, cx);
            return true;
        }
        if self.naming.is_some() {
            self.finish_naming(false, window, cx);
            return true;
        }
        if self.selection.is_some() {
            self.selection = None;
            cx.notify();
            return true;
        }
        false
    }
}
