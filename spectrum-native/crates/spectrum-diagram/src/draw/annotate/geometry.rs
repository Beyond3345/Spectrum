//! The geometry the code and the canvas share (2.8's `annotate.ts`): a box's middle, a loop's
//! arrowhead, a boundary's hatching, a dimension's lines and where text goes beside a point.

#![allow(
    clippy::many_single_char_names,
    reason = "points and ways named as 2.8's geometry names them: p, q, u, n"
)]

use super::Annotation;
use crate::draw::{GRID_CM, P};
use crate::studios::kit::label_tex;

/// a rectangle's rounded corners, cm
pub(crate) const ROUNDED_CM: f64 = 0.25;
/// a loop current's arrowhead: half the short line it tips, cm
const LOOP_HALF_CM: f64 = 0.15;
/// a boundary's hatching: strokes 0.2 cm long and 0.2 cm apart at 45°, as the mechanics set's
/// ground
pub(crate) const HATCH_CM: f64 = 0.2;
/// a dimension's extension lines start this far from what they measure, and go this far past its
/// line, cm
pub(crate) const DIMENSION_GAP_CM: f64 = 0.05;
pub(crate) const DIMENSION_OVER_CM: f64 = 0.1;
/// a mark's cross, half its width, cm
pub(crate) const MARK_CROSS_CM: f64 = 0.08;
/// the ▽ mark's triangle (half its width and its height) and the two lines under it (their depth
/// and half width), cm
pub(crate) const SURFACE_HALF_CM: f64 = 0.15;
pub(crate) const SURFACE_HIGH_CM: f64 = 0.26;
pub(crate) const SURFACE_LINES_CM: [(f64, f64); 2] = [(0.07, 0.15), (0.14, 0.08)];

/// A tip's length in cm, by its size: small, medium, large.
pub(crate) fn head_cm(size: Option<&str>) -> f64 {
    match size {
        Some("small") => 0.15,
        Some("large") => 0.3,
        _ => 0.2,
    }
}

/// A mark's dot radius in pt, by its width, as the code writes it.
pub(crate) fn mark_pt(width: Option<&str>) -> &'static str {
    match width {
        Some("semithick") => "1.2",
        Some("thick") => "1.5",
        Some("very thick") => "2",
        _ => "1",
    }
}

pub(crate) fn first(a: &Annotation) -> P {
    a.points.first().copied().unwrap_or_default()
}

/// A box's centre and half sizes, from its two corners.
pub(crate) fn boxed(a: &Annotation) -> (P, f64, f64) {
    let p = first(a);
    let q = a.points.get(1).copied().unwrap_or(p);
    let c = P::new(f64::midpoint(p.x, q.x), f64::midpoint(p.y, q.y));
    (c, (q.x - p.x).abs() / 2., (q.y - p.y).abs() / 2.)
}

/// A loop current's arrowhead: the short line it tips, on the box's right side, down for
/// clockwise.
pub(crate) fn loop_line(a: &Annotation) -> (P, P) {
    let (c, rx, _) = boxed(a);
    let sign = if a.loop_.as_deref() == Some("ccw") {
        -1.
    } else {
        1.
    };
    let h = LOOP_HALF_CM / GRID_CM * sign;
    (P::new(c.x + rx, c.y + h), P::new(c.x + rx, c.y - h))
}

fn dot(p: P, q: P) -> f64 {
    p.x * q.x + p.y * q.y
}

fn along(p: P, d: P, s: f64) -> P {
    P::new(p.x + d.x * s, p.y + d.y * s)
}

pub(crate) fn unit(d: P) -> P {
    let len = d.x.hypot(d.y);
    if len > 0. {
        P::new(d.x / len, d.y / len)
    } else {
        P::new(1., 0.)
    }
}

/// JavaScript's `Math.sign(v) || 1`.
fn sign_or_one(v: f64) -> f64 {
    if v < 0. { -1. } else { 1. }
}

/// A way snapped to the eight compass points TikZ's anchors name: within 22.5° of an axis is along
/// it.
pub(crate) fn compass(d: P) -> P {
    let u = unit(d);
    let snap = |v: f64| if v.abs() > 0.38 { v.signum() } else { 0. };
    P::new(snap(u.x), snap(u.y))
}

/// The TikZ anchor that puts a node on that side of its point: up and left is south east.
pub(crate) fn anchor_for(dir: P) -> &'static str {
    let vertical = if dir.y > 0. {
        "south"
    } else if dir.y < 0. {
        "north"
    } else {
        ""
    };
    let across = if dir.x > 0. {
        "west"
    } else if dir.x < 0. {
        "east"
    } else {
        ""
    };
    match (vertical, across) {
        ("", "") => "center",
        ("south", "west") => "south west",
        ("south", "east") => "south east",
        ("north", "west") => "north west",
        ("north", "east") => "north east",
        (v, "") => v,
        (_, h) => h,
    }
}

/// Where a mark's letter goes, as TikZ's `node[right]` and the others put it.
pub(crate) fn place_way(place: Option<&str>) -> P {
    match place {
        Some("left") => P::new(-1., 0.),
        Some("above") => P::new(0., 1.),
        Some("below") => P::new(0., -1.),
        _ => P::new(1., 0.),
    }
}

/// One boundary segment: its start, its angle in degrees, and its strokes' start and end.
pub(crate) struct HatchSegment {
    pub p: P,
    pub angle: f64,
    pub strokes: Vec<(P, P)>,
}

/// Each boundary segment's hatching.
pub(crate) fn hatch_segments(a: &Annotation) -> Vec<HatchSegment> {
    let step = HATCH_CM / GRID_CM;
    a.points
        .windows(2)
        .map(|pair| {
            let (p, q) = (pair[0], pair[1]);
            let length = p.distance(q);
            let u = unit(q.minus(p));
            let side = if a.hatch.as_deref() == Some("left") {
                P::new(-u.y, u.x)
            } else {
                P::new(u.y, -u.x)
            };
            let lean = P::new((side.x - u.x) * step, (side.y - u.y) * step);
            let count = ((length * GRID_CM) / HATCH_CM + 1e-6).floor();
            let mut strokes = Vec::new();
            let mut k = 1.;
            while k <= count {
                let from = along(p, u, k * step);
                strokes.push((from, from.plus(lean)));
                k += 1.;
            }
            HatchSegment {
                p,
                // as 2.8 works it out, so the code's rounding is the same
                angle: (q.y - p.y).atan2(q.x - p.x) * 180. / std::f64::consts::PI,
                strokes,
            }
        })
        .collect()
}

/// A dimension: its line's two ends (through its third point, across the way it measures), its
/// extension lines, its line's middle and the way out from what it measures, where its text goes.
pub(crate) struct Dimension {
    pub ends: [P; 2],
    pub extensions: Vec<(P, P)>,
    pub mid: P,
    pub out: P,
}

/// Measured along the line between its points, across (`x`) or up (`y`).
pub(crate) fn dimension(a: &Annotation) -> Dimension {
    let p = first(a);
    let q = a.points.get(1).copied().unwrap_or(p);
    let u = match a.along.as_deref() {
        Some("x") => P::new(sign_or_one(q.x - p.x), 0.),
        Some("y") => P::new(0., sign_or_one(q.y - p.y)),
        _ => unit(q.minus(p)),
    };
    let n = P::new(-u.y, u.x);
    let c = dot(n, a.points.get(2).copied().unwrap_or(p));
    let ends = [p, q].map(|e| along(e, n, c - dot(n, e)));
    let (gap, over) = (DIMENSION_GAP_CM / GRID_CM, DIMENSION_OVER_CM / GRID_CM);
    let extensions = [p, q]
        .iter()
        .zip(ends)
        .filter_map(|(e, end)| {
            let d = c - dot(n, *e);
            (d.abs() > gap + 1e-6).then(|| {
                let s = d.signum();
                (along(*e, n, s * gap), along(end, n, s * over))
            })
        })
        .collect();
    let out = sign_or_one(c - f64::midpoint(dot(n, p), dot(n, q)));
    Dimension {
        ends,
        extensions,
        mid: along(ends[0], ends[1].minus(ends[0]), 0.5),
        out: P::new(n.x * out, n.y * out),
    }
}

/// A leader's text: where it sits, and the way from its point to the text.
pub(crate) fn leader_way(a: &Annotation) -> P {
    let p = first(a);
    compass(p.minus(a.points.get(1).copied().unwrap_or(p)))
}

/// A dimension's or mark's text: maths, unless it has a space (2 m) or its own `$…$`.
pub(crate) fn maths_unless_words(text: &str) -> String {
    let trimmed = label_tex(text.trim());
    if trimmed.contains('$') || trimmed.contains(char::is_whitespace) {
        trimmed
    } else {
        format!("${trimmed}$")
    }
}
