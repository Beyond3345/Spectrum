//! A Zap picture read back onto the canvas: the components the writer emits (two-terminal parts,
//! transistors, gates, ground and supplies, text, wires and dots), with anything it doesn't know
//! kept verbatim as a raw block after the element it followed.

use super::super::model::{CircuitModel, Element, End, Mark, NodePart, PathPart, Wire};
use super::{AFTER, BEFORE, Writer, ZAP};
use crate::draw::P;
use crate::i18n::t;
use crate::studio::{Anchor, ParseError, Parsed, RawBlock};
use serde_json::Map;
use spectrum_ui::i18n::diagram::circuits::Key as K;

/// The picture looks like one this studio writes.
pub fn looks_like_zap(picture: &str) -> bool {
    picture.lines().any(|line| {
        let line = line.trim();
        line.starts_with("#import \"@preview/zap:") || line.starts_with("#zap.circuit(")
    })
}

/// A coordinate in Zap's centimetres, as grid steps.
fn point(arg: &str) -> Option<P> {
    let inner = arg.trim().strip_prefix('(')?.strip_suffix(')')?;
    let (x, y) = inner.split_once(',')?;
    let number = |text: &str| -> Option<f64> {
        let text = text.trim().strip_suffix("cm").unwrap_or(text.trim());
        text.parse().ok()
    };
    Some(P::new(number(x)? / super::CM, number(y)? / super::CM))
}

/// The arguments of one call, split at the commas outside brackets and strings.
fn arguments(text: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let (mut depth, mut start, mut quote) = (0_i32, 0, false);
    for (i, ch) in text.char_indices() {
        match ch {
            '"' => quote = !quote,
            '(' | '[' | '{' if !quote => depth += 1,
            ')' | ']' | '}' if !quote => depth -= 1,
            ',' if depth == 0 && !quote => {
                parts.push(text[start..i].trim().to_owned());
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim().to_owned());
    parts.retain(|part| !part.is_empty());
    parts
}

/// A call: its name and arguments.
struct Call {
    name: String,
    position: Vec<String>,
    named: Vec<(String, String)>,
}

impl Call {
    fn named(&self, key: &str) -> Option<&str> {
        self.named
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    fn flag(&self, key: &str) -> bool {
        self.named(key).is_some_and(|value| value == "true")
    }
}

/// One line as a call, when it is one: name(args).
fn call(line: &str) -> Option<Call> {
    let line = line.trim().trim_end_matches(';');
    let open = line.find('(')?;
    if !line.ends_with(')') {
        return None;
    }
    let name = line[..open].trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
    {
        return None;
    }
    let inner = &line[open + 1..line.len() - 1];
    let (mut position, mut named) = (Vec::new(), Vec::new());
    for arg in arguments(inner) {
        // a named argument is key: value, its colon outside brackets and strings
        let mut depth = 0_i32;
        let mut quote = false;
        let mut colon = None;
        for (i, ch) in arg.char_indices() {
            match ch {
                '"' => quote = !quote,
                '(' | '[' | '{' if !quote => depth += 1,
                ')' | ']' | '}' if !quote => depth -= 1,
                ':' if depth == 0 && !quote => {
                    colon = Some(i);
                    break;
                }
                _ => {}
            }
        }
        match colon {
            Some(at) => named.push((arg[..at].trim().to_owned(), arg[at + 1..].trim().to_owned())),
            None => position.push(arg),
        }
    }
    Some(Call {
        name: name.to_owned(),
        position,
        named,
    })
}

/// A string argument's text, back as it was.
fn string(arg: &str) -> Option<String> {
    let inner = arg.trim().strip_prefix('"')?.strip_suffix('"')?;
    Some(inner.replace("\\\"", "\"").replace("\\\\", "\\"))
}

/// A markup content or maths argument as text: a reference, or a value.
fn content(arg: &str) -> Option<String> {
    let arg = arg.trim();
    let inner = arg
        .strip_prefix('[')
        .and_then(|text| text.strip_suffix(']'))
        .unwrap_or(arg);
    let inner = inner.trim();
    let maths = |text: &str| -> String {
        text.replace("Omega", "Ω")
            .replace("degree", "°")
            .replace("times", "×")
            .replace("dot", "·")
    };
    let plain = inner
        .strip_prefix('$')
        .and_then(|text| text.strip_suffix('$'))
        .unwrap_or(inner);
    // a unit as Typst writes it: 10 "k"Omega
    if let Some((number, rest)) = plain.split_once(" \"")
        && number.parse::<f64>().is_ok()
    {
        let unit = rest.replace('"', "");
        return Some(format!("{number} {}", maths(&unit)));
    }
    (!plain.is_empty()).then(|| maths(plain))
}

/// A text's markup as it was written: its maths kept, not read as a value.
fn markup(arg: &str) -> Option<String> {
    let arg = arg.trim();
    let inner = arg
        .strip_prefix('[')
        .and_then(|text| text.strip_suffix(']'))
        .unwrap_or(arg)
        .trim();
    (!inner.is_empty()).then(|| inner.to_owned())
}

/// A content with a reference and a value a line apart, as the writer makes from a label and a
/// path's value: the label, and the value.
fn content_parts(arg: &str) -> (Option<String>, Option<String>) {
    let arg = arg.trim();
    let inner = arg
        .strip_prefix('[')
        .and_then(|text| text.strip_suffix(']'))
        .unwrap_or(arg);
    if let Some((first, rest)) = inner.split_once(r" \ ") {
        return (content(first), content(rest));
    }
    (content(arg), None)
}

/// A mark's text.
fn mark(call: &Call, key: &str) -> Option<Mark> {
    call.named(key).and_then(content).map(Mark::new)
}

/// The catalogue id and options a two-terminal Zap function stands for.
fn two_terminal(call: &Call) -> Option<(&'static str, Vec<String>)> {
    let has = |key: &str| call.flag(key);
    let kind = match call.name.as_str() {
        "resistor" if has("adjustable") => "potentiometer",
        "potentiometer" => "potentiometer",
        "rheostat" | "resistor" if has("variable") => "variable-resistor",
        "resistor" | "heater" => "resistor",
        "capacitor" if has("polarized") => "polarised-capacitor",
        "capacitor" if has("variable") => "variable-capacitor",
        "capacitor" | "pcapacitor" => "capacitor",
        "inductor" if has("variable") => "variable-inductor",
        "inductor" => "inductor",
        "vsource" if has("dependent") => "controlled-voltage-source",
        "vsource" => "voltage-source",
        "acvsource" => "ac-source",
        "isource" if has("dependent") => "controlled-current-source",
        "isource" => "current-source",
        "battery" => "battery",
        "cell" => "cell",
        "switch" if has("closed") => "switch-closed",
        "switch" => "switch-open",
        "button" => "push-button",
        "diode" => match call.named("type") {
            Some("\"zener\"") => "zener",
            Some("\"schottky\"") => "schottky",
            _ => "diode",
        },
        "zener" => "zener",
        "schottky" => "schottky",
        "led" => "led",
        "photodiode" => "photodiode",
        "lamp" => "lamp",
        "fuse" => "fuse",
        "ammeter" => "ammeter",
        "voltmeter" => "voltmeter",
        _ => return None,
    };
    Some((kind, Vec::new()))
}

/// The catalogue id a one-point Zap function stands for.
fn one_point(call: &Call) -> Option<&'static str> {
    Some(match call.name.as_str() {
        "npn" => "npn",
        "pnp" => "pnp",
        "nmos" => "nmos",
        "pmos" => "pmos",
        "nmosd" => "nmosd",
        "pmosd" => "pmosd",
        "njfet" => "njfet",
        "pjfet" => "pjfet",
        "opamp" => "op-amp",
        "land" => "and",
        "lor" => "or",
        "lnot" => "not",
        "lnand" => "nand",
        "lnor" => "nor",
        "lxor" => "xor",
        "lxnor" => "xnor",
        "ground" => "ground",
        "rground" => "reference-ground",
        "earth" => "signal-ground",
        "vcc" => "supply-up",
        "vee" => "supply-down",
        "node" => "terminal",
        "antenna" => "antenna",
        _ => return None,
    })
}

/// The turns a call carries, as a part's own.
fn turns(call: &Call) -> (Option<f64>, bool, bool) {
    let rotate = call
        .named("angle")
        .or_else(|| call.named("rotate"))
        .and_then(|value| value.strip_suffix("deg"))
        .and_then(|value| value.trim().parse::<f64>().ok());
    let scale = call.named("scale").and_then(|value| {
        let inner = value.trim().strip_prefix('(')?.strip_suffix(')')?;
        let mut x = 1.;
        let mut y = 1.;
        for part in inner.split(',') {
            let (key, value) = part.split_once(':')?;
            let value = value.trim().parse::<f64>().ok()?;
            match key.trim() {
                "x" => x = value,
                "y" => y = value,
                _ => {}
            }
        }
        Some((x < 0., y < 0.))
    });
    (
        rotate,
        scale.is_some_and(|(x, _)| x),
        scale.is_some_and(|(_, y)| y),
    )
}

/// The name a call gives a part: its first positional string.
fn position_name(call: &Call) -> Option<String> {
    call.position
        .first()
        .and_then(|arg| string(arg))
        .filter(|name| !name.is_empty())
}

/// The element a call makes.
fn element(call: &Call, id: &str) -> Option<Element> {
    if call.name == "wire" {
        let points: Vec<End> = call
            .position
            .iter()
            .filter_map(|arg| point(arg))
            .map(End::Point)
            .collect();
        if points.len() < 2 {
            return None;
        }
        let routes = vec!["--".to_owned(); points.len() - 1];
        let currents = mark(call, "i").map(|mark| {
            let mut list = vec![None; routes.len()];
            list[0] = Some(mark);
            list
        });
        return Some(Element::Wire(Wire {
            id: id.to_owned(),
            points,
            routes,
            arrows: None,
            currents,
            flows: None,
            other: Map::new(),
        }));
    }
    if call.name == "cetz.draw.line" {
        let points: Vec<End> = call
            .position
            .iter()
            .filter_map(|arg| point(arg))
            .map(End::Point)
            .collect();
        if points.len() < 2 {
            return None;
        }
        let marks = call.named("mark").unwrap_or_default();
        let arrows = match (marks.contains("start:"), marks.contains("end:")) {
            (true, true) => "<->",
            (true, false) => "<-",
            (false, true) => "->",
            _ => return None,
        };
        return Some(Element::Wire(Wire {
            id: id.to_owned(),
            points,
            routes: vec!["--".to_owned(); 1],
            arrows: Some(arrows.to_owned()),
            currents: None,
            flows: None,
            other: Map::new(),
        }));
    }
    // text: cetz.draw.content((x, y), [text], ...)
    if call.name == "cetz.draw.content" {
        let at = call.position.first().and_then(|arg| point(arg))?;
        let text = call.position.get(1).and_then(|arg| markup(arg))?;
        let mut node = NodePart::new(id.to_owned(), "text", at);
        node.text = Some(text);
        node.name = call
            .named("name")
            .and_then(string)
            .filter(|name| !name.is_empty());
        return Some(Element::Node(node));
    }
    if let Some(kind) = one_point(call) {
        let at = call.position.get(1).and_then(|arg| point(arg))?;
        let mut node = NodePart::new(id.to_owned(), kind, at);
        node.name = position_name(call);
        let (rotate, flip_x, flip_y) = turns(call);
        node.rotate = rotate;
        (node.flip_x, node.flip_y) = (flip_x, flip_y);
        if kind == "op-amp" && call.flag("invert") {
            node.options.push("invert".into());
        }
        return Some(Element::Node(node));
    }
    let (kind, options) = two_terminal(call)?;
    let a = call.position.get(1).and_then(|arg| point(arg))?;
    let b = call.position.get(2).and_then(|arg| point(arg))?;
    let mut path = PathPart::new(id.to_owned(), kind, a.into(), b.into());
    path.options = options;
    path.name = position_name(call);
    let (label, value) = call.named("label").map_or((None, None), content_parts);
    if let Some(label) = label {
        path.label = Some(Mark::new(label));
    }
    path.value = value;
    path.voltage = mark(call, "u");
    path.current = mark(call, "i");
    path.flow = mark(call, "f");
    if let Some(scale) = call.named("scale") {
        path.invert = scale.contains("x: -1");
        path.mirror = scale.contains("y: -1");
    }
    Some(Element::Path(path))
}

/// A line without the spaces Typst's code doesn't read: those outside strings, markup and maths.
fn spaceless(line: &str) -> String {
    let (mut quote, mut markup, mut maths, mut escaped) = (false, 0_u32, false, false);
    let mut out = String::new();
    for c in line.trim().trim_end_matches(';').chars() {
        if c.is_whitespace() && !quote && markup == 0 && !maths {
            continue;
        }
        out.push(c);
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => quote = !quote,
            '[' if !quote => markup += 1,
            ']' if !quote => markup = markup.saturating_sub(1),
            '$' if !quote => maths = !maths,
            _ => {}
        }
    }
    out
}

/// Whether the canvas writes this element as the line it was read from. A line that says more
/// than the canvas knows (`stroke: 2pt`, a pin for a wire's end, markup in a text) is kept as
/// it is instead: read as the element, it would lose that at the next canvas change.
fn written_as(element: &Element, line: &str) -> bool {
    let model = CircuitModel {
        elements: vec![element.clone()],
        junctions: Vec::new(),
        subcircuits: Vec::new(),
    };
    let line = spaceless(line);
    ZAP.iter().any(|(_, version)| {
        let written = Writer::new(&model, version).element_line(element);
        written.is_some_and(|written| spaceless(&written) == line)
    })
}

/// The raw lines, each after the element it followed (or before any, at the picture's start).
fn blocks(raw: &[(String, String)]) -> Vec<RawBlock> {
    let mut blocks: Vec<RawBlock> = Vec::new();
    for (key, line) in raw {
        let anchor = Anchor::In(key.clone());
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

/// A Zap picture as a circuit. The drawing shown now keeps its blocks when the code doesn't say
/// them.
///
/// # Errors
/// The text isn't a Zap picture, or its last line is still being typed.
pub fn parse(picture: &str, current: Option<&CircuitModel>) -> Result<Parsed, ParseError> {
    let all: Vec<&str> = picture.lines().collect();
    let open = all
        .iter()
        .position(|line| line.trim_start().starts_with("#zap.circuit("))
        .ok_or_else(|| ParseError::new(t(K::ZapMustOpen)))?;
    let close = all
        .iter()
        .rposition(|line| line.trim() == "})")
        .filter(|close| *close > open)
        .ok_or_else(|| ParseError::new(t(K::ZapMustEnd)).at(all.len().max(1)))?;

    let mut raw: Vec<(String, String)> = Vec::new();
    let mut model = CircuitModel {
        elements: Vec::new(),
        junctions: Vec::new(),
        subcircuits: Vec::new(),
    };
    // the import and page lines are the writer's; anything else before the picture is the user's
    let mut last = String::new();
    for line in &all[..open] {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("#import \"@preview/zap:")
            || trimmed.starts_with("#set page(width: auto, height: auto, margin: 4pt)")
        {
            continue;
        }
        raw.push((last.clone(), (*line).to_owned()));
    }
    for line in &all[open + 1..close] {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed == "import zap: *" {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("cetz.draw.circle(")
            && let Some(at) = rest.find(')').map(|end| &rest[..=end]).and_then(point)
            && spaceless(&Writer::junction_line(at)) == spaceless(trimmed)
        {
            model.junctions.push(End::Point(at));
            last.clear();
            continue;
        }
        let Some(call) = call(trimmed) else {
            raw.push((last.clone(), (*line).to_owned()));
            continue;
        };
        // a block's second line is content at a named box, not text on the canvas
        let is_block_content = call.name == "cetz.draw.rect"
            || (call.name == "cetz.draw.content"
                && call
                    .position
                    .first()
                    .is_some_and(|arg| string(arg).is_some()));
        let id = model.new_id();
        match (is_block_content, element(&call, &id)) {
            (false, Some(element)) if written_as(&element, trimmed) => {
                element.id().clone_into(&mut last);
                model.elements.push(element);
            }
            _ => raw.push((last.clone(), (*line).to_owned())),
        }
    }
    for line in &all[close + 1..] {
        if !line.trim().is_empty() {
            raw.push((AFTER.to_owned(), (*line).to_owned()));
        }
    }
    let _ = (current, BEFORE);
    Ok(Parsed {
        model: model.to_value(),
        style: None,
        raw: blocks(&raw),
    })
}
