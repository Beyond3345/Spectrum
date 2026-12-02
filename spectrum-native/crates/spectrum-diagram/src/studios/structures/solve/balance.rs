//! The solve's check: the loads, as it carried them, and the reactions it found sum to nothing.

use super::Reaction;
use crate::studios::kit::P;
use crate::studios::structures::model::{
    Dist, Member, Model, Part, Place, load_direction, per_length, sign,
};
use std::collections::HashMap;

pub(super) struct Point {
    pub at: P,
    /// What a message calls it: in en-AU (the code's heading) and in the UI's words.
    pub name: String,
    pub shown: String,
    pub real: Option<String>,
}

pub(super) struct Cut {
    pub s: f64,
    pub point: usize,
}

/// The cut nearest a distance along a member: where the solve puts a load there.
pub(super) fn cut_at<'a>(
    cuts_of: &'a HashMap<&str, Vec<Cut>>,
    member: &str,
    at: f64,
) -> Option<&'a Cut> {
    cuts_of.get(member).and_then(|cuts| {
        cuts.iter().reduce(|best, c| {
            if (c.s - at).abs() < (best.s - at).abs() {
                c
            } else {
                best
            }
        })
    })
}

pub(super) fn point_at(
    index: &HashMap<&str, usize>,
    cuts_of: &HashMap<&str, Vec<Cut>>,
    place: &Place,
) -> Option<usize> {
    match place {
        Place::Node(id) => index.get(id.as_str()).copied(),
        Place::Member(id, at) => cut_at(cuts_of, id, *at).map(|c| c.point),
    }
}

/// A distributed load's value s along its member.
pub(super) fn w_at(p: &Dist, s: f64) -> f64 {
    p.w1 + ((p.w2 - p.w1) * (s - p.from)) / (p.to - p.from)
}

/// The sum of every force and of their moments about the origin: x, y and turning.
#[allow(clippy::too_many_arguments, reason = "what the solve has at hand")]
pub(super) fn totals(
    model: &Model,
    all: &[&Member],
    loads: &[&Part],
    reactions: &[Reaction],
    cuts_of: &HashMap<&str, Vec<Cut>>,
    index: &HashMap<&str, usize>,
    points: &[Point],
    dofs: &[[Option<usize>; 3]],
) -> (f64, f64, f64) {
    let cut_at = |member: &str, at: f64| cut_at(cuts_of, member, at);
    let point_at = |place: &Place| point_at(index, cuts_of, place);
    let member_u = |on: &Place| match on {
        Place::Member(id, _) => all
            .iter()
            .find(|m| m.id == *id)
            .map(|m| model.frame_of(m).u),
        Place::Node(_) => None,
    };
    let (mut tx, mut ty, mut tm) = (0., 0., 0.);
    let mut add = |at: P, force: P, moment: f64| {
        tx += force.x;
        ty += force.y;
        tm += at.x * force.y - at.y * force.x + moment;
    };
    for r in reactions {
        add(
            model.node(&r.node).map_or(P::default(), |n| n.at),
            r.force,
            r.moment,
        );
    }
    for p in loads {
        match p {
            Part::Dist(p) => {
                let Some(m) = all.iter().find(|m| m.id == p.member) else {
                    continue;
                };
                let f = model.frame_of(m);
                // the load as the solve carries it: its ends at their cuts, its values there
                let (Some(from), Some(to)) = (cut_at(&m.id, p.from), cut_at(&m.id, p.to)) else {
                    continue;
                };
                let (from, to) = (from.s, to.s);
                #[allow(clippy::float_cmp, reason = "a load of no length has one value")]
                let at = |s: f64| if p.to == p.from { p.w1 } else { w_at(p, s) };
                let (w1, w2) = (at(from) * per_length(p, f.u), at(to) * per_length(p, f.u));
                let d = load_direction(p.angle, p.perp, Some(f.u));
                let span = to - from;
                let on = |c: f64| P::new(f.a.x + f.u.x * c, f.a.y + f.u.y * c);
                if sign(w1) * sign(w2) < 0. {
                    // a load whose ends have opposite signs: its two triangles
                    let zero = from + (span * w1) / (w1 - w2);
                    for (v1, v2, start, end) in [(w1, 0., from, zero), (0., w2, zero, to)] {
                        let s = end - start;
                        let c = start + (s * (v1 + 2. * v2)) / (3. * (v1 + v2));
                        let w = ((v1 + v2) / 2.) * s;
                        add(on(c), P::new(d.x * w, d.y * w), 0.);
                    }
                } else {
                    let total = ((w1 + w2) / 2.) * span;
                    let sum = w1 + w2;
                    let centre = if sum == 0. || sum.is_nan() {
                        from + span / 2.
                    } else {
                        from + (span * (w1 + 2. * w2)) / (3. * (w1 + w2))
                    };
                    add(on(centre), P::new(d.x * total, d.y * total), 0.);
                }
            }
            Part::Force(p) => {
                let Some(at) = point_at(&p.on) else { continue };
                let d = load_direction(p.angle, p.perp, member_u(&p.on));
                add(points[at].at, P::new(p.value * d.x, p.value * d.y), 0.);
            }
            Part::Moment(p) => {
                let Some(at) = point_at(&p.on) else { continue };
                if dofs[at][2].is_some() {
                    add(
                        points[at].at,
                        P::default(),
                        (if p.cw { -1. } else { 1. }) * p.value,
                    );
                }
            }
            _ => {}
        }
    }
    (tx, ty, tm)
}
