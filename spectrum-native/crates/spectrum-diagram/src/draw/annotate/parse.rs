//! Reads back what [`code`] writes, so a picture's code edited by hand comes back as annotations.
//! Looks TikZ can't tell apart come back as the simpler one: a mark's cross without its letter is
//! a cross, a dimension with nothing on either side of its line is a double-headed arrow.

#![allow(
    clippy::many_single_char_names,
    reason = "points and ways named as 2.8's geometry names them: p, q, u, n"
)]

pub(crate) mod read;

use super::Annotation;
use super::code::code;
use super::geometry::{DIMENSION_GAP_CM, anchor_for, compass, leader_way, mark_pt, unit};
use crate::draw::colour::from_tikz;
use crate::draw::{GRID_CM, P};
use crate::studios::kit::label_text;
use read::{Body, Cursor, Keys, Node, body, grid, keys};

/// A dimension's or mark's text back as typed: `$h$` is `h`.
fn unmaths(text: &str) -> Option<String> {
    let inner = text
        .strip_prefix('$')
        .and_then(|t| t.strip_suffix('$'))
        .filter(|t| !t.is_empty() && !t.contains('$') && !t.contains(char::is_whitespace));
    let typed = inner.unwrap_or(text);
    (!typed.is_empty()).then(|| label_text(typed))
}

fn place(options: &str) -> Option<&str> {
    matches!(options, "right" | "left" | "above" | "below").then_some(options)
}

/// A mark's letter side as the model keeps it: right is left out.
fn side(options: &str) -> Option<String> {
    (options != "right").then(|| options.to_owned())
}

/// A dimension from its line's ends, its text and its extension lines: each point back along its
/// extension line, or on the line's end when it has none, the third point on the line.
/// `snap`: the grid the points read back from extension lines go onto, since the code's rounding
/// leaves them a little off where they were.
fn dimension(
    k: &Keys,
    ends: [P; 2],
    node: Option<&Node>,
    extensions: &[(P, P)],
    snap: Option<f64>,
) -> Option<Annotation> {
    if k.arrows.as_deref() != Some("<->") || k.dash.is_some() {
        return None;
    }
    let [e0, e1] = ends;
    let u = unit(e1.minus(e0));
    let n = P::new(-u.y, u.x);
    let gap = DIMENSION_GAP_CM / GRID_CM;
    let mut points = [e0, e1];
    for (s, t) in extensions {
        let i = usize::from(t.distance(e0) > t.distance(e1));
        let side = if (t.x - s.x) * n.x + (t.y - s.y) * n.y < 0. {
            -1.
        } else {
            1.
        };
        let p = P::new(s.x - n.x * side * gap, s.y - n.y * side * gap);
        points[i] = snap.map_or(p, |step| {
            P::new((p.x / step).round() * step, (p.y / step).round() * step)
        });
    }
    let mut a = k.annotation("dimension", vec![points[0], points[1], e0]);
    a.arrows = None;
    if let Some(node) = node {
        let options = node.options.strip_prefix("midway, ")?;
        if options == "fill=white, inner sep=1pt" {
            a.text_at = Some("gap".into());
        } else if extensions.is_empty()
            && options.strip_prefix("anchor=")? == anchor_for(compass(P::new(-n.x, -n.y)))
            && options != format!("anchor={}", anchor_for(compass(n)))
        {
            // its text on the other side, with no extension line to say so: its points just off
            // the line on this side
            for p in &mut a.points[..2] {
                *p = p.plus(P::new(n.x * 0.01, n.y * 0.01));
            }
        }
        a.text = unmaths(node.text);
    }
    // measured across or up when its line is and its points aren't
    let (p, q) = (a.points[0], a.points[1]);
    if u.y.abs() < 1e-9 && (q.y - p.y).abs() > 1e-6 {
        a.along = Some("x".into());
    } else if u.x.abs() < 1e-9 && (q.x - p.x).abs() > 1e-6 {
        a.along = Some("y".into());
    }
    Some(a)
}

/// A closed shape's inside from its keys: a material's tint or pattern, or a light fill.
fn inside(a: &mut Annotation, k: &Keys, bare: bool) -> Option<()> {
    if let Some(pattern) = &k.pattern {
        // the material a pattern draws can't be told: the one it suits
        let material = match pattern.as_str() {
            "stipple" => "concrete",
            "hatch" | "crosshatch" => "mercury",
            _ => "water",
        };
        a.material = Some(material.into());
        a.pattern = Some(pattern.clone());
        a.colour = k.colour.clone().or_else(|| k.pattern_colour.clone());
    } else if let Some(fill) = &k.fill {
        if k.opacity {
            a.fill = Some(from_tikz(fill)?);
        } else {
            let (name, ..) = super::materials()
                .into_iter()
                .find(|(.., tint)| tint == fill)?;
            a.material = Some(name.into());
        }
    }
    if bare {
        a.material.as_ref()?;
        a.no_outline = true;
    }
    Some(())
}

/// One line of the code, read as the annotation it starts.
fn single(line: &str) -> Option<Annotation> {
    let mut c = Cursor(line.strip_suffix(';')?);
    let command = ["\\draw", "\\path", "\\fill"]
        .into_iter()
        .find(|name| c.eat(name))?;
    let k = if c.0.starts_with('[') {
        keys(c.group('[', ']')?)?
    } else {
        Keys::default()
    };
    if !c.eat(" ") {
        return None;
    }
    let start = c.coord()?;
    if command == "\\fill" {
        return mark(&mut c, &k, start);
    }
    if c.eat(" rectangle ") {
        let end = c.coord()?;
        let mut a = k.annotation("rect", vec![start, end]);
        a.rounded = k.rounded;
        inside(&mut a, &k, command == "\\path")?;
        return c.0.is_empty().then_some(a);
    }
    if c.eat(" ellipse [x radius=") {
        let rx = grid(c.until(", y radius=")?.parse().ok()?);
        let ry = grid(c.until("]")?.parse().ok()?);
        let mut a = k.annotation(
            "ellipse",
            vec![start.minus(P::new(rx, ry)), start.plus(P::new(rx, ry))],
        );
        inside(&mut a, &k, command == "\\path")?;
        return c.0.is_empty().then_some(a);
    }
    if c.0.starts_with(" -- ++(-0.15,0.26)") {
        return Some(k.annotation("surface", vec![start]));
    }
    let b = body(&mut c, start)?;
    shaped(&k, b, command == "\\path")
}

/// A dot, with its letter.
fn mark(c: &mut Cursor, k: &Keys, at: P) -> Option<Annotation> {
    let radius = c.until("pt)")?.strip_prefix(" circle (")?;
    let width = ["semithick", "thick", "very thick"]
        .into_iter()
        .find(|w| mark_pt(Some(w)) == radius);
    if width.is_none() && radius != "1" {
        return None;
    }
    let mut a = Annotation {
        shape: "mark".into(),
        points: vec![at],
        width: width.map(str::to_owned),
        colour: k.fill.as_deref().and_then(from_tikz),
        ..Annotation::default()
    };
    if c.eat(" node[") {
        a.place = side(place(c.until("] ")?)?);
        a.text = unmaths(c.group('{', '}')?);
    }
    c.0.is_empty().then_some(a)
}

/// What a path of points is: a polygon, a leader, a dimension, a mark's cross, a cross, a
/// boundary or a line.
fn shaped(k: &Keys, b: Body, bare: bool) -> Option<Annotation> {
    let Body {
        mut runs,
        bend,
        cycle,
        node,
    } = b;
    if cycle || bare {
        if runs.len() != 1 || !cycle {
            return None;
        }
        let mut a = k.annotation("polygon", runs.remove(0));
        (a.arrows, a.head, a.head_size) = (None, None, None);
        inside(&mut a, k, bare)?;
        return Some(a);
    }
    if let Some(node) = &node {
        if node.options.starts_with("midway") && runs.len() == 1 && runs[0].len() == 2 {
            return dimension(k, [runs[0][0], runs[0][1]], Some(node), &[], None);
        }
        if let Some(anchor) = node.options.strip_prefix("anchor=") {
            let mut a = k.annotation("leader", runs.remove(0));
            a.bend = bend;
            a.text = Some(label_text(node.text.trim())).filter(|t| !t.is_empty());
            let fits = node.at == (0, 0) && runs.is_empty() && anchor == anchor_for(leader_way(&a));
            return fits.then_some(a);
        }
    }
    match runs.as_slice() {
        [one] if one.len() > 1 && node.is_none() => {
            let mut a = k.annotation(if k.boundary { "boundary" } else { "line" }, one.clone());
            a.bend = bend;
            Some(a)
        }
        [a, b, rest @ ..] if a.len() == 2 && b.len() == 2 && bend.is_none() => {
            match (rest, &node) {
                ([at], Some(node)) if at.len() == 1 && node.at == (2, 0) => {
                    let mut m = k.annotation("mark", vec![at[0]]);
                    m.cross = true;
                    (m.arrows, m.head, m.head_size) = (None, None, None);
                    m.place = side(place(node.options)?);
                    m.text = unmaths(node.text);
                    Some(m)
                }
                ([], None) => {
                    let centre =
                        P::new(f64::midpoint(a[0].x, a[1].x), f64::midpoint(a[0].y, a[1].y));
                    let mut x = k.annotation("cross", vec![centre]);
                    (x.arrows, x.head, x.head_size) = (None, None, None);
                    let size = (a[1].x - a[0].x) / 2.;
                    x.size = ((size - 0.5).abs() > 1e-9).then_some(size);
                    Some(x)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// The annotation the picture's lines start with (its `id` left empty), and how many lines it
/// takes: a loop's arrowhead, a boundary's hatching and a dimension's extension lines are lines of
/// the same annotation. `None` when the first line isn't something [`code`] writes.
pub fn parse(lines: &[&str]) -> Option<(Annotation, usize)> {
    let first = *lines.first()?;
    if let Some(found) = with_extensions(lines) {
        return Some((found, 2));
    }
    let a = single(first)?;
    // what the first line can't say: a loop's arrowhead, a boundary's hatching
    for candidate in follow_ons(&a, lines.get(1).copied()) {
        let written = code(&candidate);
        let count = written.lines().count();
        if lines.len() >= count && written.lines().zip(lines).all(|(w, l)| w == *l) {
            return Some((candidate, count));
        }
    }
    Some((a, 1))
}

/// A dimension's extension lines and its line.
fn with_extensions(lines: &[&str]) -> Option<Annotation> {
    let (ext, main) = (*lines.first()?, *lines.get(1)?);
    let mut c = Cursor(ext.strip_suffix(';')?.strip_prefix("\\draw")?);
    let k = if c.0.starts_with('[') {
        keys(c.group('[', ']')?)?
    } else {
        Keys::default()
    };
    if !c.eat(" ") {
        return None;
    }
    let start = c.coord()?;
    let b = body(&mut c, start)?;
    if b.cycle
        || b.bend.is_some()
        || b.node.is_some()
        || b.runs.len() > 2
        || b.runs.iter().any(|r| r.len() != 2)
    {
        return None;
    }
    let extensions: Vec<(P, P)> = b.runs.iter().map(|r| (r[0], r[1])).collect();
    let mut c = Cursor(main.strip_suffix(';')?.strip_prefix("\\draw")?);
    let mk = keys(c.group('[', ']')?)?;
    if !c.eat(" ") || k.colour != mk.colour || k.width != mk.width {
        return None;
    }
    let start = c.coord()?;
    let b = body(&mut c, start)?;
    let [run] = b.runs.as_slice() else {
        return None;
    };
    let [e0, e1] = run.as_slice() else {
        return None;
    };
    let written = format!("{ext}\n{main}");
    [None, Some(1.), Some(0.5), Some(0.25)]
        .into_iter()
        .find_map(|snap| {
            let a = dimension(&mk, [*e0, *e1], b.node.as_ref(), &extensions, snap)?;
            (code(&a) == written).then_some(a)
        })
}

/// The same annotation with what its next line may add: a loop's arrowhead on a box, hatching on
/// a line.
fn follow_ons(a: &Annotation, next: Option<&str>) -> Vec<Annotation> {
    let Some(next) = next else { return Vec::new() };
    if matches!(a.shape.as_str(), "rect" | "ellipse" | "polygon") {
        let Some(head) = single(next).filter(|h| h.shape == "line" && h.points.len() == 2) else {
            return Vec::new();
        };
        let down = head.points[1].y < head.points[0].y;
        let mut looped = a.clone();
        looped.loop_ = Some(if down { "cw" } else { "ccw" }.into());
        (looped.head, looped.head_size) = (head.head, head.head_size);
        return vec![looped];
    }
    let plain =
        a.shape == "boundary" || (a.shape == "line" && a.arrows.is_none() && a.bend.is_none());
    if !plain || !next.starts_with("\\begin{scope}[shift=") {
        return Vec::new();
    }
    [None, Some("left")]
        .into_iter()
        .map(|hatch| {
            let mut b = a.clone();
            b.shape = "boundary".into();
            b.hatch = hatch.map(str::to_owned);
            b
        })
        .collect()
}
