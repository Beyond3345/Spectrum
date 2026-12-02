use std::{collections::HashMap, fmt::Write};

use crate::studio::ParseError;

use super::eval::number;
use super::import::{group, split_top};
use super::model::{MAX_SERIES, PlotModel, Series, Source};

pub(crate) fn read(text: &str) -> Result<PlotModel, ParseError> {
    let mut panels = Vec::new();
    let mut rest = text;
    let mut grouped = text.contains("#grid(");
    while let Some((prefix, diagram)) = rest.split_once("lq.diagram") {
        let Some((body, after)) = group(diagram, '(') else {
            return Err(ParseError::new(crate::i18n::t(
                spectrum_ui::i18n::diagram::plots::Key::LilaqUnclosed,
            )));
        };
        grouped |= prefix.contains("grid(");
        panels.push(read_diagram(body));
        rest = after;
    }
    if panels.is_empty() {
        return Err(ParseError::new(crate::i18n::t(
            spectrum_ui::i18n::diagram::plots::Key::NoLilaq,
        )));
    }
    if panels.len() == 1 && !grouped {
        return Ok(panels.remove(0));
    }
    let columns = text
        .split_once("#grid")
        .and_then(|(_, rest)| group(rest, '('))
        .and_then(|(args, _)| {
            named(&split_top(args, ",", true))
                .get("columns")
                .and_then(|n| n.parse().ok())
        });
    Ok(PlotModel {
        panels,
        group_columns: columns,
        series: Vec::new(),
        ..PlotModel::default()
    })
}

fn named<'a>(args: &[&'a str]) -> HashMap<&'a str, &'a str> {
    args.iter()
        .filter_map(|arg| {
            let (name, value) = arg.trim().split_once(':')?;
            let name = name.trim();
            (!name.is_empty() && name.bytes().all(|c| c.is_ascii_lowercase() || c == b'-'))
                .then(|| (name, value.trim()))
        })
        .collect()
}

fn text(value: &str) -> String {
    serde_json::from_str(value)
        .unwrap_or_else(|_| group(value, '[').map_or("", |(s, _)| s).to_owned())
}

fn tuple(value: &str) -> Vec<&str> {
    group(value, '(').map_or_else(Vec::new, |(items, _)| {
        split_top(items, ",", true)
            .into_iter()
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect()
    })
}

fn read_diagram(body: &str) -> PlotModel {
    let args = split_top(body, ",", true);
    let keys = named(&args);
    let key = |name| keys.get(name).copied().unwrap_or_default();
    let limit = |name, idx: usize| {
        tuple(key(name))
            .get(idx)
            .copied()
            .filter(|s| number(s).is_some())
            .unwrap_or("")
            .into()
    };
    let dim = |name| key(name).strip_suffix("cm").unwrap_or_default().to_owned();
    let axis = |name| named(&tuple(key(name)));
    let (x, y) = (axis("xaxis"), axis("yaxis"));
    let legend = named(&tuple(key("legend")));
    let mut plot = PlotModel {
        series: Vec::new(),
        title: text(key("title")),
        xlabel: text(key("xlabel")),
        ylabel: text(key("ylabel")),
        width: dim("width"),
        height: dim("height"),
        xmin: limit("xlim", 0),
        xmax: limit("xlim", 1),
        ymin: limit("ylim", 0),
        ymax: limit("ylim", 1),
        grid: if key("grid") == "none" {
            "none"
        } else {
            "major"
        }
        .into(),
        xmode: text(key("xscale")),
        ymode: text(key("yscale")),
        axes: if x.get("ticks") == Some(&"none") || y.get("ticks") == Some(&"none") {
            "sketch"
        } else if x.get("position") == Some(&"0") && y.get("position") == Some(&"0") {
            "centre"
        } else {
            ""
        }
        .into(),
        xticks: ticks(&x),
        yticks: ticks(&y),
        x_reverse: x.get("inverted") == Some(&"true"),
        equal: key("aspect-ratio") == "1",
        legend_pos: match legend.get("position").copied().unwrap_or_default() {
            "top + left" if legend.contains_key("dx") => "outer north east",
            "top + left" => "north west",
            "bottom + left" => "south west",
            "bottom + right" => "south east",
            "bottom + center" => "below",
            _ => "north east",
        }
        .into(),
        ..PlotModel::default()
    };
    for arg in args {
        if plot.series.len() == MAX_SERIES {
            break;
        }
        let arg = arg.trim();
        if let Some(series) = read_series(arg, plot.series.len()) {
            plot.series.push(series);
        } else if let Some((x, y, label)) = read_label(arg)
            && let Some(s) = plot.series.last_mut()
            && let Some(line) = s
                .points
                .lines()
                .position(|line| line.starts_with(&format!("{x}, {y}")))
        {
            let mut lines: Vec<_> = s.points.lines().map(str::to_owned).collect();
            let _ = write!(lines[line], " = {label}");
            s.points = lines.join("\n");
        }
    }
    plot
}

fn ticks(keys: &HashMap<&str, &str>) -> String {
    let Some(raw) = keys.get("ticks") else {
        return String::new();
    };
    let tuple_items = tuple(raw);
    let options = named(&tuple_items);
    let labels = options.get("labels").map_or_else(Vec::new, |s| tuple(s));
    let values = options.get("ticks").map_or(tuple_items, |s| tuple(s));
    values
        .into_iter()
        .enumerate()
        .filter_map(|(i, value)| {
            let pair = tuple(value);
            let (n, label) = match pair.as_slice() {
                [n, label] => (*n, text(label)),
                _ => (value, labels.get(i).map_or_else(String::new, |s| text(s))),
            };
            number(n)?;
            Some(if label.is_empty() || label == n {
                n.into()
            } else {
                format!("{n} = {label}")
            })
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn read_series(arg: &str, index: usize) -> Option<Series> {
    let arg = arg.strip_prefix("..").unwrap_or(arg).trim_start();
    if let Some(block) = arg.strip_prefix("{ let rows = ") {
        return file_series(block, index);
    }
    let spread = tuple(arg);
    let overlay = spread
        .get(1)
        .and_then(|line| line.strip_prefix("lq.plot"))
        .map(tuple);
    let arg = spread.first().copied().unwrap_or(arg);
    let (command, body) = arg.strip_prefix("lq.")?.split_once('(')?;
    if !matches!(command, "plot" | "scatter" | "bar" | "stem") {
        return None;
    }
    let wrapped = format!("({body}");
    let args = tuple(&wrapped);
    let [xs, ys, ..] = args.as_slice() else {
        return None;
    };
    let (xs, ys) = (tuple(xs), tuple(ys));
    if xs.is_empty() || xs.len() != ys.len() {
        return None;
    }
    let opts = named(&args);
    let key = |name| opts.get(name).copied().unwrap_or_default();
    let overlay_opts = overlay.as_ref().map(|args| named(args));
    let error_key = overlay_opts
        .as_ref()
        .and_then(|opts| opts.get("yerr"))
        .copied()
        .unwrap_or_else(|| key("yerr"));
    let errors = tuple(error_key);
    let points = xs
        .into_iter()
        .zip(ys)
        .enumerate()
        .filter_map(|(i, (x, y))| {
            number(x)?;
            number(y)?;
            Some(
                if let Some(e) = errors.get(i).copied().filter(|e| number(e).is_some()) {
                    format!("{x}, {y}, {e}")
                } else {
                    format!("{x}, {y}")
                },
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut s = style(command, &opts, index);
    s.source = Source::Points;
    s.points = points;
    Some(s)
}

fn style(command: &str, opts: &HashMap<&str, &str>, index: usize) -> Series {
    let key = |name| opts.get(name).copied().unwrap_or_default();
    let stroke = named(&tuple(key("stroke")));
    let line = if key("stroke") == "none" || command == "scatter" {
        "none".into()
    } else {
        match text(stroke.get("dash").copied().unwrap_or_default()).as_str() {
            "dash-dotted" => "dashdotted",
            "dashed" => "dashed",
            "dotted" => "dotted",
            _ => "solid",
        }
        .into()
    };
    let colour = key(if command == "bar" { "fill" } else { "color" })
        .strip_prefix("rgb")
        .and_then(|s| group(s, '('))
        .map_or_else(String::new, |(s, _)| text(s));
    let mark = match text(key("mark")).as_str() {
        "x" => "x",
        "+" => "+",
        "s" => "square*",
        "^" => "triangle*",
        "d" => "diamond*",
        "o" => "*",
        _ => "",
    };
    Series {
        bars: command == "bar",
        stem: command == "stem",
        line,
        colour,
        marks: command == "scatter" || !matches!(key("mark"), "" | "none"),
        mark: mark.into(),
        legend: text(key("label")),
        ..Series::new(format!("s{}", index + 1))
    }
}

fn file_series(block: &str, index: usize) -> Option<Series> {
    let (loader, plot) = block.split_once("; ")?;
    let (kind, _) = loader.split_once('(')?;
    let args = tuple(loader.get(kind.len()..)?);
    let file = text(args.first()?);
    if file.is_empty() {
        return None;
    }
    let plot = plot.rsplit_once("; ").map_or(plot, |(_, plot)| plot);
    let spread = tuple(plot);
    let overlay_opts = spread
        .get(1)
        .and_then(|line| line.strip_prefix("lq.plot"))
        .map(tuple)
        .map(|args| named(&args));
    let plot = spread.first().copied().unwrap_or(plot);
    let (command, _) = plot.strip_prefix("lq.")?.split_once('(')?;
    let plot_args = tuple(plot.get(command.len() + 3..)?);
    let [x, y, ..] = plot_args.as_slice() else {
        return None;
    };
    let opts = named(&plot_args);
    let col = |arg: &str| -> Option<String> {
        let key = arg.split_once("spx-column(")?.1.split_once(')')?.0.trim();
        Some(if key.starts_with('"') {
            text(key)
        } else {
            key.into()
        })
    };
    let mut s = style(command, &opts, index);
    s.source = Source::Data;
    s.file = file;
    s.x = col(x).unwrap_or_default();
    s.y = col(y).unwrap_or_default();
    s.yerr = overlay_opts
        .as_ref()
        .and_then(|opts| opts.get("yerr"))
        .or_else(|| opts.get("yerr"))
        .and_then(|arg| col(arg))
        .unwrap_or_default();
    if kind == "csv" {
        let sep = match named(&args).get("delimiter").map(|s| text(s)).as_deref() {
            Some("\t") => "tab",
            Some(";") => "semicolon",
            _ => "comma",
        };
        if super::import::separator_of(&s.file).map(super::import::Separator::key) != Some(sep) {
            s.sep = sep.into();
        }
    }
    Some(s)
}

fn read_label(arg: &str) -> Option<(&str, &str, String)> {
    let (body, _) = group(arg.strip_prefix("lq.place")?, '(')?;
    let args = split_top(body, ",", true);
    let [x, y, label, ..] = args.as_slice() else {
        return None;
    };
    number(x)?;
    number(y)?;
    let label = text(label.trim());
    (!label.is_empty()).then(|| (x.trim(), y.trim(), label))
}
