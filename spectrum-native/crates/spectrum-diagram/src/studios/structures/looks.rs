//! A structure's force diagrams as its style keeps them (2.8's `looks.ts`): which of the axial
//! force, shear force and bending moment diagrams are drawn, and each one's fill and opacity. A
//! drawing keeps only what differs from the defaults, so one made before the choice draws and
//! writes as it did.

use crate::studios::kit::is_colour;
use serde_json::{Map, Value, json};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DiagramLook {
    pub on: bool,
    pub fill: String,
    pub opacity: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DiagramLooks {
    pub axial: DiagramLook,
    pub shear: DiagramLook,
    pub moment: DiagramLook,
}

pub(crate) const KEYS: [&str; 3] = ["axial", "shear", "moment"];

fn default_fill(key: &str) -> &'static str {
    match key {
        "axial" => "green!15",
        "shear" => "blue!12",
        _ => "red!12",
    }
}

impl DiagramLooks {
    pub fn get(&self, key: &str) -> &DiagramLook {
        match key {
            "axial" => &self.axial,
            "shear" => &self.shear,
            _ => &self.moment,
        }
    }
}

/// The force diagrams' looks as kept (in a drawing's style or Settings), anything missing or
/// unknown as it was before they could be chosen: all three, in 2.8's fills.
pub(crate) fn read_looks(raw: Option<&Value>) -> DiagramLooks {
    let look = |key: &str| {
        let kept = raw.and_then(|r| r.get(key)).filter(|k| k.is_object());
        let of = |field: &str| kept.and_then(|k| k.get(field));
        DiagramLook {
            on: of("on").and_then(Value::as_bool).unwrap_or(true),
            fill: of("fill")
                .and_then(Value::as_str)
                .filter(|fill| is_colour(fill))
                .unwrap_or_else(|| default_fill(key))
                .to_owned(),
            opacity: of("opacity")
                .and_then(Value::as_f64)
                .filter(|o| (0. ..=1.).contains(o))
                .unwrap_or(1.),
        }
    };
    DiagramLooks {
        axial: look("axial"),
        shear: look("shear"),
        moment: look("moment"),
    }
}

/// Only what differs from the defaults, for keeping in a file: empty when nothing does.
pub(crate) fn changed_looks(looks: &DiagramLooks) -> Map<String, Value> {
    let mut out = Map::new();
    for key in KEYS {
        let look = looks.get(key);
        let mut changed = Map::new();
        if !look.on {
            changed.insert("on".into(), json!(false));
        }
        if look.fill != default_fill(key) {
            changed.insert("fill".into(), json!(look.fill));
        }
        #[allow(clippy::float_cmp, reason = "exactly the default")]
        if look.opacity != 1. {
            changed.insert("opacity".into(), json!(look.opacity));
        }
        if !changed.is_empty() {
            out.insert(key.into(), Value::Object(changed));
        }
    }
    out
}
