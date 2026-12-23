//! A flowchart on the canvas: each box and arrow as shapes, the palette's parts and their small
//! drawings.

use super::geometry::{BEND, ROUND_SHAPES, SIGN_AT, band_area, band_of, drawing_order};
use super::model::{
    FLETCHER_SHAPES, FlowBox, FlowModel, Link, SHAPES, Side, along, curve_controls, path_points,
    plain,
};
use crate::draw::colour::paint;
use crate::i18n::words;
use crate::scene::{Dash, Item, Paint, Port, Pt, Rect, Scene, Shape, Stroke};
use crate::studio::{PaletteGroup, Part};
use crate::studios::kit::colour_paint;
use crate::units::units_as_text;
use spectrum_ui::i18n::diagram::graphs::Key as K;

#[allow(
    clippy::cast_possible_truncation,
    reason = "grid units, far inside f32"
)]
const fn f(value: f64) -> f32 {
    value as f32
}

fn pt(p: (f64, f64)) -> Pt {
    Pt::new(f(p.0), f(p.1))
}

/// TikZ's default line is 0.4 pt; the canvas draws that at 1.4 px and others in proportion.
fn stroke_of(stroke: Option<&str>, dash: Option<&str>, width: Option<f64>) -> Stroke {
    Stroke {
        paint: paint(stroke.unwrap_or_default()),
        width: width.map_or(1.4, |w| (f(w) / 0.4 * 1.4).clamp(0.8, 6.)),
        dash: match dash {
            Some(d) if d.contains("dot") => Dash::Dotted,
            Some(d) if d.contains("dash") => Dash::Dashed,
            _ => Dash::Solid,
        },
    }
}

/// How far a 70° side leans in, for a box this tall.
fn lean(h: f32) -> f32 {
    h / 70f32.to_radians().tan()
}

/// A box's outline in `rect`; `dir` is the side a gain points to.
#[allow(clippy::too_many_lines, reason = "one arm per 2.8 shape")]
fn outline(
    shape: &str,
    rect: Rect,
    fill: Option<Paint>,
    stroke: Stroke,
    dir: Option<Side>,
) -> Option<Shape> {
    let Rect { x, y, w, h } = rect;
    let stroke = Some(stroke);
    let polygon = |points: Vec<Pt>| Shape::Polygon {
        points,
        fill,
        stroke,
    };
    Some(match shape {
        "rectangle" | "stack" | "swimlane" => Shape::Rect {
            rect,
            radius: 0.,
            fill,
            stroke,
        },
        "rounded" | "container" => Shape::Rect {
            rect,
            radius: (w.min(h) / 2.).min(0.56),
            fill,
            stroke,
        },
        "terminal" => Shape::Rect {
            rect,
            radius: w.min(h) / 2.,
            fill,
            stroke,
        },
        "circle" | "state" | "operator" | "accepting" => {
            let d = w.min(h);
            let c = rect.centre();
            Shape::Ellipse {
                rect: Rect::new(c.x - d / 2., c.y - d / 2., d, d),
                fill,
                stroke,
            }
        }
        "takeoff" => {
            // a dot a fraction of the box, filled in its line's colour, as 2.8 draws it
            let d = (w.min(h) * 0.3).max(0.6);
            let c = rect.centre();
            Shape::Ellipse {
                rect: Rect::new(c.x - d / 2., c.y - d / 2., d, d),
                fill: Some(stroke.map_or(Paint::Ink, |s| s.paint)),
                stroke: None,
            }
        }
        "cylinder" => {
            let end = (w * 0.25).min(h / 2.);
            let mut points = Vec::new();
            for i in 0..=12u8 {
                let angle = f32::from(i) * std::f32::consts::PI / 12.;
                points.push(Pt::new(
                    x + w / 2. + w / 2. * angle.cos(),
                    y + end / 2. - end / 2. * angle.sin(),
                ));
            }
            for i in 0..=12u8 {
                let angle = f32::from(i) * std::f32::consts::PI / 12.;
                points.push(Pt::new(
                    x + w / 2. - w / 2. * angle.cos(),
                    y + h - end / 2. + end / 2. * angle.sin(),
                ));
            }
            polygon(points)
        }
        "ellipse" => Shape::Ellipse { rect, fill, stroke },
        "diamond" => polygon(vec![
            Pt::new(x + w / 2., y),
            Pt::new(x + w, y + h / 2.),
            Pt::new(x + w / 2., y + h),
            Pt::new(x, y + h / 2.),
        ]),
        "parallelogram" => {
            let d = lean(h).min(w / 2.);
            polygon(vec![
                Pt::new(x + d, y),
                Pt::new(x + w, y),
                Pt::new(x + w - d, y + h),
                Pt::new(x, y + h),
            ])
        }
        "trapezium" => {
            let d = lean(h).min(w / 2.);
            polygon(vec![
                Pt::new(x + d, y),
                Pt::new(x + w - d, y),
                Pt::new(x + w, y + h),
                Pt::new(x, y + h),
            ])
        }
        "document" => {
            let wave = h / 10.;
            polygon(vec![
                Pt::new(x, y),
                Pt::new(x + w, y),
                Pt::new(x + w, y + h - wave),
                Pt::new(x + 0.75 * w, y + h - 3. * wave),
                Pt::new(x + 0.6 * w, y + h - 2. * wave),
                Pt::new(x + w / 2., y + h - wave),
                Pt::new(x + 0.25 * w, y + h + wave),
                Pt::new(x, y + h - wave),
            ])
        }
        "manualInput" => polygon(vec![
            Pt::new(x, y + h / 4.),
            Pt::new(x + w, y),
            Pt::new(x + w, y + h),
            Pt::new(x, y + h),
        ]),
        "offPage" => polygon(vec![
            Pt::new(x, y),
            Pt::new(x + w, y),
            Pt::new(x + w, y + 0.6 * h),
            Pt::new(x + w / 2., y + h),
            Pt::new(x, y + 0.6 * h),
        ]),
        "gain" => {
            let points = match dir.unwrap_or(Side::Right) {
                Side::Right => vec![(0., 0.), (1., 0.5), (0., 1.)],
                Side::Left => vec![(1., 0.), (0., 0.5), (1., 1.)],
                Side::Bottom => vec![(0., 0.), (1., 0.), (0.5, 1.)],
                Side::Top => vec![(0.5, 0.), (1., 1.), (0., 1.)],
            };
            polygon(
                points
                    .into_iter()
                    .map(|(fx, fy)| Pt::new(x + fx * w, y + fy * h))
                    .collect(),
            )
        }
        _ => return None,
    })
}

/// A state's start arrow: a short line coming into its circle from the side 2.8 records.
fn start_arrow(b: &FlowBox, rect: Rect, stroke: Stroke) -> Option<Shape> {
    let side = b.initial?;
    let c = rect.centre();
    let d = f(b.w.min(b.h)) / 2.;
    let (dx, dy) = side.direction();
    let (dx, dy) = (f(dx), f(dy));
    Some(Shape::Line {
        points: vec![
            Pt::new(c.x + dx * (d + 3.), c.y + dy * (d + 3.)),
            Pt::new(c.x + dx * d, c.y + dy * d),
        ],
        stroke,
        heads: (false, true),
    })
}

/// What a shape has besides its outline: an accepting state's inner circle, a stack's dividers, a
/// swimlane's band and a state's start arrow.
fn shape_extras(b: &FlowBox, rect: Rect, stroke: Stroke) -> Vec<Shape> {
    let line = |a: Pt, b: Pt| Shape::Line {
        points: vec![a, b],
        stroke,
        heads: (false, false),
    };
    match b.shape.as_str() {
        "accepting" => {
            let d = f(b.w.min(b.h)) * 0.55;
            let c = rect.centre();
            let mut shapes = vec![Shape::Ellipse {
                rect: Rect::new(c.x - d / 2., c.y - d / 2., d, d),
                fill: None,
                stroke: Some(stroke),
            }];
            shapes.extend(start_arrow(b, rect, stroke));
            shapes
        }
        "cylinder" => {
            let end = (rect.w * 0.25).min(rect.h / 2.);
            vec![Shape::Curve {
                from: Pt::new(rect.x, rect.y + end / 2.),
                c1: Pt::new(rect.x, rect.y + 7. * end / 6.),
                c2: Pt::new(rect.x + rect.w, rect.y + 7. * end / 6.),
                to: Pt::new(rect.x + rect.w, rect.y + end / 2.),
                stroke,
                heads: (false, false),
            }]
        }
        "stack" => super::geometry::dividers(b)
            .map(|y| line(Pt::new(rect.x, f(y)), Pt::new(rect.x + rect.w, f(y))))
            .collect(),
        "swimlane" => {
            let band = band_of(b);
            vec![line(pt(band.line[0]), pt(band.line[1]))]
        }
        "state" => start_arrow(b, rect, stroke).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn box_item(b: &FlowBox) -> Item {
    let rect = Rect::new(f(b.x), f(b.y), f(b.w), f(b.h));
    let mut shapes = Vec::new();
    let colour = paint(b.stroke.as_deref().unwrap_or_default());
    let fill = b.fill.as_deref().filter(|fill| !fill.is_empty());
    let fill = fill.map(colour_paint);
    if !plain(&b.shape) {
        let stroke = stroke_of(b.stroke.as_deref(), b.dash.as_deref(), b.width);
        shapes.extend(outline(&b.shape, rect, fill, stroke, b.dir));
        shapes.extend(shape_extras(b, rect, stroke));
    }
    let caption = match b.shape.as_str() {
        "swimlane" => {
            let (x, y, width, height) = band_area(b);
            pt((b.x + x + width / 2., b.y + y + height / 2.))
        }
        "container" => Pt::new(rect.centre().x, rect.y + 1.),
        "stack" => Pt::new(rect.centre().x, rect.y + rect.h + 1.),
        _ => rect.centre(),
    };
    if b.shape != "takeoff" && !b.text.trim().is_empty() {
        shapes.push(Shape::Text {
            at: caption,
            text: units_as_text(&b.text),
            size: 12.,
            paint: match fill {
                _ if plain(&b.shape) => colour,
                // it prints black on a fill, so a dark canvas keeps it black there
                Some(_) if b.shape != "stack" => Paint::Rgb(0, 0, 0),
                _ => Paint::Ink,
            },
            backed: false,
        });
    }
    if b.shape == "container"
        && let Some(repeat) = b.repeat.as_deref().map(str::trim).filter(|s| !s.is_empty())
    {
        shapes.push(Shape::Text {
            at: Pt::new(rect.x + rect.w + 2., rect.centre().y),
            text: format!("× {}", units_as_text(repeat)),
            size: 12.,
            paint: Paint::Ink,
            backed: false,
        });
    }
    Item {
        id: b.id.clone(),
        bounds: rect,
        shapes,
        ports: Side::ALL
            .into_iter()
            .map(|side| Port {
                id: side.id().to_owned(),
                at: pt(b.anchor(side)),
            })
            .collect(),
        handles: [
            ("nw", rect.x, rect.y),
            ("ne", rect.x + rect.w, rect.y),
            ("sw", rect.x, rect.y + rect.h),
            ("se", rect.x + rect.w, rect.y + rect.h),
        ]
        .into_iter()
        .map(|(id, x, y)| Port {
            id: id.into(),
            at: Pt::new(x, y),
        })
        .collect(),
        line: false,
    }
}

fn link_item(link: &Link, model: &FlowModel) -> Option<Item> {
    let from = model.find(&link.from)?;
    let to = model.find(&link.to)?;
    let stroke = stroke_of(link.stroke.as_deref(), link.dash.as_deref(), link.width);
    let heads = (
        matches!(link.heads.as_str(), "start" | "both"),
        matches!(link.heads.as_str(), "end" | "both"),
    );
    let place = link.label_pos.unwrap_or(0.5);
    let curve = (from.id == to.id || matches!(link.route.as_str(), "bend" | "curved"))
        .then(|| cubic_points(link, from, to));
    let points = if curve.is_none() {
        path_points(link, from, to)
    } else {
        Vec::new()
    };
    let (shape, spine) = if let Some(curve) = curve {
        let [a, c1, c2, b] = curve.map(pt);
        (
            Shape::Curve {
                from: a,
                c1,
                c2,
                to: b,
                stroke,
                heads,
            },
            vec![a, c1, c2, b],
        )
    } else {
        let points: Vec<_> = points.iter().copied().map(pt).collect();
        (
            Shape::Line {
                points: points.clone(),
                stroke,
                heads,
            },
            points,
        )
    };
    let label = |text, place, side: f32| {
        let (pos, tangent) = on_path(curve, &points, place);
        let length = tangent.x.hypot(tangent.y).max(f32::EPSILON);
        Shape::Text {
            at: Pt::new(
                pos.x + side * tangent.y / length,
                pos.y - side * tangent.x / length,
            ),
            text,
            size: 11.,
            paint: Paint::Ink,
            backed: side == 0.,
        }
    };
    let mut shapes = vec![shape];
    if let Some(text) = link
        .label
        .as_deref()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        let side = match link.label_side.as_deref() {
            Some("left") => 1.,
            Some("right") => -1.,
            _ => 0.,
        };
        shapes.push(label(units_as_text(text), place, side));
    }
    if let Some(sign @ ("+" | "-")) = link.sign.as_deref() {
        shapes.push(label(
            if sign == "-" { "−" } else { "+" }.into(),
            SIGN_AT,
            1.,
        ));
    }
    Some(Item {
        id: link.id.clone(),
        bounds: Rect::around(&spine)?,
        shapes,
        ports: Vec::new(),
        handles: Vec::new(),
        line: true,
    })
}

fn on_path(curve: Option<[(f64, f64); 4]>, points: &[(f64, f64)], t: f64) -> (Pt, Pt) {
    if let Some([a, b, c, d]) = curve {
        let s = 1. - t;
        let eval = |a, b, c, d| {
            (
                s * s * s * a + 3. * s * s * t * b + 3. * s * t * t * c + t * t * t * d,
                3. * s * s * (b - a) + 6. * s * t * (c - b) + 3. * t * t * (d - c),
            )
        };
        let (x, dx) = eval(a.0, b.0, c.0, d.0);
        let (y, dy) = eval(a.1, b.1, c.1, d.1);
        return (pt((x, y)), pt((dx, dy)));
    }
    let (leg, pos) = along(points, t);
    let (a, b) = (points[leg], points[leg + 1]);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    (pt((a.0 + dx * pos, a.1 + dy * pos)), pt((dx, dy)))
}

fn cubic_points(link: &Link, from: &FlowBox, to: &FlowBox) -> [(f64, f64); 4] {
    let add =
        |(x, y): (f64, f64), (dx, dy): (f64, f64), scale: f64| (x + dx * scale, y + dy * scale);
    if from.id == to.id {
        let (dx, dy) = link.from_side.direction();
        let anchor = from.anchor(link.from_side);
        let a = add(anchor, (-dy, dx), 0.6);
        let b = add(anchor, (dy, -dx), 0.6);
        return [
            a,
            add(a, (dx - dy * 0.6, dy + dx * 0.6), 2.5),
            add(b, (dx + dy * 0.6, dy - dx * 0.6), 2.5),
            b,
        ];
    }
    if link.route == "bend" {
        let centre = |b: &FlowBox| (b.x + b.w / 2., b.y + b.h / 2.);
        let (p, q) = (centre(from), centre(to));
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let distance = dx.hypot(dy).max(f64::EPSILON);
        let (ux, uy) = (dx / distance, dy / distance);
        let (sin, cos) = f64::from(BEND).to_radians().sin_cos();
        let out = (cos * ux + sin * uy, cos * uy - sin * ux);
        let back = (-cos * ux + sin * uy, -cos * uy - sin * ux);
        let edge = |b: &FlowBox, (x, y): (f64, f64)| {
            if ROUND_SHAPES.contains(&b.shape.as_str()) {
                b.w.min(b.h) / 2.
            } else {
                (b.w / x.abs().max(f64::EPSILON)).min(b.h / y.abs().max(f64::EPSILON)) / 2.
            }
        };
        let a = add(p, out, edge(from, out));
        let b = add(q, back, edge(to, back));
        let reach = 0.3915 * (b.0 - a.0).hypot(b.1 - a.1);
        return [a, add(a, out, reach), add(b, back, reach), b];
    }
    let [c1, c2] = curve_controls(link, from, to);
    [from.anchor(link.from_side), c1, c2, to.anchor(link.to_side)]
}

pub(super) fn scene(model: &FlowModel) -> Scene {
    Scene {
        items: drawing_order(&model.boxes)
            .into_iter()
            .map(box_item)
            .chain(model.links.iter().filter_map(|l| link_item(l, model)))
            .collect(),
    }
}

/// A shape's small drawing for its palette tile, in a 40 × 16 box.
fn glyph(shape: &str) -> Vec<Shape> {
    let stroke = Stroke {
        paint: Paint::Ink,
        width: 1.6,
        dash: Dash::Solid,
    };
    let round = matches!(shape, "circle" | "state" | "operator" | "accepting");
    let rect = if round {
        Rect::new(13., 1., 14., 14.)
    } else {
        Rect::new(8., 2., 24., 12.)
    };
    if plain(shape) {
        return vec![Shape::Text {
            at: Pt::new(20., 8.),
            text: if shape == "maths" { "x²" } else { "Abc" }.into(),
            size: 12.,
            paint: Paint::Ink,
            backed: false,
        }];
    }
    let rounded = |rect: Rect, radius: f32| Shape::Rect {
        rect,
        radius,
        fill: None,
        stroke: Some(stroke),
    };
    let ellipse = |rect: Rect| Shape::Ellipse {
        rect,
        fill: None,
        stroke: Some(stroke),
    };
    let line = |a: Pt, b: Pt| Shape::Line {
        points: vec![a, b],
        stroke,
        heads: (false, false),
    };
    match shape {
        "rounded" => vec![rounded(rect, 3.)],
        "terminal" => vec![rounded(rect, 6.)],
        "container" => vec![rounded(Rect::new(6., 1., 28., 14.), 3.)],
        "accepting" => vec![ellipse(rect), ellipse(Rect::new(16., 4., 8., 8.))],
        "operator" => vec![
            ellipse(rect),
            Shape::Text {
                at: Pt::new(20., 8.),
                text: "+".into(),
                size: 11.,
                paint: Paint::Ink,
                backed: false,
            },
        ],
        "cylinder" => vec![
            Shape::Rect {
                rect: Rect::new(8., 4., 24., 10.),
                radius: 0.,
                fill: None,
                stroke: Some(stroke),
            },
            ellipse(Rect::new(8., 2., 24., 5.)),
        ],
        "stack" => {
            let rect = Rect::new(13., 2., 14., 12.);
            let mut shapes = vec![Shape::Rect {
                rect,
                radius: 0.,
                fill: None,
                stroke: Some(stroke),
            }];
            shapes.extend([
                line(Pt::new(13., 5.), Pt::new(27., 5.)),
                line(Pt::new(13., 8.), Pt::new(27., 8.)),
                line(Pt::new(13., 11.), Pt::new(27., 11.)),
            ]);
            shapes
        }
        "takeoff" => vec![Shape::Ellipse {
            rect: Rect::new(17., 5., 6., 6.),
            fill: Some(Paint::Ink),
            stroke: None,
        }],
        "swimlane" => vec![
            Shape::Rect {
                rect: Rect::new(6., 1., 28., 14.),
                radius: 0.,
                fill: None,
                stroke: Some(stroke),
            },
            line(Pt::new(6., 5.), Pt::new(34., 5.)),
        ],
        _ => outline(shape, rect, None, stroke, None)
            .into_iter()
            .collect(),
    }
}

const FLOWCHART: [&str; 8] = [
    "rectangle",
    "rounded",
    "diamond",
    "terminal",
    "parallelogram",
    "trapezium",
    "circle",
    "ellipse",
];
const AUTOMATA: [&str; 3] = ["state", "accepting", "circle"];
const BLOCKS: [&str; 6] = [
    "gain",
    "operator",
    "takeoff",
    "container",
    "swimlane",
    "terminal",
];
const DATA: [&str; 5] = ["cylinder", "document", "manualInput", "offPage", "stack"];
const LABELS: [&str; 2] = ["text", "maths"];

/// The shapes each sub-tab offers, filtered to what the mode writes: fletcher has 2.8's full set,
/// TikZ only the shapes its writer draws yet, and Mermaid none (it is written as code).
pub(super) fn palette(fletcher: bool, tab: usize) -> Vec<PaletteGroup> {
    let part = |shape: &str| {
        let label = SHAPES
            .iter()
            .find(|(s, _)| *s == shape)
            .map_or(shape, |(_, label)| *label);
        Part {
            tool: format!("shape:{shape}"),
            label: words::<K>(label).to_owned(),
            glyph: glyph(shape),
            aliases: Vec::new(),
        }
    };
    let group = |label: &str, shapes: &[&str]| -> Option<PaletteGroup> {
        let parts: Vec<Part> = shapes
            .iter()
            .copied()
            .filter(|shape| !fletcher || FLETCHER_SHAPES.contains(shape))
            .map(part)
            .collect();
        (!parts.is_empty()).then(|| PaletteGroup {
            label: words::<K>(label).to_owned(),
            parts,
        })
    };
    let groups = match tab {
        1 => vec![group("Automata", &AUTOMATA), group("Labels", &LABELS)],
        2 => vec![
            group("Control Blocks", &BLOCKS),
            group("Data & I/O", &DATA),
            group("Labels", &LABELS),
        ],
        _ => vec![group("Flowchart", &FLOWCHART), group("Labels", &LABELS)],
    };
    groups.into_iter().flatten().collect()
}
