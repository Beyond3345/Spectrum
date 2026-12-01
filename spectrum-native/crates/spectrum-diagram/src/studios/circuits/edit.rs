//! Edits to a circuit (2.8's `edit.ts`): adding, moving, attaching, turning, flipping, deleting,
//! copying and pasting. Each changes the model; [`tidy`] then lets ends that landed on a pin take
//! hold of it and works the junction dots out again.

use super::geometry::{Locator, ShapeOf, find_junctions};
use super::model::{CircuitModel, Element, End, Mark, NodePart, PathPart, part};
use crate::draw::P;
use crate::draw::annotate;
use crate::format::js_round;
use std::collections::{HashMap, HashSet};

/// The ids an edit is for.
pub type Ids<'a> = HashSet<&'a str>;

fn same(p: P, q: P) -> bool {
    (p.x - q.x).abs() < 1e-3 && (p.y - q.y).abs() < 1e-3
}

/// The next free label of a letter among the path parts' labels or voltages: `R_1`, `R_2`, …
/// `R_{10}`.
fn next_mark(
    model: &CircuitModel,
    letter: &str,
    taken: impl Fn(&PathPart) -> Option<&Mark>,
) -> Mark {
    let used: HashSet<String> = model
        .elements
        .iter()
        .filter_map(|el| match el {
            Element::Path(path) => taken(path),
            _ => None,
        })
        .filter(|mark| !mark.text.is_empty())
        .map(|mark| mark.text.replace(['{', '}', '$'], ""))
        .collect();
    let n = (1..=u32::MAX)
        .find(|n| !used.contains(&format!("{letter}_{n}")))
        .unwrap_or(1);
    Mark::new(if n < 10 {
        format!("{letter}_{n}")
    } else {
        format!("{letter}_{{{n}}}")
    })
}

/// A new path part between two ends, labelled with the next number of its letter (`R_1`, `R_2`…), or
/// for a part that marks a voltage, with the next voltage (`v_1`, `v_2`…).
pub fn new_path_part(model: &CircuitModel, kind: &str, a: End, b: End) -> PathPart {
    let mut new = PathPart::new(model.new_id(), kind, a, b);
    if let Some(part) = part(kind) {
        if let Some(letter) = part.default_label.as_deref().filter(|l| !l.is_empty()) {
            new.label = Some(next_mark(model, letter, |el| el.label.as_ref()));
        }
        if let Some(letter) = part.default_voltage.as_deref().filter(|l| !l.is_empty()) {
            new.voltage = Some(next_mark(model, letter, |el| el.voltage.as_ref()));
        }
    }
    new
}

/// A new placed part, named with the next number of its letter (U1, U2…) when it has one.
pub fn new_node_part(model: &CircuitModel, kind: &str, at: P) -> NodePart {
    let mut new = NodePart::new(model.new_id(), kind, at);
    if let Some(letter) = part(kind)
        .and_then(|p| p.default_label.as_deref())
        .filter(|l| !l.is_empty())
    {
        new.name = Some(model.next_name(letter));
    }
    new
}

/// Points every 2 grid steps from a to b, both ends included: a two-terminal part's line, for
/// [`free_spot`].
pub fn along(a: P, b: P) -> Vec<P> {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a part's length in grid steps"
    )]
    let n = ((a.distance(b) / 2.).ceil() as usize).max(1);
    #[allow(clippy::cast_precision_loss, reason = "a handful of points")]
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            P::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
        })
        .collect()
}

/// Where a part placed from the keyboard goes: the point of a 0.5 cm grid (two steps) nearest
/// `centre` whose points, given by `ends(at)`, keep 4 grid steps (1 cm) from every point taken
/// (pins, wire points and points along parts).
// ponytail: points, not outlines, so a wide symbol may still touch its neighbour
pub fn free_spot(centre: P, ends: impl Fn(P) -> Vec<P>, taken: &[P]) -> P {
    const GAP: f64 = 4.;
    const REACH: i32 = 40;
    let base = P::new(js_round(centre.x / 2.) * 2., js_round(centre.y / 2.) * 2.);
    let mut spots: Vec<P> = (-REACH / 2..=REACH / 2)
        .flat_map(|i| {
            (-REACH / 2..=REACH / 2)
                .map(move |j| P::new(base.x + f64::from(i * 2), base.y + f64::from(j * 2)))
        })
        .collect();
    spots.sort_by(|p, q| p.distance(centre).total_cmp(&q.distance(centre)));
    spots
        .into_iter()
        .find(|at| {
            ends(*at)
                .iter()
                .all(|e| taken.iter().all(|p| p.distance(*e) >= GAP))
        })
        .unwrap_or(base)
}

/// Every end of an element that a part can hold or let go of.
fn ends_mut(el: &mut Element) -> Vec<&mut End> {
    match el {
        Element::Path(path) => vec![&mut path.a, &mut path.b],
        Element::Wire(wire) => wire.points.iter_mut().collect(),
        _ => Vec::new(),
    }
}

/// Where every held end of the model is now.
fn positions(model: &CircuitModel, shape_of: ShapeOf) -> HashMap<(String, String), P> {
    let locator = Locator::new(model, shape_of);
    let mut at = HashMap::new();
    let ends = model.elements.iter().flat_map(|el| match el {
        Element::Path(path) => vec![&path.a, &path.b],
        Element::Wire(wire) => wire.points.iter().collect(),
        _ => Vec::new(),
    });
    for end in ends.chain(&model.junctions) {
        if let End::Pin { part, pin } = end {
            at.insert((part.clone(), pin.clone()), locator.pos(end));
        }
    }
    at
}

/// Ends of the elements in `ids` that sit on parts outside `ids` become plain points, where they
/// are now.
pub fn detach(model: &mut CircuitModel, ids: &Ids, shape_of: ShapeOf) {
    let at = positions(model, shape_of);
    for el in &mut model.elements {
        if !ids.contains(el.id()) {
            continue;
        }
        for end in ends_mut(el) {
            if let End::Pin { part, pin } = end
                && !ids.contains(part.as_str())
            {
                *end = End::Point(
                    at.get(&(part.clone(), pin.clone()))
                        .copied()
                        .unwrap_or_default(),
                );
            }
        }
    }
}

/// Moves the elements in `ids`; ends on parts that move with them stay on them. Call [`detach`]
/// first.
pub fn move_by(model: &mut CircuitModel, ids: &Ids, delta: P) {
    for el in &mut model.elements {
        if !ids.contains(el.id()) {
            continue;
        }
        match el {
            Element::Node(node) => node.at = node.at.plus(delta),
            Element::Annotation(a) => annotate::moved(a, delta),
            Element::SubCircuit(sub) => sub.at = sub.at.plus(delta),
            _ => {
                for end in ends_mut(el) {
                    if let End::Point(p) = end {
                        *p = p.plus(delta);
                    }
                }
            }
        }
    }
}

/// Ends of the elements in `ids` that landed on a pin take hold of it, so they follow when that
/// part moves: a path part's ends hold placed parts' pins; a wire's two ends hold any other
/// part's pin. An annotation never takes hold of anything.
pub fn attach(model: &mut CircuitModel, ids: &Ids, shape_of: ShapeOf) {
    struct Hold {
        owner: String,
        node: bool,
        pin: String,
        at: P,
    }
    let pins: Vec<Hold> = {
        let locator = Locator::new(model, shape_of);
        model
            .elements
            .iter()
            .flat_map(|el| {
                let node = matches!(el, Element::Node(_) | Element::SubCircuit(_));
                locator.pins(el).into_iter().map(move |pin| Hold {
                    owner: el.id().to_owned(),
                    node,
                    pin: pin.pin,
                    at: pin.at,
                })
            })
            .collect()
    };
    let hold = |end: &mut End, owner: &str, nodes_only: bool| {
        if let End::Point(p) = end
            && let Some(hit) = pins
                .iter()
                .find(|h| h.owner != owner && (!nodes_only || h.node) && same(h.at, *p))
        {
            *end = End::pin(&hit.owner, &hit.pin);
        }
    };
    for el in &mut model.elements {
        if !ids.contains(el.id()) {
            continue;
        }
        match el {
            Element::Path(path) => {
                let owner = path.id.clone();
                hold(&mut path.a, &owner, true);
                hold(&mut path.b, &owner, true);
            }
            Element::Wire(wire) => {
                let owner = wire.id.clone();
                let last = wire.points.len().saturating_sub(1);
                for (i, point) in wire.points.iter_mut().enumerate() {
                    if i == 0 || i == last {
                        hold(point, &owner, false);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Every edit ends with this: ends that landed on a pin take hold of it, so wires and parts
/// follow when that part moves, and the junction dots are worked out again.
pub fn tidy(model: &mut CircuitModel, shape_of: ShapeOf) {
    let all: Vec<String> = model.elements.iter().map(|el| el.id().to_owned()).collect();
    attach(model, &all.iter().map(String::as_str).collect(), shape_of);
    model.junctions = find_junctions(model, shape_of);
}

/// Deletes the elements in `ids`; whatever was attached to them stays where it was.
pub fn remove(model: &mut CircuitModel, ids: &Ids, shape_of: ShapeOf) {
    let at = positions(model, shape_of);
    model.elements.retain(|el| !ids.contains(el.id()));
    for el in &mut model.elements {
        for end in ends_mut(el) {
            if let End::Pin { part, pin } = end
                && ids.contains(part.as_str())
            {
                *end = End::Point(
                    at.get(&(part.clone(), pin.clone()))
                        .copied()
                        .unwrap_or_default(),
                );
            }
        }
    }
    model
        .junctions
        .retain(|j| j.part().is_none_or(|part| !ids.contains(part)));
}

/// The middle of the box round the points.
fn middle(points: &[P]) -> Option<P> {
    let first = points.first()?;
    let (mut lo, mut hi) = (*first, *first);
    for p in points {
        lo = P::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = P::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    Some(P::new(f64::midpoint(lo.x, hi.x), f64::midpoint(lo.y, hi.y)))
}

/// Text: the catalogue's part that is only its words.
pub fn is_text(el: &Element) -> bool {
    matches!(el, Element::Node(_)) && el.catalogue().is_some_and(|p| p.tikz.is_empty())
}

/// Turns by `step` degrees: one part about itself (a placed part about its reference point, a
/// path part about its middle), several together about their middle, so a part keeps its place
/// beside the others; back onto the grid. Text turned with other things moves with them and stays
/// upright.
pub fn rotate(model: &mut CircuitModel, ids: &Ids, step: f64, shape_of: ShapeOf) {
    let group = ids.len() > 1;
    let loose: Ids = ids
        .iter()
        .copied()
        .filter(|id| match model.find(id) {
            Some(Element::Path(_)) => true,
            Some(Element::Wire(_)) => group,
            _ => false,
        })
        .collect();
    detach(model, &loose, shape_of);
    let (sin, cos) = step.to_radians().sin_cos();
    let turn = |p: P, c: P| {
        P::new(
            js_round(c.x + (p.x - c.x) * cos - (p.y - c.y) * sin),
            js_round(c.y + (p.x - c.x) * sin + (p.y - c.y) * cos),
        )
    };
    let spots: Vec<P> = model
        .elements
        .iter()
        .filter(|el| ids.contains(el.id()))
        .flat_map(|el| match el {
            Element::Node(node) => vec![node.at],
            Element::Path(path) => [&path.a, &path.b]
                .iter()
                .filter_map(|e| e.point())
                .collect(),
            Element::Wire(wire) => wire.points.iter().filter_map(End::point).collect(),
            Element::SubCircuit(sub) => vec![sub.at],
            Element::Annotation(a) => a.points.clone(),
        })
        .collect();
    let centre = middle(&spots)
        .filter(|_| group)
        .map(|c| P::new(js_round(c.x), js_round(c.y)));
    let quarter = (step.rem_euclid(180.) - 90.).abs() < 1e-9;
    for el in &mut model.elements {
        if !ids.contains(el.id()) {
            continue;
        }
        let text = is_text(el);
        match el {
            Element::Annotation(a) => annotate::turned(a, step, centre),
            Element::Node(node) => {
                if let Some(c) = centre {
                    node.at = turn(node.at, c);
                }
                if centre.is_none() || !text {
                    node.rotate = Some((node.rotate.unwrap_or(0.) + step).rem_euclid(360.));
                }
            }
            Element::Path(path) => {
                // ends held by a part turned with them follow it
                let about = centre.or_else(|| {
                    let (a, b) = (path.a.point()?, path.b.point()?);
                    Some(P::new(f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y)))
                });
                if let Some(c) = about {
                    for end in [&mut path.a, &mut path.b] {
                        if let End::Point(p) = end {
                            *p = turn(*p, c);
                        }
                    }
                }
            }
            Element::SubCircuit(sub) => {
                if let Some(c) = centre {
                    sub.at = turn(sub.at, c);
                }
                if centre.is_none() {
                    sub.rotate = Some((sub.rotate.unwrap_or(0.) + step).rem_euclid(360.));
                }
            }
            Element::Wire(wire) => {
                let Some(c) = centre else { continue };
                for end in &mut wire.points {
                    if let End::Point(p) = end {
                        *p = turn(*p, c);
                    }
                }
                // a wire's bends turn with it: across-then-up becomes up-then-across
                if quarter {
                    for route in &mut wire.routes {
                        match route.as_str() {
                            "-|" => "|-".clone_into(route),
                            "|-" => "-|".clone_into(route),
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}

/// Flips placed parts across (`axis_x`: left to right) or top to bottom; a path part inverts or
/// mirrors, each in its place. An annotation mirrors about its own middle, so it stays on what it
/// marks; a group of only annotations and Text (a preset's) mirrors about its middle as one, the
/// Text moved and still readable.
pub fn flip(model: &mut CircuitModel, ids: &Ids, axis_x: bool) {
    let picked: Vec<&Element> = model
        .elements
        .iter()
        .filter(|el| ids.contains(el.id()))
        .collect();
    let overlays = picked.len() > 1
        && picked
            .iter()
            .all(|el| matches!(el, Element::Annotation(_)) || is_text(el));
    let group = overlays
        .then(|| {
            let spots: Vec<P> = picked
                .iter()
                .flat_map(|el| match el {
                    Element::Annotation(a) => a.points.clone(),
                    Element::Node(node) => vec![node.at],
                    _ => Vec::new(),
                })
                .collect();
            middle(&spots)
        })
        .flatten();
    for el in &mut model.elements {
        if !ids.contains(el.id()) {
            continue;
        }
        match el {
            Element::Annotation(a) => annotate::flipped(a, axis_x, group),
            Element::Node(node) => match group {
                Some(c) if axis_x => node.at.x = 2. * c.x - node.at.x,
                Some(c) => node.at.y = 2. * c.y - node.at.y,
                None if axis_x => node.flip_x = !node.flip_x,
                None => node.flip_y = !node.flip_y,
            },
            Element::Path(path) if axis_x => path.invert = !path.invert,
            Element::Path(path) => path.mirror = !path.mirror,
            Element::SubCircuit(sub) => match group {
                Some(c) if axis_x => sub.at.x = 2. * c.x - sub.at.x,
                Some(c) => sub.at.y = 2. * c.y - sub.at.y,
                None if axis_x => sub.flip_x = !sub.flip_x,
                None => sub.flip_y = !sub.flip_y,
            },
            Element::Wire(_) => {}
        }
    }
}

/// The elements in `ids`, cut loose from anything not copied with them.
pub fn copy(model: &CircuitModel, ids: &Ids, shape_of: ShapeOf) -> Vec<Element> {
    let mut loose = model.clone();
    detach(&mut loose, ids, shape_of);
    loose
        .elements
        .into_iter()
        .filter(|el| ids.contains(el.id()))
        .collect()
}

/// Pastes copied elements moved by `offset`, with fresh ids and the next free names: their ids.
pub fn paste(model: &mut CircuitModel, items: &[Element], offset: P) -> Vec<String> {
    let mut ids: HashMap<String, String> = HashMap::new();
    let first = model.elements.len();
    for el in items {
        let id = model.new_id();
        ids.insert(el.id().to_owned(), id.clone());
        let mut new = el.clone();
        new.set_id(id);
        let name = el
            .name()
            .filter(|n| !n.is_empty())
            .map(|n| model.next_name(n.trim_end_matches(|c: char| c.is_ascii_digit())));
        match (&mut new, name) {
            (Element::Path(path), Some(name)) => path.name = Some(name),
            (Element::Node(node), Some(name)) => node.name = Some(name),
            (Element::SubCircuit(sub), Some(name)) => sub.name = Some(name),
            _ => {}
        }
        // in the model already, so the next id and name skip this one
        model.elements.push(new);
    }
    for el in &mut model.elements[first..] {
        match el {
            Element::Node(node) => node.at = node.at.plus(offset),
            Element::SubCircuit(sub) => sub.at = sub.at.plus(offset),
            Element::Annotation(a) => annotate::moved(a, offset),
            _ => {
                for end in ends_mut(el) {
                    match end {
                        End::Point(p) => *p = p.plus(offset),
                        End::Pin { part, .. } => {
                            if let Some(new) = ids.get(part.as_str()) {
                                part.clone_from(new);
                            }
                        }
                    }
                }
            }
        }
    }
    model.elements[first..]
        .iter()
        .map(|el| el.id().to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studios::circuits::geometry::placeholder_shape;
    use crate::studios::circuits::model::Wire;
    use serde_json::Map;

    fn ids<'a>(of: &[&'a str]) -> Ids<'a> {
        of.iter().copied().collect()
    }

    fn circuit() -> CircuitModel {
        let mut model = CircuitModel::default();
        let nmos = new_node_part(&model, "nmos", P::new(10., 10.));
        model.elements.push(Element::Node(nmos));
        // its drain, by the stand-in pins: (-3, -1) from the part
        let r = new_path_part(
            &model,
            "resistor",
            P::new(7., 9.).into(),
            P::new(7., 17.).into(),
        );
        model.elements.push(Element::Path(r));
        model.elements.push(Element::Wire(Wire {
            id: model.new_id(),
            points: vec![P::new(0., 11.).into(), P::new(7., 11.).into()],
            routes: vec!["--".into()],
            arrows: None,
            currents: None,
            flows: None,
            other: Map::new(),
        }));
        tidy(&mut model, &placeholder_shape);
        model
    }

    #[test]
    fn new_parts_take_the_next_letter_and_ends_hold_the_pins_they_land_on() {
        let model = circuit();
        let Some(Element::Node(nmos)) = model.find("e1") else {
            panic!("no transistor")
        };
        assert_eq!(nmos.name.as_deref(), Some("M1"));
        let Some(Element::Path(r)) = model.find("e2") else {
            panic!("no resistor")
        };
        assert_eq!(r.label.as_ref().map(|l| l.text.as_str()), Some("R_1"));
        assert_eq!(r.a, End::pin("e1", "D"));
        let Some(Element::Wire(wire)) = model.find("e3") else {
            panic!("no wire")
        };
        assert_eq!(wire.points[1], End::pin("e1", "G"));
        let next = new_path_part(&model, "resistor", P::default().into(), P::default().into());
        assert_eq!(next.label.map(|l| l.text), Some("R_2".to_owned()));
        let between = new_path_part(
            &model,
            "voltage-between",
            P::default().into(),
            P::default().into(),
        );
        assert_eq!(between.voltage.map(|v| v.text), Some("v_1".to_owned()));
    }

    #[test]
    fn wires_follow_a_moved_part_and_let_go_when_they_move_alone() {
        let mut model = circuit();
        let picked = ids(&["e1"]);
        detach(&mut model, &picked, &placeholder_shape);
        move_by(&mut model, &picked, P::new(4., 0.));
        tidy(&mut model, &placeholder_shape);
        let locator = Locator::new(&model, &placeholder_shape);
        let Some(Element::Wire(wire)) = model.find("e3") else {
            panic!("no wire")
        };
        // still on the gate, which moved
        assert_eq!(locator.pos(&wire.points[1]), P::new(11., 11.));
        let mut model = circuit();
        let picked = ids(&["e3"]);
        detach(&mut model, &picked, &placeholder_shape);
        move_by(&mut model, &picked, P::new(0., 5.));
        let Some(Element::Wire(wire)) = model.find("e3") else {
            panic!("no wire")
        };
        assert_eq!(wire.points[1], End::Point(P::new(7., 16.)));
    }

    #[test]
    fn removing_a_part_leaves_what_held_it_in_place() {
        let mut model = circuit();
        remove(&mut model, &ids(&["e1"]), &placeholder_shape);
        let Some(Element::Path(r)) = model.find("e2") else {
            panic!("no resistor")
        };
        assert_eq!(r.a, End::Point(P::new(7., 9.)));
        assert_eq!(model.elements.len(), 2);
    }

    #[test]
    fn turning_and_flipping_are_2_8s() {
        let mut model = circuit();
        rotate(&mut model, &ids(&["e2"]), 90., &placeholder_shape);
        let Some(Element::Path(r)) = model.find("e2") else {
            panic!("no resistor")
        };
        // about its middle (7, 13), let go of the drain
        assert_eq!(
            (r.a.point(), r.b.point()),
            (Some(P::new(11., 13.)), Some(P::new(3., 13.)))
        );
        rotate(&mut model, &ids(&["e1"]), 45., &placeholder_shape);
        flip(&mut model, &ids(&["e1", "e2"]), true);
        let Some(Element::Node(nmos)) = model.find("e1") else {
            panic!("no transistor")
        };
        assert_eq!((nmos.rotate, nmos.flip_x), (Some(45.), true));
        let Some(Element::Path(r)) = model.find("e2") else {
            panic!("no resistor")
        };
        assert!(r.invert && !r.mirror);
    }

    #[test]
    fn a_copy_pastes_with_fresh_ids_and_names_and_keeps_its_own_joins() {
        let mut model = circuit();
        let clip = copy(&model, &ids(&["e1", "e2"]), &placeholder_shape);
        let pasted = paste(&mut model, &clip, P::new(2., -2.));
        assert_eq!(pasted, ["e4", "e5"]);
        let Some(Element::Node(nmos)) = model.find("e4") else {
            panic!("no transistor")
        };
        assert_eq!(
            (nmos.name.as_deref(), nmos.at),
            (Some("M2"), P::new(12., 8.))
        );
        let Some(Element::Path(r)) = model.find("e5") else {
            panic!("no resistor")
        };
        assert_eq!(r.a, End::pin("e4", "D"));
        assert_eq!(r.b, End::Point(P::new(9., 15.)));
    }

    #[test]
    fn a_part_from_the_keyboard_lands_clear_of_what_is_there() {
        let taken = [P::new(0., 0.), P::new(8., 0.)];
        let at = free_spot(
            P::new(1., 0.),
            |at| along(at, at.plus(P::new(8., 0.))),
            &taken,
        );
        assert!(taken.iter().all(|p| p.distance(at) >= 4.), "{at:?}");
        assert_eq!(along(P::new(0., 0.), P::new(8., 0.)).len(), 5);
        assert_eq!(
            free_spot(P::new(3., 3.), |at| vec![at], &[]),
            P::new(2., 2.)
        );
    }
}
