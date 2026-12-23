//! A fletcher diagram read back onto the canvas: each line is read as a box or an arrow and then
//! written again, and only a line that comes back as it was typed, spaces between its words aside,
//! is taken as the drawing's, so nothing it says is quietly rewritten. Every other line is kept
//! verbatim after the element it followed (N21), as the TikZ parser does.

mod node;
mod pieces;

use self::node::read_node;
use self::pieces::{option, options_of, point, settled, split_top_level, stroke_style};
use super::super::geometry::BEND;
use super::super::kept::keep_indent;
use super::super::model::{FlowModel, Link, Side, next_id};
use super::text::unescape_content;
use super::{
    AFTER, BEFORE, CLOSE, NODE_STROKE, OPEN, OPTIONS, box_json, edge_lines, edge_lines_as,
    fletcher_for, header, link_json, node_lines, paint,
};
use crate::format::Drawing;
use crate::i18n::t;
use crate::studio::{Anchor, ParseError, Parsed, RawBlock};
use crate::studios::kit::spaceless;
use serde_json::json;
use spectrum_ui::i18n::diagram::graphs::Key as K;

/// A line with its line break taken off.
fn line_of(line: &str) -> &str {
    line.trim_end_matches(['\n', '\r'])
}

/// An element's own words, without the indent it sits at or spaces after it.
pub(super) fn element_line(line: &str) -> &str {
    line_of(line).trim()
}

/// The fletcher version the picture's import line loads, so its boxes are read as they were
/// written (0.5.5 knows no cylinder).
fn import_version(line: &str) -> Option<String> {
    let rest = line
        .trim_start()
        .strip_prefix("#import \"@preview/fletcher:")?;
    let version = rest.split('"').next()?;
    (!version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .then(|| version.to_owned())
}

/// The line opens a node or an edge, whatever it says.
fn starts_element(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("node(") || line.starts_with("edge(")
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

/// Keeps an element's lines as typed where they aren't, to the letter, what the studio writes.
fn keep_typed(raw: &mut Vec<RawBlock>, id: &str, typed: &[&str], written: &[String]) {
    let same = |(typed, own): (&&str, &String)| line_of(typed) == format!("  {own},");
    if !typed.iter().zip(written).all(same) {
        raw.push(RawBlock {
            anchor: Anchor::As(id.to_owned()),
            text: typed.concat(),
        });
    }
}

/// A colour read back, as the drawing had it: `red!20` where the code has what it works out to.
fn as_it_was(read: Option<String>, was: Option<&String>) -> Option<String> {
    match (&read, was) {
        (Some(read), Some(was)) if paint(was) == paint(read) => Some(was.clone()),
        _ => read,
    }
}

pub fn parse(picture: &str, current: Option<&Drawing>) -> Result<Parsed, ParseError> {
    let current = current
        .map(Drawing::model)
        .and_then(|model| FlowModel::read(model).ok());
    let lines: Vec<&str> = picture.split_inclusive('\n').collect();
    let open = lines
        .iter()
        .position(|line| line_of(line).trim() == OPEN)
        .ok_or_else(|| ParseError::new(t(K::NeedsDiagram)))?;
    let close = lines
        .iter()
        .rposition(|line| line_of(line).trim() == CLOSE)
        .filter(|close| *close > open)
        .ok_or_else(|| ParseError::new(t(K::NeedsClosing)).at(lines.len()))?;
    let version = lines[..open]
        .iter()
        .find_map(|line| import_version(line_of(line)))
        .unwrap_or_else(|| fletcher_for("").to_owned());
    let mut raw: Vec<RawBlock> = Vec::new();
    // imports, a page set-up or a comment of the user's stay as they are
    if lines[..open].concat() != header(&version) {
        for line in &lines[..open] {
            keep(&mut raw, BEFORE, line);
        }
    }
    keep_indent(&mut raw, BEFORE, lines[open], OPEN);
    // a diagram's own options (a node stroke, a spacing) replace the one this studio writes
    let mut at = open + 1;
    let mut options = String::new();
    if at < close && lines[at].trim() != NODE_STROKE.trim() {
        while at < close && !starts_element(line_of(lines[at])) {
            options.push_str(lines[at]);
            at += 1;
        }
    } else if at < close {
        keep_indent(&mut raw, OPTIONS, lines[at], NODE_STROKE);
        at += 1;
    }
    if !options.is_empty() {
        raw.push(RawBlock {
            anchor: Anchor::In(OPTIONS.to_owned()),
            text: options,
        });
    }
    let mut model = FlowModel::default();
    let mut anchor = String::new();
    while at < close {
        if let Some((b, used)) = read_node(&lines[at..close], &version, current.as_ref()) {
            let written = node_lines(&b, &version);
            keep_typed(&mut raw, &b.id, &lines[at..at + used], &written);
            anchor.clone_from(&b.id);
            model.boxes.push(b);
            at += used;
            continue;
        }
        if let Some((link, used)) = read_edge(&lines[at..close], &model, current.as_ref()) {
            anchor.clone_from(&link.id);
            model.links.push(link);
            let written = model.links.last().map(|link| edge_lines(link, &model));
            let typed = &lines[at..at + used];
            keep_typed(&mut raw, &anchor, typed, &written.unwrap_or_default());
            at += used;
            continue;
        }
        keep(&mut raw, &anchor, lines[at]);
        at += 1;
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

/// Whether these written lines are the ones the file has.
pub(super) fn reads_back(lines: &[String], group: &[&str]) -> bool {
    !lines.is_empty()
        && lines.len() <= group.len()
        && lines.iter().enumerate().all(|(i, line)| {
            let typed = element_line(group[i]);
            let typed = typed.strip_suffix(',').unwrap_or(typed);
            let [typed, own] = [typed, line].map(|l| spaceless(&settled(&format!("{l},"))));
            typed == own
        })
}

// ─── edges ───

/// An edge read from its line, before its sides and sign are settled.
struct EdgeDraft {
    from: String,
    to: String,
    dash: Option<String>,
    heads: String,
    route: String,
    label: Option<String>,
    label_side: Option<String>,
    label_pos: Option<f64>,
    stroke: Option<String>,
    width: Option<f64>,
}

impl EdgeDraft {
    fn read(line: &str) -> Option<Self> {
        let inner = line.strip_prefix("edge(")?.strip_suffix("),")?;
        let args = split_top_level(inner);
        let ids: Vec<(usize, String)> = args
            .iter()
            .enumerate()
            .filter_map(|(i, arg)| {
                let name = arg.strip_prefix('<')?.strip_suffix('>')?;
                // the side it leaves by is found by writing the arrow again
                let id = name.split_once('.').map_or(name, |(id, _)| id);
                (!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
                    .then(|| (i, id.to_owned()))
            })
            .collect();
        if ids.len() < 2 {
            return None;
        }
        let (first, last) = (ids[0].0, ids[ids.len() - 1].0);
        let marks_at = first.max(last) + 1;
        let marks = args.get(marks_at)?.strip_prefix('"')?.strip_suffix('"')?;
        let heads = match (marks.starts_with('<'), marks.ends_with('>')) {
            (true, true) => "both",
            (true, false) => "start",
            (false, true) => "end",
            (false, false) => "none",
        }
        .to_owned();
        let trimmed = marks.strip_prefix('<').unwrap_or(marks);
        let inner_marks = trimmed.strip_suffix('>').unwrap_or(trimmed);
        let dash = match inner_marks {
            "--" => Some("dashed".to_owned()),
            ".." => Some("dotted".to_owned()),
            "-" => None,
            _ => return None,
        };
        let via: Vec<(f64, f64)> = args[first + 1..last]
            .iter()
            .map(|arg| point(arg))
            .collect::<Option<Vec<_>>>()?;
        let options = options_of(&args[marks_at + 1..]);
        let route = if ids[0].1 == ids[ids.len() - 1].1 {
            "straight".to_owned()
        } else if !via.is_empty() {
            "angled".to_owned()
        } else {
            match option(&options, "bend") {
                Some(bend) if bend == format!("{BEND}deg") => "bend",
                Some(_) => "curved",
                None => "straight",
            }
            .to_owned()
        };
        let label = option(&options, "label").and_then(|expr| {
            let expr = expr.trim();
            let inner = expr.strip_prefix('[')?.strip_suffix(']')?;
            Some(unescape_content(inner))
        });
        let label_side = option(&options, "label-side").map(|side| match side {
            "center" => "on",
            "left" => "left",
            "right" => "right",
            other => other,
        });
        let label_pos = option(&options, "label-pos").and_then(|pos| pos.parse().ok());
        let (stroke, width) = match option(&options, "stroke") {
            Some(value) => {
                let (colour, width, _) = stroke_style(value)?;
                (colour, width)
            }
            None => (None, None),
        };
        Some(Self {
            from: ids[0].1.clone(),
            to: ids[ids.len() - 1].1.clone(),
            dash,
            heads,
            route,
            label: label.filter(|l| !l.trim().is_empty()),
            label_side: label_side.map(str::to_owned),
            label_pos,
            stroke,
            width,
        })
    }

    fn is_loop(&self) -> bool {
        self.from == self.to
    }

    /// The side a loop leaves and comes back by, from its `loop-angle`.
    fn loop_sides(line: &str) -> Vec<(Side, Side)> {
        let angle = line
            .split("loop-angle: ")
            .nth(1)
            .and_then(|rest| rest.split("deg").next()?.trim().parse::<i32>().ok());
        let side = match angle {
            Some(90) => Side::Top,
            Some(0) => Side::Right,
            Some(-90) => Side::Bottom,
            Some(180) => Side::Left,
            _ => return Vec::new(),
        };
        vec![(side, side)]
    }

    /// The sign a summing junction's second edge carries, when the next line is one.
    fn sign_of(group: &[&str]) -> Option<char> {
        let line = element_line(group.get(1)?);
        if !line.starts_with("edge(")
            || !line.contains("stroke: none")
            || !line.contains("label-side: left")
        {
            return None;
        }
        if line.contains("label: [$+$]") {
            Some('+')
        } else if line.contains("label: [$-$]") {
            Some('-')
        } else {
            None
        }
    }
}

fn read_edge(
    group: &[&str],
    model: &FlowModel,
    current: Option<&FlowModel>,
) -> Option<(Link, usize)> {
    let line = &settled(element_line(group[0]));
    if !line.starts_with("edge(") {
        return None;
    }
    let draft = EdgeDraft::read(line)?;
    let mut was = current.and_then(|m| {
        m.links
            .iter()
            .find(|l| l.from == draft.from && l.to == draft.to && l.route == draft.route)
    });
    // a loop's route isn't in its code (fletcher has one loop shape): the drawing's keeps it
    if draft.is_loop() && was.is_none() {
        was = current.and_then(|m| {
            m.links
                .iter()
                .find(|l| l.from == draft.from && l.to == draft.to)
        });
    }
    let route = if draft.is_loop() {
        was.map_or_else(|| draft.route.clone(), |l| l.route.clone())
    } else {
        draft.route.clone()
    };
    let id = was
        .filter(|l| !model.links.iter().any(|known| known.id == l.id))
        .map_or_else(
            || next_id("e", model.links.iter().map(|l| l.id.as_str())),
            |l| l.id.clone(),
        );
    let mut sides: Vec<(Side, Side)> = Vec::new();
    if let Some(was) = was {
        sides.push((was.from_side, was.to_side));
    }
    if draft.is_loop() {
        sides.extend(EdgeDraft::loop_sides(line));
        sides.extend(Side::ALL.map(|side| (side, side)));
    } else {
        if let (Some(from), Some(to)) = (model.find(&draft.from), model.find(&draft.to)) {
            let (a, b) = super::super::model::facing(from, to);
            sides.push((a, b));
        }
        for from_side in Side::ALL {
            for to_side in Side::ALL {
                sides.push((from_side, to_side));
            }
        }
    }
    let sign = if EdgeDraft::sign_of(group).is_some() {
        let mut signs = Vec::new();
        if let Some(was) = was.and_then(|l| l.sign.as_deref()) {
            signs.push(Some(was.to_owned()));
        }
        signs.extend([Some("+".to_owned()), Some("-".to_owned())]);
        signs
    } else {
        vec![None]
    };
    // on the line is where a label is unless it says otherwise: the drawing's own word for it stays
    let label_side = (draft.label_side.clone())
        .filter(|side| side != "on")
        .or_else(|| {
            was.and_then(|l| l.label_side.clone())
                .filter(|side| side == "on")
        });
    let mut seen: Vec<(Side, Side)> = Vec::new();
    sides.retain(|pair| {
        let new = !seen.contains(pair);
        seen.push(*pair);
        new
    });
    for old in [false, true] {
        for &(from_side, to_side) in &sides {
            for sign in &sign {
                let candidate = Link {
                    id: id.clone(),
                    from: draft.from.clone(),
                    to: draft.to.clone(),
                    from_side,
                    to_side,
                    route: route.clone(),
                    heads: draft.heads.clone(),
                    label: draft.label.clone(),
                    stroke: as_it_was(draft.stroke.clone(), was.and_then(|l| l.stroke.as_ref())),
                    dash: draft.dash.clone(),
                    width: draft.width,
                    label_side: label_side.clone(),
                    label_pos: draft.label_pos,
                    sign: sign.clone(),
                };
                let lines = edge_lines_as(&candidate, model, old);
                if reads_back(&lines, group) {
                    return Some((candidate, lines.len()));
                }
            }
        }
    }
    None
}
