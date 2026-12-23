//! Every picture 2.8 wrote reads back and is written again the same.

use super::*;
use crate::studios::circuits::code::circuit_code;
use serde_json::json;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../../tests/fixtures/circuits.json"))
        .unwrap_or(Value::Null)
}

fn style(raw: &Value) -> CircuitStyle {
    CircuitStyle::read(raw.as_object().unwrap_or(&Map::new()))
}

fn read(parsed: &Parsed) -> (CircuitModel, CircuitStyle) {
    let model = CircuitModel::read(&parsed.model).unwrap_or_default();
    let style = CircuitStyle::read(parsed.style.as_ref().unwrap_or(&Map::new()));
    (model, style)
}

#[test]
fn every_case_2_8_wrote_reads_back_and_is_written_the_same() {
    let fixture = fixture();
    let mut kept = Vec::new();
    for case in fixture["cases"].as_array().into_iter().flatten() {
        let name = case["name"].as_str().unwrap_or_default();
        let body = case["code"]["body"].as_str().unwrap_or_default();
        // what the code can't say (the units switch) comes from the drawing
        let was_style = style(&case["style"]);
        let was = CircuitModel::read(&case["model"]).unwrap_or_default();
        let parsed = parse(body, Some((&CircuitModel::default(), &was_style)))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let model = CircuitModel::read(&parsed.model).unwrap_or_else(|e| panic!("{name}: {e}"));
        let written = circuit_code(&model, was_style.clone(), &parsed.raw);
        // but for its bare `Ω`, which stopped pdfLaTeX (B-314)
        let body = &body.replace('Ω', "\\ensuremath{\\Omega}");
        if parsed.raw.is_empty() {
            for (got, want) in written.body.lines().zip(body.lines()) {
                assert_eq!(got, want, "{name}");
            }
            assert_eq!(written.body.lines().count(), body.lines().count(), "{name}");
        } else {
            // the voltage on a part 2.8 didn't know is in a kept line, where the picture's
            // voltage shift doesn't see it
            assert_eq!(
                written.body,
                body.replace(", voltage shift=1", ""),
                "{name}"
            );
            kept.push(name.to_owned());
        }
        assert!(parsed.style.is_none(), "{name}: the style is the drawing's");
        // with the drawing beside it, every element comes back as it was
        let parsed =
            parse(body, Some((&was, &was_style))).unwrap_or_else(|e| panic!("{name}: {e}"));
        if parsed.raw.is_empty() {
            let again = CircuitModel::read(&parsed.model).unwrap_or_default();
            let drawn = |m: &CircuitModel| -> Vec<Element> {
                m.elements
                    .iter()
                    .filter(|el| match el {
                        Element::Wire(w) => w.points.len() > 1,
                        Element::Annotation(a) => !a.points.is_empty(),
                        _ => true,
                    })
                    .cloned()
                    .collect()
            };
            let mut by_id = drawn(&again);
            by_id.sort_by(|a, b| a.id().cmp(b.id()));
            let mut want = drawn(&was);
            want.sort_by(|a, b| a.id().cmp(b.id()));
            assert_eq!(by_id, want, "{name}");
        }
    }
    // only what the canvas doesn't draw is kept as lines: a part 2.8 didn't know
    assert_eq!(kept, ["nodes"], "{kept:?}");
}

#[test]
fn an_ohm_sign_reads_back_bare_or_as_its_command() {
    for value in ["10 kΩ", "10 k\\ensuremath{\\Omega}"] {
        let body = format!(
            "\\begin{{circuitikz}}[american, american inductors, american resistors, american voltages, voltage dir=noold]\n\\ctikzset{{label/align=smart, diode=empty, bipoles/length=1.4cm}}\n\\draw (0,0) to[R, l={{$R$}}, a={{${value}$}}] (2,0);\n\\end{{circuitikz}}"
        );
        let parsed = parse(&body, None).unwrap_or_else(|e| panic!("{e}"));
        assert!(parsed.raw.is_empty(), "{value}: {:?}", parsed.raw);
        let model = parsed.model.to_string();
        assert!(model.contains("10 kΩ"), "{model}");
    }
}

#[test]
fn a_new_picture_reads_its_style_and_what_was_typed() {
    let picture = "\\begin{circuitikz}[european, cute inductors, european resistors, european voltages, voltage dir=RP, ieee ports]
\\ctikzset{label/align=rotate, diode=full, bipoles/length=1.2cm}
\\node[nmos] (M1) at (1,1) {};
\\draw (M1.D) to[R, l={$R_D$}, a={$\\qty{10}{\\kilo\\ohm}$}] (1,3);
\\draw (0,1) -- (M1.G);
% a note
\\fill[red] (0,0) circle (2pt);
\\node[circ] at (M1.D) {};
\\end{circuitikz}";
    let parsed = parse(picture, None).unwrap_or_else(|e| panic!("{e}"));
    let (model, style) = read(&parsed);
    assert_eq!(
        Value::Object(style.to_map()),
        json!({ "preset": "european", "inductors": "cute", "voltageDir": "RP", "logic": "ieee",
            "diodes": "full", "labels": "rotate", "length": 1.2 })
    );
    let Some(Element::Node(nmos)) = model.find("e1") else {
        panic!("no transistor: {model:?}")
    };
    assert_eq!(nmos.name.as_deref(), Some("M1"));
    let Some(Element::Path(r)) = model.find("e2") else {
        panic!("no resistor")
    };
    assert_eq!(r.a, End::pin("e1", "D"));
    assert_eq!(r.label.as_ref().map(|l| l.text.as_str()), Some("R_D"));
    assert_eq!(r.value.as_deref(), Some("\\qty{10}{\\kilo\\ohm}"));
    assert_eq!(model.junctions, [End::pin("e1", "D")]);
    assert_eq!(
        parsed.raw,
        [RawBlock {
            anchor: Anchor::In("e3".into()),
            text: "% a note\n\\fill[red] (0,0) circle (2pt);\n".into()
        }]
    );
    // written again, the lines it kept are where they were
    assert_eq!(circuit_code(&model, style, &parsed.raw).body, picture);
}

#[test]
fn code_the_canvas_cannot_take_says_why() {
    assert!(parse("\\begin{tikzpicture}\n\\end{tikzpicture}", None).is_err());
    assert!(
        parse(
            "\\begin{circuitikz}[american]\n\\draw (0,0) -- (1,0);",
            None
        )
        .is_err()
    );
    let scaled = "\\begin{circuitikz}[american, american inductors, american resistors, american voltages, voltage dir=noold, scale=2]
\\ctikzset{label/align=smart, diode=empty, bipoles/length=1.4cm}
\\end{circuitikz}";
    assert_eq!(parse(scaled, None).map_err(|e| e.line), Err(Some(1)));
    assert!(looks_like_a_circuit("\n\\begin{circuitikz}[american]\n"));
    assert!(!looks_like_a_circuit("\\begin{tikzpicture}"));
}

#[test]
fn a_line_whose_part_has_gone_is_kept_with_what_held_it() {
    let picture = "\\begin{circuitikz}[american, american inductors, american resistors, american voltages, voltage dir=noold]
\\ctikzset{label/align=smart, diode=empty, bipoles/length=1.4cm}
\\node[nmos] (M1) at (1,1) {text};
\\draw (0,1) -- (M1.G);
\\draw (0,0) -- (2,0);
\\end{circuitikz}";
    let parsed = parse(picture, None).unwrap_or_else(|e| panic!("{e}"));
    let (model, style) = read(&parsed);
    assert_eq!(model.elements.len(), 1, "{model:?}");
    assert_eq!(crate::studio::raw_lines(&parsed.raw), 2);
    assert_eq!(
        circuit_code(&model, style, &parsed.raw)
            .body
            .lines()
            .count(),
        6
    );
}
