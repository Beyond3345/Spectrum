//! The drawing's Style (2.8's structures Style menu), shown in the inspector while nothing is
//! selected: the view and what it shows, the auto-solved diagrams (Blueprint 9B), the units with
//! the numbers converted or kept, and how values are written.

use super::draw::{Deflection, VIEWS, read_style};
use super::edit::{convert_units, list, text};
use super::looks::{KEYS, changed_looks, read_looks};
use super::model::UNITS;
use crate::format::{Drawing, js_number};
use crate::i18n::{tf, words};
use crate::studio::{Field, FieldKind, FieldValue};
use crate::studios::kit::is_colour;
use serde_json::{Map, Value, json};
use spectrum_ui::i18n::diagram::structures::Key as K;

const DIAGRAMS: &str = "Auto-solved diagrams";
const COLOURS: &str = "Diagram colours";
const NUMBERS: &str = "Units and numbers";

fn field(
    id: &str,
    label: &str,
    kind: FieldKind,
    value: FieldValue,
    fold: Option<&'static str>,
) -> Field {
    // the label, choices and fold in the UI's language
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
        label: words::<K>(label).to_owned(),
        kind,
        value,
        fold: fold.map(words::<K>),
    }
}

fn choice(
    id: &str,
    label: &str,
    options: Vec<(String, String)>,
    value: &str,
    fold: Option<&'static str>,
) -> Field {
    field(
        id,
        label,
        FieldKind::Choice(options),
        FieldValue::Text(value.to_owned()),
        fold,
    )
}

fn toggle(id: &str, label: &str, on: bool, fold: Option<&'static str>) -> Field {
    field(id, label, FieldKind::Toggle, FieldValue::On(on), fold)
}

fn pairs(options: &[(&str, &str)]) -> Vec<(String, String)> {
    options
        .iter()
        .map(|(value, label)| ((*value).to_owned(), (*label).to_owned()))
        .collect()
}

const LOOK_LABELS: [(&str, &str, &str); 3] = [
    ("axial", "Axial (AFD)", "Axial force’s fill"),
    ("shear", "Shear (SFD)", "Shear force’s fill"),
    ("moment", "Bending (BMD)", "Bending moment’s fill"),
];

#[allow(
    clippy::too_many_lines,
    reason = "a row for each thing the Style changes"
)]
pub(super) fn style_fields(drawing: &Drawing) -> Vec<Field> {
    let style = read_style(drawing.style());
    let model = drawing.model();
    // the views by names short enough for the inspector; the code's heading has 2.8's own
    let views = [
        ("loading", "Loading"),
        ("fbd", "Free body"),
        ("diagrams", "Free body + diagrams"),
        ("forces", "Member forces"),
        ("joint", "Joint free body"),
        ("section", "Section free body"),
    ];
    let mut out = vec![choice("view", "Shows", pairs(&views), style.view, None)];
    if style.view == "joint" {
        let joints: Vec<(String, String)> = list(model, "nodes")
            .iter()
            .map(|n| {
                let name = text(n, "name");
                (
                    text(n, "id").to_owned(),
                    if name.is_empty() { text(n, "id") } else { name }.to_owned(),
                )
            })
            .collect();
        let chosen = style
            .joint
            .clone()
            .or_else(|| joints.first().map(|(id, _)| id.clone()))
            .unwrap_or_default();
        out.push(choice("joint", "Joint", joints, &chosen, None));
    }
    if style.view == "section" {
        let cuts: Vec<(String, String)> = list(model, "parts")
            .iter()
            .filter(|p| text(p, "kind") == "cut")
            .enumerate()
            .map(|(i, p)| (text(p, "id").to_owned(), tf(K::Cut, &[("n", &(i + 1))])))
            .collect();
        if !cuts.is_empty() {
            let chosen = style
                .cut
                .clone()
                .filter(|cut| cuts.iter().any(|(id, _)| id == cut))
                .unwrap_or_else(|| cuts[0].0.clone());
            out.push(choice("cut", "Section cut", cuts, &chosen, None));
        }
    }
    // Blueprint 9B's AUTO-SOLVED DIAGRAMS
    for (key, label, _) in [LOOK_LABELS[1], LOOK_LABELS[2], LOOK_LABELS[0]] {
        out.push(toggle(
            &format!("on:{key}"),
            label,
            style.diagrams.get(key).on,
            Some(DIAGRAMS),
        ));
    }
    let deflection = match style.deflection {
        None => "",
        Some(Deflection::Fit) => "fit",
        Some(Deflection::Times(_)) => "times",
    };
    out.push(choice(
        "deflection",
        "Deflection",
        pairs(&[
            ("", "Not drawn"),
            ("fit", "Fitted"),
            ("times", "True × factor"),
        ]),
        deflection,
        Some(DIAGRAMS),
    ));
    if let Some(Deflection::Times(times)) = style.deflection {
        out.push(field(
            "deflection-times",
            "Deflection × factor",
            FieldKind::Number,
            FieldValue::Number(times),
            Some(DIAGRAMS),
        ));
    }
    out.push(toggle(
        "positions",
        "x at zero shear",
        style.positions,
        Some(DIAGRAMS),
    ));
    out.push(choice(
        "moments",
        "Moments drawn",
        pairs(&[("tension", "Tension side"), ("positive", "Positive up")]),
        if style.tension { "tension" } else { "positive" },
        Some(DIAGRAMS),
    ));
    for (key, _, label) in LOOK_LABELS {
        let look = style.diagrams.get(key);
        out.push(field(
            &format!("fill:{key}"),
            label,
            FieldKind::Text,
            FieldValue::Text(look.fill.clone()),
            Some(COLOURS),
        ));
        out.push(field(
            &format!("opacity:{key}"),
            &tf(K::FillOpacity, &[("label", &words::<K>(label))]),
            FieldKind::Number,
            FieldValue::Number(look.opacity),
            Some(COLOURS),
        ));
    }
    // DC31: the units, with the drawing's numbers converted or kept
    let units: Vec<(String, String)> = UNITS
        .iter()
        .map(|u| (u.id.to_owned(), u.label.to_owned()))
        .collect();
    out.push(choice(
        "units:convert",
        "Convert to",
        units.clone(),
        style.units.id,
        Some(NUMBERS),
    ));
    out.push(choice(
        "units:keep",
        "Relabel as",
        units,
        style.units.id,
        Some(NUMBERS),
    ));
    let figures: Vec<(String, String)> = (2..=5).map(|n| (n.to_string(), n.to_string())).collect();
    out.push(choice(
        "figures",
        "Significant figures",
        figures,
        &style.figures.to_string(),
        Some(NUMBERS),
    ));
    out.push(toggle(
        "siUnits",
        "siunitx units",
        style.si_units,
        Some(NUMBERS),
    ));
    out.push(toggle("names", "Joint letters", style.names, None));
    out.push(field(
        "width",
        "Width on the page (cm)",
        FieldKind::Number,
        FieldValue::Number(style.width),
        None,
    ));
    let steps: Vec<(String, String)> = style
        .units
        .grids
        .iter()
        .enumerate()
        .map(|(i, step)| {
            (
                i.to_string(),
                format!("{} {}", js_number(*step), style.units.length),
            )
        })
        .collect();
    out.push(choice(
        "grid",
        "Grid step",
        steps,
        &style.grid.to_string(),
        None,
    ));
    out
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

/// A force diagram's look changed: the drawing keeps only what differs from 2.8's.
fn set_look(style: &mut Map<String, Value>, key: &str, change: (&str, Value)) {
    let mut kept = style
        .get("diagrams")
        .filter(|d| d.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    if !kept[key].is_object() {
        kept[key] = json!({});
    }
    kept[key][change.0] = change.1;
    let changed = changed_looks(&read_looks(Some(&kept)));
    if changed.is_empty() {
        style.shift_remove("diagrams");
    } else {
        style.insert("diagrams".into(), Value::Object(changed));
    }
}

pub(super) fn set_style(drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
    let read = read_style(drawing.style());
    let mut style = drawing.style().clone();
    let has = |all: &[Value], id: &str| all.iter().any(|v| text(v, "id") == id);
    match (field, value) {
        ("view", FieldValue::Text(view)) if VIEWS.iter().any(|(v, _)| v == view) => {
            style.insert("view".into(), json!(view));
        }
        ("joint", FieldValue::Text(id)) if has(list(drawing.model(), "nodes"), id) => {
            style.insert("joint".into(), json!(id));
        }
        ("cut", FieldValue::Text(id)) if has(list(drawing.model(), "parts"), id) => {
            style.insert("cut".into(), json!(id));
        }
        ("moments", FieldValue::Text(way)) if matches!(way.as_str(), "tension" | "positive") => {
            style.insert("moments".into(), json!(way));
        }
        ("deflection", FieldValue::Text(way)) => match way.as_str() {
            "" => {
                style.shift_remove("deflection");
            }
            "fit" => {
                style.insert("deflection".into(), json!("fit"));
            }
            "times" => {
                let times = match read.deflection {
                    Some(Deflection::Times(times)) => times,
                    _ => 100.,
                };
                style.insert("deflection".into(), js(times));
            }
            _ => return false,
        },
        ("deflection-times", FieldValue::Number(times)) if *times >= 1e-12 && times.is_finite() => {
            style.insert("deflection".into(), js(*times));
        }
        ("positions", FieldValue::On(on)) => {
            if *on {
                style.insert("positions".into(), json!(true));
            } else {
                style.shift_remove("positions");
            }
        }
        ("siUnits" | "names", FieldValue::On(on)) => {
            style.insert(field.to_owned(), json!(on));
        }
        ("figures", FieldValue::Text(n)) => match n.parse::<u8>() {
            Ok(n @ 2..=5) => {
                style.insert("figures".into(), json!(n));
            }
            _ => return false,
        },
        ("grid", FieldValue::Text(n)) => match n.parse::<u8>() {
            Ok(n @ 0..=3) => {
                style.insert("grid".into(), json!(n));
            }
            _ => return false,
        },
        ("width", FieldValue::Number(cm)) if (3. ..=20.).contains(cm) => {
            style.insert("width".into(), js(*cm));
        }
        ("units:convert" | "units:keep", FieldValue::Text(to)) => {
            if !UNITS.iter().any(|u| u.id == to) {
                return false;
            }
            if field == "units:convert" && to != read.units.id {
                let model = convert_units(drawing.model(), read.units.id, to);
                drawing.set_model(model);
            }
            style.insert("units".into(), json!(to));
        }
        _ => {
            let Some((what, key)) = field.split_once(':').filter(|(_, key)| KEYS.contains(key))
            else {
                return false;
            };
            let change = match (what, value) {
                ("on", FieldValue::On(on)) => ("on", json!(on)),
                ("fill", FieldValue::Text(fill)) if is_colour(fill.trim()) => {
                    ("fill", json!(fill.trim()))
                }
                ("opacity", FieldValue::Number(o)) if (0. ..=1.).contains(o) => ("opacity", js(*o)),
                _ => return false,
            };
            set_look(&mut style, key, change);
        }
    }
    drawing.set_style(style);
    true
}
