//! Graphs & Flow compatibility and studio interaction tests.

use super::*;
use crate::format::{drawn_text, read_diagram_file, with_last_line};
use crate::scene::Pt;
use crate::session::{Opened, Session, Tab};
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

/// A starter's file and the drawing on its last line.
fn starter_text(id: &str) -> String {
    crate::catalogue::starter(id)
        .unwrap()
        .file_text()
        .unwrap()
        .to_owned()
}

fn starter_drawing(id: &str) -> Drawing {
    crate::catalogue::starter(id).unwrap().drawing().unwrap()
}

fn starter_code(id: &str) -> String {
    read_diagram_file(&starter_text(id)).code
}

fn open_session(text: &str, language: DiagramLanguage) -> Session {
    Session::open(
        text,
        language,
        &crate::studios::built_in(),
        CodeContext::default(),
    )
}

const FLETCHER: [&str; 3] = [
    "flowchart-typst",
    "state-machine-typst",
    "model-architecture-typst",
];

const MERMAID: [&str; 9] = [
    "mermaid",
    "sequence",
    "gantt",
    "mermaid-er",
    "mermaid-pie",
    "mermaid-xychart",
    "mermaid-mindmap",
    "mermaid-timeline",
    "mermaid-gitgraph",
];

#[test]
fn fletcher_and_mermaid_are_named_and_drawn() {
    for id in FLETCHER {
        let drawing = starter_drawing(id);
        assert!(Graphs.draws(&drawing), "{id}");
        assert_eq!(Graphs.output(&drawing), "Typst (Fletcher)", "{id}");
    }
    for id in MERMAID {
        let drawing = starter_drawing(id);
        assert!(Graphs.draws(&drawing), "{id}");
        assert_eq!(Graphs.output(&drawing), "Mermaid", "{id}");
    }
    assert_eq!(Graphs.output(&starter_drawing("flowchart")), "TikZ");
}

#[test]
fn each_mode_has_its_own_empty_model() {
    assert_eq!(Graphs.empty_model("tikz"), Some(model::empty()));
    assert_eq!(Graphs.empty_model("fletcher"), Some(model::empty()));
    assert_eq!(Graphs.empty_model("mermaid"), Some(mermaid::empty_model()));
    assert_eq!(Graphs.empty_model("circuitikz"), None);
}

#[test]
fn fletcher_and_mermaid_write_their_own_code() {
    for id in FLETCHER {
        let drawing = starter_drawing(id);
        let code = Graphs
            .to_code(&drawing, &[], &CodeContext::default())
            .unwrap();
        assert_eq!(
            drawn_text(DiagramLanguage::Typst, &code),
            starter_code(id),
            "{id}"
        );
    }
    for id in MERMAID {
        let drawing = starter_drawing(id);
        let code = Graphs
            .to_code(&drawing, &[], &CodeContext::default())
            .unwrap();
        assert_eq!(
            drawn_text(DiagramLanguage::Mermaid, &code),
            starter_code(id),
            "{id}"
        );
    }
}

#[test]
fn the_projects_typst_version_picks_the_fletcher_import() {
    let drawing = starter_drawing("state-machine-typst");
    let code = Graphs
        .to_code(
            &drawing,
            &[],
            &CodeContext {
                typst_version: "0.12.0".into(),
            },
        )
        .unwrap();
    assert!(
        code.body.contains("@preview/fletcher:0.5.5"),
        "an older Typst gets the fletcher it can load"
    );
    let code = Graphs
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap();
    assert!(code.body.contains("@preview/fletcher:0.5.8"));
}

#[test]
fn shape_choices_follow_the_output_language() {
    let mut drawing = empty();
    Graphs
        .gesture(
            &mut drawing,
            &Gesture::Place {
                tool: "shape:rectangle".into(),
                at: Pt::new(4., 2.),
            },
        )
        .unwrap();
    let selection = ["n1".to_owned()];
    let inspector = Graphs.inspector(&drawing, &selection).unwrap();
    let shape = inspector
        .fields
        .iter()
        .find(|field| field.id == "shape")
        .unwrap();
    let FieldKind::Choice(options) = &shape.kind else {
        panic!("Shape is a choice");
    };
    assert_eq!(options.len(), SHAPES.len());
    assert!(Graphs.set_field(
        &mut drawing,
        &selection,
        "shape",
        &FieldValue::Text("state".into())
    ));

    let mut fletcher = starter_drawing("state-machine-typst");
    assert!(Graphs.set_field(
        &mut fletcher,
        &["n1".to_owned()],
        "shape",
        &FieldValue::Text("accepting".into())
    ));
}

#[test]
fn fletcher_and_mermaid_code_reads_back_onto_the_canvas() {
    for id in FLETCHER {
        let drawing = starter_drawing(id);
        let parsed = Graphs
            .parse(&starter_code(id), DiagramLanguage::Typst, Some(&drawing))
            .unwrap();
        assert!(parsed.raw.is_empty(), "{id}: {:?}", parsed.raw);
        assert_eq!(
            crate::format::js_json(&parsed.model),
            crate::format::js_json(drawing.model()),
            "{id}"
        );
    }
    for id in MERMAID {
        let code = starter_code(id);
        let parsed = Graphs.parse(&code, DiagramLanguage::Mermaid, None).unwrap();
        assert_eq!(parsed.model["code"], code, "{id}");
        assert!(parsed.raw.is_empty(), "{id}");
    }
}

#[test]
fn the_three_languages_are_recognised_without_a_drawing() {
    let read = read_diagram_file(&fixture("figures/diagram-1.tex"));
    assert_eq!(
        Graphs.recognises(picture(&read.code), DiagramLanguage::Tikz),
        Some("tikz")
    );
    assert_eq!(
        Graphs.recognises(&starter_code("state-machine-typst"), DiagramLanguage::Typst),
        Some("fletcher")
    );
    assert_eq!(
        Graphs.recognises("This is prose, not a diagram.", DiagramLanguage::Typst),
        None
    );
    assert_eq!(
        Graphs.recognises(&starter_code("mermaid"), DiagramLanguage::Mermaid),
        Some("mermaid")
    );
    assert_eq!(
        Graphs.recognises(
            "---\ntitle: A plan\n---\nflowchart TD\n  a --> b\n",
            DiagramLanguage::Mermaid
        ),
        Some("mermaid"),
        "front matter before the diagram"
    );
    assert_eq!(
        Graphs.recognises(
            "%%{init: {\"theme\": \"dark\"}}%%\nsequenceDiagram\n  a->>b: hi\n",
            DiagramLanguage::Mermaid
        ),
        Some("mermaid"),
        "a directive before the diagram"
    );
    assert_eq!(
        Graphs.recognises("not a diagram", DiagramLanguage::Mermaid),
        None
    );
}

#[test]
fn fletcher_and_mermaid_code_from_elsewhere_is_adopted() {
    for id in FLETCHER {
        let code = starter_code(id);
        let session = open_session(&code, DiagramLanguage::Typst);
        assert!(session.drawable(), "{id}");
        assert_eq!(session.first_tab(), Tab::Draw, "{id}");
        assert_eq!(session.file_text(), code, "{id}: no drawing line added");
    }
    for id in MERMAID {
        let code = starter_code(id);
        let session = open_session(&code, DiagramLanguage::Mermaid);
        assert!(session.drawable(), "{id}");
        assert_eq!(session.first_tab(), Tab::Draw, "{id}");
        assert_eq!(session.file_text(), code, "{id}: no drawing line added");
    }
}

#[test]
fn fletcher_drawings_open_edit_and_round_trip_through_a_session() {
    let text = starter_text("state-machine-typst");
    let mut session = open_session(&text, DiagramLanguage::Typst);
    assert_eq!(
        (session.opened(), session.first_tab()),
        (Opened::Drawn, Tab::Draw)
    );
    assert_eq!(session.file_text(), text, "opening changes nothing");
    assert_eq!(session.studio().unwrap().id(), StudioId::Graphs);

    // a canvas edit writes the code again, the drawing's line under it
    session
        .gesture(&Gesture::Move {
            ids: vec!["n1".into()],
            dx: 4.,
            dy: 0.,
        })
        .unwrap();
    assert!(session.is_changed());
    assert!(!read_diagram_file(&session.file_text()).edited);

    // a comment typed into the code is kept, and survives the next canvas edit
    let edited = session.code().replace(
        "  edge(<n1>, <n2>, \"->\", bend: 20deg, label: [a], label-side: center),\n",
        "  edge(<n1>, <n2>, \"->\", bend: 20deg, label: [a], label-side: center),\n  // my note\n",
    );
    session.type_code(&edited);
    assert!(session.reparse());
    assert!(session.can_draw());
    assert_eq!(session.raw_lines(), 1);
    session
        .gesture(&Gesture::Move {
            ids: vec!["n2".into()],
            dx: 2.,
            dy: 0.,
        })
        .unwrap();
    assert!(session.code().contains("  // my note\n"));

    // the file it saves opens again with the line still raw and the drawing as it was
    let saved = session.file_text();
    assert!(saved.contains("  // my note\n"));
    let reopened = open_session(&saved, DiagramLanguage::Typst);
    assert_eq!(reopened.raw_lines(), 1);
    assert_eq!(reopened.file_text(), saved);
    assert!(reopened.drawing().is_some());
}

#[test]
fn mermaid_drawings_open_edit_and_round_trip_through_a_session() {
    let text = starter_text("mermaid");
    let mut session = open_session(&text, DiagramLanguage::Mermaid);
    assert_eq!(
        (session.opened(), session.first_tab()),
        (Opened::Drawn, Tab::Draw)
    );
    assert_eq!(session.file_text(), text, "opening changes nothing");
    assert_eq!(session.drawing().unwrap().model()["code"], session.code());

    // the code is the drawing: what is typed is read back, and written as it stands
    let edited = session.code().replace("Write up", "Write it up");
    session.type_code(&edited);
    assert!(session.reparse());
    assert_eq!(session.drawing().unwrap().model()["code"], edited);
    assert_eq!(session.raw_lines(), 0);
    let saved = session.file_text();
    assert!(saved.starts_with(&edited));

    let reopened = open_session(&saved, DiagramLanguage::Mermaid);
    assert_eq!(reopened.drawing().unwrap().model()["code"], edited);
    assert_eq!(reopened.file_text(), saved);
}

#[test]
fn the_palette_follows_the_mode_and_the_tab() {
    assert_eq!(Graphs.tabs(), ["Flowchart", "Automata", "Control Blocks"]);
    assert_eq!(Graphs.tab_of(&starter_drawing("flowchart")), 0);
    assert_eq!(Graphs.tab_of(&starter_drawing("state-machine-typst")), 1);
    assert_eq!(
        Graphs.tab_of(&starter_drawing("model-architecture-typst")),
        2
    );

    // Mermaid is code-only
    for tab in 0..Graphs.tabs().len() {
        assert_eq!(Graphs.palette(&starter_drawing("mermaid"), tab), Vec::new());
    }

    let tools = |drawing: &Drawing, tab: usize| -> Vec<String> {
        Graphs
            .palette(drawing, tab)
            .iter()
            .flat_map(|group| &group.parts)
            .map(|part| part.tool.clone())
            .collect()
    };
    let tikz = starter_drawing("flowchart");
    let flow = tools(&tikz, 0);
    assert!(flow.contains(&"shape:rectangle".to_owned()));
    assert!(flow.contains(&"shape:diamond".to_owned()));
    assert!(flow.contains(&"shape:text".to_owned()));
    assert!(!flow.contains(&"shape:state".to_owned()));
    let all: std::collections::HashSet<_> = (0..Graphs.tabs().len())
        .flat_map(|tab| tools(&tikz, tab))
        .collect();
    assert_eq!(
        all,
        SHAPES
            .iter()
            .map(|(shape, _)| format!("shape:{shape}"))
            .collect()
    );

    let fletcher = starter_drawing("state-machine-typst");
    let automata = tools(&fletcher, 1);
    assert!(automata.contains(&"shape:state".to_owned()));
    assert!(automata.contains(&"shape:accepting".to_owned()));
    let control = tools(&fletcher, 2);
    for shape in ["gain", "operator", "takeoff", "container", "swimlane"] {
        assert!(control.contains(&format!("shape:{shape}")), "{shape}");
    }
    // fletcher has no document or stack of its own
    assert!(!control.contains(&"shape:document".to_owned()));
    assert!(!control.contains(&"shape:stack".to_owned()));
    let groups = |tab: usize| -> Vec<String> {
        Graphs
            .palette(&fletcher, tab)
            .into_iter()
            .map(|group| group.label)
            .collect()
    };
    assert_eq!(groups(1), ["Automata", "Labels"]);
    assert_eq!(groups(2), ["Control Blocks", "Data & I/O", "Labels"]);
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
    let edited = picture(&read.code).replace(
        "\\node[draw, ellipse,",
        "\\node[draw, ellipse, opacity=0.5,",
    );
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
    assert!(kept.contains("opacity=0.5,") && kept.contains("(n5.south) -- (n6.north)"));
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
    assert!(Graphs.set_field(&mut drawing, &selection, "w", &FieldValue::Number(2.75)));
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

mod tikz_parity;

#[test]
fn a_long_flowchart_reads_back_with_every_arrow_its_own() {
    let boxes: Vec<Value> = (0..400)
        .map(|i| json!({ "id": format!("n{i}"), "shape": "rectangle", "x": 0, "y": i * 8, "w": 8, "h": 4, "text": format!("{i}") }))
        .collect();
    let links: Vec<Value> = (1..400)
        .map(|i| {
            json!({ "id": format!("e{i}"), "from": format!("n{}", i - 1), "to": format!("n{i}"),
            "fromSide": "b", "toSide": "t", "route": "straight", "heads": "end" })
        })
        .collect();
    let model = json!({ "boxes": boxes, "links": links });
    let read = super::model::FlowModel::read(&model).unwrap();
    let body: Vec<String> = (read.boxes.iter())
        .flat_map(|b| super::tikz::box_lines(b))
        .chain(
            read.links
                .iter()
                .map(|l| super::tikz::link_line(l, &read).unwrap()),
        )
        .collect();
    let picture = |body: &[String]| {
        format!(
            "{}\n{}\n{}\n",
            super::tikz::OPEN,
            body.join("\n"),
            super::tikz::CLOSE
        )
    };
    let ids = |body: &[String]| -> Vec<String> {
        let parsed = super::parse::parse(&picture(body), Some(&model)).unwrap();
        let links = parsed.model["links"].as_array().unwrap().clone();
        links
            .iter()
            .map(|l| l["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let as_was: Vec<String> = read.links.iter().map(|l| l.id.clone()).collect();
    assert_eq!(ids(&body), as_was);
    // read in another order each is still the arrow it was, and one drawn twice is a new one
    let mut other = body.clone();
    let last = other.pop().unwrap();
    other.insert(read.boxes.len(), last.clone());
    other.push(last);
    let ids = ids(&other);
    assert_eq!((ids[0].as_str(), ids[1].as_str()), ("e399", "e1"));
    assert_eq!(ids[399], "e400");
}
