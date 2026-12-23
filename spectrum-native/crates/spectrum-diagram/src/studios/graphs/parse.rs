//! A flowchart's TikZ read back onto the canvas (N21). Each line is read as a box or an arrow and
//! then written again: only a line that comes back as it was typed, spaces between its words aside,
//! is taken as the drawing's, so nothing it says is ever quietly rewritten. Every other line is kept
//! verbatim, after the element it followed.

mod edge;
pub(super) mod spacing;

use self::edge::Edges;
use self::spacing::settled;
use super::geometry::{MATHS_SHAPES, ROUND_SHAPES, drawing_order};
use super::kept::keep_indent;
use super::model::{CM_PER_UNIT, FlowBox, FlowModel, Side, box_json, link_json, new_shape, plain};
use super::tikz::{AFTER, BEFORE, CLOSE, OPEN, box_lines, colour_of, compass, num, text_of};
use crate::i18n::t;
use crate::studio::{Anchor, ParseError, Parsed, RawBlock};
use regex::Regex;
use serde_json::{Value, json};
use spectrum_ui::i18n::diagram::graphs::Key as K;
use std::sync::LazyLock;

/// Splits a node's or path's options at the commas outside braces.
fn options(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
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
#[allow(
    clippy::too_many_lines,
    reason = "decodes the node options in writer order"
)]
fn read_node<'a>(line: &'a str, current: Option<&FlowModel>) -> Option<(FlowBox, &'a str)> {
    static NODE: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"^\\node\[(.*)\] \(([\w-]+)\) at \((-?[0-9.]+),(-?[0-9.]+)\) \{(.*)\};$").ok()
    });
    let found = NODE.as_ref()?.captures(line)?;
    let options = options(&found[1]);
    let id = found[2].to_owned();
    let (cx, cy): (f64, f64) = (found[3].parse().ok()?, found[4].parse().ok()?);
    let written = found.get(5)?.as_str();
    let was = current.and_then(|m| m.find(&id));
    let has = |name: &str| options.contains(&name);
    let drawn = options
        .iter()
        .any(|o| *o == "draw" || o.starts_with("draw="));
    let find = |key: &str| options.iter().find_map(|o| o.strip_prefix(key));
    let caption = find("label={[anchor=north west]north west:{").and_then(|t| t.strip_suffix("}}"));
    let repeat = find(r"label={east:{$\times ").and_then(|t| t.strip_suffix("$}}"));
    let below = find("label={below:{").and_then(|t| t.strip_suffix("}}"));
    let shape = if has("state") {
        if has("accepting") {
            "accepting"
        } else {
            "state"
        }
    } else if has("cylinder") {
        "cylinder"
    } else if has("tape") {
        "document"
    } else if has("minimum size=1.2mm") {
        "takeoff"
    } else if has("inner sep=0pt") && has("circle") {
        "operator"
    } else if caption.is_some() || repeat.is_some() {
        "container"
    } else if below.is_some() {
        "stack"
    } else if has("diamond") {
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
            if was.is_some_and(|b| b.shape == "container") {
                "container"
            } else {
                "rounded"
            }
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
    let (w, h) = if plain(shape) || shape == "takeoff" {
        // code doesn't say a label's size: as it was, or a new one's
        was.map_or_else(|| (new_shape(shape).0, new_shape(shape).1), |b| (b.w, b.h))
    } else if ROUND_SHAPES.contains(&shape) {
        let size = options.iter().find_map(|o| cm(o, "minimum size="))? / CM_PER_UNIT;
        match was {
            Some(b) if num(b.w.min(b.h) * CM_PER_UNIT) == num(size * CM_PER_UNIT) => (b.w, b.h),
            _ => (size, size),
        }
    } else {
        (
            options.iter().find_map(|o| cm(o, "minimum width="))? / CM_PER_UNIT,
            options.iter().find_map(|o| cm(o, "minimum height="))? / CM_PER_UNIT,
        )
    };
    let colour = |key: &str| find(key).and_then(colour_of);
    let text = if MATHS_SHAPES.contains(&shape) {
        strip_maths(written).to_owned()
    } else if let Some(caption) = caption.or(below) {
        text_of(caption)
    } else {
        multiline(written)
    };
    let (x, y) = was
        .filter(|b| {
            num((b.x + b.w / 2.) * CM_PER_UNIT) == found[3]
                && num(-(b.y + b.h / 2.) * CM_PER_UNIT) == found[4]
                && num(b.w) == num(w)
                && num(b.h) == num(h)
        })
        .map_or(
            (cx / CM_PER_UNIT - w / 2., -cy / CM_PER_UNIT - h / 2.),
            |b| (b.x, b.y),
        );
    Some((
        FlowBox {
            id,
            shape: shape.to_owned(),
            x,
            y,
            w,
            h,
            text,
            fill: if shape == "takeoff" {
                None
            } else {
                colour("fill=")
            },
            stroke: colour(match shape {
                "takeoff" => "fill=",
                _ if plain(shape) => "text=",
                _ => "draw=",
            }),
            dash: DASHES.iter().find(|d| has(d)).map(|d| (*d).to_owned()),
            width: find("line width=").and_then(|w| w.strip_suffix("pt")?.parse().ok()),
            wrap: find("text width=").is_some(),
            initial: find("initial where=")
                .and_then(|at| Side::ALL.into_iter().find(|s| compass(*s) == at)),
            cells: None,
            repeat: repeat.map(str::to_owned),
            dir: None,
        },
        written,
    ))
}

fn strip_maths(text: &str) -> &str {
    text.strip_prefix('$')
        .and_then(|s| s.strip_suffix('$'))
        .unwrap_or(text)
}

fn multiline(written: &str) -> String {
    written
        .split(" \\\\ ")
        .map(text_of)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A draw primitive's options, if it has the expected suffix.
fn primitive<'a>(line: &'a str, suffix: &str) -> Option<Vec<&'a str>> {
    let line = line.strip_prefix("\\draw")?.strip_suffix(suffix)?;
    if let Some(rest) = line.strip_prefix('[') {
        return Some(options(rest.split_once("] ")?.0));
    }
    line.starts_with(" (").then(Vec::new)
}

fn matches_box(b: &FlowBox, lines: &[&str]) -> Option<usize> {
    let written = box_lines(b);
    written
        .iter()
        .zip(lines.get(..written.len())?)
        .all(|(a, b)| a == b)
        .then_some(written.len())
}

/// Read a node together with the adjacent outline, dividers or title band belonging to it.
fn read_box(lines: &[&str], current: Option<&FlowModel>) -> Option<(FlowBox, usize)> {
    let first = *lines.first()?;
    if let Some(look) = primitive(first, " -- cycle;") {
        let (node, written) = read_node(lines.get(1)?, current)?;
        let was = current.and_then(|m| m.find(&node.id));
        let colour = |key: &str| {
            look.iter()
                .find_map(|o| o.strip_prefix(key))
                .and_then(colour_of)
        };
        for (shape, dir) in [("manualInput", None), ("offPage", None), ("gain", None)]
            .into_iter()
            .chain(Side::ALL.into_iter().map(|s| ("gain", Some(s))))
        {
            let mut b = node.clone();
            b.shape = shape.into();
            b.dir = dir;
            if shape == "gain" {
                strip_maths(written).clone_into(&mut b.text);
            }
            b.stroke = colour("draw=");
            b.fill = colour("fill=");
            b.dash = DASHES
                .iter()
                .find(|d| look.contains(d))
                .map(|d| (*d).to_owned());
            b.width = look
                .iter()
                .find_map(|o| o.strip_prefix("line width="))
                .and_then(|w| w.strip_suffix("pt")?.parse().ok());
            if let Some(n) = matches_box(&b, lines) {
                if let Some(was) =
                    was.filter(|old| old.shape == b.shape && matches_box(old, lines) == Some(n))
                {
                    return Some((was.clone(), n));
                }
                return Some((b, n));
            }
        }
        return None;
    }
    let (mut b, _) = read_node(first, current)?;
    let was = current.and_then(|m| m.find(&b.id));
    let prior = was.and_then(|old| Some((old, matches_box(old, lines)?)));
    let retain = |b: FlowBox, n| match prior {
        Some((old, count)) if count >= n => (old.clone(), count),
        _ => (b, n),
    };
    if matches!(b.shape.as_str(), "rectangle" | "stack") {
        if b.shape == "rectangle" && b.text.is_empty() {
            let mut lane = b.clone();
            lane.shape = "swimlane".into();
            for dir in [
                None,
                Some(Side::Bottom),
                Some(Side::Left),
                Some(Side::Right),
            ] {
                lane.dir = dir;
                if let Some(title) = lines
                    .get(2)
                    .and_then(|l| l.strip_prefix("\\node["))
                    .and_then(|l| l.split_once(") {"))
                    .and_then(|(_, t)| t.strip_suffix("};"))
                {
                    lane.text = multiline(title);
                    if let Some(n) = matches_box(&lane, lines) {
                        return Some(retain(lane, n));
                    }
                    lane.text.clear();
                }
                if let Some(n) = matches_box(&lane, lines) {
                    return Some(retain(lane, n));
                }
            }
        }
        // A stack's dividers are contiguous horizontal draw commands at equal intervals.
        let max = lines[1..]
            .iter()
            .take(9_999)
            .take_while(|l| {
                let Some((start, end)) = l.split_once(" -- ") else {
                    return false;
                };
                let Some((x, y)) = start
                    .rsplit_once('(')
                    .and_then(|p| p.1.strip_suffix(')'))
                    .and_then(|p| p.split_once(','))
                else {
                    return false;
                };
                x == num(b.x * CM_PER_UNIT)
                    && end == format!("({},{y});", num((b.x + b.w) * CM_PER_UNIT))
            })
            .count()
            + 1;
        let mut stack = b.clone();
        stack.shape = "stack".into();
        for cells in (1..=max.min(10_000)).rev() {
            if cells == 1 && b.shape != "stack" && was.is_none_or(|old| old.shape != "stack") {
                continue;
            }
            stack.cells = Some(f64::from(u32::try_from(cells).ok()?));
            if let Some(n) = matches_box(&stack, lines) {
                return Some(retain(stack, n));
            }
        }
    }
    let n = matches_box(&b, lines)?;
    // Source omits options such as explicit default direction and a takeoff's logical size.
    if let Some(old) = was.filter(|old| old.shape == b.shape) {
        b.dir = old.dir;
        if matches_box(&b, lines) != Some(n) {
            b.dir = None;
        }
    }
    Some(retain(b, n))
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

fn generated_command(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with(r"\node") || line.starts_with(r"\draw")
}

/// Keeps an element's lines as typed where they aren't, to the letter, what the studio writes.
fn keep_typed(raw: &mut Vec<RawBlock>, id: &str, typed: &[&str], written: &[&str]) {
    let same = |(typed, written): (&&str, &&str)| typed.trim_end_matches(['\n', '\r']) == *written;
    if !typed.iter().zip(written).all(same) {
        raw.push(RawBlock {
            anchor: Anchor::As(id.to_owned()),
            text: typed.concat(),
        });
    }
}

/// Whether the picture has a box written the way this studio writes one.
pub(super) fn looks_like_a_flowchart(picture: &str) -> bool {
    let lines = picture.lines().filter(|l| generated_command(l));
    let lines: Vec<String> = lines.map(settled).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    (0..lines.len()).any(|i| read_box(&lines[i..], None).is_some())
}

pub(super) fn parse(picture: &str, current: Option<&Value>) -> Result<Parsed, ParseError> {
    let current = current.and_then(|m| FlowModel::read(m).ok());
    if let Some(line) = unbalanced(picture) {
        return Err(ParseError::new(t(K::BraceOpen)).at(line));
    }
    let lines: Vec<&str> = picture.split_inclusive('\n').collect();
    let starts = |line: &&str, with: &str| line.trim_start().starts_with(with);
    let open = lines
        .iter()
        .position(|l| starts(l, OPEN))
        .ok_or_else(|| ParseError::new(t(K::NeedsBegin)))?;
    let close = lines
        .iter()
        .rposition(|l| starts(l, CLOSE))
        .filter(|close| *close > open)
        .ok_or_else(|| ParseError::new(t(K::NeedsEnd)).at(lines.len()))?;
    let mut raw: Vec<RawBlock> = Vec::new();
    // an opening line with options, or anything before it, stands in for the one this studio writes
    if open == 0 && lines[open].trim() == OPEN {
        keep_indent(&mut raw, BEFORE, lines[open], OPEN);
    } else {
        for line in &lines[..=open] {
            keep(&mut raw, BEFORE, line);
        }
    }
    let mut model = FlowModel::default();
    let mut edges = Edges::new(current.as_ref());
    let mut anchor = String::new();
    let body = &lines[open + 1..close];
    let (indices, written): (Vec<_>, Vec<_>) = body
        .iter()
        .enumerate()
        .filter(|(_, line)| generated_command(line))
        .map(|(i, line)| (i, settled(line)))
        .unzip();
    let candidates: Vec<&str> = written.iter().map(String::as_str).collect();
    let mut next = 0;
    let mut i = 0;
    while i < body.len() {
        if indices.get(next) == Some(&i) {
            if let Some((read, count)) = read_box(&candidates[next..], current.as_ref())
                && model.find(&read.id).is_none()
            {
                anchor.clone_from(&read.id);
                let own: Vec<&str> = indices[next..next + count]
                    .iter()
                    .map(|i| body[*i])
                    .collect();
                keep_typed(&mut raw, &read.id, &own, &candidates[next..next + count]);
                for (step, pair) in indices[next..next + count].windows(2).enumerate() {
                    let key = format!("{}@{}", read.id, step + 1);
                    for raw_line in &body[pair[0] + 1..pair[1]] {
                        keep(&mut raw, &key, raw_line);
                    }
                }
                model.boxes.push(read);
                next += count;
                i = indices[next - 1] + 1;
                continue;
            }
            if let Some(read) = edges.read(candidates[next], &model) {
                anchor.clone_from(&read.id);
                keep_typed(&mut raw, &read.id, &body[i..=i], &candidates[next..=next]);
                model.links.push(read);
            } else {
                keep(&mut raw, &anchor, body[i]);
            }
            next += 1;
        } else {
            keep(&mut raw, &anchor, body[i]);
        }
        i += 1;
    }
    if let Some(current) = &current {
        // Preserve saved model order when the code has the writer's same layer order.
        let ordered = drawing_order(&current.boxes);
        if model
            .boxes
            .iter()
            .map(|b| &b.id)
            .eq(ordered.iter().map(|b| &b.id))
        {
            model
                .boxes
                .sort_by_key(|b| current.boxes.iter().position(|old| old.id == b.id));
        }
    }
    if lines[close].trim() != CLOSE {
        // the closing line never changes, so anything else on it isn't ours to rewrite
        return Err(ParseError::new(t(K::EndOwnLine)).at(close + 1));
    }
    keep_indent(&mut raw, AFTER, lines[close], CLOSE);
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
