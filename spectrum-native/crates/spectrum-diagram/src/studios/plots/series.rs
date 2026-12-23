use crate::format::js_number;
use crate::studios::kit::{P, cubic_points, label_tex, tikz_colour, to_precision};

use super::code::{domain_key, fallback, or};
use super::eval::{Expression, number, written};
use super::import::{Separator, separator_of};
use super::model::{AnnotationKind, Piece, PlotModel, Series, Source};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub error: Option<f64>,
    pub label: String,
}

pub fn points_of(text: &str) -> Vec<Point> {
    text.split(['\n', ';'])
        .filter_map(|line| {
            let (values, label) = line.split_once('=').unwrap_or((line, ""));
            let values: Vec<f64> = values
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .map(number)
                .collect::<Option<_>>()?;
            let [x, y, ..] = values[..] else { return None };
            Some(Point {
                x,
                y,
                error: values.get(2).map(|v| v.abs()),
                label: label.trim().into(),
            })
        })
        .collect()
}

pub fn least_squares(points: &[Point], origin: bool) -> Option<(f64, f64)> {
    let n = f64::from(u32::try_from(points.len()).ok()?);
    let (sx, sy, sxx, sxy) = points
        .iter()
        .fold((0., 0., 0., 0.), |(sx, sy, sxx, sxy), p| {
            (sx + p.x, sy + p.y, sxx + p.x * p.x, sxy + p.x * p.y)
        });
    let (a, b) = if origin {
        (0., sxy / sxx)
    } else {
        let denominator = n * sxx - sx * sx;
        if n < 2. || denominator.abs() <= 1e-12 * n * sxx {
            return None;
        }
        let slope = (n * sxy - sx * sy) / denominator;
        ((sy - slope * sx) / n, slope)
    };
    (a.is_finite() && b.is_finite()).then_some((a, b))
}

pub(crate) fn fit_points(series: &Series, model: &PlotModel) -> Vec<Point> {
    model
        .series
        .iter()
        .find(|s| s.id == series.of && s.source == Source::Points)
        .map_or_else(Vec::new, |s| points_of(&s.points))
}

/// A number of a line's equation, a power of ten written out: in TeX, or as plain text.
fn in_equation(value: f64, digits: usize, tex: bool) -> String {
    let text = js_number(to_precision(value, digits));
    let Some((figures, power)) = text.split_once('e') else {
        return text;
    };
    let power = power.trim_start_matches('+');
    if tex {
        return format!(r"{figures} \times 10^{{{power}}}");
    }
    let raised = power.chars().map(|c| match c.to_digit(10) {
        Some(d) => ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][d as usize],
        None => '⁻',
    });
    format!("{figures} × 10{}", raised.collect::<String>())
}

/// The fitted line as `a + bx`, for TeX's maths or as plain text.
pub fn fit_equation(
    series: &Series,
    model: &PlotModel,
    digits: usize,
    tex: bool,
) -> Option<String> {
    let points = fit_points(series, model);
    let (a, b) = least_squares(&points, series.origin)?;
    let f = |v| in_equation(v, digits, tex);
    let slope = match f(b.abs()).as_str() {
        "1" => "x".into(),
        slope => format!("{slope}x"),
    };
    // an intercept that is only the rounding of the points' own heights
    let height = points.iter().fold(0., |max: f64, p| max.max(p.y.abs()));
    Some(if series.origin || a.abs() < 1e-9 * height {
        format!("{}{slope}", if b < 0. { "-" } else { "" })
    } else {
        format!("{} {} {slope}", f(a), if b < 0. { "-" } else { "+" })
    })
}

pub(crate) fn smooth_through(points: &[Point], log_x: bool, log_y: bool) -> Vec<(Point, bool)> {
    let transform = |v: f64, log| if log { v.log10() } else { v };
    let back = |v: f64, log| to_precision(if log { 10_f64.powf(v) } else { v }, 6);
    let positions: Vec<_> = points
        .iter()
        .map(|p| P::new(transform(p.x, log_x), transform(p.y, log_y)))
        .collect();
    let mut out = Vec::new();
    for (i, point) in points.iter().enumerate() {
        if let Some(&b) = positions.get(i + 1) {
            let a = positions[i];
            let before = i.checked_sub(1).map_or(a, |j| positions[j]);
            let after = positions.get(i + 2).copied().unwrap_or(b);
            let c1 = a.plus(b.minus(before).times(0.2775));
            let c2 = b.minus(after.minus(a).times(0.2775));
            out.push((point.clone(), true));
            out.extend(
                cubic_points(a, c1, c2, b, 12)
                    .into_iter()
                    .skip(1)
                    .take(11)
                    .filter_map(|p| {
                        let (x, y) = (back(p.x, log_x), back(p.y, log_y));
                        (x.is_finite() && y.is_finite()).then_some((
                            Point {
                                x,
                                y,
                                ..Point::default()
                            },
                            false,
                        ))
                    }),
            );
        } else {
            out.push((point.clone(), true));
        }
    }
    out
}

pub(crate) fn exact(value: f64) -> String {
    js_number(to_precision(value, 10))
}

/// A number as 2.8 rounds it, to three decimals, or in full where those would lose it: `scale` is
/// the size of what it is read against (the range it is in, the height of its curve).
fn rounded(value: f64, scale: f64) -> f64 {
    let short = (value * 1000.).round() / 1000.;
    if (short - value).abs() <= 2e-3 * scale.abs() {
        short
    } else {
        to_precision(value, 10)
    }
}

/// [`rounded`], as it is written.
pub(crate) fn near(value: f64, scale: f64) -> String {
    js_number(rounded(value, scale))
}

/// A range as pgfplots takes it, `lo:hi`.
pub(crate) fn range(lo: f64, hi: f64) -> String {
    format!("{}:{}", near(lo, hi - lo), near(hi, hi - lo))
}

fn style(s: &Series) -> Vec<String> {
    let marks = s.marks || s.line == "none";
    let mut options = Vec::new();
    if !s.colour.is_empty() {
        options.push(format!("color={}", tikz_colour(&s.colour)));
    }
    match s.line.as_str() {
        "none" => options.push("only marks".into()),
        "" | "solid" => {}
        line => options.push(line.into()),
    }
    if marks && !s.mark.is_empty() {
        options.push(format!("mark={}", s.mark));
    }
    if marks && !s.colour.is_empty() {
        options.push(format!(
            "every mark/.append style={{fill={}}}",
            tikz_colour(&s.colour)
        ));
    }
    if s.bars {
        options.push("ybar, fill=.!30, area legend".into());
    } else if s.stem {
        options.push("ycomb".into());
    }
    if !marks && (s.bars || !s.stem) {
        options.push("no markers".into());
    }
    options
}

fn breaks(s: &Series, model: &PlotModel, samples: u32) -> Option<(f64, f64)> {
    if model.ymode == "log" {
        return None;
    }
    if let (Some(lo), Some(hi)) = (number(&model.ymin), number(&model.ymax))
        && lo < hi
    {
        return Some((lo - (hi - lo), hi + (hi - lo)));
    }
    if !s.breaks {
        return None;
    }
    let (a, b) = (Expression::constant(&s.from)?, Expression::constant(&s.to)?);
    if b - a == 0. {
        return None;
    }
    let mut ys: Vec<_> = Expression::parse(&s.expr)?
        .sample(a, b, samples)
        .into_iter()
        .filter_map(|(_, y)| y)
        .collect();
    if ys.len() < 2 {
        return None;
    }
    ys.sort_by(f64::total_cmp);
    let (lo, hi) = (ys[ys.len() / 10], ys[(9 * ys.len()).div_ceil(10) - 1]);
    let span = if hi - lo == 0. { 1. } else { hi - lo };
    Some((lo - span, hi + span))
}

const ERRORS: &str = "error bars/y dir=both, error bars/y explicit";

fn plot(prefix: &str, options: impl IntoIterator<Item = String>, what: &str) -> String {
    let options = options
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    format!("{prefix}[{options}] {what};")
}

fn addplot(options: Vec<String>, what: &str) -> String {
    plot(r"\addplot+", options, what)
}

fn table_key(axis: &str, column: &str) -> String {
    if column.is_empty() {
        return String::new();
    }
    if column.bytes().all(|b| b.is_ascii_digit()) {
        format!("{axis} index={column}")
    } else {
        format!("{axis}={{{column}}}")
    }
}

pub(crate) fn series_lines(s: &Series, model: &PlotModel) -> Vec<String> {
    let mut styling = style(s);
    let named = s.source != Source::Function
        && model
            .annotations
            .iter()
            .any(|a| a.kind == AnnotationKind::Area && (a.series == s.id || a.series2 == s.id));
    let name = if named {
        format!("name path={}", path_name(&s.id, 0))
    } else {
        String::new()
    };
    let n = s.sample_count(100, 10_000);
    let samples = format!("samples={n}");
    let domain = domain_key("domain", &s.from, &s.to);
    let expr = &written(s.expr.trim());
    let expr_x = &written(s.expr_x.trim());
    let line = match s.source {
        Source::Function => {
            let mut options = vec![domain, samples];
            if let Some((lo, hi)) = breaks(s, model, n) {
                options.extend([
                    "unbounded coords=jump".into(),
                    format!("restrict y to domain={}", range(lo, hi)),
                ]);
            }
            options.extend(styling);
            addplot(options, &format!("{{{}}}", or(expr, "x")))
        }
        Source::Parametric | Source::Polar => {
            let mut options = vec![domain, samples, "variable=t".into()];
            options.extend(styling);
            options.push(name);
            let coordinates = if s.source == Source::Polar {
                let radius = or(expr, "1");
                format!("({{({radius})*cos(t)}}, {{({radius})*sin(t)}})")
            } else {
                format!("({{{}}}, {{{}}})", or(expr_x, "t"), or(expr, "t"))
            };
            addplot(options, &coordinates)
        }
        Source::Piecewise => return piecewise(s, &samples, &styling, named),
        Source::Signal if matches!(s.signal.as_str(), "sine" | "rectified") => {
            let (amp, period) = signal_parameters(s);
            let wave = format!("{}*sin(2*pi*x/{})", near(amp, amp), near(period, period));
            let wave = if s.signal == "sine" {
                wave
            } else {
                format!("abs({wave})")
            };
            let mut options = vec![domain, samples];
            options.extend(styling);
            options.push(name);
            addplot(options, &format!("{{{wave}}}"))
        }
        Source::Signal => {
            styling.push(name);
            let points = waveform_points(s)
                .iter()
                .map(|[x, y]| format!("({},{})", exact(*x), exact(*y)))
                .collect::<Vec<_>>()
                .join(" ");
            addplot(styling, &format!("coordinates {{{points}}}"))
        }
        Source::Quiver => quiver(s),
        Source::Points => return point_line(s, model, styling, name).into_iter().collect(),
        Source::Fit => {
            return fit_line(s, model, styling, name, domain)
                .into_iter()
                .collect();
        }
        Source::Data => return table_line(s, styling, name).into_iter().collect(),
        Source::Surface => {
            let mut options = vec![
                "surf".into(),
                domain,
                domain_key("y domain", or(&s.y_from, &s.from), or(&s.y_to, &s.to)),
                samples,
            ];
            options.extend(styling);
            plot(
                r"\addplot3+",
                options,
                &format!("{{{}}}", or(expr, "x^2+y^2")),
            )
        }
        Source::Histogram => {
            let points = histogram(s);
            if points.is_empty() {
                return Vec::new();
            }
            let coordinates = points
                .iter()
                .map(|(x, y)| format!("({},{})", exact(*x), exact(*y)))
                .collect::<Vec<_>>()
                .join(" ");
            // after the colour, as the fill is a tint of it
            styling.push("ybar interval, fill=.!30".into());
            styling.push(name);
            addplot(styling, &format!("coordinates {{{coordinates}}}"))
        }
    };
    vec![line]
}

#[allow(
    clippy::many_single_char_names,
    reason = "plot coordinates follow the formula"
)]
fn quiver(s: &Series) -> String {
    let (u, v) = (written(s.expr_x.trim()), written(s.expr.trim()));
    let (u, v) = (or(&u, "1"), or(&v, "0"));
    let n = s.sample_count(15, 40);
    let (a, b) = (fallback(&s.from, -2.), fallback(&s.to, 2.));
    let range = range(a, b);
    let options = if s.normalise {
        let length = format!("sqrt(({u})^2+({v})^2)+1e-9");
        let scale = 0.8 * (b - a).abs() / f64::from(n - 1);
        let scale = near(scale, scale);
        format!("quiver={{u={{({u})/({length})}}, v={{({v})/({length})}}, scale arrows={scale}}}")
    } else {
        format!("quiver={{u={{{u}}}, v={{{v}}}}}")
    };
    let mut arrows = s.clone();
    arrows.marks = false;
    arrows.stem = false;
    plot(
        r"\addplot3+",
        [
            options,
            "-stealth".into(),
            format!("domain={range}"),
            format!("y domain={range}"),
            format!("samples={n}"),
        ]
        .into_iter()
        .chain(style(&arrows)),
        "{0}",
    )
}

pub(crate) fn signal_parameters(s: &Series) -> (f64, f64) {
    let period = fallback(&s.period, 1.).abs();
    (
        fallback(&s.amplitude, 1.),
        if period == 0. { 1. } else { period },
    )
}

pub fn waveform_points(s: &Series) -> Vec<[f64; 2]> {
    let (start, end) = (fallback(&s.from, 0.), fallback(&s.to, 1.));
    let (a, b) = (start.min(end), start.max(end));
    let (amplitude, period) = signal_parameters(s);
    let duty = fallback(&s.duty, 0.5).clamp(0., 1.);
    let step = fallback(&s.period, 0.);
    let fraction = |v: f64| v - v.floor();
    let value = |t: f64| match s.signal.as_str() {
        "triangle" => amplitude * (4. * (fraction(t / period - 0.25) - 0.5).abs() - 1.),
        "sawtooth" => amplitude * (2. * fraction(t / period + 0.5) - 1.),
        "pulse" => {
            if fraction(t / period) < duty {
                amplitude
            } else {
                0.
            }
        }
        "step" => {
            if t < step {
                0.
            } else {
                amplitude
            }
        }
        _ => {
            if fraction(t / period) < 0.5 {
                amplitude
            } else {
                -amplitude
            }
        }
    };
    let offsets: &[f64] = match s.signal.as_str() {
        "triangle" => &[0.25, 0.75],
        "sawtooth" => &[0.5],
        "pulse" => &[0., duty],
        "step" => &[],
        _ => &[0., 0.5],
    };
    let first = (a / period).floor() - 1.;
    let mut cuts = if s.signal == "step" {
        vec![step]
    } else {
        (0..10_000)
            .map(|i| first + f64::from(i))
            .take_while(|k| k * period <= b + period)
            .flat_map(|k| offsets.iter().map(move |o| (k + o) * period))
            .collect()
    };
    cuts.retain(|t| *t > a && *t < b);
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let eps = (1e-9 * period.max(a.abs()).max(b.abs())).min(period * 1e-4);
    let mut points = vec![[a, value(a)]];
    for t in cuts {
        let (before, after) = (value(t - eps), value(t + eps));
        if (before - after).abs() > 1e-3 * amplitude.abs() {
            points.extend([[t, before], [t, after]]);
        } else {
            points.push([t, value(t)]);
        }
    }
    points.push([b, value(b - eps)]);
    points
        .into_iter()
        .map(|[t, y]| {
            // the height without what the step to either side of a jump took off it
            let y = if amplitude == 0. {
                0.
            } else {
                (y / amplitude * 1e6).round() / 1e6 * amplitude
            };
            [rounded(t, period.min(b - a)), rounded(y, amplitude)]
        })
        .collect()
}

pub(crate) fn histogram(s: &Series) -> Vec<(f64, f64)> {
    let values: Vec<f64> = s
        .points
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter_map(number)
        .collect();
    if values.is_empty() {
        return Vec::new();
    }
    let (lo, hi) = values
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
            (lo.min(v), hi.max(v))
        });
    let (lo, hi) = if hi - lo == 0. {
        (lo - 0.5, hi + 0.5)
    } else {
        (lo, hi)
    };
    let bins = s.bins.unwrap_or(10).clamp(1, 1000);
    let step = (hi - lo) / f64::from(bins);
    if step <= 0. || !step.is_finite() {
        return Vec::new();
    }
    let mut counts = vec![0.; bins as usize];
    for value in values {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = ((value - lo) / step).floor().clamp(0., f64::from(bins - 1)) as usize;
        counts[i] += 1.;
    }
    (0..=bins)
        .map(|i| {
            (
                lo + f64::from(i) * step,
                counts.get(i as usize).copied().unwrap_or(0.),
            )
        })
        .collect()
}

/// The pieces that are drawn, in order.
fn drawn_pieces(s: &Series) -> impl Iterator<Item = (usize, &Piece)> {
    let drawn =
        |p: &&Piece| !domain_key("", &p.from, &p.to).is_empty() && !p.expr.trim().is_empty();
    s.pieces.iter().filter(drawn).enumerate()
}

/// What a curve's named path is called; a piecewise one has a path a piece, the first as any other.
fn path_name(id: &str, piece: usize) -> String {
    if piece == 0 {
        format!("spx-{id}")
    } else {
        format!("spx-{id}-{}", piece + 1)
    }
}

/// The named paths a series is drawn as, each with the x it covers where that is known.
pub(crate) fn paths_of(s: &Series) -> Vec<(String, Option<(f64, f64)>)> {
    if s.source != Source::Piecewise {
        return vec![(path_name(&s.id, 0), None)];
    }
    drawn_pieces(s)
        .map(|(i, p)| {
            let ends = Expression::constant(&p.from).zip(Expression::constant(&p.to));
            (path_name(&s.id, i), ends.map(|(a, b)| (a.min(b), a.max(b))))
        })
        .collect()
}

fn piecewise(s: &Series, samples: &str, styling: &[String], named: bool) -> Vec<String> {
    let mut pieces: Vec<_> = drawn_pieces(s)
        .map(|(i, p)| {
            let range = domain_key("domain", &p.from, &p.to);
            (i, range, written(p.expr.trim()))
        })
        .collect();
    if !pieces.is_empty() {
        pieces.rotate_left(1);
    }
    let last = pieces.len().saturating_sub(1);
    pieces
        .into_iter()
        .enumerate()
        .map(|(i, (piece, range, expr))| {
            let mut options = vec![
                if i == last {
                    String::new()
                } else {
                    "forget plot".into()
                },
                range,
                samples.to_owned(),
            ];
            options.extend(styling.iter().cloned());
            if named {
                options.push(format!("name path={}", path_name(&s.id, piece)));
            }
            addplot(options, &format!("{{{expr}}}"))
        })
        .collect()
}

fn point_line(
    s: &Series,
    model: &PlotModel,
    mut styling: Vec<String>,
    name: String,
) -> Option<String> {
    let points = points_of(&s.points);
    if points.is_empty() {
        return None;
    }
    let smooth = s.smooth && points.len() > 2;
    let drawn = if smooth {
        smooth_through(&points, model.xmode == "log", model.ymode == "log")
    } else {
        points.iter().cloned().map(|p| (p, true)).collect()
    };
    let labels = points.iter().any(|p| !p.label.is_empty());
    if smooth && (s.marks || s.line == "none") {
        let indices = drawn
            .iter()
            .enumerate()
            .filter(|(_, (_, typed))| *typed)
            .map(|(i, _)| (i + 1).to_string())
            .collect::<Vec<_>>()
            .join(",");
        styling.push(format!("mark indices={{{indices}}}"));
    }
    styling.push(name);
    if points.iter().any(|p| p.error.is_some()) {
        styling.push(ERRORS.into());
    }
    if labels {
        styling.push("nodes near coords, point meta=explicit symbolic".into());
    }
    let coordinates = drawn
        .iter()
        .map(|(p, _)| {
            let error = p
                .error
                .map_or_else(String::new, |e| format!(" +- (0,{})", exact(e)));
            let label = if labels {
                let text = label_tex(&p.label);
                // a bracket of the label's own would end the coordinate's
                if text.contains(['[', ']']) {
                    format!(" [{{{text}}}]")
                } else {
                    format!(" [{text}]")
                }
            } else {
                String::new()
            };
            format!("({},{}){error}{label}", exact(p.x), exact(p.y))
        })
        .collect::<Vec<_>>()
        .join(" ");
    Some(addplot(styling, &format!("coordinates {{{coordinates}}}")))
}

/// How many points a straight line takes: on a logarithmic axis it is a curve.
pub(crate) fn line_samples(model: &PlotModel) -> u32 {
    if model.xmode == "log" || model.ymode == "log" {
        50
    } else {
        2
    }
}

/// Where a fit is drawn unless its ends are typed: over its points, those a log axis has a place for.
pub(crate) fn fit_range(points: &[Point], model: &PlotModel) -> (f64, f64) {
    let on_axis = |p: &&Point| model.xmode != "log" || p.x > 0.;
    let ends = (f64::INFINITY, f64::NEG_INFINITY);
    let xs = points.iter().filter(on_axis).map(|p| p.x);
    xs.fold(ends, |(lo, hi), x| (lo.min(x), hi.max(x)))
}

fn fit_line(
    s: &Series,
    model: &PlotModel,
    styling: Vec<String>,
    name: String,
    domain: String,
) -> Option<String> {
    let points = fit_points(s, model);
    let (a, b) = least_squares(&points, s.origin)?;
    let (lo, hi) = fit_range(&points, model);
    let domain = if domain.is_empty() {
        // an end that isn't typed is the points' own
        let end = |typed: &str, own| exact(Expression::constant(typed).unwrap_or(own));
        format!("domain={}:{}", end(&s.from, lo), end(&s.to, hi))
    } else {
        domain
    };
    let expr = if a == 0. || s.origin {
        format!("{}*x", exact(b))
    } else {
        format!(
            "{}{}{}*x",
            exact(a),
            if b < 0. { "-" } else { "+" },
            exact(b.abs())
        )
    };
    let mut options = vec![domain, format!("samples={}", line_samples(model))];
    options.extend(styling);
    options.push(name);
    Some(addplot(options, &format!("{{{expr}}}")))
}

fn table_line(s: &Series, mut styling: Vec<String>, name: String) -> Option<String> {
    if s.file.is_empty() && s.inline.is_empty() {
        return None;
    }
    let separator = Separator::from_model(&s.sep)
        .or_else(|| separator_of(&s.file))
        .or_else(|| (!s.inline.is_empty()).then(|| Separator::detect(&s.inline)));
    let table = [
        table_key("x", &s.x),
        table_key("y", &s.y),
        table_key("y error", &s.yerr),
        separator.map_or_else(String::new, |sep| format!("col sep={}", sep.key())),
        if separator == Some(Separator::Semicolon) {
            "/pgf/number format/read comma as period".into()
        } else {
            String::new()
        },
        if s.inline.is_empty() {
            String::new()
        } else {
            "row sep=\\\\".into()
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>();
    let keys = if table.is_empty() {
        String::new()
    } else {
        format!("[{}]", table.join(", "))
    };
    styling.push(name);
    if !s.yerr.is_empty() {
        styling.push(ERRORS.into());
    }
    let data = if s.inline.is_empty() {
        s.file.clone()
    } else {
        s.inline
            .lines()
            .map(|row| format!("{row}\\\\"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    Some(addplot(styling, &format!("table{keys} {{{data}}}")))
}
