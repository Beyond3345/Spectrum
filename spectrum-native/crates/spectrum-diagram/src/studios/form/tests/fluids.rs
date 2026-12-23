//! 2.8's `fluids.check.ts`: the gate, manometer, accelerating tank and floating body against the
//! worked examples in ENGG 2002SEF's lectures, tutorials and past papers, the drawings' labels
//! clear of each other and of what's drawn, and the file version.

use super::super::floating::{FloatInput, floating};
use super::super::gate::{GateInput, Hinge, gate};
use super::super::manometer::{Column, pressure_walk};
use super::super::presets::preset_for;
use super::super::tank::{TankInput, tank};
use super::super::writer::G;
use super::{body, clear, close, count, draw, drawing, round};
use crate::studios::form::version;
use regex::Regex;
use serde_json::{Value, json};
use std::f64::consts::PI;

const WATER: f64 = 1000.;

fn vertical(length: f64, top: f64) -> GateInput {
    GateInput {
        circle: false,
        length,
        width: 1.,
        angle: 90.,
        top,
        rho: WATER,
        hinge: Hinge::Top,
        other: None,
        g: G,
    }
}

#[test]
fn the_gates_of_the_course() {
    // Tutorial 3, Q21(a): 3 m gate hinged at its top edge 2 m under water, ridge at B:
    // F_R = 103,005 N, y_p = 3.71 m, F_B = 58.71 kN (the course takes y_p as 3.71 before its
    // moment; unrounded, 58.86 kN)
    let r = gate(&vertical(3., 2.));
    close(r.f1, 103_005., 1e-6, "Q21a F_R");
    assert_eq!(round(r.yp1, 2), 3.71, "Q21a y_p");
    close(
        r.f1 * (round(r.yp1, 2) - 2.) / 3.,
        58712.85,
        1e-6,
        "Q21a F_B, with the course's rounding",
    );
    let stop = r.stop.unwrap();
    close(stop, 103_005. * (1.5 + 0.75 / 3.5) / 3., 1e-9, "Q21a F_B");
    close(r.hinge.unwrap(), r.f1 - stop, 1e-9, "Q21a hinge");
    // Q21(b): water 2 m deep, 1 m below the hinge: F_R = 19,620 N, y_p = 1.33 m, F_B = 15.24 kN
    let b = gate(&vertical(3., -1.));
    close(b.f1, 19620., 1e-6, "Q21b F_R");
    assert_eq!(round(b.yp1, 2), 1.33, "Q21b y_p");
    close(
        b.f1 * (1. + round(b.yp1, 2)) / 3.,
        15238.2,
        1e-6,
        "Q21b F_B, with the course's rounding",
    );
    // Q18: 5 m plate hinged 1 m above the water, 4 m deep: F_R = 78,480 N, y_p = 2.67 m,
    // F_ridge = 57.60 kN (with 2.67)
    let q18 = gate(&vertical(5., -1.));
    close(q18.f1, 78480., 1e-6, "Q18 F_R");
    assert_eq!(round(q18.yp1, 2), 2.67, "Q18 y_p");
    close(
        round(q18.f1 * (1. + round(q18.yp1, 2)) / 5. / 1000., 2),
        57.6,
        1e-3,
        "Q18 F_ridge, with the course's rounding",
    );
    // Lecture 5 Example 2: a car door 1.2 m high, 1 m wide, its top 8 m down: F_R = 101.3 kN,
    // y_p = 8.61 m (the course rounds P_avg to 84.4 kPa first: 101.3)
    let door = gate(&GateInput {
        hinge: Hinge::None,
        ..vertical(1.2, 8.)
    });
    assert_eq!(
        (round(door.f1 / 1000., 1), round(door.yp1, 2), door.stop),
        (101.2, 8.61, None)
    );
    close(
        84.4 * 1.2,
        101.28,
        1e-9,
        "Example 2 with the course's P_avg",
    );
    // Lecture 5 Example 3 (Final 2025, Fig 2.1): sluice gate hinged 1.5 m above 3.5 m of fresh
    // water, 2.5 m of seawater (RD 1.035) on the other side: 60.08 kN at y_p 2.33 m, 31.73 kN at
    // y_p 1.67 m (the course truncates 60.086 to 60.08)
    let sluice = gate(&GateInput {
        other: Some((1035., 2.5)),
        ..vertical(5., -1.5)
    });
    assert_eq!(
        [
            round(sluice.f1 / 1000., 2),
            round(sluice.yp1, 2),
            round(sluice.f2 / 1000., 2),
            round(sluice.yp2, 2)
        ],
        [60.09, 2.33, 31.73, 1.67],
        "Example 3 sluice"
    );
    close(
        sluice.stop.unwrap(),
        (sluice.f1 * (1.5 + sluice.yp1) - sluice.f2 * (5. - 2.5 + sluice.yp2)) / 5.,
        1e-9,
        "Example 3 moment about A",
    );
    // Tutorial 3, Q19: water on one side (top 1.6 m down), oil RD 0.88 on the other (top 0.6 m
    // down), 2 m × 1.5 m: net 35.08 kN (the course rounds the oil's average pressure first)
    let q19 = gate(&GateInput {
        width: 1.5,
        hinge: Hinge::None,
        other: Some((880., 2.6)),
        ..vertical(2., 1.6)
    });
    close(q19.f1, 76518., 1e-6, "Q19 water");
    close(q19.f2, 41436., 1e-4, "Q19 oil");
    close(q19.net, 35082., 1e-4, "Q19 net");
    // Tutorial 3, Q3: the end of a 2 m cylinder full of water: 30.82 kN; Q1: a 3 m gate with
    // water at its top, y_p 2 m
    let end = gate(&GateInput {
        circle: true,
        hinge: Hinge::None,
        ..vertical(2., 0.)
    });
    close(round(end.f1 / 1000., 2), 30.82, 1e-9, "Q3 circle");
    let q1 = gate(&GateInput {
        width: 2.5,
        hinge: Hinge::None,
        ..vertical(3., 0.)
    });
    close(q1.yp1, 2., 1e-12, "Q1 centre of pressure");
    // a circle under the surface: F = ρg·h_c·A and y_p = y_c + R²/(4y_c), exactly
    let circle = gate(&GateInput {
        circle: true,
        hinge: Hinge::None,
        ..vertical(2., 3.)
    });
    close(circle.f1, WATER * 9.81 * 4. * PI, 1e-9, "circle F");
    close(circle.yp1, 4. + 1. / 16., 1e-9, "circle y_p");
    // a sloping plate (Lecture 5 Example 1): F_R = ρg(s + b/2) sin θ · ab,
    // y_p = s + b/2 + b²/(12(s + b/2))
    let slope = gate(&GateInput {
        hinge: Hinge::None,
        angle: 30.,
        width: 1.5,
        ..vertical(2., (PI / 6.).sin())
    });
    close(
        slope.f1,
        WATER * 9.81 * (1. + 1.) * 0.5 * 3.,
        1e-9,
        "Example 1 F_R",
    );
    close(slope.yp1, 2. + 4. / 24., 1e-9, "Example 1 y_p");
}

fn column(rho: f64, h: f64, down: bool) -> Column {
    Column { rho, h, down }
}

fn example8() -> Value {
    json!({
        "startName": "$M$", "fluid1": "water", "fluid1RD": 0, "h1": 9.5, "dir1": "up",
        "fluid2": "oil", "fluid2RD": 0.83, "h2": 3.5, "dir2": "down",
        "fluid3": "water", "fluid3RD": 0, "h3": 18, "dir3": "down", "endName": "$N$"
    })
}

#[test]
fn the_manometers_of_the_course() {
    let g = 9.81;
    let none = json!({});
    // Lecture 4 Example 7: B (oil 0.8) down 13 cm, mercury down 8 cm, oil 0.7 up 31 cm to A:
    // P_A − P_B = 9564.75 Pa
    let ex7 = [
        column(800., 0.13, true),
        column(13600., 0.08, true),
        column(700., 0.31, false),
    ];
    close(pressure_walk(&ex7, g), 9564.75, 1e-6, "Example 7");
    // Example 8: M up 9.5 cm of water, oil 0.83 down 3.5 cm, water down 18 cm to N: 1118.83 Pa
    let ex8 = [
        column(1000., 0.095, false),
        column(830., 0.035, true),
        column(1000., 0.18, true),
    ];
    close(
        pressure_walk(&ex8, g),
        284.98 + 1765.8 - 931.95,
        1e-5,
        "Example 8",
    );
    // Example 5: from the air–water surface, water 0.1 m and oil 0.2 m down, mercury 0.35 m up to
    // the open end at 85.6 kPa: 130 kPa
    let ex5 = [
        column(1000., 0.1, true),
        column(850., 0.2, true),
        column(13600., 0.35, false),
    ];
    close(
        round(85.6 - pressure_walk(&ex5, g) / 1000., 0),
        130.,
        1e-9,
        "Example 5",
    );
    // Example 6: open, oil 0.9 down 70 cm, water 30 cm down, glycerin 1.26 up 70 cm to A: 0.471 kPa
    let ex6 = [
        column(900., 0.7, true),
        column(1000., 0.3, true),
        column(1260., 0.7, false),
    ];
    close(
        round(pressure_walk(&ex6, g) / 1000., 3),
        0.471,
        1e-9,
        "Example 6",
    );
    // Example 4: a gas tank, a fluid of SG 0.85 standing 55 mm up the open side, 96 kPa outside
    let ex4 = [column(0., 0.02, true), column(850., 0.055, false)];
    close(
        round(96. - pressure_walk(&ex4, g) / 1000., 1),
        96.5,
        1e-9,
        "Example 4",
    );
    // the drawing writes the same, and turns: a U filled with mercury, an inverted U with the oil
    let ex7 = body("manometer", &none, &none);
    assert!(
        ex7.contains("$P_{A} - P_{B} = $ $9565$\\,Pa"),
        "Example 7 drawn"
    );
    assert_eq!(
        count(&ex7, "arc[start angle=180, end angle=360"),
        3,
        "one U: its outline twice and the mercury"
    );
    let turn = |colour: &str| {
        Regex::new(&format!(
            r"{colour}, line join=round\] \([^)]*\) -- \([^)]*\) arc"
        ))
        .unwrap()
    };
    assert!(turn("black!55").is_match(&ex7), "the U is mercury");
    let ex8 = body("manometer", &example8(), &none);
    assert!(ex8.contains("end angle=0") && turn("orange!70").is_match(&ex8));
    assert!(
        ex8.contains("$P_{N} - P_{M} = $ $1119$\\,Pa"),
        "Example 8: an inverted U of oil"
    );
    let ex5 = body(
        "manometer",
        &json!({
            "unit": "m", "startName": "$1$", "fluid1": "water", "fluid1RD": 0, "h1": 0.1,
            "dir1": "down", "fluid2": "oil", "fluid2RD": 0, "h2": 0.2, "dir2": "down",
            "fluid3": "mercury", "fluid3RD": 0, "h3": 0.35, "dir3": "up", "endEnd": "open",
            "patm": 85.6
        }),
        &none,
    );
    assert!(
        ex5.contains("$P_{1} = $ $129.6$\\,kPa (absolute)"),
        "Example 5: absolute"
    );
    assert!(ex5.contains("{Open}"), "and the open end");
    // a column of none ends the walk there, and hides the ones after it
    let manometer = preset_for("manometer").unwrap();
    let shown = |more: Value| -> Vec<String> {
        let values = manometer.values.with(&more);
        manometer
            .fields
            .iter()
            .filter(|f| f.is_shown(&values))
            .map(|f| f.key.clone())
            .collect()
    };
    assert!(
        !shown(json!({ "fluid2": "none" }))
            .iter()
            .any(|k| k.ends_with(['3', '4'])),
        "columns after a none hidden"
    );
    let own = shown(json!({}));
    assert!(
        own.contains(&"fluid4".to_owned()) && !own.contains(&"h4".to_owned()),
        "the fourth offered, its height not"
    );
}

fn tank_of(length: f64, height: f64, depth: f64, a: f64, angle: f64) -> TankInput {
    TankInput {
        length,
        height,
        depth,
        a,
        angle,
        rho: 1000.,
        g: G,
    }
}

#[test]
fn the_tanks_of_the_course() {
    // Lecture 5 Example 7 (Final 2025, Fig 4.1): 5 m tank, 2 m high, 1 m of water, 3 m/s² up a
    // 40° ramp: θ = 11.08°, rise 0.49 m, P_D = 17.49 kPa and P_A = 5.986 kPa (with the rise as
    // 0.49), a_max = 7.71 m/s²
    let r = tank(&tank_of(5., 2., 1., 3., 40.)).unwrap();
    assert_eq!(
        (
            round(r.theta, 2),
            round(r.rear - 1., 2),
            round(1. - r.front, 2),
            round(r.a_max, 2),
            r.spills
        ),
        (11.08, 0.49, 0.49, 7.71, false),
        "Example 7"
    );
    let rise = round(r.rear - 1., 2);
    close(
        1000. * (9.81 + r.az) * (1. + rise),
        17490.,
        1e-3,
        "Example 7 P_D",
    );
    close(
        1000. * (9.81 + r.az) * (1. - rise),
        5986.,
        1e-3,
        "Example 7 P_A",
    );
    // Example 6: a fish tank 0.8 m high, 2 m long (or 0.6 m), 0 to 90 km/h in 10 s: 0.545 m
    // (0.724 m) of water at most
    for (l, d0) in [
        (2., 0.8 - 2. * 2.5 / (2. * 9.81)),
        (0.6, 0.8 - 0.6 * 2.5 / (2. * 9.81)),
    ] {
        let fish = tank(&tank_of(l, 0.8, d0, 2.5, 0.)).unwrap();
        close(fish.a_max, 2.5, 1e-9, "fish tank: spills from 2.5 m/s²");
        close(fish.rear, 0.8, 1e-9, "fish tank: at the rim");
    }
    close(
        round(0.8 - 2. * 2.5 / (2. * 9.81), 3),
        0.545,
        1e-9,
        "fish tank, long side",
    );
    close(
        round(0.8 - 0.6 * 2.5 / (2. * 9.81), 3),
        0.724,
        1e-9,
        "fish tank, short side",
    );
    // the lecture notes' braking tank: 4 m, 1 m deep, a_x = −2: ends 0.592 m and 1.408 m,
    // 13.8 kPa at the front
    let brake = tank(&tank_of(4., 2., 1., -2., 0.)).unwrap();
    assert_eq!(
        (
            round(brake.rear, 3),
            round(brake.front, 3),
            round(brake.p_front / 1000., 1)
        ),
        (0.592, 1.408, 13.8),
        "braking tank"
    );
    // the front dries: a triangle keeping the volume; too much: it spills to the rim
    let dry = tank(&tank_of(4., 3., 0.3, 6., 0.)).unwrap();
    close(
        dry.wet * dry.rear / 2.,
        4. * 0.3,
        1e-9,
        "dry front keeps the volume",
    );
    assert_eq!((dry.front, dry.spills), (0., false), "dry front");
    let spill = tank(&tank_of(4., 1., 0.8, 5., 0.)).unwrap();
    assert_eq!((spill.spills, spill.rear), (true, 1.), "spills to the rim");
    assert_eq!(
        tank(&tank_of(4., 1., 0.5, 20., -90.)),
        None,
        "falling faster than g: no surface"
    );
    let at_rest = body("tank", &json!({ "a": 0 }), &json!({}));
    assert!(
        !at_rest.contains("NaN") && !at_rest.contains("Infinity"),
        "at rest"
    );
}

#[test]
fn the_floating_bodies_of_the_course() {
    let body_of =
        |cylinder: bool, width: f64, height: f64, rd_body: f64, rd_fluid: f64| FloatInput {
            cylinder,
            width,
            height,
            rd_body,
            rd_fluid,
            kg: None,
        };
    // Lecture 5 Example 5: an ice cube (RD 0.92) in seawater (RD 1.025), 25 cm above the surface:
    // 2.19 m below
    let h = 0.25 / (1. - 0.92 / 1.025);
    let ice = floating(&body_of(false, h, h, 0.92, 1.025));
    assert_eq!(
        (round(ice.d, 2), round(h - ice.d, 2), round(ice.fraction, 3)),
        (2.19, 0.25, 0.898),
        "Example 5 ice"
    );
    // Tutorial 3, Q4: 900 kg/m³ in 1100 kg/m³: 0.818 of it submerged
    let q4 = floating(&body_of(false, 1., 1., 0.9, 1.1));
    close(round(q4.fraction, 3), 0.818, 1e-9, "Q4 fraction");
    // the lecture notes' GM = BM − BG with BM = I/V: a 6 m × 1.5 m box, RD 0.4 in water, G 1.2 m
    // up: d 0.6, BM 36/7.2 = 5, GM = 0.3 + 5 − 1.2 = 4.1
    let barge = floating(&FloatInput {
        kg: Some(1.2),
        ..body_of(false, 6., 1.5, 0.4, 1.)
    });
    assert_eq!(
        (
            round(barge.d, 9),
            round(barge.bm, 9),
            round(barge.gm.unwrap(), 9)
        ),
        (0.6, 5., 4.1),
        "barge GM"
    );
    // an upright cylinder 0.5 m across, 2 m high, RD 0.7: BM = D²/(16d) = 0.25/22.4,
    // GM = 0.7 + 0.01116 − 1 < 0
    let pole = floating(&body_of(true, 0.5, 2., 0.7, 1.));
    close(
        pole.gm.unwrap(),
        0.7 + 0.25 / 22.4 - 1.,
        1e-12,
        "cylinder GM",
    );
    assert!(
        !floating(&body_of(false, 1., 1., 7.6, 1.)).floats,
        "steel sinks"
    );
    assert!(
        body("floating", &json!({ "bodyRD": 7.6 }), &json!({})).contains("It sinks"),
        "and says so"
    );
}

#[test]
fn the_names_are_the_users_to_change() {
    let none = json!({});
    let gate_with = |more: Value| body("gate", &more, &none);
    let plain = gate_with(json!({}));
    for own in ["{$A$}", "{$B$}", "$F_B = "] {
        assert!(
            plain.contains(own),
            "the hinge A and the stop B, as before: {own}"
        );
    }
    let renamed = gate_with(json!({ "hingeName": "H", "stopName": "S'" }));
    for theirs in ["{$H$}", "{$S'$}", "$F_{S'} = ", "$F_H = ", "stop S' = "] {
        assert!(renamed.contains(theirs), "renamed: {theirs}");
    }
    let old = Regex::new(r"\{\$[AB]\$\}").unwrap();
    assert!(
        !old.is_match(&renamed) && !renamed.contains("F_B"),
        "renamed"
    );
    assert!(
        !old.is_match(&gate_with(json!({ "hingeName": "", "stopName": "" }))),
        "an empty name hides its label"
    );
    let float = |more: Value| body("floating", &more, &none);
    for own in ["{$G$}", "{$B$}", "{$M$}", "$KB = ", "$BM = ", "$GM = "] {
        assert!(
            float(json!({})).contains(own),
            "G, B and M, as before: {own}"
        );
    }
    let ship = float(json!({ "gName": "G_1", "bName": "B_0", "mName": "" }));
    for theirs in ["{$G_1$}", "{$B_0$}", "$KB_0 = ", "$KG_1 = ", "$G_1 = "] {
        assert!(
            ship.contains(theirs),
            "renamed, the results use the names: {theirs}"
        );
    }
    assert!(!ship.contains("{$M$}"), "M hidden");
}

#[test]
fn labels_keep_clear_in_the_courses_cases() {
    let none = json!({});
    let si = json!({ "siUnits": true });
    for (what, preset, values, style) in [
        ("gate Q21a", "gate", json!({}), &none),
        ("gate Q18", "gate", json!({ "length": 5, "top": -1 }), &none),
        ("gate, exam look", "gate", json!({ "look": "exam" }), &si),
        (
            "sluice gate",
            "gate",
            json!({ "length": 5, "top": -1.5, "other": true, "depth2": 2.5, "fluid2RD": 1.035 }),
            &none,
        ),
        ("shallow other side", "gate", json!({ "other": true }), &si),
        (
            "Q19, oil over the top",
            "gate",
            json!({
                "length": 2, "width": 1.5, "top": 1.6, "hinge": "none", "other": true,
                "fluid2": "oil", "fluid2RD": 0.88, "depth2": 2.6
            }),
            &none,
        ),
        (
            "sloping gate",
            "gate",
            json!({ "angle": 50, "top": 1.5 }),
            &none,
        ),
        ("manometer Example 7", "manometer", json!({}), &none),
        ("manometer Example 8", "manometer", example8(), &none),
        ("tank Example 7", "tank", json!({}), &none),
        (
            "braking tank",
            "tank",
            json!({ "length": 4, "a": -2, "angle": 0 }),
            &none,
        ),
        ("ice", "floating", json!({}), &none),
        (
            "upright cylinder",
            "floating",
            json!({ "shape": "cylinder", "width": 0.5, "height": 2, "bodyRD": 0.7, "fluid": "water" }),
            &none,
        ),
    ] {
        clear(
            &draw(preset, &values, style),
            &format!("{what}: no label touches"),
        );
    }
}

#[test]
fn style_and_file() {
    let none = json!({});
    let si = json!({ "siUnits": true });
    // siunitx as the switch says
    assert!(
        body("gate", &none, &si).contains("$F_R = \\qty{103}{\\kilo\\newton}$"),
        "siunitx on"
    );
    assert!(
        body("gate", &none, &none).contains("$F_R = 103$\\,kN"),
        "siunitx off"
    );
    let libraries = |preset: &str, more: Value| draw(preset, &more, &none).code.libraries;
    assert!(
        !libraries("gate", json!({ "look": "exam" })).contains(&"patterns".to_owned()),
        "water's dashes need no patterns"
    );
    assert_eq!(
        libraries("manometer", json!({ "look": "exam" })),
        ["arrows.meta", "babel"],
        "tubes are greys"
    );
    assert!(
        libraries(
            "floating",
            json!({ "fluid": "mercury", "bodyRD": 7.6, "look": "exam" })
        )
        .contains(&"patterns".to_owned()),
        "mercury hatched"
    );
    assert!(
        body("gate", &json!({ "fluid": "oil", "look": "exam" }), &none).contains("pattern=dots"),
        "oil dotted"
    );
    assert!(
        body("manometer", &json!({ "endName": "50% $A$" }), &none).contains("50\\% $A$"),
        "a % in a name escaped"
    );
    // a gate clear of the fluid names no fluid and writes no NaN; a second fluid with no depth
    // is none
    let clear = body("gate", &json!({ "top": -5 }), &none);
    assert!(!clear.contains("NaN") && !clear.contains("Infinity") && !clear.contains("Water, RD"));
    assert!(
        clear.contains("% The gate is clear of the fluid"),
        "a gate clear of the fluid"
    );
    assert_eq!(
        body("gate", &json!({ "other": true, "depth2": 0 }), &none),
        body("gate", &none, &none),
        "no depth on the other side: as without it"
    );
    let odd =
        body("tank", &json!({ "depth": 0 }), &none) + &body("tank", &json!({ "angle": 90 }), &none);
    assert!(
        !odd.contains("NaN") && !odd.contains("Infinity"),
        "an empty tank and a lift: no Infinity in the comments"
    );
    // a new preset's drawing is version 5, so 2.4 opens it as code; Mohr's circle still version 1
    for id in ["gate", "manometer", "tank", "floating"] {
        assert_eq!(version(&drawing(id, &none, &si)), 5, "{id}: version 5");
    }
    assert_eq!(
        version(&drawing("mohr", &none, &none)),
        1,
        "mohr: still version 1"
    );
}

#[test]
fn the_results_say_which_wall_and_what_cannot_be() {
    let none = json!({});
    let tank = |a: f64, depth: f64| {
        body(
            "tank",
            &json!({ "a": a, "angle": 0, "depth": depth }),
            &none,
        )
    };
    assert!(tank(9., 1.).contains("over the rear wall"));
    assert!(tank(-9., 1.).contains("over the front wall"));
    assert!(tank(3., 0.2).contains("the front of the floor is dry"));
    assert!(tank(-3., 0.2).contains("the rear of the floor is dry"));

    let block = body("floating", &json!({ "bodyRD": 1, "fluid": "water" }), &none);
    assert!(
        block.contains("Neutrally buoyant") && !block.contains("sinks"),
        "{block}"
    );

    let open = json!({ "startEnd": "open", "endEnd": "open" });
    let open = body("manometer", &open, &none);
    assert!(open.contains("Both ends are open"), "{open}");
}
