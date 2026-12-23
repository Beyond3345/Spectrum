//! Graphs & Flow: TikZ and Fletcher canvas editing, with Mermaid code support.

mod canvas;
pub mod fletcher;
mod geometry;
mod kept;
mod layout;
mod look;
pub mod mermaid;
mod model;
mod parse;
mod tikz;

use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::i18n::{t, tf, words};
use crate::scene::{Gesture, GridSpec, Scene};
use crate::studio::{
    CodeContext, Command, Field, FieldKind, FieldValue, Inspector, PaletteGroup, ParseError,
    Parsed, RawBlock, Studio, StudioError, StudioId, Tool, ToolKind,
};
use model::{CM_PER_UNIT, FLETCHER_SHAPES, FlowModel, SHAPES, Side, plain};
use serde_json::{Value, json};
use spectrum_ui::i18n::diagram::graphs::Key as K;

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
            .map(|(value, label)| ((*value).to_owned(), words::<K>(label).to_owned()))
            .collect(),
    )
}

fn field(id: &str, label: &str, kind: FieldKind, value: FieldValue) -> Field {
    Field {
        id: id.to_owned(),
        label: words::<K>(label).to_owned(),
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

const SIDES: [(&str, &str); 4] = [("t", "Top"), ("r", "Right"), ("b", "Bottom"), ("l", "Left")];
const START_SIDES: [(&str, &str); 5] = [
    ("", "None"),
    ("t", "From above"),
    ("r", "From the right"),
    ("b", "From below"),
    ("l", "From the left"),
];

fn default_dir(shape: &str) -> Side {
    if shape == "gain" {
        Side::Right
    } else {
        Side::Top
    }
}

fn supports_shape(language: DiagramLanguage, shape: &str) -> bool {
    match language {
        DiagramLanguage::Tikz => SHAPES.iter().any(|(s, _)| *s == shape),
        DiagramLanguage::Typst => FLETCHER_SHAPES.contains(&shape),
        DiagramLanguage::Mermaid => false,
    }
}

impl Studio for Graphs {
    fn id(&self) -> StudioId {
        StudioId::Graphs
    }

    fn tabs(&self) -> Vec<&'static str> {
        vec![t(K::TabFlowchart), t(K::TabAutomata), t(K::TabBlocks)]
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
                    return Err(StudioError::Unsupported(t(K::NotYet).into()));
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
                label: words::<K>("Select").into(),
                key: None,
                kind: ToolKind::Select,
            },
            Tool {
                id: "connect".into(),
                label: words::<K>("Connect").into(),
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

    fn commands(&self, drawing: &Drawing, selection: &[String]) -> Vec<Command> {
        read(drawing).map_or_else(|_| Vec::new(), |model| layout::commands(&model, selection))
    }

    fn run(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        command: &str,
    ) -> Option<Vec<String>> {
        with_model(drawing, |m| layout::run(m, selection, command)).then(|| selection.to_vec())
    }

    fn gesture(&self, drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
        let mut model = drawing.model().clone();
        let selected = match gesture {
            Gesture::Place { tool, at } => {
                let shape = tool.strip_prefix("shape:")?;
                supports_shape(drawing.language(), shape).then_some(())?;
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
                let read = FlowModel::read(&model).ok()?;
                let (a, b) = (read.find(from)?, read.find(to)?);
                let faced = model::facing(a, b);
                let side = |port: &Option<String>, faced: Side| {
                    port.as_deref().and_then(Side::from_id).unwrap_or(faced)
                };
                let sides = (side(from_port, faced.0), side(to_port, faced.1));
                vec![model::connect(&mut model, from, to, sides)?]
            }
            Gesture::Reshape { id, handle, to } => {
                model::resize(&mut model, id, handle, *to).then(|| vec![id.clone()])?
            }
            Gesture::Draw { .. } => return None,
        };
        drawing.set_model(model);
        Some(selected)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "declares each box and link field together"
    )]
    fn inspector(&self, drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
        let model = read(drawing).ok()?;
        let [id] = selection else {
            return (!selection.is_empty()).then(|| Inspector {
                title: tf(K::Items, &[("n", &selection.len())]),
                fields: look::fields(&model, selection),
            });
        };
        if let Some(b) = model.find(id) {
            let label = SHAPES
                .iter()
                .find(|(s, _)| *s == b.shape)
                .map_or("Box", |(_, l)| l);
            let shapes: Vec<_> = SHAPES
                .iter()
                .copied()
                .filter(|(shape, _)| supports_shape(drawing.language(), shape))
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
                field(
                    "w",
                    "Width (cm)",
                    FieldKind::Number,
                    FieldValue::Number(b.w * CM_PER_UNIT),
                ),
                field(
                    "h",
                    "Height (cm)",
                    FieldKind::Number,
                    FieldValue::Number(b.h * CM_PER_UNIT),
                ),
            ];
            if !geometry::MATHS_SHAPES.contains(&b.shape.as_str())
                && !plain(&b.shape)
                && !geometry::holds(&b.shape)
                && !matches!(b.shape.as_str(), "stack" | "takeoff")
            {
                fields.push(field(
                    "wrap",
                    "Wrap the text",
                    FieldKind::Toggle,
                    FieldValue::On(b.wrap),
                ));
            }
            match b.shape.as_str() {
                "state" | "accepting" => fields.push(field(
                    "initial",
                    "Start arrow",
                    choices(&START_SIDES),
                    FieldValue::Text(b.initial.map_or("", Side::id).into()),
                )),
                "container" => fields.push(field(
                    "repeat",
                    "Repeated ×",
                    FieldKind::Text,
                    FieldValue::Text(b.repeat.clone().unwrap_or_default()),
                )),
                "stack" => fields.push(field(
                    "cells",
                    "Cells",
                    FieldKind::Number,
                    FieldValue::Number(b.cells.unwrap_or(4.)),
                )),
                "gain" | "swimlane" => fields.push(field(
                    "dir",
                    if b.shape == "gain" {
                        "Points"
                    } else {
                        "Title band"
                    },
                    choices(&SIDES),
                    FieldValue::Text(b.dir.unwrap_or(default_dir(&b.shape)).id().into()),
                )),
                _ => {}
            }
            fields.extend(look::fields(&model, selection));
            return Some(Inspector {
                title: words::<K>(label).to_owned(),
                fields,
            });
        }
        let link = model.links.iter().find(|l| &l.id == id)?;
        let is_loop = link.from == link.to;
        let mut fields = vec![
            field(
                "label",
                "Label",
                FieldKind::Text,
                FieldValue::Text(link.label.clone().unwrap_or_default()),
            ),
            if is_loop {
                field(
                    "fromSide",
                    "Loop side",
                    choices(&SIDES),
                    FieldValue::Text(link.from_side.id().into()),
                )
            } else {
                field(
                    "route",
                    "Route",
                    choices(&[
                        ("straight", "Straight"),
                        ("angled", "Right-angled"),
                        ("curved", "Curved"),
                        ("bend", "Bent to one side"),
                    ]),
                    FieldValue::Text(link.route.clone()),
                )
            },
            field(
                "labelPos",
                "Label along the arrow (%)",
                FieldKind::Number,
                FieldValue::Number(100. * link.label_pos.unwrap_or(0.5)),
            ),
            field(
                "sign",
                "Junction sign",
                choices(&[("", "None"), ("+", "+"), ("-", "−")]),
                FieldValue::Text(link.sign.clone().unwrap_or_default()),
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
                FieldValue::Text(
                    link.label_side
                        .as_deref()
                        .filter(|s| *s != "on")
                        .unwrap_or_default()
                        .into(),
                ),
            ),
        ];
        fields.extend(look::fields(&model, selection));
        Some(Inspector {
            title: words::<K>("Arrow").into(),
            fields,
        })
    }

    fn set_field(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        field: &str,
        value: &FieldValue,
    ) -> bool {
        let Ok(model) = read(drawing) else {
            return false;
        };
        if let ("fill" | "stroke" | "dash" | "width", FieldValue::Text(text)) = (field, value) {
            return with_model(drawing, |m| {
                look::set_field(m, &model, selection, field, text)
            });
        }
        let [id] = selection else {
            return false;
        };
        let shape = model.find(id).map(|b| b.shape.as_str());
        let is_box = shape.is_some();
        let set = match (is_box, field, value) {
            (true, "text", FieldValue::Text(text)) => Some(json!(text.replace(" \\\\ ", "\n"))),
            (true, "shape", FieldValue::Text(shape))
                if supports_shape(drawing.language(), shape) =>
            {
                Some(json!(shape))
            }
            // in cm, and in steps of 2 grid units so the centre stays on the grid
            (true, "w" | "h", FieldValue::Number(cm)) if cm.is_finite() => Some(json!(
                (2. * (cm / CM_PER_UNIT / 2.).round()).clamp(2., 200.)
            )),
            (true, "initial", FieldValue::Text(side))
                if shape.is_some_and(geometry::state_shape)
                    && (side.is_empty() || Side::from_id(side).is_some()) =>
            {
                (!side.is_empty()).then(|| json!(side))
            }
            (true, "repeat", FieldValue::Text(text)) if shape == Some("container") => {
                (!text.trim().is_empty()).then(|| json!(text))
            }
            (true, "cells", FieldValue::Number(n))
                if shape == Some("stack") && (1. ..=20.).contains(n) =>
            {
                Some(json!(n.round()))
            }
            (true, "dir", FieldValue::Text(side)) if matches!(shape, Some("gain" | "swimlane")) => {
                let Some(side) = Side::from_id(side) else {
                    return false;
                };
                (side != default_dir(shape.unwrap_or_default())).then(|| json!(side.id()))
            }
            (false, "sign", FieldValue::Text(sign)) if matches!(sign.as_str(), "" | "+" | "-") => {
                (!sign.is_empty()).then(|| json!(sign))
            }
            (false, "labelPos", FieldValue::Number(n)) if (0. ..=100.).contains(n) => {
                ((*n - 50.).abs() > f64::EPSILON).then(|| json!(n / 100.))
            }
            (false, "fromSide", FieldValue::Text(side))
                if Side::from_id(side).is_some()
                    && model.links.iter().any(|l| &l.id == id && l.from == l.to) =>
            {
                return with_model(drawing, |m| {
                    let from = model::set(m, "links", id, "fromSide", Some(json!(side)));
                    let to = model::set(m, "links", id, "toSide", Some(json!(side)));
                    from || to
                });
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
                if matches!(route.as_str(), "straight" | "angled" | "curved" | "bend") =>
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

    fn settle(
        &self,
        before: &Drawing,
        after: &mut Drawing,
        raw: &mut Vec<RawBlock>,
    ) -> Vec<(String, String)> {
        kept::settle(before, after, raw)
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
