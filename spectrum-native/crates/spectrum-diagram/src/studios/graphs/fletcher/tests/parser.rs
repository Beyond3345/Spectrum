//! The fletcher parser against 2.8's starters: its own code reads back to the same model, and
//! every line it can't read is kept where it was.

use super::*;

#[test]
fn its_own_code_reads_back_to_the_same_model() {
    for id in [
        "flowchart-typst",
        "state-machine-typst",
        "model-architecture-typst",
    ] {
        let (text, drawing) = starter_file(id);
        let parsed = parse(&text, Some(&drawing)).unwrap();
        assert_eq!(parsed.raw.len(), 0, "{id}: {:?}", parsed.raw);
        assert_eq!(js_json(&parsed.model), js_json(drawing.model()), "{id}");
        let again = code_of(&FlowModel::read(&parsed.model).unwrap(), &parsed.raw, "");
        assert_eq!(again.body, text, "{id}");
    }
}

#[test]
fn lines_it_does_not_read_are_kept_where_they_were() {
    let (text, drawing) = starter_file("state-machine-typst");
    let edited = text
        .replace("#diagram(\n", "#diagram(\n  spacing: 1cm,\n")
        .replace(
            "  node((0.625cm, -0.625cm), [$q_0$]",
            "  // my note\n  node((0.625cm, -0.625cm), [$q_0$]",
        )
        .replace(
            "  edge(<n1>, <n2>, \"->\", bend: 20deg, label: [a], label-side: center),\n",
            "  edge(<n1>, <n2>, \"->\", bend: 20deg, label: [a], label-side: center),\n  edge(<n1>, (3cm, -3cm), <n2>, \"->\"),\n",
        );
    let parsed = parse(&edited, Some(&drawing)).unwrap();
    assert_eq!(
        parsed
            .raw
            .iter()
            .map(|block| (&block.anchor, block.text.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                &Anchor::In("<diagram>".into()),
                "  spacing: 1cm,\n  node-stroke: 0.4pt,\n  // my note\n"
            ),
            (
                &Anchor::In("e1".into()),
                "  edge(<n1>, (3cm, -3cm), <n2>, \"->\"),\n"
            ),
        ]
    );
    assert_eq!(
        js_json(&parsed.model),
        js_json(drawing.model()),
        "the drawing reads as it was"
    );
    let again = code_of(&FlowModel::read(&parsed.model).unwrap(), &parsed.raw, "");
    assert_eq!(again.body, edited, "every kept line is back in its place");
}

#[test]
fn a_line_changed_by_hand_is_kept_rather_than_rewritten() {
    let (text, drawing) = starter_file("state-machine-typst");
    // a node with an option this studio doesn't write: the whole line stays the user's
    let edited = text.replace(
        "radius: 0.625cm, name: <n1>",
        "radius: 0.625cm, stroke: thick, name: <n1>",
    );
    let parsed = parse(&edited, Some(&drawing)).unwrap();
    assert_eq!(
        parsed.model["boxes"].as_array().unwrap().len(),
        1,
        "n1 is no longer the canvas's"
    );
    // and its start arrow, which has no box to go to now
    let kept: String = parsed.raw.iter().map(|block| block.text.as_str()).collect();
    assert!(kept.contains("thick,") && kept.contains("edge((-0.75cm, -0.625cm), <n1>, \"->\")"));
    let again = code_of(&FlowModel::read(&parsed.model).unwrap(), &parsed.raw, "");
    assert_eq!(again.body, edited);
}

#[test]
fn code_that_cannot_be_read_says_where() {
    let error = parse("x", None).unwrap_err();
    assert!(error.message.contains("#diagram("));
    let broken = "#diagram(\n  node-stroke: 0.4pt,\n";
    let error = parse(broken, None).unwrap_err();
    assert_eq!(error.line, Some(2));
    assert!(
        code(&json!({ "boxes": "no" }), &[], "").is_err(),
        "a model that isn't a flowchart is refused"
    );
}
#[test]
fn a_file_with_no_drawing_reads_onto_a_canvas_of_its_own() {
    for id in [
        "flowchart-typst",
        "state-machine-typst",
        "model-architecture-typst",
    ] {
        let (text, _) = starter_file(id);
        let parsed = parse(&text, None).unwrap();
        assert_eq!(parsed.raw.len(), 0, "{id}: {:?}", parsed.raw);
        let again = code_of(&FlowModel::read(&parsed.model).unwrap(), &parsed.raw, "");
        assert_eq!(again.body, text, "{id}");
    }
    let (text, _) = starter_file("state-machine-typst");
    let parsed = parse(&text, None).unwrap();
    assert_eq!(
        parsed.model["boxes"][0]["shape"], "state",
        "maths in a circle is a state"
    );
    assert_eq!(parsed.model["boxes"][1]["shape"], "accepting");
    assert_eq!(
        parsed.model["boxes"][0]["initial"], "l",
        "the start arrow's side"
    );
    assert_eq!(
        parsed.model["links"]
            .as_array()
            .unwrap()
            .iter()
            .map(|link| link["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["e1", "e2", "e3", "e4"],
        "arrows get their own ids"
    );
}
