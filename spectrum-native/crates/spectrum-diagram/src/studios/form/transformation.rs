//! A linear transformation of the plane (2.8's `form/transformation.ts`): a 2×2 matrix A, with
//! the unit square (or a grid) before and after, the images of e1 and e2 (A's columns), the
//! determinant, and the real eigenvectors as lines through the origin. Drawn as MATH2150's notes
//! draw theirs: the original a blue dashed outline, its image red and thick over a light red
//! fill, the eigenlines grey with v in black and Av coloured along them.

use super::plane::{PlaneOptions, clip_line, plain, plane, view_of};
use super::presets::{Drawn, FormField, Preset, Values, own};
use super::writer::{
    Sc, fmt, js_trim, min_of, name_field, name_of, picture_of, results, results_field, sign,
};
use crate::studios::kit::{P, at, escape_tex};
use serde_json::{Map, Value, json};

/// [[a, b], [c, d]]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Matrix {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
}

/// A direction as the course writes an eigenvector: its smaller part ±1 and its first part
/// positive, (1, −2).
fn tidy(v: P) -> P {
    let big = v.x.abs().max(v.y.abs());
    let x = if v.x.abs() < 1e-9 * big { 0. } else { v.x };
    let y = if v.y.abs() < 1e-9 * big { 0. } else { v.y };
    let smaller = min_of([x, y].into_iter().filter(|part| *part != 0.).map(f64::abs));
    let by = smaller * sign(if x == 0. { y } else { x });
    P::new(x / by, y / by)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Eigen {
    Real {
        values: [f64; 2],
        vectors: [P; 2],
    },
    /// One eigenvalue twice: a single line of eigenvectors, or (no vector) every vector, as for 2I.
    Repeated {
        value: f64,
        vector: Option<P>,
    },
    Complex {
        re: f64,
        im: f64,
    },
}

/// The matrix's numbers: where e1 and e2 go, the determinant, and its eigenvalues with their real
/// eigenvectors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LinearMap {
    pub det: f64,
    pub trace: f64,
    pub singular: bool,
    pub e1: P,
    pub e2: P,
    pub eigen: Eigen,
}

pub(crate) fn linear_map(m: Matrix) -> LinearMap {
    let Matrix { a, b, c, d } = m;
    let scale = a.abs().max(b.abs()).max(c.abs()).max(d.abs());
    let det = a * d - b * c;
    let trace = a + d;
    // λ² − (tr A)λ + det A = 0, whose discriminant is (a − d)² + 4bc
    let disc = (a - d) * (a - d) + 4. * b * c;
    // along the null space of A − λI: at right angles to its longer row
    let vector_for = |l: f64| {
        let row = if (a - l).hypot(b) >= c.hypot(d - l) {
            P::new(a - l, b)
        } else {
            P::new(c, d - l)
        };
        tidy(P::new(row.y, -row.x))
    };
    let eigen = if disc < -1e-12 * scale * scale {
        Eigen::Complex {
            re: trace / 2.,
            im: (-disc).sqrt() / 2.,
        }
    } else if disc <= 1e-12 * scale * scale {
        let l = trace / 2.;
        let every = (a - l).abs().max(b.abs()).max(c.abs()).max((d - l).abs()) <= 1e-9 * scale;
        Eigen::Repeated {
            value: l,
            vector: (!every).then(|| vector_for(l)),
        }
    } else {
        let values = [(trace + disc.sqrt()) / 2., (trace - disc.sqrt()) / 2.];
        Eigen::Real {
            values,
            vectors: [vector_for(values[0]), vector_for(values[1])],
        }
    };
    LinearMap {
        det,
        trace,
        singular: det.abs() <= 1e-12 * scale * scale,
        e1: P::new(a, c),
        e2: P::new(b, d),
        eigen,
    }
}

fn point(p: P) -> String {
    format!("({}, {})", fmt(p.x), fmt(p.y))
}

/// What the basis vectors and the eigenvectors are called, before their subscripts.
pub(crate) const BASIS: &str = "\\mathbf{e}";
pub(crate) const EIGENVECTOR: &str = "\\mathbf{v}";

/// The working, a line each: the columns, the determinant and what it says, the eigenvalues and
/// eigenvectors, the vectors called e and v (their subscripts after) unless they're named
/// otherwise.
pub(crate) fn linear_working(m: Matrix, name: &str, basis: &str, vector: &str) -> Vec<String> {
    let r = linear_map(m);
    let area = fmt(r.det.abs());
    let det = if r.singular {
        let any = m.a.abs().max(m.b.abs()).max(m.c.abs()).max(m.d.abs()) != 0.;
        format!(
            "singular, the plane is squashed onto {}",
            if any { "a line" } else { "the origin" }
        )
    } else {
        format!(
            "areas are {}{}",
            if area == "1" {
                "kept".to_owned()
            } else {
                format!("multiplied by {area}")
            },
            if r.det < 0. {
                " and the plane is turned over"
            } else {
                ""
            }
        )
    };
    let eigen = match r.eigen {
        Eigen::Complex { re, im } => format!(
            "no real eigenvectors: $\\lambda = {} \\pm {}i$",
            if fmt(re) == "0" {
                String::new()
            } else {
                fmt(re)
            },
            if fmt(im) == "1" {
                String::new()
            } else {
                fmt(im)
            }
        ),
        Eigen::Repeated {
            value,
            vector: Some(v),
        } => format!(
            "$\\lambda = {}$ twice, with one line of eigenvectors along ${vector} = {}$",
            fmt(value),
            point(v)
        ),
        Eigen::Repeated {
            value,
            vector: None,
        } => format!(
            "$\\lambda = {}$ twice: every vector is an eigenvector",
            fmt(value)
        ),
        Eigen::Real { values, vectors } => values
            .iter()
            .zip(vectors)
            .enumerate()
            .map(|(i, (l, v))| {
                format!(
                    "$\\lambda_{} = {}$ with ${vector}_{} = {}$",
                    i + 1,
                    fmt(*l),
                    i + 1,
                    point(v)
                )
            })
            .collect::<Vec<_>>()
            .join(", "),
    };
    vec![
        format!(
            "${name}{basis}_1 = {}$, ${name}{basis}_2 = {}$",
            point(r.e1),
            point(r.e2)
        ),
        format!(
            "$\\det {name} = {}$: {det}",
            fmt(if r.singular { 0. } else { r.det })
        ),
        eigen,
    ]
}

/// How far each way the grid runs.
const GRID: i32 = 2;

fn or_else(name: &str, fallback: &str) -> String {
    if name.is_empty() {
        fallback.to_owned()
    } else {
        name.to_owned()
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one picture, written top to bottom as 2.8 wrote it"
)]
pub(crate) fn transformation_drawing(values: &Values, _style: &Map<String, Value>) -> Drawn {
    let m = Matrix {
        a: values.num("a11"),
        b: values.num("a12"),
        c: values.num("a21"),
        d: values.num("a22"),
    };
    let r = linear_map(m);
    let name = or_else(&escape_tex(js_trim(&values.text("name")), "%"), "A");
    // the vectors' names, the user's; an empty one leaves those arrows unnamed, and the working
    // with e and v
    let (basis, vector) = (name_of(values, "basisName"), name_of(values, "eigenName"));
    let show = |key: &str| values.on(key);
    let image = |p: P| P::new(m.a * p.x + m.b * p.y, m.c * p.x + m.d * p.y);
    let origin = P::new(0., 0.);
    let square = [origin, P::new(1., 0.), P::new(1., 1.), P::new(0., 1.)];
    let grid_lines: Vec<[P; 2]> = if values.is("show", "grid") {
        (-GRID..=GRID)
            .flat_map(|i| {
                let (i, reach) = (f64::from(i), f64::from(GRID));
                [
                    [P::new(i, -reach), P::new(i, reach)],
                    [P::new(-reach, i), P::new(reach, i)],
                ]
            })
            .collect()
    } else {
        Vec::new()
    };
    // each real eigenvector one unit long, with its eigenvalue and what its names end in
    let along = |v: P, t: f64| P::new(v.x * t / v.x.hypot(v.y), v.y * t / v.x.hypot(v.y));
    let eigen: Vec<(P, f64, String)> = match r.eigen {
        _ if !show("eigen") => Vec::new(),
        Eigen::Real { values, vectors } => (0..2)
            .map(|i| (along(vectors[i], 1.), values[i], format!("_{}", i + 1)))
            .collect(),
        Eigen::Repeated {
            value,
            vector: Some(v),
        } => vec![(along(v, 1.), value, String::new())],
        _ => Vec::new(),
    };

    let mut sc = Sc::new("colour");
    let mut seen: Vec<P> = square.to_vec();
    seen.extend(square.iter().map(|p| image(*p)));
    seen.extend(grid_lines.iter().flatten());
    seen.extend(grid_lines.iter().flatten().map(|p| image(*p)));
    for (v, value, _) in &eigen {
        seen.extend([*v, along(*v, *value)]);
    }
    let view = view_of(&seen, 1.);
    let pl = plane(
        &mut sc,
        view,
        &PlaneOptions {
            ticks: show("ticks"),
            size: 6.5,
            most: 2.5,
            ..PlaneOptions::default()
        },
    );
    let to = |p: P| pl.to(p);
    let path = |pts: &[P]| {
        pts.iter()
            .map(|p| at(to(*p)))
            .collect::<Vec<_>>()
            .join(" -- ")
    };
    let moved = |pts: &[P]| pts.iter().map(|p| image(*p)).collect::<Vec<P>>();

    if !grid_lines.is_empty() {
        sc.add("% The grid, before and after");
        sc.add(format!(
            "\\draw[gray!40, very thin] {};",
            grid_lines
                .iter()
                .map(|l| path(l))
                .collect::<Vec<_>>()
                .join(" ")
        ));
        sc.add(format!(
            "\\draw[red!45, thin] {};",
            grid_lines
                .iter()
                .map(|l| path(&moved(l)))
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    if !eigen.is_empty() {
        sc.add("% The lines the eigenvectors lie along");
        for (v, ..) in &eigen {
            let Some((from, end)) = clip_line(origin, *v, view) else {
                continue;
            };
            sc.add(format!("\\draw[gray!55] {};", path(&[from, end])));
            sc.seg(&[to(from), to(end)], false);
        }
    }
    sc.add("% The unit square (dashed) and its image");
    sc.add(format!(
        "\\fill[red!10] {} -- cycle;",
        path(&moved(&square))
    ));
    sc.add(format!("\\draw[blue, dashed] {} -- cycle;", path(&square)));
    sc.add(format!(
        "\\draw[red, thick] {} -- cycle;",
        path(&moved(&square))
    ));
    sc.seg(&square.map(to), true);
    sc.seg(
        &moved(&square).into_iter().map(to).collect::<Vec<_>>(),
        true,
    );

    // an arrow from the origin, named at its tip on the side away from the origin
    let arrow = |sc: &mut Sc, end: P, style: &str, tex: &str, colour: Option<&str>| {
        if end.x.hypot(end.y) < 1e-9 {
            return;
        }
        let (from, tip) = (to(origin), to(end));
        sc.add(format!("\\draw[->, {style}] {} -- {};", at(from), at(tip)));
        sc.seg(&[from, tip], false);
        if !tex.is_empty() {
            sc.label(
                tip,
                tex,
                P::new(tip.x - from.x, tip.y - from.y),
                false,
                colour,
            );
        }
    };
    // a vector and where it goes: both arrows, or one named for both when it stays where it is
    let pair = |sc: &mut Sc, p: P, tex: &str, colour: &str, own: &str, own_colour: Option<&str>| {
        let moved = image(p);
        let stays = (moved.x - p.x).hypot(moved.y - p.y) < 1e-9;
        let both = if tex.is_empty() {
            String::new()
        } else if stays {
            format!("${name}{tex} = {tex}$")
        } else {
            format!("${name}{tex}$")
        };
        arrow(
            sc,
            moved,
            &format!("{colour}, very thick"),
            &both,
            Some(colour),
        );
        if !stays {
            let alone = if tex.is_empty() {
                String::new()
            } else {
                format!("${tex}$")
            };
            arrow(sc, p, own, &alone, own_colour);
        }
    };
    let sub = |name: &str, sub: &str| {
        if name.is_empty() {
            String::new()
        } else {
            format!("{name}{sub}")
        }
    };
    if show("basis") {
        sc.add("% e1 and e2, and where they go");
        pair(
            &mut sc,
            P::new(1., 0.),
            &sub(&basis, "_1"),
            "red",
            "blue, thick",
            Some("blue"),
        );
        pair(
            &mut sc,
            P::new(0., 1.),
            &sub(&basis, "_2"),
            "red",
            "blue, thick",
            Some("blue"),
        );
    }
    if !eigen.is_empty() {
        sc.add("% Eigenvectors v, and Av along the same lines");
        // red and blue as the notes have them; teal and orange beside the red and blue of e1, e2
        // and their images
        let colours = if show("basis") {
            ["teal", "orange!80!black"]
        } else {
            ["red", "blue"]
        };
        for (i, (v, _, ending)) in eigen.iter().enumerate() {
            pair(
                &mut sc,
                *v,
                &sub(&vector, ending),
                colours[i],
                "thick",
                None,
            );
        }
    }

    let working = linear_working(
        m,
        &name,
        &or_else(&basis, BASIS),
        &or_else(&vector, EIGENVECTOR),
    );
    let width = to(P::new(view.x1, 0.)).x;
    if show("results") {
        results(&mut sc, width / 2., &working);
    }
    let mut comments = vec![format!(
        "Linear transformation: {name} = [{} {}; {} {}]",
        fmt(m.a),
        fmt(m.b),
        fmt(m.c),
        fmt(m.d)
    )];
    comments.extend(working.iter().map(|line| plain(line)));
    picture_of(&sc, &comments, false)
}

pub(crate) fn preset() -> Preset {
    let entry = |key: &str, label: &str| FormField::number(key, label, "", -1000., 1000.);
    Preset {
        id: "transformation",
        label: "Linear transformation",
        fields: vec![
            entry("a11", "a₁₁"),
            entry("a12", "a₁₂"),
            entry("a21", "a₂₁"),
            entry("a22", "a₂₂"),
            FormField::text("name", "Its name"),
            FormField::choice(
                "show",
                "Before and after",
                &[
                    ("square", "The unit square"),
                    ("grid", "The unit square on a grid"),
                ],
            ),
            FormField::switch("basis", "Images of e₁ and e₂"),
            FormField::switch("eigen", "Eigenvectors"),
            FormField::switch("ticks", "Numbers on the axes"),
            FormField {
                label: "Write the working under the figure".into(),
                ..results_field()
            },
            name_field("basisName", "Basis vectors"),
            name_field("eigenName", "Eigenvectors"),
        ],
        // the notes' shear then stretch (Section 4, composition): BA = [1 1; 0 2], the unit square
        // to (1,0), (2,2), (1,2)
        values: own(json!({
            "a11": 1, "a12": 1, "a21": 0, "a22": 2, "name": "A", "show": "square", "basis": true,
            "eigen": true, "ticks": true, "results": true, "basisName": BASIS,
            "eigenName": EIGENVECTOR
        })),
        conventions: &[],
        version5: true,
        draw: transformation_drawing,
    }
}
