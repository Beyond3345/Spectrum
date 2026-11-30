//! The vector drawing on the canvas: what 2.8's `Canvas.tsx` drew, as the frame's shapes. One
//! canvas unit is a centimetre of the drawing (y down), a panel set its shift to the right; lines
//! are as thick as they print and labels sit where the code writes them.
//! ponytail: a line's opacity and its tip's shape aren't drawn (the preview shows them); every tip
//! is the frame's arrowhead.

use super::code::{VectorStyle, eq_line_ends, notate, read_style, tick_values};
use super::labels::{PT_PER_CM, Spot, place_vector_labels};
use super::model::{
    Axes, Construction, Dash, Frame, Item, Label, Link, Places, Stroke, TextStyle, VPoint,
    VectorModel, clip_line, placed, right_corners, side_offset, written,
};
use super::sketch::plain;
use crate::format::{Drawing, js_number};
use crate::scene::{
    Dash as LineDash, GridSpec, Item as SceneItem, Paint, Pt, Rect, Scene, Shape,
    Stroke as LineStroke,
};
use crate::studios::kit::{P, Thickness, colour_paint, num};
use std::collections::HashMap;

/// Screen pixels in a centimetre of paper at 100 % (2.8's).
pub(super) const PX_PER_CM: f64 = 36.;
const PT_PX: f64 = PX_PER_CM / PT_PER_CM;
/// `\normalsize` in pt.
const NORMAL_PT: f64 = 10.;

#[allow(
    clippy::cast_possible_truncation,
    reason = "centimetres, far inside f32"
)]
const fn f(value: f64) -> f32 {
    value as f32
}

pub(super) fn grid(drawing: &Drawing) -> GridSpec {
    let style = read_style(drawing.style());
    GridSpec {
        unit: f(PX_PER_CM * style.scale),
        snap: f(style.grid),
        dots: f(style.grid),
        major: Some(1.),
        origin: true,
    }
}

fn font_px(size: Option<&str>) -> f64 {
    let scale = match size {
        Some("tiny") => 0.5,
        Some("scriptsize") => 0.7,
        Some("footnotesize") => 0.8,
        Some("small") => 0.9,
        Some("large") => 1.2,
        Some("Large") => 1.44,
        _ => 1.,
    };
    NORMAL_PT * PT_PX * scale
}

fn paint_of(colour: Option<&str>) -> Paint {
    match colour {
        None | Some("" | "black") => Paint::Ink,
        Some(colour) => colour_paint(colour),
    }
}

/// Each of TikZ's named widths in pt.
fn width_pt(width: Option<&Thickness>) -> f64 {
    match width {
        Some(Thickness::Pt(pt)) => *pt,
        Some(Thickness::Named(name)) => match name.as_str() {
            "ultra thin" => 0.1,
            "very thin" => 0.2,
            "semithick" => 0.6,
            "thick" => 0.8,
            "very thick" => 1.2,
            "ultra thick" => 1.6,
            _ => 0.4,
        },
        None => 0.4,
    }
}

struct Painter<'a> {
    model: &'a VectorModel,
    style: &'a VectorStyle,
    places: &'a Places,
    spots: HashMap<String, Spot>,
}

impl Painter<'_> {
    /// A place in a panel, on the canvas.
    fn world(&self, p: P, panel: &str) -> Pt {
        Pt::new(f(p.x + self.model.shift_of(panel)), f(-p.y))
    }

    fn place(&self, id: &str) -> P {
        self.places.get(id).copied().unwrap_or_default()
    }

    fn there(&self, id: &str) -> bool {
        placed(self.places.get(id))
    }

    /// Screen pixels at 100 % as canvas units.
    fn units(&self, px: f64) -> f32 {
        f(px / (PX_PER_CM * self.style.scale))
    }

    /// A line's look on screen at its printed width: its own, else the Style's.
    fn stroke(
        &self,
        s: &Stroke,
        width: Option<&Thickness>,
        dash: Option<&str>,
        colour: Option<&str>,
    ) -> LineStroke {
        let pt = width_pt(s.width.as_ref().or(width));
        let dash = match &s.dash {
            Some(Dash::Named(name)) => Some(name.as_str()),
            Some(Dash::Pattern(_)) => Some("dashed"),
            None if s.dashed == Some(true) => Some("dashed"),
            None => dash,
        };
        LineStroke {
            paint: paint_of(s.colour.as_deref().or(colour)),
            width: f((pt * PT_PX).max(0.5)),
            dash: match dash {
                Some("dotted") => LineDash::Dotted,
                Some("dashed" | "dash dot") => LineDash::Dashed,
                _ => LineDash::Solid,
            },
        }
    }

    fn look(&self, s: &Stroke) -> LineStroke {
        self.stroke(
            s,
            self.style.width.as_ref(),
            None,
            self.style.colour.as_deref(),
        )
    }

    /// A label set as TikZ sets a node on a side of a place: its anchor there, the text an inner
    /// sep (a third of an em) beyond, and `dist` pt further along each axis.
    fn label(
        &self,
        at: Pt,
        text: &str,
        spot: Option<(&str, f64)>,
        look: &TextStyle,
        paint: Paint,
    ) -> Shape {
        let font = font_px(look.size.as_deref());
        let shown = plain(&notate(text, self.style.notation));
        let (o, dist) = spot.map_or((P::default(), 0.), |(side, dist)| (side_offset(side), dist));
        #[allow(clippy::cast_precision_loss, reason = "a label's length")]
        let (w, h) = (shown.chars().count() as f64 * 0.5 * font, font * 1.1);
        let gap = font / 3. + dist * PT_PX;
        Shape::Text {
            at: Pt::new(
                at.x + self.units(o.x * (gap + w / 2.)),
                at.y - self.units(o.y * (gap + h / 2.)),
            ),
            text: shown,
            size: f(font),
            paint: look.colour.as_deref().map_or(paint, |c| paint_of(Some(c))),
            backed: false,
        }
    }

    /// A label with a side of its own, or where the spacing put it.
    fn spot<'s>(&'s self, id: &str, own: &'s Label) -> Option<(&'s str, f64)> {
        match own.own_side() {
            Some(side) => Some((side, own.dist.unwrap_or(0.))),
            None => self.spots.get(id).map(|s| (s.side, s.dist)),
        }
    }

    fn item(id: &str, shapes: Vec<Shape>, spine: &[Pt], line: bool) -> SceneItem {
        SceneItem {
            id: id.to_owned(),
            bounds: Rect::around(spine).unwrap_or_default(),
            shapes,
            ports: Vec::new(),
            handles: Vec::new(),
            line,
        }
    }

    fn point(&self, p: &VPoint) -> SceneItem {
        let at = self.world(self.place(&p.id), &p.panel);
        let paint = paint_of(p.colour.as_deref().or(self.style.colour.as_deref()));
        let size = p.size.unwrap_or(self.style.point_size);
        let r = self.units((size * PT_PX).max(1.5));
        let around = |r: f32| Rect::new(at.x - r, at.y - r, 2. * r, 2. * r);
        let thin = LineStroke {
            paint,
            width: f(0.4 * PT_PX),
            dash: LineDash::Solid,
        };
        let mut shapes = Vec::new();
        if !p.dotted() {
            // a point with no dot shows faintly, to be found and dragged
            shapes.push(Shape::Ellipse {
                rect: around(self.units(2.5)),
                fill: None,
                stroke: Some(LineStroke {
                    paint: Paint::Muted,
                    ..thin
                }),
            });
        } else if p.shape.as_deref() == Some("cross") {
            for (dx, dy) in [(r, r), (r, -r)] {
                shapes.push(Shape::Line {
                    points: vec![Pt::new(at.x - dx, at.y - dy), Pt::new(at.x + dx, at.y + dy)],
                    stroke: thin,
                    heads: (false, false),
                });
            }
        } else {
            let open = p.shape.as_deref() == Some("open");
            shapes.push(Shape::Ellipse {
                rect: around(r),
                fill: Some(if open { Paint::Paper } else { paint }),
                stroke: open.then_some(thin),
            });
        }
        if let Some(Construction::Ratio {
            a,
            b,
            m,
            n,
            marks: Some(marks),
        }) = &p.of
            && !marks.is_empty()
            && self.there(a)
            && self.there(b)
        {
            let half = |q: Pt| Pt::new((at.x + q.x) / 2., (at.y + q.y) / 2.);
            for (end, part) in [(a, m), (b, n)] {
                let mid = half(self.world(self.place(end), &p.panel));
                let text = format!("${}$", num(*part));
                let look = TextStyle::default();
                shapes.push(self.label(mid, &text, Some((marks, 0.)), &look, Paint::Ink));
            }
        }
        if let Some(label) = written(p.label.as_ref()) {
            let spot = match label.side.as_deref().filter(|s| !s.is_empty()) {
                Some(side) => Some((side, label.dist.unwrap_or(0.))),
                None => self.spots.get(&p.id).map(|s| (s.side, s.dist)),
            };
            shapes.push(self.label(at, &label.text, spot, &label.look, Paint::Ink));
        }
        SceneItem {
            bounds: around(self.units(7.)),
            ..Self::item(&p.id, shapes, &[], false)
        }
    }

    /// A line's label at its place along it.
    fn edge_label(
        &self,
        id: &str,
        a: Pt,
        b: Pt,
        label: Option<&Label>,
        paint: Paint,
    ) -> Option<Shape> {
        let label = written(label)?;
        let pos = f(label.pos.unwrap_or(0.5));
        let at = Pt::new(a.x + (b.x - a.x) * pos, a.y + (b.y - a.y) * pos);
        let spot = self.spot(id, label).or(Some(("above", 0.)));
        Some(self.label(at, &label.text, spot, &label.look, paint))
    }

    fn link(&self, link: &Link, panel: &str, frame: Frame) -> Option<SceneItem> {
        let (a, b) = (self.place(&link.a), self.place(&link.b));
        let (a, b) = if link.kind == "line" {
            clip_line(a, b, frame)?
        } else {
            (a, b)
        };
        let (a, b) = (self.world(a, panel), self.world(b, panel));
        let vector = link.kind == "vector";
        let highlight = link.kind == "highlight";
        let stroke = if highlight {
            let colour = link.stroke.colour.as_deref().filter(|c| !c.is_empty());
            LineStroke {
                paint: paint_of(Some(colour.unwrap_or("blue!50"))),
                ..self.stroke(&link.stroke, Some(&Thickness::Pt(2.5)), None, None)
            }
        } else if vector {
            let width = self
                .style
                .vector_width
                .as_ref()
                .or(self.style.width.as_ref());
            self.stroke(&link.stroke, width, None, self.style.colour.as_deref())
        } else {
            self.look(&link.stroke)
        };
        let tip = |tip: Option<&str>| tip.is_some_and(|t| !t.is_empty() && t != "none");
        let heads = if highlight {
            (false, false)
        } else {
            (
                tip(link.tips.start.as_deref()),
                match link.tips.end.as_deref() {
                    Some(end) => end != "none",
                    None => vector,
                },
            )
        };
        let mut shapes = vec![Shape::Line {
            points: vec![a, b],
            stroke,
            heads,
        }];
        let mid = Pt::new((a.x + b.x) / 2., (a.y + b.y) / 2.);
        if !highlight && link.tips.middle == Some(true) {
            shapes.push(Shape::Line {
                points: vec![a, mid],
                stroke,
                heads: (false, true),
            });
        }
        let ticks = crate::format::js_round(link.ticks.unwrap_or(0.)).clamp(0., 3.);
        let length = a.distance(b);
        if !highlight && ticks >= 1. && length > 0. {
            // 2 pt apart, 6 pt long, square to the line
            let (ux, uy) = ((b.x - a.x) / length, (b.y - a.y) / length);
            let (gap, reach) = (self.units(2. * PT_PX), self.units(3. * PT_PX));
            for i in 0..3u8 {
                let i = f64::from(i);
                if i < ticks {
                    let along = f(i - (ticks - 1.) / 2.) * gap;
                    let c = Pt::new(mid.x + ux * along, mid.y + uy * along);
                    shapes.push(Shape::Line {
                        points: vec![
                            Pt::new(c.x - uy * reach, c.y + ux * reach),
                            Pt::new(c.x + uy * reach, c.y - ux * reach),
                        ],
                        stroke,
                        heads: (false, false),
                    });
                }
            }
        }
        if !highlight {
            // a label written on its line's path takes the line's colour unless it has its own
            shapes.extend(self.edge_label(&link.id, a, b, link.label.as_ref(), stroke.paint));
        }
        Some(Self::item(&link.id, shapes, &[a, b], true))
    }

    /// An arc about c, radius r cm, anticlockwise from one angle to another in degrees.
    fn arc(&self, c: P, r: f64, from: f64, to: f64, panel: &str) -> Vec<Pt> {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few dozen steps round a turn"
        )]
        let steps = (((to - from).abs() / 5.).ceil() as u32).clamp(2, 72);
        (0..=steps)
            .map(|i| {
                let t = (from + (to - from) * f64::from(i) / f64::from(steps)).to_radians();
                self.world(P::new(c.x + r * t.cos(), c.y + r * t.sin()), panel)
            })
            .collect()
    }

    fn axes(&self, axes: &Axes) -> SceneItem {
        let panel = axes.panel.as_str();
        let on = |x: f64, y: f64| self.world(P::new(x, y), panel);
        let ([x0, x1], [y0, y1]) = (axes.x, axes.y);
        let paint = paint_of(axes.colour.as_deref());
        let stroke = LineStroke {
            paint,
            width: f((width_pt(axes.width.as_ref()) * PT_PX).max(0.5)),
            dash: LineDash::Solid,
        };
        let step = axes.step.unwrap_or(1.);
        let mut shapes = Vec::new();
        if axes.grid == Some(true) && step > 0. {
            let very_thin = Thickness::Named("very thin".into());
            let grid = LineStroke {
                paint: paint_of(Some(axes.grid_colour.as_deref().unwrap_or("gray!30"))),
                width: f(
                    (width_pt(axes.grid_width.as_ref().or(Some(&very_thin))) * PT_PX).max(0.5),
                ),
                dash: LineDash::Solid,
            };
            let lines = |lo: f64, hi: f64| {
                let (lo, hi) = (lo.min(hi), lo.max(hi));
                let first = (lo / step).ceil();
                (0..200u32)
                    .map(move |i| (first + f64::from(i)) * step)
                    .take_while(move |v| *v <= hi + 1e-9)
            };
            for x in lines(x0, x1) {
                shapes.push(Shape::Line {
                    points: vec![on(x, y0), on(x, y1)],
                    stroke: grid,
                    heads: (false, false),
                });
            }
            for y in lines(y0, y1) {
                shapes.push(Shape::Line {
                    points: vec![on(x0, y), on(x1, y)],
                    stroke: grid,
                    heads: (false, false),
                });
            }
        }
        let tip = axes.tip.as_deref() != Some("none");
        for ends in [[on(x0, 0.), on(x1, 0.)], [on(0., y0), on(0., y1)]] {
            shapes.push(Shape::Line {
                points: ends.to_vec(),
                stroke,
                heads: (false, tip),
            });
        }
        let plain_look = TextStyle::default();
        let (x_name, y_name) = match &axes.names {
            Some([x, y]) => (x.as_str(), y.as_str()),
            None => ("$x$", "$y$"),
        };
        shapes.push(self.label(
            on(x1, 0.),
            x_name,
            Some(("right", 0.)),
            &plain_look,
            Paint::Ink,
        ));
        shapes.push(self.label(
            on(0., y1),
            y_name,
            Some(("above", 0.)),
            &plain_look,
            Paint::Ink,
        ));
        if axes.ticks == Some(true) {
            let t = axes.tick.unwrap_or(0.08);
            let numbers = TextStyle {
                size: Some(axes.numbers.clone().unwrap_or_else(|| "small".into())),
                colour: None,
            };
            for v in tick_values(axes.x[0], axes.x[1], step) {
                shapes.push(Shape::Line {
                    points: vec![on(v, t), on(v, -t)],
                    stroke,
                    heads: (false, false),
                });
                let text = js_number(crate::format::js_round(v * 1e6) / 1e6);
                shapes.push(self.label(on(v, -t), &text, Some(("below", 0.)), &numbers, paint));
            }
            for v in tick_values(axes.y[0], axes.y[1], step) {
                shapes.push(Shape::Line {
                    points: vec![on(t, v), on(-t, v)],
                    stroke,
                    heads: (false, false),
                });
                let text = js_number(crate::format::js_round(v * 1e6) / 1e6);
                shapes.push(self.label(on(-t, v), &text, Some(("left", 0.)), &numbers, paint));
            }
        }
        if axes.origin == Some(true) {
            shapes.push(self.label(
                on(0., 0.),
                "$O$",
                Some(("below left", 0.)),
                &plain_look,
                Paint::Ink,
            ));
        }
        // picked by its two axes, not by the whole box they span
        Self::item(&axes.id, shapes, &[on(x0, y0), on(x1, y1)], true)
    }

    fn other(&self, item: &Item, panel: &str, frame: Frame) -> Option<SceneItem> {
        let at = |id: &str| self.world(self.place(id), panel);
        Some(match item {
            Item::Link(link) => return self.link(link, panel, frame),
            Item::Axes(axes) => self.axes(axes),
            Item::Polygon(polygon) => {
                let points: Vec<Pt> = polygon.points.iter().map(|id| at(id)).collect();
                let mut outline = points.clone();
                outline.extend(points.first().copied());
                let shapes = vec![
                    Shape::Polygon {
                        points: points.clone(),
                        fill: polygon
                            .fill
                            .as_deref()
                            .filter(|fill| !fill.is_empty())
                            .map(colour_paint),
                        stroke: None,
                    },
                    Shape::Line {
                        points: outline,
                        stroke: self.look(&polygon.stroke),
                        heads: (false, false),
                    },
                ];
                Self::item(&polygon.id, shapes, &points, true)
            }
            Item::Text(note) => {
                let centre = self.world(P::new(note.x, note.y), &note.panel);
                let text = self.label(centre, &note.text, None, &note.look, Paint::Ink);
                let font = font_px(note.look.size.as_deref());
                #[allow(clippy::cast_precision_loss, reason = "a note's length")]
                let w = plain(&note.text).chars().count().max(1) as f64 * 0.5 * font;
                let (w, h) = (self.units(w), self.units(font * 1.3));
                SceneItem {
                    bounds: Rect::new(centre.x - w / 2., centre.y - h / 2., w, h),
                    ..Self::item(&note.id, vec![text], &[], false)
                }
            }
            Item::Right(mark) => {
                let corners = right_corners(
                    self.place(&mark.at),
                    self.place(&mark.toward),
                    mark.flip == Some(true),
                )
                .map(|p| self.world(p, panel));
                let shapes = vec![Shape::Line {
                    points: corners.to_vec(),
                    stroke: self.look(&mark.stroke),
                    heads: (false, false),
                }];
                Self::item(&mark.id, shapes, &corners, true)
            }
            Item::Drop(drop) => {
                let from = self.place(&drop.from);
                let stroke = self.stroke(
                    &drop.stroke,
                    self.style.width.as_ref(),
                    Some("dashed"),
                    self.style.colour.as_deref(),
                );
                let mut points = vec![self.world(from, panel)];
                if drop.axis != "y" {
                    points.push(self.world(P::new(from.x, 0.), panel));
                }
                if drop.axis != "x" {
                    points.insert(0, self.world(P::new(0., from.y), panel));
                }
                let shapes = vec![Shape::Line {
                    points: points.clone(),
                    stroke,
                    heads: (false, false),
                }];
                Self::item(&drop.id, shapes, &points, true)
            }
            Item::Angle(angle) => {
                let (v, a, b) = (
                    self.place(&angle.at),
                    self.place(&angle.from),
                    self.place(&angle.to),
                );
                if v.dist(a) < 1e-9 || v.dist(b) < 1e-9 {
                    return None;
                }
                let r = angle.radius.unwrap_or(0.6);
                let from = (a.y - v.y).atan2(a.x - v.x).to_degrees();
                let mut to = (b.y - v.y).atan2(b.x - v.x).to_degrees();
                while to <= from {
                    to += 360.;
                }
                let stroke = self.look(&angle.stroke);
                let spine = self.arc(v, r, from, to, panel);
                let mut shapes = vec![Shape::Line {
                    points: spine.clone(),
                    stroke,
                    heads: (false, angle.arrow == Some(true)),
                }];
                if angle.double == Some(true) {
                    shapes.push(Shape::Line {
                        points: self.arc(v, r + 0.07, from, to, panel),
                        stroke,
                        heads: (false, false),
                    });
                }
                if let Some(label) = written(angle.label.as_ref()) {
                    let mid = ((from + to) / 2.).to_radians();
                    let e = r + 0.25;
                    let centre =
                        self.world(P::new(v.x + e * mid.cos(), v.y + e * mid.sin()), panel);
                    shapes.push(self.label(centre, &label.text, None, &label.look, Paint::Ink));
                }
                Self::item(&angle.id, shapes, &spine, true)
            }
            Item::Circle(circle) => {
                let (c, p) = (self.place(&circle.centre), self.place(&circle.through));
                let r = c.dist(p);
                if r < 1e-9 {
                    return None;
                }
                let from = (p.y - c.y).atan2(p.x - c.x).to_degrees();
                let mut to = match circle.to.as_deref().filter(|to| !to.is_empty()) {
                    Some(to) => {
                        let t = self.place(to);
                        (t.y - c.y).atan2(t.x - c.x).to_degrees()
                    }
                    None => from + 360.,
                };
                while to <= from {
                    to += 360.;
                }
                let spine = self.arc(c, r, from, to, panel);
                let mut shapes = Vec::new();
                if let Some(fill) = circle.fill.as_deref().filter(|fill| !fill.is_empty()) {
                    shapes.push(Shape::Polygon {
                        points: spine.clone(),
                        fill: Some(colour_paint(fill)),
                        stroke: None,
                    });
                }
                shapes.push(Shape::Line {
                    points: spine.clone(),
                    stroke: self.look(&circle.stroke),
                    heads: (false, false),
                });
                Self::item(&circle.id, shapes, &spine, true)
            }
            Item::EqLine(line) => {
                let (a, b) = eq_line_ends(line.a, line.b, line.c, frame)?;
                let (a, b) = (self.world(a, panel), self.world(b, panel));
                let stroke = self.look(&line.stroke);
                let mut shapes = vec![Shape::Line {
                    points: vec![a, b],
                    stroke,
                    heads: (false, false),
                }];
                shapes.extend(self.edge_label(&line.id, a, b, line.label.as_ref(), stroke.paint));
                Self::item(&line.id, shapes, &[a, b], true)
            }
        })
    }
}

/// The order things are drawn in, bottom first, as the code writes them.
const LAYERS: [&str; 12] = [
    "axes",
    "highlight",
    "polygon",
    "circle",
    "line",
    "eqline",
    "segment",
    "drop",
    "right",
    "angle",
    "vector",
    "text",
];

pub(super) fn scene(model: &VectorModel, drawing: &Drawing) -> Scene {
    let style = read_style(drawing.style());
    let places = model.resolve();
    let painter = Painter {
        model,
        style: &style,
        places: &places,
        spots: place_vector_labels(model, &style, &places),
    };
    let mut items = Vec::new();
    for panel in &model.panels {
        let frame = model.frame_of(&panel.id, &places);
        if let Some(caption) = panel.caption.as_deref().filter(|c| !c.trim().is_empty()) {
            // under what's drawn: the axes' ends, or the points
            let under = if model.has_axes(&panel.id) { 0.6 } else { 0. };
            let centre = painter.world(
                P::new((frame.min_x + frame.max_x) / 2., frame.min_y - under),
                &panel.id,
            );
            let look = TextStyle::default();
            let text = painter.label(centre, caption, None, &look, Paint::Ink);
            let (w, h) = (painter.units(40.), painter.units(16.));
            items.push(SceneItem {
                bounds: Rect::new(centre.x - w / 2., centre.y - h / 2., w, h),
                ..Painter::item(&panel.id, vec![text], &[], false)
            });
        }
        for layer in LAYERS {
            for item in model.items.iter().filter(|i| {
                i.kind() == layer
                    && model.panel_of(i) == panel.id
                    && i.points().iter().all(|id| painter.there(id))
            }) {
                items.extend(painter.other(item, &panel.id, frame));
            }
        }
    }
    for p in model.points.iter().filter(|p| painter.there(&p.id)) {
        items.push(painter.point(p));
    }
    Scene { items }
}
