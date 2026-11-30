//! The edits that move, turn, mirror and reshape an annotation (2.8's `edit.ts`, its annotation
//! branches).

use super::Annotation;
use crate::draw::P;

/// The middle of the box round the points.
fn middle(points: &[P]) -> P {
    let (mut lo, mut hi) = (
        P::new(f64::INFINITY, f64::INFINITY),
        P::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for p in points {
        lo = P::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = P::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    P::new(f64::midpoint(lo.x, hi.x), f64::midpoint(lo.y, hi.y))
}

/// A handle (`"0"`, `"1"`, … one per point) dragged to `to`; false for a handle it hasn't.
pub fn reshape(a: &mut Annotation, handle: &str, to: P) -> bool {
    match handle
        .parse::<usize>()
        .ok()
        .and_then(|i| a.points.get_mut(i))
    {
        Some(point) => {
            *point = to;
            true
        }
        None => false,
    }
}

/// Moved with the selection.
pub fn moved(a: &mut Annotation, by: P) {
    for p in &mut a.points {
        *p = p.plus(by);
    }
}

/// JavaScript's `Math.round`: halves go up.
fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// Turned by `step_degrees` about its own middle, or about `about` with the rest of the selection,
/// back onto the grid. A box's corners stay a box's corners, so a rectangle turned 45° stays
/// upright; a dimension measured across or up turns to measure up or across.
pub fn turned(a: &mut Annotation, step_degrees: f64, about: Option<P>) {
    let t = step_degrees.to_radians();
    let c = about.unwrap_or_else(|| middle(&a.points));
    for p in &mut a.points {
        let (dx, dy) = (p.x - c.x, p.y - c.y);
        *p = P::new(
            round(c.x + dx * t.cos() - dy * t.sin()),
            round(c.y + dx * t.sin() + dy * t.cos()),
        );
    }
    let quarter = (((step_degrees % 180.) + 180.) % 180. - 90.).abs() < 1e-9;
    if quarter && let Some(along) = &mut a.along {
        if along == "x" { "y" } else { "x" }.clone_into(along);
    }
}

/// Mirrored across (`axis_x`: left to right) or top to bottom, about its own middle so it stays on
/// what it marks, or about `about` with a preset's group. Its bend and loop go the other way, a
/// boundary's hatching stays on the side it was, and a mark's letter goes across the mirror.
pub fn flipped(a: &mut Annotation, axis_x: bool, about: Option<P>) {
    let c = about.unwrap_or_else(|| middle(&a.points));
    for p in &mut a.points {
        *p = if axis_x {
            P::new(2. * c.x - p.x, p.y)
        } else {
            P::new(p.x, 2. * c.y - p.y)
        };
    }
    if let Some(bend) = a.bend.filter(|b| *b != 0.) {
        a.bend = Some(-bend);
    }
    if let Some(way) = a.loop_.as_mut().filter(|l| !l.is_empty()) {
        if way == "cw" { "ccw" } else { "cw" }.clone_into(way);
    }
    if a.shape == "boundary" {
        a.hatch = if a.hatch.is_some() {
            None
        } else {
            Some("left".into())
        };
    }
    if a.shape == "mark" {
        let mirrored = match (axis_x, a.place.as_deref().unwrap_or("right")) {
            (true, "right") => Some(Some("left")),
            (true, "left") => Some(None),
            (false, "above") => Some(Some("below")),
            (false, "below") => Some(Some("above")),
            _ => None,
        };
        if let Some(place) = mirrored {
            a.place = place.map(str::to_owned);
        }
    }
}
