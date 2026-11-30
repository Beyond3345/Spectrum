//! Where a vector drawing's points are: constructed ones worked out from their parents, the
//! frame a panel's lines run out to, and the geometry the code and the canvas share.

use super::{Axes, Construction, EqLine, Item, Panel, VPoint, VectorModel, normalised, written};
use crate::studios::kit::P;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub(crate) type Places = HashMap<String, P>;

/// The box a panel's lines run out to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

const NOWHERE: P = P::new(f64::NAN, f64::NAN);

/// A place that's there: a construction with none (parallel lines' meet) is NaN, and is left out
/// of the drawing.
pub(crate) fn placed(p: Option<&P>) -> bool {
    p.is_some_and(|p| p.x.is_finite() && p.y.is_finite())
}

/// The foot of the perpendicular from P to the line AB.
fn foot_of(p: P, a: P, b: P) -> P {
    let d = b.minus(a);
    let len2 = d.x * d.x + d.y * d.y;
    let t = if len2 == 0. {
        0.
    } else {
        ((p.x - a.x) * d.x + (p.y - a.y) * d.y) / len2
    };
    P::new(a.x + t * d.x, a.y + t * d.y)
}

/// Where the line ax + by + c = 0 crosses an axis, or nowhere.
pub(crate) fn intercept_of(a: f64, b: f64, c: f64, axis: &str) -> P {
    let k = if axis == "x" { a } else { b };
    if k.abs() < 1e-12 {
        NOWHERE
    } else if axis == "x" {
        P::new(-c / k, 0.)
    } else {
        P::new(0., -c / k)
    }
}

/// The line through A and B cut off at a frame, from the end behind A to the end past B; `None`
/// when A and B meet.
pub(crate) fn clip_line(a: P, b: P, frame: Frame) -> Option<(P, P)> {
    let d = b.minus(a);
    if d.x.hypot(d.y) < 1e-9 {
        return None;
    }
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for (p, q, min, max) in [
        (a.x, d.x, frame.min_x, frame.max_x),
        (a.y, d.y, frame.min_y, frame.max_y),
    ] {
        if q.abs() < 1e-12 {
            continue;
        }
        let (t1, t2) = ((min - p) / q, (max - p) / q);
        lo = lo.max(t1.min(t2));
        hi = hi.min(t1.max(t2));
    }
    if lo > hi {
        return Some((a, b));
    }
    Some((
        P::new(a.x + lo * d.x, a.y + lo * d.y),
        P::new(a.x + hi * d.x, a.y + hi * d.y),
    ))
}

/// A right-angle mark's three corners, 0.35 along each side.
pub(crate) fn right_corners(at: P, toward: P, flip: bool) -> [P; 3] {
    let s = 0.35;
    let len = match at.dist(toward) {
        0. => 1.,
        len => len,
    };
    let u = P::new((toward.x - at.x) / len, (toward.y - at.y) / len);
    let n = if flip {
        P::new(u.y, -u.x)
    } else {
        P::new(-u.y, u.x)
    };
    [
        P::new(at.x + s * u.x, at.y + s * u.y),
        P::new(at.x + s * (u.x + n.x), at.y + s * (u.y + n.y)),
        P::new(at.x + s * n.x, at.y + s * n.y),
    ]
}

/// A unit offset towards a side, y up.
pub(crate) fn side_offset(side: &str) -> P {
    let x = if side.contains("left") {
        -1.
    } else if side.contains("right") {
        1.
    } else {
        0.
    };
    let y = if side.contains("above") {
        1.
    } else if side.contains("below") {
        -1.
    } else {
        0.
    };
    P::new(x, y)
}

struct Resolver<'a> {
    by_id: HashMap<&'a str, &'a VPoint>,
    lines: HashMap<&'a str, &'a EqLine>,
    places: Places,
    placing: HashSet<&'a str>,
}

impl<'a> Resolver<'a> {
    fn at(&mut self, id: &str) -> P {
        if let Some(known) = self.places.get(id) {
            return *known;
        }
        let Some((&key, &p)) = self.by_id.get_key_value(id) else {
            return P::default();
        };
        let parents_there = p.of.as_ref().is_some_and(|of| match of {
            Construction::Intercept { line, .. } => self.lines.contains_key(line.as_str()),
            of => of.parents().iter().all(|id| self.by_id.contains_key(id)),
        });
        // a loop (never made by the tools) leaves the point where it was
        let place = match &p.of {
            Some(of) if !self.placing.contains(key) && parents_there => {
                self.placing.insert(key);
                let place = self.construct(of);
                self.placing.remove(key);
                place
            }
            _ => p.at(),
        };
        self.places.insert(key.to_owned(), place);
        place
    }

    /// Where a construction puts its point, from its parents' places (and an intercept's line).
    fn construct(&mut self, c: &'a Construction) -> P {
        let from = |o: &Option<String>, this: &mut Self| match o.as_deref() {
            Some(o) if !o.is_empty() => this.at(o),
            _ => P::default(),
        };
        match c {
            Construction::Mid { a, b } => {
                let (a, b) = (self.at(a), self.at(b));
                P::new((a.x + b.x) / 2., (a.y + b.y) / 2.)
            }
            Construction::Ratio { a, b, m, n, .. } => {
                let (a, b) = (self.at(a), self.at(b));
                let t = if m + n == 0. { 0.5 } else { m / (m + n) };
                P::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
            }
            Construction::Foot { p, a, b } => foot_of(self.at(p), self.at(a), self.at(b)),
            Construction::Sum { u, v, o } => {
                let o = from(o, self);
                let (u, v) = (self.at(u), self.at(v));
                P::new(u.x + v.x - o.x, u.y + v.y - o.y)
            }
            Construction::Diff { u, v, o } => {
                let o = from(o, self);
                let (u, v) = (self.at(u), self.at(v));
                P::new(o.x + v.x - u.x, o.y + v.y - u.y)
            }
            Construction::Meet { a, b, c, d } => {
                let (a, b, c, d) = (self.at(a), self.at(b), self.at(c), self.at(d));
                let (r, s) = (b.minus(a), d.minus(c));
                let cross = r.x * s.y - r.y * s.x;
                if cross.abs() < 1e-12 * (r.x.hypot(r.y) * s.x.hypot(s.y)).max(1.) {
                    return NOWHERE;
                }
                let t = ((c.x - a.x) * s.y - (c.y - a.y) * s.x) / cross;
                P::new(a.x + t * r.x, a.y + t * r.y)
            }
            Construction::Scale { a, b, k } => {
                let (a, b) = (self.at(a), self.at(b));
                P::new(a.x + k * (b.x - a.x), a.y + k * (b.y - a.y))
            }
            Construction::Reflect { p, a, b } => {
                let p = self.at(p);
                let f = foot_of(p, self.at(a), self.at(b));
                P::new(2. * f.x - p.x, 2. * f.y - p.y)
            }
            Construction::Perp { p, a, b } => {
                let (p, a, b) = (self.at(p), self.at(a), self.at(b));
                P::new(p.x - (b.y - a.y), p.y + (b.x - a.x))
            }
            Construction::Intercept { line, axis } => self
                .lines
                .get(line.as_str())
                .map_or(NOWHERE, |l| intercept_of(l.a, l.b, l.c, axis)),
        }
    }
}

impl VectorModel {
    /// A model read back from a drawing; `Err` says what in it isn't a vector drawing's.
    pub fn read(model: &Value) -> Result<Self, String> {
        let model = normalised(model);
        let list = |key: &str| model[key].as_array().map_or(&[][..], Vec::as_slice);
        Ok(Self {
            panels: list("panels")
                .iter()
                .map(|p| Panel::deserialize(p).map_err(|e| e.to_string()))
                .collect::<Result<_, _>>()?,
            points: list("points")
                .iter()
                .map(|p| VPoint::deserialize(p).map_err(|e| e.to_string()))
                .collect::<Result<_, _>>()?,
            items: list("items")
                .iter()
                .map(Item::read)
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn point(&self, id: &str) -> Option<&VPoint> {
        self.points.iter().find(|p| p.id == id)
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id() == id)
    }

    pub fn first_panel(&self) -> &str {
        self.panels.first().map_or("g1", |p| p.id.as_str())
    }

    pub fn shift_of(&self, panel: &str) -> f64 {
        self.panels
            .iter()
            .find(|p| p.id == panel)
            .map_or(0., |p| p.shift)
    }

    /// Every point's place in its panel, constructed ones from their parents (a point whose
    /// parents are gone stays where it was).
    pub fn resolve(&self) -> Places {
        let mut resolver = Resolver {
            by_id: HashMap::new(),
            lines: HashMap::new(),
            places: Places::new(),
            placing: HashSet::new(),
        };
        // the last of two points with one id is the one found, as a JavaScript Map keeps it
        for p in &self.points {
            resolver.by_id.insert(&p.id, p);
        }
        for item in &self.items {
            if let Item::EqLine(line) = item {
                resolver.lines.insert(&line.id, line);
            }
        }
        for p in &self.points {
            resolver.at(&p.id);
        }
        resolver.places
    }

    /// The panel a thing is in: its own, or its first point's.
    pub fn panel_of<'a>(&'a self, item: &'a Item) -> &'a str {
        if let Some(panel) = item.own_panel() {
            return panel;
        }
        item.points()
            .first()
            .and_then(|first| self.point(first))
            .map_or_else(|| self.first_panel(), |p| p.panel.as_str())
    }

    fn axes_of(&self, panel: &str) -> Option<&Axes> {
        self.items.iter().find_map(|i| match i {
            Item::Axes(axes) if axes.panel == panel => Some(axes),
            _ => None,
        })
    }

    pub fn has_axes(&self, panel: &str) -> bool {
        self.axes_of(panel).is_some()
    }

    /// The box a panel's lines run out to: its axes when it has them, otherwise its points with a
    /// centimetre round them.
    pub fn frame_of(&self, panel: &str, places: &Places) -> Frame {
        if let Some(axes) = self.axes_of(panel) {
            return Frame {
                min_x: axes.x[0].min(axes.x[1]),
                max_x: axes.x[0].max(axes.x[1]),
                min_y: axes.y[0].min(axes.y[1]),
                max_y: axes.y[0].max(axes.y[1]),
            };
        }
        // not a point that's only there to aim a line (a parallel's or perpendicular's), which
        // would stretch the line
        let mut used: HashSet<&str> = HashSet::new();
        for item in self.items.iter().filter(|i| i.kind() != "line") {
            used.extend(item.points());
        }
        for of in self.points.iter().filter_map(|p| p.of.as_ref()) {
            used.extend(of.parents());
        }
        let aims = |p: &VPoint| {
            p.of.is_some()
                && !p.dotted()
                && written(p.label.as_ref()).is_none()
                && !used.contains(p.id.as_str())
        };
        let pts: Vec<P> = self
            .points
            .iter()
            .filter(|p| p.panel == panel && !aims(p))
            .filter_map(|p| places.get(&p.id).copied())
            .filter(|p| placed(Some(p)))
            .collect();
        if pts.is_empty() {
            return Frame {
                min_x: -1.,
                max_x: 1.,
                min_y: -1.,
                max_y: 1.,
            };
        }
        let fold = |pick: fn(&P) -> f64, start: f64, best: fn(f64, f64) -> f64| {
            pts.iter().map(pick).fold(start, best)
        };
        Frame {
            min_x: fold(|p| p.x, f64::INFINITY, f64::min) - 1.,
            max_x: fold(|p| p.x, f64::NEG_INFINITY, f64::max) + 1.,
            min_y: fold(|p| p.y, f64::INFINITY, f64::min) - 1.,
            max_y: fold(|p| p.y, f64::NEG_INFINITY, f64::max) + 1.,
        }
    }

    /// The drawing has what 2.5 added to what a drawing saves (the constructions, angles, circles,
    /// lines from equations, drops to both axes, equal-length ticks, a label beside its arrow or a
    /// vector notation), which builds up to 2.4 would save without, so it's file version 5.
    pub fn needs_version_5(&self, style: &serde_json::Map<String, Value>) -> bool {
        style
            .get("notation")
            .and_then(Value::as_str)
            .is_some_and(|n| n != "bold")
            || self
                .points
                .iter()
                .any(|p| p.of.as_ref().is_some_and(Construction::newer))
            || self.items.iter().any(|i| match i {
                Item::Angle(_) | Item::Circle(_) | Item::EqLine(_) => true,
                Item::Drop(drop) => drop.axis == "both",
                Item::Link(link) => {
                    link.ticks.is_some_and(|t| t != 0. && !t.is_nan())
                        || link.label.as_ref().and_then(|l| l.side.as_deref()) == Some("beside")
                }
                _ => false,
            })
    }
}
