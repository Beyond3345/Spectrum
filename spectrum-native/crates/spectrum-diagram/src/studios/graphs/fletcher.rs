//! Fletcher (a Typst package): the flowchart model written for Typst, line for line as 2.8 writes
//! it (`apps/backend/src/latex/flowchart.js`, `fletcherCode`), and read back the same way.
//!
//! Fletcher is the TikZ mode's boxes and arrows in Typst's markup: one model, one canvas, and only
//! the code its own. The import line follows the project's Typst version, so an older Typst gets a
//! fletcher it can load. Text is Typst content: the characters that would start markup are escaped,
//! while `$…$` maths is kept as maths. One grid unit is 0.25 cm, y down on the canvas and up in
//! Typst.

mod parse;
mod text;

#[cfg(test)]
mod tests;

use super::model::{CM_PER_UNIT, FlowBox, FlowModel, Link, Side, along, path_points, plain};
use crate::format::DiagramCode;
use crate::studio::{Anchor, RawBlock, StudioError};
use serde_json::{Map, Value, json};

pub use self::parse::parse;

/// The newest fletcher each Typst version supports, from the package's `typst.toml` (compiler).
const FLETCHER: [(&str, &str); 2] = [("0.13.0", "0.5.8"), ("0.12.0", "0.5.5")];

/// The fletcher version a Typst version can import; the built-in Typst's when nothing is pinned
/// (2.8's `fletcherFor`).
pub fn fletcher_for(typst_version: &str) -> &'static str {
    if typst_version.is_empty() {
        return FLETCHER[0].1;
    }
    FLETCHER
        .iter()
        .find(|(minimum, _)| at_least(typst_version, minimum))
        .map_or(FLETCHER[FLETCHER.len() - 1].1, |(_, version)| *version)
}

/// 2.8's `atLeast`: the first component that differs decides, a missing one is 0.
#[allow(clippy::float_cmp, reason = "2.8 compares version parts as numbers")]
fn at_least(version: &str, minimum: &str) -> bool {
    let components = |text: &str| -> Vec<f64> {
        text.split('.')
            .map(|part| part.parse::<f64>().unwrap_or(0.))
            .collect()
    };
    let version = if version.is_empty() { "0" } else { version };
    let (left, right) = (components(version), components(minimum));
    for i in 0..left.len().max(right.len()) {
        let (a, b) = (
            left.get(i).copied().unwrap_or(0.),
            right.get(i).copied().unwrap_or(0.),
        );
        if a != b {
            return a > b;
        }
    }
    true
}

/// Shapes whose text is maths, written without `$`.
pub(super) const MATHS_SHAPES: [&str; 5] = ["maths", "state", "accepting", "operator", "gain"];
/// Shapes as wide as they are tall.
const ROUND_SHAPES: [&str; 4] = ["circle", "state", "accepting", "operator"];

/// Shapes that can have a start arrow.
pub(super) fn state_shape(shape: &str) -> bool {
    shape == "state" || shape == "accepting"
}

/// Shapes that hold the boxes in them: drawn first, under them.
pub(super) fn holds(shape: &str) -> bool {
    shape == "container" || shape == "swimlane"
}

/// Shapes fletcher draws as its own: the document and the stack a plain box, as it has neither.
const FLETCHER_SHAPE: [(&str, &str); 19] = [
    ("rectangle", "rect"),
    ("rounded", "rect"),
    ("circle", "circle"),
    ("ellipse", "ellipse"),
    ("diamond", "diamond.with(fit: 0)"),
    (
        "parallelogram",
        "parallelogram.with(fit: 0, angle: 36.05deg)",
    ),
    ("text", "rect"),
    ("maths", "rect"),
    ("state", "circle"),
    ("accepting", "circle"),
    ("cylinder", "cylinder"),
    ("trapezium", "trapezium.with(fit: 0, angle: 36.05deg)"),
    ("operator", "circle"),
    ("container", "rect"),
    ("terminal", "pill"),
    ("takeoff", "circle"),
    ("swimlane", "rect"),
    ("document", "rect"),
    ("stack", "rect"),
];

/// A cylinder with ends a quarter of its width deep, as TikZ's `aspect=0.25`: tilt `asin(1/4)`
/// makes them so, fit 0 keeps them centred on the ends of the height it is given, which is the
/// box's less those ends (in [`node_lines`]). At least a grid unit, as fletcher divides by it.
const CYLINDER: &str = "fletcher.shapes.cylinder.with(tilt: 14.48deg, fit: 0)";

/// How far a bent arrow turns from the straight line, in degrees.
pub(super) const BEND: i32 = 20;
/// How far along its arrow a summing junction's sign sits, near the end it goes into.
pub(super) const SIGN_AT: f64 = 0.85;
/// How deep a swimlane's title band is, in grid units.
pub(super) const BAND: f64 = 3.;

/// Which way a loop on each side sticks out (fletcher's lengths go up, as TikZ's do).
fn loop_angle(side: Side) -> i32 {
    match side {
        Side::Top => 90,
        Side::Right => 0,
        Side::Bottom => -90,
        Side::Left => 180,
    }
}

/// The way a start arrow comes in from, as a side's outward direction.
fn outward(side: Side) -> (f64, f64) {
    match side {
        Side::Top => (0., 1.),
        Side::Right => (1., 0.),
        Side::Bottom => (0., -1.),
        Side::Left => (-1., 0.),
    }
}

/// 2.8's `drawingOrder`: containers and swimlanes first, so the boxes in them are drawn over them.
pub(super) fn drawing_order(boxes: &[FlowBox]) -> Vec<&FlowBox> {
    let held: Vec<&FlowBox> = boxes.iter().filter(|b| holds(&b.shape)).collect();
    held.into_iter()
        .chain(boxes.iter().filter(|b| !holds(&b.shape)))
        .collect()
}

/// A length in centimetres, as fletcher takes it.
pub(super) fn cm(value: f64) -> String {
    format!("{}cm", super::tikz::num(value * CM_PER_UNIT))
}

/// A point on the canvas in grid units, as fletcher takes it: y up.
pub(super) fn point((x, y): (f64, f64)) -> String {
    format!("({}, {})", cm(x), cm(-y))
}

/// A line's colour, thickness and dash (an edge's is in its marks) as a stroke, which fletcher
/// lays over its default.
fn stroke_of(line: &Link, dash: bool) -> Option<String> {
    stroke_of_parts(
        line.stroke.as_deref(),
        line.width,
        if dash { line.dash.as_deref() } else { None },
    )
}

fn stroke_of_box(b: &FlowBox, dash: bool) -> Option<String> {
    stroke_of_parts(
        b.stroke.as_deref(),
        b.width,
        if dash { b.dash.as_deref() } else { None },
    )
}

fn stroke_of_parts(stroke: Option<&str>, width: Option<f64>, dash: Option<&str>) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(stroke) = stroke.filter(|s| !s.is_empty()) {
        parts.push(format!("paint: rgb(\"{stroke}\")"));
    }
    if let Some(width) = width.filter(|w| *w != 0.) {
        parts.push(format!("thickness: {}pt", super::tikz::num(width)));
    }
    if let Some(dash) = dash.filter(|d| !d.is_empty() && *d != "solid") {
        parts.push(format!("dash: \"{dash}\""));
    }
    (!parts.is_empty()).then(|| format!("stroke: ({})", parts.join(", ")))
}

// ─── shapes ───

/// The corners of the shapes drawn as a polygon, in grid units, y down (2.8's `polygonOf`).
pub(super) fn polygon_of(b: &FlowBox) -> Option<Vec<(f64, f64)>> {
    const MANUAL_INPUT: [(f64, f64); 4] = [(0., 0.25), (1., 0.), (1., 1.), (0., 1.)];
    const OFF_PAGE: [(f64, f64); 5] = [(0., 0.), (1., 0.), (1., 0.6), (0.5, 1.), (0., 0.6)];
    const GAIN_RIGHT: [(f64, f64); 3] = [(0., 0.), (1., 0.5), (0., 1.)];
    const GAIN_LEFT: [(f64, f64); 3] = [(1., 0.), (0., 0.5), (1., 1.)];
    const GAIN_BOTTOM: [(f64, f64); 3] = [(0., 0.), (1., 0.), (0.5, 1.)];
    const GAIN_TOP: [(f64, f64); 3] = [(0.5, 0.), (1., 1.), (0., 1.)];
    let corners: &[(f64, f64)] = match b.shape.as_str() {
        "gain" => match b.dir.unwrap_or(Side::Right) {
            Side::Right => &GAIN_RIGHT,
            Side::Left => &GAIN_LEFT,
            Side::Bottom => &GAIN_BOTTOM,
            Side::Top => &GAIN_TOP,
        },
        "manualInput" => &MANUAL_INPUT,
        "offPage" => &OFF_PAGE,
        _ => return None,
    };
    Some(
        corners
            .iter()
            .map(|(fx, fy)| (b.x + fx * b.w, b.y + fy * b.h))
            .collect(),
    )
}

/// A polygon shape as a fletcher shape: a CeTZ line through its corners, about the node's centre,
/// y up.
fn polygon_shape(b: &FlowBox, corners: &[(f64, f64)]) -> String {
    let (cx, cy) = (b.x + b.w / 2., b.y + b.h / 2.);
    let points: Vec<String> = corners
        .iter()
        .map(|(x, y)| format!("({}, {})", cm(x - cx), cm(cy - y)))
        .collect();
    format!(
        "(node, extrude) => fletcher.cetz.draw.group(fletcher.cetz.draw.line({}, close: true))",
        points.join(", ")
    )
}

/// A swimlane's title band: the line that closes it off and where its title goes, in grid units,
/// and how the title turns (degrees anticlockwise) to read along the band (2.8's `bandOf`).
pub(super) struct Band {
    pub line: [(f64, f64); 2],
    pub title: (f64, f64),
    pub rotate: i32,
}

pub(super) fn band_of(b: &FlowBox) -> Band {
    let (cx, cy) = (b.x + b.w / 2., b.y + b.h / 2.);
    match b.dir.unwrap_or(Side::Top) {
        Side::Top => Band {
            line: [(b.x, b.y + BAND), (b.x + b.w, b.y + BAND)],
            title: (cx, b.y + BAND / 2.),
            rotate: 0,
        },
        Side::Bottom => Band {
            line: [(b.x, b.y + b.h - BAND), (b.x + b.w, b.y + b.h - BAND)],
            title: (cx, b.y + b.h - BAND / 2.),
            rotate: 0,
        },
        Side::Left => Band {
            line: [(b.x + BAND, b.y), (b.x + BAND, b.y + b.h)],
            title: (b.x + BAND / 2., cy),
            rotate: 90,
        },
        Side::Right => Band {
            line: [(b.x + b.w - BAND, b.y), (b.x + b.w - BAND, b.y + b.h)],
            title: (b.x + b.w - BAND / 2., cy),
            rotate: -90,
        },
    }
}

// ─── the writer ───

/// A box's node line, then what only its shape writes: a swimlane's band, a container's ×N and a
/// state's start arrow. Kept whole so the parser can check a box against all of its lines.
pub(super) fn node_lines(b: &FlowBox, version: &str) -> Vec<String> {
    let (cx, cy) = (b.x + b.w / 2., b.y + b.h / 2.);
    let mut lines = vec![format!(
        "node(({}, {}), {}, {})",
        cm(cx),
        cm(-cy),
        box_text(b),
        node_options(b, version).join(", ")
    )];
    // a swimlane's band: the line across it, and its title there, turned to read along it
    if b.shape == "swimlane" {
        let band = band_of(b);
        let stroke = stroke_of_box(b, true);
        lines.push(format!(
            "edge({}, {}, \"-\"{})",
            point(band.line[0]),
            point(band.line[1]),
            stroke.map_or_else(String::new, |stroke| format!(", {stroke}"))
        ));
        if !b.text.trim().is_empty() {
            let rotate = if band.rotate == 0 {
                String::new()
            } else {
                format!("rotate({}deg, reflow: true)", -band.rotate)
            };
            lines.push(format!(
                "node({}, {rotate}[{}], stroke: none, fill: none)",
                point(band.title),
                text::content(&b.text)
            ));
        }
    }
    // a container's ×N, outside on the right
    if b.shape == "container"
        && let Some(repeat) = b
            .repeat
            .as_deref()
            .map(str::trim)
            .filter(|repeat| !repeat.is_empty())
    {
        lines.push(format!(
            "node(({}, {}), [$times {repeat}$], stroke: none, fill: none)",
            cm(cx + b.w / 2. + 2.),
            cm(-cy)
        ));
    }
    // a start arrow, from a little way out on its side
    if state_shape(&b.shape)
        && let Some(initial) = b.initial
    {
        let size = if ROUND_SHAPES.contains(&b.shape.as_str()) {
            b.w.min(b.h)
        } else {
            0.
        };
        let (width, height) = if size == 0. { (b.w, b.h) } else { (size, size) };
        let (dx, dy) = outward(initial);
        lines.push(format!(
            "edge(({}, {}), <{}>, \"->\")",
            cm(cx + dx * (width / 2. + 3.)),
            cm(-cy + dy * (height / 2. + 3.)),
            b.id
        ));
    }
    lines
}

/// The box's text as fletcher content: its maths in dollars, a label's own colour, a wrapped box or
/// a container's title.
fn box_text(b: &FlowBox) -> String {
    let plain = plain(&b.shape);
    let maths = MATHS_SHAPES.contains(&b.shape.as_str());
    let mut text = if maths {
        if b.text.trim().is_empty() {
            "[]".into()
        } else {
            format!("[${}$]", b.text.trim())
        }
    } else if b.shape == "swimlane" || b.shape == "takeoff" {
        "[]".into()
    } else {
        format!("[{}]", text::content(&b.text))
    };
    if b.shape == "container" {
        text = format!(
            "box(width: {}, height: {}, inset: 4pt, align(top + left){text})",
            cm(b.w),
            cm(b.h)
        );
    } else if b.wrap && !plain {
        text = format!("box(width: {}){text}", cm((b.w - 1.).max(1.)));
    }
    match b
        .stroke
        .as_deref()
        .filter(|stroke| plain && !stroke.is_empty())
    {
        Some(stroke) => format!("text(fill: rgb(\"{stroke}\")){text}"),
        None => text,
    }
}

/// The box's node options in 2.8's order: its shape and size, then its line, fill and name.
fn node_options(b: &FlowBox, version: &str) -> Vec<String> {
    let plain = plain(&b.shape);
    let polygon = polygon_of(b);
    let dot = b.shape == "takeoff";
    let container = b.shape == "container";
    let size = if ROUND_SHAPES.contains(&b.shape.as_str()) {
        b.w.min(b.h)
    } else {
        0.
    };
    let width = if size == 0. { b.w } else { size };
    let height = if size == 0. { b.h } else { size };
    let cylinder = b.shape == "cylinder" && at_least(version, "0.5.8");
    let mut options: Vec<String> = Vec::new();
    let shape = if let Some(corners) = &polygon {
        polygon_shape(b, corners)
    } else if cylinder {
        CYLINDER.to_owned()
    } else {
        let drawn = if b.shape == "cylinder" {
            "rect"
        } else {
            b.shape.as_str()
        };
        let name = FLETCHER_SHAPE
            .iter()
            .find(|(shape, _)| *shape == drawn)
            .map_or("rect", |(_, name)| *name);
        format!("fletcher.shapes.{name}")
    };
    options.push(format!("shape: {shape}"));
    if b.shape == "rounded" || container {
        options.push("corner-radius: 4pt".into());
    }
    if dot {
        options.push("radius: 0.6mm".into());
    } else if size != 0. {
        options.push(format!("radius: {}", cm(size / 2.)));
    } else {
        let drawn = if cylinder {
            (height - width / 4.).max(1.)
        } else {
            height
        };
        options.push(format!("width: {}", cm(width)));
        options.push(format!("height: {}", cm(drawn)));
    }
    if b.shape == "accepting" {
        options.push("extrude: (-2.5, 0)".into());
    }
    if holds(&b.shape) || dot {
        options.push("inset: 0pt".into());
    }
    if holds(&b.shape) {
        options.push("layer: -1".into());
    }
    if plain || dot {
        options.push("stroke: none".into());
    }
    if plain {
        options.push("fill: none".into());
    }
    if dot {
        options.push(
            match b.stroke.as_deref().filter(|stroke| !stroke.is_empty()) {
                Some(stroke) => format!("fill: rgb(\"{stroke}\")"),
                None => "fill: black".into(),
            },
        );
    }
    if !plain
        && !dot
        && let Some(stroke) = stroke_of_box(b, true)
    {
        options.push(stroke);
    }
    if !plain
        && !dot
        && let Some(fill) = b.fill.as_deref().filter(|fill| !fill.is_empty())
    {
        options.push(format!("fill: rgb(\"{fill}\")"));
    }
    options.push(format!("name: <{}>", b.id));
    options
}

/// The line and marks shorthand fletcher reads: ->, <->, -->, <..>, and so on.
fn marks_of(link: &Link) -> String {
    let dashes = match link.dash.as_deref() {
        Some("dashed") => "--",
        Some("dotted") => "..",
        _ => "-",
    };
    let heads = match link.heads.as_str() {
        "end" => ">",
        "start" => "<",
        "both" => "<>",
        _ => "",
    };
    format!(
        "{}{dashes}{}",
        if heads.starts_with('<') { "<" } else { "" },
        if heads.ends_with('>') { ">" } else { "" }
    )
}

/// Where a label sits: on the line, or beside it.
fn label_side(id: &str) -> Option<&'static str> {
    match id {
        "on" => Some("center"),
        "left" => Some("left"),
        "right" => Some("right"),
        _ => None,
    }
}

/// What an edge's label needs: the link, the corners it turns at, and whether it has any.
struct EdgeOptions<'a> {
    link: &'a Link,
    points: &'a [(f64, f64)],
    via: bool,
}

impl EdgeOptions<'_> {
    /// fletcher shares label-pos evenly among the legs: the leg TikZ's place along the whole route
    /// falls on, and how far along it.
    #[allow(
        clippy::cast_precision_loss,
        reason = "a route has a handful of corners"
    )]
    fn pos(&self, t: f64) -> String {
        if !self.via {
            return super::tikz::num(t);
        }
        let (leg, along) = along(self.points, t);
        let legs = self.points.len() as f64 - 1.;
        super::tikz::num((leg as f64 + along) / legs)
    }

    fn route(&self) -> Vec<String> {
        if self.link.from == self.link.to {
            return vec![
                "bend: 130deg".into(),
                format!("loop-angle: {}deg", loop_angle(self.link.from_side)),
            ];
        }
        match self.link.route.as_str() {
            "curved" => vec!["bend: 30deg".into()],
            "bend" => vec![format!("bend: {BEND}deg")],
            _ => Vec::new(),
        }
    }

    /// The label's own options: its content, the side it sits on, and how far along.
    fn label(&self) -> Vec<String> {
        let Some(text) = self
            .link
            .label
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        else {
            return Vec::new();
        };
        let mut options = vec![format!("label: [{}]", text::content(text))];
        if let Some(side) = self.link.label_side.as_deref().and_then(label_side) {
            options.push(format!("label-side: {side}"));
        }
        if self.link.label_pos.is_some() || self.via {
            options.push(format!(
                "label-pos: {}",
                self.pos(self.link.label_pos.unwrap_or(0.5))
            ));
        }
        options
    }
}

/// An edge's `edge(…)` lines: its label and route, then a summing junction's sign as an edge with
/// no line along the same route, as an edge has one label (2.8's `edgeCode`).
pub(super) fn edge_lines(link: &Link, model: &FlowModel) -> Vec<String> {
    let (Some(from), Some(to)) = (model.find(&link.from), model.find(&link.to)) else {
        return Vec::new();
    };
    let is_loop = link.from == link.to;
    let inside =
        |b: &FlowBox, (x, y): (f64, f64)| x > b.x && x < b.x + b.w && y > b.y && y < b.y + b.h;
    // a right-angled arrow through the corners TikZ turns at; a corner inside either box (boxes in
    // line) would sit on it, which fletcher refuses, so it is left out
    let points: Vec<(f64, f64)> = if !is_loop && link.route == "angled" {
        let all = path_points(link, from, to);
        let last = all.len() - 1;
        all.iter()
            .enumerate()
            .filter(|(i, p)| *i == 0 || *i == last || !(inside(from, **p) || inside(to, **p)))
            .map(|(_, p)| *p)
            .collect()
    } else {
        Vec::new()
    };
    let via: Vec<String> = points
        .iter()
        .skip(1)
        .take(points.len().saturating_sub(2))
        .map(|p| point(*p))
        .collect();
    let over = EdgeOptions {
        link,
        points: &points,
        via: !via.is_empty(),
    };
    let route = over.route();
    let mut options = route.clone();
    options.extend(over.label());
    if let Some(stroke) = stroke_of(link, false) {
        options.push(stroke);
    }
    let mut ends = vec![format!("<{}>", from.id)];
    ends.extend(via);
    ends.push(format!("<{}>", to.id));
    let ends = format!("edge({}, ", ends.join(", "));
    let mut lines = vec![format!(
        "{ends}\"{}\"{})",
        marks_of(link),
        if options.is_empty() {
            String::new()
        } else {
            format!(", {}", options.join(", "))
        }
    )];
    if let Some(sign) = link.sign.as_deref().filter(|s| *s == "+" || *s == "-") {
        let mut sign_options = route;
        sign_options.push("stroke: none".into());
        sign_options.push(format!("label: [${sign}$]"));
        sign_options.push(format!("label-pos: {}", over.pos(SIGN_AT)));
        sign_options.push("label-side: left".into());
        lines.push(format!("{ends}\"-\", {})", sign_options.join(", ")));
    }
    lines
}

// ─── the picture ───

pub(super) const OPEN: &str = "#diagram(";
pub(super) const CLOSE: &str = ")";
pub(super) const NODE_STROKE: &str = "  node-stroke: 0.4pt,";
/// Raw anchors of the picture's own: its import and page lines, its diagram's options, and what
/// follows its closing line.
pub(super) const BEFORE: &str = "<";
pub(super) const OPTIONS: &str = "<diagram>";
pub(super) const AFTER: &str = ">";

/// The two lines every fletcher diagram opens with, its import following the Typst version.
pub(super) fn header(version: &str) -> String {
    format!(
        "#import \"@preview/fletcher:{version}\" as fletcher: diagram, node, edge\n#set page(width: auto, height: auto, margin: 4pt) if sys.inputs.at(\"spectrum-diagram\", default: \"\") == \"standalone\"\n"
    )
}

/// The raw blocks kept at one of the picture's places, as they were typed.
pub(super) fn raw_at(raw: &[RawBlock], key: &str) -> String {
    let mut out = String::new();
    for block in raw
        .iter()
        .filter(|b| matches!(&b.anchor, Anchor::In(k) if k == key))
    {
        out.push_str(&block.text);
        if !block.text.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

/// A fletcher diagram as the Typst file a document includes, with the lines kept from a hand edit
/// back after the element each followed. `typst_version` picks the import line.
///
/// # Errors
/// The model isn't the shape 2.8's flowchart mode saves.
pub fn code(
    model: &Value,
    raw: &[RawBlock],
    typst_version: &str,
) -> Result<DiagramCode, StudioError> {
    let model = FlowModel::read(model).map_err(StudioError::Model)?;
    Ok(code_of(&model, raw, typst_version))
}

/// The writer itself, on the model read.
pub(super) fn code_of(model: &FlowModel, raw: &[RawBlock], typst_version: &str) -> DiagramCode {
    let version = fletcher_for(typst_version);
    let mut body = String::new();
    let opening = raw_at(raw, BEFORE);
    if opening.is_empty() {
        body.push_str(&header(version));
    } else {
        body.push_str(&opening);
    }
    body.push_str(OPEN);
    body.push('\n');
    let options = raw_at(raw, OPTIONS);
    if options.is_empty() {
        body.push_str(NODE_STROKE);
        body.push('\n');
    } else {
        body.push_str(&options);
    }
    body.push_str(&raw_at(raw, ""));
    for b in drawing_order(&model.boxes) {
        for line in node_lines(b, version) {
            body.push_str("  ");
            body.push_str(&line);
            body.push_str(",\n");
        }
        body.push_str(&raw_at(raw, &b.id));
    }
    for link in &model.links {
        for line in edge_lines(link, model) {
            body.push_str("  ");
            body.push_str(&line);
            body.push_str(",\n");
        }
        body.push_str(&raw_at(raw, &link.id));
    }
    // a kept line is never dropped: one whose element is gone ends the picture
    for block in raw {
        if let Anchor::In(key) = &block.anchor
            && !matches!(key.as_str(), "" | BEFORE | OPTIONS | AFTER)
            && model.find(key).is_none()
            && !model.links.iter().any(|l| &l.id == key)
        {
            body.push_str(&block.text);
            if !block.text.ends_with('\n') {
                body.push('\n');
            }
        }
    }
    body.push_str(CLOSE);
    body.push('\n');
    body.push_str(&raw_at(raw, AFTER));
    DiagramCode {
        body,
        packages: Vec::new(),
        libraries: Vec::new(),
    }
}

// ─── the model's JSON, with what only the other shapes use ───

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
    if let Some(initial) = b.initial {
        map.insert("initial".into(), json!(initial.id()));
    }
    if let Some(cells) = b.cells {
        map.insert("cells".into(), json!(cells));
    }
    if let Some(repeat) = &b.repeat {
        map.insert("repeat".into(), json!(repeat));
    }
    if let Some(dir) = b.dir {
        map.insert("dir".into(), json!(dir.id()));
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
    if let Some(sign) = &l.sign {
        map.insert("sign".into(), json!(sign));
    }
    Value::Object(map)
}
