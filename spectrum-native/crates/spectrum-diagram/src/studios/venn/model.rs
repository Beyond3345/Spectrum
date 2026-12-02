//! The Venn diagram's model (2.8's `form/venn.ts`): the form's `{ preset, values }` as 2.8 saves
//! it, the regions the drawing has, the inspector's fields, and the shading and count of every
//! region, which is what the canvas edits when a region is clicked.

#![allow(
    clippy::struct_excessive_bools,
    clippy::similar_names,
    reason = "2.8's form has one switch and one text for each of the eight regions"
)]

use crate::i18n::{t, tf, words};
use crate::studio::{Field, FieldKind, FieldValue};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use spectrum_ui::i18n::diagram::venn::Key as K;

pub(crate) const PRESET: &str = "venn";
pub(crate) const LABEL: &str = "Venn diagram";

/// The shading colours a drawing takes, as 2.8's Style menu offers them: `(xcolor expression, name)`.
pub(crate) const SHADES: [(&str, &str); 4] = [
    ("black!20", "Grey"),
    ("blue!25", "Blue"),
    ("red!25", "Red"),
    ("green!30", "Green"),
];

/// The regions, in the form's order: `(mask, its name in the fields)`.
pub(crate) const REGIONS: [(u32, &str); 8] = [
    (1, "A only"),
    (2, "B only"),
    (4, "C only"),
    (3, "A and B only"),
    (5, "A and C only"),
    (6, "B and C only"),
    (7, "A, B and C"),
    (0, "outside every set"),
];

/// A drawing's values, in the order 2.8 writes them: the sets, their names, the universal set and
/// its name, the shading, then each region's shading and text in [`REGIONS`]' order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Values {
    /// `"2"` or `"3"`.
    pub sets: String,
    pub a: String,
    pub b: String,
    pub c: String,
    pub universe: bool,
    pub u: String,
    pub shade: String,
    pub shade1: bool,
    pub text1: String,
    pub shade2: bool,
    pub text2: String,
    pub shade4: bool,
    pub text4: String,
    pub shade3: bool,
    pub text3: String,
    pub shade5: bool,
    pub text5: String,
    pub shade6: bool,
    pub text6: String,
    pub shade7: bool,
    pub text7: String,
    pub shade0: bool,
    pub text0: String,
}

impl Default for Values {
    /// A new drawing: two sets named `$A$` and `$B$`, `$C$` kept for the third, the universal set
    /// `$U$` drawn in grey, and A and B's lens shaded.
    fn default() -> Self {
        Self {
            sets: "2".into(),
            a: "$A$".into(),
            b: "$B$".into(),
            c: "$C$".into(),
            universe: true,
            u: "$U$".into(),
            shade: "black!20".into(),
            shade1: false,
            text1: String::new(),
            shade2: false,
            text2: String::new(),
            shade4: false,
            text4: String::new(),
            shade3: true,
            text3: String::new(),
            shade5: false,
            text5: String::new(),
            shade6: false,
            text6: String::new(),
            shade7: false,
            text7: String::new(),
            shade0: false,
            text0: String::new(),
        }
    }
}

/// A value as typed into a field: the kind the field takes, or the preset's own (2.8's `valueFor`).
fn text_of(values: &Map<String, Value>, key: &str, out: &mut String) {
    if let Some(text) = values.get(key).and_then(Value::as_str) {
        text.clone_into(out);
    }
}

fn choice_of(values: &Map<String, Value>, key: &str, options: &[&str], out: &mut String) {
    if let Some(text) = values.get(key).and_then(Value::as_str)
        && options.contains(&text)
    {
        text.clone_into(out);
    }
}

fn on_of(values: &Map<String, Value>, key: &str, out: &mut bool) {
    if let Some(on) = values.get(key).and_then(Value::as_bool) {
        *out = on;
    }
}

impl Values {
    /// A drawing's values from its model: each field's as typed when it's the kind the field takes,
    /// the preset's own otherwise, and a field this build doesn't know dropped, as 2.8's `valuesOf`.
    pub(crate) fn of_model(model: &Value) -> Self {
        let empty = Map::new();
        let values = model
            .get("values")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let mut out = Self::default();
        choice_of(values, "sets", &["2", "3"], &mut out.sets);
        text_of(values, "a", &mut out.a);
        text_of(values, "b", &mut out.b);
        text_of(values, "c", &mut out.c);
        on_of(values, "universe", &mut out.universe);
        text_of(values, "u", &mut out.u);
        let shades: Vec<&str> = SHADES.iter().map(|(value, _)| *value).collect();
        choice_of(values, "shade", &shades, &mut out.shade);
        on_of(values, "shade1", &mut out.shade1);
        text_of(values, "text1", &mut out.text1);
        on_of(values, "shade2", &mut out.shade2);
        text_of(values, "text2", &mut out.text2);
        on_of(values, "shade4", &mut out.shade4);
        text_of(values, "text4", &mut out.text4);
        on_of(values, "shade3", &mut out.shade3);
        text_of(values, "text3", &mut out.text3);
        on_of(values, "shade5", &mut out.shade5);
        text_of(values, "text5", &mut out.text5);
        on_of(values, "shade6", &mut out.shade6);
        text_of(values, "text6", &mut out.text6);
        on_of(values, "shade7", &mut out.shade7);
        text_of(values, "text7", &mut out.text7);
        on_of(values, "shade0", &mut out.shade0);
        text_of(values, "text0", &mut out.text0);
        out
    }

    /// The model a new drawing starts with: `{ preset, values }`, in 2.8's key order.
    pub(crate) fn model(&self) -> Value {
        json!({ "preset": PRESET, "values": self })
    }

    /// Whether the drawing has a third set.
    pub(crate) fn three(&self) -> bool {
        self.sets == "3"
    }

    /// The sets the drawing has: 2 or 3.
    pub(crate) fn sets(&self) -> usize {
        if self.three() { 3 } else { 2 }
    }

    /// A region the drawing has: one of the two sets' unless there are three, outside only with the
    /// universal set.
    pub(crate) fn has_region(&self, mask: u32) -> bool {
        if mask == 0 {
            self.universe
        } else {
            self.three() || mask < 4
        }
    }

    /// Whether the region is shaded.
    pub(crate) fn shaded(&self, mask: u32) -> bool {
        match mask {
            1 => self.shade1,
            2 => self.shade2,
            4 => self.shade4,
            3 => self.shade3,
            5 => self.shade5,
            6 => self.shade6,
            7 => self.shade7,
            _ => self.shade0,
        }
    }

    /// Shades a region, or lifts its shading; `false` for a mask that isn't a region's.
    pub(crate) fn set_shaded(&mut self, mask: u32, on: bool) -> bool {
        match mask {
            1 => self.shade1 = on,
            2 => self.shade2 = on,
            4 => self.shade4 = on,
            3 => self.shade3 = on,
            5 => self.shade5 = on,
            6 => self.shade6 = on,
            7 => self.shade7 = on,
            0 => self.shade0 = on,
            _ => return false,
        }
        true
    }

    /// The count or text in a region; empty for none.
    pub(crate) fn text(&self, mask: u32) -> &str {
        match mask {
            1 => &self.text1,
            2 => &self.text2,
            4 => &self.text4,
            3 => &self.text3,
            5 => &self.text5,
            6 => &self.text6,
            7 => &self.text7,
            _ => &self.text0,
        }
    }

    /// The field a region's count is kept in.
    fn text_slot(&mut self, mask: u32) -> Option<&mut String> {
        Some(match mask {
            1 => &mut self.text1,
            2 => &mut self.text2,
            4 => &mut self.text4,
            3 => &mut self.text3,
            5 => &mut self.text5,
            6 => &mut self.text6,
            7 => &mut self.text7,
            0 => &mut self.text0,
            _ => return None,
        })
    }

    /// Sets a region's count or text; `false` for a mask that isn't a region's.
    pub(crate) fn set_text(&mut self, mask: u32, text: &str) -> bool {
        let Some(slot) = self.text_slot(mask) else {
            return false;
        };
        text.clone_into(slot);
        true
    }

    /// The regions the drawing has, each named by its sets' names as `name_of` shows them (the letter
    /// when a name is empty), for the inspector's table: `(mask, name)`, in the form's order.
    pub(crate) fn regions(&self, name_of: impl Fn(&str) -> String) -> Vec<(u32, String)> {
        let names: Vec<String> = ["a", "b", "c"]
            .iter()
            .enumerate()
            .map(|(i, key)| {
                let tex = match *key {
                    "a" => self.a.trim(),
                    "b" => self.b.trim(),
                    _ => self.c.trim(),
                };
                let named = name_of(tex);
                if named.is_empty() {
                    ["A", "B", "C"].get(i).copied().unwrap_or("A").to_owned()
                } else {
                    named
                }
            })
            .collect();
        let sets = self.sets();
        REGIONS
            .iter()
            .filter(|(mask, _)| self.has_region(*mask))
            .map(|(mask, _)| {
                let inside: Vec<&str> = names
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .map(|(_, name)| name.as_str())
                    .collect();
                let list = match inside[..] {
                    [] => return (*mask, t(K::Outside).to_owned()),
                    [one] => one.to_owned(),
                    [a, b] => tf(K::RegionTwo, &[("a", &a), ("b", &b)]),
                    [a, b, c, ..] => tf(K::RegionThree, &[("a", &a), ("b", &b), ("c", &c)]),
                };
                let name = if inside.len() < sets {
                    tf(K::RegionOnly, &[("list", &list)])
                } else {
                    list
                };
                (*mask, name)
            })
            .collect()
    }
}

fn field(id: &str, label: &str, kind: FieldKind, value: FieldValue) -> Field {
    Field {
        id: id.to_owned(),
        label: words::<K>(label).to_owned(),
        kind,
        value,
        fold: None,
    }
}

fn options(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(value, label)| ((*value).to_owned(), words::<K>(label).to_owned()))
        .collect()
}

/// The inspector's rows: the sets, the names, the universal set, the shading, then each region's
/// switch and count for the regions the drawing has.
pub(crate) fn fields(values: &Values) -> Vec<Field> {
    let mut out = vec![
        field(
            "sets",
            "Sets",
            FieldKind::Choice(options(&[("2", "Two"), ("3", "Three")])),
            FieldValue::Text(values.sets.clone()),
        ),
        field(
            "a",
            "First set’s name (A)",
            FieldKind::Text,
            FieldValue::Text(values.a.clone()),
        ),
        field(
            "b",
            "Second set’s name (B)",
            FieldKind::Text,
            FieldValue::Text(values.b.clone()),
        ),
    ];
    if values.three() {
        out.push(field(
            "c",
            "Third set’s name (C)",
            FieldKind::Text,
            FieldValue::Text(values.c.clone()),
        ));
    }
    out.push(field(
        "universe",
        "Draw the universal set",
        FieldKind::Toggle,
        FieldValue::On(values.universe),
    ));
    if values.universe {
        out.push(field(
            "u",
            "Its name",
            FieldKind::Text,
            FieldValue::Text(values.u.clone()),
        ));
    }
    out.push(field(
        "shade",
        "Shading",
        FieldKind::Choice(options(&SHADES)),
        FieldValue::Text(values.shade.clone()),
    ));
    for (mask, name) in REGIONS {
        if !values.has_region(mask) {
            continue;
        }
        out.push(field(
            &format!("shade{mask}"),
            &tf(K::Shade, &[("name", &words::<K>(name))]),
            FieldKind::Toggle,
            FieldValue::On(values.shaded(mask)),
        ));
        out.push(field(
            &format!("text{mask}"),
            &tf(K::CountIn, &[("name", &words::<K>(name))]),
            FieldKind::Text,
            FieldValue::Text(values.text(mask).to_owned()),
        ));
    }
    out
}

/// A field of the form set, as 2.8's frame set one: `model.values[key]`. `false`: the value isn't
/// one the field takes (a set count it doesn't offer, a shading that isn't a colour it writes).
pub(crate) fn set_field(values: &mut Values, id: &str, value: &FieldValue) -> bool {
    match (id, value) {
        ("sets", FieldValue::Text(word)) if ["2", "3"].contains(&word.as_str()) => {
            values.sets.clone_from(word);
        }
        ("a", FieldValue::Text(text)) => values.a.clone_from(text),
        ("b", FieldValue::Text(text)) => values.b.clone_from(text),
        ("c", FieldValue::Text(text)) => values.c.clone_from(text),
        ("u", FieldValue::Text(text)) => values.u.clone_from(text),
        ("universe", FieldValue::On(on)) => values.universe = *on,
        ("shade", FieldValue::Text(word)) if SHADES.iter().any(|(shade, _)| shade == word) => {
            values.shade.clone_from(word);
        }
        (id, FieldValue::On(on)) if id.starts_with("shade") => {
            let Ok(mask) = id["shade".len()..].parse::<u32>() else {
                return false;
            };
            return values.set_shaded(mask, *on);
        }
        (id, FieldValue::Text(text)) if id.starts_with("text") => {
            let Ok(mask) = id["text".len()..].parse::<u32>() else {
                return false;
            };
            return values.set_text(mask, text);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
impl Values {
    /// These values with some changed, for a check.
    pub(crate) fn with(&self, more: &Value) -> Self {
        let mut map = match serde_json::to_value(self) {
            Ok(Value::Object(map)) => map,
            _ => Map::new(),
        };
        for (key, value) in more.as_object().into_iter().flatten() {
            map.insert(key.clone(), value.clone());
        }
        serde_json::from_value(Value::Object(map)).unwrap_or_else(|_| self.clone())
    }
}
