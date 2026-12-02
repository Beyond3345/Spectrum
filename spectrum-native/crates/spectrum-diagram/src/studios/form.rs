//! The Form frame (2.8's Form mode): figures worked out from a few fields. Structures & Mechanics
//! shows Mohr's circle and the fluid statics presets, Maths & Geometry the conic section and the
//! linear transformation; both studios hand a `form` drawing to this module (session 9d).
//!
//! A form's model is 2.8's `{ preset, values }`; its code is computed from the values, so what is
//! typed into the code is kept as the difference from the form's own picture
//! ([`crate::studios::kit::handwork`]) and the canvas shows the figure read back from the TikZ the
//! preset writes ([`canvas`]).

#![allow(
    dead_code,
    reason = "the Structures and Maths studios call this at integration; the presets' numbers are read by the checks"
)]
#![allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::manual_midpoint,
    reason = "the formulae keep the letters and the arithmetic the course's notes and 2.8's code give them"
)]

mod canvas;
mod conic;
mod conic_drawing;
mod floating;
mod gate;
mod manometer;
mod mohr;
mod plane;
mod presets;
mod tank;
mod transformation;
mod writer;

use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::i18n::{t, tf};
use crate::scene::{GridSpec, Pt, Scene};
use crate::studio::{
    ComposerDefaults, Field, FieldKind, FieldValue, ParseError, Parsed, RawBlock, StudioError,
};
use crate::studios::kit::P;
use crate::studios::kit::handwork::{hand_edits, picture_of, with_hand_edits};
use presets::{Kind, Preset, preset_for};
use serde_json::{Map, Value, json};
use spectrum_ui::i18n::{Locale, Message, diagram::form::Key, fill};
use std::fmt::Display;

/// `en`'s words in the UI's locale: the `K` key whose en-AU words they are; words with no key
/// (a symbol, a unit) show as they are.
pub(crate) fn words<K: Message>(en: &str) -> &str {
    // ponytail: a scan of K::ALL per label; a map per area if it ever shows in a profile
    K::ALL
        .iter()
        .find(|k| k.text(Locale::EnAu) == en)
        .map_or(en, |k| crate::i18n::t(*k))
}

/// A preset field's label in the UI's locale, its `{name}`s filled.
fn label_of(field: &presets::FormField) -> String {
    let args: Vec<(&str, &str)> = field
        .args
        .iter()
        .map(|(name, value)| (*name, words::<Key>(value)))
        .collect();
    let args: Vec<(&str, &dyn Display)> = args
        .iter()
        .map(|(name, value)| (*name, value as &dyn Display))
        .collect();
    fill(words::<Key>(&field.label), &args)
}

/// The presets on Structures & Mechanics' Mohr's Circle and Fluid Statics sub-tabs.
pub(crate) const STRUCTURES: [&str; 5] = ["mohr", "gate", "manometer", "tank", "floating"];
/// The presets on Maths & Geometry's Conics & Warp sub-tab.
pub(crate) const MATHS: [&str; 3] = ["conic", "transformation", "venn"];

fn preset_of(drawing: &Drawing) -> Option<&'static Preset> {
    if drawing.mode() != "form" {
        return None;
    }
    preset_for(drawing.model().get("preset")?.as_str()?)
}

/// A `form` drawing's preset, when this build has it.
pub(crate) fn preset_id(drawing: &Drawing) -> Option<&str> {
    preset_of(drawing).map(|preset| preset.id)
}

/// The preset's name, as 2.8 has it.
pub(crate) fn label(preset: &str) -> Option<&'static str> {
    preset_for(preset).map(|preset| preset.label)
}

/// A new drawing's model: the preset with its own values, in 2.8's order.
pub(crate) fn empty_model(preset: &str) -> Option<Value> {
    let preset = preset_for(preset)?;
    Some(json!({ "preset": preset.id, "values": preset.values.0 }))
}

/// A new form drawing's style: the conventions its preset uses, as Settings › Diagram composer
/// has them now.
pub(crate) fn new_style(defaults: &ComposerDefaults, model: &Value) -> Map<String, Value> {
    let conventions = model
        .get("preset")
        .and_then(Value::as_str)
        .and_then(preset_for)
        .map_or(&[][..], |preset| preset.conventions);
    conventions
        .iter()
        .filter_map(|key| {
            let value = match *key {
                "moments" => Value::from(defaults.moments.as_str()),
                "mohrShear" => Value::from(defaults.mohr_shear.as_str()),
                "siUnits" => Value::from(defaults.si_units),
                _ => return None,
            };
            Some(((*key).to_owned(), value))
        })
        .collect()
}

fn values_of(drawing: &Drawing) -> &Value {
    drawing.model().get("values").unwrap_or(&Value::Null)
}

/// 5 for a preset new in 2.5 or a field added since set to something of its own, else 1.
pub(crate) fn version(drawing: &Drawing) -> u8 {
    match preset_of(drawing) {
        Some(preset) if preset.needs_version5(values_of(drawing)) => 5,
        _ => 1,
    }
}

pub(crate) fn draws(drawing: &Drawing) -> bool {
    drawing.language() == DiagramLanguage::Tikz && preset_of(drawing).is_some()
}

/// The picture the form's values write, by themselves.
fn own_code(drawing: &Drawing) -> Result<DiagramCode, StudioError> {
    let preset = preset_of(drawing).ok_or_else(|| {
        let name = drawing
            .model()
            .get("preset")
            .and_then(Value::as_str)
            .unwrap_or("?");
        StudioError::Unsupported(tf(Key::NoSuchForm, &[("name", &name)]))
    })?;
    Ok((preset.draw)(&preset.values_of(values_of(drawing)), drawing.style()).code)
}

/// The form's picture, with the hand-written lines put back.
pub(crate) fn to_code(drawing: &Drawing, raw: &[RawBlock]) -> Result<DiagramCode, StudioError> {
    let mut code = own_code(drawing)?;
    let own = picture_of(&code.body);
    let edited = with_hand_edits(&own, raw);
    if edited != own {
        code.body = edited;
    }
    Ok(code)
}

/// Code typed over a form: Venn reads circles/regions back into `values`; every other form keeps
/// its fields and saves what was typed as the difference from its own picture.
pub(crate) fn parse(picture: &str, current: Option<&Drawing>) -> Result<Parsed, ParseError> {
    let current = current.ok_or_else(|| ParseError::new(t(Key::FormFromGallery)))?;
    if preset_id(current) == Some(crate::studios::venn::PRESET) {
        let typed = picture_of(picture);
        let parsed = crate::studios::venn::parse(&typed);
        let own = crate::studios::venn::code(&parsed.values);
        return Ok(Parsed {
            model: parsed.values.model(),
            style: None,
            raw: hand_edits(&picture_of(&own.body), &typed),
        });
    }
    let own = own_code(current).map_err(|error| ParseError::new(error.to_string()))?;
    Ok(Parsed {
        model: current.model().clone(),
        style: None,
        raw: hand_edits(&picture_of(&own.body), picture),
    })
}

/// Click on a Venn drawing toggles the region at `at` (y down in the scene, y up in Venn's geometry).
pub(crate) fn toggle_venn(drawing: &mut Drawing, at: Pt) -> bool {
    if preset_id(drawing) != Some(crate::studios::venn::PRESET) {
        return false;
    }
    let mut values = crate::studios::venn::Values::of_model(drawing.model());
    let point = P::new(f64::from(at.x), -f64::from(at.y));
    if crate::studios::venn::toggle_region_at(&mut values, point).is_none() {
        return false;
    }
    drawing.set_model(values.model());
    true
}

/// The figure as the canvas shows it: read back from the TikZ its preset writes.
pub(crate) fn scene(drawing: &Drawing) -> Scene {
    own_code(drawing).map_or_else(|_| Scene::default(), |code| canvas::scene(&code.body))
}

/// A form's figure is in centimetres: dots every half, marks every one.
pub(crate) fn grid(_drawing: &Drawing) -> GridSpec {
    GridSpec {
        unit: 40.,
        snap: 0.25,
        dots: 0.5,
        major: Some(1.),
        origin: false,
    }
}

const STYLE: &str = "style:";

/// A convention's key, its label and its choices (an empty one fills the row).
type Convention = (
    &'static str,
    &'static str,
    [(&'static str, &'static str); 3],
);

/// The drawing's conventions (2.8's Style menu): those its style has, changed for it alone.
const CONVENTIONS: [Convention; 2] = [
    (
        "moments",
        "Bending moment diagrams",
        [
            ("tension", "Tension side"),
            ("positive", "Positive up"),
            ("", ""),
        ],
    ),
    (
        "mohrShear",
        "Shear axis",
        [
            ("down", "τ positive downward"),
            ("clockwise-above", "Clockwise above"),
            ("up", "τ positive upward"),
        ],
    ),
];

fn options(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .filter(|(value, _)| !value.is_empty())
        .map(|(value, label)| ((*value).to_owned(), words::<Key>(label).to_owned()))
        .collect()
}

/// The preset's fields that show for the drawing's values, in order, then its conventions.
pub(crate) fn fields(drawing: &Drawing) -> Vec<Field> {
    let Some(preset) = preset_of(drawing) else {
        return Vec::new();
    };
    let values = preset.values_of(values_of(drawing));
    let mut out: Vec<Field> = preset
        .fields
        .iter()
        .filter(|field| field.is_shown(&values))
        .map(|field| {
            let label = label_of(field);
            let (label, kind, value) = match &field.kind {
                Kind::Number { unit, .. } => (
                    if unit.is_empty() {
                        label
                    } else {
                        format!("{label} ({unit})")
                    },
                    FieldKind::Number,
                    FieldValue::Number(values.num(&field.key)),
                ),
                Kind::Text => (
                    label,
                    FieldKind::Text,
                    FieldValue::Text(values.text(&field.key)),
                ),
                Kind::Choice(choices) => (
                    label,
                    FieldKind::Choice(
                        choices
                            .iter()
                            .map(|(value, label)| (value.clone(), words::<Key>(label).to_owned()))
                            .collect(),
                    ),
                    FieldValue::Text(values.text(&field.key)),
                ),
                Kind::Switch => (
                    label,
                    FieldKind::Toggle,
                    FieldValue::On(values.on(&field.key)),
                ),
            };
            Field {
                id: field.key.clone(),
                label,
                kind,
                value,
                fold: field.group.map(words::<Key>),
            }
        })
        .collect();
    let style = drawing.style();
    for (key, label, choices) in CONVENTIONS {
        if let Some(value) = style.get(key) {
            out.push(Field {
                id: format!("{STYLE}{key}"),
                label: words::<Key>(label).to_owned(),
                kind: FieldKind::Choice(options(&choices)),
                value: FieldValue::Text(value.as_str().unwrap_or_default().to_owned()),
                fold: None,
            });
        }
    }
    // a drawing from before the switch has no siUnits key, and writes units as typed until it's
    // turned on
    if preset.conventions.contains(&"siUnits") {
        out.push(Field {
            id: format!("{STYLE}siUnits"),
            label: t(Key::SiUnits).to_owned(),
            kind: FieldKind::Toggle,
            value: FieldValue::On(style.get("siUnits") == Some(&Value::Bool(true))),
            fold: None,
        });
    }
    out
}

/// A whole number as JSON keeps one, so `3` stays `3`.
fn number(n: f64) -> Value {
    #[allow(clippy::cast_possible_truncation, reason = "whole and far inside i64")]
    if n.fract() == 0. && n.abs() < 9e15 {
        Value::from(n as i64)
    } else {
        Value::from(n)
    }
}

fn set_style(drawing: &mut Drawing, key: &str, value: &FieldValue) -> bool {
    let written = match (key, value) {
        ("siUnits", FieldValue::On(on)) => Value::from(*on),
        (_, FieldValue::Text(word)) => {
            let known = CONVENTIONS
                .iter()
                .any(|(k, _, choices)| *k == key && choices.iter().any(|(v, _)| v == word));
            if !known || word.is_empty() {
                return false;
            }
            Value::from(word.as_str())
        }
        _ => return false,
    };
    let mut style = drawing.style().clone();
    style.insert(key.to_owned(), written);
    drawing.set_style(style);
    true
}

/// A field of the form set, as 2.8's frame set one: `model.values[key]`. `false`: the value isn't
/// one the field takes (a number out of its range, a choice it doesn't offer).
pub(crate) fn set_field(drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
    if let Some(key) = field.strip_prefix(STYLE) {
        return set_style(drawing, key, value);
    }
    let Some(form_field) = preset_of(drawing).and_then(|preset| preset.field(field)) else {
        return false;
    };
    let written = match (&form_field.kind, value) {
        (Kind::Number { .. }, FieldValue::Number(n)) if n.is_finite() => number(*n),
        (Kind::Text | Kind::Choice(_), FieldValue::Text(text)) => Value::from(text.as_str()),
        (Kind::Switch, FieldValue::On(on)) => Value::from(*on),
        _ => return false,
    };
    if !form_field.takes(&written) {
        return false;
    }
    let mut model = drawing.model().clone();
    let Some(map) = model.as_object_mut() else {
        return false;
    };
    let values = map
        .entry("values")
        .or_insert_with(|| Value::Object(Map::new()));
    if !values.is_object() {
        *values = Value::Object(Map::new());
    }
    if let Some(values) = values.as_object_mut() {
        values.insert(field.to_owned(), written);
    }
    drawing.set_model(model);
    true
}

#[cfg(test)]
mod tests;
