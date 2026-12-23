//! An accelerating tank (2.8's `form/tank.ts`): an open rectangular tank of liquid moving with a
//! steady acceleration a at an angle above the horizontal (along a ramp, say). The free surface
//! tilts at `tan θ = a_x/(g + a_z)`, keeping the liquid's volume: both ends wet, or the front dry
//! with a triangle of liquid, or spilling over the rear wall, whichever happens.

use super::presets::{Drawn, FormField, Preset, Values, own};
use super::writer::{
    G, Sc, Si, fluid_fields, fluid_of, fmt, fmt_to, look_field, picture_of, pressure, results,
    results_field,
};
use crate::studios::kit::labels::ShapeItem;
use crate::studios::kit::{P, at};
use serde_json::{Map, Value, json};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TankInput {
    pub length: f64,
    pub height: f64,
    pub depth: f64,
    pub a: f64,
    pub angle: f64,
    pub rho: f64,
    pub g: f64,
}

/// The tank's numbers: the surface z = z0 − t·x (x from the rear wall, t = tan θ signed), the
/// depths at the rear and the front, whether it spills, the bottom pressures and the largest a
/// along this direction that spills nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tank {
    pub az: f64,
    pub t: f64,
    pub theta: f64,
    pub rear: f64,
    pub front: f64,
    pub wet: f64,
    pub spills: bool,
    pub p_rear: f64,
    pub p_front: f64,
    pub a_max: f64,
}

/// None when `g + a_z ≤ 0`, as the liquid then leaves the floor.
pub(crate) fn tank(input: &TankInput) -> Option<Tank> {
    let (l, h, d0, g) = (input.length, input.height, input.depth, input.g);
    let r = input.angle * PI / 180.;
    let (ax, az) = (input.a * r.cos(), input.a * r.sin());
    if g + az <= 0. {
        return None;
    }
    let t = ax / (g + az);
    let m = t.abs();
    // the depth at the high end and how far along from it the liquid reaches, keeping its volume
    let mut high = d0 + m * l / 2.;
    let mut wet = l;
    if m * l > 2. * d0 {
        wet = (2. * l * d0 / m).sqrt();
        high = m * wet;
    }
    let spills = high > h + 1e-12;
    if spills {
        high = h;
        wet = l.min(h / m);
    }
    let low = (high - m * l).max(0.);
    let (rear, front) = if t >= 0. { (high, low) } else { (low, high) };
    // the largest a this way that spills nothing: the high end at the rim, the front wet or dry
    let t_max = if d0 >= h / 2. {
        2. * (h - d0) / l
    } else {
        h * h / (2. * l * d0)
    };
    // |a_x|/(g + a_z) = tMax for a of magnitude A in a's own sense along the angle
    let sense = if input.a < 0. { -1. } else { 1. };
    let den = r.cos() - sense * t_max * r.sin();
    Some(Tank {
        az,
        t,
        theta: m.atan() * 180. / PI,
        rear,
        front,
        wet,
        spills,
        p_rear: input.rho * (g + az) * rear,
        p_front: input.rho * (g + az) * front,
        a_max: if den > 1e-12 {
            g * t_max / den
        } else {
            f64::INFINITY
        },
    })
}

/// A polygon cut to the half-plane where f ≥ 0 (Sutherland–Hodgman, one edge).
fn clip(poly: &[P], f: &dyn Fn(P) -> f64) -> Vec<P> {
    let mut out = Vec::new();
    for (i, p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let (fp, fq) = (f(*p), f(q));
        if fp >= 0. {
            out.push(*p);
        }
        if (fp >= 0.) != (fq >= 0.) {
            out.push(P::new(
                p.x + (q.x - p.x) * fp / (fp - fq),
                p.y + (q.y - p.y) * fp / (fp - fq),
            ));
        }
    }
    out
}

#[allow(
    clippy::too_many_lines,
    reason = "one picture, written top to bottom as 2.8 wrote it"
)]
pub(crate) fn tank_drawing(values: &Values, style: &Map<String, Value>) -> Drawn {
    let si = Si::new(style);
    let f = fluid_of(values, "fluid");
    let look = values.text("look");
    let input = TankInput {
        length: values.num("length"),
        height: values.num("height"),
        depth: values.num("depth").min(values.num("height")),
        a: values.num("a"),
        angle: values.num("angle"),
        rho: f.rho,
        g: values.num("g"),
    };
    let r = tank(&input);
    let k = 5. / input.length.max(input.height);
    let (l, h) = (input.length * k, input.height * k);
    let d0 = input.depth * k;
    let mut sc = Sc::new(&look);
    let metres = |m: f64| si.qty(&fmt_to(m, 3), "m");

    // the liquid: under the surface line, inside the tank; the surface's ends where it's in the tank
    let z0 = r.map_or(d0, |r| {
        (if r.t >= 0. {
            r.rear
        } else {
            r.front + r.t * input.length
        }) * k
    });
    let tilt = r.map_or(0., |r| r.t);
    let surf = |x: f64| z0 - tilt * x;
    let water = clip(
        &[P::new(0., 0.), P::new(l, 0.), P::new(l, h), P::new(0., h)],
        &|p| surf(p.x) - p.y,
    );
    sc.add("% The liquid");
    if water.len() > 2 {
        sc.fill(&water, &f);
    }
    let on_line: Vec<P> = water
        .iter()
        .copied()
        .filter(|p| (surf(p.x) - p.y).abs() < 1e-9)
        .collect();
    let ends = on_line.first().map(|first| {
        let s0 = on_line
            .iter()
            .fold(*first, |a, b| if b.x < a.x { *b } else { a });
        let s1 = on_line
            .iter()
            .fold(*first, |a, b| if b.x > a.x { *b } else { a });
        (s0, s1)
    });
    sc.add("% The original level, and the free surface");
    sc.add(format!(
        "\\draw[dashed, line width=0.4pt] {} -- {};",
        at(P::new(0., d0)),
        at(P::new(l, d0))
    ));
    sc.seg(&[P::new(0., d0), P::new(l, d0)], false);
    if let Some((s0, s1)) = ends.filter(|(s0, s1)| s1.x - s0.x > 1e-9) {
        sc.add(format!(
            "\\draw[line width=0.7pt] {} -- {};",
            at(s0),
            at(s1)
        ));
        sc.seg(&[s0, s1], false);
        let mid = P::new((s0.x + s1.x) / 2., (s0.y + s1.y) / 2.);
        let x = mid.x + 0.25 * if tilt > 0. { 1. } else { -1. };
        sc.surface(P::new(x, surf(x)));
    }
    sc.add("% The tank");
    sc.add(format!(
        "\\draw[very thick] {} -- (0,0) -- {} -- {};",
        at(P::new(0., h)),
        at(P::new(l, 0.)),
        at(P::new(l, h))
    ));
    sc.seg(
        &[P::new(0., h), P::new(0., 0.), P::new(l, 0.), P::new(l, h)],
        false,
    );

    // θ between the original level and the surface, where they cross
    if let Some(r) = r.filter(|r| r.theta > 0.05) {
        let xc = (z0 - d0) / r.t;
        if xc > 0.3 && xc < l - 0.3 {
            let (up, to) = if r.t > 0. {
                (180., 180. - r.theta)
            } else {
                (0., r.theta)
            };
            let c = P::new(xc, d0);
            sc.add(format!(
                "\\draw[line width=0.4pt] {} arc[start angle={up}, end angle={}, radius=0.7];",
                at(P::new(c.x + 0.7 * (up * PI / 180.).cos(), c.y)),
                fmt_to(to, 6)
            ));
            sc.items.push(ShapeItem::Arc {
                c,
                r: 0.7,
                from: up,
                to,
            });
            let mid = (up + to) / 2. * PI / 180.;
            sc.label(
                P::new(c.x + 0.7 * mid.cos(), c.y + 0.7 * mid.sin()),
                &format!("$\\theta = {}^\\circ$", fmt_to(r.theta, 4)),
                P::new(mid.cos(), mid.sin()),
                false,
                None,
            );
        }
    }
    // the acceleration, above the tank
    if input.a != 0. {
        let dir = (input.angle + if input.a < 0. { 180. } else { 0. }) * PI / 180.;
        let from = P::new(l / 2. - 0.6 * dir.cos(), h + 0.7 - 0.6 * dir.sin());
        let to = P::new(l / 2. + 0.6 * dir.cos(), h + 0.7 + 0.6 * dir.sin());
        sc.add("% The acceleration");
        sc.add(format!(
            "\\draw[-{{Stealth[length=2.4mm]}}, line width=1pt] {} -- {};",
            at(from),
            at(to)
        ));
        sc.seg(&[from, to], false);
        let slope = if input.angle == 0. {
            String::new()
        } else {
            format!(" at ${}^\\circ$", fmt_to(input.angle.abs(), 3))
        };
        sc.label(
            to,
            &format!(
                "{}{slope}",
                si.equals("a", &fmt_to(input.a.abs(), 4), "m/s$^2$")
            ),
            P::new(dir.cos(), dir.sin()),
            false,
            None,
        );
    }
    // depths at the walls, the tank's size, and the bottom pressures
    sc.add("% Dimensions");
    if let Some(r) = r {
        sc.dimension(
            P::new(0., 0.),
            P::new(0., r.rear * k),
            P::new(-0.35, 0.),
            &metres(r.rear),
        );
        sc.dimension(
            P::new(l, 0.),
            P::new(l, r.front * k),
            P::new(0.35, 0.),
            &metres(r.front),
        );
    }
    sc.dimension(
        P::new(0., 0.),
        P::new(0., h),
        P::new(-1.6, 0.),
        &metres(input.height),
    );
    sc.dimension(
        P::new(0., 0.),
        P::new(l, 0.),
        P::new(0., -0.75),
        &metres(input.length),
    );
    if let Some(r) = r {
        let write = |pa: f64| {
            let (value, unit) = pressure(pa);
            si.qty(&value, unit)
        };
        sc.label(
            P::new(0.05, 0.05),
            &write(r.p_rear),
            P::new(1., 1.),
            false,
            None,
        );
        sc.label(
            P::new(l - 0.05, 0.05),
            &write(r.p_front),
            P::new(-1., 1.),
            false,
            None,
        );
    }
    sc.label(P::new(0., h + 0.1), &f.label, P::new(1., 1.), false, None);

    let parts = match r {
        None => vec!["$g + a_z \\le 0$: the liquid leaves the floor".to_owned()],
        Some(r) => {
            let mut parts = vec![
                format!(
                    "$\\tan\\theta = a_x/(g + a_z)$, $\\theta = {}^\\circ$",
                    fmt_to(r.theta, 4)
                ),
                format!(
                    "rear {} deep, front {}{}",
                    metres(r.rear),
                    metres(r.front),
                    // the liquid piles up at the wall the tank pulls away from
                    match (r.spills, r.t < 0.) {
                        (true, false) => "; it spills over the rear wall",
                        (true, true) => "; it spills over the front wall",
                        _ if r.front <= 0. => "; the front of the floor is dry",
                        _ if r.rear <= 0. => "; the rear of the floor is dry",
                        _ => "",
                    }
                ),
            ];
            if r.a_max.is_finite() {
                parts.push(format!(
                    "spills from {}",
                    si.equals("a", &fmt_to(r.a_max, 3), "m/s$^2$")
                ));
            }
            parts
        }
    };
    if values.on("results") {
        results(&mut sc, l / 2., &parts);
    }
    let comments = [
        format!(
            "Accelerating tank: {} m long, {} m high, {} m deep at rest; a = {} m/s2 at {} degrees",
            fmt(input.length),
            fmt(input.height),
            fmt(input.depth),
            fmt(input.a),
            fmt(input.angle)
        ),
        match r {
            Some(r) => format!(
                "theta = {} degrees; depths rear {} m, front {} m; bottom pressures {} Pa and {} Pa{}{}",
                fmt(r.theta),
                fmt(r.rear),
                fmt(r.front),
                fmt(r.p_rear),
                fmt(r.p_front),
                if r.spills { "; spills" } else { "" },
                if r.a_max.is_finite() {
                    format!("; largest a without spilling {} m/s2", fmt(r.a_max))
                } else {
                    String::new()
                }
            ),
            None => "g + a_z <= 0: no free surface".into(),
        },
    ];
    picture_of(&sc, &comments, si.used())
}

pub(crate) fn preset() -> Preset {
    let mut fields = vec![
        FormField::number("length", "Length", "m", 0.01, 1000.),
        FormField::number("height", "Height", "m", 0.01, 1000.),
        FormField::number("depth", "Depth at rest", "m", 0., 1000.),
    ];
    fields.extend(fluid_fields("fluid", "Liquid", None, false));
    fields.extend([
        FormField::number("a", "Acceleration a", "m/s²", -1000., 1000.),
        FormField::number("angle", "Its angle above the horizontal", "°", -90., 90.),
        FormField::number("g", "g", "m/s²", 0.1, 100.),
        look_field(),
        results_field(),
    ]);
    Preset {
        id: "tank",
        label: "Accelerating tank",
        fields,
        // Lecture 5, Example 7 (Final 2025): a 5 m tank 2 m high, 1 m of water, accelerating at
        // 3 m/s² up a 40° ramp
        values: own(json!({
            "length": 5, "height": 2, "depth": 1, "fluid": "water", "fluidRD": 0, "a": 3,
            "angle": 40, "g": G, "look": "colour", "results": true
        })),
        conventions: &["siUnits"],
        version5: true,
        draw: tank_drawing,
    }
}
