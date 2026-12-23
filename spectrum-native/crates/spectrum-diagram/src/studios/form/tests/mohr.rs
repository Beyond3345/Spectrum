//! 2.8's `mohr.check.ts`: the circle's numbers against textbook cases, the three shear-axis
//! conventions, the stress elements and the points' names.

use super::super::mohr::{Stress, mohr};
use super::super::presets::preset_for;
use super::{body, clear, close, count, draw};
use crate::studio::ComposerDefaults;
use crate::studios::form::{empty_model, new_style};
use crate::studios::kit::to_fixed;
use regex::Regex;
use serde_json::{Value, json};

fn stress(sigma_x: f64, sigma_y: f64, tau_xy: f64) -> Stress {
    Stress {
        sigma_x,
        sigma_y,
        tau_xy,
    }
}

fn code(style: &Value, values: &Value) -> String {
    body("mohr", values, style)
}

#[test]
fn the_circles_numbers_are_the_textbooks() {
    // σx 80, σy −40, τxy 25 MPa: C 20, R 65, σ1 85, σ2 −45, θp 11.31°
    let m = mohr(stress(80., -40., 25.), 0., None);
    close(m.c, 20., 1e-9, "C");
    close(m.r, 65., 1e-9, "R");
    close(m.sigma1, 85., 1e-9, "σ1");
    close(m.sigma2, -45., 1e-9, "σ2");
    close(m.tau_max, 65., 1e-9, "τmax");
    close(to_fixed(m.theta_p, 2), 11.31, 1e-9, "θp");
    close(m.theta_s, m.theta_p - 45., 1e-9, "θs is 45° from θp");
    // rotating by θp gives the principal state: no shear, σ1 on x
    let p = mohr(stress(80., -40., 25.), m.theta_p, None).rotated;
    close(p.sigma_x, 85., 1e-9, "rotated by θp: σ1");
    close(p.tau_xy, 0., 1e-9, "rotated by θp: no shear");
    // the invariant: σx' + σy' = σx + σy
    let r = mohr(stress(80., -40., 25.), 30., None).rotated;
    close(r.sigma_x + r.sigma_y, 40., 1e-9, "σx′ + σy′");

    // σx 50, σy −10, τxy 40: C 20, R 50, σ1 70, σ2 −30, θp 26.57°
    let m = mohr(stress(50., -10., 40.), 0., None);
    close(m.c, 20., 1e-9, "second case: C");
    close(m.r, 50., 1e-9, "second case: R");
    close(m.sigma1, 70., 1e-9, "second case: σ1");
    close(m.sigma2, -30., 1e-9, "second case: σ2");
    close(to_fixed(m.theta_p, 2), 26.57, 1e-9, "second case: θp");

    // σx 50, σy 30, τxy 0: in-plane τmax 10; with σz 0, the absolute τmax 25
    let m = mohr(stress(50., 30., 0.), 0., Some(0.));
    close(m.tau_max, 10., 1e-9, "in-plane τmax");
    let (sigma, tau_abs) = m.three_d.unwrap();
    assert_eq!(sigma, [50., 30., 0.], "σ1 ≥ σ2 ≥ σ3");
    close(tau_abs, 25., 1e-9, "absolute τmax");
    assert_eq!(
        mohr(stress(50., 30., 0.), 0., None).three_d,
        None,
        "no σz, no 3D state"
    );
}

#[test]
fn a_new_drawing_takes_the_shear_axis_from_settings() {
    assert!(preset_for("mohr").is_some(), "the preset is listed");
    let model = empty_model("mohr").unwrap();
    let defaults = |shear: &str, si_units: bool| ComposerDefaults {
        moments: "tension".into(),
        mohr_shear: shear.into(),
        si_units,
        ..ComposerDefaults::default()
    };
    assert_eq!(
        Value::Object(new_style(&defaults("down", true), &model)),
        json!({ "mohrShear": "down", "siUnits": true }),
        "τ positive downward and siunitx by default"
    );
    assert_eq!(
        Value::Object(new_style(&defaults("up", false), &model)),
        json!({ "mohrShear": "up", "siUnits": false }),
        "or as the settings say"
    );
}

#[test]
fn the_code_follows_the_convention() {
    // X drawn below the σ axis for τ positive downward and clockwise shear above, above it for τ
    // positive upward
    let x_point = |body: &str| -> f64 {
        Regex::new(r"\\node\[anchor=[a-z ]+\] at \((-?[\d.]+),(-?[\d.]+)\) \{\$X\(")
            .unwrap()
            .captures(body)
            .unwrap()[2]
            .parse()
            .unwrap()
    };
    let none = json!({});
    let down = draw("mohr", &none, &json!({ "mohrShear": "down" })).code;
    assert!(x_point(&down.body) < 0., "τ down: X below the axis");
    assert!(
        down.body.contains("node[anchor=north] {$\\tau$}"),
        "τ down: the axis points down"
    );
    let above = code(&json!({ "mohrShear": "clockwise-above" }), &none);
    assert!(
        x_point(&above) < 0.,
        "clockwise above: X (anticlockwise on its element) below"
    );
    assert!(
        above.contains("{$\\tau$ (clockwise)}"),
        "clockwise above: the axis says so"
    );
    assert!(
        x_point(&code(&json!({ "mohrShear": "up" }), &none)) > 0.,
        "τ up: X above the axis"
    );
    assert_eq!(
        code(&none, &none),
        down.body,
        "no convention: τ positive downward"
    );
    assert_eq!(down.packages, ["tikz"], "plain TikZ");
    assert_eq!(down.libraries, ["arrows.meta", "babel"], "two libraries");
    for label in [
        "$C = 20$",
        "\\sigma_1 = 85$",
        "\\sigma_2 = -45$",
        "2\\theta_p = 22.6^\\circ",
    ] {
        assert!(down.body.contains(label), "the labels: {label}");
    }
}

#[test]
fn stress_elements_and_the_3d_state() {
    let none = json!({});
    let elements = |values: Value| count(&code(&none, &values), "% Stress element");
    assert_eq!(elements(json!({ "elements": "none" })), 0, "no elements");
    assert_eq!(elements(json!({})), 1, "the original");
    assert_eq!(
        elements(json!({ "elements": "rotated", "theta": 30 })),
        2,
        "original and rotated"
    );
    assert_eq!(
        elements(json!({ "elements": "rotated" })),
        1,
        "no rotation, no rotated element"
    );
    assert_eq!(
        elements(json!({ "elements": "all", "theta": 30 })),
        4,
        "all four"
    );
    assert!(
        code(&none, &json!({ "theta": 30 })).contains("$X'("),
        "the rotated state"
    );
    // σz between σ1 and σ2: the in-plane circle is the largest, so its top is both; one label there
    let between = code(&none, &json!({ "threeD": true, "sigmaZ": 0 }));
    assert!(between.contains("\\tau_{\\mathrm{abs}}"), "the 3D state");
    assert!(between.contains("$\\tau_{\\max} = \\tau_{\\mathrm{abs}} = 65$"));
    assert_eq!(
        count(&between, "\\tau_{\\m"),
        2,
        "σz between: one label for both"
    );
    let outside = code(&none, &json!({ "threeD": true, "sigmaZ": 100 }));
    assert!(
        outside.contains("$\\tau_{\\max} = 65$"),
        "σz outside: a label each"
    );
    assert!(
        outside.contains("$\\tau_{\\mathrm{abs}} = 72.5$"),
        "σz outside: a label each"
    );
    let circles = Regex::new(r"\\draw\[line width=[^\]]*\] \([^)]*\) circle").unwrap();
    assert_eq!(circles.find_iter(&between).count(), 3, "three circles");
}

#[test]
fn units_go_through_siunitx_when_the_drawing_says() {
    let none = json!({});
    // the element's stresses as \qty, the axis's unit as \unit; a drawing from before the switch
    // as it was
    let si = draw("mohr", &none, &json!({ "siUnits": true })).code;
    assert_eq!(si.packages, ["tikz", "siunitx"], "siunitx loaded");
    assert!(si.body.contains("{\\qty{80}{\\mega\\pascal}}"), "stresses");
    assert!(si.body.contains("{(\\unit{\\mega\\pascal})}"), "the unit");
    let down = code(&none, &none);
    assert!(
        down.contains("{$80$\\,MPa}") && down.contains("{(MPa)}"),
        "off: as typed"
    );
    assert!(
        code(&json!({ "siUnits": true }), &json!({ "unit": "ksi" })).contains("\\qty{80}{ksi}"),
        "an unknown unit literally"
    );
    // a pure hydrostatic state: a point, nothing to divide by zero
    let point = code(
        &none,
        &json!({ "sigmaX": 10, "sigmaY": 10, "tauXY": 0, "elements": "all" }),
    );
    assert!(
        !point.contains("NaN") && !point.contains("Infinity"),
        "a point circle"
    );
    // a % in the unit is written \%
    assert!(
        code(&none, &json!({ "unit": "%" })).contains("{$80$\\,\\%}"),
        "a % unit escaped"
    );
}

#[test]
fn labels_keep_clear_of_the_circle_and_each_other() {
    // small shear (Y was over σ2 and the diameter struck 2θp), pure shear (Y over τmax on the τ
    // axis, C crossed by it), the default (C crossed by the diameter)
    for (what, values) in [
        (
            "small shear",
            json!({ "sigmaX": 80, "sigmaY": -40, "tauXY": 5 }),
        ),
        (
            "pure shear",
            json!({ "sigmaX": 0, "sigmaY": 0, "tauXY": 50 }),
        ),
        ("the default", json!({})),
        ("rotated", json!({ "theta": 30 })),
        ("3D", json!({ "threeD": true, "sigmaZ": 100 })),
        ("τ up", json!({ "sigmaX": -20, "sigmaY": 60, "tauXY": -30 })),
    ] {
        for shear in ["down", "up"] {
            let drawn = draw("mohr", &values, &json!({ "mohrShear": shear }));
            clear(&drawn, &format!("{what}, τ {shear}: no label touches"));
        }
    }
}

#[test]
fn sigma_z_and_the_names() {
    let mohr = preset_for("mohr").unwrap();
    // σz is asked for only with the three-dimensional state, as its switch says
    let shown = |more: Value| {
        let values = mohr.values.with(&more);
        mohr.fields
            .iter()
            .filter(|f| f.is_shown(&values))
            .any(|f| f.key == "sigmaZ")
    };
    assert!(
        !shown(json!({})) && shown(json!({ "threeD": true })),
        "σz with the 3D switch only"
    );

    // the points' names (2.6): as before unless changed, which makes the drawing file version 5
    let none = json!({});
    let named = code(&none, &json!({ "xName": "A", "yName": "B", "cName": "O" }));
    assert!(named.contains("$A(80, 25)$") && named.contains("$B(-40, -25)$"));
    assert!(named.contains("$O = 20$"), "X, Y and C renamed");
    assert!(
        !Regex::new(r"\$[XY]\(").unwrap().is_match(&named),
        "X, Y and C renamed"
    );
    let rotated = code(&none, &json!({ "theta": 30, "xName": "A", "yName": "" }));
    assert!(
        rotated.contains("$A'("),
        "the rotated point takes the prime"
    );
    assert!(
        !Regex::new(r"\$-?[0-9.]+, -?[0-9.]+\)\$|\$B|\$Y")
            .unwrap()
            .is_match(&rotated),
        "an empty name, no label"
    );
    let own = Value::Object(mohr.values.0.clone());
    assert!(!mohr.needs_version5(&own));
    assert!(mohr.needs_version5(&Value::Object(mohr.values.with(&json!({ "cName": "O" })).0)));
    assert!(
        !mohr.needs_version5(&json!({ "sigmaX": 1 })),
        "version 5 only with a name of its own"
    );
}

#[test]
fn a_typed_stress_keeps_its_figures() {
    let typed = json!({ "sigmaX": 123_456, "sigmaY": 1234, "tauXY": 0.12345 });
    let code = code(&json!({}), &typed);
    assert!(code.contains("(123456, 0.12345)"), "{code}");
    assert!(code.contains("(1234, -0.12345)"), "{code}");
}
