//! One line of a circuit's code as [`super::super::code`] writes it, read into the element it
//! draws with its ends still as written: a placed part, a part between two points, a wire or a
//! junction dot.

use crate::draw::P;
use crate::draw::annotate::parse::read::{Cursor, grid, split};
use crate::draw::colour::from_tikz;
use crate::studios::circuits::model::{
    CataloguePart, Mark, NodePart, PartKind, PathPart, SubCircuitPart, Wire, catalogue,
};
use crate::studios::kit::label_text;
use serde_json::Map;

/// An end as the code writes it: plain coordinates in cm, or a part's anchor (`M1.G`, `P1-in`).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Coord {
    At(P),
    Anchor(String),
}

fn coord(c: &mut Cursor) -> Option<Coord> {
    let inside = c.group('(', ')')?;
    if let Some((x, y)) = inside.split_once(',')
        && let (Ok(x), Ok(y)) = (x.parse::<f64>(), y.parse::<f64>())
    {
        return Some(Coord::At(P::new(grid(x), grid(y))));
    }
    (!inside.is_empty()).then(|| Coord::Anchor(inside.to_owned()))
}

fn point(c: &mut Cursor) -> Option<P> {
    match coord(c)? {
        Coord::At(p) => Some(p),
        Coord::Anchor(_) => None,
    }
}

/// `key={value}`: the value, its braces off.
fn braced<'a>(key: &'a str, name: &str) -> Option<&'a str> {
    key.strip_prefix(name)?
        .strip_prefix("={")?
        .strip_suffix('}')
}

/// The catalogue's parts of a kind whose circuitikz keys these start with, the longest match
/// first (`nmos, bulk` before `nmos`), `hint` first among equals: each with the keys left over.
fn parts_for<'k>(
    keys: &[&'k str],
    kind: PartKind,
    hint: Option<&str>,
) -> Vec<(&'static CataloguePart, Vec<&'k str>)> {
    let mut found: Vec<(&CataloguePart, usize)> = catalogue()
        .iter()
        .filter(|p| p.kind == kind && p.set.is_none() && !p.tikz.is_empty())
        .filter_map(|p| {
            let own = split(&p.tikz);
            keys.starts_with(&own).then_some((p, own.len()))
        })
        .collect();
    found.sort_by_key(|(p, len)| (std::cmp::Reverse(*len), hint != Some(p.id.as_str())));
    found
        .into_iter()
        .map(|(p, len)| (p, keys[len..].to_vec()))
        .collect()
}

/// A part's turns, read off the end of its keys: `(rotate, flip x, flip y)`.
fn turns(keys: &mut Vec<&str>) -> (Option<f64>, bool, bool) {
    let mut turn = (None, false, false);
    if keys.last() == Some(&"yscale=-1") {
        keys.pop();
        turn.2 = true;
    }
    if keys.last() == Some(&"xscale=-1") {
        keys.pop();
        turn.1 = true;
    }
    if let Some(degrees) = keys
        .last()
        .and_then(|k| k.strip_prefix("rotate="))
        .and_then(|t| t.parse::<f64>().ok())
    {
        keys.pop();
        turn.0 = Some(degrees);
    }
    turn
}

fn apply_turns(node: &mut NodePart, turn: (Option<f64>, bool, bool)) {
    node.rotate = turn.0;
    (node.flip_x, node.flip_y) = (turn.1, turn.2);
}

/// Text's look, read off the front of its keys: `text=<colour>`, then
/// `font=\bfseries\itshape\small`. What's left are its options.
fn look(keys: &mut Vec<&str>, node: &mut NodePart) {
    if let Some(colour) = keys
        .first()
        .and_then(|k| k.strip_prefix("text="))
        .and_then(from_tikz)
    {
        node.colour = Some(colour);
        keys.remove(0);
    }
    let Some(font) = keys.first().and_then(|k| k.strip_prefix("font=")) else {
        return;
    };
    let (mut bold, mut italic, mut size) = (false, false, None);
    for word in font.split('\\').filter(|w| !w.is_empty()) {
        match word {
            "bfseries" => bold = true,
            "itshape" => italic = true,
            "scriptsize" | "footnotesize" | "small" | "large" => size = Some(word.to_owned()),
            // a font of its own: an option, as it is
            _ => return,
        }
    }
    (node.bold, node.italic, node.font) = (bold, italic, size);
    keys.remove(0);
}

/// A placed part's line, `\node[…] (name) at (x,y) {text};` or a set's `\pic`. Its name in the
/// code comes back as its `name`. `hint`: the part it was, when two write the same.
pub(super) fn node(line: &str, hint: Option<&str>) -> Option<NodePart> {
    let (mut c, pic) = match line.strip_prefix("\\pic") {
        Some(rest) => (Cursor(rest), true),
        None => (Cursor(line.strip_prefix("\\node")?), false),
    };
    let mut keys = if c.0.starts_with('[') {
        split(c.group('[', ']')?)
    } else {
        Vec::new()
    };
    let name = if c.0.starts_with(" (") {
        c.eat(" ");
        Some(c.group('(', ')')?.to_owned())
    } else {
        None
    };
    if !c.eat(" at ") {
        return None;
    }
    let at = point(&mut c)?;
    if !c.eat(" ") {
        return None;
    }
    let content = c.group('{', '}')?;
    if c.0 != ";" {
        return None;
    }
    let mut node = NodePart::new(String::new(), "", at);
    node.name = name;
    if pic {
        let part = catalogue()
            .iter()
            .find(|p| p.set.is_some() && p.tikz == content)?;
        if let Some(text) = keys.last().and_then(|k| braced(k, "pic text")) {
            node.text = Some(label_text(text));
            keys.pop();
        }
        apply_turns(&mut node, turns(&mut keys));
        node.kind.clone_from(&part.id);
        node.options = keys.into_iter().map(str::to_owned).collect();
        return Some(node);
    }
    apply_turns(&mut node, turns(&mut keys));
    let found = parts_for(&keys, PartKind::Node, hint).into_iter().next();
    let (part, options) = if let Some(found) = found {
        found
    } else {
        // Text: its look, then its options
        look(&mut keys, &mut node);
        (catalogue().iter().find(|p| p.id == "text")?, keys)
    };
    node.kind.clone_from(&part.id);
    node.options = options.into_iter().map(str::to_owned).collect();
    if part.text && !content.is_empty() {
        node.text = Some(label_text(content));
    } else if !content.is_empty() {
        return None;
    }
    Some(node)
}

/// A reusable block's line, `\pic[rotate=90] (S1) at (x,y) {spectrum/subcircuit/sub1};`.
/// Any keys left after its turns are options this build doesn't know: `None`.
pub(super) fn subcircuit(line: &str) -> Option<SubCircuitPart> {
    let mut c = Cursor(line.strip_prefix("\\pic")?);
    let mut keys = if c.0.starts_with('[') {
        split(c.group('[', ']')?)
    } else {
        Vec::new()
    };
    let name = if c.0.starts_with(" (") {
        c.eat(" ");
        Some(c.group('(', ')')?.to_owned())
    } else {
        None
    };
    if !c.eat(" at ") {
        return None;
    }
    let at = point(&mut c)?;
    if !c.eat(" ") {
        return None;
    }
    let content = c.group('{', '}')?;
    if c.0 != ";" {
        return None;
    }
    let definition = content.strip_prefix("spectrum/subcircuit/")?;
    let mut part = SubCircuitPart::new(String::new(), definition, at);
    part.name = name;
    let turn = turns(&mut keys);
    if !keys.is_empty() {
        return None;
    }
    (part.rotate, part.flip_x, part.flip_y) = turn;
    Some(part)
}

/// How many lines a turned block takes when one starts here: its parts in the turned frame, its
/// pic, and the end of their scope (a turned block may hold another).
pub(super) fn turned_block(lines: &[&str]) -> Option<usize> {
    let opens = |line: &str| {
        line.strip_prefix("\\begin{scope}[spectrum/subcircuit/")
            .is_some_and(|rest| rest.ends_with("/.pic={"))
    };
    if !lines.first().is_some_and(|line| opens(line)) {
        return None;
    }
    let mut depth = 0;
    for (i, line) in lines.iter().enumerate() {
        if opens(line) {
            depth += 1;
        } else if *line == "}]" {
            depth -= 1;
        }
        if depth == 0 {
            return (lines.get(i + 2) == Some(&"\\end{scope}")).then_some(i + 3);
        }
    }
    None
}

/// One of a reusable block's pins, `\coordinate (-p1) at (0.5,0.25);`, as its name and point.
pub(super) fn pin_coordinate(line: &str) -> Option<(&str, P)> {
    let rest = line.strip_prefix("\\coordinate (-")?.strip_suffix(");")?;
    let (name, at) = rest.split_once(") at (")?;
    let (x, y) = at.split_once(',')?;
    let (x, y) = (x.parse::<f64>().ok()?, y.parse::<f64>().ok()?);
    Some((name, P::new(grid(x), grid(y))))
}

/// A letter or number beside a pin: `\node[font=\scriptsize, anchor=south east] at (M1.G) {G};`
/// as `(anchor, pin's anchor, text)`.
pub(super) fn pin_text(line: &str) -> Option<(&str, &str, &str)> {
    let mut c = Cursor(line.strip_prefix("\\node[font=\\scriptsize, anchor=")?);
    let anchor = c.until("] at ")?;
    let at = c.group('(', ')')?;
    if !c.eat(" ") {
        return None;
    }
    let text = c.group('{', '}')?;
    (c.0 == ";").then_some((anchor, at, text))
}

/// A junction dot: `\node[circ] at (x,y) {};`
pub(super) fn junction(line: &str) -> Option<Coord> {
    let mut c = Cursor(line.strip_prefix("\\node[circ] at ")?);
    let at = coord(&mut c)?;
    (c.0 == " {};").then_some(at)
}

/// A voltage, current or flow as written: `v^<={…}`, `i>_={…}`. With whether its direction came
/// first, and its text still as the code has it.
fn mark(key: &str, letter: char) -> Option<Mark> {
    let rest = key.strip_prefix(letter)?;
    let (keys, value) = rest.split_once("={")?;
    let text = value.strip_suffix('}')?;
    if keys.len() > 2 || !keys.chars().all(|c| "^_<>".contains(c)) {
        return None;
    }
    let pick = |among: &str| {
        keys.chars()
            .find(|c| among.contains(*c))
            .map(|c| c.to_string())
    };
    Some(Mark {
        text: text.to_owned(),
        side: pick("^_"),
        dir: pick("<>"),
    })
}

/// A part between two points as written: its ends, and its texts still as the code has them
/// (`$R_1$`, `\qty{10}{\kilo\ohm}`).
pub(super) struct PathLine {
    pub part: PathPart,
    pub a: Coord,
    pub b: Coord,
    /// `bipoles/length` in cm, for the size.
    pub length_cm: Option<f64>,
}

/// `\draw (0,0) to[R, l={$R_1$}] (2,0);`
pub(super) fn path(line: &str, hint: Option<&str>) -> Option<PathLine> {
    let mut c = Cursor(line.strip_prefix("\\draw ")?);
    let a = coord(&mut c)?;
    if !c.eat(" to") {
        return None;
    }
    let keys = split(c.group('[', ']')?);
    if !c.eat(" ") {
        return None;
    }
    let b = coord(&mut c)?;
    if c.0 != ";" {
        return None;
    }
    let (found, rest) = parts_for(&keys, PartKind::Path, hint).into_iter().next()?;
    let mut part = PathPart::new(
        String::new(),
        &found.id,
        P::default().into(),
        P::default().into(),
    );
    let mut length_cm = None;
    for key in rest {
        let pole = |c: char| matches!(c, '*' | 'o');
        if key == "mirror" {
            part.mirror = true;
        } else if key == "invert" {
            part.invert = true;
        } else if let Some((from, to)) = key.split_once('-')
            && key.len() > 1
            && from.len() <= 1
            && to.len() <= 1
            && from.chars().chain(to.chars()).all(pole)
        {
            part.poles = Some((from.to_owned(), to.to_owned()));
        } else if let Some(cm) = key
            .strip_prefix("bipoles/length=")
            .and_then(|l| l.strip_suffix("cm"))
        {
            length_cm = Some(cm.parse().ok()?);
        } else if let Some(name) = key.strip_prefix("name=") {
            part.name = Some(name.to_owned());
        } else if let Some(text) = braced(key, "t") {
            part.text = Some(label_text(text));
        } else if let Some(text) = braced(key, "l") {
            part.label = Some(Mark::new(text));
        } else if let Some(text) = braced(key, "l_") {
            part.label = Some(Mark {
                side: Some("_".into()),
                ..Mark::new(text)
            });
        } else if let Some(text) = braced(key, "a").or_else(|| braced(key, "a^")) {
            part.value = Some(text.to_owned());
        } else if key == "l2 halign=c" || key.starts_with("l2 valign=") {
            // written again from where the label and value go
        } else if let Some(both) = braced(key, "l2^").or_else(|| braced(key, "l2_")) {
            let (label, value) = both.split_once("} and {")?;
            part.label = Some(Mark {
                side: key.starts_with("l2_").then(|| "_".to_owned()),
                ..Mark::new(label)
            });
            part.value = Some(value.to_owned());
        } else if let Some(m) = mark(key, 'v') {
            part.voltage = Some(m);
        } else if let Some(m) = mark(key, 'i') {
            part.current = Some(m);
        } else if let Some(m) = mark(key, 'f') {
            part.flow = Some(m);
        } else {
            part.options.push(key.to_owned());
        }
    }
    Some(PathLine {
        part,
        a,
        b,
        length_cm,
    })
}

/// A wire as written: its points, with its marks' texts still as the code has them.
pub(super) struct WireLine {
    pub wire: Wire,
    pub points: Vec<Coord>,
}

/// `\draw[-latex] (0,0) -| (1,1) to[short, i={$i$}] (2,1);`
pub(super) fn wire(line: &str) -> Option<WireLine> {
    let mut c = Cursor(line.strip_prefix("\\draw")?);
    let arrows = if c.0.starts_with('[') {
        Some(match c.group('[', ']')? {
            "-latex" => "->",
            "latex-" => "<-",
            "latex-latex" => "<->",
            _ => return None,
        })
    } else {
        None
    };
    if !c.eat(" ") {
        return None;
    }
    let mut points = vec![coord(&mut c)?];
    let mut routes: Vec<String> = Vec::new();
    let (mut currents, mut flows) = (Vec::new(), Vec::new());
    while c.0 != ";" {
        let (mut current, mut flow) = (None, None);
        let route = if c.eat(" -- ") {
            "--"
        } else if c.eat(" -| ") {
            "-|"
        } else if c.eat(" |- ") {
            "|-"
        } else if c.eat(" to") {
            let keys = split(c.group('[', ']')?);
            let (first, marks) = keys.split_first()?;
            if *first != "short" || marks.is_empty() {
                return None;
            }
            for key in marks {
                if let Some(m) = mark(key, 'i').filter(|_| current.is_none() && flow.is_none()) {
                    current = Some(m);
                } else {
                    flow = Some(mark(key, 'f').filter(|_| flow.is_none())?);
                }
            }
            if !c.eat(" ") {
                return None;
            }
            // a bent segment's corner: (from -| to) --
            let mut ahead = Cursor(c.0);
            let corner = ahead.group('(', ')')?;
            let bent = [" -| ", " |- "].into_iter().find(|r| corner.contains(r));
            match bent {
                Some(route) if ahead.eat(" -- ") => {
                    c = ahead;
                    route.trim()
                }
                Some(_) => return None,
                None => "--",
            }
        } else {
            return None;
        };
        points.push(coord(&mut c)?);
        routes.push(route.to_owned());
        currents.push(current);
        flows.push(flow);
    }
    if routes.is_empty() {
        return None;
    }
    let listed = |marks: Vec<Option<Mark>>| marks.iter().any(Option::is_some).then_some(marks);
    Some(WireLine {
        wire: Wire {
            id: String::new(),
            points: Vec::new(),
            routes,
            arrows: arrows.map(str::to_owned),
            currents: listed(currents),
            flows: listed(flows),
            other: Map::new(),
        },
        points,
    })
}
