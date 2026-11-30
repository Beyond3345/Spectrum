//! A vector drawing between its file and the frame: read, written as code and read back (N21),
//! its version, a new drawing's style, and copy, paste and remove.

use super::code::{code_names, read_style, vector_code};
use super::edit;
use super::model::{self, VectorModel};
use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::studio::{ComposerDefaults, ParseError, Parsed, RawBlock, StudioError};
use crate::studios::kit::handwork::{hand_edits, picture_of, with_hand_edits};
use crate::studios::kit::{P, num};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub(super) fn read(drawing: &Drawing) -> Result<VectorModel, StudioError> {
    VectorModel::read(drawing.model()).map_err(StudioError::Model)
}

pub(super) fn is_vectors(drawing: &Drawing) -> bool {
    drawing.language() == DiagramLanguage::Tikz && drawing.pkg() == Some("vectors")
}

pub(super) fn draws(drawing: &Drawing) -> bool {
    is_vectors(drawing) && read(drawing).is_ok()
}

/// A new drawing's vectors are very thick, as the user's figures draw them, until Style says
/// otherwise; its vector names as Settings › Diagram composer says.
pub(super) fn new_style(defaults: &ComposerDefaults) -> Map<String, Value> {
    let mut style = Map::new();
    style.insert("vectorWidth".into(), json!("very thick"));
    if !defaults.vector_notation.is_empty() && defaults.vector_notation != "bold" {
        style.insert("notation".into(), json!(defaults.vector_notation));
    }
    style
}

pub(super) fn version(drawing: &Drawing) -> u8 {
    match read(drawing) {
        Ok(model) if model.needs_version_5(drawing.style()) => 5,
        _ => 1,
    }
}

fn own_code(model: &Value, style: &Map<String, Value>) -> Result<DiagramCode, StudioError> {
    let model = VectorModel::read(model).map_err(StudioError::Model)?;
    Ok(vector_code(&model, &read_style(style)))
}

/// The drawing as 2.8 writes it, with the hand-written lines put back.
pub(super) fn to_code(drawing: &Drawing, raw: &[RawBlock]) -> Result<DiagramCode, StudioError> {
    let mut code = own_code(drawing.model(), drawing.style())?;
    if raw
        .iter()
        .any(|b| matches!(b.anchor, crate::studio::Anchor::In(_)))
    {
        code.body = with_hand_edits(&picture_of(&code.body), raw);
    }
    Ok(code)
}

/// A free point's line as the code writes it: `\coordinate (A) at (1,2.5);`.
fn coordinate(line: &str) -> Option<(&str, f64, f64)> {
    static LINE: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"^\s*\\coordinate\s*\(([A-Za-z0-9]+)\)\s*at\s*\(\s*(-?[0-9.]+)\s*,\s*(-?[0-9.]+)\s*\)\s*;\s*$").ok()
    });
    let found = LINE.as_ref()?.captures(line)?;
    let name = found.get(1)?.as_str();
    Some((name, found[2].parse().ok()?, found[3].parse().ok()?))
}

/// Free points moved to where their `\coordinate` lines now say. Names are a panel's own, so the
/// scope a line is in says whose point it is.
fn read_coordinates(model: &mut Value, picture: &str) -> bool {
    let Ok(read) = VectorModel::read(model) else {
        return false;
    };
    let names = code_names(&read);
    let scoped = picture.contains("\\begin{scope}");
    let mut panel = if scoped { None } else { Some(0usize) };
    let mut moved = false;
    for line in picture.lines() {
        if line.trim_start().starts_with("\\begin{scope}") {
            panel = Some(panel.map_or(0, |n| n + 1));
            continue;
        }
        let Some((name, x, y)) = coordinate(line) else {
            continue;
        };
        let Some(panel) = panel.and_then(|n| read.panels.get(n)) else {
            continue;
        };
        let point = read.points.iter().find(|p| {
            p.of.is_none()
                && p.panel == panel.id
                && names.get(&p.id).map(String::as_str) == Some(name)
        });
        // what the code can't say (2.0004 written 2) is no move
        if let Some(point) = point
            && (num(point.x) != num(x) || num(point.y) != num(y))
            && let Some(p) = edit::find_mut(model, "points", &point.id)
        {
            edit::set(p, "x", Some(json!(x)));
            edit::set(p, "y", Some(json!(y)));
            moved = true;
        }
    }
    moved
}

/// Code read back: a free point's `\coordinate` typed over moves the point; every other line that
/// isn't the drawing's own is kept where it was typed.
pub(super) fn parse(picture: &str, current: Option<&Drawing>) -> Result<Parsed, ParseError> {
    let Some(current) = current.filter(|d| is_vectors(d)) else {
        return Err(ParseError::new(
            "A vector diagram is drawn on its canvas; this code has no drawing to go with it.",
        ));
    };
    let own = |model: &Value| {
        own_code(model, current.style())
            .map(|code| picture_of(&code.body))
            .map_err(|e| ParseError::new(e.to_string()))
    };
    let mut model = model::normalised(current.model());
    let mut written = own(&model)?;
    if written != picture && read_coordinates(&mut model, picture) {
        written = own(&model)?;
    }
    Ok(Parsed {
        model: if model == model::normalised(current.model()) {
            current.model().clone()
        } else {
            model
        },
        style: None,
        raw: hand_edits(&written, picture),
    })
}

pub(super) fn copy(drawing: &Drawing, ids: &[String]) -> Option<Value> {
    edit::copy_ids(drawing.model(), ids)
}

/// Copied things put back half a centimetre off, in the panel they came from when it's still there.
pub(super) fn paste(drawing: &mut Drawing, clip: &Value) -> Vec<String> {
    let mut model = model::normalised(drawing.model());
    let from = edit::list(clip, "points")
        .first()
        .map(|p| edit::text(p, "panel"));
    let panels = edit::list(&model, "panels");
    let panel = from
        .filter(|from| panels.iter().any(|p| edit::text(p, "id") == *from))
        .or_else(|| panels.first().map(|p| edit::text(p, "id")))
        .unwrap_or("g1")
        .to_owned();
    let ids = edit::paste_into(&mut model, clip, &panel, P::new(0.5, -0.5));
    if !ids.is_empty() {
        drawing.set_model(model);
    }
    ids
}

pub(super) fn remove(drawing: &mut Drawing, ids: &[String]) -> bool {
    let mut model = model::normalised(drawing.model());
    let changed = edit::remove_ids(&mut model, ids);
    if changed {
        drawing.set_model(model);
    }
    changed
}
