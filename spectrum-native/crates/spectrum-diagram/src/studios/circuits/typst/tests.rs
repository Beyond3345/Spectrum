//! Zap codegen and its round trip: every kind the writer knows, the values and marks, raw lines,
//! the Typst version's import, blocks taken apart, and the studio's own door.

use super::*;
use crate::draw::P;
use crate::format::{DiagramLanguage, Drawing};
use crate::studio::{Anchor, CodeContext, RawBlock, Studio, raw_lines};
use crate::studios::circuits::Circuits;
use crate::studios::circuits::model::CircuitModel;
use serde_json::{Map, json};
use std::collections::HashSet;
use std::fmt::Write as _;

fn model() -> CircuitModel {
    CircuitModel::read(&json!({
        "elements": [
            { "id": "e1", "kind": "node", "type": "nmos", "at": { "x": 10, "y": 10 }, "name": "M1" },
            { "id": "e2", "kind": "path", "type": "resistor", "name": "R1",
              "a": { "x": 7, "y": 9 }, "b": { "x": 7, "y": 17 },
              "label": { "text": "R_1" }, "value": "10 kΩ" },
            { "id": "e3", "kind": "path", "type": "capacitor", "name": "C1",
              "a": { "x": 0, "y": 0 }, "b": { "x": 8, "y": 0 }, "label": { "text": "C_1" } },
            { "id": "e4", "kind": "path", "type": "inductor", "name": "L1",
              "a": { "x": 0, "y": -8 }, "b": { "x": 8, "y": -8 }, "label": { "text": "L_1" } },
            { "id": "e5", "kind": "path", "type": "voltage-source", "name": "V1",
              "a": { "x": 20, "y": 0 }, "b": { "x": 20, "y": -8 }, "label": { "text": "V_1" },
              "voltage": { "text": "v_1" } },
            { "id": "e6", "kind": "path", "type": "diode", "name": "D1",
              "a": { "x": 28, "y": 0 }, "b": { "x": 36, "y": 0 }, "label": { "text": "D_1" } },
            { "id": "e7", "kind": "node", "type": "op-amp", "at": { "x": 50, "y": 0 }, "name": "U1" },
            { "id": "e8", "kind": "node", "type": "ground", "at": { "x": 0, "y": 20 }, "name": "G1" },
            { "id": "e9", "kind": "node", "type": "text", "at": { "x": 30, "y": 20 },
              "text": "$V_{CC}$", "name": "T1" },
            { "id": "e10", "kind": "wire", "points": [{ "x": 0, "y": 0 }, { "x": 8, "y": 0 }],
              "routes": ["--"] },
            { "id": "e11", "kind": "path", "type": "polarised-capacitor", "name": "C2",
              "a": { "x": 40, "y": 30 }, "b": { "x": 48, "y": 30 } }
        ],
        "junctions": [{ "x": 8, "y": 0 }]
    }))
    .unwrap_or_default()
}

fn written(model: &CircuitModel, raw: &[RawBlock], version: &str) -> String {
    code(model, raw, version)
        .unwrap_or_else(|e| panic!("{e}"))
        .body
}

#[test]
fn the_zap_each_typst_version_can_load() {
    assert_eq!(zap_for(""), "0.6.0");
    assert_eq!(zap_for("0.14.0"), "0.6.0");
    assert_eq!(zap_for("0.15.1"), "0.6.0");
    assert_eq!(zap_for("0.13.0"), "0.4.0");
    assert_eq!(zap_for("0.12.0"), "0.4.0");
    // a 0.4 project gets the turning key its Zap knows
    let mut node = model();
    if let Some(Element::Node(nmos)) = node.find_mut("e1") {
        nmos.rotate = Some(90.);
    }
    assert!(
        written(&node, &[], "0.13.0").contains("rotate: 90deg"),
        "{}",
        written(&node, &[], "0.13.0")
    );
    assert!(written(&node, &[], "0.14.0").contains("angle: 90deg"));
    // 0.6 mirrors with a scale dictionary, 0.4 with two floats
    let mut flipped = node.clone();
    if let Some(Element::Path(diode)) = flipped.find_mut("e6") {
        diode.invert = true;
    }
    assert!(
        written(&flipped, &[], "0.13.0").contains("scale: (-1.0, 1.0)"),
        "{}",
        written(&flipped, &[], "0.13.0")
    );
    assert!(written(&flipped, &[], "0.14.0").contains("scale: (x: -1, y: 1)"));
}

#[test]
fn every_kind_is_written_as_a_zap_circuit() {
    let body = written(&model(), &[], "");
    for needle in [
        "#import \"@preview/zap:0.6.0\"",
        "#set page(width: auto, height: auto, margin: 4pt)",
        "#zap.circuit({",
        "import zap: *",
        "nmos(\"M1\", (2.5, 2.5), label: [M1])",
        "resistor(\"R1\", (1.75, 2.25), (1.75, 4.25), label: [$R_1$ \\ $10 \"kΩ\"$])",
        "capacitor(\"C1\", (0, 0), (2, 0), label: [$C_1$])",
        "inductor(\"L1\", (0, -2), (2, -2), label: [$L_1$])",
        "vsource(\"V1\", (5, 0), (5, -2), label: [$V_1$], u: $v_1$)",
        "diode(\"D1\", (7, 0), (9, 0), label: [$D_1$])",
        "opamp(\"U1\", (12.5, 0), label: [U1])",
        "ground(\"G1\", (0, 5))",
        "cetz.draw.content((7.5, 5), [$V_\"CC\"$], anchor: \"center\", name: \"T1\")",
        "wire((0, 0), (2, 0))",
        "cetz.draw.circle((2, 0), radius: 0.06, fill: black)",
        "capacitor(\"C2\", (10, 7.5), (12, 7.5), polarized: true)",
        "})",
    ] {
        assert!(body.contains(needle), "{needle}\n{body}");
    }
    // a siunitx value typed with macros reads as Typst maths too
    let mut model = model();
    if let Some(Element::Path(r)) = model.find_mut("e2") {
        r.value = Some("4.7<\\kilo\\ohm>".into());
    }
    assert!(
        written(&model, &[], "").contains("label: [$R_1$ \\ $4.7 \"k\"Omega$]"),
        "{}",
        written(&model, &[], "")
    );
}

#[test]
fn the_zap_circuit_reads_back_as_the_drawing() {
    let model = model();
    let body = written(&model, &[], "");
    let parsed = parse(&body, None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(raw_lines(&parsed.raw), 0, "{:?}", parsed.raw);
    let read = CircuitModel::read(&parsed.model).unwrap_or_default();
    let find = |kind: &str| {
        read.elements
            .iter()
            .find(|el| el.part_kind() == Some(kind))
            .unwrap_or_else(|| panic!("no {kind}"))
    };
    let Some(Element::Path(resistor)) = Some(find("resistor")) else {
        panic!("no resistor")
    };
    assert_eq!(
        (
            resistor.name.as_deref(),
            resistor.a.point(),
            resistor.b.point()
        ),
        (Some("R1"), Some(P::new(7., 9.)), Some(P::new(7., 17.)))
    );
    assert_eq!(
        resistor.label.as_ref().map(|l| l.text.as_str()),
        Some("R_1")
    );
    assert_eq!(resistor.value.as_deref(), Some("10 kΩ"));
    let Some(Element::Node(nmos)) = Some(find("nmos")) else {
        panic!("no transistor")
    };
    assert_eq!(
        (nmos.name.as_deref(), nmos.at),
        (Some("M1"), P::new(10., 10.))
    );
    let Some(Element::Node(text)) = Some(find("text")) else {
        panic!("no text")
    };
    assert_eq!(text.text.as_deref(), Some("$V_{CC}$"));
    let Some(Element::Path(source)) = Some(find("voltage-source")) else {
        panic!("no source")
    };
    assert_eq!(
        source.voltage.as_ref().map(|v| v.text.as_str()),
        Some("v_1")
    );
    find("polarised-capacitor");
    assert_eq!(read.junctions, [End::Point(P::new(8., 0.))]);
    // and writing it again gives the same picture
    let again = written(&read, &parsed.raw, "");
    assert_eq!(again, body);
}

#[test]
fn raw_lines_go_back_after_the_element_they_followed() {
    let model = model();
    let block = |key: &str, text: &str| RawBlock {
        anchor: Anchor::In(key.into()),
        text: text.into(),
    };
    let raw = [
        block("e2", "cetz.draw.bezier((0, 0), (1, 1)) // hand-kept\n"),
        block("gone", "// the element has gone\n"),
    ];
    let body = written(&model, &raw, "");
    let at = |needle: &str| body.find(needle).unwrap_or(usize::MAX);
    assert!(at("resistor(") < at("cetz.draw.bezier("), "{body}");
    assert!(at("cetz.draw.bezier(") < at("capacitor(\"C1\""), "{body}");
    assert!(body.contains("// the element has gone"), "{body}");
    // reading keeps a line the writer doesn't know, and puts it back where it was
    let parsed = parse(&body, None).unwrap_or_else(|e| panic!("{e}"));
    let kept: Vec<&str> = parsed.raw.iter().map(|block| block.text.trim()).collect();
    assert!(
        kept.iter().any(|line| line.contains("cetz.draw.bezier")),
        "{kept:?}"
    );
    assert!(
        kept.iter().any(|line| line.contains("element has gone")),
        "{kept:?}"
    );
    let again = written(
        &CircuitModel::read(&parsed.model).unwrap_or_default(),
        &parsed.raw,
        "",
    );
    assert!(
        again.contains("cetz.draw.bezier((0, 0), (1, 1))"),
        "{again}"
    );
}

#[test]
fn a_reusable_block_is_taken_apart_for_zap() {
    let mut model = CircuitModel::read(&json!({
        "elements": [
            { "id": "e1", "kind": "path", "type": "resistor", "name": "R1",
              "a": { "x": 0, "y": 0 }, "b": { "x": 8, "y": 0 }, "label": { "text": "R_1" } },
            { "id": "e2", "kind": "wire", "points": [{ "x": 0, "y": 0 }, { "x": -4, "y": 0 }],
              "routes": ["--"] },
            { "id": "e3", "kind": "wire", "points": [{ "x": 8, "y": 0 }, { "x": 12, "y": 0 }],
              "routes": ["--"] }
        ]
    }))
    .unwrap_or_default();
    let picks: HashSet<&str> = ["e1", "e2"].into_iter().collect();
    crate::studios::circuits::subcircuits::group(&mut model, &picks, &placeholder_shape);
    let body = written(&model, &[], "");
    assert!(!body.contains("spectrum/subcircuit"), "{body}");
    assert!(body.contains("resistor(\"R1\", (0, 0), (2, 0)"), "{body}");
    assert!(body.contains("wire((0, 0), (-1, 0))"), "{body}");
    // both instances of the same block would be taken apart the same way
    let mut twice = model.clone();
    let id = twice
        .elements
        .iter()
        .find(|el| el.sub_circuit().is_some())
        .map(|el| el.id().to_owned())
        .unwrap_or_default();
    if let Some(Element::SubCircuit(sub)) = twice.find(&id).cloned() {
        let mut copy = sub;
        copy.id = twice.new_id();
        copy.at = P::new(20., 0.);
        twice.elements.push(Element::SubCircuit(copy));
    }
    let body = written(&twice, &[], "");
    assert_eq!(body.matches("resistor(").count(), 2, "{body}");
}

#[test]
fn the_studio_writes_typst_when_the_drawing_is_typst() {
    let studio = Circuits::new();
    let model = model();
    let drawing = Drawing::new(
        DiagramLanguage::Typst,
        None,
        Map::new(),
        model.to_value(),
        &[],
    );
    assert!(studio.draws(&drawing));
    assert_eq!(studio.output(&drawing), "Typst (Zap)");
    // Zap's look isn't circuitikz's: no style rows and no TeX sheets to draw symbols
    assert_eq!(
        studio.style_fields(&drawing),
        [] as [crate::studio::Field; 0]
    );
    assert_eq!(studio.sheets(&drawing).len(), 0);
    // nor its annotations, which its code couldn't keep
    let mut offered = studio
        .palette(&drawing, 0)
        .into_iter()
        .flat_map(|g| g.parts);
    assert!(offered.all(|part| part.tool.starts_with("part:")));
    let code = studio
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap_or_default();
    assert!(code.body.starts_with("#import \"@preview/zap:0.6.0\""));
    assert_eq!(
        studio.recognises(&code.body, DiagramLanguage::Typst),
        Some("zap")
    );
    assert_eq!(
        studio.recognises("This is prose.", DiagramLanguage::Typst),
        None
    );
    let parsed = studio
        .parse(&code.body, DiagramLanguage::Typst, None)
        .unwrap_or_else(|e| panic!("{e}"));
    let read = CircuitModel::read(&parsed.model).unwrap_or_default();
    assert!(
        read.elements
            .iter()
            .any(|el| el.part_kind() == Some("resistor"))
    );
    // and a circuitikz drawing still says so
    let tikz = Drawing::new(
        DiagramLanguage::Tikz,
        Some("circuitikz"),
        Map::new(),
        model.to_value(),
        &[],
    );
    assert_eq!(studio.output(&tikz), "CircuiTikZ");
    assert_eq!(
        studio.recognises("\\begin{circuitikz}", DiagramLanguage::Tikz),
        Some("circuitikz")
    );
}

/// diagram-a-14: labels, values, texts, and parts Zap hasn't, as Typst takes them.
fn everyday_labels() -> CircuitModel {
    let parts = [
        ("resistor", "V_{out}", "4.7<\\kilo\\ohm>"),
        ("resistor", "Rin", "10 kΩ"),
        ("resistor", "R_{10}", "1e3 V"),
        ("capacitor", "\\frac{C_1}{2}", "5<\\volt\\per\\metre>"),
        ("inductor", "a // b", "10k"),
        ("switch-closed", "S_1 (on", "- 5"),
        ("diode", "$D_{on}$ // $", "50 %"),
        ("lamp", "$D_{on}$ is // on", "C:\\temp"),
        ("thermistor", "R_{th}", "http://x"),
        ("memristor", "", ""),
    ];
    let mut elements: Vec<_> = (0_i32..)
        .zip(parts)
        .map(|(i, (kind, label, value))| {
            json!({ "id": format!("e{i}"), "kind": "path", "type": kind,
                "a": { "x": 0, "y": 4 * i }, "b": { "x": 8, "y": 4 * i },
                "label": { "text": label }, "value": value,
                "voltage": { "text": "v_{in}" }, "current": { "text": "$i_{L}$ // $x$" } })
        })
        .collect();
    let texts = ["see // here", "- V_{CC} at $V_{CC}$", "$5 a_b", "= C:\\x"];
    for (i, text) in (20_i32..).zip(texts) {
        elements.push(
            json!({ "id": format!("e{i}"), "kind": "node", "type": "text",
            "at": { "x": 0, "y": 4 * i }, "text": text, "colour": "red!50" }),
        );
    }
    for (i, kind) in (30_i32..).zip(["transformer", "npn", "op-amp"]) {
        elements.push(json!({ "id": format!("e{i}"), "kind": "node", "type": kind,
            "at": { "x": 0, "y": 4 * i }, "name": "T/1_a" }));
    }
    CircuitModel::read(&json!({ "elements": elements, "junctions": [] })).unwrap_or_default()
}

#[test]
fn labels_and_parts_zap_has_not_are_written_as_typst_reads_them() {
    let body = written(&everyday_labels(), &[], "");
    for needle in [
        "label: [$V_\"out\"$ \\ $4.7 \"k\"Omega$], u: $v_\"in\"$",
        "label: [$\"Rin\"$ \\ $10 \"kΩ\"$]",
        "label: [$R_10$ \\ $\"1e3\" \"V\"$]",
        "switch(\"e5\", (0, 5), (2, 5), closed: true, ",
        "cetz.draw.content(\"e8.center\", [$R_\"th\"$ \\ http:\\/\\/x])",
        "[see \\/\\/ here]",
        "cetz.draw.content(\"T_1_a.center\", [T\\/1\\_a])",
    ] {
        assert!(body.contains(needle), "{needle}\n{body}");
    }
    // and what the canvas writes, it reads back
    let parsed = parse(&body, None).unwrap_or_else(|e| panic!("{e}"));
    let read = CircuitModel::read(&parsed.model).unwrap_or_default();
    let typed = |id: &str| match read.elements.iter().find(|el| el.name() == Some(id)) {
        Some(Element::Path(path)) => {
            let label = path.label.as_ref().map(|l| l.text.clone());
            (
                label.unwrap_or_default(),
                path.value.clone().unwrap_or_default(),
            )
        }
        _ => panic!("{id} isn't read: {:?}", parsed.raw),
    };
    let pair = |label: &str, value: &str| (label.to_owned(), value.to_owned());
    assert_eq!(typed("e0"), pair("V_{out}", "4.7<\\kilo\\ohm>"));
    assert_eq!(typed("e1"), pair("Rin", "10 kΩ"));
    assert_eq!(typed("e4"), pair("a//b", "10k"));
    assert_eq!(typed("e5"), pair("S_1(on", "- 5"));
}

/// The same through Typst itself, with stand-ins for Zap's and CeTZ's functions that only set
/// what they are given.
#[test]
fn typst_compiles_everyday_labels() {
    let body = written(&everyday_labels(), &[], "")
        .replace("@preview/zap:0.6.0", "zap.typ")
        .replace("import zap: *", "import \"zap.typ\": *");
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let names = [
        "resistor",
        "capacitor",
        "inductor",
        "switch",
        "diode",
        "lamp",
        "npn",
        "opamp",
    ];
    let mut zap = "#import \"cetz.typ\"\n#let circuit(body) = body\n".to_owned();
    for name in names {
        let _ = writeln!(
            zap,
            "#let {name}(..a) = a.named().values().filter(v => type(v) == content).join()"
        );
    }
    let draw = "#let rect(..a) = none\n#let content(at, body, ..a) = \
        { if type(at) == str { assert(at.ends-with(\".center\")) }; body }\n";
    for (name, text) in [
        ("zap.typ", zap.as_str()),
        ("cetz.typ", "#import \"draw.typ\"\n"),
        ("draw.typ", draw),
        ("t.typ", &body),
    ] {
        std::fs::write(dir.path().join(name), text).unwrap_or_else(|e| panic!("{e}"));
    }
    let run = std::process::Command::new("typst")
        .args(["compile", "t.typ", "t.pdf"])
        .current_dir(dir.path())
        .output();
    let Ok(run) = run else {
        eprintln!("skipped: needs typst");
        return;
    };
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{said}\n{body}");
}
