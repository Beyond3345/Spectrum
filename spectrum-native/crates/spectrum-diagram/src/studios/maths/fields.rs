//! What is typed into the inspector, kept as 2.8's inspector kept it: a value that is the default
//! is left out of the drawing, one out of range isn't taken, and a label follows its point's name
//! or its line's equation while it's still the one written for it.

#![allow(
    clippy::option_option,
    reason = "None: not a value the field takes; Some(None): the default, which the drawing leaves out"
)]

use super::code::{in_reach, read_style};
use super::edit::{
    clean_name, find_mut, list, name_free, scaled_name, set, set_equation, text, vector_name,
    with_text,
};
use super::group::restyle_ids;
use super::inspect::{circle_radius, number};
use super::model::{FONT_SIZES, SIDES, TIPS, VectorModel, normalised};
use crate::format::Drawing;
use crate::studio::FieldValue;
use crate::studios::kit::{WIDTHS, is_colour};
use serde_json::{Value, json};

/// A colour typed: empty for the default, else one the code can write.
fn colour(value: &FieldValue) -> Option<Option<Value>> {
    let FieldValue::Text(typed) = value else {
        return None;
    };
    let typed = typed.trim();
    if typed.is_empty() {
        Some(None)
    } else {
        is_colour(typed).then(|| Some(json!(typed)))
    }
}

/// A thickness chosen: the default, a TikZ name, or in pt (starting from the width it had).
fn thickness(value: &FieldValue, was: Option<&Value>) -> Option<Option<Value>> {
    let FieldValue::Text(chosen) = value else {
        return None;
    };
    Some(match chosen.as_str() {
        "" => None,
        "pt" => Some(match was {
            Some(Value::Number(n)) => Value::Number(n.clone()),
            Some(Value::String(name)) => json!(match name.as_str() {
                "ultra thin" => 0.1,
                "very thin" => 0.2,
                "semithick" => 0.6,
                "thick" => 0.8,
                "very thick" => 1.2,
                "ultra thick" => 1.6,
                _ => 0.4,
            }),
            _ => json!(1),
        }),
        name if WIDTHS.contains(&name) => Some(json!(name)),
        _ => return None,
    })
}

fn positive(value: &FieldValue, most: f64) -> Option<f64> {
    match value {
        FieldValue::Number(n) if *n > 0. && *n <= most => Some(*n),
        _ => None,
    }
}

fn toggle(value: &FieldValue) -> Option<Option<Value>> {
    match value {
        FieldValue::On(true) => Some(Some(json!(true))),
        FieldValue::On(false) => Some(None),
        _ => None,
    }
}

fn one_of(value: &FieldValue, allowed: &[&str]) -> Option<String> {
    match value {
        FieldValue::Text(chosen) if allowed.contains(&chosen.as_str()) => Some(chosen.clone()),
        _ => None,
    }
}

/// A key of the thing's own, or of its label, set or taken away.
enum Change {
    Own(&'static str, Option<Value>),
    Label(&'static str, Option<Value>),
    /// The whole label, or none.
    WholeLabel(Option<Value>),
}

/// The fields every kind shares: a line's look, a label and its look.
#[allow(clippy::too_many_lines, reason = "one arm a field")]
fn shared(thing: &Value, field: &str, value: &FieldValue, style_tip: f64) -> Option<Vec<Change>> {
    use Change::{Label, Own, WholeLabel};
    let kind = text(thing, "kind");
    let label = thing.get("label").filter(|l| l.is_object());
    let note = kind == "text";
    Some(match field {
        "colour" => vec![Own("colour", colour(value)?)],
        "fill" => vec![Own("fill", colour(value)?)],
        "gridColour" => vec![Own("gridColour", colour(value)?)],
        "width" => vec![Own("width", thickness(value, thing.get("width"))?)],
        "gridWidth" => vec![Own("gridWidth", thickness(value, thing.get("gridWidth"))?)],
        "widthPt" => vec![Own("width", Some(json!(positive(value, 20.)?)))],
        "gridWidthPt" => vec![Own("gridWidth", Some(json!(positive(value, 20.)?)))],
        "dash" => {
            let FieldValue::Text(chosen) = value else {
                return None;
            };
            let usual = if kind == "drop" { "dashed" } else { "solid" };
            let dash = match chosen.as_str() {
                "custom" => Some(json!([3, 2])),
                name if name == usual => None,
                "solid" | "dashed" | "dotted" | "dash dot" => Some(json!(chosen)),
                _ => return None,
            };
            vec![Own("dash", dash), Own("dashed", None)]
        }
        "dashOn" | "dashOff" => {
            let length = in_reach(positive(value, f64::INFINITY)?, true);
            let mut dash = thing.get("dash").filter(|d| d.is_array())?.clone();
            dash[usize::from(field == "dashOff")] = json!(length);
            vec![Own("dash", Some(dash))]
        }
        "opacity" | "fillOpacity" => {
            let FieldValue::Number(o) = value else {
                return None;
            };
            if !(0. ..=1.).contains(o) {
                return None;
            }
            #[allow(clippy::float_cmp, reason = "exactly solid is left out")]
            let kept = (*o != 1.).then(|| json!(o));
            vec![Own(
                if field == "opacity" {
                    "opacity"
                } else {
                    "fillOpacity"
                },
                kept,
            )]
        }
        "end" => {
            let tip = one_of(value, &[&[""][..], &TIPS[..]].concat())?;
            let vector = kind == "vector";
            let kept = !(tip.is_empty() || (!vector && tip == "none"));
            vec![Own("end", kept.then(|| json!(tip)))]
        }
        "start" => {
            let tip = one_of(value, &TIPS)?;
            vec![Own("start", (tip != "none").then(|| json!(tip)))]
        }
        "double" if kind == "angle" => vec![Own("double", toggle(value)?)],
        "double" => {
            // both ends alike: the end's tip at the start too
            let end = Some(text(thing, "end")).filter(|e| !e.is_empty() && *e != "none");
            let start = toggle(value)?.map(|_| json!(end.unwrap_or("stealth")));
            vec![Own("start", start)]
        }
        "middle" => vec![Own("middle", toggle(value)?)],
        "arrow" => vec![Own("arrow", toggle(value)?)],
        "flip" => vec![Own("flip", toggle(value)?)],
        "tipSize" => {
            let size = positive(value, 5.)?;
            #[allow(clippy::float_cmp, reason = "exactly the Style's is left out")]
            let kept = (size != style_tip).then(|| json!(size));
            vec![Own("tipSize", kept)]
        }
        "ticks" if kind != "axes" => {
            let n = one_of(value, &["0", "1", "2", "3"])?;
            vec![Own(
                "ticks",
                n.parse::<u8>().ok().filter(|n| *n > 0).map(|n| json!(n)),
            )]
        }
        "kind" => vec![Own(
            "kind",
            Some(json!(one_of(
                value,
                &["vector", "segment", "line", "highlight"]
            )?)),
        )],
        "axis" => vec![Own(
            "axis",
            Some(json!(one_of(value, &["x", "y", "both"])?)),
        )],
        "text" if note => {
            let FieldValue::Text(typed) = value else {
                return None;
            };
            vec![Own("text", Some(json!(typed)))]
        }
        "label" => {
            let FieldValue::Text(typed) = value else {
                return None;
            };
            vec![WholeLabel(with_text(label, typed))]
        }
        "side" => {
            label?;
            // a line's label can also sit beside it; a point's can't
            let beside: &[&str] = if thing.get("a").is_some() {
                &["", "beside"]
            } else {
                &[""]
            };
            let side = one_of(value, &[beside, &SIDES[..]].concat())?;
            vec![Label("side", (!side.is_empty()).then(|| json!(side)))]
        }
        "dist" => {
            label?;
            let FieldValue::Number(d) = value else {
                return None;
            };
            let d = in_reach(*d, true);
            vec![Label("dist", (d != 0.).then(|| json!(d)))]
        }
        "pos" => {
            label?;
            let FieldValue::Number(pos) = value else {
                return None;
            };
            if !(0. ..=1.).contains(pos) {
                return None;
            }
            #[allow(clippy::float_cmp, reason = "exactly halfway is left out")]
            let kept = (*pos != 0.5).then(|| json!(pos));
            vec![Label("pos", kept)]
        }
        "size" => {
            let size = one_of(value, &FONT_SIZES)?;
            let kept = (size != "normalsize").then(|| json!(size));
            if note {
                vec![Own("size", kept)]
            } else {
                label?;
                vec![Label("size", kept)]
            }
        }
        "textColour" if note => vec![Own("colour", colour(value)?)],
        "textColour" => {
            label?;
            vec![Label("colour", colour(value)?)]
        }
        _ => return None,
    })
}

fn apply(thing: &mut Value, changes: Vec<Change>) {
    for change in changes {
        match change {
            Change::Own(key, value) => set(thing, key, value),
            Change::WholeLabel(label) => set(thing, "label", label),
            Change::Label(key, value) => {
                if let Some(label) = thing.get_mut("label") {
                    set(label, key, value);
                }
            }
        }
    }
}

/// A point's own fields: its name, dot, place and construction.
fn point_field(
    model: &mut Value,
    id: &str,
    field: &str,
    value: &FieldValue,
    point_size: f64,
) -> bool {
    let Some(point) = list(model, "points")
        .iter()
        .find(|p| text(p, "id") == id)
        .cloned()
    else {
        return false;
    };
    let of_kind = text(&point["of"], "kind").to_owned();
    let mut next = point.clone();
    match (field, value) {
        ("name", FieldValue::Text(typed)) => {
            let typed = clean_name(typed);
            if typed.is_empty() || !name_free(model, id, &typed) {
                return false;
            }
            // a label that was the name follows it
            if text(&point["label"], "text") == format!("${}$", text(&point, "name")) {
                next["label"]["text"] = json!(format!("${typed}$"));
            }
            next["name"] = json!(typed);
        }
        ("dot", _) => match toggle(value) {
            Some(dot) => set(&mut next, "dot", dot),
            None => return false,
        },
        ("shape", _) => match one_of(value, &["filled", "open", "cross"]) {
            Some(shape) => set(
                &mut next,
                "shape",
                (shape != "filled").then(|| json!(shape)),
            ),
            None => return false,
        },
        ("pointSize", _) => match positive(value, 20.) {
            #[allow(clippy::float_cmp, reason = "exactly the Style's is left out")]
            Some(size) => set(&mut next, "size", (size != point_size).then(|| json!(size))),
            None => return false,
        },
        ("x" | "y", FieldValue::Number(n)) if of_kind.is_empty() => {
            set(&mut next, field, Some(json!(in_reach(*n, false))));
        }
        ("m" | "n", _) if of_kind == "ratio" => match positive(value, f64::INFINITY) {
            Some(part) => next["of"][field] = json!(part),
            None => return false,
        },
        ("marks", _) if of_kind == "ratio" => {
            match one_of(value, &[&["none"][..], &SIDES[..]].concat()) {
                Some(marks) => set(
                    &mut next["of"],
                    "marks",
                    (marks != "none").then(|| json!(marks)),
                ),
                None => return false,
            }
        }
        ("k", FieldValue::Number(k)) if of_kind == "scale" => {
            // the vector drawn to it keeps its label in step while it's the one written for k
            let (a, b) = (text(&point["of"], "a"), text(&point["of"], "b"));
            let name = vector_name(model, a, b);
            let auto = scaled_name(number(&point["of"], "k").unwrap_or(2.), &name);
            let now = scaled_name(*k, &name);
            if let Some(items) = model.get_mut("items").and_then(Value::as_array_mut) {
                for item in items.iter_mut().filter(|i| {
                    i.get("a").is_some() && text(i, "b") == id && text(&i["label"], "text") == auto
                }) {
                    item["label"]["text"] = json!(now);
                }
            }
            next["of"]["k"] = json!(k);
        }
        _ => return false,
    }
    match find_mut(model, "points", id) {
        Some(p) => {
            *p = next;
            true
        }
        None => false,
    }
}

/// An item's own fields, the ones no other kind has.
fn item_field(model: &mut Value, id: &str, field: &str, value: &FieldValue) -> bool {
    let Some(item) = list(model, "items")
        .iter()
        .find(|i| text(i, "id") == id)
        .cloned()
    else {
        return false;
    };
    let mut next = item.clone();
    match (text(&item, "kind"), field, value) {
        ("eqline", "a" | "b" | "c", FieldValue::Number(n)) => {
            return set_equation(model, id, field, *n);
        }
        ("circle", "radius", _) => {
            let Some((radius, read)) = positive(value, f64::INFINITY)
                .map(|r| in_reach(r, false))
                .zip(VectorModel::read(model).ok())
            else {
                return false;
            };
            if circle_radius(&read, &item).is_none() {
                return false;
            }
            let places = read.resolve();
            let through = text(&item, "through").to_owned();
            let (Some(c), Some(p)) = (places.get(text(&item, "centre")), places.get(&through))
            else {
                return false;
            };
            let r = c.dist(*p);
            let Some(point) = find_mut(model, "points", &through) else {
                return false;
            };
            set(point, "x", Some(json!(c.x + (p.x - c.x) * radius / r)));
            set(point, "y", Some(json!(c.y + (p.y - c.y) * radius / r)));
            return true;
        }
        ("angle", "radius", _) => match positive(value, 10.) {
            #[allow(clippy::float_cmp, reason = "exactly the usual radius is left out")]
            Some(radius) => set(&mut next, "radius", (radius != 0.6).then(|| json!(radius))),
            None => return false,
        },
        ("axes", "x0" | "x1" | "y0" | "y1", FieldValue::Number(n)) => {
            let (axis, end) = (&field[..1], usize::from(field.ends_with('1')));
            let v = in_reach(*n, false);
            let other = next[axis]
                .get(1 - end)
                .and_then(Value::as_f64)
                .unwrap_or(0.);
            // from stays under to
            if (end == 0 && v >= other) || (end == 1 && v <= other) {
                return false;
            }
            next[axis][end] = json!(v);
        }
        ("axes", "xName" | "yName", FieldValue::Text(typed)) => {
            let name = |at: usize, usual: &str| {
                item["names"]
                    .get(at)
                    .and_then(Value::as_str)
                    .unwrap_or(usual)
                    .to_owned()
            };
            let (mut x, mut y) = (name(0, "$x$"), name(1, "$y$"));
            if field == "xName" {
                x.clone_from(typed);
            } else {
                y.clone_from(typed);
            }
            set(&mut next, "names", Some(json!([x, y])));
        }
        ("axes", "ticks" | "origin" | "grid", _) => match toggle(value) {
            Some(on) => set(&mut next, field, on),
            None => return false,
        },
        ("axes", "step" | "tick", _) => {
            let Some(v) = positive(value, f64::INFINITY).map(|v| in_reach(v, false)) else {
                return false;
            };
            let usual = if field == "step" { 1. } else { 0.08 };
            #[allow(clippy::float_cmp, reason = "exactly the usual is left out")]
            set(&mut next, field, (v != usual).then(|| json!(v)));
        }
        ("axes", "numbers", _) => match one_of(value, &FONT_SIZES) {
            Some(size) => set(&mut next, "numbers", (size != "small").then(|| json!(size))),
            None => return false,
        },
        ("axes", "tip", _) => match one_of(value, &[&[""][..], &TIPS[..]].concat()) {
            Some(tip) => set(&mut next, "tip", (!tip.is_empty()).then(|| json!(tip))),
            None => return false,
        },
        _ => return false,
    }
    match find_mut(model, "items", id) {
        Some(i) => {
            *i = next;
            true
        }
        None => false,
    }
}

fn panel_field(model: &mut Value, id: &str, field: &str, value: &FieldValue) -> bool {
    let first = list(model, "panels")
        .first()
        .is_some_and(|p| text(p, "id") == id);
    let Some(panel) = find_mut(model, "panels", id) else {
        return false;
    };
    match (field, value) {
        ("caption", FieldValue::Text(typed)) => {
            set(panel, "caption", (!typed.is_empty()).then(|| json!(typed)));
        }
        ("shift", FieldValue::Number(shift)) if !first => {
            set(panel, "shift", Some(json!(in_reach(*shift, false))));
        }
        _ => return false,
    }
    true
}

pub(super) fn set_field(
    drawing: &mut Drawing,
    selection: &[String],
    field: &str,
    value: &FieldValue,
) -> bool {
    let mut model = normalised(drawing.model());
    let style = read_style(drawing.style());
    let done = match selection {
        [id] => {
            let key = ["points", "items"]
                .into_iter()
                .find(|key| list(&model, key).iter().any(|v| text(v, "id") == id));
            match key {
                None => panel_field(&mut model, id, field, value),
                Some(key) => {
                    let own = if key == "points" {
                        point_field(&mut model, id, field, value, style.point_size)
                    } else {
                        item_field(&mut model, id, field, value)
                    };
                    own || find_mut(&mut model, key, id).is_some_and(|thing| {
                        shared(thing, field, value, style.tip_size)
                            .map(|changes| apply(thing, changes))
                            .is_some()
                    })
                }
            }
        }
        [] => false,
        // each selected thing that takes it; "As in Style" gives each its default again
        many => match field {
            "colour" => colour(value).map(|c| restyle_ids(&mut model, many, "colour", c.as_ref())),
            "width" => {
                thickness(value, None).map(|w| restyle_ids(&mut model, many, "width", w.as_ref()))
            }
            "widthPt" => positive(value, 20.)
                .map(|w| restyle_ids(&mut model, many, "width", Some(&json!(w)))),
            _ => None,
        }
        .is_some(),
    };
    if done {
        drawing.set_model(model);
    }
    done
}
