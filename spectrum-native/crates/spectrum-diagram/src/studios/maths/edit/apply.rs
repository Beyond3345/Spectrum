//! A tool used with its picked points (2.8's `applyTool`).

use super::{constructed, list, new_id, picks, push, scaled_name, text, vector_name};
use crate::studios::kit::P;
use crate::studios::maths::model::VectorModel;
use serde_json::{Value, json};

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
                &json!({ "kind": "mid", "a": a, "b": b }),
                false,
            ));
        }
        "ratio" if a != b => {
            let of = json!({ "kind": "ratio", "a": a, "b": b, "m": 1, "n": 2 });
            return Some(constructed(model, &panel, &of, false));
        }
        "foot" | "reflect" if b != c => {
            let of = json!({ "kind": tool, "p": a, "a": b, "b": c });
            return Some(constructed(model, &panel, &of, false));
        }
        "sum" | "diff" if a != b => {
            let mut of = json!({ "kind": tool, "u": a, "v": b });
            if let Some(o) = origin.as_deref().filter(|o| *o != a && *o != b) {
                of["o"] = json!(o);
            }
            let made = constructed(model, &panel, &of, false);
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
            return Some(constructed(model, &panel, &of, false));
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
            let made = constructed(model, &panel, &of, true);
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
            let made = constructed(model, &panel, &of, true);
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
