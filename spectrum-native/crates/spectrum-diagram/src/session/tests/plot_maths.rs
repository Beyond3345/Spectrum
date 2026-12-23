//! What a plot's formulas, fits, shading and legend come out as, on the canvas and through pdfLaTeX
//! (B-261 to B-266).

use super::hand_edits::{drawn, page, plot, typed};
use super::*;
use crate::scene::Shape;
use crate::studios::plots::eval::{Expression, Variables};
use serde_json::json;

/// A plot with these axes, series and annotations.
fn with(mut model: Value) -> Session {
    model["grid"] = json!("major");
    drawn(DiagramLanguage::Tikz, Some("pgfplots"), &json!({}), &model)
}

fn item<'a>(scene: &'a Scene, id: &str) -> &'a crate::scene::Item {
    let ids: Vec<&str> = scene.items.iter().map(|i| i.id.as_str()).collect();
    (scene.items.iter().find(|i| i.id == id)).unwrap_or_else(|| panic!("no {id} in {ids:?}"))
}

fn line(scene: &Scene, id: &str) -> Vec<Pt> {
    let shapes = &item(scene, id).shapes;
    let points = shapes.iter().find_map(|s| match s {
        Shape::Line { points, .. } => Some(points.clone()),
        _ => None,
    });
    points.unwrap()
}

fn lines_of<'a>(session: &'a Session, part: &str) -> Vec<&'a str> {
    session
        .code()
        .lines()
        .filter(|l| l.contains(part))
        .collect()
}

/// diagram-b-12
#[test]
fn a_fit_through_small_x_values_is_drawn() {
    let fit = |points: &str| {
        plot(&json!([
            { "id": "p", "source": "points", "points": points },
            { "id": "f", "source": "fit", "of": "p", "from": "", "to": "" }
        ]))
    };
    let small = fit("4e-7, 2.1\n5e-7, 3\n6e-7, 3.9\n7e-7, 5");
    assert_eq!(line(&small.scene(), "f").len(), 2);
    assert_eq!(lines_of(&small, "y = ").len(), 1, "{}", small.code());
    let nano = fit("1, 2e-9\n2, 3e-9\n3, 4e-9");
    let legend = r"$y = 1 \times 10^{-9} + 1 \times 10^{-9}x$";
    assert_eq!(lines_of(&nano, legend).len(), 1, "{}", nano.code());
    let one = fit("0, 2\n1, 3\n2, 4");
    assert_eq!(lines_of(&one, "$y = 2 + x$").len(), 1, "{}", one.code());
    // one x has no line through it
    assert_eq!(
        lines_of(&fit("2e-7, 1\n2e-7, 3"), "y = "),
        Vec::<&str>::new()
    );
    for session in [small, nano, one] {
        let _ = page(session.code());
    }
}

/// diagram-b-13
#[test]
fn tangents_secants_and_fits_follow_a_log_axis() {
    for (xmode, ymode) in [("log", "log"), ("log", ""), ("", "log")] {
        let session = with(json!({
            "xmode": xmode, "ymode": ymode,
            "series": [
                { "id": "s1", "expr": "x^2", "from": "1", "to": "100" },
                { "id": "p", "source": "points", "points": "1, 3\n10, 15\n100, 230" },
                { "id": "f", "source": "fit", "of": "p", "from": "", "to": "" }
            ],
            "annotations": [
                { "id": "t", "kind": "tangent", "series": "s1", "at": "10" },
                { "id": "c", "kind": "secant", "series": "s1", "at": "10", "to": "50" }
            ]
        }));
        let _ = page(session.code());
        if xmode == "log" {
            assert_eq!(
                lines_of(&session, "domain=1:34.75").len(),
                1,
                "{}",
                session.code()
            );
        }
        assert_eq!(
            lines_of(&session, "samples=50").len(),
            3,
            "{}",
            session.code()
        );
        // a straight line is a curve there
        let bent = line(&session.scene(), "f");
        // less where a log y axis has no place for it
        assert!(bent.len() > 40, "{}", bent.len());
        // and stays the fit's and the annotations' when the code is typed over
        let mut session = session;
        typed(&mut session, "samples=100", "samples=120");
        let model = session.drawing().unwrap().model();
        assert_eq!(model["series"].as_array().unwrap().len(), 3);
        assert_eq!(model["series"][0]["samples"], 120.);
    }
    // nothing at or left of 0 has a place on it
    let off = with(json!({
        "xmode": "log",
        "series": [{ "id": "s1", "expr": "x^2", "from": "1", "to": "100" }],
        "annotations": [{ "id": "t", "kind": "tangent", "series": "s1", "at": "-3" }]
    }));
    assert_eq!(lines_of(&off, r"\addplot").len(), 1);
    let _ = page(off.code());
}

/// diagram-b-14
#[test]
fn the_canvas_and_latex_read_the_same_formulas() {
    for (formula, at_2, code) in [
        ("log(x)", 2f64.ln(), "ln(x)"),
        ("X^2", 4., "x^2"),
        ("2x", 4., "2*x"),
        ("2x^2 + 3x", 14., "2*x^2 + 3*x"),
        ("x(x+1)", 6., "x*(x+1)"),
        ("(x+1)(x-1)", 3., "(x+1)*(x-1)"),
        ("2sin(x)", 2. * 2f64.sin(), "2*sin(x)"),
        ("2e3x", 4000., "2e3*x"),
        ("x!", 2., "x!"),
        ("sign(-x)", -1., "sign(-x)"),
        ("int(x+0.7)", 2., "int(x+0.7)"),
        ("x>2 ? 1 : 5", 5., "x>2 ? 1 : 5"),
        ("ifthenelse(x>=2, 3, 4)", 3., "ifthenelse(x>=2, 3, 4)"),
        ("x!=2 || x==2 && x<1", 0., "x!=2 || x==2 && x<1"),
        ("csc(x)", 1. / 2f64.sin(), "cosec(x)"),
    ] {
        let value = Expression::parse(formula)
            .unwrap_or_else(|| panic!("{formula} isn't read"))
            .evaluate(Variables {
                x: 2.,
                ..Variables::default()
            });
        assert!((value.unwrap() - at_2).abs() < 1e-9, "{formula}: {value:?}");
        let session = plot(&json!([{ "id": "s1", "expr": formula, "from": "1", "to": "3" }]));
        assert_eq!(
            lines_of(&session, &format!("{{{code}}}")).len(),
            1,
            "{}",
            session.code()
        );
        assert!(line(&session.scene(), "s1").len() > 1);
        let _ = page(session.code());
    }
    for text in [
        "sin x",
        "x y",
        "2 3",
        "x2",
        "(x)2",
        "x ? 1",
        "ifthenelse(x,1)",
    ] {
        assert!(Expression::parse(text).is_none(), "{text}");
    }
    // a limit and an annotated curve are written the same way
    let session = with(json!({
        "xmax": "2pi",
        "xticks": "0; pi; 2pi",
        "series": [{ "id": "s1", "expr": "2X", "from": "0", "to": "2pi" }],
        "annotations": [{ "id": "t", "kind": "point", "series": "s1", "at": "1" }]
    }));
    let code = session.code();
    for part in ["xmax={2*pi}", "xtick={0,pi,2*pi}", r"spxfa(\x)=2*\x;"] {
        assert!(!lines_of(&session, part).is_empty(), "{part}:\n{code}");
    }
    let _ = page(code);
}

/// diagram-b-14
#[test]
fn a_formula_that_cannot_be_read_says_so() {
    let mut session = plot(&json!([{ "id": "s1", "expr": "2x", "from": "1", "to": "3" }]));
    let said = |session: &Session| {
        let (studio, drawing) = (session.studio().unwrap(), session.drawing().unwrap());
        let hint = studio.hint(drawing, &["s1".into()], "expr").note;
        (hint, studio.status(drawing).unwrap_or_default())
    };
    assert_eq!(said(&session), (String::new(), String::new()));
    let sin = FieldValue::Text("sin x".into());
    assert!(session.set_field(&["s1".into()], "expr", &sin));
    let (hint, status) = said(&session);
    assert!(
        hint.contains("sin x") && hint == status,
        "{hint} / {status}"
    );
}

/// diagram-b-15
#[test]
fn small_data_and_bars_on_a_log_axis_show_on_the_canvas() {
    let small = plot(
        &json!([{ "id": "s1", "source": "points", "points": "0, 1e-9\n0.002, 3e-9\n0.004, 2e-9" }]),
    );
    let scene = small.scene();
    let points = line(&scene, "s1");
    assert!((points[0].y - points[1].y).abs() > 3.);
    let ticks: Vec<&str> = (item(&scene, "axis").shapes.iter())
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        ticks.contains(&"0.004") && ticks.contains(&"3e-9"),
        "{ticks:?}"
    );
    for look in ["bars", "stem"] {
        let mut series =
            json!({ "id": "s1", "source": "points", "points": "1, 10\n2, 100\n3, 1000" });
        series[look] = json!(true);
        let session = with(json!({ "ymode": "log", "series": [series] }));
        let tall = |shape: &Shape| match shape {
            Shape::Rect { rect, .. } => rect.h > 1.,
            Shape::Line { points, .. } => {
                points.len() == 2 && (points[0].y - points[1].y).abs() > 1.
            }
            _ => false,
        };
        let scene = session.scene();
        let standing = item(&scene, "s1").shapes.iter().filter(|s| tall(s)).count();
        assert_eq!(standing, 2, "{look}: the lowest is at the foot of the axis");
    }
}

/// diagram-b-16
#[test]
fn an_area_across_the_pieces_of_a_curve_is_shaded_under_each() {
    let area = |at: &str, to: &str| {
        with(json!({
            "series": [{ "id": "s1", "source": "piecewise", "pieces": [
                { "expr": "-x", "from": "-2", "to": "0" },
                { "expr": "x^2", "from": "0", "to": "2" }
            ] }],
            "annotations": [{ "id": "a", "kind": "area", "series": "s1", "at": at, "to": to }]
        }))
    };
    for (at, to, clips) in [
        ("0.2", "1.5", &["{domain=0.2:1.5}"][..]),
        ("-1", "1.5", &["{domain=-1:0}", "{domain=0:1.5}"]),
        ("", "", &["{domain=-2:0}", "{domain=0:2}"]),
    ] {
        let session = area(at, to);
        let fills = lines_of(&session, "fill between[");
        assert_eq!(fills.len(), clips.len(), "{}", session.code());
        for (fill, clip) in fills.iter().zip(clips) {
            assert!(fill.contains(clip), "{fill}");
            let path = fill.split("of=").nth(1).unwrap().split(' ').next().unwrap();
            assert_eq!(
                lines_of(&session, &format!("name path={path}]")).len(),
                1,
                "{path}"
            );
        }
        let _ = page(session.code());
    }
}

/// diagram-b-17
#[test]
fn a_legend_below_compiles_when_its_last_series_has_none() {
    let session = with(json!({
        "legendPos": "below",
        "series": [
            { "id": "s1", "expr": "x", "legend": "" },
            { "id": "s2", "expr": "x^2", "legend": "two" },
            { "id": "s3", "expr": "x^3", "legend": "" }
        ]
    }));
    assert_eq!(
        lines_of(&session, r"\legend{,{two}}").len(),
        1,
        "{}",
        session.code()
    );
    let _ = page(session.code());
}
