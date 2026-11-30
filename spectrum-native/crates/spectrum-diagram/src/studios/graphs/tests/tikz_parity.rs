//! Models and expected TikZ from 2.8.1 tikz.check.ts.
use super::*;

const MODEL: &str = r##"{"boxes": [
    {"id": "n1", "shape": "rounded", "x": 0, "y": 0, "w": 8, "h": 4, "text": "Start"},
    {"id": "n2", "shape": "diamond", "x": 0, "y": 8, "w": 8, "h": 6, "text": "Ready?", "fill": "#ffcc00", "dash": "dashed"},
    {"id": "n3", "shape": "text", "x": 16, "y": 9, "w": 6, "h": 4, "text": "Two\nlines", "stroke": "#ff0000"},
    {"id": "n4", "shape": "maths", "x": 16, "y": 0, "w": 6, "h": 2, "text": "\\sum_i x_i"}
], "links": [
    {"id": "e1", "from": "n1", "to": "n2", "fromSide": "b", "toSide": "t", "route": "straight", "heads": "end"},
    {"id": "e2", "from": "n2", "to": "n3", "fromSide": "r", "toSide": "l", "route": "angled", "heads": "end", "label": "yes", "width": 0.8},
    {"id": "e3", "from": "n3", "to": "n4", "fromSide": "t", "toSide": "b", "route": "curved", "heads": "both", "stroke": "#0000ff"}
]}"##;

const MODEL_TIKZ: &str = r"\begin{tikzpicture}
\node[draw, rectangle, rounded corners, minimum width=2cm, minimum height=1cm, align=center] (n1) at (1,-0.5) {Start};
\node[draw, diamond, aspect=1.333, fill={rgb,255:red,255;green,204;blue,0}, dashed, minimum width=2cm, minimum height=1.5cm, align=center] (n2) at (1,-2.75) {Ready?};
\node[text={rgb,255:red,255;green,0;blue,0}, align=center] (n3) at (4.75,-2.75) {Two \\ lines};
\node[align=center] (n4) at (4.75,-0.25) {$\sum_i x_i$};
\draw[-{Stealth}] (n1.south) -- (n2.north);
\draw[-{Stealth}, line width=0.8pt] (n2.east) -- node[pos=1, fill=white, inner sep=2pt] {yes} (3,-2.75) -- (n3.west);
\draw[{Stealth}-{Stealth}, draw={rgb,255:red,0;green,0;blue,255}] (n3.north) to[out=90, in=270] (n4.south);
\end{tikzpicture}
";

const SHAPES: &str = r#"{"boxes": [
    {"id": "c1", "shape": "container", "x": -2, "y": 14, "w": 22, "h": 12, "text": "Encoder", "repeat": "N"},
    {"id": "q0", "shape": "state", "x": 0, "y": 0, "w": 5, "h": 5, "text": "q_0", "initial": "l"},
    {"id": "q1", "shape": "accepting", "x": 14, "y": 0, "w": 6, "h": 5, "text": "q_1"},
    {"id": "d1", "shape": "cylinder", "x": 26, "y": 0, "w": 6, "h": 6, "text": "Data"},
    {"id": "d2", "shape": "document", "x": 36, "y": 0, "w": 8, "h": 5, "text": "Report"},
    {"id": "d3", "shape": "trapezium", "x": 26, "y": 10, "w": 8, "h": 4, "text": "Manual", "wrap": true},
    {"id": "o1", "shape": "operator", "x": 2, "y": 17, "w": 3, "h": 3, "text": "\\oplus"},
    {"id": "s1", "shape": "stack", "x": 12, "y": 16, "w": 3, "h": 8, "text": "$h$", "cells": 4}
], "links": [
    {"id": "e1", "from": "q0", "to": "q1", "fromSide": "r", "toSide": "l", "route": "bend", "heads": "end", "label": "a"},
    {"id": "e2", "from": "q0", "to": "q0", "fromSide": "t", "toSide": "t", "route": "straight", "heads": "end", "label": "b"},
    {"id": "e3", "from": "q1", "to": "q1", "fromSide": "b", "toSide": "b", "route": "straight", "heads": "none"}
]}"#;

const SHAPES_TIKZ: &str = r"\begin{tikzpicture}
\node[draw, rectangle, rounded corners, minimum width=5.5cm, minimum height=3cm, label={[anchor=north west]north west:{Encoder}}, label={east:{$\times N$}}, align=center] (c1) at (2.25,-5) {};
\node[draw, state, minimum size=1.25cm, initial, initial where=left, initial text=, align=center] (q0) at (0.625,-0.625) {$q_0$};
\node[draw, state, accepting, minimum size=1.25cm, align=center] (q1) at (4.25,-0.625) {$q_1$};
\node[draw, cylinder, shape border rotate=90, aspect=0.25, minimum width=1.5cm, minimum height=1.5cm, align=center] (d1) at (7.25,-0.75) {Data};
\node[draw, tape, tape bend top=none, minimum width=2cm, minimum height=1.25cm, align=center] (d2) at (10,-0.625) {Report};
\node[draw, trapezium, trapezium left angle=70, trapezium right angle=70, trapezium stretches=true, minimum width=2cm, minimum height=1cm, text width=1.75cm, align=center] (d3) at (7.5,-3) {Manual};
\node[draw, circle, inner sep=0pt, minimum size=0.75cm, align=center] (o1) at (0.875,-4.625) {$\oplus$};
\node[draw, rectangle, minimum width=0.75cm, minimum height=2cm, label={below:{$h$}}, align=center] (s1) at (3.375,-5) {};
\draw (3,-4.5) -- (3.75,-4.5);
\draw (3,-5) -- (3.75,-5);
\draw (3,-5.5) -- (3.75,-5.5);
\draw[-{Stealth}] (q0) to[bend left=20] node[midway, fill=white, inner sep=2pt] {a} (q1);
\draw[-{Stealth}] (q0) to[out=105, in=75, looseness=8, min distance=5mm] node[midway, fill=white, inner sep=2pt] {b} (q0);
\draw (q1) to[out=285, in=255, looseness=8, min distance=5mm] (q1);
\end{tikzpicture}
";

const BLOCK: &str = r##"{"boxes": [
    {"id": "t1", "shape": "terminal", "x": 0, "y": 0, "w": 8, "h": 4, "text": "Start"},
    {"id": "s1", "shape": "operator", "x": 12, "y": 0, "w": 4, "h": 4, "text": ""},
    {"id": "g1", "shape": "gain", "x": 20, "y": -1, "w": 6, "h": 6, "text": "K"},
    {"id": "p1", "shape": "takeoff", "x": 30, "y": 1, "w": 2, "h": 2, "text": ""},
    {"id": "g2", "shape": "gain", "x": 20, "y": 10, "w": 6, "h": 6, "text": "H", "dir": "l", "stroke": "#0000ff"},
    {"id": "m1", "shape": "manualInput", "x": 0, "y": 10, "w": 8, "h": 4, "text": "Type it", "fill": "#eeeeee"},
    {"id": "o1", "shape": "offPage", "x": 36, "y": 0, "w": 4, "h": 4, "text": "A"}
], "links": [
    {"id": "e1", "from": "t1", "to": "s1", "fromSide": "r", "toSide": "l", "route": "straight", "heads": "end", "label": "$r$", "labelSide": "left", "labelPos": 0.3, "sign": "+"},
    {"id": "e2", "from": "s1", "to": "g1", "fromSide": "r", "toSide": "l", "route": "straight", "heads": "end", "label": "e", "labelSide": "right"},
    {"id": "e3", "from": "g1", "to": "p1", "fromSide": "r", "toSide": "l", "route": "straight", "heads": "none"},
    {"id": "e4", "from": "p1", "to": "g2", "fromSide": "b", "toSide": "r", "route": "angled", "heads": "end"},
    {"id": "e5", "from": "g2", "to": "s1", "fromSide": "l", "toSide": "b", "route": "angled", "heads": "end", "sign": "-", "label": "y", "labelSide": "on", "labelPos": 0.2},
    {"id": "e6", "from": "p1", "to": "o1", "fromSide": "r", "toSide": "l", "route": "curved", "heads": "end", "label": "z", "labelPos": 0.25, "sign": "+"}
]}"##;

const BLOCK_TIKZ: &str = r"\begin{tikzpicture}
\node[draw, rectangle, rounded corners=0.5cm, minimum width=2cm, minimum height=1cm, align=center] (t1) at (1,-0.5) {Start};
\node[draw, circle, inner sep=0pt, minimum size=1cm, align=center] (s1) at (3.5,-0.5) {};
\draw (5,0.25) -- (6.5,-0.5) -- (5,-1.25) -- cycle;
\node[rectangle, minimum width=1.5cm, minimum height=1.5cm, align=center] (g1) at (5.75,-0.5) {$K$};
\node[fill, circle, inner sep=0pt, minimum size=1.2mm, align=center] (p1) at (7.75,-0.5) {};
\draw[draw={rgb,255:red,0;green,0;blue,255}] (6.5,-2.5) -- (5,-3.25) -- (6.5,-4) -- cycle;
\node[rectangle, minimum width=1.5cm, minimum height=1.5cm, align=center] (g2) at (5.75,-3.25) {$H$};
\draw[fill={rgb,255:red,238;green,238;blue,238}] (0,-2.75) -- (2,-2.5) -- (2,-3.5) -- (0,-3.5) -- cycle;
\node[rectangle, minimum width=2cm, minimum height=1cm, align=center] (m1) at (1,-3) {Type it};
\draw (9,0) -- (10,0) -- (10,-0.6) -- (9.5,-1) -- (9,-0.6) -- cycle;
\node[rectangle, minimum width=1cm, minimum height=1cm, align=center] (o1) at (9.5,-0.5) {A};
\draw[-{Stealth}] (t1.east) -- node[pos=0.3, auto] {$r$} node[pos=0.85, auto] {$+$} (s1.west);
\draw[-{Stealth}] (s1.east) -- node[midway, auto, swap] {e} (g1.west);
\draw (g1.east) -- (p1.west);
\draw[-{Stealth}] (p1.south) -- (7.75,-3.25) -- (g2.east);
\draw[-{Stealth}] (g2.west) -- node[midway, fill=white, inner sep=2pt] {y} (3.5,-3.25) -- node[pos=0.75, auto] {$-$} (s1.south);
\draw[-{Stealth}] (p1.east) to[out=0, in=180] node[pos=0.25, fill=white, inner sep=2pt] {z} node[pos=0.85, auto] {$+$} (o1.west);
\end{tikzpicture}
";

const LANES: &str = r##"{"boxes": [
    {"id": "l1", "shape": "swimlane", "x": 0, "y": 0, "w": 16, "h": 24, "text": "Student"},
    {"id": "l2", "shape": "swimlane", "x": 16, "y": 0, "w": 16, "h": 24, "text": "R&D", "dir": "l", "fill": "#eef4ff", "dash": "dashed"},
    {"id": "a", "shape": "rectangle", "x": 4, "y": 6, "w": 8, "h": 4, "text": "Submit"}
], "links": [

]}"##;

const LANES_TIKZ: &str = r"\begin{tikzpicture}
\node[draw, rectangle, minimum width=4cm, minimum height=6cm, align=center] (l1) at (2,-3) {};
\draw (0,-0.75) -- (4,-0.75);
\node[align=center] at (2,-0.375) {Student};
\node[draw, rectangle, fill={rgb,255:red,238;green,244;blue,255}, dashed, minimum width=4cm, minimum height=6cm, align=center] (l2) at (6,-3) {};
\draw[dashed] (4.75,0) -- (4.75,-6);
\node[rotate=90, align=center] at (4.375,-3) {R\&D};
\node[draw, rectangle, minimum width=2cm, minimum height=1cm, align=center] (a) at (2,-2) {Submit};
\end{tikzpicture}
";

const PAIR: &str = r#"{"boxes": [
    {"id": "a", "shape": "rectangle", "x": 0, "y": 0, "w": 8, "h": 4, "text": "A"},
    {"id": "b", "shape": "gain", "x": 0, "y": 8, "w": 6, "h": 4, "text": "K"},
    {"id": "c", "shape": "rectangle", "x": 20, "y": 0, "w": 8, "h": 4, "text": "C"}
], "links": [
    {"id": "e1", "from": "a", "to": "b", "fromSide": "b", "toSide": "t", "route": "straight", "heads": "end", "label": "x", "labelSide": "left"},
    {"id": "e2", "from": "b", "to": "c", "fromSide": "r", "toSide": "l", "route": "straight", "heads": "end"},
    {"id": "e3", "from": "a", "to": "a", "fromSide": "t", "toSide": "t", "route": "straight", "heads": "end"}
]}"#;

fn flow(src: &str) -> FlowModel {
    serde_json::from_str(src).unwrap()
}

fn drawing(src: &str) -> Drawing {
    let mut d = empty();
    d.set_model(serde_json::from_str(src).unwrap());
    d
}

#[test]
fn reference_pictures_and_libraries_match_byte_for_byte() {
    let standard = ["shapes.geometric", "arrows.meta", "positioning"];
    for (model, expected) in [
        (MODEL, MODEL_TIKZ),
        (SHAPES, SHAPES_TIKZ),
        (BLOCK, BLOCK_TIKZ),
        (LANES, LANES_TIKZ),
    ] {
        let d = drawing(model);
        let code = Graphs.to_code(&d, &[], &CodeContext::default()).unwrap();
        assert_eq!(code.body, expected);
        let libraries = if model == SHAPES {
            [standard.as_slice(), &["automata", "shapes.symbols"]].concat()
        } else {
            standard.to_vec()
        };
        assert_eq!(code.libraries, libraries);
        assert_eq!(code.packages, ["tikz"]);
        let parsed = Graphs.parse(expected, DiagramLanguage::Tikz, None).unwrap();
        assert!(parsed.raw.is_empty(), "{:?}", parsed.raw);
        let restored = FlowModel::read(&parsed.model).unwrap();
        assert_eq!(tikz::tikz_code(&restored, &[]).body, expected);
        let parsed = Graphs
            .parse(expected, DiagramLanguage::Tikz, Some(&d))
            .unwrap();
        assert!(parsed.raw.is_empty(), "{:?}", parsed.raw);
        assert_eq!(FlowModel::read(&parsed.model).unwrap(), flow(model));
    }
}

#[test]
fn every_shape_can_be_placed_drawn_and_read_as_tikz() {
    for &(shape, _) in &model::SHAPES {
        let (w, h, _) = model::new_shape(shape);
        assert_eq!((w % 2., h % 2.), (0., 0.));
        let mut d = empty();
        Graphs
            .gesture(
                &mut d,
                &Gesture::Place {
                    tool: format!("shape:{shape}"),
                    at: Pt::default(),
                },
            )
            .unwrap();
        assert!(Graphs.scene(&d).item("n1").is_some(), "{shape}");
        let code = Graphs.to_code(&d, &[], &CodeContext::default()).unwrap();
        let parsed = Graphs
            .parse(&code.body, DiagramLanguage::Tikz, None)
            .unwrap();
        assert!(parsed.raw.is_empty(), "{shape}: {:?}", parsed.raw);
        assert_eq!(parsed.model["boxes"][0]["shape"], shape);
        let again = FlowModel::read(&parsed.model).unwrap();
        assert_eq!(tikz::tikz_code(&again, &[]), code, "{shape}");
    }
}

#[test]
fn reference_arrow_geometry_and_connections() {
    use model::Side::{Bottom, Left, Right, Top};
    let m = flow(MODEL);
    let [start, check, done, _] = m.boxes.as_slice() else {
        panic!("four boxes")
    };
    let mut yes = m.links[1].clone();
    for (from, to, corners) in [
        (Right, Top, vec![(19., 11.)]),
        (Bottom, Left, vec![(4., 11.)]),
        (Right, Right, vec![(24., 11.), (24., 11.)]),
    ] {
        yes.from_side = from;
        yes.to_side = to;
        assert_eq!(model::corners(&yes, check, done), corners);
    }
    for (points, t, expected) in [
        (vec![(0., 0.), (2., 0.), (2., 6.), (4., 6.)], 0.5, (1, 0.5)),
        (vec![(0., 0.), (8., 0.), (8., 2.)], 0.5, (0, 0.625)),
        (vec![(1., 1.), (1., 1.)], 0.5, (0, 0.5)),
        (vec![(0., 0.), (8., 0.), (8., 2.)], 0.9, (1, 0.5)),
    ] {
        assert_eq!(model::along(&points, t), expected);
    }
    for (a, b, expected) in [
        (start, check, (Bottom, Top)),
        (check, start, (Top, Bottom)),
        (check, done, (Right, Left)),
        (done, check, (Left, Right)),
        (start, start, (Top, Top)),
    ] {
        assert_eq!(model::facing(a, b), expected);
    }
    let mut d = drawing(MODEL);
    let gesture = |from: &str, to: &str| Gesture::Connect {
        from: from.into(),
        to: to.into(),
        from_port: None,
        to_port: None,
    };
    assert_eq!(
        Graphs.gesture(&mut d, &gesture("n1", "n1")).unwrap(),
        ["e4"]
    );
    assert!(Graphs.set_field(&mut d, &["e4".into()], "labelPos", &FieldValue::Number(30.)));
    assert_eq!(d.model()["links"][3]["labelPos"].as_f64(), Some(0.3));
    assert!(Graphs.set_field(&mut d, &["e4".into()], "labelPos", &FieldValue::Number(50.)));
    let looped = &d.model()["links"][3];
    assert_eq!(
        looped,
        &json!({"id":"e4","from":"n1","to":"n1","fromSide":"t","toSide":"t","route":"straight","heads":"end"})
    );
    assert!(matches!(
        Graphs.scene(&d).item("e4").unwrap().shapes[0],
        crate::scene::Shape::Curve { .. }
    ));
    Graphs.gesture(&mut d, &gesture("n2", "n1")).unwrap();
    assert_eq!(d.model()["links"][0]["route"], "bend");
    assert_eq!(d.model()["links"][4]["route"], "bend");
    Graphs.gesture(&mut d, &gesture("n4", "n3")).unwrap();
    assert_eq!(d.model()["links"][2]["route"], "curved");
    assert_eq!(d.model()["links"][5]["route"], "bend");
    Graphs.gesture(&mut d, &gesture("n2", "n3")).unwrap();
    assert!(written(&d).contains(r"\draw[-{Stealth}] (n2.east) -- (n3.west);"));
}

#[test]
fn reference_transforms_and_resize_keep_directions_and_fixed_edges() {
    let ids = ["a".to_owned(), "b".to_owned()];
    let mut d = drawing(PAIR);
    assert!(Graphs.run(&mut d, &ids, "turn-right").is_some());
    let turned = FlowModel::read(d.model()).unwrap();
    let boxes = &turned.boxes;
    assert_eq!(
        (
            boxes[0].x,
            boxes[0].y,
            boxes[1].x,
            boxes[1].y,
            boxes[1].w,
            boxes[1].h,
            boxes[1].dir
        ),
        (4., 4., -2., 2., 4., 6., Some(Side::Bottom))
    );
    assert_eq!(boxes[2], flow(PAIR).boxes[2]);
    assert_eq!(
        turned
            .links
            .iter()
            .map(|l| (l.from_side.id(), l.to_side.id(), l.label_side.as_deref()))
            .collect::<Vec<_>>(),
        [("l", "r", Some("left")), ("b", "l", None), ("r", "r", None)]
    );
    Graphs.run(&mut d, &ids, "turn-left").unwrap();
    let turned = FlowModel::read(d.model()).unwrap();
    let (a, b) = (&turned.boxes[0], &turned.boxes[1]);
    assert_eq!(
        (b.x - a.x, b.y - a.y, b.w, b.h, b.dir),
        (0., 8., 6., 4., None)
    );
    let mut d = drawing(PAIR);
    Graphs.run(&mut d, &ids, "flip-horizontal").unwrap();
    assert_eq!(d.model()["boxes"][1]["x"], 2.);
    assert_eq!(d.model()["boxes"][1]["dir"], "l");
    assert_eq!(d.model()["links"][0]["labelSide"], "right");
    assert_eq!(d.model()["links"][1]["fromSide"], "l");
    let mut d = drawing(PAIR);
    Graphs.run(&mut d, &ids[..1], "flip-vertical").unwrap();
    assert_eq!(d.model()["links"][2]["fromSide"], "b");
    assert_eq!(d.model()["links"][2]["toSide"], "b");
    assert!(Graphs.run(&mut d, &["e1".into()], "turn-right").is_none());
    let mut d = drawing(LANES);
    Graphs.run(&mut d, &["l1".into()], "turn-left").unwrap();
    assert_eq!(d.model()["boxes"][0]["dir"], "l");

    for (handle, to, x, y, w, h) in [
        ("se", Pt::new(9.2, 4.), 0., 0., 10., 4.),
        ("nw", Pt::new(-4., -2.), -4., -2., 12., 6.),
    ] {
        let mut d = drawing(MODEL);
        Graphs
            .gesture(
                &mut d,
                &Gesture::Reshape {
                    id: "n1".into(),
                    handle: handle.into(),
                    to,
                },
            )
            .unwrap();
        let m = FlowModel::read(d.model()).unwrap();
        let b = m.find("n1").unwrap();
        assert_eq!((b.x, b.y, b.w, b.h), (x, y, w, h));
    }
    let mut data: Value = serde_json::from_str(MODEL).unwrap();
    data["boxes"][0]["w"] = json!(5);
    assert!(model::resize(&mut data, "n1", "nw", Pt::new(-2., 0.)));
    assert_eq!(data["boxes"][0]["x"], -3.);
    assert_eq!(data["boxes"][0]["w"], 8.);
}

#[test]
fn align_and_distribute_commands_work_for_box_selections() {
    let mut d = drawing(PAIR);
    let ids = ["a".to_owned(), "b".to_owned(), "c".to_owned()];
    assert!(
        !Graphs
            .commands(&d, &ids[..2])
            .iter()
            .any(|c| c.id.starts_with("distribute"))
    );
    assert!(
        Graphs
            .run(&mut d, &ids[..2], "distribute-horizontal")
            .is_none()
    );
    Graphs.run(&mut d, &ids, "distribute-horizontal").unwrap();
    assert_eq!(d.model()["boxes"][0]["x"], 9.5);
    Graphs.run(&mut d, &ids, "align-horizontal").unwrap();
    assert!(
        d.model()["boxes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["y"] == 4.)
    );
}

#[test]
fn reference_versions_follow_the_shapes_and_marks() {
    assert_eq!(flow(MODEL).version(), 1);
    let mut model = flow(SHAPES);
    assert_eq!(model.version(), 2);
    for b in &model.boxes {
        assert_eq!(
            FlowModel {
                boxes: vec![b.clone()],
                links: vec![]
            }
            .version(),
            2,
            "{}",
            b.shape
        );
    }
    model = flow(BLOCK);
    for b in &model.boxes {
        assert_eq!(
            FlowModel {
                boxes: vec![b.clone()],
                links: vec![]
            }
            .version(),
            if b.shape == "operator" { 2 } else { 5 },
            "{}",
            b.shape
        );
    }
    assert_eq!(flow(LANES).version(), 5);
    let mut drawing = drawing(MODEL);
    for (field, value, version) in [
        ("wrap", json!(true), 2),
        ("route", json!("bend"), 2),
        ("to", json!("n1"), 2),
        ("labelSide", json!("on"), 5),
        ("labelPos", json!(0.5), 5),
        ("sign", json!("-"), 5),
    ] {
        let mut data: Value = serde_json::from_str(MODEL).unwrap();
        let list = if field == "wrap" { "boxes" } else { "links" };
        data[list][0][field] = value;
        drawing.set_model(data);
        assert_eq!(Graphs.version(&drawing), version, "{field}");
    }
}

#[test]
fn reference_special_text_sizes_packages_and_missing_arrow_end() {
    let mut model = flow(MODEL);
    model.links.truncate(1);
    model.boxes.truncate(1);
    assert_eq!(tikz::tikz_code(&model, &[]).body.lines().count(), 3);
    let mut circle = model.boxes[0].clone();
    circle.shape = "circle".into();
    (circle.x, circle.y, circle.w, circle.h) = (-4., -4., 5., 5.);
    circle.text.clear();
    assert_eq!(
        tikz::box_lines(&circle),
        [r"\node[draw, circle, minimum size=1.25cm, align=center] (n1) at (-0.375,0.375) {};"]
    );
    let mut terminal = flow(BLOCK).boxes.remove(0);
    (terminal.w, terminal.h) = (4., 8.);
    assert!(
        tikz::box_lines(&terminal)[0]
            .contains("rounded corners=0.5cm, minimum width=1cm, minimum height=2cm")
    );
    let mut shapes = flow(SHAPES);
    let mut container = shapes.boxes.remove(0);
    container.repeat = Some(r"\mathbb{N}".into());
    container.text = "Q&A".into();
    let mut stack = shapes.boxes.pop().unwrap();
    stack.cells = Some(1.);
    assert_eq!(geometry::dividers(&stack).count(), 0);
    assert_eq!(
        tikz::tikz_code(
            &FlowModel {
                boxes: vec![shapes.boxes[2].clone()],
                links: vec![]
            },
            &[]
        )
        .libraries,
        ["shapes.geometric", "arrows.meta", "positioning"]
    );
    model.links[0].to = container.id.clone();
    model.links[0].label = Some("5% & $y_2$".into());
    model.boxes[0].text = "50% done\nR&D #1 a_b $x_1$ 10\\%".into();
    model.boxes.push(container);
    let mut maths = flow(MODEL).boxes.pop().unwrap();
    maths.text = "a_1".into();
    model.boxes.push(maths);
    let code = tikz::tikz_code(&model, &[]);
    assert_eq!(code.packages, ["tikz", "amssymb"]);
    for text in [
        r"{50\% done \\ R\&D \#1 a\_b $x_1$ 10\%}",
        r"north west:{Q\&A}",
        "{$a_1$}",
        r"{5\% \& $y_2$}",
    ] {
        assert!(code.body.contains(text), "{text}");
    }
}

#[test]
fn reference_holder_movement_and_band_dimensions() {
    let mut lane = flow(LANES).boxes.remove(0);
    for (dir, area) in [
        (None, (0., 0., 16., 3.)),
        (Some(Side::Bottom), (0., 21., 16., 3.)),
        (Some(Side::Left), (0., 0., 3., 24.)),
        (Some(Side::Right), (13., 0., 3., 24.)),
    ] {
        lane.dir = dir;
        assert_eq!(geometry::band_area(&lane), area);
    }
    lane.dir = None;
    lane.w = 2.;
    assert_eq!(geometry::band_area(&lane), (0., 0., 2., 2.));

    let mut d = drawing(SHAPES);
    let ids = ["c1".into(), "o1".into()];
    let before = FlowModel::read(d.model()).unwrap();
    Graphs
        .gesture(
            &mut d,
            &Gesture::Move {
                ids: ids.to_vec(),
                dx: 2.,
                dy: -4.,
            },
        )
        .unwrap();
    let after = FlowModel::read(d.model()).unwrap();
    for id in ["c1", "o1", "s1"] {
        let (a, b) = (before.find(id).unwrap(), after.find(id).unwrap());
        assert_eq!((b.x - a.x, b.y - a.y), (2., -4.), "{id}");
    }
    assert_eq!(before.find("d1"), after.find("d1"));
    Graphs
        .gesture(
            &mut d,
            &Gesture::Move {
                ids: vec!["o1".into()],
                dx: 2.,
                dy: -4.,
            },
        )
        .unwrap();
    let moved_child = FlowModel::read(d.model()).unwrap();
    assert_eq!(after.find("c1"), moved_child.find("c1"));
}

#[test]
fn reference_copy_paste_and_delete_keep_internal_arrows() {
    assert_eq!(
        model::next_id("n", ["n1", "n7", "e9", "x"].into_iter()),
        "n8"
    );
    let mut d = drawing(MODEL);
    let clip = Graphs.copy(&d, &["n2".into(), "n3".into()]).unwrap();
    assert_eq!(clip["boxes"][0]["id"], "n2");
    assert_eq!(clip["boxes"][1]["id"], "n3");
    assert_eq!(clip["links"].as_array().unwrap().len(), 1);
    assert_eq!(clip["links"][0]["id"], "e2");
    assert_eq!(Graphs.paste(&mut d, &clip), ["n5", "n6", "e4"]);
    let m = FlowModel::read(d.model()).unwrap();
    let (mut expected, actual) = (flow(MODEL).links.remove(1), &m.links[3]);
    expected.id = "e4".into();
    expected.from = "n5".into();
    expected.to = "n6".into();
    assert_eq!(actual, &expected);
    let b = m.find("n5").unwrap();
    assert_eq!((b.x, b.y), (4., 12.));
    assert_eq!(Graphs.paste(&mut d, &Value::Null), Vec::<String>::new());
    let mut d = drawing(MODEL);
    assert!(Graphs.remove(&mut d, &["n2".into(), "e3".into()]));
    let m = FlowModel::read(d.model()).unwrap();
    assert_eq!(
        m.boxes.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
        ["n1", "n3", "n4"]
    );
    assert_eq!(m.links, Vec::<model::Link>::new());
}

#[test]
fn fletcher_writes_each_supported_shape() {
    for &(shape, _) in &model::SHAPES {
        if !model::FLETCHER_SHAPES.contains(&shape) {
            assert!(matches!(shape, "stack" | "document"));
            continue;
        }
        let mut d = starter_drawing("flowchart-typst");
        let mut data: Value = serde_json::from_str(MODEL).unwrap();
        data["boxes"].as_array_mut().unwrap().truncate(1);
        data["boxes"][0]["shape"] = json!(shape);
        data["links"] = json!([]);
        d.set_model(data);
        let code = Graphs.to_code(&d, &[], &CodeContext::default()).unwrap();
        assert!(
            code.body.contains("shape: fletcher.shapes.")
                || code
                    .body
                    .contains("shape: (node, extrude) => fletcher.cetz"),
            "{shape}"
        );
    }
}

#[test]
fn marks_with_nested_maths_and_notes_inside_compound_shapes_are_editable() {
    let mut d = drawing(BLOCK);
    let mut data = d.model().clone();
    data["links"][4]["label"] = json!(r"5% $\frac{x_1}{y_2}$ {note} -- (not a point)");
    data["links"][4]["labelPos"] = json!(0.20004);
    data["boxes"][2]["text"] = json!(r"K_{\%}");
    d.set_model(data);
    let code = Graphs.to_code(&d, &[], &CodeContext::default()).unwrap();
    let edited = code.body.replace(
        " -- cycle;\n\\node[rectangle,",
        " -- cycle;\n% polygon note\n\\node[rectangle,",
    );
    let parsed = Graphs.parse(&edited, DiagramLanguage::Tikz, None).unwrap();
    assert_eq!(parsed.model["boxes"].as_array().unwrap().len(), 7);
    assert_eq!(parsed.model["boxes"][2]["text"], r"K_{\%}");
    assert_eq!(
        parsed.model["links"][4]["label"],
        d.model()["links"][4]["label"]
    );
    assert_eq!(parsed.model["links"][4]["sign"], "-");
    assert!(
        parsed
            .raw
            .iter()
            .all(|block| block.text == "% polygon note\n")
    );
    assert_eq!(parsed.raw.len(), 4);
    d.set_model(parsed.model);
    assert_eq!(
        Graphs
            .to_code(&d, &parsed.raw, &CodeContext::default())
            .unwrap()
            .body,
        edited
    );
}

#[test]
fn tikz_2_5_starters_open_edit_and_round_trip() {
    for (id, edited, field, value) in [
        (
            "state-machine",
            "n2",
            "initial",
            FieldValue::Text("r".into()),
        ),
        ("feedback-loop", "n3", "dir", FieldValue::Text("l".into())),
        ("swimlane", "n1", "dir", FieldValue::Text("l".into())),
        ("model-architecture", "n5", "cells", FieldValue::Number(7.)),
    ] {
        let drawing = starter_drawing(id);
        let code = starter_code(id);
        assert!(Graphs.draws(&drawing), "{id}");
        assert_eq!(written(&drawing), code, "{id}");
        let source = starter_text(id);
        let mut session = open_session(&source, DiagramLanguage::Tikz);
        assert_eq!(
            (session.opened(), session.first_tab()),
            (Opened::Drawn, Tab::Draw),
            "{id}"
        );
        assert_eq!(session.file_text(), source, "{id}");
        let adopted = open_session(&code, DiagramLanguage::Tikz);
        assert!(adopted.drawable(), "{id}");
        assert_eq!(adopted.file_text(), code, "{id}");
        let original = model::FlowModel::read(drawing.model()).unwrap();
        let parsed = Graphs
            .parse(picture(&code), DiagramLanguage::Tikz, None)
            .unwrap();
        assert!(parsed.raw.is_empty(), "{id}: {:?}", parsed.raw);
        let adopted_model = model::FlowModel::read(&parsed.model).unwrap();
        assert_eq!(adopted_model.links.len(), original.links.len(), "{id}");
        assert_eq!(
            adopted_model
                .boxes
                .iter()
                .map(|b| b.shape.as_str())
                .collect::<Vec<_>>(),
            original
                .boxes
                .iter()
                .map(|b| b.shape.as_str())
                .collect::<Vec<_>>(),
            "{id}"
        );
        let selection = [edited.to_owned()];
        assert!(
            Graphs
                .inspector(&drawing, &selection)
                .unwrap()
                .fields
                .iter()
                .any(|f| f.id == field)
        );
        assert!(session.set_field(&selection, field, &value));
        if id == "model-architecture" {
            assert!(session.set_field(
                &["n1".into()],
                "repeat",
                &FieldValue::Text(r"\mathbb{N}".into())
            ));
            assert!(session.code().contains(r"\times \mathbb{N}"));
            assert!(session.code().contains(r"\usepackage{amssymb}"));
        }
        let clean = open_session(&session.file_text(), DiagramLanguage::Tikz);
        assert_eq!(clean.first_tab(), Tab::Draw, "{id}");
        let note = session
            .code()
            .replace("\\end{tikzpicture}", "% retained note\n\\end{tikzpicture}");
        session.type_code(&note);
        assert!(session.reparse(), "{id}");
        assert_eq!(session.raw_lines(), 1, "{id}");
        session
            .gesture(&Gesture::Move {
                ids: vec!["n1".into()],
                dx: 2.,
                dy: -2.,
            })
            .unwrap();
        let edited = model::FlowModel::read(session.drawing().unwrap().model()).unwrap();
        if id == "swimlane" || id == "model-architecture" {
            let child = if id == "swimlane" { "n3" } else { "n2" };
            let (was, now) = (original.find(child).unwrap(), edited.find(child).unwrap());
            assert_eq!((now.x, now.y), (was.x + 2., was.y - 2.));
            let outside = if id == "swimlane" { "n4" } else { "n5" };
            let (was, now) = (
                original.find(outside).unwrap(),
                edited.find(outside).unwrap(),
            );
            assert_eq!((now.x, now.y), (was.x, was.y));
        }
        let saved = session.file_text();
        assert!(saved.contains("% retained note\n"), "{id}");
        let reopened = open_session(&saved, DiagramLanguage::Tikz);
        assert_eq!(reopened.opened(), Opened::Edited, "{id}");
        assert!(reopened.can_draw(), "{id}");
        assert_eq!(reopened.file_text(), saved, "{id}");
        assert_eq!(
            reopened.drawing().unwrap().model(),
            session.drawing().unwrap().model(),
            "{id}"
        );
    }
}

#[test]
fn an_explicit_child_destination_takes_precedence_over_its_holders_move() {
    let mut d = drawing(SHAPES);
    let mut data = d.model().clone();
    assert!(model::move_to(&mut data, |b| match b.id.as_str() {
        "c1" => Some((0., 10.)),
        "o1" => Some((9., 9.)),
        _ => None,
    }));
    d.set_model(data);
    let m = FlowModel::read(d.model()).unwrap();
    assert_eq!((m.find("o1").unwrap().x, m.find("o1").unwrap().y), (9., 9.));
    assert_eq!(
        (m.find("s1").unwrap().x, m.find("s1").unwrap().y),
        (14., 12.)
    );
}

#[test]
fn a_stack_can_gain_dividers_in_code_from_a_one_cell_model() {
    let mut d = drawing(SHAPES);
    let mut data = d.model().clone();
    data["boxes"][7]["cells"] = json!(1);
    d.set_model(data);
    let parsed = Graphs
        .parse(SHAPES_TIKZ, DiagramLanguage::Tikz, Some(&d))
        .unwrap();
    assert!(parsed.raw.is_empty(), "{:?}", parsed.raw);
    assert_eq!(parsed.model["boxes"][7]["cells"].as_f64(), Some(4.));
}
