//! The structure drawing's edits (2.8's `structures/model.ts`): joints made and merged, members
//! split, parts removed with what hangs on them, copy and paste, and the rail's tools. Each takes
//! the drawing's JSON and gives the JSON after, its keys where JavaScript's spread leaves them, so
//! 2.8 reads what 3.0 saves.

mod group;

pub(crate) use group::{
    centre_of, convert_units, in_box, mirror, move_by, nodes_of, restyle_ids, turn,
};

use super::model::Model;
use crate::format::js_round;
use crate::studios::kit::{P, js_atan2, to_precision};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::f64::consts::PI;

// ─── the JSON, as JavaScript handles it ───

pub(crate) fn list<'a>(model: &'a Value, key: &str) -> &'a [Value] {
    model
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub(crate) fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn number(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn kind(part: &Value) -> &str {
    text(part, "kind")
}

fn id(value: &Value) -> &str {
    text(value, "id")
}

fn is(part: &Value, kinds: &[&str]) -> bool {
    kinds.contains(&kind(part))
}

/// `{ ...value, key: … }` for each key in turn: set where it is, or added last; `None` takes it
/// away (as `JSON.stringify` leaves out an `undefined`).
pub(crate) fn with(value: &Value, sets: &[(&str, Option<Value>)]) -> Value {
    let mut map = value.as_object().cloned().unwrap_or_default();
    for (key, set) in sets {
        match set {
            Some(set) => {
                map.insert((*key).to_owned(), set.clone());
            }
            None => {
                map.shift_remove(*key);
            }
        }
    }
    Value::Object(map)
}

fn model_of(nodes: Vec<Value>, parts: Vec<Value>) -> Value {
    json!({ "nodes": nodes, "parts": parts })
}

/// `{ ...model, parts }`.
fn with_parts(model: &Value, parts: Vec<Value>) -> Value {
    with(model, &[("parts", Some(Value::Array(parts)))])
}

fn point(p: P) -> Value {
    json!({ "x": p.x, "y": p.y })
}

/// A load's place on a node (`'node' in p.on`), or the member it's on.
fn on_node(part: &Value) -> Option<&str> {
    part.get("on")?.get("node")?.as_str()
}

fn on_member(part: &Value) -> Option<(&str, f64)> {
    let on = part.get("on").filter(|on| on.get("node").is_none())?;
    Some((text(on, "member"), number(on, "at")))
}

fn at_node(n: &Value) -> P {
    P::new(number(n, "x"), number(n, "y"))
}

// ─── names and ids ───

/// A fresh id, unique in the model.
pub(crate) fn new_id(model: &Value, prefix: &str) -> String {
    let ids: HashSet<&str> = list(model, "nodes")
        .iter()
        .chain(list(model, "parts"))
        .map(id)
        .collect();
    (1u32..)
        .map(|n| format!("{prefix}{n}"))
        .find(|candidate| !ids.contains(candidate.as_str()))
        .unwrap_or_default()
}

/// The next free node letter: A to Z, then A1, B1…
pub(crate) fn next_letter(model: &Value) -> String {
    let taken: HashSet<&str> = list(model, "nodes")
        .iter()
        .filter_map(|n| n.get("name")?.as_str())
        .collect();
    (0u32..)
        .flat_map(|round| {
            ('A'..='Z').map(move |letter| {
                if round == 0 {
                    letter.to_string()
                } else {
                    format!("{letter}{round}")
                }
            })
        })
        .find(|name| !taken.contains(name.as_str()))
        .unwrap_or_default()
}

// ─── edits ───

/// The node at a point, or a new one there (splitting a member it lands on): the model with it,
/// and its id.
pub(crate) fn node_at(model: &Value, at: P, tolerance: f64) -> (Value, String) {
    if let Some(hit) = list(model, "nodes")
        .iter()
        .find(|n| at_node(n).dist(at) <= tolerance)
    {
        return (model.clone(), id(hit).to_owned());
    }
    let new = new_id(model, "n");
    let mut nodes = list(model, "nodes").to_vec();
    nodes.push(json!({ "id": new, "x": at.x, "y": at.y, "name": next_letter(model) }));
    let added = with(model, &[("nodes", Some(Value::Array(nodes)))]);
    let read = Model::read(&added);
    let model = match read.member_at(at, tolerance) {
        Some((member, s)) => split_member(&added, &member.id, s, &new),
        None => added,
    };
    (model, new)
}

/// Splits a member at a distance along it, at a node already there: the second piece keeps the
/// far end and its release, point loads go to the piece they're on, and a distributed load across
/// the split becomes one on each piece.
pub(crate) fn split_member(model: &Value, member_id: &str, at: f64, node: &str) -> Value {
    let Some(member) = list(model, "parts")
        .iter()
        .find(|p| kind(p) == "member" && id(p) == member_id)
    else {
        return model.clone();
    };
    let released = |end: usize| {
        member
            .get("release")
            .and_then(|r| r.get(end))
            .is_some_and(|v| super::model::truthy(Some(v)))
    };
    let second_id = new_id(model, "m");
    let second = with(
        member,
        &[
            ("id", Some(json!(second_id))),
            ("a", Some(json!(node))),
            ("release", released(1).then(|| json!([false, true]))),
        ],
    );
    let first = with(
        member,
        &[
            ("b", Some(json!(node))),
            ("release", released(0).then(|| json!([true, false]))),
        ],
    );
    let mut parts: Vec<Value> = Vec::new();
    for p in list(model, "parts") {
        if id(p) == id(member) {
            parts.push(first.clone());
            parts.push(second.clone());
        } else if let Some((_, s)) =
            on_member(p).filter(|(on, _)| is(p, &["force", "moment"]) && *on == id(member))
        {
            let place = if (s - at).abs() < 1e-9 {
                json!({ "node": node })
            } else if s < at {
                p["on"].clone()
            } else {
                json!({ "member": second_id, "at": s - at })
            };
            parts.push(with(p, &[("on", Some(place))]));
        } else if kind(p) == "dist" && text(p, "member") == id(member) {
            let (from, to) = (number(p, "from"), number(p, "to"));
            let (w1, w2) = (number(p, "w1"), number(p, "w2"));
            if to <= at {
                parts.push(p.clone());
            } else if from >= at {
                parts.push(with(
                    p,
                    &[
                        ("member", Some(json!(second_id))),
                        ("from", Some(json!(from - at))),
                        ("to", Some(json!(to - at))),
                    ],
                ));
            } else {
                let w = w1 + ((w2 - w1) * (at - from)) / (to - from);
                let mut taken = list(model, "parts").to_vec();
                taken.extend(parts.iter().cloned());
                taken.push(second.clone());
                let new = new_id(&with_parts(model, taken), "p");
                parts.push(with(p, &[("to", Some(json!(at))), ("w2", Some(json!(w)))]));
                parts.push(with(
                    p,
                    &[
                        ("id", Some(json!(new))),
                        ("member", Some(json!(second_id))),
                        ("from", Some(json!(0))),
                        ("to", Some(json!(to - at))),
                        ("w1", Some(json!(w))),
                    ],
                ));
            }
        } else {
            parts.push(p.clone());
        }
    }
    with_parts(model, parts)
}

/// What a part hangs on: its joints, its member.
fn holds(p: &Value) -> Vec<&str> {
    match kind(p) {
        "member" | "dim" => vec![text(p, "a"), text(p, "b")],
        "support" | "angle" => vec![text(p, "node")],
        "force" | "moment" => vec![on_node(p).unwrap_or_else(|| text(&p["on"], "member"))],
        "dist" => vec![text(p, "member")],
        _ => Vec::new(),
    }
}

/// What hangs on these ids: the parts on removed nodes or members, and on those, until nothing
/// more goes.
fn hanging(model: &Value, ids: &[String]) -> HashSet<String> {
    let mut gone: HashSet<String> = ids.iter().cloned().collect();
    let mut changed = true;
    while changed {
        changed = false;
        for p in list(model, "parts") {
            if !gone.contains(id(p)) && holds(p).iter().any(|on| gone.contains(*on)) {
                gone.insert(id(p).to_owned());
                changed = true;
            }
        }
    }
    gone
}

/// The model without these nodes and parts, and without what hangs on them; nodes left with
/// nothing on them go too.
pub(crate) fn remove_ids(model: &Value, ids: &[String]) -> Value {
    let gone = hanging(model, ids);
    let parts: Vec<Value> = list(model, "parts")
        .iter()
        .filter(|p| !gone.contains(id(p)))
        .cloned()
        .collect();
    let used: HashSet<&str> = parts
        .iter()
        .flat_map(|p| match kind(p) {
            "member" | "dim" => vec![text(p, "a"), text(p, "b")],
            "support" | "angle" => vec![text(p, "node")],
            "force" | "moment" => on_node(p).into_iter().collect(),
            _ => Vec::new(),
        })
        .collect();
    // a removed member's free ends go with it; a node the user removed goes whatever
    let loose: HashSet<&str> = list(model, "parts")
        .iter()
        .filter(|p| kind(p) == "member" && gone.contains(id(p)))
        .flat_map(|m| [text(m, "a"), text(m, "b")])
        .collect();
    let nodes = list(model, "nodes")
        .iter()
        .filter(|n| !gone.contains(id(n)) && !(loose.contains(id(n)) && !used.contains(id(n))))
        .cloned()
        .collect();
    model_of(nodes, parts)
}

/// Loads along members kept within them, after a joint moved: a distributed load cut off at the
/// end, a point load moved to it.
pub(crate) fn fit_loads(model: &Value) -> Value {
    let read = Model::read(model);
    let within = |member: &str, s: f64| {
        let length = read.member(member).map_or(s, |m| read.frame_of(m).length);
        length.min(s).max(0.)
    };
    let mut changed = false;
    #[allow(clippy::float_cmp, reason = "a load already within its member is left as it is")]
    let parts: Vec<Value> = list(model, "parts")
        .iter()
        .map(|p| {
            if kind(p) == "dist" {
                let member = text(p, "member");
                let (was_from, was_to) = (number(p, "from"), number(p, "to"));
                let (from, to) = (within(member, was_from), within(member, was_to));
                if from == was_from && to == was_to {
                    return p.clone();
                }
                changed = true;
                let (w1, w2) = (number(p, "w1"), number(p, "w2"));
                let w = |s: f64| {
                    if was_to == was_from {
                        w1
                    } else {
                        w1 + ((w2 - w1) * (s - was_from)) / (was_to - was_from)
                    }
                };
                return with(
                    p,
                    &[
                        ("from", Some(json!(from))),
                        ("to", Some(json!(to))),
                        ("w1", Some(json!(w(from)))),
                        ("w2", Some(json!(w(to)))),
                    ],
                );
            }
            if let Some((member, at)) = on_member(p).filter(|_| is(p, &["force", "moment"]))
                && within(member, at) != at
            {
                changed = true;
                let on = json!({ "member": member, "at": within(member, at) });
                return with(p, &[("on", Some(on))]);
            }
            p.clone()
        })
        .collect();
    if changed {
        with_parts(model, parts)
    } else {
        model.clone()
    }
}

/// After a node moved: one dropped on another merges into it (parts on it move across, a member
/// between them goes), one dropped on a member splits it, and loads along its members stay
/// within them.
pub(crate) fn settle_node(model: &Value, node: &str, tolerance: f64) -> Value {
    let Some(at) = list(model, "nodes")
        .iter()
        .find(|n| id(n) == node)
        .map(at_node)
    else {
        return model.clone();
    };
    let model = fit_loads(model);
    let other = list(&model, "nodes")
        .iter()
        .find(|n| id(n) != node && at_node(n).dist(at) <= tolerance)
        .map(|n| id(n).to_owned());
    if let Some(other) = other {
        let swap = |n: &str| json!(if n == node { other.as_str() } else { n });
        let parts = list(&model, "parts")
            .iter()
            .map(|p| match kind(p) {
                "member" | "dim" => with(
                    p,
                    &[
                        ("a", Some(swap(text(p, "a")))),
                        ("b", Some(swap(text(p, "b")))),
                    ],
                ),
                "support" | "angle" => with(p, &[("node", Some(swap(text(p, "node"))))]),
                "force" | "moment" => match on_node(p) {
                    Some(on) => with(p, &[("on", Some(json!({ "node": swap(on) })))]),
                    None => p.clone(),
                },
                _ => p.clone(),
            })
            .filter(|p| !(kind(p) == "member" && text(p, "a") == text(p, "b")));
        // two supports on one node: the moved node's goes
        let mut seen: HashSet<String> = HashSet::new();
        let kept: Vec<Value> = parts
            .filter(|p| kind(p) != "support" || seen.insert(text(p, "node").to_owned()))
            .collect();
        let nodes: Vec<Value> = list(&model, "nodes")
            .iter()
            .filter(|n| id(n) != node)
            .cloned()
            .collect();
        let orphans: Vec<String> = kept
            .iter()
            .filter(|p| kind(p) == "member" && !nodes.iter().any(|n| id(n) == text(p, "a")))
            .map(|p| id(p).to_owned())
            .collect();
        return remove_ids(&model_of(nodes, kept), &orphans);
    }
    let read = Model::read(&model);
    match read.member_at(at, tolerance) {
        Some((member, s)) if member.a != node && member.b != node => {
            split_member(&model, &member.id, s, node)
        }
        _ => model,
    }
}

/// Copies of these parts and the nodes they need, for the clipboard.
pub(crate) fn copy_ids(model: &Value, ids: &[String]) -> Value {
    let picked: HashSet<&str> = ids.iter().map(String::as_str).collect();
    // members bring their nodes; nodes picked alone come too
    let parts: Vec<&Value> = list(model, "parts")
        .iter()
        .filter(|p| picked.contains(id(p)))
        .collect();
    let members: HashSet<&str> = parts
        .iter()
        .filter(|p| kind(p) == "member")
        .map(|p| id(p))
        .collect();
    let mut needed: HashSet<&str> = picked.clone();
    for p in parts.iter().filter(|p| kind(p) == "member") {
        needed.extend([text(p, "a"), text(p, "b")]);
    }
    let on_copied = |p: &Value| match on_node(p) {
        Some(node) => needed.contains(node),
        None => members.contains(text(&p["on"], "member")),
    };
    // loads and supports on what's copied come along
    let extras = list(model, "parts").iter().filter(|p| {
        !picked.contains(id(p))
            && match kind(p) {
                "support" => needed.contains(text(p, "node")),
                "dist" => members.contains(text(p, "member")),
                "force" | "moment" => on_copied(p),
                _ => false,
            }
    });
    // anything whose nodes or member stay behind stays too: pasted, it would land on the original
    let all: Vec<Value> = parts
        .iter()
        .copied()
        .chain(extras)
        .filter(|p| match kind(p) {
            "member" | "dim" => needed.contains(text(p, "a")) && needed.contains(text(p, "b")),
            "support" | "angle" => needed.contains(text(p, "node")),
            "dist" => members.contains(text(p, "member")),
            "force" | "moment" => on_copied(p),
            _ => true,
        })
        .cloned()
        .collect();
    let nodes = list(model, "nodes")
        .iter()
        .filter(|n| needed.contains(id(n)))
        .cloned()
        .collect();
    model_of(nodes, all)
}

/// Pastes copied nodes and parts, moved by an offset, with fresh ids and letters: the model, and
/// their ids.
pub(crate) fn paste_into(model: &Value, clip: &Value, offset: P) -> (Value, Vec<String>) {
    let mut next = model.clone();
    let mut ids: Vec<(String, String)> = Vec::new();
    for n in list(clip, "nodes") {
        let new = new_id(&next, "n");
        ids.push((id(n).to_owned(), new.clone()));
        let named = n.get("name").is_some_and(|name| super::model::truthy(Some(name)));
        let pasted = with(
            n,
            &[
                ("id", Some(json!(new))),
                ("x", Some(json!(number(n, "x") + offset.x))),
                ("y", Some(json!(number(n, "y") + offset.y))),
                ("name", named.then(|| json!(next_letter(&next)))),
            ],
        );
        let mut nodes = list(&next, "nodes").to_vec();
        nodes.push(pasted);
        next = with(&next, &[("nodes", Some(Value::Array(nodes)))]);
    }
    // placeholders, so each new id skips the ones before it
    let mut taken = next.clone();
    for p in list(clip, "parts") {
        let new = new_id(&taken, if kind(p) == "member" { "m" } else { "p" });
        ids.push((id(p).to_owned(), new.clone()));
        let mut parts = list(&taken, "parts").to_vec();
        parts.push(with(p, &[("id", Some(json!(new)))]));
        taken = with_parts(&taken, parts);
    }
    // a later id of the same name wins, as a JavaScript Map's does
    let map = |old: &str| {
        let new = ids.iter().rev().find(|(from, _)| from == old);
        json!(new.map_or(old, |(_, to)| to.as_str()))
    };
    let moved = |p: &Value| point(P::of(p).plus(offset));
    let parts: Vec<Value> = list(clip, "parts")
        .iter()
        .map(|p| {
            let new = Some(map(id(p)));
            match kind(p) {
                "member" | "dim" => with(
                    p,
                    &[
                        ("id", new),
                        ("a", Some(map(text(p, "a")))),
                        ("b", Some(map(text(p, "b")))),
                    ],
                ),
                "support" | "angle" => {
                    with(p, &[("id", new), ("node", Some(map(text(p, "node"))))])
                }
                "force" | "moment" => {
                    let on = match on_node(p) {
                        Some(node) => json!({ "node": map(node) }),
                        None => json!({
                            "member": map(text(&p["on"], "member")),
                            "at": p["on"]["at"]
                        }),
                    };
                    with(p, &[("id", new), ("on", Some(on))])
                }
                "dist" => with(p, &[("id", new), ("member", Some(map(text(p, "member"))))]),
                "label" | "axes" => with(p, &[("id", new), ("at", Some(moved(&p["at"])))]),
                "cut" => with(
                    p,
                    &[
                        ("id", new),
                        ("p", Some(moved(&p["p"]))),
                        ("q", Some(moved(&p["q"]))),
                    ],
                ),
                _ => with(p, &[("id", new)]),
            }
        })
        .collect();
    let pasted: Vec<String> = list(clip, "nodes")
        .iter()
        .map(|n| map(id(n)))
        .chain(parts.iter().map(|p| json!(id(p))))
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    let mut all = list(&next, "parts").to_vec();
    all.extend(parts);
    (with_parts(&next, all), pasted)
}

// ─── placing from the rail ───

/// Where a point snaps to on or along a member: a node within reach, else a grid step along the
/// member it's beside, else the grid.
pub(crate) fn snap_on_member(model: &Model, p: P, grid: f64, tolerance: f64) -> P {
    if let Some(node) = model.nodes.iter().find(|n| n.at.dist(p) <= tolerance) {
        return node.at;
    }
    let Some((member, at)) = model.member_near(p, tolerance * 1.5) else {
        return P::new(js_round(p.x / grid) * grid, js_round(p.y / grid) * grid);
    };
    let f = model.frame_of(member);
    let s = f.length.min(js_round(at / grid) * grid).max(0.);
    let on = model.point_along(member, s, &f);
    // twelve figures: 3.4, not 3.4000000000000004, in the inspector
    P::new(to_precision(on.x, 12), to_precision(on.y, 12))
}

/// The angle that turns a support's symbol to face the members on its node (a wall behind a
/// cantilever's end).
fn facing(model: &Model, node: &str) -> f64 {
    let mut any = false;
    let mut u = P::default();
    for m in model.members().filter(|m| m.a == node || m.b == node) {
        any = true;
        let f = model.frame_of(m);
        u = u.plus(if m.a == node { f.u } else { f.u.times(-1.) });
    }
    if any {
        js_round((js_atan2(-u.x, u.y) * 180.) / PI)
    } else {
        0.
    }
}

const SUPPORT_TOOLS: [&str; 6] = ["pin", "roller", "fixed", "guided", "spring", "rotspring"];

fn add(model: &Value, part: Value) -> Option<(Value, String)> {
    let new = id(&part).to_owned();
    let mut parts = list(model, "parts").to_vec();
    parts.push(part);
    Some((with_parts(model, parts), new))
}

/// A rail tool used at one point: a joint, a hinge, a released end, a support, a load, a label,
/// an angle or axes. Gives the model and the id to select, or `None` when the tool needs
/// something there (a load needs a node or a member).
pub(crate) fn place_tool(
    model: &Value,
    tool: &str,
    at: P,
    tolerance: f64,
) -> Option<(Value, String)> {
    let read = Model::read(model);
    let near = read.nodes.iter().find(|n| n.at.dist(at) <= tolerance);
    let on_member = read.member_near(at, tolerance);
    if matches!(tool, "joint" | "hinge" | "shear") {
        let (placed, node) = node_at(model, at, tolerance);
        if tool == "joint" {
            return Some((placed, node));
        }
        let nodes = list(&placed, "nodes")
            .iter()
            .map(|n| {
                if id(n) == node {
                    let on = super::model::truthy(n.get(tool));
                    with(n, &[(tool, (!on).then(|| json!(true)))])
                } else {
                    n.clone()
                }
            })
            .collect();
        return Some((with(&placed, &[("nodes", Some(Value::Array(nodes)))]), node));
    }
    if tool == "release" {
        let (member, s) = on_member.filter(|(m, _)| !m.bar)?;
        let end = usize::from(s >= read.frame_of(member).length / 2.);
        let mut release = member.release.unwrap_or([false, false]);
        release[end] = !release[end];
        let parts = list(model, "parts")
            .iter()
            .map(|p| {
                if id(p) == member.id {
                    let kept = (release[0] || release[1]).then(|| json!(release));
                    with(p, &[("release", kept)])
                } else {
                    p.clone()
                }
            })
            .collect();
        return Some((with_parts(model, parts), member.id.clone()));
    }
    if let Some(kind_of) = tool.strip_prefix("support:") {
        if !SUPPORT_TOOLS.contains(&kind_of) {
            return None;
        }
        let (placed, node) = node_at(model, at, tolerance);
        let new = new_id(&placed, "p");
        let angle = if matches!(kind_of, "fixed" | "guided") {
            facing(&Model::read(&placed), &node)
        } else {
            0.
        };
        let mut support = json!({ "id": new, "kind": "support", "node": node, "type": kind_of });
        if angle != 0. {
            support["angle"] = json!(angle);
        }
        // one support a node: a new one replaces the old
        let mut parts: Vec<Value> = list(&placed, "parts")
            .iter()
            .filter(|p| !(kind(p) == "support" && text(p, "node") == node))
            .cloned()
            .collect();
        parts.push(support);
        return Some((with_parts(&placed, parts), new));
    }
    let new = new_id(model, "p");
    let on = match (near, on_member) {
        (Some(node), _) => Some(json!({ "node": node.id })),
        (None, Some((member, s))) => Some(json!({ "member": member.id, "at": s })),
        (None, None) => None,
    };
    match tool {
        "force" => add(
            model,
            json!({ "id": new, "kind": "force", "on": on?, "value": 10, "angle": -90 }),
        ),
        "moment-ccw" => add(
            model,
            json!({ "id": new, "kind": "moment", "on": on?, "value": 10 }),
        ),
        "moment-cw" => add(
            model,
            json!({ "id": new, "kind": "moment", "on": on?, "value": 10, "cw": true }),
        ),
        "udl" | "linear" => {
            let (member, _) = on_member
                .or_else(|| read.member_near(at, tolerance * 2.))
                .filter(|(m, _)| !m.bar)?;
            let length = read.frame_of(member).length;
            add(
                model,
                json!({
                    "id": new, "kind": "dist", "member": member.id, "from": 0, "to": length,
                    "w1": if tool == "udl" { 10 } else { 0 }, "w2": 10, "angle": -90
                }),
            )
        }
        "label" => add(
            model,
            json!({ "id": new, "kind": "label", "at": point(at), "text": "Label" }),
        ),
        "axes" => add(model, json!({ "id": new, "kind": "axes", "at": point(at) })),
        "angle" => add(
            model,
            json!({
                "id": new, "kind": "angle", "node": near?.id, "from": 0, "to": 45,
                "label": "$\\theta$"
            }),
        ),
        _ => None,
    }
}

/// A two-point tool from a to b: a beam or bar between nodes (made or split as needed), a
/// dimension, or a section cut.
pub(crate) fn connect(
    model: &Value,
    tool: &str,
    a: P,
    b: P,
    tolerance: f64,
) -> Option<(Value, String)> {
    if a.dist(b) <= tolerance {
        return None;
    }
    if matches!(tool, "beam" | "bar" | "bent") {
        let (first_model, first) = node_at(model, a, tolerance);
        let (next, second) = node_at(&first_model, b, tolerance);
        if first == second {
            return None;
        }
        let same = list(&next, "parts").iter().find(|p| {
            kind(p) == "member"
                && ((text(p, "a") == first && text(p, "b") == second)
                    || (text(p, "a") == second && text(p, "b") == first))
        });
        if let Some(same) = same {
            let same = id(same).to_owned();
            return Some((next, same));
        }
        let new = new_id(&next, "m");
        let mut member = json!({ "id": new, "kind": "member", "a": first, "b": second });
        if tool == "bar" {
            member["bar"] = json!(true);
        }
        // a bent beam starts sagging a tenth of its span, to two figures
        if tool == "bent" {
            member["bend"] = json!({ "sag": -to_precision(a.dist(b) / 10., 2) });
        }
        return add(&next, member);
    }
    if let Some(dir) = tool.strip_prefix("dim-") {
        let read = Model::read(model);
        let node = |p: P| read.nodes.iter().find(|n| n.at.dist(p) <= tolerance);
        let (na, nb) = (node(a)?, node(b)?);
        if na.id == nb.id {
            return None;
        }
        let span = na.at.dist(nb.at).max(tolerance * 4.);
        return add(
            model,
            json!({
                "id": new_id(model, "p"), "kind": "dim", "a": na.id, "b": nb.id, "dir": dir,
                "offset": -js_round(span * 0.25 * 100.) / 100.
            }),
        );
    }
    if tool == "cut" {
        return add(
            model,
            json!({ "id": new_id(model, "p"), "kind": "cut", "p": point(a), "q": point(b) }),
        );
    }
    None
}

/// A part's keys set in the drawing: what the inspector's fields write.
pub(crate) fn set_part(model: &mut Value, part: &str, sets: &[(&str, Option<Value>)]) -> bool {
    for key in ["nodes", "parts"] {
        let found = model
            .get_mut(key)
            .and_then(Value::as_array_mut)
            .and_then(|all| all.iter_mut().find(|p| id(p) == part));
        if let Some(found) = found {
            let after = with(found, sets);
            let changed = after != *found;
            *found = after;
            return changed;
        }
    }
    false
}

/// The part or node with this id.
pub(crate) fn find<'a>(model: &'a Value, part: &str) -> Option<&'a Value> {
    list(model, "nodes")
        .iter()
        .chain(list(model, "parts"))
        .find(|p| id(p) == part)
}
