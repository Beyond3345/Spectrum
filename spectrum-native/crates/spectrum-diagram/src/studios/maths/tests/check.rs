//! 2.8's `vectors.check.ts`, assertion for assertion: constructions stay exact as their points
//! move, the tools' edits, and what the code says of them. (Its line-by-line code checks are in
//! the fixture cases of `tests.rs`, written by 2.8 itself.)

use super::{body, model_of, starter};
use crate::format::js_json;
use crate::studios::kit::{P, is_colour};
use crate::studios::maths::code::{
    eq_line_ends, in_reach, notate, read_style, styled_vectors, vector_code,
};
use crate::studios::maths::edit::{
    add_panel, add_point, apply_tool, copy_ids, drop_unused, equation_text, find_mut, list,
    name_free, new_axes, new_eq_line, paste_into, remove_ids, set_equation, text, with_text,
};
use crate::studios::maths::labels::beside_side;
use crate::studios::maths::model::{Frame, VectorModel, clip_line, empty, right_corners};
use serde_json::{Value, json};

fn places(model: &Value) -> crate::studios::maths::model::Places {
    model_of(model).resolve()
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= 1e-12 * expected.abs().max(1.),
        "{what}: expected {expected}, got {actual}"
    );
}

fn close_pt(model: &Value, id: &str, x: f64, y: f64, what: &str) {
    let p = places(model)[id];
    close(p.x, x, what);
    close(p.y, y, what);
}

fn moved(model: &Value, id: &str, x: f64, y: f64) -> Value {
    let mut model = model.clone();
    let p = find_mut(&mut model, "points", id).unwrap();
    p["x"] = json!(x);
    p["y"] = json!(y);
    model
}

fn made(model: &Value, tool: &str, picks: &[&str]) -> (Value, String) {
    let mut model = model.clone();
    let picks: Vec<String> = picks.iter().map(|p| (*p).to_owned()).collect();
    let id = apply_tool(&mut model, tool, &picks, true).unwrap_or_else(|| panic!("{tool}"));
    (model, id)
}

fn same(actual: &Value, expected: &Value, what: &str) {
    assert_eq!(js_json(actual), js_json(expected), "{what}");
}

fn ids(model: &Value, key: &str) -> Vec<String> {
    list(model, key)
        .iter()
        .map(|v| text(v, "id").to_owned())
        .collect()
}

fn point(id: &str, x: f64, y: f64) -> Value {
    json!({ "id": id, "name": id, "x": x, "y": y, "panel": "g1" })
}

#[allow(clippy::needless_pass_by_value, reason = "lists written in place")]
fn drawing(points: Vec<Value>, items: Vec<Value>) -> Value {
    json!({ "panels": [{ "id": "g1", "shift": 0 }], "points": points, "items": items })
}

fn four() -> Value {
    drawing(
        vec![
            point("O", 0., 0.),
            point("A", 3.8, 2.9),
            point("B", 5.3, 0.),
            point("C", 1., 3.),
        ],
        vec![],
    )
}

#[test]
fn constructions_are_exact_and_live() {
    let m = starter("vector-ratio");
    close_pt(&m, "M", 4., 4. / 3., "M divides AB 1:2");
    close_pt(
        &moved(&moved(&m, "A", 6., 3.), "B", 0., 0.),
        "M",
        4.,
        2.,
        "M follows A and B",
    );
    let mut two = m.clone();
    find_mut(&mut two, "points", "M").unwrap()["of"] =
        json!({ "kind": "ratio", "a": "A", "b": "B", "m": 3, "n": 1 });
    close_pt(&two, "M", 2.75, 3., "a 3:1 ratio");

    let m = starter("vector-midpoints");
    close_pt(&m, "P", 3., 0., "P is the midpoint of OA");
    close_pt(&m, "Q", 1., 2., "Q is the midpoint of OB");
    // PQ is half AB and parallel to it, wherever the corners go
    let at = places(&moved(&moved(&m, "A", 7.3, -1.1), "B", -2.2, 5.9));
    close(
        2. * (at["Q"].x - at["P"].x),
        at["B"].x - at["A"].x,
        "PQ is half AB in x",
    );
    close(
        2. * (at["Q"].y - at["P"].y),
        at["B"].y - at["A"].y,
        "and in y",
    );

    let m = starter("vector-projections");
    close_pt(&m, "aF", 2.5, 0., "(a) the foot is under B");
    close_pt(&m, "bF", 0., 0., "(b) at a right angle the foot is O");
    close_pt(&m, "cF", -2., 0., "(c) obtuse: behind O");
    // the foot of a slanting line: from P(1,3) to the line through (0,0) and (4,2), at (2,1)
    let slant = moved(&moved(&m, "aA", 4., 2.), "aB", 1., 3.);
    close_pt(&slant, "aF", 2., 1., "the foot on a slanting line");
    let f = places(&slant)["aF"];
    close((1. - f.x) * 4. + (3. - f.y) * 2., 0., "BF is square to OA");

    // u + v and v − u, from O and from the panel's origin
    let (m, sum) = made(&starter("vector-line"), "sum", &["U", "V"]);
    close_pt(&m, &sum, 1., 11., "u + v");
    let from: Vec<&str> = list(&m, "items")
        .iter()
        .filter(|i| text(i, "kind") == "vector" && text(i, "b") == sum)
        .map(|i| text(i, "a"))
        .collect();
    assert_eq!(from, ["O"], "drawn from O");
    let (m, diff) = made(&m, "diff", &["U", "V"]);
    close_pt(&m, &diff, -3., 1., "v − u");
    let shifted = moved(&m, "O", 1., 1.);
    close_pt(&shifted, &diff, -2., 2., "v − u from a moved O");
    close_pt(&shifted, &sum, 0., 10., "u + v from a moved O");
}

#[test]
fn geometry() {
    let frame = |min_x, max_x, min_y, max_y| Frame {
        min_x,
        max_x,
        min_y,
        max_y,
    };
    assert_eq!(
        clip_line(P::new(2., 5.), P::new(-1., 6.), frame(-3.5, 3.5, -1., 7.5)),
        Some((P::new(3.5, 4.5), P::new(-3.5, 5. + 5.5 / 3.))),
        "a line out to the frame"
    );
    assert_eq!(
        clip_line(P::new(0., 0.), P::new(0., 0.), frame(-1., 1., -1., 1.)),
        None,
        "no line through one point"
    );
    assert_eq!(
        right_corners(P::new(0., 0.), P::new(4., 0.), false),
        [P::new(0.35, 0.), P::new(0.35, 0.35), P::new(0., 0.35)],
        "a right-angle mark"
    );
    assert_eq!(
        right_corners(P::new(0., 0.), P::new(4., 0.), true)[1],
        P::new(0.35, -0.35),
        "flipped"
    );
    assert_eq!(
        eq_line_ends(1., 0., -1., frame(-2., 2., -2., 2.)),
        Some((P::new(1., -2.), P::new(1., 2.))),
        "an upright line runs upwards"
    );
    assert_eq!(
        eq_line_ends(1., 0., -5., frame(-2., 2., -2., 2.)),
        None,
        "one outside the frame isn’t drawn"
    );
    // a length or coordinate typed in stays where TeX can draw it
    assert_eq!(
        (
            in_reach(1.5e10, false),
            in_reach(-1e12, false),
            in_reach(2.5, false)
        ),
        (100., -100., 2.5)
    );
    assert!(
        (in_reach(1e9, true) - 2845.).abs() < 0.5,
        "within a metre, 2845 pt"
    );
    assert_eq!(
        [
            beside_side(P::new(0., 1.), false),
            beside_side(P::new(1., 1.), false),
            beside_side(P::new(1., 0.), true),
            beside_side(P::new(-1., -2.), false)
        ],
        ["left", "above left", "below", "below right"],
        "auto’s sides as TikZ sets them"
    );
}

#[test]
fn edits() {
    let m = starter("vector-ratio");
    // removing A takes M (built on it), the vector to A, the segment AB and the vector to M
    let mut gone = m.clone();
    assert!(remove_ids(&mut gone, &["A".into()]));
    assert_eq!(
        ids(&gone, "points"),
        ["O", "B"],
        "points built on A go with it"
    );
    assert_eq!(ids(&gone, "items"), ["b"], "and what’s drawn on them");
    // copying M brings A and B; pasted, the copy is built on the copies
    let clip = copy_ids(&m, &["m".into()]).unwrap();
    assert_eq!(ids(&clip, "points"), ["O", "A", "B", "M"]);
    let mut pasted = m.clone();
    let new = paste_into(&mut pasted, &clip, "g1", P::new(1., -1.));
    assert_eq!(list(&pasted, "points").len(), 8, "four points more");
    let copy = list(&pasted, "points")
        .iter()
        .find(|p| text(p, "id") == new[3])
        .unwrap()
        .clone();
    assert_eq!(text(&copy["of"], "kind"), "ratio");
    assert!(
        new.iter().any(|id| id == text(&copy["of"], "a")),
        "the copy divides the copied segment"
    );
    let names: std::collections::HashSet<&str> = list(&pasted, "points")
        .iter()
        .map(|p| text(p, "name"))
        .collect();
    assert_eq!(names.len(), 8, "with names of their own");
    close_pt(&pasted, &new[3], 5., 1. / 3., "and sits a step away");
    // tools
    let (vec, id) = made(&pasted, "vector", &["O", "B"]);
    same(
        list(&vec, "items").last().unwrap(),
        &json!({ "id": id, "kind": "vector", "a": "O", "b": "B" }),
        "a vector, its look left to the Style",
    );
    let mut old = pasted.clone();
    let id = apply_tool(&mut old, "vector", &["O".into(), "B".into()], false).unwrap();
    same(
        list(&old, "items").last().unwrap(),
        &json!({ "id": id, "kind": "vector", "a": "O", "b": "B", "width": "very thick" }),
        "very thick where the Style has no vector thickness",
    );
    let picks = |ids: &[&str]| ids.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        apply_tool(&mut old, "vector", &picks(&["O", "O"]), true),
        None,
        "not to itself"
    );
    assert_eq!(
        apply_tool(&mut old, "polygon", &picks(&["O", "A"]), true),
        None,
        "a polygon needs three"
    );
    let mut axes = pasted.clone();
    let id = new_axes(&mut axes, "g1").unwrap();
    same(
        list(&axes, "items").last().unwrap(),
        &json!({ "id": id, "kind": "axes", "panel": "g1", "x": [-1.5, 6.5], "y": [-1.5, 4.5], "ticks": true }),
        "axes past the points, no second O",
    );
    let mut two = m.clone();
    add_panel(&mut two).unwrap();
    let panels: Vec<Value> = list(&two, "panels")
        .iter()
        .map(|p| json!([p["shift"], p["caption"]]))
        .collect();
    same(
        &json!(panels),
        &json!([[0, "(a)"], [8.5, "(b)"]]),
        "a second panel to the right",
    );
}

#[test]
fn the_style_read_back() {
    let style = |raw: Value| read_style(raw.as_object().unwrap());
    let plain = style(json!({}));
    assert_eq!(
        (
            plain.scale,
            plain.grid,
            plain.tips.as_str(),
            plain.tip_size,
            plain.point_size
        ),
        (1., 0.5, "stealth", 1., 2.)
    );
    assert!(plain.width.is_none() && plain.vector_width.is_none() && plain.colour.is_none());
    let kept = style(json!({ "width": "huge", "vectorWidth": 1.5, "colour": " ", "tips": "none" }));
    assert_eq!(
        kept.vector_width,
        Some(crate::studios::kit::Thickness::Pt(1.5)),
        "a style read back keeps what it can"
    );
    assert!(kept.width.is_none() && kept.colour.is_none() && kept.tips == "stealth");
    // Style › Vector thickness › Normal is kept as null, so new vectors stay thin
    let raw = |v: Value| v.as_object().unwrap().clone();
    assert_eq!(
        [
            styled_vectors(&raw(json!({ "vectorWidth": null }))),
            styled_vectors(&raw(json!({ "vectorWidth": "very thick" }))),
            styled_vectors(&raw(json!({})))
        ],
        [true, true, false],
        "Normal is a vector thickness, a missing one is pre-2.0"
    );
    assert!(style(json!({ "vectorWidth": null })).vector_width.is_none());
    assert_eq!(
        [
            style(json!({ "notation": "vec" })).notation,
            style(json!({ "notation": "bold" })).notation,
            style(json!({ "notation": "hat" })).notation
        ],
        [Some("vec"), None, None],
        "the Style’s notation read back"
    );
    assert_eq!(
        [
            notate("$\\mathbf{a}+\\mathbf {b}$", Some("vec")),
            notate("$\\mathbf{OA}$", Some("arrow")),
            notate("$\\mathbf{a}$", Some("vv")),
            notate("$\\mathbf{a}$", None)
        ],
        [
            "$\\vec{a}+\\vec {b}$",
            "$\\overrightarrow{OA}$",
            "$\\vv{a}$",
            "$\\mathbf{a}$"
        ],
        "notations"
    );
}

#[test]
fn fixes_of_2_5() {
    // clearing a label's text keeps its side, size and colour; a label with nothing else goes
    let emptied = with_text(
        Some(&json!({ "text": "$A$", "side": "below", "size": "small", "colour": "red" })),
        "",
    );
    same(
        &emptied.unwrap(),
        &json!({ "text": "", "side": "below", "size": "small", "colour": "red" }),
        "an emptied label keeps its look",
    );
    same(
        &with_text(Some(&json!({ "text": "$\\mathbf{a}$", "pos": 0.3 })), "").unwrap(),
        &json!({ "text": "", "pos": 0.3 }),
        "and its place along the line",
    );
    assert_eq!(
        with_text(Some(&json!({ "text": "$A$" })), ""),
        None,
        "a label with nothing but text goes"
    );
    same(
        &with_text(Some(&json!({ "text": "", "colour": "red" })), "x").unwrap(),
        &json!({ "text": "x", "colour": "red" }),
        "new text takes the kept look",
    );
    // the swatches are colours the shared field takes
    for colour in [
        "black", "blue", "red", "teal", "orange", "violet", "gray", "blue!50", "red!50",
    ] {
        assert!(is_colour(colour), "{colour}");
    }
    // a point's name is its own in its panel
    let m = starter("vector-ratio");
    assert_eq!(
        [
            name_free(&m, "A", "B"),
            name_free(&m, "A", "A"),
            name_free(&m, "A", "Z")
        ],
        [false, true, true],
        "no second B in a panel"
    );
    let mut two = m.clone();
    let second = add_panel(&mut two).unwrap();
    let mut a9 = list(&m, "points")[1].clone();
    a9["id"] = json!("A9");
    a9["panel"] = json!(second);
    two["points"].as_array_mut().unwrap().push(a9);
    assert!(
        name_free(&two, "A9", "A"),
        "another panel may have its own A"
    );
    // a pick given up takes away the points it made that nothing uses
    let mut picked = m.clone();
    picked["points"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "v9", "name": "Z", "x": 9, "y": 9, "panel": "g1" }));
    drop_unused(&mut picked, &["v9".into()]);
    assert_eq!(
        list(&picked, "points").len(),
        list(&m, "points").len(),
        "a stray point goes"
    );
    let mut kept = m.clone();
    drop_unused(&mut kept, &["A".into(), "B".into()]);
    same(&kept, &m, "a point a vector or construction uses stays");
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "2.8's check of its 2.5 items, in its order"
)]
fn the_items_of_2_5() {
    let has = |model: &Value, line: &str| body(model, &json!({})).iter().any(|l| l == line);
    // a point made by a drawing tool has no dot or letter; the Point tool's has both
    let mut bare = four();
    let id = add_point(&mut bare, "g1", P::new(1., 1.), true);
    let p = find_mut(&mut bare, "points", &id).unwrap().clone();
    assert!(
        p.get("dot").is_none() && p.get("label").is_none(),
        "a tool’s point is bare"
    );
    let mut named = four();
    let id = add_point(&mut named, "g1", P::new(1., 1.), false);
    let p = find_mut(&mut named, "points", &id).unwrap().clone();
    assert_eq!(
        (p["dot"].as_bool(), text(&p["label"], "text")),
        (Some(true), "$D$")
    );

    // where two lines cross, following their points; nowhere while parallel, and left out
    let (m, meet) = made(&four(), "meet", &["O", "A", "B", "C"]);
    let x = places(&m)[&meet];
    close(x.y / x.x - 2.9 / 3.8, 0., "on OA");
    close((x.y - 0.) * (1. - 5.3) - (x.x - 5.3) * 3., 0., "and on BC");
    assert!(has(
        &m,
        "\\coordinate (D) at (intersection of O--A and B--C);"
    ));
    let mut parallel = moved(&m, "C", 5.3 + 3.8, 2.9);
    assert!(
        places(&parallel)[&meet].x.is_nan(),
        "parallel lines meet nowhere"
    );
    parallel["items"] = json!([{ "id": "v", "kind": "vector", "a": "O", "b": meet }]);
    assert!(
        !body(&parallel, &json!({}))
            .iter()
            .any(|l| l.contains("(D)")),
        "so it is left out"
    );
    close_pt(
        &moved(&m, "A", 1., 1.),
        &meet,
        15.9 / 7.3,
        15.9 / 7.3,
        "and it follows A",
    );

    // a signed scalar multiple, drawn from the tail with its label
    let v = drawing(
        vec![point("O", 0., 0.), point("V", 1., 2.)],
        vec![
            json!({ "id": "v", "kind": "vector", "a": "O", "b": "V", "label": { "text": "$\\mathbf{v}$" } }),
        ],
    );
    let (twice, tip) = made(&v, "scale", &["O", "V"]);
    close_pt(&twice, &tip, 2., 4., "2v");
    let mut negative = twice.clone();
    find_mut(&mut negative, "points", &tip).unwrap()["of"]["k"] = json!(-2);
    close_pt(&negative, &tip, -2., -4., "−2v");
    close_pt(
        &moved(&negative, "V", 1., -1.),
        &tip,
        -2.,
        2.,
        "following v",
    );
    let lines: Vec<String> = body(&negative, &json!({}))
        .into_iter()
        .filter(|l| l.contains("(A)"))
        .collect();
    assert_eq!(
        lines,
        [
            "\\coordinate (A) at ($(O)!-2!(V)$);",
            "\\draw[->] (O) -- (A) node[midway, above left] {$2\\mathbf{v}$};"
        ],
        "written with calc, labelled from v’s own label, placed clear of the arrows"
    );
    let p = find_mut(&mut negative, "points", &tip).unwrap().clone();
    assert!(
        p.get("dot").is_none() && p.get("label").is_none(),
        "its tip bare"
    );

    // AB placed at P: v − u from P
    let (placed, tip) = made(&four(), "place", &["O", "A", "C"]);
    close_pt(&placed, &tip, 4.8, 5.9, "OA from C");
    let drawn = &list(&placed, "items")[0];
    same(
        drawn,
        &json!({ "id": drawn["id"], "kind": "vector", "a": "C", "b": tip, "label": { "text": "$\\mathbf{a}$" } }),
        "drawn from C, named a, its label placed clear",
    );

    // the reflection of P(1,1) in x + y = 5 is (4,4), and follows
    let m = drawing(
        vec![point("P", 1., 1.), point("M", 0., 5.), point("N", 5., 0.)],
        vec![],
    );
    let (mirror, image) = made(&m, "reflect", &["P", "M", "N"]);
    close_pt(&mirror, &image, 4., 4., "P′");
    close_pt(
        &moved(&mirror, "P", 0., 0.),
        &image,
        5.,
        5.,
        "F(0,0) = (5,5)",
    );
    assert!(
        has(&mirror, "\\coordinate (A) at ($(P)!2!($(M)!(P)!(N)$)$);"),
        "twice the way to the foot"
    );

    // a parallel and a perpendicular through a point: a line through it and a bare point
    let (par, line) = made(&four(), "parallel", &["O", "B", "C"]);
    let aim = text(list(&par, "points").last().unwrap(), "id").to_owned();
    close_pt(&par, &aim, 6.3, 3., "parallel to OB through C");
    same(
        list(&par, "items").last().unwrap(),
        &json!({ "id": line, "kind": "line", "a": "C", "b": aim }),
        "the line is selected",
    );
    let (perp, _) = made(&four(), "perp", &["O", "B", "C"]);
    let aim = text(list(&perp, "points").last().unwrap(), "id").to_owned();
    close_pt(&perp, &aim, 1., 8.3, "square to OB through C");
    assert!(
        has(&perp, "\\coordinate (D) at ($(C)!1!90:($(C)+(B)-(O)$)$);"),
        "OB turned a quarter about C"
    );
    let frame = |model: &Value| model_of(model).frame_of("g1", &places(model));
    assert_eq!(
        frame(&perp),
        frame(&four()),
        "the aiming point doesn’t stretch the frame"
    );

    // a line from its equation with its intercepts, which follow it
    assert_eq!(
        [
            equation_text(4., 1., -9.),
            equation_text(-1., 0., 2.5),
            equation_text(0., 0., 0.)
        ],
        ["$4x+y-9=0$", "$-x+2.5=0$", "$0=0$"],
        "equations as TeX"
    );
    let mut m = drawing(vec![], vec![]);
    let e = new_eq_line(&mut m, "g1");
    for (key, value) in [("a", 4.), ("b", 1.), ("c", -9.)] {
        assert!(set_equation(&mut m, &e, key, value));
    }
    let (xi, yi) = (list(&m, "points")[0].clone(), list(&m, "points")[1].clone());
    close_pt(&m, text(&xi, "id"), 2.25, 0., "x-intercept");
    close_pt(&m, text(&yi, "id"), 0., 9., "y-intercept");
    assert_eq!(
        [
            text(&list(&m, "items")[0]["label"], "text"),
            text(&xi["label"], "text"),
            text(&yi["label"], "text"),
            text(&xi, "shape")
        ],
        ["$4x+y-9=0$", "$(2.25,0)$", "$(0,9)$", "cross"],
        "their labels followed, crosses"
    );
    let mut own = m.clone();
    find_mut(&mut own, "points", text(&xi, "id")).unwrap()["label"] = json!({ "text": "$X$" });
    set_equation(&mut own, &e, "c", -8.);
    assert_eq!(
        text(&list(&own, "points")[0]["label"], "text"),
        "$X$",
        "a label of its own stays"
    );
    let mut flat = m.clone();
    set_equation(&mut flat, &e, "a", 0.);
    assert!(
        places(&flat)[text(&xi, "id")].x.is_nan(),
        "a flat line has no x-intercept"
    );
    let coordinates = |model: &Value| {
        body(model, &json!({}))
            .into_iter()
            .filter(|l| l.starts_with("\\coordinate") || l.contains("=0$"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        coordinates(&flat)
            .iter()
            .filter(|l| l.starts_with("\\coordinate"))
            .count(),
        1
    );
    assert_eq!(
        coordinates(&m),
        [
            "\\coordinate (A) at (2.25,0);",
            "\\coordinate (B) at (0,9);",
            "\\draw (-0.25,10) -- (2.5,-1) node[midway, above right] {$4x+y-9=0$};"
        ],
        "the line out to the frame, left to right"
    );
    let mut none = m.clone();
    remove_ids(&mut none, std::slice::from_ref(&e));
    assert!(
        list(&none, "points").is_empty(),
        "its intercepts go with it"
    );

    // an angle: the one less than a half turn, written as the angle pic, live on its points
    let (angle, id) = made(&four(), "angle", &["O", "B", "A"]);
    same(
        &list(&angle, "items")[0],
        &json!({ "id": id, "kind": "angle", "at": "O", "from": "B", "to": "A", "label": { "text": "$\\theta$" } }),
        "from OB anticlockwise to OA",
    );
    let (other, _) = made(&four(), "angle", &["O", "A", "B"]);
    assert_eq!(
        text(&list(&other, "items")[0], "from"),
        "B",
        "whichever side is clicked first"
    );

    // a circle and an arc, with the numbers they have now
    let m = drawing(
        vec![
            point("O", 0., 0.),
            point("Q", 1.2, 1.6),
            point("S", -1.5, 0.),
        ],
        vec![],
    );
    let (circle, _) = made(&m, "circle", &["O", "Q"]);
    assert!(
        has(&circle, "\\draw (O) circle[radius=2];"),
        "a circle through Q"
    );
    assert!(
        has(&moved(&circle, "Q", 0., 3.), "\\draw (O) circle[radius=3];"),
        "following Q"
    );
    let (arc, _) = made(&m, "arc", &["O", "S", "Q"]);
    assert!(has(
        &arc,
        "\\draw (S) arc[start angle=180, end angle=413.13, radius=1.5];"
    ));

    // drop to both axes, dotted in the point's colour; equal-length ticks, one more each time
    let mut a = point("A", 2., 3.);
    a["colour"] = json!("red");
    let m = drawing(vec![point("O", 0., 0.), a], vec![]);
    let (both, _) = made(&m, "dropBoth", &["A"]);
    assert!(has(
        &both,
        "\\draw[dotted, red] (A -| 0,0) -- (A) -- (A |- 0,0);"
    ));
    let (mut ticked, id) = made(&m, "ticks", &["O", "A"]);
    same(
        &list(&ticked, "items")[0],
        &json!({ "id": id, "kind": "segment", "a": "O", "b": "A", "ticks": 1 }),
        "a segment with one tick",
    );
    for n in [2, 3, 1] {
        ticked = made(&ticked, "ticks", &["A", "O"]).0;
        assert_eq!(
            list(&ticked, "items")[0]["ticks"].as_f64(),
            Some(f64::from(n)),
            "then {n}"
        );
    }

    // esvect only when \vv is written; bold writes what it did
    let named = model_of(&starter("vector-ratio"));
    let code = |style: Value| vector_code(&named, &read_style(style.as_object().unwrap()));
    assert_eq!(
        code(json!({ "notation": "vv" })).packages,
        ["tikz", "esvect"],
        "esvect for \\vv"
    );
    assert_eq!(
        code(json!({ "notation": "bold" })),
        code(json!({})),
        "bold writes what it did"
    );

    // copied and pasted, a construction is built on the copies
    let (m, meet) = made(&four(), "meet", &["O", "A", "B", "C"]);
    let clip = copy_ids(&m, std::slice::from_ref(&meet)).unwrap();
    let mut pasted = m.clone();
    let new = paste_into(&mut pasted, &clip, "g1", P::new(1., 0.));
    let copy = list(&pasted, "points").last().unwrap();
    assert_eq!(text(&copy["of"], "kind"), "meet");
    for key in ["a", "b", "c", "d"] {
        assert!(
            new.iter().any(|id| id == text(&copy["of"], key)),
            "built on the copied points"
        );
    }
}

#[test]
fn version_5_only_with_what_is_new() {
    let needs =
        |model: &Value, style: Value| model_of(model).needs_version_5(style.as_object().unwrap());
    let old = [
        "vector-line",
        "vector-ratio",
        "vector-midpoints",
        "vector-projections",
    ];
    for id in old {
        assert!(!needs(&starter(id), json!({})), "{id} stays as it was");
    }
    let added = [
        ("vector-free-body", false),
        ("vector-triangle-law", false),
        ("vector-parallelogram-law", false),
        ("vector-force-polygon", false),
        ("vector-position-ij", false),
        ("vector-cevians", true),
        ("vector-angle", true),
        ("vector-eqline", true),
        ("vector-scalar-multiples", true),
    ];
    for (id, newer) in added {
        assert_eq!(needs(&starter(id), json!({})), newer, "{id}");
    }
    assert!(needs(
        &made(&four(), "meet", &["O", "A", "B", "C"]).0,
        json!({})
    ));
    assert!(needs(
        &starter("vector-ratio"),
        json!({ "notation": "vec" })
    ));
    assert!(
        !needs(&made(&four(), "place", &["O", "A", "C"]).0, json!({})),
        "2.4’s v − u"
    );
    let beside = drawing(
        vec![point("A", 0., 0.), point("B", 0., 3.)],
        vec![
            json!({ "id": "v", "kind": "vector", "a": "A", "b": "B", "label": { "text": "$a$", "side": "beside" } }),
        ],
    );
    assert!(needs(&beside, json!({})), "beside the arrow is version 5");

    // a point the tools make has its letter where it's clear (O below left)
    let mut m = empty();
    add_point(&mut m, "g1", P::new(1., 1.), false);
    same(
        &list(&m, "points")[0]["label"],
        &json!({ "text": "$A$" }),
        "a new point’s letter",
    );
    let mut m = empty();
    add_point(&mut m, "g1", P::new(0., 0.), false);
    same(
        &list(&m, "points")[0]["label"],
        &json!({ "text": "$O$", "side": "below left" }),
        "O below left",
    );

    // the starters: where their constructions put things
    close_pt(
        &starter("vector-parallelogram-law"),
        "C",
        5.5,
        3.5,
        "the parallelogram’s fourth corner",
    );
    close_pt(
        &starter("vector-cevians"),
        "G",
        8. / 3.,
        4. / 3.,
        "the medians meet at the centroid",
    );
    close_pt(
        &moved(&starter("vector-scalar-multiples"), "V", 1., 2.),
        "Km",
        9.,
        -2.,
        "−v follows v",
    );
    close_pt(&starter("vector-eqline"), "X", 3., 0., "the x intercept");
    let nothing = VectorModel::read(&json!({ "nothing": true })).unwrap();
    assert_eq!(nothing.points.len(), 0);
}

#[test]
fn ticks_run_the_whole_axis_and_a_stray_line_can_be_picked() {
    use crate::studio::Studio as _;
    use crate::studios::maths::{Maths, code::tick_values};
    use crate::{DiagramLanguage, Drawing};
    assert_eq!(tick_values(-2., 2., 1.), [-1., 1.]);
    let ticks = tick_values(-2., 6., 0.05);
    assert!(
        ticks.len() <= 60 && ticks.last().is_some_and(|t| *t > 5.7),
        "{ticks:?}"
    );
    // sixty is still every one of them
    assert_eq!(tick_values(0., 6.05, 0.1).len(), 60);

    let line = json!({ "id": "l1", "kind": "eqline", "panel": "g1", "a": 1, "b": 1, "c": 100 });
    let angle = json!({ "id": "a1", "kind": "angle", "at": "O", "from": "A", "to": "B" });
    let model = drawing(
        vec![point("O", 0., 0.), point("A", 2., 0.), point("B", 0., 2.)],
        vec![line, angle],
    );
    let arc = |scale: f64| {
        let style = json!({ "scale": scale });
        let drawing = Drawing::new(
            DiagramLanguage::Tikz,
            Some("vectors"),
            style.as_object().unwrap().clone(),
            model.clone(),
            &[],
        );
        let scene = Maths.scene(&drawing);
        assert!(scene.item("l1").is_some(), "the line off the drawing");
        // a centimetre on paper is the same grid length at any scale
        let grid = Maths.grid(&drawing);
        scene.item("a1").unwrap().bounds.w * grid.unit
    };
    assert!((arc(1.) - arc(2.)).abs() < 1., "{} {}", arc(1.), arc(2.));
}
