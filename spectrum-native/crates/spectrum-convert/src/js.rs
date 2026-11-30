//! What 2.8's JavaScript did with whitespace and numbers, where it shows in the output: `\s` and `trim()`'s
//! whitespace, `toFixed`, `String(number)` and `Math.round`.

/// JavaScript's `\s` (and what `trim()` takes off) as the inside of a regex class.
pub(crate) const WS: &str =
    r"\t\n\x0B\x0C\r \xA0\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";

/// A pattern written in this crate. Every one is compiled by the tests, so a typo fails them.
#[allow(
    clippy::expect_used,
    reason = "constant patterns, each compiled by the tests"
)]
pub(crate) fn regex(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).expect("a constant pattern in spectrum-convert")
}

/// A pattern that needs look-around or backtracking. Compiled by the tests too.
#[allow(
    clippy::expect_used,
    reason = "constant patterns, each compiled by the tests"
)]
pub(crate) fn fancy(pattern: &str) -> fancy_regex::Regex {
    fancy_regex::Regex::new(pattern).expect("a constant pattern in spectrum-convert")
}

/// The matches of a look-around pattern, as JavaScript's `matchAll` gives them. A match that runs
/// out of backtracking (fancy-regex's limit) ends the list, as no match would.
pub(crate) fn captures<'t>(
    re: &fancy_regex::Regex,
    text: &'t str,
) -> impl Iterator<Item = fancy_regex::Captures<'t, str>> {
    re.captures_iter(text).map_while(Result::ok)
}

/// `re.test(text)` for a look-around pattern.
pub(crate) fn is_match(re: &fancy_regex::Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

/// `text.replace(re, fn)` with a global look-around pattern.
pub(crate) fn replace_all(
    re: &fancy_regex::Regex,
    text: &str,
    mut with: impl FnMut(&fancy_regex::Captures<'_, str>) -> String,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for caps in captures(re, text) {
        let Some(m) = caps.get(0) else { continue };
        out.push_str(&text[last..m.start()]);
        out.push_str(&with(&caps));
        last = m.end();
    }
    out.push_str(&text[last..]);
    out
}

/// JavaScript's whitespace: `\s` matches these and `trim()` takes them off.
pub(crate) fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// `text.trim()`
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// On one line: trimmed, and each run of whitespace holding a line break one space. A blank line inside
/// `\caption{}` is a paragraph break, which LaTeX refuses there.
pub(crate) fn one_line(text: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    for c in trim(text).chars() {
        if is_space(c) {
            run.push(c);
            continue;
        }
        flush_run(&mut out, &mut run);
        out.push(c);
    }
    flush_run(&mut out, &mut run);
    out
}

fn flush_run(out: &mut String, run: &mut String) {
    if run.contains('\n') {
        out.push(' ');
    } else {
        out.push_str(run);
    }
    run.clear();
}

/// `JSON.stringify(text)`
pub(crate) fn json_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

/// `Math.round(x)`: halves go up.
pub(crate) fn round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `String(x)`
pub(crate) fn number(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if (1e-6..1e21).contains(&x.abs()) {
        return format!("{x}");
    }
    let e = format!("{x:e}");
    match e.split_once('e') {
        Some((mantissa, exp)) if !exp.starts_with('-') => format!("{mantissa}e+{exp}"),
        _ => e,
    }
}

/// `x.toFixed(digits)`: rounded on its exact value, a half going up (away from 0).
pub(crate) fn to_fixed(x: f64, digits: usize) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.abs() >= 1e21 {
        return number(x);
    }
    if x < 0.0 {
        return format!("-{}", to_fixed(-x, digits));
    }
    // a double's exact decimal expansion has at most 1074 digits after the point
    let exact = format!("{x:.1080}");
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut n: Vec<u8> = int.bytes().chain(frac.bytes().take(digits)).collect();
    if frac.as_bytes().get(digits).is_some_and(|d| *d >= b'5') {
        let mut i = n.len();
        loop {
            if i == 0 {
                n.insert(0, b'1');
                break;
            }
            i -= 1;
            if n[i] == b'9' {
                n[i] = b'0';
            } else {
                n[i] += 1;
                break;
            }
        }
    }
    let text = String::from_utf8_lossy(&n).into_owned();
    if digits == 0 {
        return text;
    }
    let point = text.len() - digits;
    format!("{}.{}", &text[..point], &text[point..])
}

/// `+x.toFixed(digits)` as a string: 0.5, 12.5, 60.
pub(crate) fn fixed(x: f64, digits: usize) -> String {
    number(to_fixed(x, digits).parse().unwrap_or(f64::NAN))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_javascript_writes_them() {
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(-0.04, 1), "-0.0");
        assert_eq!(to_fixed(0.995, 2), "0.99");
        assert_eq!(to_fixed(99.96, 1), "100.0");
        assert_eq!(fixed(-0.04, 1), "0");
        assert_eq!(fixed(1.0 / 3.0, 2), "0.33");
        assert_eq!(fixed(1e21, 1), "1e+21");
        assert_eq!(number(1e-7), "1e-7");
        assert_eq!(number(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(round(-50.5), -50.0);
        assert_eq!(round(0.499_999_999_999_999_94), 0.0);
    }

    #[test]
    fn whitespace_as_javascript_reads_it() {
        assert_eq!(one_line("  a \n\n b\tc \u{feff}"), "a b\tc");
        assert_eq!(trim("\u{85}x"), "\u{85}x");
    }
}
