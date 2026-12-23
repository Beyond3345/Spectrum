//! Plots & Data Studio (`StudioId::Plots`, Blueprint 9D — DC42, DC43, N16).

use super::canvas::{Bounds, compute_bounds, grid as plot_grid, panel_rects, scene as plot_scene};
use super::code::{fallback, to_pgfplots};
use super::files::Files;
use super::form::{self, AXIS, SOURCES};
use super::model::{Annotation, AnnotationKind, MAX_SERIES, PlotModel, Series, Source};
use super::parse::{pgfplots as parse_pgfplots, typst as parse_typst};
use super::series::exact;
use super::typst::to_typst;
use crate::format::{DiagramCode, DiagramLanguage, Drawing, js_number};
use crate::i18n::{t, tf};
use crate::scene::{Gesture, GridSpec, Pt, Rect, Scene};
use crate::studio::{
    CodeContext, Command, ComposerDefaults, Field, FieldHint, FieldKind, FieldValue, Inspector,
    PaletteGroup, ParseError, Parsed, RawBlock, Studio, StudioError, StudioId, Tool, ToolKind,
};
use crate::studios::kit::is_colour;
use serde_json::{Map, Value};
use spectrum_ui::i18n::diagram::plots::Key;

/// `en`'s words in the UI's locale (`diagram::plots`).
pub(super) fn words(en: &str) -> &str {
    crate::i18n::words::<Key>(en)
}

#[derive(Default)]
pub struct Plots {
    files: Files,
}

fn is_plots(drawing: &Drawing) -> bool {
    drawing.mode() == "pgfplots"
}

fn read(drawing: &Drawing) -> Option<PlotModel> {
    is_plots(drawing)
        .then(|| serde_json::from_value(drawing.model().clone()).ok())
        .flatten()
}

fn save(drawing: &mut Drawing, model: &PlotModel) {
    if let Ok(value) = serde_json::to_value(model) {
        drawing.set_model(value);
    }
}

/// The panel a click is in, or the nearest, and its frame.
fn panel_at(model: &PlotModel, pt: Pt) -> (Option<usize>, Rect) {
    let away = |rect: &Rect| {
        let dx = (rect.x - pt.x).max(pt.x - rect.x - rect.w).max(0.);
        let dy = (rect.y - pt.y).max(pt.y - rect.y - rect.h).max(0.);
        dx.hypot(dy)
    };
    let rects = panel_rects(model).into_iter().enumerate();
    let (ix, rect) = rects
        .min_by(|(_, a), (_, b)| away(a).total_cmp(&away(b)))
        .unwrap_or_default();
    ((!model.panels.is_empty()).then_some(ix), rect)
}

/// The far end of a secant or area from `at`, before it is set.
fn beyond(at: &str, reach: f64) -> String {
    exact(fallback(at, 0.) + reach)
}

pub(super) fn choice(options: &[(&str, &str)]) -> FieldKind {
    FieldKind::Choice(
        options
            .iter()
            .map(|(v, l)| ((*v).to_owned(), words(l).to_owned()))
            .collect(),
    )
}

const KINDS: [(&str, &str); 6] = [
    ("point", "Point with drop lines"),
    ("tangent", "Tangent"),
    ("secant", "Secant"),
    ("line", "Reference line"),
    ("area", "Shaded area"),
    ("label", "Label on the curve"),
];

const PLACES: [(&str, &str); 5] = [
    ("above right", "Above right"),
    ("above", "Above"),
    ("below", "Below"),
    ("left", "Left"),
    ("right", "Right"),
];

pub(super) fn series_label(index: usize, series: &Series) -> String {
    if series.source == Source::Function {
        let expr = if series.expr.trim().is_empty() {
            "x"
        } else {
            series.expr.trim()
        };
        tf(Key::SeriesFunction, &[("n", &(index + 1)), ("expr", &expr)])
    } else {
        let kind = SOURCES.iter().find(|(source, ..)| *source == series.source);
        let kind = words(kind.map_or("", |(_, _, label)| label));
        tf(Key::SeriesKind, &[("n", &(index + 1)), ("kind", &kind)])
    }
}

/// A shading goes on a series that draws one line; the other annotations on a function.
fn holds(s: &Series, functions_only: bool) -> bool {
    match s.source {
        Source::Function => true,
        Source::Piecewise | Source::Quiver | Source::Surface => false,
        _ => !functions_only,
    }
}

fn curve_choice(model: &PlotModel, functions_only: bool) -> FieldKind {
    FieldKind::Choice(
        model
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| holds(s, functions_only))
            .map(|(index, s)| (s.id.clone(), series_label(index, s)))
            .collect(),
    )
}

fn first_curve(model: &PlotModel, functions_only: bool) -> String {
    model
        .series
        .iter()
        .find(|s| holds(s, functions_only))
        .map_or_else(String::new, |s| s.id.clone())
}

fn annotation_field(id: &str, label: &str, kind: FieldKind, value: &str) -> Field {
    Field {
        id: id.into(),
        label: words(label).into(),
        kind,
        value: FieldValue::Text(value.to_owned()),
        fold: None,
    }
}

struct CurveIndex {
    ids: Vec<String>,
    functions: Vec<String>,
    any: String,
    function: String,
    reach: f64,
}

impl CurveIndex {
    fn of(model: &PlotModel, bounds: Bounds) -> Self {
        Self {
            reach: bounds.reach(),
            ids: model
                .series
                .iter()
                .filter(|s| holds(s, false))
                .map(|s| s.id.clone())
                .collect(),
            functions: model
                .series
                .iter()
                .filter(|s| s.source == Source::Function)
                .map(|s| s.id.clone())
                .collect(),
            any: first_curve(model, false),
            function: first_curve(model, true),
        }
    }
}

/// An inspector edit on an annotation. A kind that needs a formula on the curve picks the first
/// function when its series cannot give one; a new area takes the unit range after its start.
fn edit_annotation(
    ann: &mut Annotation,
    field: &str,
    value: &FieldValue,
    curves: &CurveIndex,
) -> bool {
    let FieldValue::Text(v) = value else {
        return false;
    };
    match field {
        "kind" => {
            let Some(kind) = AnnotationKind::from_key(v) else {
                return false;
            };
            ann.kind = kind;
            if matches!(kind, AnnotationKind::Area | AnnotationKind::Secant) && ann.to.is_empty() {
                ann.to = beyond(&ann.at, curves.reach);
            }
            if kind == AnnotationKind::Area {
                if !curves.ids.contains(&ann.series) {
                    ann.series.clone_from(&curves.any);
                }
            } else if matches!(
                kind,
                AnnotationKind::Point
                    | AnnotationKind::Tangent
                    | AnnotationKind::Secant
                    | AnnotationKind::Label
            ) && !curves.functions.contains(&ann.series)
            {
                ann.series.clone_from(&curves.function);
            }
            true
        }
        "series" if curves.ids.contains(v) => {
            ann.series.clone_from(v);
            true
        }
        "series2" if v.is_empty() || curves.ids.contains(v) => {
            ann.series2.clone_from(v);
            true
        }
        "axis" if matches!(v.as_str(), "x" | "y") => {
            ann.axis.clone_from(v);
            true
        }
        "at" => {
            ann.at.clone_from(v);
            true
        }
        "to" => {
            ann.to.clone_from(v);
            true
        }
        "text" => {
            ann.text.clone_from(v);
            true
        }
        "place"
            if matches!(
                v.as_str(),
                "above" | "below" | "left" | "right" | "above right" | "above left"
            ) =>
        {
            ann.place.clone_from(v);
            true
        }
        "colour" if v.is_empty() || is_colour(v) => {
            ann.colour.clone_from(v);
            true
        }
        _ => false,
    }
}

fn annotation_fields(model: &PlotModel, ann: &Annotation) -> Vec<Field> {
    let mut fields = vec![annotation_field(
        "kind",
        "Kind",
        choice(&KINDS),
        ann.kind.key(),
    )];
    if ann.kind != AnnotationKind::Line {
        fields.push(annotation_field(
            "series",
            "On",
            curve_choice(model, ann.kind != AnnotationKind::Area),
            &ann.series,
        ));
    }
    if ann.kind == AnnotationKind::Area {
        let mut options = vec![(String::new(), t(Key::XAxisZero).to_owned())];
        if let FieldKind::Choice(curves) = curve_choice(model, false) {
            options.extend(curves);
        }
        fields.push(annotation_field(
            "series2",
            "Down to",
            FieldKind::Choice(options),
            &ann.series2,
        ));
    }
    if ann.kind == AnnotationKind::Line {
        fields.push(annotation_field(
            "axis",
            "Line",
            choice(&[("x", "Up and down, at x ="), ("y", "Across, at y =")]),
            if ann.axis == "y" { "y" } else { "x" },
        ));
    }
    let ranged = matches!(ann.kind, AnnotationKind::Secant | AnnotationKind::Area);
    let at = if ranged {
        "x from"
    } else if ann.kind == AnnotationKind::Line && ann.axis == "y" {
        "y ="
    } else {
        "x ="
    };
    fields.push(annotation_field("at", at, FieldKind::Text, &ann.at));
    if ranged {
        fields.push(annotation_field("to", "x to", FieldKind::Text, &ann.to));
    }
    if matches!(
        ann.kind,
        AnnotationKind::Point | AnnotationKind::Label | AnnotationKind::Line
    ) {
        fields.push(annotation_field(
            "text",
            "Label (LaTeX)",
            FieldKind::Text,
            &ann.text,
        ));
    }
    if matches!(ann.kind, AnnotationKind::Point | AnnotationKind::Label) {
        let place = if ann.place.is_empty() {
            if ann.kind == AnnotationKind::Point {
                "above right"
            } else {
                "above"
            }
        } else {
            ann.place.as_str()
        };
        let mut field = annotation_field("place", "Label goes", choice(&PLACES), place);
        field.fold = Some(annotation_fold(ann));
        fields.push(field);
    }
    fields.push(form::colour_field(&ann.colour, annotation_fold(ann)));
    fields
}

fn annotation_fold(ann: &Annotation) -> &'static str {
    if matches!(ann.kind, AnnotationKind::Point | AnnotationKind::Label) {
        t(Key::LabelFold)
    } else {
        t(Key::Colour)
    }
}

fn annotation_hint(model: &PlotModel, ann: &Annotation, field: &str) -> FieldHint {
    let functions = model.series.iter().any(|s| s.source == Source::Function);
    let note = match field {
        "kind" if !functions => t(Key::NoFunctionHint),
        "to" if ann.kind == AnnotationKind::Area => t(Key::AreaHint),
        _ => "",
    };
    FieldHint {
        note: note.into(),
        placeholder: "",
    }
}

/// What an id in one plot is.
enum Part<'a> {
    Axes,
    Series(&'a Series),
    Annotation(&'a Annotation),
}

fn part<'a>(plot: &'a PlotModel, id: &str) -> Option<Part<'a>> {
    if id == AXIS {
        return Some(Part::Axes);
    }
    let series = plot.series.iter().find(|s| s.id == id).map(Part::Series);
    let annotation = || plot.annotations.iter().find(|a| a.id == id);
    series.or_else(|| annotation().map(Part::Annotation))
}

fn si_units(drawing: &Drawing) -> bool {
    drawing.style().get("siUnits") == Some(&Value::Bool(true))
}

fn set_si_units(drawing: &mut Drawing, value: &FieldValue) -> bool {
    let FieldValue::On(on) = value else {
        return false;
    };
    let mut style = drawing.style().clone();
    style.insert("siUnits".into(), Value::Bool(*on));
    drawing.set_style(style);
    true
}

/// Whether the field is one of these and, where it is a choice, the value one of its options.
fn offered(fields: &[Field], field: &str, value: &FieldValue) -> bool {
    fields
        .iter()
        .find(|f| f.id == field)
        .is_some_and(|f| match &f.kind {
            FieldKind::Choice(options) => options.iter().any(|(v, _)| *v == value.text()),
            _ => true,
        })
}

impl Studio for Plots {
    fn keeps_differences(&self) -> bool {
        true
    }

    fn id(&self) -> StudioId {
        StudioId::Plots
    }

    fn tabs(&self) -> Vec<&'static str> {
        vec![
            t(Key::TabCurve),
            t(Key::TabBode),
            t(Key::TabGroup),
            t(Key::TabSurface),
        ]
    }

    fn tab_of(&self, drawing: &Drawing) -> usize {
        let Some(model) = read(drawing) else {
            return 0;
        };
        if !model.panels.is_empty() {
            2
        } else if model.series.iter().any(|s| s.source == Source::Surface) {
            3
        } else {
            usize::from(model.xmode == "log" || model.ymode == "log")
        }
    }

    fn output(&self, drawing: &Drawing) -> &'static str {
        if drawing.language() == DiagramLanguage::Typst {
            "Lilaq"
        } else {
            "pgfplots"
        }
    }

    fn draws(&self, drawing: &Drawing) -> bool {
        is_plots(drawing)
            && matches!(
                drawing.language(),
                DiagramLanguage::Tikz | DiagramLanguage::Typst
            )
    }

    fn empty_model(&self, mode: &str) -> Option<Value> {
        (mode == "pgfplots")
            .then(|| serde_json::to_value(PlotModel::default()).ok())
            .flatten()
    }

    fn new_style(&self, defaults: &ComposerDefaults, mode: &str, _: &Value) -> Map<String, Value> {
        if mode != "pgfplots" {
            return Map::new();
        }
        let mut style = Map::new();
        style.insert("siUnits".into(), Value::Bool(defaults.si_units));
        style
    }

    fn version(&self, drawing: &Drawing) -> u8 {
        let Some(model) = read(drawing) else {
            return 1;
        };
        if model.needs_version_5() {
            5
        } else if model.is_newer() {
            3
        } else {
            1
        }
    }

    fn to_code(
        &self,
        drawing: &Drawing,
        raw: &[RawBlock],
        _: &CodeContext,
    ) -> Result<DiagramCode, StudioError> {
        let model: PlotModel = serde_json::from_value(drawing.model().clone())
            .map_err(|err| StudioError::Model(err.to_string()))?;
        if drawing.language() == DiagramLanguage::Typst {
            to_typst(&model, raw).map_err(|err| StudioError::Unsupported(err.to_string()))
        } else {
            Ok(to_pgfplots(&model, si_units(drawing), raw))
        }
    }

    fn parse(
        &self,
        picture: &str,
        language: DiagramLanguage,
        current: Option<&Drawing>,
    ) -> Result<Parsed, ParseError> {
        let cur = current.and_then(read);
        let parsed = match language {
            DiagramLanguage::Typst => parse_typst(picture, cur.as_ref())?,
            DiagramLanguage::Tikz => parse_pgfplots(picture, cur.as_ref())?,
            DiagramLanguage::Mermaid => {
                return Err(ParseError::new(words(
                    "Plots are written as pgfplots or Typst.",
                )));
            }
        };
        let model =
            serde_json::to_value(&parsed.model).map_err(|err| ParseError::new(err.to_string()))?;
        Ok(Parsed {
            model,
            style: None,
            raw: parsed.raw,
        })
    }

    fn grid(&self, _: &Drawing) -> GridSpec {
        plot_grid()
    }

    fn scene(&self, drawing: &Drawing) -> Scene {
        read(drawing).map_or_else(Scene::default, |m| {
            plot_scene(&self.files.drawn(&m), &self.files)
        })
    }

    fn data_files(&self, drawing: &Drawing) -> Vec<String> {
        read(drawing).map_or_else(Vec::new, |model| Files::wanted(&model))
    }

    fn data_file_read(&self, file: &str, text: Result<String, String>) {
        self.files.read(file, text);
    }

    fn status(&self, drawing: &Drawing) -> Option<String> {
        form::unread_formula(&read(drawing)?)
    }

    fn tools(&self, _: usize) -> Vec<Tool> {
        vec![
            Tool {
                id: "select".into(),
                label: t(Key::Select).into(),
                key: None,
                kind: ToolKind::Select,
            },
            Tool {
                id: "line".into(),
                label: t(Key::Guide).into(),
                key: None,
                kind: ToolKind::Place,
            },
            Tool {
                id: "tangent".into(),
                label: t(Key::Tangent).into(),
                key: None,
                kind: ToolKind::Place,
            },
            Tool {
                id: "secant".into(),
                label: t(Key::Secant).into(),
                key: None,
                kind: ToolKind::Draw,
            },
            Tool {
                id: "area".into(),
                label: t(Key::Area).into(),
                key: None,
                kind: ToolKind::Draw,
            },
            Tool {
                id: "label".into(),
                label: t(Key::Callout).into(),
                key: None,
                kind: ToolKind::Place,
            },
        ]
    }

    fn palette(&self, _: &Drawing, _: usize) -> Vec<PaletteGroup> {
        Vec::new()
    }

    fn tool_kind(&self, tool: &str) -> Option<ToolKind> {
        Some(match tool {
            "select" => ToolKind::Select,
            "line" | "tangent" | "secant" | "label" | "point" => ToolKind::Place,
            "area" => ToolKind::Draw,
            _ => return None,
        })
    }

    fn items(&self, drawing: &Drawing) -> Vec<(String, String)> {
        let Some(model) = read(drawing) else {
            return Vec::new();
        };
        let mut items = Vec::new();
        let mut plot = |ix: Option<usize>, plot: &PlotModel| {
            let named = |name: String| match ix {
                Some(p) => tf(Key::InPanel, &[("n", &(p + 1)), ("name", &name)]),
                None => name,
            };
            items.push((form::id_in(ix, AXIS), named(t(Key::Axes).into())));
            for (at, s) in plot.series.iter().enumerate() {
                items.push((form::id_in(ix, &s.id), named(series_label(at, s))));
            }
            for a in &plot.annotations {
                let kind = KINDS.iter().find(|(k, _)| *k == a.kind.key());
                let kind = words(kind.map_or("", |(_, l)| l));
                let name = tf(Key::AnnotationAt, &[("kind", &kind), ("at", &a.at)]);
                items.push((form::id_in(ix, &a.id), named(name)));
            }
        };
        if model.panels.is_empty() {
            plot(None, &model);
            return items;
        }
        for (ix, panel) in model.panels.iter().enumerate() {
            plot(Some(ix), panel);
        }
        items.insert(0, (String::new(), t(Key::AllPanels).into()));
        items
    }

    fn commands(&self, drawing: &Drawing, selection: &[String]) -> Vec<Command> {
        let Some(model) = read(drawing) else {
            return Vec::new();
        };
        let plot = form::panel(&model, form::target(&model, selection));
        let command = |id: &str, label: Key| Command {
            id: id.into(),
            label: t(label).into(),
            key: None,
        };
        let mut commands = Vec::new();
        if plot.series.len() < MAX_SERIES {
            commands.push(command("add-series", Key::AddSeries));
        }
        commands.push(command("add-annotation", Key::AddAnnotation));
        commands
    }

    fn run(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        command: &str,
    ) -> Option<Vec<String>> {
        let mut model = read(drawing)?;
        let ix = form::target(&model, selection);
        let bounds = compute_bounds(form::panel(&self.files.drawn(&model), ix));
        let plot = form::panel_mut(&mut model, ix);
        let id = match command {
            "add-series" if plot.series.len() < MAX_SERIES => {
                let id = form::next_id("s", plot.series.iter().map(|s| &s.id));
                plot.series.push(Series::new(id.clone()));
                id
            }
            "add-annotation" => {
                let id = form::next_id("a", plot.annotations.iter().map(|a| &a.id));
                let on = first_curve(plot, true);
                let at = bounds.one_or_near(false);
                plot.annotations.push(Annotation {
                    id: id.clone(),
                    kind: if on.is_empty() {
                        AnnotationKind::Line
                    } else {
                        AnnotationKind::Point
                    },
                    series: on,
                    to: beyond(&at, bounds.reach()),
                    at,
                    ..Annotation::default()
                });
                id
            }
            _ => return None,
        };
        save(drawing, &model);
        Some(vec![form::id_in(ix, &id)])
    }

    fn gesture(&self, drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
        let mut model = read(drawing)?;
        let (tool, first, last) = match gesture {
            Gesture::Place { tool, at } => (tool, *at, None),
            Gesture::Draw { tool, points } if points.len() >= 2 => {
                (tool, points[0], points.last().copied())
            }
            _ => return None,
        };
        let kind = AnnotationKind::from_key(tool)?;
        let ranged = matches!(kind, AnnotationKind::Area | AnnotationKind::Secant);
        if last.is_some() && !ranged {
            return None;
        }
        let (ix, rect) = panel_at(&model, first);
        let bounds = compute_bounds(form::panel(&self.files.drawn(&model), ix));
        let plot = form::panel_mut(&mut model, ix);
        // the x a click in the plot's frame means
        let x_at = |pt| js_number(bounds.x_at(rect, pt));
        let at = x_at(first);
        let to = match last {
            Some(last) => x_at(last),
            None if ranged => beyond(&at, bounds.reach()),
            None => String::new(),
        };
        let id = form::next_id("a", plot.annotations.iter().map(|a| &a.id));
        let functions_only = !matches!(kind, AnnotationKind::Area | AnnotationKind::Line);
        plot.annotations.push(Annotation {
            id: id.clone(),
            kind,
            series: first_curve(plot, functions_only),
            at,
            to,
            text: if kind == AnnotationKind::Label {
                "Note".into()
            } else {
                String::new()
            },
            ..Annotation::default()
        });
        save(drawing, &model);
        Some(vec![form::id_in(ix, &id)])
    }

    fn inspector(&self, drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
        let model = read(drawing)?;
        let [id] = selection else {
            return None;
        };
        let (ix, id) = form::place(&model, id)?;
        let plot = form::panel(&model, ix);
        let (title, fields) = match part(plot, id)? {
            Part::Axes => {
                let si = ix.is_none().then(|| si_units(drawing));
                (Key::Axes, form::axes_fields(plot, si))
            }
            Part::Series(s) => (Key::Series, form::series_fields(s, plot)),
            Part::Annotation(a) => (Key::Annotation, annotation_fields(plot, a)),
        };
        Some(Inspector {
            title: t(title).into(),
            fields,
        })
    }

    fn hint(&self, drawing: &Drawing, selection: &[String], field: &str) -> FieldHint {
        let Some(model) = read(drawing) else {
            return FieldHint::default();
        };
        let [id] = selection else {
            return form::axes_hint(&model, field);
        };
        let Some((ix, id)) = form::place(&model, id) else {
            return FieldHint::default();
        };
        let plot = form::panel(&model, ix);
        match part(plot, id) {
            Some(Part::Series(s)) => form::series_hint(s, plot, field),
            Some(Part::Annotation(a)) => annotation_hint(plot, a, field),
            _ => form::axes_hint(plot, field),
        }
    }

    fn opens_fold(&self, drawing: &Drawing, selection: &[String]) -> Option<bool> {
        let model = read(drawing)?;
        let [id] = selection else {
            return Some(model.options_expanded());
        };
        let (ix, id) = form::place(&model, id)?;
        let plot = form::panel(&model, ix);
        Some(match part(plot, id)? {
            Part::Axes => plot.options_expanded(),
            Part::Series(s) => s.options_expanded(),
            Part::Annotation(a) => !(a.colour.is_empty() && a.place.is_empty()),
        })
    }

    fn set_field(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        field: &str,
        value: &FieldValue,
    ) -> bool {
        let (Some(inspector), Some(mut model)) =
            (self.inspector(drawing, selection), read(drawing))
        else {
            return false;
        };
        if !offered(&inspector.fields, field, value) {
            return false;
        }
        if field == "siUnits" {
            return set_si_units(drawing, value);
        }
        let Some((ix, id)) = selection.first().and_then(|id| form::place(&model, id)) else {
            return false;
        };
        let bounds = compute_bounds(form::panel(&self.files.drawn(&model), ix));
        let plot = form::panel_mut(&mut model, ix);
        let changed = if id == AXIS {
            form::set_axes(plot, field, value)
        } else if let Some(at) = plot.series.iter().position(|s| s.id == id) {
            if field == "kind" {
                let kind = value.text();
                let kind = SOURCES.iter().find(|(_, key, _)| *key == kind);
                if let Some((kind, ..)) = kind {
                    plot.series[at] = form::as_kind(&plot.series[at], *kind, plot);
                }
                kind.is_some()
            } else {
                form::set_series(&mut plot.series[at], field, value)
            }
        } else {
            let curves = CurveIndex::of(plot, bounds);
            let ann = plot.annotations.iter_mut().find(|a| a.id == id);
            ann.is_some_and(|ann| edit_annotation(ann, field, value, &curves))
        };
        if changed {
            save(drawing, &model);
        }
        changed
    }

    fn style_fields(&self, drawing: &Drawing) -> Vec<Field> {
        let Some(model) = read(drawing) else {
            return Vec::new();
        };
        let si = si_units(drawing);
        if model.panels.is_empty() {
            form::axes_fields(&model, Some(si))
        } else {
            form::group_fields(&model, si)
        }
    }

    fn set_style(&self, drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
        if !offered(&self.style_fields(drawing), field, value) {
            return false;
        }
        if field == "siUnits" {
            return set_si_units(drawing, value);
        }
        let Some(mut model) = read(drawing) else {
            return false;
        };
        let changed = if field == "groupColumns" {
            let columns = form::number_of(value).filter(|n| *n >= 1.);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let columns = columns.map(|n| (n.round() as usize).min(model.panels.len()));
            model.group_columns = columns.or(model.group_columns);
            columns.is_some()
        } else {
            form::set_axes(&mut model, field, value)
        };
        if changed {
            save(drawing, &model);
        }
        changed
    }

    fn copy(&self, _: &Drawing, _: &[String]) -> Option<Value> {
        None
    }

    fn paste(&self, _: &mut Drawing, _: &Value) -> Vec<String> {
        Vec::new()
    }

    fn remove(&self, drawing: &mut Drawing, ids: &[String]) -> bool {
        let Some(mut model) = read(drawing) else {
            return false;
        };
        let mut changed = false;
        for id in ids {
            let Some((ix, id)) = form::place(&model, id) else {
                continue;
            };
            let plot = form::panel_mut(&mut model, ix);
            let before = plot.series.len() + plot.annotations.len();
            plot.series.retain(|s| s.id != id);
            // what hung on a series goes with it; a reference line hangs on none
            plot.annotations.retain(|a| {
                let on = |series: &str| a.kind != AnnotationKind::Line && series == id;
                a.id != id && !on(&a.series) && !on(&a.series2)
            });
            for fit in plot.series.iter_mut().filter(|s| s.of == id) {
                fit.of.clear();
            }
            changed |= plot.series.len() + plot.annotations.len() != before;
        }
        if !changed {
            return false;
        }
        save(drawing, &model);
        true
    }
}
