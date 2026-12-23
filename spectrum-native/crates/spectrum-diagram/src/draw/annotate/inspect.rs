//! The selected annotation's inspector (2.8's `AnnotationInspector` and `LookFields`): every look
//! 2.8's panel edits, with its labels, and only the rows the shape takes.

use super::{Annotation, materials, patterns, swatches};
use crate::draw::colour::is_colour;
use crate::i18n::{catalogue, t, tf};
use crate::studio::{Field, FieldKind, FieldValue};
use spectrum_ui::i18n::diagram::annotate::Key;

type Options = &'static [(&'static str, Key)];

const ARROWS: Options = &[
    ("", Key::None),
    ("->", Key::AtTheEnd),
    ("<-", Key::AtTheStart),
    ("<->", Key::AtBothEnds),
];
const HEADS: Options = &[
    ("", Key::Latex),
    ("stealth", Key::Stealth),
    ("triangle", Key::OpenTriangle),
    ("to", Key::Plain),
];
const HEAD_SIZES: Options = &[
    ("small", Key::Small),
    ("", Key::Medium),
    ("large", Key::Large),
];
const DASHES: Options = &[
    ("", Key::Solid),
    ("dashed", Key::Dashed),
    ("dotted", Key::Dotted),
    ("dash dot", Key::DashDot),
];
const WIDTHS: Options = &[
    ("", Key::ThinAsCircuit),
    ("semithick", Key::Semithick),
    ("thick", Key::Thick),
    ("very thick", Key::VeryThick),
];
const LOOPS: Options = &[
    ("", Key::None),
    ("cw", Key::Clockwise),
    ("ccw", Key::Anticlockwise),
];
const MEASURES: Options = &[
    ("", Key::BetweenEnds),
    ("x", Key::Across),
    ("y", Key::UpAndDown),
];
const TEXT_AT: Options = &[("beside", Key::BesideLine), ("gap", Key::InAGap)];
const MARKS: Options = &[("dot", Key::Dot), ("cross", Key::Cross)];
const PLACES: Options = &[
    ("", Key::Right),
    ("left", Key::Left),
    ("above", Key::Above),
    ("below", Key::Below),
];
/// What never takes a dash: a cross, a dimension, the ▽ mark and a point mark.
const UNDASHED: [&str; 4] = ["cross", "dimension", "surface", "mark"];
/// The inspector's title: the shape's name, or Arrow for a line with an arrowhead.
pub fn title(a: &Annotation) -> &'static str {
    match a.shape.as_str() {
        "line" if a.arrows.as_deref().is_some_and(|v| !v.is_empty()) => t(Key::Arrow),
        "line" => t(Key::Line),
        "rect" => t(Key::Rectangle),
        "ellipse" => t(Key::Ellipse),
        "cross" => t(Key::Cross),
        "polygon" => t(Key::LiquidOrSolid),
        "boundary" => t(Key::HatchedBoundary),
        "dimension" => t(Key::Dimension),
        "surface" => t(Key::FreeSurface),
        "mark" => t(Key::Point),
        "leader" => t(Key::Leader),
        _ => t(Key::Annotation),
    }
}

fn owned(options: &[(&str, Key)]) -> Vec<(String, String)> {
    options
        .iter()
        .map(|(v, l)| ((*v).to_owned(), t(*l).to_owned()))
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

fn choice(id: &str, label: Key, options: Options, value: Option<&String>) -> Field {
    field(id, t(label), FieldKind::Choice(owned(options)), text(value))
}

/// A colour's swatches, after the fallback, and the colour itself when it's typed.
pub(crate) fn colours(id: &str, label: &str, fallback: &str, value: Option<&String>) -> Field {
    colours_of(&swatches(), id, label, fallback, value)
}

/// [`colours`] with swatches of its own.
pub(crate) fn colours_of(
    swatches: &[&str],
    id: &str,
    label: &str,
    fallback: &str,
    value: Option<&String>,
) -> Field {
    let mut options = vec![(String::new(), fallback.to_owned())];
    options.extend(swatches.iter().map(|s| ((*s).to_owned(), (*s).to_owned())));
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
        "dimension" => Some(t(Key::Text)),
        "mark" => Some(t(Key::Letter)),
        "leader" => Some(t(Key::Words)),
        _ => None,
    };
    if let Some(label) = typed {
        rows.push(field("text", label, FieldKind::Text, text(a.text.as_ref())));
    }
    rows.push(colours(
        "colour",
        t(Key::Colour),
        t(Key::Black),
        a.colour.as_ref(),
    ));
    if !UNDASHED.contains(&shape) {
        rows.push(choice("dash", Key::Line, DASHES, a.dash.as_ref()));
    }
    rows.push(choice("width", Key::Width, WIDTHS, a.width.as_ref()));
    if lined {
        rows.push(choice("arrows", Key::Arrowheads, ARROWS, a.arrows.as_ref()));
        let bend = a.bend.unwrap_or(0.);
        let label = if bend == 0. {
            t(Key::BendNone).to_owned()
        } else {
            tf(
                if bend > 0. {
                    Key::BendLeft
                } else {
                    Key::BendRight
                },
                &[("degrees", &crate::format::js_number(bend.abs()))],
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
            t(Key::HatchOtherSide),
            FieldKind::Toggle,
            FieldValue::On(left),
        ));
    }
    if shape == "dimension" {
        rows.push(choice("along", Key::Measures, MEASURES, a.along.as_ref()));
        let at = if a.text_at.as_deref() == Some("gap") {
            "gap"
        } else {
            "beside"
        };
        rows.push(field(
            "textAt",
            t(Key::Text),
            FieldKind::Choice(owned(TEXT_AT)),
            FieldValue::Text(at.into()),
        ));
    }
    if shape == "mark" {
        let mark = if a.cross { "cross" } else { "dot" };
        rows.push(field(
            "mark",
            t(Key::Mark),
            FieldKind::Choice(owned(MARKS)),
            FieldValue::Text(mark.into()),
        ));
        rows.push(choice("place", Key::LetterSide, PLACES, a.place.as_ref()));
    }
    if heads {
        rows.push(choice("head", Key::Arrowhead, HEADS, a.head.as_ref()));
        rows.push(choice(
            "headSize",
            Key::ArrowheadSize,
            HEAD_SIZES,
            a.head_size.as_ref(),
        ));
    }
    if shape == "cross" {
        let size = a.size.unwrap_or(0.5);
        // toFixed(2), halves up
        let cm = format!("{:.2}", (size * 50. + 0.5).floor() / 100.);
        let label = tf(Key::Size, &[("size", &cm)]);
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
    let mut fills = vec![(String::new(), t(Key::None).to_owned())];
    fills.extend(
        materials()
            .into_iter()
            .map(|(name, label, _)| (name.to_owned(), catalogue(label).to_owned())),
    );
    rows.push(field(
        "material",
        t(Key::Fill),
        FieldKind::Choice(fills),
        text(a.material.as_ref()),
    ));
    let material = a.material.as_deref().is_some_and(|m| !m.is_empty());
    if material {
        let mut drawn = vec![(String::new(), t(Key::TintAsSlides).to_owned())];
        drawn.extend(
            patterns()
                .into_iter()
                .map(|(name, label)| (name.to_owned(), catalogue(label).to_owned())),
        );
        rows.push(field(
            "pattern",
            t(Key::DrawnAs),
            FieldKind::Choice(drawn),
            text(a.pattern.as_ref()),
        ));
        rows.push(field(
            "outline",
            t(Key::Outline),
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
            t(Key::RoundedCorners),
            FieldKind::Toggle,
            FieldValue::On(a.rounded),
        ));
    }
    if !material {
        extras.push(colours(
            "fill",
            t(Key::LightFill),
            t(Key::None),
            a.fill.as_ref(),
        ));
    }
    extras.push(choice("loop", Key::LoopArrow, LOOPS, a.loop_.as_ref()));
    rows.extend(extras.into_iter().map(|f| Field {
        fold: Some(t(Key::Extras)),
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
