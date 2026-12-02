//! The Form frame's presets (2.8's `form/presets.ts`): drawings Spectrum works out from what's
//! typed in a few fields. A preset brings its fields, the values a new drawing starts with and the
//! code those values write.

use crate::format::{DiagramCode, js_number};
use crate::studios::kit::labels::{Label, Shape};
use serde_json::{Map, Value};
use std::sync::{Arc, LazyLock};

/// A form's values as its code reads them, with JavaScript's coercions.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Values(pub Map<String, Value>);

impl Values {
    /// `Number(values[key])`.
    pub fn num(&self, key: &str) -> f64 {
        match self.0.get(key) {
            Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
            Some(Value::Bool(on)) => f64::from(u8::from(*on)),
            Some(Value::String(text)) if text.trim().is_empty() => 0.,
            Some(Value::String(text)) => text.trim().parse().unwrap_or(f64::NAN),
            _ => f64::NAN,
        }
    }

    /// `String(values[key])`.
    pub fn text(&self, key: &str) -> String {
        match self.0.get(key) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(n)) => js_number(n.as_f64().unwrap_or(f64::NAN)),
            Some(Value::Bool(on)) => on.to_string(),
            _ => "undefined".into(),
        }
    }

    /// `values[key] === true`.
    pub fn on(&self, key: &str) -> bool {
        self.0.get(key) == Some(&Value::Bool(true))
    }

    /// `values[key] === word`.
    pub fn is(&self, key: &str, word: &str) -> bool {
        self.0.get(key).and_then(Value::as_str) == Some(word)
    }

    /// These values with some changed, for a check.
    #[cfg(test)]
    pub fn with(&self, more: &Value) -> Self {
        let mut map = self.0.clone();
        for (key, value) in more.as_object().into_iter().flatten() {
            map.insert(key.clone(), value.clone());
        }
        Self(map)
    }
}

pub(crate) type Shown = Arc<dyn Fn(&Values) -> bool + Send + Sync>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    /// `unit`: shown after the label; empty for none.
    Number {
        unit: &'static str,
        min: f64,
        max: f64,
    },
    Text,
    /// `(value, label)`.
    Choice(Vec<(String, String)>),
    Switch,
}

#[derive(Clone)]
pub(crate) struct FormField {
    pub key: String,
    /// In en-AU words (a template's: `Column {i}`); the frame shows it in the UI's language.
    pub label: String,
    /// The label's `{name}`s and their values (en-AU words, or numbers).
    pub args: Vec<(&'static str, String)>,
    pub kind: Kind,
    /// Whether the frame shows the field for these values; none: always.
    pub shown: Option<Shown>,
    /// The fold it sits in with the fields of the same group next to it, as Names.
    pub group: Option<&'static str>,
    /// Added after 2.4 to a preset 2.4 had, so a value other than the preset's own makes the
    /// drawing file version 5.
    pub newer: bool,
}

impl FormField {
    fn new(key: &str, label: &str, kind: Kind) -> Self {
        Self {
            key: key.to_owned(),
            label: label.to_owned(),
            args: Vec::new(),
            kind,
            shown: None,
            group: None,
            newer: false,
        }
    }

    pub fn number(key: &str, label: &str, unit: &'static str, min: f64, max: f64) -> Self {
        Self::new(key, label, Kind::Number { unit, min, max })
    }

    pub fn text(key: &str, label: &str) -> Self {
        Self::new(key, label, Kind::Text)
    }

    pub fn choice(key: &str, label: &str, options: &[(&str, &str)]) -> Self {
        let options = options
            .iter()
            .map(|(value, label)| ((*value).to_owned(), (*label).to_owned()))
            .collect();
        Self::new(key, label, Kind::Choice(options))
    }

    pub fn switch(key: &str, label: &str) -> Self {
        Self::new(key, label, Kind::Switch)
    }

    #[must_use]
    pub fn shown(mut self, when: impl Fn(&Values) -> bool + Send + Sync + 'static) -> Self {
        self.shown = Some(Arc::new(when));
        self
    }

    /// Fills the label's `{name}` with `value`.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl ToString) -> Self {
        self.args.push((name, value.to_string()));
        self
    }

    #[must_use]
    pub fn grouped(mut self, group: &'static str) -> Self {
        self.group = Some(group);
        self
    }

    #[must_use]
    pub fn newer(mut self) -> Self {
        self.newer = true;
        self
    }

    pub fn is_shown(&self, values: &Values) -> bool {
        self.shown.as_ref().is_none_or(|shown| shown(values))
    }

    /// A value kept as the field's kind: a number in range, a choice it offers; anything else,
    /// the preset's own.
    fn value_for(&self, value: Option<&Value>, fallback: &Value) -> Value {
        let kept = match (&self.kind, value) {
            (Kind::Number { min, max, .. }, Some(Value::Number(n))) => {
                n.as_f64().is_some_and(|v| v >= *min && v <= *max)
            }
            (Kind::Text, Some(Value::String(_))) | (Kind::Switch, Some(Value::Bool(_))) => true,
            (Kind::Choice(options), Some(Value::String(picked))) => {
                options.iter().any(|(option, _)| option == picked)
            }
            _ => false,
        };
        match value {
            Some(value) if kept => value.clone(),
            _ => fallback.clone(),
        }
    }

    /// Whether a value typed into the field is one it takes.
    pub fn takes(&self, value: &Value) -> bool {
        self.value_for(Some(value), &Value::Null) == *value
    }
}

/// A picture with the labels as placed (their text as measured) and the shapes they keep clear
/// of, for a check.
pub(crate) struct Drawn {
    pub code: DiagramCode,
    pub labels: Vec<Label>,
    pub shapes: Vec<Shape>,
}

pub(crate) struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub fields: Vec<FormField>,
    /// What a new drawing starts with, and what stands in for a value the model lacks.
    pub values: Values,
    /// The Settings › Composer conventions it uses, copied into a new drawing's style.
    pub conventions: &'static [&'static str],
    /// New in 2.5: its drawings are file version 5, which Spectrum 2.4 and earlier open as code.
    pub version5: bool,
    /// The picture; values are the preset's own with the drawing's over them.
    pub draw: fn(&Values, &Map<String, Value>) -> Drawn,
}

impl Preset {
    /// The values a drawing's code is written from: each field's, checked, over the preset's own.
    pub fn values_of(&self, values: &Value) -> Values {
        let mut out = Map::new();
        for field in &self.fields {
            let own = self.values.0.get(&field.key).unwrap_or(&Value::Null);
            out.insert(
                field.key.clone(),
                field.value_for(values.get(&field.key), own),
            );
        }
        Values(out)
    }

    pub fn field(&self, key: &str) -> Option<&FormField> {
        self.fields.iter().find(|f| f.key == key)
    }

    /// The drawing is a preset new in 2.5, or sets a field added since (a point's name in Mohr's
    /// circle), which builds up to 2.4 would draw without.
    pub fn needs_version5(&self, values: &Value) -> bool {
        if self.version5 {
            return true;
        }
        let checked = self.values_of(values);
        self.fields
            .iter()
            .any(|f| f.newer && checked.0.get(&f.key) != self.values.0.get(&f.key))
    }
}

/// A preset's own values from `json!({…})`, in 2.8's order.
pub(crate) fn own(values: Value) -> Values {
    match values {
        Value::Object(map) => Values(map),
        _ => Values::default(),
    }
}

static PRESETS: LazyLock<Vec<Preset>> = LazyLock::new(|| {
    vec![
        super::mohr::preset(),
        // fluid mechanics (2.5)
        super::gate::preset(),
        super::manometer::preset(),
        super::tank::preset(),
        super::floating::preset(),
        // maths (2.5)
        super::conic_drawing::preset(),
        super::transformation::preset(),
        venn_preset(),
    ]
});

fn venn_draw(values: &Values, _style: &Map<String, Value>) -> Drawn {
    let model = serde_json::json!({ "preset": crate::studios::venn::PRESET, "values": values.0 });
    let venn = crate::studios::venn::Values::of_model(&model);
    Drawn {
        code: crate::studios::venn::code(&venn),
        labels: Vec::new(),
        shapes: Vec::new(),
    }
}

fn venn_preset() -> Preset {
    use crate::studios::venn::{LABEL, PRESET, REGIONS, SHADES, Values as VennValues};
    let mut fields = vec![
        FormField::choice("sets", "Sets", &[("2", "Two"), ("3", "Three")]),
        FormField::text("a", "First set’s name (A)"),
        FormField::text("b", "Second set’s name (B)"),
        FormField::text("c", "Third set’s name (C)").shown(|v| v.is("sets", "3")),
        FormField::switch("universe", "Draw the universal set"),
        FormField::text("u", "Its name").shown(|v| v.on("universe")),
        FormField::choice("shade", "Shading", &SHADES),
    ];
    for (mask, name) in REGIONS {
        let has = move |v: &Values| {
            if mask == 0 {
                v.on("universe")
            } else {
                v.is("sets", "3") || mask < 4
            }
        };
        fields.push(
            FormField::switch(&format!("shade{mask}"), "Shade {region}")
                .with("region", name)
                .shown(has),
        );
        fields.push(
            FormField::text(&format!("text{mask}"), "Count or text in {region}")
                .with("region", name)
                .shown(has),
        );
    }
    let defaults = VennValues::default().model();
    let values = own(defaults.get("values").cloned().unwrap_or(Value::Null));
    Preset {
        id: PRESET,
        label: LABEL,
        fields,
        values,
        conventions: &[],
        version5: false,
        draw: venn_draw,
    }
}

pub(crate) fn preset_for(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.id == id)
}
