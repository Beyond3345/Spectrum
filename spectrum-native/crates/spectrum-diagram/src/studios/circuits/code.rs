//! The circuit as circuitikz code (2.8's `code.ts`): one `\draw` or `\node` per element with plain
//! coordinates in cm, and the style as picture options and `\ctikzset`, so the document's
//! preamble needs only `\usepackage{circuitikz}`. A part from another symbol set is a `\pic`,
//! defined inside the picture (only the ones used); Spectrum's own circuitikz shapes (MU Style)
//! are declared in the picture too, only when it uses one.

use super::geometry::{Locator, Turn, measured, placeholder_shape};
use super::labels::{MarkAt, Marks, mark_layout, pin_texts};
use super::model::{
    CircuitModel, Element, End, Mark, NodePart, PathPart, SubCircuit, SubCircuitPart, Wire,
    catalogue, part,
};
use super::style::{CircuitStyle, DEFAULT_LENGTH, VOLTAGE_SHIFT};
use super::subcircuits;
use crate::draw::annotate::{self, Annotation, anchor_for};
use crate::draw::{coordinate, num, sets};
use crate::format::{DiagramCode, js_number};
use crate::studio::{Anchor, RawBlock};
use crate::studios::kit::label_tex;
use crate::units::{UnitWriter, maths_packages};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

/// TikZ-level keys go on the picture; circuitikz's own go in `\ctikzset` at its start. Every key
/// is written, defaults too, so a document's own circuitikz options or `\ctikzset` can't make the
/// PDF differ from the preview.
pub fn style_code(style: &CircuitStyle, signs: bool) -> (String, String) {
    let logic = style.logic_keys();
    let mut picture = vec![
        style.preset.to_owned(),
        format!("{} inductors", style.inductors.unwrap_or(style.preset)),
        format!("{} resistors", style.resistors.unwrap_or(style.preset)),
        format!("{} voltages", style.voltages()),
        format!("voltage dir={}", style.voltage_dir.unwrap_or("noold")),
    ];
    // only when chosen, so a drawing from before the choice writes what it did
    picture.extend(logic.iter().filter(|k| k.ends_with(" ports")).cloned());
    let mut ctikz: Vec<String> = logic
        .iter()
        .filter(|k| !k.ends_with(" ports"))
        .cloned()
        .collect();
    ctikz.push(format!("label/align={}", style.labels.unwrap_or("smart")));
    ctikz.push(format!("diode={}", style.diodes.unwrap_or("empty")));
    ctikz.push(format!(
        "bipoles/length={}cm",
        num(style.length.unwrap_or(DEFAULT_LENGTH))
    ));
    // only then, so a drawing without them writes what it did
    if signs {
        ctikz.push(format!("voltage shift={}", num(VOLTAGE_SHIFT)));
    }
    (
        picture.join(", "),
        format!("\\ctikzset{{{}}}", ctikz.join(", ")),
    )
}

/// Text the user typed is maths unless it brings its own `$…$`.
pub fn maths(text: &str) -> String {
    let text = label_tex(text);
    if text.contains('$') {
        text
    } else {
        format!("${text}$")
    }
}

/// A TikZ node name: letters, digits, `-` and `_`.
pub fn clean_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        .collect()
}

fn safe_name(name: &str) -> String {
    let clean = clean_name(name);
    if clean.is_empty() {
        "X".to_owned()
    } else {
        clean
    }
}

/// `4.7<\kilo\ohm>`: the number and the unit of a value typed for siunitx's `\SI`.
fn si_typed(text: &str) -> Option<(&str, &str)> {
    let (head, rest) = text.trim().split_once('<')?;
    let unit = rest.strip_suffix('>')?;
    (!head.contains('>') && !unit.is_empty() && !unit.contains(['<', '>']))
        .then(|| (head.trim(), unit.trim()))
}

/// Whether the drawing marks a voltage with + and −: circuitikz's voltage shift is then written.
pub fn has_signs(model: &CircuitModel, style: &CircuitStyle) -> bool {
    style.signs()
        && model
            .elements
            .iter()
            .any(|el| matches!(el, Element::Path(p) if Mark::written(p.voltage.as_ref())))
}

/// Writes a model's elements, one at a time: the names it gives parts are the model's whole.
pub struct Writer<'a> {
    model: &'a CircuitModel,
    pub style: CircuitStyle,
    /// The hand-written lines kept inside the reusable blocks ([`block_key`]).
    pub raw: &'a [RawBlock],
    by_id: HashMap<&'a str, &'a Element>,
    /// The parts that need a name in the code: something attaches to one of their anchors.
    named: HashSet<&'a str>,
    names: HashMap<&'a str, String>,
    units: UnitWriter,
    siunitx_used: bool,
}

impl<'a> Writer<'a> {
    pub fn new(model: &'a CircuitModel, style: CircuitStyle) -> Self {
        let by_id: HashMap<&str, &Element> =
            model.elements.iter().map(|el| (el.id(), el)).collect();
        let mut named: HashSet<&str> = HashSet::new();
        let mut ends: Vec<&End> = Vec::new();
        for el in &model.elements {
            match el {
                Element::Wire(wire) => ends.extend(&wire.points),
                Element::Path(path) => ends.extend([&path.a, &path.b]),
                _ => {}
            }
        }
        ends.extend(&model.junctions);
        for end in ends {
            let mut end = end;
            // a path part's own end is wherever that end is
            for _ in 0..6 {
                let End::Pin { part, pin } = end else { break };
                match by_id.get(part.as_str()) {
                    Some(Element::Node(node)) => {
                        named.insert(&node.id);
                        break;
                    }
                    Some(Element::Path(path)) if pin == "a" => end = &path.a,
                    Some(Element::Path(path)) if pin == "b" => end = &path.b,
                    Some(Element::Path(path)) => {
                        named.insert(&path.id);
                        break;
                    }
                    Some(Element::SubCircuit(_)) => {
                        named.insert(part.as_str());
                        break;
                    }
                    _ => break,
                }
            }
        }
        // and when its pins are labelled, at its anchors
        for el in &model.elements {
            if let Element::Node(node) = el
                && !pin_texts(node).is_empty()
            {
                named.insert(&node.id);
            }
        }
        // wires bind by element id; repeated or sanitised names must not send them to another part
        let mut in_code: HashMap<&str, String> = HashMap::new();
        let mut taken: HashSet<String> = HashSet::new();
        for el in model.elements.iter().filter(|el| el.is_part()) {
            let base = safe_name(el.name().filter(|n| !n.is_empty()).unwrap_or(el.id()));
            let mut name = base.clone();
            let mut n = 2;
            while taken.contains(&name) {
                name = format!("{base}_{n}");
                n += 1;
            }
            taken.insert(name.clone());
            in_code.insert(el.id(), name);
        }
        let units = UnitWriter::new(style.si_units, style.physics);
        Self {
            model,
            style,
            raw: &[],
            by_id,
            named,
            names: in_code,
            units,
            siunitx_used: false,
        }
    }

    /// The name a part has in the code.
    pub fn name_of(&self, id: &str) -> String {
        self.names.get(id).cloned().unwrap_or_else(|| safe_name(id))
    }

    fn at(&self, end: &End) -> String {
        self.at_depth(end, 0)
    }

    fn at_depth(&self, end: &End, depth: u8) -> String {
        let (id, pin) = match end {
            End::Point(p) => return coordinate(*p),
            End::Pin { part, pin } => (part.as_str(), pin.as_str()),
        };
        match self.by_id.get(id) {
            Some(Element::Path(path)) if depth <= 4 && pin == "a" => {
                self.at_depth(&path.a, depth + 1)
            }
            Some(Element::Path(path)) if depth <= 4 && pin == "b" => {
                self.at_depth(&path.b, depth + 1)
            }
            Some(el) if depth <= 4 && el.is_part() => {
                // a pic and a reusable block name their pins' coordinates <pic>-<pin>
                let pic =
                    el.catalogue().is_some_and(|p| p.set.is_some()) || el.sub_circuit().is_some();
                let pin = if el.sub_circuit().is_some() {
                    clean_name(pin)
                } else {
                    pin.to_owned()
                };
                format!("({}{}{pin})", self.name_of(id), if pic { '-' } else { '.' })
            }
            _ => "(0,0)".to_owned(),
        }
    }

    pub(super) fn value(&mut self, text: &str) -> String {
        if self.style.si_units {
            return self.units.typed(text).unwrap_or_else(|| maths(text));
        }
        match si_typed(text).filter(|_| self.style.siunitx) {
            Some((number, unit)) => {
                self.siunitx_used = true;
                format!("\\SI{{{number}}}{{{unit}}}")
            }
            None => maths(text),
        }
    }

    fn mark(&mut self, letter: char, mark: Option<&Mark>) -> String {
        match mark.filter(|m| !m.text.trim().is_empty()) {
            Some(m) => format!(
                "{letter}{}{}={{{}}}",
                m.side.as_deref().unwrap_or(""),
                m.dir.as_deref().unwrap_or(""),
                self.value(&m.text)
            ),
            None => String::new(),
        }
    }

    /// A current or flow moved off a side ([`mark_layout`]): its new side, before the symbol as
    /// `>` or `<` first.
    fn moved(&mut self, letter: char, mark: &Mark, at: MarkAt) -> String {
        let side = if at.side > 0 { '^' } else { '_' };
        // with no direction, i_ keeps the current's own end and way; a flow is forwards
        let dir = match mark.dir.as_deref().filter(|d| !d.is_empty()) {
            Some(dir) => dir,
            None if letter == 'f' && at.start => ">",
            None => "",
        };
        let keys = if !dir.is_empty() && at.start {
            format!("{dir}{side}")
        } else {
            format!("{side}{dir}")
        };
        format!("{letter}{keys}={{{}}}", self.value(&mark.text))
    }

    fn placed(&mut self, letter: char, mark: Option<&Mark>, at: Option<MarkAt>) -> String {
        match (mark, at) {
            (Some(mark), Some(at)) if at.moved => self.moved(letter, mark, at),
            _ => self.mark(letter, mark),
        }
    }

    /// Two lines above a part grow up from its edge and below it down; beside an upright part,
    /// centred on its middle.
    // ponytail: with label/align=rotate an upright part's lines turn too, and stay centred
    fn stack_align(&self, el: &PathPart, side: i8) -> &'static str {
        let locator = Locator::new(self.model, &placeholder_shape);
        let (a, b) = (locator.pos(&el.a), locator.pos(&el.b));
        let length = match a.distance(b) {
            0. => 1.,
            length => length,
        };
        let up = (b.x - a.x) / length * f64::from(side);
        if up > 0.1 {
            "l2 valign=b"
        } else if up < -0.1 {
            "l2 valign=t"
        } else {
            ""
        }
    }

    /// The order circuitikz reads them in: part, options, mirror, invert, poles, size, name, text,
    /// label, voltage, current, flow.
    pub fn path_line(&mut self, el: &PathPart) -> String {
        let part = part(&el.kind);
        let layout = mark_layout(&Marks::from(el), &self.style);
        let side_key = |side: i8| if side > 0 { "^" } else { "_" };
        let label = el
            .label
            .as_ref()
            .filter(|l| !l.text.trim().is_empty())
            .map(|l| maths(&l.text))
            .unwrap_or_default();
        let shown = match el.value.as_deref().filter(|v| !v.trim().is_empty()) {
            Some(value) => self.value(value),
            None => String::new(),
        };
        let current = self.placed('i', el.current.as_ref(), layout.current);
        let flow = self.placed('f', el.flow.as_ref(), layout.flow);
        let (from, to) = el.poles.clone().unwrap_or_default();
        let mut keys: Vec<String> = vec![
            part.map(|p| p.tikz.as_str())
                .filter(|t| !t.is_empty())
                .unwrap_or("short")
                .to_owned(),
        ];
        keys.extend(el.options.iter().cloned());
        if el.mirror {
            keys.push("mirror".into());
        }
        if el.invert {
            keys.push("invert".into());
        }
        if !from.is_empty() || !to.is_empty() {
            keys.push(format!("{from}-{to}"));
        }
        #[allow(clippy::float_cmp, reason = "2.8 drops exactly the style's size")]
        if let Some(size) = el.size.filter(|s| *s != 0. && *s != 1.) {
            keys.push(format!(
                "bipoles/length={}cm",
                num(self.style.length.unwrap_or(DEFAULT_LENGTH) * size)
            ));
        }
        if el.name.as_deref().is_some_and(|n| !n.is_empty()) || self.named.contains(el.id.as_str())
        {
            keys.push(format!("name={}", self.name_of(&el.id)));
        }
        if let Some(text) = el.text.as_deref().filter(|t| !t.trim().is_empty())
            && part.is_some_and(|p| p.text)
        {
            keys.push(format!("t={{{text}}}"));
        }
        // label and value as two lines (circuitikz's l2) when a voltage takes the other side; the
        // value, when it is above, as a^
        if layout.stacked {
            keys.push("l2 halign=c".into());
            keys.push(self.stack_align(el, layout.label).to_owned());
            keys.push(format!(
                "l2{}={{{label}}} and {{{shown}}}",
                side_key(layout.label)
            ));
        } else {
            if !label.is_empty() {
                let side = if layout.label < 0 { "_" } else { "" };
                keys.push(format!("l{side}={{{label}}}"));
            }
            if !shown.is_empty() {
                let side = if layout.value > 0 { "^" } else { "" };
                keys.push(format!("a{side}={{{shown}}}"));
            }
        }
        keys.push(self.mark('v', el.voltage.as_ref()));
        keys.push(current);
        keys.push(flow);
        keys.retain(|key| !key.is_empty());
        format!(
            "\\draw {} to[{}] {};",
            self.at(&el.a),
            keys.join(", "),
            self.at(&el.b)
        )
    }

    /// A placed part's line, and a line for each letter or number beside its pins.
    pub fn node_line(&self, el: &NodePart) -> String {
        let part = part(&el.kind);
        let turns = Some(turn_keys(el.into())).filter(|keys| !keys.is_empty());
        let has_name = el.name.as_deref().is_some_and(|n| !n.is_empty());
        let name = if has_name || self.named.contains(el.id.as_str()) {
            format!(" ({})", self.name_of(&el.id))
        } else {
            String::new()
        };
        let text = el.text.as_deref().filter(|_| part.is_some_and(|p| p.text));
        let bracketed = |keys: &[String]| {
            if keys.is_empty() {
                String::new()
            } else {
                format!("[{}]", keys.join(", "))
            }
        };
        let at = coordinate(el.at);
        if let Some(pic) = part.filter(|p| p.set.is_some()) {
            // a set's shape that takes text gets it as the pic's text; a manometer's liquid and
            // levels are its options
            let mut keys = el.options.clone();
            keys.extend(turns);
            if let Some(text) = text.filter(|t| !t.trim().is_empty()) {
                keys.push(format!("pic text={{{}}}", label_tex(text)));
            }
            return format!("\\pic{}{name} at {at} {{{}}};", bracketed(&keys), pic.tikz);
        }
        // Text is a plain node: its keys are only its look and the turns
        let mut keys = match part {
            Some(p) if p.tikz.is_empty() => {
                annotate::text_keys(el.colour.as_deref(), el.bold, el.italic, el.font.as_deref())
            }
            Some(p) => vec![p.tikz.clone()],
            None => vec!["circ".to_owned()],
        };
        keys.extend(el.options.iter().cloned());
        keys.extend(turns);
        let mut line = format!(
            "\\node{}{name} at {at} {{{}}};",
            bracketed(&keys),
            label_tex(text.unwrap_or(""))
        );
        // Label pins: a small letter beside each pin, a line each after the part
        for spot in pin_texts(el) {
            let _ = write!(
                line,
                "\n\\node[font=\\scriptsize, anchor={}] at ({}.{}) {{{}}};",
                anchor_for(spot.dir),
                self.name_of(&el.id),
                spot.pin,
                spot.letter
            );
        }
        line
    }

    /// A reusable block's pic, named when something holds one of its pins, so a wire can end on
    /// `(name-pin)`.
    pub fn subcircuit_pic(&self, el: &SubCircuitPart) -> String {
        let keys = turn_keys(el.into());
        let has_name = el.name.as_deref().is_some_and(|n| !n.is_empty());
        let name = if has_name || self.named.contains(el.id.as_str()) {
            format!(" ({})", self.name_of(&el.id))
        } else {
            String::new()
        };
        let options = if keys.is_empty() {
            String::new()
        } else {
            format!("[{keys}]")
        };
        format!(
            "\\pic{options}{name} at {} {{spectrum/subcircuit/{}}};",
            coordinate(el.at),
            clean_name(&el.kind)
        )
    }

    /// A reusable block's line. TikZ turns the points of a turned or flipped pic and leaves the
    /// symbols on them upright, so such a block is drawn from its parts as they are turned: its
    /// pic is defined again for that one, with the pic's own turn taken back first.
    pub fn subcircuit_line(&self, el: &SubCircuitPart) -> String {
        let pic = self.subcircuit_pic(el);
        let turn = Turn::from(el);
        let Some(def) = self
            .model
            .subcircuit(&el.kind)
            .filter(|_| !turn_keys(turn).is_empty())
        else {
            return pic;
        };
        let shape_of = |kind: &str, options: &[String]| {
            measured(self.style.preset, kind)
                .map_or_else(|| placeholder_shape(kind, options), |m| m.shape)
        };
        let mut lines = vec![format!("{}{{", turned_block(&clean_name(&def.name)))];
        if turn.flip_y {
            lines.push("\\pgftransformyscale{-1}".to_owned());
        }
        if turn.flip_x {
            lines.push("\\pgftransformxscale{-1}".to_owned());
        }
        let rotate = turn.rotate.rem_euclid(360.);
        if rotate != 0. {
            lines.push(format!("\\pgftransformrotate{{-{}}}", js_number(rotate)));
        }
        let blocks = &self.model.subcircuits;
        lines.extend(self.block_body(&subcircuits::turned(def, turn, blocks, &shape_of), turn));
        lines.extend(["}]".to_owned(), pic, "\\end{scope}".to_owned()]);
        lines.join("\n")
    }

    /// A reusable block as a TikZ pic: its pins as coordinates named `-pin`, then its parts and
    /// wires in the block's own frame. The pic's scope keeps their names to itself.
    pub fn subcircuit_definition(&self, def: &SubCircuit) -> Vec<String> {
        let mut body = vec![format!(
            "\\tikzset{{spectrum/subcircuit/{}/.pic={{",
            clean_name(&def.name)
        )];
        body.push(format!("% {}", def.title()));
        body.extend(self.block_body(def, Turn::default()));
        body.push("}}".to_owned());
        body
    }

    /// What a block's pic draws. The hand-written lines kept under the block's name
    /// ([`block_key`]) go back after the element each followed, as in the picture; in a turned
    /// block TikZ turns them.
    fn block_body(&self, def: &SubCircuit, turn: Turn) -> Vec<String> {
        let inner = CircuitModel {
            elements: def.elements.clone(),
            junctions: def.junctions.clone(),
            // the blocks one inside this may be; never this one again
            subcircuits: self
                .model
                .subcircuits
                .iter()
                .filter(|block| block.name != def.name)
                .cloned()
                .collect(),
        };
        let mut writer = Writer::new(&inner, self.style.clone());
        writer.raw = self.raw;
        let mut body: Vec<String> = Vec::new();
        for pin in &def.pins {
            body.push(format!(
                "\\coordinate (-{}) at {};",
                clean_name(&pin.name),
                coordinate(pin.at)
            ));
        }
        let turns = turn_keys(turn);
        let mut kept: Vec<(&str, String)> = self
            .raw
            .iter()
            .filter_map(|block| match &block.anchor {
                Anchor::In(key) => {
                    let after = key.strip_prefix(def.name.as_str())?.strip_prefix('/')?;
                    let text = block.text.trim_end_matches('\n');
                    Some(if turns.is_empty() {
                        (after, text.to_owned())
                    } else {
                        (
                            after,
                            format!("\\begin{{scope}}[{turns}]\n{text}\n\\end{{scope}}"),
                        )
                    })
                }
                _ => None,
            })
            .collect();
        let mut after = |body: &mut Vec<String>, id: &str| {
            kept.retain(|(key, text)| {
                if *key == id {
                    body.push(text.clone());
                }
                *key != id
            });
        };
        after(&mut body, "");
        for el in &inner.elements {
            if let Element::Node(node) = el {
                body.push(writer.node_line(node));
                after(&mut body, &node.id);
            }
        }
        for el in &inner.elements {
            match el {
                Element::Path(path) => body.push(writer.path_line(path)),
                Element::SubCircuit(sub) => body.push(writer.subcircuit_line(sub)),
                _ => continue,
            }
            after(&mut body, el.id());
        }
        for el in &inner.elements {
            if let Element::Wire(wire) = el
                && wire.points.len() > 1
            {
                body.push(writer.wire_line(wire));
                after(&mut body, &wire.id);
            }
        }
        for junction in &inner.junctions {
            body.push(writer.junction_line(junction));
        }
        after(&mut body, AFTER_JUNCTIONS);
        for a in inner.annotations().filter(|a| !a.points.is_empty()) {
            body.push(annotate::code(a));
            after(&mut body, &a.id);
        }
        // lines that followed something no longer in the block
        body.extend(kept.into_iter().map(|(_, text)| text));
        body
    }

    /// A segment with a current or flow arrow is a short with `i=` or `f=`; a bent one has it on
    /// its first leg.
    // ponytail: the second leg of a bent segment can't carry it; split the segment with a point
    fn segment(&mut self, el: &Wire, i: usize) -> String {
        let (from, to) = (self.at(&el.points[i - 1]), self.at(&el.points[i]));
        let route = el.route(i - 1).to_owned();
        let (current, flow) = (el.current(i - 1), el.flow(i - 1));
        let layout = mark_layout(
            &Marks {
                kind: "short",
                current,
                flow,
                ..Marks::default()
            },
            &self.style,
        );
        let marks: Vec<String> = [self.mark('i', current), self.placed('f', flow, layout.flow)]
            .into_iter()
            .filter(|m| !m.is_empty())
            .collect();
        if marks.is_empty() {
            return format!("{route} {to}");
        }
        let corner = if route == "--" {
            String::new()
        } else {
            let inner = |c: &str| c[1..c.len() - 1].to_owned();
            format!(" ({} {route} {}) --", inner(&from), inner(&to))
        };
        format!("to[short, {}]{corner} {to}", marks.join(", "))
    }

    pub fn wire_line(&mut self, el: &Wire) -> String {
        let arrows = match el.arrows.as_deref() {
            Some("->") => "[-latex]",
            Some("<-") => "[latex-]",
            Some("<->") => "[latex-latex]",
            _ => "",
        };
        let mut parts = vec![self.at(&el.points[0])];
        for i in 1..el.points.len() {
            parts.push(self.segment(el, i));
        }
        format!("\\draw{arrows} {};", parts.join(" "))
    }

    pub fn junction_line(&self, junction: &End) -> String {
        format!("\\node[circ] at {} {{}};", self.at(junction))
    }

    /// The other sets' pictures this drawing uses, Spectrum's own circuitikz shapes its parts and
    /// options use, and the fill patterns its annotations use: declared in the picture, as
    /// `\includestandalone` leaves the drawing's preamble behind. With them, the sets used.
    fn definitions(&self) -> (Vec<String>, Vec<sets::SetTex>) {
        let model = self.model;
        let used: HashSet<&str> = model
            .all_elements()
            .filter_map(|el| match el {
                Element::Node(node) => Some(node.kind.as_str()),
                _ => None,
            })
            .collect();
        // a part that sets a liquid or a level brings the keys and its keyed body
        let keyed: HashSet<&str> = model
            .all_elements()
            .filter_map(|el| match el {
                Element::Node(node) if !node.options.is_empty() => {
                    let tikz = part(&node.kind)?.tikz.as_str();
                    sets::keyed_pic(tikz).map(|_| tikz)
                }
                _ => None,
            })
            .collect();
        let pics: Vec<(sets::SetTex, &str, &str)> = catalogue()
            .iter()
            .filter(|p| used.contains(p.id.as_str()))
            .filter_map(|p| {
                let set = sets::set(p.set.as_deref()?)?;
                Some((set, p.tikz.as_str(), set.pic(&p.tikz)?))
            })
            .collect();
        let mut used_sets: Vec<sets::SetTex> = Vec::new();
        for (set, ..) in &pics {
            if !used_sets.iter().any(|s| s.id == set.id) {
                used_sets.push(*set);
            }
        }
        let shape_keys: Vec<String> = model
            .all_elements()
            .filter_map(|el| {
                let part = el.catalogue();
                if !el.is_part() || part.is_some_and(|p| p.set.is_some()) {
                    return None;
                }
                let tikz = part.map_or("", |p| p.tikz.as_str());
                Some(
                    std::iter::once(tikz)
                        .chain(el.options().iter().map(String::as_str))
                        .collect::<Vec<_>>()
                        .join(", "),
                )
            })
            .collect();
        let mut definitions = sets::shape_definitions(&shape_keys);
        if !keyed.is_empty() {
            definitions.push(sets::fluid_keys().to_owned());
        }
        definitions.extend(pics.iter().map(|(_, key, body)| {
            let body = keyed
                .contains(key)
                .then(|| sets::keyed_pic(key))
                .flatten()
                .unwrap_or(body);
            sets::pic_definition(key, body)
        }));
        definitions.extend(
            annotate::patterns_used(model.annotations())
                .into_iter()
                .map(annotate::pattern_definition),
        );
        // the reusable blocks, after what their parts are drawn with
        for def in &model.subcircuits {
            definitions.extend(self.subcircuit_definition(def));
        }
        (definitions, used_sets)
    }
}

/// One line (or lines) of the picture, with the element that wrote it: a raw block follows its
/// anchor's.
struct Line<'a> {
    after: &'a str,
    text: String,
}

/// How the line that draws a turned block begins, up to the `{` before its parts.
pub fn turned_block(name: &str) -> String {
    format!("\\begin{{scope}}[spectrum/subcircuit/{name}/.pic=")
}

/// A turn as TikZ's keys: `rotate=90, xscale=-1`; empty for none.
fn turn_keys(turn: Turn) -> String {
    let mut keys: Vec<String> = Vec::new();
    let rotate = turn.rotate.rem_euclid(360.);
    if rotate != 0. {
        keys.push(format!("rotate={}", js_number(rotate)));
    }
    if turn.flip_x {
        keys.push("xscale=-1".into());
    }
    if turn.flip_y {
        keys.push("yscale=-1".into());
    }
    keys.join(", ")
}

/// Where hand-written lines after the junction dots are kept.
pub const AFTER_JUNCTIONS: &str = "junctions";

/// Where a hand-written line inside a reusable block's definition is kept: the block's name, then
/// the key it would have in a picture (no id or name has a `/`).
pub fn block_key(block: &str, key: &str) -> String {
    format!("{block}/{key}")
}

/// The key is of a line inside one of the model's blocks.
fn in_block(model: &CircuitModel, key: &str) -> bool {
    let name = key.split_once('/').map(|(name, _)| name);
    name.is_some_and(|name| model.subcircuits.iter().any(|def| def.name == name))
}

fn annotation_line(a: &Annotation) -> Line<'_> {
    Line {
        after: &a.id,
        text: annotate::code(a),
    }
}

/// The circuit as code. `raw`: lines [`super::parse`] kept, put back after the element each
/// followed (`""`: before every element; an element that has gone: at the end).
pub fn circuit_code(model: &CircuitModel, style: CircuitStyle, raw: &[RawBlock]) -> DiagramCode {
    let mut writer = Writer::new(model, style);
    writer.raw = raw;
    let signs = has_signs(model, &writer.style);
    let (picture, ctikz) = style_code(&writer.style, signs);
    let (definitions, used_sets) = writer.definitions();
    let (behind, over): (Vec<&Annotation>, Vec<&Annotation>) = model
        .annotations()
        .filter(|a| !a.points.is_empty())
        .partition(|a| annotate::is_behind(a));
    let mut lines: Vec<Line> = Vec::new();
    // a liquid or solid fill first, behind the parts drawn in it
    lines.extend(behind.into_iter().map(annotation_line));
    // nodes first, so wires and parts can reach their anchors
    for el in &model.elements {
        if let Element::Node(node) = el {
            lines.push(Line {
                after: &node.id,
                text: writer.node_line(node),
            });
        }
    }
    // blocks before the parts and wires that may end on their pins
    for el in &model.elements {
        if let Element::SubCircuit(sub) = el {
            lines.push(Line {
                after: &sub.id,
                text: writer.subcircuit_line(sub),
            });
        }
    }
    for el in &model.elements {
        if let Element::Path(path) = el {
            lines.push(Line {
                after: &path.id,
                text: writer.path_line(path),
            });
        }
    }
    for el in &model.elements {
        if let Element::Wire(wire) = el
            && wire.points.len() > 1
        {
            lines.push(Line {
                after: &wire.id,
                text: writer.wire_line(wire),
            });
        }
    }
    for junction in &model.junctions {
        lines.push(Line {
            after: AFTER_JUNCTIONS,
            text: writer.junction_line(junction),
        });
    }
    // annotations last, over the circuit
    lines.extend(over.into_iter().map(annotation_line));

    let kept = |key: &str| -> Vec<String> {
        raw.iter()
            .filter(|b| b.anchor == Anchor::In(key.to_owned()))
            .map(|b| b.text.trim_end_matches('\n').to_owned())
            .collect()
    };
    let mut body = vec![format!("\\begin{{circuitikz}}[{picture}]"), ctikz];
    body.extend(definitions);
    body.extend(kept(""));
    let last_junction = lines.iter().rposition(|l| l.after == AFTER_JUNCTIONS);
    let mut placed: HashSet<&str> = HashSet::from([""]);
    for (i, line) in lines.iter().enumerate() {
        body.push(line.text.clone());
        if line.after != AFTER_JUNCTIONS || Some(i) == last_junction {
            body.extend(kept(line.after));
            placed.insert(line.after);
        }
    }
    // lines that followed something no longer drawn; a block's own are in its definition
    for block in raw {
        if let Anchor::In(key) = &block.anchor
            && !(placed.contains(key.as_str()) || in_block(model, key))
        {
            body.push(block.text.trim_end_matches('\n').to_owned());
        }
    }
    body.push("\\end{circuitikz}".to_owned());
    let body = body.join("\n");

    let mut packages = vec!["circuitikz".to_owned()];
    let mut libraries: Vec<String> = Vec::new();
    let add = |list: &mut Vec<String>, item: &str| {
        if !list.iter().any(|have| have == item) {
            list.push(item.to_owned());
        }
    };
    for set in &used_sets {
        for package in set.packages() {
            add(&mut packages, package);
        }
        for library in set.libraries() {
            add(&mut libraries, library);
        }
    }
    if writer.siunitx_used || writer.units.used {
        add(&mut packages, "siunitx");
    }
    // a label's own siunitx or \mathbb, typed into it, as well as what the units switch writes
    for package in maths_packages(&[&body]) {
        add(&mut packages, &package);
    }
    if annotate::uses_arrows(model.annotations()) {
        add(&mut libraries, "arrows.meta");
    }
    if !annotate::patterns_used(model.annotations()).is_empty() {
        add(&mut libraries, "patterns");
    }
    DiagramCode {
        body,
        packages,
        libraries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, Value};

    /// 2.8's cases, but for its bare `Ω`, which stopped pdfLaTeX (B-314).
    pub(crate) fn fixture() -> Value {
        let mut fixture: Value =
            serde_json::from_str(include_str!("../../../tests/fixtures/circuits.json"))
                .unwrap_or(Value::Null);
        for case in fixture["cases"].as_array_mut().into_iter().flatten() {
            if let Some(body) = case["code"]["body"].as_str() {
                case["code"]["body"] = body.replace('Ω', "\\ensuremath{\\Omega}").into();
            }
        }
        fixture
    }

    #[test]
    fn every_case_is_written_as_2_8_wrote_it() {
        let fixture = fixture();
        let cases = fixture["cases"].as_array().cloned().unwrap_or_default();
        assert_eq!(cases.len(), 1188);
        for case in &cases {
            let name = case["name"].as_str().unwrap_or_default();
            let model =
                CircuitModel::read(&case["model"]).unwrap_or_else(|e| panic!("{name}: {e}"));
            let style = CircuitStyle::read(case["style"].as_object().unwrap_or(&Map::new()));
            let code = circuit_code(&model, style, &[]);
            assert_eq!(
                code.body,
                case["code"]["body"].as_str().unwrap_or_default(),
                "{name}"
            );
            let list = |key: &str| -> Vec<String> {
                case["code"][key]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            };
            assert_eq!(code.packages, list("packages"), "{name}");
            assert_eq!(code.libraries, list("libraries"), "{name}");
        }
    }

    #[test]
    fn raw_lines_go_back_where_they_were() {
        let model = CircuitModel::read(&serde_json::json!({
            "elements": [
                { "id": "e1", "kind": "path", "type": "resistor", "a": { "x": 0, "y": 0 }, "b": { "x": 8, "y": 0 } },
                { "id": "e2", "kind": "wire", "points": [{ "x": 8, "y": 0 }, { "x": 8, "y": 4 }], "routes": ["--"] }
            ]
        }))
        .unwrap_or_default();
        let block = |key: &str, text: &str| RawBlock {
            anchor: Anchor::In(key.into()),
            text: text.into(),
        };
        let raw = [
            block("", "% first\n"),
            block("e1", "\\fill (0,0) circle (1pt);\n"),
            block("gone", "% last\n"),
        ];
        let style = CircuitStyle::read(&Map::new());
        let body = circuit_code(&model, style, &raw).body;
        let lines: Vec<&str> = body.lines().collect();
        assert_eq!(
            lines[2..],
            [
                "% first",
                "\\draw (0,0) to[R] (2,0);",
                "\\fill (0,0) circle (1pt);",
                "\\draw (2,0) -- (2,1);",
                "% last",
                "\\end{circuitikz}"
            ]
        );
    }
}
