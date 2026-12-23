//! The parser: every picture this build writes reads back to the same grid, hand-written tikz-cd
//! lands on it, and the lines this build doesn't write itself stay in the code.

use super::super::code::{code, code_of};
use super::super::examples::{exact_sequence, pullback, square};
use super::super::model::{Arrow, Bend, Cell, Kind, Loop, Model, Shift};
use super::super::parse::parse;
use super::checked;
use crate::studio::RawBlock;

fn read(picture: &str) -> Model {
    Model::read(&parse(picture).unwrap().model).unwrap()
}

#[test]
fn every_picture_this_build_writes_reads_back_to_the_same_grid() {
    for model in [square(), pullback(), exact_sequence(), checked()] {
        let picture = code(&model).body;
        let parsed = parse(&picture).unwrap();
        assert!(parsed.raw.is_empty(), "{picture}");
        assert_eq!(code(&read(&picture)).body, picture);
    }
    let empty = Model::default();
    let picture = code(&empty).body;
    assert_eq!(parse(&picture).unwrap().raw, Vec::<RawBlock>::new());
    assert_eq!(read(&picture), empty);
}

#[test]
fn hand_written_directions_styles_and_loops_land_on_the_grid() {
    let picture = r#"\begin{tikzcd}[sep=large]
 & A \arrow[d, "f"', bend left] \arrow[loop right, "g", dotted] \\
B \arrow[r, "h", dashed] & C \arrow[u, "k", two heads, hook]
\end{tikzcd}
"#;
    let parsed = parse(picture).unwrap();
    let model = Model::read(&parsed.model).unwrap();
    assert_eq!(
        model
            .cells
            .iter()
            .map(|cell| (cell.row, cell.col, cell.text.as_str()))
            .collect::<Vec<_>>(),
        [(0, 1, "A"), (1, 0, "B"), (1, 1, "C")]
    );
    assert_eq!(model.arrows.len(), 4);
    let f = &model.arrows[0];
    assert_eq!(
        (
            f.from.as_str(),
            f.to.as_str(),
            f.label.as_deref(),
            f.swap,
            f.bend
        ),
        ("c1", "c3", Some("f"), true, Some(Bend::Left))
    );
    let g = &model.arrows[1];
    assert_eq!(
        (
            g.from.as_str(),
            g.to.as_str(),
            g.label.as_deref(),
            g.loop_side,
            g.dotted
        ),
        ("c1", "c1", Some("g"), Some(Loop::Right), true)
    );
    let h = &model.arrows[2];
    assert_eq!(
        (h.from.as_str(), h.to.as_str(), h.label.as_deref(), h.dashed),
        ("c2", "c3", Some("h"), true)
    );
    let k = &model.arrows[3];
    assert_eq!(
        (k.from.as_str(), k.to.as_str(), k.label.as_deref()),
        ("c3", "c1", Some("k"))
    );
    assert!(k.two_heads && k.hook);
    assert_eq!(code_of(&model, &parsed.raw).body, picture);
}

#[test]
fn labels_that_need_braces_come_back_as_they_went_in() {
    let model = Model {
        cells: vec![Cell::new("c1", 0, 0, "A"), Cell::new("c2", 0, 1, "B")],
        arrows: vec![
            Arrow {
                label: Some("p, q".to_owned()),
                ..Arrow::new("a1", "c1", "c2")
            },
            Arrow {
                label: Some("x=y".to_owned()),
                ..Arrow::new("a2", "c1", "c2")
            },
            Arrow {
                label: Some("a]b".to_owned()),
                ..Arrow::new("a3", "c1", "c2")
            },
        ],
    };
    let picture = code(&model).body;
    assert!(picture.contains(r#""{p, q}""#));
    assert!(picture.contains(r#""{x=y}""#));
    assert!(picture.contains(r#""{a]b}""#));
    assert_eq!(
        read(&picture)
            .arrows
            .iter()
            .filter_map(|arrow| arrow.label.as_deref())
            .collect::<Vec<_>>(),
        ["p, q", "x=y", "a]b"]
    );
}

#[test]
fn kinds_shifts_and_loops_read_back() {
    let picture = r#"\begin{tikzcd}
A \arrow[r, Rightarrow, "f"] \arrow[r, mapsto, shift left] \arrow[r, equal, shift right] \arrow[loop below, "g"'] & B \arrow[l, tail, hook] \arrow[l, harpoon, dashed]
\end{tikzcd}
"#;
    let parsed = parse(picture).unwrap();
    assert_eq!(parsed.raw, Vec::<RawBlock>::new());
    let model = Model::read(&parsed.model).unwrap();
    assert_eq!(
        model
            .arrows
            .iter()
            .map(|arrow| arrow.kind)
            .collect::<Vec<_>>(),
        [
            Some(Kind::Double),
            Some(Kind::Mapsto),
            Some(Kind::Equal),
            None,
            Some(Kind::Tail),
            Some(Kind::Harpoon),
        ]
    );
    assert_eq!(model.arrows[1].shift, Some(Shift::Left));
    assert_eq!(model.arrows[2].shift, Some(Shift::Right));
    assert!(!model.arrows[3].dotted && model.arrows[3].loop_side == Some(Loop::Below));
    assert!(model.arrows[3].swap);
    assert!(model.arrows[4].hook);
    assert!(model.arrows[5].dashed);
}

#[test]
fn an_empty_cell_is_a_gap_in_the_grid() {
    let picture = "\\begin{tikzcd}\n & A \\\\\nB & C\n\\end{tikzcd}\n";
    assert_eq!(
        read(picture)
            .cells
            .iter()
            .map(|cell| (cell.row, cell.col, cell.text.as_str()))
            .collect::<Vec<_>>(),
        [(0, 1, "A"), (1, 0, "B"), (1, 1, "C")]
    );
}

#[test]
fn notes_row_options_and_typed_modifiers_are_kept() {
    let picture = r#"% mine
\begin{tikzcd}[sep=large]
A \arrow[r, "f", pos=0.4] & B \\[2pt]
% a note
C & D
\end{tikzcd}
% after
"#;
    let parsed = parse(picture).unwrap();
    let model = Model::read(&parsed.model).unwrap();
    assert_eq!(
        model
            .cells
            .iter()
            .map(|cell| cell.text.as_str())
            .collect::<Vec<_>>(),
        ["A", "B", "C", "D"]
    );
    assert_eq!(model.arrows.len(), 1);
    assert_eq!(model.arrows[0].label.as_deref(), Some("f"));
    assert_ne!(parsed.raw, Vec::<RawBlock>::new());
    assert_eq!(code_of(&model, &parsed.raw).body, picture);
}

#[test]
fn labels_with_description_and_swap_modifiers_read_back() {
    let picture = r#"\begin{tikzcd}
A \arrow[r, description={f}'] & B \arrow[r, "g" swap] & C
\end{tikzcd}
"#;
    assert_eq!(
        read(picture)
            .arrows
            .iter()
            .map(|arrow| (arrow.label.as_deref(), arrow.swap))
            .collect::<Vec<_>>(),
        [(Some("f"), true), (Some("g"), true)]
    );
}

#[test]
fn hookrightarrow_and_bare_braced_labels_read_back() {
    let picture = r#"\begin{tikzcd}
A \arrow[r, "f"] \arrow[r, hookrightarrow, {g}] & B
\end{tikzcd}
"#;
    let model = read(picture);
    assert_eq!(model.arrows.len(), 2);
    assert!(model.arrows[1].hook);
    assert_eq!(model.arrows[1].label.as_deref(), Some("g"));
}

#[test]
fn the_ar_shorthand_is_an_arrow_too() {
    let model = read("\\begin{tikzcd}\nA \\ar[r] & B\n\\end{tikzcd}\n");
    assert_eq!(model.arrows.len(), 1);
    assert_eq!(
        (model.arrows[0].from.as_str(), model.arrows[0].to.as_str()),
        ("c1", "c2")
    );
}

#[test]
fn a_loop_above_is_the_default() {
    let model = read("\\begin{tikzcd}\nA \\arrow[loop above]\n\\end{tikzcd}\n");
    assert_eq!(model.arrows.len(), 1);
    assert_eq!(model.arrows[0].loop_side, None);
    assert_eq!(model.arrows[0].from, model.arrows[0].to);
}

#[test]
fn an_arrow_with_no_cell_to_reach_is_left_to_the_code() {
    let picture = "\\begin{tikzcd}\nA \\arrow[r]\n\\end{tikzcd}\n";
    let parsed = parse(picture).unwrap();
    let model = Model::read(&parsed.model).unwrap();
    assert_eq!(model.arrows, Vec::<Arrow>::new());
    assert_eq!(code_of(&model, &parsed.raw).body, picture);
}

#[test]
fn dotted_and_bent_arrows_keep_their_json_keys() {
    let model = Model {
        cells: vec![Cell::new("c1", 0, 0, "A"), Cell::new("c2", 0, 1, "B")],
        arrows: vec![Arrow {
            dotted: true,
            bend: Some(Bend::Right),
            ..Arrow::new("a1", "c1", "c2")
        }],
    };
    let value = model.to_value();
    assert_eq!(value["arrows"][0]["dotted"], true);
    assert_eq!(value["arrows"][0]["bend"], "right");
    assert_eq!(Model::read(&value), Ok(model));
}

#[test]
fn a_picture_that_cant_be_read_says_where() {
    assert!(parse("A & B").is_err());
    assert!(parse("\\begin{tikzcd}\nA\n").is_err());
    let error = parse("\\begin{tikzcd}\nA {\\arrow[r] & B\n\\end{tikzcd}\n").unwrap_err();
    assert_eq!(error.line, Some(3));
    assert!(parse("\\begin{tikzcd}\n\\end{tikzcd}\n").is_ok());
}

#[test]
fn a_whole_document_keeps_its_preamble() {
    let document = r#"\documentclass{standalone}
\usepackage{tikz-cd}
\begin{document}
\begin{tikzcd}
A \arrow[r, "f"] & B
\end{tikzcd}
\end{document}
"#;
    let parsed = parse(document).unwrap();
    let model = Model::read(&parsed.model).unwrap();
    assert_eq!(model.cells.len(), 2);
    assert_eq!(code_of(&model, &parsed.raw).body, document);
}

/// Braces go round what tikz-cd would read as its own, and only then.
#[test]
fn an_objects_braces_are_the_codes_own() {
    use super::super::code::object_tex;
    for (text, tex) in [
        ("[X,Y]", "{[X,Y]}"),
        ("|G|", "{|G|}"),
        ("|[draw]| A", "|[draw]| A"),
        ("{A}", "{A}"),
        ("H^1[2]", "H^1[2]"),
    ] {
        assert_eq!(object_tex(text), tex);
        let model = read(&format!(
            "\\begin{{tikzcd}}\nB \\\\\n{tex} & C\n\\end{{tikzcd}}\n"
        ));
        assert_eq!(model.cells[1].text, text);
    }
}
