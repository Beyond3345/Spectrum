//! Group edits (2.8's `model.ts`): a selection moved, turned, mirrored and restyled together, and
//! what a marquee takes.

use super::edit::{set, text};
use super::model::{Item, VectorModel, placed};
use crate::format::js_round;
use crate::studios::kit::P;
use serde_json::{Value, json};
use std::collections::HashSet;

/// p ↦ (m[0]x + m[1]y, m[2]x + m[3]y) + t: a move, a turn or a mirror.
struct Affine {
    m: [f64; 4],
    t: P,
}

impl Affine {
    fn apply(&self, p: P) -> P {
        let m = self.m;
        P::new(
            m[0] * p.x + m[1] * p.y + self.t.x,
            m[2] * p.x + m[3] * p.y + self.t.y,
        )
    }
}

fn tidy(n: f64) -> f64 {
    let rounded = js_round(n * 1e6) / 1e6;
    if rounded == 0. || rounded.is_nan() {
        0.
    } else {
        rounded
    }
}

/// What a selection moves: its free points, the free points its items stand on, its notes and
/// lines from equations.
pub(crate) struct Movers {
    pub points: HashSet<String>,
    pub items: HashSet<String>,
}

impl Movers {
    pub fn any(&self) -> bool {
        !self.points.is_empty() || !self.items.is_empty()
    }
}

pub(crate) fn movers_of(model: &VectorModel, ids: &[String]) -> Movers {
    let picked: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut on: HashSet<&str> = picked.clone();
    for item in model.items.iter().filter(|i| picked.contains(i.id())) {
        on.extend(item.points());
    }
    Movers {
        points: model
            .points
            .iter()
            .filter(|p| p.of.is_none() && on.contains(p.id.as_str()))
            .map(|p| p.id.clone())
            .collect(),
        items: model
            .items
            .iter()
            .filter(|i| picked.contains(i.id()) && matches!(i, Item::Text(_) | Item::EqLine(_)))
            .map(|i| i.id().to_owned())
            .collect(),
    }
}

fn xy(value: &Value) -> P {
    P::of(value)
}

/// A selection's free points, notes and lines from equations taken by an affine map (with m a turn
/// or a mirror): ax + by + c = 0 goes to its image, n·p + c = 0 with n = (a, b) becoming
/// (Mn)·p + c − (Mn)·t = 0.
fn transform(model: &mut Value, movers: &Movers, f: &Affine) {
    let number = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).unwrap_or(0.);
    if let Some(points) = model.get_mut("points").and_then(Value::as_array_mut) {
        for p in points
            .iter_mut()
            .filter(|p| movers.points.contains(text(p, "id")))
        {
            let q = f.apply(xy(p));
            set(p, "x", Some(json!(tidy(q.x))));
            set(p, "y", Some(json!(tidy(q.y))));
        }
    }
    if let Some(items) = model.get_mut("items").and_then(Value::as_array_mut) {
        for i in items
            .iter_mut()
            .filter(|i| movers.items.contains(text(i, "id")))
        {
            if text(i, "kind") == "text" {
                let q = f.apply(xy(i));
                set(i, "x", Some(json!(tidy(q.x))));
                set(i, "y", Some(json!(tidy(q.y))));
            } else if text(i, "kind") == "eqline" {
                let turn = Affine {
                    m: f.m,
                    t: P::default(),
                };
                let n = turn.apply(P::new(number(i, "a"), number(i, "b")));
                let c = tidy(number(i, "c") - n.x * f.t.x - n.y * f.t.y);
                set(i, "a", Some(json!(tidy(n.x))));
                set(i, "b", Some(json!(tidy(n.y))));
                set(i, "c", Some(json!(c)));
            }
        }
    }
}

/// The selection moved by d cm. `false`: nothing in it moves.
pub(crate) fn move_ids(model: &mut Value, ids: &[String], d: P) -> bool {
    let Ok(read) = VectorModel::read(model) else {
        return false;
    };
    let movers = movers_of(&read, ids);
    if movers.any() {
        let by = Affine {
            m: [1., 0., 0., 1.],
            t: d,
        };
        transform(model, &movers, &by);
    }
    movers.any()
}

/// The middle of what a selection moves: of its free points and notes, or the point of its line
/// nearest the origin.
fn middle_of(model: &VectorModel, movers: &Movers) -> P {
    let mut spots: Vec<P> = model
        .points
        .iter()
        .filter(|p| movers.points.contains(&p.id))
        .map(super::model::VPoint::at)
        .collect();
    for item in model.items.iter().filter(|i| movers.items.contains(i.id())) {
        match item {
            Item::Text(note) => spots.push(P::new(note.x, note.y)),
            Item::EqLine(l) if l.a != 0. || l.b != 0. => {
                let n2 = l.a.powi(2) + l.b.powi(2);
                spots.push(P::new(-l.a * l.c / n2, -l.b * l.c / n2));
            }
            _ => {}
        }
    }
    if spots.is_empty() {
        return P::default();
    }
    let fold = |pick: fn(&P) -> f64, start: f64, best: fn(f64, f64) -> f64| {
        spots.iter().map(pick).fold(start, best)
    };
    P::new(
        (fold(|p| p.x, f64::INFINITY, f64::min) + fold(|p| p.x, f64::NEG_INFINITY, f64::max)) / 2.,
        (fold(|p| p.y, f64::INFINITY, f64::min) + fold(|p| p.y, f64::NEG_INFINITY, f64::max)) / 2.,
    )
}

/// The selection turned anticlockwise by `degrees` about its middle, as an inclined plane is drawn.
/// ponytail: a selection across panels turns about one middle of their own coordinates
pub(crate) fn turn_ids(model: &mut Value, ids: &[String], degrees: f64) -> bool {
    let Ok(read) = VectorModel::read(model) else {
        return false;
    };
    let movers = movers_of(&read, ids);
    if !movers.any() {
        return false;
    }
    let c = middle_of(&read, &movers);
    let (sin, cos) = (degrees * std::f64::consts::PI / 180.).sin_cos();
    let by = Affine {
        m: [cos, -sin, sin, cos],
        t: P::new(c.x - cos * c.x + sin * c.y, c.y - sin * c.x - cos * c.y),
    };
    transform(model, &movers, &by);
    true
}

/// A side mirrored left to right (x) or top to bottom (y).
fn mirror_side(side: &str, axis: char) -> String {
    let pairs: [(&str, &str); 2] = if axis == 'x' {
        [("left", "right"), ("right", "left")]
    } else {
        [("above", "below"), ("below", "above")]
    };
    // the first of the two words in it, as 2.8's replace takes the first match
    let first = pairs
        .iter()
        .filter_map(|(from, to)| Some((side.find(from)?, *from, *to)))
        .min_by_key(|(at, _, _)| *at);
    match first {
        Some((at, from, to)) => format!("{}{to}{}", &side[..at], &side[at + from.len()..]),
        None => side.to_owned(),
    }
}

/// A label's side mirrored, unless it has none or is beside its arrow.
fn mirror_label(owner: &mut Value, axis: char) {
    let side = text(&owner["label"], "side");
    if !side.is_empty() && side != "beside" {
        owner["label"]["side"] = json!(mirror_side(side, axis));
    }
}

/// The selection mirrored left to right (x) or top to bottom (y) about its middle. The labels of
/// what went with it mirror their sides too, and an angle, an arc or a right-angle mark whose
/// points all went keeps marking its corner.
pub(crate) fn mirror_ids(model: &mut Value, ids: &[String], axis: char) -> bool {
    let Ok(read) = VectorModel::read(model) else {
        return false;
    };
    let movers = movers_of(&read, ids);
    let c = middle_of(&read, &movers);
    let f = if axis == 'x' {
        Affine {
            m: [-1., 0., 0., 1.],
            t: P::new(2. * c.x, 0.),
        }
    } else {
        Affine {
            m: [1., 0., 0., -1.],
            t: P::new(0., 2. * c.y),
        }
    };
    let before = read.resolve();
    transform(model, &movers, &f);
    let Ok(moved) = VectorModel::read(model) else {
        return false;
    };
    let after = moved.resolve();
    // a free point it moved, or a constructed one that followed
    let went: HashSet<&str> = read
        .points
        .iter()
        .filter(|p| movers.points.contains(&p.id) || p.of.is_some())
        .filter(|p| {
            let (Some(was), Some(now)) = (before.get(&p.id), after.get(&p.id)) else {
                return false;
            };
            placed(Some(was)) && f.apply(*was).dist(*now) < 1e-6
        })
        .map(|p| p.id.as_str())
        .collect();
    let picked: HashSet<&str> = ids.iter().map(String::as_str).collect();
    if let Some(points) = model.get_mut("points").and_then(Value::as_array_mut) {
        for p in points.iter_mut().filter(|p| went.contains(text(p, "id"))) {
            if p.get("label").is_some_and(Value::is_object) {
                mirror_label(p, axis);
            }
            let marks = text(&p["of"], "marks");
            if text(&p["of"], "kind") == "ratio" && !marks.is_empty() {
                p["of"]["marks"] = json!(mirror_side(marks, axis));
            }
        }
    }
    let all: HashSet<&str> = read
        .items
        .iter()
        .filter(|i| !i.points().is_empty() && i.points().iter().all(|id| went.contains(id)))
        .map(Item::id)
        .collect();
    if let Some(items) = model.get_mut("items").and_then(Value::as_array_mut) {
        for i in items {
            let whole = all.contains(text(i, "id"));
            let swap = |i: &mut Value, a: &str, b: &str| {
                let (was_a, was_b) = (i[a].clone(), i[b].clone());
                i[a] = was_b;
                i[b] = was_a;
            };
            match text(i, "kind") {
                "angle" if whole => swap(i, "from", "to"),
                "circle" if whole && !text(i, "to").is_empty() => swap(i, "through", "to"),
                "right" if whole => {
                    let flipped = i.get("flip") == Some(&Value::Bool(true));
                    set(i, "flip", (!flipped).then(|| json!(true)));
                }
                "vector" | "segment" | "line" | "highlight" | "eqline"
                    if (whole || picked.contains(text(i, "id")))
                        && i.get("label").is_some_and(Value::is_object) =>
                {
                    mirror_label(i, axis);
                }
                _ => {}
            }
        }
    }
    true
}

/// Each selected thing that takes a colour or a thickness given it (`None`: the Style's, or its
/// own default). `key` is `colour` or `width`.
pub(crate) fn restyle_ids(model: &mut Value, ids: &[String], key: &str, value: Option<&Value>) {
    let picked: HashSet<&str> = ids.iter().map(String::as_str).collect();
    if key == "colour"
        && let Some(points) = model.get_mut("points").and_then(Value::as_array_mut)
    {
        for p in points.iter_mut().filter(|p| picked.contains(text(p, "id"))) {
            set(p, key, value.cloned());
        }
    }
    if let Some(items) = model.get_mut("items").and_then(Value::as_array_mut) {
        for i in items.iter_mut().filter(|i| picked.contains(text(i, "id"))) {
            if key == "colour" || text(i, "kind") != "text" {
                set(i, key, value.cloned());
            }
        }
    }
}

/// Ids of the things inside a box (panel coordinates, its panel's): points, notes, and items whose
/// points all are. The frame's own marquee takes what the scene shows inside it; this is 2.8's, kept
/// to check the edits against.
#[cfg(test)]
pub(crate) fn ids_inside(
    model: &VectorModel,
    panel: &str,
    (min, max): (P, P),
    places: &super::model::Places,
) -> Vec<String> {
    let inside = |p: Option<&P>| {
        placed(p) && p.is_some_and(|p| p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y)
    };
    let in_panel: HashSet<&str> = model
        .points
        .iter()
        .filter(|p| p.panel == panel)
        .map(|p| p.id.as_str())
        .collect();
    let mut out: Vec<String> = model
        .points
        .iter()
        .filter(|p| in_panel.contains(p.id.as_str()) && inside(places.get(&p.id)))
        .map(|p| p.id.clone())
        .collect();
    out.extend(
        model
            .items
            .iter()
            .filter(|i| match i {
                Item::Text(note) => note.panel == panel && inside(Some(&P::new(note.x, note.y))),
                item => {
                    let pts = item.points();
                    !pts.is_empty()
                        && pts
                            .iter()
                            .all(|id| in_panel.contains(id) && inside(places.get(*id)))
                }
            })
            .map(|i| i.id().to_owned()),
    );
    out
}
