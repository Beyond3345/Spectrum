#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    reason = "exact parity and fixtures"
)]

use std::f64::consts::{E, PI};

use serde::Deserialize;

use super::code::{fit_equation, least_squares, points_of, to_pgfplots, to_typst, waveform_points};
use super::eval::{Expression, Variables, evaluate};
use super::import::{
    Cell, ImportError, Separator, TableFormat, columns_of, is_semicolon_csv, separator_of,
    tables_in,
};
use super::model::{Annotation, AnnotationKind, MAX_SERIES, PlotModel, Series, Source};
use super::{parse, starters};

fn plot_studios() -> crate::studio::Studios {
    crate::studio::Studios::new(vec![std::sync::Arc::new(super::Plots::default())])
}

fn plot_model(session: &crate::session::Session) -> PlotModel {
    serde_json::from_value(session.drawing().unwrap().model().clone()).unwrap()
}

fn annotation(model: &PlotModel, id: &str) -> Annotation {
    model
        .annotations
        .iter()
        .find(|a| a.id == id)
        .unwrap()
        .clone()
}

#[derive(Deserialize)]
struct Oracle {
    model: PlotModel,
    style: serde_json::Value,
    output: OracleCode,
}

#[derive(Deserialize)]
struct OracleCode {
    body: String,
    packages: Vec<String>,
    libraries: Vec<String>,
}

fn oracle() -> Vec<Oracle> {
    // plotCode calls made by pgfplots.check.ts and the starters, evaluated with the unmodified
    // 2.8.1 writer. Keep the expected TeX independent of the Rust implementation.
    serde_json::from_str(include_str!("fixtures/pgfplots.json")).unwrap()
}

#[test]
fn latex_matches_the_2_8_1_checks() {
    for (index, case) in oracle().into_iter().enumerate() {
        let code = to_pgfplots(&case.model, case.style["siUnits"] == true, &[]);
        assert_eq!(code.body, case.output.body, "case {index}");
        assert_eq!(code.packages, case.output.packages, "case {index}");
        assert_eq!(code.libraries, case.output.libraries, "case {index}");
    }
}

fn starter_models() -> [PlotModel; 9] {
    [
        starters::normal_curve(),
        starters::bode_magnitude(),
        starters::damped_oscillation(),
        starters::polar_rose(),
        starters::lissajous(),
        starters::conics(),
        starters::phase_portrait(),
        starters::stress_strain(),
        starters::grading_curve(),
    ]
}

#[test]
fn starter_models_match_the_oracle_and_round_trip() {
    let reference = oracle();
    for model in starter_models() {
        assert!(reference.iter().any(|case| case.model == model));
        assert!(model.needs_version_5());
        let tex = to_pgfplots(&model, false, &[]);
        let read = parse::pgfplots(&tex.body, Some(&model)).unwrap();
        assert_eq!(read.model, model);
        assert_eq!(read.raw, Vec::new());
        let lilaq = to_typst(&model, &[]).unwrap();
        let read = parse::typst(&lilaq.body, Some(&model)).unwrap();
        assert_eq!(read.model, model);
        assert_eq!(read.raw, Vec::new());
    }
}

#[test]
fn arithmetic_and_sampling_are_safe() {
    for (expr, x, expected) in [
        ("pi/2", 0., PI / 2.),
        ("-x^2", 3., -9.),
        ("2^-1", 0., 0.5),
        ("2*sin(x)+e", 0., E),
        ("max(1, 2*x)", 3., 6.),
        ("1e-3*4", 0., 0.004),
        ("2^3^2", 0., 512.),
        ("pow(2,3) + log(e)", 0., 9.),
    ] {
        assert_eq!(evaluate(expr, x), Some(expected));
    }
    for expr in [
        "foo(1)",
        "constructor(1)",
        "1+",
        "(1",
        "x y",
        r"\input{x}",
        "sin(1,2)",
        "sqrt(-1)",
        "1/0",
    ] {
        assert_eq!(evaluate(expr, 0.), None, "{expr}");
    }
    assert!(Expression::parse(&"-".repeat(400)).is_none());
    let expr = Expression::parse("1/x").unwrap();
    assert_eq!(
        expr.sample(-1., 1., 3),
        [(-1., Some(-1.)), (0., None), (1., Some(1.))]
    );
    assert_eq!(expr.sample(3., 1., 3).last(), Some(&(1., Some(1.))));
    assert_eq!(expr.sample(f64::NAN, 1., 3), []);
    let expr = Expression::parse("x*y+cos(t)").unwrap();
    assert_eq!(
        expr.evaluate(Variables {
            x: 2.,
            y: 3.,
            t: 0.
        }),
        Some(7.)
    );
    assert!(Expression::constant("x+1").is_none());
}

#[test]
fn legacy_point_fit_and_waveform_helpers() {
    let points = points_of("1, 2\n3 4 0.5 = $P$; oops\n5,6,= 10%");
    assert_eq!(points.len(), 3);
    assert_eq!(
        (
            points[1].x,
            points[1].y,
            points[1].error,
            points[1].label.as_str()
        ),
        (3., 4., Some(0.5), "$P$")
    );
    let ac = points_of("24, 120\n26, 135\n28, 155\n30, 170\n32, 190");
    assert_eq!(least_squares(&ac, false), Some((-91., 8.75)));
    let delivery = least_squares(&points_of("2, 38\n4, 49\n6, 63\n8, 74\n10, 86"), false).unwrap();
    assert!((delivery.0 - 25.7).abs() < 1e-9 && (delivery.1 - 6.05).abs() < 1e-9);
    assert_eq!(
        least_squares(&points_of("1, 2\n2, 3.5\n3, 3\n4, 4.5"), true),
        Some((0., 1.2))
    );
    assert!(least_squares(&points_of("2, 1\n2, 3"), false).is_none());
    let model = oracle()
        .into_iter()
        .find(|case| {
            case.model
                .series
                .iter()
                .any(|s| s.source == Source::Fit && s.origin && s.of == "p")
        })
        .unwrap()
        .model;
    assert_eq!(
        fit_equation(&model.series[1], &model, 4, true).as_deref(),
        Some("5.533x")
    );
    let wave = |signal: &str, period: &str| {
        waveform_points(&Series {
            signal: signal.into(),
            period: period.into(),
            duty: "0.25".into(),
            from: "0".into(),
            to: "4".into(),
            ..Series::default()
        })
    };
    assert_eq!(
        wave("triangle", "4"),
        [[0., 0.], [1., 1.], [3., -1.], [4., 0.]]
    );
    assert_eq!(
        wave("sawtooth", "4"),
        [[0., 0.], [2., 1.], [2., -1.], [4., 0.]]
    );
    assert_eq!(wave("pulse", "4"), [[0., 1.], [1., 1.], [1., 0.], [4., 0.]]);
    assert_eq!(wave("step", "1"), [[0., 0.], [1., 0.], [1., 1.], [4., 1.]]);
    assert_eq!(
        wave("square", "4"),
        [[0., 1.], [2., 1.], [2., -1.], [4., -1.]]
    );
}

#[test]
fn legacy_model_source_and_expanded_options() {
    let blank = PlotModel::default();
    assert!(!blank.is_newer());
    assert!(!blank.needs_version_5());
    assert!(!blank.options_expanded());
    assert!(!blank.series[0].options_expanded());
    let typed = Series::new("s9").with_source(Source::Points);
    assert!(typed.marks);
    assert!(!typed.options_expanded());
    for kind in [
        Source::Function,
        Source::Parametric,
        Source::Polar,
        Source::Piecewise,
        Source::Signal,
        Source::Quiver,
        Source::Fit,
        Source::Data,
    ] {
        assert!(!typed.clone().with_source(kind).marks);
    }
    for model in [starters::signal_sketch(), starters::slope_field()] {
        assert!(model.is_newer());
        assert!(!model.needs_version_5());
    }
    assert_eq!(
        serde_json::from_str::<Series>(r#"{"source":"file"}"#)
            .unwrap()
            .source,
        Source::Data
    );
}

#[test]
fn file_separators_and_columns() {
    assert_eq!(separator_of("a.CSV"), Some(Separator::Comma));
    assert_eq!(separator_of("a.tsv"), Some(Separator::Tab));
    assert_eq!(separator_of("a.dat"), None);
    for (file, input, want) in [
        (
            "a.csv",
            "# comment\n\"time\", value (V)\n0,1\n",
            vec!["time", "value (V)"],
        ),
        ("a.tsv", "x\ty\n1\t2", vec!["x", "y"]),
        ("a.dat", "  t   v  \n1 2", vec!["t", "v"]),
        ("a.dat", "0.1 2\n0.2 4", vec!["0", "1"]),
        ("a.csv", "1,2,3\n", vec!["0", "1", "2"]),
        ("a.csv", "d;p\n1,5;2", vec!["d", "p"]),
        ("a.csv", "0,1;2,5\n", vec!["0", "1"]),
        ("a.csv", "a,b;c,d\n", vec!["a", "b;c", "d"]),
        ("a.csv", "d\n1\n", vec![]),
    ] {
        assert_eq!(columns_of(file, input), want, "{input}");
    }
    assert!(is_semicolon_csv("a.csv", "d;p\n1,5;2"));
    assert!(!is_semicolon_csv("a.csv", "time,value\n"));
    assert!(!is_semicolon_csv("a.dat", "a;b"));
}

#[test]
fn numeric_and_symbolic_tables_in_each_format() {
    let formats = [
        (
            TableFormat::Latex,
            r"\begin{tabular}{ll}\toprule\textbf{Time} & Load (kN)\\\midrule $1$ & $3\times10^{2}$\\ 2 & 5\\\bottomrule\end{tabular}",
            r"\begin{tabular}{ll}Category & Load (kN)\\ A & 300\\ B & 5\\\end{tabular}",
        ),
        (
            TableFormat::Typst,
            "#table(columns: (auto, 1fr), table.header[Time][Load (kN)], [1], [300], [2], [5])",
            "#table(columns: 2, table.header([Category], [Load (kN)]), table.hline(), [A], [300], [B], [5])",
        ),
        (
            TableFormat::Markdown,
            "| Time | Load (kN) |\n| --- | ---: |\n| 1 | 300 |\n| 2 | 5 |",
            "Category | Load (kN)\n:--- | ---\nA | 300\nB | 5",
        ),
        (
            TableFormat::Delimited(Separator::Comma),
            "\u{feff}Time,Load (kN)\r\n1,300\r\n2,5",
            "Category,Load (kN)\nA,300\nB,5",
        ),
        (
            TableFormat::Delimited(Separator::Tab),
            "Time\tLoad (kN)\n1\t300\n2\t5",
            "Category\tLoad (kN)\nA\t300\nB\t5",
        ),
    ];
    for (fmt, numeric, symbolic) in formats {
        for (input, is_symbolic) in [(numeric, false), (symbolic, true)] {
            let tables = tables_in(input, fmt);
            assert_eq!(tables.len(), 1, "{fmt:?}");
            let table = &tables[0];
            assert!(table.has_header(), "{fmt:?}");
            let columns = table.columns(true);
            assert_eq!(
                columns[1].cells,
                [Cell::Number(300.), Cell::Number(5.)],
                "{fmt:?}"
            );
            let mut model = PlotModel::default();
            table.import_into(&mut model, true, 0, &[1]).unwrap();
            assert_eq!(model.series[0].points, "1, 300\n2, 5");
            assert_eq!(model.series[0].bars, is_symbolic);
            assert_eq!(model.xticks, if is_symbolic { "1 = A; 2 = B" } else { "" });
            assert_eq!(model.xlabel, if is_symbolic { "Category" } else { "Time" });
            let code = to_pgfplots(&model, true, &[]);
            assert!(code.body.contains(r"ylabel={Load (\unit{\kilo\newton})}"));
            assert_eq!(code.packages, ["pgfplots", "siunitx"]);
        }
    }
}

#[test]
fn table_import_pairs_rows_and_applies_atomically() {
    let tables = tables_in(
        "Team;Power;Time\n\"A; 1\";1,5;2\nB;;3",
        TableFormat::Delimited(Separator::Semicolon),
    );
    let table = &tables[0];
    let mut model = PlotModel::default();
    table.import_into(&mut model, true, 0, &[1, 2]).unwrap();
    assert_eq!(model.series[0].points, "1, 1.5");
    assert_eq!(model.series[1].points, "1, 2\n2, 3");
    assert_eq!(model.series[0].legend, "Power");
    assert_eq!(model.xticks, "1 = A, 1; 2 = B");
    let before = model.clone();
    assert_eq!(
        table.import_into(&mut model, true, 0, &[1; MAX_SERIES]),
        Err(ImportError::TooManySeries)
    );
    assert_eq!(
        table.import_into(&mut model, true, 0, &[3]),
        Err(ImportError::Column)
    );
    assert_eq!(model, before);
}

#[test]
fn pgfplots_parses_edits_and_keeps_custom_code() {
    let model = starters::normal_curve();
    let code = to_pgfplots(&model, false, &[]);
    let text = code
        .body
        .replace("xlabel={$z$}", "xlabel={Value}")
        .replace(r"\end{axis}", "% keep me\n\\end{axis}");
    let read = parse::pgfplots(&text, Some(&model)).unwrap();
    assert_eq!(read.model.xlabel, "Value");
    assert_eq!(read.model.annotations, model.annotations);
    assert_eq!(
        to_pgfplots(&read.model, read.si_units, &read.raw).body,
        text
    );
    let moved = PlotModel {
        ylabel: "Density".into(),
        ..read.model
    };
    assert!(
        to_pgfplots(&moved, false, &read.raw)
            .body
            .contains("% keep me\n")
    );

    let text = "\\begin{tikzpicture}\n\\begin{semilogxaxis}[ylabel={Load (\\unit{\\kilo\\newton})}, tick align=outside]\n\\addplot[only marks, mark=o]\n coordinates {(1,2) +- (0,0.5) [Hi] (2,5)};\n\\addlegendentry{10\\%}\n\\draw (0,0)--(1,1);\n\\end{semilogxaxis}\n\\end{tikzpicture}";
    let read = parse::pgfplots(text, None).unwrap();
    assert_eq!(read.model.xmode, "log");
    assert_eq!(read.model.ylabel, "Load (kN)");
    assert_eq!(read.model.series[0].points, "1, 2, 0.5 = Hi\n2, 5");
    assert_eq!(read.model.series[0].legend, "10%");
    assert_eq!(to_pgfplots(&read.model, true, &read.raw).body, text);
    assert!(parse::pgfplots(r"\begin{axis}[", None).is_err());
}

#[test]
fn group_surface_inline_and_histogram_render_and_parse() {
    let surface = Series {
        source: Source::Surface,
        expr: "sin(x)*cos(y)".into(),
        y_from: "-1".into(),
        y_to: "1".into(),
        samples: 8.,
        ..Series::default()
    };
    let hist = Series {
        source: Source::Histogram,
        points: "1, 2, 3, 3, 4, 5".into(),
        bins: Some(3),
        ..Series::new("s2")
    };
    let table = Series {
        source: Source::Data,
        inline: "x\ty\n1\t2\n3\t4".into(),
        x: "x".into(),
        y: "y".into(),
        ..Series::new("s3")
    };
    let panels = vec![
        PlotModel {
            series: vec![surface],
            ..PlotModel::default()
        },
        PlotModel {
            series: vec![hist, table],
            ..PlotModel::default()
        },
    ];
    let model = PlotModel {
        panels,
        group_columns: Some(2),
        ..PlotModel::default()
    };
    let tex = to_pgfplots(&model, false, &[]);
    assert_eq!(tex.libraries, ["pgfplots.groupplots"]);
    assert!(
        tex.body
            .contains(r"\addplot3+[surf, domain=-2:2, y domain=-1:1, samples=8")
    );
    assert!(tex.body.contains("ybar interval"));
    assert!(tex.body.contains("col sep=tab"));
    let read = parse::pgfplots(&tex.body, None).unwrap();
    assert_eq!(read.model.group_columns, Some(2));
    assert_eq!(read.model.panels[0].series[0].expr, "sin(x)*cos(y)");
    assert_eq!(read.model.panels[1].series[1].inline, "x\ty\n1\t2\n3\t4");
    assert_eq!(to_pgfplots(&read.model, false, &read.raw).body, tex.body);
    let typst = to_typst(&model, &[]).unwrap();
    assert!(typst.body.contains("#grid(columns: 2"));
    assert!(typst.body.contains("lq.colormesh("));
    assert!(typst.body.contains("lq.bar("));
    let read = parse::typst(&typst.body, Some(&model)).unwrap();
    assert_eq!(read.model, model);
    assert_eq!(read.raw, Vec::new());
}

#[test]
fn typst_parses_external_data_and_preserves_unknown_arguments() {
    let source = "#import \"@preview/lilaq:0.6.0\" as lq\n#lq.diagram(\n  xlabel: [Time],\n  extra: arbitrary(1),\n  lq.plot((1, 2), (3, 5), yerr: (.2, .4), mark: \"o\"),\n)\n";
    let read = parse::typst(source, None).unwrap();
    assert_eq!(read.model.xlabel, "Time");
    assert_eq!(read.model.series[0].points, "1, 3, .2\n2, 5, .4");
    assert_eq!(to_typst(&read.model, &read.raw).unwrap().body, source);
    let model = PlotModel {
        series: vec![Series {
            source: Source::Data,
            file: "a.csv".into(),
            x: "time".into(),
            y: "value".into(),
            ..Series::default()
        }],
        ..PlotModel::default()
    };
    let code = to_typst(&model, &[]).unwrap();
    let read = parse::typst(&code.body, None).unwrap();
    assert_eq!(read.model.series[0].file, "a.csv");
    assert_eq!(read.model.series[0].x, "time");
}

#[test]
fn annotations_handle_invalid_or_degenerate_ranges() {
    let model = PlotModel {
        annotations: vec![
            Annotation {
                id: "point".into(),
                series: "s1".into(),
                at: "pi/2".into(),
                ..Annotation::default()
            },
            Annotation {
                id: "bad".into(),
                series: "s1".into(),
                at: "pi/".into(),
                ..Annotation::default()
            },
            Annotation {
                id: "secant".into(),
                series: "s1".into(),
                kind: AnnotationKind::Secant,
                at: "2".into(),
                to: "2".into(),
                ..Annotation::default()
            },
        ],
        ..PlotModel::default()
    };
    let code = to_pgfplots(&model, false, &[]);
    assert!(code.body.contains("samples at={1.571}"));
    assert!(!code.body.contains("spx-bad"));
    assert!(!code.body.contains("samples=2]"));
}

#[test]
fn starters_and_complex_models_emit_pgfplots_and_typst() {
    let mut models = starter_models().to_vec();
    models.push(PlotModel {
        panels: vec![
            PlotModel {
                series: vec![Series {
                    source: Source::Surface,
                    expr: "sin(x)*cos(y)".into(),
                    samples: 8.,
                    ..Series::default()
                }],
                ..PlotModel::default()
            },
            PlotModel {
                series: vec![
                    Series {
                        source: Source::Histogram,
                        points: "1 2 3 3 3 4 5".into(),
                        bins: Some(3),
                        ..Series::default()
                    },
                    Series {
                        source: Source::Data,
                        inline: "x\ty\n1\t2\n3\t4".into(),
                        x: "x".into(),
                        y: "y".into(),
                        ..Series::new("s2")
                    },
                    Series {
                        source: Source::Points,
                        points: "0, 2, .4 = A\n1, 3, .6\n2, 4, .3".into(),
                        line: "none".into(),
                        mark: "triangle*".into(),
                        ..Series::new("s3")
                    },
                    Series {
                        source: Source::Function,
                        expr: "sin(x)".into(),
                        stem: true,
                        samples: 8.,
                        ..Series::new("s4")
                    },
                ],
                ..PlotModel::default()
            },
        ],
        group_columns: Some(2),
        ..PlotModel::default()
    });
    models.push(PlotModel {
        series: vec![
            Series {
                source: Source::Data,
                file: "probe.csv".into(),
                x: "Time".into(),
                y: "Load".into(),
                yerr: "SD".into(),
                ..Series::default()
            },
            Series {
                source: Source::Function,
                expr: "sin(x)".into(),
                line: "dashdotted".into(),
                samples: 8.,
                ..Series::new("s2")
            },
        ],
        annotations: vec![
            Annotation {
                kind: AnnotationKind::Line,
                id: "a1".into(),
                at: "1".into(),
                text: "Guide".into(),
                ..Annotation::default()
            },
            Annotation {
                kind: AnnotationKind::Line,
                id: "a2".into(),
                axis: "y".into(),
                at: "2".into(),
                text: "Guide".into(),
                ..Annotation::default()
            },
        ],
        ..PlotModel::default()
    });
    for model in &models {
        let pgf = to_pgfplots(model, true, &[]);
        assert_ne!(pgf.body.trim(), "");
        let typst = to_typst(model, &[]).unwrap();
        assert_ne!(typst.body.trim(), "");
    }
}

#[test]
fn plots_studio_opens_renders_edits_and_round_trips_starters() {
    use crate::catalogue;
    use crate::format::DiagramLanguage;
    use crate::scene::{Gesture, Pt};
    use crate::session::{Opened, Session};
    use crate::studio::{CodeContext, FieldValue, Studio, Studios};
    use std::sync::Arc;

    let studios = Studios::new(vec![Arc::new(super::Plots::default())]);
    for id in [
        "plot",
        "signal-sketch",
        "slope-field",
        "stress-strain",
        "grading-curve",
        "normal-curve",
        "bode-magnitude",
        "damped-oscillation",
        "polar-rose",
        "lissajous",
        "conic-sections",
        "phase-portrait",
    ] {
        let file = catalogue::starter(id).unwrap().file_text().unwrap();
        let session = Session::open(
            file,
            DiagramLanguage::Tikz,
            &studios,
            CodeContext::default(),
        );
        assert_eq!(session.opened(), Opened::Drawn, "{id}");
        assert!(!session.is_changed(), "{id}: untouched on open");
        assert_eq!(session.file_text(), file, "{id}: exact byte round-trip");
        assert!(!session.scene().items.is_empty(), "{id}: non-empty scene");
        let drawing = session.drawing().unwrap();
        let expected_tab = usize::from(matches!(id, "bode-magnitude" | "grading-curve"));
        assert_eq!(
            super::Plots::default().tab_of(drawing),
            expected_tab,
            "{id}"
        );
    }

    let file = catalogue::starter("plot").unwrap().file_text().unwrap();
    let mut session = Session::open(
        file,
        DiagramLanguage::Tikz,
        &studios,
        CodeContext::default(),
    );
    assert!(session.set_style("title", &FieldValue::Text("Test curve".into())));
    let added = session
        .gesture(&Gesture::Place {
            tool: "tangent".into(),
            at: Pt::new(1.0, 0.0),
        })
        .unwrap();
    assert_eq!(added.len(), 1);
    assert!(session.code().contains("Test curve"));
    assert!(session.code().contains("declare function"));
}
#[test]
fn annotation_tools_place_tangents_secants_areas_and_labels() {
    use crate::catalogue;
    use crate::format::DiagramLanguage;
    use crate::scene::{Gesture, Pt};
    use crate::session::Session;
    use crate::studio::{CodeContext, Studio, ToolKind};

    let studios = plot_studios();
    let file = catalogue::starter("plot").unwrap().file_text().unwrap();
    let mut session = Session::open(
        file,
        DiagramLanguage::Tikz,
        &studios,
        CodeContext::default(),
    );

    let tools = super::Plots::default().tools(0);
    for (id, kind) in [
        ("tangent", ToolKind::Place),
        ("secant", ToolKind::Draw),
        ("area", ToolKind::Draw),
        ("label", ToolKind::Place),
    ] {
        assert!(
            tools.iter().any(|tool| tool.id == id && tool.kind == kind),
            "{id}"
        );
    }

    let tangent_id = session
        .gesture(&Gesture::Place {
            tool: "tangent".into(),
            at: Pt::new(0.8, 0.5),
        })
        .unwrap()
        .remove(0);
    let tangent = annotation(&plot_model(&session), &tangent_id);
    assert_eq!(tangent.kind, AnnotationKind::Tangent);
    assert_eq!(tangent.series, "s1");
    assert!(
        session
            .scene()
            .items
            .iter()
            .any(|item| item.id == tangent_id)
    );
    assert!(session.code().contains("samples=2"));

    let secant_id = session
        .gesture(&Gesture::Draw {
            tool: "secant".into(),
            points: vec![Pt::new(-1.5, 0.2), Pt::new(1.2, 0.4)],
        })
        .unwrap()
        .remove(0);
    let secant = annotation(&plot_model(&session), &secant_id);
    assert_eq!(secant.kind, AnnotationKind::Secant);
    assert_ne!(secant.at, secant.to);
    assert!(
        session
            .scene()
            .items
            .iter()
            .any(|item| item.id == secant_id)
    );

    let clicked_id = session
        .gesture(&Gesture::Place {
            tool: "secant".into(),
            at: Pt::new(0.2, 0.2),
        })
        .unwrap()
        .remove(0);
    let clicked = annotation(&plot_model(&session), &clicked_id);
    assert_eq!(clicked.kind, AnnotationKind::Secant);
    assert_ne!(clicked.to, "");

    let area_id = session
        .gesture(&Gesture::Place {
            tool: "area".into(),
            at: Pt::new(0.4, 0.2),
        })
        .unwrap()
        .remove(0);
    let area = annotation(&plot_model(&session), &area_id);
    assert_eq!(area.kind, AnnotationKind::Area);
    assert_ne!(area.to, "");
    assert!(session.code().contains("\\closedcycle"));
    assert!(session.scene().items.iter().any(|item| item.id == area_id));

    let label_id = session
        .gesture(&Gesture::Place {
            tool: "label".into(),
            at: Pt::new(0.3, 0.2),
        })
        .unwrap()
        .remove(0);
    let label = annotation(&plot_model(&session), &label_id);
    assert_eq!(label.kind, AnnotationKind::Label);
    assert_eq!(label.text, "Note");
    assert!(
        session
            .code()
            .contains(&format!("node[above] at (spx-{label_id}) {{Note}}"))
    );
}

#[test]
fn annotation_inspector_edits_fields_and_code_round_trips() {
    use crate::catalogue;
    use crate::format::DiagramLanguage;
    use crate::scene::{Gesture, Pt};
    use crate::session::Session;
    use crate::studio::{CodeContext, FieldKind, FieldValue, Studio};

    let studios = plot_studios();
    let file = catalogue::starter("plot").unwrap().file_text().unwrap();
    let mut session = Session::open(
        file,
        DiagramLanguage::Tikz,
        &studios,
        CodeContext::default(),
    );

    let label_id = session
        .gesture(&Gesture::Place {
            tool: "label".into(),
            at: Pt::new(0.3, 0.2),
        })
        .unwrap()
        .remove(0);
    let inspector = super::Plots::default()
        .inspector(session.drawing().unwrap(), std::slice::from_ref(&label_id))
        .unwrap();
    let fields: Vec<&str> = inspector.fields.iter().map(|f| f.id.as_str()).collect();
    for wanted in ["kind", "series", "at", "text", "place", "colour"] {
        assert!(fields.contains(&wanted), "{wanted}");
    }
    let FieldKind::Choice(kinds) = &inspector
        .fields
        .iter()
        .find(|f| f.id == "kind")
        .unwrap()
        .kind
    else {
        panic!("kind is a choice");
    };
    assert_eq!(kinds.len(), 6);

    assert!(session.set_field(
        std::slice::from_ref(&label_id),
        "place",
        &FieldValue::Text("below".into())
    ));
    assert_eq!(annotation(&plot_model(&session), &label_id).place, "below");
    assert!(
        session
            .code()
            .contains(&format!("node[below] at (spx-{label_id}) {{Note}}"))
    );

    assert!(session.set_field(
        std::slice::from_ref(&label_id),
        "colour",
        &FieldValue::Text("#1f4e9c".into())
    ));
    assert_eq!(
        annotation(&plot_model(&session), &label_id).colour,
        "#1f4e9c"
    );
    assert!(session.code().contains("rgb,255:red,31;green,78;blue,156"));
    assert!(!session.set_field(
        std::slice::from_ref(&label_id),
        "colour",
        &FieldValue::Text("not a colour!".into())
    ));

    let tangent_id = session
        .gesture(&Gesture::Place {
            tool: "tangent".into(),
            at: Pt::new(0.5, 0.4),
        })
        .unwrap()
        .remove(0);
    assert!(session.set_field(
        std::slice::from_ref(&tangent_id),
        "kind",
        &FieldValue::Text("secant".into())
    ));
    let changed = annotation(&plot_model(&session), &tangent_id);
    assert_eq!(changed.kind, AnnotationKind::Secant);
    assert_ne!(changed.to, "");
    assert!(!session.set_field(
        std::slice::from_ref(&tangent_id),
        "kind",
        &FieldValue::Text("spline".into())
    ));

    let line_id = session
        .gesture(&Gesture::Place {
            tool: "line".into(),
            at: Pt::new(0.1, 0.2),
        })
        .unwrap()
        .remove(0);
    assert_eq!(
        annotation(&plot_model(&session), &line_id).kind,
        AnnotationKind::Line
    );
    assert!(session.set_field(
        std::slice::from_ref(&line_id),
        "axis",
        &FieldValue::Text("y".into())
    ));
    assert_eq!(annotation(&plot_model(&session), &line_id).axis, "y");
    assert!(!session.set_field(
        std::slice::from_ref(&line_id),
        "axis",
        &FieldValue::Text("z".into())
    ));

    let model = plot_model(&session);
    let tex = to_pgfplots(&model, false, &[]);
    let read = parse::pgfplots(&tex.body, Some(&model)).unwrap();
    assert_eq!(read.model.annotations, model.annotations);
    assert_eq!(read.raw, Vec::new());
    assert_eq!(to_pgfplots(&read.model, false, &read.raw).body, tex.body);
}

#[test]
fn annotation_curves_prefer_functions_over_data() {
    use crate::format::DiagramLanguage;
    use crate::scene::{Gesture, Pt};
    use crate::studio::Studio;

    let mixed = PlotModel {
        series: vec![
            Series {
                source: Source::Points,
                points: "0, 1\n1, 2".into(),
                ..Series::new("s1")
            },
            Series {
                expr: "sin(x)".into(),
                ..Series::new("s2")
            },
        ],
        ..PlotModel::default()
    };
    let mut drawing = crate::format::Drawing::new(
        DiagramLanguage::Tikz,
        Some("pgfplots"),
        serde_json::Map::new(),
        serde_json::to_value(&mixed).unwrap(),
        &[],
    );
    super::Plots::default()
        .gesture(
            &mut drawing,
            &Gesture::Place {
                tool: "tangent".into(),
                at: Pt::new(0.5, 0.2),
            },
        )
        .unwrap();
    let annotated: PlotModel = serde_json::from_value(drawing.model().clone()).unwrap();
    assert_eq!(annotated.annotations[0].series, "s2");
}

#[test]
fn shaded_areas_render_for_curves_data_and_bands() {
    let grading = starters::grading_curve();
    let scene = super::canvas::scene(&grading, &super::files::Files::default());
    assert!(scene.items.iter().any(|item| item.id == "a1"));

    let data = PlotModel {
        series: vec![
            Series {
                source: Source::Points,
                points: "1, 2\n2, 3\n3, 5".into(),
                ..Series::new("s1")
            },
            Series {
                source: Source::Points,
                points: "1, 1\n2, 2\n3, 4".into(),
                ..Series::new("s2")
            },
        ],
        annotations: vec![
            Annotation {
                id: "range".into(),
                kind: AnnotationKind::Area,
                series: "s1".into(),
                at: "1".into(),
                to: "3".into(),
                ..Annotation::default()
            },
            Annotation {
                id: "band".into(),
                kind: AnnotationKind::Area,
                series: "s1".into(),
                series2: "s2".into(),
                ..Annotation::default()
            },
        ],
        ..PlotModel::default()
    };
    let scene = super::canvas::scene(&data, &super::files::Files::default());
    for id in ["range", "band"] {
        assert!(scene.items.iter().any(|item| item.id == id), "{id}");
    }
}

/// Every word the studio's tabs, tools, inspector and Style show has a `diagram::plots` key, so
/// it shows in the UI's language; `x =` and the series' names (templates) stay as they are.
#[test]
fn every_plot_label_has_a_key() {
    use crate::format::DiagramLanguage;
    use crate::studio::{Field, FieldKind, Studio};
    use spectrum_ui::i18n::{Locale, Message, diagram::plots::Key};
    let has_key = |w: &str| {
        matches!(w, "x =" | "y =")
            || w.starts_with("Series ")
            || Key::ALL.iter().any(|k| k.text(Locale::EnAu) == w)
    };
    let words = |fields: Vec<Field>| -> Vec<String> {
        let mut out = Vec::new();
        for field in fields {
            out.push(field.label);
            out.extend(field.fold.map(str::to_owned));
            if let FieldKind::Choice(options) = field.kind {
                out.extend(options.into_iter().map(|(_, label)| label));
            }
        }
        out
    };
    let kinds = ["point", "tangent", "secant", "line", "area", "label"];
    let model = PlotModel {
        series: vec![Series {
            expr: "x^2".into(),
            ..Series::new("s1")
        }],
        annotations: kinds
            .iter()
            .map(|kind| Annotation {
                id: (*kind).into(),
                kind: AnnotationKind::from_key(kind).unwrap(),
                series: "s1".into(),
                ..Annotation::default()
            })
            .collect(),
        ..PlotModel::default()
    };
    let drawing = crate::format::Drawing::new(
        DiagramLanguage::Tikz,
        Some("pgfplots"),
        serde_json::Map::new(),
        serde_json::to_value(&model).unwrap(),
        &[],
    );
    let plots = super::Plots::default();
    let mut shown = words(plots.style_fields(&drawing));
    for id in kinds.iter().chain(&["s1"]) {
        let inspector = plots.inspector(&drawing, &[(*id).to_owned()]).unwrap();
        shown.push(inspector.title);
        shown.extend(words(inspector.fields));
    }
    shown.extend(plots.tools(0).into_iter().map(|t| t.label));
    shown.extend(plots.tabs().into_iter().map(str::to_owned));
    let missing: Vec<String> = shown.into_iter().filter(|w| !has_key(w)).collect();
    assert!(missing.is_empty(), "no plots key for {missing:?}");
}
