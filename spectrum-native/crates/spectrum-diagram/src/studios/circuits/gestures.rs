//! What the canvas's clicks and drags do to a circuit (2.8's `Canvas.tsx` pointer half): a part
//! placed with its pins on the grid or on a nearby pin, a two-terminal part or a wire drawn from
//! point to point, the selection moved with the wires that join it, an end dragged by its handle.

use super::edit::{self, Ids};
use super::geometry::{Locator, ShapeOf, SnapPin, find_junctions, pin_axis, snap_delta};
use super::model::{CircuitModel, Element, End, NodePart, PartKind, SubCircuitPart, Wire, part};
use crate::draw::P;
use crate::draw::annotate::{self, PresetItem};
use crate::scene::Gesture;
use serde_json::Map;

/// How near, in grid steps, a pin pulls what is put down: 2.8's 12 pixels at 100 %.
const SNAP: f64 = 1.2;

/// Every pin and wire point, for snapping to: all but `skip`'s.
fn pins(model: &CircuitModel, shape_of: ShapeOf, skip: &dyn Fn(&Element) -> bool) -> Vec<P> {
    let locator = Locator::new(model, shape_of);
    model
        .elements
        .iter()
        .filter(|el| !skip(el))
        .flat_map(|el| match el {
            Element::Wire(wire) => wire.points.iter().map(|p| locator.pos(p)).collect(),
            _ => locator
                .pins(el)
                .into_iter()
                .map(|pin| pin.at)
                .collect::<Vec<_>>(),
        })
        .collect()
}

/// How near a pin a point the grid has already taken must be to go onto the pin: under a grid
/// step, so the grid points beside a pin stay free.
const PIN_REACH: f64 = 0.75;

/// A point onto the pin nearest it, else where the grid put it.
fn snapped(at: P, fixed: &[P]) -> P {
    fixed
        .iter()
        .copied()
        .filter(|pin| pin.distance(at) <= PIN_REACH)
        .min_by(|p, q| p.distance(at).total_cmp(&q.distance(at)))
        .unwrap_or(at)
}

/// Where a two-terminal part placed with a click, no drag, ends: 2 cm across, or for a voltage
/// between two points 2 cm down, + at the top.
fn click_end(kind: &str, a: P) -> P {
    if part(kind).is_some_and(|p| p.tikz == "open") {
        P::new(a.x, a.y - 8.)
    } else {
        P::new(a.x + 8., a.y)
    }
}

fn place_node(model: &mut CircuitModel, shape_of: ShapeOf, kind: &str, at: P) -> Vec<String> {
    let fixed = pins(model, shape_of, &|_| false);
    let offsets = shape_of(kind, &[]).pins;
    // a second one asked for at the same spot (Return again) goes to the free spot nearest it
    let taken = model
        .elements
        .iter()
        .any(|el| matches!(el, Element::Node(n) if n.kind == kind && n.at.distance(at) < 1.));
    let at = if taken {
        let ends = |at: P| -> Vec<P> {
            if offsets.is_empty() {
                vec![at]
            } else {
                offsets.iter().map(|(_, o)| at.plus(*o)).collect()
            }
        };
        edit::free_spot(at, ends, &along_parts(model, shape_of, fixed.clone()))
    } else {
        at
    };
    let mut placed = edit::new_node_part(model, kind, at);
    let moving: Vec<SnapPin> = if offsets.is_empty() {
        vec![SnapPin { at, axis: None }]
    } else {
        offsets
            .iter()
            .map(|(pin, offset)| SnapPin {
                at: at.plus(*offset),
                axis: pin_axis(&placed, pin),
            })
            .collect()
    };
    placed.at = at.plus(snap_delta(&moving, P::default(), &fixed, SNAP));
    let id = placed.id.clone();
    model.elements.push(Element::Node(placed));
    vec![id]
}

/// The pins, and points along every two-terminal part: what a part from the keyboard keeps off.
fn along_parts(model: &CircuitModel, shape_of: ShapeOf, mut taken: Vec<P>) -> Vec<P> {
    let locator = Locator::new(model, shape_of);
    for el in &model.elements {
        if let Element::Path(path) = el {
            taken.extend(edit::along(locator.pos(&path.a), locator.pos(&path.b)));
        }
    }
    taken
}

/// A reusable block placed from the parts list: its pins take the nearest pin or grid point.
fn place_subcircuit(
    model: &mut CircuitModel,
    shape_of: ShapeOf,
    name: &str,
    at: P,
) -> Option<Vec<String>> {
    let definition = model.subcircuit(name)?;
    let fixed = pins(model, shape_of, &|_| false);
    let offsets: Vec<(String, P)> = definition
        .pins
        .iter()
        .map(|pin| (pin.name.clone(), pin.at))
        .collect();
    let moving: Vec<SnapPin> = if offsets.is_empty() {
        vec![SnapPin { at, axis: None }]
    } else {
        offsets
            .iter()
            .map(|(_, offset)| SnapPin {
                at: at.plus(*offset),
                axis: None,
            })
            .collect()
    };
    let at = at.plus(snap_delta(&moving, P::default(), &fixed, SNAP));
    let id = model.new_id();
    let mut part = SubCircuitPart::new(id.clone(), name, at);
    part.name = Some(model.next_name("S"));
    model.elements.push(Element::SubCircuit(part));
    Some(vec![id])
}

fn place_path(
    model: &mut CircuitModel,
    shape_of: ShapeOf,
    kind: &str,
    ends: (P, P),
) -> Vec<String> {
    let fixed = pins(model, shape_of, &|_| false);
    let (mut a, mut b) = (snapped(ends.0, &fixed), snapped(ends.1, &fixed));
    if a.distance(b) < 1. {
        b = click_end(kind, a);
        let locator = Locator::new(model, shape_of);
        let taken = model.elements.iter().any(|el| {
            matches!(el, Element::Path(p)
                if locator.pos(&p.a).distance(a) < 1. && locator.pos(&p.b).distance(b) < 1.)
        });
        if taken {
            let span = b.minus(a);
            a = edit::free_spot(
                a,
                |at| edit::along(at, at.plus(span)),
                &along_parts(model, shape_of, fixed),
            );
            b = a.plus(span);
        }
    }
    let placed = edit::new_path_part(model, kind, a.into(), b.into());
    let id = placed.id.clone();
    model.elements.push(Element::Path(placed));
    vec![id]
}

fn add_annotations(model: &mut CircuitModel, tool: &str, points: &[P]) -> Option<Vec<String>> {
    let mut ids = Vec::new();
    if let Some(name) = tool.strip_prefix("preset:") {
        for item in annotate::preset(name, *points.first()?) {
            let id = model.new_id();
            ids.push(id.clone());
            model.elements.push(match item {
                PresetItem::Annotation(mut a) => {
                    a.id = id;
                    Element::Annotation(a)
                }
                PresetItem::Text {
                    at,
                    text,
                    colour,
                    bold,
                } => {
                    let mut node = NodePart::new(id, "text", at);
                    (node.text, node.colour, node.bold) = (Some(text), colour, bold);
                    Element::Node(node)
                }
            });
        }
    } else {
        let mut a = annotate::drawn(tool, points)?;
        a.id = model.new_id();
        ids.push(a.id.clone());
        model.elements.push(Element::Annotation(a));
    }
    (!ids.is_empty()).then_some(ids)
}

fn draw_wire(model: &mut CircuitModel, shape_of: ShapeOf, points: &[P]) -> Option<Vec<String>> {
    let fixed = pins(model, shape_of, &|_| false);
    let mut through: Vec<P> = Vec::new();
    for p in points {
        let p = snapped(*p, &fixed);
        if through.last().is_none_or(|last| last.distance(p) > 1e-6) {
            through.push(p);
        }
    }
    if through.len() < 2 {
        return None;
    }
    // straight when its ends line up, else across then up or down
    let routes = through
        .windows(2)
        .map(|pair| {
            let aligned =
                (pair[0].x - pair[1].x).abs() < 1e-6 || (pair[0].y - pair[1].y).abs() < 1e-6;
            if aligned { "--" } else { "-|" }.to_owned()
        })
        .collect();
    let id = model.new_id();
    model.elements.push(Element::Wire(Wire {
        id: id.clone(),
        points: through.into_iter().map(End::Point).collect(),
        routes,
        arrows: None,
        currents: None,
        flows: None,
        other: Map::new(),
    }));
    Some(vec![id])
}

/// The selection moved: ends on parts that move with it stay on them, the others let go; a wire
/// whose two ends are on parts that move goes with them.
fn move_by(model: &mut CircuitModel, shape_of: ShapeOf, given: &[String], delta: P) -> Option<()> {
    let mut ids: Ids = given
        .iter()
        .map(String::as_str)
        .filter(|id| model.find(id).is_some())
        .collect();
    let between: Vec<String> = model
        .elements
        .iter()
        .filter_map(|el| match el {
            Element::Wire(wire) if !ids.contains(wire.id.as_str()) => {
                let held = |end: Option<&End>| {
                    end.and_then(End::part)
                        .is_some_and(|part| ids.contains(part))
                };
                (held(wire.points.first()) && held(wire.points.last())).then(|| wire.id.clone())
            }
            _ => None,
        })
        .collect();
    ids.extend(between.iter().map(String::as_str));
    if ids.is_empty() {
        return None;
    }
    edit::detach(model, &ids, shape_of);
    edit::move_by(model, &ids, delta);
    edit::attach(model, &ids, shape_of);
    model.junctions = find_junctions(model, shape_of);
    Some(())
}

/// An end of a part, a point of a wire or a handle of an annotation dragged to `to`.
fn reshape(
    model: &mut CircuitModel,
    shape_of: ShapeOf,
    id: &str,
    handle: &str,
    to: P,
) -> Option<()> {
    let fixed = pins(model, shape_of, &|el| el.id() == id);
    let to = snapped(to, &fixed);
    let index: usize = handle.parse().ok()?;
    let locator = Locator::new(model, shape_of);
    let other = match model.find(id)? {
        Element::Path(path) => Some(locator.pos(if index == 0 { &path.b } else { &path.a })),
        _ => None,
    };
    // a part can't end where it starts
    if other.is_some_and(|other| other.distance(to) < 1e-6) {
        return None;
    }
    match model.find_mut(id)? {
        Element::Path(path) => match index {
            0 => path.a = End::Point(to),
            1 => path.b = End::Point(to),
            _ => return None,
        },
        Element::Wire(wire) => *wire.points.get_mut(index)? = End::Point(to),
        Element::Annotation(a) => {
            annotate::reshape(a, handle, to).then_some(())?;
        }
        Element::Node(_) | Element::SubCircuit(_) => return None,
    }
    edit::attach(model, &Ids::from([id]), shape_of);
    model.junctions = find_junctions(model, shape_of);
    Some(())
}

/// Applies a gesture: the ids to select next, `None` when it isn't one a circuit takes.
pub fn apply(
    model: &mut CircuitModel,
    shape_of: ShapeOf,
    gesture: &Gesture,
) -> Option<Vec<String>> {
    let kind_of = |tool: &str| part(tool.strip_prefix("part:")?);
    let placed = match gesture {
        Gesture::Place { tool, at } => {
            let at = P::from_canvas(*at);
            if let Some(name) = tool.strip_prefix("part:subcircuit:") {
                let made = place_subcircuit(model, shape_of, name, at)?;
                edit::tidy(model, shape_of);
                return Some(made);
            }
            match kind_of(tool) {
                Some(part) if part.kind == PartKind::Node => {
                    place_node(model, shape_of, &part.id, at)
                }
                Some(part) => place_path(model, shape_of, &part.id, (at, at)),
                None => add_annotations(model, tool, &[at])?,
            }
        }
        Gesture::Draw { tool, points } => {
            let points: Vec<P> = points.iter().map(|p| P::from_canvas(*p)).collect();
            let (first, last) = (*points.first()?, *points.last()?);
            if let Some(name) = tool.strip_prefix("part:subcircuit:") {
                let made = place_subcircuit(model, shape_of, name, first)?;
                edit::tidy(model, shape_of);
                return Some(made);
            }
            match kind_of(tool) {
                Some(part) if part.kind == PartKind::Path => {
                    place_path(model, shape_of, &part.id, (first, last))
                }
                Some(part) => place_node(model, shape_of, &part.id, first),
                None if tool == "wire" => draw_wire(model, shape_of, &points)?,
                None => add_annotations(model, tool, &points)?,
            }
        }
        Gesture::Move { ids, dx, dy } => {
            move_by(
                model,
                shape_of,
                ids,
                P::new(f64::from(*dx), -f64::from(*dy)),
            )?;
            return Some(ids.clone());
        }
        Gesture::Reshape { id, handle, to } => {
            reshape(model, shape_of, id, handle, P::from_canvas(*to))?;
            return Some(vec![id.clone()]);
        }
        Gesture::Connect { .. } => return None,
    };
    edit::tidy(model, shape_of);
    Some(placed)
}
