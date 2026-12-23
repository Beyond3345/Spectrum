//! Edits to what's selected (2.8's group edits): moved, mirrored, turned, given a colour or a
//! thickness, picked with a box; and the whole drawing's numbers taken to other units.

use super::{at_node, id, is, kind, list, model_of, number, on_member, on_node, point, text, with};
use crate::studios::kit::{P, to_fixed, to_precision};
use crate::studios::structures::model::{Model, bend_of, forward, sign, truthy, units};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

/// The nodes an edit to these ids moves: those picked, and the joints of the members, supports,
/// dimensions, angle arcs and loads picked.
pub(crate) fn nodes_of(model: &Value, ids: &[String]) -> HashSet<String> {
    let picked: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut out: HashSet<String> = list(model, "nodes")
        .iter()
        .filter(|n| picked.contains(id(n)))
        .map(|n| id(n).to_owned())
        .collect();
    for p in list(model, "parts")
        .iter()
        .filter(|p| picked.contains(id(p)))
    {
        match kind(p) {
            "member" | "dim" => out.extend([text(p, "a").to_owned(), text(p, "b").to_owned()]),
            "support" | "angle" => {
                out.insert(text(p, "node").to_owned());
            }
            "force" | "moment" => out.extend(on_node(p).map(str::to_owned)),
            _ => {}
        }
    }
    out
}

/// The points a label, axes or a cut sits at, which an edit moves with the nodes.
fn free_points(p: &Value) -> Vec<P> {
    match kind(p) {
        "label" | "axes" => vec![P::of(&p["at"])],
        "cut" => vec![P::of(&p["p"]), P::of(&p["q"])],
        _ => Vec::new(),
    }
}

/// The middle of what an edit to these ids moves: the box round its nodes and free points.
pub(crate) fn centre_of(model: &Value, ids: &[String]) -> P {
    let moved = nodes_of(model, ids);
    let picked: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let pts: Vec<P> = list(model, "nodes")
        .iter()
        .filter(|n| moved.contains(id(n)))
        .map(at_node)
        .chain(
            list(model, "parts")
                .iter()
                .filter(|p| picked.contains(id(p)))
                .flat_map(free_points),
        )
        .collect();
    if pts.is_empty() {
        return P::default();
    }
    let span = |of: fn(&P) -> f64| {
        let low = pts.iter().map(of).fold(f64::INFINITY, f64::min);
        let high = pts.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
        (low + high) / 2.
    };
    P::new(span(|p| p.x), span(|p| p.y))
}

/// Twelve figures and nine places, so a turn or a mirror leaves 3, not 2.9999999999999996, and
/// 0, not 4e-12.
fn tidy(v: f64) -> f64 {
    let t = to_precision(to_fixed(v, 9), 12);
    if t == 0. || t.is_nan() { 0. } else { t }
}

/// An angle in degrees, in (−180, 180].
fn tidy_angle(a: f64) -> f64 {
    let r = tidy(((a % 360.) + 360.) % 360.);
    if r > 180. { tidy(r - 360.) } else { r }
}

/// A picked group taken through a move, a mirror or a turn: `pt` maps a point and `dir` a
/// direction (degrees); a mirror `flips`. Nodes move, and with them what hangs on them: supports
/// turn, loads and angle arcs turn or mirror, a moment's sense and a cut's kept side swap in a
/// mirror. A member mirrored whole is drawn the other way round, its loads along it measured from
/// its other end, so a load square to it stays on the side it was mirrored to.
#[allow(
    clippy::too_many_lines,
    reason = "2.8's reshape, a case for each kind of part"
)]
fn reshape(
    model: &Value,
    ids: &[String],
    pt: &dyn Fn(P) -> P,
    dir: &dyn Fn(f64) -> f64,
    flips: bool,
) -> Value {
    let read = Model::read(model);
    let picked: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let moved = nodes_of(model, ids);
    let whole: HashSet<&str> = read
        .members()
        .filter(|m| moved.contains(&m.a) && moved.contains(&m.b))
        .map(|m| m.id.as_str())
        .collect();
    let swap: HashMap<&str, f64> = if flips {
        read.members()
            .filter(|m| whole.contains(m.id.as_str()))
            .map(|m| (m.id.as_str(), read.frame_of(m).length))
            .collect()
    } else {
        HashMap::new()
    };
    let map = |p: P| {
        let q = pt(p);
        P::new(tidy(q.x), tidy(q.y))
    };
    let turned = |a: f64| tidy_angle(dir(a));
    // a symbol's turn, not a direction: a support at 0° stands under its node, its reaction
    // pushing up (90°)
    let symbol = |a: f64| tidy_angle(dir(a + 90.) - 90.);
    // from the other end; an end stays exactly an end
    let along = |member: &str, s: f64| match swap.get(member) {
        None => s,
        Some(l) if s.abs() <= l * 1e-9 => *l,
        Some(l) if (l - s).abs() <= l * 1e-9 => 0.,
        Some(l) => l - s,
    };
    let place = |p: &Value| {
        on_member(p).map(|(member, at)| json!({ "member": member, "at": along(member, at) }))
    };
    let parts: Vec<Value> = list(model, "parts")
        .iter()
        .map(|p| {
            let on = picked.contains(id(p))
                || match kind(p) {
                    "support" | "angle" => moved.contains(text(p, "node")),
                    "force" | "moment" => match on_node(p) {
                        Some(node) => moved.contains(node),
                        None => whole.contains(text(&p["on"], "member")),
                    },
                    "dist" => whole.contains(text(p, "member")),
                    "dim" => moved.contains(text(p, "a")) && moved.contains(text(p, "b")),
                    "member" => whole.contains(id(p)),
                    _ => false,
                };
            if !on {
                return p.clone();
            }
            match kind(p) {
                "member" => {
                    let swapped = if swap.contains_key(id(p)) {
                        let release = p.get("release").filter(|r| truthy(Some(r)));
                        let mut sets =
                            vec![("a", Some(p["b"].clone())), ("b", Some(p["a"].clone()))];
                        if let Some(release) = release {
                            sets.push(("release", Some(json!([release[1], release[0]]))));
                        }
                        with(p, &sets)
                    } else {
                        p.clone()
                    };
                    let Some(member) = read
                        .member(id(p))
                        .filter(|m| bend_of(m).is_some() && whole.contains(id(p)))
                    else {
                        return swapped;
                    };
                    // the curve goes with the member: its sag, measured up (or left), changes sign
                    // when the turn or mirror takes the member's own way round, and an S-bend's
                    // when the member is drawn the other way
                    let end = |key: &str| {
                        let node = list(model, "nodes")
                            .iter()
                            .find(|n| id(n) == text(&swapped, key));
                        map(node.map_or(P::default(), at_node))
                    };
                    let (a, b) = (end("a"), end("b"));
                    let turned_round = forward(read.frame_of(member).u) != forward(b.minus(a));
                    let s_bend = swap.contains_key(id(p)) && text(&p["bend"], "shape") == "sbend";
                    if turned_round == s_bend {
                        return swapped;
                    }
                    let bend = with(
                        &p["bend"],
                        &[("sag", Some(json!(-number(&p["bend"], "sag"))))],
                    );
                    with(&swapped, &[("bend", Some(bend))])
                }
                "support" => {
                    let angle = symbol(p.get("angle").and_then(Value::as_f64).unwrap_or(0.));
                    with(
                        p,
                        &[
                            ("angle", None),
                            ("angle", (angle != 0.).then(|| json!(angle))),
                        ],
                    )
                }
                "force" => {
                    let mut sets = Vec::new();
                    if !truthy(p.get("perp")) {
                        sets.push(("angle", Some(json!(turned(number(p, "angle"))))));
                    }
                    if let Some(place) = place(p) {
                        sets.push(("on", Some(place)));
                    }
                    with(p, &sets)
                }
                "moment" => {
                    let cw = truthy(p.get("cw"));
                    let sense = if flips { !cw } else { cw };
                    let mut sets = vec![("cw", None)];
                    if sense {
                        sets.push(("cw", Some(json!(true))));
                    }
                    if let Some(place) = place(p) {
                        sets.push(("on", Some(place)));
                    }
                    with(p, &sets)
                }
                "dist" => {
                    let turned = if truthy(p.get("perp")) {
                        p.clone()
                    } else {
                        with(p, &[("angle", Some(json!(turned(number(p, "angle")))))])
                    };
                    let member = text(p, "member");
                    if swap.contains_key(member) {
                        with(
                            &turned,
                            &[
                                ("from", Some(json!(along(member, number(p, "to"))))),
                                ("to", Some(json!(along(member, number(p, "from"))))),
                                ("w1", Some(p["w2"].clone())),
                                ("w2", Some(p["w1"].clone())),
                            ],
                        )
                    } else {
                        turned
                    }
                }
                "angle" => {
                    let (from, to) = (number(p, "from"), number(p, "to"));
                    let (from, to) = if flips {
                        (turned(to), turned(from))
                    } else {
                        (turned(from), turned(to))
                    };
                    with(p, &[("from", Some(json!(from))), ("to", Some(json!(to)))])
                }
                "dim" => {
                    let (was_dir, was_offset) = (text(p, "dir"), number(p, "offset"));
                    if was_dir == "aligned" {
                        return if flips {
                            with(p, &[("offset", Some(json!(-was_offset)))])
                        } else {
                            p.clone()
                        };
                    }
                    // the side it's on (below or above, left or right) as a direction, taken
                    // through the edit: a quarter turn makes a horizontal dimension vertical
                    let side = (if was_dir == "h" { 90. } else { 0. })
                        + (if was_offset < 0. { 180. } else { 0. });
                    let a = (turned(side) * PI) / 180.;
                    let (c, s) = (a.cos(), a.sin());
                    let dir = if c.abs() > s.abs() + 1e-9 {
                        "v"
                    } else if s.abs() > c.abs() + 1e-9 {
                        "h"
                    } else {
                        was_dir
                    };
                    let signed = was_offset.abs() * sign(if dir == "v" { c } else { s });
                    let offset = if signed == 0. || signed.is_nan() {
                        was_offset
                    } else {
                        signed
                    };
                    #[allow(clippy::float_cmp, reason = "unchanged is left as it is")]
                    if dir == was_dir && offset == was_offset {
                        p.clone()
                    } else {
                        with(
                            p,
                            &[("dir", Some(json!(dir))), ("offset", Some(json!(offset)))],
                        )
                    }
                }
                "label" | "axes" => with(p, &[("at", Some(point(map(P::of(&p["at"])))))]),
                "cut" => {
                    let mut sets = vec![
                        ("p", Some(point(map(P::of(&p["p"]))))),
                        ("q", Some(point(map(P::of(&p["q"]))))),
                    ];
                    if flips {
                        sets.push(("flip", (!truthy(p.get("flip"))).then(|| json!(true))));
                    }
                    with(p, &sets)
                }
                _ => p.clone(),
            }
        })
        .collect();
    let nodes = list(model, "nodes")
        .iter()
        .map(|n| {
            if moved.contains(id(n)) {
                let at = map(at_node(n));
                with(n, &[("x", Some(json!(at.x))), ("y", Some(json!(at.y)))])
            } else {
                n.clone()
            }
        })
        .collect();
    model_of(nodes, parts)
}

/// The picked nodes, and labels, axes and cuts, moved by d (in the drawing's unit).
pub(crate) fn move_by(model: &Value, ids: &[String], d: P) -> Value {
    reshape(model, ids, &|p| p.plus(d), &|a| a, false)
}

/// The picked group mirrored left to right (`x`) or top to bottom, about its middle.
pub(crate) fn mirror(model: &Value, ids: &[String], axis: char) -> Value {
    let c = centre_of(model, ids);
    if axis == 'x' {
        reshape(
            model,
            ids,
            &|p| P::new(2. * c.x - p.x, p.y),
            &|a| 180. - a,
            true,
        )
    } else {
        reshape(model, ids, &|p| P::new(p.x, 2. * c.y - p.y), &|a| -a, true)
    }
}

/// The picked group turned anticlockwise by some degrees about its middle.
pub(crate) fn turn(model: &Value, ids: &[String], degrees: f64) -> Value {
    let c = centre_of(model, ids);
    let (cos, sin) = (((degrees * PI) / 180.).cos(), ((degrees * PI) / 180.).sin());
    reshape(
        model,
        ids,
        &|p| {
            P::new(
                c.x + (p.x - c.x) * cos - (p.y - c.y) * sin,
                c.y + (p.x - c.x) * sin + (p.y - c.y) * cos,
            )
        },
        &|a| a + degrees,
        false,
    )
}

/// What lies wholly inside a box (drawing units, its lowest corner then its highest): nodes, and
/// parts whose joints, members or points are all in it. The frame's own marquee takes what the
/// scene shows inside it; this is 2.8's, kept to check the edits against.
#[cfg(test)]
pub(crate) fn in_box(model: &Value, low: P, high: P) -> Vec<String> {
    let read = Model::read(model);
    let inside = |p: P| p.x >= low.x && p.x <= high.x && p.y >= low.y && p.y <= high.y;
    let nodes: Vec<&str> = list(model, "nodes")
        .iter()
        .filter(|n| inside(at_node(n)))
        .map(id)
        .collect();
    let has = |node: &str| nodes.contains(&node);
    let whole: HashSet<&str> = read
        .members()
        .filter(|m| has(&m.a) && has(&m.b))
        .map(|m| m.id.as_str())
        .collect();
    let load_at = |part: &str| {
        use crate::studios::structures::model::Part;
        read.parts.iter().find_map(|p| match p {
            Part::Force(f) if f.id == part => Some(read.place_at(&f.on)),
            Part::Moment(m) if m.id == part => Some(read.place_at(&m.on)),
            _ => None,
        })
    };
    let parts = list(model, "parts").iter().filter(|p| match kind(p) {
        "member" => whole.contains(id(p)),
        "dim" => has(text(p, "a")) && has(text(p, "b")),
        "support" | "angle" => has(text(p, "node")),
        "force" | "moment" => load_at(id(p)).is_some_and(inside),
        "dist" => whole.contains(text(p, "member")),
        _ => free_points(p).into_iter().all(inside),
    });
    nodes
        .iter()
        .copied()
        .chain(parts.map(id))
        .map(str::to_owned)
        .collect()
}

// ─── colour and thickness ───

/// The parts that take a colour, and of those the ones drawn with a line that takes a thickness.
const COLOURED: [&str; 8] = [
    "member", "support", "force", "moment", "dist", "dim", "label", "angle",
];
const LINED: [&str; 6] = ["member", "force", "moment", "dist", "dim", "angle"];

pub(crate) fn takes(part: &Value, key: &str) -> bool {
    is(part, if key == "colour" { &COLOURED } else { &LINED })
}

/// Each picked part that takes a colour or a thickness given it; `None` gives it back its default.
pub(crate) fn restyle_ids(
    model: &Value,
    ids: &[String],
    key: &str,
    value: Option<&Value>,
) -> Value {
    let parts = list(model, "parts")
        .iter()
        .map(|p| {
            if ids.iter().any(|picked| picked == id(p)) && takes(p, key) {
                with(p, &[(key, value.cloned())])
            } else {
                p.clone()
            }
        })
        .collect();
    with(model, &[("parts", Some(Value::Array(parts)))])
}

// ─── units ───

/// The drawing's numbers in other units, the same structure: lengths, forces, loads, moments, EI,
/// springs and settlements converted. EI turns explicit, since 1 in one unit is not 1 in another;
/// EA, relative to EI, stays.
pub(crate) fn convert_units(model: &Value, from: &str, to: &str) -> Value {
    let (from, to) = (units(from).si, units(to).si);
    let (f, l) = (from.0 / to.0, from.1 / to.1);
    // ten figures, no float dust; within a billionth of a number of six figures, that number, so
    // a round trip comes back as typed
    let c = |v: f64, k: f64| {
        let (x, short) = (to_precision(v * k, 10), to_precision(v * k, 6));
        if (x - short).abs() <= x.abs() * 1e-9 {
            short
        } else {
            x
        }
    };
    let of = |p: &Value, key: &str, k: f64| (key.to_owned(), Some(json!(c(number(p, key), k))));
    let pt = |p: &Value| json!({ "x": c(number(p, "x"), l), "y": c(number(p, "y"), l) });
    let place = |p: &Value| match on_member(p) {
        Some((member, at)) => json!({ "member": member, "at": c(at, l) }),
        None => p["on"].clone(),
    };
    let set = |p: &Value, sets: Vec<(String, Option<Value>)>| {
        let sets: Vec<(&str, Option<Value>)> =
            sets.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        with(p, &sets)
    };
    let parts = list(model, "parts")
        .iter()
        .map(|p| match kind(p) {
            "member" => {
                let ei = p.get("EI").cloned();
                let ei = if truthy(p.get("bar")) {
                    ei
                } else {
                    #[allow(clippy::float_cmp, reason = "exactly 1 is left out")]
                    Some(c(
                        ei.as_ref().and_then(Value::as_f64).unwrap_or(1.),
                        f * l * l,
                    ))
                    .filter(|stiff| *stiff != 1.)
                    .map(|stiff| json!(stiff))
                };
                let mut sets = vec![("EI".to_owned(), None), ("EI".to_owned(), ei)];
                if truthy(p.get("bend")) {
                    let bend = set(&p["bend"], vec![of(&p["bend"], "sag", l)]);
                    sets.push(("bend".to_owned(), Some(bend)));
                }
                set(p, sets)
            }
            "support" => {
                let mut sets = Vec::new();
                let turning = text(p, "type") == "rotspring";
                if p.get("k").is_some() || turning || text(p, "type") == "spring" {
                    // a stiffness left out is 1 of the units it was drawn in
                    let k = p["k"].as_f64().filter(|k| *k > 0.).unwrap_or(1.);
                    let k = c(k, if turning { f * l } else { f / l });
                    sets.push(("k".to_owned(), Some(json!(k))));
                }
                if p.get("settle").is_some() {
                    sets.push(of(p, "settle", l));
                }
                set(p, sets)
            }
            "force" => set(
                p,
                vec![("on".to_owned(), Some(place(p))), of(p, "value", f)],
            ),
            "moment" => set(
                p,
                vec![("on".to_owned(), Some(place(p))), of(p, "value", f * l)],
            ),
            "dist" => set(
                p,
                vec![
                    of(p, "from", l),
                    of(p, "to", l),
                    of(p, "w1", f / l),
                    of(p, "w2", f / l),
                ],
            ),
            "dim" => set(p, vec![of(p, "offset", l)]),
            "label" | "axes" => set(p, vec![("at".to_owned(), Some(pt(&p["at"])))]),
            "cut" => set(
                p,
                vec![
                    ("p".to_owned(), Some(pt(&p["p"]))),
                    ("q".to_owned(), Some(pt(&p["q"]))),
                ],
            ),
            _ => p.clone(),
        })
        .collect();
    let nodes = list(model, "nodes")
        .iter()
        .map(|n| set(n, vec![of(n, "x", l), of(n, "y", l)]))
        .collect();
    model_of(nodes, parts)
}
