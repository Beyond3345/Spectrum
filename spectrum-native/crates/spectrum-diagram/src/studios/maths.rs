//! Maths & Geometry (Blueprint 9C, session 9d): vector diagrams with exact constructions, and the
//! conic section and linear transformation figures on the Conics & Warp sub-tab.
//!
//! A vector drawing is 2.8's `vectors` mode: its model, its TikZ and its label spacing ported
//! verbatim (`model`, `edit`, `group`, `code`, `labels`), with the canvas, tools, inspector and
//! Style on the frame's `Studio`. Each method here hands a `vectors` drawing to `vectors` and its
//! neighbours; the Form presets (conic, transformation) get their arm at integration.

#![allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::manual_midpoint,
    reason = "the formulae keep the letters and the arithmetic 2.8's code gives them"
)]

mod canvas;
mod code;
mod edit;
mod fields;
mod gesture;
mod group;
mod inspect;
mod labels;
mod model;
mod sketch;
mod style;
mod tools;
mod vectors;

use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::scene::{Gesture, GridSpec, Scene};
use crate::studio::{
    CodeContext, Command, ComposerDefaults, Field, FieldValue, Inspector, PaletteGroup, ParseError,
    Parsed, RawBlock, Studio, StudioError, StudioId, Tool, ToolKind,
};
use serde_json::{Map, Value};

pub struct Maths;

impl Studio for Maths {
    fn id(&self) -> StudioId {
        StudioId::Maths
    }

    fn tabs(&self) -> &'static [&'static str] {
        &["2D / 3D Vectors", "Conics & Warp"]
    }

    fn tab_of(&self, drawing: &Drawing) -> usize {
        usize::from(!vectors::is_vectors(drawing))
    }

    fn output(&self, _: &Drawing) -> &'static str {
        "TikZ"
    }

    fn draws(&self, drawing: &Drawing) -> bool {
        vectors::draws(drawing)
    }

    fn empty_model(&self, mode: &str) -> Option<Value> {
        (mode == "vectors").then(model::empty)
    }

    fn new_style(&self, defaults: &ComposerDefaults, mode: &str, _: &Value) -> Map<String, Value> {
        if mode == "vectors" {
            vectors::new_style(defaults)
        } else {
            Map::new()
        }
    }

    fn version(&self, drawing: &Drawing) -> u8 {
        vectors::version(drawing)
    }

    fn to_code(
        &self,
        drawing: &Drawing,
        raw: &[RawBlock],
        _: &CodeContext,
    ) -> Result<DiagramCode, StudioError> {
        if !vectors::is_vectors(drawing) {
            return Err(StudioError::Unsupported(
                "This build doesn’t draw this figure yet.".into(),
            ));
        }
        vectors::to_code(drawing, raw)
    }

    fn parse(
        &self,
        picture: &str,
        language: DiagramLanguage,
        current: Option<&Drawing>,
    ) -> Result<Parsed, ParseError> {
        if language != DiagramLanguage::Tikz {
            return Err(ParseError::new("Vector diagrams are written as TikZ."));
        }
        vectors::parse(picture, current)
    }

    fn grid(&self, drawing: &Drawing) -> GridSpec {
        if vectors::is_vectors(drawing) {
            canvas::grid(drawing)
        } else {
            GridSpec::default()
        }
    }

    fn scene(&self, drawing: &Drawing) -> Scene {
        vectors::read(drawing)
            .map(|model| canvas::scene(&model, drawing))
            .unwrap_or_default()
    }

    fn tools(&self, tab: usize) -> Vec<Tool> {
        if tab == 0 { tools::tools() } else { Vec::new() }
    }

    fn palette(&self, drawing: &Drawing, tab: usize) -> Vec<PaletteGroup> {
        if tab == 0 && vectors::is_vectors(drawing) {
            tools::palette()
        } else {
            Vec::new()
        }
    }

    fn tool_kind(&self, tool: &str) -> Option<ToolKind> {
        tools::tool_kind(tool)
    }

    fn commands(&self, drawing: &Drawing, selection: &[String]) -> Vec<Command> {
        if vectors::is_vectors(drawing) {
            gesture::commands(drawing, selection)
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
        vectors::is_vectors(drawing)
            .then(|| gesture::run(drawing, selection, command))
            .flatten()
    }

    fn gesture(&self, drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
        vectors::is_vectors(drawing)
            .then(|| gesture::gesture(drawing, gesture))
            .flatten()
    }

    fn inspector(&self, drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
        vectors::is_vectors(drawing)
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
        vectors::is_vectors(drawing) && fields::set_field(drawing, selection, field, value)
    }

    fn style_fields(&self, drawing: &Drawing) -> Vec<Field> {
        if vectors::is_vectors(drawing) {
            style::style_fields(drawing)
        } else {
            Vec::new()
        }
    }

    fn set_style(&self, drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
        vectors::is_vectors(drawing) && style::set_style(drawing, field, value)
    }

    fn copy(&self, drawing: &Drawing, ids: &[String]) -> Option<Value> {
        vectors::is_vectors(drawing)
            .then(|| vectors::copy(drawing, ids))
            .flatten()
    }

    fn paste(&self, drawing: &mut Drawing, clip: &Value) -> Vec<String> {
        if vectors::is_vectors(drawing) {
            vectors::paste(drawing, clip)
        } else {
            Vec::new()
        }
    }

    fn remove(&self, drawing: &mut Drawing, ids: &[String]) -> bool {
        vectors::is_vectors(drawing) && vectors::remove(drawing, ids)
    }
}

#[cfg(test)]
mod tests;
