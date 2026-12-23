//! 2.8's commutative diagram checks (`modes/tikzcd/tikzcd.check.ts`), case for case, and the
//! model's JSON as 2.8 writes it. The parser's own cases are in `tests/parse.rs`, the starters'
//! 2.8 files in `tests/starters.rs`.

mod parse;
mod starters;

use super::code::code;
use super::examples::{exact_sequence, pullback, square};
use super::model::{
    Arrow, Bend, Cell, Kind, Loop, Model, Shift, Side, connect, copy, direction, hook_end,
    label_sides, next_id, paste, remove,
};
use crate::{DiagramLanguage, Drawing};

fn labelled(id: &str, from: &str, to: &str, label: &str) -> Arrow {
    Arrow {
        label: Some(label.to_owned()),
        ..Arrow::new(id, from, to)
    }
}

/// 2.8's check drawing: a square with a hook, two heads, a dash and a diagonal to Z.
fn checked() -> Model {
    Model {
        cells: vec![
            Cell::new("c1", 1, 1, "A"),
            Cell::new("c2", 1, 2, "B"),
            Cell::new("c3", 2, 1, "C"),
            Cell::new("c4", 2, 2, "D"),
            Cell::new("c5", 3, 3, "\\mathbb{Z}"),
        ],
        arrows: vec![
            labelled("a1", "c1", "c2", "f"),
            Arrow {
                label: Some("g".to_owned()),
                swap: true,
                hook: true,
                ..Arrow::new("a2", "c1", "c3")
            },
            Arrow {
                label: Some("h".to_owned()),
                two_heads: true,
                ..Arrow::new("a3", "c2", "c4")
            },
            Arrow {
                label: Some("k".to_owned()),
                dashed: true,
                ..Arrow::new("a4", "c3", "c4")
            },
            labelled("a5", "c1", "c5", "p, q"),
            Arrow::new("a6", "c5", "c2"),
        ],
    }
}

/// Two objects side by side, with nothing between them yet.
fn two() -> Model {
    Model {
        cells: vec![Cell::new("c1", 0, 0, "A"), Cell::new("c2", 0, 1, "B")],
        arrows: Vec::new(),
    }
}

/// 2.8's seven arrows that need version 5.
fn kinds() -> Model {
    Model {
        cells: two().cells,
        arrows: vec![
            Arrow {
                kind: Some(Kind::Double),
                label: Some("\\alpha".to_owned()),
                ..Arrow::new("a1", "c1", "c2")
            },
            Arrow {
                kind: Some(Kind::Mapsto),
                shift: Some(Shift::Left),
                ..Arrow::new("a2", "c1", "c2")
            },
            Arrow {
                kind: Some(Kind::Equal),
                shift: Some(Shift::Right),
                ..Arrow::new("a3", "c1", "c2")
            },
            Arrow {
                kind: Some(Kind::Tail),
                hook: true,
                ..Arrow::new("a4", "c2", "c1")
            },
            Arrow {
                kind: Some(Kind::Harpoon),
                dashed: true,
                ..Arrow::new("a5", "c2", "c1")
            },
            labelled("a6", "c1", "c1", "f"),
            Arrow {
                label: Some("g".to_owned()),
                loop_side: Some(Loop::Right),
                swap: true,
                ..Arrow::new("a7", "c2", "c2")
            },
        ],
    }
}

#[test]
fn direction_letters_run_from_one_object_to_another() {
    let model = checked();
    assert_eq!(direction(&model.cells[0], &model.cells[4]), "rrdd");
    assert_eq!(direction(&model.cells[4], &model.cells[1]), "luu");
}

#[test]
fn the_grid_is_written_row_by_row_with_the_packages_its_texts_need() {
    let drawn = code(&checked());
    assert_eq!(drawn.packages, ["tikz-cd", "amssymb"]);
    assert_eq!(drawn.libraries, Vec::<String>::new());
    assert_eq!(
        drawn.body,
        r#"\begin{tikzcd}
A \arrow[r, "f"] \arrow[d, "g"', hook] \arrow[rrdd, "{p, q}"] & B \arrow[d, "h", two heads] \\
C \arrow[r, "k", dashed] & D \\
 &  & \mathbb{Z} \arrow[luu]
\end{tikzcd}
"#
    );
}

#[test]
fn an_object_on_its_own_and_an_arrow_to_itself() {
    let model = Model {
        cells: vec![Cell::new("c1", -2, 5, "X")],
        arrows: vec![Arrow::new("a1", "c1", "c1")],
    };
    assert_eq!(
        code(&model).body,
        "\\begin{tikzcd}\nX \\arrow[loop above]\n\\end{tikzcd}\n"
    );
}

#[test]
fn nothing_at_all() {
    assert_eq!(
        code(&Model::default()).body,
        "\\begin{tikzcd}\n\\end{tikzcd}\n"
    );
}

#[test]
fn copy_paste_and_delete_keep_the_selection_together() {
    let model = checked();
    let ids = [
        "c1".to_owned(),
        "c2".to_owned(),
        "a1".to_owned(),
        "a3".to_owned(),
    ];
    let clip = copy(&model, &ids);
    assert_eq!(
        clip.cells
            .iter()
            .map(|cell| cell.id.as_str())
            .collect::<Vec<_>>(),
        ["c1", "c2"]
    );
    assert_eq!(
        clip.arrows
            .iter()
            .map(|arrow| arrow.id.as_str())
            .collect::<Vec<_>>(),
        ["a1"]
    );
    let (pasted, pasted_ids) = paste(&model, &clip);
    assert_eq!(pasted_ids, ["c6", "c7", "a7"]);
    assert_eq!(
        pasted
            .cells
            .iter()
            .skip(5)
            .map(|cell| (cell.row, cell.col))
            .collect::<Vec<_>>(),
        [(1, 3), (1, 4)]
    );
    let deleted = remove(&model, &["c5".to_owned(), "a1".to_owned()]);
    assert_eq!(
        deleted
            .arrows
            .iter()
            .map(|arrow| arrow.id.as_str())
            .collect::<Vec<_>>(),
        ["a2", "a3", "a4"]
    );
}

#[test]
fn a_labels_side_is_named_as_the_arrow_runs() {
    let model = checked();
    assert_eq!(
        label_sides(&model.arrows[0], &model),
        [("above", Side::Above), ("below", Side::Below)]
    );
    assert_eq!(
        label_sides(&model.arrows[1], &model),
        [("above", Side::Right), ("below", Side::Left)]
    );
}

#[test]
fn a_second_arrow_between_the_same_objects_shifts_both_apart() {
    let model = two();
    let once = connect(&model, "c1", "c2", None);
    assert_eq!(once.arrows, [Arrow::new("a1", "c1", "c2")]);
    let twice = connect(&once, "c1", "c2", None);
    assert_eq!(
        twice
            .arrows
            .iter()
            .map(|arrow| (arrow.shift, arrow.swap))
            .collect::<Vec<_>>(),
        [(Some(Shift::Left), false), (Some(Shift::Right), true)]
    );
    let back = connect(&once, "c2", "c1", None);
    assert_eq!(
        back.arrows
            .iter()
            .map(|arrow| arrow.shift)
            .collect::<Vec<_>>(),
        [Some(Shift::Left), Some(Shift::Left)]
    );
}

#[test]
fn a_loop_goes_round_the_side_it_was_drawn_from() {
    let model = two();
    let below = connect(&model, "c1", "c1", Some(Loop::Below));
    assert_eq!(
        below.arrows,
        [Arrow {
            loop_side: Some(Loop::Below),
            ..Arrow::new("a1", "c1", "c1")
        }]
    );
    let above = connect(&model, "c1", "c1", Some(Loop::Above));
    assert_eq!(above.arrows, [Arrow::new("a1", "c1", "c1")]);
}

#[test]
fn kinds_shifts_and_loops_are_written_as_tikz_cd_takes_them() {
    let drawn = code(&kinds());
    assert_eq!(
        drawn.body.lines().nth(1).unwrap_or_default(),
        r#"A \arrow[r, Rightarrow, "\alpha"] \arrow[r, mapsto, shift left] \arrow[r, equal, shift right] \arrow[loop above, "f"] & B \arrow[l, tail, hook] \arrow[l, harpoon, dashed] \arrow[loop right, "g"']"#
    );
}

#[test]
fn arrows_newer_than_version_1_need_version_5() {
    assert!(!checked().needs_version5());
    let model = kinds();
    for arrow in &model.arrows {
        let alone = Model {
            cells: model.cells.clone(),
            arrows: vec![arrow.clone()],
        };
        assert!(alone.needs_version5(), "{}", arrow.id);
    }
}

#[test]
fn the_hooks_curl_stays_on_the_arrows_left() {
    assert_eq!(
        [[1., 0.], [0., 1.], [-1., 0.]].map(|u| hook_end([0., 0.], u)),
        [[0., -8.], [8., 0.], [0., 8.]]
    );
}

#[test]
fn ids_continue_past_the_largest_one() {
    assert_eq!(next_id("c", ["c1", "c3", "x9"].into_iter()), "c4");
    assert_eq!(next_id("a", std::iter::empty::<&str>()), "a1");
}

#[test]
fn the_model_is_2_8s_json() {
    let model = checked();
    let value = model.to_value();
    assert_eq!(
        value["cells"][0],
        serde_json::json!({"id": "c1", "row": 1, "col": 1, "text": "A"})
    );
    assert_eq!(
        value["arrows"][2],
        serde_json::json!({"id": "a3", "from": "c2", "to": "c4", "label": "h", "twoHeads": true})
    );
    assert_eq!(
        value["arrows"][5],
        serde_json::json!({"id": "a6", "from": "c5", "to": "c2"})
    );
    assert_eq!(Model::read(&value), Ok(model));
}

#[test]
fn the_starters_are_2_8s_own() {
    assert_eq!(
        square()
            .cells
            .iter()
            .map(|cell| cell.text.as_str())
            .collect::<Vec<_>>(),
        ["A", "B", "C", "D"]
    );
    assert_eq!(pullback().arrows.len(), 7);
    assert_eq!(exact_sequence().cells.len(), 5);
    assert_eq!(exact_sequence().arrows.len(), 4);
}

#[test]
fn a_reversed_arrow_keeps_its_place() {
    let bowed = Arrow {
        bend: Some(Bend::Left),
        shift: Some(Shift::Left),
        ..Arrow::new("a1", "c1", "c2")
    };
    let model = Model {
        arrows: vec![bowed],
        ..two()
    };
    let mut drawing = Drawing::new(
        DiagramLanguage::Tikz,
        Some("tikz-cd"),
        serde_json::Map::new(),
        model.to_value(),
        &[],
    );
    let ids = ["a1".to_owned()];
    super::studio::run(&mut drawing, &ids, "reverse").unwrap();
    let arrow = &super::studio::read(&drawing).unwrap().arrows[0];
    assert_eq!((arrow.from.as_str(), arrow.to.as_str()), ("c2", "c1"));
    assert_eq!(
        (arrow.bend, arrow.shift),
        (Some(Bend::Right), Some(Shift::Right))
    );
}
