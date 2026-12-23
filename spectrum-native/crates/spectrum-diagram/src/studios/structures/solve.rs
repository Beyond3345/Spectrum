//! The structure solved (2.8's `structures/solve.ts`, its arithmetic in its order): a 2D
//! direct-stiffness solver with three freedoms a node (two for a truss joint), frame elements with
//! released ends by static condensation, truss bars, consistent loads for point, uniform and
//! linearly varying loads, supports as constrained freedoms (turned for inclined ones) and springs
//! on the diagonal, solved by Gaussian elimination with partial pivoting. A determinate structure
//! gets its exact equilibrium answer whatever its stiffnesses; an indeterminate one uses the
//! relative EI and EA. Members are cut at every load so the forces along each piece are exact
//! polynomials, and so is the deflection (M/EI twice integrated).
//!
//! The solve's lengths are fractions of the longest member, Lc, with EI as typed: its forces are
//! the true ones, and its displacements the true ones over Lc² (in lengths of Lc).

mod balance;
mod count;
mod matrix;
mod poly;

pub(crate) use count::indeterminacy;
pub(crate) use poly::{eval_poly, extremes_inside, roots_inside};

use super::model::{Member, Model, Part, Place, Support, load_direction, per_length};
use crate::i18n::{t, tf};
use crate::studios::kit::{P, js_hypot};
use balance::{Cut, Point, point_at, totals, w_at};
use count::{holds_turning, restraints, slid_ends};
use matrix::{Element, M6, condense, gauss, invert_small, local_loads, local_stiffness, transform};
use spectrum_ui::i18n::{Locale, Message, diagram::structures::Key as K};
use std::collections::HashMap;
use std::fmt::Display;

/// Forces along a piece of a member, as polynomials in s, 0 to L from the piece's start (N
/// tension, V and M beam signs).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Piece {
    /// Where it starts along its member.
    pub s0: f64,
    pub l: f64,
    pub n: [f64; 4],
    pub v: [f64; 4],
    pub m: [f64; 4],
    /// The displacement across the piece, along its left-hand normal.
    pub d: Vec<f64>,
    /// The displacement along it at its two ends.
    pub u: [f64; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reaction {
    pub support: String,
    pub node: String,
    /// The support's force on the structure.
    pub force: P,
    /// Anticlockwise.
    pub moment: f64,
    /// The force along the support's own directions: along its surface, out of it.
    pub local: [f64; 2],
}

/// What a member's end does to its node.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct EndForce {
    pub force: P,
    pub moment: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Status {
    Empty(String),
    Ok { text: String, degree: i64 },
    Unstable { text: String, node: Option<String> },
    Error(String),
}

impl Status {
    pub fn text(&self) -> &str {
        match self {
            Self::Empty(text)
            | Self::Error(text)
            | Self::Ok { text, .. }
            | Self::Unstable { text, .. } => text,
        }
    }

    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Ok { .. })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Solution {
    pub status: Status,
    pub reactions: Vec<Reaction>,
    pub pieces: HashMap<String, Vec<Piece>>,
    /// Each member's ends, a then b.
    pub ends: HashMap<String, [EndForce; 2]>,
    /// Results this small are zero: a millionth of the largest load.
    pub tiny: f64,
    /// The same for moments: times the longest member.
    pub tiny_moment: f64,
    /// The status in the UI's words, for the inspector (the code's heading has `status`'s en-AU).
    pub shown: String,
    /// Notes beside the status, in the UI's words: a moment on a hinge, a load off its member.
    pub notes: Vec<String>,
}

/// A message in en-AU, as the code's heading keeps it, and in the UI's words.
fn said(key: K, en: &[(&str, &dyn Display)], shown: &[(&str, &dyn Display)]) -> (String, String) {
    (key.fill(Locale::EnAu, en), tf(key, shown))
}

// ─── the solve ───

const DIRECTIONS: [K; 3] = [K::Sideways, K::UpAndDown, K::ByTurning];

struct Prepared<'a> {
    e: Element<'a>,
    k: M6,
    f: [f64; 6],
    released: Vec<usize>,
    t: M6,
    map: [Option<usize>; 6],
}

fn failed(status: Status, shown: String, notes: Vec<String>) -> Solution {
    Solution {
        status,
        shown,
        reactions: Vec::new(),
        pieces: HashMap::new(),
        ends: HashMap::new(),
        tiny: 0.,
        tiny_moment: 0.,
        notes,
    }
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "2.8's solve, kept in one piece and in its order so its numbers come out the same"
)]
pub(crate) fn solve(model: &Model) -> Solution {
    let mut notes: Vec<String> = Vec::new();
    let all: Vec<&Member> = model
        .members()
        .filter(|m| {
            model.node(&m.a).is_some()
                && model.node(&m.b).is_some()
                && model.frame_of(m).length > 0.
        })
        .collect();
    if all.is_empty() {
        let (text, shown) = said(K::SolveEmpty, &[], &[]);
        return failed(Status::Empty(text), shown, notes);
    }

    // lengths in the solve are fractions of the largest member, so millimetres and metres solve alike
    let lc = all
        .iter()
        .map(|m| model.frame_of(m).length)
        .fold(f64::NEG_INFINITY, f64::max);
    let loads: Vec<&Part> = model
        .parts
        .iter()
        .filter(|p| matches!(p, Part::Force(_) | Part::Moment(_) | Part::Dist(_)))
        .collect();

    // ─── pieces: each member cut at its loads ───
    let mut index: HashMap<&str, usize> = HashMap::new();
    let mut points: Vec<Point> = Vec::new();
    let mut elements: Vec<Element> = Vec::new();
    let slid = slid_ends(model);
    let ei_ref = all
        .iter()
        .filter(|m| !m.bar)
        .map(|m| m.ei.filter(|ei| *ei > 0.).unwrap_or(1.))
        .fold(f64::NEG_INFINITY, f64::max);
    let ei_ref = if ei_ref.is_finite() { ei_ref } else { 1. };
    // where along each member its cuts are, and the point index at each
    let mut cuts_of: HashMap<&str, Vec<Cut>> = HashMap::new();
    for &m in &all {
        let f = model.frame_of(m);
        let l = f.length;
        // loads closer than this to a joint or each other act there
        let tol = l * 1e-3;
        let within = |s: f64| l.min(s).max(0.);
        let mut stops = vec![0., l];
        for p in &loads {
            match p {
                Part::Dist(d) if d.member == m.id => {
                    stops.push(within(d.from));
                    stops.push(within(d.to));
                }
                Part::Force(super::model::Force {
                    on: Place::Member(id, at),
                    ..
                })
                | Part::Moment(super::model::Moment {
                    on: Place::Member(id, at),
                    ..
                }) if *id == m.id => stops.push(within(*at)),
                _ => {}
            }
        }
        stops.sort_by(f64::total_cmp);
        let mut sorted: Vec<f64> = Vec::new();
        for s in stops {
            #[allow(
                clippy::neg_cmp_op_on_partial_ord,
                reason = "as JavaScript compares: a stop that isn't a number is kept"
            )]
            if sorted.last().is_none_or(|last| !(s - last <= tol)) {
                sorted.push(s);
            }
        }
        if let Some(last) = sorted.last_mut()
            && *last < l
        {
            *last = l;
        }
        let on_bar = m.bar
            && (sorted.len() > 2
                || loads
                    .iter()
                    .any(|p| matches!(p, Part::Dist(d) if d.member == m.id)));
        if on_bar {
            let name = model.member_name(m);
            let (text, shown) = said(K::SolveOnBar, &[("name", &name)], &[("name", &name)]);
            return failed(Status::Error(text), shown, notes);
        }
        let mut cuts: Vec<Cut> = Vec::with_capacity(sorted.len());
        for (i, s) in sorted.iter().enumerate() {
            let end = if i == 0 {
                Some(m.a.as_str())
            } else if i == sorted.len() - 1 {
                Some(m.b.as_str())
            } else {
                None
            };
            let point = if let Some(id) = end {
                *index.entry(id).or_insert_with(|| {
                    let n = model.node(id);
                    let (name, shown) = match n.and_then(|n| n.name.as_ref()) {
                        Some(name) => said(K::NodeNamed, &[("name", name)], &[("name", name)]),
                        None => said(K::ANode, &[], &[]),
                    };
                    points.push(Point {
                        at: n.map_or(P::default(), |n| n.at),
                        name,
                        shown,
                        real: Some(id.to_owned()),
                    });
                    points.len() - 1
                })
            } else {
                let member = model.member_name(m);
                let (name, shown) =
                    said(K::MemberNamed, &[("name", &member)], &[("name", &member)]);
                points.push(Point {
                    at: P::new(f.a.x + f.u.x * s, f.a.y + f.u.y * s),
                    name,
                    shown,
                    real: None,
                });
                points.len() - 1
            };
            cuts.push(Cut { s: *s, point });
        }
        for i in 0..cuts.len().saturating_sub(1) {
            let (from, to) = (cuts[i].s, cuts[i + 1].s);
            let last = i == cuts.len() - 2;
            let hinge = |id: &str| model.node(id).is_some_and(|n| n.hinge);
            let mut e = Element {
                member: m,
                s0: from,
                l: to - from,
                nodes: [cuts[i].point, cuts[i + 1].point],
                released: [
                    i == 0 && !m.bar && (m.release.is_some_and(|r| r[0]) || hinge(&m.a)),
                    last && !m.bar && (m.release.is_some_and(|r| r[1]) || hinge(&m.b)),
                ],
                bar: m.bar,
                slid: [
                    i == 0 && slid.contains(&(m.id.clone(), 0)),
                    last && slid.contains(&(m.id.clone(), 1)),
                ],
                ei: m.ei.filter(|ei| *ei > 0.).unwrap_or(1.),
                ea: m.ea.filter(|ea| *ea > 0.).unwrap_or(1.) * ei_ref,
                c: f.u.x,
                s: f.u.y,
                p: [0., 0.],
                q: [0., 0.],
            };
            for p in &loads {
                let Part::Dist(p) = p else { continue };
                if p.member != m.id || p.to - p.from <= tol {
                    continue;
                }
                let (lo, hi) = (p.from.min(p.to), p.from.max(p.to));
                if from < lo - tol || to > hi + tol {
                    continue;
                }
                let w = |s: f64| w_at(p, s) * per_length(p, f.u);
                let d = load_direction(p.angle, p.perp, Some(f.u));
                let along = d.x * f.u.x + d.y * f.u.y;
                let across = d.x * f.n.x + d.y * f.n.y;
                e.p = [e.p[0] + w(from) * along, e.p[1] + w(to) * along];
                e.q = [e.q[0] + w(from) * across, e.q[1] + w(to) * across];
            }
            elements.push(e);
        }
        cuts_of.insert(m.id.as_str(), cuts);
    }
    let point_at = |place: &Place| point_at(&index, &cuts_of, place);

    // ─── freedoms ───
    let sups: Vec<&Support> = model
        .supports()
        .filter(|s| index.contains_key(s.node.as_str()))
        .collect();
    // a node's last support, where its first stood (a JavaScript Map)
    let mut support_at: Vec<(usize, &Support)> = Vec::new();
    for s in &sups {
        let i = index[s.node.as_str()];
        match support_at.iter_mut().find(|(at, _)| *at == i) {
            Some(entry) => entry.1 = s,
            None => support_at.push((i, s)),
        }
    }
    let support_of = |i: usize| support_at.iter().find(|(at, _)| *at == i).map(|(_, s)| *s);
    let turns: Vec<bool> = (0..points.len())
        .map(|i| {
            elements.iter().any(|e| {
                !e.bar
                    && ((e.nodes[0] == i && !e.released[0]) || (e.nodes[1] == i && !e.released[1]))
            }) || support_of(i).is_some_and(|s| holds_turning(&s.kind))
        })
        .collect();
    let mut dofs: Vec<[Option<usize>; 3]> = Vec::with_capacity(points.len());
    let mut count = 0;
    for turn in &turns {
        let third = turn.then_some(count + 2);
        dofs.push([Some(count), Some(count + 1), third]);
        count += if *turn { 3 } else { 2 };
    }
    let mut k_all = vec![vec![0.; count]; count];
    let mut f_all = vec![0.; count];

    // ─── elements ───
    let mut prepared: Vec<Prepared> = Vec::with_capacity(elements.len());
    for e in elements {
        let l = e.l / lc;
        let k = local_stiffness(&e, l);
        let f = local_loads(
            [e.p[0] * lc, e.p[1] * lc],
            [e.q[0] * lc, e.q[1] * lc],
            l,
            e.bar,
        );
        let released: Vec<usize> = if e.bar {
            Vec::new()
        } else {
            [
                (e.slid[0], 1),
                (e.released[0], 2),
                (e.slid[1], 4),
                (e.released[1], 5),
            ]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, dof)| *dof)
            .collect()
        };
        let (kept_k, kept_f) = match condense(&k, &f, &released) {
            Ok(kept) => kept,
            Err(loose) => {
                let way = DIRECTIONS[match loose {
                    2 | 5 => 2,
                    // across the member: up and down, or sideways where it stands
                    _ => usize::from(e.c.abs() >= e.s.abs()),
                }];
                let member = model.member_name(e.member);
                let (name, name_shown) =
                    said(K::MemberNamed, &[("name", &member)], &[("name", &member)]);
                let (text, shown) = said(
                    K::SolveUnstable,
                    &[("point", &name), ("way", &way.text(Locale::EnAu))],
                    &[("point", &name_shown), ("way", &t(way))],
                );
                return failed(Status::Unstable { text, node: None }, shown, notes);
            }
        };
        let t = transform(&e);
        let (a, b) = (dofs[e.nodes[0]], dofs[e.nodes[1]]);
        let map = [a[0], a[1], a[2], b[0], b[1], b[2]];
        for i in 0..6 {
            let Some(gi) = map[i] else { continue };
            f_all[gi] += (0..6).fold(0., |sum, r| sum + t[r][i] * kept_f[r]);
            for j in 0..6 {
                let Some(gj) = map[j] else { continue };
                let mut v = 0.;
                for r in 0..6 {
                    for c in 0..6 {
                        v += t[r][i] * kept_k[r][c] * t[c][j];
                    }
                }
                k_all[gi][gj] += v;
            }
        }
        prepared.push(Prepared {
            e,
            k,
            f,
            released,
            t,
            map,
        });
    }

    // ─── point loads and moments ───
    let member_u = |on: &Place| match on {
        Place::Member(id, _) => all
            .iter()
            .find(|m| m.id == *id)
            .map(|m| model.frame_of(m).u),
        Place::Node(_) => None,
    };
    for p in &loads {
        let on = match p {
            Part::Force(p) => &p.on,
            Part::Moment(p) => &p.on,
            _ => continue,
        };
        let Some(at) = point_at(on) else {
            notes.push(t(K::LoadOnNothing).into());
            continue;
        };
        match p {
            Part::Force(p) => {
                let d = load_direction(p.angle, p.perp, member_u(&p.on));
                if let [Some(x), Some(y), _] = dofs[at] {
                    f_all[x] += p.value * d.x;
                    f_all[y] += p.value * d.y;
                }
            }
            Part::Moment(p) => match dofs[at][2] {
                None => notes.push(tf(K::MomentOnHinge, &[("point", &points[at].shown)])),
                Some(turn) => {
                    f_all[turn] += ((if p.cw { -1. } else { 1. }) * p.value) / lc;
                }
            },
            _ => {}
        }
    }

    // ─── supports: freedoms turned into the support's frame, then held or sprung ───
    let mut turned: Vec<(usize, f64, f64)> = Vec::new();
    for (i, sup) in &support_at {
        let t = (sup.angle * std::f64::consts::PI) / 180.;
        if t.abs() > 1e-12 {
            turned.push((*i, t.cos(), t.sin()));
        }
    }
    let turn_of = |i: usize| {
        turned
            .iter()
            .find(|(at, _, _)| *at == i)
            .map_or((1., 0.), |(_, c, s)| (*c, *s))
    };
    // K' = Rᵀ K R and F' = Rᵀ F, where R takes the support frame (along, out) to x and y
    for &(i, c, s) in &turned {
        let [Some(x), Some(y), _] = dofs[i] else {
            continue;
        };
        for row in &mut k_all {
            (row[x], row[y]) = (row[x] * c + row[y] * s, -row[x] * s + row[y] * c);
        }
        let (kx, ky) = (k_all[x].clone(), k_all[y].clone());
        k_all[x] = kx.iter().zip(&ky).map(|(v, w)| v * c + w * s).collect();
        k_all[y] = kx.iter().zip(&ky).map(|(v, w)| -v * s + w * c).collect();
        (f_all[x], f_all[y]) = (f_all[x] * c + f_all[y] * s, -f_all[x] * s + f_all[y] * c);
    }
    let mut held: Vec<usize> = Vec::new();
    let mut springs: Vec<(usize, f64)> = Vec::new();
    for (i, sup) in &support_at {
        let (fixed, spring) = restraints(&sup.kind);
        for local in fixed {
            if let Some(dof) = dofs[*i][*local]
                && !held.contains(&dof)
            {
                held.push(dof);
            }
        }
        if let Some(dof) = spring.and_then(|local| dofs[*i][local]) {
            // k is force per length (a moment per radian when it turns) against EI in
            // force·length²; the solve's lengths are fractions of Lc, so k is scaled to match
            let k = sup.k.filter(|k| *k > 0.).unwrap_or(1.)
                * if spring == Some(2) { lc } else { lc.powf(3.) };
            springs.push((dof, k));
            k_all[dof][dof] += k;
        }
    }

    // ─── settlements: the held freedoms moved with the ground, in the support's frame ───
    let mut d_all = vec![0.; count];
    for (i, sup) in &support_at {
        let Some(settle) = sup.settle.filter(|s| *s != 0. && !s.is_nan()) else {
            continue;
        };
        let (c, s) = turn_of(*i);
        // the ground moves (0, −settle): along the surface s·down, out of it c·down
        let down = -settle / lc.powf(3.);
        let local = [s * down, c * down];
        for l in restraints(&sup.kind).0 {
            if *l < 2
                && let Some(dof) = dofs[*i][*l]
            {
                d_all[dof] = local[*l];
            }
        }
    }

    // ─── solve the free freedoms ───
    let free: Vec<usize> = (0..count).filter(|d| !held.contains(d)).collect();
    // scaled by the diagonal first, so a short piece beside a load doesn't swamp the tolerance
    let sc: Vec<f64> = free
        .iter()
        .map(|d| {
            let diagonal = k_all[*d][*d];
            if diagonal == 0. || diagonal.is_nan() {
                1.
            } else {
                1. / diagonal.abs().sqrt()
            }
        })
        .collect();
    let rhs: Vec<f64> = free
        .iter()
        .map(|r| {
            f_all[*r]
                - held
                    .iter()
                    .fold(0., |sum, c| sum + k_all[*r][*c] * d_all[*c])
        })
        .collect();
    let scaled: Vec<Vec<f64>> = free
        .iter()
        .enumerate()
        .map(|(i, r)| {
            free.iter()
                .enumerate()
                .map(|(j, c)| k_all[*r][*c] * sc[i] * sc[j])
                .collect()
        })
        .collect();
    let solved = gauss(
        scaled,
        rhs.iter().zip(&sc).map(|(v, s)| v * s).collect(),
        1e-9,
    );
    let x = match solved {
        Ok(x) => x,
        Err(singular) => {
            let dof = free[singular];
            let at = dofs
                .iter()
                .position(|row| row.contains(&Some(dof)))
                .unwrap_or(0);
            let way = dofs[at].iter().position(|d| *d == Some(dof)).unwrap_or(0);
            let (point, way) = (&points[at], DIRECTIONS[way]);
            let (text, shown) = said(
                K::SolveUnstable,
                &[("point", &point.name), ("way", &way.text(Locale::EnAu))],
                &[("point", &point.shown), ("way", &t(way))],
            );
            let node = point.real.clone();
            return failed(Status::Unstable { text, node }, shown, notes);
        }
    };
    for (i, d) in free.iter().enumerate() {
        d_all[*d] = x[i] * sc[i];
    }

    // ─── reactions, in each support's frame then turned back ───
    // the solve's largest force, loads or a settled support's: what its rounding goes by, even
    // where the settlement leaves no force at all
    let load = f_all.iter().fold(1e-300, |max: f64, v| max.max(v.abs()));
    let load = held
        .iter()
        .filter(|h| d_all[**h] != 0.)
        .flat_map(|h| free.iter().map(|f| (k_all[*f][*h] * d_all[*h]).abs()))
        .fold(load, f64::max);
    let mut reactions: Vec<Reaction> = Vec::new();
    for (i, sup) in &support_at {
        let r: Vec<f64> = (0..3)
            .map(|local| {
                let Some(dof) = dofs[*i][local] else {
                    return 0.;
                };
                if held.contains(&dof) {
                    return k_all[dof]
                        .iter()
                        .zip(&d_all)
                        .fold(0., |sum, (k, d)| sum + k * d)
                        - f_all[dof];
                }
                springs
                    .iter()
                    .find(|(at, _)| *at == dof)
                    .map_or(0., |(_, k)| -k * d_all[dof])
            })
            .collect();
        let (c, s) = turn_of(*i);
        reactions.push(Reaction {
            support: sup.id.clone(),
            node: sup.node.clone(),
            force: P::new(r[0] * c - r[1] * s, r[0] * s + r[1] * c),
            moment: r[2] * lc,
            local: [r[0], r[1]],
        });
    }
    // displacements back to x and y
    for &(i, c, s) in &turned {
        if let [Some(x), Some(y), _] = dofs[i] {
            (d_all[x], d_all[y]) = (d_all[x] * c - d_all[y] * s, d_all[x] * s + d_all[y] * c);
        }
    }

    // ─── forces along each piece ───
    let mut pieces: HashMap<String, Vec<Piece>> = HashMap::new();
    let mut ends: HashMap<String, [EndForce; 2]> = HashMap::new();
    for Prepared {
        e,
        k,
        f,
        released,
        t,
        map,
    } in &prepared
    {
        let global: Vec<f64> = map.iter().map(|g| g.map_or(0., |g| d_all[g])).collect();
        let mut d: Vec<f64> = t
            .iter()
            .map(|row| row.iter().zip(&global).fold(0., |sum, (v, g)| sum + v * g))
            .collect();
        if !released.is_empty() {
            // the released turns, from the rest: k_rr d_r = f_r − k_rk d_k
            let keep: Vec<usize> = (0..6).filter(|i| !released.contains(i)).collect();
            let rhs: Vec<f64> = released
                .iter()
                .map(|r| f[*r] - keep.iter().fold(0., |sum, j| sum + k[*r][*j] * d[*j]))
                .collect();
            let rr: Vec<Vec<f64>> = released
                .iter()
                .map(|i| released.iter().map(|j| k[*i][*j]).collect())
                .collect();
            // `condense` has inverted this one
            let inv = invert_small(&rr).unwrap_or_default();
            for (row, r) in inv.iter().zip(released) {
                d[*r] = row.iter().zip(&rhs).fold(0., |sum, (v, b)| sum + v * b);
            }
        }
        let p: Vec<f64> = (0..6)
            .map(|i| k[i].iter().zip(&d).fold(0., |sum, (v, dj)| sum + v * dj) - f[i])
            .collect();
        let (fx, fy, ma) = (p[0], p[1], p[2] * lc);
        let l = e.l;
        let ([p1, p2], [q1, q2]) = (e.p, e.q);
        let m = [-ma, fy, q1 / 2., (q2 - q1) / (6. * l)];
        // the true displacements: the solve's over Lc² in lengths of Lc
        let (u0, v0, r0, u1, v1) = (
            d[0] * lc.powf(3.),
            d[1] * lc.powf(3.),
            d[2] * lc.powf(2.),
            d[3] * lc.powf(3.),
            d[4] * lc.powf(3.),
        );
        let across = if e.bar {
            vec![v0, (v1 - v0) / l]
        } else {
            let mut across = vec![v0, r0];
            across.extend(
                m.iter()
                    .zip(0u32..)
                    .map(|(c, k)| c / (e.ei * f64::from(k + 1) * f64::from(k + 2))),
            );
            across
        };
        let piece = Piece {
            s0: e.s0,
            l,
            n: [-fx, -p1, -(p2 - p1) / (2. * l), 0.],
            v: [fy, q1, (q2 - q1) / (2. * l), 0.],
            m,
            d: across,
            u: [u0, u1],
        };
        pieces.entry(e.member.id.clone()).or_default().push(piece);
        // the ends' forces on their nodes (the reverse of p), back in x and y
        let back = |o: usize| EndForce {
            force: P::new(
                -(p[o] * e.c - p[o + 1] * e.s),
                -(p[o] * e.s + p[o + 1] * e.c),
            ),
            moment: -p[o + 2] * lc,
        };
        let first = match ends.get(&e.member.id) {
            Some(was) if e.s0 > 0. => was[0],
            _ => back(0),
        };
        ends.insert(e.member.id.clone(), [first, back(3)]);
    }

    // ─── the check: the loads and reactions balance ───
    let (tx, ty, tm) = totals(
        model, &all, &loads, &reactions, &cuts_of, &index, &points, &dofs,
    );
    let force_scale = reactions
        .iter()
        .fold(load, |max, r| max.max(js_hypot(r.force.x, r.force.y)));
    let tiny = force_scale * 1e-6;
    if (tx + ty + tm).is_nan() || tx.abs() + ty.abs() > tiny * 10. || tm.abs() > tiny * 10. * lc {
        let (text, shown) = said(K::SolveUnbalanced, &[], &[]);
        return failed(Status::Error(text), shown, notes);
    }
    let clean = |v: f64| if v.abs() < tiny { 0. } else { v };
    for r in &mut reactions {
        r.force = P::new(clean(r.force.x), clean(r.force.y));
        r.moment = clean(r.moment / lc) * lc;
        r.local = [clean(r.local[0]), clean(r.local[1])];
    }

    let degree = indeterminacy(model);
    // a settlement's forces hang on EI itself, not only on the members' ratios
    let relative = if all.iter().any(|m| !m.bar) {
        if sups
            .iter()
            .any(|s| s.settle.is_some_and(|v| v != 0. && !v.is_nan()))
        {
            K::EiUsed
        } else {
            K::RelativeEiUsed
        }
    } else {
        K::RelativeEaUsed
    };
    let (text, shown) = if degree > 0 {
        said(
            K::SolveIndeterminate,
            &[
                ("degree", &degree),
                ("relative", &relative.text(Locale::EnAu)),
            ],
            &[("degree", &degree), ("relative", &t(relative))],
        )
    } else {
        said(K::SolveDeterminate, &[], &[])
    };
    let status = Status::Ok {
        text,
        degree: degree.max(0),
    };
    Solution {
        status,
        shown,
        reactions,
        pieces,
        ends,
        tiny,
        tiny_moment: tiny * lc,
        notes,
    }
}

fn piece_at<'a>(solution: &'a Solution, member: &str, s: f64) -> Option<(&'a Piece, f64)> {
    let list = solution.pieces.get(member)?;
    let piece = list
        .iter()
        .find(|p| s <= p.s0 + p.l + 1e-12)
        .or_else(|| list.last())?;
    Some((piece, piece.l.min(s - piece.s0).max(0.)))
}

/// The forces in a member at a distance along it: N, V and M (the left piece at a jump).
pub(crate) fn forces_at(solution: &Solution, member: &str, s: f64) -> [f64; 3] {
    piece_at(solution, member, s).map_or([0.; 3], |(piece, t)| {
        [
            eval_poly(&piece.n, t),
            eval_poly(&piece.v, t),
            eval_poly(&piece.m, t),
        ]
    })
}

/// A member's displacement at a distance along it: along it, and across it to its left.
pub(crate) fn displacement_at(solution: &Solution, member: &str, s: f64) -> (f64, f64) {
    piece_at(solution, member, s).map_or((0., 0.), |(piece, t)| {
        (
            piece.u[0] + ((piece.u[1] - piece.u[0]) * t) / piece.l,
            eval_poly(&piece.d, t),
        )
    })
}
