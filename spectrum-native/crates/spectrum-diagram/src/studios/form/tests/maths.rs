//! 2.8's `maths.check.ts`, the rest: linear transformations against the notes and tutorials, the
//! plane the maths presets are drawn on, what their drawings show or hide, the labels clear, and
//! the file version.

use super::super::plane::{View, clip_line, nice_step, view_of};
use super::super::presets::preset_for;
use super::super::transformation::{
    BASIS, EIGENVECTOR, Eigen, LinearMap, Matrix, linear_map, linear_working,
};
use super::conics::along;
use super::{body, clear, count, draw, drawing, round};
use crate::studios::form::version;
use crate::studios::kit::P;
use regex::Regex;
use serde_json::{Value, json};
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

fn map(a: f64, b: f64, c: f64, d: f64) -> LinearMap {
    linear_map(Matrix { a, b, c, d })
}

fn real(m: &LinearMap, what: &str) -> ([f64; 2], [P; 2]) {
    let Eigen::Real { values, vectors } = m.eigen else {
        panic!("{what}: {:?}", m.eigen);
    };
    (values, vectors)
}

fn working(a: f64, b: f64, c: f64, d: f64, name: &str) -> Vec<String> {
    linear_working(Matrix { a, b, c, d }, name, BASIS, EIGENVECTOR)
}

fn p(x: f64, y: f64) -> P {
    P::new(x, y)
}

#[test]
fn shears_turns_and_reflections() {
    // Notes, Section 4, the horizontal shear H_x(1) = [1 1; 0 1]: the unit square goes to (1,0),
    // (2,1), (1,1), and "both have determinant 1"; its only eigenvalue is 1, along the x-axis
    let shear = map(1., 1., 0., 1.);
    assert_eq!(
        (shear.e1, shear.e2, shear.det),
        (p(1., 0.), p(1., 1.), 1.),
        "shear"
    );
    let along_x = Eigen::Repeated {
        value: 1.,
        vector: Some(p(1., 0.)),
    };
    assert_eq!(shear.eigen, along_x, "shear: one line of eigenvectors");
    assert_eq!(
        working(1., 1., 0., 1., "H"),
        [
            "$H\\mathbf{e}_1 = (1, 0)$, $H\\mathbf{e}_2 = (1, 1)$",
            "$\\det H = 1$: areas are kept",
            "$\\lambda = 1$ twice, with one line of eigenvectors along $\\mathbf{v} = (1, 0)$",
        ],
        "shear working"
    );
    // Tutorial 8, Q5 (3) and (4): [1 2; 0 1] is (x, y) → (x + 2y, y), [1 0; 3 1] is (x, y) →
    // (x, 3x + y)
    assert_eq!(map(1., 2., 0., 1.).e2, p(2., 1.));
    assert_eq!(map(1., 0., 3., 1.).e1, p(1., 3.));
    let along_y = Eigen::Repeated {
        value: 1.,
        vector: Some(p(0., 1.)),
    };
    assert_eq!(map(1., 0., 3., 1.).eigen, along_y, "the two shears");

    // Notes, Section 4, R(45°): the square's corners go to (0.707, 0.707) and (−0.707, 0.707); no
    // real eigenvectors. Section 5: the quarter-turn [0 −1; 1 0] has eigenvalues ±i
    let turn = map(FRAC_1_SQRT_2, -FRAC_1_SQRT_2, FRAC_1_SQRT_2, FRAC_1_SQRT_2);
    assert_eq!(
        [
            round(turn.e1.x, 3),
            round(turn.e1.y, 3),
            round(turn.e2.x, 3),
            round(turn.e2.y, 3),
            round(turn.det, 12)
        ],
        [0.707, 0.707, -0.707, 0.707, 1.],
        "rotation by 45°"
    );
    assert!(
        matches!(turn.eigen, Eigen::Complex { .. }),
        "rotation by 45°"
    );
    assert_eq!(
        map(0., -1., 1., 0.).eigen,
        Eigen::Complex { re: 0., im: 1. },
        "the quarter-turn: ±i"
    );
    assert_eq!(
        working(0., -1., 1., 0., "A")[2],
        "no real eigenvectors: $\\lambda =  \\pm i$",
        "and says so"
    );

    // Tutorial 8, Q6: reflection in y = x is [0 1; 1 0] with T(1,0) = (0,1); in y = 3x it is
    // (1/5)[−4 3; 3 4]. It fixes (1, m) and reverses (−m, 1); determinant −1
    let mirror = map(-0.8, 0.6, 0.6, 0.8);
    assert_eq!(
        (mirror.e1, mirror.e2, round(mirror.det, 12)),
        (p(-0.8, 0.6), p(0.6, 0.8), -1.)
    );
    let (values, vectors) = real(&mirror, "reflection");
    assert_eq!(
        values.map(|l| round(l, 12)),
        [1., -1.],
        "its eigenvalues 1 and −1"
    );
    along(vectors[0], 1., 3., "fixed along (1, 3)");
    along(vectors[1], -3., 1., "reversed along (−3, 1)");
    let swap = map(0., 1., 1., 0.);
    assert_eq!((swap.e1, swap.det), (p(0., 1.), -1.), "reflection in y = x");
    assert_eq!(
        real(&swap, "y = x").1,
        [p(1., 1.), p(1., -1.)],
        "reflection in y = x"
    );
    assert_eq!(
        working(0., 1., 1., 0., "A")[1],
        "$\\det A = -1$: areas are kept and the plane is turned over",
        "a reflection turns the plane over"
    );
}

#[test]
fn eigenvalues_and_eigenvectors() {
    // Tutorial 9, Q7 (2): [2 6; 1 3] has polynomial λ(λ − 5): (−3, 1) at 0 and (2, 1) at 5
    let flat = map(2., 6., 1., 3.);
    let (values, vectors) = real(&flat, "singular");
    assert_eq!(
        (flat.det, flat.singular, values),
        (0., true, [5., 0.]),
        "singular"
    );
    along(vectors[0], 2., 1., "(2, 1) at 5");
    along(vectors[1], -3., 1., "(−3, 1) at 0");
    assert_eq!(
        working(2., 6., 1., 3., "A"),
        [
            "$A\\mathbf{e}_1 = (2, 1)$, $A\\mathbf{e}_2 = (6, 3)$",
            "$\\det A = 0$: singular, the plane is squashed onto a line",
            "$\\lambda_1 = 5$ with $\\mathbf{v}_1 = (2, 1)$, $\\lambda_2 = 0$ with $\\mathbf{v}_2 = (3, -1)$",
        ],
        "singular working"
    );
    assert_eq!(
        working(0., 0., 0., 0., "A")[1..],
        [
            "$\\det A = 0$: singular, the plane is squashed onto the origin",
            "$\\lambda = 0$ twice: every vector is an eigenvector",
        ],
        "the zero matrix"
    );

    // Notes, Section 5, "Two different eigenspaces": [4 1; 2 3] has E_2 = span{(1, −2)} and
    // E_5 = span{(1, 1)}; Tutorial 9, Q7 (1): [1 10; 5 6] is (λ − 11)(λ + 4); the notes' [1 1; 4 1]
    // has 3 and −1 with v2 = ±2v1; the symmetric [1 4; 4 1] has 5 and −3 along (1, 1) and (−1, 1)
    for ((a, b, c, d), values, vectors) in [
        ((4., 1., 2., 3.), [5., 2.], [p(1., 1.), p(1., -2.)]),
        ((1., 10., 5., 6.), [11., -4.], [p(1., 1.), p(2., -1.)]),
        ((1., 1., 4., 1.), [3., -1.], [p(1., 2.), p(1., -2.)]),
        ((1., 4., 4., 1.), [5., -3.], [p(1., 1.), p(1., -1.)]),
    ] {
        assert_eq!(
            real(&map(a, b, c, d), "real"),
            (values, vectors),
            "[{a} {b}; {c} {d}]"
        );
    }
    // Tutorial 9, Q6 (1): (3, 1) is an eigenvector of [7 3; 3 −1] with eigenvalue 8
    let (values, vectors) = real(&map(7., 3., 3., -1.), "T9 Q6(1)");
    assert_eq!((values[0], vectors[0]), (8., p(3., 1.)), "[7 3; 3 −1]");
    // Notes, "Repeated roots": [1 4; −4 −7] is (λ + 3)², with E_−3 = span{(1, −1)}
    let repeated = Eigen::Repeated {
        value: -3.,
        vector: Some(p(1., -1.)),
    };
    assert_eq!(map(1., 4., -4., -7.).eigen, repeated, "[1 4; −4 −7]");
    // Notes, PCA: [7 −3; −3 1] has 4 ± 3√2 along (1, 1 − √2) and (1, 1 + √2), and determinant −2
    let pca = map(7., -3., -3., 1.);
    let (values, vectors) = real(&pca, "PCA");
    assert_eq!(pca.det, -2.);
    assert_eq!(
        values.map(|l| round(l, 9)),
        [round(4. + 3. * SQRT_2, 9), round(4. - 3. * SQRT_2, 9)],
        "[7 −3; −3 1]"
    );
    along(vectors[0], 1., 1. - SQRT_2, "(1, 1 − √2)");
    along(vectors[1], 1., 1. + SQRT_2, "(1, 1 + √2)");
    // Notes, Section 4, composition: BA = [1 1; 0 2] sends the square to (1,0), (2,2), (1,2)
    let ba = map(1., 1., 0., 2.);
    assert_eq!(
        (ba.e1, ba.e2, ba.e1.plus(ba.e2), ba.det),
        (p(1., 0.), p(1., 2.), p(2., 2.), 2.)
    );
    // S = 2I: every vector is an eigenvector, and areas are multiplied by 4
    let every = Eigen::Repeated {
        value: 2.,
        vector: None,
    };
    assert_eq!(map(2., 0., 0., 2.).eigen, every, "uniform scaling");
    assert_eq!(
        working(2., 0., 0., 2., "S")[1],
        "$\\det S = 4$: areas are multiplied by 4"
    );
}

#[test]
fn the_plane_they_are_drawn_on() {
    assert_eq!(
        [
            nice_step(0.13),
            nice_step(0.3),
            nice_step(0.6),
            nice_step(8.)
        ],
        [0.1, 0.2, 0.5, 10.],
        "steps of 1, 2 and 5"
    );
    let view = View {
        x0: -1.,
        x1: 2.,
        y0: -3.,
        y1: 3.,
    };
    assert_eq!(
        clip_line(p(0., 0.), p(1., 1.), view),
        Some((p(-1., -1.), p(2., 2.))),
        "a line cut to the view"
    );
    assert_eq!(
        clip_line(p(5., 0.), p(0., 1.), view),
        None,
        "a line that misses it"
    );
    // the origin is in view when it is near, and left out when the conic is far from it
    assert!(
        view_of(&[p(1., 1.), p(3., 2.)], 1e-9).x0 < 0.,
        "the origin in view"
    );
    assert!(
        view_of(&[p(100., 100.), p(103., 102.)], 1e-9).x0 > 0.,
        "the origin left out"
    );
}

/// A conic by its general equation, with more of the form's values.
fn general(coefficients: [f64; 6], more: &Value) -> Value {
    let [a, b, c, d, e, f] = coefficients;
    let mut values = json!({ "A": a, "B": b, "C": c, "D": d, "E": e, "F": f });
    for (key, value) in more.as_object().into_iter().flatten() {
        values[key] = value.clone();
    }
    values
}

const NOTES: [f64; 6] = [5., 4., 5., 20., 8., -1.];
const HYPERBOLA: [f64; 6] = [1., 0., -2., -4., 3., 1.];
const PARABOLA: [f64; 6] = [1., 0., 0., -4., 3., -1.];
const TURNED_PARABOLA: [f64; 6] = [1., -2., 1., -8., -8., 0.];
const CIRCLE: [f64; 6] = [1., 0., 1., -8., 2., -19.];

fn conic(coefficients: [f64; 6], more: &Value) -> String {
    body("conic", &general(coefficients, more), &json!({}))
}

fn all_in(body: &str, parts: &[&str], what: &str) {
    for part in parts {
        assert!(body.contains(part), "{what}: {part}");
    }
}

#[test]
fn a_conics_drawing_shows_and_hides() {
    let none = json!({});
    let own = conic(NOTES, &none);
    assert!(
        own.contains("\\draw[very thick, teal, rotate around={135:(3.5,3.5)}] (3.5,3.5) ellipse [x radius=3.341, y radius=2.187];"),
        "the ellipse, thick and teal, turned to its axes"
    );
    assert_eq!(
        count(&own, "\\draw[red, line width=0.8pt]"),
        2,
        "two foci as red crosses"
    );
    assert_eq!(
        count(&own, "\\draw[->, dashed]"),
        2,
        "the turned axes dashed"
    );
    all_in(
        &own,
        &[
            "{$U$}", "{$V$}", "{$C$}", "{$F_1$}", "{$F_2$}", "{$V_1$}", "{$V_2$}",
        ],
        "named: the turned axes, the centre, foci and vertices",
    );
    // not A and B, the letters of B² − 4AC in the working under it
    assert!(
        !Regex::new(r"\{\$[AB]\$\}").unwrap().is_match(&own),
        "no point named A or B"
    );
    assert!(
        own.contains("% centre C(-2, 0), a = 2.646, b = 1.732, c = 2, e = 0.7559"),
        "the working in the code's comments"
    );
    let hidden = conic(
        NOTES,
        &json!({ "foci": false, "vertices": false, "axes": false, "ticks": false, "results": false }),
    );
    for gone in ["red", "dashed", "$V_", "foreach", "align=center"] {
        assert!(!hidden.contains(gone), "each can be hidden: {gone}");
    }
    let hyperbola = conic(HYPERBOLA, &none);
    assert_eq!(
        count(&hyperbola, "\\draw[dashed, gray]"),
        2,
        "a hyperbola's asymptotes dashed grey"
    );
    assert_eq!(count(&hyperbola, "cosh"), 2, "and both branches");
    assert!(
        !conic(HYPERBOLA, &json!({ "asymptotes": false })).contains("dashed, gray"),
        "asymptotes hidden"
    );
    let parabola = conic(PARABOLA, &none);
    assert_eq!(
        count(&parabola, "\\draw[dashed, gray]"),
        1,
        "a parabola's directrix dashed grey"
    );
    all_in(
        &parabola,
        &["{directrix}", "{$V$}", "{$F$}"],
        "its vertex and focus",
    );
    assert!(
        !conic(PARABOLA, &json!({ "directrix": false })).contains("dashed, gray"),
        "directrix hidden"
    );
    assert!(
        conic([1., 0., 1., 0., 0., 1.], &json!({ "results": false })).contains("{No real points}"),
        "no real points: the figure says so"
    );
    assert!(
        conic(CIRCLE, &json!({ "title": "50% (a) circle" })).contains("{50\\% (a) circle}"),
        "a % in the title escaped"
    );
    // a conic far from the origin keeps its size, with the axes along the view's edges
    let bad = Regex::new("NaN|Infinity|undefined").unwrap();
    assert!(
        !bad.is_match(&conic([1., 0., 1., -200., -200., 19999.], &none)),
        "far from the origin"
    );
    for (what, values) in [
        (
            "nothing second-degree",
            general([0., 0., 0., 1., 2., -4.], &none),
        ),
        ("nothing at all", general([0.; 6], &none)),
        ("a tiny ellipse", general([19., 0., 2., -4., 3., 1.], &none)),
        (
            "a parabola turned 30°",
            json!({ "input": "standard", "kind": "parabola", "h": 1, "k": 1, "a": 0.5, "opens": "up", "turn": 30 }),
        ),
        ("one line twice", general([1., 0., 0., -4., 0., 4.], &none)),
    ] {
        assert!(!bad.is_match(&body("conic", &values, &none)), "{what}");
    }
}

#[test]
fn a_conics_names_are_typed_switched_hidden_and_kept_apart() {
    let none = json!({});
    let lower = conic(NOTES, &json!({ "axisNames": "uv" }));
    all_in(
        &lower,
        &[
            "{$u$}",
            "{$v$}",
            "$7(u + 1.414)^2 + 3(v - 1.414)^2 = 21$",
            "% 7(u + 1.414)^2",
        ],
        "u and v: the axes, the working and the comments",
    );
    let typed = conic(
        NOTES,
        &json!({
            "axisNames": "own", "axisU": "X'", "axisV": "Y'", "centre": "O", "vertex1": "A_1",
            "vertex2": "A_2", "focus1": "S", "focus2": "S'"
        }),
    );
    all_in(
        &typed,
        &[
            "{$X'$}",
            "{$Y'$}",
            "{$O$}",
            "{$A_1$}",
            "{$A_2$}",
            "{$S$}",
            "{$S'$}",
            "7(X' + 1.414)^2",
            "centre $O(-2, 0)$",
        ],
        "every name typed, in the figure and the working",
    );
    let unnamed = conic(
        NOTES,
        &json!({ "axisNames": "own", "axisU": "X'", "centre": "", "coordinates": true }),
    );
    assert!(
        !Regex::new(r"\{\$\((-2, 0)\)\$\}|\{\$Y'\$\}|\{\$C")
            .unwrap()
            .is_match(&unnamed),
        "an empty name hides its label, coordinates too"
    );
    assert!(
        conic(NOTES, &json!({ "centre": "" })).contains("centre $(-2, 0)$"),
        "and the working gives the coordinates alone"
    );
    assert!(
        conic(NOTES, &json!({ "centre": "50% $C$" })).contains("{$50\\% C$}"),
        "a name escaped as the form's other text is, with no $ of its own"
    );
    let turned_hyperbola = body(
        "conic",
        &json!({
            "input": "standard", "kind": "hyperbola", "a": 1.5, "b": 1, "turn": 30,
            "axisNames": "own", "axisU": "U_1", "axisV": "V'"
        }),
        &none,
    );
    all_in(
        &turned_hyperbola,
        &["\\frac{{U_1}^2}{2.25} - \\frac{{V'}^2}{1} = 1", "{$U_1$}"],
        "a longer name squared in braces, so it takes its square",
    );
    assert!(
        !Regex::new(r"\{\$[UVuv]\$\}")
            .unwrap()
            .is_match(&conic(CIRCLE, &none)),
        "no turn, no turned axes named"
    );
    // a parabola turned 45°: U and V would put V on an axis and the vertex, so the axes are u and
    // v; typed, as typed
    all_in(
        &conic(TURNED_PARABOLA, &none),
        &["{$u$}", "{$v$}", "{$V$}", "$v^2 = 5.657u$"],
        "a turned parabola's axes u and v beside its vertex V",
    );
    assert!(
        conic(TURNED_PARABOLA, &json!({ "vertex": "P" })).contains("{$U$}"),
        "U and V again once the vertex is P"
    );
    assert!(
        conic(TURNED_PARABOLA, &json!({ "axisNames": "own" })).contains("{$U$}"),
        "typed U and V kept as typed"
    );
    all_in(
        &conic(PARABOLA, &json!({ "coordinates": true })),
        &["{$F(2, 0.9167)$}", "{$V(2, 1.667)$}"],
        "coordinates beside the names",
    );
    all_in(
        &conic(HYPERBOLA, &json!({ "coordinates": true })),
        &[
            "{$V_1(0.6307, 0.75)$}",
            "{$V_2(3.369, 0.75)$}",
            "{$C(2, 0.75)$}",
        ],
        "a hyperbola's vertices V₁ and V₂ with theirs",
    );
}

#[test]
fn a_transformations_drawing_shows_and_hides() {
    let none = json!({});
    let warp = |more: Value| body("transformation", &more, &none);
    let own = warp(json!({}));
    assert!(
        own.contains(
            "\\draw[blue, dashed] (0.6,0.6) -- (3.1,0.6) -- (3.1,3.1) -- (0.6,3.1) -- cycle;"
        ),
        "the unit square blue and dashed"
    );
    all_in(
        &own,
        &["\\fill[red!10]", "\\draw[red, thick]"],
        "its image red over a light fill",
    );
    assert_eq!(count(&own, "\\draw[gray!55]"), 2, "two eigenlines grey");
    all_in(
        &own,
        &[
            "{$A\\mathbf{e}_2$}",
            "{$\\mathbf{e}_2$}",
            "{$A\\mathbf{v}_1$}",
            "{$\\mathbf{v}_1$}",
            "{$A\\mathbf{e}_1 = \\mathbf{e}_1$}",
        ],
        "vectors named, one that stays named once",
    );
    let bare = warp(json!({ "basis": false, "eigen": false, "ticks": false, "results": false }));
    for gone in ["mathbf", "gray!55", "foreach", "align=center"] {
        assert!(!bare.contains(gone), "each can be hidden: {gone}");
    }
    assert!(
        !warp(json!({ "a11": 0, "a12": -1, "a21": 1, "a22": 0 })).contains("gray!55"),
        "a rotation has no eigenlines to draw"
    );
    let grid = warp(json!({ "show": "grid" }));
    assert_eq!(
        count(&grid, "very thin") + count(&grid, "red!45"),
        2,
        "a grid before and after"
    );
    assert!(
        warp(json!({ "name": "H_x(1)" })).contains("$\\det H_x(1) = 2$"),
        "its name in the working"
    );
    assert!(
        warp(json!({ "name": "50%" })).contains("$50\\%\\mathbf{e}_2$"),
        "a % in the name escaped"
    );
    // the vectors' names: \hat{\imath}-style or any, in the figure and the working; empty leaves
    // the arrows unnamed
    all_in(
        &warp(json!({ "basisName": "\\hat{e}", "eigenName": "\\vec{u}" })),
        &[
            "{$A\\hat{e}_2$}",
            "{$\\hat{e}_2$}",
            "{$A\\vec{u}_1$}",
            "$A\\hat{e}_1 = (1, 0)$",
            "$\\vec{u}_1 = ",
        ],
        "e and v renamed in the figure and the working",
    );
    let unnamed = warp(json!({ "basisName": "", "eigenName": "" }));
    for gone in [
        "{$A\\mathbf{e}_2$}",
        "{$\\mathbf{e}_2$}",
        "{$A\\mathbf{v}_1$}",
        "{$\\mathbf{v}_1$}",
    ] {
        assert!(
            !unnamed.contains(gone),
            "empty: no names on the arrows: {gone}"
        );
    }
    assert!(
        unnamed.contains("$A\\mathbf{e}_1 = (1, 0)$"),
        "the working with e and v"
    );
    let bad = Regex::new("NaN|Infinity|undefined").unwrap();
    for [a11, a12, a21, a22] in [
        [0., 0., 0., 0.],
        [2., 6., 1., 3.],
        [1., 0., 0., 1.],
        [-0.8, 0.6, 0.6, 0.8],
        [1000., 0., 0., 0.001],
    ] {
        let drawn = warp(json!({ "a11": a11, "a12": a12, "a21": a21, "a22": a22 }));
        assert!(!bad.is_match(&drawn), "[{a11} {a12}; {a21} {a22}]");
    }
}

#[test]
fn labels_keep_clear_in_the_notes_figures() {
    let none = json!({});
    for (what, values) in [
        ("the cross-term ellipse", general(NOTES, &none)),
        ("xy = 1", general([0., 1., 0., 0., 0., -1.], &none)),
        ("T1(a) circle", general(CIRCLE, &none)),
        ("T1(b) ellipse", general([1., 0., 2., -4., 3., -15.], &none)),
        ("T1(c) hyperbola", general(HYPERBOLA, &none)),
        ("T1(d) parabola", general(PARABOLA, &none)),
        (
            "T1b(a) hyperbola",
            general([-1., 0., 1., 0., 0., -19.], &none),
        ),
        (
            "T1b(d) parabola, with coordinates",
            general([0., 0., 1., -1., 1., -1.], &json!({ "coordinates": true })),
        ),
        ("x² − y² = 0", general([1., 0., -1., 0., 0., 0.], &none)),
        ("x² + 2y² = 0", general([1., 0., 2., 0., 0., 0.], &none)),
        ("A4, k = 1", general([1., 0., 0., -4., 0., 3.], &none)),
        (
            "y² = 4x",
            json!({ "input": "standard", "kind": "parabola", "a": 1 }),
        ),
        ("ellipse (3 and 2)", json!({ "input": "standard" })),
        (
            "x² + 4xy + y² = 3",
            general([1., 4., 1., 0., 0., -3.], &none),
        ),
    ] {
        clear(
            &draw("conic", &values, &none),
            &format!("{what}: no label touches"),
        );
    }
    let h = FRAC_1_SQRT_2;
    for (what, values) in [
        ("shear then stretch", json!({})),
        ("H_x(1)", json!({ "a22": 1 })),
        ("R(45°)", json!({ "a11": h, "a12": -h, "a21": h, "a22": h })),
        (
            "reflection in y = 3x",
            json!({ "a11": -0.8, "a12": 0.6, "a21": 0.6, "a22": 0.8 }),
        ),
        (
            "[2 6; 1 3]",
            json!({ "a11": 2, "a12": 6, "a21": 1, "a22": 3 }),
        ),
        ("2I", json!({ "a11": 2, "a12": 0, "a21": 0, "a22": 2 })),
    ] {
        clear(
            &draw("transformation", &values, &none),
            &format!("{what}: no label touches"),
        );
    }
}

#[test]
fn both_presets_are_version_5_and_plain_tikz() {
    let none = json!({});
    for id in ["conic", "transformation"] {
        assert!(preset_for(id).unwrap().version5, "{id}");
        assert_eq!(version(&drawing(id, &none, &none)), 5, "{id}: version 5");
    }
    assert_eq!(
        draw("conic", &none, &none).code.packages,
        ["tikz"],
        "plain TikZ"
    );
    assert_eq!(
        draw("transformation", &none, &none).code.libraries,
        ["arrows.meta", "babel"],
        "plain TikZ"
    );
}
