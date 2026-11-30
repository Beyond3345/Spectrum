//! A flowchart's TikZ read back onto the canvas (N21). Each line is read as a box or an arrow and
//! then written again: only a line that comes back exactly as it was typed is taken as the
//! drawing's, so nothing is ever quietly rewritten. Every other line is kept verbatim, after the
//! element it followed.

use super::model::{
    CM_PER_UNIT, FlowBox, FlowModel, Link, Side, box_json, link_json, new_shape, plain,
};
use super::tikz::{AFTER, BEFORE, CLOSE, OPEN, box_line, hex_colour, link_line, unescape_tex};
use crate::studio::{Anchor, ParseError, Parsed, RawBlock};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

/// Splits a node's or path's options at the commas outside braces.
fn options(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    for (i, c) in text.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim());
    out.retain(|o| !o.is_empty());
    out
}

fn cm(option: &str, key: &str) -> Option<f64> {
    option.strip_prefix(key)?.strip_suffix("cm")?.parse().ok()
}

const DASHES: [&str; 6] = [
    "dashed",
    "dotted",
    "densely dashed",
    "loosely dashed",
    "densely dotted",
    "dash dot",
];

/// A `\node` line as the box it would be, before it is checked against its own writing.
fn read_box(line: &str, current: Option<&FlowModel>) -> Option<FlowBox> {
    static NODE: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"^\\node\[(.*)\] \(([A-Za-z0-9_]+)\) at \((-?[0-9.]+),(-?[0-9.]+)\) \{(.*)\};$")
            .ok()
    });
    let found = NODE.as_ref()?.captures(line)?;
    let options = options(&found[1]);
    let id = found[2].to_owned();
    let (cx, cy): (f64, f64) = (found[3].parse().ok()?, found[4].parse().ok()?);
    let written = &found[5];
    let was = current.and_then(|m| m.find(&id));
    let has = |name: &str| options.contains(&name);
    let drawn = options
        .iter()
        .any(|o| *o == "draw" || o.starts_with("draw="));
    let shape = if has("diamond") {
        "diamond"
    } else if has("circle") {
        "circle"
    } else if has("ellipse") {
        "ellipse"
    } else if has("trapezium") {
        if has("trapezium right angle=110") {
            "parallelogram"
        } else {
            "trapezium"
        }
    } else if has("rectangle") {
        if has("rounded corners") {
            "rounded"
        } else if options.iter().any(|o| o.starts_with("rounded corners=")) {
            "terminal"
        } else {
            "rectangle"
        }
    } else if drawn {
        return None;
    } else if was.is_some_and(|b| plain(&b.shape)) {
        // text and maths write alike: what it was stays
        was.map_or(
            "text",
            |b| if b.shape == "maths" { "maths" } else { "text" },
        )
    } else if written.len() > 1
        && written.starts_with('$')
        && written.ends_with('$')
        && written.matches('$').count() == 2
    {
        "maths"
    } else {
        "text"
    };
    let find = |key: &str| options.iter().find_map(|o| o.strip_prefix(key));
    let (w, h) = if plain(shape) {
        // code doesn't say a label's size: as it was, or a new one's
        was.map_or_else(|| (new_shape(shape).0, new_shape(shape).1), |b| (b.w, b.h))
    } else if shape == "circle" {
        let size = options.iter().find_map(|o| cm(o, "minimum size="))? / CM_PER_UNIT;
        match was {
            #[allow(clippy::float_cmp, reason = "a size in whole grid units")]
            Some(b) if b.w.min(b.h) == size => (b.w, b.h),
            _ => (size, size),
        }
    } else {
        (
            options.iter().find_map(|o| cm(o, "minimum width="))? / CM_PER_UNIT,
            options.iter().find_map(|o| cm(o, "minimum height="))? / CM_PER_UNIT,
        )
    };
    let colour = |key: &str| find(key).and_then(hex_colour);
    let text = if shape == "maths" {
        written.trim_matches('$').to_owned()
    } else {
        written
            .split(" \\\\ ")
            .map(|line| unescape_tex(line, "%&#_"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    Some(FlowBox {
        id,
        shape: shape.to_owned(),
        x: cx / CM_PER_UNIT - w / 2.,
        y: -cy / CM_PER_UNIT - h / 2.,
        w,
        h,
        text,
        fill: colour("fill="),
        stroke: colour(if plain(shape) { "text=" } else { "draw=" }),
        dash: DASHES.iter().find(|d| has(d)).map(|d| (*d).to_owned()),
        width: find("line width=").and_then(|w| w.strip_suffix("pt")?.parse().ok()),
        wrap: find("text width=").is_some(),
        initial: None,
        cells: None,
        repeat: None,
        dir: None,
    })
}

/// A `\draw` line as the arrows it could be: the routes and label places to try, likeliest first.
fn read_links(line: &str, id: &str, current: Option<&FlowModel>) -> Vec<Link> {
    static DRAW: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"^\\draw(?:\[([^\]]*)\])? \(([A-Za-z0-9_]+)\.(north|east|south|west)\) (.*)\(([A-Za-z0-9_]+)\.(north|east|south|west)\);$").ok()
    });
    static LABEL: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r" node\[([^\]]*)\] \{(.*?)\} ").ok());
    let Some(found) = DRAW.as_ref().and_then(|re| re.captures(line)) else {
        return Vec::new();
    };
    let options = options(found.get(1).map_or("", |m| m.as_str()));
    let has = |name: &str| options.contains(&name);
    let (Some(from_side), Some(to_side)) =
        (Side::from_anchor(&found[3]), Side::from_anchor(&found[6]))
    else {
        return Vec::new();
    };
    let path = &found[4];
    let label = LABEL.as_ref().and_then(|re| re.captures(path));
    let label_options = label
        .as_ref()
        .map(|l| self::options(l.get(1).map_or("", |m| m.as_str())));
    let label_side = label_options.as_ref().and_then(|o| {
        o.contains(&"auto")
            .then(|| if o.contains(&"swap") { "right" } else { "left" }.to_owned())
    });
    let base = Link {
        id: id.to_owned(),
        from: found[2].to_owned(),
        to: found[5].to_owned(),
        from_side,
        to_side,
        route: String::new(),
        heads: if has("{Stealth}-{Stealth}") {
            "both"
        } else if has("-{Stealth}") {
            "end"
        } else if has("{Stealth}-") {
            "start"
        } else {
            "none"
        }
        .to_owned(),
        label: label.as_ref().map(|l| unescape_tex(&l[2], "%&#_")),
        stroke: options
            .iter()
            .find_map(|o| o.strip_prefix("draw="))
            .and_then(hex_colour),
        dash: DASHES.iter().find(|d| has(d)).map(|d| (*d).to_owned()),
        width: options
            .iter()
            .find_map(|o| o.strip_prefix("line width="))
            .and_then(|w| w.strip_suffix("pt")?.parse().ok()),
        label_side,
        label_pos: None,
        sign: None,
    };
    // the arrow it was, for what the line alone doesn't settle
    let was = current.and_then(|m| {
        m.links.iter().find(|l| {
            l.from == base.from
                && l.to == base.to
                && l.from_side == from_side
                && l.to_side == to_side
        })
    });
    let routes: &[&str] = if path.starts_with("to[") {
        &["curved"]
    } else if was.is_some_and(|l| l.route == "angled") {
        &["angled", "straight"]
    } else {
        &["straight", "angled"]
    };
    let places = [None, was.and_then(|l| l.label_pos)];
    routes
        .iter()
        .flat_map(|route| {
            places.iter().map(|place| Link {
                route: (*route).to_owned(),
                label_pos: *place,
                ..base.clone()
            })
        })
        .collect()
}

/// Braces that don't pair up, outside comments: the line where it goes wrong.
fn unbalanced(picture: &str) -> Option<usize> {
    let mut depth = 0i32;
    let mut last = 1;
    for (n, line) in picture.lines().enumerate() {
        let mut escaped = false;
        for c in line.chars() {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '%' => break,
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth < 0 {
                return Some(n + 1);
            }
        }
        if !line.trim().is_empty() {
            last = n + 1;
        }
    }
    (depth != 0).then_some(last)
}

fn keep(raw: &mut Vec<RawBlock>, key: &str, line: &str) {
    match raw.last_mut() {
        Some(RawBlock {
            anchor: Anchor::In(k),
            text,
        }) if k == key => text.push_str(line),
        _ => raw.push(RawBlock {
            anchor: Anchor::In(key.to_owned()),
            text: line.to_owned(),
        }),
    }
}

/// Whether the picture has a box written the way this studio writes one.
pub(super) fn looks_like_a_flowchart(picture: &str) -> bool {
    picture.lines().any(|line| {
        read_box(line.trim_end(), None).is_some_and(|b| box_line(&b) == line.trim_end())
    })
}

pub(super) fn parse(picture: &str, current: Option<&Value>) -> Result<Parsed, ParseError> {
    let current = current.and_then(|m| FlowModel::read(m).ok());
    if let Some(line) = unbalanced(picture) {
        return Err(ParseError::new("A brace isn’t closed.").at(line));
    }
    let lines: Vec<&str> = picture.split_inclusive('\n').collect();
    let starts = |line: &&str, with: &str| line.trim_start().starts_with(with);
    let open = lines
        .iter()
        .position(|l| starts(l, OPEN))
        .ok_or_else(|| ParseError::new("The picture needs \\begin{tikzpicture}."))?;
    let close = lines
        .iter()
        .rposition(|l| starts(l, CLOSE))
        .filter(|close| *close > open)
        .ok_or_else(|| ParseError::new("The picture needs \\end{tikzpicture}.").at(lines.len()))?;
    let mut raw: Vec<RawBlock> = Vec::new();
    // an opening line with options, or anything before it, stands in for the one this studio writes
    if open > 0 || lines[open].trim_end_matches(['\n', '\r']) != OPEN {
        for line in &lines[..=open] {
            keep(&mut raw, BEFORE, line);
        }
    }
    let mut model = FlowModel::default();
    let mut anchor = String::new();
    for line in &lines[open + 1..close] {
        let text = line.trim_end_matches(['\n', '\r']);
        if let Some(read) = read_box(text, current.as_ref())
            && box_line(&read) == text
            && model.find(&read.id).is_none()
        {
            anchor.clone_from(&read.id);
            model.boxes.push(read);
            continue;
        }
        let id = format!("e{}", model.links.len() + 1);
        if let Some(read) = read_links(text, &id, current.as_ref())
            .into_iter()
            .find(|link| link_line(link, &model).as_deref() == Some(text))
        {
            anchor.clone_from(&read.id);
            model.links.push(read);
            continue;
        }
        keep(&mut raw, &anchor, line);
    }
    if lines[close].trim_end_matches(['\n', '\r']) != CLOSE {
        // the closing line never changes, so anything else on it isn't ours to rewrite
        return Err(ParseError::new("\\end{tikzpicture} needs a line of its own.").at(close + 1));
    }
    for line in &lines[close + 1..] {
        keep(&mut raw, AFTER, line);
    }
    Ok(Parsed {
        model: json!({
            "boxes": model.boxes.iter().map(box_json).collect::<Vec<_>>(),
            "links": model.links.iter().map(link_json).collect::<Vec<_>>(),
        }),
        style: None,
        raw,
    })
}
