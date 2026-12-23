//! Lilaq export. Analytic curves are sampled in Rust, including gaps at undefined values.

use std::fmt::Write;

use crate::draw::text::plain;
use crate::format::{DiagramCode, js_number};
use crate::scene::Paint;
use crate::studio::RawBlock;
use crate::studios::kit::colour_paint;

use super::annotations::slope_step;
use super::code::{or, tick_values};
use super::eval::{Expression, Variables, domain};
use super::import::Separator;
use super::model::{Annotation, AnnotationKind, MAX_SERIES, PlotModel, Series, Source};
use super::series::{fit_equation, points_of};
use super::typst_data::{data_separator, grid_axes, sample_series};

pub(crate) const IMPORT: &str = "#import \"@preview/lilaq:0.6.0\" as lq";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TypstError {
    /// A series (its id) whose expression could not be sampled.
    Expression(String),
}

impl std::fmt::Display for TypstError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self::Expression(id) = self;
        f.write_str(&crate::i18n::tf(
            spectrum_ui::i18n::diagram::plots::Key::NotSampled,
            &[("id", id)],
        ))
    }
}

pub fn to_typst(model: &PlotModel, raw: &[RawBlock]) -> Result<DiagramCode, TypstError> {
    let mut body = format!("{IMPORT}\n");
    if model.panels.is_empty() {
        body.push_str(&diagram(model, "#", 0)?);
        body.push('\n');
    } else {
        let _ = writeln!(
            body,
            "#grid(columns: {}, gutter: 12pt,",
            model.group_width()
        );
        for panel in &model.panels {
            let _ = writeln!(body, "{},", diagram(panel, "", 2)?);
        }
        body.push_str(")\n");
    }
    Ok(DiagramCode {
        body: super::parse::with_raw(&body, raw),
        packages: Vec::new(),
        libraries: Vec::new(),
    })
}

fn string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

fn text_label(text: &str) -> String {
    string(&plain(text))
}

fn value(v: f64) -> String {
    if v.is_finite() {
        js_number(v)
    } else {
        "float.nan".into()
    }
}

fn tuple(parts: impl IntoIterator<Item = String>) -> String {
    let parts = parts.into_iter().collect::<Vec<_>>();
    if parts.len() == 1 {
        format!("({},)", parts[0])
    } else {
        format!("({})", parts.join(", "))
    }
}

fn array(numbers: impl IntoIterator<Item = f64>) -> String {
    tuple(numbers.into_iter().map(value))
}

fn colour(text: &str) -> String {
    if let Paint::Rgb(r, g, b) = colour_paint(text) {
        format!("rgb(\"#{r:02x}{g:02x}{b:02x}\")")
    } else {
        "black".into()
    }
}

fn diagram(model: &PlotModel, prefix: &str, indent: usize) -> Result<String, TypstError> {
    let pad = " ".repeat(indent);
    let mut body = format!("{pad}{prefix}lq.diagram(\n");
    let mut items = Vec::new();
    for (key, text) in [
        ("title", &model.title),
        ("xlabel", &model.xlabel),
        ("ylabel", &model.ylabel),
    ] {
        if !text.trim().is_empty() {
            items.push(format!("{key}: {}", text_label(text)));
        }
    }
    let width = Expression::constant(&model.width).filter(|v| *v > 0.);
    let height = Expression::constant(&model.height).filter(|v| *v > 0.);
    if model.equal && width.is_none() && height.is_some() {
        items.push("width: auto".into());
    } else if let Some(width) = width {
        items.push(format!("width: {}cm", value(width)));
    }
    if model.equal && (width.is_some() || height.is_none()) {
        items.push("height: auto".into());
    } else if let Some(height) = height {
        items.push(format!("height: {}cm", value(height)));
    }
    for (axis, min, max, mode, ticks) in [
        ('x', &model.xmin, &model.xmax, &model.xmode, &model.xticks),
        ('y', &model.ymin, &model.ymax, &model.ymode, &model.yticks),
    ] {
        let (a, b) = (Expression::constant(min), Expression::constant(max));
        if a.is_some() || b.is_some() {
            let limit = |n: Option<f64>| n.map_or_else(|| "auto".into(), value);
            items.push(format!("{axis}lim: ({}, {})", limit(a), limit(b)));
        }
        if mode == "log" {
            items.push(format!("{axis}scale: \"log\""));
        }
        let mut keys = Vec::new();
        if axis == 'x' && model.x_reverse {
            keys.push("inverted: true".into());
        }
        if model.axes == "sketch" || model.axes == "centre" {
            keys.push("position: 0".into());
            keys.push("mirror: false".into());
        }
        if let Some(ticks) = typst_ticks(ticks) {
            keys.push(ticks);
        } else if model.axes == "sketch" {
            keys.push("ticks: none".into());
        }
        if model.axes == "sketch" {
            keys.push("subticks: none".into());
        }
        if !keys.is_empty() {
            items.push(format!("{axis}axis: {}", tuple(keys)));
        }
    }
    if model.grid == "none" {
        items.push("grid: none".into());
    }
    if model.equal {
        items.push("aspect-ratio: 1".into());
    }
    let legend = match model.legend_pos.as_str() {
        "north west" => "position: top + left",
        "south west" => "position: bottom + left",
        "south east" => "position: bottom + right",
        "outer north east" => "position: top + left, dx: 100%",
        "below" => "position: bottom + center, dy: 100%",
        _ => "",
    };
    if !legend.is_empty()
        && model
            .series
            .iter()
            .take(MAX_SERIES)
            .any(|s| !s.legend.is_empty() || s.source == Source::Fit)
    {
        items.push(format!("legend: ({legend},)"));
    }
    for s in model.series.iter().take(MAX_SERIES) {
        items.extend(series(s, model)?);
    }
    for a in &model.annotations {
        items.extend(annotation(a, model));
    }
    for item in items {
        let _ = writeln!(body, "{pad}  {item},");
    }
    let _ = write!(body, "{pad})");
    Ok(body)
}

fn typst_ticks(text: &str) -> Option<String> {
    let ticks: Vec<_> = tick_values(text)
        .filter_map(|(at, label)| Some((Expression::constant(at)?, label)))
        .collect();
    if ticks.is_empty() {
        return None;
    }
    let values = if ticks.iter().any(|(_, label)| !label.is_empty()) {
        // Lilaq's array of pairs also works when the dictionary tick formatter is unavailable.
        tuple(ticks.iter().map(|(at, label)| {
            let at = value(*at);
            let label = if label.is_empty() {
                string(&at)
            } else {
                text_label(label)
            };
            tuple([at, label])
        }))
    } else {
        array(ticks.iter().map(|(at, _)| *at))
    };
    Some(format!("ticks: {values}"))
}

fn series(s: &Series, model: &PlotModel) -> Result<Vec<String>, TypstError> {
    let legend = if s.legend.is_empty() && s.source == Source::Fit {
        fit_equation(s, model, 4).map_or_else(String::new, |eq| format!("y = {eq}"))
    } else {
        s.legend.clone()
    };
    let label = if legend.is_empty() {
        String::new()
    } else {
        format!(", label: {}", text_label(&legend))
    };
    if matches!(s.source, Source::Surface | Source::Quiver) {
        return mesh(s, &label).map(|line| vec![line]);
    }
    let samples = sample_series(s, model);
    let errors = samples.iter().any(|s| s.error.is_some());
    if s.source == Source::Data && s.inline.is_empty() {
        if s.file.is_empty() {
            return Ok(Vec::new());
        }
        let x = data_column(&s.x, 0);
        let y = data_column(&s.y, 1);
        let err = if s.yerr.is_empty() {
            String::new()
        } else {
            format!(", yerr: {}", data_column(&s.yerr, 2))
        };
        let read = file_rows(s);
        let plot = plot(s, &x, &y, &err, &label);
        return Ok(vec![format!(
            "{{ let rows = {read}; let spx-column(key) = {{ let i = if type(key) == int {{ key }} else {{ rows.first().position(cell => cell.trim() == key) }}; rows.map(row => {{ let cell = row.at(i, default: \"\").trim().replace(\",\", \".\"); if cell.match(regex(\"^[+-]?(?:[0-9]+(?:\\\\.[0-9]*)?|\\\\.[0-9]+)(?:[eE][+-]?[0-9]+)?$\")) == none {{ float.nan }} else {{ float(cell) }} }}) }}; {plot} }}"
        )]);
    }
    if samples.is_empty()
        || (matches!(
            s.source,
            Source::Function | Source::Parametric | Source::Polar
        ) && !samples
            .iter()
            .any(|p| p.x.is_finite() && p.y.is_some_and(f64::is_finite)))
    {
        return if matches!(
            s.source,
            Source::Function | Source::Parametric | Source::Polar
        ) {
            Err(TypstError::Expression(s.id.clone()))
        } else {
            Ok(Vec::new())
        };
    }
    let xs = array(samples.iter().map(|s| s.x));
    let ys = array(samples.iter().map(|s| s.y.unwrap_or(f64::NAN)));
    let err = if errors {
        format!(
            ", yerr: {}",
            array(samples.iter().map(|s| s.error.unwrap_or(0.)))
        )
    } else {
        String::new()
    };
    let mut out = vec![plot(s, &xs, &ys, &err, &label)];
    out.extend(samples.iter().filter_map(|p| {
        if p.label.is_empty() {
            return None;
        }
        Some(format!(
            "lq.place({}, {}, {}, align: bottom + left)",
            value(p.x),
            value(p.y?),
            text_label(&p.label)
        ))
    }));
    Ok(out)
}

fn plot(s: &Series, x: &str, y: &str, errors: &str, label: &str) -> String {
    let paint = if s.colour.is_empty() {
        String::new()
    } else {
        format!(", color: {}", colour(&s.colour))
    };
    if s.bars || s.source == Source::Histogram {
        let fill = paint.replace(", color:", ", fill:");
        let width = if s.source == Source::Histogram {
            ", width: 100%"
        } else {
            ""
        };
        let bars = format!("lq.bar({x}, {y}{fill}{width}{label})");
        if errors.is_empty() {
            return bars;
        }
        return format!("..({bars}, lq.plot({x}, {y}, stroke: none, mark: none{paint}{errors}))");
    }
    let kind = if s.stem && errors.is_empty() {
        "stem"
    } else {
        "plot"
    };
    let stroke = match s.line.as_str() {
        "none" if kind == "plot" => ", stroke: none",
        "dashed" => ", stroke: (dash: \"dashed\")",
        "dotted" => ", stroke: (dash: \"dotted\")",
        "dashdotted" => ", stroke: (dash: \"dash-dotted\")",
        _ => "",
    };
    let mark = if s.marks || s.line == "none" {
        match s.mark.as_str() {
            "x" => ", mark: \"x\"",
            "+" => ", mark: \"+\"",
            "square" | "square*" => ", mark: \"s\"",
            "triangle" | "triangle*" => ", mark: \"^\"",
            "diamond" | "diamond*" => ", mark: \"d\"",
            _ => ", mark: \"o\"",
        }
    } else {
        ", mark: none"
    };
    format!("lq.{kind}({x}, {y}{paint}{stroke}{mark}{errors}{label})")
}

fn file_rows(s: &Series) -> String {
    let file = string(&s.file);
    match data_separator(s) {
        Separator::Space => format!(
            "read({file}).split(\"\\n\").map(str.trim).filter(row => row != \"\" and not row.starts-with(\"#\") and not row.starts-with(\"%\")).map(row => row.split(regex(\"\\\\s+\")))"
        ),
        sep => {
            let delimiter = match sep {
                Separator::Tab => "\t",
                Separator::Semicolon => ";",
                _ => ",",
            };
            format!(
                "csv({file}, delimiter: {}).filter(row => row.len() > 1)",
                string(delimiter)
            )
        }
    }
}

fn data_column(key: &str, default: usize) -> String {
    let at = if key.is_empty() {
        default.to_string()
    } else if let Ok(index) = key.parse::<usize>() {
        index.to_string()
    } else {
        string(key)
    };
    format!("spx-column({at})")
}

#[allow(
    clippy::many_single_char_names,
    reason = "plot coordinates follow the formula"
)]
fn mesh(s: &Series, label: &str) -> Result<String, TypstError> {
    let (xs, ys) = grid_axes(s, if s.source == Source::Quiver { 40 } else { 101 });
    let parse = |text| Expression::parse(text).ok_or_else(|| TypstError::Expression(s.id.clone()));
    let z = parse(or(
        s.expr.trim(),
        if s.source == Source::Surface {
            "x^2+y^2"
        } else {
            "0"
        },
    ))?;
    let (x, y) = (array(xs.iter().copied()), array(ys.iter().copied()));
    if s.source == Source::Surface {
        let grid = tuple(ys.iter().map(|&y| {
            array(
                xs.iter()
                    .map(|&x| z.evaluate(Variables { x, y, t: 0. }).unwrap_or(f64::NAN)),
            )
        }));
        Ok(format!("lq.colormesh({x}, {y}, {grid}{label})"))
    } else {
        let u = parse(or(s.expr_x.trim(), "1"))?;
        let grid = tuple(xs.iter().map(|&x| {
            tuple(ys.iter().map(|&y| {
                let vars = Variables { x, y, t: 0. };
                let (u, v) = (
                    u.evaluate(vars).unwrap_or(f64::NAN),
                    z.evaluate(vars).unwrap_or(f64::NAN),
                );
                let length = if s.normalise { u.hypot(v) + 1e-9 } else { 1. };
                array([u / length, v / length])
            }))
        }));
        let paint = if s.colour.is_empty() {
            String::new()
        } else {
            format!(", color: {}", colour(&s.colour))
        };
        Ok(format!("lq.quiver({x}, {y}, {grid}{paint}{label})"))
    }
}

fn annotation(a: &Annotation, model: &PlotModel) -> Vec<String> {
    let start = Expression::constant(&a.at);
    let end = Expression::constant(&a.to);
    let colour = colour(or(&a.colour, "gray"));
    if a.kind == AnnotationKind::Line {
        let Some(x) = start else {
            return Vec::new();
        };
        let (kind, at) = if a.axis == "y" {
            ("hlines", ("100%", value(x)))
        } else {
            ("vlines", ("0%", value(x)))
        };
        let mut lines = vec![format!(
            "lq.{kind}({}, stroke: (paint: {colour}, dash: \"dashed\"))",
            value(x)
        )];
        if !a.text.is_empty() {
            let (px, py) = if a.axis == "y" {
                (at.0.to_owned(), at.1)
            } else {
                (at.1, at.0.to_owned())
            };
            lines.push(format!("lq.place({px}, {py}, {})", text_label(&a.text)));
        }
        return lines;
    }
    let find = |id: &str| model.series.iter().take(MAX_SERIES).find(|s| s.id == id);
    let Some(s) = find(&a.series) else {
        return Vec::new();
    };
    if a.kind == AnnotationKind::Area {
        return area(s, find(&a.series2), model, start.zip(end), &colour);
    }
    let Some(x0) = start else {
        return Vec::new();
    };
    let Some(expr) =
        Expression::parse(or(s.expr.trim(), "x")).filter(|_| s.source == Source::Function)
    else {
        return Vec::new();
    };
    let f = |x| {
        expr.evaluate(Variables {
            x,
            ..Variables::default()
        })
    };
    let Some(y0) = f(x0) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    match a.kind {
        AnnotationKind::Point => lines.push(format!(
            "lq.plot({}, {}, stroke: none, mark: \"o\", color: {colour})",
            array([x0]),
            array([y0])
        )),
        AnnotationKind::Tangent | AnnotationKind::Secant => {
            let (slope, lo, hi) = if a.kind == AnnotationKind::Tangent {
                let span = (Expression::constant(&s.to).unwrap_or(2.)
                    - Expression::constant(&s.from).unwrap_or(-2.))
                .abs()
                    / 4.;
                let span = if span == 0. { 1. } else { span };
                let h = slope_step(x0, 4. * span);
                let Some((left, right)) = f(x0 - h).zip(f(x0 + h)) else {
                    return lines;
                };
                ((right - left) / (2. * h), x0 - span, x0 + span)
            } else {
                let Some((x1, y1)) = end
                    .filter(|x| *x - x0 != 0.)
                    .and_then(|x| f(x).map(|y| (x, y)))
                else {
                    return lines;
                };
                let span = (x1 - x0).abs() / 4.;
                ((y1 - y0) / (x1 - x0), x0.min(x1) - span, x0.max(x1) + span)
            };
            lines.push(format!(
                "lq.plot({}, {}, mark: none, color: {colour})",
                array([lo, hi]),
                array([y0 + slope * (lo - x0), y0 + slope * (hi - x0)])
            ));
        }
        _ => {}
    }
    if !a.text.is_empty() {
        let align = match a.place.as_str() {
            "left" => "right",
            "right" => "left",
            "below" => "top",
            "above right" => "bottom + left",
            _ => "bottom",
        };
        lines.push(format!(
            "lq.place({}, {}, {}, align: {align})",
            value(x0),
            value(y0),
            text_label(&a.text)
        ));
    }
    lines
}

#[allow(
    clippy::many_single_char_names,
    reason = "plot coordinates follow the formula"
)]
fn area(
    first: &Series,
    second: Option<&Series>,
    model: &PlotModel,
    bounds: Option<(f64, f64)>,
    colour: &str,
) -> Vec<String> {
    let nodes = |s: &Series| {
        let mut points: Vec<_> = if s.source == Source::Points && !s.smooth {
            points_of(&s.points)
                .into_iter()
                .map(|p| (p.x, p.y))
                .collect()
        } else {
            sample_series(s, model)
                .into_iter()
                .filter_map(|p| Some((p.x, p.y?)))
                .filter(|(x, _)| x.is_finite())
                .collect()
        };
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        points
    };
    let upper = nodes(first);
    let lower = second.map_or_else(Vec::new, nodes);
    let (Some(&(first_x, _)), Some(&(last_x, _))) = (upper.first(), upper.last()) else {
        return Vec::new();
    };
    let (a, b) = bounds.map_or((first_x, last_x), |(a, b)| (a.min(b), a.max(b)));
    let mut xs: Vec<_> = upper
        .iter()
        .chain(&lower)
        .map(|&(x, _)| x)
        .filter(|x| *x > a && *x < b)
        .collect();
    xs.extend(domain(a, b, 50));
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    let interpolate = |points: &[(f64, f64)], x| {
        let i = points.partition_point(|p| p.0 < x);
        match (i.checked_sub(1).and_then(|j| points.get(j)), points.get(i)) {
            (Some(&(a, u)), Some(&(b, v))) if a < b => u + (v - u) * (x - a) / (b - a),
            (_, Some(&(_, v))) | (Some(&(_, v)), _) => v,
            _ => 0.,
        }
    };
    let ys = |s: &Series, points: &[(f64, f64)]| {
        let expr = (s.source == Source::Function)
            .then(|| Expression::parse(or(s.expr.trim(), "x")))
            .flatten();
        array(xs.iter().map(|&x| {
            expr.as_ref().map_or_else(
                || interpolate(points, x),
                |e| {
                    e.evaluate(Variables {
                        x,
                        ..Variables::default()
                    })
                    .unwrap_or(f64::NAN)
                },
            )
        }))
    };
    let y2 = second.map_or_else(String::new, |s| format!(", y2: {}", ys(s, &lower)));
    vec![format!(
        "lq.fill-between({}, {}{y2}, fill: {colour}.transparentize(70%), z-index: 1)",
        array(xs.iter().copied()),
        ys(first, &upper)
    )]
}
