use super::*;
use serde_json::json;

/// A to-do as 2.8.1 writes it, with a field a later version added.
fn fixture() -> Value {
    json!({
        "id": "3f2b8c1e-9d4a-4b7e-8a61-0c2d5e6f7a8b",
        "text": "Cite the survey",
        "done": false,
        "createdAt": "2026-03-01T10:00:00.000Z",
        "updatedAt": "2026-03-02T11:30:00.000Z",
        "order": 1_772_359_200_000_i64,
        "group": "g1",
        "note": "Ask Dan which edition",
        "link": { "file": "chapters/intro.tex", "line": 12, "snippet": "As shown in", "col": 3, "endLine": 12,
                  "endCol": 9, "text": "shown ", "future": 1 },
        "laterField": { "kept": true }
    })
}

#[test]
fn a_2_8_todo_round_trips() {
    let todo = Todo::from_value(fixture()).unwrap();
    assert_eq!(todo.note.as_deref(), Some("Ask Dan which edition"));
    let line = todo.link.as_ref().and_then(TodoLink::line).unwrap();
    assert_eq!(line.range.as_ref().unwrap().text, "shown ");
    assert_eq!(todo.to_value(), fixture());
    // page, key and unknown links stay as they were
    for link in [
        json!({ "doc": "main.tex", "page": 3 }),
        json!({ "key": "knuth" }),
        json!({ "url": "https://x.org" }),
    ] {
        assert_eq!(TodoLink::from_value(link.clone()).unwrap().to_value(), link);
    }
}

#[test]
fn files_are_read_oldest_first_and_conflict_copies_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut a = Todo::new("a1".into(), "second", None, None);
    a.created_at = "2026-03-02T00:00:00.000Z".into();
    let mut b = Todo::new("b2".into(), "first", None, None);
    b.created_at = "2026-03-01T00:00:00.000Z".into();
    save_todo(root, &a).unwrap();
    save_todo(root, &b).unwrap();
    let todos = folder(root, TODOS);
    fs::copy(todos.join("a1.json"), todos.join("a1 (conflict).json")).unwrap();
    fs::write(todos.join("half.json"), "{").unwrap();
    let read: Vec<String> = read_todos(root).into_iter().map(|t| t.text).collect();
    assert_eq!(read, ["first", "second"]);
    delete_todo(root, "a1").unwrap();
    delete_todo(root, "a1").unwrap();
    assert_eq!(read_todos(root).len(), 1);
    // a name Windows keeps for a device is refused, as is a path
    assert!(save_todo(root, &Todo::new("CON".into(), "x", None, None)).is_err());
    assert!(save_todo(root, &Todo::new("../x".into(), "x", None, None)).is_err());
}

#[test]
fn notes_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let v = json!({ "id": "n1", "doc": "main.tex", "page": 2, "x": 120.5, "y": 300, "text": "Check",
                    "colour": "yellow", "createdAt": "2026-01-01T00:00:00.000Z",
                    "updatedAt": "2026-01-01T00:00:00.000Z" });
    let note = Note::from_value(v.clone()).unwrap();
    assert_eq!(note.to_value(), v);
    save_note(dir.path(), &note).unwrap();
    assert_eq!(read_notes(dir.path()), vec![note]);
    assert_eq!(follow_rename(dir.path(), "main.tex", "thesis.tex"), 0);
    assert_eq!(read_notes(dir.path())[0].doc, "thesis.tex");
}

#[test]
fn groups_live_in_project_settings() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    crate::settings::update_project_settings(root, |s| {
        s.todo_groups = Some(
            json!({ "g1": { "name": "Checking", "order": 1, "x": 1 }, "bad id!": { "name": "x",
                                     "order": 2 }, "g2": { "name": "", "order": 3 } }),
        );
    })
    .unwrap();
    let groups = read_groups(root);
    assert_eq!(groups.keys().collect::<Vec<_>>(), ["g1"]);
    let mut changes = BTreeMap::new();
    changes.insert(
        "g1".to_owned(),
        Some(TodoGroup {
            name: "Proofs ".into(),
            order: 1.,
            hue: Some(4),
            extra: Map::new(),
        }),
    );
    changes.insert("g3".to_owned(), Some(new_group(&groups, "Spelling", &[])));
    let after = change_groups(root, &changes).unwrap();
    assert_eq!(after["g1"].name, "Proofs");
    assert_eq!(after["g1"].extra["x"], 1, "a later version's field is kept");
    assert_eq!(after["g3"].order, 2.);
    let gone = change_groups(
        root,
        &BTreeMap::from([("g1".to_owned(), None), ("g3".to_owned(), None)]),
    )
    .unwrap();
    assert!(gone.is_empty());
}

fn todo(id: &str, created: &str, order: Option<f64>) -> Todo {
    let mut t = Todo::new(id.into(), id, None, None);
    t.created_at = created.into();
    t.order = order;
    t
}

#[test]
fn old_lists_keep_their_order_and_moves_rewrite_one() {
    let mut list = vec![
        todo("c", "2026-01-03T00:00:00.000Z", None),
        todo("a", "2026-01-01T00:00:00.000Z", None),
        todo("b", "2026-01-02T00:00:00.000Z", None),
    ];
    sort_todos(&mut list);
    assert_eq!(
        list.iter().map(|t| t.id.as_str()).collect::<String>(),
        "abc"
    );
    assert_eq!(order_of(&list[0]), 1_767_225_600_000.);
    // between a and b: one change, half way
    let c = place_at(&list[..2], 1, "c", 0.);
    assert_eq!(c.len(), 1);
    assert_eq!(
        c["c"],
        f64::midpoint(order_of(&list[0]), order_of(&list[1]))
    );
    // too close to split: everyone numbered again
    let tight = vec![todo("x", "", Some(1.)), todo("y", "", Some(1.))];
    let c = place_at(&tight, 1, "z", 0.);
    assert_eq!(
        c,
        BTreeMap::from([
            ("y".into(), 3072.),
            ("x".into(), 1024.),
            ("z".into(), 2048.)
        ])
    );
    // at the top and the end
    assert_eq!(place_at(&list, 0, "n", 0.)["n"], order_of(&list[0]) - 1.);
    assert_eq!(place_at(&list, 3, "n", 5e12)["n"], 5e12);
}

#[test]
fn new_todos_go_by_line_when_asked() {
    let link = |line| {
        Some(TodoLink::Line(LineLink {
            file: "a.tex".into(),
            line,
            ..LineLink::default()
        }))
    };
    let mut one = todo("one", "", Some(10.));
    one.link = link(5);
    let mut two = todo("two", "", Some(20.));
    two.link = link(50);
    let list = [one, two];
    assert_eq!(
        new_order(&list, link(20).as_ref(), Placement::Line, 100.),
        15.
    );
    assert_eq!(
        new_order(&list, link(20).as_ref(), Placement::Added, 100.),
        100.
    );
    assert_eq!(
        new_order(&list, link(60).as_ref(), Placement::Line, 100.),
        100.
    );
}

#[test]
fn counts_search_and_notes() {
    let mut done = todo("d", "", None);
    done.done = true;
    let open = with_note(todo("o", "", None), &format!("  {}  ", "n".repeat(5000)));
    assert_eq!(open.note.as_ref().unwrap().len(), MAX_NOTE);
    assert_eq!(
        counts(&[done, open.clone()], 2),
        Counts {
            open: 3,
            done: 1,
            all: 4
        }
    );
    assert!(matches("nnn", &open, &[]));
    assert!(matches("checking", &open, &["Checking"]));
    assert!(!matches("zzz", &open, &["main.tex:3"]));
    assert!(with_note(open, "  ").note.is_none());
    assert_eq!(empty_text(2, Show::Done, ""), "Nothing ticked off yet.");
}

fn group(name: &str, order: f64, hue: Option<u32>) -> TodoGroup {
    TodoGroup {
        name: name.into(),
        order,
        hue,
        extra: Map::new(),
    }
}

#[test]
fn groups_order_move_and_colour() {
    let groups: Groups = [
        ("b".to_owned(), group("Later", 2., None)),
        ("a".to_owned(), group("Checking", 1., Some(8))),
    ]
    .into();
    let ids: Vec<&String> = ordered_groups(&groups)
        .into_iter()
        .map(|(i, _)| i)
        .collect();
    assert_eq!(ids, ["a", "b"]);
    let hues = group_hues(&groups);
    assert_ne!(hues["a"], 8, "blue shows as its nearest picker hue");
    assert!(PICKER_HUES.contains(&hues["a"]));
    assert_ne!(hues["b"], hues["a"]);
    let moved = move_group(&groups, "b", -1);
    assert_eq!(moved["b"].as_ref().unwrap().order, 1.);
    assert_eq!(moved["a"].as_ref().unwrap().order, 2.);
    assert!(move_group(&groups, "a", -1).is_empty());
    assert_eq!(group_named(&groups, "  checking "), Some("a".into()));
    assert_eq!(drop_group(Some(""), "a", &groups), Some(String::new()));
    assert_eq!(drop_group(Some("a"), "a", &groups), None);
    assert_eq!(drop_group(Some("gone"), "", &groups), None);
    // a starter group takes its own colour while nothing near it is in use
    assert_eq!(
        new_group(&Groups::new(), "Still to write", &[]).hue,
        Some(7)
    );
    assert_ne!(
        new_group(&Groups::new(), "Still to write", &[6]).hue,
        Some(7)
    );
    assert_eq!(new_group(&groups, "x", &[]).order, 3.);
}

#[test]
fn loose_todos_take_the_least_similar_of_five() {
    let mut list: Vec<Todo> = (0..6)
        .map(|i| {
            todo(
                &format!("t{i}"),
                &format!("2026-01-0{}T00:00:00.000Z", i + 1),
                None,
            )
        })
        .collect();
    let hues = todo_hues(&list, &Groups::new());
    let picked: Vec<usize> = (0..5).map(|i| hues[&format!("t{i}")]).collect();
    assert_eq!(
        picked,
        [0, 6, 2, 4, 9],
        "first unused, farthest from the others"
    );
    assert!(picked.iter().all(|h| AUTO_HUES.contains(h)) && !picked.contains(&8));
    // in a group: the group's colour
    let groups: Groups = [("g".to_owned(), group("G", 1., Some(3)))].into();
    list[0].group = Some("g".into());
    assert_eq!(todo_hues(&list, &groups)["t0"], 3);
    assert_eq!(hue_distance(0, 10), 1);
}

#[test]
fn links_find_their_words_and_lines_again() {
    let text = "intro\nAs shown in the plot, café results.\nend\n";
    let at = text.find("results").unwrap();
    let link = range_link(text, "a.tex", at, at + "results".len());
    let range = link.range.clone().unwrap();
    // UTF-16 columns, as 2.8 stored them: é is one unit
    assert_eq!((link.line, range.col, range.end_col), (2, 27, 34));
    assert_eq!(find_range(text, link.line, &range), Some(at..at + 7));
    let moved = format!("new line\n{text}");
    let found = find_range(&moved, link.line, &range).unwrap();
    assert_eq!(&moved[found], "results");
    assert_eq!(find_range("nothing here", 2, &range), None);
    assert_eq!(find_line(&moved, 2, link.snippet.as_deref()), 3);
    assert_eq!(line_link(text, "a.tex", at).line, 2);
    assert_eq!(
        range_label("a.tex", &link, 2, Some(2), true),
        "a.tex, line 2: “results”"
    );
    let gone = LineLink {
        removed: true,
        ..link.clone()
    };
    assert_eq!(
        range_label("a.tex", &gone, 2, None, false),
        "a.tex, line 2: text removed"
    );
    assert_eq!(
        range_label("a.tex", &link, 2, None, false),
        "a.tex, line 2: text changed"
    );
    assert_eq!(quote_of(&"word ".repeat(20)).chars().count(), 42);
    let files = [
        ("a.tex", "x\n\\label{fig:one}\n"),
        ("r.bib", "@book{knuth,\n}\n"),
    ];
    assert_eq!(find_key(&files, "fig:one"), Some(("a.tex", 2)));
    assert_eq!(find_key(&files, "knuth"), Some(("r.bib", 1)));
}
