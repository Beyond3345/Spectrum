use super::code::{fallback, or};
use super::eval::{Expression, Variables, domain};
use super::import::{Separator, delimited, separator_of};
use super::model::{PlotModel, Series, Source};
use super::series::{
    Point, fit_points, fit_range, histogram, least_squares, line_samples, points_of,
    signal_parameters, smooth_through, waveform_points,
};

/// Sampled geometry. A missing coordinate marks a gap in a curve.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub x: f64,
    pub y: Option<f64>,
    pub error: Option<f64>,
    pub label: String,
}

fn sample(x: f64, y: Option<f64>) -> Sample {
    Sample {
        x,
        y,
        error: None,
        label: String::new(),
    }
}

fn point(p: Point) -> Sample {
    Sample {
        x: p.x,
        y: Some(p.y),
        error: p.error,
        label: p.label,
    }
}

pub fn sample_series(s: &Series, model: &PlotModel) -> Vec<Sample> {
    match s.source {
        Source::Function | Source::Parametric | Source::Polar => curve(s, model),
        Source::Points => {
            let points = points_of(&s.points);
            if s.smooth && points.len() > 2 {
                smooth_through(&points, model.xmode == "log", model.ymode == "log")
                    .into_iter()
                    .map(|(p, _)| point(p))
                    .collect()
            } else {
                points.into_iter().map(point).collect()
            }
        }
        Source::Data => inline_points(s),
        Source::Fit => {
            let points = fit_points(s, model);
            let Some((intercept, slope)) = least_squares(&points, s.origin) else {
                return Vec::new();
            };
            let (lo, hi) = fit_range(&points, model);
            let (lo, hi) = (
                Expression::constant(&s.from).unwrap_or(lo),
                Expression::constant(&s.to).unwrap_or(hi),
            );
            abscissae(model, lo, hi, line_samples(model))
                .into_iter()
                .map(|x| sample(x, Some(intercept + slope * x)))
                .collect()
        }
        Source::Signal if matches!(s.signal.as_str(), "sine" | "rectified") => {
            let (amp, period) = signal_parameters(s);
            let (a, b) = (fallback(&s.from, 0.), fallback(&s.to, 1.));
            domain(a, b, s.sample_count(100, 10_000))
                .map(|x| {
                    let value = amp * (std::f64::consts::TAU * x / period).sin();
                    sample(
                        x,
                        Some(if s.signal == "rectified" {
                            value.abs()
                        } else {
                            value
                        }),
                    )
                })
                .collect()
        }
        Source::Signal => waveform_points(s)
            .into_iter()
            .map(|[x, y]| sample(x, Some(y)))
            .collect(),
        Source::Piecewise => s
            .pieces
            .iter()
            .flat_map(|piece| {
                let segment = Series {
                    source: Source::Function,
                    expr: piece.expr.clone(),
                    from: piece.from.clone(),
                    to: piece.to.clone(),
                    ..s.clone()
                };
                curve(&segment, model)
                    .into_iter()
                    .chain([sample(f64::NAN, None)])
            })
            .collect(),
        Source::Histogram => {
            let bins = histogram(s);
            bins.windows(2)
                .map(|bin| sample(f64::midpoint(bin[0].0, bin[1].0), Some(bin[0].1)))
                .collect()
        }
        Source::Quiver | Source::Surface => Vec::new(),
    }
}

/// `count` places from `a` to `b`, evenly spaced as the x axis has them.
pub(crate) fn abscissae(model: &PlotModel, a: f64, b: f64, count: u32) -> Vec<f64> {
    if model.xmode == "log" && a > 0. && b > 0. {
        domain(a.ln(), b.ln(), count).map(f64::exp).collect()
    } else {
        domain(a, b, count).collect()
    }
}

fn curve(s: &Series, model: &PlotModel) -> Vec<Sample> {
    let default = match s.source {
        Source::Polar => "1",
        Source::Parametric => "t",
        _ => "x",
    };
    let Some(expr) = Expression::parse(or(s.expr.trim(), default)) else {
        return Vec::new();
    };
    let (a, b) = (
        Expression::constant(&s.from).unwrap_or(-2.),
        Expression::constant(&s.to).unwrap_or(2.),
    );
    let count = s.sample_count(100, 10_000);
    if s.source == Source::Function {
        return abscissae(model, a, b, count)
            .into_iter()
            .map(|x| {
                sample(
                    x,
                    expr.evaluate(Variables {
                        x,
                        ..Variables::default()
                    }),
                )
            })
            .collect();
    }
    let horizontal = Expression::parse(or(s.expr_x.trim(), "t"));
    domain(a, b, count)
        .map(|t| {
            let vars = Variables {
                t,
                ..Variables::default()
            };
            let y = expr.evaluate(vars);
            if s.source == Source::Polar {
                sample(y.map_or(f64::NAN, |r| r * t.cos()), y.map(|r| r * t.sin()))
            } else {
                sample(
                    horizontal
                        .as_ref()
                        .and_then(|x| x.evaluate(vars))
                        .unwrap_or(f64::NAN),
                    y,
                )
            }
        })
        .collect()
}

pub(crate) fn data_separator(s: &Series) -> Separator {
    Separator::from_model(&s.sep)
        .or_else(|| separator_of(&s.file))
        .unwrap_or_else(|| {
            if s.inline.is_empty() {
                Separator::Space
            } else {
                Separator::detect(&s.inline)
            }
        })
}

pub(super) fn inline_points(s: &Series) -> Vec<Sample> {
    let separator = data_separator(s);
    let rows = delimited(&s.inline, separator);
    let Some(head) = rows.first() else {
        return Vec::new();
    };
    let column = |key: &str, default| {
        if key.is_empty() {
            Some(default)
        } else {
            key.parse::<usize>()
                .ok()
                .or_else(|| head.iter().position(|item| item == key))
        }
    };
    let (Some(x), Some(y)) = (column(&s.x, 0), column(&s.y, 1)) else {
        return Vec::new();
    };
    let error = if s.yerr.is_empty() {
        None
    } else {
        column(&s.yerr, 2)
    };
    let parse = |text: &str| {
        if separator == Separator::Semicolon {
            super::eval::number(&text.replacen(',', ".", 1))
        } else {
            super::eval::number(text)
        }
    };
    rows.iter()
        .filter_map(|row| {
            Some(Sample {
                x: parse(row.get(x)?)?,
                y: Some(parse(row.get(y)?)?),
                error: error
                    .and_then(|i| row.get(i))
                    .and_then(|v| parse(v))
                    .map(f64::abs),
                label: String::new(),
            })
        })
        .collect()
}

#[allow(
    clippy::many_single_char_names,
    reason = "plot coordinates follow the formula"
)]
pub(crate) fn grid_axes(s: &Series, max: u32) -> (Vec<f64>, Vec<f64>) {
    let a = Expression::constant(&s.from).unwrap_or(-2.);
    let b = Expression::constant(&s.to).unwrap_or(2.);
    let c = Expression::constant(&s.y_from).unwrap_or(a);
    let d = Expression::constant(&s.y_to).unwrap_or(b);
    let count = s.sample_count(15, max);
    (domain(a, b, count).collect(), domain(c, d, count).collect())
}
