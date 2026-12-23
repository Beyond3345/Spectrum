//! The generated TikZ paths and their labels, parsed only when they write back identically.

use super::{DASHES, options};
use crate::studios::graphs::model::{
    FlowBox, FlowModel, Link, Side, along, facing, next_id, path_points,
};
use crate::studios::graphs::tikz::{colour_of, link_line, loop_angles, text_of};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Copy)]
struct Mark<'a> {
    options: &'a str,
    text: &'a str,
    leg: usize,
}

impl Mark<'_> {
    fn pos(self) -> Option<f64> {
        let key = self.options.split(", ").next()?;
        if key == "midway" {
            Some(0.5)
        } else {
            key.strip_prefix("pos=")?.parse().ok()
        }
    }

    fn side(self) -> Option<String> {
        let (_, options) = self.options.split_once(", ")?;
        match options {
            "auto" => Some("left".into()),
            "auto, swap" => Some("right".into()),
            _ => None,
        }
    }

    fn sign(self) -> Option<&'static str> {
        if !self.options.ends_with(", auto") {
            return None;
        }
        match self.text {
            "$+$" => Some("+"),
            "$-$" => Some("-"),
            _ => None,
        }
    }
}

/// Consume a mark's balanced text, allowing braces and path tokens inside TeX labels.
fn marks(mut path: &str) -> Option<Vec<Mark<'_>>> {
    let mut leg = 0usize;
    let mut segments = 0usize;
    let mut out = Vec::new();
    while !path.is_empty() {
        if let Some(rest) = path.strip_prefix("--") {
            leg = segments;
            segments += 1;
            path = rest;
        } else if let Some(rest) = path.strip_prefix(" node[") {
            let (options, text) = rest.split_once("] {")?;
            let mut depth = 0usize;
            let mut escaped = false;
            let end = text.char_indices().find_map(|(i, c)| {
                if escaped {
                    escaped = false;
                    return None;
                }
                match c {
                    '\\' => escaped = true,
                    '{' => depth += 1,
                    '}' if depth == 0 => return Some(i),
                    '}' => depth -= 1,
                    _ => {}
                }
                None
            })?;
            out.push(Mark {
                options,
                text: &text[..end],
                leg,
            });
            path = &text[end + 1..];
        } else if let Some(rest) = path.strip_prefix("to[") {
            path = rest.split_once(']')?.1;
        } else if let Some(rest) = path.strip_prefix(" (") {
            path = rest.split_once(')')?.1;
        } else {
            path = path.strip_prefix(' ')?;
        }
    }
    Some(out)
}

/// Translate the mark's position on one leg back to its fraction of the whole arrow.
fn label_place(
    mark: Mark<'_>,
    link: &Link,
    from: &FlowBox,
    to: &FlowBox,
    offset: f64,
) -> Option<f64> {
    let pos = (mark.pos()? + offset).clamp(0., 1.);
    if link.route != "angled" {
        return Some(pos);
    }
    let points = path_points(link, from, to);
    let lengths: Vec<f64> = points
        .windows(2)
        .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
        .collect();
    let total = lengths.iter().sum::<f64>();
    let length = lengths.get(mark.leg)?;
    let before = lengths[..mark.leg].iter().sum::<f64>();
    if total == 0. {
        return Some(0.5);
    }
    let exact = (before + pos * length) / total;
    // At the end of a leg, rounding must not move the label onto the next leg.
    if along(&points, exact).0 == mark.leg {
        Some(exact)
    } else {
        Some((before + (pos - 0.0001).max(0.) * length) / total)
    }
}

/// Read a link only when writing it back reproduces the whole line.
fn read_link(source: &str, id: &str, model: &FlowModel, old: Option<&Link>) -> Option<Link> {
    static DRAW: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(
        r"^\\draw(?:\[([^\]]*)\])? \(([\w-]+)(?:\.(north|east|south|west))?\) (.*) \(([\w-]+)(?:\.(north|east|south|west))?\);$"
    ).ok()
    });
    let found = DRAW.as_ref()?.captures(source)?;
    let (from, to) = (model.find(&found[2])?, model.find(&found[5])?);
    if let Some(old) = old.filter(|l| link_line(l, model).as_deref() == Some(source)) {
        return Some(old.clone());
    }
    let path = &found[4];
    let loop_side = Side::ALL.into_iter().find(|s| {
        let (out, back) = loop_angles(*s);
        path.starts_with(&format!(
            "to[out={out}, in={back}, looseness=8, min distance=5mm]"
        ))
    });
    let default = facing(from, to);
    let side = |i: usize| found.get(i).and_then(|m| Side::from_anchor(m.as_str()));
    let old = old.filter(|l| l.from == from.id && l.to == to.id);
    let routes: &[&str] = if loop_side.is_some() {
        &["straight"]
    } else if path.starts_with("to[bend ") {
        &["bend"]
    } else if path.starts_with("to[") {
        &["curved"]
    } else if old.is_some_and(|l| l.route == "angled") {
        &["angled", "straight"]
    } else {
        &["straight", "angled"]
    };
    let sides = (
        side(3)
            .or(loop_side)
            .or(old.map(|l| l.from_side))
            .unwrap_or(default.0),
        side(6)
            .or(loop_side)
            .or(old.map(|l| l.to_side))
            .unwrap_or(default.1),
    );
    let look = options(found.get(1).map_or("", |m| m.as_str()));
    let marks = marks(path)?;
    let layouts = match marks.as_slice() {
        [] => vec![(None, None)],
        [m] => {
            let label = (Some(*m), None);
            let sign = (None, m.sign());
            if m.sign().is_none() {
                vec![label]
            } else if old.is_some_and(|l| l.sign.is_none()) {
                vec![label, sign]
            } else {
                vec![sign, label]
            }
        }
        [a, b] => vec![(Some(*a), b.sign()), (Some(*b), a.sign())],
        _ => return None,
    };
    for route in routes {
        for &(label, sign) in &layouts {
            let label_side = label
                .and_then(Mark::side)
                .or_else(|| old.and_then(|l| l.label_side.clone()).filter(|s| s == "on"));
            let mut link = Link {
                id: old.map_or_else(|| id.to_owned(), |l| l.id.clone()),
                from: from.id.clone(),
                to: to.id.clone(),
                from_side: sides.0,
                to_side: sides.1,
                route: (*route).into(),
                heads: if look.contains(&"{Stealth}-{Stealth}") {
                    "both"
                } else if look.contains(&"-{Stealth}") {
                    "end"
                } else if look.contains(&"{Stealth}-") {
                    "start"
                } else {
                    "none"
                }
                .into(),
                label: label.map(|m| text_of(m.text)),
                stroke: look
                    .iter()
                    .find_map(|o| o.strip_prefix("draw="))
                    .and_then(colour_of),
                dash: DASHES
                    .iter()
                    .find(|d| look.contains(d))
                    .map(|d| (*d).to_owned()),
                width: look
                    .iter()
                    .find_map(|o| o.strip_prefix("line width="))
                    .and_then(|w| w.strip_suffix("pt")?.parse().ok()),
                label_side,
                label_pos: None,
                sign: sign.map(str::to_owned),
            };
            let inferred = [0., -0.0001, 0.0001]
                .map(|offset| label.and_then(|m| label_place(m, &link, from, to, offset)));
            let exact = inferred[0];
            for place in [old.and_then(|l| l.label_pos), None]
                .into_iter()
                .chain(inferred)
                .chain([exact.map(f64::next_up), exact.map(f64::next_down)])
            {
                link.label_pos = place;
                if link_line(&link, model).as_deref() == Some(source) {
                    return Some(link);
                }
            }
        }
    }
    None
}

/// Reads a picture's arrows one after another, each with the arrow of the drawing shown now it was
/// written for: that one keeps its id, and what the code doesn't say of it.
pub(super) struct Edges<'a> {
    current: &'a [Link],
    /// The current arrow has been read already.
    read: Vec<bool>,
    /// The current arrows by the line each writes, for as many boxes as were read by then. Written
    /// once for them all: a line each time made a long picture slow to read.
    lines: HashMap<String, Vec<usize>>,
    boxes: Option<usize>,
    /// The first arrow not read yet.
    first: usize,
    /// The number a new arrow's id takes.
    next: String,
}

impl<'a> Edges<'a> {
    pub fn new(current: Option<&'a FlowModel>) -> Self {
        let current = current.map_or(&[][..], |m| &m.links);
        Self {
            current,
            read: vec![false; current.len()],
            lines: HashMap::new(),
            boxes: None,
            first: 0,
            next: next_id("e", current.iter().map(|l| l.id.as_str())),
        }
    }

    pub fn read(&mut self, source: &str, model: &FlowModel) -> Option<Link> {
        if !source.starts_with(r"\draw") {
            return None;
        }
        // where an arrow goes hangs on its boxes
        if self.boxes != Some(model.boxes.len()) {
            self.boxes = Some(model.boxes.len());
            self.lines.clear();
            for (i, old) in self
                .current
                .iter()
                .enumerate()
                .filter(|(i, _)| !self.read[*i])
            {
                if let Some(line) = link_line(old, model) {
                    self.lines.entry(line).or_default().push(i);
                }
            }
        }
        while self.read.get(self.first) == Some(&true) {
            self.first += 1;
        }
        let same = self.lines.get(source);
        let same = same.and_then(|all| all.iter().find(|i| !self.read[**i]));
        let prior = self.current.get(*same.unwrap_or(&self.first));
        let link = read_link(source, &self.next, model, prior)?;
        if link.id == self.next {
            self.next = next_id("e", std::iter::once(link.id.as_str()));
        }
        for (old, read) in self.current.iter().zip(&mut self.read) {
            *read |= old.id == link.id;
        }
        Some(link)
    }
}
