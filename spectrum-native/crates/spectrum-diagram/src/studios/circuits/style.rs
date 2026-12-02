//! A circuit drawing's style (2.8's `CircuitStyle` in `code.ts`): the conventions the header's
//! Style menu sets, kept in the drawing's last line and written as picture options and
//! `\ctikzset`.

use crate::draw::num;
use crate::i18n::{t, words};
use crate::studio::{Field, FieldKind, FieldValue};
use serde_json::{Map, Value};
use spectrum_ui::i18n::diagram::circuits::Key as K;

/// circuitikz's own bipole length, in cm.
pub const DEFAULT_LENGTH: f64 = 1.4;
/// circuitikz's voltage shift, written when a drawing has + and − voltages: the signs and the
/// name clear of the leads.
pub const VOLTAGE_SHIFT: f64 = 1.;

/// The style as read from the drawing, with anything unknown or default dropped. A choice left
/// out (`None`) is the preset's own, or circuitikz's default.
// each is a switch of 2.8's style
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, PartialEq)]
pub struct CircuitStyle {
    /// `american` or `european`.
    pub preset: &'static str,
    /// `cute`, `american` or `european`.
    pub inductors: Option<&'static str>,
    /// `american` or `european`.
    pub resistors: Option<&'static str>,
    /// How a voltage is marked: + and − (`american`), an arrow (`european`), a `straight` arrow,
    /// or + and − `raised` off the part.
    pub voltages: Option<&'static str>,
    /// `RP` or `EF`; left out: circuitikz's `noold`.
    pub voltage_dir: Option<&'static str>,
    /// Before `si_units`: values typed as `4.7<\kilo\ohm>` are written with siunitx's `\SI`.
    pub siunitx: bool,
    /// Values that read as a number and a unit (10 kΩ) are written with siunitx's `\qty`.
    pub si_units: bool,
    /// With `si_units`, values as `\SI`, as a document that loads physics needs.
    pub physics: bool,
    /// Logic gates: `american`, `european` or `ieee`; left out, as the symbols.
    pub logic: Option<&'static str>,
    /// A European gate's inverted output as a circle; left out, circuitikz's triangle.
    pub not_circle: bool,
    /// `full` or `stroke`; left out: `empty`.
    pub diodes: Option<&'static str>,
    /// `straight` or `rotate`; left out: `smart`.
    pub labels: Option<&'static str>,
    /// `bipoles/length` in cm, 0.5 to 4; left out: 1.4.
    pub length: Option<f64>,
}

fn one_of(value: Option<&Value>, allowed: &[&'static str]) -> Option<&'static str> {
    let value = value?.as_str()?;
    allowed.iter().find(|a| **a == value).copied()
}

impl CircuitStyle {
    pub fn read(raw: &Map<String, Value>) -> Self {
        let preset = if raw.get("preset").and_then(Value::as_str) == Some("european") {
            "european"
        } else {
            "american"
        };
        let on = |key: &str| raw.get(key) == Some(&Value::Bool(true));
        let own = |key: &str, allowed: &[&'static str]| {
            one_of(raw.get(key), allowed).filter(|choice| *choice != preset)
        };
        Self {
            preset,
            inductors: own("inductors", &["cute", "american", "european"]),
            resistors: own("resistors", &["american", "european"]),
            voltages: own("voltages", &["american", "european", "straight", "raised"]),
            voltage_dir: one_of(raw.get("voltageDir"), &["RP", "EF"]),
            siunitx: on("siunitx"),
            si_units: on("siUnits"),
            physics: on("physics"),
            logic: own("logic", &["american", "european", "ieee"]),
            not_circle: raw.get("notSymbol").and_then(Value::as_str) == Some("circle"),
            diodes: one_of(raw.get("diodes"), &["full", "stroke"]),
            labels: one_of(raw.get("labels"), &["straight", "rotate"]),
            #[allow(clippy::float_cmp, reason = "2.8 drops exactly the default")]
            length: raw
                .get("length")
                .and_then(Value::as_f64)
                .filter(|l| (0.5..=4.).contains(l) && *l != DEFAULT_LENGTH),
        }
    }

    /// As the drawing keeps it (2.8's `readStyle`): the preset, then each choice that isn't its
    /// default.
    pub fn to_map(&self) -> Map<String, Value> {
        let mut map = Map::new();
        map.insert("preset".into(), self.preset.into());
        let mut choice = |key: &str, value: Option<&str>| {
            if let Some(value) = value {
                map.insert(key.into(), value.into());
            }
        };
        choice("inductors", self.inductors);
        choice("resistors", self.resistors);
        choice("voltages", self.voltages);
        choice("voltageDir", self.voltage_dir);
        let mut on = |key: &str, value: bool| {
            if value {
                map.insert(key.into(), true.into());
            }
        };
        on("siunitx", self.siunitx);
        on("siUnits", self.si_units);
        on("physics", self.physics);
        let mut choice = |key: &str, value: Option<&str>| {
            if let Some(value) = value {
                map.insert(key.into(), value.into());
            }
        };
        choice("logic", self.logic);
        choice("notSymbol", self.not_circle.then_some("circle"));
        choice("diodes", self.diodes);
        choice("labels", self.labels);
        if let Some(length) = self.length {
            map.insert("length".into(), length.into());
        }
        map
    }

    /// How voltages are marked, the preset's way when the drawing doesn't say.
    pub fn voltages(&self) -> &'static str {
        self.voltages.unwrap_or(self.preset)
    }

    /// Voltages drawn as + and − (american, or raised off the part).
    pub fn signs(&self) -> bool {
        matches!(self.voltages(), "american" | "raised")
    }

    /// The logic gates' own keys, when they differ from the preset's: the ports, and a European
    /// gate's NOT symbol.
    pub fn logic_keys(&self) -> Vec<String> {
        let mut keys = Vec::new();
        if let Some(logic) = self.logic {
            keys.push(format!("{logic} ports"));
        }
        if self.logic.unwrap_or(self.preset) == "european" && self.not_circle {
            keys.push("tripoles/european not symbol=circle".to_owned());
        }
        keys
    }

    /// The keys that change how symbols look, as picture options: what a symbol sheet puts on its
    /// circuitikz picture (2.8's `symbolOptions`), and what names the style in the symbol store.
    pub fn symbol_options(&self) -> String {
        let logic = self.logic_keys();
        let (ports, rest): (Vec<&String>, Vec<&String>) =
            logic.iter().partition(|key| key.ends_with(" ports"));
        let mut keys = vec![self.preset.to_owned()];
        keys.extend(ports.into_iter().cloned());
        keys.extend(self.inductors.map(|i| format!("{i} inductors")));
        keys.extend(self.resistors.map(|r| format!("{r} resistors")));
        // \ctikzset's own keys go under circuitikz/, which TikZ needs for them
        keys.extend(rest.into_iter().map(|key| format!("circuitikz/{key}")));
        keys.extend(self.diodes.map(|d| format!("circuitikz/diode={d}")));
        keys.extend(
            self.length
                .map(|l| format!("circuitikz/bipoles/length={}cm", num(l))),
        );
        keys.join(", ")
    }
}

fn choice(id: &str, label: K, options: &[(&str, &str)], value: &str) -> Field {
    Field {
        id: id.into(),
        label: t(label).into(),
        kind: FieldKind::Choice(
            options
                .iter()
                .map(|(v, l)| ((*v).to_owned(), words::<K>(l).to_owned()))
                .collect(),
        ),
        value: FieldValue::Text(value.to_owned()),
        fold: None,
    }
}

const PRESETS: [(&str, &str); 2] = [("american", "American"), ("european", "European")];
const LOGIC: [(&str, &str); 4] = [
    ("", "As the symbols"),
    ("american", "American"),
    ("european", "European (IEC)"),
    ("ieee", "IEEE"),
];
const NOT_SYMBOLS: [(&str, &str); 2] = [("triangle", "Triangle"), ("circle", "Circle")];
const INDUCTORS: [(&str, &str); 4] = [
    ("", "As the symbols"),
    ("cute", "Cute (looped)"),
    ("american", "American (bumps)"),
    ("european", "European (filled box)"),
];
const RESISTORS: [(&str, &str); 3] = [
    ("", "As the symbols"),
    ("american", "American (zigzag)"),
    ("european", "European (box)"),
];
const VOLTAGES: [(&str, &str); 5] = [
    ("", "As the symbols"),
    ("american", "+ and − (American)"),
    ("european", "Curved arrow (Eur.)"),
    ("straight", "Straight arrow"),
    ("raised", "+ and −, raised"),
];
const VOLTAGE_DIRS: [(&str, &str); 3] = [
    ("noold", "circuitikz’s default"),
    ("RP", "Rising potential (RP)"),
    ("EF", "Electric field (EF)"),
];
const DIODES: [(&str, &str); 3] = [
    ("empty", "Empty"),
    ("full", "Filled"),
    ("stroke", "Outlined with a bar"),
];
const LABELS: [(&str, &str); 3] = [
    ("smart", "Upright unless along"),
    ("straight", "Always upright"),
    ("rotate", "Along the part"),
];

/// The Style menu's rows (2.8's `CircuitStyleMenu`).
pub fn style_fields(style: &CircuitStyle) -> Vec<Field> {
    let mut rows = vec![
        choice("preset", K::StyleSymbols, &PRESETS, style.preset),
        choice("logic", K::StyleLogic, &LOGIC, style.logic.unwrap_or("")),
    ];
    // how a European NOT, NAND, NOR or XNOR gate marks its inverted output
    if style.logic.unwrap_or(style.preset) == "european" {
        let symbol = if style.not_circle {
            "circle"
        } else {
            "triangle"
        };
        rows.push(choice("notSymbol", K::StyleNot, &NOT_SYMBOLS, symbol));
    }
    rows.extend([
        choice(
            "inductors",
            K::StyleInductors,
            &INDUCTORS,
            style.inductors.unwrap_or(""),
        ),
        choice(
            "resistors",
            K::StyleResistors,
            &RESISTORS,
            style.resistors.unwrap_or(""),
        ),
        choice(
            "voltages",
            K::StyleVoltages,
            &VOLTAGES,
            style.voltages.unwrap_or(""),
        ),
        choice(
            "voltageDir",
            K::StyleVoltageDir,
            &VOLTAGE_DIRS,
            style.voltage_dir.unwrap_or("noold"),
        ),
        choice(
            "diodes",
            K::StyleDiodes,
            &DIODES,
            style.diodes.unwrap_or("empty"),
        ),
        choice(
            "labels",
            K::StyleLabels,
            &LABELS,
            style.labels.unwrap_or("smart"),
        ),
        // a drawing from before the switch with siunitx values on shows it on
        Field {
            id: "siUnits".into(),
            label: t(K::StyleSi).into(),
            kind: FieldKind::Toggle,
            value: FieldValue::On(style.si_units || style.siunitx),
            fold: None,
        },
        Field {
            id: "length".into(),
            label: t(K::StyleLength).into(),
            kind: FieldKind::Number,
            value: FieldValue::Number(style.length.unwrap_or(DEFAULT_LENGTH)),
            fold: None,
        },
    ]);
    rows
}

/// The style with one of [`style_fields`]' rows set, as the drawing keeps it; `None` for a value
/// the row doesn't take.
pub fn with_field(
    style: &CircuitStyle,
    field: &str,
    value: &FieldValue,
) -> Option<Map<String, Value>> {
    let mut raw = style.to_map();
    let rows = style_fields(style);
    let row = rows.iter().find(|row| row.id == field);
    match (field, value, row.map(|row| &row.kind)) {
        ("siUnits", FieldValue::On(on), _) => {
            // changing it leaves \SI behind
            raw.remove("siunitx");
            raw.insert("siUnits".into(), (*on).into());
        }
        ("length", FieldValue::Number(cm), _) if cm.is_finite() => {
            let cm = ((cm * 10.).round() / 10.).clamp(0.8, 2.4);
            raw.insert("length".into(), cm.into());
        }
        (_, FieldValue::Text(picked), Some(FieldKind::Choice(options)))
            if options.iter().any(|(option, _)| option == picked) =>
        {
            if picked.is_empty() {
                raw.remove(field);
            } else {
                raw.insert(field.to_owned(), picked.as_str().into());
            }
        }
        _ => return None,
    }
    Some(CircuitStyle::read(&raw).to_map())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn style(raw: &Value) -> CircuitStyle {
        CircuitStyle::read(raw.as_object().unwrap_or(&Map::new()))
    }

    #[test]
    fn defaults_and_unknown_choices_are_dropped() {
        let read = style(
            &json!({ "preset": "american", "inductors": "american", "voltages": "sideways",
            "length": 1.4, "diodes": "empty", "siUnits": true }),
        );
        assert_eq!(
            (read.inductors, read.voltages, read.length, read.diodes),
            (None, None, None, None)
        );
        assert!(read.si_units && read.signs());
        assert_eq!(read.symbol_options(), "american");
    }

    #[test]
    fn the_symbols_options_are_2_8s() {
        let read = style(
            &json!({ "preset": "european", "inductors": "cute", "resistors": "american",
            "notSymbol": "circle", "diodes": "full", "length": 1.2 }),
        );
        assert_eq!(
            read.symbol_options(),
            "european, cute inductors, american resistors, circuitikz/tripoles/european not symbol=circle, circuitikz/diode=full, circuitikz/bipoles/length=1.2cm"
        );
        assert_eq!(
            style(&json!({ "logic": "ieee" })).symbol_options(),
            "american, ieee ports"
        );
        assert!(!style(&json!({ "preset": "european" })).signs());
        // the Style menu sets a choice, and leaves out what is the default again
        let european = with_field(&read, "logic", &FieldValue::Text(String::new()))
            .map(|raw| CircuitStyle::read(&raw));
        assert_eq!(european.as_ref().map(|s| s.logic), Some(None));
        assert!(style_fields(&read).iter().any(|row| row.id == "notSymbol"));
        assert!(with_field(&read, "preset", &FieldValue::Text("martian".into())).is_none());
        let sized = with_field(&read, "length", &FieldValue::Number(1.4)).unwrap_or_default();
        assert_eq!(sized.get("length"), None);
        // and it is kept as 2.8 kept it
        let kept = json!({ "preset": "european", "inductors": "cute", "voltageDir": "RP", "siUnits": true,
            "logic": "ieee", "diodes": "full", "length": 1.2 });
        assert_eq!(Value::Object(style(&kept).to_map()), kept);
    }
}
