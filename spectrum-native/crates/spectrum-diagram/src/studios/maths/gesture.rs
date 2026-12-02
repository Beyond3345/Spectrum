//! What the canvas does to a vector drawing (2.8's `Canvas.tsx`): a tool's click or drag picks
//! the points there (or makes bare ones) and makes its thing, a drag of the selection moves its
//! free points with what's built on them following, and the selection's commands turn it, mirror
//! it or build a construction on the points picked.

use super::canvas::PX_PER_CM;
use super::code::{read_style, styled_vectors};
use super::edit::{
    add_panel, add_point, apply_tool, drop_unused, find_mut, new_axes, new_eq_line, new_id, picks,
    point_near, set,
};
use super::group::{mirror_ids, move_ids, turn_ids};
use super::inspect::{arrangeable, kind_of};
use super::model::{Item, VectorModel, normalised};
use crate::format::Drawing;
use crate::scene::{Gesture, Pt};
use crate::studio::Command;
use crate::studios::kit::P;
use serde_json::{Value, json};

/// How near a click picks a point, in screen pixels at 100 % (2.8's).
const SNAP_PX: f64 = 10.;

/// The panel a place on the canvas is in: the one whose frame it's in or nearest.
fn panel_at(model: &VectorModel, x: f64) -> String {
    let places = model.resolve();
    let gap = |panel: &super::model::Panel| {
        let f = model.frame_of(&panel.id, &places);
        let x = x - panel.shift;
        if x < f.min_x {
            f.min_x - x
        } else if x > f.max_x {
            x - f.max_x
        } else {
            0.
        }
    };
    let mut best: Option<(&super::model::Panel, f64)> = None;
    for panel in &model.panels {
        let d = gap(panel);
        if best.is_none_or(|(_, least)| d < least) {
            best = Some((panel, d));
        }
    }
    best.map_or_else(|| model.first_panel().to_owned(), |(p, _)| p.id.clone())
}

struct Picker {
    model: Value,
    tolerance: f64,
    /// The panel the first pick was in: a picking tool stays in it.
    panel: Option<String>,
    /// The points made for this pick, which go again if it makes nothing.
    made: Vec<String>,
}

impl Picker {
    /// A picking tool's next point, at a place on the canvas: the point there, or a new bare one.
    fn pick(&mut self, at: Pt) -> Option<String> {
        let read = VectorModel::read(&self.model).ok()?;
        let world = P::new(f64::from(at.x), -f64::from(at.y));
        let panel = self
            .panel
            .get_or_insert_with(|| panel_at(&read, world.x))
            .clone();
        let local = P::new(world.x - read.shift_of(&panel), world.y);
        let places = read.resolve();
        if let Some(id) = point_near(&read, &panel, local, self.tolerance, &places) {
            return Some(id);
        }
        let id = add_point(&mut self.model, &panel, local, true);
        self.made.push(id.clone());
        Some(id)
    }
}

fn place(picker: &mut Picker, tool: &str, at: Pt, styled: bool) -> Option<String> {
    let read = VectorModel::read(&picker.model).ok()?;
    let world = P::new(f64::from(at.x), -f64::from(at.y));
    let panel = panel_at(&read, world.x);
    let local = P::new(world.x - read.shift_of(&panel), world.y);
    match tool {
        "point" => {
            // a click on a point that's there makes no second one
            if point_near(&read, &panel, local, picker.tolerance, &read.resolve()).is_some() {
                return None;
            }
            Some(add_point(&mut picker.model, &panel, local, false))
        }
        "text" => {
            let id = new_id(&picker.model, "i");
            let note = json!({ "id": id, "kind": "text", "panel": panel, "x": local.x, "y": local.y, "text": "Text" });
            picker.model.get_mut("items")?.as_array_mut()?.push(note);
            Some(id)
        }
        "axes" => new_axes(&mut picker.model, &panel),
        "eqline" => Some(new_eq_line(&mut picker.model, &panel)),
        "drop" | "dropBoth" => {
            let picked = picker.pick(at)?;
            apply_tool(&mut picker.model, tool, &[picked], styled)
        }
        _ => None,
    }
}

fn draw(picker: &mut Picker, tool: &str, points: &[Pt], styled: bool) -> Option<String> {
    let wanted = picks(tool)?;
    let mut picked: Vec<String> = Vec::new();
    for at in points.iter().take(wanted) {
        let id = picker.pick(*at)?;
        // a polygon closes on its first corner; a click twice on one point is one pick
        if picked.last() != Some(&id) && !(tool == "polygon" && picked.first() == Some(&id)) {
            picked.push(id);
        }
    }
    let made = apply_tool(&mut picker.model, tool, &picked, styled);
    if made.is_none() {
        drop_unused(&mut picker.model, &picker.made);
    }
    made
}

pub(super) fn gesture(drawing: &mut Drawing, gesture: &Gesture) -> Option<Vec<String>> {
    let style = read_style(drawing.style());
    let styled = styled_vectors(drawing.style());
    let mut picker = Picker {
        model: normalised(drawing.model()),
        tolerance: SNAP_PX / (PX_PER_CM * style.scale),
        panel: None,
        made: Vec::new(),
    };
    let selected = match gesture {
        Gesture::Place { tool, at } => vec![place(&mut picker, tool, *at, styled)?],
        Gesture::Draw { tool, points } => vec![draw(&mut picker, tool, points, styled)?],
        Gesture::Move { ids, dx, dy } => {
            let by = P::new(f64::from(*dx), -f64::from(*dy));
            move_ids(&mut picker.model, ids, by).then(|| ids.clone())?
        }
        Gesture::Connect { .. } | Gesture::Reshape { .. } => return None,
    };
    drawing.set_model(picker.model);
    Some(selected)
}

/// The constructions a selection of points alone can be the parents of, by how many they are.
const CONSTRUCTIONS: [(&str, &str); 11] = [
    ("mid", "Midpoint"),
    ("ratio", "Ratio point"),
    ("sum", "Sum u + v"),
    ("diff", "Difference v − u"),
    ("scale", "Scalar multiple"),
    ("foot", "Foot of the perpendicular"),
    ("reflect", "Reflect in the line"),
    ("place", "Translate the vector"),
    ("parallel", "Parallel through the point"),
    ("perp", "Perpendicular through the point"),
    ("meet", "Intersection"),
];

pub(super) fn commands(drawing: &Drawing, selection: &[String]) -> Vec<Command> {
    let command = |id: &str, label: &str, key| Command {
        id: id.to_owned(),
        label: crate::studios::form::words::<spectrum_ui::i18n::diagram::maths::Key>(label)
            .to_owned(),
        key,
    };
    let Ok(model) = VectorModel::read(drawing.model()) else {
        return Vec::new();
    };
    if selection.is_empty() {
        return vec![command("panel", "Add a panel", None)];
    }
    let mut out = Vec::new();
    match kind_of(&model, selection) {
        Some(Item::Link(_)) => out.push(command("reverse", "Reverse", None)),
        Some(Item::Angle(_)) => out.push(command("other", "Other side", None)),
        Some(Item::Circle(circle)) if circle.to.is_some() => {
            out.push(command("other", "Other part", None));
        }
        _ => {}
    }
    if selection.iter().all(|id| model.point(id).is_some()) {
        out.extend(
            CONSTRUCTIONS
                .iter()
                .filter(|(tool, _)| picks(tool) == Some(selection.len()))
                .map(|(tool, label)| command(&format!("make:{tool}"), label, None)),
        );
    }
    if arrangeable(&model, selection) {
        out.extend([
            command("turn:90", "Turn 90°", Some("r")),
            command("turn:45", "Turn 45°", Some("R")),
            command("turn:15", "Turn 15°", None),
            command("mirror:x", "Mirror left to right", Some("x")),
            command("mirror:y", "Mirror top to bottom", Some("y")),
        ]);
    }
    out
}

fn swap(item: &mut Value, a: &str, b: &str) {
    let (was_a, was_b) = (item.get(a).cloned(), item.get(b).cloned());
    set(item, a, was_b);
    set(item, b, was_a);
}

pub(super) fn run(
    drawing: &mut Drawing,
    selection: &[String],
    command: &str,
) -> Option<Vec<String>> {
    let mut model = normalised(drawing.model());
    let (name, argument) = command.split_once(':').unwrap_or((command, ""));
    let selected = match name {
        "panel" => {
            add_panel(&mut model)?;
            Vec::new()
        }
        "turn" => {
            turn_ids(&mut model, selection, argument.parse().ok()?).then(|| selection.to_vec())?
        }
        "mirror" => {
            let axis = argument.chars().next().filter(|c| matches!(c, 'x' | 'y'))?;
            mirror_ids(&mut model, selection, axis).then(|| selection.to_vec())?
        }
        "make" => {
            let styled = styled_vectors(drawing.style());
            vec![apply_tool(&mut model, argument, selection, styled)?]
        }
        "reverse" | "other" => {
            let [id] = selection else {
                return None;
            };
            let item = find_mut(&mut model, "items", id)?;
            let kind = item.get("kind")?.as_str()?.to_owned();
            match (name, kind.as_str()) {
                ("reverse", "vector" | "segment" | "line" | "highlight") => swap(item, "a", "b"),
                // the angle the other way round, the rest of the turn
                ("other", "angle") => swap(item, "from", "to"),
                ("other", "circle") if item.get("to").is_some() => swap(item, "through", "to"),
                _ => return None,
            }
            selection.to_vec()
        }
        _ => return None,
    };
    drawing.set_model(model);
    Some(selected)
}
