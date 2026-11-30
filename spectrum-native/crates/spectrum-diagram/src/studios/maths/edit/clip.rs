//! Remove, copy and paste (2.8's `removeIds`, `copyIds`, `pasteInto`).

use super::{fresh, ids_of, list, next_name, number, push, text};
use crate::studios::kit::P;
use crate::studios::maths::model::{Item, VectorModel};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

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
