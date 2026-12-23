//! The TikZ an annotation writes (2.8's `annotationCode`), byte for byte, and Text's look.

#![allow(
    clippy::many_single_char_names,
    reason = "points and ways named as 2.8's geometry names them: p, q, u, n"
)]

use super::geometry::{
    HATCH_CM, MARK_CROSS_CM, ROUNDED_CM, SURFACE_HALF_CM, SURFACE_HIGH_CM, SURFACE_LINES_CM,
    anchor_for, boxed, compass, dimension, first, hatch_segments, head_cm, leader_way, loop_line,
    mark_pt, maths_unless_words,
};
use super::{Annotation, material_tint};
use crate::draw::colour::tikz_colour;
use crate::draw::{GRID_CM, P, coordinate as at, num};
use crate::studios::kit::label_tex;
use std::fmt::Write as _;

/// arrows.meta's tip, by the model's name for it, with its length.
fn tip(a: &Annotation) -> String {
    let (name, open) = match a.head.as_deref() {
        Some("stealth") => ("Stealth", ""),
        Some("triangle") => ("Triangle", "open, "),
        Some("to") => ("To", ""),
        _ => ("Latex", ""),
    };
    let length = num(head_cm(a.head_size.as_deref()) * 10.);
    format!("{{{name}[{open}length={length}mm]}}")
}

fn some(value: Option<&String>) -> Option<&str> {
    value.map(String::as_str).filter(|v| !v.is_empty())
}

/// The keys every annotation shares, after its own: colour, dash (unless `dash` is false) and
/// width, in TikZ's words.
fn keys(a: &Annotation, extra: &[String], dash: bool) -> String {
    let all: Vec<String> = extra
        .iter()
        .filter(|key| !key.is_empty())
        .cloned()
        .chain(some(a.colour.as_ref()).map(|c| format!("draw={}", tikz_colour(c))))
        .chain(some(a.dash.as_ref()).filter(|_| dash).map(str::to_owned))
        .chain(some(a.width.as_ref()).map(str::to_owned))
        .collect();
    if all.is_empty() {
        String::new()
    } else {
        format!("[{}]", all.join(", "))
    }
}

/// A point given in cm.
fn cm(x: f64, y: f64) -> String {
    format!("({},{})", num(x), num(y))
}

/// An annotation as TikZ: a `\draw`, and for a loop current a second for its arrowhead, for a
/// boundary its hatching, for a dimension its extension lines first.
pub fn code(a: &Annotation) -> String {
    match a.shape.as_str() {
        "cross" => cross(a),
        "line" | "leader" => line(a),
        "boundary" => boundary(a),
        "surface" => surface(a),
        "mark" => mark(a),
        "dimension" => dimension_code(a),
        _ => closed(a),
    }
}

fn cross(a: &Annotation) -> String {
    let s = a.size.unwrap_or(0.5);
    let P { x, y } = first(a);
    format!(
        "\\draw{} {} -- {} {} -- {};",
        keys(a, &[], true),
        at(P::new(x - s, y - s)),
        at(P::new(x + s, y + s)),
        at(P::new(x - s, y + s)),
        at(P::new(x + s, y - s))
    )
}

fn line(a: &Annotation) -> String {
    let tip = tip(a);
    let arrows = some(a.arrows.as_ref())
        .map(|arrows| arrows.replacen('>', &tip, 1).replacen('<', &tip, 1))
        .unwrap_or_default();
    let join = match a.bend.filter(|b| *b != 0.) {
        Some(bend) => format!(
            "to[bend {}={}]",
            if bend > 0. { "left" } else { "right" },
            num(bend.abs())
        ),
        None => "--".to_owned(),
    };
    let mut coords: Vec<String> = a.points.iter().map(|p| at(*p)).collect();
    // a leader's words at its first point, on the side away from the line
    if a.shape == "leader"
        && let Some(start) = coords.first_mut()
    {
        let text = label_tex(a.text.as_deref().unwrap_or_default().trim());
        *start = format!(
            "{start} node[anchor={}] {{{text}}}",
            anchor_for(leader_way(a))
        );
    }
    format!(
        "\\draw{} {};",
        keys(a, &[arrows], true),
        coords.join(&format!(" {join} "))
    )
}

fn boundary(a: &Annotation) -> String {
    let thick = if some(a.width.as_ref()).is_none() {
        "line width=0.8pt".to_owned()
    } else {
        String::new()
    };
    let points: Vec<String> = a.points.iter().map(|p| at(*p)).collect();
    let mut out = format!("\\draw{} {};", keys(a, &[thick], true), points.join(" -- "));
    let ink = some(a.colour.as_ref())
        .map(|c| format!("[draw={}]", tikz_colour(c)))
        .unwrap_or_default();
    let rise = if a.hatch.as_deref() == Some("left") {
        HATCH_CM
    } else {
        -HATCH_CM
    };
    let lean = format!("++({},{})", num(-HATCH_CM), num(rise));
    for seg in hatch_segments(a)
        .iter()
        .filter(|seg| !seg.strokes.is_empty())
    {
        let rotate = if seg.angle == 0. {
            String::new()
        } else {
            format!(", rotate={}", num(seg.angle))
        };
        let _ = write!(
            out,
            "\n\\begin{{scope}}[shift={{{}}}{rotate}]\\foreach \\i in {{1,...,{}}} \\draw{ink} ({HATCH_CM}*\\i,0) -- {lean};\\end{{scope}}",
            at(seg.p),
            seg.strokes.len()
        );
    }
    out
}

fn surface(a: &Annotation) -> String {
    let p = first(a);
    let (x, y) = (p.x * GRID_CM, p.y * GRID_CM);
    let mut lines = String::new();
    for (down, w) in SURFACE_LINES_CM {
        let _ = write!(lines, " {} -- ++({},0)", cm(x - w, y - down), num(2. * w));
    }
    format!(
        "\\draw{} {} -- ++({},{}) -- ++({},0) -- cycle{lines};",
        keys(a, &[], false),
        cm(x, y),
        num(-SURFACE_HALF_CM),
        num(SURFACE_HIGH_CM),
        num(2. * SURFACE_HALF_CM)
    )
}

fn mark(a: &Annotation) -> String {
    let p = first(a);
    let label = match a.text.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(text) => format!(
            " node[{}] {{{}}}",
            some(a.place.as_ref()).unwrap_or("right"),
            maths_unless_words(text)
        ),
        None => String::new(),
    };
    if !a.cross {
        let fill = some(a.colour.as_ref())
            .map(|c| format!("[fill={}]", tikz_colour(c)))
            .unwrap_or_default();
        return format!(
            "\\fill{fill} {} circle ({}pt){label};",
            at(p),
            mark_pt(a.width.as_deref())
        );
    }
    let (x, y, s) = (p.x * GRID_CM, p.y * GRID_CM, MARK_CROSS_CM);
    let tail = if label.is_empty() {
        String::new()
    } else {
        format!(" {}{label}", at(p))
    };
    format!(
        "\\draw{} {} -- {} {} -- {}{tail};",
        keys(a, &[], false),
        cm(x - s, y - s),
        cm(x + s, y + s),
        cm(x - s, y + s),
        cm(x + s, y - s)
    )
}

fn dimension_code(a: &Annotation) -> String {
    let g = dimension(a);
    let ext = if g.extensions.is_empty() {
        String::new()
    } else {
        let pairs: Vec<String> = g
            .extensions
            .iter()
            .map(|(p, q)| format!("{} -- {}", at(*p), at(*q)))
            .collect();
        format!("\\draw{} {};\n", keys(a, &[], false), pairs.join(" "))
    };
    let label = match a.text.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(text) => {
            let place = if a.text_at.as_deref() == Some("gap") {
                "fill=white, inner sep=1pt".to_owned()
            } else {
                format!("anchor={}", anchor_for(compass(g.out)))
            };
            format!(" node[midway, {place}] {{{}}}", maths_unless_words(text))
        }
        None => String::new(),
    };
    let tip = tip(a);
    format!(
        "{ext}\\draw{} {} -- {}{label};",
        keys(a, &[format!("{tip}-{tip}")], false),
        at(g.ends[0]),
        at(g.ends[1])
    )
}

/// The keys a closed shape's inside takes: a material's tint or pattern (written behind the
/// circuit), or a light fill over it.
fn fill_keys(a: &Annotation) -> (Vec<String>, bool) {
    let material = some(a.material.as_ref()).and_then(|m| {
        if let Some(pattern) = some(a.pattern.as_ref()) {
            let colour = some(a.colour.as_ref())
                .map(|c| format!("pattern color={}", tikz_colour(c)))
                .unwrap_or_default();
            Some(vec![format!("pattern=spx {pattern}"), colour])
        } else {
            material_tint(m).map(|tint| vec![format!("fill={tint}")])
        }
    });
    match material {
        Some(keys) => (keys, true),
        None => (
            some(a.fill.as_ref())
                .map(|f| {
                    vec![
                        format!("fill={}", tikz_colour(f)),
                        "fill opacity=0.15".to_owned(),
                    ]
                })
                .unwrap_or_default(),
            false,
        ),
    }
}

fn closed(a: &Annotation) -> String {
    let (fill, material) = fill_keys(a);
    // a material with no outline is only its fill
    let bare = material && a.no_outline;
    let draw = |extra: &[String]| {
        if bare {
            let kept: Vec<&str> = extra
                .iter()
                .map(String::as_str)
                .filter(|k| !k.is_empty())
                .collect();
            format!("\\path[{}]", kept.join(", "))
        } else {
            format!("\\draw{}", keys(a, extra, true))
        }
    };
    let (c, rx, ry) = boxed(a);
    let shape = match a.shape.as_str() {
        "polygon" => {
            let points: Vec<String> = a.points.iter().map(|p| at(*p)).collect();
            format!("{} {} -- cycle;", draw(&fill), points.join(" -- "))
        }
        "rect" => {
            let mut extra = Vec::new();
            if a.rounded {
                extra.push(format!("rounded corners={}mm", num(ROUNDED_CM * 10.)));
            }
            extra.extend(fill);
            format!(
                "{} {} rectangle {};",
                draw(&extra),
                at(P::new(c.x - rx, c.y - ry)),
                at(P::new(c.x + rx, c.y + ry))
            )
        }
        _ => format!(
            "{} {} ellipse [x radius={}, y radius={}];",
            draw(&fill),
            at(c),
            num(rx * GRID_CM),
            num(ry * GRID_CM)
        ),
    };
    if some(a.loop_.as_ref()).is_none() {
        return shape;
    }
    let (from, to) = loop_line(a);
    // the arrowhead in the outline's colour and width, never its dash
    format!(
        "{shape}\n\\draw{} {} -- {};",
        keys(a, &[format!("-{}", tip(a))], false),
        at(from),
        at(to)
    )
}

/// Text's keys for its look, before its turns: nothing when it has none, so older drawings write
/// what they did.
pub fn text_keys(
    colour: Option<&str>,
    bold: bool,
    italic: bool,
    font: Option<&str>,
) -> Vec<String> {
    let mut look = String::new();
    if bold {
        look.push_str("\\bfseries");
    }
    if italic {
        look.push_str("\\itshape");
    }
    if let Some(font) = font.filter(|f| !f.is_empty()) {
        look.push('\\');
        look.push_str(font);
    }
    let mut keys = Vec::new();
    if let Some(colour) = colour.filter(|c| !c.is_empty()) {
        keys.push(format!("text={}", tikz_colour(colour)));
    }
    if !look.is_empty() {
        keys.push(format!("font={look}"));
    }
    keys
}
