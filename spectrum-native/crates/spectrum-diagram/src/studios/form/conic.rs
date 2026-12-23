//! A conic section's numbers and working (2.8's `form/conics.ts`): from the general equation
//! Ax² + Bxy + Cy² + Dx + Ey + F = 0, or from an ellipse's, hyperbola's or parabola's own numbers.
//! It is classified (the degenerate cases too: a point, two lines, nothing), its axes are turned
//! by θ when there is an xy term (cot 2θ = (A − C)/B), and the squares are completed, as
//! MATH2150's notes do it.

use super::writer::fmt;
use crate::studios::kit::P;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ConicInput {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

pub(crate) fn add(p: P, d: P, t: f64) -> P {
    P::new(p.x + d.x * t, p.y + d.y * t)
}

pub(crate) fn perp(d: P) -> P {
    P::new(-d.y, d.x)
}

fn unit(d: P) -> P {
    P::new(d.x / d.x.hypot(d.y), d.y / d.x.hypot(d.y))
}

pub(crate) fn neg(d: P) -> P {
    P::new(-d.x, -d.y)
}

/// What the squares alone say (the sign of B² − 4AC), before the constant decides whether it is
/// degenerate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    Ellipse,
    Hyperbola,
    Parabola,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Central {
    Circle,
    Ellipse,
    Hyperbola,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Central {
        kind: Central,
        centre: P,
        a: f64,
        b: f64,
        c: f64,
        e: f64,
        /// Along the major or transverse axis.
        axis: P,
        foci: [P; 2],
        vertices: [P; 2],
    },
    Parabola {
        vertex: P,
        /// Vertex to focus.
        a: f64,
        /// The way it opens.
        axis: P,
        focus: P,
        /// Where the axis meets the directrix.
        foot: P,
    },
    Point {
        centre: P,
    },
    Lines {
        centre: P,
        dirs: [P; 2],
    },
    Parallel {
        through: [P; 2],
        dir: P,
    },
    /// Twice: a parabola's equation gone flat; not twice: no second-degree term at all.
    Line {
        through: P,
        dir: P,
        twice: bool,
    },
    None,
}

/// The equation in axes turned by theta (degrees, 0 ≤ θ < 90), u and v along them:
/// λ1u² + λ2v² + g1u + g2v + F = 0; and the conic it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Conic {
    pub theta: f64,
    pub u: P,
    pub v: P,
    pub l1: f64,
    pub l2: f64,
    pub g1: f64,
    pub g2: f64,
    pub f: f64,
    pub disc: f64,
    pub family: Family,
    pub kind: Kind,
}

impl Conic {
    /// 2.8's name for its kind.
    pub fn name(&self) -> &'static str {
        match self.kind {
            Kind::Central {
                kind: Central::Circle,
                ..
            } => "circle",
            Kind::Central {
                kind: Central::Ellipse,
                ..
            } => "ellipse",
            Kind::Central {
                kind: Central::Hyperbola,
                ..
            } => "hyperbola",
            Kind::Parabola { .. } => "parabola",
            Kind::Point { .. } => "point",
            Kind::Lines { .. } => "lines",
            Kind::Parallel { .. } => "parallel",
            Kind::Line { .. } => "line",
            Kind::None => "none",
        }
    }

    /// The centre of a conic that has one (a point and crossing lines too).
    pub fn centre(&self) -> Option<P> {
        match self.kind {
            Kind::Central { centre, .. } | Kind::Point { centre } | Kind::Lines { centre, .. } => {
                Some(centre)
            }
            _ => None,
        }
    }
}

fn zero(value: f64, against: f64) -> bool {
    value.abs() <= 1e-9 * against
}

/// The conic an equation is: its kind, and where everything on it is.
#[allow(
    clippy::too_many_lines,
    reason = "one classification, case by case as 2.8 has it"
)]
pub(crate) fn conic(input: &ConicInput) -> Conic {
    let ConicInput {
        a,
        b,
        c: cc,
        d,
        e,
        f,
    } = *input;
    let scale = a.abs().max(b.abs()).max(cc.abs());
    // the acute turn that removes the xy term
    let mut t = if zero(b, scale) {
        0.
    } else {
        b.atan2(a - cc) / 2.
    };
    if t < 0. {
        t += PI / 2.;
    }
    let (c, s) = (t.cos(), t.sin());
    let (u, v) = (P::new(c, s), P::new(-s, c));
    let (l1, l2) = (
        a * c * c + b * s * c + cc * s * s,
        a * s * s - b * s * c + cc * c * c,
    );
    let (g1, g2) = (d * c + e * s, -d * s + e * c);
    let flat1 = zero(l1, scale);
    let flat2 = zero(l2, scale);
    let no_squares = scale == 0. || scale.is_nan();
    let family = if no_squares {
        Family::None
    } else if flat1 || flat2 {
        Family::Parabola
    } else if l1 * l2 > 0. {
        Family::Ellipse
    } else {
        Family::Hyperbola
    };
    let with = |kind: Kind| Conic {
        theta: t * 180. / PI,
        u,
        v,
        l1,
        l2,
        g1,
        g2,
        f,
        disc: b * b - 4. * a * cc,
        family,
        kind,
    };
    // a coordinate that is only the rounding of the other, far from the origin, is 0
    let clean = |v: f64, by: f64| if v.abs() < 1e-10 * by.abs() { 0. } else { v };
    let on = |p: P, q: P, by_p: f64, by_q: f64| {
        let by = by_p.hypot(by_q);
        P::new(
            clean(by_p * p.x + by_q * q.x, by),
            clean(by_p * p.y + by_q * q.y, by),
        )
    };
    if no_squares {
        let n = d.hypot(e);
        return with(if n == 0. || n.is_nan() {
            Kind::None
        } else {
            Kind::Line {
                through: P::new(-f * d / (n * n), -f * e / (n * n)),
                dir: P::new(-e / n, d / n),
                twice: false,
            }
        });
    }
    if !flat1 && !flat2 {
        // λ1(u − U0)² + λ2(v − V0)² = K
        let (k1, k2) = (g1 * g1 / (4. * l1), g2 * g2 / (4. * l2));
        let k = k1 + k2 - f;
        let centre = on(u, v, -g1 / (2. * l1), -g2 / (2. * l2));
        let flat = zero(k, k1.abs() + k2.abs() + f.abs());
        let ends = |axis: P, d: f64| [add(centre, axis, -d), add(centre, axis, d)];
        if l1 * l2 > 0. {
            if flat {
                return with(Kind::Point { centre });
            }
            if k / l1 < 0. {
                return with(Kind::None);
            }
            let (su, sv) = ((k / l1).sqrt(), (k / l2).sqrt());
            let round = zero(l1 - l2, scale);
            let (a, b, axis) = if su >= sv { (su, sv, u) } else { (sv, su, v) };
            let focal = if round { 0. } else { (a * a - b * b).sqrt() };
            return with(Kind::Central {
                kind: if round {
                    Central::Circle
                } else {
                    Central::Ellipse
                },
                centre,
                a,
                b,
                c: focal,
                e: focal / a,
                axis,
                foci: ends(axis, focal),
                vertices: ends(axis, a),
            });
        }
        if flat {
            let r = (-l1 / l2).sqrt();
            return with(Kind::Lines {
                centre,
                dirs: [unit(add(u, v, r)), unit(add(u, v, -r))],
            });
        }
        let (across, along, axis) = if k / l1 > 0. {
            (l1, l2, u)
        } else {
            (l2, l1, v)
        };
        let (a, b) = ((k / across).sqrt(), (-k / along).sqrt());
        let focal = a.hypot(b);
        return with(Kind::Central {
            kind: Central::Hyperbola,
            centre,
            a,
            b,
            c: focal,
            e: focal / a,
            axis,
            foci: ends(axis, focal),
            vertices: ends(axis, a),
        });
    }
    // one square only: sq·s² + gs·s + gl·l + F = 0, s along the squared axis and l along the other
    let (sq, gs, gl, s_axis, l_axis) = if flat2 {
        (l1, g1, g2, u, v)
    } else {
        (l2, g2, g1, v, u)
    };
    let s0 = -gs / (2. * sq);
    let rest = gs * gs / (4. * sq) - f;
    if !zero(gl, d.hypot(e)) {
        // (s − S0)² = −(gl/sq)(l − rest/gl)
        let vertex = on(s_axis, l_axis, s0, rest / gl);
        let a = (gl / sq).abs() / 4.;
        let axis = if gl / sq < 0. { l_axis } else { neg(l_axis) };
        return with(Kind::Parabola {
            vertex,
            a,
            axis,
            focus: add(vertex, axis, a),
            foot: add(vertex, axis, -a),
        });
    }
    // (s − S0)² = rest/sq
    if zero(rest, f.abs() + (gs * gs / (4. * sq)).abs()) {
        return with(Kind::Line {
            through: on(s_axis, l_axis, s0, 0.),
            dir: l_axis,
            twice: true,
        });
    }
    if rest / sq < 0. {
        return with(Kind::None);
    }
    let r = (rest / sq).sqrt();
    with(Kind::Parallel {
        through: [
            on(s_axis, l_axis, s0 - r, 0.),
            on(s_axis, l_axis, s0 + r, 0.),
        ],
        dir: l_axis,
    })
}

/// A conic given by its own numbers, about (h, k) and turned by `turn` degrees.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StandardConic {
    /// `ellipse`, `hyperbola` or `parabola`.
    pub kind: String,
    pub h: f64,
    pub k: f64,
    pub a: f64,
    pub b: f64,
    /// A hyperbola's: `x` or `y`.
    pub axis: String,
    /// A parabola's: `right`, `left`, `up` or `down`.
    pub opens: String,
    pub turn: f64,
}

/// The equation of a conic given by its own numbers: an ellipse x²/a² + y²/b² = 1; a hyperbola
/// x²/a² − y²/b² = 1 (axis x) or y²/a² − x²/b² = 1 (axis y); a parabola y² = 4ax (opening right)
/// and its three turns.
pub(crate) fn standard_conic(own: &StandardConic) -> ConicInput {
    let StandardConic {
        h, k, a, b, turn, ..
    } = *own;
    // about the centre, before turning: A′x² + C′y² + D′x + E′y + F′ = 0
    let (a1, c1, d1, e1, f1) = match (own.kind.as_str(), own.axis.as_str(), own.opens.as_str()) {
        ("ellipse", _, _) => (1. / (a * a), 1. / (b * b), 0., 0., -1.),
        ("hyperbola", "x", _) => (1. / (a * a), -1. / (b * b), 0., 0., -1.),
        ("hyperbola", _, _) => (-1. / (b * b), 1. / (a * a), 0., 0., -1.),
        (_, _, "right") => (0., 1., -4. * a, 0., 0.),
        (_, _, "left") => (0., 1., 4. * a, 0., 0.),
        (_, _, "up") => (1., 0., 0., -4. * a, 0.),
        _ => (1., 0., 0., 4. * a, 0.),
    };
    let t = turn * PI / 180.;
    let (c, s) = (t.cos(), t.sin());
    let (aa, bb, cc) = (
        a1 * c * c + c1 * s * s,
        2. * (a1 - c1) * s * c,
        a1 * s * s + c1 * c * c,
    );
    let (d0, e0) = (d1 * c - e1 * s, d1 * s + e1 * c);
    ConicInput {
        a: aa,
        b: bb,
        c: cc,
        d: d0 - 2. * aa * h - bb * k,
        e: e0 - bb * h - 2. * cc * k,
        f: f1 + aa * h * h + bb * h * k + cc * k * k - d0 * h - e0 * k,
    }
}

// ─── the working, as the notes write it ───

/// Terms added up: 5x^2 + 4xy − y, a coefficient of 1 left out before a name, a zero term left out.
fn sum(terms: &[(f64, &str)]) -> String {
    let mut out = String::new();
    let kept = terms
        .iter()
        .filter(|(coefficient, _)| fmt(*coefficient) != "0");
    for (i, (coefficient, name)) in kept.enumerate() {
        out.push_str(match (*coefficient < 0., i > 0) {
            (true, true) => " - ",
            (true, false) => "-",
            (false, true) => " + ",
            (false, false) => "",
        });
        let size = fmt(coefficient.abs());
        if size != "1" || name.is_empty() {
            out.push_str(&size);
        }
        out.push_str(name);
    }
    if out.is_empty() { "0".into() } else { out }
}

pub(crate) fn equation_tex(input: &ConicInput) -> String {
    format!(
        "{} = 0",
        sum(&[
            (input.a, "x^2"),
            (input.b, "xy"),
            (input.c, "y^2"),
            (input.d, "x"),
            (input.e, "y"),
            (input.f, ""),
        ])
    )
}

/// (x − 2), (y + 0.75), or the bare name when there is no shift.
fn shifted(name: &str, by: f64) -> String {
    if fmt(by) == "0" {
        name.to_owned()
    } else {
        format!(
            "({name} {} {})",
            if by > 0. { "-" } else { "+" },
            fmt(by.abs())
        )
    }
}

/// Squared, a name of more than a letter in braces so `X'` or `U_1` takes its square: `{X'}^2`.
fn squared(name: &str, by: f64) -> String {
    if fmt(by) == "0" && name.encode_utf16().count() > 1 {
        format!("{{{name}}}^2")
    } else {
        format!("{}^2", shifted(name, by))
    }
}

pub(crate) fn point(p: P) -> String {
    format!("({}, {})", fmt(p.x), fmt(p.y))
}

/// What the figure and the working call things: the turned axes, the centre, the vertices and
/// foci, a parabola's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConicNames {
    pub axes: [String; 2],
    pub centre: String,
    pub vertices: [String; 2],
    pub foci: [String; 2],
    pub vertex: String,
    pub focus: String,
}

impl Default for ConicNames {
    /// As the notes draw them (the turned axes U and V), with V₁, V₂, C, F₁ and F₂ for the rest.
    fn default() -> Self {
        let s = str::to_owned;
        Self {
            axes: [s("U"), s("V")],
            centre: s("C"),
            vertices: [s("V_1"), s("V_2")],
            foci: [s("F_1"), s("F_2")],
            vertex: s("V"),
            focus: s("F"),
        }
    }
}

/// A point's name and coordinates in the working, or the coordinates alone when it has no name.
fn point_named(name: &str, p: P) -> String {
    format!("${name}{}$", point(p))
}

/// The line through p along d: y = mx + c, or x = c when it is vertical.
pub(crate) fn line_tex(p: P, d: P) -> String {
    if d.x.abs() < 1e-9 * d.x.hypot(d.y) {
        return format!("x = {}", fmt(p.x));
    }
    let m = d.y / d.x;
    format!("y = {}", sum(&[(m, "x"), (p.y - m * p.x, "")]))
}

pub(crate) fn kind_name(q: &Conic) -> &'static str {
    match q.name() {
        "circle" => "Circle",
        "ellipse" => "Ellipse",
        "hyperbola" => "Hyperbola",
        "parabola" => "Parabola",
        "point" => "A single point, not a curve (a degenerate ellipse)",
        "lines" => "Two lines that cross (a degenerate hyperbola)",
        "parallel" => "Two parallel lines (a degenerate parabola)",
        "line" => "One line, counted twice (a degenerate parabola)",
        _ => "No real points, so nothing to draw",
    }
}

/// The ways a hyperbola's two asymptotes run from its centre.
pub(crate) fn asymptotes(axis: P, a: f64, b: f64) -> [P; 2] {
    let along = P::new(axis.x * a, axis.y * a);
    [
        unit(add(along, perp(axis), b)),
        unit(add(along, perp(axis), -b)),
    ]
}

/// What the conic is and how that was found, a line each: its kind, the turn, the completed
/// squares, the standard form and its numbers. `own`: it was given by its own numbers, so there
/// was no discriminant to read or square to complete.
pub(crate) fn conic_working(q: &Conic, own: bool, names: &ConicNames) -> Vec<String> {
    let out = steps(q, own, names);
    // with nothing to say about how it was classified, its name leads the next line
    if own && out.len() > 1 {
        let mut led = vec![format!("{}: {}", out[0], out[1])];
        led.extend_from_slice(&out[2..]);
        led
    } else {
        out
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "the working, line by line as 2.8 writes it"
)]
fn steps(q: &Conic, own: bool, names: &ConicNames) -> Vec<String> {
    if q.family == Family::None {
        return vec![match q.kind {
            Kind::Line { through, dir, .. } => format!(
                "Not a conic (no $x^2$, $xy$ or $y^2$ term): the straight line ${}$",
                line_tex(through, dir)
            ),
            _ => "Not a conic: the equation has no $x$ or $y$".into(),
        }];
    }
    let turned = q.theta != 0.;
    // the turned coordinates are named as the turned axes are; one left unnamed in the figure is
    // u or v here
    let or = |name: &str, fallback: &str| {
        if name.is_empty() {
            fallback.to_owned()
        } else {
            name.to_owned()
        }
    };
    let (p, r) = if turned {
        (or(&names.axes[0], "u"), or(&names.axes[1], "v"))
    } else {
        ("x".to_owned(), "y".to_owned())
    };
    let mut out = vec![if own {
        kind_name(q).to_owned()
    } else {
        format!(
            "{}: $B^2 - 4AC = {}{}$",
            kind_name(q),
            fmt(if q.family == Family::Parabola {
                0.
            } else {
                q.disc
            }),
            match q.family {
                Family::Ellipse => " < 0",
                Family::Hyperbola => " > 0",
                _ => "",
            }
        )
    }];
    if turned {
        out.push(format!(
            "axes turned by $\\theta = {}^\\circ${}",
            fmt(q.theta),
            if own {
                ""
            } else {
                ", where $\\cot 2\\theta = \\frac{A - C}{B}$"
            }
        ));
    }
    let lines_tex = |through: &[P], dirs: &[P]| -> String {
        through
            .iter()
            .flat_map(|t| dirs.iter().map(move |d| format!("${}$", line_tex(*t, *d))))
            .collect::<Vec<_>>()
            .join(" and ")
    };
    if q.family != Family::Parabola {
        let (u0, v0) = (-q.g1 / (2. * q.l1), -q.g2 / (2. * q.l2));
        let k = match q.kind {
            Kind::Point { .. } | Kind::Lines { .. } => 0.,
            _ => q.g1 * q.g1 / (4. * q.l1) + q.g2 * q.g2 / (4. * q.l2) - q.f,
        };
        if let Kind::Central {
            kind: Central::Circle,
            centre,
            a,
            ..
        } = q.kind
        {
            out.push(format!(
                "${} + {} = {}$",
                squared(&p, u0),
                squared(&r, v0),
                fmt(k / q.l1)
            ));
            out.push(format!(
                "centre {}, radius ${}$",
                point_named(&names.centre, centre),
                fmt(a)
            ));
            return out;
        }
        if !own {
            out.push(format!(
                "${} = {}$",
                sum(&[(q.l1, &squared(&p, u0)), (q.l2, &squared(&r, v0))]),
                fmt(k)
            ));
        }
        match q.kind {
            Kind::Central {
                kind,
                centre,
                a,
                b,
                c,
                e,
                axis,
                ..
            } => {
                let over = |name: &str, by: f64, d: f64| {
                    format!("\\frac{{{}}}{{{}}}", squared(name, by), fmt(d.abs()))
                };
                let (first, second) = (over(&p, u0, k / q.l1), over(&r, v0, k / q.l2));
                out.push(format!(
                    "${} = 1$",
                    if kind == Central::Ellipse {
                        format!("{first} + {second}")
                    } else if k / q.l1 > 0. {
                        format!("{first} - {second}")
                    } else {
                        format!("{second} - {first}")
                    }
                ));
                out.push(format!(
                    "centre {}, $a = {}$, $b = {}$, $c = {}$, $e = {}$",
                    point_named(&names.centre, centre),
                    fmt(a),
                    fmt(b),
                    fmt(c),
                    fmt(e)
                ));
                if kind == Central::Hyperbola {
                    out.push(format!(
                        "asymptotes {}",
                        lines_tex(&[centre], &asymptotes(axis, a, b))
                    ));
                }
            }
            Kind::Point { centre } => out.push(format!("only ${}$ satisfies it", point(centre))),
            Kind::Lines { centre, dirs } => out.push(format!(
                "the lines {}, crossing at ${}$",
                lines_tex(&[centre], &dirs),
                point(centre)
            )),
            _ => {}
        }
        return out;
    }
    // the square is in s (x or u, y or v) and the other, l, is not squared
    let (sq, gs, gl, s, l) = if q.l2.abs() < q.l1.abs() {
        (q.l1, q.g1, q.g2, p, r)
    } else {
        (q.l2, q.g2, q.g1, r, p)
    };
    let s0 = -gs / (2. * sq);
    let rest = gs * gs / (4. * sq) - q.f;
    match q.kind {
        Kind::Parabola {
            vertex,
            a,
            axis,
            focus,
            foot,
        } => {
            let coefficient = fmt(-gl / sq);
            let coefficient = match coefficient.as_str() {
                "1" => "",
                "-1" => "-",
                other => other,
            };
            out.push(format!(
                "${} = {coefficient}{}$",
                squared(&s, s0),
                shifted(&l, rest / gl)
            ));
            out.push(format!(
                "vertex {}, $4a = {}$, $a = {}$, focus {}",
                point_named(&names.vertex, vertex),
                fmt(4. * a),
                fmt(a),
                point_named(&names.focus, focus)
            ));
            out.push(format!(
                "directrix ${}$, $e = 1$",
                line_tex(foot, perp(axis))
            ));
        }
        Kind::Line { through, dir, .. } => {
            out.push(format!("${} = {}$", squared(&s, s0), fmt(0.)));
            out.push(format!("the line ${}$", line_tex(through, dir)));
        }
        Kind::Parallel { through, dir } => {
            out.push(format!("${} = {}$", squared(&s, s0), fmt(rest / sq)));
            out.push(format!("the lines {}", lines_tex(&through, &[dir])));
        }
        _ => out.push(format!("${} = {}$", squared(&s, s0), fmt(rest / sq))),
    }
    out
}
