//! The To-dos tab without a mouse: a cursor over the rows shown, moved by the arrow keys, and
//! the keys that act on the row under it. 2.8.1's list is native controls (Tab, Space and Enter
//! on each row); 3.0.0's is one focusable list, so the tab adds a row cursor and the keys
//! below.
//!
//! | Key | Does |
//! | --- | --- |
//! | ↑ / ↓ | Moves the cursor over the visible rows (it stops at the ends) |
//! | Home / End | The first and last row |
//! | Space / Enter | Ticks or unticks the row |
//! | Alt+↑ / Alt+↓ | Moves the row up or down among its group's rows of its kind |
//! | Alt+← / Alt+→ | Jumps to the first row of the previous or next group |
//! | E | Edits the row's text |
//! | N | Writes its note, or edits the one it has |
//! | O | Opens the place it is linked to |
//! | Backspace / Delete | Deletes the row, with Undo |
//! | Escape | Drops the cursor |

use super::TodosPanel;
use gpui_kit::{App, Context, KeyDownEvent, Keystroke, Modifiers, Window};
use spectrum_core::todos::{Groups, Show, Todo, TodoLink, group_of, ordered_groups, sort_todos};
use std::collections::HashSet;

/// A row the cursor can rest on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RowRef {
    pub id: String,
    /// `""` for the rows in no group.
    pub group: String,
    /// Open or done: a move up or down stays with its kind, as the row menu does.
    pub done: bool,
}

/// The rows a keyboard moves over, in the order the tab draws them: the ungrouped ones, then each
/// group in its order (a folded group's rows are not drawn, so not stepped onto). `shown` is the
/// list after the Open / Done / All filter and the search, sorted as `items` draws it.
pub(super) fn rows_of(shown: &[Todo], groups: &Groups, folded: &HashSet<String>) -> Vec<RowRef> {
    let mut rows: Vec<RowRef> = Vec::new();
    for todo in shown {
        if group_of(todo, groups).is_empty() {
            rows.push(RowRef {
                id: todo.id.clone(),
                group: String::new(),
                done: todo.done,
            });
        }
    }
    for (id, _) in ordered_groups(groups) {
        if folded.contains(id) {
            continue;
        }
        for todo in shown.iter().filter(|t| group_of(t, groups) == id) {
            rows.push(RowRef {
                id: todo.id.clone(),
                group: id.clone(),
                done: todo.done,
            });
        }
    }
    rows
}

/// A key pressed on the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TodoKey {
    Up,
    Down,
    Home,
    End,
    Toggle,
    Delete,
    Edit,
    Note,
    OpenLink,
    /// Alt+↑ (-1) or Alt+↓ (1).
    Reorder(i8),
    /// Alt+← (-1) or Alt+→ (1), group by group.
    Group(i8),
}

impl TodoKey {
    pub(super) fn from_keystroke(keystroke: &Keystroke) -> Option<Self> {
        let alt = keystroke.modifiers
            == Modifiers {
                alt: true,
                ..Modifiers::default()
            };
        let plain = !keystroke.modifiers.modified();
        match keystroke.key.as_str() {
            "up" if alt => Some(Self::Reorder(-1)),
            "down" if alt => Some(Self::Reorder(1)),
            "left" if alt => Some(Self::Group(-1)),
            "right" if alt => Some(Self::Group(1)),
            "up" if plain => Some(Self::Up),
            "down" if plain => Some(Self::Down),
            "home" if plain => Some(Self::Home),
            "end" if plain => Some(Self::End),
            "space" | "enter" if plain => Some(Self::Toggle),
            "backspace" | "delete" if plain => Some(Self::Delete),
            "e" if plain => Some(Self::Edit),
            "n" if plain => Some(Self::Note),
            "o" if plain => Some(Self::OpenLink),
            _ => None,
        }
    }
}

/// What a key does to the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TodoMove {
    Select(String),
    Toggle(String),
    Reorder {
        id: String,
        by: i8,
    },
    Delete(String),
    /// Its text, or with `note` its note.
    Edit {
        id: String,
        note: bool,
    },
    OpenLink(String),
}

/// The row a key acts on when nothing is selected yet: `None` for the keys that need a cursor.
fn at(rows: &[RowRef], selected: Option<&str>) -> Option<usize> {
    selected.and_then(|id| rows.iter().position(|row| row.id == id))
}

/// The first row of each group in the order the list shows them.
fn group_starts(rows: &[RowRef]) -> Vec<(String, usize)> {
    let mut starts: Vec<(String, usize)> = Vec::new();
    for (ix, row) in rows.iter().enumerate() {
        if starts.last().map(|(group, _)| group) != Some(&row.group) {
            starts.push((row.group.clone(), ix));
        }
    }
    starts
}

fn select(rows: &[RowRef], ix: usize) -> TodoMove {
    TodoMove::Select(rows[ix].id.clone())
}

/// Applies `key` to the cursor `selected` over `rows`.
pub(super) fn todo_key(rows: &[RowRef], selected: Option<&str>, key: TodoKey) -> Option<TodoMove> {
    if rows.is_empty() {
        return None;
    }
    let last = rows.len() - 1;
    let at = at(rows, selected);
    match key {
        TodoKey::Up => {
            let ix = at.map_or(last, |ix| ix.saturating_sub(1));
            (at != Some(0)).then(|| select(rows, ix))
        }
        TodoKey::Down => {
            let ix = at.map_or(0, |ix| (ix + 1).min(last));
            (at != Some(last)).then(|| select(rows, ix))
        }
        TodoKey::Home => Some(select(rows, 0)),
        TodoKey::End => Some(select(rows, last)),
        TodoKey::Toggle => {
            let ix = at?;
            Some(TodoMove::Toggle(rows[ix].id.clone()))
        }
        TodoKey::Delete => {
            let ix = at?;
            Some(TodoMove::Delete(rows[ix].id.clone()))
        }
        TodoKey::Edit | TodoKey::Note => Some(TodoMove::Edit {
            id: rows[at?].id.clone(),
            note: key == TodoKey::Note,
        }),
        TodoKey::OpenLink => Some(TodoMove::OpenLink(rows[at?].id.clone())),
        TodoKey::Reorder(by) => {
            let ix = at?;
            let row = &rows[ix];
            let same = |other: &RowRef| other.group == row.group && other.done == row.done;
            let neighbour = if by < 0 {
                rows[..ix].iter().rev().any(same)
            } else {
                rows[ix + 1..].iter().any(same)
            };
            neighbour.then(|| TodoMove::Reorder {
                id: row.id.clone(),
                by,
            })
        }
        TodoKey::Group(by) => {
            let starts = group_starts(rows);
            let ix = match at {
                Some(at) => {
                    let current = &rows[at].group;
                    let here = starts.iter().position(|(group, _)| group == current)?;
                    let count = starts.len();
                    if by < 0 {
                        (here + count - 1) % count
                    } else {
                        (here + 1) % count
                    }
                }
                None if by > 0 => 0,
                None => starts.len().checked_sub(1)?,
            };
            Some(select(rows, starts[ix].1))
        }
    }
}

impl TodosPanel {
    /// The to-dos the tab lists now: the Open / Done / All filter, the search, then the list's
    /// order. `items` draws exactly these.
    pub(super) fn shown(&self, cx: &App) -> Vec<Todo> {
        let (mine, groups) = {
            let store = self.store.read(cx);
            (store.mine().to_vec(), store.groups().clone())
        };
        let needle = self.needle(cx);
        let mut shown: Vec<Todo> = mine
            .into_iter()
            .filter(|t| self.show == Show::All || t.done == (self.show == Show::Done))
            .filter(|t| {
                let link = self.link_label(t, cx).unwrap_or_default();
                let group = groups
                    .get(group_of(t, &groups))
                    .map_or("", |g| g.name.as_str());
                spectrum_core::todos::matches(&needle, t, &[&link, group])
            })
            .collect();
        sort_todos(&mut shown);
        shown
    }

    /// The rows the keyboard moves over, as drawn.
    pub(super) fn visible_rows(&self, cx: &App) -> Vec<RowRef> {
        let groups = self.store.read(cx).groups().clone();
        rows_of(&self.shown(cx), &groups, &self.folded)
    }

    /// The key handler of the tab's list. Acts only while the list itself (not a field inside it)
    /// has the focus.
    pub(super) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.is_some() || self.naming.is_some() || !self.focus_handle.is_focused(window)
        {
            return;
        }
        let Some(key) = TodoKey::from_keystroke(&event.keystroke) else {
            return;
        };
        let rows = self.visible_rows(cx);
        let Some(step) = todo_key(&rows, self.selection.as_deref(), key) else {
            return;
        };
        cx.stop_propagation();
        match step {
            TodoMove::Select(id) => {
                self.selection = Some(id);
                self.reveal(cx);
                cx.notify();
            }
            TodoMove::Toggle(id) => {
                let at = rows.iter().position(|row| row.id == id);
                self.toggle_done(&id, cx);
                self.cursor_after(at, cx);
            }
            TodoMove::Edit { id, note } => self.begin_edit(&id, note, window, cx),
            TodoMove::OpenLink(id) => {
                let link = self.todo(&id, cx).and_then(|t| t.link);
                if let Some(link) = link.filter(|l| !matches!(l, TodoLink::Other(_))) {
                    self.open_link(Some(id), link, cx);
                }
            }
            TodoMove::Reorder { id, by } => self.reorder(&id, by, window, cx),
            TodoMove::Delete(id) => {
                let at = rows.iter().position(|row| row.id == id);
                self.delete(&[id], window, cx);
                self.cursor_after(at, cx);
            }
        }
    }

    /// A click on a row puts the cursor there and focuses the list, so the keys work next.
    pub(super) fn click_row(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.selection = Some(id.to_owned());
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    /// Moves the selected to-do up or down among its group's rows of the same kind.
    fn reorder(&mut self, id: &str, by: i8, window: &mut Window, cx: &mut Context<Self>) {
        let Some(todo) = self.todo(id, cx) else {
            return;
        };
        let group = group_of(&todo, self.store.read(cx).groups()).to_owned();
        let kind = self.list_of(&group, todo.done, "", cx);
        let Some(place) = kind.iter().position(|t| t.id == id) else {
            return;
        };
        let target = if by < 0 {
            place.checked_sub(1)
        } else {
            let next = place + 1;
            (next < kind.len()).then_some(next)
        };
        let Some(target) = target else {
            return;
        };
        self.move_to(id, &group, Some(target), window, cx);
        cx.notify();
    }

    /// After a row stopped being drawn (ticked out of Open, or deleted), the cursor goes to the
    /// row now at the same place, else the last one.
    fn cursor_after(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let rows = self.visible_rows(cx);
        if rows
            .iter()
            .any(|row| Some(row.id.as_str()) == self.selection.as_deref())
        {
            self.reveal(cx);
            cx.notify();
            return;
        }
        self.selection = at
            .and_then(|ix| rows.get(ix).or_else(|| rows.last()))
            .map(|row| row.id.clone());
        self.reveal(cx);
        cx.notify();
    }

    /// Scrolls the selected row into view when it is outside the list, from the bounds its row
    /// last painted at.
    fn reveal(&self, cx: &mut Context<Self>) {
        let Some(id) = self.selection.as_deref() else {
            return;
        };
        let Some(row) = self.row_bounds.borrow().get(id).copied() else {
            return;
        };
        let view = self.list_scroll.bounds();
        if view.size.height <= gpui_kit::px(0.) {
            return;
        }
        let offset = self.list_scroll.offset();
        let top = row.top() + offset.y;
        let bottom = row.bottom() + offset.y;
        let y = if top < view.top() {
            offset.y + (view.top() - top)
        } else if bottom > view.bottom() {
            offset.y + (view.bottom() - bottom)
        } else {
            return;
        };
        self.list_scroll.set_offset(gpui_kit::point(offset.x, y));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test helpers")]

    use super::*;
    use spectrum_core::todos::{Groups, Todo, TodoGroup};

    fn todo(id: &str, group: Option<&str>, done: bool) -> Todo {
        let mut todo = Todo::new(id.into(), id, None, group.map(str::to_owned));
        todo.done = done;
        todo
    }

    fn groups(ids: &[(&str, &str)]) -> Groups {
        let mut groups = Groups::new();
        for (ix, (id, name)) in ids.iter().enumerate() {
            #[allow(clippy::cast_precision_loss, reason = "a test's group order")]
            let order = ix as f64;
            groups.insert(
                (*id).to_owned(),
                TodoGroup {
                    name: (*name).to_owned(),
                    order,
                    hue: None,
                    extra: serde_json::Map::new(),
                },
            );
        }
        groups
    }

    fn rows() -> Vec<RowRef> {
        let shown = vec![
            todo("u1", None, false),
            todo("a1", Some("a"), false),
            todo("a2", Some("a"), false),
            todo("a3", Some("a"), true),
            todo("b1", Some("b"), false),
        ];
        rows_of(
            &shown,
            &groups(&[("a", "Alpha"), ("b", "Beta")]),
            &HashSet::new(),
        )
    }

    #[test]
    fn rows_follow_the_tab_order_with_folded_groups_left_out() {
        let shown = vec![
            todo("u1", None, false),
            todo("a1", Some("a"), false),
            todo("a2", Some("a"), false),
            todo("b1", Some("b"), false),
        ];
        let groups = groups(&[("a", "Alpha"), ("b", "Beta")]);
        let ids: Vec<_> = rows_of(&shown, &groups, &HashSet::new())
            .into_iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(ids, ["u1", "a1", "a2", "b1"]);
        let folded: HashSet<String> = ["a".to_owned()].into();
        let ids: Vec<_> = rows_of(&shown, &groups, &folded)
            .into_iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(ids, ["u1", "b1"]);
    }

    #[test]
    fn arrows_move_the_cursor_and_stop_at_the_ends() {
        let rows = rows();
        let mut cursor: Option<String> = None;
        let step = |cursor: &mut Option<String>, key| {
            if let Some(TodoMove::Select(id)) = todo_key(&rows, cursor.as_deref(), key) {
                *cursor = Some(id);
            }
        };
        step(&mut cursor, TodoKey::Down);
        assert_eq!(cursor.as_deref(), Some("u1"));
        step(&mut cursor, TodoKey::Down);
        assert_eq!(cursor.as_deref(), Some("a1"));
        step(&mut cursor, TodoKey::Up);
        assert_eq!(cursor.as_deref(), Some("u1"));
        // the first row does not wrap round to the last
        assert_eq!(todo_key(&rows, Some("u1"), TodoKey::Up), None);
        step(&mut cursor, TodoKey::End);
        assert_eq!(cursor.as_deref(), Some("b1"));
        assert_eq!(todo_key(&rows, Some("b1"), TodoKey::Down), None);
        step(&mut cursor, TodoKey::Home);
        assert_eq!(cursor.as_deref(), Some("u1"));
        // without a cursor, Down starts at the top and Up at the bottom
        assert_eq!(
            todo_key(&rows, None, TodoKey::Down),
            Some(TodoMove::Select("u1".into()))
        );
        assert_eq!(
            todo_key(&rows, None, TodoKey::Up),
            Some(TodoMove::Select("b1".into()))
        );
        assert_eq!(todo_key(&[], None, TodoKey::Down), None);
    }

    #[test]
    fn space_and_enter_tick_the_cursor_row() {
        let rows = rows();
        assert_eq!(
            todo_key(&rows, Some("a1"), TodoKey::Toggle),
            Some(TodoMove::Toggle("a1".into()))
        );
        assert_eq!(
            todo_key(&rows, Some("a1"), TodoKey::Delete),
            Some(TodoMove::Delete("a1".into()))
        );
        // nothing under the cursor yet: nothing to tick or delete
        assert_eq!(todo_key(&rows, None, TodoKey::Toggle), None);
        assert_eq!(todo_key(&rows, None, TodoKey::Delete), None);
        // panels-32: the row menu's Edit, note and link by key
        let edit = |note| TodoMove::Edit {
            id: "a1".into(),
            note,
        };
        let on_a1 = |key| todo_key(&rows, Some("a1"), key);
        assert_eq!(on_a1(TodoKey::Edit), Some(edit(false)));
        assert_eq!(on_a1(TodoKey::Note), Some(edit(true)));
        assert_eq!(
            on_a1(TodoKey::OpenLink),
            Some(TodoMove::OpenLink("a1".into()))
        );
        assert_eq!(todo_key(&rows, None, TodoKey::Edit), None);
    }

    #[test]
    fn reorder_stops_at_its_groups_ends() {
        let rows = rows();
        // a1 is the first open row of Alpha: no row above it of its kind
        assert_eq!(todo_key(&rows, Some("a1"), TodoKey::Reorder(-1)), None);
        assert_eq!(
            todo_key(&rows, Some("a1"), TodoKey::Reorder(1)),
            Some(TodoMove::Reorder {
                id: "a1".into(),
                by: 1
            })
        );
        assert_eq!(
            todo_key(&rows, Some("a2"), TodoKey::Reorder(-1)),
            Some(TodoMove::Reorder {
                id: "a2".into(),
                by: -1
            })
        );
        // a2 is the last open row of Alpha: a3 is done, so not of its kind
        assert_eq!(todo_key(&rows, Some("a2"), TodoKey::Reorder(1)), None);
        // the only done row of Alpha cannot move
        assert_eq!(todo_key(&rows, Some("a3"), TodoKey::Reorder(-1)), None);
        assert_eq!(todo_key(&rows, Some("a3"), TodoKey::Reorder(1)), None);
        // b1 is alone in Beta
        assert_eq!(todo_key(&rows, Some("b1"), TodoKey::Reorder(-1)), None);
        assert_eq!(todo_key(&rows, Some("b1"), TodoKey::Reorder(1)), None);
    }

    #[test]
    fn groups_step_in_order_and_wrap() {
        let rows = rows();
        assert_eq!(
            todo_key(&rows, Some("u1"), TodoKey::Group(1)),
            Some(TodoMove::Select("a1".into()))
        );
        assert_eq!(
            todo_key(&rows, Some("a2"), TodoKey::Group(1)),
            Some(TodoMove::Select("b1".into()))
        );
        assert_eq!(
            todo_key(&rows, Some("b1"), TodoKey::Group(1)),
            Some(TodoMove::Select("u1".into()))
        );
        assert_eq!(
            todo_key(&rows, Some("u1"), TodoKey::Group(-1)),
            Some(TodoMove::Select("b1".into()))
        );
        assert_eq!(
            todo_key(&rows, None, TodoKey::Group(1)),
            Some(TodoMove::Select("u1".into()))
        );
        assert_eq!(
            todo_key(&rows, None, TodoKey::Group(-1)),
            Some(TodoMove::Select("b1".into()))
        );
    }

    #[test]
    fn keys_map_with_and_without_alt() {
        use gpui_kit::Keystroke;
        for (stroke, want) in [
            ("up", TodoKey::Up),
            ("down", TodoKey::Down),
            ("home", TodoKey::Home),
            ("end", TodoKey::End),
            ("space", TodoKey::Toggle),
            ("enter", TodoKey::Toggle),
            ("backspace", TodoKey::Delete),
            ("delete", TodoKey::Delete),
            ("e", TodoKey::Edit),
            ("n", TodoKey::Note),
            ("o", TodoKey::OpenLink),
            ("alt-up", TodoKey::Reorder(-1)),
            ("alt-down", TodoKey::Reorder(1)),
            ("alt-left", TodoKey::Group(-1)),
            ("alt-right", TodoKey::Group(1)),
        ] {
            let keystroke = Keystroke::parse(stroke).unwrap();
            assert_eq!(TodoKey::from_keystroke(&keystroke), Some(want), "{stroke}");
        }
        // a modified key belongs to the field or the platform, not the list
        for stroke in ["shift-down", "cmd-up", "cmd-alt-down"] {
            let keystroke = Keystroke::parse(stroke).unwrap();
            assert_eq!(TodoKey::from_keystroke(&keystroke), None, "{stroke}");
        }
    }
}
