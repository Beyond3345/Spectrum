//! The structure itself in a scene: members, supports, node letters, loads, settlements,
//! reactions, and the dimensions, labels, angles, axes and cuts.

use super::{Builder, GAP, Ink, Item, Keep, LOAD, Own, own, unit};
use crate::format::js_round;
use crate::studios::kit::labels::Anchor;
use crate::studios::kit::{P, js_hypot};
use crate::studios::structures::draw::Fill;
use crate::studios::structures::model::{
    Bend, Frame, Look, Member, Part, Place, bend_controls, bend_of, bend_peak, forward,
    load_direction, sign,
};
use crate::studios::structures::symbols::SUPPORT_DEPTH;
use std::f64::consts::PI;

impl Builder<'_> {
    /// A bent member's straight axis, faint and dashed, and its sag marked across to the curve
    /// where it's furthest (a little to one side, clear of a load at mid-span).
    fn axis_items(&self, m: &Member, f: &Frame, bend: &Bend) -> Vec<Item> {
        let mut out = vec![Item::line(vec![self.p(f.a), self.p(f.b)], Ink::Chord)];
        let label = bend.label.as_deref().unwrap_or("$\\delta$");
        if label.is_empty() {
            return out;
        }
        let s = bend_peak(bend) * f.length - (0.3 / self.scale).min(0.05 * f.length);
        let (from, to) = (self.along(f, s), self.p(self.model.point_along(m, s, f)));
        // too short for two arrowheads, a plain line
        out.push(Item::Line {
            pts: vec![from, to],
            ink: Ink::Dimension,
            closed: false,
            fill: None,
            arrow: (bend.sag.abs() * self.scale >= 0.4).then_some("<->"),
            id: Some(m.id.clone()),
            controls: None,
            own: Own::default(),
        });
        let d = f.u.times(if forward(f.u) { 1. } else { -1. });
        let mid = from.plus(to).times(0.5);
        out.push(Item::label(
            mid.plus(d.times(0.06)),
            label,
            d,
            mid,
            Some(&m.id),
        ));
        out
    }

    /// Members, each between lo and hi along it when clipped.
    pub(super) fn member_items(
        &self,
        keep: &dyn Fn(&Member) -> Option<(f64, f64)>,
        zero: Option<&[&str]>,
    ) -> Vec<Item> {
        let mut out = Vec::new();
        for m in &self.all {
            let Some(range) = keep(m) else { continue };
            let f = self.frame(m);
            let ink = if zero.is_some_and(|z| z.contains(&m.id.as_str())) {
                Ink::Zero
            } else if m.bar {
                Ink::Bar
            } else {
                Ink::Member
            };
            let line = |pts: Vec<P>, controls: Option<[P; 2]>| Item::Line {
                pts,
                ink,
                closed: false,
                fill: None,
                arrow: None,
                id: Some(m.id.clone()),
                controls,
                own: own(&m.look, true),
            };
            let Some(bend) = bend_of(m) else {
                let ends = [range.0, range.1]
                    .iter()
                    .map(|s| self.along(&f, s.min(f.length)))
                    .collect();
                out.push(line(ends, None));
                continue;
            };
            let whole = range.0 <= 0. && range.1 >= f.length;
            // whole, the curve as TikZ draws it; cut by a section, the part kept as points along it
            let (lo, hi) = (range.0.max(0.), range.1.min(f.length));
            if whole {
                let (a, b) = (self.p(f.a), self.p(f.b));
                let scaled = Frame { a, b, ..f };
                out.push(line(
                    vec![a, b],
                    Some(bend_controls(&scaled, bend, bend.sag * self.scale)),
                ));
            } else {
                let pts = (0..25u32)
                    .map(|i| {
                        self.p(self
                            .model
                            .point_along(m, lo + ((hi - lo) * f64::from(i)) / 24., &f))
                    })
                    .collect();
                out.push(line(pts, None));
            }
        }
        // hinges, released ends and truss joints, over the members
        for m in &self.all {
            let Some(range) = keep(m) else { continue };
            let Some(release) = m.release.filter(|_| !m.bar) else {
                continue;
            };
            let f = self.frame(m);
            for (end, released) in release.iter().enumerate() {
                let last = end == 1;
                let at = if last { f.length } else { 0. };
                let near = if bend_of(m).is_some() {
                    let s = if last {
                        f.length - 0.15 / self.scale
                    } else {
                        0.15 / self.scale
                    };
                    self.p(self.model.point_along(m, s, &f))
                } else {
                    self.p(if last { f.b } else { f.a })
                        .plus(f.u.times(if last { -0.15 } else { 0.15 }))
                };
                let hinged = self
                    .model
                    .node(if last { &m.b } else { &m.a })
                    .is_some_and(|n| n.hinge);
                if *released && !hinged && range.0 <= at && at <= range.1 {
                    out.push(Item::Dot {
                        at: near,
                        r: 0.06,
                        open: true,
                    });
                }
            }
        }
        let mut shown: Vec<&str> = Vec::new();
        for m in &self.all {
            let Some(r) = keep(m) else { continue };
            if r.0 <= 0. {
                shown.push(&m.a);
            }
            if r.1 >= self.frame(m).length {
                shown.push(&m.b);
            }
        }
        for n in &self.model.nodes {
            if !shown.contains(&n.id.as_str()) {
                continue;
            }
            let on: Vec<&&Member> = self
                .all
                .iter()
                .filter(|m| m.a == n.id || m.b == n.id)
                .collect();
            let at = self.p(n.at);
            if n.hinge {
                out.push(pic("hinge", at, 0.));
            } else if !on.is_empty() && on.iter().all(|m| m.bar) {
                out.push(Item::Dot {
                    at,
                    r: 0.06,
                    open: true,
                });
            }
            // a shear release: its two strokes square to the member that carries the node
            if let Some(carrier) = on.iter().find(|m| !m.bar).filter(|_| n.shear) {
                let u = self.frame(carrier).u;
                out.push(pic("shear", at, js_round((u.y.atan2(u.x) * 180.) / PI)));
            }
        }
        out
    }

    pub(super) fn support_items(&self, keep_node: &dyn Fn(&str) -> bool, faint: bool) -> Vec<Item> {
        self.model
            .supports()
            .filter(|s| self.model.node(&s.node).is_some() && keep_node(&s.node))
            .map(|s| Item::Pic {
                name: s.kind.clone(),
                at: self.at_node(&s.node),
                rotate: s.angle,
                id: Some(s.id.clone()),
                faint,
                colour: own(&s.look, false).colour,
            })
            .collect()
    }

    pub(super) fn name_items(&self, keep_node: &dyn Fn(&str) -> bool) -> Vec<Item> {
        if !self.style.names {
            return Vec::new();
        }
        let mut out = Vec::new();
        for n in &self.model.nodes {
            let Some(name) = n.name.as_ref().filter(|_| keep_node(&n.id)) else {
                continue;
            };
            let away = self.all.iter().filter(|m| m.a == n.id || m.b == n.id).fold(
                P::default(),
                |sum, m| {
                    let f = self.frame(m);
                    sum.plus(if m.a == n.id { f.u } else { f.u.times(-1.) })
                },
            );
            let supported = self.model.supports().any(|s| s.node == n.id);
            let down = if supported {
                P::new(0., -1.2)
            } else {
                P::default()
            };
            let mut d = unit(away.plus(down).times(-1.));
            if d.x == 0. && d.y == 0. {
                d = unit(P::new(-1., 1.));
            }
            // up and to one side reads best beside a horizontal member
            if d.y.abs() < 0.3 {
                d = unit(P::new(d.x, 0.8));
            }
            let at = self.p(n.at);
            out.push(Item::label(
                at.plus(d.times(0.18)),
                format!("${name}$"),
                d,
                at,
                Some(&n.id),
            ));
        }
        out
    }

    // ─── loads ───

    /// A force arrow ending at a point, with its label at the tail; a load's own colour and
    /// thickness on both.
    #[allow(
        clippy::too_many_arguments,
        reason = "2.8's arrowTo, argument for argument"
    )]
    pub(super) fn arrow_to(
        &self,
        at: P,
        d: P,
        tex: String,
        ink: Ink,
        id: Option<&str>,
        length: f64,
        look: &Look,
    ) -> [Item; 2] {
        let tip = at.plus(d.times(-GAP));
        let tail = tip.plus(d.times(-length));
        [
            Item::arrow(vec![tail, tip], ink, id, own(look, true)),
            Item::label(tail.plus(d.times(-0.05)), tex, d.times(-1.), tail, id)
                .coloured(&own(look, false)),
        ]
    }

    /// A moment arc around a point, anticlockwise when ccw, with its label towards `label`.
    #[allow(
        clippy::too_many_arguments,
        reason = "2.8's momentAt, argument for argument"
    )]
    pub(super) fn moment_at(
        &self,
        at: P,
        ccw: bool,
        tex: String,
        ink: Ink,
        id: Option<&str>,
        r: f64,
        label: P,
        look: &Look,
    ) -> [Item; 2] {
        [
            Item::Arc {
                c: at,
                r,
                from: if ccw { -60. } else { 210. },
                to: if ccw { 210. } else { -60. },
                ink,
                id: id.map(str::to_owned),
                own: own(look, true),
            },
            Item::label(at.plus(label.times(r + 0.08)), tex, label, at, id)
                .coloured(&own(look, false)),
        ]
    }

    /// Loads, those on clipped members only between lo and hi.
    #[allow(clippy::too_many_lines, reason = "2.8's loadItems, in its order")]
    pub(super) fn load_items(&self, keep_place: &dyn Fn(&Part) -> Keep) -> Vec<Item> {
        let mut out = Vec::new();
        let scale = self.scale;
        for part in &self.model.parts {
            if !matches!(part, Part::Force(_) | Part::Moment(_) | Part::Dist(_)) {
                continue;
            }
            let kept = keep_place(part);
            if kept == Keep::No {
                continue;
            }
            match part {
                Part::Dist(p) => {
                    let Some(m) = self.member_of(&p.member) else {
                        continue;
                    };
                    let f = self.frame(m);
                    let (lo, hi) = match kept {
                        Keep::Range(lo, hi) => (lo, hi),
                        _ => (f64::NEG_INFINITY, f64::INFINITY),
                    };
                    let from = p.from.min(p.to).max(lo).max(0.);
                    let to = p.from.max(p.to).min(hi).min(f.length);
                    if to - from <= 1e-9 * f.length {
                        continue;
                    }
                    let span = p.to - p.from;
                    let over = if span == 0. || span.is_nan() {
                        1.
                    } else {
                        span
                    };
                    let w = |s: f64| p.w1 + ((p.w2 - p.w1) * (s - p.from)) / over;
                    // a load that changes sign has each part on its own side
                    let or = |a: f64, b: f64| if a == 0. || a.is_nan() { b } else { a };
                    let side_at = |s: f64| or(or(sign(w(s)), sign(p.w1 + p.w2)), 1.);
                    let d = load_direction(p.angle, p.perp, Some(f.u));
                    let rise = |s: f64| 0.15 + (0.5 * w(s).abs()) / self.w_max;
                    // a vertical load per horizontal length is drawn on plan: a level band over
                    // the member's highest point, its arrows short and alike
                    let flat = p.projected && d.x.abs() < 1e-9 && f.u.y.abs() > 1e-9;
                    let bent = bend_of(m).is_some();
                    let on_member = |s: f64, side: f64| {
                        let at = if bent {
                            self.model.point_along(m, s, &f)
                        } else {
                            f.a.plus(f.u.times(s))
                        };
                        self.p(at).plus(d.times(-GAP * side))
                    };
                    let level = |side: f64| {
                        let (a, b) = (on_member(from, side).y, on_member(to, side).y);
                        if -d.y * side > 0. { a.max(b) } else { a.min(b) }
                    };
                    let base = |s: f64, side: f64| {
                        if flat {
                            P::new(on_member(s, side).x, level(side))
                        } else {
                            on_member(s, side)
                        }
                    };
                    let top = |s: f64, side: f64| base(s, side).plus(d.times(-side * rise(s)));
                    let length_cm = (to - from) * scale;
                    #[allow(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "a count of arrows"
                    )]
                    let count = (js_round(length_cm / 0.4) + 1.).max(2.) as u32;
                    #[allow(clippy::float_cmp, reason = "a uniform load has no zero")]
                    let zero = if p.w1 == p.w2 {
                        f64::NAN
                    } else {
                        p.from + ((p.to - p.from) * p.w1) / (p.w1 - p.w2)
                    };
                    let spans = if zero > from + 1e-9 * f.length && zero < to - 1e-9 * f.length {
                        vec![(from, zero), (zero, to)]
                    } else {
                        vec![(from, to)]
                    };
                    for (a, b) in spans {
                        let side = side_at((a + b) / 2.);
                        // along a bent member, the band follows its curve
                        let run: Vec<f64> = if bent {
                            (0..17u32)
                                .map(|i| a + ((b - a) * f64::from(i)) / 16.)
                                .collect()
                        } else {
                            vec![a, b]
                        };
                        let mut pts: Vec<P> = run.iter().map(|s| base(*s, side)).collect();
                        pts.extend(run.iter().rev().map(|s| top(*s, side)));
                        out.push(Item::Line {
                            pts,
                            ink: Ink::Line,
                            closed: true,
                            fill: Some(Fill::Load),
                            arrow: None,
                            id: Some(p.id.clone()),
                            controls: None,
                            own: own(&p.look, false),
                        });
                    }
                    for i in 0..count {
                        let s = from + ((to - from) * f64::from(i)) / f64::from(count - 1);
                        if w(s).abs() > 1e-9 * self.w_max {
                            let side = side_at(s);
                            out.push(Item::arrow(
                                vec![top(s, side), base(s, side)],
                                Ink::Load,
                                Some(&p.id),
                                own(&p.look, true),
                            ));
                        }
                    }
                    let unit_tex = format!("{}/{}", self.force_unit(), self.length_unit());
                    let mut label = |s: f64, tex: String| {
                        let side = side_at(s);
                        let e = d.times(side);
                        let top = top(s, side);
                        out.push(
                            Item::label(
                                top.plus(e.times(-0.05)),
                                tex,
                                e.times(-1.),
                                top,
                                Some(&p.id),
                            )
                            .coloured(&own(&p.look, false)),
                        );
                    };
                    let tiny = 1e-9 * self.w_max;
                    if let Some(text) = &p.label {
                        label((from + to) / 2., text.clone());
                    } else if (w(from) - w(to)).abs() < tiny {
                        label((from + to) / 2., self.value(w(from).abs(), &unit_tex));
                    } else {
                        if w(from).abs() > tiny {
                            label(from, self.value(w(from).abs(), &unit_tex));
                        }
                        if w(to).abs() > tiny {
                            label(to, self.value(w(to).abs(), &unit_tex));
                        }
                    }
                }
                Part::Force(p) => {
                    let at = self.p(self.model.place_at(&p.on));
                    let u = match &p.on {
                        Place::Member(id, _) => self.member_of(id).map(|m| self.frame(m).u),
                        Place::Node(_) => None,
                    };
                    let d = load_direction(p.angle, p.perp, u).times(if p.value < 0. {
                        -1.
                    } else {
                        1.
                    });
                    let tex = p
                        .label
                        .clone()
                        .unwrap_or_else(|| self.value(p.value.abs(), self.force_unit()));
                    out.extend(self.arrow_to(at, d, tex, Ink::Load, Some(&p.id), LOAD, &p.look));
                }
                Part::Moment(p) => {
                    let at = self.p(self.model.place_at(&p.on));
                    let ccw = !p.cw == (p.value >= 0.);
                    let tex = p
                        .label
                        .clone()
                        .unwrap_or_else(|| self.value(p.value.abs(), &self.moment_unit()));
                    out.extend(self.moment_at(
                        at,
                        ccw,
                        tex,
                        Ink::Load,
                        Some(&p.id),
                        0.35,
                        P::new(0., 1.),
                        &p.look,
                    ));
                }
                _ => {}
            }
        }
        out
    }

    /// Each settling support's settlement, under it.
    pub(super) fn settle_items(&self, keep_node: &dyn Fn(&str) -> bool) -> Vec<Item> {
        let mut out = Vec::new();
        for s in self.model.supports() {
            let Some(settle) = s.settle.filter(|v| *v != 0. && !v.is_nan()) else {
                continue;
            };
            if self.model.node(&s.node).is_none() || !keep_node(&s.node) {
                continue;
            }
            let at = self.at_node(&s.node);
            let length = self.length_unit();
            let tex = match self.name_of(&s.node) {
                Some(name) => self.equals(&format!("\\Delta_{{{name}}}"), settle, length),
                None => self.value(settle, length),
            };
            let mut item = Item::text(
                at.plus(P::new(0.1, -SUPPORT_DEPTH - 0.05)),
                tex,
                Anchor::NorthWest,
            )
            .with_id(&s.id);
            if let Item::Text { label, .. } = &mut item {
                label.around = Some(at);
            }
            out.push(item);
        }
        out
    }

    // ─── reactions ───

    pub(super) fn reaction_items(&self, keep_node: &dyn Fn(&str) -> bool) -> Vec<Item> {
        let mut out = Vec::new();
        if !self.solved {
            return out;
        }
        let none = Look::default();
        for r in &self.solution.reactions {
            if !keep_node(&r.node) || self.model.node(&r.node).is_none() {
                continue;
            }
            let support = self.model.parts.iter().find_map(|p| match p {
                Part::Support(s) if s.id == r.support => Some(s),
                _ => None,
            });
            let at = self.at_node(&r.node);
            let name = self.name_of(&r.node);
            let tex = |sub: &str, v: f64, unit: &str| match name {
                Some(name) => self.equals(&format!("{name}{sub}"), v.abs(), unit),
                None => self.value(v.abs(), unit),
            };
            let single =
                support.filter(|s| matches!(s.kind.as_str(), "roller" | "spring" | "guided"));
            let forces: Vec<(P, f64, &str)> = match single {
                Some(s) => vec![(
                    r.force,
                    js_hypot(r.force.x, r.force.y),
                    if s.angle == 0. { "_y" } else { "" },
                )],
                None => vec![
                    (P::new(r.force.x, 0.), r.force.x, "_x"),
                    (P::new(0., r.force.y), r.force.y, "_y"),
                ],
            };
            for (force, v, sub) in forces {
                if v.abs() > self.solution.tiny {
                    out.extend(self.arrow_to(
                        at,
                        unit(force),
                        tex(sub, v, self.force_unit()),
                        Ink::Reaction,
                        Some(&r.support),
                        LOAD,
                        &none,
                    ));
                }
            }
            if r.moment.abs() > self.solution.tiny_moment {
                let unit_tex = self.moment_unit();
                let tex = match name {
                    Some(name) => self.equals(&format!("M_{{{name}}}"), r.moment.abs(), &unit_tex),
                    None => self.value(r.moment.abs(), &unit_tex),
                };
                out.extend(self.moment_at(
                    at,
                    r.moment > 0.,
                    tex,
                    Ink::Reaction,
                    Some(&r.support),
                    0.45,
                    unit(P::new(-1., 0.6)),
                    &none,
                ));
            }
        }
        out
    }

    // ─── dimensions, labels, angles, axes and cuts ───

    #[allow(clippy::too_many_lines, reason = "2.8's noteItems, in its order")]
    pub(super) fn note_items(&self, with_cuts: bool, floor: f64) -> Vec<Item> {
        let mut out = Vec::new();
        let scale = self.scale;
        for part in &self.model.parts {
            match part {
                Part::Dim(p) => {
                    let (Some(a), Some(b)) = (self.model.node(&p.a), self.model.node(&p.b)) else {
                        continue;
                    };
                    let (a, b) = (a.at, b.at);
                    // the dimension line's ends, the way out from the structure to it, and the
                    // length it gives
                    let (s, t) = (self.p(a), self.p(b));
                    let side = {
                        let side = sign(p.offset);
                        if side == 0. || side.is_nan() {
                            -1.
                        } else {
                            side
                        }
                    };
                    let (s, t, n, length) = match p.dir.as_str() {
                        "h" => {
                            let y = if side < 0. {
                                (s.y.min(t.y) + p.offset * scale).min(floor)
                            } else {
                                s.y.max(t.y) + p.offset * scale
                            };
                            (
                                P::new(s.x, y),
                                P::new(t.x, y),
                                P::new(0., side),
                                (b.x - a.x).abs(),
                            )
                        }
                        "v" => {
                            let x = (if side < 0. {
                                s.x.min(t.x)
                            } else {
                                s.x.max(t.x)
                            }) + p.offset * scale;
                            (
                                P::new(x, s.y),
                                P::new(x, t.y),
                                P::new(side, 0.),
                                (b.y - a.y).abs(),
                            )
                        }
                        _ => {
                            let u = unit(t.minus(s));
                            let n = P::new(-u.y, u.x).times(side);
                            let off = n.times(p.offset.abs() * scale);
                            (
                                s.plus(off),
                                t.plus(off),
                                n,
                                js_hypot((b.x - a.x), b.y - a.y),
                            )
                        }
                    };
                    let look = own(&p.look, true);
                    let line = |pts: Vec<P>, arrow: Option<&'static str>| Item::Line {
                        pts,
                        ink: Ink::Dimension,
                        closed: false,
                        fill: None,
                        arrow,
                        id: Some(p.id.clone()),
                        controls: None,
                        own: look.clone(),
                    };
                    // short extension lines, which never cross the supports or reaction arrows
                    for end in [s, t] {
                        out.push(line(
                            vec![end.plus(n.times(-0.35)), end.plus(n.times(0.1))],
                            None,
                        ));
                    }
                    out.push(line(vec![s, t], Some("<->")));
                    let mid = s.plus(t).times(0.5);
                    let tex = p
                        .label
                        .clone()
                        .unwrap_or_else(|| self.value(length, self.length_unit()));
                    out.push(
                        Item::label(mid.plus(n.times(0.06)), tex, n, mid, Some(&p.id))
                            .coloured(&own(&p.look, false)),
                    );
                }
                Part::Member(p) => {
                    // a bent member's axis, over the loads on it
                    if let Some(bend) = self.member_of(&p.id).and_then(bend_of).filter(|b| b.ghost)
                    {
                        out.extend(self.axis_items(p, &self.frame(p), bend));
                    }
                }
                Part::Note(p) => out.push(
                    Item::text(self.p(p.at), p.text.clone(), Anchor::Center)
                        .with_id(&p.id)
                        .coloured(&own(&p.look, false)),
                ),
                Part::Angle(p) => {
                    let Some(n) = self.model.node(&p.node) else {
                        continue;
                    };
                    let to = if p.to > p.from { p.to } else { p.to + 360. };
                    let c = self.p(n.at);
                    out.push(Item::Arc {
                        c,
                        r: 0.7,
                        from: p.from,
                        to,
                        ink: Ink::Dimension,
                        id: Some(p.id.clone()),
                        own: own(&p.look, true),
                    });
                    let mid = (((p.from + to) / 2.) * PI) / 180.;
                    let d = P::new(mid.cos(), mid.sin());
                    if let Some(label) = &p.label {
                        out.push(
                            Item::label(c.plus(d.times(0.78)), label.clone(), d, c, Some(&p.id))
                                .coloured(&own(&p.look, false)),
                        );
                    }
                }
                Part::Axes { id, at } => {
                    let at = self.p(*at);
                    for tip in [P::new(0.9, 0.), P::new(0., 0.9)] {
                        out.push(Item::arrow(
                            vec![at, at.plus(tip)],
                            Ink::Axis,
                            Some(id),
                            Own::default(),
                        ));
                    }
                    out.push(
                        Item::text(at.plus(P::new(0.95, 0.)), "$x$", Anchor::West).with_id(id),
                    );
                    out.push(
                        Item::text(at.plus(P::new(0., 0.95)), "$y$", Anchor::South).with_id(id),
                    );
                }
                Part::Cut(p) if with_cuts => {
                    out.push(Item::line(vec![self.p(p.p), self.p(p.q)], Ink::Cut).with_id(&p.id));
                }
                _ => {}
            }
        }
        out
    }
}

fn pic(name: &str, at: P, rotate: f64) -> Item {
    Item::Pic {
        name: name.to_owned(),
        at,
        rotate,
        id: None,
        faint: false,
        colour: None,
    }
}
