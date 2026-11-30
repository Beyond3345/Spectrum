//! The rail's tools (2.8's `placeTool` and `connect`): a joint, a hinge, a support, a load, a
//! label, an angle or axes put at a point, and a member, a dimension or a section cut from one
//! point to another.

use super::{id, kind, list, new_id, node_at, point, text, with, with_parts};
use crate::format::js_round;
use crate::studios::kit::{P, js_atan2, to_precision};
use crate::studios::structures::model::{Model, truthy};
use serde_json::{Value, json};
use std::f64::consts::PI;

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

#[allow(clippy::unnecessary_wraps, reason = "every tool's arm gives an Option")]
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
                    let on = truthy(n.get(tool));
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
