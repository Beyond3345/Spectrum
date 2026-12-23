//! Writers for the plot model and the studio's preserved code.

use std::collections::HashMap;

use crate::format::DiagramCode;
use crate::studio::RawBlock;
use crate::studios::kit::{label_tex, num};
use crate::units::{UnitWriter, maths_packages};

use super::annotations::annotation_lines;
use super::eval::{Expression, number, written};
use super::model::{AnnotationKind, MAX_SERIES, PlotModel, Source};
pub use super::series::{Point, fit_equation, least_squares, points_of, waveform_points};
use super::series::{near, series_lines};
pub use super::typst::{TypstError, to_typst};
pub use super::typst_data::{Sample, sample_series};

pub(crate) fn or<'a>(text: &'a str, fallback: &'a str) -> &'a str {
    if text.is_empty() { fallback } else { text }
}

pub(crate) fn fallback(text: &str, default: f64) -> f64 {
    number(text).unwrap_or(default)
}

/// A limit as typed; `scale` is the length of the range it ends, when both ends are numbers.
fn bound(text: &str, scale: Option<f64>) -> Option<String> {
    number(text)
        .map(|v| near(v, scale.unwrap_or(v)))
        .or_else(|| Expression::constant(text).map(|_| format!("{{{}}}", written(text.trim()))))
}

/// The two ends of a range, each as [`bound`] writes it.
fn bounds(from: &str, to: &str) -> [Option<String>; 2] {
    let length = number(from).zip(number(to)).map(|(a, b)| b - a);
    [bound(from, length), bound(to, length)]
}

pub(crate) fn domain_key(key: &str, from: &str, to: &str) -> String {
    match bounds(from, to) {
        [Some(from), Some(to)] => format!("{key}={from}:{to}"),
        _ => String::new(),
    }
}

pub(crate) fn tick_values(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.split(';')
        .map(str::trim)
        .map(|tick| {
            let (at, label) = tick.split_once('=').unwrap_or((tick, ""));
            (at.trim(), label.trim())
        })
        .filter(|(at, _)| !at.is_empty())
}

/// The least distance between two ticks, or the one tick's own size.
fn tick_step(ticks: &[(&str, &str)]) -> f64 {
    let at: Vec<f64> = ticks.iter().filter_map(|(at, _)| number(at)).collect();
    let steps = at.windows(2).map(|w| (w[1] - w[0]).abs());
    let least = steps.filter(|s| *s > 0.).fold(f64::INFINITY, f64::min);
    if least.is_finite() {
        least
    } else {
        at.first().copied().unwrap_or(1.)
    }
}

pub fn ticks_of(axis: char, text: &str) -> Vec<String> {
    let ticks: Vec<_> = tick_values(text).collect();
    if ticks.is_empty() {
        return Vec::new();
    }
    let values = ticks
        .iter()
        .map(|(at, _)| written(at))
        .collect::<Vec<_>>()
        .join(",");
    let mut keys = vec![format!("{axis}tick={{{values}}}")];
    if ticks.iter().any(|(_, label)| !label.is_empty()) {
        let labels = ticks
            .iter()
            .map(|(at, label)| {
                let text = if !label.is_empty() {
                    label_tex(label)
                } else if let Some(v) = number(at) {
                    format!("${}$", near(v, tick_step(&ticks)))
                } else {
                    let at = written(at);
                    format!(r"$\pgfmathparse{{{at}}}\pgfmathprintnumber{{\pgfmathresult}}$")
                };
                format!("{{{text}}}")
            })
            .collect::<Vec<_>>()
            .join(",");
        keys.push(format!("{axis}ticklabels={{{labels}}}"));
    }
    keys
}

fn legend_keys(model: &PlotModel) -> Vec<String> {
    if model.legend_pos != "below" {
        return vec![format!("legend pos={}", model.legend_pos)];
    }
    let centred = !matches!(model.axes.as_str(), "" | "box");
    let mut keys = Vec::new();
    let at = if centred {
        "0.5,0"
    } else if model.xlabel.trim().is_empty() {
        "xticklabel cs:0.5"
    } else {
        keys.push("xlabel style={name=spx-xlabel}".into());
        "spx-xlabel.south"
    };
    keys.push(format!(
        "legend style={{at={{({at})}}, anchor=north, legend columns=-1}}"
    ));
    keys
}

fn tick_format(model: &PlotModel) -> Vec<String> {
    let decimals = number(&model.tick_decimals).map(|d| crate::format::js_round(d).clamp(0., 6.));
    let mut keys = Vec::new();
    let mut formats = Vec::new();
    if model.tick_plain || decimals.is_some() {
        keys.push("scaled ticks=false".into());
    }
    if model.tick_plain && (model.xmode == "log" || model.ymode == "log") {
        keys.push("log ticks with fixed point".into());
    }
    if model.tick_comma {
        formats.push("use comma".into());
    }
    if let Some(d) = decimals {
        formats.push(format!("fixed, fixed zerofill, precision={}", num(d)));
    } else if model.tick_plain {
        formats.push("fixed".into());
    }
    if model.tick_plain {
        formats.push("1000 sep={}".into());
    }
    if !formats.is_empty() {
        keys.push(format!(
            "tick label style={{/pgf/number format/.cd, {}}}",
            formats.join(", ")
        ));
    }
    keys
}

fn axis_keys(model: &PlotModel, si: &mut UnitWriter, legends: bool) -> Vec<String> {
    let mut keys = Vec::new();
    for (key, text) in [
        ("title", &model.title),
        ("xlabel", &model.xlabel),
        ("ylabel", &model.ylabel),
        ("zlabel", &model.zlabel),
    ] {
        if !text.trim().is_empty() {
            let text = if key == "title" {
                text.trim().to_owned()
            } else {
                si.title(text.trim())
            };
            keys.push(format!("{key}={{{}}}", label_tex(&text)));
        }
    }
    for (axis, min, max) in [
        ('x', &model.xmin, &model.xmax),
        ('y', &model.ymin, &model.ymax),
    ] {
        for (end, value) in ["min", "max"].into_iter().zip(bounds(min, max)) {
            keys.extend(value.map(|value| format!("{axis}{end}={value}")));
        }
    }
    if !matches!(model.grid.as_str(), "" | "none") {
        keys.push(format!("grid={}", model.grid));
    }
    if legends {
        keys.extend(legend_keys(model));
    }
    for (key, text) in [("width", &model.width), ("height", &model.height)] {
        if let Some(value) = number(text).filter(|v| *v > 0.) {
            keys.push(format!("{key}={}cm", num(value)));
        }
    }
    for (when, key) in [
        (model.equal, "axis equal image"),
        (model.x_reverse, "x dir=reverse"),
        (model.bw, "cycle list name=black white"),
    ] {
        if when {
            keys.push(key.into());
        }
    }
    keys.extend(tick_format(model));
    if !matches!(model.axes.as_str(), "" | "box") {
        keys.push("axis lines=middle".into());
        for (axis, label, anchor) in [('x', &model.xlabel, "west"), ('y', &model.ylabel, "south")] {
            if !label.trim().is_empty() {
                keys.push(format!(
                    "{axis}label style={{at={{(ticklabel* cs:1)}}, anchor={anchor}}}"
                ));
            }
        }
    }
    for (axis, mode) in [('x', &model.xmode), ('y', &model.ymode)] {
        if mode == "log" {
            keys.push(format!("{axis}mode=log"));
        }
    }
    let (xticks, yticks) = (ticks_of('x', &model.xticks), ticks_of('y', &model.yticks));
    keys.extend(xticks.iter().chain(&yticks).cloned());
    if model.axes == "sketch" {
        for (axis, ticks) in [('x', xticks), ('y', yticks)] {
            if ticks.is_empty() {
                keys.push(format!(r"{axis}tick=\empty"));
            }
        }
    }
    if model
        .series
        .iter()
        .take(MAX_SERIES)
        .any(|s| s.source == Source::Quiver)
        && !model
            .series
            .iter()
            .take(MAX_SERIES)
            .any(|s| s.source == Source::Surface)
    {
        keys.push("view={0}{90}".into());
    }
    keys
}

fn function_x(expr: &str) -> String {
    let mut out = String::new();
    let expr = written(or(expr.trim(), "x"));
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut prev = None;
    let mut chars = expr.chars().peekable();
    while let Some(c) = chars.next() {
        if c == 'x'
            && !prev.is_some_and(|c| ident(c) || c == '\\')
            && !chars.peek().copied().is_some_and(ident)
        {
            out.push('\\');
        }
        out.push(c);
        prev = Some(c);
    }
    out
}

fn axis(model: &PlotModel, si: &mut UnitWriter, group: bool) -> Vec<String> {
    let series = model.series.iter().take(MAX_SERIES);
    let drawn: Vec<_> = series
        .clone()
        .filter_map(|s| {
            let lines = series_lines(s, model);
            if lines.is_empty() {
                return None;
            }
            let mut legend = label_tex(s.legend.trim());
            if legend.is_empty()
                && s.source == Source::Fit
                && let Some(eq) = fit_equation(s, model, 4, true)
            {
                legend = format!("$y = {eq}$");
            }
            Some((lines, legend))
        })
        .collect();
    let legends = drawn.iter().any(|(_, legend)| !legend.is_empty());
    let mixed = legends && drawn.iter().any(|(_, legend)| legend.is_empty());
    let mut keys = axis_keys(model, si, legends);
    let mut functions = HashMap::new();
    let mut declared = Vec::new();
    for s in series.filter(|s| {
        s.source == Source::Function
            && model.annotations.iter().any(|a| {
                a.kind != AnnotationKind::Line
                    && (a.series == s.id || (a.kind == AnnotationKind::Area && a.series2 == s.id))
            })
    }) {
        let letter = char::from(b'a' + u8::try_from(declared.len()).unwrap_or(0));
        let name = format!("spxf{letter}");
        declared.push(format!(r"{name}(\x)={};", function_x(&s.expr)));
        functions.insert(s.id.as_str(), name);
    }
    if !declared.is_empty() {
        keys.push(format!("declare function={{{}}}", declared.join(" ")));
    }
    keys.push("trig format plots=rad".into());
    let start = if group {
        r"\nextgroupplot"
    } else {
        r"\begin{axis}"
    };
    let mut lines = vec![format!("{start}[{}]", keys.join(", "))];
    let mut mixed_entries = Vec::new();
    for (series, legend) in drawn {
        lines.extend(series);
        if mixed {
            mixed_entries.push(if legend.is_empty() {
                legend
            } else {
                format!("{{{legend}}}")
            });
        } else if !legend.is_empty() {
            lines.push(format!(r"\addlegendentry{{{legend}}}"));
        }
    }
    if mixed {
        // an empty entry at the end leaves pgfplots a comma it can't read in a legend below
        let last = mixed_entries.iter().rposition(|legend| !legend.is_empty());
        mixed_entries.truncate(last.map_or(0, |last| last + 1));
        lines.push(format!(r"\legend{{{}}}", mixed_entries.join(",")));
    }
    for annotation in &model.annotations {
        lines.extend(annotation_lines(annotation, model, &functions));
    }
    if !group {
        lines.push(r"\end{axis}".into());
    }
    lines
}

pub fn to_pgfplots(model: &PlotModel, si_units: bool, raw: &[RawBlock]) -> DiagramCode {
    let mut units = UnitWriter::new(si_units, false);
    let mut lines = vec![
        r"\pgfplotsset{compat=1.18}".into(),
        r"\begin{tikzpicture}".into(),
    ];
    let mut libraries = Vec::new();
    if model.panels.is_empty() {
        lines.extend(axis(model, &mut units, false));
    } else {
        let columns = model.group_width();
        let rows = model.panels.len().div_ceil(columns);
        lines.push(format!(
            r"\begin{{groupplot}}[group style={{group size={columns} by {rows}}}]"
        ));
        for panel in &model.panels {
            lines.extend(axis(panel, &mut units, true));
        }
        lines.push(r"\end{groupplot}".into());
        libraries.push("pgfplots.groupplots".into());
    }
    lines.push(r"\end{tikzpicture}".into());
    let body = super::parse::with_raw(&(lines.join("\n") + "\n"), raw);
    if body.contains("fill between[") {
        libraries.push("pgfplots.fillbetween".into());
    }
    let mut packages = vec!["pgfplots".to_owned()];
    for package in maths_packages(&[&body]) {
        if !packages.contains(&package) {
            packages.push(package);
        }
    }
    DiagramCode {
        body,
        packages,
        libraries,
    }
}
