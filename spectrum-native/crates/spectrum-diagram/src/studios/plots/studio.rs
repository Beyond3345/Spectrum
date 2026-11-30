//! Plots & Data Studio (`StudioId::Plots`, Blueprint 9D — DC42, DC43, N16).

use super::canvas::{PANEL_H, PANEL_W, compute_bounds, grid as plot_grid, scene as plot_scene};
use super::code::{fallback, to_pgfplots};
use super::eval::number;
use super::model::{Annotation, AnnotationKind, PlotModel, Source};
use super::parse::{pgfplots as parse_pgfplots, typst as parse_typst};
use super::typst::to_typst;
use crate::format::{DiagramCode, DiagramLanguage, Drawing, js_number};
use crate::scene::{Gesture, GridSpec, Pt, Rect, Scene};
use crate::studio::{
    CodeContext, Command, ComposerDefaults, Field, FieldKind, FieldValue, Inspector, PaletteGroup,
    ParseError, Parsed, RawBlock, Studio, StudioError, StudioId, Tool, ToolKind,
};
use serde_json::{Map, Value};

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
    let x = compute_bounds(model).x_from_scene(rect, pt);
    js_number((x * 100.).round() / 100.)
}

fn choice(options: &[(&str, &str)]) -> FieldKind {
    FieldKind::Choice(
        options
            .iter()
            .map(|(v, l)| ((*v).to_owned(), (*l).to_owned()))
            .collect(),
    )
}

impl Studio for Plots {
    fn id(&self) -> StudioId {
        StudioId::Plots
    }

    fn tabs(&self) -> &'static [&'static str] {
        &["2D / Curve", "Bode / Log", "Groupplot", "3D Surface"]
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
                return Err(ParseError::new("Plots are written as pgfplots or Typst."));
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
                label: "Select".into(),
                key: None,
                kind: ToolKind::Select,
            },
            Tool {
                id: "line".into(),
                label: "Guide".into(),
                key: None,
                kind: ToolKind::Place,
            },
            Tool {
                id: "tangent".into(),
                label: "Tangent".into(),
                key: None,
                kind: ToolKind::Place,
            },
            Tool {
                id: "area".into(),
                label: "Area".into(),
                key: None,
                kind: ToolKind::Draw,
            },
            Tool {
                id: "label".into(),
                label: "Callout".into(),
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
        let series_id = model
            .series
            .first()
            .map(|s| s.id.clone())
            .unwrap_or_default();
        let ann = match gesture {
            Gesture::Place { tool, at } => {
                let kind = match tool.as_str() {
                    "line" => AnnotationKind::Line,
                    "tangent" => AnnotationKind::Tangent,
                    "point" => AnnotationKind::Point,
                    "label" => AnnotationKind::Label,
                    "area" => AnnotationKind::Area,
                    _ => return None,
                };
                let x = domain_x(&model, *at);
                let to = if kind == AnnotationKind::Area {
                    js_number(fallback(&x, 0.) + 1.)
                } else {
                    String::new()
                };
                Annotation {
                    id: next_annotation_id(&model),
                    kind,
                    series: series_id,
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
                    series: series_id,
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
                title: "Series".into(),
                fields: vec![
                    Field {
                        id: "expr".into(),
                        label: "Expression".into(),
                        kind: FieldKind::Text,
                        value: FieldValue::Text(series.expr.clone()),
                        fold: None,
                    },
                    Field {
                        id: "from".into(),
                        label: "From".into(),
                        kind: FieldKind::Text,
                        value: FieldValue::Text(series.from.clone()),
                        fold: None,
                    },
                    Field {
                        id: "to".into(),
                        label: "To".into(),
                        kind: FieldKind::Text,
                        value: FieldValue::Text(series.to.clone()),
                        fold: None,
                    },
                    Field {
                        id: "legend".into(),
                        label: "Legend".into(),
                        kind: FieldKind::Text,
                        value: FieldValue::Text(series.legend.clone()),
                        fold: None,
                    },
                    Field {
                        id: "line".into(),
                        label: "Line".into(),
                        kind: choice(&[
                            ("solid", "Solid"),
                            ("dashed", "Dashed"),
                            ("dotted", "Dotted"),
                            ("dashdotted", "Dash-dot"),
                            ("none", "None"),
                        ]),
                        value: FieldValue::Text(series.line.clone()),
                        fold: Some("Look"),
                    },
                    Field {
                        id: "marks".into(),
                        label: "Show markers".into(),
                        kind: FieldKind::Toggle,
                        value: FieldValue::On(series.marks),
                        fold: Some("Look"),
                    },
                ],
            });
        }
        let ann = model.annotations.iter().find(|a| &a.id == id)?;
        Some(Inspector {
            title: "Annotation".into(),
            fields: vec![
                Field {
                    id: "at".into(),
                    label: "At".into(),
                    kind: FieldKind::Text,
                    value: FieldValue::Text(ann.at.clone()),
                    fold: None,
                },
                Field {
                    id: "to".into(),
                    label: "To".into(),
                    kind: FieldKind::Text,
                    value: FieldValue::Text(ann.to.clone()),
                    fold: None,
                },
                Field {
                    id: "text".into(),
                    label: "Label".into(),
                    kind: FieldKind::Text,
                    value: FieldValue::Text(ann.text.clone()),
                    fold: None,
                },
            ],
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
            match (field, value) {
                ("at", FieldValue::Text(v)) => {
                    ann.at.clone_from(v);
                    changed = true;
                }
                ("to", FieldValue::Text(v)) => {
                    ann.to.clone_from(v);
                    changed = true;
                }
                ("text", FieldValue::Text(v)) => {
                    ann.text.clone_from(v);
                    changed = true;
                }
                _ => {}
            }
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
            label: label.into(),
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
                label: "Grid".into(),
                kind: choice(&[("major", "Major"), ("both", "Both"), ("none", "None")]),
                value: FieldValue::Text(model.grid.clone()),
                fold: None,
            },
            Field {
                id: "siUnits".into(),
                label: "Write units with siunitx".into(),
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
