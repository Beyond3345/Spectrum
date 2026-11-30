//! Typst content: a text's markup escaped, its maths kept as maths, and the lines it breaks at,
//! as 2.8's `typstText` and `content` write them (~~apps/backend/src/latex/floats.js~~).

/// JavaScript's `\s`, which its maths pattern counts as space.
fn js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// A text on one line, as 2.8's `oneLine`: trimmed, each run of whitespace around a line break one
/// space.
fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.trim().chars().peekable();
    while let Some(c) = rest.next() {
        if c == '\n' {
            while out.ends_with(|c: char| js_space(c)) {
                out.pop();
            }
            out.push(' ');
            while rest.peek().is_some_and(|c| js_space(*c)) {
                rest.next();
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Each character that would start markup escaped: a backslash, `[` `]` `#` `$` `@` `<`, a
/// backtick and `/`, and `*` and `_` unless inside a word (2.8's `TYPST_MARKUP`).
fn escape_markup(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let word = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_some_and(char::is_ascii_alphanumeric)
    };
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let escape = match c {
            '\\' | '[' | ']' | '#' | '$' | '@' | '<' | '`' | '/' => true,
            '*' | '_' => !word(i.checked_sub(1)) || !word(Some(i + 1)),
            _ => false,
        };
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A list or heading marker at the start (- + = or 1.) escaped.
fn escape_marker(text: &str) -> String {
    let end = if text.starts_with(['-', '+', '=']) {
        Some(1)
    } else {
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        (digits > 0 && text[digits..].starts_with('.')).then_some(digits + 1)
    };
    match end {
        Some(end) if text[end..].chars().next().is_none_or(js_space) => {
            format!("{}\\{}", &text[..end - 1], &text[end - 1..])
        }
        _ => text.into(),
    }
}

/// Typst maths as written, its backslash escapes and linebreaks kept (`$a \/ b$` is a slash, not
/// a fraction), `[` and `]` escaped, and a backslash just before the closing `$` doubled, so it
/// can't escape that `$` and leave the maths open.
fn typst_maths(maths: &str) -> String {
    let mut out = String::with_capacity(maths.len() + 2);
    for c in maths.chars() {
        if c == '[' || c == ']' {
            out.push('\\');
        }
        out.push(c);
    }
    let body = out.trim_end_matches('$');
    if body.len() < out.len() && (body.len() - body.trim_end_matches('\\').len()) % 2 == 1 {
        out.insert(body.len(), '\\');
    }
    out
}

/// `$…$` or `$$…$$` maths in a line, by pandoc's rule as 2.8's `MATHS`: no space just inside
/// either `$` and no digit after (`$5` and `$6` are prices).
fn maths_ranges(line: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < line.len() {
        let Some(end) = maths_at(line, at) else {
            at += line[at..].chars().next().map_or(1, char::len_utf8);
            continue;
        };
        out.push((at, end));
        at = end;
    }
    out
}

/// The end of a maths span starting at `start`, if one does.
fn maths_at(line: &str, start: usize) -> Option<usize> {
    let rest = &line[start..];
    let double = rest.starts_with("$$");
    let open = if double { 2 } else { 1 };
    let first = rest[open..].chars().next()?;
    // $5 and $ $ aren't maths; a single $ never starts at a doubled one
    if js_space(first) || (!double && first == '$') {
        return None;
    }
    let from = open + first.len_utf8();
    // what is inside may not hold a $, so the first closing one decides
    let found = if double {
        rest[from..].find("$$")
    } else {
        rest[from..].find('$')
    }?;
    let close = from + found;
    let width = if double { 2 } else { 1 };
    let before = rest[..close].chars().next_back()?;
    if js_space(before) || rest[close + width..].starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    Some(start + close + width)
}

/// A text as fletcher content: its `$…$` maths kept as maths (2.8's `typstText`).
pub(super) fn typst_text(text: &str) -> String {
    let line = one_line(text);
    let mut out = String::with_capacity(line.len() + 4);
    let mut at = 0;
    for (start, end) in maths_ranges(&line) {
        out.push_str(&escape_markup(&line[at..start]));
        out.push_str(&typst_maths(&line[start..end]));
        at = end;
    }
    out.push_str(&escape_markup(&line[at..]));
    escape_marker(&out)
}

/// A text as content with its lines: a Typst linebreak (a space, a backslash and a space) between
/// them, as 2.8's `content`.
pub(super) fn content(text: &str) -> String {
    text.trim()
        .lines()
        .map(typst_text)
        .collect::<Vec<_>>()
        .join(" \\ ")
}

/// Whether a character is one the markup escaping puts a backslash before.
fn markup_char(c: char) -> bool {
    matches!(
        c,
        '\\' | '[' | ']' | '#' | '$' | '@' | '<' | '`' | '/' | '*' | '_' | '-' | '+' | '=' | '.'
    )
}

/// A text read back from fletcher content: the reverse of [`content`] as far as it can go. A
/// linebreak is a line break again; every other escape drops its backslash.
pub(super) fn unescape_content(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.peek().copied() {
            Some('\\') => {
                out.push('\\');
                chars.next();
            }
            Some(' ') => {
                chars.next();
                if out.ends_with(' ') {
                    out.pop();
                }
                out.push('\n');
            }
            Some(next) if markup_char(next) => {
                out.push(next);
                chars.next();
            }
            _ => out.push('\\'),
        }
    }
    out
}
