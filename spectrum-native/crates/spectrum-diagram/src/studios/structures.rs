//! Structures & Mechanics (Blueprint 9B, session 9d): beams, trusses and frames solved live, with
//! Mohr's circle and the fluid statics figures on their own sub-tabs.
//!
//! A structure drawing is 2.8's `structures` mode: its model, its solver and the TikZ it writes
//! ported verbatim (`model`, `solve`, `draw`, `code`, `edit`), with the canvas, tools, inspector
//! and Style on the frame's `Studio`. A `form` drawing (Mohr's circle, the gate, the manometer,
//! the tank, the floating body) goes to [`form`].

#![allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::manual_midpoint,
    reason = "the formulae keep the letters and the arithmetic 2.8's code gives them"
)]

mod canvas;
mod code;
mod draw;
mod edit;
mod inspect;
mod looks;
mod model;
mod solve;
mod style;
pub(crate) mod symbols;
mod tools;

use super::form;
use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::i18n::{t, tf};
use crate::scene::{Gesture, GridSpec, Scene};
use crate::studio::{
    CodeContext, Command, ComposerDefaults, Field, FieldValue, Inspector, PaletteGroup, ParseError,
    Parsed, RawBlock, Studio, StudioError, StudioId, Tool, ToolKind,
};
use crate::studios::kit::format_value;
use crate::studios::kit::handwork::{hand_edits, picture_of, with_hand_edits};
use serde_json::{Map, Value};
use spectrum_ui::i18n::diagram::structures::Key as K;

pub struct Structures;

/// A beam, truss or frame: 2.8's `structures` mode.
fn is_structure(drawing: &Drawing) -> bool {
    drawing.language() == DiagramLanguage::Tikz && drawing.pkg() == Some("structures")
}

/// Mohr's circle or a fluid statics figure: one of this studio's forms.
fn is_form(drawing: &Drawing) -> bool {
    form::preset_id(drawing).is_some_and(|id| form::STRUCTURES.contains(&id))
}

/// The solve in a line, for the inspector's foot (Blueprint 9B's "Live Solver"): its status, the
/// reactions, and what it left out.
fn solved(drawing: &Drawing) -> String {
    let model = model::Model::read(drawing.model());
    let style = draw::read_style(drawing.style());
    let solution = solve::solve(&model);
    let (force, length) = (style.units.force, style.units.length);
    let value = |v: f64| format_value(v, style.figures);
    let mut reactions = Vec::new();
    for r in &solution.reactions {
        let name = model
            .node(&r.node)
            .and_then(|n| n.name.as_deref())
            .unwrap_or("R");
        for (sub, v) in [("x", r.force.x), ("y", r.force.y)] {
            if v.abs() > solution.tiny {
                reactions.push(format!("{name}{sub} = {} {force}", value(v)));
            }
        }
        if r.moment.abs() > solution.tiny_moment {
            reactions.push(format!("M{name} = {} {force} {length}", value(r.moment)));
        }
    }
    let status = ("status", &solution.shown as &dyn std::fmt::Display);
    let mut out = if reactions.is_empty() {
        tf(K::LiveSolver, &[status])
    } else {
        tf(
            K::LiveSolverWith,
            &[status, ("reactions", &reactions.join(" · "))],
        )
    };
    for note in &solution.notes {
        out.push(' ');
        out.push_str(note);
    }
    if style.deflection.is_some()
        && solution.status.is_ok()
        && model.deflections() == model::Deflections::Unknown
    {
        out.push(' ');
        out.push_str(t(K::DeflectionNeedsEi));
    }
    out
}

impl Studio for Structures {
    fn keeps_differences(&self) -> bool {
        true
    }

    fn id(&self) -> StudioId {
        StudioId::Structures
    }

    fn tabs(&self) -> Vec<&'static str> {
        vec![t(K::TabBeams), t(K::TabMohr), t(K::TabFluid)]
    }

    fn tab_of(&self, drawing: &Drawing) -> usize {
        match form::preset_id(drawing) {
            _ if is_structure(drawing) => 0,
            Some("mohr") => 1,
            _ => 2,
        }
    }

    fn output(&self, _: &Drawing) -> &'static str {
        "TikZ"
    }

    fn draws(&self, drawing: &Drawing) -> bool {
        is_structure(drawing) || (is_form(drawing) && form::draws(drawing))
    }

    fn empty_model(&self, mode: &str) -> Option<Value> {
        (mode == "structures").then(model::empty)
    }

    fn new_style(
        &self,
        defaults: &ComposerDefaults,
        mode: &str,
        model: &Value,
    ) -> Map<String, Value> {
        match mode {
            "structures" => code::structure_style(defaults, model),
            "form" => form::new_style(defaults, model),
            _ => Map::new(),
        }
    }

    fn version(&self, drawing: &Drawing) -> u8 {
        if is_form(drawing) {
            form::version(drawing)
        } else if model::needs_version5(drawing.model(), drawing.style()) {
            5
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
        if is_form(drawing) {
            return form::to_code(drawing, raw);
        }
        if !is_structure(drawing) {
            return Err(StudioError::Unsupported(t(K::NotYet).into()));
        }
        let mut code = code::structure_code(drawing.model(), drawing.style());
        let own = picture_of(&code.body);
        let edited = with_hand_edits(&own, raw);
        if edited != own {
            code.body = edited;
        }
        Ok(code)
    }

    fn parse(
        &self,
        picture: &str,
        language: DiagramLanguage,
        current: Option<&Drawing>,
    ) -> Result<Parsed, ParseError> {
        if language != DiagramLanguage::Tikz {
            return Err(ParseError::new(t(K::OnlyTikz)));
        }
        if current.is_some_and(is_form) {
            return form::parse(picture, current);
        }
        // a structure's picture is its solved drawing: what is typed is kept as the difference
        let current = current
            .filter(|d| is_structure(d))
            .ok_or_else(|| ParseError::new(t(K::FromDrawing)))?;
        let own = code::structure_code(current.model(), current.style());
        Ok(Parsed {
            model: current.model().clone(),
            style: None,
            raw: hand_edits(&picture_of(&own.body), picture),
        })
    }

    fn grid(&self, drawing: &Drawing) -> GridSpec {
        if is_structure(drawing) {
            canvas::grid(drawing)
        } else {
            form::grid(drawing)
        }
    }

    fn scene(&self, drawing: &Drawing) -> Scene {
        if is_form(drawing) {
            form::scene(drawing)
        } else {
            canvas::scene(drawing)
        }
    }

    fn status(&self, drawing: &Drawing) -> Option<String> {
        is_structure(drawing).then(|| solved(drawing))
    }

    fn tools(&self, tab: usize) -> Vec<Tool> {
        if tab == 0 { tools::tools() } else { Vec::new() }
    }

    fn palette(&self, drawing: &Drawing, tab: usize) -> Vec<PaletteGroup> {
        if tab == 0 && is_structure(drawing) {
            tools::palette()
        } else {
            Vec::new()
        }
    }

    fn tool_kind(&self, tool: &str) -> Option<ToolKind> {
        tools::tool_kind(tool)
    }

    fn commands(&self, drawing: &Drawing, selection: &[String]) -> Vec<Command> {
        if is_structure(drawing) {
            tools::commands(selection)
        } else {
            Vec::new()
        }
    }

    fn run(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        command: &str,
    ) -> Option<Vec<String>> {
        is_structure(drawing)
            .then(|| tools::run(drawing, selection, command))
            .flatten()
    }

    fn gesture(&self, drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
        is_structure(drawing)
            .then(|| tools::gesture(drawing, gesture))
            .flatten()
    }

    fn inspector(&self, drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
        is_structure(drawing)
            .then(|| inspect::inspector(drawing, selection))
            .flatten()
    }

    fn set_field(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        field: &str,
        value: &FieldValue,
    ) -> bool {
        is_structure(drawing) && inspect::set_field(drawing, selection, field, value)
    }

    fn style_fields(&self, drawing: &Drawing) -> Vec<Field> {
        if is_form(drawing) {
            form::fields(drawing)
        } else if is_structure(drawing) {
            style::style_fields(drawing)
        } else {
            Vec::new()
        }
    }

    fn set_style(&self, drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
        if is_form(drawing) {
            return form::set_field(drawing, field, value);
        }
        is_structure(drawing) && style::set_style(drawing, field, value)
    }

    fn copy(&self, drawing: &Drawing, ids: &[String]) -> Option<Value> {
        if !is_structure(drawing) || ids.is_empty() {
            return None;
        }
        let clip = edit::copy_ids(drawing.model(), ids);
        let empty = edit::list(&clip, "nodes").is_empty() && edit::list(&clip, "parts").is_empty();
        (!empty).then_some(clip)
    }

    fn paste(&self, drawing: &mut Drawing, clip: &Value) -> Vec<String> {
        if !is_structure(drawing) {
            return Vec::new();
        }
        // a grid step down and to the right of where it was copied from
        let step = canvas::grid(drawing).snap;
        let by = crate::studios::kit::P::new(f64::from(step), -f64::from(step));
        let (model, ids) = edit::paste_into(drawing.model(), clip, by);
        drawing.set_model(model);
        ids
    }

    fn remove(&self, drawing: &mut Drawing, ids: &[String]) -> bool {
        if !is_structure(drawing) {
            return false;
        }
        let after = edit::remove_ids(drawing.model(), ids);
        let changed = after != *drawing.model();
        if changed {
            drawing.set_model(after);
        }
        changed
    }
}

#[cfg(test)]
mod tests;
