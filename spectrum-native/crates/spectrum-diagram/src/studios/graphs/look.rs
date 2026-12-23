//! The look every box and arrow has in the inspector: fill, line colour, dashes and thickness (2.8's
//! four), for one item or many at once.

use super::model::{FlowBox, FlowModel, Link, plain, set};
use super::{K, choices, field};
use crate::draw::annotate;
use crate::i18n::t;
use crate::studio::{Field, FieldKind, FieldValue};
use crate::studios::kit::is_colour;
use serde_json::{Value, json};

/// Light enough for black text; any other colour is typed in the code.
const FILLS: [&str; 9] = [
    "white",
    "gray!20",
    "yellow!40",
    "orange!30",
    "red!20",
    "magenta!15",
    "blue!15",
    "cyan!20",
    "green!20",
];
const DASHES: [(&str, &str); 3] = [
    ("solid", "Solid"),
    ("dashed", "Dashed"),
    ("dotted", "Dotted"),
];
const WIDTHS: [(&str, &str); 3] = [("", "Thin"), ("0.8", "Thick"), ("1.2", "Very thick")];
/// What a choice holds when the items differ: no option, so it reads "Choose…".
const DIFFER: &str = "differ";

/// Drawn with a line of its own: a label has none, and a takeoff is a dot in its colour.
fn lined(b: &FlowBox) -> bool {
    !plain(&b.shape) && b.shape != "takeoff"
}

/// The value they share; `None` when they differ.
fn shared<T: PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|v| v == first).then_some(first)
}

/// A colour's row for the colours the items have.
fn colour<'a>(
    swatches: &[&str],
    id: &str,
    label: K,
    fallback: K,
    mut values: impl Iterator<Item = Option<&'a String>>,
) -> Field {
    let first = values.next().flatten();
    let differ = values.any(|v| v != first);
    let value = first.filter(|_| !differ);
    let mut row = annotate::colours_of(swatches, id, t(label), t(fallback), value);
    if differ {
        row.value = FieldValue::Text(DIFFER.into());
    }
    row
}

/// One of `options`, or the value as typed in the code, under `name`.
fn choice(
    id: &str,
    label: &str,
    options: &[(&str, &str)],
    value: Option<String>,
    name: impl Fn(&str) -> String,
) -> Field {
    let mut kind = choices(options);
    if let (FieldKind::Choice(list), Some(v)) = (&mut kind, &value)
        && !list.iter().any(|(o, _)| o == v)
    {
        list.push((v.clone(), name(v)));
    }
    field(
        id,
        label,
        kind,
        FieldValue::Text(value.unwrap_or_else(|| DIFFER.into())),
    )
}

pub(super) fn fields(model: &FlowModel, selection: &[String]) -> Vec<Field> {
    let picked = |id: &String| selection.contains(id);
    let boxes: Vec<&FlowBox> = model.boxes.iter().filter(|b| picked(&b.id)).collect();
    let links: Vec<&Link> = model.links.iter().filter(|l| picked(&l.id)).collect();
    if boxes.is_empty() && links.is_empty() {
        return Vec::new();
    }
    let with_line = || boxes.iter().filter(|b| lined(b));
    let mut rows = Vec::new();
    if with_line().next().is_some() {
        rows.push(colour(
            &FILLS,
            "fill",
            K::Fill,
            K::None,
            with_line().map(|b| b.fill.as_ref()),
        ));
    }
    let text = links.is_empty() && boxes.iter().all(|b| plain(&b.shape));
    let strokes = boxes.iter().map(|b| b.stroke.as_ref());
    rows.push(colour(
        &annotate::swatches(),
        "stroke",
        if text { K::TextColour } else { K::LineColour },
        K::Black,
        strokes.chain(links.iter().map(|l| l.stroke.as_ref())),
    ));
    if with_line().next().is_none() && links.is_empty() {
        return rows;
    }
    let dashes = with_line().map(|b| b.dash.as_deref());
    let dashes = dashes.chain(links.iter().map(|l| l.dash.as_deref()));
    rows.push(choice(
        "dash",
        "Dashes",
        &DASHES,
        shared(dashes.map(|d| d.unwrap_or("solid").to_owned())),
        str::to_owned,
    ));
    let widths = with_line().map(|b| b.width);
    let widths = widths.chain(links.iter().map(|l| l.width));
    rows.push(choice(
        "width",
        "Thickness",
        &WIDTHS,
        shared(widths.map(|w| w.map_or_else(String::new, crate::format::js_number))),
        |w| format!("{w} pt"),
    ));
    rows
}

/// Sets one of [`fields`] on every selected item that has it.
pub(super) fn set_field(
    json: &mut Value,
    model: &FlowModel,
    selection: &[String],
    field: &str,
    value: &str,
) -> bool {
    let value = value.trim();
    let written = match field {
        "fill" | "stroke" if value.is_empty() || is_colour(value) => {
            (!value.is_empty()).then(|| json!(value))
        }
        "dash" if DASHES.iter().any(|(d, _)| *d == value) => {
            (value != "solid").then(|| json!(value))
        }
        "width" if value.is_empty() => None,
        "width" => match value.parse::<f64>() {
            Ok(w) if w > 0. && w <= 20. => Some(json!(w)),
            _ => return false,
        },
        _ => return false,
    };
    let mut changed = false;
    for id in selection {
        if let Some(b) = model.find(id) {
            if field == "stroke" || lined(b) {
                changed |= set(json, "boxes", id, field, written.clone());
            }
        } else if field != "fill" {
            changed |= set(json, "links", id, field, written.clone());
        }
    }
    changed
}
