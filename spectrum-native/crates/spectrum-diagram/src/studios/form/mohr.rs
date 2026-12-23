//! Mohr's circle (2.8's `form/mohr.ts`): σx, σy and τxy (tension positive), an optional rotation
//! θ and σz, drawn as plain TikZ with the centre, the principal stresses, the maximum shear points
//! and the 2θp arc, three circles for a 3D state, and stress elements on request. The shear axis
//! follows the drawing's convention: τ positive downward (Hibbeler and Gere), clockwise shear
//! plotted above (Beer and Johnston, drawn the same way with the axis pointing up), or τ positive
//! upward.

use super::presets::{Drawn, FormField, Preset, Values, own};
use super::writer::{
    Line, Pattern, Si, js_trim, max_of, min_of, name_field, name_of, or, replace_all, sign,
};
use crate::format::DiagramCode;
use crate::studios::kit::labels::{Label, ShapeItem, anchor_for, place_labels, shapes_of};
use crate::studios::kit::{P, at, format_value, label_tex, num};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::f64::consts::PI;
use std::sync::LazyLock;

/// The labels' text as the spacing measures it: a Greek letter or a degree sign one letter wide,
/// `\max` three.
fn measured(tex: &str) -> String {
    static MAX: Pattern = LazyLock::new(|| Regex::new(r"\\max(?-u:\b)").ok());
    static LETTERS: Pattern =
        LazyLock::new(|| Regex::new(r"\\(?:sigma|tau|theta|circ)(?-u:\b)").ok());
    let text = tex.replace("\\mathrm", "");
    let text = replace_all(&MAX, &text, "max");
    replace_all(&LETTERS, &text, "x")
}

/// A circle as the label spacing sees it: 72 sides.
fn circle_points(c: P, r: f64) -> Vec<P> {
    (0..72)
        .map(|i| {
            let a = f64::from(i) * PI / 36.;
            P::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stress {
    pub sigma_x: f64,
    pub sigma_y: f64,
    pub tau_xy: f64,
}

/// The circle's numbers, angles in degrees.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mohr {
    pub c: f64,
    pub r: f64,
    pub sigma1: f64,
    pub sigma2: f64,
    pub tau_max: f64,
    pub theta_p: f64,
    /// The plane of maximum in-plane shear (positive τ), 45° from the principal one.
    pub theta_s: f64,
    pub rotated: Stress,
    /// σ1 ≥ σ2 ≥ σ3 and the absolute maximum shear, for a 3D state.
    pub three_d: Option<([f64; 3], f64)>,
}

pub(crate) fn mohr(stress: Stress, theta: f64, sigma_z: Option<f64>) -> Mohr {
    let Stress {
        sigma_x: sx,
        sigma_y: sy,
        tau_xy: t,
    } = stress;
    let c = (sx + sy) / 2.;
    let a = (sx - sy) / 2.;
    let radius = a.hypot(t);
    let theta_p = (2. * t).atan2(sx - sy) * 90. / PI;
    let r = theta * PI / 90.;
    let rotated = Stress {
        sigma_x: c + a * r.cos() + t * r.sin(),
        sigma_y: c - a * r.cos() - t * r.sin(),
        tau_xy: -a * r.sin() + t * r.cos(),
    };
    let three_d = sigma_z.map(|z| {
        let mut principal = [c + radius, c - radius, z];
        principal.sort_by(|p, q| q.partial_cmp(p).unwrap_or(std::cmp::Ordering::Equal));
        (principal, (principal[0] - principal[2]) / 2.)
    });
    Mohr {
        c,
        r: radius,
        sigma1: c + radius,
        sigma2: c - radius,
        tau_max: radius,
        theta_p,
        theta_s: theta_p - 45.,
        rotated,
        three_d,
    }
}

fn shear_axis(convention: &str) -> &'static str {
    match convention {
        "clockwise-above" => "clockwise shear plotted above",
        "up" => "τ positive upward",
        _ => "τ positive downward",
    }
}

struct Element {
    title: String,
    angle: f64,
    sx: f64,
    sy: f64,
    txy: f64,
}

/// A square element turned by angle (degrees), its normal stresses out of tension faces and shear
/// along the faces.
fn stress_element(c: P, e: &Element, label: &dyn Fn(f64) -> String) -> Vec<String> {
    let t = e.angle * PI / 180.;
    let ex = P::new(t.cos(), t.sin());
    let ey = P::new(-ex.y, ex.x);
    let h = 0.55;
    let p = |u: f64, v: f64| P::new(c.x + ex.x * u + ey.x * v, c.y + ex.y * u + ey.y * v);
    let mut out = vec![format!(
        "\\draw[fill=black!5] {} -- {} -- {} -- {} -- cycle;",
        at(p(-h, -h)),
        at(p(h, -h)),
        at(p(h, h)),
        at(p(-h, h))
    )];
    let tiny = 1e-9 * 1f64.max(e.sx.abs()).max(e.sy.abs()).max(e.txy.abs());
    // normal stresses: on the x faces along ±ex, on the y faces along ±ey; labelled on the + faces
    for (n, s, labelled) in [
        ((1., 0.), e.sx, true),
        ((-1., 0.), e.sx, false),
        ((0., 1.), e.sy, true),
        ((0., -1.), e.sy, false),
    ] {
        if s.abs() < tiny {
            continue;
        }
        let face = |d: f64| p(n.0 * (h + d), n.1 * (h + d));
        let (from, to) = if s > 0. {
            (face(0.08), face(0.6))
        } else {
            (face(0.6), face(0.08))
        };
        out.push(format!(
            "\\draw[->, line width=0.6pt] {} -- {};",
            at(from),
            at(to)
        ));
        if labelled {
            let dir = P::new(ex.x * n.0 + ey.x * n.1, ex.y * n.0 + ey.y * n.1);
            out.push(format!(
                "\\node[anchor={}] at {} {{{}}};",
                anchor_for(dir).name(),
                at(face(0.65)),
                label(s.abs())
            ));
        }
    }
    // shear: on the +x face along +ey for positive τ, and the matching pairs on the others
    if e.txy.abs() >= tiny {
        let s = sign(e.txy);
        for (u, v, du, dv) in [
            (1., 0., 0., s),
            (-1., 0., 0., -s),
            (0., 1., s, 0.),
            (0., -1., -s, 0.),
        ] {
            let mid = p(u * (h + 0.12), v * (h + 0.12));
            let d = P::new(ex.x * du + ey.x * dv, ex.y * du + ey.y * dv);
            out.push(format!(
                "\\draw[->, line width=0.6pt] {} -- {};",
                at(P::new(mid.x - d.x * 0.4, mid.y - d.y * 0.4)),
                at(P::new(mid.x + d.x * 0.4, mid.y + d.y * 0.4))
            ));
        }
        let tip = p(h + 0.15, s * 0.5);
        out.push(format!(
            "\\node[anchor={}] at {} {{{}}};",
            anchor_for(P::new(ex.x + ey.x * s, ex.y + ey.y * s)).name(),
            at(tip),
            label(e.txy.abs())
        ));
    }
    out
}

/// The code, with the labels as placed (their text as measured) and the shapes they keep clear of.
#[allow(
    clippy::too_many_lines,
    reason = "one picture, written top to bottom as 2.8 wrote it"
)]
pub(crate) fn mohr_drawing(values: &Values, style: &Map<String, Value>) -> Drawn {
    static THIN_SPACE: Pattern = LazyLock::new(|| Regex::new(r"\\,").ok());
    static TITLE_MARKUP: Pattern = LazyLock::new(|| Regex::new(r"\$|\\[a-z]+|[{}^_]").ok());
    let (sx, sy, txy) = (
        values.num("sigmaX"),
        values.num("sigmaY"),
        values.num("tauXY"),
    );
    let (theta, sz) = (values.num("theta"), values.num("sigmaZ"));
    let three_d = values.on("threeD");
    let unit_tex = label_tex(js_trim(&values.text("unit")));
    let convention = style
        .get("mohrShear")
        .and_then(Value::as_str)
        .filter(|known| matches!(*known, "down" | "clockwise-above" | "up"))
        .unwrap_or("down");
    let stress = Stress {
        sigma_x: sx,
        sigma_y: sy,
        tau_xy: txy,
    };
    let m = mohr(stress, theta, three_d.then_some(sz));
    let fmt = |v: f64| format_value(v, 3);
    // a stress typed in is written as typed, one worked out to three figures
    let typed = |v: f64| format_value(v, 12);
    let si = Si::new(style);
    let with_unit = |v: f64| {
        if unit_tex.is_empty() {
            format!("${}$", fmt(v))
        } else {
            si.qty(&fmt(v), &unit_tex)
        }
    };

    // drawn τ: down for τ positive downward and for clockwise shear above (X, whose positive τxy
    // turns its element anticlockwise, plotted below), up for τ positive upward
    let way = if convention == "up" { 1. } else { -1. };
    let circles: Vec<(f64, f64)> = match &m.three_d {
        Some((s, _)) => vec![(s[0], s[2]), (s[0], s[1]), (s[1], s[2])],
        None => vec![(m.sigma1, m.sigma2)],
    };
    let flat = || circles.iter().flat_map(|(p, q)| [*p, *q]);
    let lo = min_of(flat()).min(0.);
    let hi = max_of(flat()).max(0.);
    let span = (hi - lo)
        .max(max_of(circles.iter().map(|(p, q)| p - q)))
        .max(1e-9);
    let k = 7. / span;
    let to = |sigma: f64, tau: f64| P::new(sigma * k, way * tau * k);
    // what the labels keep clear of, and the labels in the order they choose their places; each
    // written where its marker is
    let mut shapes: Vec<ShapeItem> = Vec::new();
    let mut labels: Vec<Label> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    // a label on the side of p that d points to, moved round p when that side is taken
    let node = |labels: &mut Vec<Label>, p: P, tex: String, d: P| {
        let n = or(d.x.hypot(d.y), 1.);
        // a hair from its point, so it knows which side it started on
        labels.push(Label {
            at: P::new(p.x + d.x / n * 1e-4, p.y + d.y / n * 1e-4),
            tex,
            anchor: anchor_for(d),
            around: Some(p),
            optional: false,
        });
        Line::Label(labels.len() - 1)
    };
    let dot = |shapes: &mut Vec<ShapeItem>, p: P| {
        shapes.push(ShapeItem::Dot { at: p, r: 0.05 });
        Line::Text(format!("\\fill {} circle (0.05);", at(p)))
    };
    let text = |line: String| Line::Text(line);
    // labels outside the circle; a point on the σ axis is labelled under it, the principal
    // stresses being over it
    let away = |p: P| {
        P::new(
            p.x - m.c * k,
            if p.y.abs() > 1e-9 {
                p.y
            } else {
                or(-(p.x - m.c * k).abs(), -1.)
            },
        )
    };

    let reach = max_of(circles.iter().map(|(p, q)| (p - q) / 2.)) * k + 0.6;
    let (x0, x1) = (lo * k - 0.6, hi * k + 0.6);
    let tau_label = if convention == "clockwise-above" {
        "$\\tau$ (clockwise)"
    } else {
        "$\\tau$"
    };
    // the axes, and their names, which stay at the arrows' tips
    shapes.push(ShapeItem::line(vec![P::new(x0, 0.), P::new(x1, 0.)], false));
    shapes.push(ShapeItem::line(
        vec![P::new(0., -reach), P::new(0., reach)],
        false,
    ));
    let fixed = |at: P, tex: &str, anchor| Label {
        at,
        tex: tex.to_owned(),
        anchor,
        around: None,
        optional: false,
    };
    labels.push(fixed(
        P::new(x1, 0.),
        "$\\sigma$",
        crate::studios::kit::labels::Anchor::West,
    ));
    labels.push(if convention == "down" {
        fixed(
            P::new(0., -reach),
            tau_label,
            crate::studios::kit::labels::Anchor::North,
        )
    } else {
        fixed(
            P::new(0., reach),
            tau_label,
            crate::studios::kit::labels::Anchor::South,
        )
    });
    for (p, q) in &circles {
        shapes.push(ShapeItem::line(
            circle_points(P::new((p + q) / 2. * k, 0.), (p - q) / 2. * k),
            true,
        ));
    }
    let unit_plain = if unit_tex.is_empty() {
        String::new()
    } else {
        format!(" {}", replace_all(&THIN_SPACE, &unit_tex, " "))
    };
    lines.push(text(format!(
        "% Mohr's circle: sigma x = {}, sigma y = {}, tau xy = {}{unit_plain} ({})",
        typed(sx),
        typed(sy),
        typed(txy),
        shear_axis(convention)
    )));
    lines.push(text(
        "\\begin{tikzpicture}[>={Stealth[length=1.8mm]}, font=\\footnotesize]".into(),
    ));
    lines.push(text("% Axes".into()));
    lines.push(text(format!(
        "\\draw[->] ({},0) -- ({},0) node[anchor=west] {{$\\sigma$}};",
        num(x0),
        num(x1)
    )));
    lines.push(text(if convention == "down" {
        format!(
            "\\draw[->] (0,{}) -- (0,{}) node[anchor=north] {{{tau_label}}};",
            num(reach),
            num(-reach)
        )
    } else {
        format!(
            "\\draw[->] (0,{}) -- (0,{}) node[anchor=south] {{{tau_label}}};",
            num(-reach),
            num(reach)
        )
    }));
    lines.push(text("% Circles".into()));
    for (i, (p, q)) in circles.iter().enumerate() {
        lines.push(text(format!(
            "\\draw[line width={}{}] ({},0) circle ({});",
            if i == 0 { "0.8pt" } else { "0.5pt" },
            if i == 0 { "" } else { ", black!60" },
            num((p + q) / 2. * k),
            num((p - q) / 2. * k)
        )));
    }

    // X, Y and the diameter between them
    let x = to(sx, txy);
    let y = to(sy, -txy);
    let c = to(m.c, 0.);
    shapes.push(ShapeItem::line(vec![x, y], false));
    lines.push(text("% X, Y and the centre".into()));
    lines.push(text(format!("\\draw {} -- {};", at(x), at(y))));
    for p in [x, y, c] {
        lines.push(dot(&mut shapes, p));
    }
    // X, Y and C as named (2.6): an empty name leaves the point unlabelled, its value then by itself
    let (x_name, y_name, c_name) = (
        name_of(values, "xName"),
        name_of(values, "yName"),
        name_of(values, "cName"),
    );
    if !x_name.is_empty() {
        let tex = format!("${x_name}({}, {})$", typed(sx), typed(txy));
        lines.push(node(&mut labels, x, tex, away(x)));
    }
    if !y_name.is_empty() {
        let tex = format!("${y_name}({}, {})$", typed(sy), typed(-txy));
        lines.push(node(&mut labels, y, tex, away(y)));
    }

    // principal stresses and the maximum shear points
    let s1 = to(m.sigma1, 0.);
    let s2 = to(m.sigma2, 0.);
    let top = to(m.c, m.r * way);
    let bottom = to(m.c, -m.r * way);
    lines.push(text("% Principal stresses and maximum shear".into()));
    for p in [s1, s2, top, bottom] {
        lines.push(dot(&mut shapes, p));
    }
    if m.three_d.is_none() {
        let tex = format!("$\\sigma_1 = {}$", fmt(m.sigma1));
        lines.push(node(&mut labels, s1, tex, P::new(1., 1.)));
        let tex = format!("$\\sigma_2 = {}$", fmt(m.sigma2));
        lines.push(node(&mut labels, s2, tex, P::new(-1., 1.)));
    }
    let centre = if c_name.is_empty() {
        String::new()
    } else {
        format!("{c_name} = ")
    };
    lines.push(node(
        &mut labels,
        c,
        format!("${centre}{}$", fmt(m.c)),
        P::new(0., if x.y < -1e-9 { 1. } else { -1. }),
    ));
    // σz between σ1 and σ2: the in-plane circle is the largest, its top the absolute maximum too
    let same = m
        .three_d
        .as_ref()
        .is_some_and(|(_, tau)| (tau - m.tau_max).abs() <= 1e-9 * m.tau_max.max(1.));
    // under its point when a larger circle runs just over it, so it isn't taken for that circle's
    lines.push(node(
        &mut labels,
        top,
        format!(
            "$\\tau_{{\\max}} = {}{}$",
            if same { "\\tau_{\\mathrm{abs}} = " } else { "" },
            fmt(m.tau_max)
        ),
        P::new(
            0.,
            if m.three_d.is_some() && !same {
                -1.
            } else {
                1.
            },
        ),
    ));
    // 2θp from CX to σ1, the way the circle turns for this convention
    if m.r > 0. && txy.abs() > 1e-12 * m.r {
        let from_angle = (x.y - c.y).atan2(x.x - c.x) * 180. / PI;
        let r = (m.r * k * 0.4).min(0.6);
        let start = P::new(
            c.x + r * (from_angle * PI / 180.).cos(),
            c.y + r * (from_angle * PI / 180.).sin(),
        );
        lines.push(text("% The angle to the principal plane".into()));
        lines.push(text(format!(
            "\\draw[->] {} arc[start angle={}, end angle=0, radius={}];",
            at(start),
            num(from_angle),
            num(r)
        )));
        shapes.push(ShapeItem::Arc {
            c,
            r,
            from: from_angle,
            to: 0.,
        });
        let mid = from_angle / 2. * PI / 180.;
        lines.push(node(
            &mut labels,
            P::new(c.x + r * mid.cos(), c.y + r * mid.sin()),
            format!("$2\\theta_p = {}^\\circ$", fmt(2. * m.theta_p)),
            P::new(mid.cos(), mid.sin()),
        ));
    }
    let turned = theta != 0. && !theta.is_nan();
    if turned {
        let xr = to(m.rotated.sigma_x, m.rotated.tau_xy);
        let yr = to(m.rotated.sigma_y, -m.rotated.tau_xy);
        shapes.push(ShapeItem::line(vec![xr, yr], false));
        lines.push(text(format!("% Rotated by {} degrees", fmt(theta))));
        lines.push(text(format!("\\draw[dashed] {} -- {};", at(xr), at(yr))));
        lines.push(dot(&mut shapes, xr));
        lines.push(dot(&mut shapes, yr));
        if !x_name.is_empty() {
            let tex = format!(
                "${x_name}'({}, {})$",
                fmt(m.rotated.sigma_x),
                fmt(m.rotated.tau_xy)
            );
            lines.push(node(&mut labels, xr, tex, away(xr)));
        }
        if !y_name.is_empty() {
            lines.push(node(&mut labels, yr, format!("${y_name}'$"), away(yr)));
        }
    }
    if let Some((sigma, tau_abs)) = &m.three_d {
        let (a, cc) = (sigma[0], sigma[2]);
        let peak = to((a + cc) / 2., (a - cc) / 2. * way);
        lines.push(text("% Three-dimensional state".into()));
        if !same {
            lines.push(dot(&mut shapes, peak));
            let tex = format!("$\\tau_{{\\mathrm{{abs}}}} = {}$", fmt(*tau_abs));
            lines.push(node(&mut labels, peak, tex, P::new(1., 1.)));
        }
        // the principal stresses named in order, σ1 ≥ σ2 ≥ σ3
        for (i, v) in sigma.iter().enumerate() {
            lines.push(dot(&mut shapes, to(*v, 0.)));
            let tex = format!("$\\sigma_{} = {}$", i + 1, fmt(*v));
            let side = if i == 2 { -1. } else { 1. };
            lines.push(node(&mut labels, to(*v, 0.), tex, P::new(side, 1.)));
        }
    }
    if !unit_tex.is_empty() {
        let tex = format!("({})", si.unit(&unit_tex));
        lines.push(node(&mut labels, P::new(x1, -0.3), tex, P::new(-1., -1.)));
    }
    // each label where it touches nothing drawn and no label before it
    let shapes_clear = shapes_of(shapes.iter().map(|item| (item, P::default())));
    let as_measured = |l: &Label| Label {
        tex: measured(&l.tex),
        ..l.clone()
    };
    let queue: Vec<(Label, P)> = labels
        .iter()
        .map(|l| (as_measured(l), P::default()))
        .collect();
    let placed = place_labels(&queue, &shapes_clear);
    let mut body: Vec<String> = lines
        .into_iter()
        .map(|line| match line {
            Line::Text(text) => text,
            Line::Label(i) => {
                let p = placed[i].as_ref().unwrap_or(&labels[i]);
                format!(
                    "\\node[anchor={}] at {} {{{}}};",
                    p.anchor.name(),
                    at(p.at),
                    labels[i].tex
                )
            }
        })
        .collect();

    // stress elements in a row under the circle
    let wanted = values.text("elements");
    let mut elements: Vec<Element> = Vec::new();
    if wanted != "none" {
        elements.push(Element {
            title: "Original".into(),
            angle: 0.,
            sx,
            sy,
            txy,
        });
    }
    if (wanted == "rotated" || wanted == "all") && turned {
        elements.push(Element {
            title: format!("Rotated by ${}^\\circ$", fmt(theta)),
            angle: theta,
            sx: m.rotated.sigma_x,
            sy: m.rotated.sigma_y,
            txy: m.rotated.tau_xy,
        });
    }
    if wanted == "all" {
        elements.push(Element {
            title: format!("Principal, $\\theta_p = {}^\\circ$", fmt(m.theta_p)),
            angle: m.theta_p,
            sx: m.sigma1,
            sy: m.sigma2,
            txy: 0.,
        });
        elements.push(Element {
            title: format!("Maximum shear, $\\theta_s = {}^\\circ$", fmt(m.theta_s)),
            angle: m.theta_s,
            sx: m.c,
            sy: m.c,
            txy: m.tau_max,
        });
    }
    let row_y = -reach - 2.4;
    for (i, e) in elements.iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "at most four elements")]
        let cx = lo * k + 1.4 + i as f64 * 4.2;
        body.push(format!(
            "% Stress element: {}",
            replace_all(&TITLE_MARKUP, &e.title, "")
        ));
        body.extend(stress_element(P::new(cx, row_y), e, &with_unit));
        body.push(format!(
            "\\node[anchor=north] at {} {{{}}};",
            at(P::new(cx, row_y - 1.45)),
            e.title
        ));
    }
    body.push("\\end{tikzpicture}".into());
    body.push(String::new());
    let mut packages = vec!["tikz".to_owned()];
    if si.used() {
        packages.push("siunitx".into());
    }
    Drawn {
        code: DiagramCode {
            body: body.join("\n"),
            packages,
            libraries: vec!["arrows.meta".into(), "babel".into()],
        },
        labels: placed
            .into_iter()
            .zip(&labels)
            .map(|(l, own)| l.unwrap_or_else(|| as_measured(own)))
            .collect(),
        shapes: shapes_clear,
    }
}

pub(crate) fn preset() -> Preset {
    let big = 1e9;
    Preset {
        id: "mohr",
        label: "Mohr’s circle",
        fields: vec![
            FormField::number("sigmaX", "σx", "", -big, big),
            FormField::number("sigmaY", "σy", "", -big, big),
            FormField::number("tauXY", "τxy", "", -big, big),
            FormField::text("unit", "Stress unit"),
            FormField::number("theta", "Rotation θ", "°", -180., 180.),
            FormField::switch("threeD", "Three-dimensional state"),
            FormField::number("sigmaZ", "σz", "", -big, big).shown(|v| v.on("threeD")),
            FormField::choice(
                "elements",
                "Stress elements",
                &[
                    ("none", "None"),
                    ("original", "Original"),
                    ("rotated", "Original and rotated by θ"),
                    ("all", "Original, rotated, principal and maximum shear"),
                ],
            ),
            // added in 2.6 to a preset 2.4 had: a name other than its own makes the drawing file
            // version 5
            name_field("xName", "The x face’s point").newer(),
            name_field("yName", "The y face’s point").newer(),
            name_field("cName", "The centre").newer(),
        ],
        values: own(json!({
            "sigmaX": 80, "sigmaY": -40, "tauXY": 25, "unit": "MPa", "theta": 0, "threeD": false,
            "sigmaZ": 0, "elements": "original", "xName": "X", "yName": "Y", "cName": "C"
        })),
        conventions: &["mohrShear", "siUnits"],
        version5: false,
        draw: mohr_drawing,
    }
}
