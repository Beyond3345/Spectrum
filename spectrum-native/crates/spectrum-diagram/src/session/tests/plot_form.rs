//! The plot form (B-101, B-326, B-327): every field written and kept, each kind built from nothing
//! with no code, and a group's panels.

use super::hand_edits::{drawn, page, plot};
use super::*;
use crate::studio::{Field, FieldKind, Inspector};
use crate::studios::plots::model::PlotModel;
use serde_json::json;

fn model(session: &Session) -> PlotModel {
    serde_json::from_value(session.drawing().unwrap().model().clone()).unwrap()
}

fn shown(session: &Session, id: &str) -> Inspector {
    let (studio, drawing) = (session.studio().unwrap(), session.drawing().unwrap());
    studio.inspector(drawing, &[id.to_owned()]).unwrap()
}

fn value(session: &Session, id: &str, field: &str) -> Option<String> {
    let fields = shown(session, id).fields;
    fields
        .into_iter()
        .find(|f| f.id == field)
        .map(|f| f.value.text())
}

/// A field set as the inspector sets it: a switch as a switch, the rest as text.
fn fill(session: &mut Session, id: &str, field: &str, text: &str) {
    let to = match text {
        "on" | "off" => FieldValue::On(text == "on"),
        _ => FieldValue::Text(text.into()),
    };
    assert!(
        session.set_field(&[id.to_owned()], field, &to),
        "{field} = {text} was refused; {id} shows {:#?}",
        shown(session, id).fields
    );
}

fn add(session: &mut Session, what: &str) -> String {
    session.run(&[], what).unwrap().remove(0)
}

/// Each kind of series: its fields with a value, and what the code then says.
type Form = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static [&'static str],
);

const FORMS: [Form; 13] = [
    (
        "function",
        &[
            ("expr", "tan(x)"),
            ("from", "-pi"),
            ("to", "pi"),
            ("samples", "120"),
            ("legend", "$\\tan x$"),
            ("breaks", "on"),
            ("line", "dashed"),
            ("marks", "on"),
            ("mark", "square*"),
            ("stem", "on"),
            ("colour", "blue!50"),
        ],
        &[
            "domain={-pi}:{pi}",
            "samples=120",
            "restrict y to domain",
            "dashed",
            "mark=square*",
            "ycomb",
            "color=blue!50",
            "{tan(x)}",
            "$\\tan x$",
        ],
    ),
    (
        "points",
        &[
            ("points", "0, 1, 0.2\n1, 3 = top\n2, 2\n3, 5"),
            ("smooth", "on"),
            ("line", "dashdotted"),
            ("marks", "on"),
            ("mark", "o"),
            ("legend", "Test"),
            ("colour", "#1f4e9c"),
        ],
        &[
            "error bars",
            "[top]",
            "mark indices",
            "dashdotted",
            "mark=o",
        ],
    ),
    (
        "points",
        &[("points", "1, 2\n2, 3"), ("line", "none"), ("bars", "on")],
        &["ybar", "only marks"],
    ),
    (
        "fit",
        &[
            ("of", "p"),
            ("origin", "on"),
            ("from", "0"),
            ("to", "4"),
            ("line", "dotted"),
        ],
        &["domain=0:4", "*x}", "dotted", "$y = 1.7x$"],
    ),
    (
        "data",
        &[
            ("file", "data.csv"),
            ("x", "t"),
            ("y", "v"),
            ("sep", "semicolon"),
            ("yerr", "e"),
            ("bars", "on"),
        ],
        &[
            "x={t}",
            "y={v}",
            "y error={e}",
            "col sep=semicolon",
            "ybar",
            "{data.csv}",
        ],
    ),
    (
        "parametric",
        &[
            ("exprX", "2*cos(t)"),
            ("expr", "3*sin(t)"),
            ("from", "0"),
            ("to", "pi"),
            ("samples", "60"),
        ],
        &["variable=t", "{2*cos(t)}", "{3*sin(t)}", "samples=60"],
    ),
    (
        "polar",
        &[("expr", "2+sin(t)"), ("from", "0"), ("to", "2*pi")],
        &["(2+sin(t))*cos(t)"],
    ),
    (
        "piecewise",
        &[
            ("pieces", "-x, -2, 0\nmax(x, x^2), 0, 2"),
            ("samples", "30"),
            ("legend", "$f$"),
        ],
        &[
            "{-x}",
            "domain=-2:0",
            "{max(x, x^2)}",
            "domain=0:2",
            "samples=30",
        ],
    ),
    (
        "signal",
        &[
            ("signal", "pulse"),
            ("amplitude", "5"),
            ("period", "2"),
            ("duty", "0.25"),
            ("from", "0"),
            ("to", "8"),
        ],
        &["(0,5)", "(0.5,0)"],
    ),
    (
        "signal",
        &[("signal", "sine"), ("samples", "80"), ("amplitude", "2")],
        &["2*sin(2*pi*x/", "samples=80"],
    ),
    (
        "quiver",
        &[
            ("exprX", "1"),
            ("expr", "x+y"),
            ("from", "-1"),
            ("to", "1"),
            ("samples", "9"),
            ("normalise", "off"),
        ],
        &["quiver={u={1}, v={x+y}}", "y domain=-1:1", "samples=9"],
    ),
    (
        "surface",
        &[
            ("expr", "x*y"),
            ("from", "-1"),
            ("to", "1"),
            ("yFrom", "0"),
            ("yTo", "3"),
            ("samples", "12"),
        ],
        &["surf", "y domain=0:3", "{x*y}", "samples=12"],
    ),
    (
        "histogram",
        &[("points", "1 2 2 3 3 3"), ("bins", "3"), ("colour", "teal")],
        // the fill is a tint of the colour, so it comes after it
        &["color=teal, no markers, ybar interval, fill=.!30"],
    ),
];

/// A plot with one series of the kind, made and filled in by the form alone.
fn built(kind: &str, fields: &[(&str, &str)]) -> (Session, String) {
    let mut session = plot(&json!([{ "id": "p", "source": "points", "points": "1, 2\n3, 5" }]));
    let id = add(&mut session, "add-series");
    fill(&mut session, &id, "kind", kind);
    for (field, text) in fields {
        fill(&mut session, &id, field, text);
    }
    (session, id)
}

#[test]
fn every_series_field_is_written_and_reads_back() {
    for (kind, fields, code) in FORMS {
        let (mut session, id) = built(kind, fields);
        for part in code {
            assert!(
                session.code().contains(part),
                "{kind}: {part} isn't in\n{}",
                session.code()
            );
        }
        let kept = |session: &Session, how: &str| {
            for (field, text) in fields {
                let now = value(session, &id, field);
                let text = match *text {
                    "on" => "true",
                    "off" => "false",
                    text => text,
                };
                assert_eq!(now.as_deref(), Some(text), "{kind} {field}, {how}");
            }
        };
        kept(&session, "as set");
        // the file opened again
        let again = Session::open(
            &session.file_text(),
            DiagramLanguage::Tikz,
            &built_in(),
            CodeContext::default(),
        );
        assert!(!again.edited_by_hand(), "{kind}");
        kept(&again, "opened again");
        // and read back from the code, with something else in it typed over
        let typed = session.code().replacen("xlabel={$x$}", "xlabel={$z$}", 1);
        session.type_code(&typed);
        assert!(session.reparse());
        assert_eq!(model(&session).xlabel, "$z$");
        kept(&session, "read from the code");
    }
}

const AXES: [(&str, &str, &str); 22] = [
    ("title", "Load", "title={Load}"),
    ("xlabel", "Time (s)", "xlabel={Time"),
    ("ylabel", "$y$ (m)", "ylabel={$y$"),
    ("xmin", "0.1", "xmin=0.1"),
    ("xmax", "2*pi", "xmax={2*pi}"),
    ("ymin", "1", "ymin=1"),
    ("ymax", "100", "ymax=100"),
    ("legendPos", "below", "legend columns=-1"),
    ("xmode", "log", "xmode=log"),
    ("grid", "both", "grid=both"),
    ("width", "9", "width=9cm"),
    ("height", "6.5", "height=6.5cm"),
    ("equal", "on", "axis equal image"),
    ("xReverse", "on", "x dir=reverse"),
    ("bw", "on", "black white"),
    ("axes", "sketch", "axis lines=middle"),
    ("ymode", "log", "ymode=log"),
    ("xticks", "1; pi = $\\pi$", "xtick={1,pi}"),
    ("yticks", "10", "ytick={10}"),
    ("tickDecimals", "2", "precision=2"),
    ("tickPlain", "on", "log ticks with fixed point"),
    ("tickComma", "on", "use comma"),
];

#[test]
fn every_axes_field_is_written_and_reads_back() {
    let series = json!([{ "id": "s1", "expr": "x^2", "from": "0.1", "to": "6", "legend": "L" }]);
    let mut session = plot(&series);
    for (field, text, part) in AXES {
        fill(&mut session, "axis", field, text);
        assert!(
            session.code().contains(part),
            "{field}: {part} isn't in\n{}",
            session.code()
        );
    }
    fill(&mut session, "axis", "siUnits", "on");
    assert!(session.code().contains("\\unit{"), "{}", session.code());
    let _ = page(session.code());
    let again = Session::open(
        &session.file_text(),
        DiagramLanguage::Tikz,
        &built_in(),
        CodeContext::default(),
    );
    let typed = session.code().replacen("{Load}", "{Lead}", 1);
    session.type_code(&typed);
    assert!(session.reparse());
    assert_eq!(model(&session).title, "Lead");
    for session in [&again, &session] {
        for (field, text, _) in AXES.iter().skip(1) {
            let text = if *text == "on" { "true" } else { text };
            assert_eq!(
                value(session, "axis", field).as_deref(),
                Some(text),
                "{field}"
            );
        }
    }
    // with nothing selected they are the drawing's own
    assert!(session.set_style("grid", &FieldValue::Text("none".into())));
    assert!(!session.set_style("grid", &FieldValue::Text("dots".into())));
    assert_eq!(value(&session, "axis", "grid").as_deref(), Some("none"));
}

/// A field's other values: the other options of a menu, the other way of a switch.
fn others(field: &Field) -> Vec<FieldValue> {
    let text = |v: &str| FieldValue::Text(v.into());
    match &field.kind {
        FieldKind::Toggle => vec![FieldValue::On(field.value != FieldValue::On(true))],
        FieldKind::Choice(options) => {
            let now = field.value.text();
            let others = options.iter().filter(|(v, _)| *v != now);
            others.map(|(v, _)| text(v)).collect()
        }
        FieldKind::Colour(_) => vec![text("teal"), text("#1f4e9c"), text("blue!15")],
        _ => vec![text("1.5")],
    }
}

/// Each field of the axes and of each kind of annotation changes the code, one at a time, in a plot
/// that has a legend, a unit in a label and two curves.
#[test]
fn no_field_of_the_axes_or_an_annotation_does_nothing() {
    let start = || {
        let mut session = plot(&json!([
            { "id": "s1", "expr": "x^2", "from": "0.5", "to": "3", "legend": "L" },
            { "id": "s2", "expr": "x", "from": "0.5", "to": "3" },
        ]));
        fill(&mut session, "axis", "xlabel", "Time (s)");
        let id = add(&mut session, "add-annotation");
        (session, id)
    };
    let mut idle = Vec::new();
    let mut check = |id: &str, make: &dyn Fn() -> Session| {
        for field in shown(&make(), id).fields {
            for value in others(&field) {
                let mut session = make();
                let before = session.code().to_owned();
                let set = session.set_field(&[id.to_owned()], &field.id, &value);
                if !set || session.code() == before {
                    idle.push(format!("{id} {} = {}", field.id, value.text()));
                }
            }
        }
    };
    check("axis", &|| start().0);
    let (_, id) = start();
    for kind in ["point", "tangent", "secant", "line", "area", "label"] {
        let make = || {
            let mut session = start().0;
            if kind != "point" {
                fill(&mut session, &id, "kind", kind);
            }
            let at = if kind == "line" { "2" } else { "1" };
            fill(&mut session, &id, "at", at);
            if matches!(kind, "point" | "label") {
                fill(&mut session, &id, "text", "$P$");
            }
            session
        };
        let _ = page(make().code());
        check(&id, &make);
    }
    assert!(idle.is_empty(), "these do nothing: {idle:#?}");
}

/// "Major and minor lines" prints the page of "Major lines" on linear axes, which have no minor ticks.
#[test]
fn minor_lines_are_offered_where_there_are_minor_ticks() {
    let mut session = plot(&json!([{ "id": "s1", "expr": "x", "from": "1", "to": "3" }]));
    let both = FieldValue::Text("both".into());
    assert!(!session.set_style("grid", &both));
    fill(&mut session, "axis", "xmode", "log");
    assert!(session.set_style("grid", &both));
    // one that has them keeps them in the menu
    fill(&mut session, "axis", "xmode", "");
    assert_eq!(value(&session, "axis", "grid").as_deref(), Some("both"));
}

/// A log axis that a series starts at 0 on doesn't compile, and the form says why.
#[test]
fn a_log_axis_says_where_a_series_can_start() {
    let mut session = plot(&json!([{ "id": "s1", "expr": "x^2", "from": "-2", "to": "2" }]));
    let note = |session: &Session| {
        let (studio, drawing) = (session.studio().unwrap(), session.drawing().unwrap());
        studio.hint(drawing, &[], "xmode").note
    };
    assert_eq!(note(&session), "");
    fill(&mut session, "axis", "xmode", "log");
    assert!(note(&session).contains("above 0"), "{}", note(&session));
    fill(&mut session, "s1", "from", "0.1");
    assert_eq!(note(&session), "");
    let _ = page(session.code());
}

/// Each kind alone, each with its defaults and with its fields filled in, compiled where TeX is.
#[test]
fn a_plot_of_each_kind_built_by_the_form_compiles() {
    for (kind, fields, _) in FORMS {
        for fields in [&[][..], fields] {
            if kind == "data" && fields.is_empty() {
                // draws nothing until its file is picked
                continue;
            }
            let (mut session, id) = built(kind, fields);
            // alone, but for a fit's points
            if kind != "fit" {
                assert!(session.remove(&["p".into()]));
            }
            let added = session.run(&[id], "add-annotation").unwrap();
            assert!(
                session.code().contains("\\addplot"),
                "{kind}: {}",
                session.code()
            );
            let _ = page(session.code());
            assert!(session.remove(&added), "{kind}");
        }
    }
}

#[test]
fn another_kind_keeps_what_was_typed_in_the_fields_both_have() {
    let mut session = plot(&json!([{ "id": "s1" }]));
    let id = "s1";
    let is = |session: &Session, field: &str, text: &str| {
        assert_eq!(value(session, id, field).as_deref(), Some(text), "{field}");
    };
    // untouched, a field takes the new kind's default
    fill(&mut session, id, "kind", "parametric");
    is(&session, "expr", "sin(t)");
    is(&session, "to", "2*pi");
    fill(&mut session, id, "kind", "function");
    is(&session, "expr", "x^2");
    for (field, text) in [
        ("expr", "exp(x)*x"),
        ("from", "0"),
        ("to", "5"),
        ("samples", "40"),
        ("legend", "Growth"),
        ("line", "dashed"),
        ("colour", "teal"),
    ] {
        fill(&mut session, id, field, text);
    }
    fill(&mut session, id, "kind", "polar");
    is(&session, "expr", "exp(t)*t");
    is(&session, "to", "5");
    is(&session, "samples", "40");
    // a field counts its arrows a side: 40 points is not 40 arrows
    fill(&mut session, id, "kind", "quiver");
    is(&session, "expr", "exp(x)*x");
    is(&session, "samples", "15");
    // through a kind with no formula, and back
    fill(&mut session, id, "kind", "points");
    fill(&mut session, id, "points", "1, 2\n3, 4");
    fill(&mut session, id, "kind", "histogram");
    is(&session, "points", "1, 2\n3, 4");
    fill(&mut session, id, "kind", "function");
    is(&session, "expr", "exp(x)*x");
    is(&session, "from", "0");
    for (field, text) in [("legend", "Growth"), ("line", "dashed"), ("colour", "teal")] {
        is(&session, field, text);
    }
}

#[test]
fn a_series_goes_with_what_hangs_on_it() {
    let mut session = plot(&json!([
        { "id": "s1", "expr": "x" },
        { "id": "s2", "source": "points", "points": "1, 2\n3, 4" }
    ]));
    let point = add(&mut session, "add-annotation");
    let fit = add(&mut session, "add-series");
    fill(&mut session, &fit, "kind", "fit");
    assert_eq!(value(&session, &fit, "of").as_deref(), Some("s2"));
    assert!(session.remove(&["s1".into(), "s2".into()]));
    let left = model(&session);
    assert!(left.annotations.iter().all(|a| a.id != point));
    assert_eq!(left.series.len(), 1);
    assert_eq!(left.series[0].of, "");
    assert!(session.remove(&[fit]));
    // an empty plot can be added to, up to the nine a plot writes
    for _ in 0..9 {
        add(&mut session, "add-series");
    }
    assert!(session.run(&[], "add-series").is_none());
}

/// B-327: the plot around a group's panels isn't drawn, and nothing on the canvas changes it.
#[test]
fn a_groups_fields_and_tools_act_on_its_panels() {
    let mut session = drawn(
        DiagramLanguage::Tikz,
        Some("pgfplots"),
        &json!({}),
        &json!({ "panels": [
            { "series": [{ "id": "s1", "expr": "x" }] },
            { "series": [{ "id": "s1", "expr": "x^2" }] },
        ] }),
    );
    let outer = |session: &Session| PlotModel {
        panels: Vec::new(),
        group_columns: None,
        ..model(session)
    };
    let before = outer(&session);
    let studio = session.studio().unwrap().clone();
    // the group's own fields are its columns; the panels have the rest
    let own = studio.style_fields(session.drawing().unwrap());
    let own: Vec<&str> = own.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(own, ["groupColumns", "siUnits"]);
    assert!(!session.set_style("title", &FieldValue::Text("T".into())));
    assert!(session.set_style("groupColumns", &FieldValue::Number(1.)));
    assert!(session.code().contains("group size=1 by"));
    // every item on the canvas is a panel's, and no two share an id
    let scene = session.scene();
    let mut ids: Vec<&str> = scene.items.iter().map(|i| i.id.as_str()).collect();
    assert!(ids.iter().all(|id| id.starts_with('p')), "{ids:?}");
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count);
    for id in ids {
        assert!(
            studio
                .inspector(session.drawing().unwrap(), &[id.into()])
                .is_some()
        );
    }
    fill(&mut session, "p1-axis", "title", "Second");
    let first = model(&session).panels[1].series[0].id.clone();
    fill(&mut session, &format!("p1-{first}"), "colour", "teal");
    let added = session.run(&["p1-axis".into()], "add-series").unwrap();
    assert!(added[0].starts_with("p1-"));
    // a guide dropped in the second panel is the second panel's
    let frame = session.scene().item("p1-axis").unwrap().bounds;
    let ids = session
        .gesture(&Gesture::Place {
            tool: "line".into(),
            at: frame.centre(),
        })
        .unwrap();
    assert!(ids[0].starts_with("p1-a"), "{ids:?}");
    let now = model(&session);
    assert_eq!(now.panels[1].title, "Second");
    assert_eq!(now.panels[1].series[0].colour, "teal");
    assert_eq!(outer(&session), before, "the plot around them changed");
    assert_ne!(now.panels[0].title, "Second");
    let guides = now.panels[1].annotations.len();
    assert!(session.remove(&ids));
    assert_eq!(model(&session).panels[1].annotations.len(), guides - 1);
    let _ = page(session.code());
}
