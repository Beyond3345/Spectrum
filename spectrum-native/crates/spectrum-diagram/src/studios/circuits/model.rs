//! The circuit drawing (2.8's `modes/circuitikz/model.ts`): parts, wires, junctions and
//! annotations on a 0.25 cm grid, kept as 2.8's JSON, and the catalogue of parts. Coordinates are
//! in grid steps with y up, as TikZ draws them. The geometry the canvas, the snapping and the
//! writer share is in [`super::geometry`].

use crate::draw::P;
use crate::draw::annotate::Annotation;
use crate::draw::sets;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::LazyLock;

#[allow(clippy::trivially_copy_pass_by_ref, reason = "serde's signature")]
fn is_false(value: &bool) -> bool {
    !*value
}

// ─── the catalogue ───

/// An option of a part: its circuitikz key and what the inspector calls it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CatalogueOption {
    pub name: String,
    pub label: String,
}

/// Choices that exclude each other; none chosen leaves circuitikz's default.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CatalogueChoice {
    pub label: String,
    pub values: Vec<CatalogueOption>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartKind {
    /// Sits on a wire between two points.
    Path,
    /// Placed, with named pins.
    Node,
}

/// The way a pin's lead leaves the body when the part is unturned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinSide {
    Left,
    Right,
    Up,
    Down,
}

/// One part of the catalogue (2.8's `catalogue.json`, 203 parts).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CataloguePart {
    pub id: String,
    pub label: String,
    /// Its group in the parts list; a university style's part has its style's name.
    pub group: String,
    /// The university style it belongs to (`mu`), whose switch in Settings hides it.
    #[serde(default)]
    pub style: Option<String>,
    pub kind: PartKind,
    /// The circuitikz key, or a symbol set's pic (`spx/mech/ground`); empty for Text.
    pub tikz: String,
    /// The symbol set it's from, when not circuitikz: a node placed as a `\pic`.
    #[serde(default)]
    pub set: Option<String>,
    #[serde(default)]
    pub options: Vec<CatalogueOption>,
    #[serde(default)]
    pub enum_options: Vec<CatalogueChoice>,
    /// A node's anchors that wires can attach to; for a path part, the anchors besides its ends.
    #[serde(default)]
    pub pins: Vec<String>,
    /// The letter new parts are numbered with: R gives `R_1`, `R_2`.
    #[serde(default)]
    pub default_label: Option<String>,
    /// Takes text inside: a node's content, a path part's `t=…`.
    #[serde(default)]
    pub text: bool,
    /// The letter a new path part's voltage is numbered with: v gives `v_1`, `v_2`.
    #[serde(default)]
    pub default_voltage: Option<String>,
    /// A transistor's pins and their sides, in the catalogue's order.
    #[serde(default)]
    pin_labels: Map<String, Value>,
    /// Other words the parts list finds it by: elbow for a bend.
    #[serde(default)]
    pub aliases: Vec<String>,
}

impl CataloguePart {
    /// A transistor's pins, each with the way its lead leaves the body, in the catalogue's order.
    pub fn pin_labels(&self) -> impl Iterator<Item = (&str, PinSide)> {
        self.pin_labels.iter().filter_map(|(pin, side)| {
            let side = match side.as_str()? {
                "left" => PinSide::Left,
                "right" => PinSide::Right,
                "up" => PinSide::Up,
                "down" => PinSide::Down,
                _ => return None,
            };
            Some((pin.as_str(), side))
        })
    }

    pub fn pin_side(&self, pin: &str) -> Option<PinSide> {
        self.pin_labels().find(|(p, _)| *p == pin).map(|(_, s)| s)
    }

    /// Turning it end for end changes how it looks (N22): not a resistor, a capacitor or anything
    /// else drawn the same from either end.
    pub fn inverts(&self) -> bool {
        const SAME_EITHER_WAY: [&str; 9] = [
            "R", "C", "L", "generic", "fuse", "lamp", "open", "sV", "twoport",
        ];
        self.kind == PartKind::Path && !SAME_EITHER_WAY.contains(&self.tikz.as_str())
    }

    /// Flipping it across the wire changes how it looks (N22): an inductor's bumps change side, a
    /// resistor's box doesn't.
    pub fn mirrors(&self) -> bool {
        self.kind == PartKind::Path && (self.inverts() || self.tikz == "L")
    }

    /// TeX draws a symbol for it: all but Text, which the canvas writes itself.
    pub fn draws_symbol(&self) -> bool {
        !self.tikz.is_empty()
    }

    /// Its set: a pic's own (`spx-…`), or the circuitikz kind its group is for.
    pub fn set_id(&self) -> &str {
        match (&self.set, self.group.as_str()) {
            (Some(set), _) => set,
            (None, "Logic") => "circuitikz-logic",
            (None, "Mechanical") => "circuitikz-mech",
            _ => "circuitikz",
        }
    }

    /// The sets whose drawings list it: ground, supplies and terminals in circuits and logic
    /// alike, Text in every drawing (none).
    pub fn listed_in(&self) -> Vec<&str> {
        if self.id == "text" {
            Vec::new()
        } else if self.group == "Ground, supply and terminals" {
            vec!["circuitikz", "circuitikz-logic"]
        } else {
            vec![self.set_id()]
        }
    }

    /// Listed in a drawing with these sets.
    pub fn listed(&self, sets: &[String]) -> bool {
        let listed_in = self.listed_in();
        listed_in.is_empty() || listed_in.iter().any(|set| sets.iter().any(|s| s == set))
    }
}

static CATALOGUE: LazyLock<Vec<CataloguePart>> = LazyLock::new(|| {
    serde_json::from_value(sets::data("parts").clone()).unwrap_or_else(|error| {
        tracing::error!(%error, "the circuit catalogue's parts can't be read");
        Vec::new()
    })
});

/// Every part, in 2.8's order.
pub fn catalogue() -> &'static [CataloguePart] {
    &CATALOGUE
}

/// A part by its catalogue id (`resistor`, `nmos`, `fluid-manometer`).
pub fn part(id: &str) -> Option<&'static CataloguePart> {
    catalogue().iter().find(|part| part.id == id)
}

/// circuitikz's catalogue split by the kind of drawing it is for, each a symbol set a drawing
/// records in its sets: Circuit, Logic and Mechanical.
pub const CIRCUIT_KINDS: [&str; 3] = ["circuitikz", "circuitikz-logic", "circuitikz-mech"];
/// The sets Spectrum 2.5 added: a drawing with one of their parts is a version 5 file.
pub const SETS_OF_2_5: [&str; 2] = ["spx-fluid", "spx-mat"];

/// The parts list: the drawing's sets' parts, less the university styles switched off, found by
/// name, circuitikz key or another word for it: nmos finds the depletion and bulk ones too.
pub fn rail_parts(
    filter: &str,
    sets: &[String],
    styles_off: &[String],
) -> Vec<&'static CataloguePart> {
    let filter = filter.trim().to_lowercase();
    catalogue()
        .iter()
        .filter(|part| {
            let hidden = part
                .style
                .as_ref()
                .is_some_and(|style| styles_off.contains(style));
            part.listed(sets)
                && !hidden
                && format!("{} {} {}", part.label, part.tikz, part.aliases.join(" "))
                    .to_lowercase()
                    .contains(&filter)
        })
        .collect()
}

/// A General drawing from before 2.5 has the sets added since in its parts list too, the circuit
/// kinds among them: it is known by the three sets it opened with.
pub fn with_later_sets(sets: &[String]) -> Vec<String> {
    let has = |set: &str| sets.iter().any(|s| s == set);
    let mut all = sets.to_vec();
    if has("spx-mech") && has("spx-flow") && has("spx-geom") {
        for set in SETS_OF_2_5.iter().chain(&CIRCUIT_KINDS) {
            if !has(set) {
                all.push((*set).to_owned());
            }
        }
    }
    all
}

// ─── the drawing ───

/// A grid point, or a pin of a part: a node's anchor, a path part's end (`a` or `b`) or one of
/// its extra anchors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum End {
    Pin { part: String, pin: String },
    Point(P),
}

impl End {
    pub fn pin(part: &str, pin: &str) -> Self {
        Self::Pin {
            part: part.to_owned(),
            pin: pin.to_owned(),
        }
    }

    pub fn point(&self) -> Option<P> {
        match self {
            Self::Point(p) => Some(*p),
            Self::Pin { .. } => None,
        }
    }

    /// The part it holds, when it holds one.
    pub fn part(&self) -> Option<&str> {
        match self {
            Self::Pin { part, .. } => Some(part),
            Self::Point(_) => None,
        }
    }
}

impl From<P> for End {
    fn from(p: P) -> Self {
        Self::Point(p)
    }
}

/// A label, voltage or current: which side of the part (`^` above, `_` below, as circuitikz
/// writes it) and which way (`>` or `<`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
}

impl Mark {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            side: None,
            dir: None,
        }
    }

    /// It says something: an empty mark is no mark.
    pub fn written(mark: Option<&Self>) -> bool {
        mark.is_some_and(|m| !m.text.trim().is_empty())
    }
}

/// A part on a wire between two ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathPart {
    pub id: String,
    /// Catalogue id.
    #[serde(rename = "type")]
    pub kind: String,
    pub a: End,
    pub b: End,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub mirror: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub invert: bool,
    /// A terminal at each end: `""`, `"*"` (a dot) or `"o"` (a ring).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poles: Option<(String, String)>,
    /// The symbol's scale, 1 at the style's size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Mark>,
    /// The value, written as circuitikz's annotation (`a=`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voltage: Option<Mark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<Mark>,
    /// A flow arrow, circuitikz's `f=`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<Mark>,
    /// Written inside the symbol, for a part that takes text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Anything a later build keeps here.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// A placed part.
// each is a key of 2.8's model
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodePart {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub at: P,
    /// Degrees, in 45° steps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip_x: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip_y: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// The node's content, for a part that takes text: TeX as typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// A transistor's pin letters (G, D, S…) written beside its pins.
    #[serde(default, skip_serializing_if = "is_false")]
    pub pin_labels: bool,
    /// What Label pins writes: `numbers` for the package's pin numbers in place of the letters,
    /// `both` for each beside the other; left out, the letters (N22).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_show: Option<String>,
    /// The package's pin numbers, by pin: `{"G": "6", "S": "7", "D": "8"}` (N22).
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub pin_numbers: Map<String, Value>,
    /// Text's look: its colour (as Annotate writes colours), bold, italic and size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    /// `scriptsize`, `footnotesize`, `small` or `large`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl NodePart {
    pub fn new(id: String, kind: &str, at: P) -> Self {
        Self {
            id,
            kind: kind.to_owned(),
            at,
            rotate: None,
            flip_x: false,
            flip_y: false,
            name: None,
            options: Vec::new(),
            text: None,
            pin_labels: false,
            pin_show: None,
            pin_numbers: Map::new(),
            colour: None,
            bold: false,
            italic: false,
            font: None,
            other: Map::new(),
        }
    }
}

impl PathPart {
    pub fn new(id: String, kind: &str, a: End, b: End) -> Self {
        Self {
            id,
            kind: kind.to_owned(),
            a,
            b,
            options: Vec::new(),
            mirror: false,
            invert: false,
            poles: None,
            size: None,
            name: None,
            label: None,
            value: None,
            voltage: None,
            current: None,
            flow: None,
            text: None,
            other: Map::new(),
        }
    }
}

/// A wire through its points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wire {
    pub id: String,
    /// The ends may be pins; the points between are grid points.
    pub points: Vec<End>,
    /// One per segment: `--` straight, `-|` across then up or down, `|-` up or down then across.
    pub routes: Vec<String>,
    /// Arrowheads, for signal flow in block diagrams: `->`, `<-` or `<->`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrows: Option<String>,
    /// A current (`i=`) arrow on a segment, one place per segment; null where there's none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currents: Option<Vec<Option<Mark>>>,
    /// A flow (`f=`) arrow on a segment, likewise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flows: Option<Vec<Option<Mark>>>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Wire {
    /// A segment's route (segment 0 is from point 0 to point 1); straight when it has none.
    pub fn route(&self, segment: usize) -> &str {
        self.routes.get(segment).map_or("--", String::as_str)
    }

    pub fn current(&self, segment: usize) -> Option<&Mark> {
        self.currents.as_ref()?.get(segment)?.as_ref()
    }

    pub fn flow(&self, segment: usize) -> Option<&Mark> {
        self.flows.as_ref()?.get(segment)?.as_ref()
    }
}

/// A pin a reusable sub-circuit exposes: a point on its block, in grid steps from its origin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubCircuitPin {
    pub name: String,
    pub at: P,
}

/// A named, reusable block of parts and wires (see `super::subcircuits`): the definition an
/// instance on the canvas stands for. Its elements are kept in the block's own frame, its origin
/// at (0, 0), so the same block can be placed anywhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubCircuit {
    /// The name it is defined by in the code and its instances refer to.
    pub name: String,
    /// What the canvas calls it, when that isn't its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub pins: Vec<SubCircuitPin>,
    pub elements: Vec<Element>,
    #[serde(default)]
    pub junctions: Vec<End>,
    /// Anything a later build keeps here.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl SubCircuit {
    /// What the canvas and inspector call it.
    pub fn title(&self) -> &str {
        self.label
            .as_deref()
            .filter(|l| !l.trim().is_empty())
            .unwrap_or(&self.name)
    }
}

/// An instance of a reusable sub-circuit, a block placed on the canvas; its pins are its
/// definition's, at the block's point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubCircuitPart {
    pub id: String,
    /// The definition's name.
    #[serde(rename = "type")]
    pub kind: String,
    pub at: P,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip_x: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip_y: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl SubCircuitPart {
    pub fn new(id: String, kind: &str, at: P) -> Self {
        Self {
            id,
            kind: kind.to_owned(),
            at,
            rotate: None,
            flip_x: false,
            flip_y: false,
            name: None,
            other: Map::new(),
        }
    }
}

/// One thing in a circuit drawing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Element {
    Path(PathPart),
    Node(NodePart),
    Wire(Wire),
    /// A reusable block placed on the canvas.
    SubCircuit(SubCircuitPart),
    /// A drawing over the circuit that never connects ([`crate::draw::annotate`]).
    Annotation(Annotation),
}

impl Element {
    pub fn id(&self) -> &str {
        match self {
            Self::Path(el) => &el.id,
            Self::Node(el) => &el.id,
            Self::Wire(el) => &el.id,
            Self::SubCircuit(el) => &el.id,
            Self::Annotation(el) => &el.id,
        }
    }

    pub fn set_id(&mut self, id: String) {
        match self {
            Self::Path(el) => el.id = id,
            Self::Node(el) => el.id = id,
            Self::Wire(el) => el.id = id,
            Self::SubCircuit(el) => el.id = id,
            Self::Annotation(el) => el.id = id,
        }
    }

    /// A path part, a placed one or a reusable block.
    pub fn is_part(&self) -> bool {
        matches!(self, Self::Path(_) | Self::Node(_) | Self::SubCircuit(_))
    }

    /// A catalogue part's id: a reusable block's isn't one.
    pub fn part_kind(&self) -> Option<&str> {
        match self {
            Self::Path(el) => Some(&el.kind),
            Self::Node(el) => Some(&el.kind),
            _ => None,
        }
    }

    /// A reusable block's instance, when it is one.
    pub fn sub_circuit(&self) -> Option<&SubCircuitPart> {
        match self {
            Self::SubCircuit(el) => Some(el),
            _ => None,
        }
    }

    /// A part's entry in the catalogue.
    pub fn catalogue(&self) -> Option<&'static CataloguePart> {
        part(self.part_kind()?)
    }

    /// A part's chosen options.
    pub fn options(&self) -> &[String] {
        match self {
            Self::Path(el) => &el.options,
            Self::Node(el) => &el.options,
            _ => &[],
        }
    }

    /// A part's name in the code.
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Path(el) => el.name.as_deref(),
            Self::Node(el) => el.name.as_deref(),
            Self::SubCircuit(el) => el.name.as_deref(),
            _ => None,
        }
    }
}

/// A circuit drawing's model.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CircuitModel {
    pub elements: Vec<Element>,
    /// Where three or more ends meet, worked out after each edit.
    #[serde(default)]
    pub junctions: Vec<End>,
    /// The reusable blocks its instances stand for; written last, and not at all when there are
    /// none, so a drawing without any is saved exactly as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subcircuits: Vec<SubCircuit>,
}

impl CircuitModel {
    /// A model read from a drawing; an empty one when it has no elements at all (2.8's
    /// `asCircuit`). `Err` when an element isn't one this build reads: the file then opens as code.
    pub fn read(model: &Value) -> Result<Self, String> {
        if !model.get("elements").is_some_and(Value::is_array) {
            return Ok(Self::default());
        }
        let mut read: Self = serde_json::from_value(model.clone()).map_err(|e| e.to_string())?;
        if !model.get("junctions").is_some_and(Value::is_array) {
            read.junctions.clear();
        }
        Ok(read)
    }

    /// As the drawing keeps it.
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|error| {
            tracing::error!(%error, "a circuit model didn't serialise");
            Value::Null
        })
    }

    pub fn find(&self, id: &str) -> Option<&Element> {
        self.elements.iter().find(|el| el.id() == id)
    }

    /// The reusable block's definition with this name.
    pub fn subcircuit(&self, name: &str) -> Option<&SubCircuit> {
        self.subcircuits.iter().find(|def| def.name == name)
    }

    /// Every element, the reusable blocks' definitions' too: what the code needs to know of the
    /// drawing (a set, a symbol, a junction).
    pub fn all_elements(&self) -> impl Iterator<Item = &Element> {
        self.elements
            .iter()
            .chain(self.subcircuits.iter().flat_map(|def| def.elements.iter()))
    }

    pub fn find_mut(&mut self, id: &str) -> Option<&mut Element> {
        self.elements.iter_mut().find(|el| el.id() == id)
    }

    pub fn annotations(&self) -> impl Iterator<Item = &Annotation> {
        self.elements.iter().filter_map(|el| match el {
            Element::Annotation(a) => Some(a),
            _ => None,
        })
    }

    /// A fresh element id, unique in the model: one past the highest `e<n>` it has.
    pub fn new_id(&self) -> String {
        let highest = self
            .elements
            .iter()
            .filter_map(|el| el.id().strip_prefix('e')?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        format!("e{}", highest + 1)
    }

    /// The next free name with this prefix: U1, U2…
    pub fn next_name(&self, prefix: &str) -> String {
        (1..=u32::MAX)
            .map(|n| format!("{prefix}{n}"))
            .find(|name| self.elements.iter().all(|el| el.name() != Some(name)))
            .unwrap_or_default()
    }

    /// The catalogue as the first 2.0 builds knew it: a drawing with any other part, or an
    /// annotation, is a version 2 file, which they open as code.
    pub fn uses_newer_parts(&self) -> bool {
        const FIRST: [&str; 49] = [
            "resistor",
            "variable-resistor",
            "potentiometer",
            "impedance",
            "fuse",
            "capacitor",
            "polarised-capacitor",
            "variable-capacitor",
            "inductor",
            "variable-inductor",
            "voltage-source",
            "current-source",
            "ac-source",
            "controlled-voltage-source",
            "controlled-current-source",
            "battery",
            "cell",
            "switch-open",
            "switch-closed",
            "push-button",
            "changeover-switch",
            "diode",
            "led",
            "zener",
            "schottky",
            "photodiode",
            "npn",
            "pnp",
            "nmos",
            "pmos",
            "op-amp",
            "amplifier",
            "buffer",
            "and",
            "or",
            "not",
            "nand",
            "nor",
            "xor",
            "ammeter",
            "voltmeter",
            "lamp",
            "ground",
            "reference-ground",
            "signal-ground",
            "supply-up",
            "supply-down",
            "transformer",
            "transformer-core",
        ];
        const FIRST_MECHANICAL: [&str; 2] = ["mech-ground", "mech-pin"];
        self.all_elements().any(|el| match el.part_kind() {
            Some(kind) => !FIRST.contains(&kind) && !FIRST_MECHANICAL.contains(&kind),
            None => matches!(el, Element::Annotation(_)),
        })
    }

    /// A part of the sets 2.5 added, which builds up to 2.4 would write as a dot.
    pub fn uses_sets_of_2_5(&self) -> bool {
        self.all_elements().any(|el| {
            el.catalogue()
                .and_then(|part| part.set.as_deref())
                .is_some_and(|set| SETS_OF_2_5.contains(&set))
        })
    }

    /// The sets a drawing keeps whatever the Symbol sets dialog says: its own kind (the first
    /// kind of circuit it records), those it has parts from (a part two sets list, such as
    /// ground, keeps the first unless the drawing has the other), and Circuit for a drawing that
    /// has no kind of circuit among its sets or parts.
    pub fn sets_in_use(&self, sets: &[String]) -> Vec<String> {
        let parts: Vec<&CataloguePart> =
            self.all_elements().filter_map(Element::catalogue).collect();
        let mut used: Vec<String> = Vec::new();
        let add = |used: &mut Vec<String>, set: &str| {
            if !used.iter().any(|u| u == set) {
                used.push(set.to_owned());
            }
        };
        if let Some(own) = sets
            .iter()
            .find(|set| CIRCUIT_KINDS.contains(&set.as_str()))
        {
            add(&mut used, own);
        }
        for part in &parts {
            if let [only] = part.listed_in()[..] {
                add(&mut used, only);
            }
        }
        for part in &parts {
            let listed_in = part.listed_in();
            let has = |set: &&str| used.iter().chain(sets).any(|s| s == set);
            if listed_in.len() > 1 && !listed_in.iter().any(has) {
                add(&mut used, listed_in[0]);
            }
        }
        if !CIRCUIT_KINDS
            .iter()
            .any(|kind| used.iter().chain(sets).any(|s| s == kind))
        {
            add(&mut used, "circuitikz");
        }
        used
    }
}

/// A symbol variant: the part with its chosen options, sorted so the same set always gives the
/// same key (`nmos|bodydiode`).
pub fn variant_key(kind: &str, options: &[String]) -> String {
    let mut sorted: Vec<&str> = options.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    std::iter::once(kind)
        .chain(sorted)
        .collect::<Vec<_>>()
        .join("|")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_catalogue_is_2_8s() {
        assert_eq!(catalogue().len(), 203);
        assert_eq!(catalogue().iter().filter(|p| p.set.is_none()).count(), 120);
        let nmos = part("nmos").map(|p| p.pin_labels().collect::<Vec<_>>());
        assert_eq!(
            nmos,
            Some(vec![
                ("G", PinSide::Left),
                ("D", PinSide::Up),
                ("S", PinSide::Down)
            ])
        );
        assert_eq!(
            part("and").map(CataloguePart::set_id),
            Some("circuitikz-logic")
        );
        assert_eq!(part("text").map(CataloguePart::draws_symbol), Some(false));
        // nmos finds the depletion and bulk ones too, and MU Style's until it is switched off
        let sets = vec!["circuitikz".to_owned()];
        let found = rail_parts("nmos", &sets, &[]).len();
        let without = rail_parts("nmos", &sets, &["mu".to_owned()]).len();
        assert!(found > without && without >= 3, "{found} {without}");
    }

    #[test]
    fn a_2_8_model_reads_and_writes_back_what_it_had() {
        let model = json!({
            "elements": [
                { "id": "e1", "kind": "node", "type": "nmos", "at": { "x": 4, "y": 4 }, "name": "M1", "later": 1 },
                { "id": "e2", "kind": "path", "type": "resistor", "a": { "part": "e1", "pin": "D" }, "b": { "x": 4, "y": 12 },
                  "label": { "text": "R_1", "side": "^" }, "poles": ["*", ""] },
                { "id": "e3", "kind": "wire", "points": [{ "x": 0, "y": 0 }, { "part": "e1", "pin": "G" }], "routes": ["-|"],
                  "currents": [null] },
                { "id": "e4", "kind": "annotation", "shape": "line", "points": [{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }] }
            ],
            "junctions": [{ "part": "e1", "pin": "D" }]
        });
        let read = CircuitModel::read(&model).unwrap_or_default();
        assert_eq!(read.elements.len(), 4);
        assert_eq!(read.new_id(), "e5");
        assert_eq!(read.next_name("M"), "M2");
        let Some(Element::Path(r)) = read.find("e2") else {
            panic!("no resistor")
        };
        assert_eq!(r.a, End::pin("e1", "D"));
        assert_eq!(r.b.point(), Some(P::new(4., 12.)));
        // every key comes back, a later build's too
        let written = read.to_value();
        for (was, now) in model["elements"]
            .as_array()
            .into_iter()
            .flatten()
            .zip(written["elements"].as_array().into_iter().flatten())
        {
            for (key, value) in was.as_object().into_iter().flatten() {
                assert_eq!(
                    now.get(key).map(crate::format::js_json),
                    Some(crate::format::js_json(value)),
                    "{key}"
                );
            }
        }
        assert_eq!(written["junctions"], model["junctions"]);
        // something this build doesn't read opens as code
        assert!(
            CircuitModel::read(&json!({ "elements": [{ "id": "e1", "kind": "hologram" }] }))
                .is_err()
        );
        assert_eq!(CircuitModel::read(&json!({})), Ok(CircuitModel::default()));
    }

    #[test]
    fn sets_in_use_and_versions() {
        let model = |kinds: &[&str]| CircuitModel {
            elements: kinds
                .iter()
                .enumerate()
                .map(|(i, kind)| Element::Node(NodePart::new(format!("e{i}"), kind, P::default())))
                .collect(),
            junctions: Vec::new(),
            subcircuits: Vec::new(),
        };
        assert_eq!(model(&[]).sets_in_use(&[]), ["circuitikz"]);
        assert_eq!(
            model(&["and", "ground"]).sets_in_use(&[]),
            ["circuitikz-logic"]
        );
        assert_eq!(model(&["ground"]).sets_in_use(&[]), ["circuitikz"]);
        assert_eq!(
            model(&["fluid-manometer"]).sets_in_use(&["circuitikz-mech".to_owned()]),
            ["circuitikz-mech", "spx-fluid"]
        );
        assert!(!model(&["nmos"]).uses_newer_parts());
        assert!(model(&["nmos-depletion"]).uses_newer_parts() || part("nmos-depletion").is_none());
        assert!(model(&["fluid-manometer"]).uses_sets_of_2_5());
        assert_eq!(
            variant_key("nmos", &["b".to_owned(), "a".to_owned()]),
            "nmos|a|b"
        );
    }
}
