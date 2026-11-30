//! Hydrostatic force on a plane gate (2.8's `form/gate.ts`): a rectangular or circular gate at any
//! angle, its top edge at a depth (or above the free surface), a fluid on one side and optionally
//! another on the other, hinged at one edge and held by a stop at the other. It works out the
//! resultant force `F_R`, its centre of pressure and the forces on the stop and the hinge, and
//! draws them as the course's slides and exam papers do.

use super::presets::{Drawn, FormField, Preset, Values, own};
use super::writer::{
    G, Sc, Si, fluid_fields, fluid_of, fmt, fmt_to, look_field, name_field, name_of, named,
    picture_of, pressure, results, results_field, unique,
};
use crate::studios::kit::labels::ShapeItem;
use crate::studios::kit::{P, at as pt};
use serde_json::{Map, Value, json};
use std::f64::consts::PI;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hinge {
    Top,
    Bottom,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GateInput {
    pub circle: bool,
    /// Along the gate (a circle's diameter), m.
    pub length: f64,
    /// A rectangle's, m.
    pub width: f64,
    /// To the horizontal, degrees.
    pub angle: f64,
    /// Depth of the top edge below the free surface, m; negative above it.
    pub top: f64,
    pub rho: f64,
    pub hinge: Hinge,
    /// A fluid on the other side: its density and its depth at the gate's foot.
    pub other: Option<(f64, f64)>,
    pub g: f64,
}

/// ρg∫h·w dξ over the wetted part of the gate from ξ = from to to (ξ along it from its top edge),
/// and where it acts. Simpson's rule, exact for a rectangle; a circle is taken through
/// ξ = R(1 − cos t), which keeps the integrand smooth.
fn side_force(
    input: &GateInput,
    depth: &dyn Fn(f64) -> f64,
    from: f64,
    to: f64,
    rho_g: f64,
) -> (f64, f64) {
    if to - from <= 1e-12 || rho_g <= 0. {
        return (0., f64::NAN);
    }
    let radius = input.length / 2.;
    let t = |xi: f64| (1. - xi / radius).clamp(-1., 1.).acos();
    let (t0, t1) = if input.circle {
        (t(from), t(to))
    } else {
        (from, to)
    };
    let xi_of = |u: f64| {
        if input.circle {
            radius * (1. - u.cos())
        } else {
            u
        }
    };
    let w_of = |u: f64| {
        if input.circle {
            2. * radius * radius * u.sin().powi(2)
        } else {
            input.width
        }
    };
    let n = 400;
    let (mut force, mut moment) = (0., 0.);
    for i in 0..=n {
        let u = t0 + (t1 - t0) * f64::from(i) / f64::from(n);
        let weight = if i == 0 || i == n {
            1.
        } else if i % 2 == 1 {
            4.
        } else {
            2.
        };
        let c = weight * ((t1 - t0) / f64::from(n) / 3.);
        let xi = xi_of(u);
        let f = rho_g * depth(xi).max(0.) * w_of(u) * c;
        force += f;
        moment += f * xi;
    }
    if force > 0. {
        (force, moment / force)
    } else {
        (0., f64::NAN)
    }
}

/// The gate's numbers, N and m: each side's force, where it acts (ξ from the top edge, `y_p` along
/// the plane from the free surface, `h_p` its depth), and the stop's and hinge's forces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gate {
    pub f1: f64,
    pub xi1: f64,
    pub yp1: f64,
    pub hp1: f64,
    pub f2: f64,
    pub xi2: f64,
    pub yp2: f64,
    pub net: f64,
    pub stop: Option<f64>,
    pub hinge: Option<f64>,
    pub top1: f64,
    pub bottom1: f64,
    pub top2: f64,
    pub bottom2: f64,
}

pub(crate) fn gate(input: &GateInput) -> Gate {
    let (l, top, g) = (input.length, input.top, input.g);
    let s = (input.angle * PI / 180.).sin();
    let clamp = |x: f64| x.max(0.).min(l);
    let one = side_force(input, &|xi| top + xi * s, clamp(-top / s), l, input.rho * g);
    let two = match input.other {
        Some((rho, depth)) => side_force(
            input,
            &|xi| depth - (l - xi) * s,
            clamp(l - depth / s),
            l,
            rho * g,
        ),
        None => (0., f64::NAN),
    };
    // moments about the hinge, the stop at the other edge; positive: it pushes back towards the
    // first fluid
    let arm = |xi: f64| {
        if input.hinge == Hinge::Bottom {
            l - xi
        } else {
            xi
        }
    };
    let part = |(force, xi): (f64, f64)| if force == 0. { 0. } else { force * arm(xi) };
    let moment = part(one) - part(two);
    let stop = (input.hinge != Hinge::None).then_some(moment / l);
    let net = one.0 - two.0;
    Gate {
        f1: one.0,
        xi1: one.1,
        yp1: one.1 + top / s,
        hp1: top + one.1 * s,
        f2: two.0,
        xi2: two.1,
        yp2: input
            .other
            .map_or(f64::NAN, |(_, depth)| two.1 - (l - depth / s)),
        net,
        stop,
        hinge: stop.map(|stop| net - stop),
        top1: input.rho * g * top.max(0.),
        bottom1: input.rho * g * (top + l * s).max(0.),
        top2: input
            .other
            .map_or(0., |(rho, depth)| rho * g * (depth - l * s).max(0.)),
        bottom2: input
            .other
            .map_or(0., |(rho, depth)| rho * g * depth.max(0.)),
    }
}

fn add(p: P, d: P, t: f64) -> P {
    P::new(p.x + d.x * t, p.y + d.y * t)
}

/// The force at a named point: `F_B`, `F_{B'}`; F when it has no name.
fn force_at(name: &str) -> String {
    match name.encode_utf16().count() {
        0 => "F".into(),
        1 => format!("F_{name}"),
        _ => format!("F_{{{name}}}"),
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one picture, written top to bottom as 2.8 wrote it"
)]
pub(crate) fn gate_drawing(values: &Values, style: &Map<String, Value>) -> Drawn {
    let f1 = fluid_of(values, "fluid");
    let f2 = fluid_of(values, "fluid2");
    let look = values.text("look");
    let exam = look == "exam";
    let g = values.num("g");
    let input = GateInput {
        circle: values.is("shape", "circle"),
        length: values.num("length"),
        width: values.num("width"),
        angle: values.num("angle"),
        top: values.num("top"),
        rho: f1.rho,
        hinge: match values.text("hinge").as_str() {
            "bottom" => Hinge::Bottom,
            "none" => Hinge::None,
            _ => Hinge::Top,
        },
        // a fluid on the other side with no depth is none: nothing to draw or push
        other: (values.on("other") && values.num("depth2") > 0.)
            .then(|| (f2.rho, values.num("depth2"))),
        g,
    };
    let r = gate(&input);
    let (l, top) = (input.length, input.top);
    let theta = input.angle * PI / 180.;
    let (s, c) = (theta.sin(), theta.cos());
    let si = Si::new(style);
    let kn = |n: f64| fmt(n / 1000.);
    let metres = |m: f64| si.qty(&fmt_to(m, 3), "m");
    let two = input.other.is_some();

    // metres to cm: the gate's top edge at x 0, the free surface at y 0, the gate going down and
    // back under the fluid
    let u = P::new(-c, -s);
    let n1 = P::new(-s, c);
    let back_n = P::new(-n1.x, -n1.y);
    let along = |xi: f64| P::new(xi * u.x, -top + xi * u.y);
    let y_bed = -top - l * s;
    let high = 0f64
        .max(-top)
        .max(input.other.map_or(0., |(_, depth)| y_bed + depth));
    let k = 5. / (high - y_bed).max(l * c).max(1e-6);
    let on = |xi: f64| along(xi).times(k);
    let (t, b, o) = (on(0.), on(l), on(-top / s));
    let x_l = t.x.min(b.x) - 2.6;
    let x_r = t.x.max(b.x) + if two { 4.6 } else { 1.4 };
    let y_b = b.y;
    let mut sc = Sc::new(&look);

    // the fluids, their free surfaces and the bed
    if r.f1 > 0. || top + l * s > 0. {
        let poly = if top > 0. {
            vec![P::new(x_l, 0.), P::new(t.x, 0.), t, b, P::new(x_l, y_b)]
        } else {
            vec![P::new(x_l, 0.), o, b, P::new(x_l, y_b)]
        };
        let end = if top > 0. { P::new(t.x, 0.) } else { o };
        sc.add("% The fluid");
        sc.fill(&poly, &f1);
        sc.add(format!(
            "\\draw[line width=0.5pt] {} -- {};",
            pt(P::new(x_l, 0.)),
            pt(P::new(end.x, 0.))
        ));
        sc.seg(&[P::new(x_l, 0.), end], false);
        sc.surface(P::new(x_l + 0.45, 0.));
    }
    let mut y2 = y_bed;
    if let Some((_, depth)) = input.other {
        y2 = (y_bed + depth) * k;
        let w = if depth >= l * s { t } else { on(l - depth / s) };
        let over = depth > l * s;
        sc.add("% The fluid on the other side");
        let mut poly = vec![P::new(x_r, y_b), b, w];
        if over {
            poly.push(P::new(t.x, y2));
        }
        poly.push(P::new(x_r, y2));
        sc.fill(&poly, &f2);
        sc.add(format!(
            "\\draw[line width=0.5pt] {} -- {};",
            pt(if over { P::new(t.x, y2) } else { w }),
            pt(P::new(x_r, y2))
        ));
        sc.seg(&[w, P::new(x_r, y2)], false);
        sc.surface(P::new(t.x.max(b.x) + 1.3, y2));
    }
    sc.add("% The bed, and the wall the gate hangs from");
    sc.hatched(P::new(x_l, y_b), P::new(x_r, y_b), -1.);
    if top > 0. {
        sc.hatched(t, P::new(t.x, 0.6), -1.);
    }
    // a sloping gate under the surface: its plane carried up to the free surface, where y_p is
    // measured from
    if top > 0. && input.angle < 90. - 1e-9 {
        sc.add(format!(
            "\\draw[dashed, line width=0.3pt] {} -- {};",
            pt(t),
            pt(o)
        ));
    }

    // the gate: a plate on the dry side of its wetted face
    let back = |p: P| add(p, n1, -0.1);
    sc.add("% The gate");
    sc.add(format!(
        "\\filldraw[fill={}, line width=0.5pt] {} -- {} -- {} -- {} -- cycle;",
        if exam { "black!80" } else { "orange!35" },
        pt(t),
        pt(b),
        pt(back(b)),
        pt(back(t))
    ));
    sc.seg(&[t, b, back(b), back(t)], true);

    // the pressure prisms: arrows normal to the gate, as long as the pressure there
    let scale = 1.4 / r.bottom1.max(r.bottom2).max(1e-9);
    let p1 = |xi: f64| f1.rho * g * (top + xi * s);
    let p2 = |xi: f64| {
        input
            .other
            .map_or(0., |(rho, depth)| rho * g * (depth - (l - xi) * s))
    };
    let face = |side: f64, xi: f64| if side > 0. { on(xi) } else { back(on(xi)) };
    let prism = |sc: &mut Sc, from: f64, p: &dyn Fn(f64) -> f64, side: f64, colour: &str| {
        let d = n1.times(side);
        let tip = |xi: f64| add(face(side, xi), d, p(xi) * scale);
        sc.add(format!(
            "\\draw[line width=0.4pt, {colour}] {} -- {} -- {} -- {};",
            pt(face(side, from)),
            pt(tip(from)),
            pt(tip(l)),
            pt(face(side, l))
        ));
        for i in 0..7u8 {
            let xi = from + (l - from) * f64::from(i) / 6.;
            if p(xi) * scale > 0.12 {
                sc.add(format!(
                    "\\draw[->, line width=0.4pt, {colour}] {} -- {};",
                    pt(tip(xi)),
                    pt(face(side, xi))
                ));
                sc.seg(&[tip(xi), face(side, xi)], false);
            }
        }
        sc.seg(&[face(side, from), tip(from), tip(l), face(side, l)], false);
        (tip(0.), tip(l))
    };
    let wet1 = (-top / s).max(0.).min(l);
    let pressure_label = |sc: &mut Sc, p: P, pa: f64, d: P| {
        let (value, unit) = pressure(pa);
        sc.label(p, &si.qty(&value, unit), d, false, None);
    };
    let green = if exam { "black" } else { "green!45!black" };
    let blue = if exam { "black" } else { "blue!70!black" };
    let red = if exam { "black" } else { "red!80!black" };
    if r.f1 > 0. {
        sc.add("% Pressure on the gate");
        let (tip0, tip_l) = prism(&mut sc, wet1, &p1, 1., green);
        if r.top1 > 0. {
            pressure_label(&mut sc, tip0, r.top1, n1);
        }
        pressure_label(&mut sc, tip_l, r.bottom1, n1);
    }
    if let Some((_, depth)) = input.other
        && r.f2 > 0.
    {
        sc.add("% Pressure from the other side");
        let from = (l - depth / s).max(0.).min(l);
        let (tip0, tip_l) = prism(&mut sc, from, &p2, -1., blue);
        if r.top2 > 0. {
            pressure_label(&mut sc, tip0, r.top2, back_n);
        }
        pressure_label(&mut sc, tip_l, r.bottom2, back_n);
    }

    // the resultants at their centres of pressure
    let resultant = |sc: &mut Sc, xi: f64, force: f64, side: f64, name: &str, colour: &str| {
        let face = face(side, xi);
        let p = if side > 0. { p1(xi) } else { p2(xi) } * scale;
        let tail = add(face, n1.times(side), p + 0.7);
        sc.add(format!(
            "\\draw[-{{Stealth[length=2.6mm]}}, line width=1.2pt, {colour}] {} -- {};",
            pt(tail),
            pt(face)
        ));
        sc.seg(&[tail, face], false);
        sc.label(
            tail,
            &si.equals(name, &kn(force), "kN"),
            P::new(n1.x * side, n1.y * side + 0.4),
            false,
            None,
        );
    };
    sc.add("% The resultant force at the centre of pressure");
    if r.f1 > 0. {
        resultant(
            &mut sc,
            r.xi1,
            r.f1,
            1.,
            if two { "F_{R1}" } else { "F_R" },
            red,
        );
    }
    if two && r.f2 > 0. {
        resultant(&mut sc, r.xi2, r.f2, -1., "F_{R2}", blue);
    }

    // the hinge A and the stop B (their names the user's), with the stop's force
    let (hinge_name, stop_name) = (name_of(values, "hingeName"), name_of(values, "stopName"));
    if input.hinge != Hinge::None {
        let hinge_end = if input.hinge == Hinge::Top { 0. } else { l };
        let stop_end = l - hinge_end;
        let inward = if input.hinge == Hinge::Top {
            P::new(-u.x, -u.y)
        } else {
            u
        };
        let h = add(on(hinge_end), n1, -0.05);
        sc.add("% The hinge and the stop");
        sc.add(format!(
            "\\filldraw[fill=white, line width=0.5pt] {} circle (0.09);",
            pt(h)
        ));
        sc.items.push(ShapeItem::Dot { at: h, r: 0.09 });
        let e = back(on(stop_end));
        let wedge = [e, add(e, n1, -0.3), add(e, inward, 0.25)];
        sc.add(format!(
            "\\filldraw[fill=black!45, line width=0.4pt] {} -- cycle;",
            wedge
                .iter()
                .map(|p| pt(*p))
                .collect::<Vec<_>>()
                .join(" -- ")
        ));
        sc.seg(&wedge, true);
        if !hinge_name.is_empty() {
            sc.label(
                h,
                &named(&hinge_name),
                P::new(-n1.x + 0.3, -n1.y + 0.6),
                false,
                None,
            );
        }
        if !stop_name.is_empty() {
            sc.label(
                e,
                &named(&stop_name),
                P::new(-n1.x, -n1.y - 0.6),
                false,
                None,
            );
        }
        if let Some(stop) = r.stop.filter(|stop| stop.abs() > 1e-9) {
            // from the dry side, just past the wedge, when it holds the gate against the first
            // fluid; else from that fluid's side
            let to = if stop > 0. {
                add(e, inward, 0.32)
            } else {
                add(on(stop_end), inward, 0.32)
            };
            let from = add(to, n1, if stop > 0. { -1.1 } else { 1.1 });
            sc.add(format!(
                "\\draw[-{{Stealth[length=2.6mm]}}, line width=1.2pt, {red}] {} -- {};",
                pt(from),
                pt(to)
            ));
            sc.seg(&[from, to], false);
            // beyond its tail, towards the gate's middle (off the bed for a stop at the foot)
            let way = if stop > 0. { -1. } else { 1. };
            sc.label(
                from,
                &si.equals(&force_at(&stop_name), &kn(stop.abs()), "kN"),
                P::new(n1.x * way + inward.x * 0.5, n1.y * way + inward.y * 0.5),
                false,
                None,
            );
        }
    }

    // dimensions along the gate on its dry side: the free surface to the top edge, the gate, then
    // y_p; with a fluid on the other side too, beyond its depth's dimension at the right
    let offset = if two {
        (x_r + 0.55 - t.x.max(b.x)) / s
    } else {
        0.55
    };
    let off1 = P::new(-n1.x * offset, -n1.y * offset);
    let off2 = P::new(-n1.x * (offset + 1.1), -n1.y * (offset + 1.1));
    let xi_o = -top / s;
    let mut stops = vec![0., l];
    if xi_o < l {
        stops.push(xi_o);
    }
    let mut stops = unique(&stops);
    stops.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    sc.add("% Dimensions");
    for pair in stops.windows(2) {
        sc.dimension(on(pair[0]), on(pair[1]), off1, &metres(pair[1] - pair[0]));
    }
    // ponytail: with fluid on both sides y_p's extension line would cross the other side, so its
    // value is in the results only
    if r.f1 > 0. && !two {
        sc.dimension(
            o,
            on(r.xi1),
            off2,
            &si.equals("y_p", &fmt_to(r.yp1, 3), "m"),
        );
    }
    if let Some((_, depth)) = input.other {
        sc.dimension(
            P::new(x_r, y_b),
            P::new(x_r, y2),
            P::new(-0.35, 0.),
            &metres(depth),
        );
    }
    if input.angle < 90. - 1e-9 {
        sc.add(format!(
            "\\draw[line width=0.4pt] {} arc[start angle=0, end angle={}, radius=0.6];",
            pt(add(b, P::new(1., 0.), 0.6)),
            fmt_to(input.angle, 6)
        ));
        sc.items.push(ShapeItem::Arc {
            c: b,
            r: 0.6,
            from: 0.,
            to: input.angle,
        });
        // past the arc's foot on the bed, clear of the stop's arrow, which crosses the arc
        sc.label(
            P::new(b.x + 0.62, b.y + 0.06),
            &format!("$\\theta = {}^\\circ$", fmt_to(input.angle, 3)),
            P::new(1., 0.35),
            false,
            None,
        );
    }
    // named where it's drawn: not when the gate is clear of it
    if r.f1 > 0. || top + l * s > 0. {
        sc.label(
            P::new(x_l + 0.15, y_b / 2. - 0.25),
            &f1.label,
            P::new(1., 0.),
            false,
            None,
        );
    }
    if two {
        sc.label(
            P::new(x_r - 0.1, y2 - 0.1),
            &f2.label,
            P::new(-1., -1.),
            false,
            None,
        );
    }

    let area = if input.circle {
        PI * l * l / 4.
    } else {
        l * input.width
    };
    let shape = if input.circle { "circle" } else { "rectangle" };
    let wide = if input.circle {
        String::new()
    } else {
        format!(", {} m wide", fmt_to(input.width, 3))
    };
    let mut comments = vec![
        format!(
            "Hydrostatic force on a {shape} gate: {} m along it{wide}, {} degrees to the horizontal, top edge {} m deep; area {} m2",
            fmt_to(l, 3),
            fmt_to(input.angle, 3),
            fmt_to(top, 3),
            fmt(area)
        ),
        if r.f1 > 0. {
            format!(
                "F_R = {} kN at y_p = {} m along the plane from the free surface, {} m deep",
                kn(r.f1),
                fmt(r.yp1),
                fmt(r.hp1)
            )
        } else {
            "The gate is clear of the fluid".into()
        },
    ];
    if two {
        comments.push(format!(
            "Other side: F_R2 = {} kN at y_p = {} m from its free surface; net {} kN",
            kn(r.f2),
            fmt(r.yp2),
            kn(r.net)
        ));
    }
    if let (Some(stop), Some(hinge)) = (r.stop, r.hinge) {
        comments.push(format!(
            "Force on the stop {stop_name} = {} kN, on the hinge {hinge_name} = {} kN (positive towards the first fluid)",
            kn(stop),
            kn(hinge)
        ));
    }
    if values.on("results") {
        let mut parts = vec![if r.f1 > 0. {
            format!(
                "{} at {}",
                si.equals(if two { "F_{R1}" } else { "F_R" }, &kn(r.f1), "kN"),
                si.equals("y_p", &fmt_to(r.yp1, 3), "m")
            )
        } else {
            "The gate is clear of the fluid".into()
        }];
        if two && r.f2 > 0. {
            parts.push(format!(
                "{} at {}",
                si.equals("F_{R2}", &kn(r.f2), "kN"),
                si.equals("y_p", &fmt_to(r.yp2, 3), "m")
            ));
        }
        if let (Some(stop), Some(hinge)) = (r.stop, r.hinge) {
            parts.push(format!(
                "stop {}, hinge {}",
                si.equals(&force_at(&stop_name), &kn(stop), "kN"),
                si.equals(&force_at(&hinge_name), &kn(hinge), "kN")
            ));
        }
        results(&mut sc, (x_l + x_r) / 2., &parts);
    }
    picture_of(&sc, &comments, si.used())
}

pub(crate) fn preset() -> Preset {
    let hinged = |v: &Values| !v.is("hinge", "none");
    let mut fields = vec![
        FormField::choice(
            "shape",
            "Gate",
            &[("rectangle", "Rectangle"), ("circle", "Circle")],
        ),
        FormField::number("length", "Length along the gate", "m", 0.01, 1000.),
        FormField::number("width", "Width", "m", 0.001, 1000.).shown(|v| !v.is("shape", "circle")),
        FormField::number("angle", "Angle to the horizontal", "°", 10., 90.),
        FormField::number("top", "Depth of the top edge", "m", -1000., 1000.),
    ];
    fields.extend(fluid_fields("fluid", "Fluid", None, false));
    fields.push(FormField::choice(
        "hinge",
        "Hinge",
        &[
            ("top", "Top edge (A), stop at the bottom (B)"),
            ("bottom", "Bottom edge (A), stop at the top (B)"),
            ("none", "None"),
        ],
    ));
    fields.push(FormField::switch("other", "Fluid on the other side too"));
    fields.extend(fluid_fields(
        "fluid2",
        "Other side’s fluid",
        Some(Arc::new(|v: &Values| v.on("other"))),
        false,
    ));
    fields.extend([
        FormField::number("depth2", "Its depth at the gate’s foot", "m", 0., 1000.)
            .shown(|v| v.on("other")),
        FormField::number("g", "g", "m/s²", 0.1, 100.),
        look_field(),
        results_field(),
        name_field("hingeName", "Hinge").shown(hinged),
        name_field("stopName", "Stop").shown(hinged),
    ]);
    Preset {
        id: "gate",
        label: "Hydrostatic force on a gate",
        fields,
        // Tutorial 3, question 21(a): a 3 m gate hinged at its top edge 2 m under the water, held
        // by a ridge at its foot
        values: own(json!({
            "shape": "rectangle", "length": 3, "width": 1, "angle": 90, "top": 2, "fluid": "water",
            "fluidRD": 0, "hinge": "top", "other": false, "fluid2": "seawater", "fluid2RD": 0,
            "depth2": 1, "g": G, "look": "colour", "results": true, "hingeName": "A", "stopName": "B"
        })),
        conventions: &["siUnits"],
        version5: true,
        draw: gate_drawing,
    }
}
