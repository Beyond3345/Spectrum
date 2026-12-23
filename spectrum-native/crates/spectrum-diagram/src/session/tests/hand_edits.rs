//! What the canvas writes after the code was changed by hand, and values the writers got wrong:
//! regressions the 3.1 audit found (its ids are beside each test).

use super::*;
use crate::studios::kit::num;
use serde_json::json;

/// A drawing as its file, opened.
pub(super) fn drawn(
    language: DiagramLanguage,
    pkg: Option<&str>,
    style: &Value,
    model: &Value,
) -> Session {
    drawn_file(language, pkg, style, model, false)
}

fn drawn_file(
    language: DiagramLanguage,
    pkg: Option<&str>,
    style: &Value,
    model: &Value,
    crlf: bool,
) -> Session {
    let mut json =
        json!({ "language": language.id(), "style": style, "model": model, "version": 1 });
    if let Some(pkg) = pkg {
        json["pkg"] = json!(pkg);
    }
    let drawing = Drawing::from_json(&json.to_string()).unwrap();
    let studios = built_in();
    let code = studios
        .for_drawing(&drawing)
        .unwrap()
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap();
    let mut text = diagram_file_text(&drawing, &drawn_text(language, &code), None);
    if crlf {
        text = text.replace('\n', "\r\n");
    }
    Session::open(&text, language, &studios, CodeContext::default())
}

fn starter(id: &str) -> Session {
    let text = crate::catalogue::starter(id).unwrap().file_text().unwrap();
    Session::open(
        text,
        DiagramLanguage::Tikz,
        &built_in(),
        CodeContext::default(),
    )
}

/// `from` typed over as `to` in the Code tab, and read back.
pub(super) fn typed(session: &mut Session, from: &str, to: &str) {
    assert!(
        session.code().contains(from),
        "{from} isn't in:\n{}",
        session.code()
    );
    let code = session.code().replacen(from, to, 1);
    session.type_code(&code);
    session.reparse();
}

fn moved(session: &mut Session, id: &str, dx: f32, dy: f32) {
    session
        .gesture(&Gesture::Move {
            ids: vec![id.into()],
            dx,
            dy,
        })
        .unwrap();
}

fn set(session: &mut Session, id: &str, field: &str, value: &str) {
    assert!(
        session.set_field(&[id.into()], field, &FieldValue::Text(value.into())),
        "{field} of {id}"
    );
}

fn lines_with(session: &Session, part: &str) -> usize {
    session.code().lines().filter(|l| l.contains(part)).count()
}

// ─── circuits ───

fn circuit(elements: &Value) -> Session {
    drawn(
        DiagramLanguage::Tikz,
        Some("circuitikz"),
        &json!({}),
        &json!({ "elements": elements, "junctions": [] }),
    )
}

fn resistor() -> Value {
    json!({ "id": "e1", "kind": "path", "type": "resistor", "a": { "x": 0, "y": 0 },
        "b": { "x": 8, "y": 0 }, "label": { "text": "R_1" } })
}

/// diagram-a-01
#[test]
fn a_document_class_changed_by_hand_stays_the_first_line() {
    let mut session = starter("rc-ladder");
    typed(&mut session, "border=2pt", "border=5pt");
    moved(&mut session, "t2", 1., 0.);
    assert!(
        session
            .code()
            .starts_with("\\documentclass[border=5pt]{standalone}\n"),
        "{}",
        session.code()
    );
}

/// diagram-a-04
#[test]
fn undo_does_not_bring_a_part_back_beside_its_hand_written_line() {
    let mut session = starter("rc-ladder");
    typed(&mut session, "\\draw (0,2) to[R", "\\draw[red] (0,2) to[R");
    session.commit();
    moved(&mut session, "t2", 1., 0.);
    session.commit();
    while session.undo() {}
    assert_eq!(lines_with(&session, "l={$R_1$}"), 1, "{}", session.code());
}

/// diagram-a-04
#[test]
fn redraw_from_the_canvas_can_be_undone() {
    let mut session = starter("rc-ladder");
    typed(
        &mut session,
        "\\end{circuitikz}",
        "\\draw[red] (0,0) -- (1,1);\n\\end{circuitikz}",
    );
    session.commit();
    session.redraw();
    session.undo();
    assert!(
        session.code().contains("\\draw[red]"),
        "the hand-written line is gone for good"
    );
}

/// diagram-a-04: a step back is the drawing with the hand-written lines it had then.
#[test]
fn undo_and_redo_keep_each_steps_hand_written_lines() {
    let mut session = vectors();
    let opened = session.code().to_owned();
    typed(
        &mut session,
        "\\draw[->] (O) -- (A);",
        "\\draw[->, red] (O) -- (A);",
    );
    session.commit();
    let red = session.code().to_owned();
    moved(&mut session, "v2", 4., 0.);
    session.commit();
    let after = session.code().to_owned();
    assert!(after.contains("red") && after != red);
    assert!(session.undo());
    assert_eq!(session.code(), red);
    assert!(session.undo());
    assert_eq!(session.code(), opened);
    assert!(session.redo() && session.redo() && !session.redo());
    assert_eq!(session.code(), after);
}

/// diagram-a-07
#[test]
fn a_sub_circuit_keeps_the_annotations_picked_with_its_parts() {
    let mut session = circuit(&json!([
        resistor(),
        { "id": "e2", "kind": "annotation", "shape": "rectangle",
          "points": [{ "x": -1, "y": 2 }, { "x": 10, "y": -9 }] }
    ]));
    session.run(&["e1".into(), "e2".into()], "group").unwrap();
    let model = session.drawing().unwrap().model().to_string();
    assert!(
        model.contains("\"annotation\""),
        "the frame is in neither the block nor the drawing: {model}"
    );
}

/// diagram-a-08
#[test]
fn a_hand_written_line_inside_a_sub_circuit_is_kept() {
    let mut session = circuit(&json!([
        resistor(),
        { "id": "e2", "kind": "path", "type": "capacitor", "a": { "x": 20, "y": 0 },
          "b": { "x": 28, "y": 0 }, "label": { "text": "C_1" } }
    ]));
    session.run(&["e1".into()], "group").unwrap();
    typed(
        &mut session,
        "\\draw (0,0) to[R",
        "% my note\n\\draw[red] (0,0) circle (3pt);\n\\draw (0,0) to[R",
    );
    if session.can_draw() {
        moved(&mut session, "e2", 0., 4.);
    }
    assert!(
        session.code().contains("% my note") && session.code().contains("circle (3pt)"),
        "{}",
        session.code()
    );
}

/// diagram-a-08: the lines stay in the block's definition, where they were typed.
#[test]
fn hand_written_lines_stay_where_they_were_typed_in_a_sub_circuit() {
    let mut session = circuit(&json!([
        resistor(),
        { "id": "e2", "kind": "path", "type": "capacitor", "a": { "x": 20, "y": 0 },
          "b": { "x": 28, "y": 0 }, "label": { "text": "C_1" } }
    ]));
    session.run(&["e1".into()], "group").unwrap();
    typed(
        &mut session,
        "\\draw (0,0) to[R",
        "% my note\n\\draw[very thick, red] (0,0) arc (0:90:1);\n\\draw (0,0) to[R",
    );
    typed(&mut session, "}}\n", "% after the parts\n}}\n");
    let written = session.code().to_owned();
    assert!(session.can_draw());
    assert_eq!(session.raw_lines(), 3, "{written}");
    moved(&mut session, "e2", 0., 4.);
    assert_ne!(session.code(), written);
    moved(&mut session, "e2", 0., -4.);
    assert_eq!(session.code(), written);
    // undo takes the typed lines back out of the block, redo puts them in again
    session.commit();
    assert!(session.undo());
    assert!(!session.code().contains("% after the parts"));
    assert!(session.redo());
    assert_eq!(session.code(), written);
}

/// diagram-a-09
#[test]
fn a_percent_sign_in_a_circuit_label_is_not_a_comment() {
    for value in ["±5%", "100 kΩ 5%"] {
        let mut session = circuit(&json!([resistor()]));
        set(&mut session, "e1", "value", value);
        let line = session
            .code()
            .lines()
            .find(|l| l.contains("to[R"))
            .unwrap()
            .to_owned();
        assert!(!line.replace("\\%", "").contains('%'), "{value}: {line}");
    }
}

/// A TikZ document's page, in points; `None` without pdfLaTeX.
pub(super) fn page(code: &str) -> Option<(f32, f32)> {
    let dir = tempfile::tempdir().unwrap();
    let source = format!("\\pdfobjcompresslevel=0\n{code}");
    std::fs::write(dir.path().join("t.tex"), source).unwrap();
    // what a plot's data series reads
    let data = "t;v;e\n0;1;0.1\n1;3;0.2\n2;4;0.1\n";
    std::fs::write(dir.path().join("data.csv"), data).unwrap();
    let run = std::process::Command::new("pdflatex")
        .args(["-interaction=batchmode", "-halt-on-error", "t.tex"])
        .current_dir(dir.path())
        .output()
        .ok()?;
    assert!(run.status.success(), "pdfLaTeX refused:\n{code}");
    let pdf = std::fs::read(dir.path().join("t.pdf")).unwrap();
    let pdf = String::from_utf8_lossy(&pdf);
    let (_, size) = pdf.split_once("/MediaBox [")?;
    let mut sides = size
        .split(']')
        .next()?
        .split_whitespace()
        .skip(2)
        .filter_map(|n| n.parse().ok());
    Some((sides.next()?, sides.next()?))
}

/// diagram-a-09, diagram-b-07, diagram-b-19, diagram-b-25, diagram-b-29
#[test]
fn plain_characters_in_a_label_print_in_every_studio() {
    let parts = json!([
        { "id": "e1", "kind": "path", "type": "resistor", "a": { "x": 0, "y": 0 },
          "b": { "x": 8, "y": 0 }, "label": { "text": "R#1 {x" }, "value": "±5% & up" },
        { "id": "e2", "kind": "node", "type": "text", "at": { "x": 0, "y": 6 },
          "text": "50% } of $x$ & $5" },
        { "id": "a1", "kind": "annotation", "shape": "leader", "text": "a, 5% } #1",
          "points": [{ "x": 0, "y": 0 }, { "x": 4, "y": 4 }] },
        { "id": "a2", "kind": "annotation", "shape": "mark", "text": "P#",
          "points": [{ "x": 2, "y": 2 }] }
    ]);
    let mut circuit = circuit(&parts);
    let texts = |session: &Session| {
        let model = session.drawing().unwrap().model();
        let mut texts: Vec<String> = (model["elements"].as_array().unwrap().iter())
            .map(|e| format!("{} {} {}", e["label"], e["value"], e["text"]))
            .collect();
        texts.sort();
        texts
    };
    let drawn = texts(&circuit);
    // moved by hand, each line is read again, texts and all
    typed(&mut circuit, "(2,0);", "(3,0);");
    typed(&mut circuit, "(0,1.5)", "(0,2)");
    typed(&mut circuit, "-- (1,1)", "-- (1,1.5)");
    typed(&mut circuit, "(0.5,0.5)", "(0.5,1)");
    assert_eq!(texts(&circuit), drawn, "{}", circuit.code());

    let mut beam = beam(false);
    set(&mut beam, "f", "label", "50% of & load #2");

    let mut vectors = vectors();
    set(&mut vectors, "v2", "label", "50% & more #1 }");

    let mut plot = plot(&json!([{ "id": "s1", "source": "points", "marks": true,
        "points": "1, 2 = a] 5%\n3, 4 = [b & c\n5, 1", "legend": "R&D } 5%" }]));
    plot.set_style("title", &FieldValue::Text("Q#1 {".into()));
    let points = plot.drawing().unwrap().model()["series"][0]["points"].clone();
    typed(&mut plot, "(5,1)", "(5,2)");
    let series = plot.drawing().unwrap().model()["series"][0].clone();
    let expected = points.as_str().unwrap().replace("5, 1", "5, 2");
    assert_eq!(series["points"], json!(expected), "{}", plot.code());
    assert_eq!(series["legend"], json!("R&D } 5%"));

    let mut flowchart = two_boxes();
    let text = "x^2 ~ 50%\nCosts $5 or $6\nC:\\temp\\new } {";
    set(&mut flowchart, "n1", "text", text);
    typed(&mut flowchart, "(1,-0.5)", "(1,-1)");
    let shapes = flowchart.drawing().unwrap().model()["boxes"].clone();
    assert_eq!(shapes[0]["text"], json!(text), "{}", flowchart.code());

    let mut square = starter("commutative-square");
    set(&mut square, "c2", "text", "B & 5% }");
    typed(&mut square, "A \\arrow", "A' \\arrow");
    let cells = square.drawing().unwrap().model()["cells"].to_string();
    assert!(cells.contains("\"B & 5% }\""), "{cells}");

    let mut manometer = starter("manometer");
    manometer.set_style("endName", &FieldValue::Text("A & B".into()));
    let mut mohr = starter("mohr");
    mohr.set_style("unit", &FieldValue::Text("N/mm^2".into()));
    assert!(manometer.code().contains("A \\& B"), "{}", manometer.code());
    assert!(mohr.code().contains("N/mm^2"), "{}", mohr.code());

    for session in [
        circuit, beam, vectors, plot, flowchart, square, manometer, mohr,
    ] {
        assert!(session.can_draw(), "{}", session.code());
        if page(session.code()).is_none() {
            eprintln!("skipped: needs pdfLaTeX");
            return;
        }
    }
}

/// diagram-a-06: a turned block prints as its parts do when it is taken apart on the canvas.
#[test]
fn a_turned_sub_circuit_prints_as_its_turned_parts() {
    let elements = json!([
        { "id": "e1", "kind": "node", "type": "nmos", "at": { "x": 4, "y": 4 }, "name": "M1" },
        { "id": "e2", "kind": "wire", "points": [{ "part": "e1", "pin": "D" }, { "x": 4, "y": 12 }],
          "routes": ["--"] },
        { "id": "e3", "kind": "path", "type": "resistor", "a": { "part": "e1", "pin": "G" },
          "b": { "x": -8, "y": 3 }, "label": { "text": "R_1" } }
    ]);
    let mut block = circuit(&elements);
    let ids = ["e1".into(), "e2".into(), "e3".into()];
    let made = block.run(&ids, "group").unwrap();
    block.run(&made, "turn").unwrap();
    let Some(printed) = page(block.code()) else {
        eprintln!("skipped: needs pdfLaTeX");
        return;
    };
    block.run(&made, "expand").unwrap();
    let parts = page(block.code()).unwrap();
    assert!(
        (printed.0 - parts.0).abs() < 6. && (printed.1 - parts.1).abs() < 6.,
        "the block prints {printed:?} pt, its parts {parts:?} pt"
    );
}

/// A transistor on its side, an inductor and a bent wire, with a hand-written line, as a block.
fn odd_block() -> (Session, Vec<String>) {
    let mut block = circuit(&json!([
        { "id": "e1", "kind": "node", "type": "nmos", "at": { "x": 4, "y": 4 }, "name": "M1",
          "rotate": 90 },
        { "id": "e2", "kind": "wire", "points": [{ "part": "e1", "pin": "D" }, { "x": -4, "y": 12 }],
          "routes": ["-|"] },
        { "id": "e3", "kind": "path", "type": "inductor", "a": { "x": 12, "y": 0 },
          "b": { "x": 12, "y": 12 }, "label": { "text": "L_1" }, "voltage": { "text": "v", "side": "_" } }
    ]));
    let ids = ["e1".into(), "e2".into(), "e3".into()];
    let made = block.run(&ids, "group").unwrap();
    typed(&mut block, "}}\n", "\\draw[red] (2,1) circle (3pt);\n}}\n");
    (block, made)
}

/// diagram-a-06, diagram-a-10: turned and flipped any way, a block prints as its parts do, reads
/// back as itself, and its parts are where a flip and a turn put them.
#[test]
fn a_block_turned_or_flipped_any_way_prints_as_its_parts_and_reads_back() {
    for turns in [
        &["flipx"][..],
        &["flipy"],
        &["turn", "flipx"],
        &["turn", "turn", "flipy"],
        &["turn45"],
        &["turn45", "flipx"],
    ] {
        let (mut block, made) = odd_block();
        for turn in turns {
            block.run(&made, turn).unwrap();
        }
        let written = block.code().to_owned();
        block.type_code(&format!("{written} "));
        assert!(block.reparse() && block.can_draw(), "{turns:?}");
        block.type_code(&written);
        assert!(block.reparse());
        assert_eq!(block.raw_lines(), 1, "{turns:?}: {written}");
        // a change that is taken back writes the same code
        let id = block.scene().items.last().unwrap().id.clone();
        moved(&mut block, &id, 4., 0.);
        assert_ne!(block.code(), written);
        moved(&mut block, &id, -4., 0.);
        assert_eq!(block.code(), written, "{turns:?}");
        let Some(printed) = page(&written) else {
            eprintln!("skipped: needs pdfLaTeX");
            return;
        };
        block.run(&[id], "expand").unwrap();
        let parts = page(block.code()).unwrap();
        assert!(
            (printed.0 - parts.0).abs() < 6. && (printed.1 - parts.1).abs() < 6.,
            "{turns:?}: the block prints {printed:?} pt, its parts {parts:?} pt"
        );
    }
}

/// diagram-a-10
#[test]
fn a_flipped_block_taken_apart_turns_its_parts_as_the_flip_does() {
    let (mut block, made) = odd_block();
    block.run(&made, "flipx").unwrap();
    block.run(&made, "expand").unwrap();
    let code = block.code();
    assert!(code.contains("nmos, rotate=270, xscale=-1] (M1)"), "{code}");
    assert!(
        code.contains("to[L, mirror, l_={$L_1$}, v^={$v$}]"),
        "{code}"
    );
}

/// diagram-a-06: a line changed in the block's definition is still its instances', and a file
/// from 3.1.0, whose turned block is the pic alone, still opens with it.
#[test]
fn a_turned_block_stays_on_the_canvas_when_its_definition_is_changed() {
    let (mut block, made) = odd_block();
    block.run(&made, "turn").unwrap();
    typed(&mut block, "l={$L_1$}", "l={$L_9$}");
    let items = block.scene().items.len();
    assert_eq!((block.raw_lines(), items), (1, 1), "{}", block.code());
    let id = block.scene().items[0].id.clone();
    moved(&mut block, &id, 4., 0.);
    assert_eq!(block.code().matches("{$L_9$}").count(), 2);
    assert_eq!(block.code().matches("{$L_1$}").count(), 0);

    let code = block.code().to_owned();
    let (start, pic) = (
        code.find("\\begin{scope}[spectrum").unwrap(),
        code.rfind("\\pic[rotate=90]").unwrap(),
    );
    let old = format!("{}{}", &code[..start], &code[pic..]);
    let old = old.replacen(";\n\\end{scope}", ";", 1);
    block.type_code(&old);
    assert!(block.reparse());
    assert_eq!((block.raw_lines(), block.scene().items.len()), (1, 1));
}

const ZAP: &str = r#"#import "@preview/zap:0.6.0"
#set page(width: auto, height: auto, margin: 4pt) if sys.inputs.at("spectrum-diagram", default: "") == "standalone"
#zap.circuit({
  import zap: *
  resistor("R1", (0, 0), (2, 0), label: [$R_1$], stroke: 2pt)
  capacitor("C1", (4, 0), (6, 0))
})
"#;

/// diagram-a-13
#[test]
fn a_zap_circuits_own_options_survive_a_canvas_change() {
    let mut session = open(ZAP, "diagrams/zap.typ");
    assert!(session.drawable(), "it opens on the canvas");
    let id = session.scene().items.last().unwrap().id.clone();
    moved(&mut session, &id, 0., 4.);
    assert!(session.code().contains("stroke: 2pt"), "{}", session.code());
}

/// diagram-a-13
#[test]
fn a_saved_zap_circuit_opens_on_the_canvas_again() {
    let mut session = open(ZAP, "diagrams/zap.typ");
    let id = session.scene().items.last().unwrap().id.clone();
    moved(&mut session, &id, 0., 4.);
    let again = open(&session.file_text(), "diagrams/zap.typ");
    assert_ne!(again.opened(), Opened::NoStudio);
    assert!(again.drawable());
}

/// diagram-a-13: a line that says more than the canvas writes stays as it is, whole.
#[test]
fn zap_lines_the_canvas_cannot_write_back_stay_as_typed() {
    let kept = [
        "  resistor(\"R1\", (0, 0), (2, 0), label: [$R_1$], stroke: 2pt)",
        "  wire((2, 0), (2, 2), \"R1.out\")",
        "  cetz.draw.content((1, 3), [#text(fill: red)[hello]])",
        "  cetz.draw.circle((1, 1), radius: 0.5, stroke: red)",
    ];
    // and a line spaced another way is still the canvas's
    let text = ZAP.replace(
        kept[0],
        &format!("{}\n  inductor(\"L1\",(0,2),( 2,2 ));", kept.join("\n")),
    );
    let mut session = open(&text, "diagrams/zap.typ");
    assert_eq!(session.scene().items.len(), 2, "{}", session.code());
    assert_eq!(session.raw_lines(), kept.len());
    let id = session.scene().items.last().unwrap().id.clone();
    moved(&mut session, &id, 0., 4.);
    for line in kept {
        let line = format!("{line}\n");
        assert!(session.code().contains(&line), "{}", session.code());
    }
    assert!(
        session
            .code()
            .contains("inductor(\"L1\", (0, 2), (2, 2))\n")
    );
    let again = open(&session.file_text(), "diagrams/zap.typ");
    assert_eq!(again.code(), session.code());
    assert_eq!(again.scene().items.len(), 2);
}

/// diagram-a-15
#[test]
fn a_commutative_diagrams_row_is_not_written_twice() {
    let mut session = starter("commutative-square");
    typed(
        &mut session,
        "\\arrow[r, \"f\"]",
        "\\arrow[r, \"f\" description]",
    );
    set(&mut session, "c2", "text", "B'");
    assert_eq!(
        lines_with(&session, "\\arrow[d, \"g\"'"),
        1,
        "{}",
        session.code()
    );
}

/// diagram-a-16
#[test]
fn two_objects_never_share_a_cell_of_a_commutative_diagram() {
    let mut session = starter("commutative-square");
    let arrows = session.code().matches("\\arrow").count();
    let ids = |session: &Session, text: &str| {
        let model = session.drawing().unwrap().model();
        let mut cells = model["cells"].as_array().unwrap().iter();
        let cell = cells.find(|c| c["text"] == text).unwrap();
        (
            cell["id"].as_str().unwrap().to_owned(),
            cell["row"].as_i64().unwrap(),
            cell["col"].as_i64().unwrap(),
        )
    };
    let ((d, ..), b) = (ids(&session, "D"), ids(&session, "B"));
    let mut number = |field: &str, n: i64| {
        #[allow(clippy::cast_precision_loss, reason = "a small number")]
        let value = FieldValue::Number(n as f64);
        assert!(session.set_field(std::slice::from_ref(&d), field, &value));
        (
            ids(&session, "D"),
            ids(&session, "B"),
            session.code().to_owned(),
        )
    };
    // D and B are in one column: D up to B's row, and B takes the place it had
    let (moved, other, code) = number("row", b.1);
    assert_eq!((moved.1, moved.2), (b.1, b.2));
    assert_eq!((other.1, other.2), (b.1 + 1, b.2));
    assert_eq!(code.matches("\\arrow").count(), arrows, "{code}");
    assert!(code.contains("& D"), "{code}");
    // and a number far too large stays near the others
    for (field, n) in [("row", 1_000_000_000), ("col", -1_000_000_000)] {
        let (_, _, code) = number(field, n);
        assert!(code.lines().count() < 100 && code.len() < 10_000);
    }
}

/// diagram-a-17
#[test]
fn an_object_with_brackets_bars_or_a_matrix_compiles_and_reads_back() {
    let matrix = "\\begin{smallmatrix} a & b \\\\ c & d \\end{smallmatrix}";
    let texts = ["[X,Y]", "|G|", "[A, B] & 5%", matrix];
    let mut session = starter("commutative-square");
    for (id, text) in ["c1", "c2", "c3", "c4"].into_iter().zip(texts) {
        set(&mut session, id, "text", text);
    }
    set(&mut session, "a1", "label", "[f, g] 5%");
    set(&mut session, "a2", "label", "|h| & k");
    let code = session.code().to_owned();
    // the same picture, read again
    typed(
        &mut session,
        "\\begin{tikzcd}\n",
        "\\begin{tikzcd}\n% mine\n",
    );
    let model = session.drawing().unwrap().model();
    let read: Vec<_> = (model["cells"].as_array().unwrap().iter())
        .map(|c| c["text"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(read, texts, "{code}");
    let labels = model["arrows"].to_string();
    assert!(labels.contains("\"[f, g] 5%\"") && labels.contains("\"|h| & k\""));
    // (a small matrix is amsmath's)
    let whole = code.replacen(
        "\\begin{document}",
        "\\usepackage{amsmath}\n\\begin{document}",
        1,
    );
    if page(&whole).is_none() {
        eprintln!("skipped: needs pdfLaTeX");
    }
}

// ─── plots ───

pub(super) fn plot(series: &Value) -> Session {
    drawn(
        DiagramLanguage::Tikz,
        Some("pgfplots"),
        &json!({}),
        &json!({ "series": series, "annotations": [] }),
    )
}

fn parabola() -> Session {
    plot(&json!([{ "id": "s1", "expr": "x^2", "from": "0", "to": "3" }]))
}

/// Every plot in the axis, and one axis.
fn plots_are_whole(session: &Session) {
    let code = session.code();
    assert_eq!(code.matches("\\begin{axis}").count(), 1, "{code}");
    let end = code.find("\\end{axis}").unwrap();
    assert!(
        !code[end..].contains("\\addplot"),
        "a plot outside the axis:\n{code}"
    );
}

/// diagram-b-09
#[test]
fn a_plots_option_typed_by_hand_survives_a_change_to_its_expression() {
    let mut session = parabola();
    typed(&mut session, "samples=100", "samples=100, very thick");
    set(&mut session, "s1", "expr", "x^3");
    plots_are_whole(&session);
}

/// diagram-b-09
#[test]
fn an_axis_option_typed_by_hand_survives_a_title() {
    let mut session = parabola();
    typed(&mut session, "grid=major", "grid=major, clip=false");
    assert!(session.set_style("title", &FieldValue::Text("T".into())));
    plots_are_whole(&session);
}

/// diagram-b-11
#[test]
fn small_numbers_in_a_plot_are_written_as_typed() {
    let session = plot(&json!([{ "id": "s1", "expr": "x^2", "from": "0", "to": "0.0005" }]));
    assert!(
        session.code().contains("domain=0:0.0005"),
        "{}",
        session.code()
    );
    let session = plot(&json!([{ "id": "s1", "source": "signal", "signal": "sine",
        "amplitude": "0.0002", "period": "0.0004", "from": "0", "to": "0.002" }]));
    assert!(!session.code().contains("x/0)"), "{}", session.code());
}

/// diagram-b-11: the same for limits close together, waves drawn as points and what is placed on
/// a small curve, on the canvas and in the code.
#[test]
fn a_plot_of_small_numbers_is_drawn_at_its_own_size() {
    let curve = json!([{ "id": "s1", "expr": "x^2", "from": "0", "to": "0.0005" }]);
    let mut session = plot(&curve);
    for tool in ["tangent", "secant", "point", "line", "area"] {
        session
            .gesture(&Gesture::Place {
                tool: tool.into(),
                at: Pt::new(0., 0.),
            })
            .unwrap();
    }
    let notes = session.drawing().unwrap().model()["annotations"].clone();
    for note in notes.as_array().unwrap() {
        assert_eq!(note["at"], "0.00025", "{note}");
        let to = note["to"].as_str().unwrap_or_default();
        assert!(["", "0.000375"].contains(&to), "{note}");
    }
    let code = session.code().to_owned();
    for part in [
        "samples at={0.00025}",
        "domain=0.000125:0.000375, samples=2",
        "domain=0.00025:0.000375, samples=50",
        "(axis cs:0.00025,",
        "/(0.000125)",
    ] {
        assert!(code.contains(part), "{part}: {code}");
    }

    let wave = |signal: &str| {
        plot(&json!([{ "id": "s1", "source": "signal", "signal": signal,
            "amplitude": "0.0002", "period": "0.0004", "from": "0", "to": "0.0008" }]))
    };
    let square = wave("square");
    let points = "(0,0.0002) (0.0002,0.0002) (0.0002,-0.0002) (0.0004,-0.0002) (0.0004,0.0002)";
    assert!(square.code().contains(points), "{}", square.code());
    let saw = wave("sawtooth");
    let points = "(0,0) (0.0002,0.0002) (0.0002,-0.0002)";
    assert!(saw.code().contains(points), "{}", saw.code());

    let mut close = plot(&json!([{ "id": "s1", "expr": "x", "from": "1.0001", "to": "1.0004" }]));
    assert!(close.set_style("xmin", &FieldValue::Text("1.0001".into())));
    assert!(close.set_style("xmax", &FieldValue::Text("1.0004".into())));
    for part in ["domain=1.0001:1.0004", "xmin=1.0001", "xmax=1.0004"] {
        assert!(close.code().contains(part), "{}", close.code());
    }
    for session in [session, square, saw, close] {
        page(session.code());
    }
}

/// diagram-b-10
#[test]
fn every_field_a_series_shows_changes_the_plot() {
    let mut session = plot(&json!([{ "id": "s1", "source": "points", "points": "1, 2\n3, 4" }]));
    let id = ["s1".to_owned()];
    let fields = {
        let (studio, drawing) = (session.studio().unwrap(), session.drawing().unwrap());
        studio.inspector(drawing, &id).unwrap().fields
    };
    let mut idle = Vec::new();
    for field in fields.iter().filter(|f| f.kind == FieldKind::Text) {
        let before = session.code().to_owned();
        session.set_field(&id, &field.id, &FieldValue::Text("7".into()));
        if session.code() == before {
            idle.push(field.id.as_str());
        }
    }
    assert!(idle.is_empty(), "these do nothing: {idle:?}");
}

/// The same for every kind of series.
#[test]
fn no_kind_of_series_shows_a_field_that_does_nothing() {
    let points = json!({ "id": "p", "source": "points", "points": "1, 2\n3, 4" });
    let id = ["s1".to_owned()];
    let fields = |session: &Session| {
        let (studio, drawing) = (session.studio().unwrap(), session.drawing().unwrap());
        studio.inspector(drawing, &id).unwrap().fields
    };
    let mut idle = Vec::new();
    for (source, more) in [
        ("function", json!({ "expr": "x^2", "from": "0", "to": "3" })),
        (
            "parametric",
            json!({ "exprX": "t", "from": "0", "to": "3" }),
        ),
        ("polar", json!({ "expr": "1+t", "from": "0", "to": "3" })),
        (
            "piecewise",
            json!({ "pieces": [{ "expr": "x", "from": "0", "to": "1" }] }),
        ),
        (
            "signal",
            json!({ "signal": "square", "from": "0", "to": "3" }),
        ),
        (
            "signal",
            json!({ "signal": "sine", "from": "0", "to": "3" }),
        ),
        ("quiver", json!({ "exprX": "1", "from": "0", "to": "3" })),
        ("points", json!({ "points": "1, 2\n3, 4" })),
        ("fit", json!({ "of": "p" })),
        ("surface", json!({ "expr": "x+y", "from": "0", "to": "3" })),
        ("histogram", json!({ "points": "1, 2, 2, 3" })),
        ("data", json!({ "file": "data.csv", "x": "x", "y": "y" })),
    ] {
        let mut series = json!({ "id": "s1", "source": source, "expr": "", "from": "", "to": "" });
        for (key, value) in more.as_object().unwrap() {
            series[key] = value.clone();
        }
        let series = json!([points, series]);
        for field in fields(&plot(&series)) {
            let mut session = plot(&series);
            let before = session.code().to_owned();
            let value = match &field.kind {
                FieldKind::Toggle => FieldValue::On(field.value != FieldValue::On(true)),
                // any option it doesn't have; the list of a fit's series can be one long
                FieldKind::Choice(options) => {
                    let now = field.value.text();
                    match options.iter().find(|(v, _)| *v != now) {
                        Some((v, _)) => FieldValue::Text(v.clone()),
                        None => continue,
                    }
                }
                FieldKind::Colour(_) => FieldValue::Text("teal".into()),
                _ if field.id == "from" => FieldValue::Text("0.5".into()),
                _ => FieldValue::Text("7".into()),
            };
            session.set_field(&id, &field.id, &value);
            if session.code() == before {
                idle.push(format!("{source} {}", field.id));
            }
        }
    }
    assert!(idle.is_empty(), "these do nothing: {idle:#?}");
}

/// diagram-b-10
#[test]
fn a_plots_series_can_be_added_from_the_canvas() {
    let session = parabola();
    let (studio, drawing) = (session.studio().unwrap(), session.drawing().unwrap());
    assert!(
        !studio.commands(drawing, &["s1".into()]).is_empty(),
        "no command for a series: none can be added, removed or changed in kind"
    );
}

// ─── structures ───

fn beam(crlf: bool) -> Session {
    drawn_file(
        DiagramLanguage::Tikz,
        Some("structures"),
        &json!({ "figures": 3 }),
        &json!({
            "nodes": [
                { "id": "A", "x": 0, "y": 0, "name": "A" },
                { "id": "B", "x": 8, "y": 0, "name": "B" }
            ],
            "parts": [
                { "id": "m", "kind": "member", "a": "A", "b": "B" },
                { "id": "s1", "kind": "support", "node": "A", "type": "pin" },
                { "id": "s2", "kind": "support", "node": "B", "type": "roller" },
                { "id": "f", "kind": "force", "on": { "member": "m", "at": 2 }, "value": 10, "angle": -90 }
            ]
        }),
        crlf,
    )
}

/// diagram-b-18
#[test]
fn a_file_with_windows_line_endings_is_drawn_like_any_other() {
    let (mut unix, mut windows) = (beam(false), beam(true));
    for session in [&mut unix, &mut windows] {
        assert!(session.set_field(&["f".into()], "value", &FieldValue::Number(20.)));
    }
    assert_eq!(windows.code().replace('\r', ""), unix.code());
}

/// diagram-a-05, diagram-b-18
#[test]
fn a_file_with_windows_line_endings_opens_on_the_canvas_and_keeps_its_endings() {
    let mut windows = beam(true);
    assert_eq!(windows.opened(), Opened::Drawn);
    assert_eq!(windows.first_tab(), Tab::Draw);
    assert!(!windows.code().contains('\r'));
    // text from a Windows clipboard is the same text
    let pasted = windows.code().replace('\n', "\r\n");
    windows.type_code(&pasted);
    assert!(!windows.is_changed() && !windows.edited_by_hand());

    assert!(windows.set_field(&["f".into()], "value", &FieldValue::Number(20.)));
    assert_eq!(windows.raw_lines(), 0, "no line of it is hand-written");
    let saved = windows.file_text();
    assert!(saved.contains("\r\n"));
    assert!(
        !saved.replace("\r\n", "").contains(['\r', '\n']),
        "every line ends as the file's did"
    );
    let again = open(&saved, "diagrams/beam.tex");
    assert_eq!(again.opened(), Opened::Drawn);
    assert_eq!(again.file_text(), saved);
}

// ─── vectors ───

fn vectors() -> Session {
    let point = |id: &str, name: &str, x: i32, y: i32| {
        json!({ "id": id, "name": name, "x": x, "y": y, "panel": "g1", "dot": true,
            "label": { "text": format!("${name}$") } })
    };
    drawn(
        DiagramLanguage::Tikz,
        Some("vectors"),
        &json!({}),
        &json!({
            "panels": [{ "id": "g1", "shift": 0 }],
            "points": [point("v1", "O", 0, 0), point("v2", "A", 4, 1), point("v3", "B", 1, 3)],
            "items": [{ "id": "i1", "kind": "vector", "a": "v1", "b": "v2" }]
        }),
    )
}

/// diagram-b-23
#[test]
fn a_coordinate_typed_by_hand_gives_way_when_its_point_is_moved() {
    let mut session = vectors();
    typed(
        &mut session,
        "\\coordinate (A) at (4,1);",
        "\\coordinate (A) at (-3, .5);",
    );
    moved(&mut session, "v2", 4., 0.);
    assert_eq!(
        lines_with(&session, "\\coordinate (A)"),
        1,
        "{}",
        session.code()
    );
}

/// diagram-b-24
#[test]
fn a_place_typed_another_way_moves_the_point() {
    let at = |session: &Session, key: &str| {
        let point = &session.drawing().unwrap().model()["points"][1];
        point[key].as_f64().unwrap()
    };
    for (place, x, y) in [
        ("30:4", 3.4641, 2.),
        ("90:2cm", 0., 2.),
        ("1cm,2", 1., 2.),
        ("15 mm, -1in", 1.5, -2.54),
        ("2*2,{sqrt(3)}", 4., 1.73205),
        ("1e1,2", 10., 2.),
    ] {
        let mut session = vectors();
        let typed_line = format!("\\coordinate (A) at ({place});");
        typed(&mut session, "\\coordinate (A) at (4,1);", &typed_line);
        let near = |a: f64, b: f64| (a - b).abs() < 1e-4;
        let (now_x, now_y) = (at(&session, "x"), at(&session, "y"));
        assert!(
            near(now_x, x) && near(now_y, y),
            "{place}: {now_x}, {now_y}"
        );
        assert!(session.code().contains(&typed_line), "{}", session.code());
        moved(&mut session, "v2", 4., -8.);
        assert_eq!(lines_with(&session, "\\coordinate (A)"), 1);
        let (x, y) = (at(&session, "x"), at(&session, "y"));
        let written = format!("\\coordinate (A) at ({},{});", num(x), num(y));
        assert!(
            session.code().contains(&written),
            "{written}\n{}",
            session.code()
        );
    }
    // what the canvas can't work out stays the code's, and says so
    for place in ["{4*cos(30)},2", "$(O)+(1,1)$", "O", "1em,2"] {
        let mut session = vectors();
        let typed_line = format!("\\coordinate (A) at ({place});");
        typed(&mut session, "\\coordinate (A) at (4,1);", &typed_line);
        assert!(near_four(at(&session, "x")), "{place}");
        assert_eq!(session.raw_lines(), 1, "{place}");
    }
}

fn near_four(x: f64) -> bool {
    (x - 4.).abs() < 1e-9
}

/// diagram-b-23
#[test]
fn a_vector_coloured_by_hand_goes_when_it_is_deleted() {
    let mut session = vectors();
    typed(
        &mut session,
        "\\draw[->] (O) -- (A);",
        "\\draw[->, red] (O) -- (A);",
    );
    if session.remove(&["i1".into()]) {
        assert_eq!(lines_with(&session, "(O) -- (A)"), 0, "{}", session.code());
    }
}

// ─── flowcharts ───

fn two_boxes() -> Session {
    let shape = |id: &str, x: i32| json!({ "id": id, "shape": "rectangle", "x": x, "y": 0, "w": 8, "h": 4, "text": "Text" });
    drawn(
        DiagramLanguage::Tikz,
        Some("tikz"),
        &json!({}),
        &json!({
            "boxes": [shape("n1", 0), shape("n2", 16)],
            "links": [{ "id": "e1", "from": "n1", "to": "n2", "fromSide": "r", "toSide": "l",
                "route": "straight", "heads": "end" }]
        }),
    )
}

/// diagram-b-27
#[test]
fn a_new_box_never_takes_the_name_of_one_kept_as_code() {
    let mut session = two_boxes();
    typed(
        &mut session,
        "align=center] (n2)",
        "align=center, fill=mine] (n2)",
    );
    session
        .gesture(&Gesture::Place {
            tool: "shape:diamond".into(),
            at: Pt::new(30., 10.),
        })
        .unwrap();
    assert_eq!(lines_with(&session, "] (n2) at"), 1, "{}", session.code());
}

/// diagram-b-27
#[test]
fn deleting_a_box_leaves_no_kept_arrow_to_it() {
    let mut session = two_boxes();
    typed(
        &mut session,
        "align=center] (n1)",
        "align=center, fill=mine] (n1)",
    );
    assert!(session.remove(&["n2".into()]));
    assert_eq!(lines_with(&session, "n2"), 0, "{}", session.code());
}

/// diagram-b-28
#[test]
fn a_flowchart_box_has_a_fill_field() {
    let session = two_boxes();
    let (studio, drawing) = (session.studio().unwrap(), session.drawing().unwrap());
    for picked in [vec!["n1".to_owned()], vec!["n1".into(), "n2".into()]] {
        let fields = studio.inspector(drawing, &picked).unwrap().fields;
        let ids: Vec<_> = fields.iter().map(|f| f.id.as_str()).collect();
        assert!(ids.contains(&"fill"), "{} picked: {ids:?}", picked.len());
    }
}

/// diagram-b-28
#[test]
fn indenting_a_flowcharts_lines_leaves_it_on_the_canvas() {
    let mut session = two_boxes();
    let boxes = session.scene().items.len();
    let code = session.code().replace("\\node", "  \\node");
    session.type_code(&code);
    session.reparse();
    assert_eq!(session.scene().items.len(), boxes);
}

/// diagram-b-28: spacing alone, in TikZ and in Typst, takes nothing off the canvas, and the next
/// change writes each line once.
#[test]
fn a_flowchart_spaced_another_way_stays_on_the_canvas() {
    let model = two_boxes().drawing().unwrap().model().clone();
    let typst = drawn(DiagramLanguage::Typst, None, &json!({}), &model);
    let tikz = [
        ("\\node[draw, ", "\t\\node [draw,"),
        ("(1,-0.5) {", "( 1, -0.5 ){"),
        ("(n1.east) -- (n2.west);", "(n1.east)--(n2.west) ;  "),
    ];
    let fletcher = [
        ("  node((1cm, ", "node( (1cm,"),
        ("name: <n2>", "name:<n2>"),
        ("edge(<n1>, <n2>, ", "edge(<n1>,<n2>,"),
    ];
    for (mut session, changes) in [(two_boxes(), tikz), (typst, fletcher)] {
        let whole = session.scene().items.len();
        for (from, to) in changes {
            typed(&mut session, from, to);
            assert_eq!(session.scene().items.len(), whole, "{}", session.code());
        }
        moved(&mut session, "n1", 0., 4.);
        for part in ["(n1) at", "(n1.east)", "name: <n1>", "edge("] {
            assert!(lines_with(&session, part) <= 1, "{}", session.code());
        }
        assert!(session.raw_lines() == 0, "{}", session.code());
    }
}

/// diagram-b-28: every line of the picture indented, and an arrow spaced another way. A canvas
/// change writes its own line again and leaves the others as typed.
#[test]
fn a_canvas_change_keeps_the_spacing_of_the_other_lines() {
    let model = two_boxes().drawing().unwrap().model().clone();
    let typst = drawn(DiagramLanguage::Typst, None, &json!({}), &model);
    let cases = [
        (
            two_boxes(),
            "\\begin{tikzpicture}",
            "\\draw[-{Stealth}] (n1.east)",
            "\\draw [-{Stealth}](n1.east)",
        ),
        (typst, "#diagram(", "edge(<n1>, ", "edge( <n1>,"),
    ];
    for (mut session, open, edge, edge_typed) in cases {
        let whole = session.scene().items.len();
        let own = session.code().to_owned();
        let (above, picture) = own.split_once(open).unwrap();
        let (picture, below) = match picture.split_once("\\end{document}") {
            Some((picture, _)) => (picture, "\\end{document}\n"),
            None => (picture, ""),
        };
        let picture = format!("{open}{picture}").replace(edge, edge_typed);
        let indented = format!("\t{}\n", picture.trim_end().replace('\n', "\n\t"));
        let code = format!("{above}{indented}{below}");
        session.type_code(&code);
        assert!(session.reparse(), "{:?}", session.paused());
        assert_eq!(
            (session.scene().items.len(), session.raw_lines()),
            (whole, 0)
        );

        moved(&mut session, "n1", 0., 4.);
        let now: Vec<&str> = session.code().lines().collect();
        assert_eq!(now.len(), code.lines().count(), "{}", session.code());
        let changed: Vec<_> = code.lines().zip(&now).filter(|(a, b)| a != *b).collect();
        assert_eq!(changed.len(), 1, "only n1's own line: {changed:?}");
        // it reads back as it stands
        let now = session.code().to_owned();
        assert!(session.reparse());
        assert_eq!(session.code(), now);
        // and Redraw writes the studio's own spacing
        moved(&mut session, "n1", 0., -4.);
        session.redraw();
        assert_eq!(session.code(), own);
    }
}

/// diagram-b-28
#[test]
fn a_fill_typed_in_the_code_is_on_the_canvas() {
    for colour in ["yellow", "red!20", "#ffee00"] {
        let mut session = two_boxes();
        let whole = session.scene().items.len();
        let written = crate::studios::kit::tikz_colour(colour);
        let line = format!("align=center, fill={written}] (n1)");
        typed(&mut session, "align=center] (n1)", &line);
        assert_eq!(session.scene().items.len(), whole, "{}", session.code());
        assert_eq!(
            session.drawing().unwrap().model()["boxes"][0]["fill"],
            colour
        );
        // as typed while the box is as it was, then once, in the studio's own order
        moved(&mut session, "n2", 0., 4.);
        assert!(session.code().contains(&line), "{}", session.code());
        moved(&mut session, "n1", 0., 4.);
        assert_eq!(
            lines_with(&session, &format!("rectangle, fill={written}, ")),
            1
        );
        assert_eq!(
            (lines_with(&session, "(n1) at"), session.raw_lines()),
            (1, 0)
        );
    }
}

/// B-328: names the studio doesn't write itself, in TikZ and in Typst.
#[test]
fn a_look_typed_by_name_is_on_the_canvas() {
    let model = two_boxes().drawing().unwrap().model().clone();
    let typst = || drawn(DiagramLanguage::Typst, None, &json!({}), &model);
    let tikz = [
        (
            "rectangle, ",
            "rectangle, fill=RoyalBlue, ",
            "fill",
            json!("RoyalBlue"),
        ),
        (
            "draw, ",
            "draw=OliveGreen!50, ",
            "stroke",
            json!("OliveGreen!50"),
        ),
        ("rectangle, ", "rectangle, thick, ", "width", json!(0.8)),
    ];
    let fletcher = [
        (
            "name: <n1>",
            "fill: yellow, name: <n1>",
            "fill",
            json!("#ffdc00"),
        ),
        (
            "name: <n1>",
            "name: <n1>, fill: red",
            "fill",
            json!("#ff4136"),
        ),
        (
            "name: <n1>",
            "stroke: blue, name: <n1>",
            "stroke",
            json!("#0074d9"),
        ),
        (
            "name: <n1>",
            "stroke: 1pt + blue, name: <n1>",
            "stroke",
            json!("#0074d9"),
        ),
        ("name: <n1>", "stroke: 2pt, name: <n1>", "width", json!(2.0)),
        (
            "name: <n1>",
            "stroke: (paint: green, dash: \"dashed\"), name: <n1>",
            "stroke",
            json!("#2ecc40"),
        ),
    ];
    let cases = tikz.map(|c| (two_boxes(), c));
    for (mut session, (from, to, field, value)) in
        cases.into_iter().chain(fletcher.map(|c| (typst(), c)))
    {
        let whole = session.scene().items.len();
        typed(&mut session, from, to);
        assert_eq!(session.raw_lines(), 0, "{to}");
        assert_eq!(session.scene().items.len(), whole, "{to}");
        let model = session.drawing().unwrap().model().clone();
        assert_eq!(model["boxes"][0][field], value, "{to}");
        // as typed until its own box changes
        moved(&mut session, "n2", 0., 4.);
        assert!(session.code().contains(to), "{}", session.code());
        moved(&mut session, "n1", 0., 4.);
        let model = session.drawing().unwrap().model().clone();
        assert_eq!(model["boxes"][0][field], value, "{to}");
        assert_eq!(lines_with(&session, "n1"), 2, "{}", session.code());
    }
    for (mut session, from, to) in [
        (two_boxes(), "\\draw[", "\\draw[very thick, "),
        (typst(), "\"->\")", "\"->\", stroke: 1.2pt)"),
    ] {
        typed(&mut session, from, to);
        assert_eq!(session.raw_lines(), 0, "{to}");
        assert_eq!(session.drawing().unwrap().model()["links"][0]["width"], 1.2);
    }
}

/// diagram-b-28: fill, line colour, dashes and thickness, for one item and for many at once, in
/// TikZ and in Typst.
#[test]
fn a_flowcharts_look_is_set_for_one_or_many() {
    let text = |t: &str| FieldValue::Text(t.into());
    let model = two_boxes().drawing().unwrap().model().clone();
    let typst = drawn(DiagramLanguage::Typst, None, &json!({}), &model);
    let all: Vec<String> = ["n1", "n2", "e1"].map(String::from).into();
    for (mut session, fill, line) in [
        (
            two_boxes(),
            "fill=blue!15",
            "draw=red, dashed, line width=0.8pt",
        ),
        (
            typst,
            "fill: rgb(\"#d9d9ff\")",
            "stroke: (paint: rgb(\"#ff0000\"), thickness: 0.8pt",
        ),
    ] {
        let value = |session: &Session, picked: &[String], id: &str| {
            let studio = session.studio().unwrap();
            let fields = studio
                .inspector(session.drawing().unwrap(), picked)
                .unwrap()
                .fields;
            fields
                .into_iter()
                .find(|f| f.id == id)
                .map(|f| f.value.text())
        };
        assert!(session.set_field(&all[..1], "fill", &text("blue!15")));
        assert_eq!(
            value(&session, &all[..1], "fill").as_deref(),
            Some("blue!15")
        );
        // two boxes that differ choose neither
        let both = value(&session, &all[..2], "fill").unwrap();
        assert!(!both.is_empty() && both != "blue!15");
        assert_eq!(
            value(&session, &all[2..], "fill"),
            None,
            "an arrow has no fill"
        );
        for (field, to) in [
            ("fill", "blue!15"),
            ("stroke", "red"),
            ("dash", "dashed"),
            ("width", "0.8"),
        ] {
            assert!(session.set_field(&all, field, &text(to)), "{field}");
            assert_eq!(value(&session, &all, field).as_deref(), Some(to), "{field}");
        }
        assert_eq!(lines_with(&session, fill), 2, "{}", session.code());
        if line.starts_with("draw") {
            assert_eq!(lines_with(&session, "dashed, line width=0.8pt"), 3);
        } else {
            assert_eq!(lines_with(&session, line), 3, "{}", session.code());
            assert_eq!(lines_with(&session, "\"-->\""), 1);
        }
        // what it wrote reads back to the same drawing, names of colours included
        let json = |s: &Session| crate::format::js_json(s.drawing().unwrap().model());
        let (code, model) = (session.code().to_owned(), json(&session));
        session.type_code(&format!("{code} "));
        session.type_code(&code);
        assert!(session.reparse());
        assert_eq!(json(&session), model);
        assert_eq!(session.raw_lines(), 0);
        for (field, to) in [
            ("fill", ""),
            ("stroke", ""),
            ("dash", "solid"),
            ("width", ""),
        ] {
            assert!(session.set_field(&all, field, &text(to)), "{field}");
        }
        for word in ["blue", "d9d9ff", "red", "ff0000", "dashed", "-->", "0.8pt"] {
            assert_eq!(lines_with(&session, word), 0, "{word}: {}", session.code());
        }
        assert!(!session.set_field(&all, "fill", &text("RoyalBlue")));
    }
}

/// diagram-b-28
#[test]
fn a_flowchart_boxs_size_is_in_centimetres() {
    let mut session = two_boxes();
    let studio = session.studio().unwrap();
    let fields = studio
        .inspector(session.drawing().unwrap(), &["n1".into()])
        .unwrap()
        .fields;
    let width = fields.iter().find(|f| f.id == "w").unwrap();
    assert_eq!(
        (width.label.as_str(), &width.value),
        ("Width (cm)", &FieldValue::Number(2.))
    );
    assert!(session.set_field(&["n1".into()], "w", &FieldValue::Number(3.)));
    assert_eq!(
        lines_with(&session, "minimum width=3cm"),
        1,
        "{}",
        session.code()
    );
}

/// The same for a circuit's lines and a commutative diagram's.
#[test]
fn indenting_a_circuit_or_a_square_leaves_it_on_the_canvas() {
    for id in ["rc-ladder", "commutative-square"] {
        let mut session = starter(id);
        let whole = session.scene().items.len();
        let (above, picture) = session.code().split_once("\\begin{document}\n").unwrap();
        let lines: Vec<&str> = picture.lines().collect();
        let (last, first) = (lines.len() - 2, lines[0]);
        let inside = lines[1..last].join(" \n\t");
        let code = format!(
            "{above}\\begin{{document}}\n{first}\n\t{inside}\n{}\n{}\n",
            lines[last],
            lines[last + 1]
        );
        session.type_code(&code);
        session.reparse();
        assert_eq!(
            session.scene().items.len(),
            whole,
            "{id}: {}",
            session.code()
        );
    }
}

// ─── a line changed by hand, then by the canvas ───

/// diagram-a-15, diagram-b-09, diagram-b-23: what was typed into a line stays in it when the
/// canvas changes the same line, and the line is there once.
#[test]
fn what_was_typed_into_a_line_stays_when_the_canvas_changes_the_line() {
    let mut session = starter("commutative-square");
    typed(
        &mut session,
        "\\arrow[r, \"f\"]",
        "\\arrow[r, \"f\" description]",
    );
    set(&mut session, "c2", "text", "B'");
    let row = "A \\arrow[r, \"f\" description] \\arrow[d, \"g\"'] & B' \\arrow[d, \"h\"] \\\\\n";
    assert!(session.code().contains(row), "{}", session.code());

    let mut session = parabola();
    typed(&mut session, "samples=100", "samples=100, very thick");
    set(&mut session, "s1", "expr", "x^3");
    let plot = "\\addplot+[domain=0:3, samples=100, very thick, no markers] {x^3};\n";
    assert!(session.code().contains(plot), "{}", session.code());
    typed(&mut session, "grid=major", "grid=major, clip=false");
    assert!(session.set_style("title", &FieldValue::Text("T".into())));
    let code = session.code();
    assert!(code.contains("title={T}") && code.contains("clip=false") && code.contains(plot));

    let mut session = vectors();
    typed(
        &mut session,
        "\\coordinate (A) at (4,1);",
        "\\coordinate (A) at (-3, .5);",
    );
    typed(
        &mut session,
        "\\draw[->] (O) -- (A);",
        "% mine\n  \\draw[->, red] (O) -- (A);",
    );
    moved(&mut session, "v2", 4., 0.);
    set(&mut session, "v2", "name", "Z");
    let code = session.code();
    assert!(code.contains("\\coordinate (Z) at (1, .5);\n"), "{code}");
    assert!(code.contains("% mine\n  \\draw[->, red] (O) -- (Z);\n"));
    // the vector goes, the note typed above it stays, and the code still reads back
    assert!(session.remove(&["i1".into()]));
    assert_eq!(lines_with(&session, "(O) -- "), 0, "{}", session.code());
    assert_eq!(lines_with(&session, "% mine"), 1);
    let written = session.code().to_owned();
    session.reparse();
    assert_eq!(session.code(), written);
    assert!(session.can_draw());
}
