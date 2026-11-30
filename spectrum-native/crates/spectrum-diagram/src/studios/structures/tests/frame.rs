//! The structure on the frame: 2.8's files opened and saved as they were, the canvas's gestures,
//! the inspector and the Style, and hand-written lines kept through a change.

use crate::catalogue;
use crate::format::{DiagramLanguage, read_diagram_file, tikz_document};
use crate::scene::{Gesture, Pt};
use crate::session::{Opened, Session};
use crate::studio::{
    CodeContext, ComposerDefaults, FieldValue, Studio, StudioId, Studios, frame_version,
};
use crate::studios::structures::Structures;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 2.8's sample beam and its twelve ready structures, by their starters' ids.
const STARTERS: [&str; 13] = [
    "structure",
    "cantilever",
    "overhanging-beam",
    "propped-cantilever",
    "two-span-beam",
    "hinged-beam",
    "triangular-load",
    "pratt-truss",
    "howe-truss",
    "warren-truss",
    "portal-frame",
    "three-hinged-frame",
    "inclined-member",
];

fn studios() -> Studios {
    Studios::new(vec![Arc::new(Structures)])
}

fn open(text: &str) -> Session {
    Session::open(
        text,
        DiagramLanguage::Tikz,
        &studios(),
        CodeContext::default(),
    )
}

fn starter(id: &str) -> &'static str {
    catalogue::starter(id).unwrap().file_text().unwrap()
}

/// A 2.8 file opens drawn, writes the same text, and saves untouched byte for byte.
fn round_trips(name: &str, file: &str) {
    let read = read_diagram_file(file);
    let drawing = read.drawing.unwrap_or_else(|| panic!("{name}: no drawing"));
    assert!(!read.edited, "{name}: reads as edited");
    let code = Structures
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let written = tikz_document(&code, "");
    if name == "structure-rc" {
        // as the release candidate wrote it, before labels were kept clear: only where its
        // \\node lines are changes (2.8's compat check)
        assert_eq!(written.lines().count(), read.code.lines().count(), "{name}");
        let changed = written
            .lines()
            .zip(read.code.lines())
            .filter(|(a, b)| a != b);
        assert!(changed.clone().count() > 0, "{name}");
        assert!(
            changed
                .into_iter()
                .all(|(a, _)| a.trim_start().starts_with("\\node")),
            "{name}"
        );
    } else if written != read.code {
        let differ = written.lines().zip(read.code.lines()).find(|(a, b)| a != b);
        panic!("{name}: the code differs at {differ:?}");
    }
    // a file keeps the version it was saved with until it changes: never one lower than it needs
    assert!(
        frame_version(&drawing).max(Structures.version(&drawing)) >= drawing.version(),
        "{name}: its version"
    );
    let session = open(file);
    assert_eq!(session.opened(), Opened::Drawn, "{name}");
    if name == "structure-rc" {
        assert!(session.is_changed(), "{name}: rewritten on open");
        assert_eq!(session.code(), written, "{name}");
    } else {
        let saved = session.file_text();
        if saved != file {
            let differ = saved.lines().zip(file.lines()).find(|(a, b)| a != b);
            panic!(
                "{name}: saved untouched, but {differ:?} ({} and {} lines)",
                saved.lines().count(),
                file.lines().count()
            );
        }
    }
    assert!(!session.scene().items.is_empty(), "{name}: nothing drawn");
}

#[test]
fn the_ready_structures_are_written_as_2_8_wrote_them_and_open_solved() {
    for id in STARTERS {
        round_trips(id, starter(id));
        let drawing = catalogue::starter(id).unwrap().drawing().unwrap();
        let status = Structures.status(&drawing).unwrap();
        assert!(
            status.contains("Determinate and stable") || status.contains("Indeterminate to degree"),
            "{id}: {status}"
        );
        // a new file from the gallery opens straight on the canvas
        let text = catalogue::new_file_text(
            catalogue::starter(id).unwrap(),
            &ComposerDefaults::default(),
            &studios(),
            &CodeContext::default(),
        )
        .unwrap();
        let session = open(&text);
        assert_eq!(session.opened(), Opened::Drawn, "{id}: a new file");
        assert!(session.drawable() && session.can_draw(), "{id}");
    }
}

#[test]
fn the_2_0_fixtures_still_open_and_write_as_they_did() {
    let fixtures: BTreeMap<String, String> =
        serde_json::from_str(include_str!("../../../../tests/fixtures/compat.json")).unwrap();
    for name in ["structure-1", "structure-rc"] {
        round_trips(name, &fixtures[&format!("figures/{name}.tex")]);
    }
}

#[test]
fn every_legacy_mode_goes_to_its_studio() {
    let studios = crate::studios::built_in();
    for (id, studio) in [
        ("structure", StudioId::Structures),
        ("mohr", StudioId::Structures),
        ("gate", StudioId::Structures),
        ("manometer", StudioId::Structures),
        ("tank", StudioId::Structures),
        ("floating", StudioId::Structures),
        ("vectors", StudioId::Maths),
        ("conic", StudioId::Maths),
        ("transformation", StudioId::Maths),
    ] {
        let starter = catalogue::starter(id).unwrap();
        let drawing = starter.drawing().unwrap();
        let found = studios
            .for_drawing(&drawing)
            .unwrap_or_else(|| panic!("{id}: no studio"));
        assert_eq!(found.id(), studio, "{id}");
        let session = Session::open(
            starter.file_text().unwrap(),
            DiagramLanguage::Tikz,
            &studios,
            CodeContext::default(),
        );
        assert_eq!(session.opened(), Opened::Drawn, "{id}");
        assert_eq!(
            session.file_text(),
            starter.file_text().unwrap(),
            "{id}: saved untouched"
        );
    }
    // each on its own sub-tab
    let tab = |id: &str| {
        let drawing = catalogue::starter(id).unwrap().drawing().unwrap();
        studios.for_drawing(&drawing).unwrap().tab_of(&drawing)
    };
    assert_eq!(
        [tab("structure"), tab("mohr"), tab("gate"), tab("floating")],
        [0, 1, 2, 2]
    );
    assert_eq!(
        [tab("vectors"), tab("conic"), tab("transformation")],
        [0, 1, 1]
    );
}

#[test]
fn a_beam_drawn_supported_and_loaded_on_the_canvas_is_solved() {
    let empty = catalogue::new_file_text(
        catalogue::starter("structure").unwrap(),
        &ComposerDefaults::default(),
        &studios(),
        &CodeContext::default(),
    )
    .unwrap();
    let mut session = open(&empty);
    let everything: Vec<String> = session.scene().items.iter().map(|i| i.id.clone()).collect();
    assert!(session.remove(&everything), "the sample beam cleared");
    assert!(
        Structures
            .status(session.drawing().unwrap())
            .unwrap()
            .contains("Draw a member")
    );
    // a 4 m beam dragged out (y is down on the canvas), a pin and a roller dropped on its ends
    let draw = |tool: &str, a: (f32, f32), b: (f32, f32)| Gesture::Draw {
        tool: tool.into(),
        points: vec![Pt::new(a.0, a.1), Pt::new(b.0, b.1)],
    };
    let place = |tool: &str, at: (f32, f32)| Gesture::Place {
        tool: tool.into(),
        at: Pt::new(at.0, at.1),
    };
    let beam = session.gesture(&draw("beam", (0., 0.), (4., 0.))).unwrap();
    assert!(session.gesture(&place("support:pin", (0., 0.))).is_some());
    assert!(
        session
            .gesture(&place("support:roller", (4., 0.)))
            .is_some()
    );
    let status = Structures.status(session.drawing().unwrap()).unwrap();
    assert!(status.contains("Determinate and stable"), "{status}");
    // 24 kN at mid-span: 12 kN each end, and the moment diagram's 24 kN m
    let load = session.gesture(&place("force", (2., 0.))).unwrap();
    assert!(session.set_field(&load, "value", &FieldValue::Number(24.)));
    let status = Structures.status(session.drawing().unwrap()).unwrap();
    assert!(status.contains("Ay = 12 kN · By = 12 kN"), "{status}");
    assert!(session.code().contains("\\num{24}"), "M max on the diagram");
    assert!(session.code().contains("$A_y = \\qty{12}{\\kilo\\newton}$"));
    // the load slid a metre along the beam, then the far joint dragged a metre out
    assert!(
        session
            .gesture(&Gesture::Move {
                ids: load.clone(),
                dx: 1.,
                dy: 0.
            })
            .is_some()
    );
    let model = session.drawing().unwrap().model();
    let on = &model["parts"][3]["on"];
    assert_eq!(
        (on["member"].as_str(), on["at"].as_f64()),
        (Some(beam[0].as_str()), Some(3.))
    );
    let far = model["nodes"][1]["id"].as_str().unwrap().to_owned();
    assert!(
        session
            .gesture(&Gesture::Move {
                ids: vec![far],
                dx: 1.,
                dy: 0.
            })
            .is_some()
    );
    let status = Structures.status(session.drawing().unwrap()).unwrap();
    assert!(status.contains("Ay = 9.6 kN · By = 14.4 kN"), "{status}");
    // without its roller it is unstable, and says which joint can move
    let roller = session.drawing().unwrap().model()["parts"][2]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(session.remove(&[roller]));
    let status = Structures.status(session.drawing().unwrap()).unwrap();
    assert!(status.contains("Unstable: node B can move"), "{status}");
    // undo brings the roller back
    session.commit();
    assert!(session.undo());
    assert!(
        Structures
            .status(session.drawing().unwrap())
            .unwrap()
            .contains("Determinate")
    );
    // saved and opened again, it is the same drawing
    let saved = session.file_text();
    let again = open(&saved);
    assert_eq!(again.opened(), Opened::Drawn);
    assert_eq!(again.code(), session.code());
    assert_eq!(again.file_text(), saved);
}

#[test]
fn the_style_changes_the_view_the_diagrams_and_the_units() {
    let mut session = open(starter("structure"));
    let ids = |session: &Session| -> Vec<String> {
        Structures
            .style_fields(session.drawing().unwrap())
            .into_iter()
            .map(|f| f.id)
            .collect()
    };
    assert!(ids(&session).contains(&"on:shear".to_owned()));
    assert!(
        session.code().contains("% Shear force") && session.code().contains("% Bending moment")
    );
    // Blueprint 9B's auto-solved diagrams, each switched on its own
    assert!(session.set_style("on:shear", &FieldValue::On(false)));
    assert!(
        !session.code().contains("% Shear force") && session.code().contains("% Bending moment")
    );
    assert!(session.set_style("deflection", &FieldValue::Text("fit".into())));
    assert!(session.code().contains("% Deflected shape"));
    assert_eq!(
        Structures.version(session.drawing().unwrap()),
        5,
        "the deflected shape is 2.5's"
    );
    assert!(session.set_style("on:shear", &FieldValue::On(true)));
    assert!(
        session.drawing().unwrap().style().get("diagrams").is_none(),
        "the defaults aren't kept"
    );
    // the units, with the numbers converted or kept
    assert!(session.code().contains("\\qty{6}{\\metre}"));
    assert!(session.set_style("units:convert", &FieldValue::Text("N-mm".into())));
    assert!(
        session.code().contains("\\qty{6000}{\\milli\\metre}"),
        "{}",
        session.code()
    );
    assert!(session.set_style("units:keep", &FieldValue::Text("kip-ft".into())));
    assert!(
        session.code().contains("\\qty{6000}{ft}") || session.code().contains("{6000}{\\foot}"),
        "{}",
        session.code()
    );
    assert!(!session.set_style("units:keep", &FieldValue::Text("tonnes".into())));
    // significant figures, and siunitx off
    assert!(session.set_style("figures", &FieldValue::Text("2".into())));
    assert!(!session.set_style("figures", &FieldValue::Text("9".into())));
    assert!(session.set_style("siUnits", &FieldValue::On(false)));
    assert!(!session.code().contains("siunitx") && !session.code().contains("\\qty"));
    // the joint and section views name what they show
    assert!(session.set_style("view", &FieldValue::Text("joint".into())));
    assert!(ids(&session).contains(&"joint".to_owned()));
    assert!(session.set_style("joint", &FieldValue::Text("n2".into())));
    assert!(session.code().contains("% Joint B"));
    assert!(!session.set_style("joint", &FieldValue::Text("nowhere".into())));
}

#[test]
fn the_inspector_changes_what_is_selected() {
    let mut session = open(starter("portal-frame"));
    let field_ids = |session: &Session, selection: &[&str]| -> Vec<String> {
        let selection: Vec<String> = selection.iter().map(|s| (*s).to_owned()).collect();
        Structures
            .inspector(session.drawing().unwrap(), &selection)
            .map_or_else(Vec::new, |i| i.fields.into_iter().map(|f| f.id).collect())
    };
    let beam = vec!["mBC".to_owned()];
    assert!(field_ids(&session, &["mBC"]).contains(&"EI".to_owned()));
    // a bend: a parabola sagging a tenth of the span, its axis shown, then an S-bend
    assert!(session.set_field(&beam, "bend", &FieldValue::Text("parabola".into())));
    assert!(
        session.code().contains(".. controls"),
        "the curve as TikZ draws it"
    );
    assert!(session.set_field(&beam, "ghost", &FieldValue::On(true)));
    assert!(session.code().contains("struct chord") && session.code().contains("$\\delta$"));
    assert!(session.set_field(&beam, "bend", &FieldValue::Text("sbend".into())));
    assert_eq!(
        session.drawing().unwrap().model()["parts"][1]["bend"],
        json!({ "sag": -0.6, "ghost": true, "shape": "sbend" })
    );
    // its sag handle dragged up
    let scene = session.scene();
    let handle = &scene.item("mBC").unwrap().handles[0];
    assert_eq!(handle.id, "sag");
    assert!(
        session
            .gesture(&Gesture::Reshape {
                id: "mBC".into(),
                handle: "sag".into(),
                to: Pt::new(handle.at.x, -5.)
            })
            .is_some()
    );
    assert_eq!(
        session.drawing().unwrap().model()["parts"][1]["bend"]["sag"].as_f64(),
        Some(1.)
    );
    assert!(session.set_field(&beam, "bend", &FieldValue::Text(String::new())));
    assert!(
        session.drawing().unwrap().model()["parts"][1]
            .get("bend")
            .is_none()
    );
    // colour and thickness for everything selected, and a turn by any angle
    let all: Vec<String> = ["mAB", "mBC", "mCD"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    assert!(session.set_field(&all, "colour", &FieldValue::Text("blue!60".into())));
    assert!(!session.set_field(&all, "colour", &FieldValue::Text("RoyalBlue".into())));
    assert!(session.set_field(&all, "width", &FieldValue::Text("very thick".into())));
    assert!(
        session
            .code()
            .contains("\\draw[struct member, draw=blue!60, very thick]")
    );
    assert!(session.set_field(&all, "turn", &FieldValue::Number(90.)));
    let nodes = &session.drawing().unwrap().model()["nodes"];
    assert_eq!(
        (nodes[0]["x"].as_f64(), nodes[0]["y"].as_f64()),
        (Some(5.), Some(-1.))
    );
    // mirrored and turned by their keys too
    assert!(
        Structures
            .commands(session.drawing().unwrap(), &all)
            .iter()
            .any(|c| c.id == "mirror:x")
    );
    // a joint's letter, an internal hinge, a support's type
    let joint = vec!["B".to_owned()];
    assert!(session.set_field(&joint, "name", &FieldValue::Text("P".into())));
    assert!(session.set_field(&joint, "hinge", &FieldValue::On(true)));
    assert!(session.code().contains("{$P$}") && session.code().contains("spx/struct/hinge"));
}

#[test]
fn hand_written_lines_survive_a_change_on_the_canvas() {
    let mut session = open(starter("structure"));
    let own = session.code().to_owned();
    let typed = own.replace(
        "\\end{tikzpicture}",
        "\\node at (4,2) {mine};\n\\end{tikzpicture}",
    );
    session.type_code(&typed);
    assert!(session.reparse(), "{:?}", session.paused());
    assert_eq!(session.code(), typed);
    assert!(session.edited_by_hand() && session.can_draw());
    assert_eq!(session.raw_lines(), 1);
    // the load changed on the canvas: the picture is solved again, the line kept
    assert!(session.set_field(&["p3".to_owned()], "w1", &FieldValue::Number(4.)));
    assert!(
        session
            .code()
            .contains("\\node at (4,2) {mine};\n\\end{tikzpicture}")
    );
    assert_ne!(session.code(), typed);
    let saved = session.file_text();
    let again = open(&saved);
    assert_eq!(again.opened(), Opened::Edited);
    assert_eq!((again.code(), again.raw_lines()), (session.code(), 1));
    session.redraw();
    assert!(!session.code().contains("mine"));
}
