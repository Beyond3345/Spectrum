//! Code ↔ canvas on the minimal mode, and the plan's done check: a 2.8 file that nothing changed
//! is written back byte for byte, and a hand-edited body opens in code mode.

mod hand_edits;
mod plot_form;
mod plot_maths;

use super::*;
use crate::format::tests::fixtures;
use crate::scene::Pt;
use crate::studios::built_in;
use std::path::Path;

fn open(text: &str, path: &str) -> Session {
    Session::open(
        text,
        DiagramLanguage::from_path(Path::new(path)),
        &built_in(),
        CodeContext::default(),
    )
}

fn flowchart() -> String {
    fixtures()
        .into_iter()
        .find(|(p, _)| p == "figures/diagram-1.tex")
        .map(|(_, text)| text)
        .unwrap()
}

#[test]
fn every_2_8_file_round_trips_byte_for_byte_when_nothing_changed() {
    let studios = built_in();
    let starters = crate::catalogue::starters().iter().map(|s| {
        (
            crate::catalogue::path_for(s, "x"),
            s.file_text().unwrap().to_owned(),
        )
    });
    for (path, text) in fixtures().into_iter().chain(starters) {
        let session = open(&text, &path);
        // circuits from before every style key was written are written again on opening, as 2.8
        // did: only the picture's options and its \ctikzset line change (and a label and value
        // that met a voltage on their side go to the other as two lines)
        if path.starts_with("figures/circuit-") {
            assert!(session.is_changed(), "{path}: saved once more");
            assert!(!session.edited_by_hand(), "{path}");
            let body = |code: &str| -> Vec<String> {
                code.lines()
                    .filter(|l| {
                        !l.starts_with("\\begin{circuitikz}[") && !l.starts_with("\\ctikzset{")
                    })
                    .map(|l| {
                        l.replace(
                            "l={$R_1$}, a={\\SI{4.7}{\\kilo\\ohm}}",
                            "l2 halign=c, l2 valign=b, l2^={$R_1$} and {\\SI{4.7}{\\kilo\\ohm}}",
                        )
                    })
                    .collect()
            };
            let was = read_diagram_file(&text).code;
            assert_eq!(body(session.code()), body(&was), "{path}");
            assert_eq!(
                read_diagram_file(&session.file_text())
                    .drawing
                    .map(|d| d.version()),
                Some(1),
                "{path}"
            );
        } else if path == "figures/structure-rc.tex" {
            // written by the release candidate before labels were kept clear: opening rewrites
            // only its \node lines and marks it changed (2.8's needsSave)
            assert!(session.is_changed(), "{path}: saved once more");
            assert!(!session.edited_by_hand(), "{path}");
            let was = read_diagram_file(&text).code;
            assert_eq!(
                session.code().lines().count(),
                was.lines().count(),
                "{path}"
            );
            let changed: Vec<_> = session
                .code()
                .lines()
                .zip(was.lines())
                .filter(|(a, b)| a != b)
                .collect();
            assert!(!changed.is_empty(), "{path}");
            assert!(
                changed
                    .into_iter()
                    .all(|(a, _)| a.trim_start().starts_with("\\node")),
                "{path}"
            );
        } else if path == "figures/plot-1.tex" {
            // older 2.8 fixture wrote \addlegendentry{}\n...\addlegendentry{Run}; 2.8.1's code.ts
            // writes mixed legends with \legend{,{Run}}
            assert!(session.is_changed(), "{path}: saved once more");
            assert!(!session.edited_by_hand(), "{path}");
            let was = read_diagram_file(&text).code;
            let expected = was
                .replace("\\addlegendentry{}\n", "")
                .replace("\\addlegendentry{Run}", "\\legend{,{Run}}");
            assert_eq!(session.code(), expected, "{path}");
        } else if path == "figures/flow-1.typ" || path == "figures/flow-old.typ" {
            // 2.0's fletcher writer, before 2.8.1 wrote `diamond.with(fit: 0)`, a box's dash and
            // an angled arrow's corner point: the picture is written once more on opening (2.8's
            // needsSave), as circuits from before every style key were. The drawing is unchanged.
            assert!(session.is_changed(), "{path}: saved once more");
            assert!(!session.edited_by_hand(), "{path}");
            let drawing = read_diagram_file(&text).drawing.unwrap();
            let saved = session.file_text();
            assert_eq!(
                read_diagram_file(&saved).drawing.unwrap(),
                drawing,
                "{path}: the drawing is kept"
            );
            assert!(
                session.code().contains("diamond.with(fit: 0)"),
                "{path}: 2.8.1's writing"
            );
            // and what it writes is stable: opening that again changes nothing
            let again = open(&saved, &path);
            assert!(!again.is_changed(), "{path}: stable once written");
            assert_eq!(again.file_text(), saved, "{path}");
        } else {
            assert!(!session.is_changed(), "{path}: opening changes nothing");
            assert_eq!(session.file_text(), text, "{path}");
        }
        // with its studio built it opens on the canvas, otherwise as code with its last line kept
        let drawing = read_diagram_file(&text).drawing.unwrap();
        let drawn = studios.for_drawing(&drawing).is_some();
        // N18: every 2.8.1 mode (circuits, structures, forms, vectors, tikz-cd, pgfplots, plain
        // TikZ, fletcher, Mermaid) opens in its parent studio
        assert!(drawn, "{path}: {} has a studio", drawing.mode());
        assert_eq!(
            session.first_tab(),
            if drawn { Tab::Draw } else { Tab::Code },
            "{path}"
        );
        assert_eq!(
            session.opened(),
            if drawn {
                Opened::Drawn
            } else {
                Opened::NoStudio
            },
            "{path}"
        );
    }
}

#[test]
fn a_hand_edited_body_opens_in_code_mode_with_its_lines_kept() {
    let edited = flowchart().replace(
        "\\end{tikzpicture}",
        "\\draw[red] (0,0) -- (1,1);\n\\end{tikzpicture}",
    );
    let mut session = open(&edited, "diagrams/diagram-1.tex");
    assert_eq!(
        (session.opened(), session.first_tab()),
        (Opened::Edited, Tab::Code)
    );
    assert!(session.edited_by_hand());
    assert_eq!(session.raw_lines(), 1);
    assert!(session.can_draw(), "it still reads back onto the canvas");
    assert_eq!(session.scene().items.len(), 10);
    assert_eq!(session.file_text(), edited, "and is written back as it was");
    // a change on the canvas writes the code again around the kept line
    session
        .gesture(&Gesture::Move {
            ids: vec!["n1".into()],
            dx: 4.,
            dy: 0.,
        })
        .unwrap();
    assert!(session.code().contains("(n1) at (2,-0.5)"));
    assert!(
        session
            .code()
            .contains("\\draw[red] (0,0) -- (1,1);\n\\end{tikzpicture}")
    );
    let saved = session.file_text();
    assert!(
        read_diagram_file(&saved).edited,
        "2.8 reads it as edited and keeps the line"
    );
    assert_eq!(open(&saved, "diagrams/diagram-1.tex").raw_lines(), 1);
    // Redraw from the canvas drops the hand-written line
    session.redraw();
    assert!(!session.edited_by_hand() && !session.code().contains("\\draw[red]"));
    assert!(!read_diagram_file(&session.file_text()).edited);
}

#[test]
fn the_canvas_writes_the_code_and_the_code_draws_the_canvas() {
    let mut session = open(&flowchart(), "diagrams/diagram-1.tex");
    assert_eq!(session.first_tab(), Tab::Draw);
    // canvas → code
    let placed = session
        .gesture(&Gesture::Place {
            tool: "shape:rectangle".into(),
            at: Pt::new(40., 2.),
        })
        .unwrap();
    assert_eq!(placed, ["n7"]);
    assert!(session.is_changed() && !session.edited_by_hand());
    assert!(session.code().contains("(n7) at (10,-0.5) {Text};"));
    let saved = session.file_text();
    assert!(!read_diagram_file(&saved).edited, "as drawn");
    // code → canvas: a label typed in Code shows on the canvas, and it is still as drawn
    let typed = session.code().replace("{Text};", "{Ship it};");
    session.type_code(&typed);
    assert!(session.reparse());
    assert_eq!(
        session.drawing().unwrap().model()["boxes"][6]["text"],
        "Ship it"
    );
    assert!(!session.edited_by_hand(), "the drawing writes exactly this");
    // a new node pasted into the code lands on the canvas
    let pasted = typed.replace(
        "\\draw[-{Stealth}] (n1.south)",
        "\\node[draw, circle, minimum size=1cm, align=center] (n9) at (12,-2) {};\n\\draw[-{Stealth}] (n1.south)",
    );
    session.type_code(&pasted);
    assert!(session.reparse());
    assert_eq!(session.scene().items.len(), 12);
    assert_eq!(session.raw_lines(), 0);
}

#[test]
fn code_that_does_not_parse_pauses_the_canvas_on_its_last_scene() {
    let mut session = open(&flowchart(), "diagrams/diagram-1.tex");
    let scene = session.scene();
    let broken = session.code().replace("{Start};", "{Start;");
    session.type_code(&broken);
    assert!(!session.reparse());
    assert!(session.paused().is_some() && !session.can_draw());
    assert_eq!(session.scene(), scene, "the last valid scene stays");
    assert_eq!(
        session.gesture(&Gesture::Move {
            ids: vec!["n1".into()],
            dx: 1.,
            dy: 0.
        }),
        None
    );
    // what was typed is what is saved, with the drawing's line under it
    let saved = session.file_text();
    assert!(saved.starts_with(&broken) && read_diagram_file(&saved).edited);
    // fixed again, the canvas follows
    session.type_code(&broken.replace("{Start;", "{Go};"));
    assert!(session.reparse() && session.can_draw());
    assert_eq!(session.drawing().unwrap().model()["boxes"][0]["text"], "Go");
}

/// diagram-a-21: the canvas acts in the quarter second before the typing is read back.
#[test]
fn a_canvas_change_right_after_typing_keeps_what_was_typed() {
    let nudge = Gesture::Move {
        ids: vec!["n1".into()],
        dx: 4.,
        dy: 0.,
    };
    let text_of = |session: &Session, n: usize| {
        session.drawing().unwrap().model()["boxes"][n]["text"].clone()
    };
    let mut session = open(&flowchart(), "diagrams/diagram-1.tex");
    let first = session.code().to_owned();
    let typed = first.replace("{Start};", "{Go};");
    assert_ne!(typed, first);
    session.type_code(&typed);
    session.gesture(&nudge).unwrap();
    assert!(session.code().contains("{Go};"), "{}", session.code());
    assert_eq!(text_of(&session, 0), "Go");
    // the move and the typing are a step each
    assert!(session.undo());
    assert_eq!(session.code(), typed);
    assert!(session.undo());
    assert_eq!(session.code(), first);

    // a copy takes the item as it was typed, and Undo right after typing takes the typing back
    session.type_code(&typed);
    let clip = session.copy(&["n1".into()]).unwrap();
    assert_eq!(session.paste(&clip), ["n7"]);
    assert_eq!(text_of(&session, 6), "Go");
    session.commit();
    let before = session.code().to_owned();
    session.type_code(&before.replace("{Go};", "{Went};"));
    assert!(session.undo());
    assert_eq!(session.code(), before);

    // typing that doesn't read back isn't written over: the canvas waits, as it would have
    let broken = before.replace("{Go};", "{Go;");
    session.type_code(&broken);
    assert_eq!(session.gesture(&nudge), None);
    assert_eq!(session.paste(&clip), Vec::<String>::new());
    assert_eq!(session.code(), broken);
    assert!(session.paused().is_some());
}

#[test]
fn a_hand_written_preamble_stays_and_loads_nothing_twice() {
    let edited = flowchart()
        .replace("\\usepackage{tikz}\n", "\\usepackage{tikz}\n\\usepackage[dvipsnames]{xcolor}\n\\tikzset{every node/.style={font=\\small}}\n");
    let mut session = open(&edited, "diagrams/diagram-1.tex");
    assert_eq!(session.raw_lines(), 2);
    session
        .gesture(&Gesture::Move {
            ids: vec!["n1".into()],
            dx: 4.,
            dy: 0.,
        })
        .unwrap();
    let code = session.code();
    assert_eq!(code.matches("\\usepackage{tikz}").count(), 1);
    assert!(code.contains("\\usepackage[dvipsnames]{xcolor}\n\\tikzset{every node/.style={font=\\small}}\n\\begin{document}"));
    assert_eq!(session.loads().0, ["tikz", "amssymb", "xcolor"]);
}

#[test]
fn undo_and_redo_step_through_the_drawing() {
    let mut session = open(&flowchart(), "diagrams/diagram-1.tex");
    let first = session.code().to_owned();
    assert!(!session.can_undo());
    session
        .gesture(&Gesture::Move {
            ids: vec!["n1".into()],
            dx: 4.,
            dy: 0.,
        })
        .unwrap();
    session
        .gesture(&Gesture::Move {
            ids: vec!["n1".into()],
            dx: 4.,
            dy: 0.,
        })
        .unwrap();
    session.commit();
    let moved = session.code().to_owned();
    session.remove(&["n6".into()]);
    assert!(session.can_undo());
    assert!(session.undo());
    assert_eq!(
        session.code(),
        moved,
        "the delete undone; the drag was one step"
    );
    assert!(session.undo());
    assert_eq!(session.code(), first);
    assert!(!session.undo() && session.can_redo());
    assert!(session.redo());
    assert_eq!(session.code(), moved);
}

#[test]
fn copy_paste_and_delete_go_through_the_studio() {
    let mut session = open(&flowchart(), "diagrams/diagram-1.tex");
    let clip = session.copy(&["n1".into()]).unwrap();
    assert_eq!(session.paste(&clip), ["n7"]);
    assert!(session.remove(&["n7".into()]));
    assert!(!session.remove(&[]));
    assert_eq!(session.copy(&[]), None);
}

#[test]
fn files_with_no_drawing_open_as_code_unless_a_studio_knows_them() {
    let plain = "\\documentclass{standalone}\n\\begin{document}\nHello\n\\end{document}\n";
    let mut session = open(plain, "diagrams/hello.tex");
    assert_eq!(
        (session.opened(), session.first_tab(), session.drawable()),
        (Opened::Code, Tab::Code, false)
    );
    assert_eq!(session.file_text(), plain);
    session.type_code("\\documentclass{standalone}\n\\begin{document}\nHi\n\\end{document}\n");
    assert!(!session.reparse());
    assert_eq!(
        session.file_text(),
        session.code(),
        "no last line is added to plain code"
    );
    // a flowchart from elsewhere, with no last line: onto the canvas, the file untouched
    let read = read_diagram_file(&flowchart());
    let session = open(&read.code, "diagrams/pasted.tex");
    assert!(session.drawable() && !session.is_changed());
    assert_eq!(session.scene().items.len(), 10);
    // a damaged last line stays where it is
    let damaged = format!("{plain}% spectrum-diagram v1 bm90IGpzb24= 0123456789abcdef\n");
    assert_eq!(open(&damaged, "diagrams/hello.tex").file_text(), damaged);
}

#[test]
fn typed_values_are_siunitx_by_default() {
    let on = Drawing::new(
        DiagramLanguage::Tikz,
        Some("circuitikz"),
        serde_json::json!({ "siUnits": true })
            .as_object()
            .cloned()
            .unwrap(),
        serde_json::json!({}),
        &[],
    );
    let off = Drawing::new(
        DiagramLanguage::Tikz,
        Some("circuitikz"),
        serde_json::Map::new(),
        serde_json::json!({}),
        &[],
    );
    let typed = FieldValue::Text("10 kΩ".into());
    assert_eq!(
        written_value(&FieldKind::Value, &typed, &on),
        FieldValue::Text("\\qty{10}{\\kilo\\ohm}".into())
    );
    assert_eq!(
        written_value(&FieldKind::Value, &typed, &off),
        typed,
        "off: as typed"
    );
    assert_eq!(
        written_value(&FieldKind::Text, &typed, &on),
        typed,
        "a name is never a value"
    );
    let verbatim = FieldValue::Text("\\qty{10}{\\kilo\\ohm}".into());
    assert_eq!(written_value(&FieldKind::Value, &verbatim, &on), verbatim);
}
