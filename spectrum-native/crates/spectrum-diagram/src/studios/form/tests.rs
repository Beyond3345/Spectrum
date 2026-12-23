//! The Form frame checked: 2.8's own checks ported (`mohr.check.ts`, `fluids.check.ts`,
//! `maths.check.ts`), and its code compared byte for byte with what 2.8 wrote (its starters' own
//! files, and `tests/fixtures/form.json`, written by 2.8's code through
//! `tests/fixtures/dump/form.ts`).

mod conics;
mod fluids;
mod frame;
mod maths;
mod mohr;

use super::presets::{Drawn, preset_for};
use super::*;
use crate::studios::kit::P;
use crate::studios::kit::labels::clashes;
use serde_json::{Map, Value, json};
use spectrum_ui::i18n::{Locale, Message};

/// A preset's picture for its own values with `more` over them, in a style.
fn draw(preset: &str, more: &Value, style: &Value) -> Drawn {
    let preset = preset_for(preset).unwrap();
    let style = style.as_object().cloned().unwrap_or_default();
    let values = preset.values_of(&Value::Object(preset.values.with(more).0));
    (preset.draw)(&values, &style)
}

fn body(preset: &str, more: &Value, style: &Value) -> String {
    draw(preset, more, style).code.body
}

/// A drawing of a preset as a new file has it, with `more` over its values.
fn drawing(preset: &str, more: &Value, style: &Value) -> Drawing {
    let mut model = empty_model(preset).unwrap();
    for (key, value) in more.as_object().into_iter().flatten() {
        model["values"][key] = value.clone();
    }
    Drawing::new(
        DiagramLanguage::Tikz,
        Some("form"),
        style.as_object().cloned().unwrap_or_default(),
        model,
        &[],
    )
}

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs().max(1.),
        "{what}: expected {expected}, got {actual}"
    );
}

fn round(v: f64, places: i32) -> f64 {
    let by = 10f64.powi(places);
    crate::format::js_round(v * by) / by
}

/// No label touches what's drawn or another label.
fn clear(drawn: &Drawn, what: &str) {
    let labels: Vec<_> = drawn
        .labels
        .iter()
        .map(|l| (l.clone(), P::default()))
        .collect();
    assert_eq!(
        clashes(&labels, &drawn.shapes),
        Vec::<String>::new(),
        "{what}"
    );
}

fn count(text: &str, part: &str) -> usize {
    text.matches(part).count()
}

fn style(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

#[test]
fn the_starters_are_written_as_2_8_wrote_them() {
    for id in STRUCTURES.iter().chain(&MATHS) {
        let starter = crate::catalogue::starter(id).unwrap();
        let read = crate::format::read_diagram_file(starter.file_text().unwrap());
        let drawing = starter.drawing().unwrap();
        assert_eq!(preset_id(&drawing), Some(*id));
        assert!(draws(&drawing), "{id}");
        let code = to_code(&drawing, &[]).unwrap();
        assert_eq!(crate::format::tikz_document(&code, ""), read.code, "{id}");
        // a new drawing is the starter's own
        assert_eq!(drawing.model(), &empty_model(id).unwrap(), "{id}");
        let defaults = ComposerDefaults::default();
        assert_eq!(
            drawing.style(),
            &new_style(&defaults, drawing.model()),
            "{id}"
        );
        let saved = version(&drawing).max(crate::studio::frame_version(&drawing));
        assert_eq!(saved, read.drawing.unwrap().version(), "{id}");
    }
}

/// But for thirteen cases of diagram-b-21 and diagram-b-22 (a typed stress's figures, the wall it spills
/// over, both ends open, a body as dense as the liquid),
/// which hold what 3.1 writes instead.
#[test]
fn every_case_2_8_wrote_is_written_the_same() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../../tests/fixtures/form.json")).unwrap();
    assert!(cases.len() > 300, "{} cases", cases.len());
    let mut wrong = Vec::new();
    for case in &cases {
        let preset = preset_for(case["preset"].as_str().unwrap()).unwrap();
        let values = preset.values_of(&case["values"]);
        let drawn = (preset.draw)(&values, &style(&case["style"])).code;
        let same = drawn.body == case["body"].as_str().unwrap()
            && json!(drawn.packages) == case["packages"]
            && json!(drawn.libraries) == case["libraries"];
        if !same {
            wrong.push((case, drawn));
        }
    }
    if let Some((case, drawn)) = wrong.first() {
        let expected = case["body"].as_str().unwrap();
        let line = expected
            .lines()
            .zip(drawn.body.lines())
            .find(|(a, b)| a != b)
            .map_or_else(
                || "the lines agree: packages, libraries or the length differ".into(),
                |(a, b)| format!("2.8:  {a}\nhere: {b}"),
            );
        panic!(
            "{} of {} cases differ; the first is {} with {} in {}:\n{line}",
            wrong.len(),
            cases.len(),
            case["preset"],
            case["values"],
            case["style"]
        );
    }
}

/// Every word a preset shows has a `diagram::form` key, so it shows in the UI's language; the
/// symbols, units and numbers stay as they are.
#[test]
fn every_preset_label_has_a_key() {
    let symbols = ["σx", "σy", "σz", "τxy", "g", "a", "b", "m", "cm", "mm"];
    let has_key = |en: &str| {
        symbols.contains(&en)
            || (en.starts_with('a') && en.chars().count() == 3)
            || en.parse::<f64>().is_ok()
            || Key::ALL.iter().any(|k| k.text(Locale::EnAu) == en)
            || venn::Key::ALL.iter().any(|k| k.text(Locale::EnAu) == en)
    };
    let mut missing = Vec::new();
    for id in STRUCTURES.iter().chain(&MATHS) {
        let preset = preset_for(id).unwrap();
        for field in &preset.fields {
            let mut words = vec![field.label.as_str()];
            words.extend(field.group);
            words.extend(field.args.iter().map(|(_, v)| v.as_str()));
            if let Kind::Choice(options) = &field.kind {
                words.extend(options.iter().map(|(_, label)| label.as_str()));
            }
            missing.extend(words.into_iter().filter(|w| !has_key(w)));
        }
    }
    for (_, label, choices) in CONVENTIONS {
        let words = std::iter::once(label).chain(choices.iter().map(|c| c.1));
        missing.extend(words.filter(|w| !w.is_empty() && !has_key(w)));
    }
    assert!(missing.is_empty(), "no form key for {missing:?}");
}
