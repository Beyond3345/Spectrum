//! Reading a Venn diagram's TikZ back into its values, which 2.8's Form mode never needed: the
//! circles say how many sets, the frame whether the universal set is there, each `\\fill` which
//! regions are shaded, and each node its set's name or a region's count. Lines it can't read come
//! back verbatim for the frame to keep.

use super::geometry::{
    Circle, Frame, LABEL_AT, circles_of, frame_of, loop_path, mask_of, names_of, region_loops,
};
use super::model::{REGIONS, SHADES, Values};

/// How far from its circle's label point a name may sit and still be that set's.
const NAME_REACH: f64 = 1.2;
use crate::studios::kit::labels::{Anchor, LabelBox};
use crate::studios::kit::{P, escape_tex, num};

/// What the picture says.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Parsed {
    pub values: Values,
    /// The lines that weren't a Venn's, verbatim.
    pub raw: Vec<String>,
}

fn coord(text: &str) -> Option<(f64, f64, &str)> {
    let rest = text.strip_prefix('(')?;
    let (x, rest) = number(rest)?;
    let rest = rest.strip_prefix(',')?;
    let (y, rest) = number(rest)?;
    let rest = rest.strip_prefix(')')?;
    Some((x, y, rest))
}

fn number(text: &str) -> Option<(f64, &str)> {
    let end = text
        .char_indices()
        .find(|(_, c)| !matches!(c, '0'..='9' | '.' | '-' | '+'))
        .map_or(text.len(), |(i, _)| i);
    if end == 0 {
        return None;
    }
    Some((text[..end].parse().ok()?, &text[end..]))
}

/// `\\draw (x,y) circle[radius=r];` as its circle.
fn read_circle(line: &str) -> Option<Circle> {
    let rest = line.strip_prefix("\\draw ")?;
    let (x, y, rest) = coord(rest)?;
    let rest = rest.strip_prefix(" circle[radius=")?;
    let (r, rest) = number(rest)?;
    rest.strip_prefix("];")?;
    Some(Circle { x, y, r })
}

/// `\\draw (x0,y0) rectangle (x1,y1);` as the frame.
fn read_frame(line: &str) -> Option<Frame> {
    let rest = line.strip_prefix("\\draw ")?;
    let (x0, y0, rest) = coord(rest)?;
    let rest = rest.strip_prefix(" rectangle ")?;
    let (x1, y1, rest) = coord(rest)?;
    rest.strip_prefix(';')?;
    Some(Frame { x0, y0, x1, y1 })
}

/// `\\fill[options] path;` as its options and its path.
fn read_fill(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("\\fill[")?;
    let close = rest.find(']')?;
    let path = rest[close + 1..].trim().strip_suffix(';')?.trim();
    Some((rest[..close].to_owned(), path.to_owned()))
}

/// `\\node[anchor=…] at (x,y) {text};` (the anchor as TikZ names it) or `\\node at (x,y) {text};`.
fn read_node(line: &str) -> Option<(Option<Anchor>, P, String)> {
    let rest = line.strip_prefix("\\node")?;
    let (anchor, rest) = match rest.strip_prefix("[anchor=") {
        Some(rest) => {
            let (name, rest) = rest.split_once(']')?;
            (Some(Anchor::from_name(name)?), rest)
        }
        None => (None, rest),
    };
    let rest = rest.strip_prefix(" at ")?;
    let (x, y, rest) = coord(rest)?;
    let text = braces(rest)?;
    Some((anchor, P::new(x, y), text.to_owned()))
}

/// The inside of a `{…}` at the start of the text, its own braces and all.
fn braces(text: &str) -> Option<&str> {
    let rest = text.trim_start().strip_prefix('{')?;
    let mut depth = 1;
    for (i, c) in rest.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&rest[..i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// The text as 2.8's `escapeTex` left it, its own `%` back.
fn unescape_tex(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut slashes = 0usize;
    for c in text.chars() {
        if c == '\\' {
            slashes += 1;
            out.push(c);
            continue;
        }
        if c == '%' && slashes % 2 == 1 {
            out.pop();
        }
        out.push(c);
        slashes = 0;
    }
    out
}

/// A path's numbers, and its shape with each number replaced by `#`.
fn numbers_and_shape(path: &str) -> (Vec<f64>, String) {
    let mut numbers = Vec::new();
    let mut shape = String::with_capacity(path.len());
    let mut chars = path.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() || matches!(c, '-' | '+' | '.') {
            let mut text = String::from(c);
            while let Some(&next) = chars.peek() {
                if next.is_ascii_digit() || matches!(next, '.' | 'e' | 'E' | '-' | '+') {
                    text.push(next);
                    chars.next();
                } else {
                    break;
                }
            }
            match text.parse::<f64>() {
                Ok(n) => {
                    numbers.push(n);
                    shape.push('#');
                }
                Err(_) => shape.push_str(&text),
            }
        } else {
            shape.push(c);
        }
    }
    (numbers, shape)
}

/// Whether two paths are the same, their numbers within a 3-decimal rounding's drift of each
/// other (the circles are read back rounded, so a point worked out from them may round differently).
fn same_path(path: &str, expected: &str) -> bool {
    let (numbers, shape) = numbers_and_shape(path);
    let (wanted, wanted_shape) = numbers_and_shape(expected);
    shape == wanted_shape
        && numbers.len() == wanted.len()
        && numbers
            .iter()
            .zip(&wanted)
            .all(|(a, b)| (a - b).abs() <= 1.1e-3)
}

/// The path each region's `\fill` writes, as the values draw them.
fn expected_paths(values: &Values) -> Vec<(u32, String)> {
    let circles = circles_of(values.sets());
    let names: Vec<String> = [values.a.as_str(), values.b.as_str(), values.c.as_str()]
        .into_iter()
        .take(circles.len())
        .map(|text| escape_tex(text.trim(), "%"))
        .collect();
    let placed = names_of(&circles, &names);
    let boxes: Vec<LabelBox> = placed.iter().map(|name| name.bounds).collect();
    let frame = frame_of(&circles, &boxes);
    let frame = format!(
        "({},{}) rectangle ({},{})",
        num(frame.x0),
        num(frame.y0),
        num(frame.x1),
        num(frame.y1)
    );
    REGIONS
        .iter()
        .filter(|(mask, _)| values.has_region(*mask))
        .map(|(mask, _)| {
            let paths: Vec<String> = region_loops(&circles, *mask)
                .iter()
                .map(|loops| loop_path(&circles, loops))
                .collect();
            let joined = paths.join(" ");
            let path = if *mask == 0 {
                format!("{frame} {joined}")
            } else {
                joined
            };
            (*mask, path)
        })
        .collect()
}

/// A Venn diagram's values and the lines that weren't part of one.
pub(crate) fn parse(picture: &str) -> Parsed {
    let mut circles: Vec<Circle> = Vec::new();
    let mut frame: Option<Frame> = None;
    let mut fills: Vec<(String, String)> = Vec::new();
    let mut anchored: Vec<(Anchor, P, String)> = Vec::new();
    let mut texts: Vec<(P, String)> = Vec::new();
    let mut raw = Vec::new();
    for line in picture.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with("\\begin{tikzpicture}")
            || line == "\\end{tikzpicture}"
        {
            continue;
        }
        if let Some(circle) = read_circle(line) {
            circles.push(circle);
        } else if let Some(read) = read_frame(line) {
            frame = Some(read);
        } else if let Some(fill) = read_fill(line) {
            fills.push(fill);
        } else if let Some((Some(anchor), p, text)) = read_node(line) {
            anchored.push((anchor, p, text));
        } else if let Some((None, p, text)) = read_node(line) {
            texts.push((p, text));
        } else {
            raw.push(line.to_owned());
        }
    }

    let mut values = Values {
        sets: if circles.len() == 3 { "3" } else { "2" }.to_owned(),
        universe: frame.is_some(),
        ..Values::default()
    };
    if let Some((options, _)) = fills.first() {
        let colour = options.strip_suffix(", even odd rule").unwrap_or(options);
        if SHADES.iter().any(|(shade, _)| *shade == colour) {
            colour.clone_into(&mut values.shade);
        }
    }
    // the universal set's name in the frame's corner; the other anchored nodes are the sets'
    let corner = frame.and_then(|frame| {
        anchored.iter().position(|(anchor, p, _)| {
            *anchor == Anchor::NorthWest
                && (p.x - frame.x0).abs() < 1e-6
                && (p.y - frame.y1).abs() < 1e-6
        })
    });
    if let Some(ix) = corner {
        let (_, _, tex) = anchored.remove(ix);
        values.u = unescape_tex(&tex);
    } else if frame.is_some() {
        values.u = String::new();
    }
    // each set's name sits outside its own circle, so the nearest label point says which is which
    let mut used = vec![false; anchored.len()];
    let mut names: Vec<Option<String>> = vec![None; circles.len()];
    for (i, circle) in circles.iter().enumerate() {
        let Some(deg) = LABEL_AT.get(i).copied() else {
            continue;
        };
        let target = circle.at(deg);
        let best = anchored
            .iter()
            .enumerate()
            .filter(|(n, _)| !used.get(*n).copied().unwrap_or(true))
            .map(|(n, (_, p, _))| (n, p.dist(target)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((n, d)) = best
            && d < NAME_REACH
        {
            used[n] = true;
            names[i] = Some(unescape_tex(&anchored[n].2));
        }
    }
    // a name put somewhere else by hand goes to the first set that hasn't one
    let mut spare = anchored
        .iter()
        .enumerate()
        .filter(|(n, _)| !used.get(*n).copied().unwrap_or(true))
        .map(|(_, (_, _, tex))| unescape_tex(tex));
    for slot in &mut names {
        if slot.is_none() {
            *slot = spare.next();
        }
    }
    if let Some(name) = names.first() {
        values.a = name.clone().unwrap_or_default();
    }
    if let Some(name) = names.get(1) {
        values.b = name.clone().unwrap_or_default();
    }
    if let Some(name) = names.get(2) {
        values.c = name.clone().unwrap_or_default();
    }

    // only the fills say what's shaded: the preset's own lens shading isn't in this picture
    for (mask, _) in REGIONS {
        values.set_shaded(mask, false);
    }
    let mut next = 0;
    for (mask, expected) in expected_paths(&values) {
        let found = fills[next..]
            .iter()
            .position(|(_, path)| same_path(path, &expected));
        if let Some(ix) = found {
            values.set_shaded(mask, true);
            next += ix + 1;
        }
    }

    for (p, tex) in texts {
        let mask = mask_of(&circles, p);
        if values.has_region(mask) {
            values.set_text(mask, &unescape_tex(&tex));
        }
    }
    Parsed { values, raw }
}

#[cfg(test)]
pub(crate) mod test_readers {
    use super::*;

    /// Every node the picture writes, for a check of where the labels went.
    pub(crate) fn nodes(picture: &str) -> Vec<(Option<Anchor>, P, String)> {
        picture
            .lines()
            .filter_map(|line| read_node(line.trim()))
            .collect()
    }

    /// The picture's frame, when it has one.
    pub(crate) fn frame(picture: &str) -> Option<Frame> {
        picture.lines().find_map(|line| read_frame(line.trim()))
    }
}
