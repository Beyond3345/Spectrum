//! Reusable sub-circuits: picking parts and wires into a named block with pins on its edge,
//! placing instances of it, and taking an instance apart again. The model keeps a block's
//! elements in its own frame, so writing it as a CircuiTikZ pic or expanding it for Zap is only a
//! matter of translating its points.

use super::edit::{self, Ids};
use super::geometry::{Locator, ShapeOf, Turn, find_junctions, place_node_offset, wire_path};
use super::model::{
    CataloguePart, CircuitModel, Element, End, Mark, NodePart, PathPart, SubCircuit,
    SubCircuitPart, SubCircuitPin, Wire, part,
};
use crate::draw::{P, annotate};
use crate::format::js_round;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// The next free definition name: `sub1`, `sub2`, …
pub fn next_name(model: &CircuitModel) -> String {
    (1..=u32::MAX)
        .map(|n| format!("sub{n}"))
        .find(|name| model.subcircuit(name).is_none())
        .unwrap_or_else(|| "sub".to_owned())
}

fn same(a: P, b: P) -> bool {
    (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3
}

/// A point where the block meets the rest of the drawing.
struct Edge {
    at: P,
}

/// The picked elements, the annotations left out.
fn picked<'a>(model: &'a CircuitModel, ids: &Ids) -> Vec<&'a Element> {
    model
        .elements
        .iter()
        .filter(|el| ids.contains(el.id()) && !matches!(el, Element::Annotation(_)))
        .collect()
}

/// Every point a selected element touches, once per element: a pin, an end or a wire's end.
fn touches(locator: &Locator, el: &Element) -> Vec<P> {
    match el {
        Element::Node(NodePart { at, .. }) | Element::SubCircuit(SubCircuitPart { at, .. }) => {
            let pins: Vec<P> = locator.pins(el).into_iter().map(|pin| pin.at).collect();
            // the middle of a transistor isn't a place a wire goes to
            if pins.is_empty() { vec![*at] } else { pins }
        }
        Element::Path(path) => vec![locator.pos(&path.a), locator.pos(&path.b)],
        Element::Wire(wire) => wire
            .points
            .len()
            .checked_sub(1)
            .and_then(|last| {
                let first = wire.points.first()?;
                let last = wire.points.get(last)?;
                Some(vec![locator.pos(first), locator.pos(last)])
            })
            .unwrap_or_default(),
        Element::Annotation(_) => Vec::new(),
    }
}

/// The points the block exposes: where exactly one selected element ends, so a point two of them
/// share is a joint inside it.
fn edges(locator: &Locator, selection: &[&Element]) -> Vec<P> {
    #[allow(clippy::cast_possible_truncation, reason = "grid steps in thousandths")]
    let key = |p: P| (js_round(p.x * 1000.) as i64, js_round(p.y * 1000.) as i64);
    let mut seen: Vec<((i64, i64), P, usize)> = Vec::new();
    for el in selection {
        let mut own: Vec<((i64, i64), P)> = Vec::new();
        for at in touches(locator, el) {
            let k = key(at);
            if !own.iter().any(|(have, _)| *have == k) {
                own.push((k, at));
            }
        }
        for (k, at) in own {
            match seen.iter_mut().find(|(have, _, _)| *have == k) {
                Some((_, _, count)) => *count += 1,
                None => seen.push((k, at, 1)),
            }
        }
    }
    let mut edge: Vec<Edge> = seen
        .into_iter()
        .filter(|(_, _, count)| *count == 1)
        .map(|(_, at, _)| Edge {
            at: P::new(js_round(at.x), js_round(at.y)),
        })
        .collect();
    // top to bottom, then left to right: p1 is the top pin, as the code writes them
    edge.sort_by(|a, b| b.at.y.total_cmp(&a.at.y).then(a.at.x.total_cmp(&b.at.x)));
    edge.dedup_by(|a, b| same(a.at, b.at));
    edge.into_iter().map(|edge| edge.at).collect()
}

/// The blocks the drawing's instances stand for, the ones inside another block too.
pub fn placed_blocks(model: &CircuitModel) -> HashSet<String> {
    model
        .all_elements()
        .filter_map(|el| Some(el.sub_circuit()?.kind.clone()))
        .collect()
}

/// Leaves out the blocks whose last instance was just deleted. `before`: [`placed_blocks`] as it was,
/// so a block the code defines and never places stays.
pub fn forget_unplaced(model: &mut CircuitModel, mut before: HashSet<String>) {
    loop {
        let placed = placed_blocks(model);
        // a block left out takes with it the instances it held
        let gone = |def: &SubCircuit| before.contains(&def.name) && !placed.contains(&def.name);
        let Some(at) = model.subcircuits.iter().position(gone) else {
            return;
        };
        let def = model.subcircuits.remove(at);
        before.extend(
            def.elements
                .iter()
                .filter_map(|el| Some(el.sub_circuit()?.kind.clone())),
        );
    }
}

/// Copied elements, with the blocks they stand for: those can be gone from the drawing by the
/// paste (a Cut takes a block's last instance).
#[derive(Default, Serialize, Deserialize)]
pub struct Clip {
    pub elements: Vec<Element>,
    #[serde(default)]
    pub subcircuits: Vec<SubCircuit>,
}

impl Clip {
    pub fn new(model: &CircuitModel, elements: Vec<Element>) -> Self {
        let mut only = CircuitModel {
            elements,
            junctions: Vec::new(),
            subcircuits: model.subcircuits.clone(),
        };
        let all = only.subcircuits.iter().map(|def| def.name.clone());
        let all = all.collect();
        forget_unplaced(&mut only, all);
        Self {
            elements: only.elements,
            subcircuits: only.subcircuits,
        }
    }

    /// The elements to paste, the blocks they stand for put in the drawing where it hasn't them:
    /// under another name when that one is another block's by now.
    pub fn onto(mut self, model: &mut CircuitModel) -> Vec<Element> {
        let mut named: HashMap<String, String> = HashMap::new();
        let follow = |elements: &mut [Element], named: &HashMap<String, String>| {
            for el in elements {
                if let Element::SubCircuit(sub) = el
                    && let Some(name) = named.get(&sub.kind)
                {
                    sub.kind.clone_from(name);
                }
            }
        };
        for mut def in self.subcircuits {
            follow(&mut def.elements, &named);
            match model.subcircuit(&def.name) {
                Some(have) if *have == def => continue,
                Some(_) => {
                    let name = next_name(model);
                    named.insert(std::mem::replace(&mut def.name, name.clone()), name);
                }
                None => {}
            }
            model.subcircuits.push(def);
        }
        follow(&mut self.elements, &named);
        self.elements
    }
}

/// The point a model point has in the block's frame.
fn local(p: P, origin: P) -> P {
    P::new(js_round(p.x - origin.x), js_round(p.y - origin.y))
}

fn local_end(end: &End, origin: P, selection: &Ids, locator: &Locator) -> End {
    match end {
        End::Point(p) => End::Point(local(*p, origin)),
        End::Pin { part, .. } if selection.contains(part.as_str()) => end.clone(),
        End::Pin { .. } => End::Point(local(locator.pos(end), origin)),
    }
}

/// Groups the picked parts and wires into a new reusable block with a pin wherever the selection
/// ended open, replaces them with an instance of it, and returns that instance's id.
pub fn group(model: &mut CircuitModel, ids: &Ids, shape_of: ShapeOf) -> Option<String> {
    let selection = picked(model, ids);
    if selection.is_empty() {
        return None;
    }
    let locator = Locator::new(model, shape_of);
    let edges = edges(&locator, &selection);
    // the block's frame: the low corner of everything it holds, so its points are positive
    let mut lo = P::new(f64::INFINITY, f64::INFINITY);
    for el in &selection {
        for at in touches(&locator, el) {
            lo = P::new(lo.x.min(at.x), lo.y.min(at.y));
        }
    }
    let origin = P::new(js_round(lo.x), js_round(lo.y));
    let name = next_name(model);
    let pins: Vec<SubCircuitPin> = edges
        .iter()
        .enumerate()
        .map(|(i, at)| SubCircuitPin {
            name: format!("p{}", i + 1),
            at: local(*at, origin),
        })
        .collect();
    let mut elements: Vec<Element> = Vec::new();
    for el in &selection {
        let mut moved = (*el).clone();
        match &mut moved {
            Element::Node(node) => node.at = local(node.at, origin),
            Element::Path(path) => {
                path.a = local_end(&path.a, origin, ids, &locator);
                path.b = local_end(&path.b, origin, ids, &locator);
            }
            Element::Wire(wire) => {
                for point in &mut wire.points {
                    *point = local_end(point, origin, ids, &locator);
                }
            }
            Element::SubCircuit(sub) => sub.at = local(sub.at, origin),
            Element::Annotation(_) => {}
        }
        elements.push(moved);
    }
    let mut inner = CircuitModel {
        elements,
        junctions: Vec::new(),
        subcircuits: Vec::new(),
    };
    // ends that landed on a pin inside the block take hold of it, as they did outside
    edit::tidy(&mut inner, shape_of);
    let junctions = find_junctions(&inner, shape_of);
    let number = name.strip_prefix("sub").unwrap_or(&name);
    let definition = SubCircuit {
        name: name.clone(),
        label: Some(format!("Sub-circuit {number}")),
        pins,
        elements: inner.elements,
        junctions,
        other: serde_json::Map::new(),
    };
    // the picked ones leave the drawing, what held them left where they were; an annotation isn't
    // in the block, so it stays
    let taken: Vec<String> = selection.iter().map(|el| el.id().to_owned()).collect();
    edit::remove(model, &taken.iter().map(String::as_str).collect(), shape_of);
    model.subcircuits.push(definition);
    let id = model.new_id();
    let mut part = SubCircuitPart::new(id.clone(), &name, origin);
    part.name = Some(model.next_name("S"));
    model.elements.push(Element::SubCircuit(part));
    edit::tidy(model, shape_of);
    Some(id)
}

/// Where a definition point lands for an instance, its turns applied: exactly, but for the noise
/// of a turn (a block turned 45° isn't on the grid, and its parts have to meet its pins).
fn placed(turn: Turn, at: P, p: P) -> P {
    let offset = place_node_offset(turn, p);
    let clean = |v: f64| js_round(v * 1e6) / 1e6;
    P::new(clean(at.x + offset.x), clean(at.y + offset.y))
}

/// A part's own turn inside a block turned `outer`: TikZ flips first and then turns, and a flip
/// turns what is in it the other way round.
fn turned_in(outer: Turn, own: Turn) -> Turn {
    let flipped = outer.flip_x != outer.flip_y;
    let rotate = if flipped { -own.rotate } else { own.rotate };
    Turn {
        rotate: (outer.rotate + rotate).rem_euclid(360.),
        flip_x: own.flip_x != outer.flip_x,
        flip_y: own.flip_y != outer.flip_y,
    }
}

/// A part between two points in a flipped block: its symbol and what is written beside it go to
/// its other side.
// ponytail: a value with no label, and a current or flow with no side of its own, stay where
// circuitikz puts them; the model has no side for the first
fn mirrored(path: &mut PathPart) {
    if part(&path.kind).is_some_and(CataloguePart::mirrors) {
        path.mirror = !path.mirror;
    }
    let label = Mark::written(path.label.as_ref());
    if let Some(mark) = path.label.as_mut().filter(|_| label) {
        mark.side = (mark.side.as_deref() != Some("_")).then(|| "_".to_owned());
    }
    let marks = [&mut path.voltage, &mut path.current, &mut path.flow];
    for mark in marks.into_iter().flatten() {
        mark.side = match mark.side.as_deref() {
            Some("^") => Some("_".to_owned()),
            Some("_") => Some("^".to_owned()),
            _ => mark.side.take(),
        };
    }
}

/// A wire's points and bends turned with its block. A quarter turn makes across-then-up up-then-
/// across; any other turn makes each bend the corner it passes through, its marks on its first leg.
fn turned_wire(wire: &mut Wire, turn: Turn, at: P, locator: &Locator) {
    let quarters = turn.rotate.rem_euclid(180.);
    let bent = wire.routes.iter().any(|route| route != "--");
    if bent && quarters != 0. && (quarters - 90.).abs() > 1e-9 {
        let old = wire.clone();
        let (mut routes, mut currents, mut flows) = (0, Vec::new(), Vec::new());
        wire.points.truncate(1);
        for i in 1..old.points.len() {
            let ends = [&old.points[i - 1], &old.points[i]].map(|end| locator.pos(end));
            let corners = wire_path(&ends, &[old.route(i - 1)]);
            let inner = &corners[1..corners.len().max(2) - 1];
            wire.points.extend(inner.iter().copied().map(End::Point));
            wire.points.push(old.points[i].clone());
            routes += inner.len() + 1;
            currents.push(old.current(i - 1).cloned());
            flows.push(old.flow(i - 1).cloned());
            currents.resize(routes, None);
            flows.resize(routes, None);
        }
        wire.routes = vec!["--".to_owned(); routes];
        wire.currents = old.currents.is_some().then_some(currents);
        wire.flows = old.flows.is_some().then_some(flows);
    } else if bent && quarters != 0. {
        for route in &mut wire.routes {
            match route.as_str() {
                "-|" => "|-".clone_into(route),
                "|-" => "-|".clone_into(route),
                _ => {}
            }
        }
    }
    for point in &mut wire.points {
        *point = placed_end(point, turn, at);
    }
}

/// The elements a definition has for a block turned `turn` at `at`, their ids kept: `paste` gives
/// them new ones. `blocks`: the drawing's, for a block inside this one. Text moves with the block
/// and stays upright, as it does when it is turned with other things on the canvas.
fn instance_items(
    definition: &SubCircuit,
    turn: Turn,
    at: P,
    blocks: &[SubCircuit],
    shape_of: ShapeOf,
) -> Vec<Element> {
    let inner_model = CircuitModel {
        elements: definition.elements.clone(),
        junctions: Vec::new(),
        subcircuits: blocks.to_vec(),
    };
    let locator = Locator::new(&inner_model, shape_of);
    let mut items: Vec<Element> = Vec::new();
    for el in &definition.elements {
        let mut placed_el = el.clone();
        match &mut placed_el {
            Element::Node(node) => {
                node.at = placed(turn, at, node.at);
                if !edit::is_text(el) {
                    let own = turned_in(turn, Turn::from(&*node));
                    node.rotate = Some(own.rotate);
                    (node.flip_x, node.flip_y) = (own.flip_x, own.flip_y);
                }
            }
            Element::Path(path) => {
                path.a = placed_end(&path.a, turn, at);
                path.b = placed_end(&path.b, turn, at);
                if turn.flip_x != turn.flip_y {
                    mirrored(path);
                }
            }
            Element::Wire(wire) => turned_wire(wire, turn, at, &locator),
            Element::SubCircuit(inner) => {
                inner.at = placed(turn, at, inner.at);
                let own = turned_in(turn, Turn::from(&*inner));
                inner.rotate = Some(own.rotate);
                (inner.flip_x, inner.flip_y) = (own.flip_x, own.flip_y);
            }
            Element::Annotation(a) => {
                let origin = Some(P::default());
                if turn.flip_x {
                    annotate::flipped(a, true, origin);
                }
                if turn.flip_y {
                    annotate::flipped(a, false, origin);
                }
                if turn.rotate != 0. {
                    annotate::turned(a, turn.rotate, origin);
                }
                annotate::moved(a, at);
            }
        }
        items.push(placed_el);
    }
    items
}

/// The definition as a block turned `turn` has it, about its own point: what a turned instance
/// is written from, as TikZ turns a pic's points and not the symbols on them.
pub fn turned(
    definition: &SubCircuit,
    turn: Turn,
    blocks: &[SubCircuit],
    shape_of: ShapeOf,
) -> SubCircuit {
    let at = P::default();
    SubCircuit {
        elements: instance_items(definition, turn, at, blocks, shape_of),
        pins: definition
            .pins
            .iter()
            .map(|pin| SubCircuitPin {
                name: pin.name.clone(),
                at: placed(turn, at, pin.at),
            })
            .collect(),
        junctions: definition
            .junctions
            .iter()
            .map(|end| placed_end(end, turn, at))
            .collect(),
        ..definition.clone()
    }
}

/// A definition point of an element end: pins stay pins, a plain point turns with the block.
fn placed_end(end: &End, turn: Turn, at: P) -> End {
    match end {
        End::Point(p) => End::Point(placed(turn, at, *p)),
        End::Pin { .. } => end.clone(),
    }
}

/// Takes a block instance apart: its definition's parts and wires take its place, whatever held
/// its pins takes hold of what is there now. Returns the new elements' ids.
pub fn expand(model: &mut CircuitModel, ids: &Ids, shape_of: ShapeOf) -> Option<Vec<String>> {
    let mut inserted: Vec<String> = Vec::new();
    let instances: Vec<String> = model
        .elements
        .iter()
        .filter(|el| ids.contains(el.id()))
        .filter(|el| el.sub_circuit().is_some())
        .map(|el| el.id().to_owned())
        .collect();
    for id in instances {
        inserted.extend(expand_one(model, &id, shape_of)?);
    }
    (!inserted.is_empty()).then_some(inserted)
}

/// One instance, taken apart.
fn expand_one(model: &mut CircuitModel, id: &str, shape_of: ShapeOf) -> Option<Vec<String>> {
    let sub = model.find(id).and_then(Element::sub_circuit).cloned()?;
    let definition = model.subcircuit(&sub.kind).cloned()?;
    let locator = Locator::new(model, shape_of);
    let pin_points: HashMap<String, P> = definition
        .pins
        .iter()
        .map(|pin| (pin.name.clone(), locator.pos(&End::pin(id, &pin.name))))
        .collect();
    let turn = Turn::from(&sub);
    let items = instance_items(&definition, turn, sub.at, &model.subcircuits, shape_of);
    let inserted = edit::paste(model, &items, P::default());
    // where each of the instance's pins landed: on a path's end, else on the point itself
    let mut holds: HashMap<String, End> = HashMap::new();
    for (pin, at) in &pin_points {
        let mut held = End::Point(*at);
        for el in model
            .elements
            .iter()
            .filter(|el| inserted.iter().any(|new| new == el.id()))
        {
            if let Element::Path(path) = el {
                for (name, end) in [("a", &path.a), ("b", &path.b)] {
                    if end.point().is_some_and(|p| same(p, *at)) {
                        held = End::pin(&path.id, name);
                        break;
                    }
                }
            }
        }
        holds.insert(pin.clone(), held);
    }
    // whatever held the instance's pins holds what is at that point now
    let remap = |end: &End| -> End {
        let End::Pin { part, pin } = end else {
            return end.clone();
        };
        if part != id {
            return end.clone();
        }
        holds.get(pin).cloned().unwrap_or_else(|| {
            pin_points
                .get(pin)
                .map_or_else(|| end.clone(), |at| End::Point(*at))
        })
    };
    for el in &mut model.elements {
        if inserted.iter().any(|new| new == el.id()) {
            continue;
        }
        match el {
            Element::Path(path) => {
                path.a = remap(&path.a);
                path.b = remap(&path.b);
            }
            Element::Wire(wire) => {
                for point in &mut wire.points {
                    *point = remap(point);
                }
            }
            _ => {}
        }
    }
    model.junctions = model.junctions.iter().map(remap).collect();
    edit::remove(model, &HashSet::from([id]), shape_of);
    edit::tidy(model, shape_of);
    Some(inserted)
}

/// The drawing with every block instance taken apart, for a target that has no blocks (Zap):
/// nested blocks too, depth first. `None` when a block has nested itself.
pub fn flattened(model: &CircuitModel, shape_of: ShapeOf) -> Option<CircuitModel> {
    let mut flat = model.clone();
    for _ in 0..64 {
        let Some(id) = flat
            .elements
            .iter()
            .find(|el| el.sub_circuit().is_some())
            .map(|el| el.id().to_owned())
        else {
            flat.subcircuits.clear();
            return Some(flat);
        };
        expand_one(&mut flat, &id, shape_of)?;
    }
    None
}

#[cfg(test)]
mod tests;
