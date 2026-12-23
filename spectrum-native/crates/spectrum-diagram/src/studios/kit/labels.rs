//! Labels kept clear of the drawing (2.8's `structures/labels.ts`, which Mohr's circle, the fluid
//! and maths presets and the vector diagrams share). Each label's text has a box as TikZ sets it
//! at `\footnotesize`; the shapes it must not touch are the lines, arrows, supports, outlines and
//! the labels placed before it. A label that touches one moves to the nearest place around the
//! point it labels that touches none; a label already clear stays where it was.

use super::{P, cubic_points, js_atan2, js_hypot, js_space};
use crate::format::js_round;
use crate::studios::structures::symbols;
use crate::units::units_as_text;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anchor {
    Center,
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

impl Anchor {
    /// As TikZ names it: `north east`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::North => "north",
            Self::South => "south",
            Self::East => "east",
            Self::West => "west",
            Self::NorthEast => "north east",
            Self::NorthWest => "north west",
            Self::SouthEast => "south east",
            Self::SouthWest => "south west",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::Center,
            Self::North,
            Self::South,
            Self::East,
            Self::West,
            Self::NorthEast,
            Self::NorthWest,
            Self::SouthEast,
            Self::SouthWest,
        ]
        .into_iter()
        .find(|a| a.name() == name)
    }

    const fn west(self) -> bool {
        matches!(self, Self::West | Self::NorthWest | Self::SouthWest)
    }

    const fn east(self) -> bool {
        matches!(self, Self::East | Self::NorthEast | Self::SouthEast)
    }

    const fn south(self) -> bool {
        matches!(self, Self::South | Self::SouthEast | Self::SouthWest)
    }

    const fn north(self) -> bool {
        matches!(self, Self::North | Self::NorthEast | Self::NorthWest)
    }
}

/// What a label needs from the scene: where it is, its anchor and text, and the point it labels
/// when it may move.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Label {
    pub at: P,
    pub tex: String,
    pub anchor: Anchor,
    /// The point it labels: it may move around it, keeping at least its distance.
    pub around: Option<P>,
    /// Left out when nowhere near its point is clear (a diagram's value, where another value
    /// nearby says enough).
    pub optional: bool,
}

/// The anchor that puts a label beyond a point in direction d.
pub(crate) fn anchor_for(d: P) -> Anchor {
    const NAMES: [Anchor; 8] = [
        Anchor::West,
        Anchor::SouthWest,
        Anchor::South,
        Anchor::SouthEast,
        Anchor::East,
        Anchor::NorthEast,
        Anchor::North,
        Anchor::NorthWest,
    ];
    if d.x == 0. && d.y == 0. {
        return Anchor::Center;
    }
    let sector = js_round(js_atan2(d.y, d.x) / (PI / 4.));
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a sector from -4 to 4, made 0 to 7"
    )]
    NAMES[((sector + 8.) % 8.) as usize]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LabelBox {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

impl LabelBox {
    #[must_use]
    pub fn shifted(self, by: P) -> Self {
        Self {
            x0: self.x0 + by.x,
            x1: self.x1 + by.x,
            y0: self.y0 + by.y,
            y1: self.y1 + by.y,
        }
    }
}

/// TikZ's inner sep at `\footnotesize` (0.3333em of 8 pt) in cm: a node's text sits this far
/// inside its anchor.
pub(crate) const INNER_SEP: f64 = 0.094;
/// The text's height and depth together, and the gap a label keeps from any shape, in cm.
const TEXT_HEIGHT: f64 = 0.25;
const CLEARANCE: f64 = 0.04;

/// The width of a label's text in cm: about 1.7 mm a letter or digit at `\footnotesize`, more for
/// a minus or an equals sign.
fn text_width(tex: &str) -> f64 {
    let text = units_as_text(&super::without_signs(tex)).replace("\\,", " ");
    // what shows: no $ \ { } ^, and no _ that has something after it on its line
    let chars: Vec<char> = text.chars().collect();
    let mut visible = Vec::with_capacity(chars.len());
    for (ix, c) in chars.iter().enumerate() {
        let script = *c == '_'
            && chars
                .get(ix + 1)
                .is_some_and(|n| !matches!(n, '\n' | '\r' | '\u{2028}' | '\u{2029}'));
        if !matches!(c, '$' | '\\' | '{' | '}' | '^') && !script {
            visible.push(*c);
        }
    }
    let count = |test: fn(char) -> bool| visible.iter().filter(|c| test(**c)).count();
    let wide = count(|c| matches!(c, '-' | '=' | '−'));
    let thin = count(|c| js_space(c) || matches!(c, '.' | ',' | '(' | ')'));
    // JavaScript counts a string's length in UTF-16 units
    let length: usize = visible.iter().map(|c| c.len_utf16()).sum();
    #[allow(clippy::cast_precision_loss, reason = "a label's length")]
    let (length, wide, thin) = (length as f64, wide as f64, thin as f64);
    (length - wide - thin) * 0.17 + wide * 0.3 + thin * 0.08
}

/// A label's text as set: the box of its letters, inside the node anchored at its point.
pub(crate) fn text_box(label: &Label) -> LabelBox {
    let (w, h) = (text_width(&label.tex), TEXT_HEIGHT);
    let (full_w, full_h) = (w + 2. * INNER_SEP, h + 2. * INNER_SEP);
    let x0 = if label.anchor.west() {
        label.at.x
    } else if label.anchor.east() {
        label.at.x - full_w
    } else {
        label.at.x - full_w / 2.
    };
    let y0 = if label.anchor.south() {
        label.at.y
    } else if label.anchor.north() {
        label.at.y - full_h
    } else {
        label.at.y - full_h / 2.
    };
    LabelBox {
        x0: x0 + INNER_SEP,
        x1: x0 + full_w - INNER_SEP,
        y0: y0 + INNER_SEP,
        y1: y0 + full_h - INNER_SEP,
    }
}

pub(crate) fn overlap(a: LabelBox, b: LabelBox) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

fn grow(b: LabelBox, d: f64) -> LabelBox {
    LabelBox {
        x0: b.x0 - d,
        x1: b.x1 + d,
        y0: b.y0 - d,
        y1: b.y1 + d,
    }
}

// ─── the shapes a label keeps clear of ───

/// Segments a label mustn't cross, and areas (a filled outline, a support, a dot) it mustn't sit in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shape {
    pub segments: Vec<(P, P)>,
    pub area: Option<Vec<P>>,
    pub bounds: LabelBox,
}

fn box_around(pts: &[P]) -> LabelBox {
    let fold = |pick: fn(&P) -> f64, start: f64, best: fn(f64, f64) -> f64| {
        pts.iter().map(pick).fold(start, best)
    };
    LabelBox {
        x0: fold(|p| p.x, f64::INFINITY, f64::min),
        x1: fold(|p| p.x, f64::NEG_INFINITY, f64::max),
        y0: fold(|p| p.y, f64::INFINITY, f64::min),
        y1: fold(|p| p.y, f64::NEG_INFINITY, f64::max),
    }
}

fn shape_of(pts: Vec<P>, closed: bool, area: bool) -> Shape {
    let mut segments: Vec<(P, P)> = pts.windows(2).map(|w| (w[0], w[1])).collect();
    if closed
        && pts.len() > 2
        && let (Some(last), Some(first)) = (pts.last(), pts.first())
    {
        segments.push((*last, *first));
    }
    let bounds = box_around(&pts);
    Shape {
        segments,
        area: area.then_some(pts),
        bounds,
    }
}

/// A symbol's outline as the rectangle around its lines and circles, turned with it.
fn symbol_area(name: &str, at: P, rotate: f64) -> Vec<P> {
    let pts: Vec<P> = symbols::symbol(name)
        .iter()
        .flat_map(|shape| match shape {
            symbols::SymbolShape::Circle { c, r, .. } => {
                vec![P::new(c.0 - r, c.1 - r), P::new(c.0 + r, c.1 + r)]
            }
            symbols::SymbolShape::Line { points, .. } => {
                points.iter().map(|(x, y)| P::new(*x, *y)).collect()
            }
        })
        .collect();
    if pts.is_empty() {
        return Vec::new();
    }
    let b = box_around(&pts);
    let t = rotate * PI / 180.;
    [
        P::new(b.x0, b.y0),
        P::new(b.x1, b.y0),
        P::new(b.x1, b.y1),
        P::new(b.x0, b.y1),
    ]
    .into_iter()
    .map(|p| {
        P::new(
            at.x + p.x * t.cos() - p.y * t.sin(),
            at.y + p.x * t.sin() + p.y * t.cos(),
        )
    })
    .collect()
}

/// What of a scene's item the labels keep clear of.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ShapeItem {
    Line {
        pts: Vec<P>,
        closed: bool,
        /// Filled: an area a label mustn't sit in.
        fill: bool,
        /// A cubic Bézier between the two points.
        controls: Option<(P, P)>,
    },
    Arc {
        c: P,
        r: f64,
        from: f64,
        to: f64,
    },
    Pic {
        name: String,
        at: P,
        rotate: f64,
    },
    Dot {
        at: P,
        r: f64,
    },
}

impl ShapeItem {
    /// An open or closed line with no fill.
    pub fn line(pts: Vec<P>, closed: bool) -> Self {
        Self::Line {
            pts,
            closed,
            fill: false,
            controls: None,
        }
    }

    /// A filled outline: an area the labels stay out of.
    pub fn area(pts: Vec<P>) -> Self {
        Self::Line {
            pts,
            closed: true,
            fill: true,
            controls: None,
        }
    }
}

/// The shapes of a scene's items other than its labels, moved by their block's shift.
pub(crate) fn shapes_of<'a>(items: impl IntoIterator<Item = (&'a ShapeItem, P)>) -> Vec<Shape> {
    let mut out = Vec::new();
    for (item, shift) in items {
        let moved = |p: P| p.plus(shift);
        match item {
            ShapeItem::Line {
                pts,
                closed,
                fill,
                controls,
            } => {
                let pts: Vec<P> = match (controls, pts.as_slice()) {
                    (Some((c1, c2)), [a, b, ..]) => cubic_points(*a, *c1, *c2, *b, 24),
                    _ => pts.clone(),
                };
                out.push(shape_of(
                    pts.into_iter().map(moved).collect(),
                    *closed,
                    *fill,
                ));
            }
            ShapeItem::Arc { c, r, from, to } => {
                let steps = 12;
                let pts = (0..=steps)
                    .map(|i| {
                        let a = (from + (to - from) * f64::from(i) / f64::from(steps)) * PI / 180.;
                        moved(P::new(c.x + r * a.cos(), c.y + r * a.sin()))
                    })
                    .collect();
                out.push(shape_of(pts, false, false));
            }
            ShapeItem::Pic { name, at, rotate } => {
                let area = symbol_area(name, moved(*at), *rotate);
                if !area.is_empty() {
                    out.push(shape_of(area, true, true));
                }
            }
            ShapeItem::Dot { at, r } => {
                let c = moved(*at);
                out.push(shape_of(
                    vec![
                        P::new(c.x - r, c.y - r),
                        P::new(c.x + r, c.y - r),
                        P::new(c.x + r, c.y + r),
                        P::new(c.x - r, c.y + r),
                    ],
                    true,
                    true,
                ));
            }
        }
    }
    out
}

/// Whether a segment passes through a box (Liang–Barsky).
fn crosses((p, q): (P, P), b: LabelBox) -> bool {
    let (mut t0, mut t1) = (0f64, 1f64);
    let d = q.minus(p);
    for (num, den) in [
        (p.x - b.x0, -d.x),
        (b.x1 - p.x, d.x),
        (p.y - b.y0, -d.y),
        (b.y1 - p.y, d.y),
    ] {
        if den == 0. {
            if num < 0. {
                return false;
            }
            continue;
        }
        let t = num / den;
        if den < 0. {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
        if t0 > t1 {
            return false;
        }
    }
    true
}

fn inside(p: P, polygon: &[P]) -> bool {
    let mut odd = false;
    let Some(mut b) = polygon.last().copied() else {
        return false;
    };
    for a in polygon.iter().copied() {
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
        b = a;
    }
    odd
}

/// Whether a label's text, with its clearance, touches a shape.
pub(crate) fn touches(text: LabelBox, shape: &Shape) -> bool {
    let b = grow(text, CLEARANCE);
    let s = shape.bounds;
    if b.x1 < s.x0 || s.x1 < b.x0 || b.y1 < s.y0 || s.y1 < b.y0 {
        return false;
    }
    if shape.segments.iter().any(|segment| crosses(*segment, b)) {
        return true;
    }
    shape
        .area
        .as_ref()
        .is_some_and(|area| inside(P::new((b.x0 + b.x1) / 2., (b.y0 + b.y1) / 2.), area))
}

/// How many of the shapes, and the labels placed so far, a box touches.
fn hits(text: LabelBox, shapes: &[Shape], placed: &[LabelBox]) -> usize {
    shapes.iter().filter(|s| touches(text, s)).count()
        + placed
            .iter()
            .filter(|p| overlap(grow(text, CLEARANCE), **p))
            .count()
}

// ─── placing ───

/// Where a label may go, nearest first: around its point in each of eight directions, a little
/// further out each time.
fn candidates(label: &Label) -> Vec<Label> {
    let Some(around) = label.around else {
        return vec![label.clone()];
    };
    let d0 = label.at.minus(around);
    let gap = js_hypot(d0.x, d0.y);
    let a0 = js_atan2(d0.y, d0.x);
    let mut out: Vec<(Label, f64)> = vec![(label.clone(), 0.)];
    for step in 0..=8u8 {
        for turn in [0i8, 1, -1, 2, -2, 3, -3, 4] {
            if step == 0 && turn == 0 {
                continue;
            }
            let a = a0 + f64::from(turn) * PI / 4.;
            let d = P::new(a.cos(), a.sin());
            let r = gap + f64::from(step) * 0.08;
            out.push((
                Label {
                    at: P::new(around.x + d.x * r, around.y + d.y * r),
                    anchor: anchor_for(d),
                    ..label.clone()
                },
                f64::from(step) * 0.08 + f64::from(turn.abs()) * 0.12,
            ));
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out.into_iter().map(|(label, _)| label).collect()
}

/// Labels placed in order, each clear of the shapes and of the labels before it where it can be: a
/// label that can't be is left out when it's optional, or put where it touches least. The `P` is
/// the label's block's shift.
pub(crate) fn place_labels(labels: &[(Label, P)], shapes: &[Shape]) -> Vec<Option<Label>> {
    let mut placed: Vec<LabelBox> = Vec::new();
    labels
        .iter()
        .map(|(label, shift)| {
            let box_at = |l: &Label| text_box(l).shifted(*shift);
            let options = candidates(label);
            let mut best = options
                .iter()
                .find(|l| hits(box_at(l), shapes, &placed) == 0);
            if best.is_none() {
                if label.optional {
                    return None;
                }
                // where it touches least, the nearest of those
                let mut least = usize::MAX;
                for option in &options {
                    let n = hits(box_at(option), shapes, &placed);
                    if n < least {
                        least = n;
                        best = Some(option);
                    }
                }
            }
            let best = best?.clone();
            placed.push(box_at(&best));
            Some(best)
        })
        .collect()
}

/// For a check: every label's box that touches a shape or another label, with what it touches.
#[cfg(test)]
pub(crate) fn clashes(labels: &[(Label, P)], shapes: &[Shape]) -> Vec<String> {
    let boxes: Vec<(&str, LabelBox)> = labels
        .iter()
        .map(|(label, shift)| (label.tex.as_str(), text_box(label).shifted(*shift)))
        .collect();
    let mut out = Vec::new();
    for (ix, (tex, text)) in boxes.iter().enumerate() {
        for _ in shapes.iter().filter(|s| touches(*text, s)) {
            out.push(format!("{tex} touches a shape"));
        }
        for (other, _) in boxes[ix + 1..].iter().filter(|(_, b)| overlap(*text, *b)) {
            out.push(format!("{tex} overlaps {other}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(at: P, tex: &str, anchor: Anchor, around: Option<P>) -> Label {
        Label {
            at,
            tex: tex.into(),
            anchor,
            around,
            optional: false,
        }
    }

    #[test]
    fn anchors_point_away_from_the_direction() {
        assert_eq!(anchor_for(P::new(0., 0.)), Anchor::Center);
        assert_eq!(anchor_for(P::new(1., 0.)), Anchor::West);
        assert_eq!(anchor_for(P::new(0., 1.)), Anchor::South);
        assert_eq!(anchor_for(P::new(-1., 0.)), Anchor::East);
        assert_eq!(anchor_for(P::new(0., -1.)), Anchor::North);
        assert_eq!(anchor_for(P::new(1., 1.)), Anchor::SouthWest);
        assert_eq!(anchor_for(P::new(-1., -1.)), Anchor::NorthEast);
        assert_eq!(Anchor::from_name("north east"), Some(Anchor::NorthEast));
    }

    #[test]
    fn a_labels_box_is_its_text_inside_the_node() {
        // three letters: 0.51 cm wide, 0.25 high, the inner sep off its anchor
        let b = text_box(&label(P::new(1., 2.), "$R_{Ay}$", Anchor::West, None));
        assert!((b.x0 - 1.094).abs() < 1e-12 && (b.x1 - (1.094 + 3. * 0.17)).abs() < 1e-12);
        assert!((b.y0 - 1.875).abs() < 1e-12 && (b.y1 - 2.125).abs() < 1e-12);
        // a minus is wide, a point and a space thin; siunitx reads as what it prints
        let w = |tex: &str| {
            let b = text_box(&label(P::new(0., 0.), tex, Anchor::West, None));
            b.x1 - b.x0
        };
        assert!((w("$-2.5$") - (0.3 + 2. * 0.17 + 0.08)).abs() < 1e-12);
        assert!((w("\\qty{10}{\\kilo\\newton}") - w("10 kN")).abs() < 1e-12);
    }

    #[test]
    fn a_label_moves_off_a_line_and_off_another_label() {
        let line = ShapeItem::line(vec![P::new(0., 0.), P::new(4., 0.)], false);
        let shapes = shapes_of([(&line, P::default())]);
        let on_it = label(
            P::new(2., 0.),
            "$F$",
            Anchor::Center,
            Some(P::new(2., -0.001)),
        );
        let clear = label(P::new(2., 1.), "$G$", Anchor::South, Some(P::new(2., 0.9)));
        let placed = place_labels(
            &[(clear.clone(), P::default()), (on_it.clone(), P::default())],
            &shapes,
        );
        // the clear one stays; the other moves until it touches nothing
        assert_eq!(placed[0].as_ref(), Some(&clear));
        let moved = placed[1].clone().expect("placed");
        assert_ne!(moved.at, on_it.at);
        let all: Vec<(Label, P)> = placed
            .into_iter()
            .flatten()
            .map(|l| (l, P::default()))
            .collect();
        assert_eq!(clashes(&all, &shapes), [] as [String; 0]);
        // an optional label with nowhere to go is left out
        let wall = ShapeItem::area(vec![
            P::new(-9., -9.),
            P::new(9., -9.),
            P::new(9., 9.),
            P::new(-9., 9.),
        ]);
        let boxed_in = Label {
            optional: true,
            ..on_it
        };
        let placed = place_labels(
            &[(boxed_in, P::default())],
            &shapes_of([(&wall, P::default())]),
        );
        assert_eq!(placed, vec![None]);
    }

    #[test]
    fn a_support_is_an_area_turned_with_it() {
        let pin = ShapeItem::Pic {
            name: "pin".into(),
            at: P::new(1., 1.),
            rotate: 0.,
        };
        let shapes = shapes_of([(&pin, P::default())]);
        let under = label(P::new(1., 0.8), "$A$", Anchor::Center, None);
        assert!(touches(text_box(&under), &shapes[0]));
        let above = label(P::new(1., 1.5), "$A$", Anchor::Center, None);
        assert!(!touches(text_box(&above), &shapes[0]));
    }
}
