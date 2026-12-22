//! 2.8's `fileFormat.check.ts`, and its compatibility fixtures read and written back.

use super::*;
use serde_json::json;

#[allow(clippy::needless_pass_by_value, reason = "json!(…) at every call")]
fn drawing(value: Value) -> Drawing {
    Drawing::from_json(&value.to_string()).unwrap()
}

fn circuit() -> Drawing {
    drawing(json!({
        "language": "tikz", "pkg": "circuitikz", "style": { "preset": "american" },
        "model": { "label": "R₁ → “Ω”" }, "version": 1
    }))
}

fn code() -> DiagramCode {
    DiagramCode {
        body: "\\begin{circuitikz}\n\\draw (0,0) to[R] (2,0);\n\\end{circuitikz}\n".into(),
        packages: vec!["circuitikz".into()],
        libraries: vec!["arrows.meta".into(), "positioning".into()],
    }
}

/// The compatibility fixtures: path → the file as 2.0 wrote it.
pub(crate) fn fixtures() -> Vec<(String, String)> {
    let all: Map<String, Value> =
        serde_json::from_str(include_str!("../../tests/fixtures/compat.json")).unwrap();
    all.into_iter()
        .map(|(path, text)| (path, text.as_str().unwrap().to_owned()))
        .collect()
}

#[test]
fn the_standalone_document() {
    assert_eq!(
        tikz_document(&code(), ""),
        "\\documentclass[border=2pt]{standalone}\n\\usepackage{circuitikz}\n\\usetikzlibrary{arrows.meta,positioning}\n\\begin{document}\n\\begin{circuitikz}\n\\draw (0,0) to[R] (2,0);\n\\end{circuitikz}\n\\end{document}\n"
    );
    let bare = DiagramCode {
        body: "x".into(),
        ..DiagramCode::default()
    };
    assert_eq!(tikz_document(&bare, "").split('\n').count(), 5);
    assert_eq!(
        tikz_document(&bare, "\\tikzset{mine/.style={red}}"),
        "\\documentclass[border=2pt]{standalone}\n\\tikzset{mine/.style={red}}\n\\begin{document}\nx\n\\end{document}\n"
    );
    // a class line of the user's own stays above the packages (diagram-a-01), options over lines too
    for class in [
        "\\documentclass[border=5pt]{standalone}\n",
        "% mine\n\\documentclass[\n  border={1pt 2pt},\n]{standalone}\n",
        "\\documentclass[tikz]\n{standalone}\n",
    ] {
        let kept = format!("{class}\\tikzset{{mine/.style={{red}}}}\n");
        assert_eq!(
            tikz_document(&code(), &kept),
            format!(
                "{class}\\usepackage{{circuitikz}}\n\\usetikzlibrary{{arrows.meta,positioning}}\n\\tikzset{{mine/.style={{red}}}}\n\\begin{{document}}\n\\begin{{circuitikz}}\n\\draw (0,0) to[R] (2,0);\n\\end{{circuitikz}}\n\\end{{document}}\n"
            )
        );
    }
}

#[test]
fn a_drawing_reads_back_as_drawn() {
    let drawn = drawn_text(DiagramLanguage::Tikz, &code());
    let text = diagram_file_text(&circuit(), &drawn, None);
    let lines: Vec<&str> = text.trim_end().split('\n').collect();
    assert_eq!(lines[lines.len() - 2], "\\end{document}");
    assert!(lines[lines.len() - 1].starts_with("% spectrum-diagram v1 "));
    assert!(has_drawing(&text));
    assert!(!has_drawing(&drawn));
    let back = read_diagram_file(&text);
    assert_eq!(back.drawing, Some(circuit()), "Unicode and all");
    assert!(!back.edited);
    assert_eq!(back.code, drawn);
}

#[test]
fn hand_edits_show_and_keep_the_drawing() {
    let drawn = drawn_text(DiagramLanguage::Tikz, &code());
    let text = diagram_file_text(&circuit(), &drawn, None);
    let edited = read_diagram_file(&text.replace("to[R]", "to[R, l=$R_1$]"));
    assert!(edited.edited);
    assert_eq!(edited.drawing, Some(circuit()));
    assert!(
        read_diagram_file(&text.replace('\n', "\r\n")).edited,
        "line endings changed count as edited"
    );
    let below = read_diagram_file(&format!("{text}% added below\n"));
    assert_eq!(below.drawing, Some(circuit()));
    assert!(below.edited);
    assert!(below.code.ends_with("\\end{document}\n% added below\n"));
    // kept as code: the hand-edited text goes above, the hash stays the drawing's
    let kept = diagram_file_text(
        &circuit(),
        &drawn,
        Some("\\documentclass{standalone}\n% mine"),
    );
    let back = read_diagram_file(&kept);
    assert_eq!(back.code, "\\documentclass{standalone}\n% mine\n");
    assert!(back.edited);
}

#[test]
fn mermaid_and_typst_use_their_own_marks() {
    let mermaid = drawing(json!({
        "language": "mermaid", "style": {}, "model": { "code": "flowchart LR\n  a --> b" }, "version": 1
    }));
    let body = DiagramCode {
        body: "flowchart LR\n  a --> b\n\n".into(),
        ..DiagramCode::default()
    };
    let mmd = diagram_file_text(&mermaid, &drawn_text(DiagramLanguage::Mermaid, &body), None);
    assert!(
        mmd.split('\n')
            .nth(2)
            .unwrap()
            .starts_with("%% spectrum-diagram v1 ")
    );
    let back = read_diagram_file(&mmd);
    assert_eq!(back.code, "flowchart LR\n  a --> b\n");
    assert!(!back.edited);

    let typst = drawing(json!({
        "language": "typst", "style": {}, "model": { "boxes": [], "links": [] }, "version": 1
    }));
    let body = DiagramCode {
        body: "#import \"@preview/fletcher:0.5.8\" as fletcher: diagram\n#diagram()\n".into(),
        ..DiagramCode::default()
    };
    let file = diagram_file_text(&typst, &drawn_text(DiagramLanguage::Typst, &body), None);
    assert!(
        file.trim_end()
            .split('\n')
            .next_back()
            .unwrap()
            .starts_with("// spectrum-diagram v1 ")
    );
    let back = read_diagram_file(&file);
    assert_eq!(back.drawing, Some(typst));
    assert_eq!(back.code, body.body);
    assert!(!back.edited);
}

#[test]
fn files_without_a_readable_drawing_open_as_code() {
    let plain = read_diagram_file("flowchart LR\n  a --> b\n");
    assert_eq!(
        (plain.code.as_str(), plain.drawing, plain.edited, plain.mark),
        ("flowchart LR\n  a --> b\n", None, false, None)
    );
    let damaged = read_diagram_file("x\n% spectrum-diagram v1 bm90IGpzb24= 0123456789abcdef\n");
    assert_eq!(damaged.code, "x\n");
    assert_eq!(damaged.drawing, None);
    assert_eq!(
        damaged.mark.as_deref(),
        Some("% spectrum-diagram v1 bm90IGpzb24= 0123456789abcdef")
    );
    for invalid in [
        json!({ "language": "tikz", "style": {}, "model": null, "version": 1 }),
        json!({ "language": "tikz", "style": [], "model": {}, "version": 1 }),
        json!({ "language": "unknown", "style": {}, "model": {}, "version": 1 }),
        json!({ "language": "tikz", "style": {}, "model": {}, "version": 6 }),
        json!({ "language": "tikz", "style": {}, "model": {}, "sets": [1], "version": 2 }),
    ] {
        assert_eq!(Drawing::from_json(&invalid.to_string()), None, "{invalid}");
    }
}

#[test]
fn a_crlf_mark_line_is_still_found() {
    let drawn = "a\r\n";
    let text = diagram_file_text(&circuit(), drawn, None)
        .replace('\n', "\r\n")
        .replace("\r\r", "\r");
    let back = read_diagram_file(&text);
    assert_eq!(back.drawing, Some(circuit()));
    assert_eq!(back.code, "a\r\n");
    assert!(back.mark.unwrap().ends_with('\r'));
}

#[test]
fn sets_go_last_and_leave_when_empty() {
    let mut with = circuit();
    with.set_sets(&["spx-mech".into()]);
    let kept = with.kept(2);
    assert_eq!(
        kept.to_json(),
        r#"{"language":"tikz","pkg":"circuitikz","style":{"preset":"american"},"model":{"label":"R₁ → “Ω”"},"version":2,"sets":["spx-mech"]}"#
    );
    let older = drawing(json!({
        "language": "tikz", "pkg": "circuitikz", "style": {}, "model": {}, "sets": [], "version": 2
    }));
    assert_eq!(
        older.kept(1).to_json(),
        r#"{"language":"tikz","pkg":"circuitikz","style":{},"model":{},"version":1}"#
    );
    let new = Drawing::new(
        DiagramLanguage::Tikz,
        Some("tikz"),
        Map::new(),
        json!({ "boxes": [], "links": [] }),
        &[],
    );
    assert_eq!(
        new.to_json(),
        r#"{"language":"tikz","pkg":"tikz","style":{},"model":{"boxes":[],"links":[]},"version":1}"#
    );
    assert_eq!(new.mode(), "tikz");
}

#[test]
fn numbers_are_written_as_javascript_writes_them() {
    for (value, text) in [
        (2.0, "2"),
        (-0.0, "0"),
        (0.1 + 0.2, "0.30000000000000004"),
        (1e21, "1e+21"),
        (1e20, "100000000000000000000"),
        (1.5e-7, "1.5e-7"),
        (0.000_001, "0.000001"),
        (-4.75, "-4.75"),
    ] {
        assert_eq!(js_number(value), text);
    }
    assert_eq!(
        js_json(&json!({ "a": 2.0, "b": [0.5, 1e-9], "c": "é\n\u{1f}" })),
        "{\"a\":2,\"b\":[0.5,1e-9],\"c\":\"é\\n\\u001f\"}"
    );
    assert_eq!(
        [js_round(2.5), js_round(-2.5), js_round(-2.4), js_round(2.4)],
        [3., -2., -2., 2.]
    );
}

/// Every 2.0 fixture reads as drawn at version 1, and writing its untouched drawing back over its
/// own text gives the same file, last line and all.
#[test]
fn the_compat_fixtures_round_trip_byte_for_byte() {
    let fixtures = fixtures();
    assert_eq!(fixtures.len(), 11, "a file for each mode");
    for (path, text) in fixtures {
        let read = read_diagram_file(&text);
        let drawing = read.drawing.unwrap_or_else(|| panic!("{path}: no drawing"));
        assert_eq!(
            (drawing.version(), drawing.sets().is_empty(), read.edited),
            (1, true, false),
            "{path} reads as drawn, version 1"
        );
        let language = DiagramLanguage::from_path(Path::new(&path));
        assert_eq!(drawing.language(), language, "{path}");
        let again = with_last_line(&drawing.kept(1), &read.code, &read.code);
        assert_eq!(again, text, "{path}: the same file");
    }
}

#[test]
fn physics_takes_si_for_qty() {
    assert_eq!(for_physics("no values here\n", |_| 1), None);
    let body = DiagramCode {
        body: "\\node {\\qty{10}{\\kilo\\newton}};\n".into(),
        packages: vec!["tikz".into(), "siunitx".into()],
        libraries: Vec::new(),
    };
    let drawn = drawn_text(DiagramLanguage::Tikz, &body);
    let file = diagram_file_text(&circuit(), &drawn, None);
    let fixed = for_physics(&file, |_| 3).unwrap();
    let back = read_diagram_file(&fixed);
    assert!(back.code.contains("\\SI{10}{\\kilo\\newton}") && !back.code.contains("\\qty"));
    assert!(!back.edited, "still as drawn");
    let drawing = back.drawing.unwrap();
    assert_eq!(drawing.style().get("physics"), Some(&json!(true)));
    assert_eq!(drawing.version(), 3);
    // edited by hand, or code alone: only the text changes
    let edited = file.replace("\\node", "\\node[red]");
    let fixed = for_physics(&edited, |_| 3).unwrap();
    assert_eq!(fixed, edited.replace("\\qty{", "\\SI{"));
}
