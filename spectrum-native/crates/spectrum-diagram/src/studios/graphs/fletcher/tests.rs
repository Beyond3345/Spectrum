//! The fletcher writer and parser against 2.8's own check file (`fletcher.check.ts`) and the
//! starters 2.8 writes with it: every case the check makes, then the files it saves and reads back.

use super::super::model::{FLETCHER_SHAPES, FlowModel};
use super::*;
use crate::catalogue::starter;
use crate::format::{DiagramLanguage, Drawing, drawn_text, js_json, read_diagram_file};
use serde_json::{Value, json};

mod parser;

#[allow(clippy::needless_pass_by_value, reason = "json!(…) at every call")]
fn merge(base: &mut Value, over: Value) {
    let Some(map) = over.as_object() else {
        return;
    };
    for (key, value) in map {
        base[key] = value.clone();
    }
}

/// 2.8's `box` helper: a rectangle with the given fields over it.
fn b(id: &str, over: Value) -> Value {
    let mut item = json!({
        "id": id, "shape": "rectangle", "x": 0.0, "y": 0.0, "w": 8.0, "h": 4.0, "text": ""
    });
    merge(&mut item, over);
    item
}

/// 2.8's `link` helper: right to left, straight, an arrow at its end.
fn l(id: &str, from: &str, to: &str, over: Value) -> Value {
    let mut item = json!({
        "id": id, "from": from, "to": to, "fromSide": "r", "toSide": "l",
        "route": "straight", "heads": "end"
    });
    merge(&mut item, over);
    item
}

#[allow(clippy::needless_pass_by_value, reason = "vec![…] at every call")]
fn model(boxes: Vec<Value>, links: Vec<Value>) -> Value {
    json!({ "boxes": boxes, "links": links })
}

fn written(model: &Value, typst_version: &str) -> String {
    code(model, &[], typst_version).unwrap().body
}

fn has(body: &str, line: &str, what: &str) {
    assert!(body.contains(line), "{what}: {line}\n{body}");
}

/// The check's own model: a shape of each kind and every route.
fn checked() -> Value {
    model(
        vec![
            b("n1", json!({ "text": "Start here" })),
            b(
                "n2",
                json!({
                    "shape": "rounded", "x": 12.0, "y": 4.0,
                    "text": "A [bracket] #tag \\ $x$", "fill": "#eeeeee"
                }),
            ),
            b(
                "n3",
                json!({ "shape": "circle", "x": 0.0, "y": 8.0, "w": 6.0, "h": 6.0, "text": "c" }),
            ),
            b(
                "n4",
                json!({ "shape": "diamond", "x": 8.0, "y": 8.0, "w": 10.0, "h": 6.0, "text": "d" }),
            ),
            b(
                "n5",
                json!({ "shape": "parallelogram", "x": 20.0, "y": 8.0, "w": 10.0, "h": 5.0, "text": "p" }),
            ),
            b(
                "n6",
                json!({ "shape": "text", "x": 0.0, "y": 16.0, "w": 8.0, "h": 4.0, "text": "label" }),
            ),
            b(
                "n7",
                json!({ "shape": "maths", "x": 12.0, "y": 16.0, "w": 8.0, "h": 4.0, "text": "x + y" }),
            ),
        ],
        vec![
            l("e1", "n1", "n2", json!({ "label": "yes" })),
            l(
                "e2",
                "n1",
                "n2",
                json!({ "route": "curved", "heads": "both" }),
            ),
            l(
                "e3",
                "n2",
                "n3",
                json!({
                    "fromSide": "b", "toSide": "t", "route": "angled", "heads": "start", "dash": "dashed"
                }),
            ),
            l(
                "e4",
                "n3",
                "n4",
                json!({ "heads": "none", "dash": "dotted", "label": "no" }),
            ),
        ],
    )
}

#[test]
fn the_fletcher_each_typst_version_can_load() {
    assert_eq!(
        ["", "0.15.1", "0.14.2", "0.13.1", "0.12.0"].map(fletcher_for),
        ["0.5.8", "0.5.8", "0.5.8", "0.5.8", "0.5.5"]
    );
    assert_eq!(fletcher_for("0.11.0"), "0.5.5");
    assert_eq!(fletcher_for("0.13"), "0.5.8");
    assert_eq!(
        fletcher_for("0.13.0-beta"),
        "0.5.8",
        "a suffix is read as 0, as 2.8's Number('0-beta') is NaN and NaN || 0 is 0"
    );
    assert_eq!(fletcher_for("nonsense"), "0.5.5");
}

#[test]
fn a_diagram_of_every_shape_reads_as_2_8_writes_it() {
    let body = written(&checked(), "0.15.1");
    has(
        &body,
        "#import \"@preview/fletcher:0.5.8\" as fletcher: diagram, node, edge",
        "the import line",
    );
    has(
        &body,
        "#set page(width: auto, height: auto, margin: 4pt) if sys.inputs.at(\"spectrum-diagram\", default: \"\") == \"standalone\"",
        "the standalone page",
    );
    has(
        &body,
        "node((1cm, -0.5cm), [Start here], shape: fletcher.shapes.rect, width: 2cm, height: 1cm, name: <n1>),",
        "a rectangle at its centre",
    );
    // its markup escaped, its $…$ maths kept as maths
    has(
        &body,
        "[A \\[bracket\\] \\#tag \\\\ $x$], shape: fletcher.shapes.rect, corner-radius: 4pt, width: 2cm, height: 1cm, fill: rgb(\"#eeeeee\")",
        "a rounded, filled box with its text escaped",
    );
    // a box lower on the canvas is lower on the page: fletcher's lengths, like TikZ's, go up
    has(
        &body,
        "node((0.75cm, -2.75cm), [c]",
        "the second row below the first",
    );
}

#[test]
fn sizes_and_plain_labels_are_the_canvas_s() {
    let body = written(&checked(), "");
    // a circle by its radius (a width and height would be the circle through their corners), a diamond's and a
    // parallelogram's outline through the box's corners (fit 0), the parallelogram slanting as TikZ's angle=70
    has(
        &body,
        "shape: fletcher.shapes.circle, radius: 0.75cm, name",
        "a circle is as wide as it is tall",
    );
    has(
        &body,
        "shape: fletcher.shapes.diamond.with(fit: 0), width: 2.5cm, height: 1.5cm",
        "a diamond",
    );
    has(
        &body,
        "shape: fletcher.shapes.parallelogram.with(fit: 0, angle: 36.05deg), width: 2.5cm, height: 1.25cm",
        "a parallelogram",
    );
    has(
        &body,
        "node((1cm, -4.5cm), [label], shape: fletcher.shapes.rect, width: 2cm, height: 1cm, stroke: none, fill: none, name: <n6>),",
        "a text label, no box",
    );
    has(
        &body,
        "[$x + y$], shape: fletcher.shapes.rect",
        "maths in dollars",
    );
    assert!(
        written(&checked(), "0.12.0").starts_with("#import \"@preview/fletcher:0.5.5\""),
        "an older Typst gets an older fletcher"
    );
    assert!(
        written(&model(Vec::new(), Vec::new()), "").contains("  node-stroke: 0.4pt,"),
        "no boxes still makes a diagram"
    );
}

#[test]
fn arrows_take_their_marks_and_labels() {
    let body = written(&checked(), "");
    has(
        &body,
        "edge(<n1>, <n2>, \"->\", label: [yes], label-side: center),",
        "a straight arrow with a label",
    );
    has(
        &body,
        "edge(<n1>, <n2>, \"<->\", bend: 30deg),",
        "a curved two-headed arrow",
    );
    // one box's bottom level with the other's top: a right-angled arrow's corners are its ends, so it goes straight, as in TikZ
    has(
        &body,
        "edge(<n2>, <n3>, \"<--\"),",
        "a dashed arrow that starts, with no corner to turn",
    );
    has(
        &body,
        "edge(<n3>, <n4>, \"..\", label: [no], label-side: center),",
        "a dotted line with no heads",
    );
}

#[test]
fn text_keeps_its_maths_and_escapes_its_markup() {
    // a box's lines and an edge label's as Typst linebreaks, maths in each kept
    let broken = written(
        &model(
            vec![
                b("a", json!({ "text": "Two\nlines $x_1$\n" })),
                b("b", json!({ "x": 12.0 })),
            ],
            vec![l("e", "a", "b", json!({ "label": "50% & $y$\nnext" }))],
        ),
        "",
    );
    has(
        &broken,
        "[Two \\ lines $x_1$], shape",
        "two lines, one with maths",
    );
    has(
        &broken,
        "label: [50% & $y$ \\ next]",
        "a label of two lines",
    );
    // Typst maths as typed: \/ is a slash, not an escaped backslash and a fraction
    has(
        &written(
            &model(
                vec![b("a", json!({ "text": "$m = (l + h) \\/ 2$" }))],
                Vec::new(),
            ),
            "",
        ),
        "[$m = (l + h) \\/ 2$]",
        "a slash in maths",
    );
    // a // would comment out the rest of the line, and @, <, the backtick and a leading * start a reference, label,
    // raw text or bold
    let marked = written(
        &model(
            vec![
                b("m1", json!({ "text": "*Total @ref <x> `y` a/b" })),
                b("m2", json!({})),
            ],
            vec![l("m", "m1", "m2", json!({ "label": "yes // no" }))],
        ),
        "",
    );
    has(
        &marked,
        "[\\*Total \\@ref \\<x> \\`y\\` a\\/b]",
        "a box's markup escaped",
    );
    has(&marked, "label: [yes \\/\\/ no]", "a label's // escaped");
}

/// Two boxes, the second where the case puts it, and a right-angled arrow between them.
fn angled(to: Value, over: Value) -> String {
    let mut route = json!({ "route": "angled" });
    merge(&mut route, over);
    written(
        &model(
            vec![b("a", json!({})), b("b", to)],
            vec![l("e", "a", "b", route)],
        ),
        "",
    )
}

#[test]
fn right_angled_arrows_turn_at_the_corners_tikz_uses() {
    // an angled link's corners: on the way between boxes in line, and none that would sit on a box (fletcher: “Adjacent
    // vertices must be distinct”)
    has(
        &angled(json!({ "y": 12.0 }), json!({})),
        "edge(<a>, <b>, \"->\"),",
        "one under the other: both corners on the boxes, straight",
    );
    has(
        &angled(json!({ "x": 16.0 }), json!({})),
        "edge(<a>, (3cm, -0.5cm), <b>, \"->\"),",
        "side by side: straight on through the halfway corner",
    );
    has(
        &angled(json!({ "x": 16.0 }), json!({ "toSide": "t" })),
        "edge(<a>, <b>, \"->\"),",
        "its one corner on the box it goes to: left out",
    );
    has(
        &angled(json!({ "x": 16.0, "y": 12.0 }), json!({ "toSide": "t" })),
        "edge(<a>, (5cm, -0.5cm), <b>, \"->\"),",
        "across, then down: one corner",
    );
    has(
        &angled(json!({ "x": 16.0, "y": 12.0 }), json!({ "fromSide": "b" })),
        "edge(<a>, (1cm, -3.5cm), <b>, \"->\"),",
        "down, then across",
    );
    has(
        &angled(json!({ "x": 16.0, "y": 12.0 }), json!({})),
        "edge(<a>, (3cm, -0.5cm), (3cm, -3.5cm), <b>, \"->\"),",
        "across, down halfway, across: two corners",
    );
    has(
        &angled(json!({ "x": 16.0, "y": 12.0 }), json!({ "toSide": "r" })),
        "edge(<a>, (6.5cm, -0.5cm), (6.5cm, -3.5cm), <b>, \"->\"),",
        "both right: round past the further one",
    );
    has(
        &angled(
            json!({ "x": 16.0, "y": 12.0 }),
            json!({ "fromSide": "l", "toSide": "l" }),
        ),
        "edge(<a>, (-0.5cm, -0.5cm), (-0.5cm, -3.5cm), <b>, \"->\"),",
        "both left",
    );
    has(
        &angled(
            json!({ "x": 16.0, "y": 12.0 }),
            json!({ "fromSide": "t", "toSide": "t" }),
        ),
        "edge(<a>, (1cm, 0.5cm), (5cm, 0.5cm), <b>, \"->\"),",
        "both up",
    );
    has(
        &angled(
            json!({ "x": 16.0, "y": 12.0 }),
            json!({ "fromSide": "b", "toSide": "b" }),
        ),
        "edge(<a>, (1cm, -4.5cm), (5cm, -4.5cm), <b>, \"->\"),",
        "both down",
    );
}

#[test]
fn labels_sit_along_a_route_as_fletcher_shares_it() {
    // fletcher shares label-pos evenly among the legs: legs of 1, 3 and 1 cm, so TikZ's middle is halfway along the second
    let labelled = |over: Value| {
        let mut options = json!({ "route": "angled", "label": "x" });
        merge(&mut options, over);
        written(
            &model(
                vec![b("a", json!({})), b("b", json!({ "x": 16.0, "y": 12.0 }))],
                vec![l("e", "a", "b", options)],
            ),
            "",
        )
    };
    has(
        &labelled(json!({})),
        "\"->\", label: [x], label-side: center, label-pos: 0.5),",
        "the middle, written",
    );
    has(
        &labelled(json!({ "labelPos": 0.1 })),
        "label-pos: 0.167),",
        "10% along: half of the first leg",
    );
    has(
        &labelled(json!({ "labelPos": 0.9 })),
        "label-pos: 0.833),",
        "90% along: half of the last",
    );
    has(
        &labelled(json!({ "labelPos": 0.4 })),
        "label-pos: 0.444),",
        "40% along: a third of the second",
    );
    has(
        &labelled(json!({ "toSide": "t" })),
        "label-pos: 0.458),",
        "one corner: legs of 3 and 2.5 cm, the middle 11/12 along the first",
    );
}

#[test]
fn a_lines_colour_thickness_and_dash_reach_its_stroke() {
    let styled = written(
        &model(
            vec![
                b(
                    "s1",
                    json!({ "stroke": "#cc0000", "width": 1.2, "dash": "dashed", "text": "a" }),
                ),
                b("s2", json!({ "dash": "dotted", "text": "b" })),
                b(
                    "s3",
                    json!({ "shape": "text", "stroke": "#0000cc", "text": "blue" }),
                ),
                b(
                    "s4",
                    json!({ "shape": "maths", "stroke": "#0000cc", "text": "x" }),
                ),
            ],
            vec![
                l(
                    "s",
                    "s1",
                    "s2",
                    json!({ "stroke": "#00aa00", "width": 2.0, "dash": "dashed" }),
                ),
                l("t", "s2", "s1", json!({ "width": 0.8 })),
            ],
        ),
        "",
    );
    has(
        &styled,
        "stroke: (paint: rgb(\"#cc0000\"), thickness: 1.2pt, dash: \"dashed\"), name: <s1>",
        "a coloured, thicker, dashed box",
    );
    has(
        &styled,
        "stroke: (dash: \"dotted\"), name: <s2>",
        "a dotted box at the default colour and thickness",
    );
    has(
        &styled,
        "node((1cm, -0.5cm), text(fill: rgb(\"#0000cc\"))[blue], shape: fletcher.shapes.rect, width: 2cm, height: 1cm, stroke: none",
        "a label’s text colour",
    );
    has(
        &styled,
        "text(fill: rgb(\"#0000cc\"))[$x$]",
        "maths in a colour",
    );
    has(
        &styled,
        "edge(<s1>, <s2>, \"-->\", stroke: (paint: rgb(\"#00aa00\"), thickness: 2pt)),",
        "a coloured, thicker dashed edge, its dash in the marks",
    );
    has(
        &styled,
        "edge(<s2>, <s1>, \"->\", stroke: (thickness: 0.8pt)),",
        "a thinner edge",
    );
}

/// The automata, flowchart and model architecture shapes fletcher has, with loops and a missing
/// node.
fn shapes() -> Value {
    model(
        vec![
            b(
                "q0",
                json!({ "shape": "state", "w": 5.0, "h": 5.0, "text": "q_0", "initial": "l" }),
            ),
            b(
                "q1",
                json!({
                    "shape": "accepting", "x": 14.0, "w": 5.0, "h": 5.0, "text": "q_1", "initial": "t"
                }),
            ),
            b(
                "d1",
                json!({ "shape": "cylinder", "x": 26.0, "w": 6.0, "h": 6.0, "text": "Data" }),
            ),
            b(
                "d2",
                json!({ "shape": "trapezium", "x": 0.0, "y": 10.0, "text": "Manual", "wrap": true }),
            ),
            b(
                "o1",
                json!({ "shape": "operator", "x": 12.0, "y": 10.0, "w": 3.0, "h": 3.0, "text": "times.o" }),
            ),
            b(
                "c1",
                json!({
                    "shape": "container", "x": -2.0, "y": 8.0, "w": 22.0, "h": 12.0,
                    "text": "Block", "repeat": "N"
                }),
            ),
        ],
        vec![
            l("e1", "q0", "q1", json!({ "route": "bend", "label": "a" })),
            l("e2", "q1", "q0", json!({ "route": "bend" })),
            l("e3", "q0", "q0", json!({ "fromSide": "t", "toSide": "t" })),
            l(
                "e4",
                "q1",
                "q1",
                json!({ "fromSide": "b", "toSide": "b", "route": "curved" }),
            ),
            l("e5", "q1", "gone", json!({})),
        ],
    )
}

#[test]
fn the_shapes_fletcher_has_and_their_own_lines() {
    let body = written(&shapes(), "");
    let lines: Vec<&str> = body.lines().collect();
    // the container first, under the rest, its title in its top-left corner and its ×N beside it
    assert_eq!(
        [lines[4], lines[5]],
        [
            "  node((2.25cm, -3.5cm), box(width: 5.5cm, height: 3cm, inset: 4pt, align(top + left)[Block]), shape: fletcher.shapes.rect, corner-radius: 4pt, width: 5.5cm, height: 3cm, inset: 0pt, layer: -1, name: <c1>),",
            "  node((5.5cm, -3.5cm), [$times N$], stroke: none, fill: none),",
        ]
    );
    has(
        &body,
        "node((0.625cm, -0.625cm), [$q_0$], shape: fletcher.shapes.circle, radius: 0.625cm, name: <q0>),",
        "a state, its text maths",
    );
    has(
        &body,
        "edge((-0.75cm, -0.625cm), <q0>, \"->\"),",
        "a start arrow from the left",
    );
    has(
        &body,
        "shape: fletcher.shapes.circle, radius: 0.625cm, extrude: (-2.5, 0), name: <q1>),",
        "an accepting state, a double circle",
    );
    has(
        &body,
        "edge((4.125cm, 0.75cm), <q1>, \"->\"),",
        "a start arrow from above",
    );
    // its ends a quarter of its width deep and inside the box, as TikZ's aspect=0.25 and the canvas draw them
    has(
        &body,
        "[Data], shape: fletcher.shapes.cylinder.with(tilt: 14.48deg, fit: 0), width: 1.5cm, height: 1.125cm",
        "a cylinder",
    );
    has(
        &body,
        "box(width: 1.75cm)[Manual], shape: fletcher.shapes.trapezium.with(fit: 0, angle: 36.05deg), width: 2cm, height: 1cm",
        "a trapezium, its text wrapped",
    );
    has(
        &body,
        "[$times.o$], shape: fletcher.shapes.circle, radius: 0.375cm",
        "an operator circle",
    );
    has(
        &body,
        "edge(<q0>, <q1>, \"->\", bend: 20deg, label: [a], label-side: center),",
        "a bent arrow",
    );
    has(
        &body,
        "edge(<q1>, <q0>, \"->\", bend: 20deg),",
        "and the one back, to its own left",
    );
    has(
        &body,
        "edge(<q0>, <q0>, \"->\", bend: 130deg, loop-angle: 90deg),",
        "a loop above",
    );
    has(
        &body,
        "edge(<q1>, <q1>, \"->\", bend: 130deg, loop-angle: -90deg),",
        "a loop below, whatever its route says",
    );
    has(
        &written(
            &model(
                vec![b("d2", json!({ "shape": "cylinder", "w": 12.0, "h": 2.0 }))],
                Vec::new(),
            ),
            "",
        ),
        "width: 3cm, height: 0.25cm",
        "a flat cylinder keeps a height, as fletcher divides by it",
    );
    has(
        &written(
            &model(vec![b("d1", json!({ "shape": "cylinder" }))], Vec::new()),
            "0.12.0",
        ),
        "[], shape: fletcher.shapes.rect, width: 2cm, height: 1cm,",
        "fletcher 0.5.5 has no cylinder: a box its full size",
    );
    assert!(
        !body.contains("gone"),
        "an edge to a missing node is left out"
    );
    assert_eq!(
        lines.iter().filter(|line| line.trim() == ",").count(),
        0,
        "without an empty line in its place"
    );
}

/// 2.5's shapes: a terminal, a gain, a takeoff point, manual input, an off-page connector and a
/// swimlane, with a sign on two of the edges.
fn parts() -> Value {
    model(
        vec![
            b("t1", json!({ "shape": "terminal", "text": "Start" })),
            b(
                "g1",
                json!({ "shape": "gain", "x": 12.0, "w": 6.0, "h": 6.0, "text": "K" }),
            ),
            b(
                "p1",
                json!({
                    "shape": "takeoff", "x": 22.0, "y": 1.0, "w": 2.0, "h": 2.0, "stroke": "#ff0000"
                }),
            ),
            b(
                "m1",
                json!({ "shape": "manualInput", "y": 8.0, "text": "Type" }),
            ),
            b(
                "o1",
                json!({ "shape": "offPage", "x": 12.0, "y": 8.0, "w": 4.0, "h": 4.0, "text": "A" }),
            ),
            b(
                "l1",
                json!({
                    "shape": "swimlane", "x": -2.0, "y": -4.0, "w": 16.0, "h": 24.0,
                    "text": "Student", "dir": "l"
                }),
            ),
        ],
        vec![
            l(
                "e1",
                "t1",
                "g1",
                json!({ "label": "r", "labelSide": "right", "labelPos": 0.3, "sign": "-" }),
            ),
            l("e2", "g1", "p1", json!({ "label": "u", "labelSide": "on" })),
            l("e3", "p1", "o1", json!({ "route": "angled", "sign": "+" })),
            l("e4", "m1", "o1", json!({ "labelSide": "left" })),
        ],
    )
}

#[test]
fn the_2_5_shapes_with_their_signs() {
    let body = written(&parts(), "");
    has(
        &body,
        "node((1cm, -0.5cm), [Start], shape: fletcher.shapes.pill, width: 2cm, height: 1cm, name: <t1>),",
        "a terminal, a pill",
    );
    has(
        &body,
        "node((3.75cm, -0.75cm), [$K$], shape: (node, extrude) => fletcher.cetz.draw.group(fletcher.cetz.draw.line((-0.75cm, 0.75cm), (0.75cm, 0cm), (-0.75cm, -0.75cm), close: true)), width: 1.5cm, height: 1.5cm, name: <g1>),",
        "a gain pointing right, its text maths",
    );
    has(
        &body,
        "node((5.75cm, -0.5cm), [], shape: fletcher.shapes.circle, radius: 0.6mm, inset: 0pt, stroke: none, fill: rgb(\"#ff0000\"), name: <p1>),",
        "a takeoff point, a dot 1.2 mm across in its colour",
    );
    has(
        &body,
        "[Type], shape: (node, extrude) => fletcher.cetz.draw.group(fletcher.cetz.draw.line((-1cm, 0.25cm), (1cm, 0.5cm), (1cm, -0.5cm), (-1cm, -0.5cm), close: true))",
        "manual input, its top sloping up",
    );
    has(
        &body,
        "[A], shape: (node, extrude) => fletcher.cetz.draw.group(fletcher.cetz.draw.line((-0.5cm, 0.5cm), (0.5cm, 0.5cm), (0.5cm, -0.1cm), (0cm, -0.5cm), (-0.5cm, -0.1cm), close: true))",
        "an off-page connector",
    );
    // a swimlane under the rest, its band's line and its title turned to read up the band on its left
    let lines: Vec<&str> = body.lines().collect();
    assert_eq!(
        lines[4..7],
        [
            "  node((1.5cm, -2cm), [], shape: fletcher.shapes.rect, width: 4cm, height: 6cm, inset: 0pt, layer: -1, name: <l1>),",
            "  edge((0.25cm, 1cm), (0.25cm, -5cm), \"-\"),",
            "  node((-0.125cm, -2cm), rotate(-90deg, reflow: true)[Student], stroke: none, fill: none),",
        ]
    );
    has(
        &body,
        "edge(<t1>, <g1>, \"->\", label: [r], label-side: right, label-pos: 0.3),",
        "a label on the right, 30% along",
    );
    has(
        &body,
        "edge(<t1>, <g1>, \"-\", stroke: none, label: [$-$], label-pos: 0.85, label-side: left),",
        "its sign on an edge with no line",
    );
    has(
        &body,
        "edge(<g1>, <p1>, \"->\", label: [u], label-side: center),",
        "a label on the line",
    );
    has(
        &body,
        "edge(<p1>, (4.375cm, -0.5cm), (4.375cm, -2.5cm), <o1>, \"-\", stroke: none, label: [$+$], label-pos: 0.827, label-side: left),",
        "a sign follows the route, 85% along it as in TikZ",
    );
    has(
        &body,
        "edge(<m1>, <o1>, \"->\"),",
        "a side with no label writes nothing",
    );
}

/// A starter written by 2.8.1: its file's text without the drawing's line, and its drawing.
fn starter_file(id: &str) -> (String, Drawing) {
    let starter = starter(id).unwrap();
    let read = read_diagram_file(starter.file_text().unwrap());
    (read.code, read.drawing.unwrap())
}

#[test]
fn the_fletcher_starters_are_written_as_2_8_writes_them() {
    for id in [
        "flowchart-typst",
        "state-machine-typst",
        "model-architecture-typst",
    ] {
        let (text, drawing) = starter_file(id);
        assert_eq!(written(drawing.model(), ""), text, "{id}");
        assert_eq!(
            drawn_text(
                DiagramLanguage::Typst,
                &code(drawing.model(), &[], "").unwrap()
            ),
            text,
            "{id}"
        );
    }
}

/// Two boxes side by side and an arrow between these sides.
fn between(route: &str, sides: (&str, &str), more: &Value) -> Value {
    let mut link = json!({ "id": "e1", "from": "n1", "to": "n2", "fromSide": sides.0,
        "toSide": sides.1, "route": route, "heads": "end" });
    link.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    json!({
        "boxes": [
            { "id": "n1", "shape": "rectangle", "x": 0, "y": 0, "w": 8, "h": 4, "text": "A" },
            { "id": "n2", "shape": "rectangle", "x": 16, "y": 0, "w": 8, "h": 4, "text": "B" }
        ],
        "links": [link]
    })
}

/// diagram-b-30: the picture's arrow leaves by the sides the canvas's does and bends its way.
#[test]
fn an_arrow_leaves_by_its_own_sides_and_bends_as_on_the_canvas() {
    for (route, sides, ends, bend) in [
        (
            "curved",
            ("b", "b"),
            "edge(<n1.south>, <n2.south>, ",
            "bend: -61deg",
        ),
        (
            "curved",
            ("t", "t"),
            "edge(<n1.north>, <n2.north>, ",
            "bend: 61deg",
        ),
        (
            "curved",
            ("b", "l"),
            "edge(<n1.south>, <n2.west>, ",
            "bend: -",
        ),
        ("curved", ("r", "l"), "edge(<n1>, <n2>, ", "bend: 30deg"),
        ("straight", ("r", "l"), "edge(<n1>, <n2>, ", ""),
        ("straight", ("t", "l"), "edge(<n1.north>, <n2.west>, ", ""),
    ] {
        let drawn = between(route, sides, &json!({}));
        let body = written(&drawn, "");
        assert!(body.contains(ends) && body.contains(bend), "{body}");
        // and is read back with them
        for current in [
            None,
            Some(&Drawing::new(
                DiagramLanguage::Typst,
                None,
                Map::new(),
                drawn.clone(),
                &[],
            )),
        ] {
            let parsed = parse(&body, current).unwrap();
            assert_eq!(parsed.raw, [], "{body}");
            assert_eq!(parsed.model["links"], drawn["links"], "{body}");
        }
    }
}

/// diagram-b-30: a line from a file of an older build stays on the canvas as it was typed.
#[test]
fn an_arrow_written_before_its_sides_were_is_still_read() {
    let now = written(
        &between("straight", ("r", "l"), &json!({ "label": "a" })),
        "",
    );
    let old = now.replace(", label-side: center", "");
    assert_ne!(now, old);
    let parsed = parse(&old, None).unwrap();
    assert_eq!(parsed.model["links"][0]["label"], "a", "{old}");
    assert_eq!(code(&parsed.model, &parsed.raw, "").unwrap().body, old);
}

/// Every shape has the sides an arrow names, whatever draws it.
#[test]
fn every_shapes_sides_compile() {
    let shapes = FLETCHER_SHAPES.iter();
    let mut boxes = Vec::new();
    let mut links = Vec::new();
    for (i, shape) in shapes.enumerate() {
        let id = format!("n{}", i + 1);
        boxes.push(
            json!({ "id": id, "shape": shape, "x": 12 * i, "y": 0, "w": 8, "h": 4, "text": "A" }),
        );
        if i > 0 {
            let side = ["t", "b"][i % 2];
            links.push(json!({ "id": format!("e{i}"), "from": format!("n{i}"), "to": id,
                "fromSide": side, "toSide": side, "route": "curved", "heads": "end", "label": "a" }));
        }
    }
    let body = written(&json!({ "boxes": boxes, "links": links }), "");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("t.typ"), &body).unwrap();
    let run = std::process::Command::new("typst")
        .args([
            "compile",
            "--input",
            "spectrum-diagram=standalone",
            "t.typ",
            "t.pdf",
        ])
        .current_dir(dir.path())
        .output();
    let Ok(run) = run else {
        eprintln!("skipped: needs typst");
        return;
    };
    let said = String::from_utf8_lossy(&run.stderr);
    if said.contains("failed to download") {
        eprintln!("skipped: needs fletcher");
        return;
    }
    assert!(run.status.success(), "{said}\n{body}");
}
