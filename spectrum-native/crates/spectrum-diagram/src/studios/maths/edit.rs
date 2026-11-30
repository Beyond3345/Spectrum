//! The vector drawing's edits (2.8's `model.ts`): points, the tools used with their picked
//! points, axes, lines from equations, remove, copy and paste. Each changes the drawing's JSON in
//! place and writes new things with their keys in 2.8's order, so 2.8 reads what 3.0 saves.

use super::model::{Places, VectorModel, intercept_of, placed};
use crate::studios::kit::{P, num};
use serde_json::{Value, json};
use std::collections::HashSet;

mod apply;
mod clip;

pub(crate) use apply::apply_tool;
pub(crate) use clip::{copy_ids, drop_unused, paste_into, remove_ids};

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
fn constructed(model: &mut Value, panel: &str, of: &Value, bare: bool) -> String {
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
    clippy::format_collect,
    reason = "a coefficient of exactly 1 is left unwritten; three short terms"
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
            &json!({ "kind": "intercept", "line": id, "axis": axis }),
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
