//! A circuit as Typst, drawn with Zap (a CeTZ circuit library; Blueprint 9A's Typst CeTZ):
//! wires, the parts Zap has, ground and supplies, labels and siunitx-style values, and reusable
//! blocks taken apart where they stand. Code the writer can't read back is kept as raw lines and
//! put back where it was.
//!
//! Zap isn't in the offline package cache, so this module is tested by writing code and reading it
//! back, and by compiling its labels with stand-ins for Zap's functions.

mod maths;
mod parse;

pub use parse::{looks_like_zap, parse};

use super::geometry::{Locator, placeholder_shape};
use super::model::{
    CircuitModel, Element, End, Mark, NodePart, PathPart, SubCircuitPart, Wire, part,
};
use super::subcircuits;
use crate::draw::{P, num};
use crate::format::DiagramCode;
use crate::i18n::t;
use crate::studio::{Anchor, RawBlock, StudioError};
use crate::studios::kit::typst_colour;
use crate::units::units_as_text;
use spectrum_ui::i18n::diagram::circuits::Key as K;
use std::collections::{HashMap, HashSet};

/// The Zap each Typst version can import, from the package's typst.toml (compiler), newest
/// first; the built-in Typst's when the project pins none. No Zap supports Typst before 0.13.
const ZAP: [(&str, &str); 2] = [("0.14.0", "0.6.0"), ("0.13.0", "0.4.0")];

/// The Zap version a Typst version can import.
pub fn zap_for(typst_version: &str) -> &'static str {
    if typst_version.is_empty() {
        return ZAP[0].1;
    }
    ZAP.iter()
        .find(|(minimum, _)| at_least(typst_version, minimum))
        .map_or(ZAP[ZAP.len() - 1].1, |(_, version)| *version)
}

/// Whether a is at least b, one version component at a time (0.14 is before 0.14.0).
#[allow(clippy::float_cmp, reason = "version parts are compared as numbers")]
fn at_least(version: &str, minimum: &str) -> bool {
    let parts = |text: &str| -> Vec<f64> {
        text.split('.')
            .map(|part| part.parse::<f64>().unwrap_or(0.))
            .collect()
    };
    let (version, minimum) = (parts(version), parts(minimum));
    for i in 0..version.len().max(minimum.len()) {
        let (have, want) = (
            version.get(i).copied().unwrap_or(0.),
            minimum.get(i).copied().unwrap_or(0.),
        );
        if have != want {
            return have > want;
        }
    }
    true
}

/// The imports and page line every Zap picture opens with; the page crops the picture when the
/// frame compiles it on its own, as fletcher's does.
pub fn header(version: &str) -> String {
    format!(
        "#import \"@preview/zap:{version}\"\n#set page(width: auto, height: auto, margin: 4pt) if sys.inputs.at(\"spectrum-diagram\", default: \"\") == \"standalone\"\n"
    )
}

/// The picture's opening and closing lines, and where a hand-written line goes back: before it
/// (BEFORE), inside it at the start ("") or after it (AFTER).
pub const OPEN: &str = "#zap.circuit({";
pub const CLOSE: &str = "})";
pub const BEFORE: &str = "<";
pub const AFTER: &str = ">";

/// One grid step in Zap's coordinates: CeTZ's centimetre, as CircuiTikZ's 0.25 cm.
const CM: f64 = crate::draw::GRID_CM;

fn coordinate(p: P) -> String {
    format!("({}, {})", num(p.x * CM), num(p.y * CM))
}

/// A string argument: a name or a Zap identifier.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A name as a Zap identifier: letters, digits and underscores, never starting with a digit.
fn ident(name: &str) -> String {
    let mut clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        clean.push('X');
    }
    if clean.starts_with(|c: char| c.is_ascii_digit()) {
        clean.insert(0, 'X');
    }
    clean
}

/// Typst markup as text: the characters that would start markup or a comment are escaped, and a
/// mark at the start that would make a list or a heading.
fn escaped(text: &str) -> String {
    let mut out = String::new();
    for (i, c) in text.chars().enumerate() {
        if matches!(
            c,
            '\\' | '#' | '*' | '_' | '$' | '\u{60}' | '[' | ']' | '<' | '>' | '@' | '~' | '/'
        ) || (i == 0 && matches!(c, '-' | '+' | '='))
        {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// [`escaped`] taken off again.
fn unescaped(markup: &str) -> String {
    let mut out = String::new();
    let mut chars = markup.chars();
    while let Some(c) = chars.next() {
        out.extend(if c == '\\' { chars.next() } else { Some(c) });
    }
    out
}

/// TeX maths as Typst has it, in its dollars.
fn maths_markup(tex: &str) -> String {
    format!("${}$", maths::to_typst(tex))
}

/// A text with its own `$…$` as Typst markup: its maths as maths, the rest escaped.
fn mixed(text: &str) -> String {
    let parts: Vec<&str> = text.split('$').collect();
    // a price, not maths
    if parts.len().is_multiple_of(2) {
        return escaped(text);
    }
    let part = |(i, part): (usize, &&str)| match i % 2 {
        0 => escaped(part),
        _ => maths_markup(part),
    };
    parts.iter().enumerate().map(part).collect()
}

/// Text as Typst markup: its own maths and TeX as maths, anything else escaped.
fn markup(text: &str) -> String {
    let text = text.trim();
    if !text.contains('$') && text.contains(['_', '^', '\\']) {
        maths_markup(text)
    } else {
        mixed(text)
    }
}

/// A part's label as Typst markup: maths, as CircuiTikZ sets it, unless it has `$…$` of its own.
fn reference(text: &str) -> String {
    let text = text.trim();
    if text.contains('$') {
        mixed(text)
    } else {
        maths_markup(text)
    }
}

/// A number as Typst maths reads it whole: `1e3` would be a 1 and a name.
fn number(text: &str) -> String {
    if text.chars().all(|c| c.is_ascii_digit() || c == '.') {
        text.to_owned()
    } else {
        quoted(text)
    }
}

/// A value typed with a unit (4.7<\kilo\ohm> or 10 kΩ), as Typst maths ($4.7 "k"Omega$).
fn value(text: &str) -> String {
    let trimmed = text.trim();
    if let Some((typed, unit)) = si_typed(trimmed) {
        return format!("${} {}$", number(typed), unit_typst(unit));
    }
    if let Some((typed, unit)) = trimmed.split_once(' ')
        && typed.parse::<f64>().is_ok()
        && !unit.contains(['$', '\\'])
    {
        return format!("${} {}$", number(typed), quoted(unit));
    }
    markup(trimmed)
}

/// Markup as an argument: maths alone needs no brackets.
fn argument(markup: &str) -> String {
    if markup.starts_with('$') && markup.ends_with('$') && markup.matches('$').count() == 2 {
        markup.to_owned()
    } else {
        format!("[{markup}]")
    }
}

/// The number and unit of a value typed for siunitx's \SI (4.7<\kilo\ohm>).
fn si_typed(text: &str) -> Option<(&str, &str)> {
    let (head, rest) = text.trim().split_once('<')?;
    let unit = rest.strip_suffix('>')?;
    (!head.contains('>') && !unit.is_empty() && !unit.contains(['<', '>']))
        .then(|| (head.trim(), unit.trim()))
}

/// A siunitx unit as Typst maths: \kilo\ohm is "k"Omega, \micro\ampere is "µA".
fn unit_typst(unit: &str) -> String {
    let text = units_as_text(&format!("\\unit{{{unit}}}")).replace('\\', "");
    let parts: Vec<String> = text
        .split('Ω')
        .map(|part| match part {
            "" => String::new(),
            part => quoted(part),
        })
        .collect();
    parts.join("Omega")
}

/// A line of the picture, with the element that wrote it: a raw block follows its anchor's.
struct Line<'a> {
    after: &'a str,
    text: String,
}

/// What a part of the catalogue is in Zap: the function, and the arguments its options imply.
struct ZapPart {
    name: &'static str,
    keys: Vec<String>,
    one: bool,
}

/// The Zap symbol for a catalogue part, when it has one, with the arguments its options imply.
fn zap_part(kind: &str, options: &[String], version: &str) -> Option<ZapPart> {
    let has = |option: &str| options.iter().any(|o| o == option);
    let (name, one): (&'static str, bool) = match kind {
        "resistor" | "impedance" | "variable-resistor" => ("resistor", false),
        "potentiometer" => ("potentiometer", false),
        "fuse" => ("fuse", false),
        "capacitor" | "curved-capacitor" | "polarised-capacitor" | "variable-capacitor" => {
            ("capacitor", false)
        }
        "inductor" | "tapped-inductor" | "variable-inductor" => ("inductor", false),
        "voltage-source" | "controlled-voltage-source" => ("vsource", false),
        "ac-source" => ("acvsource", false),
        "current-source" | "controlled-current-source" => ("isource", false),
        "battery" => ("battery", false),
        "cell" => ("cell", false),
        "switch-open" | "switch-closed" | "switch-closing" | "switch-opening" => ("switch", false),
        "push-button" => ("button", false),
        "diode" | "schottky" | "zener" | "zener-z" => ("diode", false),
        "led" => ("led", false),
        "photodiode" => ("photodiode", false),
        "lamp" => ("lamp", false),
        "ammeter" => ("ammeter", false),
        "voltmeter" => ("voltmeter", false),
        "npn" => ("npn", true),
        "pnp" => ("pnp", true),
        "nmos" | "nmos-bulk" | "nfet" | "mu-nmos" => ("nmos", true),
        "pmos" | "pmos-bulk" | "pfet" | "mu-pmos" => ("pmos", true),
        "nmosd" | "nfetd" | "mu-nmosd" => ("nmosd", true),
        "pmosd" | "pfetd" | "mu-pmosd" => ("pmosd", true),
        "njfet" => ("njfet", true),
        "pjfet" => ("pjfet", true),
        "op-amp" => ("opamp", true),
        "and" => ("land", true),
        "or" => ("lor", true),
        "not" => ("lnot", true),
        "nand" => ("lnand", true),
        "nor" => ("lnor", true),
        "xor" => ("lxor", true),
        "xnor" => ("lxnor", true),
        "ground" | "signal-ground" => ("ground", true),
        "reference-ground" => (
            if version == "0.6.0" {
                "rground"
            } else {
                "ground"
            },
            true,
        ),
        "supply-up" => ("vcc", true),
        "supply-down" => ("vee", true),
        "terminal" => ("node", true),
        "antenna" | "rx-antenna" | "tx-antenna" => ("antenna", true),
        _ => return None,
    };
    let mut args: Vec<String> = Vec::new();
    match kind {
        "variable-resistor" | "variable-capacitor" | "variable-inductor" => {
            args.push("variable: true".into());
        }
        "polarised-capacitor" => args.push("polarized: true".into()),
        "controlled-voltage-source" | "controlled-current-source" => {
            args.push("dependent: true".into());
        }
        "switch-closed" => args.push("closed: true".into()),
        "zener" | "zener-z" => args.push("type: \"zener\"".into()),
        "schottky" => args.push("type: \"schottky\"".into()),
        "terminal" => args.push("fill: false".into()),
        _ => {}
    }
    if has("tr circle") && matches!(name, "npn" | "pnp") {
        args.push("envelope: true".into());
    }
    if has("invert") && name == "opamp" {
        args.push("invert: true".into());
    }
    Some(ZapPart {
        name,
        keys: args,
        one,
    })
}

/// The writer: each element as a Zap call, its coordinates resolved so a pin is where it is.
struct Writer<'a> {
    model: &'a CircuitModel,
    locator: Locator<'a>,
    version: &'static str,
    names: HashMap<String, String>,
    taken: HashSet<String>,
}

impl<'a> Writer<'a> {
    fn new(model: &'a CircuitModel, version: &'static str) -> Self {
        Self {
            model,
            locator: Locator::new(model, &placeholder_shape),
            version,
            names: HashMap::new(),
            taken: HashSet::new(),
        }
    }

    fn at(&self, end: &End) -> P {
        self.locator.pos(end)
    }

    /// The name a part has in the code: its own, made a unique identifier.
    fn name_of(&mut self, id: &str, wanted: Option<&str>) -> String {
        if let Some(name) = self.names.get(id) {
            return name.clone();
        }
        let base = ident(wanted.filter(|w| !w.trim().is_empty()).unwrap_or(id));
        let mut name = base.clone();
        let mut n = 2;
        while self.taken.contains(&name) {
            name = format!("{base}_{n}");
            n += 1;
        }
        self.taken.insert(name.clone());
        self.names.insert(id.to_owned(), name.clone());
        name
    }

    /// Turning a part: Zap's angle in 0.6, its rotate before, and scale for a flip.
    fn turns(&self, rotate: f64, flip_x: bool, flip_y: bool) -> Vec<String> {
        let mut keys = Vec::new();
        let rotate = rotate.rem_euclid(360.);
        if rotate != 0. {
            let key = if self.version == "0.6.0" {
                "angle"
            } else {
                "rotate"
            };
            keys.push(format!("{key}: {rotate}deg"));
        }
        if flip_x || flip_y {
            keys.push(self.scale(flip_x, flip_y));
        }
        keys
    }

    /// A mirror: Zap 0.6 takes a dictionary, 0.4 an array of two floats.
    fn scale(&self, flip_x: bool, flip_y: bool) -> String {
        let x = if flip_x { -1 } else { 1 };
        let y = if flip_y { -1 } else { 1 };
        if self.version == "0.6.0" {
            format!("scale: (x: {x}, y: {y})")
        } else {
            format!("scale: ({x}.0, {y}.0)")
        }
    }

    /// Keys as call arguments.
    fn args(keys: &[String]) -> String {
        if keys.is_empty() {
            String::new()
        } else {
            format!(", {}", keys.join(", "))
        }
    }

    /// A two-terminal part's label: its reference, and below it its value (a circuitikz l and
    /// a; Zap has one label, so both go in it, a line apart).
    fn label(path: &PathPart) -> Option<String> {
        let named = path
            .label
            .as_ref()
            .map(|label| label.text.trim())
            .filter(|text| !text.is_empty())
            .map(reference);
        let value = path
            .value
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(value);
        match (named, value) {
            (Some(label), Some(value)) => Some(format!("[{label} \\ {value}]")),
            (Some(label), None) => Some(format!("[{label}]")),
            (None, Some(value)) => Some(format!("[{value}]")),
            (None, None) => None,
        }
    }

    /// A mark's content, as in `i: $i_1$`.
    fn mark(key: char, mark: Option<&Mark>) -> Option<String> {
        let mark = mark.filter(|m| !m.text.trim().is_empty())?;
        Some(format!("{key}: {}", argument(&value(&mark.text))))
    }

    fn path_line(&mut self, path: &PathPart) -> String {
        let kind = part(&path.kind);
        let (a, b) = (self.at(&path.a), self.at(&path.b));
        // a voltage between two points draws nothing in CircuiTikZ; a wire between them keeps
        // the connection and its current, the closest Zap has
        if kind.is_some_and(|p| p.tikz == "open") {
            let name = self.name_of(&path.id, path.name.as_deref());
            let mut args = vec![format!("name: {}", quoted(&name))];
            if let Some(mark) = Self::mark('i', path.current.as_ref()) {
                args.push(mark);
            }
            return format!(
                "wire({}, {}{})",
                coordinate(a),
                coordinate(b),
                Self::args(&args)
            );
        }
        let Some(zap) = kind.and_then(|p| zap_part(&p.id, &path.options, self.version)) else {
            return self.block_path(path, kind.map_or("part", |p| p.label.as_str()));
        };
        // a symbol Zap draws at one point (a transistor, a ground) isn't a part between two
        if zap.one {
            return self.block_path(path, kind.map_or("part", |p| p.label.as_str()));
        }
        let name = self.name_of(&path.id, path.name.as_deref());
        let mut args: Vec<String> = zap.keys.clone();
        if let Some(label) = Self::label(path) {
            args.push(format!("label: {label}"));
        }
        if let Some(mark) = Self::mark('u', path.voltage.as_ref()) {
            args.push(mark);
        }
        if let Some(mark) = Self::mark('i', path.current.as_ref()) {
            args.push(mark);
        }
        if let Some(mark) = Self::mark('f', path.flow.as_ref()) {
            args.push(mark);
        }
        // a part turned end for end, or across its wire: Zap's scale in the symbol's own frame
        if path.invert || path.mirror {
            args.push(self.scale(path.invert, path.mirror));
        }
        format!(
            "{}({}, {}, {}{})",
            zap.name,
            quoted(&name),
            coordinate(a),
            coordinate(b),
            Self::args(&args)
        )
    }

    fn node_line(&mut self, node: &NodePart) -> String {
        let kind = part(&node.kind);
        if kind.is_some_and(|p| p.tikz.is_empty()) {
            return self.text(node);
        }
        let Some(zap) = kind.and_then(|p| zap_part(&p.id, &node.options, self.version)) else {
            return self.block_node(node, kind.map_or("part", |p| p.label.as_str()));
        };
        let name = self.name_of(&node.id, node.name.as_deref());
        let mut args = zap.keys.clone();
        // a designator is shown on the canvas for a transistor or an amplifier
        if let Some(label) = node.name.as_deref().filter(|l| !l.trim().is_empty())
            && matches!(
                zap.name,
                "nmos" | "pmos" | "nmosd" | "pmosd" | "npn" | "pnp" | "njfet" | "pjfet" | "opamp"
            )
        {
            args.push(format!("label: [{}]", escaped(label)));
        }
        if let Some(text) = node.text.as_deref().filter(|text| !text.trim().is_empty())
            && kind.is_some_and(|p| p.text)
        {
            args.push(format!("label: {}", argument(&markup(text))));
        }
        args.extend(self.turns(node.rotate.unwrap_or(0.), node.flip_x, node.flip_y));
        format!(
            "{}({}, {}{})",
            zap.name,
            quoted(&name),
            coordinate(node.at),
            Self::args(&args)
        )
    }

    /// Text: CeTZ content at its point, its look kept where Typst has the same words.
    fn text(&mut self, node: &NodePart) -> String {
        let name = self.name_of(&node.id, node.name.as_deref());
        let raw = node.text.as_deref().unwrap_or_default();
        let inner = format!("[{}]", mixed(raw));
        let body = match node
            .colour
            .as_deref()
            .filter(|c| !c.is_empty() && *c != "black")
        {
            Some(colour) => format!("text(fill: {}){inner}", typst_colour(colour)),
            None => inner,
        };
        format!(
            "cetz.draw.content({}, {}, anchor: \"center\", name: {})",
            coordinate(node.at),
            body,
            quoted(&name)
        )
    }

    /// A part Zap hasn't: a box between its ends with what it is written in it, so the circuit
    /// still draws.
    fn block_path(&mut self, path: &PathPart, title: &str) -> String {
        let (lo, hi) = super::canvas::block_box(self.at(&path.a), self.at(&path.b));
        let name = self.name_of(&path.id, path.name.as_deref());
        let label = Self::label(path).unwrap_or_else(|| format!("[{}]", escaped(title)));
        Self::block(lo, hi, &name, &label)
    }

    /// A placed part Zap hasn't: a box round its point.
    fn block_node(&mut self, node: &NodePart, title: &str) -> String {
        let half = 1.5;
        let (lo, hi) = (
            P::new(node.at.x - half, node.at.y - half),
            P::new(node.at.x + half, node.at.y + half),
        );
        let name = self.name_of(&node.id, node.name.as_deref());
        let label = match (&node.name, &node.text) {
            (Some(name), _) => escaped(name),
            (None, Some(text)) => markup(text),
            (None, None) => escaped(title),
        };
        Self::block(lo, hi, &name, &format!("[{label}]"))
    }

    /// The box, and what is written at its middle: an anchor is named in a string.
    fn block(lo: P, hi: P, name: &str, label: &str) -> String {
        format!(
            "cetz.draw.rect({}, {}, name: {}, stroke: 0.8pt)\n  cetz.draw.content({}, {label})",
            coordinate(lo),
            coordinate(hi),
            quoted(name),
            quoted(&format!("{name}.center")),
        )
    }

    fn wire_line(&mut self, wire: &Wire) -> Option<String> {
        let ends: Vec<P> = wire.points.iter().map(|end| self.at(end)).collect();
        let corners = super::geometry::wire_path(&ends, &wire.routes);
        if corners.len() < 2 {
            return None;
        }
        let coords: Vec<String> = corners.iter().map(|p| coordinate(*p)).collect();
        let arrows = wire.arrows.as_deref().unwrap_or_default();
        if arrows.is_empty() {
            let mut args: Vec<String> = Vec::new();
            if let Some(mark) = Self::mark(
                'i',
                (0..wire.points.len().saturating_sub(1)).find_map(|i| wire.current(i)),
            ) {
                args.push(mark);
            }
            return Some(format!("wire({}{})", coords.join(", "), Self::args(&args)));
        }
        let mut marks: Vec<String> = Vec::new();
        if matches!(arrows, "->" | "<->") {
            marks.push("end: \">\"".into());
        }
        if matches!(arrows, "<-" | "<->") {
            marks.push("start: \">\"".into());
        }
        Some(format!(
            "cetz.draw.line({}, mark: ({}), stroke: 0.6pt)",
            coords.join(", "),
            marks.join(", ")
        ))
    }

    fn junction_line(at: P) -> String {
        format!(
            "cetz.draw.circle({}, radius: 0.06, fill: black)",
            coordinate(at)
        )
    }

    fn element_line(&mut self, el: &Element) -> Option<String> {
        match el {
            Element::Path(path) => Some(self.path_line(path)),
            Element::Node(node) => Some(self.node_line(node)),
            Element::Wire(wire) => self.wire_line(wire),
            Element::SubCircuit(sub) => self.subcircuit_line(sub),
            // annotations are TikZ drawings over the circuit; Zap keeps the circuit, not the
            // overlay
            Element::Annotation(_) => None,
        }
    }

    /// A block still in the picture (one the flattening couldn't take apart): its pins as nodes.
    fn subcircuit_line(&mut self, sub: &SubCircuitPart) -> Option<String> {
        let mut lines: Vec<String> = Vec::new();
        if let Some(def) = self.model.subcircuit(&sub.kind) {
            for pin in &def.pins {
                let offset = super::geometry::place_node_offset(sub.into(), pin.at);
                let at = P::new(sub.at.x + offset.x, sub.at.y + offset.y);
                lines.push(format!(
                    "cetz.draw.content({}, [{}], anchor: \"center\")",
                    coordinate(at),
                    escaped(&pin.name)
                ));
            }
        }
        (!lines.is_empty()).then(|| lines.join("\n  "))
    }
}

/// The circuit as a Zap picture, with the raw lines parse kept put back at their anchors.
///
/// # Errors
/// A block that contains itself can't be flattened.
pub fn code(
    model: &CircuitModel,
    raw: &[RawBlock],
    typst_version: &str,
) -> Result<DiagramCode, StudioError> {
    let flat = subcircuits::flattened(model, &placeholder_shape)
        .ok_or_else(|| StudioError::Unsupported(t(K::SelfContaining).into()))?;
    let version = zap_for(typst_version);
    let mut writer = Writer::new(&flat, version);
    let mut lines: Vec<Line> = Vec::new();
    // wires first, then what sits on them, then dots: Zap draws in order
    for el in &flat.elements {
        if let Element::Wire(wire) = el
            && let Some(text) = writer.wire_line(wire)
        {
            lines.push(Line {
                after: &wire.id,
                text,
            });
        }
    }
    for el in &flat.elements {
        if matches!(el, Element::Wire(_)) {
            continue;
        }
        if let Some(text) = writer.element_line(el) {
            lines.push(Line {
                after: el.id(),
                text,
            });
        }
    }
    for junction in &flat.junctions {
        lines.push(Line {
            after: "",
            text: Writer::junction_line(writer.locator.pos(junction)),
        });
    }

    let kept = |key: &str| -> String {
        let mut out = String::new();
        for block in raw
            .iter()
            .filter(|b| matches!(&b.anchor, Anchor::In(k) if k == key))
        {
            out.push_str(&block.text);
            if !block.text.ends_with('\n') {
                out.push('\n');
            }
        }
        out
    };

    let mut body = String::new();
    let opening = kept(BEFORE);
    if opening.is_empty() {
        body.push_str(&header(version));
    } else {
        body.push_str(&opening);
    }
    body.push_str(OPEN);
    body.push('\n');
    body.push_str("  import zap: *\n");
    body.push_str(&kept(""));
    for line in &lines {
        for text_line in line.text.lines() {
            body.push_str("  ");
            body.push_str(text_line);
            body.push('\n');
        }
        body.push_str(&kept(line.after));
    }
    // a kept line is never dropped: one whose element is gone ends the picture
    let placed: HashSet<&str> = lines.iter().map(|line| line.after).collect();
    for block in raw {
        if let Anchor::In(key) = &block.anchor
            && !matches!(key.as_str(), "" | BEFORE | AFTER)
            && !placed.contains(key.as_str())
        {
            body.push_str(&block.text);
            if !block.text.ends_with('\n') {
                body.push('\n');
            }
        }
    }
    body.push_str(CLOSE);
    body.push('\n');
    body.push_str(&kept(AFTER));
    Ok(DiagramCode {
        body,
        packages: Vec::new(),
        libraries: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
