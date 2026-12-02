//! The drawing's Style (2.8's `VectorStyleMenu`): the scale, the grid, what every item takes
//! until it has its own, and how vector names are written; then, as 2.8's inspector showed with
//! nothing selected, every free point's coordinates to type exactly, and the panels.

#![allow(
    clippy::option_option,
    reason = "None: not a value the field takes; Some(None): the default, which the drawing leaves out"
)]

use super::code::{GRIDS, NOTATIONS, in_reach, read_style};
use super::edit::{find_mut, list, set, text};
use super::inspect::{Rows, capital, number, options};
use super::model::{TIPS, normalised};
use crate::format::{Drawing, js_number};
use crate::i18n::tf;
use crate::studio::{Field, FieldValue};
use crate::studios::kit::{Thickness, WIDTHS};
use serde_json::{Value, json};
use spectrum_ui::i18n::diagram::maths::Key;

pub(super) fn style_fields(drawing: &Drawing) -> Vec<Field> {
    let style = read_style(drawing.style());
    let model = normalised(drawing.model());
    let mut rows = Rows::default();
    rows.number("scale", "Scale", style.scale);
    let grids = GRIDS
        .iter()
        .map(|g| (js_number(*g), format!("{} cm", js_number(*g))))
        .collect();
    rows.choice("grid", "Grid", grids, &js_number(style.grid));
    let tips = TIPS
        .iter()
        .filter(|t| **t != "none")
        .map(|t| ((*t).to_owned(), capital(t)))
        .collect();
    rows.choice("tips", "Arrow tip", tips, &style.tips);
    rows.number("tipSize", "Tip size", style.tip_size);
    let as_value = |width: Option<&Thickness>| width.map(Thickness::to_value);
    let vector = as_value(style.vector_width.as_ref());
    rows.thickness("vectorWidth", "Vector thickness", vector.as_ref(), "Normal");
    let line = as_value(style.width.as_ref());
    rows.thickness("width", "Line thickness", line.as_ref(), "Normal");
    rows.text("colour", "Colour", style.colour.as_deref().unwrap_or(""));
    rows.number("pointSize", "Point size (pt)", style.point_size);
    let notations: Vec<(&str, &str)> = NOTATIONS.iter().map(|n| (n.0, n.2)).collect();
    rows.choice(
        "notation",
        "Vector names",
        options(&notations),
        style.notation.unwrap_or("bold"),
    );

    let panels = list(&model, "panels");
    let caption = |panel: &str| {
        let caption = panels
            .iter()
            .find(|p| text(p, "id") == panel)
            .map_or("", |p| text(p, "caption"));
        if panels.len() > 1 && !caption.is_empty() {
            format!("{caption} ")
        } else {
            String::new()
        }
    };
    rows.fold = Some("Coordinates");
    for p in list(&model, "points")
        .iter()
        .filter(|p| p.get("of").is_none())
    {
        let (id, name) = (text(p, "id"), text(p, "name"));
        let name = format!("{}{name}", caption(text(p, "panel")));
        for axis in ["x", "y"] {
            rows.number(
                &format!("at:{axis}:{id}"),
                &format!("{name} {axis}"),
                number(p, axis).unwrap_or(0.),
            );
        }
    }
    rows.fold = Some("Panels");
    for (at, panel) in panels.iter().enumerate() {
        let id = text(panel, "id");
        rows.text(
            &format!("caption:{id}"),
            &tf(Key::PanelCaption, &[("n", &(at + 1))]),
            text(panel, "caption"),
        );
        if at > 0 {
            rows.number(
                &format!("shift:{id}"),
                &tf(Key::PanelShift, &[("n", &(at + 1))]),
                number(panel, "shift").unwrap_or(0.),
            );
        }
    }
    rows.fields
}

/// A thickness chosen in the Style: Normal, a TikZ name, or in pt.
fn thickness(chosen: &str, was: Option<&Thickness>) -> Option<Option<Value>> {
    Some(match chosen {
        "" => None,
        "pt" => Some(json!(match was {
            Some(Thickness::Pt(pt)) => *pt,
            Some(Thickness::Named(name)) => match name.as_str() {
                "ultra thin" => 0.1,
                "very thin" => 0.2,
                "semithick" => 0.6,
                "thick" => 0.8,
                "very thick" => 1.2,
                "ultra thick" => 1.6,
                _ => 0.4,
            },
            None => 1.,
        })),
        name if WIDTHS.contains(&name) => Some(json!(name)),
        _ => return None,
    })
}

/// A coordinate or a panel's field typed with nothing selected.
fn overview(drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
    let mut model = normalised(drawing.model());
    let mut parts = field.splitn(3, ':');
    let done = match (parts.next(), parts.next(), parts.next(), value) {
        (Some("at"), Some(axis @ ("x" | "y")), Some(id), FieldValue::Number(n)) => {
            find_mut(&mut model, "points", id)
                .filter(|p| p.get("of").is_none())
                .map(|p| set(p, axis, Some(json!(in_reach(*n, false)))))
                .is_some()
        }
        (Some("caption"), Some(id), None, FieldValue::Text(typed)) => {
            find_mut(&mut model, "panels", id)
                .map(|p| set(p, "caption", (!typed.is_empty()).then(|| json!(typed))))
                .is_some()
        }
        (Some("shift"), Some(id), None, FieldValue::Number(shift)) => {
            find_mut(&mut model, "panels", id)
                .map(|p| set(p, "shift", Some(json!(in_reach(*shift, false)))))
                .is_some()
        }
        _ => false,
    };
    if done {
        drawing.set_model(model);
    }
    done
}

#[allow(
    clippy::float_cmp,
    reason = "exactly the default is left out of the Style"
)]
pub(super) fn set_style(drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
    if field.contains(':') {
        return overview(drawing, field, value);
    }
    let style = read_style(drawing.style());
    // `Some(None)` takes the key away, as 2.8's undefined does
    let change: Option<(&str, Option<Value>)> = match (field, value) {
        ("scale", FieldValue::Number(s)) if (0.2..=5.).contains(s) => {
            Some(("scale", Some(json!(s))))
        }
        ("grid", FieldValue::Text(g)) => g
            .parse::<f64>()
            .ok()
            .filter(|g| GRIDS.contains(g))
            .map(|g| ("grid", Some(json!(g)))),
        ("tips", FieldValue::Text(t)) if TIPS.contains(&t.as_str()) && t != "none" => {
            Some(("tips", Some(json!(t))))
        }
        ("tipSize", FieldValue::Number(s)) if *s > 0. && *s <= 5. => {
            Some(("tipSize", (*s != 1.).then(|| json!(s))))
        }
        // Normal is null, not left out: a Style with no vector thickness is a pre-2.0 drawing's,
        // whose new vectors are very thick
        ("vectorWidth", FieldValue::Text(w)) => thickness(w, style.vector_width.as_ref())
            .map(|w| ("vectorWidth", Some(w.unwrap_or(Value::Null)))),
        ("vectorWidthPt", FieldValue::Number(w)) if *w > 0. && *w <= 20. => {
            Some(("vectorWidth", Some(json!(w))))
        }
        ("width", FieldValue::Text(w)) => thickness(w, style.width.as_ref()).map(|w| ("width", w)),
        ("widthPt", FieldValue::Number(w)) if *w > 0. && *w <= 20. => {
            Some(("width", Some(json!(w))))
        }
        ("colour", FieldValue::Text(c)) => {
            let c = c.trim();
            (c.is_empty() || crate::studios::kit::is_colour(c))
                .then(|| ("colour", (!c.is_empty()).then(|| json!(c))))
        }
        ("pointSize", FieldValue::Number(s)) if *s > 0. && *s <= 20. => {
            Some(("pointSize", (*s != 2.).then(|| json!(s))))
        }
        ("notation", FieldValue::Text(n)) if NOTATIONS.iter().any(|known| known.0 == n) => {
            Some(("notation", (n != "bold").then(|| json!(n))))
        }
        _ => None,
    };
    let Some((key, value)) = change else {
        return false;
    };
    let mut raw = drawing.style().clone();
    match value {
        Some(value) => {
            raw.insert(key.to_owned(), value);
        }
        None => {
            raw.shift_remove(key);
        }
    }
    drawing.set_style(raw);
    true
}
