//! The figure and table writers against 2.8.1's floats.js: every call floats.check.ts makes, the convert.test.js
//! cases and a seeded sweep, recorded from the JavaScript into fixtures/floats.json.

#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use serde::de::DeserializeOwned;
use serde_json::Value;
use spectrum_convert::floats::{
    self, FigureOptions, FigureSet, FigureSize, TableMerge, TableModel,
};

fn arg<T: DeserializeOwned + Default>(args: &[Value], i: usize) -> T {
    match args.get(i) {
        None | Some(Value::Null) => T::default(),
        Some(v) => {
            serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("argument {i} {v}: {e}"))
        }
    }
}

fn json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).unwrap()
}

#[allow(clippy::too_many_lines)]
fn call(fun: &str, a: &[Value]) -> Value {
    let figure = || arg::<FigureOptions>(a, 0);
    let table = || arg::<TableModel>(a, 0);
    let merges = |i| arg::<Vec<TableMerge>>(a, i);
    let n = |i| arg::<usize>(a, i);
    let text = |i| arg::<String>(a, i);
    match fun {
        "widthArg" => json(floats::width_arg(arg(a, 0))),
        "placementOf" => json(floats::placement_of(&text(0), arg(a, 1))),
        "graphicsOptions" => json(floats::graphics_options(
            &arg::<FigureSize>(a, 0),
            arg(a, 1),
        )),
        "panelWidth" => json(floats::panel_width(n(0))),
        "figureSetLatex" => json(floats::figure_set_latex(&arg::<FigureSet>(a, 0))),
        "figureLatex" => json(floats::figure_latex(&figure())),
        "diagramLatex" => json(floats::diagram_latex(&figure())),
        "diagramImageLatex" => json(floats::diagram_image_latex(&figure())),
        "mergeAt" => json(floats::merge_at(&merges(0), n(1), n(2))),
        "fitMerges" => json(floats::fit_merges(&merges(0), n(1), n(2))),
        "fitPartRules" => json(floats::fit_part_rules(
            &arg::<Vec<floats::TablePartRule>>(a, 0),
            n(1),
            n(2),
        )),
        "numberFormat" => {
            let skips = arg::<Vec<bool>>(a, 2);
            json(floats::number_format(
                &arg::<Vec<Vec<String>>>(a, 0),
                n(1),
                |r| skips.get(r).copied().unwrap_or(false),
            ))
        }
        "headerRows" => json(floats::header_rows(&table(), &merges(1))),
        "tableNotes" => json(floats::table_notes(&text(0))),
        "escapeCell" => json(floats::escape_cell(&text(0))),
        "tableEdges" => json(floats::table_edges(n(0), n(1), arg(a, 2))),
        "tableRules" => json(floats::table_rules(&table(), arg(a, 1))),
        "tableLatex" => json(floats::table_latex(&table())),
        "typstMarkup" => json(floats::typst_markup(&text(0))),
        "typstText" => json(floats::typst_text(&text(0), arg(a, 1))),
        "typstPlacement" => json(floats::typst_placement(&text(0), arg(a, 1))),
        "figureTypst" => json(floats::figure_typst(&figure())),
        "figureSetTypst" => json(floats::figure_set_typst(&arg::<FigureSet>(a, 0))),
        "figureTypstInclude" => json(floats::figure_typst_include(&figure())),
        "tableTypst" => json(floats::table_typst(&table())),
        "figureMarkdown" => json(floats::figure_markdown(&figure())),
        "tableMarkdown" => json(floats::table_markdown(&table())),
        other => panic!("no writer {other}"),
    }
}

/// JSON values equal, a number by its value (2.8 wrote 1 where Rust writes 1.0).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn every_recorded_call_matches_2_8() {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/floats.json")).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() > 1000);
    let mut failures = Vec::new();
    for case in cases {
        let fun = case["fn"].as_str().unwrap();
        let got = call(fun, case["args"].as_array().unwrap());
        // B-169: 2.8 left a typed ~ as it was, which Typst prints as a space
        let kept = |value: &Value| match value {
            Value::String(text) if fun.to_lowercase().contains("typst") => {
                Value::String(text.replace("\\~", "~"))
            }
            other => other.clone(),
        };
        if !same(&kept(&got), &kept(&case["out"])) {
            failures.push(format!(
                "{} {fun}({})\n  want {}\n  got  {got}",
                case["src"], case["args"], case["out"]
            ));
        }
    }
    let shown: Vec<&String> = failures.iter().take(15).collect();
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        cases.len(),
        shown
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

// convert.test.js: "Typst maths in a caption, a cell or a flowchart box reaches Typst as typed"
#[test]
fn typst_maths_reaches_typst_as_typed() {
    use floats::typst_text;
    assert_eq!(
        typst_text("$a \\/ b$ in 50% #x", false),
        "$a \\/ b$ in 50% \\#x",
        "a slash in maths, markup outside it escaped"
    );
    assert_eq!(
        typst_text("$f[1]$ [b]", false),
        "$f\\[1\\]$ \\[b\\]",
        "brackets escaped as before"
    );
    assert_eq!(
        typst_text("odd $x\\$ end", false),
        "odd $x\\\\$ end",
        "a \\ before the closing $ doubled"
    );
    assert_eq!(
        typst_text("$x \\\\$", false),
        "$x \\\\$",
        "an escaped backslash left as it is"
    );
    assert_eq!(
        typst_text("a\\b", false),
        "a\\\\b",
        "a backslash outside maths escaped as before"
    );
}

// convert.test.js: "a Typst table from the table tool, its cells Typst already"
#[test]
fn typst_table_from_the_table_tool() {
    let model: TableModel = serde_json::from_value(serde_json::json!({
        "cells": [["$x$", "*b*"], ["#super[a]", "2,740"]], "env": "tabular", "align": ["l", "S"], "lines": "booktabs",
        "header": true, "float": false, "placement": "", "caption": "", "label": "", "escape": false, "markup": true
    }))
    .unwrap();
    assert!(
        floats::table_typst(&model).ends_with("table.header([$x$], [*b*]), [#super[a]], [2,740])")
    );
}

// floats.check.ts: "booktabs table in a float, escaped outside $…$"
#[test]
fn booktabs_table_in_a_float() {
    let model = TableModel {
        cells: vec![
            vec!["Method".into(), "a_b".into(), "Score".into()],
            vec!["Ours".into(), "$x_1$".into(), "50%".into()],
        ],
        align: vec!["l".into(), "c".into(), "c".into()],
        header: true,
        float: true,
        placement: "H".into(),
        caption: "Results.".into(),
        label: "tab:results".into(),
        escape: true,
        ..TableModel::default()
    };
    let want = [
        "\\begin{table}[H]",
        "    \\centering",
        "    \\caption{Results.}",
        "    \\label{tab:results}",
        "    \\begin{tabular}{lcc}",
        "        \\toprule",
        "        Method & a\\_b & Score \\\\",
        "        \\midrule",
        "        Ours & $x_1$ & 50\\% \\\\",
        "        \\bottomrule",
        "    \\end{tabular}",
        "\\end{table}",
    ];
    assert_eq!(floats::table_latex(&model), want.join("\n"));
}

// B-169: each of these was refused by LaTeX or Typst, or lost its sign
#[test]
fn typed_text_that_would_not_compile_is_written_so_that_it_does() {
    let table = TableModel {
        align: vec!["l".into(), "l".into()],
        cells: vec![
            vec!["Voltage \\\\ [V]".into(), "$a$$b$ and $5".into()],
            vec!["One \\\\ *two".into(), "wide \\\\[2pt] gap".into()],
        ],
        caption: "About ~50%".into(),
        label: "tab:my table".into(),
        breaks: true,
        escape: true,
        float: true,
        ..TableModel::default()
    };
    let latex = floats::table_latex(&table);
    for part in [
        "\\makecell{Voltage \\\\ {}[V]} & $a$$b$ and \\$5",
        "\\makecell{One \\\\ {}*two} & \\makecell{wide \\\\[2pt] gap}",
        "\\textasciitilde{}50\\%",
    ] {
        assert!(latex.contains(part), "{part}\n{latex}");
    }
    let typst = floats::table_typst(&table);
    assert!(typst.contains("caption: [About \\~50%]"), "{typst}");
    assert!(typst.ends_with(" <tab:my-table>"), "{typst}");
    let figure = floats::figure_latex(&FigureOptions {
        path: "figures/50% duty #2.png".into(),
        label: "fig:50% duty".into(),
        ..FigureOptions::default()
    });
    assert!(
        figure.contains("{figures/50\\csname @percentchar\\endcsname \\space duty \\csname c_hash_str\\endcsname 2.png}"),
        "{figure}"
    );
    assert!(figure.contains("\\label{fig:50- duty}"), "{figure}");
    if let Ok(dir) = std::env::var("FLOATS_OUT") {
        std::fs::write(format!("{dir}/f.tex"), format!("{latex}\n{figure}")).unwrap();
        std::fs::write(format!("{dir}/f.typ"), typst).unwrap();
    }
}
