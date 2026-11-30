//! A circuit drawing's style (2.8's `CircuitStyle` in `code.ts`): the conventions the header's
//! Style menu sets, kept in the drawing's last line and written as picture options and
//! `\ctikzset`.

use crate::draw::num;
use serde_json::{Map, Value};

/// circuitikz's own bipole length, in cm.
pub const DEFAULT_LENGTH: f64 = 1.4;
/// circuitikz's voltage shift, written when a drawing has + and − voltages: the signs and the
/// name clear of the leads.
pub const VOLTAGE_SHIFT: f64 = 1.;

/// The style as read from the drawing, with anything unknown or default dropped. A choice left
/// out (`None`) is the preset's own, or circuitikz's default.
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
        // and it is kept as 2.8 kept it
        let kept = json!({ "preset": "european", "inductors": "cute", "voltageDir": "RP", "siUnits": true,
            "logic": "ieee", "diodes": "full", "length": 1.2 });
        assert_eq!(Value::Object(style(&kept).to_map()), kept);
    }
}
