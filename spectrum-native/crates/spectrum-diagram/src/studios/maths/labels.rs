//! Labels kept clear (2.8's `modes/vectors/labels.ts`): a label with no side of its own goes where
//! it touches no line, dot or other label, starting where 2.4 put it (a point's above right, a
//! line's above) and moving round its point only when that touches something. A label beside the
//! arrow goes on whichever side of the arrow is clear, written as TikZ's `auto` (or `auto, swap`).
//! The code writes each where this puts it, and the canvas draws it there.
//!
//! The work is the label spacing Structures and Mohr's circle use (`kit::labels`), which measures
//! text at `\footnotesize`: the drawing is measured here as the paper has it (Style's scale),
//! shrunk from `\normalsize` to that.

use super::code::{VectorStyle, eq_line_ends, notate, tick_values};
use super::model::{
    Item, Places, VectorModel, clip_line, placed, right_corners, side_offset, written,
};
use super::sketch::plain;
use crate::format::{js_number, js_round};
use crate::studios::kit::P;
use crate::studios::kit::labels::{
    Anchor, Label as Spaced, ShapeItem, anchor_for, overlap, place_labels, shapes_of, text_box,
    touches,
};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

/// `\normalsize` over `\footnotesize`: the label spacing's measure.
/// ponytail: every label measured at `\normalsize`
const SIZE: f64 = 1.25;
pub(crate) const PT_PER_CM: f64 = 28.45;

fn anchor_of(side: &str) -> Anchor {
    match side {
        "above" => Anchor::South,
        "below" => Anchor::North,
        "left" => Anchor::East,
        "right" => Anchor::West,
        "above right" => Anchor::SouthWest,
        "above left" => Anchor::SouthEast,
        "below right" => Anchor::NorthWest,
        "below left" => Anchor::NorthEast,
        _ => Anchor::Center,
    }
}

fn side_of(anchor: Anchor) -> Option<&'static str> {
    Some(match anchor {
        Anchor::South => "above",
        Anchor::North => "below",
        Anchor::East => "left",
        Anchor::West => "right",
        Anchor::SouthWest => "above right",
        Anchor::SouthEast => "above left",
        Anchor::NorthWest => "below right",
        Anchor::NorthEast => "below left",
        Anchor::Center => return None,
    })
}

/// Where a label went: its side (as the canvas draws it), how far in pt along each axis, and its
/// node options in the code.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spot {
    pub side: &'static str,
    pub dist: f64,
    pub code: String,
}

/// The side TikZ's auto gives a node on a line running in direction d: to the left of the way it
/// runs, or to the right with swap. A slanting line puts it off a corner, as TikZ does.
pub(crate) fn beside_side(d: P, swap: bool) -> &'static str {
    let e = 1e-9 * d.x.hypot(d.y);
    let sign = |v: f64| {
        if v > e {
            1.
        } else if v < -e {
            -1.
        } else {
            0.
        }
    };
    let (x, y) = if swap {
        (-sign(d.x), -sign(d.y))
    } else {
        (sign(d.x), sign(d.y))
    };
    side_of(anchor_for(P::new(-y, x))).unwrap_or("above")
}

/// An operator measured with the space maths sets round it (the spacing counts a minus or equals
/// sign wide, a space thin).
fn measured(tex: &str, style: &VectorStyle) -> String {
    static OPERATOR: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"\s*[-+=<>−·×]\s*").ok());
    let text = plain(&notate(tex, style.notation));
    match OPERATOR.as_ref() {
        Some(operator) => operator.replace_all(&text, " = ").into_owned(),
        None => text,
    }
}

fn label(at: P, tex: String, anchor: Anchor, around: Option<P>) -> Spaced {
    Spaced {
        at,
        tex,
        anchor,
        around,
        optional: false,
    }
}

struct Spacing<'a> {
    style: &'a VectorStyle,
    shapes: Vec<ShapeItem>,
    fixed: Vec<Spaced>,
    /// `(id, label, the way its line runs)`.
    besides: Vec<(String, Spaced, P)>,
    free: Vec<(String, Spaced)>,
}

impl Spacing<'_> {
    /// A label on a side of a place, dist pt further along each axis, as TikZ sets `above right=2pt`.
    fn sided(&mut self, at: P, tex: &str, side: &str, dist: f64) {
        let o = side_offset(side);
        let d = dist / PT_PER_CM / SIZE;
        let at = P::new(at.x + o.x * d, at.y + o.y * d);
        self.fixed
            .push(label(at, measured(tex, self.style), anchor_of(side), None));
    }

    fn centred(&mut self, at: P, tex: &str) {
        self.fixed
            .push(label(at, measured(tex, self.style), Anchor::Center, None));
    }

    /// A label with no side: from where 2.4 put it, a hair along so the spacing knows which way it
    /// started.
    fn loose(&mut self, id: &str, at: P, tex: &str, start: &str) {
        let o = side_offset(start);
        let n = o.x.hypot(o.y);
        let from = P::new(at.x + o.x / n * 1e-4, at.y + o.y / n * 1e-4);
        let spaced = label(from, measured(tex, self.style), anchor_of(start), Some(at));
        self.free.push((id.to_owned(), spaced));
    }

    fn edge(&mut self, id: &str, a: P, b: P, text: Option<&super::model::Label>) {
        self.shapes.push(ShapeItem::line(vec![a, b], false));
        let Some(text) = written(text) else {
            return;
        };
        let pos = text.pos.unwrap_or(0.5);
        let at = P::new(a.x + (b.x - a.x) * pos, a.y + (b.y - a.y) * pos);
        match text.side.as_deref().filter(|s| !s.is_empty()) {
            Some("beside") => {
                let spaced = label(at, measured(&text.text, self.style), Anchor::Center, None);
                self.besides.push((id.to_owned(), spaced, b.minus(a)));
            }
            Some(side) => self.sided(at, &text.text, side, 0.),
            None => self.loose(id, at, &text.text, "above"),
        }
    }
}

fn degrees(from: P, to: P) -> f64 {
    (to.y - from.y).atan2(to.x - from.x).to_degrees()
}

/// Each label that has no side of its own, or is beside its arrow, placed: by its point's or
/// item's id. Labels with a side, tick numbers, axis names, angle labels, notes and captions stay
/// put, and the placed ones keep clear of them.
#[allow(clippy::too_many_lines, reason = "one pass over the drawing, as 2.8's")]
pub(crate) fn place_vector_labels(
    model: &VectorModel,
    style: &VectorStyle,
    places: &Places,
) -> HashMap<String, Spot> {
    let k = style.scale / SIZE;
    let panel_of_point: HashMap<&str, &str> = model
        .points
        .iter()
        .map(|p| (p.id.as_str(), p.panel.as_str()))
        .collect();
    // a panel's place as the label spacing measures it
    let paper = |p: P, panel: &str| P::new((p.x + model.shift_of(panel)) * k, p.y * k);
    let place = |id: &str| places.get(id).copied().unwrap_or_default();
    let point_at = |id: &str| paper(place(id), panel_of_point.get(id).copied().unwrap_or(""));
    let there = |id: &str| placed(places.get(id));
    let mut s = Spacing {
        style,
        shapes: Vec::new(),
        fixed: Vec::new(),
        besides: Vec::new(),
        free: Vec::new(),
    };

    for item in &model.items {
        if !item.points().iter().all(|id| there(id)) {
            continue;
        }
        let panel = item.own_panel().unwrap_or_else(|| {
            item.points()
                .first()
                .and_then(|first| panel_of_point.get(first).copied())
                .unwrap_or_else(|| model.first_panel())
        });
        let on = |p: P| paper(p, panel);
        let frame = model.frame_of(panel, places);
        match item {
            Item::Link(link) => {
                let ends = if link.kind == "line" {
                    clip_line(place(&link.a), place(&link.b), frame)
                } else {
                    Some((place(&link.a), place(&link.b)))
                };
                if let Some((a, b)) = ends {
                    let text = (link.kind != "highlight")
                        .then_some(link.label.as_ref())
                        .flatten();
                    s.edge(&link.id, on(a), on(b), text);
                }
            }
            Item::EqLine(line) => {
                if let Some((a, b)) = eq_line_ends(line.a, line.b, line.c, frame) {
                    s.edge(&line.id, on(a), on(b), line.label.as_ref());
                }
            }
            Item::Polygon(polygon) => s.shapes.push(ShapeItem::Line {
                pts: polygon.points.iter().map(|id| point_at(id)).collect(),
                closed: true,
                fill: polygon.fill.as_deref().is_some_and(|f| !f.is_empty()),
                controls: None,
            }),
            Item::Circle(circle) => {
                let (c, a) = (point_at(&circle.centre), point_at(&circle.through));
                let from = degrees(c, a);
                let mut to = match circle.to.as_deref().filter(|to| !to.is_empty()) {
                    Some(to) => degrees(c, point_at(to)),
                    None => from + 360.,
                };
                while to <= from {
                    to += 360.;
                }
                let r = (a.x - c.x).hypot(a.y - c.y);
                s.shapes.push(ShapeItem::Arc { c, r, from, to });
            }
            Item::Angle(angle) => {
                let (v, a, b) = (
                    point_at(&angle.at),
                    point_at(&angle.from),
                    point_at(&angle.to),
                );
                let r = angle.radius.unwrap_or(0.6) * k;
                let from = degrees(v, a);
                let mut to = degrees(v, b);
                while to <= from {
                    to += 360.;
                }
                s.shapes.push(ShapeItem::Arc { c: v, r, from, to });
                let mid = ((from + to) / 2.).to_radians();
                let e = r + 0.25 * k;
                if let Some(text) = written(angle.label.as_ref()) {
                    s.centred(P::new(v.x + e * mid.cos(), v.y + e * mid.sin()), &text.text);
                }
            }
            Item::Right(mark) => {
                let corners = right_corners(
                    place(&mark.at),
                    place(&mark.toward),
                    mark.flip == Some(true),
                );
                s.shapes
                    .push(ShapeItem::line(corners.map(on).to_vec(), false));
            }
            Item::Drop(drop) => {
                let from = place(&drop.from);
                if drop.axis != "y" {
                    let line = vec![on(from), on(P::new(from.x, 0.))];
                    s.shapes.push(ShapeItem::line(line, false));
                }
                if drop.axis != "x" {
                    let line = vec![on(from), on(P::new(0., from.y))];
                    s.shapes.push(ShapeItem::line(line, false));
                }
            }
            Item::Text(note) => s.centred(on(P::new(note.x, note.y)), &note.text),
            Item::Axes(axes) => {
                let ([x0, x1], [y0, y1]) = (axes.x, axes.y);
                s.shapes.push(ShapeItem::line(
                    vec![on(P::new(x0, 0.)), on(P::new(x1, 0.))],
                    false,
                ));
                s.shapes.push(ShapeItem::line(
                    vec![on(P::new(0., y0)), on(P::new(0., y1))],
                    false,
                ));
                let (x_name, y_name) = match &axes.names {
                    Some([x, y]) => (x.as_str(), y.as_str()),
                    None => ("$x$", "$y$"),
                };
                s.sided(on(P::new(x1, 0.)), x_name, "right", 0.);
                s.sided(on(P::new(0., y1)), y_name, "above", 0.);
                let step = axes.step.unwrap_or(1.);
                let tick = axes.tick.unwrap_or(0.08);
                let ticks = |[from, to]: [f64; 2]| -> Vec<f64> {
                    tick_values(from, to, step)
                        .into_iter()
                        .map(|t| js_round(t * 1e6) / 1e6)
                        .collect()
                };
                if axes.ticks == Some(true) {
                    for t in ticks(axes.x) {
                        s.sided(on(P::new(t, -tick)), &js_number(t), "below", 0.);
                    }
                    for t in ticks(axes.y) {
                        s.sided(on(P::new(-tick, t)), &js_number(t), "left", 0.);
                    }
                }
                if axes.origin == Some(true) {
                    s.sided(on(P::new(0., 0.)), "$O$", "below left", 0.);
                }
            }
        }
    }
    for p in &model.points {
        if !there(&p.id) {
            continue;
        }
        let at = point_at(&p.id);
        // half the dot's radius: a label keeps clear of another point's dot, but may sit as close
        // to its own as TikZ sets it
        if p.dotted() {
            let r = p.size.unwrap_or(style.point_size) / PT_PER_CM * k * 0.5;
            s.shapes.push(ShapeItem::Dot { at, r });
        }
        if let Some(super::model::Construction::Ratio {
            a,
            b,
            m,
            n,
            marks: Some(marks),
        }) = &p.of
            && !marks.is_empty()
            && there(a)
            && there(b)
        {
            let (a, b) = (point_at(a), point_at(b));
            let half = |p: P, q: P| P::new((p.x + q.x) / 2., (p.y + q.y) / 2.);
            s.sided(half(a, at), &js_number(*m), marks, 0.);
            s.sided(half(at, b), &js_number(*n), marks, 0.);
        }
        let Some(text) = written(p.label.as_ref()) else {
            continue;
        };
        match text.side.as_deref().filter(|side| !side.is_empty()) {
            Some(side) => s.sided(at, &text.text, side, text.dist.unwrap_or(0.)),
            None => s.loose(&p.id, at, &text.text, "above right"),
        }
    }
    for panel in &model.panels {
        let Some(caption) = panel.caption.as_deref().filter(|c| !c.trim().is_empty()) else {
            continue;
        };
        let f = model.frame_of(&panel.id, places);
        let under = if model.has_axes(&panel.id) { 0.6 } else { 0. };
        let at = paper(P::new((f.min_x + f.max_x) / 2., f.min_y - under), &panel.id);
        s.centred(at, caption);
    }

    let clear = shapes_of(s.shapes.iter().map(|item| (item, P::default())));
    let mut out = HashMap::new();
    // beside the arrow: on the side that touches less, its left when both are clear
    let mut boxes: Vec<_> = s.fixed.iter().map(text_box).collect();
    let mut chosen = Vec::new();
    for (id, spaced, d) in &s.besides {
        let hits = |anchor: Anchor, boxes: &[_]| {
            let b = text_box(&Spaced {
                anchor,
                ..spaced.clone()
            });
            clear.iter().filter(|shape| touches(b, shape)).count()
                + boxes.iter().filter(|o| overlap(b, **o)).count()
        };
        let (left, right) = (
            anchor_of(beside_side(*d, false)),
            anchor_of(beside_side(*d, true)),
        );
        let swap = hits(right, &boxes) < hits(left, &boxes);
        let pick = Spaced {
            anchor: if swap { right } else { left },
            ..spaced.clone()
        };
        boxes.push(text_box(&pick));
        out.insert(
            id.clone(),
            Spot {
                side: beside_side(*d, swap),
                dist: 0.,
                code: if swap { "auto, swap" } else { "auto" }.to_owned(),
            },
        );
        chosen.push(pick);
    }
    let all: Vec<(Spaced, P)> = s
        .fixed
        .iter()
        .chain(&chosen)
        .chain(s.free.iter().map(|(_, l)| l))
        .map(|l| (l.clone(), P::default()))
        .collect();
    let placed_all = place_labels(&all, &clear);
    for (i, (id, start)) in s.free.iter().enumerate() {
        let got = placed_all
            .get(s.fixed.len() + chosen.len() + i)
            .cloned()
            .flatten()
            .unwrap_or_else(|| start.clone());
        let side = side_of(got.anchor).unwrap_or("above right");
        let o = side_offset(side);
        let around = start.around.unwrap_or_default();
        // how far it moved out, in pt along each axis as TikZ shifts it
        let r = (got.at.x - around.x).hypot(got.at.y - around.y) * SIZE * PT_PER_CM;
        let dist = js_round(r / o.x.hypot(o.y) * 10.) / 10.;
        let code = if dist == 0. {
            side.to_owned()
        } else {
            format!("{side}={}pt", js_number(dist))
        };
        out.insert(id.clone(), Spot { side, dist, code });
    }
    out
}
