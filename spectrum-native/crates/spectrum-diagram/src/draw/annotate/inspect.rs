//! The selected annotation's inspector (2.8's `AnnotationInspector` and `LookFields`): every look
//! 2.8's panel edits, with its labels, and only the rows the shape takes.

use super::{Annotation, materials, patterns, swatches};
use crate::draw::colour::is_colour;
use crate::studio::{Field, FieldKind, FieldValue};

type Options = &'static [(&'static str, &'static str)];

const ARROWS: Options = &[
    ("", "None"),
    ("->", "At the end"),
    ("<-", "At the start"),
    ("<->", "At both ends"),
];
const HEADS: Options = &[
    ("", "Latex"),
    ("stealth", "Stealth"),
    ("triangle", "Open triangle"),
    ("to", "Plain"),
];
const HEAD_SIZES: Options = &[("small", "Small"), ("", "Medium"), ("large", "Large")];
const DASHES: Options = &[
    ("", "Solid"),
    ("dashed", "Dashed"),
    ("dotted", "Dotted"),
    ("dash dot", "Dash dot"),
];
const WIDTHS: Options = &[
    ("", "Thin, as the circuit"),
    ("semithick", "Semithick"),
    ("thick", "Thick"),
    ("very thick", "Very thick"),
];
const LOOPS: Options = &[("", "None"), ("cw", "Clockwise"), ("ccw", "Anticlockwise")];
const MEASURES: Options = &[
    ("", "Along the line between its ends"),
    ("x", "Across"),
    ("y", "Up and down"),
];
const TEXT_AT: Options = &[("beside", "Beside the line"), ("gap", "In a gap")];
const MARKS: Options = &[("dot", "Dot"), ("cross", "Cross")];
const PLACES: Options = &[
    ("", "Right"),
    ("left", "Left"),
    ("above", "Above"),
    ("below", "Below"),
];
/// What never takes a dash: a cross, a dimension, the ▽ mark and a point mark.
const UNDASHED: [&str; 4] = ["cross", "dimension", "surface", "mark"];
/// The fold a rectangle's and an ellipse's extras sit in.
const EXTRAS: &str = "Corners, light fill and loop arrow";

/// The inspector's title: the shape's name, or Arrow for a line with an arrowhead.
pub fn title(a: &Annotation) -> &'static str {
    match a.shape.as_str() {
        "line" if a.arrows.as_deref().is_some_and(|v| !v.is_empty()) => "Arrow",
        "line" => "Line",
        "rect" => "Rectangle",
        "ellipse" => "Ellipse",
        "cross" => "Cross",
        "polygon" => "Liquid or solid",
        "boundary" => "Hatched boundary",
        "dimension" => "Dimension",
        "surface" => "Free surface",
        "mark" => "Point",
        "leader" => "Leader",
        _ => "Annotation",
    }
}

fn owned(options: &[(&str, &str)]) -> Vec<(String, String)> {
    options
        .iter()
        .map(|(v, l)| ((*v).to_owned(), (*l).to_owned()))
        .collect()
}

fn text(value: Option<&String>) -> FieldValue {
    FieldValue::Text(value.cloned().unwrap_or_default())
}

fn field(id: &str, label: &str, kind: FieldKind, value: FieldValue) -> Field {
    Field {
        id: id.into(),
        label: label.into(),
        kind,
        value,
        fold: None,
    }
}

fn choice(id: &str, label: &str, options: Options, value: Option<&String>) -> Field {
    field(id, label, FieldKind::Choice(owned(options)), text(value))
}

/// A colour's swatches, after the fallback, and the colour itself when it's typed.
pub(crate) fn colours(id: &str, label: &str, fallback: &str, value: Option<&String>) -> Field {
    let mut options = vec![(String::new(), fallback.to_owned())];
    options.extend(swatches().into_iter().map(|s| (s.to_owned(), s.to_owned())));
    if let Some(v) = value.filter(|v| !options.iter().any(|(o, _)| o == *v)) {
        options.push((v.clone(), v.clone()));
    }
    field(id, label, FieldKind::Choice(options), text(value))
}

/// The rows the annotation's shape takes, in 2.8's order.
pub fn fields(a: &Annotation) -> Vec<Field> {
    let shape = a.shape.as_str();
    let lined = matches!(shape, "line" | "leader");
    let closed = matches!(shape, "rect" | "ellipse" | "polygon");
    let set = |v: Option<&String>| v.is_some_and(|v| !v.is_empty());
    let heads = if lined {
        set(a.arrows.as_ref())
    } else {
        shape == "dimension" || set(a.loop_.as_ref())
    };
    let mut rows = Vec::new();
    let typed = match shape {
        "dimension" => Some("Text"),
        "mark" => Some("Letter"),
        "leader" => Some("Words"),
        _ => None,
    };
    if let Some(label) = typed {
        rows.push(field("text", label, FieldKind::Text, text(a.text.as_ref())));
    }
    rows.push(colours("colour", "Colour", "Black", a.colour.as_ref()));
    if !UNDASHED.contains(&shape) {
        rows.push(choice("dash", "Line", DASHES, a.dash.as_ref()));
    }
    rows.push(choice("width", "Width", WIDTHS, a.width.as_ref()));
    if lined {
        rows.push(choice("arrows", "Arrowheads", ARROWS, a.arrows.as_ref()));
        let bend = a.bend.unwrap_or(0.);
        let label = if bend == 0. {
            "Bend: none".to_owned()
        } else {
            format!(
                "Bend: {}° {}",
                crate::format::js_number(bend.abs()),
                if bend > 0. { "left" } else { "right" }
            )
        };
        rows.push(field(
            "bend",
            &label,
            FieldKind::Number,
            FieldValue::Number(bend),
        ));
    }
    if closed {
        closed_rows(a, &mut rows);
    }
    if shape == "boundary" {
        let left = a.hatch.as_deref() == Some("left");
        rows.push(field(
            "hatch",
            "Hatching on the other side",
            FieldKind::Toggle,
            FieldValue::On(left),
        ));
    }
    if shape == "dimension" {
        rows.push(choice("along", "Measures", MEASURES, a.along.as_ref()));
        let at = if a.text_at.as_deref() == Some("gap") {
            "gap"
        } else {
            "beside"
        };
        rows.push(field(
            "textAt",
            "Text",
            FieldKind::Choice(owned(TEXT_AT)),
            FieldValue::Text(at.into()),
        ));
    }
    if shape == "mark" {
        let mark = if a.cross { "cross" } else { "dot" };
        rows.push(field(
            "mark",
            "Mark",
            FieldKind::Choice(owned(MARKS)),
            FieldValue::Text(mark.into()),
        ));
        rows.push(choice("place", "Letter side", PLACES, a.place.as_ref()));
    }
    if heads {
        rows.push(choice("head", "Arrowhead", HEADS, a.head.as_ref()));
        rows.push(choice(
            "headSize",
            "Arrowhead size",
            HEAD_SIZES,
            a.head_size.as_ref(),
        ));
    }
    if shape == "cross" {
        let size = a.size.unwrap_or(0.5);
        // toFixed(2), halves up
        let label = format!("Size: {:.2} cm", (size * 50. + 0.5).floor() / 100.);
        rows.push(field(
            "size",
            &label,
            FieldKind::Number,
            FieldValue::Number(size),
        ));
    }
    rows
}

/// A closed shape's fill, and a rectangle's or ellipse's extras.
fn closed_rows(a: &Annotation, rows: &mut Vec<Field>) {
    let mut fills = vec![(String::new(), "None".to_owned())];
    fills.extend(
        materials()
            .into_iter()
            .map(|(name, label, _)| (name.to_owned(), label.to_owned())),
    );
    rows.push(field(
        "material",
        "Fill",
        FieldKind::Choice(fills),
        text(a.material.as_ref()),
    ));
    let material = a.material.as_deref().is_some_and(|m| !m.is_empty());
    if material {
        let mut drawn = vec![(String::new(), "Tint, as the slides".to_owned())];
        drawn.extend(
            patterns()
                .into_iter()
                .map(|(name, label)| (name.to_owned(), label.to_owned())),
        );
        rows.push(field(
            "pattern",
            "Drawn as",
            FieldKind::Choice(drawn),
            text(a.pattern.as_ref()),
        ));
        rows.push(field(
            "outline",
            "Outline",
            FieldKind::Toggle,
            FieldValue::On(!a.no_outline),
        ));
    }
    if a.shape == "polygon" {
        return;
    }
    let mut extras = Vec::new();
    if a.shape == "rect" {
        extras.push(field(
            "rounded",
            "Rounded corners",
            FieldKind::Toggle,
            FieldValue::On(a.rounded),
        ));
    }
    if !material {
        extras.push(colours("fill", "Light fill", "None", a.fill.as_ref()));
    }
    extras.push(choice("loop", "Loop arrow", LOOPS, a.loop_.as_ref()));
    rows.extend(extras.into_iter().map(|f| Field {
        fold: Some(EXTRAS),
        ..f
    }));
}

/// The value when it's one of the options.
fn picked(options: &[(String, String)], value: &FieldValue) -> Option<String> {
    let FieldValue::Text(v) = value else {
        return None;
    };
    options.iter().any(|(o, _)| o == v).then(|| v.clone())
}

/// Sets a row of [`fields`] from what the inspector gives back; false for a row the shape doesn't
/// take or a value that isn't one of its own.
pub fn set_field(a: &mut Annotation, field: &str, value: &FieldValue) -> bool {
    let Some(row) = fields(a).into_iter().find(|f| f.id == field) else {
        return false;
    };
    match (&row.kind, value) {
        (FieldKind::Text, FieldValue::Text(t)) => a.text = (!t.is_empty()).then(|| t.clone()),
        (FieldKind::Toggle, FieldValue::On(on)) => match field {
            "outline" => a.no_outline = !on,
            "rounded" => a.rounded = *on,
            _ => a.hatch = on.then(|| "left".to_owned()),
        },
        (FieldKind::Number, FieldValue::Number(n)) if n.is_finite() => {
            if field == "bend" {
                let bend = n.clamp(-90., 90.);
                a.bend = (bend != 0.).then_some(bend);
            } else {
                let size = n.clamp(0.25, 2.);
                a.size = ((size - 0.5).abs() > 1e-9).then_some(size);
            }
        }
        (FieldKind::Choice(options), FieldValue::Text(t)) if matches!(field, "colour" | "fill") => {
            let typed = t.trim();
            if !typed.is_empty() && !is_colour(typed) && !options.iter().any(|(o, _)| o == typed) {
                return false;
            }
            let colour = (!typed.is_empty()).then(|| typed.to_owned());
            if field == "colour" {
                a.colour = colour;
            } else {
                a.fill = colour;
            }
        }
        (FieldKind::Choice(options), _) => {
            let Some(v) = picked(options, value) else {
                return false;
            };
            set_choice(a, field, (!v.is_empty()).then_some(v));
        }
        _ => return false,
    }
    true
}

fn set_choice(a: &mut Annotation, field: &str, v: Option<String>) {
    match field {
        "dash" => a.dash = v,
        "width" => a.width = v,
        "arrows" => a.arrows = v,
        "material" => {
            if v.is_none() {
                (a.pattern, a.no_outline) = (None, false);
            }
            a.material = v;
        }
        "pattern" => a.pattern = v,
        "loop" => a.loop_ = v,
        "along" => a.along = v,
        "textAt" => a.text_at = v.filter(|t| t == "gap"),
        "mark" => a.cross = v.as_deref() == Some("cross"),
        "place" => a.place = v,
        "head" => a.head = v,
        _ => a.head_size = v,
    }
}
