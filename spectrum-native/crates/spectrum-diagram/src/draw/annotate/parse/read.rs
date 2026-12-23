//! The pieces of a line of TikZ as the code writes them: coordinates, braces, options and a
//! path's points, runs and node.

use super::Annotation;
use crate::draw::colour::from_tikz;
use crate::draw::{GRID_CM, P};

/// What's left of a line still to read.
pub(crate) struct Cursor<'a>(pub(crate) &'a str);

impl<'a> Cursor<'a> {
    pub(crate) fn eat(&mut self, prefix: &str) -> bool {
        match self.0.strip_prefix(prefix) {
            Some(rest) => {
                self.0 = rest;
                true
            }
            None => false,
        }
    }

    /// Up to `end`, which is passed over.
    pub(crate) fn until(&mut self, end: &str) -> Option<&'a str> {
        let (before, after) = self.0.split_once(end)?;
        self.0 = after;
        Some(before)
    }

    /// `(x,y)` in cm, as a grid point.
    pub(crate) fn coord(&mut self) -> Option<P> {
        let rest = self.0.strip_prefix('(')?;
        let (inside, after) = rest.split_once(')')?;
        let (x, y) = inside.split_once(',')?;
        self.0 = after;
        Some(P::new(grid(x.parse().ok()?), grid(y.parse().ok()?)))
    }

    /// The inside of `open`…`close`, nested ones and all.
    pub(crate) fn group(&mut self, open: char, close: char) -> Option<&'a str> {
        let rest = self.0.strip_prefix(open)?;
        let mut depth = 1;
        let mut escaped = false;
        for (i, ch) in rest.char_indices() {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == open {
                depth += 1;
            } else if ch == close {
                depth -= 1;
                if depth == 0 {
                    self.0 = &rest[i + 1..];
                    return Some(&rest[..i]);
                }
            }
        }
        None
    }
}

/// cm as grid steps, rid of the float's noise.
pub(crate) fn grid(cm: f64) -> f64 {
    (cm / GRID_CM * 1e6).round() / 1e6
}

/// The options, split at the commas outside braces and brackets.
pub(crate) fn split(options: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start, mut escaped) = (0_i32, 0, false);
    for (i, ch) in options.char_indices() {
        match ch {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(options[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(options[start..].trim());
    parts.retain(|p| !p.is_empty());
    parts
}

/// The look a `\draw`'s options say.
#[derive(Default)]
pub(super) struct Keys {
    pub(super) arrows: Option<String>,
    pub(super) head: Option<String>,
    pub(super) head_size: Option<String>,
    pub(super) colour: Option<String>,
    pub(super) dash: Option<String>,
    pub(super) width: Option<String>,
    /// a boundary's own 0.8pt
    pub(super) boundary: bool,
    pub(super) rounded: bool,
    pub(super) fill: Option<String>,
    pub(super) opacity: bool,
    pub(super) pattern: Option<String>,
    pub(super) pattern_colour: Option<String>,
}

/// An arrows.meta tip as the code writes it: its head and size.
pub(super) fn tip(text: &str) -> Option<(Option<String>, Option<String>)> {
    let (name, rest) = text.split_once('[')?;
    let options = rest.strip_suffix(']')?;
    let (open, length) = match options.strip_prefix("open, ") {
        Some(length) => (true, length),
        None => (false, options),
    };
    let head = match (name, open) {
        ("Latex", false) => None,
        ("Stealth", false) => Some("stealth"),
        ("Triangle", true) => Some("triangle"),
        ("To", false) => Some("to"),
        _ => return None,
    };
    let size = match length.strip_prefix("length=")?.strip_suffix("mm")? {
        "1.5" => Some("small"),
        "2" => None,
        "3" => Some("large"),
        _ => return None,
    };
    Some((head.map(str::to_owned), size.map(str::to_owned)))
}

/// `-{…}`, `{…}-` or `{…}-{…}`: the arrows, and the tip's head and size.
pub(super) fn arrows(key: &str) -> Option<(String, Option<String>, Option<String>)> {
    let mut c = Cursor(key);
    let start = if key.starts_with('{') {
        Some(tip(c.group('{', '}')?)?)
    } else {
        None
    };
    if !c.eat("-") {
        return None;
    }
    let end = if c.0.is_empty() {
        None
    } else {
        Some(tip(c.group('{', '}')?)?)
    };
    if !c.0.is_empty() {
        return None;
    }
    let (way, (head, size)) = match (start, end) {
        (Some(s), Some(_)) => ("<->", s),
        (Some(s), None) => ("<-", s),
        (None, Some(e)) => ("->", e),
        (None, None) => return None,
    };
    Some((way.to_owned(), head, size))
}

pub(super) fn keys(options: &str) -> Option<Keys> {
    let mut k = Keys::default();
    for key in split(options) {
        match key {
            "dashed" | "dotted" | "dash dot" => k.dash = Some(key.to_owned()),
            "semithick" | "thick" | "very thick" => k.width = Some(key.to_owned()),
            "line width=0.8pt" => k.boundary = true,
            "rounded corners=2.5mm" => k.rounded = true,
            "fill opacity=0.15" => k.opacity = true,
            _ => {
                if let Some(c) = key.strip_prefix("draw=") {
                    k.colour = Some(from_tikz(c)?);
                } else if let Some(c) = key.strip_prefix("pattern color=") {
                    k.pattern_colour = Some(from_tikz(c)?);
                } else if let Some(p) = key.strip_prefix("pattern=spx ") {
                    k.pattern = Some(p.to_owned());
                } else if let Some(f) = key.strip_prefix("fill=") {
                    k.fill = Some(f.to_owned());
                } else {
                    let (way, head, size) = arrows(key)?;
                    (k.arrows, k.head, k.head_size) = (Some(way), head, size);
                }
            }
        }
    }
    Some(k)
}

impl Keys {
    /// A new annotation with the look every shape shares.
    pub(super) fn annotation(&self, shape: &str, points: Vec<P>) -> Annotation {
        Annotation {
            shape: shape.to_owned(),
            points,
            colour: self.colour.clone(),
            dash: self.dash.clone(),
            width: self.width.clone(),
            arrows: self.arrows.clone(),
            head: self.head.clone(),
            head_size: self.head_size.clone(),
            ..Annotation::default()
        }
    }
}

/// A node on a path: its options, its text and where it sits (the run and the point it follows).
pub(super) struct Node<'a> {
    pub(super) options: &'a str,
    pub(super) text: &'a str,
    pub(super) at: (usize, usize),
}

/// A path's points, run by run (a space starts a new run), its bend and its node.
pub(super) struct Body<'a> {
    pub(super) runs: Vec<Vec<P>>,
    pub(super) bend: Option<f64>,
    pub(super) cycle: bool,
    pub(super) node: Option<Node<'a>>,
}

pub(super) fn body<'a>(c: &mut Cursor<'a>, start: P) -> Option<Body<'a>> {
    let mut b = Body {
        runs: vec![vec![start]],
        bend: None,
        cycle: false,
        node: None,
    };
    while !c.0.is_empty() {
        let run = b.runs.len() - 1;
        if c.eat(" -- cycle") {
            b.cycle = true;
        } else if c.eat(" node[") {
            let options = c.until("] ")?;
            let text = c.group('{', '}')?;
            let at = (run, b.runs[run].len() - 1);
            if b.node.replace(Node { options, text, at }).is_some() {
                return None;
            }
        } else if c.eat(" -- ") {
            let p = c.coord()?;
            b.runs[run].push(p);
        } else if c.eat(" to[bend ") {
            let side = if c.eat("left=") {
                1.
            } else if c.eat("right=") {
                -1.
            } else {
                return None;
            };
            b.bend = Some(side * c.until("] ")?.parse::<f64>().ok()?);
            let p = c.coord()?;
            b.runs[run].push(p);
        } else if c.eat(" ") {
            b.runs.push(vec![c.coord()?]);
        } else {
            return None;
        }
    }
    Some(b)
}
