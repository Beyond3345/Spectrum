//! Commutative Diagrams (`tikz-cd`, DC46) on the `Maths` studio's Commutative tab.

#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::manual_midpoint,
    reason = "grid rows, columns, and small curve counts fit cleanly in f32"
)]

use super::code::code_of;
use super::model::{Arrow, Bend, Cell, Kind, Loop, Model, Shift, connect, copy, paste, remove};
use super::parse::parse;
use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::i18n::{t, words};
use crate::scene::{Dash, Gesture, GridSpec, Item, Paint, Port, Pt, Rect, Scene, Shape, Stroke};
use crate::studio::{
    Command, Field, FieldKind, FieldValue, Inspector, PaletteGroup, ParseError, Parsed, RawBlock,
    StudioError, Tool, ToolKind,
};
use serde_json::{Map, Value};
use spectrum_ui::i18n::diagram::tikzcd::Key as K;
use std::collections::HashSet;

const CELL_STEP: f32 = 2.0;
const CELL_HALF_W: f32 = 0.65;
const CELL_HALF_H: f32 = 0.38;

pub(crate) fn is_tikzcd(drawing: &Drawing) -> bool {
    drawing.mode() == "tikz-cd"
}

pub(crate) fn draws(drawing: &Drawing) -> bool {
    drawing.language() == DiagramLanguage::Tikz && is_tikzcd(drawing)
}

pub(crate) fn empty_model() -> Value {
    super::examples::empty().to_value()
}

pub(crate) fn new_style() -> Map<String, Value> {
    Map::new()
}

pub(crate) fn version(drawing: &Drawing) -> u8 {
    if read(drawing).is_some_and(|m| m.needs_version5()) {
        5
    } else {
        1
    }
}

pub(crate) fn read(drawing: &Drawing) -> Option<Model> {
    is_tikzcd(drawing)
        .then(|| Model::read(drawing.model()).ok())
        .flatten()
}

pub(crate) fn to_code(drawing: &Drawing, raw: &[RawBlock]) -> Result<DiagramCode, StudioError> {
    let model = Model::read(drawing.model()).map_err(StudioError::Model)?;
    Ok(code_of(&model, raw))
}

pub(crate) fn parse_picture(picture: &str) -> Result<Parsed, ParseError> {
    parse(picture)
}

pub(crate) fn grid() -> GridSpec {
    GridSpec {
        unit: 52.,
        snap: CELL_STEP,
        dots: CELL_STEP,
        major: None,
        origin: false,
    }
}

fn cell_centre(cell: &Cell) -> Pt {
    Pt::new(cell.col as f32 * CELL_STEP, cell.row as f32 * CELL_STEP)
}

fn clip_box(centre: Pt, dir: (f32, f32)) -> Pt {
    let len = dir.0.hypot(dir.1);
    if len < 1e-4 {
        return centre;
    }
    let (ux, uy) = (dir.0 / len, dir.1 / len);
    let tx = if ux.abs() > 1e-4 {
        CELL_HALF_W / ux.abs()
    } else {
        f32::INFINITY
    };
    let ty = if uy.abs() > 1e-4 {
        CELL_HALF_H / uy.abs()
    } else {
        f32::INFINITY
    };
    let t = tx.min(ty);
    Pt::new(centre.x + ux * t, centre.y + uy * t)
}

fn loop_item(arrow: &Arrow, cell: &Cell) -> Item {
    let c = cell_centre(cell);
    let side = arrow.loop_side.unwrap_or(Loop::Above);
    let (dir, perp) = match side {
        Loop::Above => ((0., -1.), (1., 0.)),
        Loop::Right => ((1., 0.), (0., 1.)),
        Loop::Below => ((0., 1.), (-1., 0.)),
        Loop::Left => ((-1., 0.), (0., -1.)),
    };
    let start = Pt::new(
        c.x + dir.0 * CELL_HALF_H + perp.0 * 0.16,
        c.y + dir.1 * CELL_HALF_H + perp.1 * 0.16,
    );
    let end = Pt::new(
        c.x + dir.0 * CELL_HALF_H - perp.0 * 0.16,
        c.y + dir.1 * CELL_HALF_H - perp.1 * 0.16,
    );
    let reach = 0.72;
    let c1 = Pt::new(
        start.x + dir.0 * reach + perp.0 * 0.25,
        start.y + dir.1 * reach + perp.1 * 0.25,
    );
    let c2 = Pt::new(
        end.x + dir.0 * reach - perp.0 * 0.25,
        end.y + dir.1 * reach - perp.1 * 0.25,
    );
    let stroke = arrow_stroke(arrow);
    let mut shapes = vec![Shape::Curve {
        from: start,
        c1,
        c2,
        to: end,
        stroke,
        heads: (false, arrow.kind != Some(Kind::Equal)),
    }];
    let peak = Pt::new(
        c.x + dir.0 * (CELL_HALF_H + 0.72),
        c.y + dir.1 * (CELL_HALF_H + 0.72),
    );
    if let Some(label) = arrow
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        shapes.push(Shape::Text {
            at: Pt::new(peak.x + dir.0 * 0.2, peak.y + dir.1 * 0.2),
            text: display_math(label),
            size: 11.5,
            paint: Paint::Ink,
            backed: true,
        });
    }
    let bounds = Rect::around(&[start, c1, c2, end, peak])
        .unwrap_or_else(|| Rect::new(c.x, c.y, 0.5, 0.5))
        .grown(0.2);
    Item {
        id: arrow.id.clone(),
        bounds,
        shapes,
        ports: Vec::new(),
        handles: Vec::new(),
        line: true,
    }
}

fn arrow_stroke(arrow: &Arrow) -> Stroke {
    Stroke {
        paint: Paint::Ink,
        width: 1.4,
        dash: if arrow.dashed {
            Dash::Dashed
        } else if arrow.dotted {
            Dash::Dotted
        } else {
            Dash::Solid
        },
    }
}

fn arrow_item(arrow: &Arrow, model: &Model) -> Option<Item> {
    let from_cell = model.cell(&arrow.from)?;
    if arrow.from == arrow.to {
        return Some(loop_item(arrow, from_cell));
    }
    let to_cell = model.cell(&arrow.to)?;
    let (a0, b0) = (cell_centre(from_cell), cell_centre(to_cell));
    let (dx, dy) = (b0.x - a0.x, b0.y - a0.y);
    let len = dx.hypot(dy);
    if len < 1e-4 {
        return None;
    }
    let (ux, uy) = (dx / len, dy / len);
    // Left of arrow direction in y-down screen coordinates is (uy, -ux).
    let (lx, ly) = (uy, -ux);
    let shift_dist = match arrow.shift {
        Some(Shift::Left) => 0.14,
        Some(Shift::Right) => -0.14,
        None => 0.0,
    };
    let a = clip_box(
        Pt::new(a0.x + lx * shift_dist, a0.y + ly * shift_dist),
        (dx, dy),
    );
    let b = clip_box(
        Pt::new(b0.x + lx * shift_dist, b0.y + ly * shift_dist),
        (-dx, -dy),
    );
    let stroke = arrow_stroke(arrow);
    let heads = (false, arrow.kind != Some(Kind::Equal));
    let mut shapes = Vec::new();
    let mut seen = vec![a, b];

    let mid = if let Some(bend) = arrow.bend {
        let sign = match bend {
            Bend::Left => 1.0_f32,
            Bend::Right => -1.0_f32,
        };
        let bulge = (len * 0.25).clamp(0.35, 0.9) * sign;
        let ctrl = Pt::new((a.x + b.x) / 2. + lx * bulge, (a.y + b.y) / 2. + ly * bulge);
        let c1 = Pt::new(a.x + (ctrl.x - a.x) * 0.66, a.y + (ctrl.y - a.y) * 0.66);
        let c2 = Pt::new(b.x + (ctrl.x - b.x) * 0.66, b.y + (ctrl.y - b.y) * 0.66);
        seen.push(ctrl);
        shapes.push(Shape::Curve {
            from: a,
            c1,
            c2,
            to: b,
            stroke,
            heads,
        });
        Pt::new(
            (a.x + b.x) / 2. + lx * bulge * 0.65,
            (a.y + b.y) / 2. + ly * bulge * 0.65,
        )
    } else {
        if matches!(arrow.kind, Some(Kind::Equal | Kind::Double)) {
            let off = 0.05;
            for s in [-off, off] {
                shapes.push(Shape::Line {
                    points: vec![
                        Pt::new(a.x + lx * s, a.y + ly * s),
                        Pt::new(b.x + lx * s, b.y + ly * s),
                    ],
                    stroke,
                    heads: (false, false),
                });
            }
            if arrow.kind == Some(Kind::Double) {
                shapes.push(Shape::Line {
                    points: vec![Pt::new(b.x - ux * 0.01, b.y - uy * 0.01), b],
                    stroke,
                    heads: (false, true),
                });
            }
        } else {
            shapes.push(Shape::Line {
                points: vec![a, b],
                stroke,
                heads,
            });
        }
        Pt::new((a.x + b.x) / 2., (a.y + b.y) / 2.)
    };

    if arrow.hook {
        let hook_at = Pt::new(a.x + lx * 0.14, a.y + ly * 0.14);
        shapes.push(Shape::Curve {
            from: hook_at,
            c1: Pt::new(hook_at.x - ux * 0.08, hook_at.y - uy * 0.08),
            c2: Pt::new(a.x - ux * 0.08, a.y - uy * 0.08),
            to: a,
            stroke,
            heads: (false, false),
        });
    }

    if let Some(label) = arrow
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let side = if arrow.swap { -1.0_f32 } else { 1.0_f32 };
        let at = Pt::new(mid.x + lx * 0.24 * side, mid.y + ly * 0.24 * side);
        seen.push(at);
        shapes.push(Shape::Text {
            at,
            text: display_math(label),
            size: 11.5,
            paint: Paint::Ink,
            backed: true,
        });
    }

    Some(Item {
        id: arrow.id.clone(),
        bounds: Rect::around(&seen)?.grown(0.15),
        shapes,
        ports: Vec::new(),
        handles: Vec::new(),
        line: true,
    })
}

fn display_math(text: &str) -> String {
    text.trim().trim_matches('$').to_owned()
}

pub(crate) fn scene(drawing: &Drawing) -> Scene {
    let Some(model) = read(drawing) else {
        return Scene::default();
    };
    let mut items = Vec::with_capacity(model.cells.len() + model.arrows.len());
    for cell in &model.cells {
        let c = cell_centre(cell);
        let rect = Rect::new(
            c.x - CELL_HALF_W,
            c.y - CELL_HALF_H,
            CELL_HALF_W * 2.,
            CELL_HALF_H * 2.,
        );
        let text = display_math(&cell.text);
        let mut shapes = vec![Shape::Rect {
            rect,
            radius: 0.14,
            fill: Some(Paint::Paper),
            stroke: Some(Stroke {
                paint: Paint::Muted,
                width: 0.9,
                dash: Dash::Dashed,
            }),
        }];
        if !text.is_empty() {
            shapes.push(Shape::Text {
                at: c,
                text,
                size: 13.5,
                paint: Paint::Ink,
                backed: false,
            });
        }
        items.push(Item {
            id: cell.id.clone(),
            bounds: rect,
            shapes,
            ports: vec![
                Port {
                    id: "n".into(),
                    at: Pt::new(c.x, rect.y),
                },
                Port {
                    id: "e".into(),
                    at: Pt::new(rect.x + rect.w, c.y),
                },
                Port {
                    id: "s".into(),
                    at: Pt::new(c.x, rect.y + rect.h),
                },
                Port {
                    id: "w".into(),
                    at: Pt::new(rect.x, c.y),
                },
            ],
            handles: Vec::new(),
            line: false,
        });
    }
    for arrow in &model.arrows {
        if let Some(item) = arrow_item(arrow, &model) {
            items.push(item);
        }
    }
    Scene { items }
}

/// Rows with their labels, choices and folds in the UI's language.
fn shown(fields: Vec<Field>) -> Vec<Field> {
    fields
        .into_iter()
        .map(|mut field| {
            field.label = words::<K>(&field.label).to_owned();
            field.fold = field.fold.map(words::<K>);
            if let FieldKind::Choice(options) = &mut field.kind {
                for (_, label) in options {
                    *label = words::<K>(label).to_owned();
                }
            }
            field
        })
        .collect()
}

pub(crate) fn tools() -> Vec<Tool> {
    vec![
        Tool {
            id: "select".into(),
            label: t(K::Select).into(),
            key: None,
            kind: ToolKind::Select,
        },
        Tool {
            id: "cell".into(),
            label: t(K::Object).into(),
            key: None,
            kind: ToolKind::Place,
        },
        Tool {
            id: "arrow".into(),
            label: t(K::Arrow).into(),
            key: Some("diagramWire"),
            kind: ToolKind::Connect,
        },
    ]
}

pub(crate) fn palette() -> Vec<PaletteGroup> {
    vec![PaletteGroup {
        label: t(K::Commutative).into(),
        parts: vec![crate::studio::Part {
            tool: "cell".into(),
            label: t(K::Object).into(),
            glyph: vec![Shape::Rect {
                rect: Rect::new(8., 2., 24., 12.),
                radius: 2.,
                fill: None,
                stroke: Some(Stroke::INK),
            }],
            aliases: vec![
                "node".into(),
                "vertex".into(),
                "cell".into(),
                "object".into(),
            ],
        }],
    }]
}

pub(crate) fn tool_kind(tool: &str) -> Option<ToolKind> {
    Some(match tool {
        "select" => ToolKind::Select,
        "cell" => ToolKind::Place,
        "arrow" => ToolKind::Connect,
        _ => return None,
    })
}

pub(crate) fn commands(drawing: &Drawing, selection: &[String]) -> Vec<Command> {
    let Some(model) = read(drawing) else {
        return Vec::new();
    };
    let has_arrow = selection
        .iter()
        .any(|id| model.arrows.iter().any(|a| &a.id == id));
    if !has_arrow {
        return Vec::new();
    }
    vec![
        Command {
            id: "swap".into(),
            label: t(K::FlipLabelSide).into(),
            key: Some("s"),
        },
        Command {
            id: "reverse".into(),
            label: t(K::ReverseArrow).into(),
            key: Some("r"),
        },
    ]
}

pub(crate) fn run(
    drawing: &mut Drawing,
    selection: &[String],
    command: &str,
) -> Option<Vec<String>> {
    let mut model = read(drawing)?;
    let selected: HashSet<&str> = selection.iter().map(String::as_str).collect();
    let mut changed = false;
    for arrow in &mut model.arrows {
        if !selected.contains(arrow.id.as_str()) {
            continue;
        }
        match command {
            "swap" => {
                arrow.swap = !arrow.swap;
                changed = true;
            }
            "reverse" => {
                std::mem::swap(&mut arrow.from, &mut arrow.to);
                arrow.shift = arrow.shift.map(|s| match s {
                    Shift::Left => Shift::Right,
                    Shift::Right => Shift::Left,
                });
                // it bows to the same side of the picture, now the other side of the arrow
                arrow.bend = arrow.bend.map(|b| match b {
                    Bend::Left => Bend::Right,
                    Bend::Right => Bend::Left,
                });
                changed = true;
            }
            _ => {}
        }
    }
    if changed {
        drawing.set_model(model.to_value());
        Some(selection.to_vec())
    } else {
        None
    }
}

pub(crate) fn gesture(drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
    let mut model = read(drawing)?;
    match gesture {
        Gesture::Place { tool, at } if tool == "cell" => {
            let col = i64::from((at.x / CELL_STEP).round() as i32);
            let row = i64::from((at.y / CELL_STEP).round() as i32);
            if let Some(existing) = model.cell_at(row, col) {
                return Some(vec![existing.id.clone()]);
            }
            let id = model.next_cell_id();
            model.cells.push(Cell::new(id.clone(), row, col, "X"));
            drawing.set_model(model.to_value());
            Some(vec![id])
        }
        Gesture::Move { ids, dx, dy } => {
            let dcol = i64::from((dx / CELL_STEP).round() as i32);
            let drow = i64::from((dy / CELL_STEP).round() as i32);
            if dcol == 0 && drow == 0 {
                return None;
            }
            let moving: HashSet<&str> = ids.iter().map(String::as_str).collect();
            let occupied: HashSet<(i64, i64)> = model
                .cells
                .iter()
                .filter(|c| !moving.contains(c.id.as_str()))
                .map(|c| (c.row, c.col))
                .collect();
            let mut targets = Vec::new();
            for cell in &model.cells {
                if moving.contains(cell.id.as_str()) {
                    let next = (cell.row + drow, cell.col + dcol);
                    if occupied.contains(&next) {
                        return None;
                    }
                    targets.push(next);
                }
            }
            if targets.is_empty() {
                return None;
            }
            for cell in &mut model.cells {
                if moving.contains(cell.id.as_str()) {
                    cell.row += drow;
                    cell.col += dcol;
                }
            }
            drawing.set_model(model.to_value());
            Some(ids.clone())
        }
        Gesture::Connect { from, to, .. } => {
            if model.cell(from).is_none() || model.cell(to).is_none() {
                return None;
            }
            let next = connect(&model, from, to, None);
            let created = next.arrows.last()?.id.clone();
            drawing.set_model(next.to_value());
            Some(vec![created])
        }
        _ => None,
    }
}

fn choice(options: &[(&str, &str)]) -> FieldKind {
    FieldKind::Choice(
        options
            .iter()
            .map(|(v, l)| ((*v).to_owned(), (*l).to_owned()))
            .collect(),
    )
}

fn arrow_inspector(arrow: &Arrow) -> Inspector {
    let mut fields = vec![
        Field {
            id: "label".into(),
            label: "Label".into(),
            kind: FieldKind::Text,
            value: FieldValue::Text(arrow.label.clone().unwrap_or_default()),
            fold: None,
        },
        Field {
            id: "swap".into(),
            label: "Swap label side".into(),
            kind: FieldKind::Toggle,
            value: FieldValue::On(arrow.swap),
            fold: None,
        },
        Field {
            id: "kind".into(),
            label: "Arrow kind".into(),
            kind: choice(&[
                ("", "Plain"),
                ("Rightarrow", "Double (⇒)"),
                ("mapsto", "Maps to (↦)"),
                ("equal", "Equal (=)"),
                ("tail", "Tail (↣)"),
                ("harpoon", "Harpoon (⇀)"),
            ]),
            value: FieldValue::Text(arrow.kind.map_or("", Kind::name).to_owned()),
            fold: None,
        },
        Field {
            id: "hook".into(),
            label: "Hook tail (↪)".into(),
            kind: FieldKind::Toggle,
            value: FieldValue::On(arrow.hook),
            fold: Some("Style"),
        },
        Field {
            id: "twoHeads".into(),
            label: "Two heads (↠)".into(),
            kind: FieldKind::Toggle,
            value: FieldValue::On(arrow.two_heads),
            fold: Some("Style"),
        },
        Field {
            id: "dashed".into(),
            label: "Dashed".into(),
            kind: FieldKind::Toggle,
            value: FieldValue::On(arrow.dashed),
            fold: Some("Style"),
        },
        Field {
            id: "dotted".into(),
            label: "Dotted".into(),
            kind: FieldKind::Toggle,
            value: FieldValue::On(arrow.dotted),
            fold: Some("Style"),
        },
        Field {
            id: "shift".into(),
            label: "Parallel shift".into(),
            kind: choice(&[("", "None"), ("left", "Left"), ("right", "Right")]),
            value: FieldValue::Text(arrow.shift.map_or("", Shift::name).to_owned()),
            fold: Some("Style"),
        },
        Field {
            id: "bend".into(),
            label: "Curve".into(),
            kind: choice(&[
                ("", "Straight"),
                ("left", "Bend left"),
                ("right", "Bend right"),
            ]),
            value: FieldValue::Text(arrow.bend.map_or("", Bend::name).to_owned()),
            fold: Some("Style"),
        },
    ];
    if arrow.from == arrow.to {
        fields.push(Field {
            id: "loopSide".into(),
            label: "Loop side".into(),
            kind: choice(&[
                ("above", "Above"),
                ("right", "Right"),
                ("below", "Below"),
                ("left", "Left"),
            ]),
            value: FieldValue::Text(arrow.loop_side.unwrap_or(Loop::Above).name().to_owned()),
            fold: None,
        });
    }
    Inspector {
        title: t(K::Arrow).into(),
        fields: shown(fields),
    }
}

pub(crate) fn inspector(drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
    let model = read(drawing)?;
    let [id] = selection else {
        return None;
    };
    if let Some(cell) = model.cell(id) {
        return Some(Inspector {
            title: t(K::Object).into(),
            fields: shown(vec![
                Field {
                    id: "text".into(),
                    label: "Label".into(),
                    kind: FieldKind::Text,
                    value: FieldValue::Text(cell.text.clone()),
                    fold: None,
                },
                Field {
                    id: "row".into(),
                    label: "Row".into(),
                    kind: FieldKind::Number,
                    value: FieldValue::Number(cell.row as f64),
                    fold: None,
                },
                Field {
                    id: "col".into(),
                    label: "Column".into(),
                    kind: FieldKind::Number,
                    value: FieldValue::Number(cell.col as f64),
                    fold: None,
                },
            ]),
        });
    }
    model
        .arrows
        .iter()
        .find(|a| &a.id == id)
        .map(arrow_inspector)
}

pub(crate) fn set_field(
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
    if let Some(cell) = model.cells.iter_mut().find(|c| &c.id == id) {
        match (field, value) {
            ("text", FieldValue::Text(text)) => {
                cell.text.clone_from(text);
                changed = true;
            }
            ("row" | "col", FieldValue::Number(n)) if n.is_finite() => {
                #[allow(clippy::cast_possible_truncation, reason = "`place` keeps it near")]
                let n = n.round() as i64;
                let (row, col) = if field == "row" {
                    (n, cell.col)
                } else {
                    (cell.row, n)
                };
                model.place(id, row, col);
                changed = true;
            }
            _ => {}
        }
    } else if let Some(arrow) = model.arrows.iter_mut().find(|a| &a.id == id) {
        match (field, value) {
            ("label", FieldValue::Text(text)) => {
                arrow.label = if text.is_empty() {
                    None
                } else {
                    Some(text.clone())
                };
                changed = true;
            }
            ("swap", FieldValue::On(on)) => {
                arrow.swap = *on;
                changed = true;
            }
            ("kind", FieldValue::Text(word)) => {
                if word.is_empty() {
                    arrow.kind = None;
                    changed = true;
                } else if let Some(k) = Kind::from_name(word) {
                    arrow.kind = Some(k);
                    changed = true;
                }
            }
            ("hook", FieldValue::On(on)) => {
                arrow.hook = *on;
                changed = true;
            }
            ("twoHeads", FieldValue::On(on)) => {
                arrow.two_heads = *on;
                changed = true;
            }
            ("dashed", FieldValue::On(on)) => {
                arrow.dashed = *on;
                changed = true;
            }
            ("dotted", FieldValue::On(on)) => {
                arrow.dotted = *on;
                changed = true;
            }
            ("shift", FieldValue::Text(word)) => {
                arrow.shift = Shift::from_name(word);
                changed = word.is_empty() || arrow.shift.is_some();
            }
            ("bend", FieldValue::Text(word)) => {
                arrow.bend = Bend::from_name(word);
                changed = word.is_empty() || arrow.bend.is_some();
            }
            ("loopSide", FieldValue::Text(word)) => {
                if let Some(side) = Loop::from_name(word) {
                    arrow.loop_side = Some(side);
                    changed = true;
                }
            }
            _ => {}
        }
    }
    if changed {
        drawing.set_model(model.to_value());
    }
    changed
}

pub(crate) fn copy_items(drawing: &Drawing, ids: &[String]) -> Option<Value> {
    let model = read(drawing)?;
    let copied = copy(&model, ids);
    (!copied.cells.is_empty()).then(|| copied.to_value())
}

pub(crate) fn paste_items(drawing: &mut Drawing, clip: &Value) -> Vec<String> {
    let Some(model) = read(drawing) else {
        return Vec::new();
    };
    let Ok(copied) = Model::read(clip) else {
        return Vec::new();
    };
    let (next, added) = paste(&model, &copied);
    if !added.is_empty() {
        drawing.set_model(next.to_value());
    }
    added
}

pub(crate) fn remove_items(drawing: &mut Drawing, ids: &[String]) -> bool {
    let Some(model) = read(drawing) else {
        return false;
    };
    let next = remove(&model, ids);
    if next == model {
        return false;
    }
    drawing.set_model(next.to_value());
    true
}
