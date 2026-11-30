//! Graphs & Flow (Blueprint 9E), as far as session 9b takes it: 2.8's TikZ flowcharts with the
//! shapes of its first builds plus Terminal and Manual step, straight, right-angled and curved
//! arrows, written and read back line for line. It is here to prove the frame end to end; session
//! 9e adds the rest of 2.8's TikZ mode (states and loops, containers, swimlanes, block-diagram
//! parts, bent pairs), fletcher, Mermaid and the Automata and Control Blocks sub-tabs. The
//! `fletcher` and `mermaid` modules hold their code writers and parsers, which the 9e UI pass plugs
//! in; until then a drawing in either opens as code, its last line kept.

mod canvas;
pub mod fletcher;
pub mod mermaid;
mod model;
mod parse;
mod tikz;

use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::scene::{Gesture, GridSpec, Scene};
use crate::studio::{
    CodeContext, Field, FieldKind, FieldValue, Inspector, PaletteGroup, ParseError, Parsed,
    RawBlock, Studio, StudioError, StudioId, Tool, ToolKind,
};
use model::{FlowModel, SHAPES, Side, TIKZ_SHAPES, plain};
use serde_json::{Value, json};

pub struct Graphs;

/// Whether a Typst picture is fletcher's: its package imported, or a `#diagram(` call.
fn looks_like_fletcher(picture: &str) -> bool {
    picture.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with("#import \"@preview/fletcher:") || line.starts_with("#diagram(")
    })
}

/// The diagram kinds a Mermaid file can open with (after its front matter and directives).
const MERMAID_KINDS: [&str; 24] = [
    "flowchart",
    "graph",
    "sequenceDiagram",
    "classDiagram",
    "classDiagram-v2",
    "stateDiagram",
    "stateDiagram-v2",
    "erDiagram",
    "journey",
    "gantt",
    "pie",
    "quadrantChart",
    "requirementDiagram",
    "gitGraph",
    "C4Context",
    "mindmap",
    "timeline",
    "zenuml",
    "sankey-beta",
    "xychart-beta",
    "block-beta",
    "packet-beta",
    "architecture-beta",
    "kanban",
];

/// Whether a picture is a Mermaid diagram: its first line that isn't a directive, a comment or
/// front matter opens with one of Mermaid's diagram kinds.
fn looks_like_mermaid(picture: &str) -> bool {
    let mut front_matter = false;
    let mut seen_front_matter = false;
    for line in picture.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if line == "---" {
            if !seen_front_matter {
                seen_front_matter = true;
                front_matter = true;
            } else if front_matter {
                front_matter = false;
            }
            continue;
        }
        if front_matter {
            continue;
        }
        let kind = line
            .split(|c: char| c.is_whitespace() || c == ';')
            .next()
            .unwrap_or_default();
        return MERMAID_KINDS.contains(&kind);
    }
    false
}

fn read(drawing: &Drawing) -> Result<FlowModel, StudioError> {
    FlowModel::read(drawing.model()).map_err(StudioError::Model)
}

fn choices(pairs: &[(&str, &str)]) -> FieldKind {
    FieldKind::Choice(
        pairs
            .iter()
            .map(|(value, label)| ((*value).to_owned(), (*label).to_owned()))
            .collect(),
    )
}

fn field(id: &str, label: &str, kind: FieldKind, value: FieldValue) -> Field {
    Field {
        id: id.to_owned(),
        label: label.to_owned(),
        kind,
        value,
        fold: None,
    }
}

/// A box's text on one line: its line breaks as TeX's `\\`.
fn one_line(text: &str) -> String {
    text.replace('\n', " \\\\ ")
}

fn with_model(drawing: &mut Drawing, edit: impl FnOnce(&mut Value) -> bool) -> bool {
    let mut model = drawing.model().clone();
    let changed = edit(&mut model);
    if changed {
        drawing.set_model(model);
    }
    changed
}

impl Studio for Graphs {
    fn id(&self) -> StudioId {
        StudioId::Graphs
    }

    fn tabs(&self) -> &'static [&'static str] {
        &["Flowchart", "Automata", "Control Blocks"]
    }

    fn tab_of(&self, drawing: &Drawing) -> usize {
        let Ok(model) = read(drawing) else {
            return 0;
        };
        if model
            .boxes
            .iter()
            .any(|b| matches!(b.shape.as_str(), "state" | "accepting"))
        {
            1
        } else if model.boxes.iter().any(|b| {
            matches!(
                b.shape.as_str(),
                "gain" | "operator" | "takeoff" | "container" | "swimlane"
            )
        }) {
            2
        } else {
            0
        }
    }

    fn output(&self, drawing: &Drawing) -> &'static str {
        match drawing.language() {
            DiagramLanguage::Typst => "Typst (Fletcher)",
            DiagramLanguage::Mermaid => "Mermaid",
            DiagramLanguage::Tikz => "TikZ",
        }
    }

    fn draws(&self, drawing: &Drawing) -> bool {
        match drawing.language() {
            DiagramLanguage::Tikz => {
                drawing.pkg() == Some("tikz") && read(drawing).is_ok_and(|m| m.drawable())
            }
            // a Typst diagram is fletcher's when its model is a flowchart's
            DiagramLanguage::Typst => FlowModel::read(drawing.model()).is_ok(),
            DiagramLanguage::Mermaid => mermaid::code(drawing.model()).is_ok(),
        }
    }

    fn empty_model(&self, mode: &str) -> Option<Value> {
        match mode {
            "tikz" | "fletcher" => Some(model::empty()),
            "mermaid" => Some(mermaid::empty_model()),
            _ => None,
        }
    }

    fn version(&self, drawing: &Drawing) -> u8 {
        read(drawing).map_or(1, |m| m.version())
    }

    fn to_code(
        &self,
        drawing: &Drawing,
        raw: &[RawBlock],
        context: &CodeContext,
    ) -> Result<DiagramCode, StudioError> {
        match drawing.language() {
            DiagramLanguage::Typst => fletcher::code(drawing.model(), raw, &context.typst_version),
            DiagramLanguage::Mermaid => mermaid::code(drawing.model()),
            DiagramLanguage::Tikz => {
                let model = read(drawing)?;
                if !model.drawable() {
                    return Err(StudioError::Unsupported(
                        "This flowchart has shapes or arrows this build doesn’t draw yet.".into(),
                    ));
                }
                Ok(tikz::tikz_code(&model, raw))
            }
        }
    }

    fn parse(
        &self,
        picture: &str,
        language: DiagramLanguage,
        current: Option<&Drawing>,
    ) -> Result<Parsed, ParseError> {
        match language {
            DiagramLanguage::Tikz => parse::parse(picture, current.map(Drawing::model)),
            DiagramLanguage::Typst => fletcher::parse(picture, current),
            DiagramLanguage::Mermaid => Ok(mermaid::parse(picture)),
        }
    }

    fn recognises(&self, picture: &str, language: DiagramLanguage) -> Option<&'static str> {
        match language {
            DiagramLanguage::Tikz => parse::looks_like_a_flowchart(picture).then_some("tikz"),
            DiagramLanguage::Typst => looks_like_fletcher(picture).then_some("fletcher"),
            DiagramLanguage::Mermaid => looks_like_mermaid(picture).then_some("mermaid"),
        }
    }

    fn grid(&self, _: &Drawing) -> GridSpec {
        // one unit is 0.25 cm: dots every half centimetre, marks every Settings' N of them
        GridSpec::default()
    }

    fn scene(&self, drawing: &Drawing) -> Scene {
        read(drawing).map(|m| canvas::scene(&m)).unwrap_or_default()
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
                id: "connect".into(),
                label: "Connect".into(),
                key: Some("diagramWire"),
                kind: ToolKind::Connect,
            },
        ]
    }

    fn palette(&self, drawing: &Drawing, tab: usize) -> Vec<PaletteGroup> {
        match drawing.language() {
            // Mermaid is written as code; its drawing comes from the renderer, not this palette.
            DiagramLanguage::Mermaid => Vec::new(),
            DiagramLanguage::Typst => canvas::palette(true, tab),
            DiagramLanguage::Tikz => canvas::palette(false, tab),
        }
    }

    fn gesture(&self, drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
        let mut model = drawing.model().clone();
        let selected = match gesture {
            Gesture::Place { tool, at } => {
                let shape = tool.strip_prefix("shape:")?;
                SHAPES.iter().find(|(s, _)| *s == shape)?;
                // the palette only shows what the mode writes; a stray tool can't place the rest
                if drawing.language() == DiagramLanguage::Tikz && !TIKZ_SHAPES.contains(&shape) {
                    return None;
                }
                vec![model::place(&mut model, shape, *at)?]
            }
            Gesture::Move { ids, dx, dy } => {
                model::move_boxes(&mut model, ids, f64::from(*dx), f64::from(*dy))
                    .then(|| ids.clone())?
            }
            Gesture::Connect {
                from,
                to,
                from_port,
                to_port,
            } => {
                // a loop on one box is 9e's
                if from == to {
                    return None;
                }
                let read = FlowModel::read(&model).ok()?;
                let (a, b) = (read.find(from)?, read.find(to)?);
                let faced = model::facing(a, b);
                let side = |port: &Option<String>, faced: Side| {
                    port.as_deref().and_then(Side::from_id).unwrap_or(faced)
                };
                let sides = (side(from_port, faced.0), side(to_port, faced.1));
                vec![model::connect(&mut model, from, to, sides)?]
            }
            // a flowchart has no drawing tools or handles
            Gesture::Draw { .. } | Gesture::Reshape { .. } => return None,
        };
        drawing.set_model(model);
        Some(selected)
    }

    fn inspector(&self, drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
        let model = read(drawing).ok()?;
        let [id] = selection else {
            return (!selection.is_empty()).then(|| Inspector {
                title: format!("{} items", selection.len()),
                fields: Vec::new(),
            });
        };
        if let Some(b) = model.find(id) {
            let label = SHAPES
                .iter()
                .find(|(s, _)| *s == b.shape)
                .map_or("Box", |(_, l)| l);
            // a TikZ drawing may only become a shape its writer draws; fletcher has them all
            let shapes: Vec<(&str, &str)> = SHAPES
                .iter()
                .filter(|(shape, _)| {
                    drawing.language() != DiagramLanguage::Tikz || TIKZ_SHAPES.contains(shape)
                })
                .copied()
                .collect();
            let mut fields = vec![
                field(
                    "text",
                    "Label",
                    FieldKind::Text,
                    FieldValue::Text(one_line(&b.text)),
                ),
                field(
                    "shape",
                    "Shape",
                    choices(&shapes),
                    FieldValue::Text(b.shape.clone()),
                ),
                field("w", "Width", FieldKind::Number, FieldValue::Number(b.w)),
                field("h", "Height", FieldKind::Number, FieldValue::Number(b.h)),
            ];
            if !plain(&b.shape) {
                fields.push(field(
                    "wrap",
                    "Wrap the text",
                    FieldKind::Toggle,
                    FieldValue::On(b.wrap),
                ));
            }
            return Some(Inspector {
                title: label.to_owned(),
                fields,
            });
        }
        let link = model.links.iter().find(|l| &l.id == id)?;
        Some(Inspector {
            title: "Arrow".into(),
            fields: vec![
                field(
                    "label",
                    "Label",
                    FieldKind::Text,
                    FieldValue::Text(link.label.clone().unwrap_or_default()),
                ),
                field(
                    "route",
                    "Route",
                    choices(&[
                        ("straight", "Straight"),
                        ("angled", "Right-angled"),
                        ("curved", "Curved"),
                    ]),
                    FieldValue::Text(link.route.clone()),
                ),
                field(
                    "heads",
                    "Arrowheads",
                    choices(&[
                        ("end", "At the end"),
                        ("start", "At the start"),
                        ("both", "Both ends"),
                        ("none", "None"),
                    ]),
                    FieldValue::Text(link.heads.clone()),
                ),
                field(
                    "labelSide",
                    "Label sits",
                    choices(&[
                        ("", "On the line"),
                        ("left", "On the left"),
                        ("right", "On the right"),
                    ]),
                    FieldValue::Text(link.label_side.clone().unwrap_or_default()),
                ),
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
        let [id] = selection else {
            return false;
        };
        let Ok(model) = read(drawing) else {
            return false;
        };
        let is_box = model.find(id).is_some();
        let set = match (is_box, field, value) {
            (true, "text", FieldValue::Text(text)) => Some(json!(text.replace(" \\\\ ", "\n"))),
            (true, "shape", FieldValue::Text(shape))
                if SHAPES.iter().any(|(s, _)| s == shape)
                    && (drawing.language() != DiagramLanguage::Tikz
                        || TIKZ_SHAPES.contains(&shape.as_str())) =>
            {
                Some(json!(shape))
            }
            // in steps of 2, so the centre stays on the grid
            (true, "w" | "h", FieldValue::Number(size)) if size.is_finite() => {
                Some(json!((2. * (size / 2.).round()).clamp(2., 200.)))
            }
            (true, "wrap", FieldValue::On(true)) => Some(json!(true)),
            (true, "wrap", FieldValue::On(false)) => None,
            (false, "label" | "labelSide", FieldValue::Text(text)) if text.trim().is_empty() => {
                None
            }
            (false, "label", FieldValue::Text(text)) => Some(json!(text)),
            (false, "labelSide", FieldValue::Text(side))
                if matches!(side.as_str(), "left" | "right") =>
            {
                Some(json!(side))
            }
            (false, "route", FieldValue::Text(route))
                if matches!(route.as_str(), "straight" | "angled" | "curved") =>
            {
                Some(json!(route))
            }
            (false, "heads", FieldValue::Text(heads))
                if matches!(heads.as_str(), "none" | "end" | "start" | "both") =>
            {
                Some(json!(heads))
            }
            _ => return false,
        };
        let list = if is_box { "boxes" } else { "links" };
        with_model(drawing, |m| model::set(m, list, id, field, set))
    }

    fn copy(&self, drawing: &Drawing, ids: &[String]) -> Option<Value> {
        Some(model::copy(drawing.model(), ids))
    }

    fn paste(&self, drawing: &mut Drawing, clip: &Value) -> Vec<String> {
        let mut model = drawing.model().clone();
        let ids = model::paste(&mut model, clip);
        if !ids.is_empty() {
            drawing.set_model(model);
        }
        ids
    }

    fn remove(&self, drawing: &mut Drawing, ids: &[String]) -> bool {
        with_model(drawing, |m| model::remove(m, ids))
    }
}

#[cfg(test)]
mod tests;
