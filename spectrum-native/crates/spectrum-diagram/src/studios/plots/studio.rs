//! Plots & Data Studio (`StudioId::Plots`, Blueprint 9D — DC42, DC43, N16).

use super::canvas::{PANEL_H, PANEL_W, compute_bounds, grid as plot_grid, scene as plot_scene};
use super::code::{fallback, to_pgfplots};
use super::eval::number;
use super::model::{Annotation, AnnotationKind, PlotModel, Series, Source};
use super::parse::{pgfplots as parse_pgfplots, typst as parse_typst};
use super::series::exact;
use super::typst::to_typst;
use crate::format::{DiagramCode, DiagramLanguage, Drawing, js_number};
use crate::i18n::{t, tf};
use crate::scene::{Gesture, GridSpec, Pt, Rect, Scene};
use crate::studio::{
    CodeContext, Command, ComposerDefaults, Field, FieldKind, FieldValue, Inspector, PaletteGroup,
    ParseError, Parsed, RawBlock, Studio, StudioError, StudioId, Tool, ToolKind,
};
use crate::studios::kit::is_colour;
use serde_json::{Map, Value};
use spectrum_ui::i18n::diagram::plots::Key;

/// `en`'s words in the UI's locale (`diagram::plots`).
fn words(en: &str) -> &str {
    crate::i18n::words::<Key>(en)
}

pub struct Plots;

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

fn next_annotation_id(model: &PlotModel) -> String {
    let mut n = 1_u64;
    loop {
        let id = format!("a{n}");
        if !model.annotations.iter().any(|a| a.id == id) {
            return id;
        }
        n += 1;
    }
}

fn domain_x(model: &PlotModel, pt: Pt) -> String {
    let rect = Rect::new(-PANEL_W / 2., -PANEL_H / 2., PANEL_W, PANEL_H);
    js_number(compute_bounds(model).x_at(rect, pt))
}

/// The far end of a secant or area from `at`, before it is set.
fn beyond(at: &str, reach: f64) -> String {
    exact(fallback(at, 0.) + reach)
}

fn choice(options: &[(&str, &str)]) -> FieldKind {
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

fn series_label(index: usize, series: &Series) -> String {
    if series.source == Source::Function {
        let expr = if series.expr.trim().is_empty() {
            "x"
        } else {
            series.expr.trim()
        };
        tf(Key::SeriesFunction, &[("n", &(index + 1)), ("expr", &expr)])
    } else {
        tf(Key::SeriesN, &[("n", &(index + 1))])
    }
}

fn curve_choice(model: &PlotModel, functions_only: bool) -> FieldKind {
    FieldKind::Choice(
        model
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| !functions_only || s.source == Source::Function)
            .map(|(index, s)| (s.id.clone(), series_label(index, s)))
            .collect(),
    )
}

fn first_curve(model: &PlotModel, functions_only: bool) -> String {
    model
        .series
        .iter()
        .find(|s| !functions_only || s.source == Source::Function)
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
    fn of(model: &PlotModel) -> Self {
        Self {
            reach: compute_bounds(model).reach(),
            ids: model.series.iter().map(|s| s.id.clone()).collect(),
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
    let at = if ann.kind == AnnotationKind::Line && ann.axis == "y" {
        "y ="
    } else {
        "x ="
    };
    fields.push(annotation_field("at", at, FieldKind::Text, &ann.at));
    if matches!(ann.kind, AnnotationKind::Secant | AnnotationKind::Area) {
        fields.push(annotation_field("to", "To", FieldKind::Text, &ann.to));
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
        fields.push(annotation_field(
            "place",
            "Label goes",
            choice(&PLACES),
            place,
        ));
    }
    fields.push(annotation_field(
        "colour",
        "Colour",
        FieldKind::Text,
        &ann.colour,
    ));
    fields
}

/// A series' fields: those its kind is drawn from. The code has the rest (a list of points, a
/// table's columns, each piece's own formula).
fn series_fields(series: &Series) -> Vec<Field> {
    use Source::{Fit, Function, Parametric, Polar, Quiver, Signal, Surface};
    let formula = matches!(
        series.source,
        Function | Parametric | Polar | Quiver | Surface
    );
    let range = formula || matches!(series.source, Fit | Signal);
    let mut fields = vec![
        Field {
            id: "expr".into(),
            label: t(Key::Expression).into(),
            kind: FieldKind::Text,
            value: FieldValue::Text(series.expr.clone()),
            fold: None,
        },
        Field {
            id: "from".into(),
            label: t(Key::From).into(),
            kind: FieldKind::Text,
            value: FieldValue::Text(series.from.clone()),
            fold: None,
        },
        Field {
            id: "to".into(),
            label: t(Key::To).into(),
            kind: FieldKind::Text,
            value: FieldValue::Text(series.to.clone()),
            fold: None,
        },
        Field {
            id: "legend".into(),
            label: t(Key::Legend).into(),
            kind: FieldKind::Text,
            value: FieldValue::Text(series.legend.clone()),
            fold: None,
        },
        Field {
            id: "line".into(),
            label: t(Key::Line).into(),
            kind: choice(&[
                ("solid", "Solid"),
                ("dashed", "Dashed"),
                ("dotted", "Dotted"),
                ("dashdotted", "Dash-dot"),
                ("none", "None"),
            ]),
            value: FieldValue::Text(series.line.clone()),
            fold: Some(t(Key::Look)),
        },
        Field {
            id: "marks".into(),
            label: t(Key::ShowMarkers).into(),
            kind: FieldKind::Toggle,
            value: FieldValue::On(series.marks),
            fold: Some(t(Key::Look)),
        },
    ];
    fields.retain(|field| match field.id.as_str() {
        "expr" => formula,
        "from" | "to" => range,
        "marks" => series.source != Quiver,
        _ => true,
    });
    fields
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
            let si = drawing.style().get("siUnits") == Some(&Value::Bool(true));
            Ok(to_pgfplots(&model, si, raw))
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
        read(drawing).map_or_else(Scene::default, |m| plot_scene(&m))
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

    fn commands(&self, _: &Drawing, _: &[String]) -> Vec<Command> {
        Vec::new()
    }

    fn run(&self, _: &mut Drawing, _: &[String], _: &str) -> Option<Vec<String>> {
        None
    }

    fn gesture(&self, drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
        let mut model = read(drawing)?;
        let ann = match gesture {
            Gesture::Place { tool, at } => {
                let kind = match tool.as_str() {
                    "line" => AnnotationKind::Line,
                    "tangent" => AnnotationKind::Tangent,
                    "secant" => AnnotationKind::Secant,
                    "point" => AnnotationKind::Point,
                    "label" => AnnotationKind::Label,
                    "area" => AnnotationKind::Area,
                    _ => return None,
                };
                let x = domain_x(&model, *at);
                let to = if matches!(kind, AnnotationKind::Area | AnnotationKind::Secant) {
                    beyond(&x, compute_bounds(&model).reach())
                } else {
                    String::new()
                };
                Annotation {
                    id: next_annotation_id(&model),
                    kind,
                    series: first_curve(
                        &model,
                        !matches!(kind, AnnotationKind::Area | AnnotationKind::Line),
                    ),
                    at: x,
                    to,
                    text: if kind == AnnotationKind::Label {
                        "Note".into()
                    } else {
                        String::new()
                    },
                    ..Annotation::default()
                }
            }
            Gesture::Draw { tool, points } if points.len() >= 2 => {
                let kind = match tool.as_str() {
                    "area" => AnnotationKind::Area,
                    "secant" => AnnotationKind::Secant,
                    _ => return None,
                };
                Annotation {
                    id: next_annotation_id(&model),
                    kind,
                    series: first_curve(&model, kind != AnnotationKind::Area),
                    at: domain_x(&model, points[0]),
                    to: domain_x(&model, points[points.len() - 1]),
                    ..Annotation::default()
                }
            }
            _ => return None,
        };
        let id = ann.id.clone();
        model.annotations.push(ann);
        save(drawing, &model);
        Some(vec![id])
    }

    fn inspector(&self, drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
        let model = read(drawing)?;
        let [id] = selection else {
            return None;
        };
        if let Some(series) = model.series.iter().find(|s| &s.id == id) {
            return Some(Inspector {
                title: t(Key::Series).into(),
                fields: series_fields(series),
            });
        }
        let ann = model.annotations.iter().find(|a| &a.id == id)?;
        Some(Inspector {
            title: t(Key::Annotation).into(),
            fields: annotation_fields(&model, ann),
        })
    }

    fn set_field(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        field: &str,
        value: &FieldValue,
    ) -> bool {
        let Some(mut model) = read(drawing) else {
            return false;
        };
        let [id] = selection else {
            return false;
        };
        let curves = CurveIndex::of(&model);
        let mut changed = false;
        if let Some(series) = model.series.iter_mut().find(|s| &s.id == id) {
            match (field, value) {
                ("expr", FieldValue::Text(v)) => {
                    series.expr.clone_from(v);
                    changed = true;
                }
                ("from", FieldValue::Text(v)) => {
                    series.from.clone_from(v);
                    changed = true;
                }
                ("to", FieldValue::Text(v)) => {
                    series.to.clone_from(v);
                    changed = true;
                }
                ("legend", FieldValue::Text(v)) => {
                    series.legend.clone_from(v);
                    changed = true;
                }
                ("line", FieldValue::Text(v)) => {
                    series.line.clone_from(v);
                    changed = true;
                }
                ("marks", FieldValue::On(on)) => {
                    series.marks = *on;
                    changed = true;
                }
                _ => {}
            }
        } else if let Some(ann) = model.annotations.iter_mut().find(|a| &a.id == id) {
            changed = edit_annotation(ann, field, value, &curves);
        }
        if changed {
            save(drawing, &model);
        }
        changed
    }

    fn style_fields(&self, drawing: &Drawing) -> Vec<Field> {
        let Some(model) = read(drawing) else {
            return Vec::new();
        };
        let text = |id: &str, label: &str, val: &str| Field {
            id: id.into(),
            label: words(label).into(),
            kind: FieldKind::Text,
            value: FieldValue::Text(val.to_owned()),
            fold: None,
        };
        let si = drawing.style().get("siUnits") == Some(&Value::Bool(true));
        vec![
            text("title", "Title", &model.title),
            text("xlabel", "x label", &model.xlabel),
            text("ylabel", "y label", &model.ylabel),
            text("xmin", "x min", &model.xmin),
            text("xmax", "x max", &model.xmax),
            text("ymin", "y min", &model.ymin),
            text("ymax", "y max", &model.ymax),
            Field {
                id: "grid".into(),
                label: t(Key::Grid).into(),
                kind: choice(&[("major", "Major"), ("both", "Both"), ("none", "None")]),
                value: FieldValue::Text(model.grid.clone()),
                fold: None,
            },
            Field {
                id: "siUnits".into(),
                label: t(Key::SiUnits).into(),
                kind: FieldKind::Toggle,
                value: FieldValue::On(si),
                fold: None,
            },
        ]
    }

    fn set_style(&self, drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
        if field == "siUnits"
            && let FieldValue::On(on) = value
        {
            let mut style = drawing.style().clone();
            style.insert("siUnits".into(), Value::Bool(*on));
            drawing.set_style(style);
            return true;
        }
        let Some(mut model) = read(drawing) else {
            return false;
        };
        let FieldValue::Text(val) = value else {
            return false;
        };
        match field {
            "title" => model.title.clone_from(val),
            "xlabel" => model.xlabel.clone_from(val),
            "ylabel" => model.ylabel.clone_from(val),
            "xmin" if val.is_empty() || number(val).is_some() => model.xmin.clone_from(val),
            "xmax" if val.is_empty() || number(val).is_some() => model.xmax.clone_from(val),
            "ymin" if val.is_empty() || number(val).is_some() => model.ymin.clone_from(val),
            "ymax" if val.is_empty() || number(val).is_some() => model.ymax.clone_from(val),
            "grid" if matches!(val.as_str(), "major" | "both" | "none") => {
                model.grid.clone_from(val);
            }
            _ => return false,
        }
        save(drawing, &model);
        true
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
        let before = model.annotations.len();
        model.annotations.retain(|a| !ids.contains(&a.id));
        if model.annotations.len() == before {
            return false;
        }
        save(drawing, &model);
        true
    }
}
