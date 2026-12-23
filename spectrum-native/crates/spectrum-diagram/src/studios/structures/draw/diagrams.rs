//! Forces along the members: the shear, bending moment and axial force diagrams, the deflected
//! shape, and a truss's member forces.

use super::{
    Block, Builder, Comp, Deflection, Extent, Fill, Ink, Item, anchor_for, declutter, extent_of,
    unit,
};
use crate::studios::kit::labels::{Anchor, Label};
use crate::studios::kit::{P, js_hypot};
use crate::studios::structures::model::{Deflections, Member, forward, sign};
use crate::studios::structures::solve::{
    Piece, displacement_at, eval_poly, extremes_inside, forces_at, roots_inside,
};

const fn component(piece: &Piece, c: Comp) -> &[f64; 4] {
    match c {
        Comp::N => &piece.n,
        Comp::V => &piece.v,
        Comp::M => &piece.m,
    }
}

const fn title(c: Comp) -> (&'static str, &'static str) {
    match c {
        Comp::N => ("Axial force", "$N$"),
        Comp::V => ("Shear force", "$V$"),
        Comp::M => ("Bending moment", "$M$"),
    }
}

const fn fill_of(c: Comp) -> Fill {
    match c {
        Comp::N => Fill::Axial,
        Comp::V => Fill::Shear,
        Comp::M => Fill::Moment,
    }
}

/// Where a member's diagram is labelled.
struct Mark {
    s: f64,
    v: f64,
    lean: f64,
    extreme: bool,
}

fn optional(at: P, tex: String, d: P, around: P) -> Item {
    Item::Text {
        label: Label {
            at,
            tex,
            anchor: anchor_for(d),
            around: Some(around),
            optional: true,
        },
        id: None,
        colour: None,
    }
}

impl Builder<'_> {
    fn pieces_of(&self, m: &Member) -> &[Piece] {
        self.solution.pieces.get(&m.id).map_or(&[], Vec::as_slice)
    }

    /// A member's left-hand normal, and the side its diagrams are plotted to.
    pub(super) fn side_of(&self, m: &Member) -> (P, P) {
        let n = self.frame(m).n;
        let sigma = if n.y > 1e-9 || (n.y.abs() <= 1e-9 && n.x < 0.) {
            1.
        } else {
            -1.
        };
        (n, n.times(sigma))
    }

    /// The offset of a value: V and N along the member's plotting side, M by the convention.
    fn offset_of(&self, m: &Member, c: Comp, v: f64) -> P {
        let (n, plot) = self.side_of(m);
        if c == Comp::M {
            n.times(if self.style.tension { -v } else { v })
        } else {
            plot.times(v)
        }
    }

    fn sample_member(&self, m: &Member, c: Comp) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        for p in self.pieces_of(m) {
            let f = component(p, c);
            let mut ts: Vec<f64> = (0..25u32).map(|i| (p.l * f64::from(i)) / 24.).collect();
            ts.extend(extremes_inside(f, p.l));
            ts.sort_by(f64::total_cmp);
            out.extend(ts.into_iter().map(|t| (p.s0 + t, eval_poly(f, t))));
        }
        out
    }

    /// Where to label a member's diagram: piece ends, both sides of a jump and extremes inside a
    /// piece. A value the one before it already gave isn't repeated, and zeros aren't labelled.
    /// Extremes come first.
    fn labels_of(&self, m: &Member, c: Comp, tolerance: f64) -> Vec<Mark> {
        let list = self.pieces_of(m);
        let mut out: Vec<Mark> = Vec::new();
        for (i, p) in list.iter().enumerate() {
            let f = component(p, c);
            let (v0, v1) = (eval_poly(f, 0.), eval_poly(f, p.l));
            let prev = i
                .checked_sub(1)
                .map(|before| eval_poly(component(&list[before], c), list[before].l));
            let next = list
                .get(i + 1)
                .map(|after| eval_poly(component(after, c), 0.));
            let jump_in = prev.is_some_and(|prev| (prev - v0).abs() >= tolerance);
            let jump_out = next.is_some_and(|next| (next - v1).abs() >= tolerance);
            out.push(Mark {
                s: p.s0,
                v: v0,
                lean: if jump_in { 1. } else { 0. },
                extreme: false,
            });
            out.extend(extremes_inside(f, p.l).into_iter().map(|t| Mark {
                s: p.s0 + t,
                v: eval_poly(f, t),
                lean: 0.,
                extreme: true,
            }));
            out.push(Mark {
                s: p.s0 + p.l,
                v: v1,
                lean: if jump_out { -1. } else { 0. },
                extreme: false,
            });
        }
        let before: Vec<f64> = out.iter().map(|x| x.v).collect();
        let mut kept: Vec<Mark> = out
            .into_iter()
            .enumerate()
            .filter(|(i, x)| *i == 0 || (x.v - before[i - 1]).abs() >= tolerance || x.lean > 0.)
            .map(|(_, x)| x)
            .filter(|x| x.v.abs() >= tolerance)
            .collect();
        kept.sort_by_key(|x| !x.extreme);
        kept
    }

    fn max_of(&self, c: Comp) -> f64 {
        self.all
            .iter()
            .flat_map(|m| self.sample_member(m, c))
            .fold(0., |max, (_, v)| max.max(v.abs()))
    }

    fn unit_of(&self, c: Comp) -> String {
        if c == Comp::M {
            self.moment_unit()
        } else {
            self.force_unit().to_owned()
        }
    }

    /// The diagrams the style draws, in order: one left out leaves no gap.
    fn shown(&self, list: &[Comp]) -> Vec<Comp> {
        let looks = &self.style.diagrams;
        list.iter()
            .copied()
            .filter(|c| match c {
                Comp::N => looks.axial.on,
                Comp::V => looks.shear.on,
                Comp::M => looks.moment.on,
            })
            .collect()
    }

    /// Where the shear is zero along a member: inside a piece, or changing sign at a load.
    fn zero_shear(&self, m: &Member) -> Vec<f64> {
        let list = self.pieces_of(m);
        let tiny = self.solution.tiny;
        let mut out = Vec::new();
        for (i, p) in list.iter().enumerate() {
            out.extend(roots_inside(&p.v, p.l).into_iter().map(|t| p.s0 + t));
            let before = eval_poly(&p.v, p.l);
            if let Some(after) = list.get(i + 1).map(|next| eval_poly(&next.v, 0.))
                && before.abs() > tiny
                && after.abs() > tiny
                && sign(before).to_bits() != sign(after).to_bits()
            {
                out.push(p.s0 + p.l);
            }
        }
        out
    }

    /// One member's diagram polygon and its labels, drawn from base points `base(s)` (cm) with
    /// `h` cm a unit. A frame's moments on the tension side are labelled by size.
    fn diagram_items(
        &self,
        m: &Member,
        c: Comp,
        base: &dyn Fn(f64) -> P,
        h: f64,
        tolerance: f64,
        sizes: bool,
    ) -> (Vec<Item>, Vec<Item>) {
        let f = self.frame(m);
        let samples = self.sample_member(m, c);
        if samples.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let at = |s: f64, v: f64| base(s).plus(self.offset_of(m, c, v).times(h));
        let mut pts = vec![base(0.)];
        pts.extend(samples.iter().map(|(s, v)| at(*s, *v)));
        pts.push(base(f.length));
        let shape = vec![Item::Line {
            pts,
            ink: Ink::Line,
            closed: true,
            fill: Some(fill_of(c)),
            arrow: None,
            id: None,
            controls: None,
            own: super::Own::default(),
        }];
        // a member drawn against its own way has its axes turned half a turn: V reads the same,
        // M the other way, so it reads as one drawn the other way would
        let sense = if c == Comp::M && !forward(f.u) {
            -1.
        } else {
            1.
        };
        let mut labels: Vec<Item> = Vec::new();
        // x from the member's start, on the axis, away from the diagram there
        if self.style.positions && c != Comp::N {
            for s in self.zero_shear(m) {
                let v = forces_at(self.solution, &m.id, s)[if c == Comp::V { 1 } else { 2 }];
                let d = if v.abs() > tolerance {
                    unit(self.offset_of(m, c, v)).times(-1.)
                } else {
                    self.side_of(m).1.times(-1.)
                };
                let x = if forward(f.u) { s } else { f.length - s };
                labels.push(Item::label(
                    base(s).plus(d.times(0.08)),
                    self.equals("x", x, self.length_unit()),
                    d,
                    base(s),
                    None,
                ));
            }
        }
        for mark in self.labels_of(m, c, tolerance) {
            let d = unit(
                unit(self.offset_of(m, c, mark.v))
                    .times(1.)
                    .plus(f.u.times(mark.lean * 0.9)),
            );
            let shown = if sizes { mark.v.abs() } else { sense * mark.v };
            let tex = self.si.borrow_mut().num(&self.fmt(shown));
            labels.push(optional(
                at(mark.s, mark.v).plus(d.times(0.08)),
                tex,
                d,
                at(mark.s, mark.v),
            ));
        }
        (shape, labels)
    }

    /// Every member's diagram for a component, the extremes' labels first and any that would
    /// overlap left out.
    fn component_items(
        &self,
        c: Comp,
        base: &dyn Fn(&Member, f64) -> P,
        h: f64,
        tolerance: f64,
        sizes: bool,
    ) -> Vec<Item> {
        let (mut shapes, mut labels) = (Vec::new(), Vec::new());
        for m in &self.all {
            let (shape, label) = self.diagram_items(m, c, &|s| base(m, s), h, tolerance, sizes);
            shapes.extend(shape);
            labels.extend(label);
        }
        shapes.extend(declutter(labels));
        shapes
    }

    // ─── the deflected shape ───

    /// A member's true displacement at s, in the drawing's length unit.
    fn moved(&self, m: &Member, s: f64) -> P {
        let f = self.frame(m);
        let (u, v) = displacement_at(self.solution, &m.id, s);
        f.u.times(u).plus(f.n.times(v))
    }

    /// Points along each piece of a member: the ends and 48 between.
    fn stations(&self, m: &Member) -> Vec<f64> {
        self.pieces_of(m)
            .iter()
            .flat_map(|p| (0..49u32).map(|i| p.s0 + (p.l * f64::from(i)) / 48.))
            .collect()
    }

    /// A diagram's height in cm a unit of force, its largest value `fit` cm high, and the least
    /// value that is labelled. A diagram of nothing but rounding stays on its member.
    fn height(&self, c: Comp, max: f64, fit: f64) -> (f64, f64) {
        let nothing = if c == Comp::M {
            self.solution.tiny_moment
        } else {
            self.solution.tiny
        };
        if max <= nothing {
            return (0., nothing.max(self.solution.tiny));
        }
        (fit / max, (max * 1e-6).max(self.solution.tiny))
    }

    /// The exaggeration in cm a unit of deflection, `fit` putting the largest at this many cm.
    fn exaggeration(&self, largest: f64, fit: f64) -> f64 {
        match self.style.deflection {
            Some(Deflection::Fit) => {
                if largest > 0. {
                    fit / largest
                } else {
                    0.
                }
            }
            Some(Deflection::Times(times)) => times * self.scale,
            None => 0.,
        }
    }

    /// The unit the deflections are labelled in; `None` where the drawing doesn't say enough of its
    /// stiffnesses for a value.
    fn deflection_unit(&self) -> Option<String> {
        let mut si = self.si.borrow_mut();
        let length = si.unit(self.length_unit());
        match self.model.deflections() {
            Deflections::True => Some(length),
            Deflections::PerEi => {
                let force = si.unit(self.force_unit());
                Some(format!("{force}\\,{length}$^3/EI$"))
            }
            Deflections::Unknown => None,
        }
    }

    /// A horizontal beam's diagrams, stacked under it on the same scale.
    pub(super) fn beam_diagrams(&self, above: &[Item]) -> Vec<Block> {
        let xs: Vec<f64> = self
            .all
            .iter()
            .flat_map(|m| [self.at_node(&m.a).x, self.at_node(&m.b).x])
            .collect();
        let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
        let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let axis = || Item::line(vec![P::new(min_x, 0.), P::new(max_x, 0.)], Ink::Axis);
        let mut cursor = extent_of(above).min_y - 0.3;
        let mut blocks = Vec::new();
        let wanted = self.shown(if self.max_of(Comp::N) > self.solution.tiny {
            &[Comp::N, Comp::V, Comp::M]
        } else {
            &[Comp::V, Comp::M]
        });
        let on_axis = |m: &Member, s: f64| P::new(self.along(&self.frame(m), s).x, 0.);
        for c in wanted {
            let max = self.max_of(c);
            let (h, tolerance) = self.height(c, max, 1.);
            let mut items = vec![axis()];
            items.extend(self.component_items(c, &on_axis, h, tolerance, false));
            let unit_tex = self.si.borrow_mut().unit(&self.unit_of(c));
            items.push(Item::text(
                P::new(min_x - 0.25, 0.),
                format!("{} ({unit_tex})", title(c).1),
                Anchor::East,
            ));
            let e = extent_of(&items);
            let y = cursor - e.max_y.max(0.35);
            blocks.push(Block {
                title: title(c).0.to_owned(),
                items,
                shift: Some(P::new(0., y)),
            });
            cursor = y + e.min_y.min(-0.35) - 0.3;
        }
        if self.style.deflection.is_some() {
            // the elastic curve on the beam's axis, and each member's largest deflection
            let curves: Vec<Vec<(f64, f64)>> = self
                .all
                .iter()
                .map(|m| {
                    self.stations(m)
                        .into_iter()
                        .map(|s| (s, self.moved(m, s).y))
                        .collect()
                })
                .collect();
            let largest = curves
                .iter()
                .flatten()
                .fold(0., |max: f64, (_, v)| max.max(v.abs()));
            let h = self.exaggeration(largest, 1.);
            let mut items = vec![axis()];
            for (m, curve) in self.all.iter().zip(&curves) {
                items.push(Item::line(
                    curve
                        .iter()
                        .map(|(s, v)| P::new(on_axis(m, *s).x, v * h))
                        .collect(),
                    Ink::Member,
                ));
            }
            let unit = self.deflection_unit();
            let mut labels = Vec::new();
            for (m, curve) in self.all.iter().zip(&curves) {
                let Some(peak) = curve
                    .iter()
                    .copied()
                    .reduce(|a, b| if b.1.abs() > a.1.abs() { b } else { a })
                else {
                    continue;
                };
                if h == 0. || h.is_nan() || peak.1.abs() <= largest * 1e-6 {
                    continue;
                }
                let d = P::new(0., sign(peak.1));
                let at = P::new(on_axis(m, peak.0).x, peak.1 * h);
                if unit.is_none() {
                    continue;
                }
                let tex = self.si.borrow_mut().num(&self.fmt(peak.1));
                labels.push(optional(at.plus(d.times(0.08)), tex, d, at));
            }
            items.extend(declutter(labels));
            let unit = unit.map_or_else(String::new, |unit| format!(" ({unit})"));
            items.push(Item::text(
                P::new(min_x - 0.25, 0.),
                format!("$\\delta${unit}"),
                Anchor::East,
            ));
            let e = extent_of(&items);
            let y = cursor - e.max_y.max(0.35);
            blocks.push(Block {
                title: "Deflected shape".to_owned(),
                items,
                shift: Some(P::new(0., y)),
            });
        }
        blocks
    }

    /// A frame's (or truss's) diagrams, each on a copy of it, in a grid beside the free-body
    /// diagram.
    pub(super) fn frame_diagrams(&self, fbd: &[Item]) -> Vec<Block> {
        let mut wanted: Vec<Option<Comp>> = self
            .shown(if self.all.iter().all(|m| m.bar) {
                &[Comp::N]
            } else {
                &[Comp::N, Comp::V, Comp::M]
            })
            .into_iter()
            .map(Some)
            .collect();
        if self.style.deflection.is_some() {
            wanted.push(None);
        }
        let pts: Vec<P> = self
            .model
            .nodes
            .iter()
            .filter(|n| self.all.iter().any(|m| m.a == n.id || m.b == n.id))
            .map(|n| self.p(n.at))
            .collect();
        let frame = Extent {
            min_x: pts.iter().fold(f64::INFINITY, |v, p| v.min(p.x)),
            max_x: pts.iter().fold(f64::NEG_INFINITY, |v, p| v.max(p.x)),
            min_y: pts.iter().fold(f64::INFINITY, |v, p| v.min(p.y)),
            max_y: pts.iter().fold(f64::NEG_INFINITY, |v, p| v.max(p.y)),
        };
        let size = (frame.max_x - frame.min_x)
            .max(frame.max_y - frame.min_y)
            .max(1.);
        let h_max = (0.18 * size).min(1.2);
        let pad = h_max + 0.8;
        let fe = extent_of(fbd);
        let dx = fe.max_x.max(frame.max_x + pad) - fe.min_x.min(frame.min_x - pad) + 0.6;
        let dy = fe.max_y.max(frame.max_y + pad) - fe.min_y.min(frame.min_y - pad) + 0.6;
        // two to a row, the free-body diagram first
        let spot = |i: usize| {
            #[allow(clippy::cast_precision_loss, reason = "a handful of diagrams")]
            P::new(((i + 1) % 2) as f64 * dx, -(i.div_ceil(2) as f64) * dy)
        };
        let corner = P::new(frame.min_x - pad + 0.3, frame.max_y + pad);
        let on_member = |m: &Member, s: f64| self.along(&self.frame(m), s);
        wanted
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                let Some(c) = c else {
                    return Block {
                        title: "Deflected shape".to_owned(),
                        items: self.frame_deflection(corner, h_max),
                        shift: Some(spot(i)),
                    };
                };
                let max = self.max_of(c);
                let (h, tolerance) = self.height(c, max, h_max);
                let mut items: Vec<Item> = self
                    .all
                    .iter()
                    .map(|m| Item::line(vec![self.at_node(&m.a), self.at_node(&m.b)], Ink::Line))
                    .collect();
                items.extend(self.component_items(
                    c,
                    &on_member,
                    h,
                    tolerance,
                    c == Comp::M && self.style.tension,
                ));
                let unit_tex = self.si.borrow_mut().unit(&self.unit_of(c));
                items.push(Item::text(
                    corner,
                    format!("{} ({unit_tex})", title(c).0),
                    Anchor::SouthWest,
                ));
                Block {
                    title: title(c).0.to_owned(),
                    items,
                    shift: Some(spot(i)),
                }
            })
            .collect()
    }

    /// A frame's deflected shape over its members, faint, and its largest displacement.
    fn frame_deflection(&self, corner: P, h_max: f64) -> Vec<Item> {
        let curves: Vec<Vec<(f64, P)>> = self
            .all
            .iter()
            .map(|m| {
                self.stations(m)
                    .into_iter()
                    .map(|s| (s, self.moved(m, s)))
                    .collect()
            })
            .collect();
        // the largest displacement, and whose it is
        let mut largest = (0., P::default());
        let mut owner: Option<usize> = None;
        for (i, curve) in curves.iter().enumerate() {
            for point in curve {
                if js_hypot(point.1.x, point.1.y) > js_hypot(largest.1.x, largest.1.y) {
                    largest = *point;
                    owner = Some(i);
                }
            }
        }
        let size = js_hypot(largest.1.x, largest.1.y);
        let h = self.exaggeration(size, h_max);
        let place = |m: &Member, (s, d): (f64, P)| self.along(&self.frame(m), s).plus(d.times(h));
        let mut items: Vec<Item> = self
            .all
            .iter()
            .map(|m| Item::line(vec![self.at_node(&m.a), self.at_node(&m.b)], Ink::Faint))
            .collect();
        for (m, curve) in self.all.iter().zip(&curves) {
            items.push(Item::line(
                curve.iter().map(|p| place(m, *p)).collect(),
                Ink::Member,
            ));
        }
        // a truss's EA is relative, so its deflections are to scale only against each other:
        // its values aren't labelled
        let value = self
            .deflection_unit()
            .filter(|_| self.all.iter().any(|m| !m.bar))
            .map(|unit| match self.model.deflections() {
                Deflections::PerEi => {
                    let size = self.si.borrow_mut().num(&self.fmt(size));
                    format!("$\\delta_{{\\max}} = {}$\\,{unit}", size.trim_matches('$'))
                }
                _ => self.equals("\\delta_{\\max}", size, self.length_unit()),
            });
        if let Some(owner) = owner
            && size > 0.
            && h != 0.
            && !h.is_nan()
            && let Some(value) = value
        {
            let peak = place(self.all[owner], largest);
            let d = unit(largest.1);
            items.push(Item::label(peak.plus(d.times(0.08)), value, d, peak, None));
        }
        let times = match self.style.deflection {
            Some(Deflection::Times(times)) => format!(" ($\\times {}$)", self.fmt(times)),
            _ => String::new(),
        };
        items.push(Item::text(
            corner,
            format!("Deflected shape{times}"),
            Anchor::SouthWest,
        ));
        items
    }

    pub(super) fn is_beam(&self) -> bool {
        let Some(first) = self.all.first() else {
            return false;
        };
        let level = |m: &Member| self.model.node(&m.a).map(|n| n.at.y.to_bits());
        self.all
            .iter()
            .all(|m| !m.bar && self.frame(m).u.y.abs() < 1e-9 && level(m) == level(first))
    }

    // ─── member forces ───

    fn axial_of(&self, m: &Member) -> f64 {
        forces_at(self.solution, &m.id, self.frame(m).length / 2.)[0]
    }

    pub(super) fn zero_force(&self, m: &Member) -> bool {
        self.axial_of(m).abs() < self.solution.tiny.max(1e-9)
    }

    pub(super) fn tc(v: f64) -> &'static str {
        if v > 0. { " (T)" } else { " (C)" }
    }

    pub(super) fn member_force_items(&self) -> Vec<Item> {
        self.all
            .iter()
            .map(|m| {
                let f = self.frame(m);
                let plot = self.side_of(m).1;
                let mid = self.p(self.model.point_along(m, f.length / 2., &f));
                let v = self.axial_of(m);
                let tex = if v.abs() < self.solution.tiny {
                    "$0$".to_owned()
                } else {
                    format!("{}{}", self.value(v.abs(), self.force_unit()), Self::tc(v))
                };
                Item::label(mid.plus(plot.times(0.1)), tex, plot, mid, Some(&m.id))
            })
            .collect()
    }
}
