//! 2.8's `annotate.check.ts`, and every annotation 2.8 wrote in the fixture's pictures.

use super::*;
use crate::draw::P;
use crate::studio::{FieldValue, ToolKind};
use serde_json::{Value, json};

fn ann(mut value: Value) -> Annotation {
    if value.get("id").is_none() {
        value["id"] = json!("");
    }
    serde_json::from_value(value).unwrap()
}

fn pts(xy: &[(f64, f64)]) -> Vec<P> {
    xy.iter().map(|(x, y)| P::new(*x, *y)).collect()
}

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/circuits.json")).unwrap()
}

#[test]
fn each_kind_is_written_as_2_8_wrote_it() {
    let cases = [
        (
            json!({"shape": "line", "points": [{"x": 0, "y": 0}, {"x": 4, "y": 0}]}),
            "\\draw (0,0) -- (1,0);",
        ),
        (
            json!({"shape": "line", "points": [{"x": 9, "y": 18}, {"x": 9, "y": 16}, {"x": 13, "y": 16}], "arrows": "->", "width": "thick", "colour": "#b0392c"}),
            "\\draw[-{Latex[length=2mm]}, draw={rgb,255:red,176;green,57;blue,44}, thick] (2.25,4.5) -- (2.25,4) -- (3.25,4);",
        ),
        (
            json!({"shape": "line", "points": [{"x": 0, "y": 0}, {"x": 4, "y": 0}], "arrows": "<->", "head": "stealth", "headSize": "large"}),
            "\\draw[{Stealth[length=3mm]}-{Stealth[length=3mm]}] (0,0) -- (1,0);",
        ),
        (
            json!({"shape": "line", "points": [{"x": 0, "y": 0}, {"x": 4, "y": 0}], "arrows": "<-", "head": "triangle", "headSize": "small"}),
            "\\draw[{Triangle[open, length=1.5mm]}-] (0,0) -- (1,0);",
        ),
        (
            json!({"shape": "line", "points": [{"x": 0, "y": 0}, {"x": 4, "y": 0}, {"x": 8, "y": 0}], "bend": -30, "dash": "dash dot", "colour": "magenta"}),
            "\\draw[draw=magenta, dash dot] (0,0) to[bend right=30] (1,0) to[bend right=30] (2,0);",
        ),
        (
            json!({"shape": "rect", "points": [{"x": 4, "y": -2}, {"x": -4, "y": 2}], "dash": "dashed"}),
            "\\draw[dashed] (-1,-0.5) rectangle (1,0.5);",
        ),
        (
            json!({"shape": "rect", "points": [{"x": -3, "y": -5}, {"x": 3, "y": 5}], "rounded": true, "fill": "blue", "loop": "cw"}),
            "\\draw[rounded corners=2.5mm, fill=blue, fill opacity=0.15] (-0.75,-1.25) rectangle (0.75,1.25);\n\\draw[-{Latex[length=2mm]}] (0.75,0.15) -- (0.75,-0.15);",
        ),
        (
            json!({"shape": "ellipse", "points": [{"x": -4, "y": -4}, {"x": 4, "y": 4}], "loop": "ccw", "dash": "dashed", "colour": "red", "width": "thick"}),
            "\\draw[draw=red, dashed, thick] (0,0) ellipse [x radius=1, y radius=1];\n\\draw[-{Latex[length=2mm]}, draw=red, thick] (1,-0.15) -- (1,0.15);",
        ),
        (
            json!({"shape": "cross", "points": [{"x": 4, "y": 4}], "width": "very thick"}),
            "\\draw[very thick] (0.875,0.875) -- (1.125,1.125) (0.875,1.125) -- (1.125,0.875);",
        ),
        (
            json!({"shape": "polygon", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 0}, {"x": 8, "y": 4}, {"x": 0, "y": 4}], "material": "seawater", "noOutline": true}),
            "\\path[fill=teal!25] (0,0) -- (2,0) -- (2,1) -- (0,1) -- cycle;",
        ),
        (
            json!({"shape": "rect", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 4}], "material": "mercury", "pattern": "hatch", "colour": "red", "dash": "dashed"}),
            "\\draw[pattern=spx hatch, pattern color=red, draw=red, dashed] (0,0) rectangle (2,1);",
        ),
        (
            json!({"shape": "ellipse", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 4}], "material": "oil", "fill": "red"}),
            "\\draw[fill=orange!30] (1,0.5) ellipse [x radius=1, y radius=0.5];",
        ),
        (
            json!({"shape": "boundary", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 0}, {"x": 8, "y": 8}]}),
            "\\draw[line width=0.8pt] (0,0) -- (2,0) -- (2,2);\n\\begin{scope}[shift={(0,0)}]\\foreach \\i in {1,...,10} \\draw (0.2*\\i,0) -- ++(-0.2,-0.2);\\end{scope}\n\\begin{scope}[shift={(2,0)}, rotate=90]\\foreach \\i in {1,...,10} \\draw (0.2*\\i,0) -- ++(-0.2,-0.2);\\end{scope}",
        ),
        (
            json!({"shape": "boundary", "points": [{"x": 0, "y": 0}, {"x": -3, "y": 3}], "hatch": "left", "width": "thick", "dash": "dashed", "colour": "blue"}),
            "\\draw[draw=blue, dashed, thick] (0,0) -- (-0.75,0.75);\n\\begin{scope}[shift={(0,0)}, rotate=135]\\foreach \\i in {1,...,5} \\draw[draw=blue] (0.2*\\i,0) -- ++(-0.2,0.2);\\end{scope}",
        ),
        (
            json!({"shape": "dimension", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 0}, {"x": 4, "y": -3}], "text": "h", "headSize": "small"}),
            "\\draw (0,-0.05) -- (0,-0.85) (2,-0.05) -- (2,-0.85);\n\\draw[{Latex[length=1.5mm]}-{Latex[length=1.5mm]}] (0,-0.75) -- (2,-0.75) node[midway, anchor=north] {$h$};",
        ),
        (
            json!({"shape": "dimension", "points": [{"x": 0, "y": 0}, {"x": 4, "y": -8}, {"x": 10, "y": 0}], "text": "5 cm", "along": "y", "textAt": "gap"}),
            "\\draw (0.05,0) -- (2.6,0) (1.05,-2) -- (2.6,-2);\n\\draw[{Latex[length=2mm]}-{Latex[length=2mm]}] (2.5,0) -- (2.5,-2) node[midway, fill=white, inner sep=1pt] {5 cm};",
        ),
        (
            json!({"shape": "dimension", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 0}, {"x": 4, "y": 0}]}),
            "\\draw[{Latex[length=2mm]}-{Latex[length=2mm]}] (0,0) -- (2,0);",
        ),
        (
            json!({"shape": "surface", "points": [{"x": 4, "y": 4}], "colour": "blue", "dash": "dashed", "width": "thick"}),
            "\\draw[draw=blue, thick] (1,1) -- ++(-0.15,0.26) -- ++(0.3,0) -- cycle (0.85,0.93) -- ++(0.3,0) (0.92,0.86) -- ++(0.16,0);",
        ),
        (
            json!({"shape": "mark", "points": [{"x": 4, "y": 4}], "text": "y_c", "colour": "red", "width": "thick", "place": "above"}),
            "\\fill[fill=red] (1,1) circle (1.5pt) node[above] {$y_c$};",
        ),
        (
            json!({"shape": "mark", "points": [{"x": 4, "y": 4}], "text": "G", "cross": true, "place": "left"}),
            "\\draw (0.92,0.92) -- (1.08,1.08) (0.92,1.08) -- (1.08,0.92) (1,1) node[left] {$G$};",
        ),
        (
            json!({"shape": "mark", "points": [{"x": 4, "y": 4}]}),
            "\\fill (1,1) circle (1pt);",
        ),
        (
            json!({"shape": "leader", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 0}], "text": "Mercury", "arrows": "->"}),
            "\\draw[-{Latex[length=2mm]}] (0,0) node[anchor=east] {Mercury} -- (2,0);",
        ),
        (
            json!({"shape": "leader", "points": [{"x": 0, "y": 8}, {"x": 0, "y": 4}, {"x": 4, "y": 0}], "text": "Sluice gate"}),
            "\\draw (0,2) node[anchor=south] {Sluice gate} -- (0,1) -- (1,0);",
        ),
    ];
    for (a, expected) in cases {
        let a = ann(a);
        assert_eq!(code(&a), expected, "{a:?}");
        let lines: Vec<&str> = expected.lines().collect();
        let (back, count) = parse(&lines).unwrap();
        assert_eq!(
            (code(&back), count),
            (expected.to_owned(), lines.len()),
            "read back {a:?}"
        );
    }
}

#[test]
fn every_annotation_2_8_wrote_reads_back() {
    let data = fixture();
    let mut checked = 0;
    for case in data["cases"].as_array().unwrap() {
        let body = case["code"]["body"].as_str().unwrap();
        for el in case["model"]["elements"].as_array().unwrap() {
            if el["kind"] != "annotation" {
                continue;
            }
            let a = ann(el.clone());
            let written = code(&a);
            assert!(body.contains(&written), "{}: {written}", case["name"]);
            let lines: Vec<&str> = written.lines().collect();
            let (back, count) = parse(&lines).unwrap_or_else(|| panic!("unread: {written}"));
            assert_eq!(count, lines.len(), "{written}");
            assert_eq!(code(&back), written);
            checked += 1;
        }
    }
    assert!(checked > 900, "{checked}");
}

#[test]
fn presets_are_2_8s() {
    let data = fixture();
    for (name, made) in data["presets"].as_object().unwrap() {
        let items = preset(name, P::new(10., 10.));
        let expected = made.as_array().unwrap();
        assert_eq!(items.len(), expected.len(), "{name}");
        for (item, el) in items.iter().zip(expected) {
            match item {
                PresetItem::Annotation(a) => {
                    let mut want = ann(el.clone());
                    want.id.clear();
                    want.other.clear();
                    assert_eq!(a, &want, "{name}");
                }
                PresetItem::Text {
                    at,
                    text,
                    colour,
                    bold,
                } => {
                    assert_eq!(el["type"], "text");
                    assert_eq!(
                        (at.x, at.y),
                        (
                            el["at"]["x"].as_f64().unwrap(),
                            el["at"]["y"].as_f64().unwrap()
                        )
                    );
                    assert_eq!(text, el["text"].as_str().unwrap());
                    assert_eq!(colour.as_deref(), el["colour"].as_str());
                    assert_eq!(*bold, el["bold"].as_bool().unwrap_or(false));
                }
            }
        }
    }
    assert_eq!(preset("nothing", P::default()), Vec::new());
}

#[test]
fn text_keeps_its_look() {
    assert_eq!(text_keys(None, false, false, None), Vec::<String>::new());
    assert_eq!(
        text_keys(Some("#b0392c"), true, false, None),
        ["text={rgb,255:red,176;green,57;blue,44}", "font=\\bfseries"]
    );
    assert_eq!(
        text_keys(Some("blue"), false, true, Some("scriptsize")),
        ["text=blue", "font=\\itshape\\scriptsize"]
    );
}

#[test]
fn arrows_patterns_and_the_file_version() {
    let water = ann(json!({"shape": "polygon", "points": [], "material": "water"}));
    let hatched =
        ann(json!({"shape": "rect", "points": [], "material": "mercury", "pattern": "hatch"}));
    let cross = ann(json!({"shape": "cross", "points": []}));
    let looped = ann(json!({"shape": "rect", "points": [], "fill": "blue", "loop": "cw"}));
    assert!(is_behind(&water) && !is_behind(&cross));
    assert!(!uses_arrows([&water, &cross].into_iter()));
    assert!(uses_arrows([&cross, &looped].into_iter()));
    assert_eq!(patterns_used([&water, &hatched].into_iter()), ["hatch"]);
    assert!(pattern_definition("hatch").starts_with("\\ifcsname pgf@pattern@name@spx hatch\\endcsname\\else\\pgfdeclarepatternformonly{spx hatch}{\\pgfqpoint{-0.1mm}{-0.1mm}}{\\pgfqpoint{2.1mm}{2.1mm}}{\\pgfqpoint{2mm}{2mm}}{\\pgfsetlinewidth{0.4pt}\\pgfpathmoveto"));
    assert!(pattern_definition("stipple").contains("\\pgfusepath{fill}\\pgfsetlinewidth{0.3pt}\\pgfpathcircle{\\pgfqpoint{1.6mm}{1.9mm}}{0.45mm}"));
    for shape in ["boundary", "mark", "leader", "surface", "dimension"] {
        assert!(
            uses_2_5(&ann(json!({"shape": shape, "points": []}))),
            "{shape}"
        );
    }
    assert!(
        uses_2_5(&water)
            && uses_2_5(&ann(
                json!({"shape": "rect", "points": [], "noOutline": true})
            ))
    );
    assert!(!uses_2_5(&looped) && !uses_2_5(&cross));
}

#[test]
fn tools_are_listed_and_used_as_2_8s() {
    let circuit = palette(&["circuitikz".into()]);
    let tools: Vec<&str> = circuit[0].parts.iter().map(|p| p.tool.as_str()).collect();
    assert_eq!(
        tools[..4],
        [
            "annotate:line",
            "annotate:rect",
            "annotate:ellipse",
            "annotate:cross"
        ]
    );
    assert!(
        tools.contains(&"preset:loop")
            && !tools.contains(&"annotate:surface")
            && !tools.contains(&"preset:G")
    );
    let fluid = palette(&["spx-fluid".into()]);
    assert!(
        fluid[0]
            .parts
            .iter()
            .any(|p| p.tool == "preset:CP" && p.label == "Centre of pressure CP")
    );
    assert_eq!(tool_kind("annotate:mark"), Some(ToolKind::Place));
    assert_eq!(tool_kind("preset:mesh"), Some(ToolKind::Place));
    assert_eq!(tool_kind("annotate:dimension"), Some(ToolKind::Draw));
    assert_eq!(tool_kind("annotate:polygon"), Some(ToolKind::Trace));
    assert_eq!(tool_kind("part:resistor"), None);
    // a click draws a box 2 cm across, a dimension 2 cm long with its line 0.5 cm to its left
    assert_eq!(
        drawn("annotate:rect", &pts(&[(0., 0.)])).unwrap().points,
        pts(&[(-4., 3.), (4., -3.)])
    );
    let d = drawn("annotate:dimension", &pts(&[(0., 0.)])).unwrap();
    assert_eq!(
        (d.points, d.head_size.as_deref()),
        (pts(&[(0., 0.), (8., 0.), (4., 2.)]), Some("small"))
    );
    let water = drawn(
        "annotate:polygon",
        &pts(&[(0., 0.), (4., 0.), (4., 4.), (4., 4.), (0., 0.)]),
    )
    .unwrap();
    assert_eq!(
        (water.points.len(), water.material.as_deref()),
        (3, Some("water"))
    );
    assert_eq!(drawn("annotate:line", &pts(&[(0., 0.), (0., 0.)])), None);
    assert_eq!(
        drawn("annotate:mark", &pts(&[(1., 1.)]))
            .unwrap()
            .text
            .as_deref(),
        Some("A")
    );
}

#[test]
fn it_moves_turns_and_mirrors_as_2_8s() {
    let mut line = ann(
        json!({"shape": "line", "points": [{"x": 0, "y": 0}, {"x": 0, "y": 4}, {"x": 4, "y": 4}], "arrows": "->", "bend": 30}),
    );
    let mut moved_line = line.clone();
    moved(&mut moved_line, P::new(2., -1.));
    assert_eq!(moved_line.points, pts(&[(2., -1.), (2., 3.), (6., 3.)]));
    let mut turned_line = line.clone();
    turned(&mut turned_line, 90., None);
    assert_eq!(turned_line.points, pts(&[(4., 0.), (0., 0.), (0., 4.)]));
    flipped(&mut line, true, None);
    assert_eq!(
        (line.points, line.bend),
        (pts(&[(4., 0.), (4., 4.), (0., 4.)]), Some(-30.))
    );
    let mut ring = ann(
        json!({"shape": "ellipse", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 8}], "loop": "cw"}),
    );
    flipped(&mut ring, false, None);
    assert_eq!(ring.loop_.as_deref(), Some("ccw"));
    let mut floor =
        ann(json!({"shape": "boundary", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 0}]}));
    flipped(&mut floor, true, None);
    assert_eq!(
        (floor.points.clone(), floor.hatch.as_deref()),
        (pts(&[(8., 0.), (0., 0.)]), Some("left"))
    );
    flipped(&mut floor, false, None);
    assert_eq!(floor.hatch, None);
    let places = [
        (None, true),
        (Some("left"), true),
        (Some("above"), false),
        (None, false),
    ]
    .map(|(place, x)| {
        let mut g = ann(json!({"shape": "mark", "points": [{"x": 0, "y": 0}], "text": "G"}));
        g.place = place.map(str::to_owned);
        flipped(&mut g, x, None);
        g.place
    });
    assert_eq!(
        places,
        [Some("left".into()), None, Some("below".into()), None]
    );
    let upright = ann(
        json!({"shape": "dimension", "points": [{"x": 0, "y": 0}, {"x": 4, "y": -8}, {"x": 10, "y": 0}], "along": "y"}),
    );
    let along = [90., 180.].map(|step| {
        let mut d = upright.clone();
        turned(&mut d, step, None);
        d.along
    });
    assert_eq!(along, [Some("x".into()), Some("y".into())]);
    let mut box_ = ann(json!({"shape": "rect", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 4}]}));
    assert!(reshape(&mut box_, "1", P::new(6., 6.)) && !reshape(&mut box_, "2", P::default()));
    assert_eq!(box_.points[1], P::new(6., 6.));
}

#[test]
fn the_canvas_draws_its_handles_and_heads() {
    let arrow = ann(
        json!({"id": "a", "shape": "line", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 0}], "arrows": "<->", "head": "triangle"}),
    );
    let it = item(&arrow);
    assert!(it.line);
    assert_eq!(
        it.handles.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(),
        ["0", "1"]
    );
    // the line and an open triangle at each end
    assert_eq!(it.shapes.len(), 3);
    assert!(it.bounds.contains(P::new(4., 0.).on_canvas()));
    let tank = ann(
        json!({"shape": "polygon", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 0}, {"x": 8, "y": 4}], "material": "water", "noOutline": true}),
    );
    let it = item(&tank);
    assert!(!it.line);
    assert!(matches!(
        &it.shapes[0],
        crate::scene::Shape::Polygon {
            fill: Some(_),
            stroke: None,
            ..
        }
    ));
}

#[test]
fn the_inspector_edits_what_2_8s_panel_did() {
    let mut a = ann(json!({"shape": "line", "points": [{"x": 0, "y": 0}, {"x": 8, "y": 0}]}));
    assert_eq!(title(&a), "Line");
    let ids: Vec<String> = fields(&a).into_iter().map(|f| f.id).collect();
    assert_eq!(ids, ["colour", "dash", "width", "arrows", "bend"]);
    assert!(set_field(&mut a, "arrows", &FieldValue::Text("->".into())));
    assert_eq!(title(&a), "Arrow");
    assert!(fields(&a).iter().any(|f| f.id == "head"));
    assert!(set_field(
        &mut a,
        "colour",
        &FieldValue::Text("blue!40".into())
    ));
    assert!(!set_field(
        &mut a,
        "colour",
        &FieldValue::Text("RoyalBlue".into())
    ));
    assert!(!set_field(&mut a, "rounded", &FieldValue::On(true)));
    assert!(set_field(&mut a, "bend", &FieldValue::Number(-30.)));
    assert_eq!(
        fields(&a).iter().find(|f| f.id == "bend").unwrap().label,
        "Bend: 30° right"
    );
    let mut tank = ann(
        json!({"shape": "rect", "points": [], "material": "water", "pattern": "dots", "noOutline": true}),
    );
    assert!(
        fields(&tank)
            .iter()
            .any(|f| f.id == "loop" && f.fold.is_some())
    );
    assert!(set_field(
        &mut tank,
        "material",
        &FieldValue::Text(String::new())
    ));
    assert_eq!(
        (tank.material, tank.pattern, tank.no_outline),
        (None, None, false)
    );
    let mut cross = ann(json!({"shape": "cross", "points": []}));
    assert!(set_field(&mut cross, "size", &FieldValue::Number(0.25)));
    assert_eq!(fields(&cross).last().unwrap().label, "Size: 0.13 cm");
}
