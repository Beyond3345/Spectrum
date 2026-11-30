//! tex2typst's TeX lexer (`tex-tokenizer.ts` on `lex.ts`), written out by hand.
//!
//! The JavaScript runs every rule's regex at the cursor, takes the longest match (the earliest rule on a tie) and
//! falls through to the next match when a rule rejects. The checks below are in an order that picks the same rule.

use super::tex::{TexToken, TexTokenType};
use super::{is_js_space, is_line_terminator};

pub(super) const UNARY_COMMANDS: &[&str] = &[
    "sqrt",
    "text",
    "bar",
    "bold",
    "boldsymbol",
    "ddot",
    "dot",
    "hat",
    "mathbb",
    "mathbf",
    "mathcal",
    "mathfrak",
    "mathit",
    "mathrm",
    "mathscr",
    "mathsf",
    "mathtt",
    "operatorname",
    "operatorname*",
    "overbrace",
    "overline",
    "pmb",
    "rm",
    "tilde",
    "underbrace",
    "underline",
    "vec",
    "widehat",
    "widetilde",
    "overleftarrow",
    "overrightarrow",
    "hspace",
    "substack",
    "displaylines",
    "mathinner",
    "mathrel",
    "mathbin",
    "mathop",
    "not",
    "bra",
    "ket",
    "braket",
    "set",
    "Bra",
    "Ket",
    "Braket",
    "Set",
    "pmod",
    "cancel",
];

pub(super) const BINARY_COMMANDS: &[&str] = &[
    "frac",
    "tfrac",
    "binom",
    "dbinom",
    "dfrac",
    "tbinom",
    "overset",
    "underset",
    "textcolor",
];

/// The alternatives of `\\(text|operatorname\*?|textcolor|begin|end|hspace|array)\s*{(.+?)}`, in the order the
/// regex tries them.
const BRACED_COMMANDS: &[&str] = &[
    "text",
    "operatorname*",
    "operatorname",
    "textcolor",
    "begin",
    "end",
    "hspace",
    "array",
];

pub(super) fn tokenize(input: &str) -> Vec<TexToken> {
    let s: Vec<char> = input.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        i += scan(&s, i, &mut out);
    }
    out
}

fn text(s: &[char], from: usize, to: usize) -> String {
    s.get(from..to).unwrap_or_default().iter().collect()
}

fn push(out: &mut Vec<TexToken>, ty: TexTokenType, value: impl Into<String>) {
    out.push(TexToken::new(ty, value));
}

fn spaces(s: &[char], from: usize) -> usize {
    s.get(from..)
        .unwrap_or_default()
        .iter()
        .take_while(|c| is_js_space(**c))
        .count()
}

/// Lexes one token at `i` and returns how many chars it took.
fn scan(s: &[char], i: usize, out: &mut Vec<TexToken>) -> usize {
    let Some(&c) = s.get(i) else { return 1 };
    if c == '\\' {
        return backslash(s, i, out);
    }
    match c {
        '%' => {
            let len = s
                .get(i + 1..)
                .unwrap_or_default()
                .iter()
                .take_while(|c| **c != '\n')
                .count();
            push(out, TexTokenType::Comment, text(s, i + 1, i + 1 + len));
            1 + len
        }
        '{' | '}' | '_' | '^' | '&' | '~' => {
            push(out, TexTokenType::Control, c);
            1
        }
        c if is_js_space(c) => {
            let run = spaces(s, i);
            let newline = match (c, s.get(i + 1)) {
                ('\n', _) => 1,
                ('\r', Some('\n')) => 2,
                _ => 0,
            };
            if newline == run {
                push(out, TexTokenType::Newline, "\n");
            } else {
                push(out, TexTokenType::Space, text(s, i, i + run));
            }
            run
        }
        '0'..='9' => {
            let digits = |from: usize| {
                s.get(from..)
                    .unwrap_or_default()
                    .iter()
                    .take_while(|c| c.is_ascii_digit())
                    .count()
            };
            let mut len = digits(i);
            if s.get(i + len) == Some(&'.') {
                let fraction = digits(i + len + 1);
                if fraction > 0 {
                    len += 1 + fraction;
                }
            }
            push(out, TexTokenType::Element, text(s, i, i + len));
            len
        }
        c if c.is_ascii_alphabetic() || "+-*/='<>!.,;:?()[]|".contains(c) => {
            push(out, TexTokenType::Element, c);
            1
        }
        c if !c.is_ascii() => {
            if c.len_utf16() == 1 {
                push(out, TexTokenType::Element, c);
            } else {
                // `[^\x00-\x7F]` matches one UTF-16 code unit: the JavaScript splits the pair into two lone
                // surrogates, which become U+FFFD when written out.
                push(out, TexTokenType::Element, '\u{fffd}');
                push(out, TexTokenType::Element, '\u{fffd}');
            }
            1
        }
        c => {
            push(out, TexTokenType::Unknown, c);
            1
        }
    }
}

fn backslash(s: &[char], i: usize, out: &mut Vec<TexToken>) -> usize {
    if let Some(len) = begin_array(s, i, out).or_else(|| braced_command(s, i, out)) {
        return len;
    }
    match s.get(i + 1) {
        Some(&d) if "\\,:;!> ".contains(d) => {
            push(out, TexTokenType::Control, text(s, i, i + 2));
            2
        }
        Some(&d) if "{}%$&#_|".contains(d) => {
            push(out, TexTokenType::Element, text(s, i, i + 2));
            2
        }
        Some(d) if d.is_ascii_alphabetic() => command(s, i, out),
        _ => {
            push(out, TexTokenType::Unknown, "\\");
            1
        }
    }
}

/// `(.+?)}` from `start`: the index of the closing brace.
fn lazy_until_brace(s: &[char], start: usize) -> Option<usize> {
    if is_line_terminator(*s.get(start)?) {
        return None;
    }
    let mut j = start + 1;
    loop {
        let c = *s.get(j)?;
        if c == '}' {
            return Some(j);
        }
        if is_line_terminator(c) {
            return None;
        }
        j += 1;
    }
}

fn starts_with(s: &[char], at: usize, prefix: &str) -> bool {
    prefix
        .chars()
        .enumerate()
        .all(|(k, p)| s.get(at + k) == Some(&p))
}

/// `\\begin{(array|subarry)}{(.+?)}` (the typo is upstream's: `subarray` takes the next rule).
fn begin_array(s: &[char], i: usize, out: &mut Vec<TexToken>) -> Option<usize> {
    if !starts_with(s, i, "\\begin{") {
        return None;
    }
    let name_at = i + 7;
    let name = ["array", "subarry"]
        .into_iter()
        .find(|n| starts_with(s, name_at, n))?;
    let open = name_at + name.len();
    if !starts_with(s, open, "}{") {
        return None;
    }
    let close = lazy_until_brace(s, open + 2)?;
    out.extend([
        TexToken::new(TexTokenType::Command, "\\begin"),
        TexToken::new(TexTokenType::Control, "{"),
        TexToken::new(TexTokenType::Literal, name),
        TexToken::new(TexTokenType::Control, "}"),
        TexToken::new(TexTokenType::Control, "{"),
        TexToken::new(TexTokenType::Literal, text(s, open + 2, close)),
        TexToken::new(TexTokenType::Control, "}"),
    ]);
    Some(close + 1 - i)
}

fn braced_command(s: &[char], i: usize, out: &mut Vec<TexToken>) -> Option<usize> {
    BRACED_COMMANDS.iter().find_map(|name| {
        if !starts_with(s, i + 1, name) {
            return None;
        }
        let after = i + 1 + name.len();
        let open = after + spaces(s, after);
        if s.get(open) != Some(&'{') {
            return None;
        }
        let close = lazy_until_brace(s, open + 1)?;
        out.extend([
            TexToken::new(TexTokenType::Command, format!("\\{name}")),
            TexToken::new(TexTokenType::Control, "{"),
            TexToken::new(TexTokenType::Literal, unescape(&text(s, open + 1, close))),
            TexToken::new(TexTokenType::Control, "}"),
        ]);
        Some(close + 1 - i)
    })
}

fn unescape(literal: &str) -> String {
    ['{', '}', '\\', '$', '&', '#', '_', '%']
        .into_iter()
        .fold(literal.to_owned(), |acc, c| {
            acc.replace(&format!("\\{c}"), &c.to_string())
        })
}

/// `\\[a-zA-Z]+`, unless a unary or binary command takes its argument without braces (`\frac12`, `\sqrt x`).
fn command(s: &[char], i: usize, out: &mut Vec<TexToken>) -> usize {
    let end = i
        + 1
        + s.get(i + 1..)
            .unwrap_or_default()
            .iter()
            .take_while(|c| c.is_ascii_alphabetic())
            .count();
    let command = text(s, i, end);
    let name = command.get(1..).unwrap_or_default();
    // (\s*\d|\s+[a-zA-Z])
    let gap = spaces(s, end);
    let first = s
        .get(end + gap)
        .copied()
        .filter(|c| c.is_ascii_digit() || (gap > 0 && c.is_ascii_alphabetic()));
    if let Some(first) = first {
        let after = end + gap + 1;
        // \s*([0-9a-zA-Z])
        let gap2 = spaces(s, after);
        if let Some(&second) = s.get(after + gap2).filter(|c| c.is_ascii_alphanumeric())
            && BINARY_COMMANDS.contains(&name)
        {
            out.extend([
                TexToken::new(TexTokenType::Command, command),
                TexToken::new(TexTokenType::Element, first),
                TexToken::new(TexTokenType::Element, second),
            ]);
            return after + gap2 + 1 - i;
        }
        if UNARY_COMMANDS.contains(&name) {
            out.extend([
                TexToken::new(TexTokenType::Command, command),
                TexToken::new(TexTokenType::Element, first),
            ]);
            return after - i;
        }
    }
    push(out, TexTokenType::Command, command);
    end - i
}
