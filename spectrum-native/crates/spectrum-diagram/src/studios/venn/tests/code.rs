//! The picture: 2.8's own code byte for byte, the packages its labels' maths needs, where long
//! names go, and the round trip back from that code into the values.

use super::super::code::code;
use super::super::geometry::{Circle, SIZE, circles_of};
use super::super::model::Values;
use super::super::parse;
use crate::studios::kit::P;
use crate::studios::kit::js_hypot;
use crate::studios::kit::labels::{Anchor, Label, LabelBox, overlap, text_box};
use serde_json::{Value, json};

/// 2.8's own `vennCode` for this case.
const DEFAULT: &str = r"\begin{tikzpicture}
\fill[black!20] (0,-1.2) arc[start angle=306.87, end angle=413.13, radius=1.5] arc[start angle=126.87, end angle=233.13, radius=1.5] -- cycle;
\draw (-0.9,0) circle[radius=1.5];
\draw (0.9,0) circle[radius=1.5];
\draw (-2.9,-2) rectangle (2.9,2);
\node[anchor=south east] at (-1.961,1.061) {$A$};
\node[anchor=south west] at (1.961,1.061) {$B$};
\node[anchor=north west] at (-2.9,2) {$U$};
\end{tikzpicture}
";

/// 2.8's own `vennCode` for this case.
const ALL3: &str = r"\begin{tikzpicture}
\fill[blue!25] (0,1.725) arc[start angle=54.736, end angle=245.264, radius=1.5] arc[start angle=174.736, end angle=114.736, radius=1.5] arc[start angle=185.264, end angle=125.264, radius=1.5] -- cycle;
\fill[blue!25] (0,1.725) arc[start angle=414.736, end angle=354.736, radius=1.5] arc[start angle=65.264, end angle=5.264, radius=1.5] arc[start angle=294.736, end angle=485.264, radius=1.5] -- cycle;
\fill[blue!25] (0,-0.725) arc[start angle=305.264, end angle=245.264, radius=1.5] arc[start angle=174.736, end angle=365.264, radius=1.5] arc[start angle=294.736, end angle=234.736, radius=1.5] -- cycle;
\fill[blue!25] (0.628,0.362) arc[start angle=354.736, end angle=414.736, radius=1.5] arc[start angle=125.264, end angle=185.264, radius=1.5] arc[start angle=114.736, end angle=65.264, radius=1.5] -- cycle;
\fill[blue!25] (-1.494,-0.862) arc[start angle=245.264, end angle=305.264, radius=1.5] arc[start angle=234.736, end angle=185.264, radius=1.5] arc[start angle=114.736, end angle=174.736, radius=1.5] -- cycle;
\fill[blue!25] (0.628,0.362) arc[start angle=354.736, end angle=305.264, radius=1.5] arc[start angle=234.736, end angle=294.736, radius=1.5] arc[start angle=5.264, end angle=65.264, radius=1.5] -- cycle;
\fill[blue!25] (0,-0.725) arc[start angle=305.264, end angle=354.736, radius=1.5] arc[start angle=65.264, end angle=114.736, radius=1.5] arc[start angle=185.264, end angle=234.736, radius=1.5] -- cycle;
\fill[blue!25, even odd rule] (-2.866,-3) rectangle (2.866,2.5) (-1.494,-0.862) arc[start angle=245.264, end angle=54.736, radius=1.5] arc[start angle=485.264, end angle=294.736, radius=1.5] arc[start angle=365.264, end angle=174.736, radius=1.5] -- cycle;
\draw (-0.866,0.5) circle[radius=1.5];
\draw (0.866,0.5) circle[radius=1.5];
\draw (0,-1) circle[radius=1.5];
\draw (-2.866,-3) rectangle (2.866,2.5);
\node[anchor=south east] at (-1.927,1.561) {$A$};
\node[anchor=south west] at (1.927,1.561) {$B$};
\node[anchor=north west] at (1.061,-2.061) {$C$};
\node[anchor=north west] at (-2.866,2.5) {$U$};
\node at (-1.466,0.8) {1};
\node at (1.434,0.85) {2};
\node at (-0.016,-1.65) {4};
\node at (-0.016,1) {3};
\node at (-0.866,-0.5) {5};
\node at (0.884,-0.5) {6};
\node at (-0.016,0) {7};
\node at (-2.016,-2.15) {0};
\end{tikzpicture}
";

/// 2.8's own `vennCode` for this case.
const TWO_SETS: &str = r"\begin{tikzpicture}
\fill[black!20] (0,-1.2) arc[start angle=306.87, end angle=413.13, radius=1.5] arc[start angle=126.87, end angle=233.13, radius=1.5] -- cycle;
\draw (-0.9,0) circle[radius=1.5];
\draw (0.9,0) circle[radius=1.5];
\node[anchor=south east] at (-1.961,1.061) {$A$};
\node[anchor=south west] at (1.961,1.061) {$B$};
\end{tikzpicture}
";

/// 2.8's own `vennCode` for this case.
const ESCAPED: &str = r"\begin{tikzpicture}
\fill[black!20] (0,-1.2) arc[start angle=306.87, end angle=413.13, radius=1.5] arc[start angle=126.87, end angle=233.13, radius=1.5] -- cycle;
\draw (-0.9,0) circle[radius=1.5];
\draw (0.9,0) circle[radius=1.5];
\draw (-3.391,-2) rectangle (2.9,2);
\node[anchor=south east] at (-1.961,1.061) {Pass \%};
\node[anchor=south west] at (1.961,1.061) {$B$};
\node[anchor=north west] at (-3.391,2) {$U$};
\node at (0.009,0) {20\%};
\end{tikzpicture}
";

/// 2.8's own `vennCode` for this case.
const LONG2: &str = r"\begin{tikzpicture}
\fill[black!20] (0,-1.2) arc[start angle=306.87, end angle=413.13, radius=1.5] arc[start angle=126.87, end angle=233.13, radius=1.5] -- cycle;
\draw (-0.9,0) circle[radius=1.5];
\draw (0.9,0) circle[radius=1.5];
\draw (-3.716,-2) rectangle (4.141,2);
\node[anchor=south east] at (-1.961,1.061) {Physics};
\node[anchor=south west] at (1.961,1.061) {Chemistry};
\node[anchor=north west] at (-3.716,2) {$U$};
\node at (3.184,-1) {7};
\end{tikzpicture}
";

/// 2.8's own `vennCode` for this case.
const LONG3: &str = r"\begin{tikzpicture}
\fill[black!20] (0.628,0.362) arc[start angle=354.736, end angle=414.736, radius=1.5] arc[start angle=125.264, end angle=185.264, radius=1.5] arc[start angle=114.736, end angle=65.264, radius=1.5] -- cycle;
\draw (-0.866,0.5) circle[radius=1.5];
\draw (0.866,0.5) circle[radius=1.5];
\draw (0,-1) circle[radius=1.5];
\draw (-3.682,-3) rectangle (4.107,2.5);
\node[anchor=south east] at (-1.927,1.561) {Physics};
\node[anchor=south west] at (1.927,1.561) {Chemistry};
\node[anchor=north west] at (1.061,-2.061) {Biology};
\node[anchor=north west] at (-3.682,2.5) {$U$};
\node at (0.018,0) {3};
\node at (-2.532,-1.85) {7};
\end{tikzpicture}
";

fn values(more: &Value) -> Values {
    Values::default().with(more)
}

/// Every region shaded and counted, in a shade that isn't the default.
fn all_regions() -> Value {
    let mut more = json!({ "sets": "3", "shade": "blue!25" });
    if let Some(map) = more.as_object_mut() {
        for mask in [0, 1, 2, 3, 4, 5, 6, 7] {
            map.insert(format!("shade{mask}"), json!(true));
            map.insert(format!("text{mask}"), json!(mask.to_string()));
        }
    }
    more
}

/// The long names of 2.8's check, with a count inside and one outside.
fn long_names(sets: &str) -> Value {
    json!({
        "sets": sets, "a": "Physics", "b": "Chemistry", "c": "Biology", "text0": "7", "text7": "3"
    })
}

#[test]
fn a_new_drawing_is_two_sets_with_the_lens_shaded() {
    let drawing = code(&Values::default());
    assert_eq!(drawing.body, DEFAULT);
    let lines: Vec<&str> = drawing.body.split('\n').collect();
    assert_eq!(lines[0], "\\begin{tikzpicture}", "a picture");
    assert!(
        lines[1].starts_with("\\fill[black!20] ("),
        "the lens, two arcs: {}",
        lines[1]
    );
    assert_eq!(lines[1].matches("arc[").count(), 2);
    assert!(lines[1].ends_with(" -- cycle;"));
    assert_eq!(
        &lines[2..],
        [
            "\\draw (-0.9,0) circle[radius=1.5];",
            "\\draw (0.9,0) circle[radius=1.5];",
            "\\draw (-2.9,-2) rectangle (2.9,2);",
            "\\node[anchor=south east] at (-1.961,1.061) {$A$};",
            "\\node[anchor=south west] at (1.961,1.061) {$B$};",
            "\\node[anchor=north west] at (-2.9,2) {$U$};",
            "\\end{tikzpicture}",
            "",
        ],
        "the circles, the frame and the names"
    );
    assert_eq!(drawing.packages, ["tikz"], "TikZ alone");
}

#[test]
fn three_sets_shade_every_region_with_one_fill_each() {
    let drawing = code(&values(&all_regions()));
    assert_eq!(drawing.body, ALL3);
    assert_eq!(
        drawing
            .body
            .lines()
            .filter(|line| line.starts_with("\\fill[blue!25"))
            .count(),
        8,
        "three sets: one \\fill per region, outside too"
    );
    assert!(
        drawing
            .body
            .contains("\\fill[blue!25, even odd rule] (-2.866,-3) rectangle (2.866,2.5) ("),
        "outside: the frame less the sets"
    );
    assert_eq!(
        drawing
            .body
            .lines()
            .filter(|line| line.starts_with("\\node at"))
            .count(),
        8,
        "a count in each region"
    );
    assert_eq!(drawing.packages, ["tikz"], "TikZ alone");
}

#[test]
fn two_sets_have_no_third_set_and_no_outside_without_the_frame() {
    let drawing = code(&values(&json!({
        "shade4": true, "text4": "x", "shade0": true, "universe": false
    })));
    assert_eq!(drawing.body, TWO_SETS);
    assert_eq!(
        [
            drawing.body.contains("{x}"),
            drawing.body.contains("even odd"),
            drawing.body.contains("rectangle"),
        ],
        [false, false, false],
        "no C, no outside without the frame"
    );
}

#[test]
fn a_bare_percent_in_a_name_or_a_count_is_escaped() {
    let drawing = code(&values(&json!({ "a": "Pass %", "text3": "20%" })));
    assert_eq!(drawing.body, ESCAPED);
    assert_eq!(
        drawing.body.matches("{Pass \\%}").count(),
        1,
        "a % in a name"
    );
    assert_eq!(drawing.body.matches("{20\\%}").count(), 1, "a % in a count");
}

#[test]
fn the_packages_are_what_the_labels_maths_needs() {
    assert_eq!(code(&Values::default()).packages, ["tikz"]);
    assert_eq!(
        code(&values(&json!({ "text3": "$\\mathbb{N}$" }))).packages,
        ["tikz", "amssymb"],
        "amssymb for \\mathbb"
    );
    assert_eq!(
        code(&values(&json!({ "text1": "\\qty{3}{\\kilo\\gram}" }))).packages,
        ["tikz", "siunitx"],
        "siunitx typed in a label"
    );
}

/// Whether a label's box crosses a circle: near enough to be inside it, far enough to be outside.
fn crosses(text: LabelBox, circle: Circle) -> bool {
    let near = js_hypot(
        (text.x0 - circle.x).max(0.).max(circle.x - text.x1),
        (text.y0 - circle.y).max(0.).max(circle.y - text.y1),
    );
    let far = [
        (text.x0, text.y0),
        (text.x1, text.y0),
        (text.x0, text.y1),
        (text.x1, text.y1),
    ]
    .into_iter()
    .map(|(x, y)| js_hypot(x - circle.x, y - circle.y))
    .fold(f64::NEG_INFINITY, f64::max);
    near < circle.r && circle.r < far
}

#[test]
fn long_names_stay_clear_of_every_circle_and_of_each_other() {
    assert_eq!(code(&values(&long_names("2"))).body, LONG2);
    assert_eq!(code(&values(&long_names("3"))).body, LONG3);
    for (sets, body) in [(2_usize, LONG2), (3, LONG3)] {
        let frame = parse::test_readers::frame(body).expect("a frame");
        let boxes: Vec<(String, LabelBox)> = parse::test_readers::nodes(body)
            .into_iter()
            .map(|(anchor, at, tex)| {
                // the spacing's \\footnotesize boxes, 10 pt to 8
                let label = Label {
                    at: P::new(at.x / SIZE, at.y / SIZE),
                    tex,
                    anchor: anchor.unwrap_or(Anchor::Center),
                    around: None,
                    optional: false,
                };
                let b = text_box(&label);
                (
                    label.tex,
                    LabelBox {
                        x0: b.x0 * SIZE,
                        x1: b.x1 * SIZE,
                        y0: b.y0 * SIZE,
                        y1: b.y1 * SIZE,
                    },
                )
            })
            .collect();
        let named: Vec<&(String, LabelBox)> = boxes
            .iter()
            .filter(|(tex, _)| {
                tex.starts_with(char::is_uppercase)
                    && tex.chars().nth(1).is_some_and(char::is_lowercase)
            })
            .collect();
        assert_eq!(named.len(), sets, "{sets} sets: a name each");
        for (tex, text) in named {
            assert!(
                !circles_of(sets).iter().any(|c| crosses(*text, *c)),
                "{sets} sets: {tex} crosses no circle"
            );
            assert!(
                text.x0 > frame.x0
                    && text.y0 > frame.y0
                    && text.x1 < frame.x1
                    && text.y1 < frame.y1,
                "{sets} sets: {tex} inside the frame"
            );
        }
        for (i, (_, a)) in boxes.iter().enumerate() {
            for (_, b) in boxes.iter().skip(i + 1) {
                assert!(!overlap(*a, *b), "{sets} sets: no two texts overlap");
            }
        }
    }
}

#[test]
fn the_code_reads_back_as_the_values() {
    let cases = [
        Values::default(),
        values(&all_regions()),
        values(&json!({ "a": "Pass %", "text3": "20%" })),
        values(&long_names("3")),
        values(&json!({ "universe": false, "shade1": true, "shade3": false })),
        values(&json!({ "sets": "3", "b": "" })),
        // a gap in the shading, and nothing shaded inside the frame but the outside
        values(&json!({ "shade1": true, "shade2": true, "shade3": false })),
        values(&json!({ "shade0": true, "shade3": false })),
    ];
    for values in cases {
        let drawing = code(&values);
        let parsed = parse::parse(&drawing.body);
        assert_eq!(parsed.values, values, "{}", drawing.body);
        assert!(parsed.raw.is_empty(), "{}", drawing.body);
        assert_eq!(code(&parsed.values).body, drawing.body);
    }
}

#[test]
fn the_circles_say_how_many_sets_and_the_frame_whether_there_is_a_universe() {
    let two = parse::parse(&code(&Values::default()).body);
    assert_eq!(two.values.sets, "2");
    assert!(two.values.universe);
    let three = parse::parse(&code(&values(&json!({ "sets": "3" }))).body);
    assert_eq!(three.values.sets, "3");
    assert_eq!(three.values.c, "$C$");
    let plain = parse::parse(&code(&values(&json!({ "universe": false }))).body);
    assert!(!plain.values.universe);
    assert_eq!(
        plain.values.u, "$U$",
        "no frame: its name isn't in the picture"
    );
}

#[test]
fn lines_that_are_not_a_venns_come_back_verbatim() {
    let body = format!(
        "{}{}",
        code(&Values::default()).body,
        r"\draw[thick] (0,0) -- (1,1);
"
    );
    let parsed = parse::parse(&body);
    assert_eq!(parsed.raw, [r"\draw[thick] (0,0) -- (1,1);"]);
    assert_eq!(parsed.values, Values::default());
}
