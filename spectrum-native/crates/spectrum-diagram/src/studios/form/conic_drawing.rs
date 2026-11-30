//! A conic section's picture and its form (2.8's `form/conics.ts`), drawn as the notes draw
//! theirs: the curve thick and teal on axes through the origin, the centre or vertex a dot, the
//! foci red crosses, the asymptotes and the directrix dashed grey, and the turned axes U and V
//! dashed through the centre. Every name is the user's to change.

use super::conic::{
    Central, Conic, ConicInput, ConicNames, Kind, StandardConic, add, asymptotes, conic,
    conic_working, equation_tex, kind_name, neg, perp, point, standard_conic,
};
use super::plane::{PlaneOptions, View, clip_line, plain, plane, view_of};
use super::presets::{Drawn, FormField, Preset, Values, own};
use super::writer::{Sc, fmt, js_trim, name_field, name_of, picture_of, results, results_field};
use crate::studios::kit::labels::ShapeItem;
use crate::studios::kit::{P, at, escape_tex, num};
use serde_json::{Map, Value, json};
use std::f64::consts::PI;

/// The equation the form's values give: typed as it is, or made from a conic's own numbers.
pub(crate) fn input_of(values: &Values) -> ConicInput {
    if values.is("input", "standard") {
        standard_conic(&StandardConic {
            kind: values.text("kind"),
            h: values.num("h"),
            k: values.num("k"),
            a: values.num("a"),
            b: values.num("b"),
            axis: values.text("axis"),
            opens: values.text("opens"),
            turn: values.num("turn"),
        })
    } else {
        ConicInput {
            a: values.num("A"),
            b: values.num("B"),
            c: values.num("C"),
            d: values.num("D"),
            e: values.num("E"),
            f: values.num("F"),
        }
    }
}

/// How far along a hyperbola's branches (the parameter of a cosh t, b sinh t) and a parabola's
/// arms (in a) the curve is drawn.
const BRANCH: f64 = 1.5;
const ARM: f64 = 4.;

/// The names the form gives. The turned axes are U and V, u and v, or typed; U and V become u and
/// v beside a turned parabola whose vertex or focus is U or V, so the figure and its working never
/// give two things one name.
pub(crate) fn conic_names(values: &Values, q: &Conic) -> ConicNames {
    let own = |key: &str| name_of(values, key);
    let (vertex, focus) = (own("vertex"), own("focus"));
    let clash = matches!(q.kind, Kind::Parabola { .. })
        && q.theta != 0.
        && [&vertex, &focus]
            .iter()
            .any(|name| *name == "U" || *name == "V");
    let axes = if values.is("axisNames", "own") {
        [own("axisU"), own("axisV")]
    } else if values.is("axisNames", "uv") || clash {
        ["u".to_owned(), "v".to_owned()]
    } else {
        ["U".to_owned(), "V".to_owned()]
    };
    ConicNames {
        axes,
        centre: own("centre"),
        vertices: [own("vertex1"), own("vertex2")],
        foci: [own("focus1"), own("focus2")],
        vertex,
        focus,
    }
}

fn degrees(d: P) -> f64 {
    d.y.atan2(d.x) * 180. / PI
}

/// The line through p along d, across the view (drawn in a little from its edges when `inset`).
fn line(
    sc: &mut Sc,
    to: &dyn Fn(P) -> P,
    v: View,
    p: P,
    d: P,
    style: &str,
    inset: f64,
) -> Option<(P, P)> {
    let m = inset * (v.x1 - v.x0).max(v.y1 - v.y0);
    let inner = View {
        x0: v.x0 + m,
        x1: v.x1 - m,
        y0: v.y0 + m,
        y1: v.y1 - m,
    };
    let (from, end) = clip_line(p, d, inner)?;
    let (from, end) = (to(from), to(end));
    sc.add(format!("\\draw[{style}] {} -- {};", at(from), at(end)));
    sc.seg(&[from, end], false);
    Some((from, end))
}

#[allow(
    clippy::too_many_lines,
    reason = "one picture, written top to bottom as 2.8 wrote it"
)]
pub(crate) fn conic_drawing(values: &Values, _style: &Map<String, Value>) -> Drawn {
    let input = input_of(values);
    let q = conic(&input);
    let names = conic_names(values, &q);
    let show = |key: &str| values.on(key);
    let mut sc = Sc::new("colour");

    // the curve as points, for the view and for the labels to keep clear of; and what else the
    // view takes in
    let mut curves: Vec<Vec<P>> = Vec::new();
    let mut seen: Vec<P> = Vec::new();
    match q.kind {
        Kind::Central {
            kind: Central::Hyperbola,
            centre,
            a,
            b,
            axis,
            ..
        } => {
            for side in [1., -1.] {
                curves.push(
                    (0..41)
                        .map(|i| {
                            let t = (f64::from(i) / 20. - 1.) * BRANCH;
                            add(
                                add(centre, axis, side * a * t.cosh()),
                                perp(axis),
                                b * t.sinh(),
                            )
                        })
                        .collect(),
                );
            }
        }
        Kind::Central {
            centre, a, b, axis, ..
        } => curves.push(
            (0..72)
                .map(|i| {
                    let t = f64::from(i) * PI / 36.;
                    add(add(centre, axis, a * t.cos()), perp(axis), b * t.sin())
                })
                .collect(),
        ),
        Kind::Parabola {
            vertex,
            a,
            axis,
            focus,
            foot,
        } => {
            curves.push(
                (0..41)
                    .map(|i| {
                        let t = (f64::from(i) / 20. - 1.) * ARM;
                        add(add(vertex, axis, t * t * a * 0.25), perp(axis), t * a)
                    })
                    .collect(),
            );
            seen.extend([focus, foot]);
        }
        Kind::Point { centre } | Kind::Lines { centre, .. } => seen.push(centre),
        Kind::Line { through, .. } => seen.push(through),
        Kind::Parallel { through, dir } => {
            let reach =
                ((through[1].x - through[0].x).hypot(through[1].y - through[0].y) / 2.).max(1.);
            for t in through {
                seen.extend([add(t, dir, reach), add(t, dir, -reach)]);
            }
        }
        Kind::None => seen.push(P::new(0., 0.)),
    }
    let all: Vec<P> = seen
        .iter()
        .chain(curves.iter().flatten())
        .copied()
        .collect();
    let v = view_of(&all, if curves.is_empty() { 4. } else { 1e-9 });
    // the turned axes go through the centre, or a parabola's vertex
    let middle = q.centre().or(match q.kind {
        Kind::Parabola { vertex, .. } => Some(vertex),
        _ => None,
    });
    let turned_axes = show("axes") && q.theta != 0. && middle.is_some();
    let pl = plane(
        &mut sc,
        v,
        &PlaneOptions {
            ticks: show("ticks"),
            colour: if turned_axes { "gray" } else { "black" },
            ..PlaneOptions::default()
        },
    );
    let (k, to) = (pl.k, |p: P| pl.to(p));
    let title = escape_tex(js_trim(&values.text("title")), "%");
    if !title.is_empty() {
        sc.add(format!(
            "\\node[anchor=south] at ({},{}) {{{title}}};",
            num((v.x1 - v.x0) * k / 2.),
            num((v.y1 - v.y0) * k + 0.45)
        ));
    }
    // a point's label: its name, with its coordinates when they're shown; an empty name, no label
    let named = |name: &str, p: P| {
        if name.is_empty() {
            String::new()
        } else if show("coordinates") {
            format!("${name}{}$", point(p))
        } else {
            format!("${name}$")
        }
    };
    let label = |sc: &mut Sc, p: P, tex: &str, d: P, colour: Option<&str>| {
        if !tex.is_empty() {
            sc.label(p, tex, d, false, colour);
        }
    };

    if let Kind::Central {
        kind: Central::Hyperbola,
        centre,
        a,
        b,
        axis,
        ..
    } = q.kind
        && show("asymptotes")
    {
        sc.add("% Asymptotes");
        for d in asymptotes(axis, a, b) {
            line(&mut sc, &to, v, centre, d, "dashed, gray", 0.);
        }
    }
    if let Some(middle) = middle.filter(|_| turned_axes) {
        sc.add(format!("% The axes turned by {} degrees", fmt(q.theta)));
        for (d, name) in [(q.u, &names.axes[0]), (q.v, &names.axes[1])] {
            let ends = line(&mut sc, &to, v, middle, d, "->, dashed", 0.03);
            if let Some((_, end)) = ends.filter(|_| !name.is_empty()) {
                sc.label(end, &format!("${name}$"), d, false, None);
            }
        }
    }
    if let Kind::Parabola { axis, foot, .. } = q.kind
        && show("directrix")
    {
        sc.add("% Directrix");
        if let Some((from, end)) = line(&mut sc, &to, v, foot, perp(axis), "dashed, gray", 0.) {
            sc.label(
                P::new(
                    from.x + (end.x - from.x) * 0.15,
                    from.y + (end.y - from.y) * 0.15,
                ),
                "directrix",
                neg(axis),
                false,
                None,
            );
        }
    }

    // the kind's name up to its comma or bracket
    let name = kind_name(&q);
    let cut = [name.find(','), name.find(" (")]
        .into_iter()
        .flatten()
        .min();
    sc.add(format!("% {}", &name[..cut.unwrap_or(name.len())]));
    let curve = "very thick, teal";
    match q.kind {
        Kind::Central { kind: Central::Circle, centre, a, .. } => sc.add(format!(
            "\\draw[{curve}] {} circle [radius={}];",
            at(to(centre)),
            num(a * k)
        )),
        Kind::Central { kind: Central::Ellipse, centre, a, b, axis, .. } => sc.add(format!(
            "\\draw[{curve}, rotate around={{{}:{}}}] {} ellipse [x radius={}, y radius={}];",
            num(degrees(axis)),
            at(to(centre)),
            at(to(centre)),
            num(a * k),
            num(b * k)
        )),
        Kind::Central { centre, a, b, axis, .. } => {
            let plot = format!(
                "shift={{{}}}, rotate={}, domain=-{BRANCH}:{BRANCH}, samples=61, smooth, variable=\\t",
                at(to(centre)),
                num(degrees(axis))
            );
            for side in ["", "-"] {
                sc.add(format!(
                    "\\draw[{curve}, {plot}] plot ({{{side}{}*cosh(\\t)}},{{{}*sinh(\\t)}});",
                    num(a * k),
                    num(b * k)
                ));
            }
        }
        Kind::Parabola { vertex, a, axis, .. } => sc.add(format!(
            "\\draw[{curve}, shift={{{}}}, rotate={}, domain=-{}:{}, samples=61, smooth, variable=\\t] plot ({{\\t*\\t/{}}},{{\\t}});",
            at(to(vertex)),
            num(degrees(axis)),
            num(ARM * a * k),
            num(ARM * a * k),
            num(4. * a * k)
        )),
        Kind::Lines { centre, dirs } => {
            for d in dirs {
                line(&mut sc, &to, v, centre, d, curve, 0.);
            }
        }
        Kind::Parallel { through, dir } => {
            for t in through {
                line(&mut sc, &to, v, t, dir, curve, 0.);
            }
        }
        Kind::Line { through, dir, .. } => {
            line(&mut sc, &to, v, through, dir, curve, 0.);
        }
        Kind::Point { centre } => {
            sc.add(format!("\\fill[teal] {} circle (0.07);", at(to(centre))));
        }
        // nothing to draw: the figure says so itself, with the working under it or without
        Kind::None => sc.add(format!(
            "\\node[fill=white] at ({},{}) {{{}}};",
            num((v.x1 - v.x0) * k / 2.),
            num((v.y1 - v.y0) * k * 0.78),
            if q.family == super::conic::Family::None { "Not a conic" } else { "No real points" }
        )),
    }
    let open = matches!(
        q.kind,
        Kind::Central {
            kind: Central::Hyperbola,
            ..
        } | Kind::Parabola { .. }
    );
    for pts in &curves {
        let pts: Vec<P> = pts.iter().map(|p| to(*p)).collect();
        sc.seg(&pts, !open);
    }

    // the centre or vertex a dot, the foci red crosses, each with its name
    let below = |d: P| {
        if d.y > 1e-9 || (d.y.abs() <= 1e-9 && d.x < 0.) {
            neg(d)
        } else {
            d
        }
    };
    let cross = |sc: &mut Sc, p: P| {
        sc.add(format!(
            "\\draw[red, line width=0.8pt] ({},{}) -- ({},{}) ({},{}) -- ({},{});",
            num(p.x - 0.08),
            num(p.y - 0.08),
            num(p.x + 0.08),
            num(p.y + 0.08),
            num(p.x - 0.08),
            num(p.y + 0.08),
            num(p.x + 0.08),
            num(p.y - 0.08)
        ));
        sc.items.push(ShapeItem::Dot { at: p, r: 0.08 });
    };
    sc.add("% Centre, vertices and foci");
    if let Some(centre) = q.centre() {
        if !matches!(q.kind, Kind::Point { .. }) {
            sc.dot(to(centre));
        }
        // below and to the right, as the notes have it; between the lines when lines cross at
        // the centre
        let crossed = turned_axes
            || matches!(q.kind, Kind::Lines { .. })
            || (matches!(
                q.kind,
                Kind::Central {
                    kind: Central::Hyperbola,
                    ..
                }
            ) && show("asymptotes"));
        let between = (q.theta - 22.5) * PI / 180.;
        let d = if crossed {
            P::new(between.cos(), between.sin())
        } else {
            P::new(1., -1.)
        };
        label(&mut sc, to(centre), &named(&names.centre, centre), d, None);
    }
    match q.kind {
        Kind::Central {
            kind,
            axis,
            foci,
            vertices,
            ..
        } if kind != Central::Circle => {
            let side = below(perp(axis));
            if show("foci") {
                for (i, f) in foci.iter().enumerate() {
                    cross(&mut sc, to(*f));
                    label(
                        &mut sc,
                        to(*f),
                        &named(&names.foci[i], *f),
                        side,
                        Some("red"),
                    );
                }
            }
            // an ellipse's vertices named outside it, a hyperbola's between its branches
            let ellipse = kind == Central::Ellipse;
            let out = if ellipse { 1. } else { -1. };
            if show("vertices") {
                for (i, p) in vertices.iter().enumerate() {
                    sc.dot(to(*p));
                    let way = if i == 0 { -out } else { out };
                    let d = add(
                        P::new(axis.x * way, axis.y * way),
                        side,
                        if ellipse { 0. } else { 1. },
                    );
                    label(&mut sc, to(*p), &named(&names.vertices[i], *p), d, None);
                }
            }
        }
        Kind::Parabola {
            vertex,
            axis,
            focus,
            ..
        } => {
            if show("vertices") {
                sc.dot(to(vertex));
                let d = add(neg(axis), below(perp(axis)), 1.);
                label(&mut sc, to(vertex), &named(&names.vertex, vertex), d, None);
            }
            if show("foci") {
                cross(&mut sc, to(focus));
                let d = add(axis, below(perp(axis)), 1.);
                label(
                    &mut sc,
                    to(focus),
                    &named(&names.focus, focus),
                    d,
                    Some("red"),
                );
            }
        }
        _ => {}
    }

    let working = conic_working(&q, values.is("input", "standard"), &names);
    if show("results") {
        results(&mut sc, (v.x1 - v.x0) * k / 2., &working);
    }
    let mut comments = vec![format!("Conic: {}", equation_tex(&input))];
    comments.extend(working.iter().map(|line| plain(line)));
    picture_of(&sc, &comments, false)
}

pub(crate) fn preset() -> Preset {
    let big = 1e6;
    let general = |v: &Values| !v.is("input", "standard");
    let standard = |v: &Values| v.is("input", "standard");
    let coefficient =
        |key: &str, label: &str| FormField::number(key, label, "", -big, big).shown(general);
    // the kind of conic the form's values draw, for the names it shows
    let kind_of = |v: &Values| conic(&input_of(v));
    let central = move |v: &Values| kind_of(v).centre().is_some();
    let two_ended = move |v: &Values| matches!(kind_of(v).name(), "ellipse" | "hyperbola");
    let parabola = move |v: &Values| kind_of(v).name() == "parabola";
    let turned = move |v: &Values| kind_of(v).theta != 0.;
    let fields = vec![
        FormField::choice(
            "input",
            "Given as",
            &[
                ("general", "The general equation"),
                ("standard", "An ellipse, hyperbola or parabola"),
            ],
        ),
        coefficient("A", "A, of x²"),
        coefficient("B", "B, of xy"),
        coefficient("C", "C, of y²"),
        coefficient("D", "D, of x"),
        coefficient("E", "E, of y"),
        coefficient("F", "F, the constant"),
        FormField::choice(
            "kind",
            "Conic",
            &[
                ("ellipse", "Ellipse"),
                ("hyperbola", "Hyperbola"),
                ("parabola", "Parabola"),
            ],
        )
        .shown(standard),
        FormField::number("h", "Centre or vertex, x", "", -big, big).shown(standard),
        FormField::number("k", "Centre or vertex, y", "", -big, big).shown(standard),
        FormField::number("a", "a", "", 1e-6, big).shown(standard),
        FormField::number("b", "b", "", 1e-6, big)
            .shown(move |v| standard(v) && !v.is("kind", "parabola")),
        FormField::choice(
            "axis",
            "Opens",
            &[("x", "Left and right"), ("y", "Up and down")],
        )
        .shown(move |v| standard(v) && v.is("kind", "hyperbola")),
        FormField::choice(
            "opens",
            "Opens",
            &[
                ("right", "To the right"),
                ("left", "To the left"),
                ("up", "Upwards"),
                ("down", "Downwards"),
            ],
        )
        .shown(move |v| standard(v) && v.is("kind", "parabola")),
        FormField::number("turn", "Turned by", "°", -360., 360.).shown(standard),
        FormField::text("title", "Title"),
        FormField::switch("foci", "Foci"),
        FormField::switch("vertices", "Vertices"),
        FormField::switch("directrix", "Directrix"),
        FormField::switch("asymptotes", "Asymptotes"),
        FormField::switch("axes", "Turned axes"),
        FormField::switch("coordinates", "Coordinates beside the names"),
        FormField::switch("ticks", "Numbers on the axes"),
        FormField {
            label: "Write the working under the figure".into(),
            ..results_field()
        },
        // what the figure and the working call things: maths without the dollar signs, an empty
        // one hiding its label
        FormField::choice(
            "axisNames",
            "Turned axes",
            &[("UV", "U and V"), ("uv", "u and v"), ("own", "Typed")],
        )
        .grouped("Names")
        .shown(turned),
        name_field("axisU", "First turned axis")
            .shown(move |v| v.is("axisNames", "own") && turned(v)),
        name_field("axisV", "Second turned axis")
            .shown(move |v| v.is("axisNames", "own") && turned(v)),
        name_field("centre", "Centre").shown(central),
        name_field("vertex1", "First vertex").shown(two_ended),
        name_field("vertex2", "Second vertex").shown(two_ended),
        name_field("focus1", "First focus").shown(two_ended),
        name_field("focus2", "Second focus").shown(two_ended),
        name_field("vertex", "Vertex").shown(parabola),
        name_field("focus", "Focus").shown(parabola),
    ];
    Preset {
        id: "conic",
        label: "Conic section",
        fields,
        // the notes' rotated ellipse (Section 5, "Ellipse with a cross term"):
        // 5x² + 4xy + 5y² + 20x + 8y − 1 = 0
        values: own(json!({
            "input": "general", "A": 5, "B": 4, "C": 5, "D": 20, "E": 8, "F": -1,
            "kind": "ellipse", "h": 0, "k": 0, "a": 3, "b": 2, "axis": "x", "opens": "right",
            "turn": 0, "title": "", "foci": true, "vertices": true, "directrix": true,
            "asymptotes": true, "axes": true, "coordinates": false, "ticks": true, "results": true,
            "axisNames": "UV", "axisU": "U", "axisV": "V", "centre": "C", "vertex1": "V_1",
            "vertex2": "V_2", "focus1": "F_1", "focus2": "F_2", "vertex": "V", "focus": "F"
        })),
        conventions: &[],
        version5: true,
        draw: conic_drawing,
    }
}
