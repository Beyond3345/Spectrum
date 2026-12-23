//! The To-dos tab's keyboard, through a real window: arrows, Space, Alt+arrow and Delete act on
//! the model; a temporary project folder holds the store's writes.

#![allow(clippy::unwrap_used, reason = "test helpers")]

use super::{TodoStore, TodosPanel};
use gpui_kit::base::Root;
use gpui_kit::{
    AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext, px, size,
};
use spectrum_core::todos::{Groups, Placement, Todo, TodoGroup};
use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode};

struct Harness {
    panel: Entity<TodosPanel>,
    store: Entity<TodoStore>,
}

/// A panel over an empty temporary project, with `todos` and `groups` in its store already (no
/// files are written): Open / Done / All shows all three.
fn panel(
    cx: &mut TestAppContext,
    todos: Vec<Todo>,
    groups: Groups,
) -> (Harness, tempfile::TempDir, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(SpectrumTheme::new(
            ThemeMode::Light,
            ColourStyle::Spectrum,
            gpui_kit::WindowAppearance::Light,
        ));
        crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let store = cx.new(|cx| TodoStore::new(dir.path().to_path_buf(), cx));
    // the kit's Root hosts the notification layer the Undo toasts use
    let mut made = None;
    let window = cx.add_window(|window, cx| {
        let panel = cx.new(|cx| TodosPanel::new(store.clone(), window, cx));
        window.focus(&panel.focus_handle(cx), cx);
        made = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = made.unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    // the empty project has loaded by now; the rows go straight into the model
    cx.run_until_parked();
    store.update(cx, |store, cx| {
        store.mine = todos;
        store.groups = groups;
        cx.notify();
    });
    panel.update(cx, |panel, cx| {
        panel.show = spectrum_core::todos::Show::All;
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (Harness { panel, store }, dir, cx)
}

fn todo(id: &str, group: Option<&str>, order: f64) -> Todo {
    let mut todo = Todo::new(id.into(), id, None, group.map(str::to_owned));
    todo.order = Some(order);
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

fn selected(h: &Harness, cx: &mut VisualTestContext) -> Option<String> {
    cx.read(|cx| h.panel.read(cx).selection.clone())
}

fn keys(cx: &mut VisualTestContext, strokes: &str) {
    cx.simulate_keystrokes(strokes);
    cx.run_until_parked();
}

/// The open to-dos' ids in the order the list shows them.
fn order(h: &Harness, cx: &mut VisualTestContext) -> Vec<String> {
    cx.read(|cx| {
        let store = h.store.read(cx);
        let mut mine: Vec<Todo> = store.mine().to_vec();
        spectrum_core::todos::sort_todos(&mut mine);
        mine.into_iter().map(|todo| todo.id).collect()
    })
}

fn done(h: &Harness, cx: &mut VisualTestContext, id: &str) -> bool {
    cx.read(|cx| {
        h.store
            .read(cx)
            .mine()
            .iter()
            .find(|todo| todo.id == id)
            .is_some_and(|todo| todo.done)
    })
}

#[gpui_kit::test]
fn arrows_home_and_end_move_the_cursor_over_the_rows_shown(cx: &mut TestAppContext) {
    let (h, _dir, cx) = panel(
        cx,
        vec![
            todo("u1", None, 1.),
            todo("a1", Some("a"), 2.),
            todo("a2", Some("a"), 3.),
        ],
        groups(&[("a", "Alpha")]),
    );
    cx.simulate_resize(size(px(400.), px(600.)));

    keys(cx, "down");
    assert_eq!(selected(&h, cx).as_deref(), Some("u1"));
    keys(cx, "down");
    assert_eq!(selected(&h, cx).as_deref(), Some("a1"));
    keys(cx, "end");
    assert_eq!(selected(&h, cx).as_deref(), Some("a2"));
    keys(cx, "down");
    assert_eq!(
        selected(&h, cx).as_deref(),
        Some("a2"),
        "the cursor stops at the last row"
    );
    keys(cx, "up");
    assert_eq!(selected(&h, cx).as_deref(), Some("a1"));
    keys(cx, "home");
    assert_eq!(selected(&h, cx).as_deref(), Some("u1"));
    keys(cx, "up");
    assert_eq!(
        selected(&h, cx).as_deref(),
        Some("u1"),
        "the cursor stops at the first row"
    );
}

#[gpui_kit::test]
fn space_and_enter_tick_the_cursor_row(cx: &mut TestAppContext) {
    let (h, _dir, cx) = panel(
        cx,
        vec![todo("a1", Some("a"), 1.), todo("a2", Some("a"), 2.)],
        groups(&[("a", "Alpha")]),
    );
    h.panel.update(cx, |panel, cx| {
        panel.show = spectrum_core::todos::Show::Open;
        cx.notify();
    });
    keys(cx, "down");
    assert_eq!(selected(&h, cx).as_deref(), Some("a1"));
    keys(cx, "space");
    assert!(done(&h, cx, "a1"), "Space ticks the row under the cursor");
    assert_eq!(
        selected(&h, cx).as_deref(),
        Some("a2"),
        "the cursor follows the list after the row moves out of Open"
    );
    keys(cx, "enter");
    assert!(done(&h, cx, "a2"), "Enter ticks the next row");
}

#[gpui_kit::test]
fn alt_arrows_move_the_row_within_its_group_and_stop_at_its_ends(cx: &mut TestAppContext) {
    let (h, _dir, cx) = panel(
        cx,
        vec![
            todo("a1", Some("a"), 1.),
            todo("a2", Some("a"), 2.),
            todo("a3", Some("a"), 3.),
        ],
        groups(&[("a", "Alpha")]),
    );
    keys(cx, "down");
    assert_eq!(order(&h, cx), ["a1", "a2", "a3"]);
    keys(cx, "alt-up");
    assert_eq!(
        order(&h, cx),
        ["a1", "a2", "a3"],
        "the first row of its group does not move up"
    );
    keys(cx, "alt-down");
    assert_eq!(order(&h, cx), ["a2", "a1", "a3"]);
    assert_eq!(
        selected(&h, cx).as_deref(),
        Some("a1"),
        "the cursor follows the row"
    );
    keys(cx, "alt-down");
    assert_eq!(order(&h, cx), ["a2", "a3", "a1"]);
    keys(cx, "alt-down");
    assert_eq!(
        order(&h, cx),
        ["a2", "a3", "a1"],
        "the last row of its group does not move down"
    );
    keys(cx, "alt-up");
    assert_eq!(order(&h, cx), ["a2", "a1", "a3"]);
}

#[gpui_kit::test]
fn alt_left_and_right_switch_groups_and_wrap(cx: &mut TestAppContext) {
    let (h, _dir, cx) = panel(
        cx,
        vec![
            todo("u1", None, 1.),
            todo("a1", Some("a"), 2.),
            todo("a2", Some("a"), 3.),
            todo("b1", Some("b"), 4.),
        ],
        groups(&[("a", "Alpha"), ("b", "Beta")]),
    );
    keys(cx, "alt-right");
    assert_eq!(selected(&h, cx).as_deref(), Some("u1"));
    keys(cx, "alt-right");
    assert_eq!(selected(&h, cx).as_deref(), Some("a1"));
    keys(cx, "alt-right");
    assert_eq!(selected(&h, cx).as_deref(), Some("b1"));
    keys(cx, "alt-right");
    assert_eq!(
        selected(&h, cx).as_deref(),
        Some("u1"),
        "group switching wraps"
    );
    keys(cx, "alt-left");
    assert_eq!(selected(&h, cx).as_deref(), Some("b1"));
}

#[gpui_kit::test]
fn delete_removes_the_cursor_row_and_leaves_the_next_one_selected(cx: &mut TestAppContext) {
    let (h, _dir, cx) = panel(
        cx,
        vec![todo("a1", Some("a"), 1.), todo("a2", Some("a"), 2.)],
        groups(&[("a", "Alpha")]),
    );
    keys(cx, "down");
    keys(cx, "backspace");
    assert_eq!(order(&h, cx), ["a2"]);
    assert_eq!(selected(&h, cx).as_deref(), Some("a2"));
    keys(cx, "delete");
    assert_eq!(order(&h, cx), Vec::<String>::new());
    assert_eq!(selected(&h, cx), None);
}

#[gpui_kit::test]
fn add_through_the_store_still_lands_above_the_list(cx: &mut TestAppContext) {
    // the placement path the add field uses, so the keyboard work did not change it
    let (h, _dir, cx) = panel(cx, Vec::new(), Groups::new());
    h.store.update(cx, |store, cx| {
        let _ = store.add("First", None, None, Placement::Added, cx);
    });
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| h.store.read(cx).mine().len()), 1);
}

/// panels-28
#[gpui_kit::test]
fn a_new_to_do_that_cant_be_saved_goes(cx: &mut TestAppContext) {
    let (h, dir, cx) = panel(cx, Vec::new(), Groups::default());
    let folder = dir.path().join(".spectrum");
    let _ = std::fs::remove_dir_all(&folder);
    // a file where the folder belongs
    std::fs::write(&folder, "").unwrap();
    let new = Todo::new("new".into(), "Not saved", None, None);
    h.store.update(cx, |s, cx| s.save(new, cx));
    cx.run_until_parked();
    assert_eq!(h.store.read_with(cx, |s, _| s.mine().len()), 0);
}

/// panels-32: E edits the row's text and N its note; Escape gives the keys back to the list.
#[gpui_kit::test]
fn a_row_is_edited_by_key(cx: &mut TestAppContext) {
    let (h, _dir, cx) = panel(cx, vec![todo("u1", None, 1.)], groups(&[]));
    cx.simulate_resize(size(px(400.), px(600.)));
    let editing = |cx: &mut VisualTestContext| {
        cx.read(|cx| {
            let editing = h.panel.read(cx).editing.as_ref();
            editing.map(|e| e.note.is_some())
        })
    };
    keys(cx, "down e");
    assert_eq!(editing(cx), Some(false));
    keys(cx, "escape");
    assert_eq!(editing(cx), None);
    keys(cx, "n");
    assert_eq!(editing(cx), Some(true));
}
