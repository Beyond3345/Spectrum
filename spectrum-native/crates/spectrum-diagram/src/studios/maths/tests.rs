//! The vector drawings 2.8 wrote, written again byte for byte: its fourteen starters, its
//! compatibility fixture, and the cases `tests/fixtures/dump/vectors.ts` runs through 2.8's own
//! code (every item kind and option, each notation, panels, label placements).

mod check;
mod edits;

use super::Maths;
use super::code::{read_style, vector_code};
use super::model::VectorModel;
use crate::catalogue;
use crate::format::{DiagramLanguage, read_diagram_file, tikz_document};
use crate::session::{Opened, Session};
use crate::studio::{CodeContext, Studio, Studios};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) const STARTERS: [&str; 14] = [
    "vectors",
    "vector-line",
    "vector-ratio",
    "vector-midpoints",
    "vector-projections",
    "vector-free-body",
    "vector-triangle-law",
    "vector-parallelogram-law",
    "vector-force-polygon",
    "vector-position-ij",
    "vector-cevians",
    "vector-angle",
    "vector-eqline",
    "vector-scalar-multiples",
];

pub(super) fn studios() -> Studios {
    Studios::new(vec![Arc::new(Maths)])
}

/// A 2.8 file opens drawn, writes the same text, and saves untouched byte for byte.
fn round_trips(name: &str, file: &str) {
    let read = read_diagram_file(file);
    let drawing = read.drawing.unwrap_or_else(|| panic!("{name}: no drawing"));
    assert!(!read.edited, "{name}: reads as edited");
    let code = Maths
        .to_code(&drawing, &[], &CodeContext::default())
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(tikz_document(&code, ""), read.code, "{name}: the code");
    let session = Session::open(
        file,
        DiagramLanguage::Tikz,
        &studios(),
        CodeContext::default(),
    );
    assert_eq!(session.opened(), Opened::Drawn, "{name}");
    assert_eq!(session.file_text(), file, "{name}: saved untouched");
    assert!(
        !session.scene().items.is_empty() || matches!(name, "vectors" | "commutative"),
        "{name}: nothing drawn"
    );
}

#[test]
fn the_starters_are_written_as_2_8_wrote_them() {
    for id in STARTERS {
        let starter = catalogue::starter(id).unwrap_or_else(|| panic!("no starter {id}"));
        round_trips(id, starter.file_text().expect("a 2.8 file"));
    }
}

#[test]
fn the_2_0_fixture_still_opens_and_writes_as_it_did() {
    let fixtures: BTreeMap<String, String> =
        serde_json::from_str(include_str!("../../../tests/fixtures/compat.json")).unwrap();
    round_trips("vectors-1", &fixtures["figures/vectors-1.tex"]);
}

/// But for two cases of diagram-b-26 (an axis with over sixty ticks),
/// which hold what 3.1 writes instead.
#[test]
fn every_case_2_8_wrote_is_written_the_same() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../../tests/fixtures/vectors.json")).unwrap();
    assert!(cases.len() > 150, "{} cases", cases.len());
    let mut wrong = Vec::new();
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let model = VectorModel::read(&case["model"]).unwrap_or_else(|e| panic!("{name}: {e}"));
        let style = read_style(case["style"].as_object().unwrap());
        let code = vector_code(&model, &style);
        let list =
            |key: &str| -> Vec<String> { serde_json::from_value(case[key].clone()).unwrap() };
        if code.body != case["body"].as_str().unwrap()
            || code.packages != list("packages")
            || code.libraries != list("libraries")
        {
            wrong.push(format!(
                "── {name}\n{}\n── 2.8 wrote\n{}",
                code.body,
                case["body"].as_str().unwrap()
            ));
        }
        // where each point is, to the last bit: null where it's nowhere
        if let Some(places) = case["places"].as_object() {
            let resolved = model.resolve();
            for (id, at) in places {
                let got = resolved[id];
                #[allow(clippy::float_cmp, reason = "to the last bit")]
                let same = |got: f64, want: &Value| match want.as_f64() {
                    Some(want) => got == want,
                    None => !got.is_finite(),
                };
                assert!(
                    same(got.x, &at["x"]) && same(got.y, &at["y"]),
                    "{name}: {id} at {got:?}, 2.8 has {at}"
                );
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}

fn model_of(model: &Value) -> VectorModel {
    VectorModel::read(model).unwrap()
}

/// A starter's drawing, as 2.8 keeps it.
fn starter(id: &str) -> Value {
    let drawing = catalogue::starter(id).unwrap().drawing().unwrap();
    drawing.model().clone()
}

/// The lines 2.8's code writes for a drawing in a style, without their indentation.
fn body(model: &Value, style: &Value) -> Vec<String> {
    vector_code(&model_of(model), &read_style(style.as_object().unwrap()))
        .body
        .lines()
        .map(|line| line.trim_start().to_owned())
        .collect()
}

#[test]
fn venn_opens_on_conics_tab_renders_and_toggles_region_on_click() {
    let starter = catalogue::starter("venn").unwrap();
    let file = starter.file_text().unwrap();
    round_trips("venn", file);

    let mut session = Session::open(
        file,
        DiagramLanguage::Tikz,
        &studios(),
        CodeContext::default(),
    );
    let drawing = session.drawing().unwrap().clone();
    assert_eq!(Maths.tab_of(&drawing), 1);
    assert_ne!(session.scene().items.len(), 0);

    // Clicking inside set A only (around (-1.4, 0.0)) toggles shade1 from false -> true
    let toggled = session.gesture(&crate::scene::Gesture::Place {
        tool: "shade".into(),
        at: crate::scene::Pt::new(-1.4, 0.0),
    });
    assert!(toggled.is_some());
    assert_eq!(session.drawing().unwrap().model()["values"]["shade1"], true);
}

#[test]
fn tikzcd_starters_open_render_connect_edit_and_round_trip() {
    for id in [
        "commutative",
        "commutative-square",
        "pullback",
        "exact-sequence",
    ] {
        let starter = catalogue::starter(id).unwrap();
        let file = starter.file_text().unwrap();
        round_trips(id, file);
        let session = Session::open(
            file,
            DiagramLanguage::Tikz,
            &studios(),
            CodeContext::default(),
        );
        let drawing = session.drawing().unwrap().clone();
        assert_eq!(Maths.tab_of(&drawing), 2, "{id}");
        if id != "commutative" {
            assert!(!session.scene().items.is_empty(), "{id}");
        }
    }

    let square = catalogue::starter("commutative-square")
        .unwrap()
        .file_text()
        .unwrap();
    let mut session = Session::open(
        square,
        DiagramLanguage::Tikz,
        &studios(),
        CodeContext::default(),
    );
    // Add object at empty grid coordinate (col=2, row=0 -> x=4.0, y=0.0) and connect it from c2
    let added = session
        .gesture(&crate::scene::Gesture::Place {
            tool: "cell".into(),
            at: crate::scene::Pt::new(4.0, 0.0),
        })
        .unwrap();
    let new_arrow = session
        .gesture(&crate::scene::Gesture::Connect {
            from: "c2".into(),
            to: added[0].clone(),
            from_port: None,
            to_port: None,
        })
        .unwrap();
    assert!(session.set_field(
        &new_arrow,
        "label",
        &crate::studio::FieldValue::Text("u".into())
    ));
    assert!(session.code().contains('u'));
}

/// Every word the vector drawing's tools, palette, commands, inspector and Style show has a
/// `diagram::maths` key, so it shows in the UI's language; symbols, TikZ's tip names, LaTeX's
/// sizes and typed names stay as they are.
#[test]
fn every_vector_label_has_a_key() {
    use crate::format::Drawing;
    use crate::studio::{Field, FieldKind};
    use spectrum_ui::i18n::{Locale, Message, diagram::maths::Key};
    let kept = |w: &str| {
        w.len() <= 1
            || w.starts_with('\\')
            || w.ends_with(" cm")
            || w.ends_with(" pt")
            || w.starts_with("esvect")
            || ["Stealth", "Latex", "To", "Triangle", "Open triangle", "Bar"].contains(&w)
    };
    let keyed = |w: &str| kept(w) || Key::ALL.iter().any(|k| k.text(Locale::EnAu) == w);
    // a thickness in pt is its label's words and (pt); a panel's rows are templates
    let has_key =
        |w: &str| keyed(w) || w.strip_suffix(" (pt)").is_some_and(keyed) || w.starts_with("Panel ");
    let mut missing = std::collections::BTreeSet::new();
    let unkeyed = |fields: &[Field]| {
        let mut out = Vec::new();
        for field in fields.iter().filter(|f| f.fold != Some("Coordinates")) {
            let mut words = vec![field.label.as_str()];
            words.extend(field.fold);
            if let FieldKind::Choice(options) = &field.kind {
                words.extend(options.iter().map(|(_, label)| label.as_str()));
            }
            out.extend(words.into_iter().filter(|w| !has_key(w)).map(str::to_owned));
        }
        out
    };
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../../tests/fixtures/vectors.json")).unwrap();
    for case in &cases {
        let style = case["style"].as_object().cloned().unwrap_or_default();
        let drawing = Drawing::new(
            DiagramLanguage::Tikz,
            Some("vectors"),
            style,
            case["model"].clone(),
            &[],
        );
        missing.extend(unkeyed(&Maths.style_fields(&drawing)));
        let mut ids: Vec<String> = ["panels", "points", "items"]
            .iter()
            .flat_map(|key| case["model"][key].as_array().into_iter().flatten())
            .filter_map(|v| v["id"].as_str().map(str::to_owned))
            .collect();
        for id in &ids {
            if let Some(inspector) = Maths.inspector(&drawing, std::slice::from_ref(id)) {
                missing.extend(unkeyed(&inspector.fields));
            }
        }
        ids.truncate(2);
        for selection in [&[][..], &ids[..1.min(ids.len())], &ids[..]] {
            missing.extend(
                Maths
                    .commands(&drawing, selection)
                    .into_iter()
                    .map(|c| c.label)
                    .filter(|w| !has_key(w)),
            );
        }
    }
    let tools = Maths.tools(0).into_iter().map(|t| t.label);
    let parts = Maths
        .palette(
            &catalogue::starter("vectors").unwrap().drawing().unwrap(),
            0,
        )
        .into_iter()
        .flat_map(|g| std::iter::once(g.label).chain(g.parts.into_iter().map(|p| p.label)));
    missing.extend(tools.chain(parts).filter(|w| !has_key(w)));
    assert!(missing.is_empty(), "no maths key for {missing:?}");
}
