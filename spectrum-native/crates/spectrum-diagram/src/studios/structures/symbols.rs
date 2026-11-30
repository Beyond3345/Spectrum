//! The structures' symbols, once (2.8's `symbols.ts`): each a list of lines and circles in
//! centimetres, with the point it attaches by at the origin and the structure above it. The code
//! writes each as a pic in the picture's options (`spx/struct/<name>`), and the canvas draws the
//! same shapes, so the canvas matches the PDF without a TeX round trip.

use crate::studios::kit::num;
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fill {
    Paper,
    #[allow(
        dead_code,
        reason = "2.8's symbols may be filled with ink; none of its own is"
    )]
    Ink,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SymbolShape {
    Line {
        points: Vec<(f64, f64)>,
        closed: bool,
        fill: Option<Fill>,
        heavy: bool,
        /// Filled without its outline (paper over the member, as a gap).
        bare: bool,
    },
    Circle {
        c: (f64, f64),
        r: f64,
        fill: Option<Fill>,
    },
}

fn line(points: &[(f64, f64)]) -> SymbolShape {
    SymbolShape::Line {
        points: points.to_vec(),
        closed: false,
        fill: None,
        heavy: false,
        bare: false,
    }
}

fn heavy(points: &[(f64, f64)]) -> SymbolShape {
    SymbolShape::Line {
        points: points.to_vec(),
        closed: false,
        fill: None,
        heavy: true,
        bare: false,
    }
}

fn closed(points: &[(f64, f64)], fill: Option<Fill>) -> SymbolShape {
    SymbolShape::Line {
        points: points.to_vec(),
        closed: true,
        fill,
        heavy: false,
        bare: false,
    }
}

fn circle(c: (f64, f64), r: f64) -> SymbolShape {
    SymbolShape::Circle {
        c,
        r,
        fill: Some(Fill::Paper),
    }
}

/// A hatched surface from x0 to x1 at height y, hatched below.
fn ground(x0: f64, x1: f64, y: f64) -> Vec<SymbolShape> {
    let mut out = vec![heavy(&[(x0, y), (x1, y)])];
    // summed as 2.8 summed it, so the ticks land on the same thousandths
    let mut x = x0 + 0.15;
    while x <= x1 + 1e-9 {
        out.push(line(&[(x, y), (x - 0.13, y - 0.13)]));
        x += 0.15;
    }
    out
}

fn zigzag(from: f64, to: f64) -> Vec<(f64, f64)> {
    let mut points = vec![(0., from), (0., from - 0.08)];
    let steps = 6;
    let pitch = (from - to - 0.16) / f64::from(steps);
    for i in 0..steps {
        let x = if i % 2 == 1 { -0.1 } else { 0.1 };
        points.push((x, from - 0.08 - pitch * (f64::from(i) + 0.5)));
    }
    points.extend([(0., to + 0.08), (0., to)]);
    points
}

fn spiral() -> Vec<(f64, f64)> {
    (0..=36)
        .map(|i| {
            let t = f64::from(i) / 36. * 3. * PI;
            let r = 0.06 + 0.16 * f64::from(i) / 36.;
            (r * (t + PI / 2.).cos(), r * (t + PI / 2.).sin())
        })
        .collect()
}

fn with(mut shapes: Vec<SymbolShape>, more: Vec<SymbolShape>) -> Vec<SymbolShape> {
    shapes.extend(more);
    shapes
}

static SYMBOLS: LazyLock<BTreeMap<&'static str, Vec<SymbolShape>>> = LazyLock::new(|| {
    let paper = Some(Fill::Paper);
    let joint = || vec![circle((0., 0.), 0.06)];
    BTreeMap::from([
        (
            "pin",
            with(
                with(
                    vec![closed(&[(0., 0.), (-0.25, -0.4), (0.25, -0.4)], paper)],
                    ground(-0.4, 0.4, -0.4),
                ),
                joint(),
            ),
        ),
        (
            "roller",
            with(
                with(
                    vec![
                        closed(&[(0., 0.), (-0.25, -0.34), (0.25, -0.34)], paper),
                        circle((-0.13, -0.41), 0.07),
                        circle((0.13, -0.41), 0.07),
                    ],
                    ground(-0.4, 0.4, -0.48),
                ),
                joint(),
            ),
        ),
        ("fixed", ground(-0.4, 0.4, 0.)),
        (
            "guided",
            with(
                vec![
                    heavy(&[(-0.3, 0.), (0.3, 0.)]),
                    circle((-0.15, -0.08), 0.07),
                    circle((0.15, -0.08), 0.07),
                ],
                ground(-0.4, 0.4, -0.15),
            ),
        ),
        (
            "spring",
            with(
                with(vec![line(&zigzag(0., -0.6))], ground(-0.3, 0.3, -0.6)),
                joint(),
            ),
        ),
        (
            "rotspring",
            with(
                with(
                    vec![
                        line(&spiral()),
                        line(&[(0.22, 0.), (0.22, -0.45)]),
                        closed(&[(0., 0.), (-0.2, -0.45), (0.2, -0.45)], None),
                    ],
                    ground(-0.4, 0.4, -0.45),
                ),
                joint(),
            ),
        ),
        ("hinge", vec![circle((0., 0.), 0.07)]),
        // an internal shear release: the member broken by two strokes square to it, which slide
        // past each other
        (
            "shear",
            vec![
                SymbolShape::Line {
                    points: vec![(-0.06, -0.04), (0.06, -0.04), (0.06, 0.04), (-0.06, 0.04)],
                    closed: true,
                    fill: paper,
                    heavy: false,
                    bare: true,
                },
                heavy(&[(-0.06, -0.17), (-0.06, 0.17)]),
                heavy(&[(0.06, -0.17), (0.06, 0.17)]),
            ],
        ),
    ])
});

/// A symbol's shapes; none for a name that isn't one.
pub(crate) fn symbol(name: &str) -> &'static [SymbolShape] {
    SYMBOLS.get(name).map_or(&[], Vec::as_slice)
}

/// How far below its node a support reaches, for spacing what's drawn under it.
pub(crate) const SUPPORT_DEPTH: f64 = 0.65;

// ─── TikZ ───

fn pt((x, y): (f64, f64)) -> String {
    format!("({},{})", num(x), num(y))
}

fn shape_tikz(shape: &SymbolShape) -> String {
    match shape {
        SymbolShape::Circle { c, r, fill } => {
            let options = match fill {
                Some(Fill::Ink) => "[fill]",
                Some(Fill::Paper) => "[fill=white]",
                None => "",
            };
            format!("\\draw{options} {} circle ({});", pt(*c), num(*r))
        }
        SymbolShape::Line {
            points,
            closed,
            fill,
            heavy,
            bare,
        } => {
            let path = points
                .iter()
                .map(|p| pt(*p))
                .collect::<Vec<_>>()
                .join(" -- ");
            if *bare {
                return format!("\\fill[white] {path} -- cycle;");
            }
            let mut options = Vec::new();
            if *heavy {
                options.push("line width=0.8pt");
            }
            match fill {
                Some(Fill::Paper) => options.push("fill=white"),
                Some(Fill::Ink) => options.push("fill"),
                None => {}
            }
            let options = if options.is_empty() {
                String::new()
            } else {
                format!("[{}]", options.join(", "))
            };
            format!(
                "\\draw{options} {path}{};",
                if *closed { " -- cycle" } else { "" }
            )
        }
    }
}

/// The pic key for a symbol.
pub(crate) fn pic_name(name: &str) -> String {
    format!("spx/struct/{name}")
}

/// A symbol's definition for the picture's options: `spx/struct/pin/.pic={…}`.
pub(crate) fn pic_definition(name: &str) -> String {
    let shapes: Vec<String> = symbol(name).iter().map(shape_tikz).collect();
    format!("{}/.pic={{{}}}", pic_name(name), shapes.join(" "))
}
