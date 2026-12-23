//! 2.8's `maths.check.ts`, the conics: their numbers against the worked examples in MATH2150SEF's
//! notes, tutorials, practice paper and Assignment 1, and the working they write.

#![allow(clippy::approx_constant, reason = "the notes' own rounded numbers")]

use super::super::conic::{
    Conic, ConicInput, ConicNames, Kind, StandardConic, asymptotes, conic, conic_working,
    equation_tex, line_tex, perp, standard_conic,
};
use super::{close, round};
use crate::studios::kit::P;
use std::f64::consts::SQRT_2;

pub(super) fn of(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> Conic {
    conic(&ConicInput { a, b, c, d, e, f })
}

/// A circle's, an ellipse's or a hyperbola's own numbers.
struct Centred {
    centre: P,
    a: f64,
    b: f64,
    c: f64,
    e: f64,
    axis: P,
    foci: [P; 2],
    vertices: [P; 2],
}

/// The conic, which must be of this kind.
fn central(q: &Conic, kind: &str, what: &str) -> Centred {
    assert_eq!(q.name(), kind, "{what}");
    let Kind::Central {
        centre,
        a,
        b,
        c,
        e,
        axis,
        foci,
        vertices,
        ..
    } = q.kind
    else {
        panic!("{what}: not a central conic");
    };
    Centred {
        centre,
        a,
        b,
        c,
        e,
        axis,
        foci,
        vertices,
    }
}

/// A parabola's vertex, focal length, axis, focus and foot.
fn parabola(q: &Conic, what: &str) -> (P, f64, P, P, P) {
    let Kind::Parabola {
        vertex,
        a,
        axis,
        focus,
        foot,
    } = q.kind
    else {
        panic!("{what}: {} is not a parabola", q.name());
    };
    (vertex, a, axis, focus, foot)
}

fn at(actual: P, x: f64, y: f64, what: &str) {
    close(actual.x, x, 1e-9, &format!("{what}, x"));
    close(actual.y, y, 1e-9, &format!("{what}, y"));
}

/// Two points, whichever way round.
fn pair(actual: [P; 2], p: (f64, f64), q: (f64, f64), what: &str) {
    let to = |a: P| (a.x - p.0).hypot(a.y - p.1);
    let [first, second] = if to(actual[0]) <= to(actual[1]) {
        actual
    } else {
        [actual[1], actual[0]]
    };
    at(first, p.0, p.1, what);
    at(second, q.0, q.1, what);
}

/// Along the same line, either way.
pub(super) fn along(v: P, x: f64, y: f64, what: &str) {
    close(
        (v.x * y - v.y * x) / (v.x.hypot(v.y) * x.hypot(y)),
        0.,
        1e-9,
        what,
    );
}

fn working(q: &Conic) -> Vec<String> {
    conic_working(q, false, &ConicNames::default())
}

fn sorted(mut lines: Vec<String>) -> Vec<String> {
    lines.sort();
    lines
}

fn asymptote_lines(q: &Centred) -> Vec<String> {
    sorted(
        asymptotes(q.axis, q.a, q.b)
            .iter()
            .map(|d| line_tex(q.centre, *d))
            .collect(),
    )
}

#[test]
fn conics_with_an_xy_term() {
    // Notes, Section 5, "Ellipse with a cross term": 5x² + 4xy + 5y² + 20x + 8y − 1 = 0.
    // Eigenvalues 7 and 3 along (1,1)/√2 and (−1,1)/√2, the linear row (14√2, −6√2),
    // 7(u + √2)² + 3(v − √2)² = 21, centre (−2, 0) in the original axes
    let whole = of(5., 4., 5., 20., 8., -1.);
    let q = central(&whole, "ellipse", "cross-term ellipse");
    close(whole.theta, 45., 1e-9, "turned 45°");
    assert_eq!(
        [round(whole.l1, 9), round(whole.l2, 9)],
        [7., 3.],
        "eigenvalues 7 and 3"
    );
    close(whole.g1, 14. * SQRT_2, 1e-9, "linear row, u");
    close(whole.g2, -6. * SQRT_2, 1e-9, "linear row, v");
    at(q.centre, -2., 0., "centre (−2, 0)");
    close(q.a, 7f64.sqrt(), 1e-9, "a = √7");
    close(q.b, 3f64.sqrt(), 1e-9, "b = √3");
    along(q.axis, -1., 1., "the major axis along V");
    close(q.c, 2., 1e-9, "c = 2");
    close(q.e, 2. / 7f64.sqrt(), 1e-9, "e");
    pair(
        q.foci,
        (-2. - SQRT_2, SQRT_2),
        (-2. + SQRT_2, -SQRT_2),
        "foci",
    );
    assert_eq!(
        working(&whole),
        [
            "Ellipse: $B^2 - 4AC = -84 < 0$",
            "axes turned by $\\theta = 45^\\circ$, where $\\cot 2\\theta = \\frac{A - C}{B}$",
            "$7(U + 1.414)^2 + 3(V - 1.414)^2 = 21$",
            "$\\frac{(U + 1.414)^2}{3} + \\frac{(V - 1.414)^2}{7} = 1$",
            "centre $C(-2, 0)$, $a = 2.646$, $b = 1.732$, $c = 2$, $e = 0.7559$",
        ],
        "the working, as the notes complete the squares"
    );
    // every point of the curve the picture samples satisfies the equation
    let f = |p: P| 5. * p.x * p.x + 4. * p.x * p.y + 5. * p.y * p.y + 20. * p.x + 8. * p.y - 1.;
    for t in 0..6 {
        let t = f64::from(t);
        let on = P::new(
            q.centre.x + q.axis.x * q.a * t.cos() - q.axis.y * q.b * t.sin(),
            q.centre.y + q.axis.y * q.a * t.cos() + q.axis.x * q.b * t.sin(),
        );
        close(f(on), 0., 1e-9, "a point on it");
    }

    // Notes, Section 1: "xy = 1 is a hyperbola whose axes are rotated by 45°": a = b = √2, foci
    // (±√2, ±√2), and its asymptotes are the coordinate axes
    let whole = of(0., 1., 0., 0., 0., -1.);
    let h = central(&whole, "hyperbola", "xy = 1");
    close(whole.theta, 45., 1e-9, "xy = 1 turned 45°");
    assert_eq!(
        [round(h.a, 9), round(h.b, 9), round(h.c, 9), round(h.e, 9)],
        [round(SQRT_2, 9), round(SQRT_2, 9), 2., round(SQRT_2, 9)],
        "xy = 1: a, b, c, e"
    );
    pair(h.foci, (-SQRT_2, -SQRT_2), (SQRT_2, SQRT_2), "xy = 1 foci");
    pair(h.vertices, (-1., -1.), (1., 1.), "xy = 1 vertices");
    assert_eq!(
        asymptote_lines(&h),
        ["x = 0", "y = 0"],
        "xy = 1: the axes are its asymptotes"
    );
    // a hyperbola with a cross term, from the same method: x² + 4xy + y² = 3 is 3u² − v² = 3
    let whole = of(1., 4., 1., 0., 0., -3.);
    let r = central(&whole, "hyperbola", "x² + 4xy + y² = 3");
    assert_eq!(
        [
            round(whole.l1, 9),
            round(whole.l2, 9),
            round(r.a, 9),
            round(r.b, 9),
            round(r.c, 9)
        ],
        [3., -1., 1., round(3f64.sqrt(), 9), 2.],
        "its eigenvalues and semi-axes"
    );
    // a parabola with a cross term: x² − 2xy + y² − 8x − 8y = 0 is v² = 4√2 u, vertex at the
    // origin, opening along (1, 1)
    let (vertex, a, axis, focus, foot) =
        parabola(&of(1., -2., 1., -8., -8., 0.), "a turned parabola");
    at(vertex, 0., 0., "its vertex");
    close(a, SQRT_2, 1e-9, "its focal length");
    at(focus, 1., 1., "its focus");
    assert_eq!(line_tex(foot, perp(axis)), "y = -x - 2", "its directrix");
}

#[test]
fn tutorial_1_classifying_four_conics() {
    // (a) x² + y² − 8x + 2y − 19 = 0: a circle, centre (4, −1), radius 6
    let whole = of(1., 0., 1., -8., 2., -19.);
    let a = central(&whole, "circle", "T1(a)");
    at(a.centre, 4., -1., "T1(a) centre");
    close(a.a, 6., 1e-9, "T1(a) radius");
    assert_eq!(
        working(&whole),
        [
            "Circle: $B^2 - 4AC = -4 < 0$",
            "$(x - 4)^2 + (y + 1)^2 = 36$",
            "centre $C(4, -1)$, radius $6$"
        ],
        "T1(a) working"
    );
    // (b) x² + 2y² − 4x + 3y − 15 = 0: (x − 2)² + 2(y + 3/4)² = 161/8
    let whole = of(1., 0., 2., -4., 3., -15.);
    let b = central(&whole, "ellipse", "T1(b)");
    at(b.centre, 2., -0.75, "T1(b) centre");
    close(b.a, (161f64 / 8.).sqrt(), 1e-9, "T1(b) a");
    close(b.b, 161f64.sqrt() / 4., 1e-9, "T1(b) b");
    close(b.c, 161f64.sqrt() / 4., 1e-9, "T1(b) c");
    assert_eq!(
        (round(b.a, 2), round(b.b, 2)),
        (4.49, 3.17),
        "T1(b) as the tutorial rounds them"
    );
    assert_eq!(
        b.foci.map(|f| (round(f.x, 2), f.y)),
        [(-1.17, -0.75), (5.17, -0.75)],
        "T1(b) foci"
    );
    assert_eq!(
        working(&whole)[1],
        "$(x - 2)^2 + 2(y + 0.75)^2 = 20.13$",
        "T1(b) squares (161/8)"
    );
    // (c) x² − 2y² − 4x + 3y + 1 = 0: (x − 2)² − 2(y − 3/4)² = 15/8
    let whole = of(1., 0., -2., -4., 3., 1.);
    let c = central(&whole, "hyperbola", "T1(c)");
    at(c.centre, 2., 0.75, "T1(c) centre");
    close(c.a, (15f64 / 8.).sqrt(), 1e-9, "T1(c) a");
    close(c.b, (15f64 / 16.).sqrt(), 1e-9, "T1(c) b");
    close(c.c, 3. * 5f64.sqrt() / 4., 1e-9, "T1(c) c");
    assert_eq!(
        c.vertices.map(|p| round(p.x, 2)),
        [0.63, 3.37],
        "T1(c) vertices"
    );
    assert_eq!(c.foci.map(|p| round(p.x, 2)), [0.32, 3.68], "T1(c) foci");
    let mut slopes = asymptotes(c.axis, c.a, c.b).map(|d| round(d.y / d.x, 5));
    slopes.sort_by(f64::total_cmp);
    assert_eq!(
        slopes,
        [-0.70711, 0.70711],
        "T1(c) asymptotes of slope ±1/√2"
    );
    assert_eq!(
        working(&whole).last().unwrap(),
        "asymptotes $y = 0.7071x - 0.6642$ and $y = -0.7071x + 2.164$",
        "T1(c) asymptotes written out"
    );
    // (d) x² − 4x + 3y − 1 = 0: (x − 2)² = −3(y − 5/3); vertex (2, 5/3), 4a = 3, focus (2, 11/12),
    // directrix y = 29/12
    let whole = of(1., 0., 0., -4., 3., -1.);
    let (vertex, a, axis, focus, foot) = parabola(&whole, "T1(d)");
    at(vertex, 2., 5. / 3., "T1(d) vertex");
    close(a, 0.75, 1e-9, "T1(d) a");
    at(axis, 0., -1., "T1(d) opens downwards");
    at(focus, 2., 11. / 12., "T1(d) focus");
    at(foot, 2., 29. / 12., "T1(d) directrix y = 29/12");
    assert_eq!(
        working(&whole),
        [
            "Parabola: $B^2 - 4AC = 0$",
            "$(x - 2)^2 = -3(y - 1.667)$",
            "vertex $V(2, 1.667)$, $4a = 3$, $a = 0.75$, focus $F(2, 0.9167)$",
            "directrix $y = 2.417$, $e = 1$",
        ],
        "T1(d) working"
    );
}

#[test]
fn tutorial_1_the_second_four_and_practice_1() {
    // (a) −x² + y² − 19 = 0: y²/19 − x²/19 = 1, vertices (0, ±√19), asymptotes y = ±x
    let whole = of(-1., 0., 1., 0., 0., -19.);
    let a = central(&whole, "hyperbola", "T1b(a)");
    pair(
        a.vertices,
        (0., -(19f64.sqrt())),
        (0., 19f64.sqrt()),
        "T1b(a) vertices",
    );
    pair(
        a.foci,
        (0., -(38f64.sqrt())),
        (0., 38f64.sqrt()),
        "T1b(a) foci",
    );
    assert_eq!(
        asymptote_lines(&a),
        ["y = -x", "y = x"],
        "T1b(a) asymptotes y = ±x"
    );
    assert_eq!(
        working(&whole)[2],
        "$\\frac{y^2}{19} - \\frac{x^2}{19} = 1$",
        "T1b(a) opens up and down"
    );
    // (b) 2x² + 2y² + 3y − 15 = 0: a circle, centre (0, −3/4), radius √129/4
    let b = central(&of(2., 0., 2., 0., 3., -15.), "circle", "T1b(b)");
    at(b.centre, 0., -0.75, "T1b(b) centre");
    close(b.a, 129f64.sqrt() / 4., 1e-9, "T1b(b) radius");
    // (c) 19x² + 2y² − 4x + 3y + 1 = 0: a small ellipse; with + 2 in place of + 1, no real points
    let c = central(&of(19., 0., 2., -4., 3., 1.), "ellipse", "T1b(c)");
    at(c.centre, 2. / 19., -0.75, "T1b(c) centre");
    close(c.b, 102f64.sqrt() / 76., 1e-9, "T1b(c) semi-axis along x");
    close(c.a, 969f64.sqrt() / 76., 1e-9, "T1b(c) semi-axis along y");
    at(c.axis, 0., 1., "T1b(c) major axis vertical");
    close(c.c, 17. * 3f64.sqrt() / 76., 1e-9, "T1b(c) c");
    assert_eq!(
        c.foci.map(|f| (round(f.x, 3), round(f.y, 3))),
        [(0.105, -1.137), (0.105, -0.363)],
        "T1b(c) foci"
    );
    assert_eq!(
        of(19., 0., 2., -4., 3., 2.).name(),
        "none",
        "T1b(c) with + 2: no real points"
    );
    // (d) y² − x + y − 1 = 0: (y + 1/2)² = x + 5/4; vertex (−5/4, −1/2), focus (−1, −1/2)
    let whole = of(0., 0., 1., -1., 1., -1.);
    let (vertex, _, _, focus, _) = parabola(&whole, "T1b(d)");
    at(vertex, -1.25, -0.5, "T1b(d) vertex");
    at(focus, -1., -0.5, "T1b(d) focus");
    assert_eq!(
        working(&whole)[1..],
        [
            "$(y + 0.5)^2 = (x + 1.25)$",
            "vertex $V(-1.25, -0.5)$, $4a = 1$, $a = 0.25$, focus $F(-1, -0.5)$",
            "directrix $x = -1.5$, $e = 1$",
        ],
        "T1b(d) working"
    );

    // Practice 1: (y − 2)² = 8(x − 1): vertex (1, 2), focus (3, 2), directrix x = −1
    let (vertex, _, axis, focus, foot) = parabola(&of(0., 0., 1., -8., -4., 12.), "Practice 1");
    at(vertex, 1., 2., "Practice 1 vertex");
    at(focus, 3., 2., "Practice 1 focus");
    at(axis, 1., 0., "Practice 1 opens to the right");
    assert_eq!(line_tex(foot, perp(axis)), "x = -1", "Practice 1 directrix");
    // 9(x − 1)² + 4(y + 2)² = 36: centre (1, −2), major axis vertical, a = 3, b = 2, c = √5
    let e = central(
        &of(9., 0., 4., -18., 16., -11.),
        "ellipse",
        "Practice 1 ellipse",
    );
    at(e.centre, 1., -2., "Practice 1 centre");
    assert_eq!(
        [round(e.a, 9), round(e.b, 9)],
        [3., 2.],
        "Practice 1 a and b"
    );
    close(e.c, 5f64.sqrt(), 1e-9, "Practice 1 c");
    close(e.e, 5f64.sqrt() / 3., 1e-9, "Practice 1 eccentricity");
    pair(e.vertices, (1., -5.), (1., 1.), "Practice 1 vertices");
    pair(
        e.foci,
        (1., -2. - 5f64.sqrt()),
        (1., -2. + 5f64.sqrt()),
        "Practice 1 foci",
    );
}

#[test]
fn degenerate_cases() {
    let none = of(1., 0., 1., 0., 0., 1.);
    assert_eq!(none.name(), "none", "x² + y² + 1 = 0 has no real points");
    assert_eq!(
        working(&none),
        [
            "No real points, so nothing to draw: $B^2 - 4AC = -4 < 0$",
            "$x^2 + y^2 = -1$"
        ],
        "and says so"
    );
    let point = of(1., 0., 2., 0., 0., 0.);
    assert_eq!(point.name(), "point", "x² + 2y² = 0");
    at(point.centre().unwrap(), 0., 0., "the single point (0, 0)");
    assert_eq!(
        working(&point),
        [
            "A single point, not a curve (a degenerate ellipse): $B^2 - 4AC = -8 < 0$",
            "$x^2 + 2y^2 = 0$",
            "only $(0, 0)$ satisfies it",
        ],
        "the point, said plainly"
    );
    let lines = of(1., 0., -1., 0., 0., 0.);
    let Kind::Lines { centre, dirs } = lines.kind else {
        panic!("x² − y² = 0 is {}", lines.name());
    };
    assert_eq!(
        sorted(dirs.iter().map(|d| line_tex(centre, *d)).collect()),
        ["y = -x", "y = x"],
        "the pair of lines y = ±x"
    );
    assert_eq!(
        working(&lines)[2],
        "the lines $y = x$ and $y = -x$, crossing at $(0, 0)$",
        "the lines, said plainly"
    );
    // A4: x² + (k − 1)y² − 4x + 2(k − 1)y + (k + 2) = 0 is (x − 2)² + (k − 1)(y + 1)² = 1
    let a4 = |k: f64| of(1., 0., k - 1., -4., 2. * (k - 1.), k + 2.);
    // k = 1: x² − 4x + 3 = 0, the parallel lines x = 1 and x = 3, "a degenerate parabola"
    let k1 = a4(1.);
    let Kind::Parallel { through, dir } = k1.kind else {
        panic!("A4, k = 1 is {}", k1.name());
    };
    assert_eq!(
        through.map(|p| line_tex(p, dir)),
        ["x = 1", "x = 3"],
        "A4, k = 1"
    );
    assert_eq!(
        working(&k1),
        [
            "Two parallel lines (a degenerate parabola): $B^2 - 4AC = 0$",
            "$(x - 2)^2 = 1$",
            "the lines $x = 1$ and $x = 3$",
        ],
        "A4, k = 1 working"
    );
    // k = 2: the circle (x − 2)² + (y + 1)² = 1; k = 5: the ellipse of semi-axes 1 and 1/2;
    // k < 1: a hyperbola, all about (2, −1)
    let k2 = central(&a4(2.), "circle", "A4, k = 2");
    assert_eq!(
        [round(k2.centre.x, 9), round(k2.centre.y, 9), round(k2.a, 9)],
        [2., -1., 1.]
    );
    let k5 = central(&a4(5.), "ellipse", "A4, k = 5");
    assert_eq!(
        [
            round(k5.centre.x, 9),
            round(k5.centre.y, 9),
            round(k5.a, 9),
            round(k5.b, 9),
            round(k5.axis.x, 9)
        ],
        [2., -1., 1., 0.5, 1.],
        "A4, k = 5: semi-axes 1 along x and 1/2"
    );
    let k0 = central(&a4(0.), "hyperbola", "A4, k = 0");
    assert_eq!(
        [
            round(k0.centre.x, 9),
            round(k0.centre.y, 9),
            round(k0.a, 9),
            round(k0.axis.x, 9)
        ],
        [2., -1., 1., 1.],
        "A4, k < 1: transverse axis parallel to the x-axis"
    );
    // one line twice, a parabola's equation with no real points, and no second-degree term at all
    assert_eq!(of(1., 0., 0., -4., 0., 4.).name(), "line", "(x − 2)² = 0");
    assert_eq!(of(1., 0., 0., -4., 0., 5.).name(), "none", "(x − 2)² = −1");
    assert_eq!(
        working(&of(0., 0., 0., 1., 2., -4.)),
        ["Not a conic (no $x^2$, $xy$ or $y^2$ term): the straight line $y = -0.5x + 2$"],
        "x + 2y − 4 = 0 is a line"
    );
    assert_eq!(
        working(&of(0., 0., 0., 0., 0., 1.)),
        ["Not a conic: the equation has no $x$ or $y$"],
        "nothing at all"
    );
}

#[test]
fn from_a_conics_own_numbers() {
    let own = |kind: &str, a: f64, b: f64| StandardConic {
        kind: kind.into(),
        h: 0.,
        k: 0.,
        a,
        b,
        axis: "x".into(),
        opens: "right".into(),
        turn: 0.,
    };
    let names = ConicNames::default();
    // y² = 4ax with a = 1: focus F(1, 0), directrix x = −1, and (2.25, 3) is 3.25 from both
    let p = conic(&standard_conic(&own("parabola", 1., 1.)));
    let (_, _, _, focus, foot) = parabola(&p, "y² = 4x");
    at(focus, 1., 0., "y² = 4x focus");
    at(foot, -1., 0., "y² = 4x directrix");
    assert_eq!(
        [(2.25 - focus.x).hypot(3. - focus.y), 2.25 - foot.x],
        [3.25, 3.25],
        "the point (2.25, 3)"
    );
    // the ellipse of semi-axes 3 and 2: F1 and F2 at (±2.236, 0)
    let e = central(
        &conic(&standard_conic(&own("ellipse", 3., 2.))),
        "ellipse",
        "ellipse (3 and 2)",
    );
    assert_eq!(e.foci.map(|f| round(f.x, 3)), [-2.236, 2.236], "its foci");
    // the hyperbola a = 1.5, b = 1: foci (±1.803, 0), asymptotes through (4.8, ±3.2)
    let whole = conic(&standard_conic(&own("hyperbola", 1.5, 1.)));
    let h = central(&whole, "hyperbola", "hyperbola (1.5 and 1)");
    assert_eq!(h.foci.map(|f| round(f.x, 3)), [-1.803, 1.803], "its foci");
    let mut through = asymptotes(h.axis, h.a, h.b).map(|d| round(d.y / d.x * 4.8, 9));
    through.sort_by(f64::total_cmp);
    assert_eq!(through, [-3.2, 3.2], "its asymptotes");
    // given by its own numbers, there was no discriminant to read and no square to complete
    assert_eq!(
        conic_working(&whole, true, &names),
        [
            "Hyperbola: $\\frac{x^2}{2.25} - \\frac{y^2}{1} = 1$",
            "centre $C(0, 0)$, $a = 1.5$, $b = 1$, $c = 1.803$, $e = 1.202$",
            "asymptotes $y = 0.6667x$ and $y = -0.6667x$",
        ],
        "its working"
    );
    assert_eq!(
        conic_working(&p, true, &names),
        [
            "Parabola: $y^2 = 4x$",
            "vertex $V(0, 0)$, $4a = 4$, $a = 1$, focus $F(1, 0)$",
            "directrix $x = -1$, $e = 1$",
        ],
        "y² = 4x working"
    );
    // each parabola opens the way it says, each hyperbola along its axis
    for (opens, way) in [
        ("right", (1., 0.)),
        ("left", (-1., 0.)),
        ("up", (0., 1.)),
        ("down", (0., -1.)),
    ] {
        let turned = StandardConic {
            opens: opens.into(),
            ..own("parabola", 1., 1.)
        };
        let (_, _, axis, _, _) = parabola(&conic(&standard_conic(&turned)), opens);
        assert_eq!((round(axis.x, 9), round(axis.y, 9)), way, "{opens}");
    }
    let upright = StandardConic {
        axis: "y".into(),
        ..own("hyperbola", 1., 1.)
    };
    let axis = central(&conic(&standard_conic(&upright)), "hyperbola", "axis y").axis;
    at(axis, 0., 1., "a hyperbola opening up and down");
    // turned and moved, it is the notes' cross-term ellipse again: semi-axes √3 and √7 about
    // (−2, 0), turned 45°
    let again = standard_conic(&StandardConic {
        h: -2.,
        turn: 45.,
        ..own("ellipse", 3f64.sqrt(), 7f64.sqrt())
    });
    assert_eq!(
        [again.a, again.b, again.c, again.d, again.e, again.f].map(|v| round(v * 5. / again.a, 9)),
        [5., 4., 5., 20., 8., -1.],
        "5x² + 4xy + 5y² + 20x + 8y − 1 = 0, to a factor"
    );
    let equation = |a, b, c, d, e, f| equation_tex(&ConicInput { a, b, c, d, e, f });
    assert_eq!(
        equation(5., 4., 5., 20., 8., -1.),
        "5x^2 + 4xy + 5y^2 + 20x + 8y - 1 = 0",
        "the equation written out"
    );
    assert_eq!(
        equation(1., -1., 0., 0., -1., 0.),
        "x^2 - xy - y = 0",
        "ones and zeros left out"
    );
}

#[test]
fn a_centre_far_from_the_origin_has_no_rounding_noise() {
    // (x - 5000)²/9 + y²/4 = 1, turned 30° about its centre
    let own = StandardConic {
        kind: "ellipse".into(),
        h: 5000.,
        k: 0.,
        a: 3.,
        b: 2.,
        axis: "x".into(),
        opens: "right".into(),
        turn: 30.,
    };
    let q = conic(&standard_conic(&own));
    assert_eq!(
        crate::studios::form::conic::point(q.centre().unwrap()),
        "(5000, 0)"
    );
}
