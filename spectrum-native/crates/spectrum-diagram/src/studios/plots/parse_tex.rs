use std::{collections::HashMap, fmt::Write};

use crate::studio::ParseError;
use crate::studios::kit::label_text;
use crate::units::units_as_text;

use super::eval::number;
use super::import::{group, split_top};
use super::model::{MAX_SERIES, PlotModel, Series, Source};

pub(crate) fn read(text: &str) -> Result<PlotModel, ParseError> {
    if let Some((before, rest)) = text.split_once(r"\begin{groupplot}") {
        let Some((inside, _)) = rest.split_once(r"\end{groupplot}") else {
            return Err(ParseError::new(crate::i18n::t(
                spectrum_ui::i18n::diagram::plots::Key::GroupplotUnclosed,
            ))
            .at(before.lines().count().max(1)));
        };
        let (keys, panels) = options(inside)?;
        let columns = keys
            .get("group style")
            .and_then(|style| group(style, '{'))
            .and_then(|(keys, _)| option_map(keys).get("group size").copied())
            .and_then(|size| size.split_once(" by "))
            .and_then(|(columns, _)| columns.trim().parse().ok());
        let panels = panels
            .split(r"\nextgroupplot")
            .skip(1)
            .map(|panel| axis(panel, ""))
            .collect::<Result<_, _>>()?;
        return Ok(PlotModel {
            series: Vec::new(),
            panels,
            group_columns: columns,
            ..PlotModel::default()
        });
    }
    for (env, mode) in [
        ("axis", ""),
        ("semilogxaxis", "x"),
        ("semilogyaxis", "y"),
        ("loglogaxis", "xy"),
    ] {
        let begin = format!(r"\begin{{{env}}}");
        if let Some((before, rest)) = text.split_once(&begin) {
            let Some((inside, _)) = rest.split_once(&format!(r"\end{{{env}}}")) else {
                return Err(ParseError::new(crate::i18n::t(
                    spectrum_ui::i18n::diagram::plots::Key::AxisUnclosed,
                ))
                .at(before.lines().count().max(1)));
            };
            return axis(inside, mode);
        }
    }
    Err(ParseError::new(crate::i18n::t(
        spectrum_ui::i18n::diagram::plots::Key::NoAxis,
    )))
}

pub(crate) fn ungroup(text: &str) -> &str {
    group(text, '{')
        .filter(|(_, rest)| rest.trim().is_empty())
        .map_or(text.trim(), |(inside, _)| inside)
}

fn axis(inside: &str, mode: &str) -> Result<PlotModel, ParseError> {
    let (keys, body) = options(inside)?;
    let key = |name| keys.get(name).copied().unwrap_or_default();
    let label = |name| units_as_text(&label_text(ungroup(key(name))));
    let mut plot = PlotModel {
        series: Vec::new(),
        xlabel: label("xlabel"),
        ylabel: label("ylabel"),
        zlabel: label("zlabel"),
        title: label("title"),
        xmin: ungroup(key("xmin")).into(),
        xmax: ungroup(key("xmax")).into(),
        ymin: ungroup(key("ymin")).into(),
        ymax: ungroup(key("ymax")).into(),
        grid: if key("grid").is_empty() {
            "none"
        } else {
            key("grid")
        }
        .into(),
        width: key("width").strip_suffix("cm").unwrap_or_default().into(),
        height: key("height").strip_suffix("cm").unwrap_or_default().into(),
        legend_pos: if key("legend style").contains("legend columns=-1") {
            "below"
        } else if key("legend pos").is_empty() {
            "outer north east"
        } else {
            key("legend pos")
        }
        .into(),
        xmode: if mode.contains('x') {
            "log"
        } else {
            key("xmode")
        }
        .into(),
        ymode: if mode.contains('y') {
            "log"
        } else {
            key("ymode")
        }
        .into(),
        xticks: ticks('x', &keys),
        yticks: ticks('y', &keys),
        axes: if key("xtick") == r"\empty" || key("ytick") == r"\empty" {
            "sketch"
        } else if key("axis lines") == "middle" {
            "centre"
        } else {
            ""
        }
        .into(),
        equal: keys.contains_key("axis equal image"),
        x_reverse: key("x dir") == "reverse",
        bw: key("cycle list name") == "black white",
        tick_plain: key("tick label style").contains("1000 sep={}"),
        tick_comma: key("tick label style").contains("use comma"),
        tick_decimals: key("tick label style")
            .split_once("precision=")
            .map_or("", |(_, after)| after.trim_end_matches('}'))
            .into(),
        ..PlotModel::default()
    };
    read_series(body, &mut plot)?;
    Ok(plot)
}

fn read_series(body: &str, plot: &mut PlotModel) -> Result<(), ParseError> {
    let mut pieces = Vec::new();
    let mut skipped = false;
    let mut lines = body.lines();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix(r"\addplot") {
            let mut command = rest.to_owned();
            while !command.trim_end().ends_with(';') {
                let Some(next) = lines.next() else {
                    return Err(ParseError::new(crate::i18n::t(
                        spectrum_ui::i18n::diagram::plots::Key::NoSemicolon,
                    )));
                };
                command.push('\n');
                command.push_str(next);
            }
            if plot.series.len() == MAX_SERIES {
                skipped = true;
                continue;
            }
            if let Some((mut series, forget)) = series(&command, plot.series.len())? {
                if forget {
                    pieces.push(series);
                    continue;
                }
                if !pieces.is_empty() && series.source == Source::Function {
                    pieces.insert(0, series.clone());
                    series.source = Source::Piecewise;
                    series.pieces = pieces
                        .drain(..)
                        .map(|s| super::model::Piece {
                            expr: s.expr,
                            from: s.from,
                            to: s.to,
                        })
                        .collect();
                }
                pieces.clear();
                plot.series.push(series);
                skipped = false;
            } else {
                skipped = true;
            }
        } else if let Some(rest) = line.strip_prefix(r"\addlegendentry") {
            if !skipped
                && let Some((legend, _)) = group(rest, '{')
                && let Some(series) = plot.series.last_mut()
            {
                series.legend = label_text(legend);
            }
        } else if let Some(rest) = line.strip_prefix(r"\legend")
            && let Some((entries, _)) = group(rest, '{')
        {
            for (series, label) in plot.series.iter_mut().zip(split_top(entries, ",", false)) {
                series.legend = label_text(ungroup(label));
            }
        }
    }
    Ok(())
}

fn ticks(axis: char, keys: &HashMap<&str, &str>) -> String {
    let key = format!("{axis}tick");
    let name = format!("{axis}ticklabels");
    let Some((values, _)) = keys.get(key.as_str()).and_then(|s| group(s, '{')) else {
        return String::new();
    };
    let labels = keys
        .get(name.as_str())
        .and_then(|s| group(s, '{'))
        .map_or_else(Vec::new, |(s, _)| split_top(s, ",", false));
    split_top(values, ",", false)
        .into_iter()
        .enumerate()
        .map(|(i, at)| {
            let label = labels.get(i).map_or("", |s| ungroup(s));
            let fallback = super::code::ticks_of(axis, &format!("{at}; 0 = label"))
                .pop()
                .and_then(|key| {
                    group(key.split_once('=')?.1, '{').map(|(inside, _)| {
                        split_top(inside, ",", false)
                            .first()
                            .map_or("", |v| ungroup(v))
                            .to_owned()
                    })
                });
            if label.is_empty() || fallback.as_deref() == Some(label) {
                at.trim().into()
            } else {
                format!("{} = {}", at.trim(), label_text(label))
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn option_map(options: &str) -> HashMap<&str, &str> {
    split_top(options, ",", false)
        .into_iter()
        .map(|option| {
            let (key, value) = option.split_once('=').unwrap_or((option, ""));
            (key.trim(), value.trim())
        })
        .collect()
}

fn options(text: &str) -> Result<(HashMap<&str, &str>, &str), ParseError> {
    let text = text.trim_start();
    if text.starts_with('[') {
        let Some((option, rest)) = group(text, '[') else {
            return Err(ParseError::new(crate::i18n::t(
                spectrum_ui::i18n::diagram::plots::Key::OptionsUnclosed,
            )));
        };
        Ok((option_map(option), rest))
    } else {
        Ok((HashMap::new(), text))
    }
}

fn domain(value: &str) -> (&str, &str) {
    let bounds = split_top(value, ":", false);
    match bounds.as_slice() {
        [a, b] => (ungroup(a), ungroup(b)),
        _ => ("", ""),
    }
}

fn colour(text: &str) -> String {
    if let Some(rgb) = ungroup(text).strip_prefix("rgb,255:") {
        let values: Vec<_> = rgb
            .split(';')
            .filter_map(|entry| entry.split_once(',')?.1.parse::<u8>().ok())
            .collect();
        if let [r, g, b] = values.as_slice() {
            return format!("#{r:02x}{g:02x}{b:02x}");
        }
    }
    text.into()
}

fn series(text: &str, index: usize) -> Result<Option<(Series, bool)>, ParseError> {
    let (prefix, text) = text.trim().strip_suffix(';').map_or(("", text), |t| {
        if let Some(rest) = t.strip_prefix('3') {
            ("3", rest)
        } else {
            ("", t)
        }
    });
    let text = text.trim_start_matches('+');
    let (keys, content) = options(text)?;
    let content = content.trim();
    let key = |name| keys.get(name).copied().unwrap_or_default();
    let has = |name| keys.contains_key(name);
    let forget = has("forget plot");
    if has("samples at")
        || key("draw") == "none"
        || content.starts_with("fill between")
        || content.ends_with(r"\closedcycle")
        // a tangent or a secant, straight or, on a log axis, sampled
        || (forget && (key("samples") == "2" || content.contains("{spxf")))
    {
        return Ok(None);
    }
    let (from, to) = domain(key("domain"));
    let (y_from, y_to) = domain(key("y domain"));
    let mut series = Series {
        from: from.into(),
        to: to.into(),
        y_from: y_from.into(),
        y_to: y_to.into(),
        samples: number(key("samples")).unwrap_or(100.),
        colour: colour(key("color")),
        mark: key("mark").into(),
        marks: !has("no markers") && !has("ycomb"),
        line: ["dashed", "dotted", "dashdotted"]
            .into_iter()
            .find(|&k| has(k))
            .unwrap_or(if has("only marks") { "none" } else { "solid" })
            .into(),
        bars: has("ybar"),
        stem: has("ycomb"),
        breaks: has("restrict y to domain"),
        ..Series::new(format!("s{}", index + 1))
    };
    if let Some(content) = content.strip_prefix("coordinates") {
        if let Some((points, rest)) = group(content, '{').filter(|(_, rest)| rest.trim().is_empty())
            && let Some(points) = coordinates(points)
        {
            let _ = rest;
            series.source = Source::Points;
            series.points = points;
        } else {
            return Ok(None);
        }
    } else if let Some(content) = content.strip_prefix("table") {
        if !read_table(content, &mut series)? {
            return Ok(None);
        }
    } else if let Some((coords, "")) = group(content, '(') {
        let parts = split_top(coords, ",", false);
        let [x, y] = parts.as_slice() else {
            return Ok(None);
        };
        let (x, y) = (ungroup(x), ungroup(y));
        if let Some(radius) = x.strip_prefix('(').and_then(|x| x.strip_suffix(")*cos(t)"))
            && y == format!("({radius})*sin(t)")
        {
            series.source = Source::Polar;
            series.expr = radius.into();
        } else {
            series.source = Source::Parametric;
            let var = key("variable");
            // Convert the PGF variable to the model's t, including the usual TeX control word.
            series.expr = replace_variable(y, var);
            series.expr_x = replace_variable(x, var);
        }
    } else if let Some((expr, "")) = group(content, '{') {
        if prefix == "3" && has("quiver") {
            let opts = option_map(ungroup(key("quiver")));
            let (Some(u), Some(v)) = (opts.get("u"), opts.get("v")) else {
                return Ok(None);
            };
            series.source = Source::Quiver;
            let (u, v) = (ungroup(u), ungroup(v));
            series.normalise =
                opts.contains_key("scale arrows") && u.contains("/(sqrt(") && v.contains("/(sqrt(");
            let component = |value: &str| {
                if series.normalise {
                    value
                        .split_once(")/(sqrt(")
                        .and_then(|(part, _)| part.strip_prefix('('))
                        .unwrap_or(value)
                        .to_owned()
                } else {
                    value.to_owned()
                }
            };
            series.expr_x = component(u);
            series.expr = component(v);
        } else {
            series.source = if prefix == "3" {
                Source::Surface
            } else {
                Source::Function
            };
            series.expr = expr.replace(r"\x", "x").replace(r"\y", "y");
        }
    } else {
        return Ok(None);
    }
    Ok(Some((series, forget)))
}

fn replace_variable(expr: &str, var: &str) -> String {
    let var = var.trim_start_matches('\\');
    if var.is_empty() {
        return expr.into();
    }
    let control = format!(r"\{var}");
    let mut result = String::new();
    for part in
        expr.split_inclusive(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '\\'))
    {
        let end = part
            .trim_end_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '\\'))
            .len();
        let (ident, suffix) = part.split_at(end);
        result.push_str(if ident == var || ident == control {
            "t"
        } else {
            ident
        });
        result.push_str(suffix);
    }
    result
}

fn coordinates(mut text: &str) -> Option<String> {
    let mut points = Vec::new();
    while !text.trim().is_empty() {
        let (point, rest) = group(text, '(')?;
        let (x, y) = point.split_once(',')?;
        number(x)?;
        number(y)?;
        let mut value = format!("{}, {}", x.trim(), y.trim());
        text = rest.trim_start();
        if let Some(rest) = text.strip_prefix("+-") {
            let (err, rest) = group(rest, '(')?;
            let (x, err) = err.split_once(',')?;
            if number(x) != Some(0.) {
                return None;
            }
            number(err)?;
            let _ = write!(value, ", {}", err.trim());
            text = rest.trim_start();
        }
        if text.starts_with('[') {
            // a label in braces, for its own brackets, ends at `}]`
            let braced = group(&text[1..], '{')
                .filter(|(label, _)| label.contains(['[', ']']))
                .and_then(|(label, rest)| Some((label, rest.strip_prefix(']')?)));
            let (label, rest) = match braced {
                Some(found) => found,
                None => group(text, '[')?,
            };
            if !label.is_empty() {
                let _ = write!(value, " = {}", label_text(label));
            }
            text = rest;
        }
        points.push(value);
    }
    (!points.is_empty()).then(|| points.join("\n"))
}

fn read_table(content: &str, series: &mut Series) -> Result<bool, ParseError> {
    let (table, data) = options(content)?;
    let Some((data, rest)) = group(data, '{') else {
        return Ok(false);
    };
    if !rest.trim().is_empty() {
        return Ok(false);
    }
    let column = |name: &str| {
        table.get(name).map_or_else(
            || {
                table
                    .get(format!("{name} index").as_str())
                    .copied()
                    .unwrap_or("")
            },
            |s| ungroup(s),
        )
    };
    series.source = Source::Data;
    series.x = column("x").into();
    series.y = column("y").into();
    series.yerr = column("y error").into();
    if table.get("row sep") == Some(&r"\\") || data.contains('\n') {
        series.inline = data
            .replace(r"\\", "\n")
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        series.sep = table.get("col sep").copied().unwrap_or_default().into();
    } else {
        series.file = data.into();
        let sep = table.get("col sep").copied().unwrap_or_default();
        let default =
            super::import::separator_of(&series.file).map_or("", super::import::Separator::key);
        if sep != default {
            series.sep = sep.into();
        }
    }
    Ok(true)
}
