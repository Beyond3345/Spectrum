//! The symbol sets' TeX (2.8's `symbolSets.js`, dumped to `assets/diagram/circuit.json`): each
//! set's packages, libraries and `\pic` bodies, the manometers' keyed bodies, and Spectrum's own
//! circuitikz shapes (MU Style). No package's drawing ships with Spectrum: these are the sets
//! Spectrum itself defines, written into the figure that uses them.

use serde_json::{Map, Value};
use std::sync::LazyLock;

static DATA: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../assets/diagram/circuit.json")).unwrap_or_else(
        |error| {
            tracing::error!(%error, "the circuit catalogue can't be read");
            Value::Null
        },
    )
});

static NONE: LazyLock<Map<String, Value>> = LazyLock::new(Map::new);

/// The dumped data, for the modules that read their own part of it.
pub(crate) fn data(key: &str) -> &'static Value {
    DATA.get(key).unwrap_or(&Value::Null)
}

fn object(value: &'static Value) -> &'static Map<String, Value> {
    value.as_object().unwrap_or(&NONE)
}

fn strings(value: Option<&'static Value>) -> Vec<&'static str> {
    value
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// One symbol set's TeX.
#[derive(Clone, Copy, Debug)]
pub struct SetTex {
    pub id: &'static str,
    facts: &'static Value,
}

impl SetTex {
    /// Bumped in 2.8 when a set's drawings changed, so cached symbols are drawn again.
    pub fn version(&self) -> u64 {
        self.facts
            .get("version")
            .and_then(Value::as_u64)
            .unwrap_or(1)
    }

    pub fn packages(&self) -> Vec<&'static str> {
        strings(self.facts.get("packages"))
    }

    pub fn libraries(&self) -> Vec<&'static str> {
        strings(self.facts.get("libraries"))
    }

    /// A pic's body, by its key (`spx/mech/ground`).
    pub fn pic(&self, key: &str) -> Option<&'static str> {
        self.facts.get("pics")?.get(key)?.as_str()
    }

    /// Every pic of the set, in 2.8's order.
    pub fn pics(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        self.facts
            .get("pics")
            .map(object)
            .into_iter()
            .flat_map(|pics| pics.iter())
            .filter_map(|(key, body)| Some((key.as_str(), body.as_str()?)))
    }
}

/// A set by its id (`circuitikz`, `spx-mech`, `spx-flow`, `spx-geom`, `spx-fluid`, `spx-mat`).
pub fn set(id: &str) -> Option<SetTex> {
    let (id, facts) = object(data("sets")).get_key_value(id)?;
    Some(SetTex { id, facts })
}

/// Every set, circuitikz first.
pub fn sets() -> impl Iterator<Item = SetTex> {
    object(data("sets"))
        .iter()
        .map(|(id, facts)| SetTex { id, facts })
}

/// The set a pic key belongs to.
pub fn set_of_pic(key: &str) -> Option<SetTex> {
    sets().find(|set| set.pic(key).is_some())
}

/// The line that defines a set's pic, for a figure's picture or a symbol sheet's preamble.
pub fn pic_definition(key: &str, body: &str) -> String {
    format!("\\tikzset{{{key}/.pic={{{body}}}}}")
}

/// The manometers' keys, declared once in a picture where a part sets a liquid or a level.
pub fn fluid_keys() -> &'static str {
    data("fluidKeys").as_str().unwrap_or_default()
}

/// A keyed part's body, which draws the plain one the same with the keys' starting values.
pub fn keyed_pic(key: &str) -> Option<&'static str> {
    data("keyedPics").get(key)?.as_str()
}

/// A keyed part's liquids and levels: `(liquid labels, [(key, label, start, lowest, highest)])`.
pub fn fluid_levels(pic: &str) -> Option<(Vec<&'static str>, Vec<FluidLevel>)> {
    let facts = data("fluidLevels").get(pic)?;
    let levels = facts
        .get("levels")?
        .as_array()?
        .iter()
        .filter_map(|level| {
            let level = level.as_array()?;
            Some(FluidLevel {
                key: level.first()?.as_str()?,
                label: level.get(1)?.as_str()?,
                start: level.get(2)?.as_f64()?,
                lowest: level.get(3)?.as_f64()?,
                highest: level.get(4)?.as_f64()?,
            })
        })
        .collect();
    Some((strings(facts.get("liquids")), levels))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FluidLevel {
    pub key: &'static str,
    pub label: &'static str,
    pub start: f64,
    pub lowest: f64,
    pub highest: f64,
}

/// The liquids a keyed part takes, with Annotate's tints: `(name, tint)`.
pub fn fluid_tints() -> Vec<(&'static str, &'static str)> {
    object(data("fluidTints"))
        .iter()
        .filter_map(|(name, tint)| Some((name.as_str(), tint.as_str()?)))
        .collect()
}

/// The lines that declare the shapes and styles these circuitikz keys (`nmos`, `munmos, mu rail`)
/// use, for a picture or a preamble; none when they use none (2.8's `shapeDefinitions`).
pub fn shape_definitions<S: AsRef<str>>(keys: &[S]) -> Vec<String> {
    let words: Vec<&str> = keys
        .iter()
        .flat_map(|key| key.as_ref().split(','))
        .map(str::trim)
        .collect();
    let used: Vec<&Value> = object(data("shapes"))
        .iter()
        .filter(|(shape, _)| words.contains(&shape.as_str()))
        .map(|(_, facts)| facts)
        .collect();
    if used.is_empty() {
        return Vec::new();
    }
    let mut lines = vec!["\\makeatletter".to_owned()];
    for needs in used
        .iter()
        .filter_map(|s| s.get("needs").and_then(Value::as_str))
    {
        if !lines.iter().any(|line| line == needs) {
            lines.push(needs.to_owned());
        }
    }
    lines.extend(
        used.iter()
            .filter_map(|s| s.get("tex").and_then(Value::as_str))
            .map(str::to_owned),
    );
    lines.push("\\makeatother".to_owned());
    lines
}

/// What a Symbol sets row adds to a document (2.8's `setLoads`): its packages, then its libraries,
/// or "TikZ only". A circuit kind (`circuitikz-logic`) loads circuitikz.
pub fn set_loads(id: &str) -> String {
    let Some(set) = set(id).or_else(|| id.starts_with("circuitikz-").then(|| set("circuitikz"))?)
    else {
        return "TikZ only".to_owned();
    };
    let words: Vec<String> = set
        .packages()
        .into_iter()
        .map(str::to_owned)
        .chain(set.libraries().into_iter().map(|l| format!("{l} library")))
        .collect();
    if words.is_empty() {
        "TikZ only".to_owned()
    } else {
        words.join(", ")
    }
}

/// Package or TikZ library names.
pub type Names = std::collections::HashSet<String>;

/// A package a figure needs meeting one the project's preamble loads (2.8's `clashesWith`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    /// "stanli", or "the circuits.ee.IEC library".
    pub with: String,
    pub message: &'static str,
    /// Insert puts it right itself.
    pub fixed: bool,
}

/// `(the project loads, a library, the figure writes, message, fixed)`: only the pairs that come out
/// wrong, usually silently (checked in TeX Live 2026 by 2.8).
const CLASHES: [(&str, bool, &str, &str, bool); 6] = [
    (
        "stanli",
        false,
        "circuitikz",
        "Springs draw wrongly when stanli is loaded.",
        false,
    ),
    (
        "kinematikz",
        false,
        "circuitikz",
        "kinematikz changes circuitikz’s ground symbol.",
        false,
    ),
    (
        "circuits.ee.IEC",
        true,
        "circuitikz",
        "The circuits.ee.IEC library changes circuitikz’s parts. Load it before circuitikz, or insert the figure as an image.",
        false,
    ),
    (
        "quantikz",
        false,
        "tikz-cd",
        "quantikz restyles every tikz-cd diagram, this one included.",
        false,
    ),
    (
        "chronology",
        false,
        "siunitx",
        "chronology and siunitx cannot load together. Write the value without a unit, or insert the figure as an image.",
        false,
    ),
    (
        "physics",
        false,
        "siunitx",
        "physics has its own \\qty, so Insert writes the figure’s values with siunitx’s \\SI instead.",
        true,
    ),
];

/// The clashes between the packages a figure writes and the project's packages and TikZ libraries.
pub fn clashes_with(writes: &[&str], packages: &Names, libraries: &Names) -> Vec<Clash> {
    CLASHES
        .iter()
        .filter(|(loads, library, wrote, _, _)| {
            writes.contains(wrote)
                && if *library {
                    libraries.contains(*loads)
                } else {
                    packages.contains(*loads)
                }
        })
        .map(|(loads, library, _, message, fixed)| Clash {
            with: if *library {
                format!("the {loads} library")
            } else {
                (*loads).to_owned()
            },
            message,
            fixed: *fixed,
        })
        .collect()
}

/// A Symbol sets row's note (2.8's dialog): what it adds, then "In use in this drawing", "Checking your
/// preamble…" (`project` not read yet), "Clashes with … in your preamble" or "Ready"; and the clash.
pub fn set_status(
    id: &str,
    in_use: bool,
    project: Option<(&Names, &Names)>,
) -> (String, Option<Clash>) {
    let packages: Vec<&str> = set(id)
        .or_else(|| id.starts_with("circuitikz-").then(|| set("circuitikz"))?)
        .map(|s| s.packages())
        .unwrap_or_default();
    let clash = project.and_then(|(p, l)| clashes_with(&packages, p, l).into_iter().next());
    let status = if in_use {
        "In use in this drawing".to_owned()
    } else if project.is_none() {
        "Checking your preamble…".to_owned()
    } else if let Some(c) = &clash {
        format!("Clashes with {} in your preamble", c.with)
    } else {
        "Ready".to_owned()
    };
    (format!("{} · {status}", set_loads(id)), clash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sets_note_says_what_it_adds_and_any_clash_with_the_preamble() {
        use std::collections::HashSet;
        let empty: HashSet<String> = HashSet::new();
        let stanli: HashSet<String> = ["stanli".to_owned()].into();
        let iec: HashSet<String> = ["circuits.ee.IEC".to_owned()].into();
        assert_eq!(set_loads("circuitikz-logic"), "circuitikz");
        assert_eq!(set_loads("spx-mech"), "TikZ only");
        assert_eq!(
            set_status("circuitikz", false, None).0,
            "circuitikz · Checking your preamble…"
        );
        assert_eq!(
            set_status("circuitikz-mech", false, Some((&empty, &empty))).0,
            "circuitikz · Ready"
        );
        let (note, clash) = set_status("circuitikz", false, Some((&stanli, &empty)));
        assert_eq!(note, "circuitikz · Clashes with stanli in your preamble");
        assert_eq!(
            clash.map(|c| c.message),
            Some("Springs draw wrongly when stanli is loaded.")
        );
        assert_eq!(
            set_status("circuitikz", true, Some((&stanli, &empty))).0,
            "circuitikz · In use in this drawing"
        );
        assert_eq!(
            clashes_with(&["circuitikz"], &empty, &iec)[0].with,
            "the circuits.ee.IEC library"
        );
        assert!(clashes_with(&["siunitx"], &["physics".to_owned()].into(), &empty)[0].fixed);
        assert!(
            set_status("spx-flow", false, Some((&stanli, &empty)))
                .1
                .is_none()
        );
    }

    #[test]
    fn the_sets_and_their_pics_are_2_8s() {
        let ids: Vec<_> = sets().map(|s| s.id).collect();
        assert_eq!(
            ids,
            [
                "circuitikz",
                "spx-mech",
                "spx-flow",
                "spx-geom",
                "spx-fluid",
                "spx-mat"
            ]
        );
        assert_eq!(
            set("circuitikz").map(|s| s.packages()),
            Some(vec!["circuitikz"])
        );
        assert_eq!(set("spx-fluid").map(|s| s.pics().count()), Some(45));
        assert_eq!(
            set_of_pic("spx/mech/ground").map(|s| s.id),
            Some("spx-mech")
        );
        assert!(fluid_keys().starts_with("\\tikzset{spx/fluid/none/.style={}"));
        assert!(keyed_pic("spx/fluid/manometer").is_some());
        let (liquids, levels) = fluid_levels("spx/fluid/column").unwrap_or_default();
        assert_eq!((liquids.len(), levels.len()), (3, 3));
    }

    #[test]
    fn spectrums_own_shapes_are_declared_once_with_what_they_need() {
        assert_eq!(shape_definitions(&["nmos", "R"]).len(), 0);
        let both = shape_definitions(&["munmos, bodydiode", "mupmos"]);
        assert_eq!(both.first().map(String::as_str), Some("\\makeatletter"));
        assert_eq!(both.last().map(String::as_str), Some("\\makeatother"));
        // the shared MOSFET macro once, then one line a shape
        assert_eq!(both.len(), 5);
        assert_eq!(shape_definitions(&["vcc, mu rail"]).len(), 3);
    }
}
