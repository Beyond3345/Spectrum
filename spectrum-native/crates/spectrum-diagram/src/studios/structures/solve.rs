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

use super::model::{Member, Model, Part, Place, Support, load_direction, per_length, sign};
use crate::studios::kit::{P, js_hypot};
use std::collections::{HashMap, HashSet};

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
            Self::Empty(text) | Self::Error(text) => text,
            Self::Ok { text, .. } | Self::Unstable { text, .. } => text,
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
    /// Notes beside the status: a moment on a hinge, a load off its member.
    pub notes: Vec<String>,
}

// ─── small helpers ───

pub(crate) fn eval_poly(c: &[f64], s: f64) -> f64 {
    c.iter().rev().fold(0., |acc, k| acc * s + k)
}

fn derivative(c: &[f64]) -> Vec<f64> {
    c.iter()
        .enumerate()
        .skip(1)
        .map(|(i, k)| k * f64::from(u32::try_from(i).unwrap_or(0)))
        .collect()
}

/// The real roots of a polynomial of degree at most two strictly inside (0, L).
pub(crate) fn roots_inside(c: &[f64], l: f64) -> Vec<f64> {
    let at = |i: usize| c.get(i).copied().unwrap_or(0.);
    let (c0, c1, c2) = (at(0), at(1), at(2));
    let scale = c0.abs().max(c1.abs() * l).max(c2.abs() * l * l);
    if scale == 0. || scale.is_nan() {
        return Vec::new();
    }
    let mut roots = if c2.abs() * l * l < 1e-12 * scale {
        if c1.abs() * l < 1e-12 * scale {
            Vec::new()
        } else {
            vec![-c0 / c1]
        }
    } else {
        let disc = c1 * c1 - 4. * c2 * c0;
        if disc >= 0. {
            vec![
                (-c1 + disc.sqrt()) / (2. * c2),
                (-c1 - disc.sqrt()) / (2. * c2),
            ]
        } else {
            Vec::new()
        }
    };
    roots.retain(|r| *r > l * 1e-9 && *r < l * (1. - 1e-9));
    roots.sort_by(f64::total_cmp);
    roots
}

/// Where a force polynomial has an extreme inside its piece: the roots of its derivative.
pub(crate) fn extremes_inside(c: &[f64], l: f64) -> Vec<f64> {
    roots_inside(&derivative(c), l)
}

// ─── the solve ───

/// Members are this much stiffer along their length than across, times the largest EI, unless
/// EA says otherwise: rigid, as by hand.
const AXIAL: f64 = 1e4;

struct Element<'a> {
    member: &'a Member,
    s0: f64,
    l: f64,
    nodes: [usize; 2],
    released: [bool; 2],
    bar: bool,
    /// The ends whose shear is released (they slide square to the member).
    slid: [bool; 2],
    ei: f64,
    ea: f64,
    c: f64,
    s: f64,
    /// Distributed load at each end, along (p) and across (q) the member, per real length.
    p: [f64; 2],
    q: [f64; 2],
}

/// A support's freedoms held in its own frame (0 along its surface, 1 out of it, 2 turning), and
/// the one it springs on.
fn restraints(kind: &str) -> (&'static [usize], Option<usize>) {
    match kind {
        "roller" => (&[1], None),
        "fixed" => (&[0, 1, 2], None),
        "guided" => (&[1, 2], None),
        "spring" => (&[], Some(1)),
        "rotspring" => (&[0, 1], Some(2)),
        _ => (&[0, 1], None),
    }
}

fn holds_turning(kind: &str) -> bool {
    matches!(kind, "fixed" | "guided" | "rotspring")
}

type M6 = [[f64; 6]; 6];

/// A 6×6 element stiffness in local freedoms (u, v, θ at a, then b).
fn local_stiffness(e: &Element, l: f64) -> M6 {
    let ea = (e.ea * AXIAL) / l;
    let mut k = [[0.; 6]; 6];
    k[0][0] = ea;
    k[3][3] = ea;
    k[0][3] = -ea;
    k[3][0] = -ea;
    if e.bar {
        return k;
    }
    let (a, b, c, d) = (
        (12. * e.ei) / l.powf(3.),
        (6. * e.ei) / l.powf(2.),
        (4. * e.ei) / l,
        (2. * e.ei) / l,
    );
    for (i, j, v) in [
        (1, 1, a),
        (1, 2, b),
        (1, 4, -a),
        (1, 5, b),
        (2, 2, c),
        (2, 4, -b),
        (2, 5, d),
        (4, 4, a),
        (4, 5, -b),
        (5, 5, c),
    ] {
        k[i][j] = v;
        k[j][i] = v;
    }
    k
}

/// The consistent loads at the ends of a piece with linear distributed loads.
fn local_loads(p: [f64; 2], q: [f64; 2], l: f64, bar: bool) -> [f64; 6] {
    let mut f = [
        l * (2. * p[0] + p[1]) / 6.,
        0.,
        0.,
        l * (p[0] + 2. * p[1]) / 6.,
        0.,
        0.,
    ];
    if bar {
        return f;
    }
    f[1] = (l * (7. * q[0] + 3. * q[1])) / 20.;
    f[2] = (l * l * (3. * q[0] + 2. * q[1])) / 60.;
    f[4] = (l * (3. * q[0] + 7. * q[1])) / 20.;
    f[5] = (-l * l * (2. * q[0] + 3. * q[1])) / 60.;
    f
}

/// The inverse of a small matrix (the released freedoms of one piece), by Gauss–Jordan.
fn invert_small(m: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = m.len();
    let mut a: Vec<Vec<f64>> = m
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let mut wide = row.clone();
            wide.extend((0..n).map(|j| if i == j { 1. } else { 0. }));
            wide
        })
        .collect();
    for col in 0..n {
        let mut best = col;
        for r in 0..n {
            if r >= col && a[r][col].abs() > a[best][col].abs() {
                best = r;
            }
        }
        a.swap(col, best);
        let pivot = a[col][col];
        for v in &mut a[col] {
            *v /= pivot;
        }
        for r in 0..n {
            if r != col {
                let factor = a[r][col];
                let pivot_row = a[col].clone();
                for (v, p) in a[r].iter_mut().zip(&pivot_row) {
                    *v -= factor * p;
                }
            }
        }
    }
    a.into_iter().map(|row| row[n..].to_vec()).collect()
}

/// Static condensation of the released freedoms: k and f with those rows and columns folded in.
fn condense(k: &M6, f: &[f64; 6], released: &[usize]) -> (M6, [f64; 6]) {
    if released.is_empty() {
        return (*k, *f);
    }
    let keep: Vec<usize> = (0..6).filter(|i| !released.contains(i)).collect();
    let rr: Vec<Vec<f64>> = released
        .iter()
        .map(|i| released.iter().map(|j| k[*i][*j]).collect())
        .collect();
    let inv = invert_small(&rr);
    let mut kc = [[0.; 6]; 6];
    let mut fc = [0.; 6];
    for &i in &keep {
        // row i's coupling to the released freedoms, times inverse
        let w: Vec<f64> = (0..released.len())
            .map(|a| {
                released
                    .iter()
                    .enumerate()
                    .fold(0., |sum, (b, r)| sum + k[i][*r] * inv[b][a])
            })
            .collect();
        for &j in &keep {
            kc[i][j] = k[i][j]
                - released
                    .iter()
                    .enumerate()
                    .fold(0., |sum, (a, r)| sum + w[a] * k[*r][j]);
        }
        fc[i] = f[i]
            - released
                .iter()
                .enumerate()
                .fold(0., |sum, (a, r)| sum + w[a] * f[*r]);
    }
    (kc, fc)
}

/// The member ends whose shear is released, as (member, end): at a node with a shear release,
/// every beam member's end but the first one's, which carries the node.
pub(crate) fn slid_ends(model: &Model) -> HashSet<(String, usize)> {
    let mut out = HashSet::new();
    for n in model.nodes.iter().filter(|n| n.shear) {
        for m in model
            .members()
            .filter(|m| !m.bar && (m.a == n.id || m.b == n.id))
            .skip(1)
        {
            out.insert((m.id.clone(), usize::from(m.a != n.id)));
        }
    }
    out
}

/// Solves A x = b by Gaussian elimination with partial pivoting; `Err` is a column with no
/// usable pivot.
fn gauss(mut a: Vec<Vec<f64>>, mut b: Vec<f64>, tolerance: f64) -> Result<Vec<f64>, usize> {
    let n = b.len();
    for col in 0..n {
        let mut best = col;
        for r in col + 1..n {
            if a[r][col].abs() > a[best][col].abs() {
                best = r;
            }
        }
        if a[best][col].abs() < tolerance {
            return Err(col);
        }
        a.swap(col, best);
        b.swap(col, best);
        for r in col + 1..n {
            let factor = a[r][col] / a[col][col];
            if factor == 0. || factor.is_nan() {
                continue;
            }
            let pivot_row = a[col].clone();
            for c in col..n {
                a[r][c] -= factor * pivot_row[c];
            }
            b[r] -= factor * b[col];
        }
    }
    let mut x = vec![0.; n];
    for r in (0..n).rev() {
        let mut sum = b[r];
        for c in r + 1..n {
            sum -= a[r][c] * x[c];
        }
        x[r] = sum / a[r][r];
    }
    Ok(x)
}

fn end_released(model: &Model, m: &Member, end: usize) -> bool {
    let hinge = |id: &str| model.node(id).is_some_and(|n| n.hinge);
    !m.bar && (m.release.is_some_and(|r| r[end]) || hinge(if end == 1 { &m.b } else { &m.a }))
}

/// The degree of indeterminacy: unknown forces (3 a beam, 1 a bar, less each released end, plus
/// reactions) less equations.
pub(crate) fn indeterminacy(model: &Model) -> i64 {
    let all: Vec<&Member> = model.members().filter(|m| m.a != m.b).collect();
    let mut used: Vec<&str> = Vec::new();
    for m in &all {
        for id in [m.a.as_str(), m.b.as_str()] {
            if !used.contains(&id) {
                used.push(id);
            }
        }
    }
    let sups: Vec<&Support> = model
        .supports()
        .filter(|s| used.contains(&s.node.as_str()))
        .collect();
    let turns = |id: &str| {
        all.iter().any(|m| {
            !m.bar
                && ((m.a == id && !end_released(model, m, 0))
                    || (m.b == id && !end_released(model, m, 1)))
        }) || sups.iter().any(|s| s.node == id && holds_turning(&s.kind))
    };
    let slid = slid_ends(model);
    let count = |n: usize| i64::try_from(n).unwrap_or(0);
    let unknowns: i64 = all
        .iter()
        .map(|m| {
            if m.bar {
                1
            } else {
                3 - count((0..2).filter(|end| end_released(model, m, *end)).count())
                    - count(
                        (0..2)
                            .filter(|end| slid.contains(&(m.id.clone(), *end)))
                            .count(),
                    )
            }
        })
        .sum();
    let reactions: i64 = sups
        .iter()
        .map(|s| {
            let (fixed, spring) = restraints(&s.kind);
            count(fixed.len()) + i64::from(spring.is_some())
        })
        .sum();
    let equations: i64 = used.iter().map(|id| if turns(id) { 3 } else { 2 }).sum();
    unknowns + reactions - equations
}

const DIRECTIONS: [&str; 3] = ["sideways", "up and down", "by turning"];

struct Point {
    at: P,
    name: String,
    real: Option<String>,
}

struct Cut {
    s: f64,
    point: usize,
}

struct Prepared<'a> {
    e: Element<'a>,
    k: M6,
    f: [f64; 6],
    released: Vec<usize>,
    t: M6,
    map: [Option<usize>; 6],
}

fn failed(status: Status, notes: Vec<String>) -> Solution {
    Solution {
        status,
        reactions: Vec::new(),
        pieces: HashMap::new(),
        ends: HashMap::new(),
        tiny: 0.,
        tiny_moment: 0.,
        notes,
    }
}

fn transform(e: &Element) -> M6 {
    let mut t = [[0.; 6]; 6];
    for o in [0, 3] {
        t[o][o] = e.c;
        t[o][o + 1] = e.s;
        t[o + 1][o] = -e.s;
        t[o + 1][o + 1] = e.c;
        t[o + 2][o + 2] = 1.;
    }
    t
}

/// A distributed load's value s along its member.
fn w_at(p: &super::model::Dist, s: f64) -> f64 {
    p.w1 + ((p.w2 - p.w1) * (s - p.from)) / (p.to - p.from)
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
        return failed(
            Status::Empty(
                "Draw a member to start: pick Beam or Truss bar, then drag from one point to another."
                    .into(),
            ),
            notes,
        );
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
            return failed(
                Status::Error(format!(
                    "Truss bar {} carries loads at its ends only. Make it a beam member, or put the load on a joint.",
                    model.member_name(m)
                )),
                notes,
            );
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
            let point = match end {
                Some(id) => *index.entry(id).or_insert_with(|| {
                    let n = model.node(id);
                    points.push(Point {
                        at: n.map_or(P::default(), |n| n.at),
                        name: n
                            .and_then(|n| n.name.as_ref())
                            .map_or_else(|| "a node".to_owned(), |name| format!("node {name}")),
                        real: Some(id.to_owned()),
                    });
                    points.len() - 1
                }),
                None => {
                    points.push(Point {
                        at: P::new(f.a.x + f.u.x * s, f.a.y + f.u.y * s),
                        name: format!("member {}", model.member_name(m)),
                        real: None,
                    });
                    points.len() - 1
                }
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
    // the cut nearest a distance along a member: where the solve puts a load there
    let cut_at = |member: &str, at: f64| -> Option<&Cut> {
        cuts_of.get(member).and_then(|cuts| {
            cuts.iter().reduce(|best, c| {
                if (c.s - at).abs() < (best.s - at).abs() {
                    c
                } else {
                    best
                }
            })
        })
    };
    let point_at = |place: &Place| -> Option<usize> {
        match place {
            Place::Node(id) => index.get(id.as_str()).copied(),
            Place::Member(id, at) => cut_at(id, *at).map(|c| c.point),
        }
    };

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
        let (kept_k, kept_f) = condense(&k, &f, &released);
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
            notes.push("A load sits on nothing the structure carries, so it is left out.".into());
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
                None => notes.push(format!(
                    "The moment at {} has nothing to turn: every member end there is hinged.",
                    points[at].name
                )),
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
            return failed(
                Status::Unstable {
                    text: format!(
                        "Unstable: {} can move {}.",
                        points[at].name, DIRECTIONS[way]
                    ),
                    node: points[at].real.clone(),
                },
                notes,
            );
        }
    };
    for (i, d) in free.iter().enumerate() {
        d_all[*d] = x[i] * sc[i];
    }

    // ─── reactions, in each support's frame then turned back ───
    let load = f_all.iter().fold(1e-300, |max: f64, v| max.max(v.abs()));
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
            let inv = invert_small(&rr);
            for (a, r) in released.iter().enumerate() {
                d[*r] = inv[a].iter().zip(&rhs).fold(0., |sum, (v, b)| sum + v * b);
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
    let (mut tx, mut ty, mut tm) = (0., 0., 0.);
    let mut add = |at: P, force: P, moment: f64| {
        tx += force.x;
        ty += force.y;
        tm += at.x * force.y - at.y * force.x + moment;
    };
    for r in &reactions {
        add(
            model.node(&r.node).map_or(P::default(), |n| n.at),
            r.force,
            r.moment,
        );
    }
    for p in &loads {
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
    let force_scale = reactions
        .iter()
        .fold(load, |max, r| max.max(js_hypot(r.force.x, r.force.y)));
    let tiny = force_scale * 1e-6;
    if tx.abs() + ty.abs() > tiny * 10. || tm.abs() > tiny * 10. * lc {
        return failed(
            Status::Error(
                "The solve didn’t balance, so its results aren’t shown. Check for members that overlap."
                    .into(),
            ),
            notes,
        );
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
            "EI used"
        } else {
            "relative EI used"
        }
    } else {
        "relative EA used"
    };
    let status = if degree > 0 {
        Status::Ok {
            text: format!("Indeterminate to degree {degree} ({relative})"),
            degree,
        }
    } else {
        Status::Ok {
            text: "Determinate and stable".into(),
            degree: 0,
        }
    };
    Solution {
        status,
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
