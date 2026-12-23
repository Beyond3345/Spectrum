//! The structure's tools (Blueprint 9B's palette over 2.8's rail): Select, Beam and Truss on the
//! switch; supports, loads and releases, annotations and the ready structures as parts; and what
//! the canvas's clicks and drags do to the drawing.

use super::canvas::tolerance;
use super::draw::read_style;
use super::edit::{
    connect, find, fit_loads, list, mirror, move_by, paste_into, place_tool, set_part, settle_node,
    snap_on_member, text, turn,
};
use super::model::{Model, Part as ModelPart, Place, bend_of, bend_side};
use super::symbols::{Fill, SymbolShape, symbol};
use crate::catalogue;
use crate::format::Drawing;
use crate::i18n::words;
use crate::scene::{Dash, Gesture, Paint, Pt, Rect, Shape, Stroke};
use crate::studio::{Command, PaletteGroup, Part, Tool, ToolKind};
use crate::studios::kit::{P, to_precision};
use serde_json::{Value, json};
use spectrum_ui::i18n::diagram::structures::Key as K;

pub(super) fn tools() -> Vec<Tool> {
    let tool = |id: &str, label: &str, key, kind| Tool {
        id: id.into(),
        label: words::<K>(label).into(),
        key,
        kind,
    };
    vec![
        tool("select", "Select", None, ToolKind::Select),
        tool("beam", "Beam", Some("diagramMember"), ToolKind::Draw),
        tool("bar", "Truss", Some("diagramTruss"), ToolKind::Draw),
    ]
}

/// A part dragged from one point to another, not clicked into place.
pub(super) fn tool_kind(tool: &str) -> Option<ToolKind> {
    matches!(
        tool,
        "beam" | "bar" | "bent" | "dim-h" | "dim-v" | "dim-aligned" | "cut"
    )
    .then_some(ToolKind::Draw)
}

// ─── the palette ───

const INK: Stroke = Stroke {
    paint: Paint::Ink,
    width: 1.2,
    dash: Dash::Solid,
};

fn line(points: &[(f32, f32)], head: bool) -> Shape {
    Shape::Line {
        points: points.iter().map(|(x, y)| Pt::new(*x, *y)).collect(),
        stroke: INK,
        heads: (false, head),
    }
}

fn ring(x: f32, y: f32, r: f32) -> Shape {
    Shape::Ellipse {
        rect: Rect::new(x - r, y - r, 2. * r, 2. * r),
        fill: Some(Paint::Paper),
        stroke: Some(INK),
    }
}

/// A structure symbol in the palette's 40 × 16 box, hanging from the middle of its top.
fn symbol_glyph(name: &str) -> Vec<Shape> {
    #[allow(clippy::cast_possible_truncation, reason = "a symbol's centimetres")]
    let at = |(x, y): (f64, f64)| Pt::new(20. + (x * 19.) as f32, 2.5 - (y * 19.) as f32);
    let paint = |fill: &Option<Fill>| {
        fill.map(|fill| match fill {
            Fill::Paper => Paint::Paper,
            Fill::Ink => Paint::Ink,
        })
    };
    symbol(name)
        .iter()
        .map(|shape| match shape {
            SymbolShape::Circle { c, r, fill } => {
                #[allow(clippy::cast_possible_truncation, reason = "a symbol's centimetres")]
                let (c, r) = (at(*c), (r * 19.) as f32);
                Shape::Ellipse {
                    rect: Rect::new(c.x - r, c.y - r, 2. * r, 2. * r),
                    fill: paint(fill),
                    stroke: Some(INK),
                }
            }
            SymbolShape::Line {
                points,
                closed,
                fill,
                bare,
                ..
            } => {
                let points: Vec<Pt> = points.iter().map(|p| at(*p)).collect();
                if *closed || *bare {
                    Shape::Polygon {
                        points,
                        fill: if *bare {
                            Some(Paint::Paper)
                        } else {
                            paint(fill)
                        },
                        stroke: (!*bare).then_some(INK),
                    }
                } else {
                    Shape::Line {
                        points,
                        stroke: INK,
                        heads: (false, false),
                    }
                }
            }
        })
        .collect()
}

fn glyph(tool: &str) -> Vec<Shape> {
    let beam = || line(&[(6., 12.), (34., 12.)], false);
    match tool {
        "force" => vec![beam(), line(&[(20., 1.), (20., 11.)], true)],
        "udl" => vec![
            beam(),
            line(&[(8., 3.), (32., 3.)], false),
            line(&[(8., 3.), (8., 11.)], true),
            line(&[(20., 3.), (20., 11.)], true),
            line(&[(32., 3.), (32., 11.)], true),
        ],
        "linear" => vec![
            beam(),
            line(&[(8., 10.), (32., 2.)], false),
            line(&[(20., 6.), (20., 11.)], true),
            line(&[(32., 2.), (32., 11.)], true),
        ],
        "moment-ccw" | "moment-cw" => {
            let cw = tool == "moment-cw";
            let arc: Vec<(f32, f32)> = (0..=10u8)
                .map(|i| {
                    let t = (-60. + 270. * f32::from(i) / 10.).to_radians();
                    let x = 6. * t.cos();
                    (20. + if cw { -x } else { x }, 8. - 6. * t.sin())
                })
                .collect();
            vec![line(&arc, true)]
        }
        "hinge" => vec![beam(), ring(20., 12., 2.6)],
        "release" => vec![beam(), ring(9., 12., 2.)],
        "shear" => vec![
            line(&[(6., 12.), (18., 12.)], false),
            line(&[(22., 12.), (34., 12.)], false),
            line(&[(18., 7.), (18., 15.)], false),
            line(&[(22., 7.), (22., 15.)], false),
        ],
        "joint" => vec![ring(20., 8., 2.6)],
        "bent" => vec![Shape::Curve {
            from: Pt::new(6., 5.),
            c1: Pt::new(15., 15.),
            c2: Pt::new(25., 15.),
            to: Pt::new(34., 5.),
            stroke: INK,
            heads: (false, false),
        }],
        "dim-h" => vec![
            line(&[(34., 8.), (6., 8.)], true),
            line(&[(6., 8.), (34., 8.)], true),
        ],
        "dim-v" => vec![
            line(&[(20., 14.), (20., 2.)], true),
            line(&[(20., 2.), (20., 14.)], true),
        ],
        "dim-aligned" => vec![
            line(&[(32., 3.), (8., 13.)], true),
            line(&[(8., 13.), (32., 3.)], true),
        ],
        "cut" => vec![Shape::Line {
            points: vec![Pt::new(20., 1.), Pt::new(20., 15.)],
            stroke: Stroke {
                dash: Dash::Dashed,
                ..INK
            },
            heads: (false, false),
        }],
        "axes" => vec![
            line(&[(12., 13.), (30., 13.)], true),
            line(&[(12., 13.), (12., 2.)], true),
        ],
        "angle" => vec![
            line(&[(30., 13.), (10., 13.), (26., 3.)], false),
            line(&[(20., 13.), (19.4, 10.), (18., 8.)], false),
        ],
        _ => tool
            .strip_prefix("support:")
            .map_or_else(Vec::new, symbol_glyph),
    }
}

/// `(tool, label, what Find a part also finds it by)`.
type Entry = (&'static str, &'static str, &'static str);

const SUPPORTS: [Entry; 6] = [
    ("support:pin", "Pin", "pinned hinge support"),
    ("support:roller", "Roller", "rolling support"),
    (
        "support:fixed",
        "Fixed",
        "built-in encastre wall cantilever",
    ),
    ("support:spring", "Spring", "elastic support stiffness"),
    ("support:guided", "Guided", "slider sliding fixed"),
    ("support:rotspring", "Turning spring", "rotational spring"),
];
const LOADS: [Entry; 8] = [
    ("force", "Point force", "point load P"),
    ("udl", "Uniform (UDL)", "distributed load w"),
    ("linear", "Linear load", "triangular varying load"),
    ("moment-ccw", "Moment ↺", "couple anticlockwise"),
    ("moment-cw", "Moment ↻", "couple clockwise"),
    ("hinge", "Internal hinge", "pin joint Gerber"),
    ("release", "Released end", "member end hinge"),
    ("shear", "Shear release", "slider"),
];
const MEMBERS: [Entry; 2] = [
    ("joint", "Joint", "node point"),
    ("bent", "Bent beam", "curved arch cable parabola S-bend sag"),
];
const NOTES: [Entry; 7] = [
    ("dim-h", "Dimension ↔", "horizontal length span"),
    ("dim-v", "Dimension ↕", "vertical height"),
    ("dim-aligned", "Dimension ⤢", "aligned length along"),
    ("label", "Label", "text note"),
    ("angle", "Angle", "arc theta"),
    ("axes", "Axes", "x y coordinate"),
    ("cut", "Section cut", "method of sections"),
];
/// The ready structures: 2.8's twelve, by their starters' ids.
const TEMPLATES: [&str; 12] = [
    "cantilever",
    "overhanging-beam",
    "propped-cantilever",
    "two-span-beam",
    "hinged-beam",
    "triangular-load",
    "pratt-truss",
    "howe-truss",
    "warren-truss",
    "portal-frame",
    "three-hinged-frame",
    "inclined-member",
];

pub(super) fn palette() -> Vec<PaletteGroup> {
    let group = |label: &str, entries: &[Entry]| PaletteGroup {
        label: words::<K>(label).into(),
        parts: entries
            .iter()
            .map(|(tool, label, aliases)| Part {
                tool: (*tool).to_owned(),
                label: words::<K>(label).to_owned(),
                glyph: glyph(tool),
                // the English name finds it in any language
                aliases: vec![(*aliases).to_owned(), (*label).to_owned()],
            })
            .collect(),
    };
    let templates = PaletteGroup {
        label: words::<K>("Templates (Cantilever / Frame)").into(),
        parts: TEMPLATES
            .iter()
            .filter_map(|id| catalogue::starter(id))
            .map(|starter| Part {
                tool: format!("template:{}", starter.id),
                label: crate::i18n::catalogue(&starter.title).to_owned(),
                glyph: Vec::new(),
                aliases: starter.aliases.clone(),
            })
            .collect(),
    };
    vec![
        group("Supports (drag to node)", &SUPPORTS),
        group("Loads & Releases", &LOADS),
        group("Members", &MEMBERS),
        group("Dimensions & Notes", &NOTES),
        templates,
    ]
}

// ─── the canvas's gestures ───

/// A canvas point in the drawing's units, y up: six figures, as much as the canvas keeps.
fn model_point(at: Pt) -> P {
    P::new(
        to_precision(f64::from(at.x), 6),
        -to_precision(f64::from(at.y), 6),
    )
}

/// A grid step in the drawing's units.
fn step(drawing: &Drawing) -> f64 {
    let style = read_style(drawing.style());
    style.units.grids[style.grid.min(3)]
}

fn snapped(drawing: &Drawing, at: Pt) -> P {
    let p = snap_on_member(
        &Model::read(drawing.model()),
        model_point(at),
        step(drawing),
        tolerance(drawing),
    );
    P::new(to_precision(p.x, 12), to_precision(p.y, 12))
}

/// A ready structure put down with its first joint at a point.
fn paste_template(model: &Value, starter: &str, at: P) -> Option<(Value, Vec<String>)> {
    let template = catalogue::starter(starter)?.drawing()?;
    let first = list(template.model(), "nodes").first().map(P::of)?;
    Some(paste_into(model, template.model(), at.minus(first)))
}

/// One part dragged by itself: a load slid along its member, a dimension line pulled out.
/// `None`: it moves as a group does.
fn slide(model: &Value, part: &str, d: P, grid: f64) -> Option<Value> {
    let read = Model::read(model);
    let on = |member: &str| {
        let member = read.member(member)?;
        let frame = read.frame_of(member);
        let along = js_step((d.x * frame.u.x + d.y * frame.u.y) / grid) * grid;
        Some((frame.length, along))
    };
    let within = |s: f64, length: f64| to_precision(length.min(s).max(0.), 12);
    let mut after = model.clone();
    let sets = match read.parts.iter().find(|p| p.id() == part)? {
        ModelPart::Force(super::model::Force {
            on: Place::Member(member, at),
            ..
        })
        | ModelPart::Moment(super::model::Moment {
            on: Place::Member(member, at),
            ..
        }) => {
            let (length, along) = on(member)?;
            vec![(
                "on",
                Some(json!({ "member": member, "at": within(at + along, length) })),
            )]
        }
        ModelPart::Dist(load) => {
            let (length, along) = on(&load.member)?;
            let along = along
                .min(length - load.from.max(load.to))
                .max(-load.from.min(load.to));
            // as the drawing has them, which may be the far end first
            let raw = find(model, part)?;
            ["from", "to"]
                .map(|end| {
                    let was = raw.get(end).and_then(Value::as_f64).unwrap_or(0.);
                    (end, Some(json!(within(was + along, length))))
                })
                .into()
        }
        ModelPart::Dim(dim) => {
            let (a, b) = (read.node(&dim.a)?.at, read.node(&dim.b)?.at);
            let by = match dim.dir.as_str() {
                "h" => d.y,
                "v" => d.x,
                _ => {
                    let length = a.dist(b);
                    let n = P::new(-(b.y - a.y) / length, (b.x - a.x) / length);
                    d.x * n.x + d.y * n.y
                }
            };
            vec![("offset", Some(json!(to_precision(dim.offset + by, 6))))]
        }
        _ => return None,
    };
    set_part(&mut after, part, &sets);
    Some(after)
}

fn js_step(v: f64) -> f64 {
    crate::format::js_round(v)
}

pub(super) fn gesture(drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
    let tol = tolerance(drawing);
    let model = drawing.model();
    let (after, selected) = match gesture {
        Gesture::Place { tool, at } => {
            let at = snapped(drawing, *at);
            if let Some(starter) = tool.strip_prefix("template:") {
                paste_template(model, starter, at)?
            } else {
                // a member's tool clicked, not dragged, leaves a joint to drag the next from
                let tool = if matches!(tool.as_str(), "beam" | "bar" | "bent") {
                    "joint"
                } else {
                    tool
                };
                let (after, id) = place_tool(model, tool, at, tol)?;
                (after, vec![id])
            }
        }
        Gesture::Draw { tool, points } => {
            let (first, last) = (points.first()?, points.last()?);
            let (after, id) = connect(
                model,
                tool,
                snapped(drawing, *first),
                snapped(drawing, *last),
                tol,
            )?;
            (after, vec![id])
        }
        Gesture::Move { ids, dx, dy } => {
            let d = model_point(Pt::new(*dx, *dy));
            let one = ids.first().filter(|_| ids.len() == 1);
            let is_node = |id: &String| list(model, "nodes").iter().any(|n| text(n, "id") == id);
            let after = match one {
                Some(node) if is_node(node) => settle_node(&move_by(model, ids, d), node, tol),
                Some(part) => slide(model, part, d, step(drawing))
                    .unwrap_or_else(|| fit_loads(&move_by(model, ids, d))),
                None => fit_loads(&move_by(model, ids, d)),
            };
            let kept = ids
                .iter()
                .filter(|id| find(&after, id).is_some())
                .cloned()
                .collect();
            (after, kept)
        }
        Gesture::Reshape { id, handle, to } => {
            let to = model_point(*to);
            let mut after = model.clone();
            let read = Model::read(model);
            let sets = match (handle.as_str(), read.member(id)) {
                ("sag", Some(member)) => {
                    bend_of(member)?;
                    let frame = read.frame_of(member);
                    let side = bend_side(&frame);
                    let offset = (to.x - frame.a.x) * side.x + (to.y - frame.a.y) * side.y;
                    // the handle sits where the curve is furthest out: an S-bend's first peak
                    // is to the bend's own side
                    let sag = to_precision(offset, 3);
                    if sag == 0. {
                        return None;
                    }
                    let mut kept = find(model, id)?.get("bend")?.clone();
                    kept["sag"] = json!(sag);
                    vec![("bend", Some(kept))]
                }
                ("p" | "q", None) => vec![(handle.as_str(), Some(json!({ "x": to.x, "y": to.y })))],
                _ => return None,
            };
            set_part(&mut after, id, &sets).then_some(())?;
            (after, vec![id.clone()])
        }
        Gesture::Connect { .. } => return None,
    };
    drawing.set_model(after);
    Some(selected)
}

// ─── what can be done to the selection ───

pub(super) fn commands(selection: &[String]) -> Vec<Command> {
    if selection.is_empty() {
        return Vec::new();
    }
    let command = |id: &str, label: &str, key| Command {
        id: id.to_owned(),
        label: words::<K>(label).to_owned(),
        key,
    };
    vec![
        command("turn:90", "Turn 90°", Some("r")),
        command("turn:-90", "Turn back 90°", Some("R")),
        command("mirror:x", "Mirror left to right", Some("x")),
        command("mirror:y", "Mirror top to bottom", Some("y")),
    ]
}

pub(super) fn run(
    drawing: &mut Drawing,
    selection: &[String],
    command: &str,
) -> Option<Vec<String>> {
    let model = drawing.model();
    let after = match command.split_once(':')? {
        ("turn", degrees) => turn(model, selection, degrees.parse().ok()?),
        ("mirror", axis) => mirror(model, selection, axis.chars().next()?),
        _ => return None,
    };
    if after == *model {
        return None;
    }
    drawing.set_model(after);
    Some(selection.to_vec())
}
