//! An annotation on the canvas, as 2.8's `Canvas.tsx` sketches it. A material's pattern shows as a
//! tint of its line colour, and a light fill as its colour at 15 % over white, since the canvas
//! paints no transparency.

#![allow(
    clippy::many_single_char_names,
    reason = "points and ways named as 2.8's geometry names them: p, q, u, n"
)]

use super::Annotation;
use super::geometry::{
    MARK_CROSS_CM, ROUNDED_CM, SURFACE_HALF_CM, SURFACE_HIGH_CM, SURFACE_LINES_CM, boxed, compass,
    dimension, hatch_segments, head_cm, leader_way, loop_line, mark_pt, place_way,
};
use crate::draw::colour::{paint, tint};
use crate::draw::{GRID_CM, GRID_PX, P, PT_PER_GRID, f};
use crate::scene::{Dash, Item, Paint, Port, Pt, Rect, Seg, Shape, Stroke};

/// An annotation's line width on screen at 100 %, as the wires' 1.4 px stands for circuitikz's
/// thin.
fn width_px(width: &str) -> f32 {
    match width {
        "semithick" => 1.9,
        "thick" => 2.4,
        "very thick" => 3.4,
        _ => 1.4,
    }
}

/// Text beside a mark, a dimension or a leader, in pixels at 100 %.
const TEXT_PX: f32 = 12.;

/// Screen pixels in a PDF point at 100 %.
fn px_per_pt() -> f64 {
    f64::from(GRID_PX) / PT_PER_GRID
}

/// The shapes drawn so far and every point they reach, for the item's bounds.
struct Sketch {
    shapes: Vec<Shape>,
    spots: Vec<Pt>,
    stroke: Stroke,
    paint: Paint,
}

impl Sketch {
    fn add(&mut self, shape: Shape, spots: &[P]) {
        self.spots.extend(spots.iter().map(|p| p.on_canvas()));
        self.shapes.push(shape);
    }

    fn line(&mut self, points: &[P], stroke: Stroke) {
        let on: Vec<Pt> = points.iter().map(|p| p.on_canvas()).collect();
        self.add(
            Shape::Line {
                points: on,
                stroke,
                heads: (false, false),
            },
            points,
        );
    }

    /// Strokes, each from its first point to its second.
    fn strokes(&mut self, pairs: &[(P, P)], stroke: Stroke) {
        if pairs.is_empty() {
            return;
        }
        let segments = pairs
            .iter()
            .flat_map(|(p, q)| [Seg::Move(p.on_canvas()), Seg::Line(q.on_canvas())])
            .collect();
        let spots: Vec<P> = pairs.iter().flat_map(|(p, q)| [*p, *q]).collect();
        self.add(
            Shape::Path {
                segments,
                fill: None,
                stroke: Some(stroke),
            },
            &spots,
        );
    }

    /// An arrowhead at `at`, pointing along `dir`, as arrows.meta draws it.
    fn head(&mut self, a: &Annotation, at: P, dir: P) {
        let len = dir.x.hypot(dir.y);
        let u = if len > 0. {
            P::new(dir.x / len, dir.y / len)
        } else {
            P::new(1., 0.)
        };
        let n = P::new(-u.y, u.x);
        let l = head_cm(a.head_size.as_deref()) / GRID_CM;
        let head = a.head.as_deref().unwrap_or_default();
        let half = l * if matches!(head, "triangle" | "to") {
            0.5
        } else {
            0.375
        };
        let back = |s: f64| P::new(at.x - u.x * l * s, at.y - u.y * l * s);
        let side = |s: f64| back(1.).plus(P::new(n.x * half * s, n.y * half * s));
        let solid = Stroke {
            dash: Dash::Solid,
            ..self.stroke
        };
        let points = match head {
            "to" => return self.line(&[side(1.), at, side(-1.)], solid),
            "stealth" => vec![at, side(1.), back(0.675), side(-1.)],
            _ => vec![at, side(1.), side(-1.)],
        };
        let on = points.iter().map(|p| p.on_canvas()).collect();
        let (fill, stroke) = if head == "triangle" {
            (None, Some(solid))
        } else {
            (Some(self.paint), None)
        };
        self.add(
            Shape::Polygon {
                points: on,
                fill,
                stroke,
            },
            &points,
        );
    }

    /// Text beside a point, its near edge TikZ's inner sep from it, the way `dir` says.
    fn beside(&mut self, at: P, dir: P, text: &str) {
        let shown: String = text
            .chars()
            .filter(|c| !matches!(c, '$' | '{' | '}'))
            .collect();
        let chars = f64::from(u16::try_from(shown.chars().count()).unwrap_or(u16::MAX));
        let (w, h) = (
            chars * 0.55 * f64::from(TEXT_PX) / f64::from(GRID_PX),
            1.2 * f64::from(TEXT_PX) / f64::from(GRID_PX),
        );
        let inner = 3.33 / PT_PER_GRID;
        let c = P::new(
            at.x + dir.x * (w / 2. + inner),
            at.y + dir.y * (h / 2. + inner),
        );
        self.text(c, &shown, (w, h), false);
    }

    fn text(&mut self, c: P, text: &str, (w, h): (f64, f64), backed: bool) {
        let shape = Shape::Text {
            at: c.on_canvas(),
            text: text.to_owned(),
            size: TEXT_PX,
            paint: self.paint,
            backed,
        };
        self.add(
            shape,
            &[
                c.minus(P::new(w / 2., h / 2.)),
                c.plus(P::new(w / 2., h / 2.)),
            ],
        );
    }
}

/// TikZ's to path with a bend: its two control points, at 0.3915 of the length along the out and
/// in angles.
fn bend_controls(p: P, q: P, bend: f64) -> (P, P) {
    let d = p.distance(q) * 0.3915;
    let a = (q.y - p.y).atan2(q.x - p.x);
    let out = a + bend.to_radians();
    let into = a + std::f64::consts::PI - bend.to_radians();
    (
        P::new(p.x + d * out.cos(), p.y + d * out.sin()),
        P::new(q.x + d * into.cos(), q.y + d * into.sin()),
    )
}

/// An annotation as the canvas draws it: picked by its outline when it's open, its handles its
/// points.
pub fn item(a: &Annotation) -> Item {
    // a boundary is circuitikz's 0.8pt (thick) unless given a width
    let width = a.width.as_deref().unwrap_or(if a.shape == "boundary" {
        "thick"
    } else {
        "thin"
    });
    // a dimension, the ▽ mark and a point mark are never dashed
    let dash = match a.dash.as_deref() {
        _ if matches!(a.shape.as_str(), "dimension" | "surface" | "mark") => Dash::Solid,
        Some("dotted") => Dash::Dotted,
        Some("dashed" | "dash dot") => Dash::Dashed,
        _ => Dash::Solid,
    };
    let ink = paint(a.colour.as_deref().unwrap_or_default());
    let stroke = Stroke {
        paint: ink,
        width: width_px(width),
        dash,
    };
    let mut s = Sketch {
        shapes: Vec::new(),
        spots: Vec::new(),
        stroke,
        paint: ink,
    };
    match a.shape.as_str() {
        "line" | "leader" => open_line(&mut s, a),
        "cross" => {
            let size = a.size.unwrap_or(0.5);
            s.strokes(
                &cross(a.points.first().copied().unwrap_or_default(), size),
                stroke,
            );
        }
        "boundary" => {
            s.line(&a.points, stroke);
            let pairs: Vec<(P, P)> = hatch_segments(a)
                .into_iter()
                .flat_map(|seg| seg.strokes)
                .collect();
            s.strokes(
                &pairs,
                Stroke {
                    width: 1.4,
                    dash: Dash::Solid,
                    ..stroke
                },
            );
        }
        "surface" => surface(&mut s, a),
        "mark" => mark(&mut s, a),
        "dimension" => {
            let g = dimension(a);
            let [p, q] = g.ends;
            s.line(&g.ends, stroke);
            s.head(a, p, p.minus(q));
            s.head(a, q, q.minus(p));
            s.strokes(&g.extensions, stroke);
            if let Some(text) = a.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                if a.text_at.as_deref() == Some("gap") {
                    let shown: String = text.chars().filter(|c| *c != '$').collect();
                    s.text(g.mid, &shown, (0., 0.), true);
                } else {
                    s.beside(g.mid, compass(g.out), text);
                }
            }
        }
        _ => closed(&mut s, a),
    }
    let handles = a
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| Port {
            id: i.to_string(),
            at: p.on_canvas(),
        })
        .collect::<Vec<_>>();
    s.spots.extend(handles.iter().map(|h| h.at));
    Item {
        id: a.id.clone(),
        bounds: Rect::around(&s.spots)
            .unwrap_or(Rect::new(0., 0., 0., 0.))
            .grown(0.3),
        shapes: s.shapes,
        ports: Vec::new(),
        handles,
        line: matches!(
            a.shape.as_str(),
            "line" | "leader" | "boundary" | "dimension"
        ),
    }
}

/// A cross's two strokes, `s` grid steps each way from its middle.
fn cross(c: P, s: f64) -> [(P, P); 2] {
    [
        (P::new(c.x - s, c.y - s), P::new(c.x + s, c.y + s)),
        (P::new(c.x - s, c.y + s), P::new(c.x + s, c.y - s)),
    ]
}

/// A line or a leader: straight or bent on every segment, its tips along the path where it meets
/// them, a leader's words at its first point.
fn open_line(s: &mut Sketch, a: &Annotation) {
    let p = &a.points;
    let arrows = a.arrows.as_deref().unwrap_or_default();
    let bend = a.bend.filter(|b| *b != 0.);
    if bend.is_none() {
        s.line(p, s.stroke);
    }
    for i in 1..p.len() {
        let (c1, c2) = bend.map_or((p[i], p[i - 1]), |b| bend_controls(p[i - 1], p[i], b));
        if bend.is_some() {
            let shape = Shape::Curve {
                from: p[i - 1].on_canvas(),
                c1: c1.on_canvas(),
                c2: c2.on_canvas(),
                to: p[i].on_canvas(),
                stroke: s.stroke,
                heads: (false, false),
            };
            s.add(shape, &[p[i - 1], c1, c2, p[i]]);
        }
        if i == 1 && arrows.starts_with('<') {
            s.head(a, p[0], p[0].minus(c1));
        }
        if i == p.len() - 1 && arrows.ends_with('>') {
            s.head(a, p[i], p[i].minus(c2));
        }
    }
    if a.shape == "leader"
        && let Some(at) = p.first()
    {
        let text = a
            .text
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .unwrap_or(crate::i18n::t(
                spectrum_ui::i18n::diagram::annotate::Key::TextPlaceholder,
            ));
        s.beside(*at, leader_way(a), text);
    }
}

/// The ▽ mark standing on its point, and the two lines under it.
fn surface(s: &mut Sketch, a: &Annotation) {
    let p = a.points.first().copied().unwrap_or_default();
    let g = |cm: f64| cm / GRID_CM;
    let corners = [
        p,
        p.plus(P::new(-g(SURFACE_HALF_CM), g(SURFACE_HIGH_CM))),
        p.plus(P::new(g(SURFACE_HALF_CM), g(SURFACE_HIGH_CM))),
    ];
    let mut segments = vec![
        Seg::Move(corners[0].on_canvas()),
        Seg::Line(corners[1].on_canvas()),
        Seg::Line(corners[2].on_canvas()),
        Seg::Close,
    ];
    let mut spots = corners.to_vec();
    for (down, half) in SURFACE_LINES_CM {
        let (from, to) = (
            p.plus(P::new(-g(half), -g(down))),
            p.plus(P::new(g(half), -g(down))),
        );
        segments.extend([Seg::Move(from.on_canvas()), Seg::Line(to.on_canvas())]);
        spots.extend([from, to]);
    }
    s.add(
        Shape::Path {
            segments,
            fill: None,
            stroke: Some(s.stroke),
        },
        &spots,
    );
}

/// A point: a dot filled in the line colour, or a cross, and its letter.
fn mark(s: &mut Sketch, a: &Annotation) {
    let at = a.points.first().copied().unwrap_or_default();
    if a.cross {
        s.strokes(&cross(at, MARK_CROSS_CM / GRID_CM), s.stroke);
    } else {
        let pt: f64 = mark_pt(a.width.as_deref()).parse().unwrap_or(1.);
        let r = (pt * px_per_pt()).max(2.) / f64::from(GRID_PX);
        let corners = [at.minus(P::new(r, r)), at.plus(P::new(r, r))];
        let rect = Rect::spanning(corners[0].on_canvas(), corners[1].on_canvas());
        s.add(
            Shape::Ellipse {
                rect,
                fill: Some(s.paint),
                stroke: None,
            },
            &corners,
        );
    }
    if let Some(text) = a.text.as_deref().filter(|t| !t.trim().is_empty()) {
        s.beside(at, place_way(a.place.as_deref()), text.trim());
    }
}

/// A rectangle, an ellipse or a polygon, with its liquid's or solid's tint, its light fill and its
/// loop arrow.
fn closed(s: &mut Sketch, a: &Annotation) {
    let material = a.material.as_deref().and_then(super::material_tint);
    let fill = match (material, a.pattern.as_deref()) {
        (Some(_), Some(_)) => Some(tint(a.colour.as_deref().unwrap_or_default(), 0.25)),
        (Some(t), None) => Some(paint(t)),
        _ => a.fill.as_deref().map(|c| tint(c, 0.15)),
    };
    let stroke = (!(material.is_some() && a.no_outline)).then_some(s.stroke);
    let (c, rx, ry) = boxed(a);
    let corners = [P::new(c.x - rx, c.y + ry), P::new(c.x + rx, c.y - ry)];
    let rect = Rect::spanning(corners[0].on_canvas(), corners[1].on_canvas());
    match a.shape.as_str() {
        "polygon" => {
            let points = a.points.iter().map(|p| p.on_canvas()).collect();
            s.add(
                Shape::Polygon {
                    points,
                    fill,
                    stroke,
                },
                &a.points,
            );
        }
        "rect" => {
            let radius = if a.rounded {
                (ROUNDED_CM / GRID_CM).min(rx).min(ry)
            } else {
                0.
            };
            s.add(
                Shape::Rect {
                    rect,
                    radius: f(radius),
                    fill,
                    stroke,
                },
                &corners,
            );
        }
        _ => s.add(Shape::Ellipse { rect, fill, stroke }, &corners),
    }
    if a.loop_.as_deref().is_some_and(|l| !l.is_empty()) {
        let (from, to) = loop_line(a);
        s.head(a, to, to.minus(from));
    }
}
