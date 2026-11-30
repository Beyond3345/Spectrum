//! The picture's syntax: what doesn't pair up, a body without its TeX comments, and splitting it
//! into rows and options outside braces and quotes.

/// Braces, brackets and quotes that don't pair up, with the first line that goes wrong.
pub(super) fn unbalanced(text: &str) -> Option<(usize, &'static str)> {
    let (mut braces, mut brackets) = (0i32, 0i32);
    let mut last = 1usize;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        if !line.trim().is_empty() {
            last = number;
        }
        let mut quote = false;
        let mut escaped = false;
        for c in line.chars() {
            if escaped {
                escaped = false;
                continue;
            }
            match c {
                '\\' => escaped = true,
                '%' => break,
                '"' => quote = !quote,
                '{' if !quote => braces += 1,
                '}' if !quote => {
                    braces -= 1;
                    if braces < 0 {
                        return Some((number, "A brace isn’t closed."));
                    }
                }
                '[' if !quote => brackets += 1,
                ']' if !quote => {
                    brackets -= 1;
                    if brackets < 0 {
                        return Some((number, "An option isn’t closed."));
                    }
                }
                _ => {}
            }
        }
        if quote {
            return Some((number, "A quote isn’t closed."));
        }
    }
    if braces > 0 {
        return Some((last, "A brace isn’t closed."));
    }
    (brackets > 0).then_some((last, "An option isn’t closed."))
}

/// The text without its TeX comments, line breaks kept.
pub(super) fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let newline = if line.ends_with('\n') {
            line.len() - 1
        } else {
            line.len()
        };
        let mut cut = newline;
        let mut escaped = false;
        for (i, c) in line[..newline].char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            match c {
                '\\' => escaped = true,
                '%' => {
                    cut = i;
                    break;
                }
                _ => {}
            }
        }
        out.push_str(&line[..cut]);
        if newline < line.len() {
            out.push('\n');
        }
    }
    out
}

/// The rows of the grid: `\\` outside braces and quotes; a row's own options (`\\[2pt]`) aren't
/// part of the next row.
pub(super) fn split_rows(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let (mut braces, mut quote, mut escaped) = (0i32, false, false);
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        match c {
            b'\\' => {
                if !quote && braces == 0 && bytes.get(i + 1) == Some(&b'\\') {
                    out.push(text[start..i].to_owned());
                    i += 2;
                    if bytes.get(i) == Some(&b'[')
                        && let Some(close) = matching(&text[i..], '[', ']')
                    {
                        i += close + 1;
                    }
                    start = i;
                    continue;
                }
                escaped = true;
            }
            b'"' => quote = !quote,
            b'{' if !quote => braces += 1,
            b'}' if !quote => braces = braces.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    out.push(text[start..].to_owned());
    out
}

/// `text` split at `separator`, leaving out what's inside braces and quotes.
pub(super) fn split_top(text: &str, separator: u8) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let (mut braces, mut quote, mut escaped) = (0i32, false, false);
    for (i, b) in text.bytes().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        match b {
            b'\\' => escaped = true,
            b'"' => quote = !quote,
            b'{' if !quote => braces += 1,
            b'}' if !quote => braces = braces.saturating_sub(1),
            _ if b == separator && !quote && braces == 0 => {
                out.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&text[start..]);
    out
}

/// The end of the group or option that opens `text`, as an index into it.
pub(super) fn matching(text: &str, open: char, close: char) -> Option<usize> {
    let (mut depth, mut braces) = (0i32, 0i32);
    let (mut quote, mut escaped) = (false, false);
    // a brace group is what braces count; when the group itself is what's wanted, they are the
    // delimiters and the arm below counts them
    let groups = open != '{';
    for (i, c) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '"' => quote = !quote,
            '{' if !quote && groups => braces += 1,
            '}' if !quote && groups => braces = braces.saturating_sub(1),
            _ if !quote && braces == 0 => {
                if c == open {
                    depth += 1;
                } else if c == close {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
            }
            _ => {}
        }
    }
    None
}
