//! A line's own spacing set as this studio writes it, so a line that was only indented or spaced
//! another way is still read as the drawing's.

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

#[cfg(test)]
mod tests {
    use super::*;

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
