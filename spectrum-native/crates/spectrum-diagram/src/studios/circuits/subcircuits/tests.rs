//! Reusable blocks: picking parts and wires into one, placing it, writing it as a pic and
//! reading it back, and taking an instance apart again.

use super::*;
use crate::draw::P;
use crate::studio::raw_lines;
use crate::studios::circuits::geometry::placeholder_shape;
use serde_json::json;
use std::collections::HashSet;

fn picture() -> CircuitModel {
    CircuitModel::read(&json!({
        "elements": [
            { "id": "e1", "kind": "path", "type": "resistor", "a": { "x": 0, "y": 0 },
              "b": { "x": 8, "y": 0 }, "label": { "text": "R_1" } },
            { "id": "e2", "kind": "wire", "points": [{ "x": 0, "y": 0 }, { "x": -4, "y": 0 }],
              "routes": ["--"] },
            { "id": "e3", "kind": "wire", "points": [{ "x": 8, "y": 0 }, { "x": 12, "y": 0 }],
              "routes": ["--"] }
        ],
        "junctions": []
    }))
    .unwrap_or_default()
}

fn picks<'a>(ids: &[&'a str]) -> HashSet<&'a str> {
    ids.iter().copied().collect()
}

#[test]
fn parts_and_wires_group_into_a_block_with_pins_and_an_instance() {
    let mut model = picture();
    let id = group(&mut model, &picks(&["e1", "e2"]), &placeholder_shape).unwrap_or_default();
    // the block: two exposed ends, its parts moved into its own frame
    assert_eq!(model.subcircuits.len(), 1);
    let def = &model.subcircuits[0];
    assert_eq!(def.name, "sub1");
    assert_eq!(def.title(), "Sub-circuit 1");
    assert_eq!(
        def.pins,
        [
            SubCircuitPin {
                name: "p1".into(),
                at: P::new(0., 0.)
            },
            SubCircuitPin {
                name: "p2".into(),
                at: P::new(12., 0.)
            }
        ]
    );
    assert_eq!(def.elements.len(), 2);
    // and the instance stands where the parts did
    let sub = model.find(&id).and_then(Element::sub_circuit).cloned();
    let Some(sub) = sub else {
        panic!("no instance")
    };
    assert_eq!((sub.at, sub.name.as_deref()), (P::new(-4., 0.), Some("S1")));
    // the wire that was outside holds the instance's pin now
    let Some(Element::Wire(wire)) = model.find("e3") else {
        panic!("no outer wire")
    };
    assert_eq!(wire.points[0], End::pin(&id, "p2"));
    // the file reads back as the same drawing
    assert_eq!(CircuitModel::read(&model.to_value()), Ok(model.clone()));
}

#[test]
fn the_block_is_a_pic_and_reads_back_to_the_same_code() {
    let mut model = picture();
    group(&mut model, &picks(&["e1", "e2"]), &placeholder_shape);
    let style = super::super::style::CircuitStyle::read(&serde_json::Map::new());
    let code = super::super::code::circuit_code(&model, style.clone(), &[]);
    for needle in [
        "\\tikzset{spectrum/subcircuit/sub1/.pic={",
        "% Sub-circuit 1",
        "\\coordinate (-p1) at (0,0);",
        "\\coordinate (-p2) at (3,0);",
        "\\draw (1,0) to[R, l={$R_1$}] (3,0);",
        "\\draw (1,0) -- (0,0);",
        "\\pic (S1) at (-1,0) {spectrum/subcircuit/sub1};",
    ] {
        assert!(code.body.contains(needle), "{needle}\n{}", code.body);
    }
    let parsed = super::super::parse::parse(&code.body, None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(raw_lines(&parsed.raw), 0, "{:?}", parsed.raw);
    let read = CircuitModel::read(&parsed.model).unwrap_or_default();
    assert_eq!(read.subcircuits, model.subcircuits);
    let again = super::super::code::circuit_code(&read, style, &parsed.raw);
    assert_eq!(again.body, code.body);
}

#[test]
fn an_instance_expands_back_into_its_parts() {
    let mut model = picture();
    let id = group(&mut model, &picks(&["e1", "e2"]), &placeholder_shape).unwrap_or_default();
    let inserted =
        expand(&mut model, &picks(&[id.as_str()]), &placeholder_shape).unwrap_or_default();
    assert_eq!(inserted.len(), 2);
    assert!(model.elements.iter().all(|el| el.sub_circuit().is_none()));
    // the definition stays: other instances may still want it
    assert_eq!(model.subcircuits.len(), 1);
    // the outer wire holds the resistor's end, which is where its pin was
    let Some(Element::Wire(wire)) = model.find("e3") else {
        panic!("no outer wire")
    };
    let End::Pin { part, pin } = &wire.points[0] else {
        panic!("not reattached: {:?}", wire.points[0])
    };
    assert_eq!(&**pin, "b");
    assert!(matches!(model.find(part), Some(Element::Path(path)) if path.kind == "resistor"));
}

#[test]
fn a_turned_instance_carries_its_pins_and_reads_back() {
    let mut model = picture();
    let id = group(&mut model, &picks(&["e1", "e2"]), &placeholder_shape).unwrap_or_default();
    let picked = picks(&[id.as_str()][..]);
    super::super::edit::rotate(&mut model, &picked, 90., &placeholder_shape);
    let Some(Element::SubCircuit(sub)) = model.find(&id) else {
        panic!("no instance")
    };
    assert_eq!(sub.rotate, Some(90.));
    // p2 was 12 steps across; a quarter turn puts it 12 steps up from the block's point
    let locator = Locator::new(&model, &placeholder_shape);
    let pin = locator.pos(&End::pin(&id, "p2"));
    assert!(
        (pin.x + 4.).abs() < 1e-9 && (pin.y - 12.).abs() < 1e-9,
        "{pin:?}"
    );
    let style = super::super::style::CircuitStyle::read(&serde_json::Map::new());
    let code = super::super::code::circuit_code(&model, style, &[]);
    assert!(
        code.body
            .contains(r"\pic[rotate=90] (S1) at (-1,0) {spectrum/subcircuit/sub1};"),
        "{}",
        code.body
    );
    let parsed = super::super::parse::parse(&code.body, None).unwrap_or_else(|e| panic!("{e}"));
    let read = CircuitModel::read(&parsed.model).unwrap_or_default();
    let sub = read
        .elements
        .iter()
        .find_map(Element::sub_circuit)
        .unwrap_or_else(|| panic!("no instance after reading"));
    assert_eq!(sub.rotate, Some(90.));
}

/// diagram-a-11
#[test]
fn a_block_turned_with_other_parts_still_meets_their_wires() {
    for step in [90., -90., 180.] {
        let mut model = picture();
        let id = group(&mut model, &picks(&["e1", "e2"]), &placeholder_shape).unwrap_or_default();
        // the wire ends where the pin is, without holding it
        if let Some(Element::Wire(wire)) = model.elements.iter_mut().find(|el| el.id() == "e3") {
            wire.points[0] = End::Point(P::new(8., 0.));
        }
        let picked = picks(&[id.as_str(), "e3"][..]);
        super::super::edit::rotate(&mut model, &picked, step, &placeholder_shape);
        let pin = Locator::new(&model, &placeholder_shape).pos(&End::pin(&id, "p2"));
        let Some(Element::Wire(wire)) = model.find("e3") else {
            panic!("no outer wire")
        };
        let end = wire.points[0].point().unwrap_or_default();
        let off = (pin.x - end.x).hypot(pin.y - end.y);
        assert!(off < 1e-9, "{step}: {pin:?}, {end:?}");
    }
}

#[test]
fn a_block_reads_from_json_and_a_definitions_instances_follow_it() {
    let mut model = picture();
    let id = group(&mut model, &picks(&["e1", "e2"]), &placeholder_shape).unwrap_or_default();
    let value = model.to_value();
    assert!(
        value
            .get("subcircuits")
            .is_some_and(serde_json::Value::is_array)
    );
    // a model without blocks keeps no subcircuits key, as before
    let plain = CircuitModel::read(&json!({ "elements": [], "junctions": [] })).unwrap_or_default();
    assert!(plain.to_value().get("subcircuits").is_none());
    let read = CircuitModel::read(&value).unwrap_or_default();
    assert_eq!(read, model);
    // a moved instance carries its pins with it
    let mut moved = read;
    if let Some(Element::SubCircuit(sub)) = moved.find_mut(&id) {
        sub.at = P::new(20., 0.);
    }
    let locator = Locator::new(&moved, &placeholder_shape);
    assert_eq!(locator.pos(&End::pin(&id, "p2")), P::new(32., 0.));
}
