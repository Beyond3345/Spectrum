//! The Venn diagram's geometry (2.8's `form/venn.ts`): the circles in cm, the arcs that bound each
//! region of exactly the sets in a mask, the frame round the drawing, and where a region's text
//! sits clear of the circles, the frame and the set names.

#![allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::manual_midpoint,
    reason = "the formulae keep the letters and the arithmetic 2.8's code gives them"
)]

use crate::studios::kit::labels::{
    Anchor, Label, LabelBox, ShapeItem, anchor_for, place_labels, shapes_of, text_box,
};
use crate::studios::kit::{P, js_atan2, js_hypot, num, to_fixed};
use std::f64::consts::PI;

/// Every circle's radius, in cm.
pub(crate) const R: f64 = 1.5;

/// 2.8's label spacing measures text at `\footnotesize`; Venn's is `\normalsize`, 10 pt to 8, so it
/// works on the drawing shrunk by this.
pub(crate) const SIZE: f64 = 1.25;

/// A circle of the drawing, in cm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Circle {
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

impl Circle {
    /// The point on the circle at `deg`, anticlockwise from due east.
    pub(crate) fn at(self, deg: f64) -> P {
        let t = (deg * PI) / 180.;
        P::new(self.x + self.r * t.cos(), self.y + self.r * t.sin())
    }
}

/// The circles, in cm: two side by side, or three in a triangle, the third below.
pub(crate) fn circles_of(sets: usize) -> Vec<Circle> {
    if sets == 2 {
        return vec![
            Circle {
                x: -0.9,
                y: 0.,
                r: R,
            },
            Circle {
                x: 0.9,
                y: 0.,
                r: R,
            },
        ];
    }
    [150., 30., 270.]
        .into_iter()
        .map(|deg| {
            let t = (deg * PI) / 180.;
            Circle {
                x: t.cos(),
                y: t.sin(),
                r: R,
            }
        })
        .collect()
}

/// Which circles a point is in, as bits: 1 the first, 2 the second, 4 the third.
pub(crate) fn mask_of(circles: &[Circle], p: P) -> u32 {
    circles
        .iter()
        .enumerate()
        .filter(|(_, c)| js_hypot(p.x - c.x, p.y - c.y) < c.r)
        .fold(0, |mask, (i, _)| mask | (1 << i))
}

/// An arc of circle `c` from angle `a` to `b` in degrees: anticlockwise when `b > a`, clockwise
/// when `b < a`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Arc {
    pub c: usize,
    pub a: f64,
    pub b: f64,
}

/// Where circle `i` meets the others, as its angles in degrees.
fn crossings(circles: &[Circle], i: usize) -> Vec<f64> {
    let c = circles[i];
    let mut out = Vec::new();
    for (j, o) in circles.iter().enumerate() {
        let d = js_hypot(o.x - c.x, o.y - c.y);
        if j == i || d >= c.r + o.r || d <= (c.r - o.r).abs() {
            continue;
        }
        let towards = js_atan2(o.y - c.y, o.x - c.x);
        let spread = ((c.r * c.r + d * d - o.r * o.r) / (2. * c.r * d)).acos();
        for t in [towards - spread, towards + spread] {
            let deg = (t * 180.) / PI;
            out.push(((deg % 360.) + 360.) % 360.);
        }
    }
    out
}

/// The boundary of the region whose points are in exactly the circles of `mask`, as closed loops of
/// arcs, each going round with the region on its left: anticlockwise along a circle it's inside,
/// clockwise along one it's outside.
pub(crate) fn region_loops(circles: &[Circle], mask: u32) -> Vec<Vec<Arc>> {
    let mut arcs: Vec<Arc> = Vec::new();
    for (i, c) in circles.iter().enumerate() {
        let mut cuts: Vec<f64> = crossings(circles, i)
            .into_iter()
            .map(|t| to_fixed(t, 9))
            .collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        let pieces: Vec<(f64, f64)> = if cuts.is_empty() {
            vec![(0., 360.)]
        } else {
            (0..cuts.len())
                .map(|k| (cuts[k], cuts.get(k + 1).copied().unwrap_or(cuts[0] + 360.)))
                .collect()
        };
        for (a, b) in pieces {
            // the other circles this arc is inside of, by its middle
            let others = mask_of(circles, c.at((a + b) / 2.)) & !(1 << i);
            if others == mask & !(1 << i) {
                arcs.push(if mask & (1 << i) != 0 {
                    Arc { c: i, a, b }
                } else {
                    Arc { c: i, a: b, b: a }
                });
            }
        }
    }
    // joined end to start into loops
    let mut loops: Vec<Vec<Arc>> = Vec::new();
    let mut left = arcs;
    while !left.is_empty() {
        let mut done = vec![left.remove(0)];
        while let Some(&last) = done.last() {
            let end = circles[last.c].at(last.b);
            let Some(next) = left
                .iter()
                .position(|arc| circles[arc.c].at(arc.a).dist(end) < 1e-6)
            else {
                break;
            };
            done.push(left.remove(next));
        }
        loops.push(done);
    }
    loops
}

/// A loop as a TikZ path: its start, then each arc from where the last ended.
pub(crate) fn loop_path(circles: &[Circle], arcs: &[Arc]) -> String {
    let Some(first) = arcs.first() else {
        return String::new();
    };
    let start = circles[first.c].at(first.a);
    let steps: Vec<String> = arcs
        .iter()
        .map(|arc| {
            format!(
                "arc[start angle={}, end angle={}, radius={}]",
                num(arc.a),
                num(arc.b),
                num(circles[arc.c].r)
            )
        })
        .collect();
    format!(
        "({},{}) {} -- cycle",
        num(start.x),
        num(start.y),
        steps.join(" ")
    )
}

/// The frame round the drawing, as its corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// The frame round every circle and every box (the set names), its corners.
pub(crate) fn frame_of(circles: &[Circle], boxes: &[LabelBox]) -> Frame {
    let (pad, gap) = (0.5, 0.15);
    let mut frame = Frame {
        x0: f64::INFINITY,
        y0: f64::INFINITY,
        x1: f64::NEG_INFINITY,
        y1: f64::NEG_INFINITY,
    };
    for c in circles {
        frame.x0 = frame.x0.min(c.x - c.r - pad);
        frame.y0 = frame.y0.min(c.y - c.r - pad);
        frame.x1 = frame.x1.max(c.x + c.r + pad);
        frame.y1 = frame.y1.max(c.y + c.r + pad);
    }
    for b in boxes {
        frame.x0 = frame.x0.min(b.x0 - gap);
        frame.y0 = frame.y0.min(b.y0 - gap);
        frame.x1 = frame.x1.max(b.x1 + gap);
        frame.y1 = frame.y1.max(b.y1 + gap);
    }
    frame
}

/// A point well inside the region, for its text: on a grid, the one farthest from every circle's
/// edge, from the boxes (the names) and from the frame's edge outside the sets.
#[allow(
    clippy::while_float,
    reason = "2.8 walks its 0.05 cm grid by adding to the running coordinate, and so does this"
)]
pub(crate) fn label_point(circles: &[Circle], mask: u32, frame: Frame, boxes: &[LabelBox]) -> P {
    let Frame { x0, y0, x1, y1 } = frame;
    let mut best = P::new(0., 0.);
    let mut score = -1.;
    let mut x = x0;
    while x <= x1 {
        let mut y = y0;
        while y <= y1 {
            if mask_of(circles, P::new(x, y)) == mask {
                let mut room = f64::INFINITY;
                for c in circles {
                    room = room.min((js_hypot(x - c.x, y - c.y) - c.r).abs());
                }
                for b in boxes {
                    room = room.min(js_hypot(
                        (b.x0 - x).max(0.).max(x - b.x1),
                        (b.y0 - y).max(0.).max(y - b.y1),
                    ));
                }
                if mask == 0 {
                    room = room.min((x - x0).min(x1 - x).min(y - y0).min(y1 - y));
                }
                if room > score {
                    best = P::new(x, y);
                    score = room;
                }
            }
            y += 0.05;
        }
        x += 0.05;
    }
    best
}

/// A set's name as placed: its text, anchor, where it sits and the box its letters take.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlacedName {
    pub tex: String,
    pub anchor: Anchor,
    pub at: P,
    pub bounds: LabelBox,
}

/// Where each set's name goes round its circle, in degrees: up and to the left, up and to the
/// right, or down and to the right.
pub(crate) const LABEL_AT: [f64; 3] = [135., 45., 315.];

/// Each set's name outside its circle, up and to the left, up and to the right, or down and to the
/// right, moved round that point when it would cross a circle or another name.
pub(crate) fn names_of(circles: &[Circle], names: &[String]) -> Vec<PlacedName> {
    let shrink = |p: P| P::new(p.x / SIZE, p.y / SIZE);
    let items: Vec<ShapeItem> = circles
        .iter()
        .map(|c| {
            let pts: Vec<P> = (0..72).map(|i| shrink(c.at(f64::from(i) * 5.))).collect();
            ShapeItem::line(pts, true)
        })
        .collect();
    let shapes = shapes_of(items.iter().map(|item| (item, P::default())));
    let mut labels: Vec<(Label, P)> = Vec::new();
    for (i, c) in circles.iter().enumerate() {
        let Some(tex) = names.get(i).filter(|name| !name.is_empty()) else {
            continue;
        };
        let Some(deg) = LABEL_AT.get(i).copied() else {
            continue;
        };
        let t = (deg * PI) / 180.;
        let d = P::new(t.cos(), t.sin());
        let p = shrink(c.at(deg));
        labels.push((
            Label {
                // a hair from its point, so it knows which side it started on
                at: P::new(p.x + d.x * 1e-4, p.y + d.y * 1e-4),
                tex: tex.clone(),
                anchor: anchor_for(d),
                around: Some(p),
                optional: false,
            },
            P::default(),
        ));
    }
    place_labels(&labels, &shapes)
        .into_iter()
        .enumerate()
        .map(|(i, placed)| {
            let label = placed.unwrap_or_else(|| labels[i].0.clone());
            let b = text_box(&label);
            PlacedName {
                tex: label.tex,
                anchor: label.anchor,
                at: P::new(label.at.x * SIZE, label.at.y * SIZE),
                bounds: LabelBox {
                    x0: b.x0 * SIZE,
                    x1: b.x1 * SIZE,
                    y0: b.y0 * SIZE,
                    y1: b.y1 * SIZE,
                },
            }
        })
        .collect()
}
