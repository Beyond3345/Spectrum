//! 2.8's regular expressions with JavaScript's meaning, on fancy-regex: `\d`, `\w`, `\s`, `\b` and
//! `.` as JavaScript reads them, `matchAll`, `replace` with a function, and `rewrite` (2.8's
//! `latexRead.js`) for a pattern with look-around.

use fancy_regex::{Regex, RegexBuilder};

use crate::js::WS;

/// A match with its groups.
pub(crate) type Caps<'t> = fancy_regex::Captures<'t, str>;

const WORD: &str = "A-Za-z0-9_";
const BOUNDARY: &str = "(?:(?<=[A-Za-z0-9_])(?![A-Za-z0-9_])|(?<![A-Za-z0-9_])(?=[A-Za-z0-9_]))";

/// A pattern written as 2.8 wrote it, compiled to match what JavaScript matched: `\d` is 0-9, `\w`
/// ASCII, `\s` JavaScript's whitespace, `\b` an ASCII word's edge, `.` any character but a line
/// end, and a `[` inside a class itself. Flags go in the pattern: `(?m)`, `(?i)`.
#[allow(
    clippy::expect_used,
    reason = "constant patterns, each compiled by the tests"
)]
pub(crate) fn js(pattern: &str) -> Regex {
    // any character at all: a mark the loop below writes out, so its dot stays one
    const ANY: char = '\u{1}';
    let pattern = pattern.replace(r"[\s\S]", &ANY.to_string());
    let mut out = String::with_capacity(pattern.len() + 32);
    let mut class = false;
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        match (c, class) {
            (ANY, _) => out.push_str("(?s:.)"),
            ('\\', _) => match (chars.next(), class) {
                (Some('d'), false) => out.push_str("[0-9]"),
                (Some('d'), true) => out.push_str("0-9"),
                (Some('w'), false) => out.extend(["[", WORD, "]"]),
                (Some('w'), true) => out.push_str(WORD),
                (Some('s'), false) => out.extend(["[", WS, "]"]),
                (Some('s'), true) => out.push_str(WS),
                (Some('S'), false) => out.extend(["[^", WS, "]"]),
                (Some('b'), false) => out.push_str(BOUNDARY),
                (Some(e), _) => {
                    out.push('\\');
                    out.push(e);
                }
                (None, _) => out.push('\\'),
            },
            ('[', false) => {
                class = true;
                out.push('[');
            }
            ('[', true) => out.push_str("\\["),
            (']', true) => {
                class = false;
                out.push(']');
            }
            ('.', false) => out.push_str(r"[^\n\r\x{2028}\x{2029}]"),
            _ => out.push(c),
        }
    }
    RegexBuilder::new(&out)
        .backtrack_limit(usize::MAX)
        .build()
        .expect("a constant pattern in spectrum-convert")
}

/// A pattern compiled once, where it is used: `re!(r"\\today(?![A-Za-z])")`.
macro_rules! re {
    ($pattern:expr) => {{
        static RE: std::sync::LazyLock<fancy_regex::Regex> =
            std::sync::LazyLock::new(|| $crate::to_typst::re::js($pattern));
        &*RE
    }};
}
pub(crate) use re;

/// A group's text, "" when it took no part.
pub(crate) fn g<'t>(caps: &Caps<'t>, i: usize) -> &'t str {
    caps.get(i).map_or("", |m| m.as_str())
}

/// A group's text, None when it took no part.
pub(crate) fn opt<'t>(caps: &Caps<'t>, i: usize) -> Option<&'t str> {
    caps.get(i).map(|m| m.as_str())
}

/// Where the whole match starts and ends.
pub(crate) fn span(caps: &Caps<'_>) -> (usize, usize) {
    caps.get(0).map_or((0, 0), |m| (m.start(), m.end()))
}

/// `re.test(text)`
pub(crate) fn test(re: &Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

/// `re.exec(text)`, the first match.
pub(crate) fn exec<'t>(re: &Regex, text: &'t str) -> Option<Caps<'t>> {
    re.captures(text).ok().flatten()
}

/// `[...text.matchAll(re)]`
pub(crate) fn all<'t>(re: &Regex, text: &'t str) -> Vec<Caps<'t>> {
    re.captures_iter(text).map_while(Result::ok).collect()
}

/// `text.replace(re, fn)` with a global pattern.
pub(crate) fn replace(re: &Regex, text: &str, with: impl FnMut(&Caps<'_>) -> String) -> String {
    crate::js::replace_all(re, text, with)
}

/// `text.replace(re, fn)` with a pattern that isn't global: the first match only.
pub(crate) fn replace_first(
    re: &Regex,
    text: &str,
    with: impl FnOnce(&Caps<'_>) -> String,
) -> String {
    let Some(caps) = exec(re, text) else {
        return text.to_owned();
    };
    let (start, end) = span(&caps);
    format!("{}{}{}", &text[..start], with(&caps), &text[end..])
}

/// text with each match of pattern replaced by `with(match, text)` → (replacement, where reading
/// carries on), or left as it is when that gives None: 2.8's `rewrite`.
pub(crate) fn rewrite(
    text: &str,
    pattern: &Regex,
    mut with: impl FnMut(&Caps<'_>, &str) -> Option<(String, usize)>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut from = 0;
    while from <= text.len() {
        let Ok(Some(caps)) = pattern.captures_from_pos(text, from) else {
            break;
        };
        let (start, end) = span(&caps);
        let after = |i: usize| {
            text[i.min(text.len())..]
                .chars()
                .next()
                .map_or(text.len() + 1, |c| i + c.len_utf8())
        };
        let on = if end > start { end } else { after(end) };
        if start < last {
            from = on;
            continue;
        }
        match with(&caps, text) {
            Some((replacement, to)) => {
                out.push_str(&text[last..start]);
                out.push_str(&replacement);
                last = to.min(text.len());
                from = to.max(after(start));
            }
            None => from = on,
        }
    }
    out.push_str(&text[last..]);
    out
}

/// `Number(text)` for a string: NaN for what isn't a number, 0 for an empty one.
pub(crate) fn number(text: &str) -> f64 {
    let t = crate::js::trim(text);
    if t.is_empty() {
        return 0.0;
    }
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return u64::from_str_radix(hex, 16).map_or(f64::NAN, |n| {
            #[allow(clippy::cast_precision_loss, reason = "as JavaScript's numbers are")]
            let n = n as f64;
            n
        });
    }
    if test(
        re!(r"^[+-]?(?:Infinity|(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?)$"),
        t,
    ) {
        return t.replace("Infinity", "inf").parse().unwrap_or(f64::NAN);
    }
    f64::NAN
}

/// `text.length`: UTF-16 units.
pub(crate) fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text.slice(start, end)` where 2.8's arithmetic could put either past the end or out of order.
pub(crate) fn slice(text: &str, start: usize, end: usize) -> &str {
    let end = crate::latex_read::floor_char(text, end);
    let start = crate::latex_read::floor_char(text, start);
    if start >= end { "" } else { &text[start..end] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_as_javascript_did() {
        assert!(test(&js(r"^\d+$"), "42") && !test(&js(r"^\d+$"), "٤٢"));
        assert!(!test(&js(r"^.$"), "\r"), "a line end is no character");
        assert!(test(&js(r"^[\s\S]$"), "\n"));
        assert!(test(&js(r"^[^[\]]+$"), "a(b)") && !test(&js(r"^[^[\]]+$"), "a[b"));
        assert!(test(&js(r"\\par\b"), "\\par x") && !test(&js(r"\\par\b"), "\\parx"));
        assert!(test(&js(r"^\s$"), "\u{feff}"));
        assert_eq!(number(" 12.5 "), 12.5);
        assert_eq!(number(""), 0.0);
        assert!(number("1cm").is_nan() && number("nan").is_nan());
        assert_eq!(utf16_len("a😀"), 3);
        assert_eq!(slice("abc", 2, 1), "");
    }

    #[test]
    fn rewrite_reads_on_and_tries_the_longer_name() {
        let out = rewrite(
            "\\State a \\Statex b",
            re!(r"\\(State|Statex)(?![A-Za-z])"),
            |m, _| Some((format!("<{}>", g(m, 1)), span(m).1)),
        );
        assert_eq!(out, "<State> a <Statex> b");
        assert_eq!(
            replace_first(re!(r"a(.)"), "xaby ab", |m| g(m, 1).to_uppercase()),
            "xBy ab"
        );
    }
}
