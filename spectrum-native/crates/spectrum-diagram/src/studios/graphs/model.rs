//! The flowchart model 2.8's TikZ mode saves (`backend/src/latex/flowchart.js`, `modes/tikz/code.ts`):
//! boxes and the arrows between them, in grid units of 0.25 cm, y down. Read here into plain
//! structs; edits go straight into the drawing's JSON so keys this build doesn't know stay.

use crate::scene::Pt;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

pub(super) const CM_PER_UNIT: f64 = 0.25;

/// Every shape 2.8's flowchart mode knows, as the palette and inspector name them.
pub(super) const SHAPES: [(&str, &str); 22] = [
    ("rectangle", "Process"),
    ("rounded", "Rounded"),
    ("diamond", "Decision"),
    ("terminal", "Terminal"),
    ("parallelogram", "Input / output"),
    ("trapezium", "Manual step"),
    ("circle", "Connector"),
    ("ellipse", "Ellipse"),
    ("text", "Text"),
    ("maths", "Maths"),
    ("state", "State"),
    ("accepting", "Accepting state"),
    ("cylinder", "Cylinder"),
    ("document", "Document"),
    ("operator", "Operator"),
    ("stack", "Stack"),
    ("container", "Container"),
    ("manualInput", "Manual input"),
    ("offPage", "Off-page"),
    ("gain", "Gain"),
    ("takeoff", "Takeoff"),
    ("swimlane", "Swimlane"),
];

/// The shapes fletcher can write (2.8's `FLETCHER_SHAPES`): it has no document or stack of its own,
/// and reads both back as a plain rectangle.
pub(super) const FLETCHER_SHAPES: [&str; 20] = [
    "rectangle",
    "rounded",
    "circle",
    "ellipse",
    "diamond",
    "parallelogram",
    "text",
    "maths",
    "state",
    "accepting",
    "cylinder",
    "trapezium",
    "operator",
    "container",
    "terminal",
    "manualInput",
    "offPage",
    "gain",
    "takeoff",
    "swimlane",
];

/// A new shape's size in grid units, and its text (2.8's `NEW`, `modes/tikz/code.ts`). Every size
/// even, so each box's centre is on the grid as its corner is, and an arrow between two boxes in line
/// is straight.
pub(super) fn new_shape(shape: &str) -> (f64, f64, &'static str) {
    match shape {
        "circle" => (6., 6., ""),
        "ellipse" | "diamond" => (8., 6., "Text"),
        "text" => (6., 2., "Text"),
        "maths" => (6., 2., "x^2"),
        "state" => (6., 6., "q_0"),
        "accepting" => (6., 6., "q_1"),
        "cylinder" => (6., 6., "Data"),
        "document" => (8., 6., "Report"),
        "operator" => (4., 4., "+"),
        "stack" => (4., 8., ""),
        "container" => (20., 14., "Block"),
        "terminal" => (8., 4., "Start"),
        "manualInput" => (8., 4., "Input"),
        "offPage" => (4., 4., "A"),
        "gain" => (6., 6., "K"),
        "takeoff" => (2., 2., ""),
        "swimlane" => (16., 24., "Lane"),
        _ => (8., 4., "Text"),
    }
}

/// Shapes drawn as their text alone, without a box.
pub(super) fn plain(shape: &str) -> bool {
    matches!(shape, "text" | "maths")
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(super) struct FlowBox {
    pub id: String,
    pub shape: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub text: String,
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub dash: Option<String>,
    pub width: Option<f64>,
    #[serde(default)]
    pub wrap: bool,
    /// What only 2.8's other shapes use: a state's start arrow, a stack's cells, a container's ×N,
    /// a gain's tip or a swimlane's band side.
    pub initial: Option<Side>,
    pub cells: Option<f64>,
    pub repeat: Option<String>,
    pub dir: Option<Side>,
}

impl FlowBox {
    /// Where a side's anchor is, in grid units; a takeoff point's are all its centre, as the dot is
    /// that small (2.8's `anchorOf`).
    pub fn anchor(&self, side: Side) -> (f64, f64) {
        if self.shape == "takeoff" {
            return (self.x + self.w / 2., self.y + self.h / 2.);
        }
        let (dx, dy) = side.direction();
        (
            self.x + self.w * (1. + dx) / 2.,
            self.y + self.h * (1. + dy) / 2.,
        )
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub(super) enum Side {
    #[serde(rename = "t")]
    Top,
    #[serde(rename = "r")]
    Right,
    #[serde(rename = "b")]
    Bottom,
    #[serde(rename = "l")]
    Left,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Top, Self::Right, Self::Bottom, Self::Left];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Top => "t",
            Self::Right => "r",
            Self::Bottom => "b",
            Self::Left => "l",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    pub const fn anchor(self) -> &'static str {
        match self {
            Self::Top => "north",
            Self::Right => "east",
            Self::Bottom => "south",
            Self::Left => "west",
        }
    }

    pub fn from_anchor(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.anchor() == name)
    }

    /// The angle an arrow leaves or reaches the side at, as TikZ's `out` and `in`.
    pub const fn angle(self) -> u16 {
        match self {
            Self::Right => 0,
            Self::Top => 90,
            Self::Left => 180,
            Self::Bottom => 270,
        }
    }

    pub const fn direction(self) -> (f64, f64) {
        match self {
            Self::Right => (1., 0.),
            Self::Top => (0., -1.),
            Self::Left => (-1., 0.),
            Self::Bottom => (0., 1.),
        }
    }

    pub const fn horizontal(self) -> bool {
        matches!(self, Self::Right | Self::Left)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Link {
    pub id: String,
    pub from: String,
    pub to: String,
    pub from_side: Side,
    pub to_side: Side,
    /// Self-links loop regardless of their stored route (2.8 stores these as straight).
    pub route: String,
    /// `none`, `end`, `start` or `both`.
    pub heads: String,
    pub label: Option<String>,
    pub stroke: Option<String>,
    pub dash: Option<String>,
    pub width: Option<f64>,
    /// `left` or `right` of the way the arrow goes; none: on the line.
    pub label_side: Option<String>,
    pub label_pos: Option<f64>,
    pub sign: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub(super) struct FlowModel {
    pub boxes: Vec<FlowBox>,
    pub links: Vec<Link>,
}

impl FlowModel {
    pub fn read(model: &Value) -> Result<Self, String> {
        serde_json::from_value(model.clone()).map_err(|e| e.to_string())
    }

    pub fn find(&self, id: &str) -> Option<&FlowBox> {
        self.boxes.iter().find(|b| b.id == id)
    }

    /// Everything in it is something this build's TikZ writer draws.
    pub fn drawable(&self) -> bool {
        self.boxes
            .iter()
            .all(|b| SHAPES.iter().any(|(shape, _)| *shape == b.shape))
            && self.links.iter().all(|l| {
                matches!(
                    l.route.as_str(),
                    "straight" | "angled" | "curved" | "bend" | "loop"
                ) && matches!(l.heads.as_str(), "none" | "end" | "start" | "both")
            })
    }

    /// 2.8's `tikzIsNewer` and `tikzNeedsVersion5`: the file version the drawing needs.
    pub fn version(&self) -> u8 {
        const FIRST: [&str; 8] = [
            "rectangle",
            "rounded",
            "circle",
            "ellipse",
            "diamond",
            "parallelogram",
            "text",
            "maths",
        ];
        const SHAPES_25: [&str; 6] = [
            "terminal",
            "manualInput",
            "offPage",
            "gain",
            "takeoff",
            "swimlane",
        ];
        if self
            .boxes
            .iter()
            .any(|b| SHAPES_25.contains(&b.shape.as_str()) || b.dir.is_some())
            || self
                .links
                .iter()
                .any(|l| l.label_side.is_some() || l.label_pos.is_some() || l.sign.is_some())
        {
            5
        } else if self.boxes.iter().any(|b| {
            !FIRST.contains(&b.shape.as_str())
                || b.initial.is_some()
                || b.wrap
                || b.cells.is_some()
                || b.repeat.is_some()
        }) || self
            .links
            .iter()
            .any(|l| l.route == "bend" || l.from == l.to)
        {
            2
        } else {
            1
        }
    }
}

/// The corners a right-angled arrow turns at, in grid units (2.8's `corners`).
pub(super) fn corners(link: &Link, from: &FlowBox, to: &FlowBox) -> Vec<(f64, f64)> {
    let (ax, ay) = from.anchor(link.from_side);
    let (bx, by) = to.anchor(link.to_side);
    let (out, back) = (link.from_side, link.to_side);
    if out.horizontal() != back.horizontal() {
        return vec![if out.horizontal() { (bx, ay) } else { (ax, by) }];
    }
    if out.horizontal() {
        let mx = if out == back {
            if out == Side::Right {
                ax.max(bx) + 2.
            } else {
                ax.min(bx) - 2.
            }
        } else {
            f64::midpoint(ax, bx)
        };
        return vec![(mx, ay), (mx, by)];
    }
    let my = if out == back {
        if out == Side::Bottom {
            ay.max(by) + 2.
        } else {
            ay.min(by) - 2.
        }
    } else {
        f64::midpoint(ay, by)
    };
    vec![(ax, my), (bx, my)]
}

/// What a straight or right-angled arrow goes through, anchor to anchor, without a corner twice.
#[allow(clippy::float_cmp, reason = "grid points, as 2.8 compares them")]
pub(super) fn path_points(link: &Link, from: &FlowBox, to: &FlowBox) -> Vec<(f64, f64)> {
    let a = from.anchor(link.from_side);
    let b = to.anchor(link.to_side);
    let mut points = vec![a];
    if link.route == "angled" {
        for corner in corners(link, from, to) {
            if points.last() != Some(&corner) && corner != b {
                points.push(corner);
            }
        }
    }
    points.push(b);
    points
}

/// The control points of a curved arrow, as TikZ's `to[out=…, in=…]` places them (looseness 1).
pub(super) fn curve_controls(link: &Link, from: &FlowBox, to: &FlowBox) -> [(f64, f64); 2] {
    let (ax, ay) = from.anchor(link.from_side);
    let (bx, by) = to.anchor(link.to_side);
    let reach = 0.3915 * (bx - ax).hypot(by - ay);
    let (ox, oy) = link.from_side.direction();
    let (ix, iy) = link.to_side.direction();
    [
        (ax + ox * reach, ay + oy * reach),
        (bx + ix * reach, by + iy * reach),
    ]
}

/// Where a fraction `t` of the way along a polyline falls: the leg it's on and how far along that
/// leg (2.8's `along`).
pub(super) fn along(points: &[(f64, f64)], t: f64) -> (usize, f64) {
    let legs: Vec<f64> = points
        .windows(2)
        .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
        .collect();
    let mut left = legs.iter().sum::<f64>() * t;
    for (i, leg) in legs.iter().enumerate() {
        if left <= *leg || i == legs.len() - 1 {
            return (
                i,
                if *leg == 0. {
                    0.5
                } else {
                    (left / leg).min(1.)
                },
            );
        }
        left -= leg;
    }
    (0, 0.5)
}

// ─── edits, on the drawing's own JSON ───

pub(super) fn list<'a>(model: &'a mut Value, key: &str) -> Option<&'a mut Vec<Value>> {
    model.get_mut(key)?.as_array_mut()
}

pub(super) fn id_of(value: &Value) -> &str {
    value.get("id").and_then(Value::as_str).unwrap_or("")
}

/// The next free id with this prefix: n1, n2, …
pub(super) fn next_id<'a>(prefix: &str, taken: impl Iterator<Item = &'a str>) -> String {
    let highest = taken
        .filter_map(|id| id.strip_prefix(prefix)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("{prefix}{}", highest + 1)
}

pub(super) fn empty() -> Value {
    json!({ "boxes": [], "links": [] })
}

/// A new box of this shape centred on `at`, its corner on the grid; its id.
pub(super) fn place(model: &mut Value, shape: &str, at: Pt) -> Option<String> {
    let (w, h, text) = new_shape(shape);
    let boxes = list(model, "boxes")?;
    let id = next_id("n", boxes.iter().map(id_of));
    let corner = |centre: f32, size: f64| (f64::from(centre) - size / 2.).round();
    boxes.push(json!({
        "id": id, "shape": shape, "x": corner(at.x, w), "y": corner(at.y, h), "w": w, "h": h, "text": text
    }));
    Some(id)
}

/// The boxes named moved by (dx, dy) grid units.
pub(super) fn move_boxes(model: &mut Value, ids: &[String], dx: f64, dy: f64) -> bool {
    move_to(model, |b| {
        ids.contains(&b.id).then_some((b.x + dx, b.y + dy))
    })
}

/// Move boxes to their new corners. Children follow a moved holder unless they have a target
/// of their own. Test containment against positions before the move.
pub(super) fn move_to(model: &mut Value, target: impl Fn(&FlowBox) -> Option<(f64, f64)>) -> bool {
    let Ok(read) = FlowModel::read(model) else {
        return false;
    };
    let explicit: HashMap<_, _> = read
        .boxes
        .iter()
        .filter_map(|b| Some((b.id.as_str(), target(b)?)))
        .collect();
    let holders: Vec<_> = read
        .boxes
        .iter()
        .filter_map(|b| {
            let &(x, y) = explicit.get(b.id.as_str())?;
            let by = (x - b.x, y - b.y);
            (super::geometry::holds(&b.shape) && (by.0 != 0. || by.1 != 0.)).then_some((b, by))
        })
        .collect();
    let destinations: HashMap<_, _> = read
        .boxes
        .iter()
        .filter_map(|b| {
            if let Some(at) = explicit.get(b.id.as_str()) {
                return Some((b.id.as_str(), *at));
            }
            let (cx, cy) = (b.x + b.w / 2., b.y + b.h / 2.);
            let (_, (dx, dy)) = holders.iter().rev().find(|(parent, _)| {
                cx > parent.x
                    && cx < parent.x + parent.w
                    && cy > parent.y
                    && cy < parent.y + parent.h
            })?;
            Some((b.id.as_str(), (b.x + dx, b.y + dy)))
        })
        .collect();
    let Some(boxes) = list(model, "boxes") else {
        return false;
    };
    let mut moved = false;
    for item in boxes {
        if let Some(&(x, y)) = destinations.get(id_of(item)) {
            if item["x"]
                .as_f64()
                .is_some_and(|was| was.total_cmp(&x).is_ne())
            {
                item["x"] = json!(x);
                moved = true;
            }
            if item["y"]
                .as_f64()
                .is_some_and(|was| was.total_cmp(&y).is_ne())
            {
                item["y"] = json!(y);
                moved = true;
            }
        }
    }
    moved
}

/// The sides of two boxes that face each other, for an arrow between them (2.8's `facing`).
pub(super) fn facing(from: &FlowBox, to: &FlowBox) -> (Side, Side) {
    if from.id == to.id {
        return (Side::Top, Side::Top);
    }
    let dx = to.x + to.w / 2. - (from.x + from.w / 2.);
    let dy = to.y + to.h / 2. - (from.y + from.h / 2.);
    if dx.abs() >= dy.abs() {
        if dx >= 0. {
            (Side::Right, Side::Left)
        } else {
            (Side::Left, Side::Right)
        }
    } else if dy >= 0. {
        (Side::Bottom, Side::Top)
    } else {
        (Side::Top, Side::Bottom)
    }
}

/// Connect two ports, bending a pair of opposing arrows and keeping a loop on one side.
pub(super) fn connect(
    model: &mut Value,
    from: &str,
    to: &str,
    sides: (Side, Side),
) -> Option<String> {
    let links = list(model, "links")?;
    let id = next_id("e", links.iter().map(id_of));
    let mut paired = false;
    for link in links
        .iter_mut()
        .filter(|l| from != to && l["from"] == to && l["to"] == from)
    {
        paired = true;
        if link["route"] == "straight" {
            link["route"] = json!("bend");
        }
    }
    let end = if from == to { sides.0 } else { sides.1 };
    links.push(json!({
        "id": id, "from": from, "to": to, "fromSide": sides.0.id(), "toSide": end.id(),
        "route": if paired { "bend" } else { "straight" }, "heads": "end"
    }));
    Some(id)
}

/// The selected boxes, and the arrows between them (2.8's `copyTikz`).
pub(super) fn copy(model: &Value, ids: &[String]) -> Value {
    let picked = |key: &str, keep: &dyn Fn(&Value) -> bool| -> Vec<Value> {
        model
            .get(key)
            .and_then(Value::as_array)
            .map(|all| all.iter().filter(|v| keep(v)).cloned().collect())
            .unwrap_or_default()
    };
    let boxes = picked("boxes", &|b| ids.iter().any(|id| id == id_of(b)));
    let kept: Vec<&str> = boxes.iter().map(id_of).collect();
    let end = |l: &Value, key: &str| {
        l.get(key)
            .and_then(Value::as_str)
            .is_some_and(|id| kept.contains(&id))
    };
    let links = picked("links", &|l| end(l, "from") && end(l, "to"));
    json!({ "boxes": boxes, "links": links })
}

/// Copied boxes and arrows back in with new ids, 1 cm down and to the right; the new ids.
pub(super) fn paste(model: &mut Value, clip: &Value) -> Vec<String> {
    let Some(copied) = clip.get("boxes").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut renamed: Vec<(String, String)> = Vec::new();
    let Some(boxes) = list(model, "boxes") else {
        return Vec::new();
    };
    for item in copied {
        let id = next_id("n", boxes.iter().map(id_of));
        renamed.push((id_of(item).to_owned(), id.clone()));
        let mut item = item.clone();
        item["id"] = json!(id);
        for key in ["x", "y"] {
            if let Some(at) = item.get(key).and_then(Value::as_f64) {
                item[key] = json!(at + 4.);
            }
        }
        boxes.push(item);
    }
    let mut added: Vec<String> = renamed.iter().map(|(_, new)| new.clone()).collect();
    let new_id = |old: Option<&Value>| {
        let old = old?.as_str()?;
        renamed
            .iter()
            .find(|(o, _)| o == old)
            .map(|(_, n)| n.clone())
    };
    let Some(links) = list(model, "links") else {
        return added;
    };
    for link in clip
        .get("links")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (Some(from), Some(to)) = (new_id(link.get("from")), new_id(link.get("to"))) else {
            continue;
        };
        let id = next_id("e", links.iter().map(id_of));
        let mut link = link.clone();
        link["id"] = json!(id);
        link["from"] = json!(from);
        link["to"] = json!(to);
        links.push(link);
        added.push(id);
    }
    added
}

/// Without these boxes and arrows, nor the arrows left without an end (2.8's `removeTikz`).
pub(super) fn remove(model: &mut Value, ids: &[String]) -> bool {
    let gone = |v: &Value| ids.iter().any(|id| id == id_of(v));
    let before = |m: &Value, key: &str| m.get(key).and_then(Value::as_array).map_or(0, Vec::len);
    let count = before(model, "boxes") + before(model, "links");
    if let Some(boxes) = list(model, "boxes") {
        boxes.retain(|b| !gone(b));
    }
    let kept: Vec<String> = model
        .get("boxes")
        .and_then(Value::as_array)
        .map(|b| b.iter().map(|b| id_of(b).to_owned()).collect())
        .unwrap_or_default();
    if let Some(links) = list(model, "links") {
        let end = |l: &Value, key: &str| {
            l.get(key)
                .and_then(Value::as_str)
                .is_some_and(|id| kept.iter().any(|k| k == id))
        };
        links.retain(|l| !gone(l) && end(l, "from") && end(l, "to"));
    }
    before(model, "boxes") + before(model, "links") != count
}

/// One of a box's or an arrow's own keys set, or taken away with `None`.
pub(super) fn set(
    model: &mut Value,
    list_key: &str,
    id: &str,
    key: &str,
    value: Option<Value>,
) -> bool {
    let Some(item) = list(model, list_key)
        .and_then(|all| all.iter_mut().find(|v| id_of(v) == id))
        .and_then(Value::as_object_mut)
    else {
        return false;
    };
    match value {
        Some(value) => {
            item.insert(key.to_owned(), value);
        }
        None => {
            item.shift_remove(key);
        }
    }
    true
}

/// The model as JSON from what `parse` read: 2.8's key order, optional keys only when set.
pub(super) fn box_json(b: &FlowBox) -> Value {
    let mut map = Map::new();
    map.insert("id".into(), json!(b.id));
    map.insert("shape".into(), json!(b.shape));
    for (key, value) in [("x", b.x), ("y", b.y), ("w", b.w), ("h", b.h)] {
        map.insert(key.into(), json!(value));
    }
    map.insert("text".into(), json!(b.text));
    for (key, value) in [("fill", &b.fill), ("stroke", &b.stroke), ("dash", &b.dash)] {
        if let Some(value) = value {
            map.insert(key.into(), json!(value));
        }
    }
    if let Some(width) = b.width {
        map.insert("width".into(), json!(width));
    }
    if b.wrap {
        map.insert("wrap".into(), json!(true));
    }
    for (key, side) in [("initial", b.initial), ("dir", b.dir)] {
        if let Some(side) = side {
            map.insert(key.into(), json!(side.id()));
        }
    }
    if let Some(cells) = b.cells {
        map.insert("cells".into(), json!(cells));
    }
    if let Some(repeat) = &b.repeat {
        map.insert("repeat".into(), json!(repeat));
    }
    Value::Object(map)
}

pub(super) fn link_json(l: &Link) -> Value {
    let mut map = Map::new();
    for (key, value) in [("id", &l.id), ("from", &l.from), ("to", &l.to)] {
        map.insert(key.into(), json!(value));
    }
    map.insert("fromSide".into(), json!(l.from_side.id()));
    map.insert("toSide".into(), json!(l.to_side.id()));
    map.insert("route".into(), json!(l.route));
    map.insert("heads".into(), json!(l.heads));
    for (key, value) in [
        ("label", &l.label),
        ("stroke", &l.stroke),
        ("dash", &l.dash),
        ("labelSide", &l.label_side),
        ("sign", &l.sign),
    ] {
        if let Some(value) = value {
            map.insert(key.into(), json!(value));
        }
    }
    if let Some(width) = l.width {
        map.insert("width".into(), json!(width));
    }
    if let Some(pos) = l.label_pos {
        map.insert("labelPos".into(), json!(pos));
    }
    Value::Object(map)
}

/// Resize a box from a corner, keeping the opposite corner fixed.
pub(super) fn resize(model: &mut Value, id: &str, handle: &str, to: Pt) -> bool {
    let Ok(read) = FlowModel::read(model) else {
        return false;
    };
    let Some(node) = read.find(id) else {
        return false;
    };
    if !to.x.is_finite() || !to.y.is_finite() || !matches!(handle, "nw" | "ne" | "sw" | "se") {
        return false;
    }
    let west = handle.ends_with('w');
    let north = handle.starts_with('n');
    let extent = |start: f64, size: f64, tip: f32, near: bool| {
        let tip = f64::from(tip);
        let distance = if near {
            start + size - tip
        } else {
            tip - start
        };
        let new = (2. * crate::format::js_round(distance / 2.)).max(2.);
        (if near { start + size - new } else { start }, new)
    };
    let (x, w) = extent(node.x, node.w, to.x, west);
    let (y, h) = extent(node.y, node.h, to.y, north);
    let mut changed = false;
    for (field, value) in [("x", x), ("y", y), ("w", w), ("h", h)] {
        changed |= set(model, "boxes", id, field, Some(json!(value)));
    }
    changed
}
