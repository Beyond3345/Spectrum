//! The geometry the canvas, the snapping and the writer share (the second half of 2.8's
//! `model.ts`): where pins are as parts are turned and flipped, the corners a wire passes
//! through, snapping to pins and the grid, and the junction dots. Grid steps, y up.

use super::model::SETS_OF_2_5;
use super::model::{CircuitModel, Element, End, NodePart, PartKind, PathPart, PinSide, part};
use crate::draw::{Outline, P, PT_PER_GRID};
use crate::format::js_round;
use std::collections::HashMap;

/// Pin offsets of a symbol variant. A node's are from its reference point; a path part's extra
/// pins are from the middle of its symbol, x along the part from a to b, and it gives its
/// symbol's length along the part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartShape {
    /// In the catalogue's order.
    pub pins: Vec<(String, P)>,
    pub length: Option<f64>,
}

impl PartShape {
    pub fn pin(&self, name: &str) -> Option<P> {
        self.pins
            .iter()
            .find(|(pin, _)| pin == name)
            .map(|(_, at)| *at)
    }
}

/// A part's shape by its catalogue id and options: the drawn symbol's once TeX has drawn it,
/// else [`placeholder_shape`].
pub type ShapeOf<'a> = &'a dyn Fn(&str, &[String]) -> PartShape;

/// Stand-in pins until the generated symbols arrive: a node's pins down the left and right of a
/// box, a path part's extra pins above its middle.
pub fn placeholder_shape(kind: &str, _options: &[String]) -> PartShape {
    let Some(part) = part(kind) else {
        return PartShape::default();
    };
    let pins = &part.pins;
    if part.kind == PartKind::Path {
        return PartShape {
            length: Some(4.),
            pins: pins
                .iter()
                .map(|pin| (pin.clone(), P::new(0., 2.)))
                .collect(),
        };
    }
    let left = pins.len().div_ceil(2);
    PartShape {
        length: None,
        pins: pins
            .iter()
            .enumerate()
            .map(|(i, pin)| {
                let on_left = i < left;
                let count = if on_left { left } else { pins.len() - left };
                let row = if on_left { i } else { i - left };
                let at = if pins.len() == 1 {
                    P::default()
                } else {
                    P::new(
                        if on_left { -3. } else { 3. },
                        number(count) - 1. - number(row) * 2.,
                    )
                };
                (pin.clone(), at)
            })
            .collect(),
    }
}

#[allow(clippy::cast_precision_loss, reason = "a handful of pins")]
fn number(count: usize) -> f64 {
    count as f64
}

/// The box a node part is drawn as until its symbol comes, from its point: inside its stand-in
/// pins across, past them up and down. A part with one pin or none gets a 3 by 3 square.
pub fn placeholder_box(kind: &str) -> Outline {
    let pins = placeholder_shape(kind, &[]).pins;
    if pins.len() < 2 {
        return Outline {
            min_x: -1.5,
            max_x: 1.5,
            min_y: -1.5,
            max_y: 1.5,
        };
    }
    let xs = pins.iter().map(|(_, q)| q.x);
    let ys = pins.iter().map(|(_, q)| q.y);
    Outline {
        min_x: xs.clone().fold(f64::INFINITY, f64::min) + 0.5,
        max_x: xs.fold(f64::NEG_INFINITY, f64::max) - 0.5,
        min_y: ys.clone().fold(f64::INFINITY, f64::min) - 1.5,
        max_y: ys.fold(f64::NEG_INFINITY, f64::max) + 1.5,
    }
}

/// A symbol as 2.8 measured it from the user's TeX (its `outlines.fixture.json`): its pins and
/// what it covers, for the canvas until this TeX has drawn the part, and for anything that must
/// not wait on TeX.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub shape: PartShape,
    /// A node's from its reference point; a path part's from its symbol's middle, x along it.
    pub outline: Outline,
}

/// The measured symbol of a part in a style (`american`, `european` or `american, ieee ports`).
pub fn measured(style: &str, kind: &str) -> Option<Measured> {
    let page = crate::draw::sets::data("outlines").get(style)?.get(kind)?;
    let number = |value: &serde_json::Value, key: &str| value.get(key)?.as_f64();
    let (width, height) = (number(page, "width")?, number(page, "height")?);
    let origin = page.get("origin")?;
    let origin = P::new(number(origin, "x")?, number(origin, "y")?);
    let pins: Vec<(&str, P)> = page
        .get("pins")?
        .as_array()?
        .iter()
        .filter_map(|pin| {
            Some((
                pin.get("name")?.as_str()?,
                P::new(number(pin, "x")?, number(pin, "y")?),
            ))
        })
        .collect();
    let pin = |name: &str| pins.iter().find(|(n, _)| *n == name).map(|(_, at)| *at);
    let stand_in = placeholder_shape(kind, &[]);
    let is_path = part(kind).is_some_and(|p| p.kind == PartKind::Path);
    let (middle, length) = match (is_path, pin("start"), pin("end")) {
        (true, Some(a), Some(b)) => (
            P::new(f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y)),
            Some((b.x - a.x).abs() / PT_PER_GRID),
        ),
        (true, ..) => (P::new(width / 2. - origin.x, 0.), stand_in.length),
        _ => (P::default(), None),
    };
    let from_middle = |at: P| P::new((at.x - middle.x) / PT_PER_GRID, (at.y - middle.y) / PT_PER_GRID);
    // the catalogue's pins in its order, each where it was measured; then any others
    let mut shape_pins: Vec<(String, P)> = stand_in
        .pins
        .into_iter()
        .map(|(name, at)| {
            let at = pin(&name).map_or(at, from_middle);
            (name, at)
        })
        .collect();
    if !is_path {
        for (name, at) in &pins {
            if !shape_pins.iter().any(|(have, _)| have == name) {
                shape_pins.push(((*name).to_owned(), from_middle(*at)));
            }
        }
    }
    let min_x = -(origin.x + middle.x) / PT_PER_GRID;
    let max_y = (origin.y - middle.y) / PT_PER_GRID;
    Some(Measured {
        shape: PartShape {
            pins: shape_pins,
            length,
        },
        outline: Outline {
            min_x,
            max_x: min_x + width / PT_PER_GRID,
            min_y: max_y - height / PT_PER_GRID,
            max_y,
        },
    })
}

/// How a node part is turned: degrees and its two flips.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    pub rotate: f64,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl From<&NodePart> for Turn {
    fn from(part: &NodePart) -> Self {
        Self {
            rotate: part.rotate.unwrap_or(0.),
            flip_x: part.flip_x,
            flip_y: part.flip_y,
        }
    }
}

/// A node part's pin offset turned the way TikZ turns it for `rotate=…, xscale=-1, yscale=-1`:
/// flip first, then rotate.
pub fn place_node_offset(turn: Turn, offset: P) -> P {
    let x = if turn.flip_x { -offset.x } else { offset.x };
    let y = if turn.flip_y { -offset.y } else { offset.y };
    let (sin, cos) = turn.rotate.to_radians().sin_cos();
    P::new(x * cos - y * sin, x * sin + y * cos)
}

/// Where a path part's symbol sits: the middle, the unit vector from a to b, and the length
/// between the ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathFrame {
    pub mid: P,
    pub u: P,
    pub length: f64,
}

pub fn path_frame(a: P, b: P) -> PathFrame {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = dx.hypot(dy);
    PathFrame {
        mid: P::new(f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y)),
        u: if length == 0. {
            P::new(1., 0.)
        } else {
            P::new(dx / length, dy / length)
        },
        length,
    }
}

/// A path part's extra pin, from the middle of its symbol: invert turns it end for end, mirror
/// flips it across the part.
pub fn place_path_offset(part: &PathPart, frame: &PathFrame, offset: P) -> P {
    let s = part.size.filter(|s| *s != 0.).unwrap_or(1.);
    let along = if part.invert { -offset.x } else { offset.x } * s;
    let across = if part.mirror { -offset.y } else { offset.y } * s;
    P::new(
        frame.mid.x + along * frame.u.x - across * frame.u.y,
        frame.mid.y + along * frame.u.y + across * frame.u.x,
    )
}

/// Resolves ends to grid positions for one state of the model. An end on a part that has gone,
/// or a loop of path parts on each other's ends, resolves to the origin.
pub struct Locator<'a> {
    by_id: HashMap<&'a str, &'a Element>,
    shape_of: ShapeOf<'a>,
}

impl<'a> Locator<'a> {
    pub fn new(model: &'a CircuitModel, shape_of: ShapeOf<'a>) -> Self {
        Self {
            by_id: model.elements.iter().map(|el| (el.id(), el)).collect(),
            shape_of,
        }
    }

    pub fn element(&self, id: &str) -> Option<&'a Element> {
        self.by_id.get(id).copied()
    }

    pub fn shape(&self, el: &Element) -> PartShape {
        el.part_kind()
            .map(|kind| (self.shape_of)(kind, el.options()))
            .unwrap_or_default()
    }

    pub fn pos(&self, end: &End) -> P {
        self.pos_at(end, 0)
    }

    fn pos_at(&self, end: &End, depth: u8) -> P {
        let (id, pin) = match end {
            End::Point(p) => return *p,
            End::Pin { part, pin } => (part.as_str(), pin.as_str()),
        };
        if depth > 4 {
            return P::default();
        }
        match self.element(id) {
            Some(el @ Element::Node(node)) => {
                let offset = self.shape(el).pin(pin).unwrap_or_default();
                node.at.plus(place_node_offset(node.into(), offset))
            }
            Some(el @ Element::Path(path)) => {
                let a = self.pos_at(&path.a, depth + 1);
                let b = self.pos_at(&path.b, depth + 1);
                match pin {
                    "a" => a,
                    "b" => b,
                    _ => place_path_offset(
                        path,
                        &path_frame(a, b),
                        self.shape(el).pin(pin).unwrap_or_default(),
                    ),
                }
            }
            _ => P::default(),
        }
    }

    /// Every pin an element offers, by name, with its position and, for a node's, the
    /// coordinate it wants on the grid.
    pub fn pins(&self, el: &Element) -> Vec<Pin> {
        let named = self.shape(el).pins.into_iter().map(|(pin, _)| pin);
        let names: Vec<String> = match el {
            Element::Path(_) => ["a", "b"]
                .into_iter()
                .map(str::to_owned)
                .chain(named)
                .collect(),
            Element::Node(_) => named.collect(),
            _ => return Vec::new(),
        };
        names
            .into_iter()
            .map(|pin| Pin {
                at: self.pos(&End::pin(el.id(), &pin)),
                axis: match el {
                    Element::Node(node) => pin_axis(node, &pin),
                    _ => None,
                },
                pin,
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

/// A pin of an element: where it is and the coordinate it wants on the grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub pin: String,
    pub at: P,
    pub axis: Option<Axis>,
}

/// The coordinate a node's pin wants on the grid, so a wire leaves it straight: x when its lead
/// goes up or down, y when it goes left or right (the catalogue's pin sides), turned with the
/// part. `None` when the part doesn't say, or it's turned 45°. A transistor's pins can't all be
/// on the grid, but each can be on it across its lead.
pub fn pin_axis(el: &NodePart, pin: &str) -> Option<Axis> {
    let side = part(&el.kind)?.pin_side(pin)?;
    let lead = place_node_offset(
        el.into(),
        if matches!(side, PinSide::Up | PinSide::Down) {
            P::new(0., 1.)
        } else {
            P::new(1., 0.)
        },
    );
    if lead.x.abs() < 1e-6 {
        Some(Axis::X)
    } else if lead.y.abs() < 1e-6 {
        Some(Axis::Y)
    } else {
        None
    }
}

/// The corners a wire passes through: its points, with the bend of each `-|` or `|-` segment
/// between them.
pub fn wire_path<S: AsRef<str>>(points: &[P], routes: &[S]) -> Vec<P> {
    let mut out: Vec<P> = points.first().copied().into_iter().collect();
    for (i, ends) in points.windows(2).enumerate() {
        let (from, to) = (ends[0], ends[1]);
        let route = routes.get(i).map_or("--", AsRef::as_ref);
        #[allow(clippy::float_cmp, reason = "2.8 compares the coordinates as they are")]
        let bent = from.x != to.x && from.y != to.y;
        if bent && route == "-|" {
            out.push(P::new(to.x, from.y));
        }
        if bent && route == "|-" {
            out.push(P::new(from.x, to.y));
        }
        out.push(to);
    }
    out
}

/// A point snapping moves, and the coordinate it wants on the grid; both when it has none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapPin {
    pub at: P,
    pub axis: Option<Axis>,
}

/// Snapping: every moving pin is tried against the fixed pins within `radius` (grid steps), and
/// against the grid, an axis at a time: x puts on the grid whichever pin wanting x on it is
/// nearest, y likewise. The shortest correction wins and moves them all. Returns the snapped
/// offset.
pub fn snap_delta(moving: &[SnapPin], delta: P, fixed: &[P], radius: f64) -> P {
    if moving.is_empty() {
        return P::new(js_round(delta.x), js_round(delta.y));
    }
    let mut best: Option<P> = None;
    let mut consider = |fix: P| {
        if best.is_none_or(|b| fix.x.hypot(fix.y) < b.x.hypot(b.y)) {
            best = Some(fix);
        }
    };
    let to_grid = |x: bool| {
        let other = if x { Axis::Y } else { Axis::X };
        let wanting: Vec<&SnapPin> = moving.iter().filter(|m| m.axis != Some(other)).collect();
        let all: Vec<&SnapPin> = moving.iter().collect();
        let mut fix = f64::INFINITY;
        for m in if wanting.is_empty() { &all } else { &wanting } {
            let t = if x {
                m.at.x + delta.x
            } else {
                m.at.y + delta.y
            };
            if (js_round(t) - t).abs() < fix.abs() {
                fix = js_round(t) - t;
            }
        }
        fix
    };
    // ponytail: every fixed pin is checked against every moving one; a spatial index if circuits
    // grow to thousands of parts
    for m in moving {
        let target = m.at.plus(delta);
        for f in fixed {
            if target.distance(*f) <= radius {
                consider(f.minus(target));
            }
        }
    }
    consider(P::new(to_grid(true), to_grid(false)));
    best.map_or(delta, |fix| delta.plus(fix))
}

/// On the open stretch of a horizontal, vertical or slanted leg, not at either end.
fn inside_leg(p: P, from: P, to: P) -> bool {
    let len = from.distance(to);
    if len < 1e-6 {
        return false;
    }
    let cross = ((to.x - from.x) * (p.y - from.y) - (to.y - from.y) * (p.x - from.x)) / len;
    let t = ((p.x - from.x) * (to.x - from.x) + (p.y - from.y) * (to.y - from.y)) / (len * len);
    cross.abs() < 1e-3 && t > 1e-3 && t < 1. - 1e-3
}

/// Junction dots: wherever three or more ends meet. A wire's end counts one and a bend it passes
/// through two; a path part's end and a node's pin count one; a point on the open stretch of a
/// wire adds two, since that wire carries on both sides. A dot on a node's pin is kept as that
/// pin, so it follows the part.
pub fn find_junctions(model: &CircuitModel, shape_of: ShapeOf) -> Vec<End> {
    struct Spot {
        at: P,
        count: u32,
        pin: Option<End>,
    }
    let locator = Locator::new(model, shape_of);
    // in the order they were first met, as 2.8's Map keeps them
    let mut spots: Vec<((i64, i64), Spot)> = Vec::new();
    #[allow(clippy::cast_possible_truncation, reason = "grid steps in thousandths")]
    let key = |p: P| (js_round(p.x * 1000.) as i64, js_round(p.y * 1000.) as i64);
    let mut add = |at: P, count: u32, pin: Option<End>| {
        let k = key(at);
        let at_spot = spots.iter().position(|(have, _)| *have == k);
        let spot = match at_spot {
            Some(i) => &mut spots[i].1,
            None => {
                spots.push((
                    k,
                    Spot {
                        at,
                        count: 0,
                        pin: None,
                    },
                ));
                let last = spots.len() - 1;
                &mut spots[last].1
            }
        };
        spot.count += count;
        if spot.pin.is_none() {
            spot.pin = pin;
        }
    };
    let mut legs: Vec<(P, P)> = Vec::new();
    for el in &model.elements {
        match el {
            Element::Wire(wire) => {
                let points: Vec<P> = wire.points.iter().map(|p| locator.pos(p)).collect();
                let path = wire_path(&points, &wire.routes);
                for (i, p) in path.iter().enumerate() {
                    add(*p, if i == 0 || i == path.len() - 1 { 1 } else { 2 }, None);
                }
                legs.extend(path.windows(2).map(|leg| (leg[0], leg[1])));
            }
            // Voltage between two points marks a voltage and joins nothing
            Element::Path(path) if part(&path.kind).is_none_or(|p| p.tikz != "open") => {
                for end in [&path.a, &path.b] {
                    add(locator.pos(end), 1, end.part().map(|_| end.clone()));
                }
            }
            // a pipe, tank or specimen conducts nothing: where its pins meet others is a joint
            Element::Node(node)
                if !part(&node.kind)
                    .and_then(|p| p.set.as_deref())
                    .is_some_and(|set| SETS_OF_2_5.contains(&set)) =>
            {
                for pin in locator.pins(el) {
                    add(pin.at, 1, Some(End::pin(&node.id, &pin.pin)));
                }
            }
            _ => {}
        }
    }
    spots
        .into_iter()
        .filter_map(|(_, spot)| {
            let on_legs = legs
                .iter()
                .filter(|(from, to)| inside_leg(spot.at, *from, *to))
                .count();
            (spot.count as usize + 2 * on_legs >= 3).then(|| {
                spot.pin.unwrap_or_else(|| {
                    End::Point(P::new(
                        js_round(spot.at.x * 1000.) / 1000.,
                        js_round(spot.at.y * 1000.) / 1000.,
                    ))
                })
            })
        })
        .collect()
}

/// The drawing's extent for Fit and the overview, with room for symbols and labels. A placed part
/// counts 5 grid steps about its point and its pins, and its drawn symbol's outline (from its
/// point) turned and flipped with it, so a large symbol fits in the view.
pub fn circuit_bounds(
    model: &CircuitModel,
    shape_of: ShapeOf,
    outline_of: &dyn Fn(&NodePart) -> Option<Outline>,
) -> Option<Outline> {
    let locator = Locator::new(model, shape_of);
    let mut points: Vec<P> = Vec::new();
    for el in &model.elements {
        match el {
            Element::Node(node) => {
                points.push(P::new(node.at.x - 5., node.at.y - 5.));
                points.push(P::new(node.at.x + 5., node.at.y + 5.));
                points.extend(locator.pins(el).into_iter().map(|pin| pin.at));
                if let Some(o) = outline_of(node) {
                    for corner in [
                        P::new(o.min_x, o.min_y),
                        P::new(o.max_x, o.min_y),
                        P::new(o.min_x, o.max_y),
                        P::new(o.max_x, o.max_y),
                    ] {
                        points.push(node.at.plus(place_node_offset(node.into(), corner)));
                    }
                }
            }
            Element::Path(path) => points.extend([locator.pos(&path.a), locator.pos(&path.b)]),
            Element::Wire(wire) => points.extend(wire.points.iter().map(|p| locator.pos(p))),
            Element::Annotation(a) => points.extend(&a.points),
        }
    }
    let first = points.first()?;
    let mut bounds = Outline {
        min_x: first.x,
        max_x: first.x,
        min_y: first.y,
        max_y: first.y,
    };
    for p in &points {
        bounds.min_x = bounds.min_x.min(p.x);
        bounds.max_x = bounds.max_x.max(p.x);
        bounds.min_y = bounds.min_y.min(p.y);
        bounds.max_y = bounds.max_y.max(p.y);
    }
    Some(Outline {
        min_x: bounds.min_x - 4.,
        max_x: bounds.max_x + 4.,
        min_y: bounds.min_y - 4.,
        max_y: bounds.max_y + 4.,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studios::circuits::model::Wire;
    use serde_json::Map;

    fn wire(id: &str, points: &[(f64, f64)], routes: &[&str]) -> Element {
        Element::Wire(Wire {
            id: id.into(),
            points: points.iter().map(|(x, y)| P::new(*x, *y).into()).collect(),
            routes: routes.iter().map(|r| (*r).to_owned()).collect(),
            arrows: None,
            currents: None,
            flows: None,
            other: Map::new(),
        })
    }

    #[test]
    fn stand_in_pins_and_boxes_are_2_8s() {
        let nmos = placeholder_shape("nmos", &[]);
        assert_eq!(
            nmos.pins,
            [
                ("G".to_owned(), P::new(-3., 1.)),
                ("D".to_owned(), P::new(-3., -1.)),
                ("S".to_owned(), P::new(3., 0.))
            ]
        );
        assert_eq!(placeholder_shape("resistor", &[]).length, Some(4.));
        assert_eq!(placeholder_box("ground").max_x, 1.5);
        let b = placeholder_box("nmos");
        assert_eq!((b.min_x, b.max_x, b.min_y, b.max_y), (-2.5, 2.5, -2.5, 2.5));
    }

    #[test]
    fn a_turned_and_flipped_pin_goes_where_tikz_puts_it() {
        let turn = Turn {
            rotate: 90.,
            flip_x: true,
            flip_y: false,
        };
        let at = place_node_offset(turn, P::new(3., 1.));
        assert!(
            (at.x + 1.).abs() < 1e-9 && (at.y + 3.).abs() < 1e-9,
            "{at:?}"
        );
        let mut nmos = NodePart::new("e1".into(), "nmos", P::default());
        assert_eq!(pin_axis(&nmos, "G"), Some(Axis::Y));
        assert_eq!(pin_axis(&nmos, "D"), Some(Axis::X));
        nmos.rotate = Some(90.);
        assert_eq!(pin_axis(&nmos, "G"), Some(Axis::X));
        nmos.rotate = Some(45.);
        assert_eq!(pin_axis(&nmos, "G"), None);
    }

    #[test]
    fn wires_bend_and_three_ends_make_a_junction() {
        let corners = wire_path(&[P::new(0., 0.), P::new(4., 4.)], &["-|"]);
        assert_eq!(corners, [P::new(0., 0.), P::new(4., 0.), P::new(4., 4.)]);
        let model = CircuitModel {
            elements: vec![
                wire("e1", &[(0., 0.), (8., 0.)], &["--"]),
                // ends on the open stretch of the first
                wire("e2", &[(4., 0.), (4., 4.)], &["--"]),
                // an end on an end is only a corner
                wire("e3", &[(8., 0.), (8., 4.)], &["--"]),
            ],
            junctions: Vec::new(),
        };
        assert_eq!(
            find_junctions(&model, &placeholder_shape),
            [End::Point(P::new(4., 0.))]
        );
    }

    #[test]
    fn snapping_prefers_a_near_pin_to_the_grid() {
        let moving = [SnapPin {
            at: P::new(0., 0.),
            axis: None,
        }];
        let snapped = snap_delta(&moving, P::new(3.3, 0.2), &[P::new(3.6, 0.1)], 1.2);
        assert!((snapped.x - 3.3).abs() < 0.31 && (snapped.y - 0.2).abs() < 0.21);
        assert_eq!(
            snap_delta(&moving, P::new(3.3, 0.2), &[], 1.2),
            P::new(3., 0.)
        );
        assert_eq!(snap_delta(&[], P::new(2.5, -0.5), &[], 1.2), P::new(3., 0.));
    }
}
