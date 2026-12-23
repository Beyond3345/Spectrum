//! Canvas rendering (`Scene`) for Plots & Data (`studios/plots`).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::similar_names,
    reason = "plot axis bounds and grid coordinates live cleanly in f32/f64"
)]

use super::annotations::slope_step;
use super::code::fallback;
use super::eval::{Expression, Variables, number};
use super::files::Files;
use super::model::{Annotation, AnnotationKind, PlotModel, Series, Source};
use super::series::{fit_points, least_squares, line_samples, near, waveform_points};
use super::typst_data::{abscissae, sample_series};
use crate::draw::text::plain;
use crate::scene::{Dash, GridSpec, Item, Paint, Pt, Rect, Scene, Shape, Stroke};
use crate::studios::kit::{colour_paint, to_precision};

const PANEL_W: f32 = 8.0;
const PANEL_H: f32 = 5.4;

const SERIES_PALETTE: [(u8, u8, u8); 6] = [
    (31, 78, 156),
    (184, 52, 46),
    (36, 134, 86),
    (168, 102, 24),
    (112, 68, 168),
    (20, 128, 144),
];

pub(crate) fn grid() -> GridSpec {
    GridSpec {
        unit: 40.,
        snap: 0.25,
        dots: 0.5,
        major: Some(1.),
        origin: false,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bounds {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub xlog: bool,
    pub ylog: bool,
    pub xrev: bool,
}

/// A value on an axis `span` long, to two decimals, or to as many as show a two-hundredth of a
/// shorter one.
fn rounded(value: f64, span: f64) -> f64 {
    let places = (200. / span.abs()).log10().ceil().clamp(2., 300.);
    let step = 10_f64.powf(places);
    if (value * step).is_finite() {
        to_precision((value * step).round() / step, 10)
    } else {
        value
    }
}

impl Bounds {
    /// The x a click at `pt` means.
    pub(crate) fn x_at(self, rect: Rect, pt: Pt) -> f64 {
        let x = self.x_from_scene(rect, pt);
        rounded(x, if self.xlog { x } else { self.x1 - self.x0 })
    }

    /// The length of the x axis, or of the y axis; `None` where it counts in powers of ten.
    pub(crate) fn span(self, y: bool) -> Option<f64> {
        let (log, span) = if y {
            (self.ylog, self.y1 - self.y0)
        } else {
            (self.xlog, self.x1 - self.x0)
        };
        (!log).then_some(span)
    }

    /// 1, or on an axis so short that 1 is more than TeX's largest length away, its middle.
    pub(crate) fn one_or_near(self, y: bool) -> String {
        let Some(span) = self.span(y) else {
            return "1".into();
        };
        let from = if y { self.y0 } else { self.x0 };
        if (1. - from).abs() <= 50. * span {
            return "1".into();
        }
        near(from + span / 2., span)
    }

    /// How far a secant or area reaches before its end is set: 1, or part of a shorter axis.
    pub(crate) fn reach(self) -> f64 {
        let span = self.x1 - self.x0;
        if self.xlog || span >= 2. {
            1.
        } else {
            rounded(span / 4., span)
        }
    }

    fn map_x(self, raw: f64) -> Option<f64> {
        if !raw.is_finite() {
            return None;
        }
        if self.xlog {
            (raw > 0.).then(|| raw.log10())
        } else {
            Some(raw)
        }
    }

    fn map_y(self, raw: f64) -> Option<f64> {
        if !raw.is_finite() {
            return None;
        }
        if self.ylog {
            (raw > 0.).then(|| raw.log10())
        } else {
            Some(raw)
        }
    }

    /// Where bars, stems and shading stand: at 0, or at the foot of a log axis, which has no 0.
    fn base(self) -> f64 {
        if self.ylog { 10_f64.powf(self.y0) } else { 0. }
    }

    fn to_scene(self, rect: Rect, raw_x: f64, raw_y: f64) -> Option<Pt> {
        let mx = self.map_x(raw_x)?;
        let my = self.map_y(raw_y)?;
        let dx = (self.x1 - self.x0).abs().max(f64::MIN_POSITIVE);
        let dy = (self.y1 - self.y0).abs().max(f64::MIN_POSITIVE);
        let mut nx = ((mx - self.x0) / dx).clamp(-0.05, 1.05);
        if self.xrev {
            nx = 1.0 - nx;
        }
        let ny = ((my - self.y0) / dy).clamp(-0.05, 1.05);
        Some(Pt::new(
            rect.x + nx as f32 * rect.w,
            rect.y + rect.h - ny as f32 * rect.h,
        ))
    }

    fn x_from_scene(self, rect: Rect, pt: Pt) -> f64 {
        let mut nx = f64::from((pt.x - rect.x) / rect.w.max(1e-4)).clamp(0.0, 1.0);
        if self.xrev {
            nx = 1.0 - nx;
        }
        let mx = self.x0 + nx * (self.x1 - self.x0);
        if self.xlog { 10_f64.powf(mx) } else { mx }
    }
}

fn series_points(s: &Series, model: &PlotModel) -> Vec<(f64, Option<f64>, Option<f64>)> {
    if s.source == Source::Signal && !matches!(s.signal.as_str(), "sine" | "rectified") {
        let pts = waveform_points(s);
        return pts.into_iter().map(|[x, y]| (x, Some(y), None)).collect();
    }
    if s.source == Source::Surface {
        let mut out = Vec::new();
        let (x0, x1) = (fallback(&s.from, -2.), fallback(&s.to, 2.));
        let (y0, y1) = (fallback(&s.y_from, x0), fallback(&s.y_to, x1));
        if let Some(expr) = Expression::parse(&s.expr) {
            for r in 0..=4 {
                let y = y0 + (y1 - y0) * f64::from(r) / 4.;
                for c in 0..=16 {
                    let x = x0 + (x1 - x0) * f64::from(c) / 16.;
                    let z = expr.evaluate(Variables { x, y, t: x });
                    let px = x + (y - f64::midpoint(y0, y1)) * 0.25;
                    let py = z.map(|zv| zv + (y - f64::midpoint(y0, y1)) * 0.25);
                    out.push((px, py, None));
                }
                out.push((f64::NAN, None, None));
            }
        }
        return out;
    }
    sample_series(s, model)
        .into_iter()
        .map(|sm| (sm.x, sm.y, sm.error))
        .collect()
}

pub(crate) fn compute_bounds(model: &PlotModel) -> Bounds {
    let xlog = model.xmode == "log";
    let ylog = model.ymode == "log";
    let xrev = model.x_reverse;
    let map_x = |v: f64| {
        if xlog {
            (v > 0.).then(|| v.log10())
        } else {
            v.is_finite().then_some(v)
        }
    };
    let map_y = |v: f64| {
        if ylog {
            (v > 0.).then(|| v.log10())
        } else {
            v.is_finite().then_some(v)
        }
    };

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for s in &model.series {
        for (x, y, _) in series_points(s, model) {
            if let (Some(mx), Some(my)) = (map_x(x), y.and_then(map_y)) {
                min_x = min_x.min(mx);
                max_x = max_x.max(mx);
                min_y = min_y.min(my);
                max_y = max_y.max(my);
            }
        }
    }
    if !min_x.is_finite() || !max_x.is_finite() {
        (min_x, max_x) = if xlog { (0., 2.) } else { (-2., 2.) };
    }
    if !min_y.is_finite() || !max_y.is_finite() {
        (min_y, max_y) = if ylog { (0., 2.) } else { (0., 4.) };
    }
    let flat = |lo: f64, hi: f64| hi - lo <= 1e-9 * lo.abs().max(hi.abs());
    if flat(min_x, max_x) {
        min_x -= 1.;
        max_x += 1.;
    }
    if flat(min_y, max_y) {
        min_y -= 1.;
        max_y += 1.;
    }
    let limit = |text: &str| number(text).or_else(|| Expression::constant(text));
    let x0 = limit(&model.xmin).and_then(map_x).unwrap_or(min_x);
    let x1 = limit(&model.xmax).and_then(map_x).unwrap_or(max_x);
    let y0 = limit(&model.ymin).and_then(map_y).unwrap_or(min_y);
    let y1 = limit(&model.ymax).and_then(map_y).unwrap_or(max_y);
    Bounds {
        x0: x0.min(x1),
        x1: x0.max(x1),
        y0: y0.min(y1),
        y1: y0.max(y1),
        xlog,
        ylog,
        xrev,
    }
}

fn series_paint(s: &Series, index: usize) -> Paint {
    if !s.colour.is_empty() {
        return colour_paint(&s.colour);
    }
    let (r, g, b) = SERIES_PALETTE[index % SERIES_PALETTE.len()];
    Paint::Rgb(r, g, b)
}

fn axis_item(id: &str, model: &PlotModel, rect: Rect, bounds: Bounds) -> Item {
    let mut shapes = vec![Shape::Rect {
        rect,
        radius: 0.,
        fill: Some(Paint::Paper),
        stroke: Some(Stroke {
            paint: Paint::Ink,
            width: 1.2,
            dash: Dash::Solid,
        }),
    }];
    if model.grid != "none" {
        let grid_stroke = Stroke {
            paint: Paint::Muted,
            width: 0.7,
            dash: Dash::Dashed,
        };
        for i in 1_u8..4 {
            let f = f32::from(i) / 4.;
            let x = rect.x + rect.w * f;
            let y = rect.y + rect.h * f;
            shapes.push(Shape::Line {
                points: vec![Pt::new(x, rect.y), Pt::new(x, rect.y + rect.h)],
                stroke: grid_stroke,
                heads: (false, false),
            });
            shapes.push(Shape::Line {
                points: vec![Pt::new(rect.x, y), Pt::new(rect.x + rect.w, y)],
                stroke: grid_stroke,
                heads: (false, false),
            });
        }
    }
    let title = plain(&model.title);
    if !title.trim().is_empty() {
        shapes.push(Shape::Text {
            at: Pt::new(rect.x + rect.w / 2., rect.y - 0.35),
            text: title,
            size: 12.5,
            paint: Paint::Ink,
            backed: false,
        });
    }
    let xlabel = plain(&model.xlabel);
    if !xlabel.trim().is_empty() {
        shapes.push(Shape::Text {
            at: Pt::new(rect.x + rect.w / 2., rect.y + rect.h + 0.45),
            text: xlabel,
            size: 11.,
            paint: Paint::Ink,
            backed: false,
        });
    }
    let ylabel = plain(&model.ylabel);
    if !ylabel.trim().is_empty() {
        shapes.push(Shape::Text {
            at: Pt::new(rect.x - 0.65, rect.y + rect.h / 2.),
            text: ylabel,
            size: 11.,
            paint: Paint::Ink,
            backed: false,
        });
    }
    // Corner tick values
    let (width, height) = (bounds.x1 - bounds.x0, bounds.y1 - bounds.y0);
    let fmt_tick = |v: f64, span: f64, log: bool| {
        let val = if log { 10_f64.powf(v) } else { v };
        let span = if log { val } else { span };
        crate::format::js_number(rounded(val, span))
    };
    shapes.push(Shape::Text {
        at: Pt::new(rect.x, rect.y + rect.h + 0.22),
        text: fmt_tick(
            if bounds.xrev { bounds.x1 } else { bounds.x0 },
            width,
            bounds.xlog,
        ),
        size: 9.5,
        paint: Paint::Muted,
        backed: false,
    });
    shapes.push(Shape::Text {
        at: Pt::new(rect.x + rect.w, rect.y + rect.h + 0.22),
        text: fmt_tick(
            if bounds.xrev { bounds.x0 } else { bounds.x1 },
            width,
            bounds.xlog,
        ),
        size: 9.5,
        paint: Paint::Muted,
        backed: false,
    });
    shapes.push(Shape::Text {
        at: Pt::new(rect.x - 0.3, rect.y + rect.h),
        text: fmt_tick(bounds.y0, height, bounds.ylog),
        size: 9.5,
        paint: Paint::Muted,
        backed: false,
    });
    shapes.push(Shape::Text {
        at: Pt::new(rect.x - 0.3, rect.y),
        text: fmt_tick(bounds.y1, height, bounds.ylog),
        size: 9.5,
        paint: Paint::Muted,
        backed: false,
    });
    Item {
        id: id.to_owned(),
        bounds: rect.grown(0.55),
        shapes,
        ports: Vec::new(),
        handles: Vec::new(),
        line: false,
    }
}

fn series_item(
    s: &Series,
    index: usize,
    model: &PlotModel,
    rect: Rect,
    bounds: Bounds,
) -> Option<Item> {
    let paint = series_paint(s, index);
    let dash = match s.line.as_str() {
        "dashed" => Dash::Dashed,
        "dotted" | "dashdotted" => Dash::Dotted,
        _ => Dash::Solid,
    };
    let stroke = Stroke {
        paint,
        width: 1.6,
        dash,
    };
    let mut shapes = Vec::new();
    let mut seen = Vec::new();
    let raw = series_points(s, model);
    if s.bars || s.source == Source::Histogram {
        let n = raw.len().max(1) as f32;
        let bar_w = (rect.w / (n * 1.6)).clamp(0.12, 0.45);
        for (rx, ry, _) in &raw {
            if let Some(y) = ry
                && let (Some(top), Some(base)) = (
                    bounds.to_scene(rect, *rx, *y),
                    bounds.to_scene(rect, *rx, bounds.base()),
                )
            {
                let y0 = top.y.min(base.y);
                let h = (top.y - base.y).abs().max(0.04);
                seen.push(top);
                shapes.push(Shape::Rect {
                    rect: Rect::new(top.x - bar_w / 2., y0, bar_w, h),
                    radius: 0.,
                    fill: Some(paint),
                    stroke: Some(stroke),
                });
            }
        }
    } else {
        let mut run = Vec::new();
        for (rx, ry, err) in &raw {
            if let Some(y) = ry
                && let Some(p) = bounds.to_scene(rect, *rx, *y)
            {
                seen.push(p);
                run.push(p);
                if s.stem
                    && let Some(base) = bounds.to_scene(rect, *rx, bounds.base())
                {
                    shapes.push(Shape::Line {
                        points: vec![base, p],
                        stroke,
                        heads: (false, false),
                    });
                }
                if let Some(e) = err
                    && *e > 0.
                    && let (Some(hi), Some(lo)) = (
                        bounds.to_scene(rect, *rx, *y + *e),
                        bounds.to_scene(rect, *rx, *y - *e),
                    )
                {
                    shapes.push(Shape::Line {
                        points: vec![lo, hi],
                        stroke: Stroke {
                            paint,
                            width: 1.0,
                            dash: Dash::Solid,
                        },
                        heads: (false, false),
                    });
                }
                if s.marks || s.source == Source::Points {
                    shapes.push(Shape::Ellipse {
                        rect: Rect::new(p.x - 0.06, p.y - 0.06, 0.12, 0.12),
                        fill: Some(paint),
                        stroke: None,
                    });
                }
            } else if run.len() >= 2 && s.line != "none" {
                shapes.push(Shape::Line {
                    points: std::mem::take(&mut run),
                    stroke,
                    heads: (false, false),
                });
            } else {
                run.clear();
            }
        }
        if run.len() >= 2 && s.line != "none" {
            shapes.push(Shape::Line {
                points: run,
                stroke,
                heads: (false, false),
            });
        }
    }
    if shapes.is_empty() {
        return None;
    }
    Some(Item {
        id: s.id.clone(),
        bounds: Rect::around(&seen)?.grown(0.1),
        shapes,
        ports: Vec::new(),
        handles: Vec::new(),
        line: true,
    })
}

fn eval_series_at(model: &PlotModel, series_id: &str, x: f64) -> Option<f64> {
    let s = model
        .series
        .iter()
        .find(|s| s.id == series_id)
        .or_else(|| model.series.first())?;
    match s.source {
        Source::Function => Expression::parse(&s.expr)?.evaluate(Variables { x, y: 0., t: x }),
        Source::Fit => {
            let pts = fit_points(s, model);
            let (b0, b1) = least_squares(&pts, s.origin)?;
            Some(b0 + b1 * x)
        }
        _ => None,
    }
}

/// Points of a series between two x values (or all of them), sampled for a formula and taken
/// as drawn for points, a data table or a fit. A missing point ends the shading rather than
/// closing a wrong shape across it.
fn curve_samples(
    model: &PlotModel,
    id: &str,
    range: Option<(f64, f64)>,
    count: usize,
) -> Option<Vec<(f64, f64)>> {
    let series = model.series.iter().find(|s| s.id == id)?;
    if matches!(series.source, Source::Function | Source::Fit) {
        let (from, to) = (fallback(&series.from, -2.), fallback(&series.to, 2.));
        let (a, b) = range.unwrap_or_else(|| (from.min(to), from.max(to)));
        let count = count.max(1);
        let mut points = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let x = a + (b - a) * i as f64 / count as f64;
            points.push((x, eval_series_at(model, id, x)?));
        }
        return Some(points);
    }
    let points: Vec<(f64, f64)> = series_points(series, model)
        .into_iter()
        .filter_map(|(x, y, _)| {
            let y = y?;
            range
                .is_none_or(|(a, b)| x >= a && x <= b)
                .then_some((x, y))
        })
        .collect();
    (points.len() >= 2).then_some(points)
}

fn polygon(
    top: &[(f64, f64)],
    bottom: &[(f64, f64)],
    bounds: Bounds,
    rect: Rect,
    paint: Paint,
) -> Option<(Shape, Vec<Pt>)> {
    let mut points: Vec<Pt> = top
        .iter()
        .filter_map(|(x, y)| bounds.to_scene(rect, *x, *y))
        .collect();
    points.extend(
        bottom
            .iter()
            .rev()
            .filter_map(|(x, y)| bounds.to_scene(rect, *x, *y)),
    );
    (points.len() >= 3).then(|| {
        (
            Shape::Polygon {
                points: points.clone(),
                fill: Some(paint),
                stroke: None,
            },
            points,
        )
    })
}

fn area_shape(
    ann: &Annotation,
    model: &PlotModel,
    rect: Rect,
    bounds: Bounds,
    at_val: f64,
    paint: Paint,
) -> Option<(Shape, Vec<Pt>)> {
    let to_val = number(&ann.to).or_else(|| Expression::constant(&ann.to))?;
    let (a, b) = (at_val.min(to_val), at_val.max(to_val));
    let top = curve_samples(model, &ann.series, Some((a, b)), 20)?;
    let bottom = if ann.series2.is_empty() {
        vec![(a, bounds.base()), (b, bounds.base())]
    } else {
        curve_samples(model, &ann.series2, Some((a, b)), 20)?
    };
    polygon(&top, &bottom, bounds, rect, paint)
}

/// A shaded band between two series with no [a, b]: it fills the whole run both share.
fn area_band(
    ann: &Annotation,
    model: &PlotModel,
    rect: Rect,
    bounds: Bounds,
    paint: Paint,
) -> Option<(Shape, Vec<Pt>)> {
    let top = curve_samples(model, &ann.series, None, 50)?;
    let bottom = if ann.series2.is_empty() {
        let (a, b) = (top.first()?.0, top.last()?.0);
        vec![(a, bounds.base()), (b, bounds.base())]
    } else {
        curve_samples(model, &ann.series2, None, 50)?
    };
    polygon(&top, &bottom, bounds, rect, paint)
}

fn secant_or_tangent(
    ann: &Annotation,
    model: &PlotModel,
    rect: Rect,
    bounds: Bounds,
    at_val: f64,
    paint: Paint,
) -> Option<(Shape, [Pt; 2])> {
    let y1 = eval_series_at(model, &ann.series, at_val)?;
    let (x2, y2) = if ann.kind == AnnotationKind::Secant {
        let to_val = number(&ann.to).or_else(|| Expression::constant(&ann.to))?;
        (to_val, eval_series_at(model, &ann.series, to_val)?)
    } else {
        let width = if bounds.xlog {
            10_f64.powf(bounds.x1) - 10_f64.powf(bounds.x0)
        } else {
            bounds.x1 - bounds.x0
        };
        let eps = if bounds.xlog {
            1e-3 * at_val
        } else {
            slope_step(at_val, width)
        };
        let ym = eval_series_at(model, &ann.series, at_val - eps)?;
        let yp = eval_series_at(model, &ann.series, at_val + eps)?;
        let slope = (yp - ym) / (2. * eps);
        let dx = width * 0.25;
        (at_val + dx, y1 + slope * dx)
    };
    let (p1, p2) = (
        bounds.to_scene(rect, at_val, y1)?,
        bounds.to_scene(rect, x2, y2)?,
    );
    let along = |x: f64| y1 + (y2 - y1) * (x - at_val) / (x2 - at_val);
    let points = abscissae(model, at_val, x2, line_samples(model));
    Some((
        Shape::Line {
            points: points
                .into_iter()
                .filter_map(|x| bounds.to_scene(rect, x, along(x)))
                .collect(),
            stroke: Stroke {
                paint,
                width: 1.5,
                dash: Dash::Solid,
            },
            heads: (false, false),
        },
        [p1, p2],
    ))
}

/// Where a label sits from its point: the inspector's above, below, left, right and the point's
/// own above right.
fn text_offset(place: &str) -> (f32, f32) {
    match place {
        "below" => (0., 0.38),
        "left" => (-0.42, 0.),
        "right" => (0.42, 0.),
        "above" => (0., -0.32),
        "above left" => (-0.32, -0.22),
        _ => (0.25, -0.22),
    }
}

fn annotation_item(
    ann: &Annotation,
    model: &PlotModel,
    rect: Rect,
    bounds: Bounds,
) -> Option<Item> {
    let paint = if ann.colour.is_empty() {
        Paint::Hue
    } else {
        colour_paint(&ann.colour)
    };
    let at_val = number(&ann.at).or_else(|| Expression::constant(&ann.at));
    let mut shapes = Vec::new();
    let mut seen = Vec::new();
    if ann.kind == AnnotationKind::Area {
        // [a, b] shades that range; with neither, the whole band between the two series.
        let band = at_val.is_none() && ann.to.trim().is_empty();
        let (shape, pts) = if band {
            area_band(ann, model, rect, bounds, paint)?
        } else {
            area_shape(ann, model, rect, bounds, at_val?, paint)?
        };
        seen.extend(pts);
        shapes.push(shape);
    } else {
        let at_val = at_val?;
        match ann.kind {
            AnnotationKind::Area => {}
            AnnotationKind::Line => {
                let (p1, p2) = if ann.axis == "y" {
                    (
                        bounds.to_scene(rect, bounds.x0, at_val)?,
                        bounds.to_scene(rect, bounds.x1, at_val)?,
                    )
                } else {
                    (
                        bounds.to_scene(rect, at_val, bounds.y0)?,
                        bounds.to_scene(rect, at_val, bounds.y1)?,
                    )
                };
                seen.extend([p1, p2]);
                shapes.push(Shape::Line {
                    points: vec![p1, p2],
                    stroke: Stroke {
                        paint,
                        width: 1.2,
                        dash: Dash::Dashed,
                    },
                    heads: (false, false),
                });
            }
            AnnotationKind::Tangent | AnnotationKind::Secant => {
                let (shape, pts) = secant_or_tangent(ann, model, rect, bounds, at_val, paint)?;
                seen.extend(pts);
                shapes.push(shape);
            }
            AnnotationKind::Point | AnnotationKind::Label => {
                let y = eval_series_at(model, &ann.series, at_val).unwrap_or(0.);
                let p = bounds.to_scene(rect, at_val, y)?;
                seen.push(p);
                if ann.kind == AnnotationKind::Point {
                    // as TeX drops them: to the axes through 0, else to the frame's own corner
                    let through =
                        !matches!(model.axes.as_str(), "" | "box") && !(bounds.xlog || bounds.ylog);
                    let foot = if through {
                        let (x, y) = (
                            0_f64.clamp(bounds.x0, bounds.x1),
                            0_f64.clamp(bounds.y0, bounds.y1),
                        );
                        bounds.to_scene(rect, x, y)?
                    } else {
                        Pt::new(rect.x, rect.y + rect.h)
                    };
                    let line = vec![Pt::new(foot.x, p.y), p, Pt::new(p.x, foot.y)];
                    seen.extend(&line);
                    shapes.push(Shape::Line {
                        points: line,
                        stroke: Stroke {
                            paint,
                            width: 1.,
                            dash: Dash::Dashed,
                        },
                        heads: (false, false),
                    });
                }
                shapes.push(Shape::Ellipse {
                    rect: Rect::new(p.x - 0.09, p.y - 0.09, 0.18, 0.18),
                    fill: Some(paint),
                    stroke: None,
                });
                if !ann.text.trim().is_empty() {
                    let place = if ann.place.is_empty() {
                        if ann.kind == AnnotationKind::Point {
                            "above right"
                        } else {
                            "above"
                        }
                    } else {
                        ann.place.as_str()
                    };
                    let (dx, dy) = text_offset(place);
                    shapes.push(Shape::Text {
                        at: Pt::new(p.x + dx, p.y + dy),
                        text: plain(&ann.text),
                        size: 10.5,
                        paint,
                        backed: true,
                    });
                }
            }
        }
    }
    if shapes.is_empty() {
        return None;
    }
    Some(Item {
        id: ann.id.clone(),
        bounds: Rect::around(&seen)?.grown(0.15),
        shapes,
        ports: Vec::new(),
        handles: Vec::new(),
        line: matches!(
            ann.kind,
            AnnotationKind::Line | AnnotationKind::Tangent | AnnotationKind::Secant
        ),
    })
}

/// What stands in the frame for a series its file has no points for.
fn note_item(id: &str, text: String, row: usize, rect: Rect) -> Item {
    let at = Pt::new(rect.x + rect.w / 2., rect.y + 0.5 + 0.4 * row as f32);
    let half = Pt::new((text.chars().count() as f32 * 0.075).min(rect.w / 2.), 0.18);
    Item {
        id: id.to_owned(),
        bounds: Rect::new(at.x - half.x, at.y - half.y, 2. * half.x, 2. * half.y),
        shapes: vec![Shape::Text {
            at,
            text,
            size: 10.5,
            paint: Paint::Muted,
            backed: true,
        }],
        ports: Vec::new(),
        handles: Vec::new(),
        line: false,
    }
}

fn render_panel(prefix: &str, model: &PlotModel, files: &Files, rect: Rect, items: &mut Vec<Item>) {
    let bounds = compute_bounds(model);
    items.push(axis_item(&format!("{prefix}axis"), model, rect, bounds));
    let start = items.len();
    let series = model.series.iter().enumerate();
    items.extend(series.filter_map(|(ix, s)| series_item(s, ix, model, rect, bounds)));
    let annotations = model.annotations.iter();
    items.extend(annotations.filter_map(|a| annotation_item(a, model, rect, bounds)));
    let notes = model
        .series
        .iter()
        .filter_map(|s| Some((s, files.note(s)?)));
    let notes = notes.enumerate();
    items.extend(notes.map(|(row, (s, note))| note_item(&s.id, note, row, rect)));
    // two panels can each have an s1
    for item in &mut items[start..] {
        item.id.insert_str(0, prefix);
    }
}

/// The frame of the plot, or of each panel of a group.
pub(crate) fn panel_rects(model: &PlotModel) -> Vec<Rect> {
    if model.panels.is_empty() {
        return vec![Rect::new(-PANEL_W / 2., -PANEL_H / 2., PANEL_W, PANEL_H)];
    }
    let cols = model.group_width();
    let (pw, ph, gap) = (5.2_f32, 3.6_f32, 1.1_f32);
    (0..model.panels.len())
        .map(|ix| {
            let (r, c) = (ix / cols, ix % cols);
            Rect::new(c as f32 * (pw + gap), r as f32 * (ph + gap), pw, ph)
        })
        .collect()
}

/// `model`: with its files' points in it ([`Files::drawn`]).
pub(super) fn scene(model: &PlotModel, files: &Files) -> Scene {
    let mut items = Vec::new();
    let rects = panel_rects(model);
    if model.panels.is_empty() {
        render_panel("", model, files, rects[0], &mut items);
    }
    for (ix, (panel, rect)) in model.panels.iter().zip(rects).enumerate() {
        render_panel(&format!("p{ix}-"), panel, files, rect, &mut items);
    }
    Scene { items }
}
