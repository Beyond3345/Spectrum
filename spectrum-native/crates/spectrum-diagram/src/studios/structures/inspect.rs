//! What's selected, in the inspector (2.8's structures inspector): a joint's letter and place, a
//! member's kind, stiffness and bend, a support's type, a load's value and where it acts, and for
//! any selection its colour and thickness and a turn by any angle. A value that is the default is
//! left out of the drawing, as 2.8 left it.

use super::draw::read_style;
use super::edit::{find, list, restyle_ids, set_part, takes, text, turn};
use super::model::Model;
use crate::format::Drawing;
use crate::i18n::{tf, words};
use crate::studio::{Field, FieldKind, FieldValue, Inspector};
use crate::studios::kit::{WIDTHS, is_colour};
use serde_json::{Value, json};
use spectrum_ui::i18n::diagram::structures::Key as K;

/// A row, its label and choices in the UI's language.
fn field(id: &str, label: impl Into<String>, kind: FieldKind, value: FieldValue) -> Field {
    let label = label.into();
    let kind = match kind {
        FieldKind::Choice(options) => FieldKind::Choice(
            options
                .into_iter()
                .map(|(value, label)| (value, words::<K>(&label).to_owned()))
                .collect(),
        ),
        kind => kind,
    };
    Field {
        id: id.to_owned(),
        label: words::<K>(&label).to_owned(),
        kind,
        value,
        fold: None,
    }
}

fn number(id: &str, label: impl Into<String>, value: f64) -> Field {
    field(id, label, FieldKind::Number, FieldValue::Number(value))
}

fn toggle(id: &str, label: &str, on: bool) -> Field {
    field(id, label, FieldKind::Toggle, FieldValue::On(on))
}

fn typed(id: &str, label: &str, value: &str) -> Field {
    field(
        id,
        label,
        FieldKind::Text,
        FieldValue::Text(value.to_owned()),
    )
}

fn choice(id: &str, label: &str, options: &[(&str, &str)], value: &str) -> Field {
    let options = options
        .iter()
        .map(|(value, label)| ((*value).to_owned(), (*label).to_owned()))
        .collect();
    field(
        id,
        label,
        FieldKind::Choice(options),
        FieldValue::Text(value.to_owned()),
    )
}

fn folded(mut field: Field, fold: &'static str) -> Field {
    field.fold = Some(words::<K>(fold));
    field
}

fn num(part: &Value, key: &str) -> f64 {
    part.get(key).and_then(Value::as_f64).unwrap_or(0.)
}

fn on(part: &Value, key: &str) -> bool {
    super::model::truthy(part.get(key))
}

const SUPPORTS: [(&str, &str); 6] = [
    ("pin", "Pin"),
    ("roller", "Roller"),
    ("fixed", "Fixed"),
    ("guided", "Guided"),
    ("spring", "Spring"),
    ("rotspring", "Turning spring"),
];

/// A thickness as the Choice has it: the default, a TikZ name, or "pt" for one in points.
fn thickness_fields(part: &Value, out: &mut Vec<Field>) {
    let mut options = vec![("", "Normal")];
    options.extend(WIDTHS.iter().map(|w| (*w, *w)));
    options.push(("pt", "In pt…"));
    let chosen = match part.get("width") {
        Some(Value::String(name)) => name.as_str(),
        Some(Value::Number(_)) => "pt",
        _ => "",
    };
    out.push(folded(
        choice("width", "Thickness", &options, chosen),
        "Colour and thickness",
    ));
    if chosen == "pt" {
        out.push(folded(
            number("width-pt", "Thickness (pt)", num(part, "width")),
            "Colour and thickness",
        ));
    }
}

fn look_fields(part: &Value, out: &mut Vec<Field>) {
    if takes(part, "colour") {
        out.push(folded(
            typed("colour", "Colour", text(part, "colour")),
            "Colour and thickness",
        ));
    }
    if takes(part, "width") {
        thickness_fields(part, out);
    }
}

/// Where along its member a load acts, when it's on one.
fn place_fields(part: &Value, length: &str, out: &mut Vec<Field>) {
    let on = &part["on"];
    if on.get("node").is_none() {
        out.push(number(
            "at",
            tf(K::PositionX, &[("unit", &length)]),
            num(on, "at"),
        ));
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "a list of rows for each kind of part"
)]
fn part_fields(drawing: &Drawing, part: &Value) -> (String, Vec<Field>) {
    let units = read_style(drawing.style()).units;
    let (force, length) = (units.force, units.length);
    let mut out = Vec::new();
    let title = match text(part, "kind") {
        "member" => {
            let bar = on(part, "bar");
            out.push(toggle("bar", "Truss bar", bar));
            if !bar {
                let release = |end: usize| {
                    part.get("release")
                        .and_then(|r| r.get(end))
                        .is_some_and(|v| super::model::truthy(Some(v)))
                };
                out.push(toggle("release0", "Start released", release(0)));
                out.push(toggle("release1", "End released", release(1)));
                out.push(number(
                    "EI",
                    tf(K::EIOf, &[("unit", &format!("{force}\u{a0}{length}²"))]),
                    part.get("EI").and_then(Value::as_f64).unwrap_or(1.),
                ));
            }
            out.push(number(
                "EA",
                "EA (relative)",
                part.get("EA").and_then(Value::as_f64).unwrap_or(1.),
            ));
            if !bar {
                let bend = part.get("bend").filter(|b| b.is_object());
                let shape = match bend {
                    None => "",
                    Some(bend) if text(bend, "shape") == "sbend" => "sbend",
                    Some(_) => "parabola",
                };
                out.push(folded(
                    choice(
                        "bend",
                        "Drawn",
                        &[
                            ("", "Straight"),
                            ("parabola", "Parabola"),
                            ("sbend", "S-bend"),
                        ],
                        shape,
                    ),
                    "Bend",
                ));
                if let Some(bend) = bend {
                    out.push(folded(
                        number("sag", tf(K::Sag, &[("unit", &length)]), num(bend, "sag")),
                        "Bend",
                    ));
                    out.push(folded(
                        toggle("ghost", "Show its axis", on(bend, "ghost")),
                        "Bend",
                    ));
                    out.push(folded(
                        typed(
                            "sag-label",
                            "Sag’s label",
                            bend.get("label")
                                .and_then(Value::as_str)
                                .unwrap_or("$\\delta$"),
                        ),
                        "Bend",
                    ));
                }
            }
            if bar { "Truss bar" } else { "Beam" }
        }
        "support" => {
            let kind = text(part, "type");
            out.push(choice("type", "Type", &SUPPORTS, kind));
            out.push(number("angle", "Turned (°)", num(part, "angle")));
            if matches!(kind, "spring" | "rotspring") {
                let unit = if kind == "spring" {
                    format!("{force}/{length}")
                } else {
                    format!("{force} {length}/rad")
                };
                out.push(number(
                    "k",
                    tf(K::Stiffness, &[("unit", &unit)]),
                    part.get("k").and_then(Value::as_f64).unwrap_or(1.),
                ));
            }
            if !matches!(kind, "spring") {
                out.push(number(
                    "settle",
                    tf(K::Settlement, &[("unit", &length)]),
                    num(part, "settle"),
                ));
            }
            "Support"
        }
        "force" => {
            out.push(number(
                "value",
                tf(K::ValueIn, &[("unit", &force)]),
                num(part, "value"),
            ));
            place_fields(part, length, &mut out);
            if part["on"].get("node").is_none() {
                out.push(toggle("perp", "Square to member", on(part, "perp")));
            }
            if !on(part, "perp") {
                out.push(number("angle", "Pushes towards (°)", num(part, "angle")));
            }
            out.push(typed("label", "Label", text(part, "label")));
            "Point load"
        }
        "moment" => {
            out.push(number(
                "value",
                tf(K::ValueIn, &[("unit", &format!("{force} {length}"))]),
                num(part, "value"),
            ));
            place_fields(part, length, &mut out);
            out.push(toggle("cw", "Clockwise", on(part, "cw")));
            out.push(typed("label", "Label", text(part, "label")));
            "Moment"
        }
        "dist" => {
            let unit = format!("{force}/{length}");
            out.push(number(
                "w1",
                tf(K::WStart, &[("unit", &unit)]),
                num(part, "w1"),
            ));
            out.push(number(
                "w2",
                tf(K::WEnd, &[("unit", &unit)]),
                num(part, "w2"),
            ));
            out.push(number(
                "from",
                tf(K::FromX, &[("unit", &length)]),
                num(part, "from"),
            ));
            out.push(number(
                "to",
                tf(K::ToX, &[("unit", &length)]),
                num(part, "to"),
            ));
            out.push(toggle("perp", "Square to member", on(part, "perp")));
            if !on(part, "perp") {
                out.push(number("angle", "Pushes towards (°)", num(part, "angle")));
            }
            out.push(toggle(
                "projected",
                "Per plan length",
                on(part, "projected"),
            ));
            out.push(typed("label", "Label", text(part, "label")));
            "Distributed load"
        }
        "dim" => {
            out.push(choice(
                "dir",
                "Measures",
                &[("h", "Across"), ("v", "Up"), ("aligned", "Along")],
                text(part, "dir"),
            ));
            out.push(number(
                "offset",
                tf(K::Offset, &[("unit", &length)]),
                num(part, "offset"),
            ));
            out.push(typed("label", "Label", text(part, "label")));
            "Dimension"
        }
        "label" => {
            out.push(typed("text", "Text", text(part, "text")));
            "Label"
        }
        "angle" => {
            out.push(number("from", "From (°)", num(part, "from")));
            out.push(number("to", "To (°)", num(part, "to")));
            out.push(typed("label", "Label", text(part, "label")));
            "Angle"
        }
        "axes" => "Axes",
        "cut" => {
            out.push(toggle("flip", "Keep other side", on(part, "flip")));
            "Section cut"
        }
        _ => {
            // a joint
            out.push(typed("name", "Letter", text(part, "name")));
            out.push(number(
                "x",
                tf(K::JointX, &[("unit", &length)]),
                num(part, "x"),
            ));
            out.push(number(
                "y",
                tf(K::JointY, &[("unit", &length)]),
                num(part, "y"),
            ));
            out.push(toggle("hinge", "Internal hinge", on(part, "hinge")));
            out.push(toggle("shear", "Shear release", on(part, "shear")));
            "Joint"
        }
    };
    look_fields(part, &mut out);
    (words::<K>(title).to_owned(), out)
}

pub(super) fn inspector(drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
    let model = drawing.model();
    let picked: Vec<&Value> = selection.iter().filter_map(|id| find(model, id)).collect();
    let (title, mut fields) = match picked.as_slice() {
        [] => return None,
        [one] => part_fields(drawing, one),
        many => {
            // the first part's colour and thickness stand for all
            let mut fields = Vec::new();
            if let Some(first) = many.iter().find(|p| takes(p, "colour")) {
                look_fields(first, &mut fields);
            }
            (tf(K::Parts, &[("n", &many.len())]), fields)
        }
    };
    fields.push(number("turn", "Turn by (°)", 0.));
    Some(Inspector { title, fields })
}

/// A whole number as JSON keeps one.
fn js(n: f64) -> Value {
    #[allow(clippy::cast_possible_truncation, reason = "whole and far inside i64")]
    if n.fract() == 0. && n.abs() < 9e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

/// A key's new value for a field of one part; `Err`: not a value the field takes.
#[allow(clippy::too_many_lines, reason = "a case for each field")]
fn part_sets(
    drawing: &Drawing,
    part: &Value,
    field: &str,
    value: &FieldValue,
) -> Option<Vec<(&'static str, Option<Value>)>> {
    let kind = text(part, "kind");
    let model = Model::read(drawing.model());
    let length_of = |member: &str| {
        model
            .member(member)
            .map_or(f64::INFINITY, |m| model.frame_of(m).length)
    };
    let finite = |n: &f64| n.is_finite();
    Some(match (field, value) {
        ("name", FieldValue::Text(name)) if kind.is_empty() => {
            let name = name.trim();
            vec![("name", (!name.is_empty()).then(|| json!(name)))]
        }
        ("x" | "y", FieldValue::Number(n)) if kind.is_empty() && n.is_finite() => {
            vec![(if field == "x" { "x" } else { "y" }, Some(js(*n)))]
        }
        ("hinge" | "shear" | "bar" | "perp" | "cw" | "projected" | "flip", FieldValue::On(on)) => {
            let key = match field {
                "hinge" => "hinge",
                "shear" => "shear",
                "bar" => "bar",
                "perp" => "perp",
                "cw" => "cw",
                "projected" => "projected",
                _ => "flip",
            };
            vec![(key, on.then(|| json!(true)))]
        }
        ("release0" | "release1", FieldValue::On(on)) => {
            let read = |end: usize| {
                part.get("release")
                    .and_then(|r| r.get(end))
                    .is_some_and(|v| super::model::truthy(Some(v)))
            };
            let mut release = [read(0), read(1)];
            release[usize::from(field == "release1")] = *on;
            vec![(
                "release",
                (release[0] || release[1]).then(|| json!(release)),
            )]
        }
        ("EI" | "EA", FieldValue::Number(n)) if *n > 0. && n.is_finite() => {
            // an EI of 1 is entered as any other: without one, deflections are in 1/EI
            #[allow(clippy::float_cmp, reason = "exactly 1 is the default, left out")]
            let kept = (field == "EI" || *n != 1.).then(|| js(*n));
            vec![(if field == "EI" { "EI" } else { "EA" }, kept)]
        }
        ("bend", FieldValue::Text(shape)) => {
            let bend = match shape.as_str() {
                "" => None,
                "parabola" | "sbend" => {
                    // a member bent for the first time sags a tenth of its span
                    let span = model
                        .member(text(part, "id"))
                        .map_or(1., |m| model.frame_of(m).length);
                    let mut bend = part
                        .get("bend")
                        .filter(|b| b.is_object())
                        .cloned()
                        .unwrap_or_else(
                            || json!({ "sag": -crate::studios::kit::to_precision(span / 10., 2) }),
                        );
                    if let Some(map) = bend.as_object_mut() {
                        if shape == "sbend" {
                            map.insert("shape".into(), json!("sbend"));
                        } else {
                            map.shift_remove("shape");
                        }
                    }
                    Some(bend)
                }
                _ => return None,
            };
            vec![("bend", bend)]
        }
        ("sag" | "ghost" | "sag-label", _) => {
            let mut bend = part.get("bend").filter(|b| b.is_object())?.clone();
            let map = bend.as_object_mut()?;
            match (field, value) {
                ("sag", FieldValue::Number(n)) if n.is_finite() && *n != 0. => {
                    map.insert("sag".into(), js(*n));
                }
                ("ghost", FieldValue::On(true)) => {
                    map.insert("ghost".into(), json!(true));
                }
                ("ghost", FieldValue::On(false)) => {
                    map.shift_remove("ghost");
                }
                ("sag-label", FieldValue::Text(label)) if label == "$\\delta$" => {
                    map.shift_remove("label");
                }
                ("sag-label", FieldValue::Text(label)) => {
                    map.insert("label".into(), json!(label));
                }
                _ => return None,
            }
            vec![("bend", Some(bend))]
        }
        ("type", FieldValue::Text(kind)) if SUPPORTS.iter().any(|(k, _)| k == kind) => {
            vec![("type", Some(json!(kind)))]
        }
        ("angle", FieldValue::Number(n)) if n.is_finite() => {
            // a support's turn of 0 is left out; a load's direction is always kept
            vec![("angle", (kind != "support" || *n != 0.).then(|| js(*n)))]
        }
        ("k", FieldValue::Number(n)) if *n > 0. && n.is_finite() => vec![("k", Some(js(*n)))],
        ("settle", FieldValue::Number(n)) if n.is_finite() => {
            vec![("settle", (*n != 0.).then(|| js(*n)))]
        }
        ("value" | "w1" | "w2" | "offset", FieldValue::Number(n)) if n.is_finite() => {
            let key = match field {
                "value" => "value",
                "w1" => "w1",
                "w2" => "w2",
                _ => "offset",
            };
            vec![(key, Some(js(*n)))]
        }
        ("at", FieldValue::Number(n)) => {
            let member = text(&part["on"], "member");
            let at = Some(*n).filter(|n| *n >= 0. && *n <= length_of(member) + 1e-9)?;
            vec![("on", Some(json!({ "member": member, "at": js(at) })))]
        }
        ("from" | "to", FieldValue::Number(n)) if kind == "dist" => {
            let at =
                Some(*n).filter(|n| *n >= 0. && *n <= length_of(text(part, "member")) + 1e-9)?;
            vec![(if field == "from" { "from" } else { "to" }, Some(js(at)))]
        }
        ("from" | "to", FieldValue::Number(n)) if finite(n) => {
            vec![(if field == "from" { "from" } else { "to" }, Some(js(*n)))]
        }
        ("dir", FieldValue::Text(dir)) if matches!(dir.as_str(), "h" | "v" | "aligned") => {
            vec![("dir", Some(json!(dir)))]
        }
        ("label", FieldValue::Text(label)) => {
            vec![("label", (!label.is_empty()).then(|| json!(label)))]
        }
        ("text", FieldValue::Text(label)) => vec![("text", Some(json!(label)))],
        _ => return None,
    })
}

/// A colour or a thickness for everything selected; `None`: not one of those fields, or not a
/// value it takes.
fn look_value(
    model: &Value,
    selection: &[String],
    field: &str,
    value: &FieldValue,
) -> Option<(&'static str, Option<Value>)> {
    Some(match (field, value) {
        ("colour", FieldValue::Text(colour)) => {
            let colour = colour.trim();
            if !colour.is_empty() && !is_colour(colour) {
                return None;
            }
            ("colour", (!colour.is_empty()).then(|| json!(colour)))
        }
        ("width", FieldValue::Text(chosen)) => match chosen.as_str() {
            "" => ("width", None),
            "pt" => {
                // from the width it had, or TikZ's own 0.4 pt
                let was = selection
                    .iter()
                    .find_map(|id| find(model, id)?.get("width")?.as_f64());
                ("width", Some(json!(was.unwrap_or(0.4))))
            }
            name if WIDTHS.contains(&name) => ("width", Some(json!(name))),
            _ => return None,
        },
        ("width-pt", FieldValue::Number(pt)) if *pt > 0. && *pt <= 20. => ("width", Some(js(*pt))),
        _ => return None,
    })
}

pub(super) fn set_field(
    drawing: &mut Drawing,
    selection: &[String],
    field: &str,
    value: &FieldValue,
) -> bool {
    let model = drawing.model();
    if let ("turn", FieldValue::Number(degrees)) = (field, value) {
        if !degrees.is_finite() {
            return false;
        }
        let after = turn(model, selection, *degrees);
        let changed = after != *model;
        drawing.set_model(after);
        return changed || *degrees == 0.;
    }
    if matches!(field, "colour" | "width" | "width-pt") {
        let Some((key, value)) = look_value(model, selection, field, value) else {
            return false;
        };
        let after = restyle_ids(model, selection, key, value.as_ref());
        drawing.set_model(after);
        return true;
    }
    let [one] = selection else { return false };
    let Some(part) = find(model, one) else {
        return false;
    };
    let Some(sets) = part_sets(drawing, part, field, value) else {
        return false;
    };
    let mut after = model.clone();
    set_part(&mut after, one, &sets);
    // a bar carries no bend and no released ends; a joint moved keeps its loads on their members
    let after = if matches!(field, "x" | "y") && !list(&after, "nodes").is_empty() {
        super::edit::fit_loads(&after)
    } else {
        after
    };
    drawing.set_model(after);
    true
}
