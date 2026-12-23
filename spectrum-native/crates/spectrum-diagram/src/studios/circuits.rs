//! The Circuits studio (Blueprint 9A; 2.8's `circuitikz` mode): circuitikz parts on a 0.25 cm
//! grid, wires that hold on to pins, junction dots, labels, values, voltages and currents, logic
//! gates, MU Style, and the other symbol sets (general drawing) with Annotate over them.

mod canvas;
mod code;
mod edit;
mod geometry;
mod gestures;
mod inspect;
mod labels;
mod model;
mod parse;
mod style;
mod subcircuits;
mod typst;

use crate::draw::annotate;
use crate::draw::symbols::{SymbolKind, SymbolRequest, SymbolStore};
use crate::format::{DiagramCode, DiagramLanguage, Drawing};
use crate::i18n::{t, words};
use crate::scene::{Gesture, Scene};
use crate::studio::{
    CodeContext, Command, ComposerDefaults, DrawnSheet, Field, FieldKind, FieldValue, Inspector,
    PaletteGroup, ParseError, Parsed, Part, RawBlock, SETS_FOLD, Sheet, Studio, StudioError,
    StudioId, Tool, ToolKind,
};
use canvas::Shapes;
use geometry::PartShape;
use model::{CataloguePart, CircuitModel, Element, PartKind, catalogue, part, variant_key};
use serde_json::{Map, Value, json};
use spectrum_core::settings::AppSettings;
use spectrum_ui::i18n::diagram::circuits::Key as K;
use std::collections::HashSet;
use std::sync::RwLock;
use style::CircuitStyle;

/// What Settings › Diagram composer says of the parts list.
#[derive(Default)]
struct Prefs {
    /// University styles switched off: their parts aren't listed.
    styles_off: Vec<String>,
    /// Symbols from other packages: a drawing may add other sets to its own.
    mix_sets: bool,
}

/// The Circuits studio: one for the app, its drawn symbols shared by every circuit open.
#[derive(Default)]
pub struct Circuits {
    symbols: SymbolStore,
    prefs: RwLock<Prefs>,
}

/// The sets circuitikz's catalogue is split into, with what the Symbol sets rows call each.
const SET_LABELS: [(&str, &str); 8] = [
    ("circuitikz", "Circuit symbols"),
    ("circuitikz-logic", "Logic gates"),
    ("circuitikz-mech", "Springs, dampers and masses"),
    ("spx-mech", "Mechanical supports"),
    ("spx-flow", "Flowchart shapes"),
    ("spx-geom", "Points and marks"),
    ("spx-fluid", "Fluid mechanics"),
    ("spx-mat", "Construction materials"),
];

fn read(drawing: &Drawing) -> Result<CircuitModel, StudioError> {
    CircuitModel::read(drawing.model()).map_err(StudioError::Model)
}

fn style_of(drawing: &Drawing) -> CircuitStyle {
    CircuitStyle::read(drawing.style())
}

/// The sets whose parts a drawing lists: the ones it records, the ones it has parts from, and for
/// a General drawing from before 2.5 the sets added since.
fn listed_sets(drawing: &Drawing, model: &CircuitModel) -> Vec<String> {
    let mut sets = drawing.sets();
    for set in model.sets_in_use(&sets) {
        if !sets.contains(&set) {
            sets.push(set);
        }
    }
    model::with_later_sets(&sets)
}

fn request(part: &CataloguePart, options: &[String]) -> SymbolRequest {
    let mut sorted = options.to_vec();
    sorted.sort_unstable();
    SymbolRequest {
        id: variant_key(&part.id, options),
        tikz: part.tikz.clone(),
        kind: match (part.set.is_some(), part.kind) {
            (true, _) => SymbolKind::Pic,
            (false, PartKind::Path) => SymbolKind::Path,
            (false, PartKind::Node) => SymbolKind::Node,
        },
        options: sorted,
        pins: part.pins.clone(),
    }
}

impl Circuits {
    pub fn new() -> Self {
        Self::default()
    }

    fn shapes<'a>(&'a self, style: &CircuitStyle) -> Shapes<'a> {
        Shapes::new(style, &self.symbols)
    }

    /// Changes the model and tidies it: ends that landed on a pin take hold, the dots are worked
    /// out again. `None` when `change` changes nothing.
    fn edit<R>(
        &self,
        drawing: &mut Drawing,
        change: impl FnOnce(&mut CircuitModel, &dyn Fn(&str, &[String]) -> PartShape) -> Option<R>,
    ) -> Option<R> {
        let mut model = read(drawing).ok()?;
        let style = style_of(drawing);
        let shapes = self.shapes(&style);
        let shape_of = |kind: &str, options: &[String]| shapes.shape(kind, options);
        let before = model.clone();
        let done = change(&mut model, &shape_of)?;
        if model == before {
            return None;
        }
        drawing.set_model(model.to_value());
        Some(done)
    }
}

impl Studio for Circuits {
    fn id(&self) -> StudioId {
        StudioId::Circuits
    }

    fn output(&self, drawing: &Drawing) -> &'static str {
        if drawing.language() == DiagramLanguage::Typst {
            "Typst (Zap)"
        } else {
            "CircuiTikZ"
        }
    }

    fn draws(&self, drawing: &Drawing) -> bool {
        read(drawing).is_ok()
            && match drawing.language() {
                DiagramLanguage::Tikz => drawing.pkg() == Some("circuitikz"),
                // a Typst drawing is a circuit's when its model is one, not a flowchart's
                DiagramLanguage::Typst => {
                    drawing.model().get("elements").is_some_and(Value::is_array)
                }
                DiagramLanguage::Mermaid => false,
            }
    }

    fn empty_model(&self, mode: &str) -> Option<Value> {
        (mode == "circuitikz").then(|| json!({ "elements": [], "junctions": [] }))
    }

    fn new_style(&self, defaults: &ComposerDefaults, _: &str, _: &Value) -> Map<String, Value> {
        let mut style = Map::new();
        style.insert("siUnits".into(), defaults.si_units.into());
        style
    }

    /// 2.8's rules for a circuit (`fileFormat.ts`).
    fn version(&self, drawing: &Drawing) -> u8 {
        let Ok(model) = read(drawing) else { return 1 };
        let set = |key: &str| {
            drawing
                .style()
                .get(key)
                .and_then(Value::as_str)
                .is_some_and(|v| !v.is_empty())
        };
        let from = |sets: &[&str]| {
            model.elements.iter().any(|el| {
                el.catalogue()
                    .and_then(|p| p.set.as_deref())
                    .is_some_and(|set| sets.contains(&set))
            })
        };
        let annotated = model.elements.iter().any(|el| match el {
            Element::Annotation(_) => true,
            Element::Wire(wire) => wire.currents.is_some() || wire.flows.is_some(),
            Element::Node(node) => {
                node.bold || node.italic || node.colour.is_some() || node.font.is_some()
            }
            Element::Path(_) | Element::SubCircuit(_) => false,
        });
        if model.uses_sets_of_2_5() || model.annotations().any(annotate::uses_2_5) {
            5
        } else if annotated {
            4
        } else if set("logic") || set("notSymbol") || from(&["spx-flow", "spx-geom"]) {
            3
        } else if model.uses_newer_parts() {
            2
        } else {
            1
        }
    }

    fn to_code(
        &self,
        drawing: &Drawing,
        raw: &[RawBlock],
        context: &CodeContext,
    ) -> Result<DiagramCode, StudioError> {
        if drawing.language() == DiagramLanguage::Typst {
            return typst::code(&read(drawing)?, raw, &context.typst_version);
        }
        Ok(code::circuit_code(&read(drawing)?, style_of(drawing), raw))
    }

    fn parse(
        &self,
        picture: &str,
        language: DiagramLanguage,
        current: Option<&Drawing>,
    ) -> Result<Parsed, ParseError> {
        match language {
            DiagramLanguage::Tikz => {
                let current = current.and_then(|d| Some((read(d).ok()?, style_of(d))));
                parse::parse(
                    picture,
                    current.as_ref().map(|(model, style)| (model, style)),
                )
            }
            DiagramLanguage::Typst => {
                let model = current.and_then(|d| read(d).ok());
                typst::parse(picture, model.as_ref())
            }
            DiagramLanguage::Mermaid => Err(ParseError::new(t(K::NotMermaid))),
        }
    }

    fn recognises(&self, picture: &str, language: DiagramLanguage) -> Option<&'static str> {
        match language {
            DiagramLanguage::Tikz => parse::looks_like_a_circuit(picture).then_some("circuitikz"),
            DiagramLanguage::Typst => typst::looks_like_zap(picture).then_some("zap"),
            DiagramLanguage::Mermaid => None,
        }
    }

    /// The symbols for the drawing's style: each of its sets' whole catalogue first (the parts
    /// list shows them), then any option variants the drawing uses. A Typst drawing is drawn by
    /// Zap, not circuitikz, so it asks TeX for none.
    fn sheets(&self, drawing: &Drawing) -> Vec<Sheet> {
        if drawing.language() == DiagramLanguage::Typst {
            return Vec::new();
        }
        let Ok(model) = read(drawing) else {
            return Vec::new();
        };
        let options = style_of(drawing).symbol_options();
        let sets = listed_sets(drawing, &model);
        let listed = |p: &CataloguePart| match p.set.as_deref() {
            Some(set) => sets.iter().any(|s| s == set),
            None => true,
        };
        let mut sheets = Vec::new();
        // a set at a time, so one that TeX can't draw leaves the others drawn
        let mut by_set: Vec<(&str, Vec<SymbolRequest>)> = Vec::new();
        for part in catalogue().iter().filter(|p| p.draws_symbol() && listed(p)) {
            let set = part.set.as_deref().unwrap_or("circuitikz");
            match by_set.iter_mut().find(|(s, _)| *s == set) {
                Some((_, parts)) => parts.push(request(part, &[])),
                None => by_set.push((set, vec![request(part, &[])])),
            }
        }
        for (_, parts) in &by_set {
            sheets.extend(self.symbols.sheets(&options, parts));
        }
        let mut variants: Vec<SymbolRequest> = model
            .elements
            .iter()
            .filter(|el| !el.options().is_empty())
            .filter_map(|el| {
                Some(request(
                    el.catalogue().filter(|p| p.draws_symbol())?,
                    el.options(),
                ))
            })
            .collect();
        variants.sort_by(|a, b| a.id.cmp(&b.id));
        variants.dedup_by(|a, b| a.id == b.id);
        sheets.extend(self.symbols.sheets(&options, &variants));
        sheets
    }

    fn sheet_drawn(&self, key: &str, sheet: Result<&DrawnSheet, &str>) {
        self.symbols.drawn(key, sheet);
    }

    fn sheets_failed(&self, drawing: &Drawing) -> Option<String> {
        let model = read(drawing).ok()?;
        let options = style_of(drawing).symbol_options();
        model.elements.iter().find_map(|el| {
            let part = el.catalogue().filter(|p| p.draws_symbol())?;
            let id = request(part, el.options()).id;
            self.symbols.failure(&options, &id)
        })
    }

    fn retry_sheets(&self) {
        self.symbols.retry();
    }

    fn scene(&self, drawing: &Drawing) -> Scene {
        let Ok(model) = read(drawing) else {
            return Scene::default();
        };
        let style = style_of(drawing);
        canvas::scene(&model, &style, &self.shapes(&style))
    }

    fn tools(&self, _: usize) -> Vec<Tool> {
        vec![
            Tool {
                id: "select".into(),
                label: t(K::ToolSelect).into(),
                key: None,
                kind: ToolKind::Select,
            },
            Tool {
                id: "wire".into(),
                label: t(K::ToolWire).into(),
                key: Some("diagramWire"),
                kind: ToolKind::Trace,
            },
        ]
    }

    fn palette(&self, drawing: &Drawing, _: usize) -> Vec<PaletteGroup> {
        let Ok(model) = read(drawing) else {
            return Vec::new();
        };
        let style = style_of(drawing);
        let shapes = self.shapes(&style);
        let sets = listed_sets(drawing, &model);
        let styles_off = self
            .prefs
            .read()
            .map(|p| p.styles_off.clone())
            .unwrap_or_default();
        let mut groups: Vec<PaletteGroup> = Vec::new();
        // the drawing's own reusable blocks, the pieces a circuit is built from
        let blocks: Vec<Part> = model
            .subcircuits
            .iter()
            .map(|def| Part {
                tool: format!("part:subcircuit:{}", def.name),
                label: def.title().to_owned(),
                glyph: Vec::new(),
                aliases: vec![def.name.clone()],
            })
            .collect();
        if !blocks.is_empty() {
            groups.push(PaletteGroup {
                label: t(K::SubCircuits).into(),
                parts: blocks,
            });
        }
        for part in model::rail_parts("", &sets, &styles_off) {
            let tile = Part {
                tool: format!("part:{}", part.id),
                label: words::<K>(&part.label).to_owned(),
                glyph: canvas::glyph(&shapes, part),
                // the English name finds it in any language
                aliases: [part.tikz.clone(), part.label.clone()]
                    .into_iter()
                    .chain(part.aliases.iter().cloned())
                    .collect(),
            };
            let group = words::<K>(&part.group);
            match groups.iter_mut().find(|g| g.label == group) {
                Some(found) => found.parts.push(tile),
                None => groups.push(PaletteGroup {
                    label: group.to_owned(),
                    parts: vec![tile],
                }),
            }
        }
        // Zap's code has no annotations: one placed there would be gone when the code is read again
        if drawing.language() != DiagramLanguage::Typst {
            groups.extend(annotate::palette(&sets));
        }
        groups
    }

    fn tool_kind(&self, tool: &str) -> Option<ToolKind> {
        if tool.starts_with("part:subcircuit:") {
            return Some(ToolKind::Place);
        }
        match part(tool.strip_prefix("part:").unwrap_or_default()) {
            // dragged to set its length; a click puts one 2 cm long down
            Some(part) if part.kind == PartKind::Path => Some(ToolKind::Draw),
            Some(_) => Some(ToolKind::Place),
            None => annotate::tool_kind(tool),
        }
    }

    fn commands(&self, drawing: &Drawing, selection: &[String]) -> Vec<Command> {
        let Ok(model) = read(drawing) else {
            return Vec::new();
        };
        let picked: Vec<&Element> = selection.iter().filter_map(|id| model.find(id)).collect();
        let mut commands: Vec<Command> = Vec::new();
        // a block of parts and wires the drawing can name and place again
        if picked.iter().any(|el| {
            matches!(
                el,
                Element::Path(_) | Element::Node(_) | Element::Wire(_) | Element::SubCircuit(_)
            )
        }) {
            commands.push(Command {
                id: "group".into(),
                label: t(K::MakeSubCircuit).into(),
                key: Some("g"),
            });
        }
        if picked.iter().any(|el| el.sub_circuit().is_some()) {
            commands.push(Command {
                id: "expand".into(),
                label: t(K::ExpandSubCircuit).into(),
                key: None,
            });
        }
        let turns = picked.iter().any(|el| !matches!(el, Element::Wire(_)));
        if turns {
            commands.extend(
                [
                    ("turn", t(K::Turn), "r"),
                    ("turn45", t(K::Turn45), "R"),
                    ("flipx", t(K::Flip), "x"),
                    ("flipy", t(K::FlipUpDown), "y"),
                ]
                .into_iter()
                .map(|(id, label, key)| Command {
                    id: id.into(),
                    label: label.into(),
                    key: Some(key),
                }),
            );
        }
        commands
    }

    fn run(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        command: &str,
    ) -> Option<Vec<String>> {
        let ids: HashSet<&str> = selection.iter().map(String::as_str).collect();
        self.edit(drawing, |model, shape_of| {
            match command {
                "turn" => edit::rotate(model, &ids, 90., shape_of),
                "turn45" => edit::rotate(model, &ids, 45., shape_of),
                "flipx" => edit::flip(model, &ids, true),
                "flipy" => edit::flip(model, &ids, false),
                "group" => {
                    return subcircuits::group(model, &ids, shape_of).map(|id| vec![id]);
                }
                "expand" => return subcircuits::expand(model, &ids, shape_of),
                // a drag has ended: what it dropped on a pin takes hold of it
                "settle" => {}
                _ => return None,
            }
            edit::tidy(model, shape_of);
            Some(selection.to_vec())
        })
    }

    fn gesture(&self, drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
        self.edit(drawing, |model, shape_of| {
            gestures::apply(model, shape_of, gesture)
        })
    }

    fn inspector(&self, drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
        let model = read(drawing).ok()?;
        let style = style_of(drawing);
        let shapes = self.shapes(&style);
        let shape_of = |kind: &str, options: &[String]| shapes.shape(kind, options);
        inspect::inspector(&model, &style, &shape_of, selection)
    }

    fn set_field(
        &self,
        drawing: &mut Drawing,
        selection: &[String],
        field: &str,
        value: &FieldValue,
    ) -> bool {
        let style = style_of(drawing);
        self.edit(drawing, |model, shape_of| {
            let set = inspect::set_field(model, &style, selection, field, value);
            edit::tidy(model, shape_of);
            set.then_some(())
        })
        .is_some()
    }

    fn sets_in_use(&self, drawing: &Drawing) -> Vec<String> {
        read(drawing)
            .map(|model| model.sets_in_use(&drawing.sets()))
            .unwrap_or_default()
    }

    fn style_fields(&self, drawing: &Drawing) -> Vec<Field> {
        // Zap's look isn't circuitikz's: a Typst drawing has none of these choices
        if drawing.language() == DiagramLanguage::Typst {
            return Vec::new();
        }
        let mut rows = style::style_fields(&style_of(drawing));
        let Ok(model) = read(drawing) else {
            return rows;
        };
        // the drawing's symbol sets, the ones it has parts from staying on: circuitikz's kinds
        // for every drawing, the other packages' when Settings allows them or it has one already
        let mixing = self.prefs.read().is_ok_and(|p| p.mix_sets);
        let listed = listed_sets(drawing, &model);
        let others = mixing || listed.iter().any(|set| set.starts_with("spx-"));
        rows.extend(
            SET_LABELS
                .iter()
                .filter(|(id, _)| others || !id.starts_with("spx-"))
                .map(|(id, label)| Field {
                    id: format!("set:{id}"),
                    label: words::<K>(label).to_owned(),
                    kind: FieldKind::Toggle,
                    value: FieldValue::On(listed.iter().any(|s| s == id)),
                    fold: Some(SETS_FOLD),
                }),
        );
        rows
    }

    fn set_style(&self, drawing: &mut Drawing, field: &str, value: &FieldValue) -> bool {
        if drawing.language() == DiagramLanguage::Typst {
            return false;
        }
        if let (Some(set), FieldValue::On(on)) = (field.strip_prefix("set:"), value) {
            let Ok(model) = read(drawing) else {
                return false;
            };
            let mut sets = drawing.sets();
            let mixing = self.prefs.read().is_ok_and(|p| p.mix_sets);
            let known = SET_LABELS.iter().any(|(id, _)| *id == set)
                && (mixing || !set.starts_with("spx-") || !on);
            // a set the drawing has parts from can't be taken away
            let in_use = model.sets_in_use(&sets).iter().any(|s| s == set);
            if !known || (!on && in_use) || sets.iter().any(|s| s == set) == *on {
                return false;
            }
            if *on {
                // the drawing's own kind is recorded with the first set added to it
                for own in model.sets_in_use(&sets) {
                    if !sets.contains(&own) {
                        sets.push(own);
                    }
                }
                sets.push(set.to_owned());
            } else {
                sets.retain(|s| s != set);
            }
            drawing.set_sets(&sets);
            return true;
        }
        match style::with_field(&style_of(drawing), field, value) {
            Some(style) if &style != drawing.style() => {
                drawing.set_style(style);
                true
            }
            _ => false,
        }
    }

    fn copy(&self, drawing: &Drawing, ids: &[String]) -> Option<Value> {
        let model = read(drawing).ok()?;
        let style = style_of(drawing);
        let shapes = self.shapes(&style);
        let shape_of = |kind: &str, options: &[String]| shapes.shape(kind, options);
        let picked: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let items = edit::copy(&model, &picked, &shape_of);
        let clip = subcircuits::Clip::new(&model, items);
        (!clip.elements.is_empty()).then(|| serde_json::to_value(clip).unwrap_or(Value::Null))
    }

    fn paste(&self, drawing: &mut Drawing, clip: &Value) -> Vec<String> {
        let Ok(items) = serde_json::from_value::<subcircuits::Clip>(clip.clone()) else {
            return Vec::new();
        };
        self.edit(drawing, |model, shape_of| {
            let items = items.onto(model);
            let ids = edit::paste(model, &items, crate::draw::P::new(2., -2.));
            edit::tidy(model, shape_of);
            Some(ids)
        })
        .unwrap_or_default()
    }

    fn remove(&self, drawing: &mut Drawing, ids: &[String]) -> bool {
        let picked: HashSet<&str> = ids.iter().map(String::as_str).collect();
        self.edit(drawing, |model, shape_of| {
            let blocks = subcircuits::placed_blocks(model);
            edit::remove(model, &picked, shape_of);
            subcircuits::forget_unplaced(model, blocks);
            edit::tidy(model, shape_of);
            Some(())
        })
        .is_some()
    }

    fn use_settings(&self, settings: &AppSettings) {
        if let Ok(mut prefs) = self.prefs.write() {
            prefs.styles_off.clone_from(&settings.composer_styles_off);
            prefs.mix_sets = settings.composer_mix_sets;
        }
    }
}

#[cfg(test)]
mod tests;
