//! A circuit's code read back onto the canvas (N21): every line [`super::code`] writes comes back
//! as the element that wrote it, checked by writing it again; a line it wouldn't write that way
//! is kept verbatim after the element it followed. Texts come back as they were typed where the
//! code can say (`$R_1$` is `R_1`, `\qty{10}{\kilo\ohm}` is `10 kΩ`).

mod lines;

use super::code::{AFTER_JUNCTIONS, Writer, block_key, has_signs, maths, style_code};
use super::labels::pin_texts;
use super::model::{
    CircuitModel, Element, End, Mark, NodePart, PathPart, SubCircuit, SubCircuitPin, Wire,
};
use super::style::{CircuitStyle, DEFAULT_LENGTH};
use crate::draw::annotate::{self, anchor_for};
use crate::draw::{P, sets};
use crate::i18n::t;
use crate::studio::{Anchor, ParseError, Parsed, RawBlock};
use crate::studios::kit::{label_text, with_signs};
use crate::units::units_as_text;
use lines::{Coord, PathLine, WireLine};
use serde_json::{Map, Value};
use spectrum_ui::i18n::diagram::circuits::Key as K;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// Every line a picture's definitions can have: Spectrum's own shapes, the sets' pics and the
/// fill patterns. The writer puts back the ones a drawing uses, so they are never kept as raw.
static DEFINITIONS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let mut all: Vec<String> = Vec::new();
    let shapes: Vec<&str> = sets::data("shapes")
        .as_object()
        .map(|shapes| shapes.keys().map(String::as_str).collect())
        .unwrap_or_default();
    all.extend(sets::shape_definitions(&shapes));
    all.push(sets::fluid_keys().to_owned());
    for set in sets::sets() {
        for (key, body) in set.pics() {
            all.push(sets::pic_definition(key, body));
            if let Some(keyed) = sets::keyed_pic(key) {
                all.push(sets::pic_definition(key, keyed));
            }
        }
    }
    all.extend(
        annotate::patterns()
            .into_iter()
            .map(|(name, _)| annotate::pattern_definition(name)),
    );
    all.iter()
        .flat_map(|text| text.lines())
        .map(str::to_owned)
        .collect()
});

/// The style a picture's options and its `\ctikzset` say, over what the drawing has now for what
/// the code doesn't show (the units switch).
fn style_of(options: &str, ctikz: Option<&str>, current: &CircuitStyle) -> CircuitStyle {
    let mut raw = current.to_map();
    let mut set = |key: &str, value: &str| {
        raw.insert(key.to_owned(), value.into());
    };
    for (i, key) in options.split(", ").enumerate() {
        if i == 0 {
            set("preset", key);
        } else if let Some(kind) = key.strip_suffix(" inductors") {
            set("inductors", kind);
        } else if let Some(kind) = key.strip_suffix(" resistors") {
            set("resistors", kind);
        } else if let Some(kind) = key.strip_suffix(" voltages") {
            set("voltages", kind);
        } else if let Some(dir) = key.strip_prefix("voltage dir=") {
            set("voltageDir", dir);
        } else if let Some(kind) = key.strip_suffix(" ports") {
            set("logic", kind);
        }
    }
    if !options.contains(" ports") {
        raw.remove("logic");
    }
    raw.remove("notSymbol");
    for key in ctikz.unwrap_or_default().split(", ") {
        if let Some(symbol) = key.strip_prefix("tripoles/european not symbol=") {
            raw.insert("notSymbol".into(), symbol.into());
        } else if let Some(align) = key.strip_prefix("label/align=") {
            raw.insert("labels".into(), align.into());
        } else if let Some(diode) = key.strip_prefix("diode=") {
            raw.insert("diodes".into(), diode.into());
        } else if let Some(cm) = key
            .strip_prefix("bipoles/length=")
            .and_then(|l| l.strip_suffix("cm"))
            .and_then(|l| l.parse::<f64>().ok())
        {
            raw.insert("length".into(), cm.into());
        }
    }
    CircuitStyle::read(&raw)
}

/// A text as it was typed, from what the code has for it: one of these writes it back the same.
fn typed(writer: &mut Writer, written: &str) -> Option<String> {
    let inner = written
        .strip_prefix('$')
        .and_then(|t| t.strip_suffix('$'))
        .filter(|t| !t.contains('$'));
    let si = written
        .strip_prefix("\\SI{")
        .and_then(|t| t.strip_suffix('}'))
        .and_then(|t| t.split_once("}{"))
        .map(|(number, unit)| format!("{number}<{unit}>"));
    [
        inner.map(label_text),
        Some(label_text(written)),
        Some(units_as_text(written)),
        si,
        Some(written.to_owned()),
    ]
    .into_iter()
    .flatten()
    .find(|text| writer.value(text) == written)
}

fn typed_mark(writer: &mut Writer, mark: &mut Option<Mark>) -> Option<()> {
    if let Some(mark) = mark {
        mark.text = typed(writer, &mark.text)?;
    }
    Some(())
}

/// A label as typed: maths unless it brings its own `$…$`.
fn typed_label(written: &str) -> Option<String> {
    let inner = written
        .strip_prefix('$')
        .and_then(|t| t.strip_suffix('$'))
        .filter(|t| !t.contains('$'));
    let text = label_text(inner.unwrap_or(written));
    (maths(&text) == written).then_some(text)
}

/// The ways a current or flow may have been set to be written as it is: as written; with no side
/// of its own (moved clear of the voltage); with nothing of its own; on the other side.
fn mark_variants(mark: Option<&Mark>) -> Vec<Option<Mark>> {
    let Some(mark) = mark else { return vec![None] };
    let with = |side: Option<&str>, dir: Option<&str>| {
        Some(Mark {
            text: mark.text.clone(),
            side: side.map(str::to_owned),
            dir: dir.map(str::to_owned),
        })
    };
    let (side, dir) = (mark.side.as_deref(), mark.dir.as_deref());
    let other = match side {
        Some("^") => Some("_"),
        Some("_") => Some("^"),
        _ => None,
    };
    let mut all = vec![with(side, dir), with(None, dir), with(None, None)];
    if other.is_some() {
        all.push(with(other, dir));
    }
    all.dedup();
    all
}

/// What a pass read, each with the line it is on.
type Lines<T> = Vec<(usize, T)>;

/// One element read from the code, and the lines it took.
struct Read {
    element: Element,
    first: usize,
    count: usize,
    /// For an element kept as the drawing has it: the same with its ends as the code's own
    /// coordinates say, should what it held have moved from under it.
    alt: Option<Element>,
    /// A block whose lines are the ones the drawing has for it now.
    as_drawn: bool,
}

struct Reader<'a> {
    /// The lines as they were typed, for those kept as they are.
    typed: Vec<&'a str>,
    /// The same without their indent, which the canvas doesn't write: what is read.
    lines: Vec<&'a str>,
    /// What the drawing writes now, by its text: an unchanged line keeps its element's id and
    /// what the code doesn't say of it.
    known: HashMap<String, Vec<&'a Element>>,
    /// The reusable blocks the picture defines, for the instances it places.
    definitions: Vec<SubCircuit>,
    /// The lines kept inside those blocks.
    in_blocks: Vec<RawBlock>,
    style: CircuitStyle,
    model: CircuitModel,
    read: Vec<Read>,
    /// The lines kept as they are.
    raw: Vec<usize>,
    /// A part's name in the code → its id.
    names: HashMap<String, String>,
    junctions: Vec<(usize, Coord)>,
}

impl<'a> Reader<'a> {
    fn fresh_id(&self) -> String {
        let taken: HashSet<&str> = self
            .read
            .iter()
            .map(|r| r.element.id())
            .chain(self.known.values().flatten().map(|el| el.id()))
            .collect();
        (1..=u32::MAX)
            .map(|n| format!("e{n}"))
            .find(|id| !taken.contains(id.as_str()))
            .unwrap_or_default()
    }

    /// The element the drawing has now that writes exactly these lines, taken once.
    fn known(&mut self, text: &str) -> Option<&'a Element> {
        let list = self.known.get_mut(text)?;
        (!list.is_empty()).then(|| list.remove(0))
    }

    fn end(&self, coord: &Coord) -> Option<End> {
        let inside = match coord {
            Coord::At(p) => return Some(End::Point(*p)),
            Coord::Anchor(inside) => inside,
        };
        // a part's anchor is name.pin; a pic's pin is a coordinate named name-pin
        if let Some((name, pin)) = inside.split_once('.')
            && let Some(id) = self.names.get(name)
        {
            return Some(End::pin(id, pin));
        }
        self.names
            .iter()
            .filter(|(name, _)| {
                inside
                    .strip_prefix(name.as_str())
                    .is_some_and(|r| r.starts_with('-'))
            })
            .max_by_key(|(name, _)| name.len())
            .map(|(name, id)| End::pin(id, &inside[name.len() + 1..]))
    }

    /// The id an element read from the code takes: the one it had when its line is unchanged,
    /// the one its name in the code is (`e3`), else the next free one.
    fn id_for(&self, was: Option<&Element>, name: Option<&str>) -> String {
        let free = |id: &str| !self.read.iter().any(|r| r.element.id() == id);
        if let Some(was) = was.filter(|el| free(el.id())) {
            return was.id().to_owned();
        }
        let numbered = |id: &&str| {
            id.strip_prefix('e')
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        };
        match name.filter(numbered).filter(|id| free(id)) {
            Some(id) => id.to_owned(),
            None => self.fresh_id(),
        }
    }

    /// A placed part and the letters or numbers beside its pins.
    fn node(&mut self, i: usize) -> Option<usize> {
        let line = self.lines[i];
        let mut count = 1;
        let mut labels: Vec<(&str, &str, &str)> = Vec::new();
        let named = lines::node(line, None)?.name;
        while let Some((anchor, at, text)) =
            self.lines.get(i + count).and_then(|l| lines::pin_text(l))
        {
            let pin = named
                .as_deref()
                .and_then(|name| at.strip_prefix(name)?.strip_prefix('.'));
            let Some(pin) = pin else { break };
            labels.push((anchor, pin, text));
            count += 1;
        }
        let text = self.lines[i..i + count].join("\n");
        let was = self.known(&text);
        let hint = was.and_then(Element::part_kind);
        let mut node = lines::node(line, hint)?;
        let code_name = node.name.take();
        let id = self.id_for(was, code_name.as_deref());
        if let Some(Element::Node(was)) = was {
            node = was.clone();
        } else {
            node.name = code_name.clone().filter(|name| !self.only_an_id(name, &id));
            if !labels.is_empty() {
                node = pins_labelled(&node, &labels)?;
            }
        }
        node.id.clone_from(&id);
        if let Some(name) = code_name {
            self.names.insert(name, id);
        }
        self.read.push(Read {
            element: Element::Node(node),
            first: i,
            count,
            alt: None,
            as_drawn: false,
        });
        Some(count)
    }

    /// A reusable block placed on the canvas: `\pic (S1) at (1,1) {spectrum/subcircuit/sub1};`,
    /// a turned one with its parts before it.
    fn subcircuit(&mut self, i: usize) -> Option<usize> {
        let count = lines::turned_block(&self.lines[i..]).unwrap_or(1);
        // the pic is the last line but the `\end{scope}`
        let line = self.lines[i + count.saturating_sub(2)];
        let mut part = lines::subcircuit(line)?;
        if !self.definitions.iter().any(|def| def.name == part.kind) {
            return None;
        }
        let was = self.known(&self.lines[i..i + count].join("\n"));
        let code_name = part.name.take();
        let id = self.id_for(was, code_name.as_deref());
        let as_drawn = matches!(was, Some(Element::SubCircuit(_)));
        if let Some(Element::SubCircuit(was)) = was {
            part = was.clone();
        } else {
            part.name = code_name.clone().filter(|name| !self.only_an_id(name, &id));
        }
        part.id.clone_from(&id);
        if let Some(name) = code_name {
            self.names.insert(name, id);
        }
        self.read.push(Read {
            element: Element::SubCircuit(part),
            first: i,
            count,
            alt: None,
            as_drawn,
        });
        Some(count)
    }

    fn annotation(&mut self, i: usize) -> Option<usize> {
        let (mut annotation, count) = annotate::parse(&self.lines[i..])?;
        let text = self.lines[i..i + count].join("\n");
        let was = self.known(&text);
        if let Some(Element::Annotation(was)) = was {
            annotation = was.clone();
        }
        annotation.id = self.id_for(was, None);
        self.read.push(Read {
            element: Element::Annotation(annotation),
            first: i,
            count,
            alt: None,
            as_drawn: false,
        });
        Some(count)
    }

    /// The first pass: every line as the element it reads as, ends still as written.
    fn read_lines(&mut self) -> (Lines<PathLine>, Lines<WireLine>) {
        let (mut paths, mut wires) = (Vec::new(), Vec::new());
        let (mut i, mut over) = (0, false);
        while i < self.lines.len() {
            let line = self.lines[i];
            let was_annotation = self
                .known
                .get(line)
                .and_then(|list| list.first())
                .is_some_and(|el| matches!(el, Element::Annotation(_)));
            let took = if line.trim().is_empty() || DEFINITIONS.contains(self.typed[i]) {
                Some(1)
            } else if let Some(at) = lines::junction(line) {
                self.junctions.push((i, at));
                over = true;
                Some(1)
            } else if was_annotation {
                self.annotation(i)
            } else if let Some(count) = lines::turned_block(&self.lines[i..]) {
                // whole or not at all: its parts are drawn in a frame of their own
                self.subcircuit(i).or_else(|| {
                    self.raw.extend(i..i + count);
                    Some(count)
                })
            } else if line.starts_with("\\node") || line.starts_with("\\pic") {
                self.subcircuit(i)
                    .or_else(|| self.node(i))
                    .or_else(|| self.annotation(i))
            } else if let Some(read) = lines::path(line, self.hint(line)) {
                paths.push((i, read));
                Some(1)
            } else if over && let Some(count) = self.annotation(i) {
                Some(count)
            } else if let Some(read) = lines::wire(line) {
                wires.push((i, read));
                Some(1)
            } else {
                self.annotation(i)
            };
            // the code has its wires before its junction dots and the annotations over the
            // circuit: a plain line after either is an annotation's
            over = over
                || self.read.last().is_some_and(
                    |r| matches!(&r.element, Element::Annotation(a) if r.first == i && !annotate::is_behind(a)),
                );
            if took.is_none() {
                self.raw.push(i);
            }
            i += took.unwrap_or(1);
        }
        (paths, wires)
    }

    /// The part a line was, when the drawing has one that writes it.
    fn hint(&self, line: &str) -> Option<&'a str> {
        self.known.get(line)?.first()?.part_kind()
    }

    /// A name in the code that is only the part's id, written for what holds on to the part.
    fn only_an_id(&self, name: &str, id: &str) -> bool {
        name == id
            && self
                .lines
                .iter()
                .any(|l| l.contains(&format!("({name}.")) || l.contains(&format!("({name}-")))
    }

    /// Every end is a point, or on a part that was read.
    fn all_held(&self, ends: &[&End]) -> bool {
        ends.iter().all(|end| {
            end.part()
                .is_none_or(|part| self.read.iter().any(|r| r.element.id() == part))
        })
    }

    /// The second pass: parts between two points and wires, now that every name is known. One
    /// whose line is unchanged keeps the ends the drawing has for it.
    fn join(&mut self, paths: Lines<PathLine>, wires: Lines<WireLine>) {
        // every part first, so one may end on another's anchor whichever comes first
        let mut ends: Vec<(String, Coord, Coord, bool)> = Vec::new();
        for (i, read) in paths {
            let was = self.known(self.lines[i]);
            let code_name = read.part.name.clone();
            let id = self.id_for(was, code_name.as_deref());
            let (mut path, kept) = if let Some(Element::Path(was)) = was {
                (was.clone(), true)
            } else {
                let mut path = read.part;
                path.name = code_name.clone().filter(|name| !self.only_an_id(name, &id));
                let length = self.style.length.unwrap_or(DEFAULT_LENGTH);
                // sizes go in steps of 5 %
                path.size = read.length_cm.map(|cm| (cm / length * 20.).round() / 20.);
                (path, false)
            };
            path.id.clone_from(&id);
            if let Some(name) = code_name {
                self.names.insert(name, id.clone());
            }
            ends.push((id, read.a, read.b, kept));
            self.read.push(Read {
                element: Element::Path(path),
                first: i,
                count: 1,
                alt: None,
                as_drawn: false,
            });
        }
        for (id, a, b, kept) in ends {
            let (a, b) = (self.end(&a), self.end(&b));
            let Some(at) = self.read.iter().position(|r| r.element.id() == id) else {
                continue;
            };
            let (Element::Path(path), Some(a), Some(b)) = (self.read[at].element.clone(), a, b)
            else {
                let gone = self.read.remove(at);
                self.names.retain(|_, named| *named != id);
                self.raw.push(gone.first);
                continue;
            };
            let read_ends = PathPart {
                a,
                b,
                ..path.clone()
            };
            if kept && self.all_held(&[&path.a, &path.b]) {
                self.read[at].alt = Some(Element::Path(read_ends));
            } else {
                self.read[at].element = Element::Path(read_ends);
            }
        }
        for (i, read) in wires {
            let line = self.lines[i];
            let was = self.known(line);
            let points: Option<Vec<End>> = read.points.iter().map(|c| self.end(c)).collect();
            let Some(points) = points else {
                self.raw.push(i);
                continue;
            };
            let id = self.id_for(was, None);
            let (element, alt) = match was {
                Some(Element::Wire(was)) => {
                    let read_ends = Wire {
                        id: id.clone(),
                        points,
                        ..was.clone()
                    };
                    if self.all_held(&was.points.iter().collect::<Vec<_>>()) {
                        let kept = Wire { id, ..was.clone() };
                        (kept, Some(Element::Wire(read_ends)))
                    } else {
                        (read_ends, None)
                    }
                }
                _ => (
                    Wire {
                        id,
                        points,
                        ..read.wire
                    },
                    None,
                ),
            };
            self.read.push(Read {
                element: Element::Wire(element),
                first: i,
                count: 1,
                alt,
                as_drawn: false,
            });
        }
    }

    /// A wire's end on a part's end takes hold of it again, as it did before it was written.
    fn hold(&mut self) {
        let ends: Vec<(String, &'static str, P)> = self
            .read
            .iter()
            .filter_map(|r| match &r.element {
                Element::Path(path) => Some(path),
                _ => None,
            })
            .flat_map(|path| {
                [("a", &path.a), ("b", &path.b)]
                    .into_iter()
                    .filter_map(|(pin, end)| Some((path.id.clone(), pin, end.point()?)))
            })
            .collect();
        for read in self.read.iter_mut().filter(|read| read.alt.is_none()) {
            let Element::Wire(wire) = &mut read.element else {
                continue;
            };
            let last = wire.points.len().saturating_sub(1);
            for i in [0, last] {
                if let Some(at) = wire.points[i].point()
                    && let Some((id, pin, _)) = ends
                        .iter()
                        .find(|(_, _, p)| (p.x - at.x).abs() < 1e-3 && (p.y - at.y).abs() < 1e-3)
                {
                    wire.points[i] = End::pin(id, pin);
                }
            }
        }
    }

    fn build(&mut self) {
        self.read.sort_by_key(|r| r.first);
        self.model.subcircuits.clone_from(&self.definitions);
        self.model.elements = self.read.iter().map(|r| r.element.clone()).collect();
        let junctions: Vec<(usize, Option<End>)> = self
            .junctions
            .iter()
            .map(|(i, at)| (*i, self.end(at)))
            .collect();
        self.model.junctions.clear();
        for (i, end) in junctions {
            match end {
                Some(end) => self.model.junctions.push(end),
                None => self.raw.push(i),
            }
        }
    }

    /// Writes every element again: one whose line doesn't come back as it was read is tried the
    /// other ways it may have been set, and then kept as the line it was. Until all agree.
    fn check(&mut self) {
        for _ in 0..=self.read.len() * 2 {
            self.build();
            let model = self.model.clone();
            let mut writer = Writer::new(&model, self.style.clone());
            writer.raw = &self.in_blocks;
            let mut failed: Option<usize> = None;
            for (at, read) in self.read.iter_mut().enumerate() {
                let source = self.lines[read.first..read.first + read.count].join("\n");
                let agrees = match &mut read.element {
                    Element::Node(node) => writer.node_line(node) == source,
                    Element::Path(path) => path_agrees(&mut writer, path, &source),
                    Element::Wire(wire) => wire_agrees(&mut writer, wire, &source),
                    // a turned block's parts are its definition's, so when that was changed they
                    // are written again; 3.1.0 wrote the pic alone
                    Element::SubCircuit(sub) => {
                        writer.subcircuit_line(sub) == source
                            || ((read.count == 1 || read.as_drawn)
                                && source.lines().rev().nth(read.count.min(2) - 1)
                                    == Some(writer.subcircuit_pic(sub).as_str()))
                    }
                    Element::Annotation(a) => annotate::code(a) == source,
                };
                if !agrees {
                    failed = Some(at);
                    break;
                }
            }
            // what it held has moved from under it: its ends are where its own line says
            if let Some(at) = failed
                && let Some(alt) = self.read[at].alt.take()
            {
                self.read[at].element = alt;
                continue;
            }
            let Some(at) = failed else {
                // with the ways that agreed
                self.build();
                return;
            };
            // what it named can no longer be reached, so what held it is checked again
            let gone = self.read.remove(at);
            self.names.retain(|_, id| id != gone.element.id());
            for i in gone.first..gone.first + gone.count {
                self.raw.push(i);
            }
            let id = gone.element.id().to_owned();
            self.read.retain_mut(|read| {
                let ends: Vec<&End> = match &read.element {
                    Element::Path(path) => vec![&path.a, &path.b],
                    Element::Wire(wire) => wire.points.iter().collect(),
                    _ => Vec::new(),
                };
                let holds = ends.iter().any(|end| end.part() == Some(id.as_str()));
                if holds {
                    for i in read.first..read.first + read.count {
                        self.raw.push(i);
                    }
                }
                !holds
            });
            let raw = &mut self.raw;
            self.junctions.retain(|(i, at)| {
                let holds = matches!(at, Coord::Anchor(inside) if !self.names.keys().any(|n| inside.starts_with(n.as_str())));
                if holds {
                    raw.push(*i);
                }
                !holds
            });
        }
    }

    /// The kept lines as blocks, each after the element whose lines come before it.
    fn raw_blocks(&mut self) -> Vec<RawBlock> {
        self.raw.sort_unstable();
        self.raw.dedup();
        let mut blocks: Vec<RawBlock> = Vec::new();
        for i in &self.raw {
            let line = self.typed[*i];
            let element = self
                .read
                .iter()
                .filter(|r| r.first < *i)
                .max_by_key(|r| r.first);
            let junction = self
                .junctions
                .iter()
                .map(|(j, _)| *j)
                .filter(|j| j < i)
                .max();
            let key = match (element, junction) {
                (Some(read), Some(j)) if j < read.first => read.element.id().to_owned(),
                (_, Some(_)) => AFTER_JUNCTIONS.to_owned(),
                (Some(read), None) => read.element.id().to_owned(),
                (None, None) => String::new(),
            };
            let anchor = Anchor::In(key);
            match blocks.last_mut().filter(|b| b.anchor == anchor) {
                Some(block) => {
                    block.text.push_str(line);
                    block.text.push('\n');
                }
                None => blocks.push(RawBlock {
                    anchor,
                    text: format!("{line}\n"),
                }),
            }
        }
        blocks
    }
}

/// The part with its pins labelled the way these lines say: its letters, its numbers in their
/// place, or both.
fn pins_labelled(node: &NodePart, labels: &[(&str, &str, &str)]) -> Option<NodePart> {
    let mut labelled = node.clone();
    labelled.pin_labels = true;
    let numbers = |split: bool| -> Map<String, Value> {
        labels
            .iter()
            .filter_map(|(_, pin, text)| {
                let number = if split {
                    text.split_once("\\,")?.1
                } else {
                    text
                };
                Some(((*pin).to_owned(), Value::from(number)))
            })
            .collect()
    };
    let ways = [
        (None, Map::new()),
        (Some("both"), numbers(true)),
        (Some("numbers"), numbers(false)),
    ];
    for (show, numbers) in ways {
        labelled.pin_show = show.map(str::to_owned);
        labelled.pin_numbers = numbers;
        let written = pin_texts(&labelled);
        if written.len() == labels.len()
            && written
                .iter()
                .zip(labels)
                .all(|(spot, (anchor, pin, text))| {
                    spot.pin == *pin && spot.letter == *text && anchor_for(spot.dir) == *anchor
                })
        {
            return Some(labelled);
        }
    }
    None
}

/// Whether the part writes this line, trying the ways its label, current and flow may have been
/// set; the one that does is kept. Its texts are first put back as they were typed.
fn path_agrees(writer: &mut Writer, path: &mut PathPart, source: &str) -> bool {
    let mut typed_path = path.clone();
    let texts = (|| {
        if let Some(label) = &mut typed_path.label {
            label.text = typed_label(&label.text)?;
        }
        if let Some(value) = &typed_path.value {
            typed_path.value = Some(typed(writer, value)?);
        }
        typed_mark(writer, &mut typed_path.voltage)?;
        typed_mark(writer, &mut typed_path.current)?;
        typed_mark(writer, &mut typed_path.flow)
    })();
    if texts.is_none() {
        return writer.path_line(path) == source;
    }
    let label_sides: Vec<Option<String>> = match &typed_path.label {
        Some(label) if label.side.is_some() => vec![label.side.clone(), None],
        Some(_) => vec![None, Some("_".to_owned())],
        None => vec![None],
    };
    for side in &label_sides {
        for current in mark_variants(typed_path.current.as_ref()) {
            for flow in mark_variants(typed_path.flow.as_ref()) {
                let mut tried = typed_path.clone();
                if let Some(label) = &mut tried.label {
                    label.side.clone_from(side);
                }
                (tried.current, tried.flow) = (current.clone(), flow);
                if writer.path_line(&tried) == source {
                    *path = tried;
                    return true;
                }
            }
        }
    }
    // texts typed with their own $…$ come back as they are
    writer.path_line(path) == source
}

/// Whether the wire writes this line, its marks' texts put back as they were typed, and a flow
/// that keeps clear of a current tried the ways it may have been set.
fn wire_agrees(writer: &mut Writer, wire: &mut Wire, source: &str) -> bool {
    let mut typed_wire = wire.clone();
    for marks in [&mut typed_wire.currents, &mut typed_wire.flows] {
        for mark in marks.iter_mut().flatten() {
            if typed_mark(writer, mark).is_none() {
                return writer.wire_line(wire) == source;
            }
        }
    }
    if writer.wire_line(&typed_wire) == source {
        *wire = typed_wire;
        return true;
    }
    let segments = typed_wire.flows.as_ref().map_or(0, Vec::len);
    for i in 0..segments {
        let flow = typed_wire.flows.as_ref().and_then(|f| f[i].clone());
        for variant in mark_variants(flow.as_ref()) {
            let mut tried = typed_wire.clone();
            if let Some(flows) = &mut tried.flows {
                flows[i] = variant;
            }
            if writer.wire_line(&tried) == source {
                *wire = tried;
                return true;
            }
        }
    }
    writer.wire_line(wire) == source
}

/// The name of a reusable block's definition line, `\tikzset{spectrum/subcircuit/sub1/.pic={`.
fn definition_name(line: &str) -> Option<&str> {
    line.strip_prefix("\\tikzset{spectrum/subcircuit/")?
        .strip_suffix("/.pic={")
}

/// The reusable blocks the picture defines, read first so its instances can be read, and the
/// body with their lines blanked: they are written again from what is read here, with the lines
/// of each that aren't the canvas's kept under the block's name. `typed`: the same lines as typed.
fn read_blocks<'a>(
    typed: &[&'a str],
    lines: &'a [String],
    style: &CircuitStyle,
) -> (Vec<SubCircuit>, Vec<&'a str>, Vec<RawBlock>) {
    let mut body: Vec<&str> = lines.iter().map(|line| line.trim()).collect();
    let mut definitions: Vec<SubCircuit> = Vec::new();
    let mut raw: Vec<RawBlock> = Vec::new();
    let mut i = 0;
    while i < body.len() {
        let Some(name) = definition_name(body[i]).map(str::to_owned) else {
            i += 1;
            continue;
        };
        let Some(end) = (i + 1..body.len()).find(|&j| body[j] == "}}") else {
            // not closed: keep it as code the canvas doesn't draw
            i += 1;
            continue;
        };
        let mut inner: Vec<&str> = body[i + 1..end].to_vec();
        // the label the canvas gave it, then its pins, are not elements
        let label = inner
            .first()
            .and_then(|line| line.strip_prefix("% "))
            .map(str::to_owned);
        if label.is_some() {
            inner[0] = "";
        }
        let mut pins: Vec<SubCircuitPin> = Vec::new();
        for line in &mut inner {
            if let Some((pin, at)) = lines::pin_coordinate(line) {
                pins.push(SubCircuitPin {
                    name: pin.to_owned(),
                    at,
                });
                *line = "";
            }
        }
        let mut reader = Reader {
            typed: typed[i + 1..end].to_vec(),
            lines: inner,
            known: HashMap::new(),
            definitions: definitions.clone(),
            in_blocks: raw.clone(),
            style: style.clone(),
            model: CircuitModel::default(),
            read: Vec::new(),
            raw: Vec::new(),
            names: HashMap::new(),
            junctions: Vec::new(),
        };
        let (paths, wires) = reader.read_lines();
        reader.join(paths, wires);
        reader.hold();
        reader.check();
        for mut block in reader.raw_blocks() {
            if let Anchor::In(key) = &block.anchor {
                block.anchor = Anchor::In(block_key(&name, key));
            }
            raw.push(block);
        }
        let model = reader.model;
        definitions.push(SubCircuit {
            name,
            label,
            pins,
            elements: model.elements,
            junctions: model.junctions,
            other: Map::new(),
        });
        for line in &mut body[i..=end] {
            *line = "";
        }
        i = end + 1;
    }
    (definitions, body, raw)
}

/// The picture looks like one this studio writes.
pub fn looks_like_a_circuit(picture: &str) -> bool {
    picture
        .lines()
        .find(|line| !line.trim().is_empty())
        .is_some_and(|line| line.starts_with("\\begin{circuitikz}"))
}

/// The picture as a circuit. `current`: the drawing shown now, whose elements keep their ids (and
/// what the code doesn't say of them) where their lines are unchanged.
pub fn parse(
    picture: &str,
    current: Option<(&CircuitModel, &CircuitStyle)>,
) -> Result<Parsed, ParseError> {
    let all: Vec<&str> = picture.lines().collect();
    let begin = all.iter().position(|line| !line.trim().is_empty());
    let end = all.iter().rposition(|line| !line.trim().is_empty());
    let (Some(begin), Some(end)) = (begin, end) else {
        return Err(ParseError::new(t(K::NoPicture)));
    };
    let options = all[begin]
        .strip_prefix("\\begin{circuitikz}")
        .ok_or_else(|| ParseError::new(t(K::MustBegin)).at(begin + 1))?;
    if all[end] != "\\end{circuitikz}" || end == begin {
        return Err(ParseError::new(t(K::MustEnd)).at(end + 1));
    }
    let options = options
        .strip_prefix('[')
        .and_then(|o| o.strip_suffix(']'))
        .unwrap_or(options);
    let ctikz = all[begin + 1..end]
        .first()
        .and_then(|line| line.trim().strip_prefix("\\ctikzset{")?.strip_suffix('}'));
    let was = current.map_or_else(
        || CircuitStyle::read(&Map::new()),
        |(_, style)| style.clone(),
    );
    let style = style_of(options, ctikz, &was);
    let first = begin + 1 + usize::from(ctikz.is_some());

    // a block's definition is read before the instances that place it, and left out of the body
    // a sign typed as a character, as 2.8 wrote it, reads as the command the writer has for it
    let signed: Vec<String> = all[first..end]
        .iter()
        .map(|line| {
            if line.trim_start().starts_with('%') {
                (*line).to_owned()
            } else {
                with_signs(line)
            }
        })
        .collect();
    let (definitions, body, in_blocks) = read_blocks(&all[first..end], &signed, &style);
    let mut known: HashMap<String, Vec<&Element>> = HashMap::new();
    if let Some((model, style)) = current {
        let mut writer = Writer::new(model, style.clone());
        writer.raw = &in_blocks;
        for el in &model.elements {
            let text = match el {
                Element::Node(node) => writer.node_line(node),
                Element::Path(path) => writer.path_line(path),
                Element::Wire(wire) if wire.points.len() > 1 => writer.wire_line(wire),
                Element::Wire(_) => continue,
                Element::SubCircuit(sub) => writer.subcircuit_line(sub),
                Element::Annotation(a) => annotate::code(a),
            };
            known.entry(text).or_default().push(el);
        }
    }
    let mut reader = Reader {
        typed: all[first..end].to_vec(),
        lines: body,
        known,
        definitions,
        in_blocks,
        style: style.clone(),
        model: CircuitModel::default(),
        read: Vec::new(),
        raw: Vec::new(),
        names: HashMap::new(),
        junctions: Vec::new(),
    };
    let (paths, wires) = reader.read_lines();
    reader.join(paths, wires);
    reader.hold();
    reader.check();

    // the options have to be the ones the style writes, or the picture isn't the canvas's
    let signs = has_signs(&reader.model, &style);
    let (picture_keys, ctikz_keys) = style_code(&style, signs);
    let written = format!("\\begin{{circuitikz}}[{picture_keys}]");
    if all[begin] != written {
        return Err(ParseError::new(t(K::OptionsNotCanvas)).at(begin + 1));
    }
    let ctikz_line = all.get(begin + 1).map_or("", |line| line.trim());
    let (with, without) = (style_code(&style, true).1, style_code(&style, false).1);
    if ctikz_line != ctikz_keys && ctikz_line != with && ctikz_line != without {
        return Err(ParseError::new(t(K::CtikzsetNotCanvas)).at(begin + 2));
    }
    let mut raw = std::mem::take(&mut reader.in_blocks);
    raw.extend(reader.raw_blocks());
    let model = reader.model;
    Ok(Parsed {
        model: model.to_value(),
        style: (style != was || current.is_none()).then(|| style.to_map()),
        raw,
    })
}

#[cfg(test)]
mod tests;
