//! A flowchart on the canvas: each box and arrow as shapes, the palette's parts and their small
//! drawings.

use super::model::{
    FlowBox, FlowModel, Link, SHAPES, Side, along, curve_controls, path_points, plain,
};
use crate::scene::{Dash, Item, Paint, Port, Pt, Rect, Scene, Shape, Stroke};
use crate::studio::{PaletteGroup, Part};
use crate::units::units_as_text;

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
        paint: stroke.and_then(Paint::hex).unwrap_or(Paint::Ink),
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

/// A box's outline in `rect`.
fn outline(shape: &str, rect: Rect, fill: Option<Paint>, stroke: Stroke) -> Option<Shape> {
    let Rect { x, y, w, h } = rect;
    let stroke = Some(stroke);
    let polygon = |points: Vec<Pt>| Shape::Polygon {
        points,
        fill,
        stroke,
    };
    Some(match shape {
        "rectangle" => Shape::Rect {
            rect,
            radius: 0.,
            fill,
            stroke,
        },
        "rounded" => Shape::Rect {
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
        "circle" => {
            let d = w.min(h);
            let c = rect.centre();
            Shape::Ellipse {
                rect: Rect::new(c.x - d / 2., c.y - d / 2., d, d),
                fill,
                stroke,
            }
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
        _ => return None,
    })
}

fn box_item(b: &FlowBox) -> Item {
    let rect = Rect::new(f(b.x), f(b.y), f(b.w), f(b.h));
    let mut shapes = Vec::new();
    let colour = b
        .stroke
        .as_deref()
        .and_then(Paint::hex)
        .unwrap_or(Paint::Ink);
    if !plain(&b.shape) {
        let fill = b.fill.as_deref().and_then(Paint::hex);
        shapes.extend(outline(
            &b.shape,
            rect,
            fill,
            stroke_of(b.stroke.as_deref(), b.dash.as_deref(), b.width),
        ));
    }
    if !b.text.trim().is_empty() {
        shapes.push(Shape::Text {
            at: rect.centre(),
            text: units_as_text(&b.text),
            size: 12.,
            paint: if plain(&b.shape) { colour } else { Paint::Ink },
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
        handles: Vec::new(),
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
    let (shape, spine, middle) = if link.route == "curved" {
        let [c1, c2] = curve_controls(link, from, to);
        let (a, b) = (pt(from.anchor(link.from_side)), pt(to.anchor(link.to_side)));
        let (c1, c2) = (pt(c1), pt(c2));
        let middle = Pt::new(
            (a.x + 3. * c1.x + 3. * c2.x + b.x) / 8.,
            (a.y + 3. * c1.y + 3. * c2.y + b.y) / 8.,
        );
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
            middle,
        )
    } else {
        let points = path_points(link, from, to);
        let (leg, pos) = along(&points, place);
        let (a, b) = (points[leg], points[leg + 1]);
        let middle = pt((a.0 + (b.0 - a.0) * pos, a.1 + (b.1 - a.1) * pos));
        let points: Vec<Pt> = points.into_iter().map(pt).collect();
        (
            Shape::Line {
                points: points.clone(),
                stroke,
                heads,
            },
            points,
            middle,
        )
    };
    let mut shapes = vec![shape];
    if let Some(label) = link
        .label
        .as_deref()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        // beside the line, on the left or right of the way it goes; else on it
        let beside = match link.label_side.as_deref() {
            Some("left") => Pt::new(middle.x - 0.2, middle.y - 1.),
            Some("right") => Pt::new(middle.x + 0.2, middle.y + 1.),
            _ => middle,
        };
        shapes.push(Shape::Text {
            at: beside,
            text: units_as_text(label),
            size: 11.,
            paint: Paint::Ink,
            backed: link.label_side.is_none(),
        });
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

pub(super) fn scene(model: &FlowModel) -> Scene {
    Scene {
        items: model
            .boxes
            .iter()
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
    let rect = if shape == "circle" {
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
    let rounded = |radius: f32| Shape::Rect {
        rect,
        radius,
        fill: None,
        stroke: Some(stroke),
    };
    match shape {
        "rounded" => vec![rounded(3.)],
        "terminal" => vec![rounded(6.)],
        _ => outline(shape, rect, None, stroke).into_iter().collect(),
    }
}

pub(super) fn palette() -> Vec<PaletteGroup> {
    let part = |(shape, label): &(&str, &str)| Part {
        tool: format!("shape:{shape}"),
        label: (*label).to_owned(),
        glyph: glyph(shape),
        aliases: Vec::new(),
    };
    let (boxes, labels) = SHAPES.split_at(8);
    vec![
        PaletteGroup {
            label: "Nodes & blocks".into(),
            parts: boxes.iter().map(part).collect(),
        },
        PaletteGroup {
            label: "Labels".into(),
            parts: labels.iter().map(part).collect(),
        },
    ]
}
