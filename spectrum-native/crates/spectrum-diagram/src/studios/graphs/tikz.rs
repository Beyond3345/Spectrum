//! A flowchart written as plain TikZ, line for line as 2.8 writes it
//! (`backend/src/latex/flowchart.js`: `boxLines`, `linkLine`, `tikzCode`), for the shapes and
//! arrows this build draws.

use super::geometry::{
    BEND, MATHS_SHAPES, ROUND_SHAPES, SIGN_AT, band_of, dividers, drawing_order, holds, polygon_of,
    state_shape,
};
use super::model::{CM_PER_UNIT, FlowBox, FlowModel, Link, Side, along, path_points, plain};
use crate::format::{DiagramCode, js_number, js_round};
use crate::studio::{Anchor, RawBlock};
use crate::units::maths_packages;

/// A length or coordinate for TikZ: at most three decimals, no trailing zeros, never "-0".
pub(crate) fn num(value: f64) -> String {
    js_number(js_round(value * 1000.) / 1000.)
}

/// Text typed into a field, made safe to write into TeX (2.8's `escapeTex`): each of `chars` not
/// already escaped gets its backslash. A % is escaped everywhere, as TeX reads one as a comment
/// even in maths; the others only outside `$…$`, where maths uses them.
pub(crate) fn escape_tex(text: &str, chars: &str) -> String {
    let in_maths = if chars.contains('%') { "%" } else { "" };
    let mut out = String::with_capacity(text.len() + 4);
    let mut rest = text;
    let escape = |part: &str, set: &str, out: &mut String| {
        let mut slashes = 0usize;
        for c in part.chars() {
            if c == '\\' {
                slashes += 1;
            } else {
                if set.contains(c) && slashes.is_multiple_of(2) {
                    out.push('\\');
                }
                slashes = 0;
            }
            out.push(c);
        }
    };
    // the parts outside and inside $…$ in turn
    loop {
        let maths = rest.find('$').and_then(|open| {
            let close = rest[open + 1..].find('$')?;
            Some((open, open + 1 + close + 1))
        });
        let Some((open, end)) = maths else {
            escape(rest, chars, &mut out);
            return out;
        };
        escape(&rest[..open], chars, &mut out);
        escape(&rest[open..end], in_maths, &mut out);
        rest = &rest[end..];
    }
}

/// The reverse of [`escape_tex`], for reading a label back from code.
pub(super) fn unescape_tex(text: &str, chars: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut maths = false;
    let mut iter = text.chars().peekable();
    while let Some(c) = iter.next() {
        if c == '$' {
            maths = !maths;
        }
        let escaped = |n: char| if maths { n == '%' } else { chars.contains(n) };
        if c == '\\' && iter.peek().is_some_and(|n| escaped(*n)) {
            continue;
        }
        out.push(c);
        // a doubled backslash is a pair of its own
        if c == '\\' && iter.peek() == Some(&'\\') {
            out.push('\\');
            iter.next();
        }
    }
    out
}

/// Plain text as LaTeX prints it: % & # _ escaped outside its maths.
fn tex_text(text: &str) -> String {
    escape_tex(text, "%&#_")
}

/// `#rrggbb` as an xcolor colour written in place, so the picture needs no `\definecolor`.
fn latex_colour(hex: &str) -> String {
    let part = |at: usize| {
        hex.get(at..at + 2)
            .and_then(|h| u8::from_str_radix(h, 16).ok())
            .unwrap_or(0)
    };
    format!(
        "{{rgb,255:red,{};green,{};blue,{}}}",
        part(1),
        part(3),
        part(5)
    )
}

/// A colour written by [`latex_colour`] back as `#rrggbb`.
pub(super) fn hex_colour(written: &str) -> Option<String> {
    let inner = written.strip_prefix("{rgb,255:red,")?.strip_suffix('}')?;
    let (r, rest) = inner.split_once(";green,")?;
    let (g, b) = rest.split_once(";blue,")?;
    let part = |v: &str| v.parse::<u8>().ok();
    Some(format!("#{:02x}{:02x}{:02x}", part(r)?, part(g)?, part(b)?))
}

fn at(x: f64, y: f64) -> String {
    format!("({},{})", num(x * CM_PER_UNIT), num(-y * CM_PER_UNIT))
}

fn line_options(
    stroke: Option<&str>,
    dash: Option<&str>,
    width: Option<f64>,
    colour_key: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(stroke) = stroke.filter(|s| !s.is_empty()) {
        out.push(format!("{colour_key}={}", latex_colour(stroke)));
    }
    if let Some(dash) = dash.filter(|d| !d.is_empty() && *d != "solid") {
        out.push(dash.to_owned());
    }
    if let Some(width) = width.filter(|w| *w != 0.) {
        out.push(format!("line width={}pt", num(width)));
    }
    out
}

fn tikz_shape(b: &FlowBox) -> String {
    match b.shape.as_str() {
        "rectangle" | "stack" | "manualInput" | "offPage" | "gain" | "swimlane" => "rectangle".into(),
        "rounded" | "container" => "rectangle, rounded corners".into(),
        "state" => "state".into(),
        "accepting" => "state, accepting".into(),
        "operator" => "circle, inner sep=0pt".into(),
        "cylinder" => "cylinder, shape border rotate=90, aspect=0.25".into(),
        "document" => "tape, tape bend top=none".into(),
        "takeoff" => "circle, inner sep=0pt, minimum size=1.2mm".into(),
        "circle" => "circle".into(),
        "ellipse" => "ellipse".into(),
        "diamond" => "diamond".into(),
        "parallelogram" => "trapezium, trapezium left angle=70, trapezium right angle=110, trapezium stretches=true".into(),
        "trapezium" => "trapezium, trapezium left angle=70, trapezium right angle=70, trapezium stretches=true".into(),
        // a pill, its ends rounded by half its height
        "terminal" => format!(
            "rectangle, rounded corners={}cm",
            num(b.w.min(b.h) * CM_PER_UNIT / 2.)
        ),
        _ => String::new(),
    }
}

pub(super) const fn compass(side: Side) -> &'static str {
    match side {
        Side::Top => "above",
        Side::Right => "right",
        Side::Bottom => "below",
        Side::Left => "left",
    }
}

pub(super) const fn loop_angles(side: Side) -> (i32, i32) {
    match side {
        Side::Top => (105, 75),
        Side::Right => (15, -15),
        Side::Bottom => (285, 255),
        Side::Left => (195, 165),
    }
}

fn multiline(text: &str) -> String {
    text.split('\n')
        .map(|line| tex_text(line.trim()))
        .collect::<Vec<_>>()
        .join(" \\\\ ")
        .trim()
        .to_owned()
}

fn draw(options: &[String], path: &str) -> String {
    if options.is_empty() {
        format!("\\draw {path};")
    } else {
        format!("\\draw[{}] {path};", options.join(", "))
    }
}

/// A box's node and any drawing primitives belonging to it.
#[allow(
    clippy::too_many_lines,
    reason = "matches the reference node option and line order"
)]
pub(super) fn box_lines(b: &FlowBox) -> Vec<String> {
    let plain = plain(&b.shape);
    let polygon = polygon_of(b);
    let dot = b.shape == "takeoff";
    let colour_option = |key: &str, colour: Option<&str>| {
        colour
            .filter(|c| !c.is_empty())
            .map_or_else(|| key.to_owned(), |c| format!("{key}={}", latex_colour(c)))
    };
    let mut options = Vec::new();
    if !plain && polygon.is_none() {
        options.push(colour_option(
            if dot { "fill" } else { "draw" },
            b.stroke.as_deref(),
        ));
    }
    options.push(tikz_shape(b));
    if b.shape == "diamond" {
        options.push(format!("aspect={}", num(b.w / b.h)));
    }
    let fill = b.fill.as_deref().filter(|f| !f.is_empty());
    if polygon.is_none() && !dot && fill.is_some() {
        options.push(colour_option("fill", fill));
    }
    if plain {
        options.extend(line_options(b.stroke.as_deref(), None, None, "text"));
    } else if !dot {
        if polygon.is_none() {
            options.extend(line_options(None, b.dash.as_deref(), b.width, "draw"));
        }
        if ROUND_SHAPES.contains(&b.shape.as_str()) {
            options.push(format!(
                "minimum size={}cm",
                num(b.w.min(b.h) * CM_PER_UNIT)
            ));
        } else {
            options.push(format!("minimum width={}cm", num(b.w * CM_PER_UNIT)));
            options.push(format!("minimum height={}cm", num(b.h * CM_PER_UNIT)));
        }
    }
    if state_shape(&b.shape)
        && let Some(side) = b.initial
    {
        options.push(format!(
            "initial, initial where={}, initial text=",
            compass(side)
        ));
    }
    let title = b.text.trim();
    if b.shape == "container" {
        if !title.is_empty() {
            options.push(format!(
                "label={{[anchor=north west]north west:{{{}}}}}",
                tex_text(title)
            ));
        }
        if let Some(repeat) = b.repeat.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            options.push(format!("label={{east:{{$\\times {repeat}$}}}}"));
        }
    } else if b.shape == "stack" && !title.is_empty() {
        options.push(format!("label={{below:{{{}}}}}", tex_text(title)));
    }
    if b.wrap && !plain {
        options.push(format!(
            "text width={}cm",
            num((b.w * CM_PER_UNIT - 0.25).max(0.25))
        ));
    }
    options.push("align=center".into());
    options.retain(|o| !o.is_empty());
    let text = if holds(&b.shape) || b.shape == "stack" || dot {
        String::new()
    } else if MATHS_SHAPES.contains(&b.shape.as_str()) {
        if title.is_empty() {
            String::new()
        } else {
            format!("${title}$")
        }
    } else {
        multiline(&b.text)
    };
    let node = format!(
        "\\node[{}] ({}) at {} {{{text}}};",
        options.join(", "),
        b.id,
        at(b.x + b.w / 2., b.y + b.h / 2.)
    );
    let mut look = line_options(b.stroke.as_deref(), b.dash.as_deref(), b.width, "draw");
    if let Some(polygon) = polygon {
        if fill.is_some() {
            look.push(colour_option("fill", fill));
        }
        let corners = polygon
            .into_iter()
            .map(|(x, y)| at(x, y))
            .collect::<Vec<_>>();
        return vec![
            draw(&look, &format!("{} -- cycle", corners.join(" -- "))),
            node,
        ];
    }
    let mut lines = vec![node];
    if b.shape == "swimlane" {
        let band = band_of(b);
        let [(ax, ay), (bx, by)] = band.line;
        lines.push(draw(&look, &format!("{} -- {}", at(ax, ay), at(bx, by))));
        let name = multiline(&b.text);
        if !name.is_empty() {
            let rotate = if band.rotate == 0 {
                String::new()
            } else {
                format!("rotate={}, ", band.rotate)
            };
            lines.push(format!(
                "\\node[{rotate}align=center] at {} {{{name}}};",
                at(band.title.0, band.title.1)
            ));
        }
    } else if b.shape == "stack" {
        for y in dividers(b) {
            lines.push(draw(
                &look,
                &format!("{} -- {}", at(b.x, y), at(b.x + b.w, y)),
            ));
        }
    }
    lines
}

fn heads(link: &Link) -> &'static str {
    match link.heads.as_str() {
        "end" => "-{Stealth}",
        "start" => "{Stealth}-",
        "both" => "{Stealth}-{Stealth}",
        _ => "",
    }
}

#[allow(clippy::float_cmp, reason = "the middle exactly, as 2.8 tests it")]
fn tikz_pos(pos: f64) -> String {
    if pos == 0.5 {
        "midway".into()
    } else {
        format!("pos={}", num(pos))
    }
}

/// An arrow's `\draw` line; `None` when one of its boxes is gone.
pub(super) fn link_line(link: &Link, model: &FlowModel) -> Option<String> {
    let from = model.find(&link.from)?;
    let to = model.find(&link.to)?;
    let mut options = vec![heads(link).to_owned()];
    options.extend(line_options(
        link.stroke.as_deref(),
        link.dash.as_deref(),
        link.width,
        "draw",
    ));
    options.retain(|o| !o.is_empty());
    let start = format!("({}.{})", from.id, link.from_side.anchor());
    let end = format!("({}.{})", to.id, link.to_side.anchor());
    let text = link
        .label
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    // on the line, over a white fill; or beside it, on the left or right of the way it goes
    let label = |pos: String| match (text, link.label_side.as_deref()) {
        (None, _) => String::new(),
        (Some(text), Some(side @ ("left" | "right"))) => format!(
            " node[{pos}, auto{}] {{{}}}",
            if side == "right" { ", swap" } else { "" },
            tex_text(text)
        ),
        (Some(text), _) => format!(
            " node[{pos}, fill=white, inner sep=2pt] {{{}}}",
            tex_text(text)
        ),
    };
    let sign = |pos: String| {
        link.sign
            .as_deref()
            .filter(|s| !s.is_empty())
            .map_or_else(String::new, |sign| {
                format!(" node[{pos}, auto] {{${sign}$}}")
            })
    };
    let place = link.label_pos.unwrap_or(0.5);
    let marks = || label(tikz_pos(place)) + &sign(tikz_pos(SIGN_AT));
    let path = if from.id == to.id {
        let (out, back) = loop_angles(link.from_side);
        format!(
            "({0}) to[out={out}, in={back}, looseness=8, min distance=5mm]{1} ({0})",
            from.id,
            marks()
        )
    } else if link.route == "bend" {
        format!("({}) to[bend left={BEND}]{} ({})", from.id, marks(), to.id)
    } else if link.route == "curved" {
        format!(
            "{start} to[out={}, in={}]{} {end}",
            link.from_side.angle(),
            link.to_side.angle(),
            marks()
        )
    } else {
        // the label on the leg its place along the whole route falls on
        let points = path_points(link, from, to);
        let (leg, pos) = along(&points, place);
        let (sign_leg, sign_pos) = along(&points, SIGN_AT);
        let mut targets: Vec<String> = points[1..points.len() - 1]
            .iter()
            .map(|(x, y)| at(*x, *y))
            .collect();
        targets.push(end);
        let mut path = start;
        for (i, target) in targets.iter().enumerate() {
            path.push_str(" --");
            if i == leg {
                path.push_str(&label(tikz_pos(pos)));
            }
            if i == sign_leg {
                path.push_str(&sign(tikz_pos(sign_pos)));
            }
            path.push(' ');
            path.push_str(target);
        }
        path
    };
    Some(draw(&options, &path))
}

/// The raw blocks kept at one of the picture's places, as they were typed.
fn append_raw(out: &mut String, text: &str) {
    out.push_str(text);
    if !text.ends_with('\n') {
        out.push('\n');
    }
}

fn raw_at(raw: &[RawBlock], key: &str) -> String {
    let mut out = String::new();
    for block in raw
        .iter()
        .filter(|b| matches!(&b.anchor, Anchor::In(k) if k == key))
    {
        append_raw(&mut out, &block.text);
    }
    out
}

/// Raw code between lines of a compound shape is anchored after its nth generated line.
fn within_box(key: &str) -> Option<(&str, usize)> {
    let (id, line) = key.rsplit_once('@')?;
    Some((id, line.parse().ok()?))
}

pub(super) const OPEN: &str = "\\begin{tikzpicture}";
pub(super) const CLOSE: &str = "\\end{tikzpicture}";
/// Raw anchors of the picture's own: what replaces its opening line, and what follows its last.
pub(super) const BEFORE: &str = "<";
pub(super) const AFTER: &str = ">";

/// A flowchart as a tikzpicture, with the packages and TikZ libraries the document around it
/// loads. Lines kept from a hand edit go back after the element each followed.
pub(super) fn tikz_code(model: &FlowModel, raw: &[RawBlock]) -> DiagramCode {
    let mut body = String::new();
    let opening = raw_at(raw, BEFORE);
    if opening.is_empty() {
        body.push_str(OPEN);
        body.push('\n');
    } else {
        body.push_str(&opening);
    }
    body.push_str(&raw_at(raw, ""));
    for b in drawing_order(&model.boxes) {
        let lines = box_lines(b);
        for (i, line) in lines.iter().enumerate() {
            body.push_str(line);
            body.push('\n');
            for block in raw {
                if let Anchor::In(key) = &block.anchor
                    && let Some((id, after)) = within_box(key)
                    && id == b.id
                    && after.min(lines.len()) == i + 1
                {
                    append_raw(&mut body, &block.text);
                }
            }
        }
        body.push_str(&raw_at(raw, &b.id));
    }
    for link in &model.links {
        if let Some(line) = link_line(link, model) {
            body.push_str(&line);
            body.push('\n');
        }
        body.push_str(&raw_at(raw, &link.id));
    }
    // a kept line is never dropped: one whose element is gone (deleted, undone) ends the picture
    for block in raw {
        if let Anchor::In(key) = &block.anchor
            && !matches!(key.as_str(), "" | BEFORE | AFTER)
            && model
                .find(within_box(key).map_or(key, |(id, _)| id))
                .is_none()
            && !model.links.iter().any(|l| &l.id == key)
        {
            append_raw(&mut body, &block.text);
        }
    }
    body.push_str(CLOSE);
    body.push('\n');
    body.push_str(&raw_at(raw, AFTER));
    let texts: Vec<&str> = model
        .boxes
        .iter()
        .flat_map(|b| [b.text.as_str(), b.repeat.as_deref().unwrap_or_default()])
        .chain(model.links.iter().filter_map(|l| l.label.as_deref()))
        .collect();
    let mut packages = vec!["tikz".to_owned()];
    packages.extend(maths_packages(&texts));
    // positioning isn't used by the picture itself, but loaded for code added by hand in the TikZ
    // way (right=of n1)
    let mut libraries = vec![
        "shapes.geometric".into(),
        "arrows.meta".into(),
        "positioning".into(),
    ];
    if model.boxes.iter().any(|b| state_shape(&b.shape)) {
        libraries.push("automata".into());
    }
    if model.boxes.iter().any(|b| b.shape == "document") {
        libraries.push("shapes.symbols".into());
    }
    DiagramCode {
        body,
        packages,
        libraries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_tikz_takes_them() {
        assert_eq!(
            [
                num(1.0),
                num(-0.0004),
                num(2.75),
                num(1.0 / 3.0),
                num(-0.625)
            ],
            ["1", "0", "2.75", "0.333", "-0.625"]
        );
    }

    #[test]
    fn text_is_escaped_outside_its_maths_and_reads_back() {
        for (typed, written) in [
            ("50% of A & B", "50\\% of A \\& B"),
            ("a_b $x_1 & 5%$ #2", "a\\_b $x_1 & 5\\%$ \\#2"),
            ("already \\% done", "already \\% done"),
            ("line \\\\% break", "line \\\\\\% break"),
            ("$n > 0$?", "$n > 0$?"),
        ] {
            assert_eq!(escape_tex(typed, "%&#_"), written, "{typed}");
        }
        for typed in ["50% of A & B", "a_b $x_1 & 5%$ #2", "$n > 0$?", "plain"] {
            assert_eq!(unescape_tex(&escape_tex(typed, "%&#_"), "%&#_"), typed);
        }
        assert_eq!(escape_tex("5% & more", "%"), "5\\% & more");
    }

    #[test]
    fn colours_go_out_and_back() {
        assert_eq!(
            latex_colour("#ffcc00"),
            "{rgb,255:red,255;green,204;blue,0}"
        );
        assert_eq!(
            hex_colour("{rgb,255:red,255;green,204;blue,0}").as_deref(),
            Some("#ffcc00")
        );
        assert_eq!(hex_colour("red"), None);
    }
}
