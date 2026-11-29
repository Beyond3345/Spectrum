//! 2.8's patterns, read as JavaScript read them: `\s`, `\d`, `\w`, `\b` and `.` mean what they do
//! there (ASCII digits and word characters, JavaScript's whitespace and line ends), not what the
//! regex crates make of them.

use crate::js::WS;

const WORD: &str = "0-9A-Za-z_";
const LINE_ENDS: &str = r"\n\r\x{2028}\x{2029}";

/// A JavaScript pattern as the regex crates read it. `fancy`: for fancy-regex, which has no
/// `(?-u:\b)`, so a word boundary is written with look-around.
pub(crate) fn js_pattern(pattern: &str, fancy: bool) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut in_class = false;
    // with the m flag a line ends at a carriage return too
    let pattern = match pattern.strip_prefix("(?m)") {
        Some(rest) => {
            out.push_str("(?mR)");
            rest
        }
        None => pattern,
    };
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let Some(next) = chars.next() else {
                    out.push('\\');
                    break;
                };
                match (next, in_class) {
                    ('s', true) => out.push_str(WS),
                    ('s', false) => out.extend(["[", WS, "]"]),
                    ('S', false) => out.extend(["[^", WS, "]"]),
                    ('d', true) => out.push_str("0-9"),
                    ('d', false) => out.push_str("[0-9]"),
                    ('w', true) => out.push_str(WORD),
                    ('w', false) => out.extend(["[", WORD, "]"]),
                    ('W', false) => out.extend(["[^", WORD, "]"]),
                    ('b', false) if fancy => out.extend([
                        "(?:(?<=[", WORD, "])(?![", WORD, "])|(?<![", WORD, "])(?=[", WORD, "]))",
                    ]),
                    ('b', false) => out.push_str(r"(?-u:\b)"),
                    _ => {
                        out.push('\\');
                        out.push(next);
                    }
                }
            }
            '[' if !in_class => {
                // [\s\S], any character at all
                let rest: String = chars.clone().take(5).collect();
                if rest == r"\s\S]" {
                    for _ in 0..5 {
                        chars.next();
                    }
                    out.push_str(r"[\x{0}-\x{10FFFF}]");
                } else {
                    in_class = true;
                    out.push('[');
                }
            }
            // a bracket inside a class is itself there, where the regex crates open a class
            '[' => out.push_str(r"\["),
            ']' if in_class => {
                in_class = false;
                out.push(']');
            }
            '.' if !in_class => out.extend(["[^", LINE_ENDS, "]"]),
            c => out.push(c),
        }
    }
    out
}

/// A pattern of 2.8's without look-around.
pub(crate) fn re(pattern: &str) -> regex::Regex {
    crate::js::regex(&js_pattern(pattern, false))
}

/// A pattern of 2.8's with look-around or a back-reference.
pub(crate) fn fre(pattern: &str) -> fancy_regex::Regex {
    crate::js::fancy(&js_pattern(pattern, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn javascripts_classes_and_boundaries() {
        // \w and \b are ASCII, as JavaScript's are
        assert!(re(r"^\w+$").is_match("a_1"));
        assert!(!re(r"^\w+$").is_match("é"));
        assert!(re(r"\bfill\s*:").is_match("éfill :"));
        assert!(crate::js::is_match(&fre(r"\bfill(?=:)"), "éfill:"));
        assert!(!crate::js::is_match(&fre(r"\bfill(?=:)"), "afill:"));
        // \s takes a BOM and not a NEL; \d only ASCII digits
        assert!(re(r"^\s$").is_match("\u{feff}"));
        assert!(!re(r"^\s$").is_match("\u{85}"));
        assert!(!re(r"^\d$").is_match("٣"));
        // . stops at a carriage return; [\s\S] takes anything; a [ in a class is a bracket
        assert!(!re(r"^a.b$").is_match("a\rb"));
        assert!(re(r"^a[\s\S]b$").is_match("a\nb"));
        assert!(re(r"^[[{]$").is_match("["));
        assert!(re(r"^[^\s,]+$").is_match("a.b"));
        assert_eq!(re(r"(?m)[ \t]+$").replace_all("a \r\nb ", ""), "a\r\nb");
    }
}
