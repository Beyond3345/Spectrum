//! A label's TeX maths as Typst maths, and back. TeX sets `in` in `V_{in}` as letters; Typst
//! reads two letters together as a name it has to know, so a word is written as a string.

use super::quoted;
use std::fmt::Write as _;

/// TeX's commands whose Typst name differs. Any other name in [`SAME`] is the same in both.
const SYMBOLS: [(&str, &str); 17] = [
    ("ohm", "Omega"),
    ("cdot", "dot.c"),
    ("epsilon", "epsilon.alt"),
    ("varepsilon", "epsilon"),
    ("phi", "phi.alt"),
    ("varphi", "phi"),
    ("infty", "infinity"),
    ("pm", "plus.minus"),
    ("mp", "minus.plus"),
    ("circ", "compose"),
    ("leq", "lt.eq"),
    ("geq", "gt.eq"),
    ("neq", "eq.not"),
    ("to", "arrow.r"),
    ("rightarrow", "arrow.r"),
    ("leftarrow", "arrow.l"),
    ("ldots", "dots.h"),
];

const SAME: &str = " alpha beta gamma delta zeta eta theta iota kappa lambda mu nu xi pi rho sigma \
    tau upsilon chi psi omega Gamma Delta Theta Lambda Xi Pi Sigma Upsilon Phi Psi Omega times \
    approx parallel degree ";

/// Commands with arguments: TeX's name, how many, Typst's name.
const CALLS: [(&str, usize, &str); 11] = [
    ("frac", 2, "frac"),
    ("dfrac", 2, "frac"),
    ("tfrac", 2, "frac"),
    ("sqrt", 1, "sqrt"),
    ("overline", 1, "overline"),
    ("bar", 1, "macron"),
    ("underline", 1, "underline"),
    ("hat", 1, "hat"),
    ("tilde", 1, "tilde"),
    ("vec", 1, "arrow"),
    ("dot", 1, "dot"),
];

/// Commands that set their argument as upright text.
const UPRIGHT: [&str; 7] = [
    "mathrm",
    "mathit",
    "text",
    "textrm",
    "textnormal",
    "mbox",
    "operatorname",
];

/// What stands between the bracket `text` opens with and the one that closes it, and the rest.
fn group(text: &str, open: char, close: char) -> Option<(&str, &str)> {
    let inside = text.strip_prefix(open)?;
    let (mut depth, mut escaped, mut quote) = (0, false, false);
    for (i, c) in inside.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => quote = !quote,
            _ if quote => {}
            _ if c == open => depth += 1,
            _ if c == close && depth == 0 => return Some((&inside[..i], &inside[i + 1..])),
            _ if c == close => depth -= 1,
            _ => {}
        }
    }
    None
}

fn letters(text: &str) -> usize {
    text.find(|c: char| !c.is_alphabetic())
        .unwrap_or(text.len())
}

/// One thing of a formula in Typst, from the start of `text`, and what follows it. `one`: a
/// script's own, a single character when it isn't in braces.
fn token(text: &str, one: bool) -> (Option<String>, &str) {
    let Some(c) = text.chars().next() else {
        return (None, "");
    };
    let rest = &text[c.len_utf8()..];
    if c == '\\' {
        let n = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        return if n == 0 {
            escape(rest)
        } else {
            command(&rest[..n], rest[n..].trim_start())
        };
    }
    if c == '{'
        && let Some((inside, after)) = group(text, '{', '}')
    {
        let written = to_typst(inside);
        return ((!written.is_empty()).then_some(written), after);
    }
    // a string of the user's own, as Typst has them
    if c == '"'
        && let Some(end) = rest.find('"')
    {
        return (Some(text[..end + 2].to_owned()), &rest[end + 1..]);
    }
    let word = letters(text);
    if !one && word > c.len_utf8() {
        return (Some(quoted(&text[..word])), &text[word..]);
    }
    if !one && c.is_ascii_digit() {
        let n = text
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(text.len());
        return (Some(text[..n].to_owned()), &text[n..]);
    }
    let written = match c {
        '#' | '$' | '"' | '/' | '&' | '`' | '@' | '[' | ']' | '{' | '}' => format!("\\{c}"),
        '~' => return (None, rest),
        _ => c.to_string(),
    };
    (Some(written), rest)
}

/// What a backslash before anything but a letter is: a space, or the character itself.
fn escape(rest: &str) -> (Option<String>, &str) {
    let Some(c) = rest.chars().next() else {
        return (None, "");
    };
    let after = &rest[c.len_utf8()..];
    if c.is_whitespace() || matches!(c, ',' | ';' | ':' | '!' | '\\') {
        return (None, after);
    }
    (Some(format!("\\{c}")), after)
}

fn command<'a>(name: &str, rest: &'a str) -> (Option<String>, &'a str) {
    if SAME.split_whitespace().any(|known| known == name) {
        return (Some(name.to_owned()), rest);
    }
    if let Some((_, typst)) = SYMBOLS.iter().find(|(tex, _)| *tex == name) {
        return (Some((*typst).to_owned()), rest);
    }
    if let Some((_, count, typst)) = CALLS.iter().find(|(tex, ..)| *tex == name) {
        let mut rest = rest;
        let mut args = Vec::new();
        for _ in 0..*count {
            let (arg, after) = token(rest.trim_start(), true);
            // a comma or semicolon of its own would end the argument
            let arg = arg.map(|arg| arg.replace(',', "\\,").replace(';', "\\;"));
            args.push(arg.unwrap_or_else(|| "\"\"".into()));
            rest = after;
        }
        return (Some(format!("{typst}({})", args.join(", "))), rest);
    }
    if UPRIGHT.contains(&name)
        && let Some((inside, after)) = group(rest, '{', '}')
    {
        return (Some(quoted(inside)), after);
    }
    match name {
        // the size of a bracket, and a space: nothing of their own
        "left" | "right" | "quad" | "qquad" | "displaystyle" => (None, rest),
        // one Typst may not know: its name, which is close enough
        _ => (Some(quoted(name)), rest),
    }
}

/// Whether two things written side by side would be read as another: `R1` a name, `omega(t)` a
/// call, `->` an arrow.
fn runs_on(before: &str, after: &str) -> bool {
    let (Some(last), Some(next)) = (before.chars().next_back(), after.chars().next()) else {
        return false;
    };
    let name = before
        .rfind(|c: char| !c.is_alphanumeric())
        .map_or(before, |i| &before[i..])
        .trim_start_matches(|c: char| !c.is_alphanumeric());
    let sign = |c: char| c.is_ascii_punctuation() && !matches!(c, '(' | ')' | '"' | '\\' | '\'');
    (last.is_alphanumeric() && next.is_alphanumeric())
        || (name.chars().count() > 1 && matches!(next, '(' | '.'))
        || (sign(last) && sign(next))
}

/// TeX maths as Typst maths.
pub(super) fn to_typst(tex: &str) -> String {
    let mut out = String::new();
    let mut rest = tex.trim();
    // a bracket with no partner would end what is round it
    let balanced = tex.matches('(').count() == tex.matches(')').count();
    while let Some(c) = rest.chars().next() {
        if c.is_whitespace() {
            rest = rest.trim_start();
            continue;
        }
        if matches!(c, '_' | '^') {
            let (of, after) = token(rest[1..].trim_start(), true);
            rest = after;
            match of.as_deref() {
                None => {}
                Some("compose") if c == '^' => {
                    out.push_str(if out.is_empty() { "degree" } else { " degree" });
                }
                Some(of) => {
                    if out.is_empty() {
                        out.push_str("\"\"");
                    }
                    out.push(c);
                    // more than one thing goes in brackets, which don't print
                    if piece(of) == of.len() && !matches!(of, "(" | ")") {
                        out.push_str(of);
                    } else {
                        let _ = write!(out, "({of})");
                    }
                }
            }
            continue;
        }
        let (written, after) = token(rest, false);
        rest = after;
        let Some(mut written) = written else { continue };
        if !balanced && matches!(c, '(' | ')') {
            written.insert(0, '\\');
        }
        if runs_on(&out, &written) {
            out.push(' ');
        }
        out.push_str(&written);
    }
    out
}

/// Typst maths as [`to_typst`] writes it, back as TeX. Anything else comes back as something that
/// isn't written the same way, so its line is kept as it was typed.
pub(super) fn to_tex(typst: &str) -> String {
    let mut out = String::new();
    let mut rest = typst.trim();
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        if c.is_whitespace() {
            rest = after;
            continue;
        }
        if matches!(c, '_' | '^') {
            let (of, left) = if after.starts_with('(') {
                group(after, '(', ')').unwrap_or((after, ""))
            } else {
                after.split_at(piece(after))
            };
            let of = to_tex(of);
            out.push(c);
            if of.chars().count() == 1
                || (of.starts_with('\\') && letters(&of[1..]) + 1 == of.len())
            {
                out.push_str(&of);
            } else {
                let _ = write!(out, "{{{of}}}");
            }
            rest = left;
            continue;
        }
        let n = piece(rest);
        let (written, left) = rest.split_at(n);
        rest = left;
        let tex = if let Some(text) = written.strip_prefix('"').and_then(|w| w.strip_suffix('"')) {
            if letters(text) == text.len() && text.chars().count() > 1 {
                text.to_owned()
            } else {
                format!("\\text{{{text}}}")
            }
        } else if let Some((tex, ..)) = CALLS.iter().find(|(.., name)| *name == written)
            && let Some((inside, left)) = group(rest, '(', ')')
        {
            rest = left;
            let args = inside.split(", ").map(|arg| format!("{{{}}}", to_tex(arg)));
            format!("\\{tex}{}", args.collect::<Vec<_>>().concat())
        } else if let Some((tex, _)) = SYMBOLS.iter().rfind(|(_, name)| *name == written)
            && *tex != "ohm"
        {
            format!("\\{tex}")
        } else if n > 1 && SAME.split_whitespace().any(|known| known == written) {
            format!("\\{written}")
        } else {
            match written {
                "\\/" | "\\(" | "\\)" | "\\[" | "\\]" | "\\," | "\\;" | "\\@" | "\\`" | "\\\"" => {
                    written[1..].to_owned()
                }
                _ => written.to_owned(),
            }
        };
        // a command's name ends where the next letter would go on with it
        let open = out.rfind('\\').is_some_and(|at| {
            at + 1 < out.len() && out[at + 1..].chars().all(|c| c.is_ascii_alphabetic())
        });
        if open && tex.starts_with(|c: char| c.is_ascii_alphabetic())
            || (out.ends_with(char::is_alphabetic) && tex.starts_with(char::is_alphabetic))
        {
            out.push(' ');
        }
        out.push_str(&tex);
    }
    out
}

/// The length of the first thing in Typst maths: a string, a name with its dots, a number, an
/// escape or one character.
fn piece(text: &str) -> usize {
    let Some(c) = text.chars().next() else {
        return 0;
    };
    if c == '"' {
        return text[1..].find('"').map_or(text.len(), |end| end + 2);
    }
    if c == '\\' {
        return 1 + text[1..].chars().next().map_or(0, char::len_utf8);
    }
    if c.is_ascii_digit() {
        return text
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(text.len());
    }
    let mut n = letters(text);
    while n > 1 && text[n..].starts_with('.') && letters(&text[n + 1..]) > 0 {
        n += 1 + letters(&text[n + 1..]);
    }
    n.max(c.len_utf8())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_labels_maths_goes_out_and_back() {
        for (tex, typst) in [
            ("R_1", "R_1"),
            ("R_{10}", "R_10"),
            ("R_10", "R_1 0"),
            ("R1", "R 1"),
            ("V_{out}", "V_\"out\""),
            ("V_{CC}", "V_\"CC\""),
            ("Rin", "\"Rin\""),
            ("v_{in,1}", "v_(\"in\",1)"),
            ("V_{f(t)}^2", "V_(f(t))^2"),
            ("V'_+", "V'_+"),
            ("i(t)", "i(t)"),
            ("a/b", "a\\/b"),
            ("\\omega (t", "omega\\(t"),
            ("\\omega(t)", "omega (t)"),
            ("\\mu A", "mu A"),
            ("\\Omega", "Omega"),
            ("\\varphi_{\\phi}", "phi_phi.alt"),
            ("\\frac{V_{in}}{R}", "frac(V_\"in\", R)"),
            ("\\overline{Q}", "overline(Q)"),
            ("5\\%", "5\\%"),
            ("\\text{V}", "\"V\""),
            ("电阻", "\"电阻\""),
        ] {
            assert_eq!(to_typst(tex), typst, "{tex}");
            assert_eq!(
                to_typst(&to_tex(typst)),
                typst,
                "{tex} back as {}",
                to_tex(typst)
            );
        }
        for (tex, typst) in [
            ("90^\\circ", "90 degree"),
            ("\\ohm", "Omega"),
            ("a \\cdot b", "a dot.c b"),
            ("\\left(x\\right)", "(x)"),
            ("\\mathrm{in}\\,\\foo", "\"in\"\"foo\""),
            ("V_{", "V_\\{"),
            ("V_", "V"),
            ("_1", "\"\"_1"),
            ("->", "- >"),
            // Typst's own
            ("V_\"out\"", "V_\"out\""),
        ] {
            assert_eq!(to_typst(tex), typst, "{tex}");
        }
        assert_eq!(to_tex("V_\"CC\""), "V_{CC}");
        assert_eq!(to_tex("R_1"), "R_1");
        assert_eq!(to_tex("mu A"), "\\mu A");
    }
}
