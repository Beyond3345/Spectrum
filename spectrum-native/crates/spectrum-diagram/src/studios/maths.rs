//! Maths & Geometry (Blueprint 9C, session 9d): vector diagrams with exact constructions, and the
//! conic section and linear transformation figures on the Conics & Warp sub-tab.
//!
//! A vector drawing is 2.8's `vectors` mode: its model, its TikZ and its label spacing ported
//! verbatim (`model`, `edit`, `group`, `code`, `labels`), with the canvas, tools, inspector and
//! Style on the frame's `Studio`. Each method here hands a `vectors` drawing to `vectors` and its
//! neighbours, and a `form` drawing (the conic, the linear transformation) to [`form`].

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

use super::{form, tikzcd::studio as tikzcd};
use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::i18n::t;
use crate::scene::{Gesture, GridSpec, Scene};
use crate::studio::{
    CodeContext, Command, ComposerDefaults, Field, FieldValue, Inspector, PaletteGroup, ParseError,
    Parsed, RawBlock, Studio, StudioError, StudioId, Tool, ToolKind,
};
use serde_json::{Map, Value};
use spectrum_ui::i18n::diagram::maths::Key;

pub struct Maths;

/// A conic, linear transformation, or Venn diagram: one of this studio's forms.
fn is_form(drawing: &Drawing) -> bool {
    form::preset_id(drawing).is_some_and(|id| form::MATHS.contains(&id))
}

impl Studio for Maths {
    fn keeps_differences(&self) -> bool {
        true
    }

    fn id(&self) -> StudioId {
        StudioId::Maths
    }

    fn tabs(&self) -> Vec<&'static str> {
        vec![
            t(Key::TabVectors),
            t(Key::TabConics),
            t(Key::TabCommutative),
        ]
    }

    fn tab_of(&self, drawing: &Drawing) -> usize {
        if tikzcd::is_tikzcd(drawing) {
            2
        } else {
            usize::from(!vectors::is_vectors(drawing))
        }
    }

    fn output(&self, drawing: &Drawing) -> &'static str {
        if tikzcd::is_tikzcd(drawing) {
            "tikz-cd"
        } else {
            "TikZ"
        }
    }

    fn draws(&self, drawing: &Drawing) -> bool {
        tikzcd::draws(drawing)
            || vectors::draws(drawing)
            || (is_form(drawing) && form::draws(drawing))
    }

    fn empty_model(&self, mode: &str) -> Option<Value> {
        match mode {
            "vectors" => Some(model::empty()),
            "tikz-cd" => Some(tikzcd::empty_model()),
            _ => None,
        }
    }

    fn new_style(
        &self,
        defaults: &ComposerDefaults,
        mode: &str,
        model: &Value,
    ) -> Map<String, Value> {
        match mode {
            "vectors" => vectors::new_style(defaults),
            "form" => form::new_style(defaults, model),
            "tikz-cd" => tikzcd::new_style(),
            _ => Map::new(),
        }
    }

    fn version(&self, drawing: &Drawing) -> u8 {
        if tikzcd::is_tikzcd(drawing) {
            tikzcd::version(drawing)
        } else if is_form(drawing) {
            form::version(drawing)
        } else {
            vectors::version(drawing)
        }
    }

    fn to_code(
        &self,
        drawing: &Drawing,
        raw: &[RawBlock],
        _: &CodeContext,
    ) -> Result<DiagramCode, StudioError> {
        if tikzcd::is_tikzcd(drawing) {
            return tikzcd::to_code(drawing, raw);
        }
        if is_form(drawing) {
            return form::to_code(drawing, raw);
        }
        if !vectors::is_vectors(drawing) {
            return Err(StudioError::Unsupported(t(Key::NotDrawnYet).into()));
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
            return Err(ParseError::new(t(Key::WrittenAsTikz)));
        }
        if current.is_some_and(tikzcd::is_tikzcd) || picture.contains("\\begin{tikzcd}") {
            return tikzcd::parse_picture(picture);
        }
        if current.is_some_and(is_form) {
            return form::parse(picture, current);
        }
        vectors::parse(picture, current)
    }

    fn grid(&self, drawing: &Drawing) -> GridSpec {
        if tikzcd::is_tikzcd(drawing) {
            tikzcd::grid()
        } else if vectors::is_vectors(drawing) {
            canvas::grid(drawing)
        } else {
            form::grid(drawing)
        }
    }

    fn scene(&self, drawing: &Drawing) -> Scene {
        if tikzcd::is_tikzcd(drawing) {
            return tikzcd::scene(drawing);
        }
        if is_form(drawing) {
            return form::scene(drawing);
        }
        vectors::read(drawing)
            .map(|model| canvas::scene(&model, drawing))
            .unwrap_or_default()
    }

    fn tools(&self, tab: usize) -> Vec<Tool> {
        match tab {
            0 => tools::tools(),
            2 => tikzcd::tools(),
            _ => Vec::new(),
        }
    }

    fn palette(&self, drawing: &Drawing, tab: usize) -> Vec<PaletteGroup> {
        if tab == 0 && vectors::is_vectors(drawing) {
            tools::palette()
        } else if tab == 2 && tikzcd::is_tikzcd(drawing) {
            tikzcd::palette()
        } else {
            Vec::new()
        }
    }

    fn tool_kind(&self, tool: &str) -> Option<ToolKind> {
        tools::tool_kind(tool).or_else(|| tikzcd::tool_kind(tool))
    }

    fn commands(&self, drawing: &Drawing, selection: &[String]) -> Vec<Command> {
        if tikzcd::is_tikzcd(drawing) {
            tikzcd::commands(drawing, selection)
        } else if vectors::is_vectors(drawing) {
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
        if tikzcd::is_tikzcd(drawing) {
            return tikzcd::run(drawing, selection, command);
        }
        vectors::is_vectors(drawing)
            .then(|| gesture::run(drawing, selection, command))
            .flatten()
    }

    fn gesture(&self, drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
        if tikzcd::is_tikzcd(drawing) {
            return tikzcd::gesture(drawing, gesture);
        }
        if let Gesture::Place { at, .. } = gesture
            && is_form(drawing)
            && form::toggle_venn(drawing, *at)
        {
            return Some(Vec::new());
        }
        vectors::is_vectors(drawing)
            .then(|| gesture::gesture(drawing, gesture))
            .flatten()
    }

    fn inspector(&self, drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
        if tikzcd::is_tikzcd(drawing) {
            return tikzcd::inspector(drawing, selection);
        }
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
        if tikzcd::is_tikzcd(drawing) {
            return tikzcd::set_field(drawing, selection, field, value);
        }
        vectors::is_vectors(drawing) && fields::set_field(drawing, selection, field, value)
    }

    fn style_fields(&self, drawing: &Drawing) -> Vec<Field> {
        if vectors::is_vectors(drawing) {
            style::style_fields(drawing)
        } else if is_form(drawing) {
            form::fields(drawing)
        } else {
            Vec::new()
        }
    }

    fn set_style(&self, drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
        if is_form(drawing) {
            return form::set_field(drawing, field, value);
        }
        vectors::is_vectors(drawing) && style::set_style(drawing, field, value)
    }

    fn copy(&self, drawing: &Drawing, ids: &[String]) -> Option<Value> {
        if tikzcd::is_tikzcd(drawing) {
            return tikzcd::copy_items(drawing, ids);
        }
        vectors::is_vectors(drawing)
            .then(|| vectors::copy(drawing, ids))
            .flatten()
    }

    fn paste(&self, drawing: &mut Drawing, clip: &Value) -> Vec<String> {
        if tikzcd::is_tikzcd(drawing) {
            return tikzcd::paste_items(drawing, clip);
        }
        if vectors::is_vectors(drawing) {
            vectors::paste(drawing, clip)
        } else {
            Vec::new()
        }
    }

    fn remove(&self, drawing: &mut Drawing, ids: &[String]) -> bool {
        if tikzcd::is_tikzcd(drawing) {
            return tikzcd::remove_items(drawing, ids);
        }
        vectors::is_vectors(drawing) && vectors::remove(drawing, ids)
    }
}

#[cfg(test)]
mod tests;
