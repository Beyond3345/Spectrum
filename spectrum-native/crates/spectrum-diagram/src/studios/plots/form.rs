//! The plot form of 2.8.1 as the inspector's rows: a series' own fields for its kind, the axes'
//! fields, the notes under them, and which panel of a group an id is in.

use super::code::{fit_equation, points_of};
use super::eval::Expression;
use super::model::{Piece, PlotModel, Series, Source};
use super::studio::{choice, series_label, words};
use crate::draw::annotate;
use crate::i18n::{t, tf};
use crate::studio::{Field, FieldHint, FieldKind, FieldValue};
use crate::studios::kit::is_colour;
use spectrum_ui::i18n::diagram::plots::Key;

pub(super) const SOURCES: [(Source, &str, &str); 11] = [
    (Source::Function, "function", "Function y = f(x)"),
    (Source::Points, "points", "Points typed in"),
    (Source::Fit, "fit", "Least-squares line"),
    (Source::Data, "data", "Data file"),
    (Source::Parametric, "parametric", "Parametric (x(t), y(t))"),
    (Source::Polar, "polar", "Polar r = f(t)"),
    (Source::Piecewise, "piecewise", "Piecewise function"),
    (Source::Signal, "signal", "Signal"),
    (Source::Quiver, "quiver", "Vector field"),
    (Source::Surface, "surface", "Surface z = f(x, y)"),
    (Source::Histogram, "histogram", "Histogram"),
];
const SIGNALS: [(&str, &str); 7] = [
    ("sine", "Sine"),
    ("square", "Square wave"),
    ("triangle", "Triangle wave"),
    ("sawtooth", "Sawtooth"),
    ("pulse", "Pulse train"),
    ("rectified", "Rectified sine"),
    ("step", "Step"),
];
const LINES: [(&str, &str); 5] = [
    ("solid", "Solid"),
    ("dashed", "Dashed"),
    ("dotted", "Dotted"),
    ("dashdotted", "Dash-dot"),
    ("none", "None: marks only"),
];
const MARKS: [(&str, &str); 11] = [
    ("", "Auto"),
    ("*", "Filled circle"),
    ("o", "Open circle"),
    ("x", "Cross"),
    ("+", "Plus"),
    ("square*", "Filled square"),
    ("square", "Open square"),
    ("triangle*", "Filled triangle"),
    ("triangle", "Open triangle"),
    ("diamond*", "Filled diamond"),
    ("diamond", "Open diamond"),
];
const LEGEND_PLACES: [(&str, &str); 6] = [
    ("north west", "Top left"),
    ("north east", "Top right"),
    ("south west", "Bottom left"),
    ("south east", "Bottom right"),
    ("outer north east", "Outside, top right"),
    ("below", "Below, in a row"),
];
const GRIDS: [(&str, &str); 3] = [
    ("none", "None"),
    ("major", "Major lines"),
    ("both", "Major and minor lines"),
];
const AXES: [(&str, &str); 3] = [
    ("", "Box"),
    ("centre", "Through the origin"),
    ("sketch", "Sketch: arrows, no ticks"),
];
const SCALES: [(&str, &str); 2] = [("", "Linear"), ("log", "Logarithmic")];
const SEPARATORS: [(&str, &str); 5] = [
    ("", "Auto"),
    ("comma", "Commas"),
    ("semicolon", "Semicolons"),
    ("tab", "Tabs"),
    ("space", "Spaces"),
];

/// The id of the frame a plot is drawn in.
pub(super) const AXIS: &str = "axis";

// ─── the panels of a group ───

/// Which panel an id on the canvas is in (`None`: a plot of its own), and its id there: a group's
/// ids are `p0-s1`.
pub(super) fn place<'a>(model: &PlotModel, id: &'a str) -> Option<(Option<usize>, &'a str)> {
    if model.panels.is_empty() {
        return Some((None, id));
    }
    let (panel, id) = id.strip_prefix('p')?.split_once('-')?;
    let panel = panel.parse().ok().filter(|p| *p < model.panels.len())?;
    Some((Some(panel), id))
}

/// The panel new things go in: the one the selection is in, else the first.
pub(crate) fn target(model: &PlotModel, selection: &[String]) -> Option<usize> {
    if model.panels.is_empty() {
        return None;
    }
    let of = |id: &String| place(model, id).and_then(|(panel, _)| panel);
    Some(selection.iter().find_map(of).unwrap_or(0))
}

pub(super) fn panel(model: &PlotModel, panel: Option<usize>) -> &PlotModel {
    panel.and_then(|p| model.panels.get(p)).unwrap_or(model)
}

pub(crate) fn panel_mut(model: &mut PlotModel, panel: Option<usize>) -> &mut PlotModel {
    match panel {
        Some(p) if p < model.panels.len() => &mut model.panels[p],
        _ => model,
    }
}

pub(super) fn id_in(panel: Option<usize>, id: &str) -> String {
    panel.map_or_else(|| id.to_owned(), |p| format!("p{p}-{id}"))
}

/// `s2` after `s1`.
pub(super) fn next_id<'a>(prefix: &str, used: impl Iterator<Item = &'a String>) -> String {
    let used: Vec<&String> = used.collect();
    // one more than are used, so one of them is free
    (1..=used.len() + 1)
        .map(|n| format!("{prefix}{n}"))
        .find(|id| !used.contains(&id))
        .unwrap_or_default()
}

// ─── rows ───

struct Rows {
    fields: Vec<Field>,
    fold: Option<&'static str>,
}

impl Rows {
    fn add(&mut self, id: &str, label: &str, kind: FieldKind, value: FieldValue) {
        self.fields.push(Field {
            id: id.into(),
            label: words(label).into(),
            kind,
            value,
            fold: self.fold,
        });
    }

    fn text(&mut self, id: &str, label: &str, value: &str) {
        self.add(id, label, FieldKind::Text, FieldValue::Text(value.into()));
    }

    fn lines(&mut self, id: &str, label: &str, value: String) {
        self.add(id, label, FieldKind::Lines, FieldValue::Text(value));
    }

    fn number(&mut self, id: &str, label: &str, value: f64) {
        self.add(id, label, FieldKind::Number, FieldValue::Number(value));
    }

    fn choice(&mut self, id: &str, label: &str, options: &[(&str, &str)], value: &str) {
        self.add(id, label, choice(options), FieldValue::Text(value.into()));
    }

    fn toggle(&mut self, id: &str, label: &str, on: bool) {
        self.add(id, label, FieldKind::Toggle, FieldValue::On(on));
    }

    fn range(&mut self, s: &Series, from: &str, to: &str) {
        self.text("from", from, &s.from);
        self.text("to", to, &s.to);
    }
}

pub(super) fn colour_field(value: &str, fold: &'static str) -> Field {
    let value = (!value.is_empty()).then(|| value.to_owned());
    let mut field = annotate::colour_field("colour", t(Key::Colour), t(Key::Auto), value.as_ref());
    field.fold = Some(fold);
    field
}

/// A line for each piece: `x^2, 0, 2`.
fn pieces_text(pieces: &[Piece]) -> String {
    let line = |p: &Piece| {
        let parts = [&p.expr, &p.from, &p.to].map(|s| s.trim());
        parts.join(", ").trim_end_matches([',', ' ']).to_owned()
    };
    pieces.iter().map(line).collect::<Vec<_>>().join("\n")
}

fn pieces_of(text: &str) -> Vec<Piece> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            // a comma inside brackets is the formula's own: max(x, 1), 0, 2
            let mut depth = 0_i32;
            let mut parts = line.splitn(3, |c| {
                depth += i32::from(c == '(') - i32::from(c == ')');
                c == ',' && depth == 0
            });
            let mut part = || parts.next().unwrap_or_default().trim().to_owned();
            Piece {
                expr: part(),
                from: part(),
                to: part(),
            }
        })
        .collect()
}

pub(super) fn has_points(model: &PlotModel) -> bool {
    model.series.iter().any(|s| s.source == Source::Points)
}

fn samples(s: &Series) -> (u32, u32) {
    match s.source {
        Source::Quiver => (15, 40),
        // pgfplots runs out of memory well before a surface of 10 000 a side
        Source::Surface => (100, 100),
        _ => (100, 10_000),
    }
}

/// The fields of a series: its kind's own, then the line, marks and colour under a fold. One that
/// would change nothing as the series stands is left out.
#[allow(
    clippy::too_many_lines,
    reason = "declares each kind's fields together"
)]
pub(super) fn series_fields(s: &Series, model: &PlotModel) -> Vec<Field> {
    let mut rows = Rows {
        fields: Vec::new(),
        fold: None,
    };
    let kind = SOURCES.iter().find(|(source, ..)| *source == s.source);
    rows.choice(
        "kind",
        "Kind",
        &SOURCES.map(|(_, id, label)| (id, label)),
        kind.map_or("", |(_, id, _)| *id),
    );
    let (fallback, most) = samples(s);
    let count = f64::from(s.sample_count(fallback, most));
    match s.source {
        Source::Function => {
            rows.text("expr", "y = (in x, radians)", &s.expr);
            rows.range(s, "x from", "x to");
            rows.number("samples", "Samples", count);
        }
        Source::Points => rows.lines("points", "Points: x, y on each line", s.points.clone()),
        Source::Fit => {
            let of = model
                .series
                .iter()
                .enumerate()
                .filter(|(_, p)| p.source == Source::Points)
                .map(|(ix, p)| (p.id.clone(), series_label(ix, p)))
                .collect();
            rows.add(
                "of",
                "Through the points of",
                FieldKind::Choice(of),
                FieldValue::Text(s.of.clone()),
            );
            rows.toggle("origin", "Through the origin", s.origin);
            rows.range(s, "x from", "x to");
        }
        Source::Data => {
            let column = |optional| FieldKind::Column {
                file: s.file.clone(),
                optional,
            };
            rows.add(
                "file",
                "File",
                FieldKind::File,
                FieldValue::Text(s.file.clone()),
            );
            rows.add(
                "x",
                "x column",
                column(false),
                FieldValue::Text(s.x.clone()),
            );
            rows.add(
                "y",
                "y column",
                column(false),
                FieldValue::Text(s.y.clone()),
            );
            // the one the file's ending already means would change nothing
            let own = super::import::separator_of(&s.file).map(super::import::Separator::key);
            let split: Vec<_> = SEPARATORS
                .into_iter()
                .filter(|(id, _)| own != Some(*id) || s.sep == *id)
                .collect();
            rows.choice("sep", "Columns split by", &split, &s.sep);
        }
        Source::Parametric | Source::Polar => {
            if s.source == Source::Parametric {
                rows.text("exprX", "x = (in t)", &s.expr_x);
                rows.text("expr", "y = (in t)", &s.expr);
            } else {
                rows.text("expr", "r = (in t, radians)", &s.expr);
            }
            rows.range(s, "t from", "t to");
            rows.number("samples", "Samples", count);
        }
        Source::Piecewise => {
            rows.lines(
                "pieces",
                "Pieces: y, from, to on each line",
                pieces_text(&s.pieces),
            );
            rows.number("samples", "Samples per piece", count);
        }
        Source::Signal => {
            let step = s.signal == "step";
            let wave = if s.signal.is_empty() {
                "square"
            } else {
                &s.signal
            };
            rows.choice("signal", "Waveform", &SIGNALS, wave);
            let (height, period) = if step {
                ("Height", "Steps at t =")
            } else {
                ("Amplitude", "Period")
            };
            rows.text("amplitude", height, &s.amplitude);
            rows.text("period", period, &s.period);
            if s.signal == "pulse" {
                rows.text("duty", "Fraction of each period high", &s.duty);
            }
            rows.range(s, "t from", "t to");
            if matches!(s.signal.as_str(), "sine" | "rectified") {
                rows.number("samples", "Samples", count);
            }
        }
        Source::Quiver => {
            rows.text("exprX", "Arrow across, u = (in x and y)", &s.expr_x);
            rows.text("expr", "Arrow up, v = (in x and y)", &s.expr);
            rows.range(s, "x and y from", "x and y to");
            rows.number("samples", "Arrows a side", count);
            rows.toggle("normalise", "Arrows of one length", s.normalise);
        }
        Source::Surface => {
            rows.text("expr", "z = (in x and y)", &s.expr);
            rows.range(s, "x from", "x to");
            rows.text("yFrom", "y from", &s.y_from);
            rows.text("yTo", "y to", &s.y_to);
            rows.number("samples", "Samples a side", count);
        }
        Source::Histogram => {
            rows.lines("points", "Values", s.points.clone());
            rows.number("bins", "Number of bars", f64::from(s.bins.unwrap_or(10)));
        }
    }
    rows.text("legend", "Legend (LaTeX)", &s.legend);
    look_fields(&mut rows, s, model);
    rows.fields
}

fn look_fields(rows: &mut Rows, s: &Series, model: &PlotModel) {
    let fold = t(Key::Look);
    rows.fold = Some(fold);
    if s.source == Source::Function && model.ymode != "log" {
        let limit = |v: &str| super::eval::number(v);
        let clipped = limit(&model.ymin)
            .zip(limit(&model.ymax))
            .is_some_and(|(lo, hi)| lo < hi);
        if s.breaks || !clipped {
            rows.toggle("breaks", "Break at asymptotes", s.breaks);
        }
    }
    if s.source == Source::Points && (s.smooth || points_of(&s.points).len() > 2) {
        rows.toggle("smooth", "Smooth curve through them", s.smooth);
    }
    let data = s.source == Source::Data;
    if data {
        let column = FieldKind::Column {
            file: s.file.clone(),
            optional: true,
        };
        rows.add(
            "yerr",
            "Error bar column",
            column,
            FieldValue::Text(s.yerr.clone()),
        );
    }
    if data || s.source == Source::Points {
        rows.toggle("bars", "Bars", s.bars);
    }
    // arrows, bars and stems are what these draw: with no line they are the same, or gone
    let drawn = s.source == Source::Quiver || s.bars || s.stem;
    let lines: Vec<_> = LINES
        .into_iter()
        .filter(|(id, _)| *id != "none" || !drawn || s.line == "none")
        .collect();
    rows.choice(
        "line",
        "Line",
        &lines,
        if s.line.is_empty() { "solid" } else { &s.line },
    );
    if s.source != Source::Quiver {
        // a series with no line shows its marks whether they are on or not
        if s.line != "none" {
            rows.toggle("marks", "Show markers", s.marks);
        }
        if s.marks || s.line == "none" {
            rows.choice("mark", "Mark shape", &MARKS, &s.mark);
        }
    }
    if (data || s.source == Source::Function) && !s.bars {
        rows.toggle("stem", "Stems", s.stem);
    }
    rows.fields.push(colour_field(&s.colour, fold));
}

fn legends(model: &PlotModel) -> bool {
    let named = |s: &Series| !s.legend.trim().is_empty() || s.source == Source::Fit;
    model.series.iter().any(named)
}

/// The fields of a plot's axes. `si`: "Write units with siunitx", where the drawing has one plot.
pub(super) fn axes_fields(model: &PlotModel, si: Option<bool>) -> Vec<Field> {
    let mut rows = Rows {
        fields: Vec::new(),
        fold: None,
    };
    rows.text("title", "Title", &model.title);
    rows.text("xlabel", "x label", &model.xlabel);
    rows.text("ylabel", "y label", &model.ylabel);
    let surface = model.series.iter().any(|s| s.source == Source::Surface);
    if surface || !model.zlabel.is_empty() {
        rows.text("zlabel", "z label", &model.zlabel);
    }
    rows.text("xmin", "x min", &model.xmin);
    rows.text("xmax", "x max", &model.xmax);
    rows.text("ymin", "y min", &model.ymin);
    rows.text("ymax", "y max", &model.ymax);
    if legends(model) {
        rows.choice("legendPos", "Legend", &LEGEND_PLACES, &model.legend_pos);
    }
    if let Some(si) = si {
        rows.toggle("siUnits", "Write units with siunitx", si);
    }
    rows.fold = Some(t(Key::AxesFold));
    let grid = if model.grid.is_empty() {
        "none"
    } else {
        &model.grid
    };
    // only a log axis has minor ticks for minor lines to stand on
    let log = model.xmode == "log" || model.ymode == "log";
    let grids: Vec<_> = GRIDS
        .into_iter()
        .filter(|(id, _)| *id != "both" || log || grid == "both")
        .collect();
    rows.choice("grid", "Grid", &grids, grid);
    rows.text("width", "Width in cm", &model.width);
    rows.text("height", "Height in cm", &model.height);
    rows.toggle("equal", "Equal axes", model.equal);
    rows.toggle("xReverse", "x increases to the left", model.x_reverse);
    rows.toggle("bw", "Black and white", model.bw);
    let axes = if model.axes == "box" { "" } else { &model.axes };
    rows.choice("axes", "Axes", &AXES, axes);
    let scale = |mode: &str| if mode == "log" { "log" } else { "" };
    rows.choice("xmode", "x scale", &SCALES, scale(&model.xmode));
    rows.choice("ymode", "y scale", &SCALES, scale(&model.ymode));
    rows.text("xticks", "x ticks", &model.xticks);
    rows.text("yticks", "y ticks", &model.yticks);
    rows.text(
        "tickDecimals",
        "Decimals on the ticks",
        &model.tick_decimals,
    );
    rows.toggle("tickPlain", "Plain tick numbers", model.tick_plain);
    rows.toggle("tickComma", "Decimal comma", model.tick_comma);
    rows.fields
}

/// What a group has of its own: its panels have the rest.
pub(super) fn group_fields(model: &PlotModel, si: bool) -> Vec<Field> {
    let mut rows = Rows {
        fields: Vec::new(),
        fold: None,
    };
    let columns = u32::try_from(model.group_width()).unwrap_or(1);
    rows.number("groupColumns", "Panels in a row", f64::from(columns));
    rows.toggle("siUnits", "Write units with siunitx", si);
    rows.fields
}

// ─── setting them ───

/// A number typed or stepped.
pub(super) fn number_of(value: &FieldValue) -> Option<f64> {
    match value {
        FieldValue::Number(n) => Some(*n),
        FieldValue::Text(text) => text.trim().parse().ok(),
        FieldValue::On(_) => None,
    }
    .filter(|n: &f64| n.is_finite())
}

/// Puts a text or a switch in the field that holds it.
fn put(text: Option<&mut String>, on: Option<&mut bool>, value: &FieldValue) -> bool {
    match (text, on, value) {
        (Some(slot), _, FieldValue::Text(v)) => slot.clone_from(v),
        (_, Some(slot), FieldValue::On(v)) => *slot = *v,
        _ => return false,
    }
    true
}

/// Sets one of [`series_fields`], whose choices the caller has checked. The kind is the caller's
/// too: it needs the rest of the plot.
pub(super) fn set_series(s: &mut Series, field: &str, value: &FieldValue) -> bool {
    match (field, value) {
        ("samples", _) => {
            let Some(n) = number_of(value).filter(|n| *n >= 2.) else {
                return false;
            };
            s.samples = n.round().min(f64::from(samples(s).1));
            return true;
        }
        ("bins", _) => {
            let Some(n) = number_of(value).filter(|n| *n >= 1.) else {
                return false;
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let bins = n.round().min(1000.) as u32;
            s.bins = Some(bins);
            return true;
        }
        ("pieces", FieldValue::Text(text)) => {
            s.pieces = pieces_of(text);
            return true;
        }
        ("colour", FieldValue::Text(v)) if !v.is_empty() && !is_colour(v) => return false,
        // another file's columns are its own
        ("file", FieldValue::Text(file)) if *file != s.file => {
            for own in [&mut s.x, &mut s.y, &mut s.yerr, &mut s.sep, &mut s.inline] {
                own.clear();
            }
        }
        _ => {}
    }
    let on = match field {
        "origin" => Some(&mut s.origin),
        "normalise" => Some(&mut s.normalise),
        "breaks" => Some(&mut s.breaks),
        "smooth" => Some(&mut s.smooth),
        "bars" => Some(&mut s.bars),
        "marks" => Some(&mut s.marks),
        "stem" => Some(&mut s.stem),
        _ => None,
    };
    let text = match field {
        "expr" => Some(&mut s.expr),
        "exprX" => Some(&mut s.expr_x),
        "from" => Some(&mut s.from),
        "to" => Some(&mut s.to),
        "yFrom" => Some(&mut s.y_from),
        "yTo" => Some(&mut s.y_to),
        "points" => Some(&mut s.points),
        "of" => Some(&mut s.of),
        "file" => Some(&mut s.file),
        "x" => Some(&mut s.x),
        "y" => Some(&mut s.y),
        "sep" => Some(&mut s.sep),
        "yerr" => Some(&mut s.yerr),
        "signal" => Some(&mut s.signal),
        "amplitude" => Some(&mut s.amplitude),
        "period" => Some(&mut s.period),
        "duty" => Some(&mut s.duty),
        "legend" => Some(&mut s.legend),
        "line" => Some(&mut s.line),
        "mark" => Some(&mut s.mark),
        "colour" => Some(&mut s.colour),
        _ => None,
    };
    put(text, on, value)
}

/// Sets one of [`axes_fields`], whose choices the caller has checked.
pub(super) fn set_axes(model: &mut PlotModel, field: &str, value: &FieldValue) -> bool {
    let on = match field {
        "equal" => Some(&mut model.equal),
        "xReverse" => Some(&mut model.x_reverse),
        "bw" => Some(&mut model.bw),
        "tickPlain" => Some(&mut model.tick_plain),
        "tickComma" => Some(&mut model.tick_comma),
        _ => None,
    };
    let text = match field {
        "title" => Some(&mut model.title),
        "xlabel" => Some(&mut model.xlabel),
        "ylabel" => Some(&mut model.ylabel),
        "zlabel" => Some(&mut model.zlabel),
        "xmin" => Some(&mut model.xmin),
        "xmax" => Some(&mut model.xmax),
        "ymin" => Some(&mut model.ymin),
        "ymax" => Some(&mut model.ymax),
        "legendPos" => Some(&mut model.legend_pos),
        "grid" => Some(&mut model.grid),
        "width" => Some(&mut model.width),
        "height" => Some(&mut model.height),
        "axes" => Some(&mut model.axes),
        "xmode" => Some(&mut model.xmode),
        "ymode" => Some(&mut model.ymode),
        "xticks" => Some(&mut model.xticks),
        "yticks" => Some(&mut model.yticks),
        "tickDecimals" => Some(&mut model.tick_decimals),
        _ => None,
    };
    put(text, on, value)
}

/// `expr` with the variable `from` written `to`, and nothing else (`exp` keeps its x).
fn renamed(expr: &str, from: char, to: char) -> String {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    let mut before = None;
    let mut chars = expr.chars().peekable();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        let own = c == from && !word(before) && !word(chars.peek().copied());
        out.push(if own { to } else { c });
        before = Some(c);
    }
    out
}

/// The series as another kind. What was typed in a field both kinds have stays, with x and t
/// swapped where the other kind counts in the other one; a field still at the old kind's default
/// takes the new one's.
pub(super) fn as_kind(s: &Series, kind: Source, model: &PlotModel) -> Series {
    if s.source == kind {
        return s.clone();
    }
    let old = Series::new("").with_source(s.source);
    let mut start = s.clone();
    if s.points == old.points {
        start.points.clear();
    }
    start.expr_x.clear();
    let mut new = start.with_source(kind);
    let in_t = |k| matches!(k, Source::Parametric | Source::Polar);
    let swapped = |expr: &str| match (in_t(s.source), in_t(kind)) {
        (true, false) => renamed(expr, 't', 'x'),
        (false, true) => renamed(expr, 'x', 't'),
        _ => expr.to_owned(),
    };
    // y stands for nothing outside a field or a surface
    let two = matches!(kind, Source::Quiver | Source::Surface);
    let fits = |expr: &str| two || renamed(expr, 'y', ' ') == expr;
    if s.expr != old.expr && !s.expr.trim().is_empty() && fits(&s.expr) {
        new.expr = swapped(&s.expr);
    }
    if s.expr_x != old.expr_x && !s.expr_x.is_empty() && fits(&s.expr_x) {
        new.expr_x = swapped(&s.expr_x);
    }
    if (&s.from, &s.to) != (&old.from, &old.to) {
        new.from.clone_from(&s.from);
        new.to.clone_from(&s.to);
    }
    // a grid of arrows or patches counts its samples a side
    let grid = |k| matches!(k, Source::Quiver | Source::Surface);
    new.samples = if s.samples.to_bits() != old.samples.to_bits() && grid(s.source) == grid(kind) {
        s.samples
    } else {
        Series::new("").with_source(kind).samples
    };
    if s.marks != old.marks {
        new.marks = s.marks;
    }
    let points = |id: &str| {
        let mut others = model.series.iter().filter(|p| p.id != s.id);
        others.any(|p| p.source == Source::Points && p.id == id)
    };
    if kind == Source::Fit && !points(&s.of) {
        let mut others = model.series.iter().filter(|p| p.id != s.id);
        let first = others.find(|p| p.source == Source::Points);
        new.of = first.map_or_else(String::new, |p| p.id.clone());
    }
    new
}

// ─── the notes ───

/// What to say of a formula in `field` that can't be read: it isn't drawn, and pgfplots refuses it.
fn unread(s: &Series, field: &str) -> Option<String> {
    let typed: Vec<&String> = match field {
        "expr" => vec![&s.expr],
        "exprX" => vec![&s.expr_x],
        _ => s.pieces.iter().map(|p| &p.expr).collect(),
    };
    let mut typed = typed.into_iter().map(|text| text.trim());
    let bad = typed.find(|text| !text.is_empty() && Expression::parse(text).is_none())?;
    Some(tf(Key::FormulaUnread, &[("formula", &bad)]))
}

/// The first formula of the plot that can't be read, for the inspector's foot.
pub(super) fn unread_formula(model: &PlotModel) -> Option<String> {
    let of = |s: &Series| match s.source {
        Source::Function | Source::Polar | Source::Surface => unread(s, "expr"),
        Source::Parametric | Source::Quiver => unread(s, "exprX").or_else(|| unread(s, "expr")),
        Source::Piecewise => unread(s, "pieces"),
        _ => None,
    };
    let mut all = model
        .series
        .iter()
        .chain(model.panels.iter().flat_map(|p| &p.series));
    all.find_map(of)
}

pub(super) fn series_hint(s: &Series, model: &PlotModel, field: &str) -> FieldHint {
    let note = match (field, s.source) {
        ("points", Source::Points) => {
            let typed = s.points.split(['\n', ';']);
            let typed = typed.filter(|line| !line.trim().is_empty()).count();
            let left = typed.saturating_sub(points_of(&s.points).len());
            let mut note = t(Key::PointsHint).to_owned();
            if left > 0 {
                note.push(' ');
                note.push_str(&tf(Key::LinesLeftOut, &[("n", &left)]));
            }
            note
        }
        ("points", _) => t(Key::ValuesHint).into(),
        ("expr" | "exprX" | "pieces", _) if unread(s, field).is_some() => {
            unread(s, field).unwrap_or_default()
        }
        ("pieces", _) => t(Key::PiecesHint).into(),
        ("of", _) if !has_points(model) => t(Key::PointsFirst).into(),
        ("of", _) => fit_equation(s, model, 4, false).map_or_else(
            || t(Key::FitNeedsPoints).into(),
            |eq| tf(Key::FitEquation, &[("equation", &eq)]),
        ),
        ("normalise", _) => t(Key::OneLengthHint).into(),
        ("breaks", _) => t(Key::BreaksHint).into(),
        ("smooth", _) => t(Key::SmoothHint).into(),
        _ => String::new(),
    };
    let placeholder = match (field, s.source) {
        ("from" | "to", Source::Fit) => t(Key::PointsRange),
        ("yFrom" | "yTo", _) => t(Key::AsX),
        _ => "",
    };
    FieldHint { note, placeholder }
}

/// Whether a series starts where a log axis has no place, which pgfplots refuses.
fn starts_off_log(model: &PlotModel) -> bool {
    model.series.iter().any(|s| {
        let ends: Vec<&String> = match s.source {
            Source::Points | Source::Data | Source::Histogram => Vec::new(),
            Source::Signal if !matches!(s.signal.as_str(), "sine" | "rectified") => Vec::new(),
            Source::Piecewise => s.pieces.iter().flat_map(|p| [&p.from, &p.to]).collect(),
            _ => vec![&s.from, &s.to],
        };
        let off = |end: &String| Expression::constant(end).is_some_and(|v| v <= 0.);
        ends.into_iter().any(off)
    })
}

pub(super) fn axes_hint(model: &PlotModel, field: &str) -> FieldHint {
    let note = match field {
        "xmode" if model.xmode == "log" && starts_off_log(model) => t(Key::LogStartHint),
        "equal" => t(Key::EqualHint),
        "bw" => t(Key::BwHint),
        "yticks" => t(Key::TicksHint),
        "tickPlain" => t(Key::PlainHint),
        "siUnits" => t(Key::SiUnitsHint),
        _ => "",
    };
    let auto = matches!(
        field,
        "xmin" | "xmax" | "ymin" | "ymax" | "width" | "height" | "xticks" | "yticks"
    ) || field == "tickDecimals";
    FieldHint {
        note: note.into(),
        placeholder: if auto { t(Key::Auto) } else { "" },
    }
}
