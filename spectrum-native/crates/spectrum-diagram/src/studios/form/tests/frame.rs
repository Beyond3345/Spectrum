//! The frame's side of a form: its fields and what they take, the file version, a form opened and
//! saved through a session (a studio over this module stands in for the two that will hand their
//! `form` drawings here), hand-written lines surviving a change of field, and every preset drawn
//! on the canvas.

use super::drawing;
use crate::format::{DiagramCode, DiagramLanguage, Drawing, js_json};
use crate::scene::{Gesture, GridSpec, Scene, Shape};
use crate::session::{Opened, Session};
use crate::studio::{
    CodeContext, Field, FieldKind, FieldValue, Inspector, PaletteGroup, ParseError, Parsed,
    RawBlock, Studio, StudioError, StudioId, Studios, Tool,
};
use crate::studios::form::{self, MATHS, STRUCTURES};
use serde_json::{Value, json};
use std::sync::Arc;

/// A studio that is nothing but its forms, as Structures and Maths will hand theirs over.
struct Forms(StudioId);

impl Studio for Forms {
    fn id(&self) -> StudioId {
        self.0
    }

    fn output(&self, _: &Drawing) -> &'static str {
        "TikZ"
    }

    fn draws(&self, drawing: &Drawing) -> bool {
        form::draws(drawing)
    }

    fn empty_model(&self, _: &str) -> Option<Value> {
        None
    }

    fn version(&self, drawing: &Drawing) -> u8 {
        form::version(drawing)
    }

    fn to_code(
        &self,
        drawing: &Drawing,
        raw: &[RawBlock],
        _: &CodeContext,
    ) -> Result<DiagramCode, StudioError> {
        form::to_code(drawing, raw)
    }

    fn parse(
        &self,
        picture: &str,
        _: DiagramLanguage,
        current: Option<&Drawing>,
    ) -> Result<Parsed, ParseError> {
        form::parse(picture, current)
    }

    fn grid(&self, drawing: &Drawing) -> GridSpec {
        form::grid(drawing)
    }

    fn scene(&self, drawing: &Drawing) -> Scene {
        form::scene(drawing)
    }

    fn tools(&self, _: usize) -> Vec<Tool> {
        Vec::new()
    }

    fn palette(&self, _: &Drawing, _: usize) -> Vec<PaletteGroup> {
        Vec::new()
    }

    fn gesture(&self, _: &mut Drawing, _: &Gesture) -> Option<Vec<String>> {
        None
    }

    fn inspector(&self, _: &Drawing, _: &[String]) -> Option<Inspector> {
        None
    }

    fn set_field(&self, _: &mut Drawing, _: &[String], _: &str, _: &FieldValue) -> bool {
        false
    }

    fn style_fields(&self, drawing: &Drawing) -> Vec<Field> {
        form::fields(drawing)
    }

    fn set_style(&self, drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
        form::set_field(drawing, field, value)
    }
}

fn open(text: &str) -> Session {
    let studios = Studios::new(vec![
        Arc::new(Forms(StudioId::Structures)),
        Arc::new(Forms(StudioId::Maths)),
    ]);
    Session::open(
        text,
        DiagramLanguage::Tikz,
        &studios,
        CodeContext::default(),
    )
}

fn starter(id: &str) -> &'static str {
    crate::catalogue::starter(id).unwrap().file_text().unwrap()
}

fn ids(fields: &[Field]) -> Vec<&str> {
    fields.iter().map(|f| f.id.as_str()).collect()
}

fn field<'a>(fields: &'a [Field], id: &str) -> &'a Field {
    fields.iter().find(|f| f.id == id).unwrap()
}

#[test]
fn a_form_knows_its_preset() {
    let none = json!({});
    for id in STRUCTURES.iter().chain(&MATHS) {
        let drawn = drawing(id, &none, &none);
        assert_eq!(form::preset_id(&drawn), Some(*id));
        assert!(form::draws(&drawn) && form::label(id).is_some(), "{id}");
    }
    assert_eq!(form::label("mohr"), Some("Mohr’s circle"));
    assert_eq!(form::label("venn"), Some("Venn diagram"));
    // a form this build doesn't have, and a drawing that isn't a form
    let mut unknown = drawing("mohr", &none, &none);
    unknown.set_model(json!({ "preset": "not-a-preset", "values": {} }));
    assert_eq!(form::preset_id(&unknown), None);
    assert!(!form::draws(&unknown) && form::to_code(&unknown, &[]).is_err());
    assert!(form::fields(&unknown).is_empty() && form::scene(&unknown).items.is_empty());
    let other = Drawing::new(
        DiagramLanguage::Tikz,
        Some("tikz"),
        serde_json::Map::new(),
        json!({}),
        &[],
    );
    assert_eq!(form::preset_id(&other), None);
    // a new model is 2.8's, its keys in 2.8's order
    assert!(
        js_json(&form::empty_model("gate").unwrap())
            .starts_with(r#"{"preset":"gate","values":{"shape":"rectangle","length":3,"width":1,"#)
    );
}

#[test]
fn the_fields_a_form_shows() {
    let none = json!({});
    let si = json!({ "siUnits": true });
    let gate = form::fields(&drawing("gate", &none, &si));
    assert_eq!(
        ids(&gate),
        [
            "shape",
            "length",
            "width",
            "angle",
            "top",
            "fluid",
            "fluidRD",
            "hinge",
            "other",
            "g",
            "look",
            "results",
            "hingeName",
            "stopName",
            "style:siUnits"
        ],
        "the other side's fields wait for its switch"
    );
    assert_eq!(field(&gate, "length").label, "Length along the gate (m)");
    assert_eq!(field(&gate, "length").kind, FieldKind::Number);
    assert_eq!(field(&gate, "length").value, FieldValue::Number(3.));
    assert_eq!(field(&gate, "fluidRD").label, "Relative density");
    assert_eq!(field(&gate, "hingeName").kind, FieldKind::Text);
    assert_eq!(
        field(&gate, "hingeName").value,
        FieldValue::Text("A".into()),
        "the course's own name"
    );
    assert_eq!(field(&gate, "hingeName").fold, Some("Names"));
    assert_eq!(field(&gate, "stopName").fold, Some("Names"));
    assert_eq!(field(&gate, "length").fold, None);
    assert_eq!(field(&gate, "other").kind, FieldKind::Toggle);
    assert_eq!(field(&gate, "style:siUnits").value, FieldValue::On(true));
    let FieldKind::Choice(hinges) = &field(&gate, "hinge").kind else {
        panic!("the hinge is a choice");
    };
    assert_eq!(hinges.len(), 3);
    // what shows follows the values
    let both = form::fields(&drawing(
        "gate",
        &json!({ "other": true, "shape": "circle", "hinge": "none" }),
        &none,
    ));
    let shown = ids(&both);
    assert!(shown.contains(&"fluid2") && shown.contains(&"fluid2RD") && shown.contains(&"depth2"));
    assert!(!shown.contains(&"width") && !shown.contains(&"hingeName"));
    assert_eq!(
        field(&both, "style:siUnits").value,
        FieldValue::On(false),
        "off until it's turned on"
    );
    // the conventions a drawing's style has, and no siunitx switch on a form with no units
    let mohr = form::fields(&drawing(
        "mohr",
        &none,
        &json!({ "mohrShear": "up", "siUnits": false }),
    ));
    assert_eq!(
        field(&mohr, "style:mohrShear").value,
        FieldValue::Text("up".into())
    );
    assert!(!ids(&mohr).contains(&"sigmaZ"));
    assert!(!ids(&form::fields(&drawing("mohr", &none, &none))).contains(&"style:mohrShear"));
    let conic = form::fields(&drawing("conic", &none, &none));
    assert!(ids(&conic).iter().all(|id| !id.starts_with("style:")));
    assert!(ids(&conic).contains(&"axisNames") && !ids(&conic).contains(&"vertex"));
    let circle = json!({ "A": 1, "B": 0, "C": 1, "D": 0, "E": 0, "F": -4 });
    let conic = form::fields(&drawing("conic", &circle, &none));
    assert!(!ids(&conic).contains(&"axisNames") && !ids(&conic).contains(&"vertex1"));
    // a value the model has wrong shows as the preset's own
    let odd = form::fields(&drawing(
        "tank",
        &json!({ "length": "long", "look": 3 }),
        &none,
    ));
    assert_eq!(field(&odd, "length").value, FieldValue::Number(5.));
    assert_eq!(field(&odd, "look").value, FieldValue::Text("colour".into()));
}

#[test]
fn a_field_takes_only_what_2_8s_took() {
    let none = json!({});
    let mut gate = drawing("gate", &none, &json!({ "siUnits": true }));
    let before = gate.clone();
    for (id, value) in [
        ("length", FieldValue::Number(-1.)),
        ("length", FieldValue::Number(f64::NAN)),
        ("length", FieldValue::Text("4".into())),
        ("angle", FieldValue::Number(5.)),
        ("shape", FieldValue::Text("hexagon".into())),
        ("other", FieldValue::Text("yes".into())),
        ("nothing", FieldValue::Number(1.)),
        ("style:mohrShear", FieldValue::Text("sideways".into())),
        ("style:siUnits", FieldValue::Text("on".into())),
    ] {
        assert!(!form::set_field(&mut gate, id, &value), "{id}: {value:?}");
    }
    assert_eq!(gate, before, "nothing refused changes the drawing");
    for (id, value) in [
        ("length", FieldValue::Number(4.)),
        ("top", FieldValue::Number(-0.5)),
        ("shape", FieldValue::Text("circle".into())),
        ("other", FieldValue::On(true)),
        ("stopName", FieldValue::Text("S'".into())),
        ("style:siUnits", FieldValue::On(false)),
    ] {
        assert!(form::set_field(&mut gate, id, &value), "{id}: {value:?}");
    }
    let values = &gate.model()["values"];
    assert_eq!(
        (
            &values["length"],
            &values["top"],
            &values["shape"],
            &values["other"],
            &values["stopName"]
        ),
        (
            &json!(4),
            &json!(-0.5),
            &json!("circle"),
            &json!(true),
            &json!("S'")
        )
    );
    assert_eq!(gate.style().get("siUnits"), Some(&json!(false)));
    // the model stays 2.8's, each key where it was
    assert!(js_json(gate.model()).starts_with(
        r#"{"preset":"gate","values":{"shape":"circle","length":4,"width":1,"angle":90,"top":-0.5,"#
    ));
    let mut mohr = drawing("mohr", &none, &json!({ "mohrShear": "down" }));
    assert!(form::set_field(
        &mut mohr,
        "style:mohrShear",
        &FieldValue::Text("up".into())
    ));
    assert_eq!(mohr.style().get("mohrShear"), Some(&json!("up")));
    // a model with no values takes one
    mohr.set_model(json!({ "preset": "mohr" }));
    assert!(form::set_field(
        &mut mohr,
        "sigmaX",
        &FieldValue::Number(12.)
    ));
    assert_eq!(
        mohr.model(),
        &json!({ "preset": "mohr", "values": { "sigmaX": 12 } })
    );
}

#[test]
fn the_file_version_is_2_8s() {
    let none = json!({});
    assert_eq!(form::version(&drawing("mohr", &none, &none)), 1);
    assert_eq!(
        form::version(&drawing(
            "mohr",
            &json!({ "sigmaX": 5, "elements": "all" }),
            &none
        )),
        1
    );
    assert_eq!(
        form::version(&drawing("mohr", &json!({ "cName": "O" }), &none)),
        5,
        "a name of its own"
    );
    assert_eq!(
        form::version(&drawing("mohr", &json!({ "cName": 7 }), &none)),
        1,
        "a name it can't take"
    );
    for id in [
        "gate",
        "manometer",
        "tank",
        "floating",
        "conic",
        "transformation",
    ] {
        assert_eq!(
            form::version(&drawing(id, &none, &none)),
            5,
            "{id}: new in 2.5"
        );
    }
}

#[test]
fn a_2_8_form_opens_drawn_and_saves_as_it_was() {
    for id in STRUCTURES.iter().chain(&MATHS) {
        let text = starter(id);
        let session = open(text);
        assert_eq!(session.opened(), Opened::Drawn, "{id}");
        assert!(session.drawable() && !session.is_changed(), "{id}");
        assert_eq!(session.file_text(), text, "{id}: saved untouched");
        assert_eq!(session.scene().items.len(), 1, "{id}");
    }
}

#[test]
fn a_field_changed_writes_the_code_again() {
    let mut session = open(starter("gate"));
    assert!(session.set_style("length", &FieldValue::Number(5.)));
    assert!(
        !session.set_style("length", &FieldValue::Number(-5.)),
        "out of range"
    );
    let code = session.code().to_owned();
    assert!(code.contains("Hydrostatic force on a rectangle gate: 5 m along it"));
    assert!(session.is_changed() && !session.edited_by_hand());
    // siunitx off: the units as typed, and the package gone
    assert!(code.contains("\\usepackage{siunitx}") && code.contains("\\qty{"));
    assert!(session.set_style("style:siUnits", &FieldValue::On(false)));
    assert!(!session.code().contains("siunitx") && !session.code().contains("\\qty{"));
    // saved and opened again, it is the same drawing
    let saved = session.file_text();
    let again = open(&saved);
    assert_eq!(again.opened(), Opened::Drawn);
    assert_eq!(again.code(), session.code());
    assert_eq!(again.file_text(), saved);
    // undo brings the field back
    session.commit();
    assert!(session.undo());
    assert!(session.code().contains("\\qty{"));
}

#[test]
fn hand_written_lines_survive_a_field_change() {
    let mut session = open(starter("mohr"));
    let own = session.code().to_owned();
    // a line added, and the σ axis's label changed by hand
    let typed = own
        .replace(
            "\\end{tikzpicture}",
            "\\node at (1,3) {mine};\n\\end{tikzpicture}",
        )
        .replace("{$\\sigma$};", "{$\\sigma_n$};");
    assert_ne!(typed, own);
    session.type_code(&typed);
    assert!(session.reparse(), "{:?}", session.paused());
    assert_eq!(session.code(), typed);
    assert!(session.edited_by_hand() && session.can_draw());
    assert_eq!(session.raw_lines(), 2, "the added line and the changed one");
    // a field changed on the canvas: the picture is worked out again, with both lines kept
    assert!(session.set_style("tauXY", &FieldValue::Number(40.)));
    let code = session.code().to_owned();
    assert!(code.contains("tau xy = 40"), "{code}");
    assert!(code.contains("\\node at (1,3) {mine};\n\\end{tikzpicture}"));
    // the changed line is kept too; the axis it sat on has moved, so it goes above the last line
    assert!(code.contains("{$\\sigma_n$};"));
    // saved, it opens as edited with the same code and the same lines kept
    let saved = session.file_text();
    let again = open(&saved);
    assert_eq!(again.opened(), Opened::Edited);
    assert_eq!(again.code(), code);
    assert_eq!(again.raw_lines(), 2);
    assert_eq!(again.file_text(), saved);
    // Redraw from the canvas lets the hand-written lines go
    session.redraw();
    assert!(!session.code().contains("mine") && session.code().contains("{$\\sigma$};"));
    assert_eq!(session.raw_lines(), 0);
    // code alone is no form: there is no reading one back from a picture
    assert!(form::parse("\\begin{tikzpicture}\n\\end{tikzpicture}\n", None).is_err());
}

fn texts(scene: &Scene) -> Vec<&str> {
    scene.items[0]
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn longest_line(scene: &Scene) -> usize {
    scene.items[0]
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Line { points, .. } => Some(points.len()),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn every_preset_is_drawn_on_the_canvas() {
    let none = json!({});
    for (id, more) in [
        ("mohr", json!({})),
        (
            "mohr",
            json!({ "threeD": true, "sigmaZ": 30, "elements": "all", "theta": 20 }),
        ),
        ("gate", json!({})),
        (
            "gate",
            json!({ "look": "exam", "other": true, "angle": 50, "shape": "circle" }),
        ),
        ("manometer", json!({})),
        ("manometer", json!({ "startEnd": "open", "look": "exam" })),
        ("tank", json!({})),
        ("floating", json!({})),
        ("floating", json!({ "bodyRD": 7.6 })),
        ("conic", json!({})),
        (
            "conic",
            json!({ "input": "standard", "kind": "hyperbola", "turn": 30 }),
        ),
        ("conic", json!({ "input": "standard", "kind": "parabola" })),
        (
            "conic",
            json!({ "A": 1, "B": 0, "C": 1, "D": 0, "E": 0, "F": 1 }),
        ),
        ("transformation", json!({})),
        ("transformation", json!({ "show": "grid" })),
    ] {
        let drawn = drawing(id, &more, &none);
        let scene = form::scene(&drawn);
        let [item] = &scene.items[..] else {
            panic!("{id} {more}: one figure");
        };
        assert_eq!((item.id.as_str(), item.line), ("figure", false), "{id}");
        assert!(
            item.shapes.len() >= 4,
            "{id} {more}: {} shapes",
            item.shapes.len()
        );
        assert!(!texts(&scene).is_empty(), "{id} {more}: its labels");
        // a figure is a few centimetres each way, and everything drawn is inside its bounds
        let b = item.bounds;
        assert!(
            (2. ..40.).contains(&b.w) && (2. ..40.).contains(&b.h),
            "{id} {more}: {b:?}"
        );
        // every line of the code that draws is read: nothing the presets write is left out but an
        // exam paper's dashes
        let code = form::to_code(&drawn, &[]).unwrap().body;
        let drawing_lines = code
            .lines()
            .filter(|l| {
                ["\\draw", "\\fill", "\\node", "\\foreach"]
                    .iter()
                    .any(|c| l.starts_with(c))
            })
            .filter(|l| !l.contains("..."))
            .count();
        assert!(
            item.shapes.len() >= drawing_lines,
            "{id} {more}: {} of {drawing_lines}",
            item.shapes.len()
        );
    }
    assert_eq!(form::grid(&drawing("mohr", &none, &none)).major, Some(1.));
}

#[test]
fn the_canvas_reads_what_the_presets_write() {
    let none = json!({});
    // Mohr's circle: its labels as they read, the circle round, arrows on the axes
    let mohr = form::scene(&drawing("mohr", &none, &none));
    let labels = texts(&mohr);
    for label in [
        "σ",
        "τ",
        "X(80, 25)",
        "σ1 = 85",
        "τmax = 65",
        "2θp = 22.6°",
        "(MPa)",
        "80 MPa",
        "Original",
    ] {
        assert!(labels.contains(&label), "{label} in {labels:?}");
    }
    let shapes = &mohr.items[0].shapes;
    assert!(shapes.iter().any(|s| matches!(
        s,
        Shape::Ellipse {
            fill: None,
            stroke: Some(_),
            ..
        }
    )));
    assert!(shapes.iter().any(|s| matches!(
        s,
        Shape::Line {
            heads: (false, true),
            ..
        }
    )));
    // the circle is 7 cm across, centred on the σ axis (y down on the canvas)
    let Some(Shape::Ellipse { rect, .. }) = shapes
        .iter()
        .find(|s| matches!(s, Shape::Ellipse { fill: None, .. }))
    else {
        panic!("no circle");
    };
    assert!(
        (rect.w - 7.).abs() < 0.01 && (rect.y + rect.h / 2.).abs() < 0.01,
        "{rect:?}"
    );
    // a hyperbola's branches and a parabola's arms are their plots, sampled
    let hyperbola = form::scene(&drawing(
        "conic",
        &json!({ "input": "standard", "kind": "hyperbola" }),
        &none,
    ));
    assert_eq!(longest_line(&hyperbola), 41);
    let parabola = form::scene(&drawing(
        "conic",
        &json!({ "input": "standard", "kind": "parabola" }),
        &none,
    ));
    assert_eq!(longest_line(&parabola), 41);
    // an axis's numbers come from its \foreach; the working's lines are one text
    let warp = form::scene(&drawing("transformation", &none, &none));
    let labels = texts(&warp);
    assert!(labels.contains(&"1") && labels.contains(&"2"), "{labels:?}");
    assert!(
        labels
            .iter()
            .any(|l| l.lines().count() == 3 && l.contains("det A = 2")),
        "{labels:?}"
    );
    assert!(labels.contains(&"Ae1 = e1"), "{labels:?}");
    // a manometer's tube: wide strokes, the bend an arc of the line
    let tube = form::scene(&drawing("manometer", &none, &none));
    assert!(tube.items[0].shapes.iter().any(|s| matches!(s, Shape::Line { stroke, points, .. } if stroke.width > 6. && points.len() > 16)));
    assert!(texts(&tube).contains(&"B") && texts(&tube).contains(&"Mercury, RD = 13.6"));
}
