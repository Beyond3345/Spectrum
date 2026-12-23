//! Each item of a vector drawing as the canvas's shapes: axes with their ticks and grid, and
//! polygons, notes, marks, drops, angles, circles and lines from equations.

use super::{LineDash, LineStroke, PT_PX, Painter, f, font_px, paint_of, width_pt};
use crate::format::js_number;
use crate::scene::{Item as SceneItem, Paint, Pt, Rect, Shape};
use crate::studios::kit::{P, Thickness, colour_paint};
use crate::studios::maths::code::{eq_line_ends, tick_values};
use crate::studios::maths::model::{Axes, EqLine, Frame, Item, TextStyle, right_corners, written};
use crate::studios::maths::sketch::plain;

impl Painter<'_> {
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

    /// A line that misses the frame, which the file draws nothing of: a faint stub at the frame's
    /// corner nearest to it, along it, so it can still be picked and put right.
    fn stray_line(&self, line: &EqLine, panel: &str, frame: Frame) -> SceneItem {
        let away = |p: &P| (line.a * p.x + line.b * p.y + line.c).abs();
        let corner = [
            P::new(frame.min_x, frame.min_y),
            P::new(frame.max_x, frame.min_y),
            P::new(frame.min_x, frame.max_y),
            P::new(frame.max_x, frame.max_y),
        ]
        .into_iter()
        .min_by(|p, q| away(p).total_cmp(&away(q)))
        .unwrap_or_default();
        let n = line.a.hypot(line.b);
        let along = if n > 0. {
            P::new(-line.b / n / 2., line.a / n / 2.)
        } else {
            P::new(0.5, 0.)
        };
        let ends = [
            self.world(P::new(corner.x - along.x, corner.y - along.y), panel),
            self.world(P::new(corner.x + along.x, corner.y + along.y), panel),
        ];
        let shape = Shape::Line {
            points: ends.to_vec(),
            stroke: LineStroke {
                paint: Paint::Muted,
                dash: LineDash::Dashed,
                ..LineStroke::INK
            },
            heads: (false, false),
        };
        Self::item(&line.id, vec![shape], &ends, true)
    }

    #[allow(clippy::too_many_lines, reason = "one arm for each kind of item")]
    pub(super) fn other(&self, item: &Item, panel: &str, frame: Frame) -> Option<SceneItem> {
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
                let stroke = Self::stroke(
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
                // TikZ's angle radius is the paper's, whatever the picture's scale
                let paper = 1. / self.style.scale;
                let r = angle.radius.unwrap_or(0.6) * paper;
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
                        points: self.arc(v, r + 0.07 * paper, from, to, panel),
                        stroke,
                        heads: (false, false),
                    });
                }
                if let Some(label) = written(angle.label.as_ref()) {
                    let mid = ((from + to) / 2.).to_radians();
                    let e = r + 0.25 * paper;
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
                let Some((a, b)) = eq_line_ends(line.a, line.b, line.c, frame) else {
                    return Some(self.stray_line(line, panel, frame));
                };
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
