//! The canvas's drawing of a circuit: where its symbols and labels go, and that no label covers
//! a symbol or another label (DC19).

use super::*;
use crate::draw::symbols::{SymbolKind, SymbolRequest};
use crate::scene::Seg;
use crate::studio::{DrawnPage, DrawnSheet};
use crate::studios::circuits::model::part;
use serde_json::{Map, Value, json};

fn style(raw: &Value) -> CircuitStyle {
    CircuitStyle::read(raw.as_object().unwrap_or(&Map::new()))
}

fn model(elements: &Value) -> CircuitModel {
    CircuitModel::read(&json!({ "elements": elements })).unwrap_or_default()
}

fn texts(item: &Item) -> Vec<String> {
    item.shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_part_is_its_measured_outline_until_tex_has_drawn_it() {
    let store = SymbolStore::new();
    let style = style(&json!({}));
    let shapes = Shapes::new(&style, &store);
    // 2.8's measured pins: an nmos's gate is not on its stand-in's
    let nmos = shapes.shape("nmos", &[]);
    let gate = nmos.pin("G").unwrap_or_default();
    assert!(
        (gate.x + 3.92).abs() < 0.01 && gate.y.abs() < 1e-9,
        "{gate:?}"
    );
    let resistor = shapes.shape("resistor", &[]);
    assert!((resistor.length.unwrap_or(0.) - 4.48).abs() < 0.01);
    let model = model(&json!([
        { "id": "e1", "kind": "node", "type": "nmos", "at": { "x": 10, "y": 10 }, "name": "M1", "pinLabels": true },
        { "id": "e2", "kind": "path", "type": "resistor", "a": { "part": "e1", "pin": "D" }, "b": { "x": 10, "y": 22 },
          "label": { "text": "R_D" }, "value": "\\qty{10}{\\kilo\\ohm}", "poles": ["*", "o"] },
        { "id": "e3", "kind": "wire", "points": [{ "x": 0, "y": 10 }, { "part": "e1", "pin": "G" }], "routes": ["--"],
          "arrows": "->", "currents": [{ "text": "i_g" }] },
        { "id": "e4", "kind": "node", "type": "text", "at": { "x": 0, "y": 20 }, "text": "Stage 1", "colour": "blue" }
    ]));
    let scene = scene(&model, &style, &shapes);
    let ids: Vec<&str> = scene.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["e3", "e1", "e2", "e4"], "wires under the parts");
    let wire = &scene.items[0];
    assert!(wire.line && wire.handles.len() == 2);
    assert!(matches!(
        &wire.shapes[0],
        Shape::Line {
            heads: (false, true),
            ..
        }
    ));
    assert_eq!(texts(wire), ["i", "g"]);
    let nmos = &scene.items[1];
    assert!(
        matches!(&nmos.shapes[0], Shape::Polygon { fill: None, stroke: Some(s), .. } if s.dash == Dash::Dashed)
    );
    assert_eq!(nmos.ports.len(), 3);
    // its pins' letters, then its name above them
    assert_eq!(texts(nmos), ["G", "D", "S", "M1"]);
    let resistor = &scene.items[2];
    assert!(!resistor.line && resistor.handles.len() == 2);
    assert_eq!(texts(resistor), ["R", "D", "10 kΩ"]);
    let words = &scene.items[3];
    assert!(
        matches!(&words.shapes[0], Shape::Text { text, paint: Paint::Rgb(..), .. } if text == "Stage 1")
    );
}

#[test]
fn tex_s_own_symbol_is_drawn_turned_with_its_part() {
    let store = SymbolStore::new();
    let style = style(&json!({}));
    let Some(resistor) = part("resistor") else {
        panic!("no resistor")
    };
    let wanted = [SymbolRequest {
        id: "resistor".into(),
        tikz: resistor.tikz.clone(),
        kind: SymbolKind::Path,
        options: Vec::new(),
        pins: Vec::new(),
    }];
    let sheets = store.sheets(&style.symbol_options(), &wanted);
    // a page 4 grid steps wide and 1 high (plus its border), the part's ends at its sides: a line
    // across it
    let step = f(crate::draw::PT_PER_GRID);
    let pt = crate::draw::PT_PER_GRID * 72.27 / 72.;
    let log = format!(
        "SPECTRUM page 1\nSPECTRUM half {half}pt\nSPECTRUM box -{half}pt -{h}pt {half}pt {h}pt\n",
        half = 2. * pt,
        h = pt / 2.
    );
    let page = DrawnPage {
        width: 4. * step + 2.,
        height: step + 2.,
        shapes: vec![Shape::Path {
            segments: vec![
                Seg::Move(Pt::new(1., 1. + step / 2.)),
                Seg::Line(Pt::new(1. + 4. * step, 1. + step / 2.)),
            ],
            fill: None,
            stroke: Some(Stroke::INK),
        }],
    };
    store.drawn(
        &sheets[0].key,
        Ok(&DrawnSheet {
            pages: vec![page],
            log,
        }),
    );
    let shapes = Shapes::new(&style, &store);
    assert_eq!(store.failure(&style.symbol_options(), "resistor"), None);
    assert!(shapes.symbol("resistor", &[]).is_some());
    assert_eq!(
        shapes.shape("resistor", &[]).length.map(f64::round),
        Some(4.)
    );
    let upright = model(&json!([
        { "id": "e1", "kind": "path", "type": "resistor", "a": { "x": 0, "y": 0 }, "b": { "x": 0, "y": 8 } }
    ]));
    let scene = scene(&upright, &style, &shapes);
    let Some(Shape::Path { segments, .. }) = scene.items[0]
        .shapes
        .iter()
        .find(|s| matches!(s, Shape::Path { .. }))
    else {
        panic!("no symbol: {:?}", scene.items[0].shapes)
    };
    let [Seg::Move(from), Seg::Line(to)] = segments[..] else {
        panic!("{segments:?}")
    };
    // along the part: straight up the canvas about its middle, (0, 4) with y up
    assert!(from.x.abs() < 1e-3 && to.x.abs() < 1e-3, "{from:?} {to:?}");
    assert!(
        (from.y + 2.).abs() < 0.01 && (to.y + 6.).abs() < 0.01,
        "{from:?} {to:?}"
    );
    assert_eq!(glyph(&shapes, resistor).len(), 1);
}

#[test]
fn no_label_covers_a_symbol_or_another_label() {
    let store = SymbolStore::new();
    let fixture: Value =
        serde_json::from_str(include_str!("../../../../tests/fixtures/circuits.json"))
            .unwrap_or(Value::Null);
    let mut labels = 0;
    for case in fixture["cases"].as_array().into_iter().flatten() {
        let name = case["name"].as_str().unwrap_or_default();
        let model = CircuitModel::read(&case["model"]).unwrap_or_default();
        let style = style(&case["style"]);
        let (_, taken) = drawn(&model, &style, &Shapes::new(&style, &store));
        // (the catalogue's pictures laid out in rows for the writer's check sit on each other)
        if name != "pics" || !taken.crowded() {
            assert_eq!(taken.overlaps(), 0, "{name}");
        }
        labels += taken.labels();
    }
    assert!(labels > 1000, "{labels}");
    // every circuit 2.8 starts a drawing with
    for starter in crate::catalogue::starters() {
        let Some(drawing) = starter.drawing().filter(|d| d.pkg() == Some("circuitikz")) else {
            continue;
        };
        let model = CircuitModel::read(drawing.model()).unwrap_or_default();
        let style = CircuitStyle::read(drawing.style());
        let (scene, taken) = drawn(&model, &style, &Shapes::new(&style, &store));
        assert_eq!(taken.overlaps(), 0, "{}", starter.title);
        assert!(
            scene.bounds().is_some() || model.elements.is_empty(),
            "{}",
            starter.title
        );
    }
}

#[test]
fn a_crowded_label_moves_out_along_its_side() {
    let mut taken = Taken::default();
    taken.block((P::new(-2., -1.), P::new(2., 1.)));
    let size = TextSize { w: 2., h: 1. };
    let first = taken.place(P::new(0., 1.5), size, P::new(0., 1.));
    assert_eq!(first, P::new(0., 1.5));
    // the same place again: up past the first
    let second = taken.place(P::new(0., 1.5), size, P::new(0., 1.));
    assert_eq!(second, P::new(0., 2.5));
    // onto the symbol: out to its edge
    let third = taken.place(P::new(0., 0.), size, P::new(0., -1.));
    assert_eq!(third, P::new(0., -1.5));
    assert_eq!((taken.overlaps(), taken.labels()), (0, 3));
}
