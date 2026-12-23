//! A line's own spacing and the order of its look set as this studio writes them, so a line that was
//! only indented, spaced another way or given `fill=yellow` at its end is still read as the drawing's.

use super::{DASHES, options};
use crate::studios::kit::with_signs;

/// Whether the writer has a space between `last` and `c` inside `within`'s brackets (`None`:
/// along the path itself); `typed`: the line has one.
fn gap(within: Option<char>, last: char, c: char, typed: bool) -> bool {
    match within {
        Some('(') => typed && !matches!(last, '(' | ',') && !matches!(c, ',' | ')'),
        Some(_) => {
            !matches!(c, ',' | ']')
                && (last == ',' || (typed && !matches!(last, '[' | '=') && c != '='))
        }
        None => match c {
            ';' | '[' => false,
            '(' | '{' => true,
            _ => typed || matches!(last, ')' | ']' | '}') || (c == '-') != (last == '-'),
        },
    }
}

/// `\node [draw,circle] (n1) at (1, -0.5) {A b} ;` as `\node[draw, circle] (n1) at (1,-0.5) {A b};`.
/// What is in braces stays as it is: TeX reads the spaces there.
pub(super) fn spaced(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 8);
    let mut open: Vec<char> = Vec::new();
    let (mut typed, mut escaped) = (false, false);
    for c in line.trim().chars() {
        let within = open.last().copied();
        if within != Some('{') {
            if c.is_whitespace() {
                typed = true;
                continue;
            }
            if out
                .chars()
                .next_back()
                .is_some_and(|last| gap(within, last, c, typed))
            {
                out.push(' ');
            }
            typed = false;
        }
        out.push(c);
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = within == Some('{'),
            '{' => open.push(c),
            '(' | '[' if within != Some('{') => open.push(c),
            '}' => {
                open.pop();
            }
            ')' | ']' if within != Some('{') => {
                open.pop();
            }
            _ => {}
        }
    }
    out
}

/// TikZ's own names for a line's thickness, as the writer has them.
const WIDTHS: [(&str, &str); 7] = [
    ("ultra thin", "line width=0.1pt"),
    ("very thin", "line width=0.2pt"),
    ("thin", "line width=0.4pt"),
    ("semithick", "line width=0.6pt"),
    ("thick", "line width=0.8pt"),
    ("very thick", "line width=1.2pt"),
    ("ultra thick", "line width=1.6pt"),
];

/// The line in the writer's spacing and with its commands for signs (`≤`), with its fill, dashes and thickness where the writer has them.
pub(in crate::studios::graphs) fn settled(line: &str) -> String {
    let line = with_signs(&spaced(line));
    ordered(&line).unwrap_or(line)
}

fn ordered(line: &str) -> Option<String> {
    let node = line.starts_with("\\node[");
    let head = if node { "\\node[" } else { "\\draw[" };
    let rest = line.strip_prefix(head)?;
    // a label's own options are inside braces
    let mut depth = 0i32;
    let close = rest.char_indices().find_map(|(i, c)| {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ']' if depth == 0 => return Some(i),
            _ => {}
        }
        None
    })?;
    let mut list = options(&rest[..close]);
    for option in &mut list {
        if let Some((_, width)) = WIDTHS.iter().find(|(name, _)| name == option) {
            *option = width;
        }
    }
    let look = |o: &str| match o {
        _ if o.starts_with("fill=") => Some(if node { 0 } else { 4 }),
        _ if DASHES.contains(&o) => Some(2),
        _ if o.starts_with("line width=") => Some(3),
        _ => None,
    };
    if node {
        // a takeoff's fill is its own colour, and a plain label has no line
        if !list.iter().any(|o| *o == "draw" || o.starts_with("draw=")) {
            return None;
        }
        let (mut looks, others): (Vec<&str>, Vec<&str>) =
            list.into_iter().partition(|o| look(o).is_some());
        looks.sort_by_key(|o| look(o));
        let at = others.iter().position(|o| o.starts_with("minimum "))?;
        list = others;
        list.splice(at..at, looks);
    } else {
        list.sort_by_key(|o| look(o).unwrap_or(1));
    }
    Some(format!("{head}{}{}", list.join(", "), &rest[close..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_typed_anywhere_is_where_the_studio_writes_it() {
        for (typed, written) in [
            (
                "\\node[draw] (n1) at (1,2) {R ≥ 5};",
                "\\node[draw] (n1) at (1,2) {R \\ensuremath{\\ge} 5};",
            ),
            (
                "\\node[draw, rectangle, minimum width=2cm, align=center, line width=0.8pt, dashed, fill=red!20] (n1) at (1,2) {[a, b]};",
                "\\node[draw, rectangle, fill=red!20, dashed, line width=0.8pt, minimum width=2cm, align=center] (n1) at (1,2) {[a, b]};",
            ),
            (
                "\\draw[thick, -{Stealth}] (n1) -- (n2);",
                "\\draw[-{Stealth}, line width=0.8pt] (n1) -- (n2);",
            ),
            (
                "\\draw[dotted, -{Stealth}, draw=red] (n1) -- (n2);",
                "\\draw[-{Stealth}, draw=red, dotted] (n1) -- (n2);",
            ),
        ] {
            assert_eq!(settled(typed), written);
            assert_eq!(settled(written), written);
        }
        for own in [
            "\\node[fill=red, circle, inner sep=0pt, minimum size=1.2mm, align=center] (n1) at (1,2) {};",
            "\\node[draw, rectangle, minimum width=2cm, label={[anchor=north west]north west:{A, fill=x}}, align=center] (n1) at (1,2) {};",
        ] {
            assert_eq!(settled(own), own);
        }
    }

    #[test]
    fn a_line_spaced_another_way_is_the_line_the_studio_writes() {
        for (typed, written) in [
            (
                "\t\\node [draw,circle ,inner sep = 0pt] (n1)at( 1, -0.5 ){A  (b, c) \\} d} ; ",
                "\\node[draw, circle, inner sep=0pt] (n1) at (1,-0.5) {A  (b, c) \\} d};",
            ),
            (
                "\\draw[-{Stealth},draw={rgb,255:red,0;green,0;blue,255}](n1.east)--node [midway,auto]{a -- b}(n2.west);",
                "\\draw[-{Stealth}, draw={rgb,255:red,0;green,0;blue,255}] (n1.east) -- node[midway, auto] {a -- b} (n2.west);",
            ),
            (
                "  \\draw  (0,0)--(1 ,0)  --  cycle;",
                "\\draw (0,0) -- (1,0) -- cycle;",
            ),
        ] {
            assert_eq!(spaced(typed), written);
            assert_eq!(spaced(written), written);
        }
    }
}
