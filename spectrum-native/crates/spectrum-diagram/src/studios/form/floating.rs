//! A floating body (2.8's `form/floating.ts`): a block (a box seen end on) or an upright cylinder
//! of a given relative density in a liquid. It floats with a draught `d = H·RD_body/RD_liquid`
//! (Archimedes), its centre of buoyancy B at d/2, its centre of gravity G at mid-height or where
//! it's given, and its metacentre M at BM = I/V above B, so the metacentric height
//! GM = KB + BM − KG says whether it's stable for a small heel.

use super::presets::{Drawn, FormField, Preset, Values, own};
use super::writer::{
    Sc, Si, fluid_fields, fluid_of, fmt, fmt_to, look_field, name_field, name_of, named, or,
    picture_of, results, results_field,
};
use crate::studios::kit::{P, at};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FloatInput {
    pub cylinder: bool,
    pub width: f64,
    pub height: f64,
    pub rd_body: f64,
    pub rd_fluid: f64,
    pub kg: Option<f64>,
}

/// Draught, KB, BM, KG, KM and GM in m (heights above the base), and whether it floats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Floating {
    pub floats: bool,
    pub fraction: f64,
    pub d: f64,
    pub kb: f64,
    pub bm: f64,
    pub kg: f64,
    pub km: f64,
    pub gm: Option<f64>,
}

pub(crate) fn floating(input: &FloatInput) -> Floating {
    let (b, h) = (input.width, input.height);
    let fraction = input.rd_body / input.rd_fluid;
    let floats = fraction < 1.;
    let d = if floats { h * fraction } else { h };
    let kb = d / 2.;
    let kg = input.kg.unwrap_or(h / 2.);
    // I/V of the waterplane: B³L/12 over B·L·d for a box heeling about its length, πD⁴/64 over
    // πD²d/4 for a cylinder
    let bm = if !floats {
        0.
    } else if input.cylinder {
        b * b / (16. * d)
    } else {
        b * b / (12. * d)
    };
    Floating {
        floats,
        fraction,
        d,
        kb,
        bm,
        kg,
        km: kb + bm,
        gm: floats.then_some(kb + bm - kg),
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one picture, written top to bottom as 2.8 wrote it"
)]
pub(crate) fn floating_drawing(values: &Values, style: &Map<String, Value>) -> Drawn {
    let si = Si::new(style);
    let f = fluid_of(values, "fluid");
    let look = values.text("look");
    let input = FloatInput {
        cylinder: values.is("shape", "cylinder"),
        width: values.num("width"),
        height: values.num("height"),
        rd_body: values.num("bodyRD"),
        rd_fluid: or(f.rd, 1e-9),
        kg: (!values.on("uniform")).then(|| values.num("kg").min(values.num("height"))),
    };
    let r = floating(&input);
    let metres = |m: f64| si.qty(&fmt_to(m, 3), "m");
    // the waterline at y 0, the base at −d; 4 cm for the largest of the body and M
    let k = 4. / input.width.max(input.height).max(r.km);
    let (w, h, d) = (input.width * k / 2., input.height * k, r.d * k);
    let top = h - d;
    let surface = if r.floats { 0. } else { top + 0.5 };
    let (x0, x1) = (-w - 2.2, w + 3.);
    let y_bed = -d - if r.floats { 0.9 } else { 0. };
    let mut sc = Sc::new(&look);
    sc.add("% The liquid and its free surface");
    sc.fill(
        &[
            P::new(x0, y_bed),
            P::new(x1, y_bed),
            P::new(x1, surface),
            P::new(x0, surface),
        ],
        &f,
    );
    sc.add(format!(
        "\\draw[line width=0.5pt] {} -- {};",
        at(P::new(x0, surface)),
        at(P::new(x1, surface))
    ));
    sc.seg(&[P::new(x0, surface), P::new(x1, surface)], false);
    sc.surface(P::new(x0 + 0.4, surface));
    if !r.floats {
        sc.hatched(P::new(x0, y_bed), P::new(x1, y_bed), -1.);
    }
    let body = [
        P::new(-w, -d),
        P::new(w, -d),
        P::new(w, top),
        P::new(-w, top),
    ];
    sc.add(format!(
        "% The {}",
        if input.cylinder {
            "cylinder, upright"
        } else {
            "block"
        }
    ));
    sc.add(format!(
        "\\filldraw[fill={}, line width=0.8pt] {} -- cycle;",
        if look == "exam" { "white" } else { "black!20" },
        body.iter().map(|p| at(*p)).collect::<Vec<_>>().join(" -- ")
    ));
    sc.seg(&body, true);

    // G, B and M on the centre line (their names the user's), W down from G and F_B up to the base
    let (g_name, b_name, m_name) = (
        name_of(values, "gName"),
        name_of(values, "bName"),
        name_of(values, "mName"),
    );
    let y = |above: f64| above * k - d;
    let g = P::new(0., y(r.kg));
    let b = P::new(0., y(r.kb));
    let arrow = |from: P, to: P| {
        format!(
            "\\draw[-{{Stealth[length=2.4mm]}}, line width=1pt] {} -- {};",
            at(from),
            at(to)
        )
    };
    sc.add("% Weight and buoyancy");
    sc.add(arrow(g, P::new(0., g.y - 0.75)));
    sc.seg(&[g, P::new(0., g.y - 0.75)], false);
    sc.label(
        P::new(-0.05, g.y - 0.6),
        "$W$",
        P::new(-1., 0.),
        false,
        None,
    );
    // up to the base; up from B when it rests on the bed
    let fb = if r.floats {
        [P::new(0., -d - 0.8), P::new(0., -d)]
    } else {
        [b, P::new(0., b.y + 0.75)]
    };
    sc.add(arrow(fb[0], fb[1]));
    sc.seg(&fb, false);
    sc.label(
        P::new(0.05, (fb[0].y + fb[1].y) / 2.),
        "$F_B$",
        P::new(1., 0.),
        false,
        None,
    );
    sc.add("% Centres of gravity and buoyancy, and the metacentre");
    sc.dot(g);
    if !g_name.is_empty() {
        sc.label(g, &named(&g_name), P::new(1., 0.3), false, None);
    }
    sc.dot(b);
    if !b_name.is_empty() {
        sc.label(b, &named(&b_name), P::new(-1., -0.3), false, None);
    }
    if r.floats {
        let m = P::new(0., y(r.km));
        sc.dot(m);
        if !m_name.is_empty() {
            sc.label(m, &named(&m_name), P::new(1., 0.3), false, None);
        }
    }
    sc.add("% Dimensions");
    sc.dimension(
        P::new(w, -d),
        P::new(w, top.min(0.)),
        P::new(0.4, 0.),
        &si.equals("d", &fmt_to(r.d, 3), "m"),
    );
    sc.dimension(
        P::new(-w, -d),
        P::new(-w, top),
        P::new(-0.4, 0.),
        &metres(input.height),
    );
    sc.dimension(
        P::new(-w, top),
        P::new(w, top),
        P::new(0., 0.35),
        &metres(input.width),
    );
    sc.label(
        P::new(x1 - 0.1, y_bed + 0.1),
        &f.label,
        P::new(-1., 1.),
        false,
        None,
    );

    let verdict = match r.gm {
        None => "",
        Some(gm) if gm.abs() < 1e-9 => "neutral",
        Some(gm) if gm > 0. => "stable",
        Some(_) => "unstable",
    };
    // as dense as the liquid: it stays wherever it is put
    let level = !r.floats && (r.fraction - 1.).abs() < 1e-9;
    let gm = r.gm.unwrap_or(f64::NAN);
    let parts = if r.floats {
        vec![
            format!(
                "{}, {}\\,\\% submerged",
                si.equals("d", &fmt_to(r.d, 3), "m"),
                fmt_to(r.fraction * 100., 3)
            ),
            format!(
                "$K{b_name} = {}$, ${b_name}{m_name} = {}$, $K{g_name} = {}$",
                fmt_to(r.kb, 3),
                fmt_to(r.bm, 3),
                fmt_to(r.kg, 3)
            ),
            format!(
                "{}: {verdict}",
                si.equals(&format!("{g_name}{m_name}"), &fmt_to(gm, 3), "m")
            ),
        ]
    } else if level {
        vec![format!(
            "Neutrally buoyant: RD {}, the same as the liquid’s",
            fmt(f.rd)
        )]
    } else {
        vec![format!(
            "It sinks: RD {} is not less than the liquid’s {}",
            fmt(input.rd_body),
            fmt(f.rd)
        )]
    };
    if values.on("results") {
        results(&mut sc, 0., &parts);
    }
    let shape = if input.cylinder { "cylinder" } else { "box" };
    let comments = [
        format!(
            "Floating {shape}: {} m {}, {} m high, RD {} in {}",
            fmt(input.width),
            if input.cylinder { "across" } else { "wide" },
            fmt(input.height),
            fmt(input.rd_body),
            f.label
        ),
        if r.floats {
            format!(
                "Draught {} m; KB {} m, BM {} m, KG {} m, GM {} m ({verdict})",
                fmt(r.d),
                fmt(r.kb),
                fmt(r.bm),
                fmt(r.kg),
                fmt(gm)
            )
        } else if level {
            "Neutrally buoyant".into()
        } else {
            "It sinks".into()
        },
    ];
    picture_of(&sc, &comments, si.used())
}

pub(crate) fn preset() -> Preset {
    let mut fields = vec![
        FormField::choice(
            "shape",
            "Body",
            &[
                ("box", "Block (a box, end on)"),
                ("cylinder", "Upright cylinder"),
            ],
        ),
        FormField::number("width", "Width", "m", 0.001, 1000.),
        FormField::number("height", "Height", "m", 0.001, 1000.),
        FormField::number("bodyRD", "Body’s relative density", "", 0.001, 30.),
    ];
    fields.extend(fluid_fields("fluid", "Liquid", None, false));
    fields.extend([
        FormField::switch("uniform", "Uniform body (G at mid-height)"),
        FormField::number("kg", "G above the base (KG)", "m", 0., 1000.)
            .shown(|v| !v.on("uniform")),
        look_field(),
        results_field(),
        name_field("gName", "Centre of gravity"),
        name_field("bName", "Centre of buoyancy"),
        name_field("mName", "Metacentre"),
    ]);
    Preset {
        id: "floating",
        label: "Floating body and stability",
        fields,
        // Lecture 5, Example 5: a cube of ice (RD 0.92) in seawater (RD 1.025), 25 cm of it above
        // the surface
        values: own(json!({
            "shape": "box", "width": 2.44, "height": 2.44, "bodyRD": 0.92, "fluid": "seawater",
            "fluidRD": 0, "uniform": true, "kg": 1, "look": "colour", "results": true,
            "gName": "G", "bName": "B", "mName": "M"
        })),
        conventions: &["siUnits"],
        version5: true,
        draw: floating_drawing,
    }
}
