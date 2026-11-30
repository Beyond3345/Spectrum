//! The vector drawing's edits (2.8's `model.ts`): points, the tools used with their picked
//! points, axes, lines from equations, remove, copy and paste. Each changes the drawing's JSON in
//! place and writes new things with their keys in 2.8's order, so 2.8 reads what 3.0 saves.

use super::model::{Item, Places, VectorModel, intercept_of, placed};
use crate::studios::kit::{P, num};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub(crate) fn list<'a>(model: &'a Value, key: &str) -> &'a [Value] {
    model
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub(crate) fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn push(model: &mut Value, key: &str, value: Value) {
    if let Some(list) = model.get_mut(key).and_then(Value::as_array_mut) {
        list.push(value);
    }
}

/// A key set as JavaScript's spread sets it (in place, or added last); `None` takes it away.
pub(crate) fn set(object: &mut Value, key: &str, value: Option<Value>) {
    let Some(map) = object.as_object_mut() else {
        return;
    };
    match value {
        Some(value) => {
            map.insert(key.to_owned(), value);
        }
        None => {
            map.shift_remove(key);
        }
    }
}

/// The point or item with this id, to change.
pub(crate) fn find_mut<'a>(model: &'a mut Value, key: &str, id: &str) -> Option<&'a mut Value> {
    model
        .get_mut(key)?
        .as_array_mut()?
        .iter_mut()
        .find(|v| text(v, "id") == id)
}

fn ids_of(model: &Value) -> HashSet<String> {
    ["panels", "points", "items"]
        .iter()
        .flat_map(|key| list(model, key))
        .map(|v| text(v, "id").to_owned())
        .collect()
}

fn fresh(prefix: &str, taken: &mut HashSet<String>) -> String {
    let mut n = 1u32;
    loop {
        let id = format!("{prefix}{n}");
        if taken.insert(id.clone()) {
            return id;
        }
        n += 1;
    }
}

/// A fresh id, unique in the model.
pub(crate) fn new_id(model: &Value, prefix: &str) -> String {
    fresh(prefix, &mut ids_of(model))
}

/// The next free point name in a panel: A to Z (O last, kept for the origin), then A1, B1…
pub(crate) fn next_name(model: &Value, panel: &str) -> String {
    let taken: HashSet<&str> = list(model, "points")
        .iter()
        .filter(|p| text(p, "panel") == panel)
        .map(|p| text(p, "name"))
        .collect();
    for round in 0u32.. {
        for letter in "ABCDEFGHIJKLMNPQRSTUVWXYZO".chars() {
            let name = if round == 0 {
                letter.to_string()
            } else {
                format!("{letter}{round}")
            };
            if !taken.contains(name.as_str()) {
                return name;
            }
        }
    }
    String::new()
}

/// A label with its text changed: emptied, it stays while it has a side, size or colour, so
/// they're kept for new text.
pub(crate) fn with_text(label: Option<&Value>, new: &str) -> Option<Value> {
    let mut label = label
        .filter(|l| l.is_object())
        .cloned()
        .unwrap_or_else(|| json!({ "text": "" }));
    let more = label
        .as_object()
        .is_some_and(|map| map.keys().any(|key| key != "text"));
    if new.is_empty() && !more {
        return None;
    }
    set(&mut label, "text", Some(json!(new)));
    Some(label)
}

/// Whether a point can take a name: no other point in its panel has it.
pub(crate) fn name_free(model: &Value, point: &str, name: &str) -> bool {
    let panel = list(model, "points")
        .iter()
        .find(|p| text(p, "id") == point)
        .map_or("", |p| text(p, "panel"));
    !list(model, "points")
        .iter()
        .any(|p| text(p, "id") != point && text(p, "panel") == panel && text(p, "name") == name)
}

/// A name typed for a point: letters and digits only.
pub(crate) fn clean_name(typed: &str) -> String {
    typed.chars().filter(char::is_ascii_alphanumeric).collect()
}

/// A new free point at a place in a panel, named (O at the origin), with a dot and its letter
/// unless it's bare (made by a tool).
pub(crate) fn add_point(model: &mut Value, panel: &str, at: P, bare: bool) -> String {
    let id = new_id(model, "v");
    let origin = at.x.abs() < 1e-9
        && at.y.abs() < 1e-9
        && !list(model, "points")
            .iter()
            .any(|p| text(p, "panel") == panel && text(p, "name") == "O");
    let name = if origin {
        "O".to_owned()
    } else {
        next_name(model, panel)
    };
    let mut point = json!({ "id": id, "name": name, "x": at.x, "y": at.y, "panel": panel });
    if !bare {
        // its letter where it's clear, but O below left of the origin, where it's always written
        point["dot"] = json!(true);
        point["label"] = json!({ "text": format!("${name}$") });
        if origin {
            point["label"]["side"] = json!("below left");
        }
    }
    push(model, "points", point);
    id
}

/// The point near a place in a panel, if any.
pub(crate) fn point_near(
    model: &VectorModel,
    panel: &str,
    at: P,
    tolerance: f64,
    places: &Places,
) -> Option<String> {
    let mut best: Option<(&str, f64)> = None;
    for p in model.points.iter().filter(|p| p.panel == panel) {
        let d = places.get(&p.id).map_or(f64::NAN, |place| place.dist(at));
        if d <= tolerance && best.is_none_or(|(_, least)| d < least) {
            best = Some((&p.id, d));
        }
    }
    best.map(|(id, _)| id.to_owned())
}

/// How many points each tool picks before it's done; a polygon goes on until it's closed.
pub(crate) fn picks(tool: &str) -> Option<usize> {
    Some(match tool {
        "point" | "text" | "axes" | "eqline" | "drop" | "dropBoth" => 1,
        "vector" | "segment" | "line" | "highlight" | "right" | "mid" | "ratio" | "sum"
        | "diff" | "ticks" | "circle" | "scale" => 2,
        "foot" | "angle" | "arc" | "place" | "reflect" | "parallel" | "perp" => 3,
        "meet" => 4,
        "polygon" => usize::MAX,
        _ => return None,
    })
}

/// A construction's point, from its picked parents; bare: no dot or letter, a point a line is
/// drawn through.
fn constructed(model: &mut Value, panel: &str, of: Value, bare: bool) -> String {
    let id = new_id(model, "v");
    let name = next_name(model, panel);
    let mut point = json!({ "id": id, "name": name, "x": 0, "y": 0, "of": of, "panel": panel });
    let mut with = model.clone();
    push(&mut with, "points", point.clone());
    // a place kept for when the parents are gone; JSON has no NaN
    let place = VectorModel::read(&with)
        .ok()
        .and_then(|m| m.resolve().get(&id).copied())
        .filter(|p| placed(Some(p)))
        .unwrap_or_default();
    point["x"] = json!(place.x);
    point["y"] = json!(place.y);
    if !bare {
        point["dot"] = json!(true);
        point["label"] = json!({ "text": format!("${name}$") });
    }
    push(model, "points", point);
    id
}

/// A vector's name, as a label writes it without the $: the label of a vector from a to b when
/// there is one, else `\mathbf{a}` for the position vector of A (from O), else `\mathbf{AB}`.
pub(crate) fn vector_name(model: &Value, a: &str, b: &str) -> String {
    let own = list(model, "items").iter().find_map(|i| {
        let label = text(i.get("label")?, "text").trim();
        (text(i, "kind") == "vector" && text(i, "a") == a && text(i, "b") == b && !label.is_empty())
            .then_some(label)
    });
    if let Some(own) = own {
        let inner = own
            .strip_prefix('$')
            .and_then(|rest| rest.strip_suffix('$'))
            .filter(|inner| !inner.contains(['\n', '\r', '\u{2028}', '\u{2029}']));
        return inner.unwrap_or(own).to_owned();
    }
    let name = |id: &str| {
        list(model, "points")
            .iter()
            .find(|p| text(p, "id") == id)
            .map_or("", |p| text(p, "name"))
    };
    if name(a) == "O" {
        format!("\\mathbf{{{}}}", name(b).to_lowercase())
    } else {
        format!("\\mathbf{{{}{}}}", name(a), name(b))
    }
}

/// k times a vector's name: `2\mathbf{v}`, `-\mathbf{v}`, `0.5\mathbf{v}`, as a label.
#[allow(
    clippy::float_cmp,
    reason = "exactly 1 and -1 are written without a number"
)]
pub(crate) fn scaled_name(k: f64, name: &str) -> String {
    let times = if k == 1. {
        String::new()
    } else if k == -1. {
        "-".into()
    } else {
        num(k)
    };
    format!("${times}{name}$")
}

/// ax + by + c = 0 as TeX: `$x+2y-4=0$`.
#[allow(
    clippy::float_cmp,
    reason = "a coefficient of exactly 1 is left unwritten"
)]
pub(crate) fn equation_text(a: f64, b: f64, c: f64) -> String {
    let tex: String = [(a, "x"), (b, "y"), (c, "")]
        .into_iter()
        .filter(|(k, _)| *k != 0. && !k.is_nan())
        .enumerate()
        .map(|(i, (k, v))| {
            let size = if k.abs() == 1. && !v.is_empty() {
                String::new()
            } else {
                num(k.abs())
            };
            let sign = if k < 0. {
                "-"
            } else if i > 0 {
                "+"
            } else {
                ""
            };
            format!("{sign}{size}{v}")
        })
        .collect();
    format!("${}=0$", if tex.is_empty() { "0" } else { &tex })
}

/// An intercept's label: its coordinates, `$(4,0)$`.
pub(crate) fn intercept_text(p: P) -> String {
    format!("$({},{})$", num(p.x), num(p.y))
}

fn number(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.)
}

/// A line from its equation changed: its label, and its intercepts' labels, follow while they're
/// still the ones written for the old equation.
pub(crate) fn set_equation(model: &mut Value, id: &str, key: &str, value: f64) -> bool {
    let Some(line) = list(model, "items")
        .iter()
        .find(|i| text(i, "id") == id && text(i, "kind") == "eqline")
        .cloned()
    else {
        return false;
    };
    let was = (number(&line, "a"), number(&line, "b"), number(&line, "c"));
    let mut next = line.clone();
    set(&mut next, key, Some(json!(value)));
    let now = (number(&next, "a"), number(&next, "b"), number(&next, "c"));
    if line
        .get("label")
        .is_some_and(|l| text(l, "text") == equation_text(was.0, was.1, was.2))
    {
        next["label"]["text"] = json!(equation_text(now.0, now.1, now.2));
    }
    if let Some(points) = model.get_mut("points").and_then(Value::as_array_mut) {
        for p in points {
            let of = &p["of"];
            if text(of, "kind") != "intercept" || text(of, "line") != id || p.get("label").is_none()
            {
                continue;
            }
            let axis = text(of, "axis").to_owned();
            let before = intercept_of(was.0, was.1, was.2, &axis);
            let after = intercept_of(now.0, now.1, now.2, &axis);
            if placed(Some(&before))
                && placed(Some(&after))
                && text(&p["label"], "text") == intercept_text(before)
            {
                p["label"]["text"] = json!(intercept_text(after));
            }
        }
    }
    if let Some(item) = find_mut(model, "items", id) {
        *item = next;
    }
    true
}

/// A line from its equation, x + 2y − 4 = 0 to start, with its intercepts marked by crosses and
/// their coordinates.
pub(crate) fn new_eq_line(model: &mut Value, panel: &str) -> String {
    let id = new_id(model, "i");
    let line = json!({ "id": id, "kind": "eqline", "panel": panel, "a": 1, "b": 2, "c": -4, "label": { "text": equation_text(1., 2., -4.) } });
    push(model, "items", line);
    for axis in ["x", "y"] {
        let made = constructed(
            model,
            panel,
            json!({ "kind": "intercept", "line": id, "axis": axis }),
            true,
        );
        if let Some(p) = find_mut(model, "points", &made) {
            let at = P::of(p);
            p["dot"] = json!(true);
            p["shape"] = json!("cross");
            p["label"] = json!({ "text": intercept_text(at) });
        }
    }
    id
}

/// Whether the anticlockwise turn from the side through a to the side through b, at v, is more
/// than a half turn.
fn reflex(v: P, a: P, b: P) -> bool {
    (a.x - v.x) * (b.y - v.y) - (a.y - v.y) * (b.x - v.x) < 0.
}

/// A tool used with its picked points (ids, all in one panel): the id to select, or `None` when
/// the picks make nothing (the same point twice). A new item leaves its look to the Style, but a
/// vector in a drawing whose Style has no vector thickness (one made before there was one) is
/// very thick, as vectors were then.
#[allow(clippy::too_many_lines, reason = "one arm a tool, as 2.8's applyTool")]
pub(crate) fn apply_tool(
    model: &mut Value,
    tool: &str,
    picked: &[String],
    styled: bool,
) -> Option<String> {
    if picks(tool).is_none_or(|n| n != usize::MAX && picked.len() < n) {
        return None;
    }
    let point = |id: &str| list(model, "points").iter().find(|p| text(p, "id") == id);
    let panel = picked
        .first()
        .and_then(|id| point(id))
        .map(|p| text(p, "panel"))
        .or_else(|| list(model, "panels").first().map(|p| text(p, "id")))?
        .to_owned();
    let pick = |n: usize| picked.get(n).map_or("", String::as_str);
    let (a, b, c) = (pick(0), pick(1), pick(2));
    let id = new_id(model, "i");
    let origin = list(model, "points")
        .iter()
        .find(|p| text(p, "panel") == panel && text(p, "name") == "O")
        .map(|p| text(p, "id").to_owned());
    let thick = |item: &mut Value| {
        if !styled {
            item["width"] = json!("very thick");
        }
    };
    let item = match tool {
        "vector" | "segment" | "line" | "highlight" => {
            if a == b {
                return None;
            }
            let mut item = json!({ "id": id, "kind": tool, "a": a, "b": b });
            if tool == "vector" {
                thick(&mut item);
            }
            if tool == "highlight" {
                item["colour"] = json!("blue!50");
            }
            item
        }
        "drop" => json!({ "id": id, "kind": "drop", "from": a, "axis": "x" }),
        "right" if a != b => json!({ "id": id, "kind": "right", "at": a, "toward": b }),
        "polygon" if picked.len() >= 3 => {
            json!({ "id": id, "kind": "polygon", "points": picked })
        }
        "mid" if a != b => {
            return Some(constructed(
                model,
                &panel,
                json!({ "kind": "mid", "a": a, "b": b }),
                false,
            ));
        }
        "ratio" if a != b => {
            let of = json!({ "kind": "ratio", "a": a, "b": b, "m": 1, "n": 2 });
            return Some(constructed(model, &panel, of, false));
        }
        "foot" | "reflect" if b != c => {
            let of = json!({ "kind": tool, "p": a, "a": b, "b": c });
            return Some(constructed(model, &panel, of, false));
        }
        "sum" | "diff" if a != b => {
            let mut of = json!({ "kind": tool, "u": a, "v": b });
            if let Some(o) = origin.as_deref().filter(|o| *o != a && *o != b) {
                of["o"] = json!(o);
            }
            let made = constructed(model, &panel, of, false);
            // drawn as a vector from the origin
            if let Some(origin) = origin {
                let mut vector =
                    json!({ "id": new_id(model, "i"), "kind": "vector", "a": origin, "b": made });
                thick(&mut vector);
                push(model, "items", vector);
            }
            return Some(made);
        }
        "dropBoth" => {
            // dotted, in the point's colour, as the slides draw them
            let colour = point(a).map(|p| text(p, "colour")).unwrap_or_default();
            let mut item =
                json!({ "id": id, "kind": "drop", "from": a, "axis": "both", "dash": "dotted" });
            if !colour.is_empty() {
                item["colour"] = json!(colour);
            }
            item
        }
        "ticks" if a != b => {
            // on the line already between them, one more tick (back to one after three); else a
            // segment with one
            let on = list(model, "items").iter().position(|i| {
                matches!(text(i, "kind"), "vector" | "segment" | "highlight")
                    && ((text(i, "a") == a && text(i, "b") == b)
                        || (text(i, "a") == b && text(i, "b") == a))
            });
            let Some(on) = on else {
                let item = json!({ "id": id, "kind": "segment", "a": a, "b": b, "ticks": 1 });
                push(model, "items", item);
                return Some(id);
            };
            let item = model.get_mut("items")?.get_mut(on)?;
            let ticks = item.get("ticks").and_then(Value::as_f64).unwrap_or(0.);
            item["ticks"] = json!(ticks % 3. + 1.);
            return Some(text(item, "id").to_owned());
        }
        "circle" if a != b => json!({ "id": id, "kind": "circle", "centre": a, "through": b }),
        "arc" if a != b && a != c && b != c => {
            json!({ "id": id, "kind": "circle", "centre": a, "through": b, "to": c })
        }
        "angle" if a != b && a != c && b != c => {
            let places = VectorModel::read(model).ok()?.resolve();
            let at = |id: &str| places.get(id).copied().unwrap_or_default();
            // the angle less than a half turn: from the side it turns anticlockwise from
            let (from, to) = if reflex(at(a), at(b), at(c)) {
                (c, b)
            } else {
                (b, c)
            };
            json!({ "id": id, "kind": "angle", "at": a, "from": from, "to": to, "label": { "text": "$\\theta$" } })
        }
        "meet" if a != b && c != pick(3) => {
            let of = json!({ "kind": "meet", "a": a, "b": b, "c": c, "d": pick(3) });
            return Some(constructed(model, &panel, of, false));
        }
        "scale" | "place" if a != b => {
            // 2 times AB, drawn from A over it; or AB drawn again from P: P + B − A, as v − u from P
            let (of, from, label) = if tool == "scale" {
                (
                    json!({ "kind": "scale", "a": a, "b": b, "k": 2 }),
                    a,
                    scaled_name(2., &vector_name(model, a, b)),
                )
            } else {
                (
                    json!({ "kind": "diff", "u": a, "v": b, "o": c }),
                    c,
                    format!("${}$", vector_name(model, a, b)),
                )
            };
            let made = constructed(model, &panel, of, true);
            let mut vector =
                json!({ "id": new_id(model, "i"), "kind": "vector", "a": from, "b": made });
            thick(&mut vector);
            vector["label"] = json!({ "text": label });
            push(model, "items", vector);
            return Some(made);
        }
        "parallel" | "perp" if a != b => {
            // a bare point that, with P, makes the line; the line is selected
            let of = if tool == "parallel" {
                json!({ "kind": "diff", "u": a, "v": b, "o": c })
            } else {
                json!({ "kind": "perp", "p": c, "a": a, "b": b })
            };
            let made = constructed(model, &panel, of, true);
            let line = new_id(model, "i");
            push(
                model,
                "items",
                json!({ "id": line, "kind": "line", "a": c, "b": made }),
            );
            return Some(line);
        }
        _ => return None,
    };
    push(model, "items", item);
    Some(id)
}

/// Axes for a panel, reaching a little past its points.
pub(crate) fn new_axes(model: &mut Value, panel: &str) -> Option<String> {
    let read = VectorModel::read(model).ok()?;
    let places = read.resolve();
    let pts: Vec<P> = read
        .points
        .iter()
        .filter(|p| p.panel == panel)
        .filter_map(|p| places.get(&p.id).copied())
        .filter(|p| placed(Some(p)))
        .collect();
    let span = |pick: fn(&P) -> f64| {
        let least = pts.iter().map(pick).fold(-1., f64::min);
        let most = pts.iter().map(pick).fold(3., f64::max);
        json!([least.floor() - 0.5, most.ceil() + 0.5])
    };
    let id = new_id(model, "i");
    let mut axes = json!({ "id": id, "kind": "axes", "panel": panel, "x": span(|p| p.x), "y": span(|p| p.y), "ticks": true });
    if !read
        .points
        .iter()
        .any(|p| p.panel == panel && p.name == "O")
    {
        axes["origin"] = json!(true);
    }
    let items = model.get_mut("items")?.as_array_mut()?;
    items.retain(|i| !(text(i, "kind") == "axes" && text(i, "panel") == panel));
    items.push(axes);
    Some(id)
}

/// The model without those of these points that nothing draws or builds on (left by a pick that
/// was given up).
pub(crate) fn drop_unused(model: &mut Value, ids: &[String]) {
    let Ok(read) = VectorModel::read(model) else {
        return;
    };
    let mut used: HashSet<&str> = read.items.iter().flat_map(Item::points).collect();
    for of in read.points.iter().filter_map(|p| p.of.as_ref()) {
        used.extend(of.parents());
    }
    let stray: Vec<String> = ids
        .iter()
        .filter(|id| !used.contains(id.as_str()))
        .cloned()
        .collect();
    if !stray.is_empty() {
        remove_ids(model, &stray);
    }
}

/// The model without these points, items and panels, and without what's built on them.
pub(crate) fn remove_ids(model: &mut Value, ids: &[String]) -> bool {
    let Ok(read) = VectorModel::read(model) else {
        return false;
    };
    let mut gone: HashSet<&str> = ids.iter().map(String::as_str).collect();
    for p in &read.points {
        if gone.contains(p.panel.as_str()) {
            gone.insert(&p.id);
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for p in &read.points {
            if !gone.contains(p.id.as_str())
                && p.of
                    .as_ref()
                    .is_some_and(|of| of.parents().iter().any(|id| gone.contains(id)))
            {
                gone.insert(&p.id);
                changed = true;
            }
        }
    }
    let keep_item: HashSet<&str> = read
        .items
        .iter()
        .filter(|i| {
            !gone.contains(i.id())
                && !i.own_panel().is_some_and(|panel| gone.contains(panel))
                && !i.points().iter().any(|id| gone.contains(id))
        })
        .map(Item::id)
        .collect();
    let before = js_len(model);
    let mut panels: Vec<Value> = list(model, "panels")
        .iter()
        .filter(|p| !gone.contains(text(p, "id")))
        .cloned()
        .collect();
    if panels.is_empty() {
        panels = vec![json!({ "id": "g1", "shift": 0 })];
    }
    let points: Vec<Value> = list(model, "points")
        .iter()
        .filter(|p| !gone.contains(text(p, "id")))
        .cloned()
        .collect();
    let items: Vec<Value> = list(model, "items")
        .iter()
        .filter(|i| keep_item.contains(text(i, "id")))
        .cloned()
        .collect();
    *model = json!({ "panels": panels, "points": points, "items": items });
    js_len(model) != before
}

fn js_len(model: &Value) -> (usize, usize, usize) {
    (
        list(model, "panels").len(),
        list(model, "points").len(),
        list(model, "items").len(),
    )
}

/// Copies of these points and items, with the points they stand on, for the clipboard.
pub(crate) fn copy_ids(model: &Value, ids: &[String]) -> Option<Value> {
    let read = VectorModel::read(model).ok()?;
    let picked: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut needed: HashSet<&str> = picked.clone();
    for item in read.items.iter().filter(|i| picked.contains(i.id())) {
        needed.extend(item.points());
    }
    // a constructed point brings its parents
    let mut queue: Vec<&str> = needed.iter().copied().collect();
    while let Some(id) = queue.pop() {
        for parent in read
            .point(id)
            .and_then(|p| p.of.as_ref())
            .map(|of| of.parents())
            .unwrap_or_default()
        {
            if needed.insert(parent) {
                queue.push(parent);
            }
        }
    }
    let keep = |key: &str, ids: &HashSet<&str>| -> Vec<Value> {
        list(model, key)
            .iter()
            .filter(|v| ids.contains(text(v, "id")))
            .cloned()
            .collect()
    };
    Some(
        json!({ "panels": [], "points": keep("points", &needed), "items": keep("items", &picked) }),
    )
}

/// Pastes copied points and items into a panel, free points and notes moved by an offset, with
/// fresh ids and names; gives their ids.
pub(crate) fn paste_into(model: &mut Value, clip: &Value, panel: &str, offset: P) -> Vec<String> {
    let mut taken = ids_of(model);
    let mut ids: HashMap<&str, String> = HashMap::new();
    for p in list(clip, "points") {
        ids.insert(text(p, "id"), fresh("v", &mut taken));
    }
    for i in list(clip, "items") {
        ids.insert(text(i, "id"), fresh("i", &mut taken));
    }
    let map = |id: &str| ids.get(id).cloned().unwrap_or_else(|| id.to_owned());
    let remap = |object: &mut Value, keys: &[&str]| {
        for key in keys {
            if let Some(id) = object.get(*key).and_then(Value::as_str) {
                object[*key] = json!(map(id));
            }
        }
    };
    let mut made = Vec::new();
    for p in list(clip, "points") {
        let name = next_name(model, panel);
        let mut point = p.clone();
        let was = text(p, "name");
        point["id"] = json!(map(text(p, "id")));
        point["name"] = json!(name);
        point["panel"] = json!(panel);
        point["x"] = json!(number(p, "x") + offset.x);
        point["y"] = json!(number(p, "y") + offset.y);
        if let Some(of) = point.get_mut("of").filter(|of| of.is_object()) {
            remap(of, &["a", "b", "c", "d", "p", "u", "v", "o", "line"]);
        }
        if point.get("label").is_some_and(Value::is_object)
            && text(&p["label"], "text") == format!("${was}$")
        {
            point["label"]["text"] = json!(format!("${name}$"));
        }
        made.push(map(text(p, "id")));
        push(model, "points", point);
    }
    for i in list(clip, "items") {
        let mut item = i.clone();
        item["id"] = json!(map(text(i, "id")));
        match text(i, "kind") {
            "vector" | "segment" | "line" | "highlight" => remap(&mut item, &["a", "b"]),
            "polygon" => {
                let points: Vec<String> = list(i, "points")
                    .iter()
                    .filter_map(Value::as_str)
                    .map(&map)
                    .collect();
                item["points"] = json!(points);
            }
            "right" => remap(&mut item, &["at", "toward"]),
            "drop" => remap(&mut item, &["from"]),
            "angle" => remap(&mut item, &["at", "from", "to"]),
            "circle" => remap(&mut item, &["centre", "through", "to"]),
            "text" => {
                item["panel"] = json!(panel);
                item["x"] = json!(number(i, "x") + offset.x);
                item["y"] = json!(number(i, "y") + offset.y);
            }
            _ => item["panel"] = json!(panel),
        }
        made.push(map(text(i, "id")));
        push(model, "items", item);
    }
    made
}

/// A new panel to the right of the last, captioned (b), (c)…, the first getting (a) if it had no
/// caption.
pub(crate) fn add_panel(model: &mut Value) -> Option<String> {
    let read = VectorModel::read(model).ok()?;
    let last = read.panels.last()?;
    let frame = read.frame_of(&last.id, &read.resolve());
    let id = new_id(model, "g");
    let letter = u32::try_from(read.panels.len())
        .ok()
        .and_then(|n| char::from_u32(97 + n))?;
    let shift = ((last.shift + frame.max_x + 1.5 - frame.min_x.min(0.)) * 2.).ceil() / 2.;
    let panels = model.get_mut("panels")?.as_array_mut()?;
    if let Some(first) = panels.first_mut()
        && text(first, "caption").is_empty()
    {
        first["caption"] = json!("(a)");
    }
    panels.push(json!({ "id": id, "shift": shift, "caption": format!("({letter})") }));
    Some(id)
}
