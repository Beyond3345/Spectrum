//! Reading a box from its node line: what it says, and the few shapes the line could be, each
//! written again and checked against the line before it is taken.

use super::super::super::model::{CM_PER_UNIT, FlowBox, FlowModel, Side, new_shape};
use super::super::text::unescape_content;
use super::super::{MATHS_SHAPES, ROUND_SHAPES, node_lines};
use super::pieces::{
    colour, length, option, options_of, point, settled, split_top_level, stroke_style,
};
use super::{as_it_was, element_line, reads_back};

/// The piece between the brackets of a content expression, and what wraps it.
struct Label {
    inner: String,
    stroke: Option<String>,
    wrap: bool,
    container: bool,
}

/// A node's content: `[text]`, a label's `text(fill: …)[text]`, a wrapped box or a container's.
fn label_of(expr: &str) -> Option<Label> {
    let expr = expr.trim();
    // a container's title sits inside its box, so the box closes after the content
    if expr.starts_with("box(")
        && expr.ends_with("])")
        && let Some(open) = expr.find('[')
        && expr[..open].contains("align(top + left)")
    {
        return Some(Label {
            inner: expr[open + 1..expr.len() - 2].to_owned(),
            stroke: None,
            wrap: false,
            container: true,
        });
    }
    let close = expr.rfind(']')?;
    if close + 1 != expr.len() {
        return None;
    }
    let open = expr[..close].find('[')?;
    let inner = expr[open + 1..close].to_owned();
    let prefix = expr[..open].trim();
    if prefix.is_empty() {
        return Some(Label {
            inner,
            stroke: None,
            wrap: false,
            container: false,
        });
    }
    if let Some(fill) = prefix
        .strip_prefix("text(fill: ")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return Some(Label {
            inner,
            stroke: colour(fill),
            wrap: false,
            container: false,
        });
    }
    let boxed = prefix.strip_prefix("box(")?.strip_suffix(')')?;
    let container = boxed.contains("align(top + left)");
    Some(Label {
        inner,
        stroke: None,
        wrap: !container,
        container,
    })
}

/// A box's content read from the node's line, before its shape is settled.
#[allow(
    clippy::struct_excessive_bools,
    reason = "what a fletcher node line says of a box: plain, a dot, wrapped, a container"
)]
struct NodeDraft {
    id: String,
    centre: (f64, f64),
    inner: String,
    label_stroke: Option<String>,
    wrap: bool,
    container: bool,
    plain: bool,
    dot: bool,
    shape: Option<String>,
    corner: bool,
    extrude: bool,
    radius: Option<f64>,
    size: Option<(f64, f64)>,
    stroke: Option<String>,
    fill: Option<String>,
    dash: Option<String>,
    width: Option<f64>,
}

impl NodeDraft {
    fn read(line: &str) -> Option<Self> {
        let inner = line.strip_prefix("node(")?.strip_suffix("),")?;
        let args = split_top_level(inner);
        if args.len() < 2 {
            return None;
        }
        let (x, y) = point(args[0])?;
        let label = label_of(args[1])?;
        let options = options_of(&args[2..]);
        let id = option(&options, "name")?
            .strip_prefix('<')?
            .strip_suffix('>')?;
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        let plain =
            option(&options, "stroke") == Some("none") && option(&options, "fill") == Some("none");
        let dot = option(&options, "radius") == Some("0.6mm");
        let radius = option(&options, "radius").and_then(length);
        let size = match (
            option(&options, "width").and_then(length),
            option(&options, "height").and_then(length),
        ) {
            (Some(w), Some(h)) => Some((w, h)),
            _ => None,
        };
        let (stroke, width, dash) = match option(&options, "stroke") {
            Some(value) if !plain && !dot => {
                let (colour, width, dash) = stroke_style(value)?;
                (colour, width, dash)
            }
            _ => (None, None, None),
        };
        let fill_value = option(&options, "fill");
        let fill = fill_value.and_then(colour);
        let dot_stroke = if dot {
            fill_value.and_then(colour)
        } else {
            None
        };
        Some(Self {
            id: id.to_owned(),
            centre: (x / CM_PER_UNIT, -y / CM_PER_UNIT),
            inner: label.inner,
            label_stroke: label.stroke,
            wrap: label.wrap,
            container: label.container,
            plain,
            dot,
            shape: option(&options, "shape").map(str::to_owned),
            corner: option(&options, "corner-radius").is_some(),
            extrude: option(&options, "extrude").is_some(),
            radius,
            size,
            stroke: if plain {
                None
            } else if dot {
                dot_stroke
            } else {
                stroke
            },
            fill,
            dash,
            width,
        })
    }

    /// Whether the content is maths in dollars, which is how a state and an operator write it.
    fn maths_content(&self) -> bool {
        self.inner.starts_with('$')
            && self.inner.ends_with('$')
            && self.inner.matches('$').count() == 2
    }

    /// The shapes this line could be, the current box's first so an edit keeps its shape.
    fn shapes(&self, was: Option<&FlowBox>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(b) = was {
            out.push(b.shape.clone());
        }
        let mut add = |shape: &str| {
            if !out.iter().any(|known| known == shape) {
                out.push(shape.to_owned());
            }
        };
        let shape = self.shape.as_deref().unwrap_or("");
        if shape.starts_with("(node, extrude)") {
            add("manualInput");
            add("offPage");
            add("gain");
            return out;
        }
        let Some(name) = shape.strip_prefix("fletcher.shapes.") else {
            return out;
        };
        match name {
            "rect" if self.plain => {
                add("text");
                add("maths");
            }
            "rect" if self.container => add("container"),
            "rect" if self.corner => {
                add("rounded");
                add("rectangle");
            }
            "rect" => {
                add("rectangle");
                add("document");
                add("stack");
            }
            "circle" if self.extrude => {
                add("accepting");
                add("state");
            }
            "circle" if self.dot => add("takeoff"),
            // a circle and a state write alike: maths content makes it a state, a plain label a
            // circle (2.8's TikZ parser makes the same call from what is inside the dollars)
            "circle" if self.maths_content() => {
                add("state");
                add("operator");
                add("circle");
            }
            "circle" => {
                add("circle");
                add("state");
                add("operator");
            }
            "ellipse" => add("ellipse"),
            "diamond.with(fit: 0)" => add("diamond"),
            "parallelogram.with(fit: 0, angle: 36.05deg)" => add("parallelogram"),
            "trapezium.with(fit: 0, angle: 36.05deg)" => add("trapezium"),
            "cylinder.with(tilt: 14.48deg, fit: 0)" => add("cylinder"),
            "pill" => add("terminal"),
            _ => {}
        }
        out
    }

    fn geometry(&self, shape: &str, was: Option<&FlowBox>) -> Option<(f64, f64)> {
        if shape == "takeoff" {
            return Some(was.filter(|b| b.shape == "takeoff").map_or_else(
                || {
                    let (w, h, _) = new_shape("takeoff");
                    (w, h)
                },
                |b| (b.w, b.h),
            ));
        }
        if ROUND_SHAPES.contains(&shape) {
            let radius = self.radius.filter(|r| *r > 0.)?;
            let size = 2. * radius / CM_PER_UNIT;
            return Some((size, size));
        }
        let (w, h) = self.size?;
        Some((w / CM_PER_UNIT, h / CM_PER_UNIT))
    }

    fn text(&self, shape: &str) -> Option<String> {
        if MATHS_SHAPES.contains(&shape) {
            if self.inner.is_empty() {
                return Some(String::new());
            }
            let dollars = self.inner.matches('$').count();
            if self.inner.starts_with('$') && self.inner.ends_with('$') && dollars == 2 {
                return Some(self.inner[1..self.inner.len() - 1].to_owned());
            }
            return None;
        }
        if shape == "swimlane" || shape == "takeoff" {
            return self.inner.is_empty().then(String::new);
        }
        Some(unescape_content(&self.inner))
    }

    fn build(
        &self,
        shape: &str,
        dir: Option<Side>,
        initial: Option<Side>,
        repeat: Option<String>,
        was: Option<&FlowBox>,
    ) -> Option<FlowBox> {
        let (w, h) = self.geometry(shape, was)?;
        let text = self.text(shape)?;
        Some(FlowBox {
            id: self.id.clone(),
            shape: shape.to_owned(),
            x: self.centre.0 - w / 2.,
            y: self.centre.1 - h / 2.,
            w,
            h,
            text,
            fill: if self.plain || self.dot {
                None
            } else {
                as_it_was(self.fill.clone(), was.and_then(|b| b.fill.as_ref()))
            },
            stroke: as_it_was(
                if self.plain {
                    self.label_stroke.clone()
                } else {
                    self.stroke.clone()
                },
                was.and_then(|b| b.stroke.as_ref()),
            ),
            dash: if self.plain { None } else { self.dash.clone() },
            width: if self.plain { None } else { self.width },
            wrap: self.wrap,
            initial,
            cells: None,
            repeat,
            dir,
        })
    }
}

/// The ×N a container's next line gives, when that line is one.
fn repeat_of(line: &str) -> Option<String> {
    let inner = line.strip_prefix("node(")?.strip_suffix("),")?;
    let args = split_top_level(inner);
    if args.len() != 4 || args[2] != "stroke: none" || args[3] != "fill: none" {
        return None;
    }
    let label = args[1].strip_prefix("[$times ")?.strip_suffix("$]")?;
    (!label.is_empty()).then(|| label.to_owned())
}

/// What a candidate box has besides its shape: a gain's tip, a state's start arrow, a container's
/// ×N.
#[derive(Clone, Default)]
struct Extras {
    dir: Option<Side>,
    initial: Option<Side>,
    repeat: Option<String>,
}

/// The current side first, then the others in the order fletcher writes them.
fn ordered_sides(current: Option<Side>, all: [Side; 4]) -> Vec<Option<Side>> {
    let mut out: Vec<Option<Side>> = current.into_iter().map(Some).collect();
    for side in all {
        if Some(side) != current {
            out.push(Some(side));
        }
    }
    out
}

fn candidates(draft: &NodeDraft, group: &[&str], was: Option<&FlowBox>) -> Vec<(String, Extras)> {
    let repeat = group.get(1).and_then(|line| repeat_of(element_line(line)));
    let mut out = Vec::new();
    for shape in draft.shapes(was) {
        match shape.as_str() {
            "container" => {
                out.push((
                    shape.clone(),
                    Extras {
                        repeat: repeat.clone(),
                        ..Extras::default()
                    },
                ));
                out.push((shape, Extras::default()));
            }
            "gain" => {
                let current = was.filter(|b| b.shape == "gain").and_then(|b| b.dir);
                for side in ordered_sides(current, Side::ALL) {
                    out.push((
                        shape.clone(),
                        Extras {
                            dir: side.or(Some(Side::Right)),
                            ..Extras::default()
                        },
                    ));
                }
            }
            "swimlane" => {
                let current = was.filter(|b| b.shape == "swimlane").and_then(|b| b.dir);
                for side in ordered_sides(current, Side::ALL) {
                    out.push((
                        shape.clone(),
                        Extras {
                            dir: side,
                            ..Extras::default()
                        },
                    ));
                }
            }
            "state" | "accepting" => {
                let current = was.filter(|b| b.shape == shape).and_then(|b| b.initial);
                for side in ordered_sides(current, Side::ALL) {
                    out.push((
                        shape.clone(),
                        Extras {
                            initial: side,
                            ..Extras::default()
                        },
                    ));
                }
                out.push((shape, Extras::default()));
            }
            _ => out.push((shape, Extras::default())),
        }
    }
    out
}

pub(super) fn read_node(
    group: &[&str],
    version: &str,
    current: Option<&FlowModel>,
) -> Option<(FlowBox, usize)> {
    let line = &settled(element_line(group[0]));
    if !line.starts_with("node(") {
        return None;
    }
    let draft = NodeDraft::read(line)?;
    let was = current.and_then(|m| m.find(&draft.id));
    for (shape, extras) in candidates(&draft, group, was) {
        let Some(b) = draft.build(&shape, extras.dir, extras.initial, extras.repeat, was) else {
            continue;
        };
        let lines = node_lines(&b, version);
        if reads_back(&lines, group) {
            return Some((b, lines.len()));
        }
    }
    None
}
