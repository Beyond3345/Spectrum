//! The minimal Graphs & Flow mode against 2.8's own files: its writer line for line, its reader
//! back to the same model, and what it leaves for 9e opening as code.

use super::*;
use crate::format::{drawn_text, read_diagram_file, with_last_line};
use crate::scene::Pt;
use crate::studio::Anchor;

fn fixture(path: &str) -> String {
    crate::format::tests::fixtures()
        .into_iter()
        .find(|(p, _)| p == path)
        .map(|(_, text)| text)
        .unwrap()
}

fn picture(code: &str) -> &str {
    let from = code.find("\\begin{document}\n").unwrap() + "\\begin{document}\n".len();
    &code[from..code.rfind("\\end{document}").unwrap()]
}

fn written(drawing: &Drawing) -> String {
    let code = Graphs
        .to_code(drawing, &[], &CodeContext::default())
        .unwrap();
    drawn_text(DiagramLanguage::Tikz, &code)
}

/// 2.8's compat check for the flowchart: its mode writes the same text, and the same file.
#[test]
fn the_2_0_flowchart_is_written_as_2_8_writes_it() {
    let text = fixture("figures/diagram-1.tex");
    let read = read_diagram_file(&text);
    let drawing = read.drawing.unwrap();
    assert!(Graphs.draws(&drawing));
    assert_eq!(written(&drawing), read.code);
    assert_eq!(Graphs.version(&drawing), 1);
    assert_eq!(
        with_last_line(&drawing.kept(1), &read.code, &read.code),
        text
    );
}

#[test]
fn the_flowchart_starters_are_written_as_2_8_writes_them() {
    for id in ["flowchart", "decision-flowchart"] {
        let starter = crate::catalogue::starter(id).unwrap();
        let text = starter.file_text().unwrap();
        let read = read_diagram_file(text);
        let drawing = read.drawing.unwrap();
        assert!(Graphs.draws(&drawing), "{id}");
        assert_eq!(written(&drawing), read.code, "{id}");
        // what 2.8 saves it as once opened: terminals and label sides are 2.5's, version 5
        let version = Graphs.version(&drawing);
        assert_eq!(version, if id == "flowchart" { 1 } else { 5 }, "{id}");
    }
}

#[test]
fn what_9e_adds_opens_as_code_until_then() {
    for id in [
        "state-machine",
        "feedback-loop",
        "swimlane",
        "model-architecture",
    ] {
        let drawing = crate::catalogue::starter(id).unwrap().drawing().unwrap();
        assert!(!Graphs.draws(&drawing), "{id}");
        assert!(matches!(
            Graphs.to_code(&drawing, &[], &CodeContext::default()),
            Err(StudioError::Unsupported(_))
        ));
    }
    let typst = crate::catalogue::starter("flowchart-typst")
        .unwrap()
        .drawing()
        .unwrap();
    assert!(!Graphs.draws(&typst), "fletcher is 9e's");
}

/// Code → canvas: the code 2.8 wrote reads back to the model it came from.
#[test]
fn its_own_code_reads_back_to_the_same_model() {
    for text in [
        fixture("figures/diagram-1.tex"),
        crate::catalogue::starter("decision-flowchart")
            .unwrap()
            .file_text()
            .unwrap()
            .to_owned(),
    ] {
        let read = read_diagram_file(&text);
        let drawing = read.drawing.unwrap();
        let parsed = Graphs
            .parse(picture(&read.code), DiagramLanguage::Tikz, Some(&drawing))
            .unwrap();
        assert!(parsed.raw.is_empty(), "{:?}", parsed.raw);
        assert_eq!(
            crate::format::js_json(&parsed.model),
            crate::format::js_json(drawing.model())
        );
    }
}

#[test]
fn lines_it_does_not_read_are_kept_where_they_were() {
    let read = read_diagram_file(&fixture("figures/diagram-1.tex"));
    let drawing = read.drawing.unwrap();
    let edited = picture(&read.code)
        .replace(
            "\\begin{tikzpicture}\n",
            "\\begin{tikzpicture}[scale=1.2]\n% my note\n",
        )
        .replace(
            "\\draw[dotted] (n5.south) -- (n6.north);\n",
            "\\draw[dotted] (n5.south) -- (n6.north);\n\\draw[red, thick] (0,0) circle (3pt);\n",
        )
        .replace("{Start};", "{Start here};");
    let parsed = Graphs
        .parse(&edited, DiagramLanguage::Tikz, Some(&drawing))
        .unwrap();
    assert_eq!(
        parsed
            .raw
            .iter()
            .map(|b| (&b.anchor, b.text.as_str()))
            .collect::<Vec<_>>(),
        [
            (&Anchor::In("<".into()), "\\begin{tikzpicture}[scale=1.2]\n"),
            (&Anchor::In(String::new()), "% my note\n"),
            (
                &Anchor::In("e4".into()),
                "\\draw[red, thick] (0,0) circle (3pt);\n"
            ),
        ]
    );
    assert_eq!(
        parsed.model["boxes"][0]["text"], "Start here",
        "a label edited in code is read"
    );
    // written again, every kept line is back in its place and nothing else moved
    let mut again = drawing.clone();
    again.set_model(parsed.model);
    let code = Graphs
        .to_code(&again, &parsed.raw, &CodeContext::default())
        .unwrap();
    assert_eq!(code.body, edited);
}

#[test]
fn a_line_changed_by_hand_is_kept_rather_than_rewritten() {
    let read = read_diagram_file(&fixture("figures/diagram-1.tex"));
    let drawing = read.drawing.unwrap();
    // a node with an option this studio doesn't write: the whole line stays the user's
    let edited =
        picture(&read.code).replace("\\node[draw, ellipse,", "\\node[draw, ellipse, thick,");
    let parsed = Graphs
        .parse(&edited, DiagramLanguage::Tikz, Some(&drawing))
        .unwrap();
    assert_eq!(
        parsed.model["boxes"].as_array().unwrap().len(),
        5,
        "n5 is no longer the canvas's"
    );
    // and the arrow from it, which has no box to start from now
    let kept: String = parsed.raw.iter().map(|b| b.text.as_str()).collect();
    assert!(kept.contains("thick,") && kept.contains("(n5.south) -- (n6.north)"));
    let mut again = drawing.clone();
    again.set_model(parsed.model);
    assert_eq!(
        Graphs
            .to_code(&again, &parsed.raw, &CodeContext::default())
            .unwrap()
            .body,
        edited
    );
}

#[test]
fn code_that_cannot_be_read_says_where() {
    let broken = "\\begin{tikzpicture}\n\\node[draw] (a) at (0,0) {x;\n\\end{tikzpicture}\n";
    let error = Graphs
        .parse(broken, DiagramLanguage::Tikz, None)
        .unwrap_err();
    assert_eq!(error.line, Some(3));
    assert!(
        Graphs
            .parse("\\node (a) {x};\n", DiagramLanguage::Tikz, None)
            .is_err()
    );
    assert!(Graphs.parse("x", DiagramLanguage::Typst, None).is_err());
}

#[test]
fn it_knows_its_own_code_without_a_drawing() {
    let read = read_diagram_file(&fixture("figures/diagram-1.tex"));
    assert_eq!(
        Graphs.recognises(picture(&read.code), DiagramLanguage::Tikz),
        Some("tikz")
    );
    let plot = read_diagram_file(&fixture("figures/plot-1.tex"));
    assert_eq!(
        Graphs.recognises(picture(&plot.code), DiagramLanguage::Tikz),
        None
    );
}

fn empty() -> Drawing {
    Drawing::new(
        DiagramLanguage::Tikz,
        Some("tikz"),
        serde_json::Map::new(),
        Graphs.empty_model("tikz").unwrap(),
        &[],
    )
}

#[test]
fn placing_connecting_and_moving_on_the_canvas() {
    let mut drawing = empty();
    let place = |drawing: &mut Drawing, tool: &str, x: f32, y: f32| {
        Graphs
            .gesture(
                drawing,
                &Gesture::Place {
                    tool: tool.into(),
                    at: Pt::new(x, y),
                },
            )
            .unwrap()
    };
    assert_eq!(place(&mut drawing, "shape:rectangle", 4., 2.), ["n1"]);
    assert_eq!(place(&mut drawing, "shape:diamond", 4., 12.), ["n2"]);
    assert_eq!(
        Graphs.gesture(
            &mut drawing,
            &Gesture::Place {
                tool: "part:resistor".into(),
                at: Pt::default()
            }
        ),
        None
    );
    let link = Graphs
        .gesture(
            &mut drawing,
            &Gesture::Connect {
                from: "n1".into(),
                to: "n2".into(),
                from_port: None,
                to_port: None,
            },
        )
        .unwrap();
    assert_eq!(link, ["e1"]);
    assert_eq!(
        Graphs.gesture(
            &mut drawing,
            &Gesture::Connect {
                from: "n1".into(),
                to: "n1".into(),
                from_port: None,
                to_port: None
            }
        ),
        None
    );
    Graphs
        .gesture(
            &mut drawing,
            &Gesture::Move {
                ids: vec!["n2".into()],
                dx: 10.,
                dy: 0.,
            },
        )
        .unwrap();
    assert_eq!(
        written(&drawing),
        "\\documentclass[border=2pt]{standalone}\n\\usepackage{tikz}\n\\usetikzlibrary{shapes.geometric,arrows.meta,positioning}\n\\begin{document}\n\\begin{tikzpicture}\n\\node[draw, rectangle, minimum width=2cm, minimum height=1cm, align=center] (n1) at (1,-0.5) {Text};\n\\node[draw, diamond, aspect=1.333, minimum width=2cm, minimum height=1.5cm, align=center] (n2) at (3.5,-3) {Text};\n\\draw[-{Stealth}] (n1.south) -- (n2.north);\n\\end{tikzpicture}\n\\end{document}\n"
    );
    let scene = Graphs.scene(&drawing);
    assert_eq!(
        scene
            .items
            .iter()
            .map(|i| i.id.as_str())
            .collect::<Vec<_>>(),
        ["n1", "n2", "e1"]
    );
    assert_eq!(scene.item("n1").unwrap().ports.len(), 4);
    assert!(scene.item("e1").unwrap().line);
}

#[test]
fn names_are_fields_and_follow_into_the_code() {
    let mut drawing = empty();
    Graphs.gesture(
        &mut drawing,
        &Gesture::Place {
            tool: "shape:terminal".into(),
            at: Pt::new(4., 2.),
        },
    );
    let selection = vec!["n1".to_owned()];
    let inspector = Graphs.inspector(&drawing, &selection).unwrap();
    assert_eq!(inspector.title, "Terminal");
    let label = &inspector.fields[0];
    assert_eq!(
        (
            label.label.as_str(),
            &label.kind,
            label.value.text().as_str()
        ),
        ("Label", &FieldKind::Text, "Start")
    );
    assert!(Graphs.set_field(
        &mut drawing,
        &selection,
        "text",
        &FieldValue::Text("Begin \\\\ 50% & more".into())
    ));
    assert!(written(&drawing).contains("{Begin \\\\ 50\\% \\& more};"));
    assert!(Graphs.set_field(
        &mut drawing,
        &selection,
        "shape",
        &FieldValue::Text("diamond".into())
    ));
    assert!(Graphs.set_field(&mut drawing, &selection, "w", &FieldValue::Number(11.)));
    assert_eq!(drawing.model()["boxes"][0]["w"], 12.0, "widths go in twos");
    assert!(!Graphs.set_field(
        &mut drawing,
        &selection,
        "shape",
        &FieldValue::Text("hexagon".into())
    ));
    assert!(Graphs.inspector(&drawing, &[]).is_none());
}

#[test]
fn copy_paste_and_delete_take_their_arrows_along() {
    let read = read_diagram_file(&fixture("figures/diagram-1.tex"));
    let mut drawing = read.drawing.unwrap();
    let clip = Graphs.copy(&drawing, &["n1".into(), "n2".into()]).unwrap();
    assert_eq!(clip["links"].as_array().unwrap().len(), 1);
    assert_eq!(Graphs.paste(&mut drawing, &clip), ["n7", "n8", "e5"]);
    assert_eq!(drawing.model()["boxes"][6]["x"], 4.0);
    assert!(Graphs.remove(&mut drawing, &["n2".into()]));
    let model = drawing.model();
    assert_eq!(model["boxes"].as_array().unwrap().len(), 7);
    assert!(
        model["links"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["from"] != "n2" && l["to"] != "n2")
    );
    assert!(!Graphs.remove(&mut drawing, &["nobody".into()]));
}
