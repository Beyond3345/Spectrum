//! Reading LaTeX source: arguments, environments, comments and maths, by position, for the
//! converter's passes: 2.8's `services/convert/latexRead.js` and `latex/text.js`. Positions are
//! byte offsets; every character the readers look for is ASCII.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::js::{fixed, regex};

/// The line (from 1) of index in text.
pub(crate) fn line_at(text: &str, index: usize) -> usize {
    let end = floor_char(text, index.min(text.len()));
    text[..end].matches('\n').count() + 1
}

/// `index`, moved back to a character boundary.
pub(crate) fn floor_char(text: &str, mut index: usize) -> usize {
    index = index.min(text.len());
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

/// Where an argument can start: after spaces and one line break, never a blank line.
fn skip_space(text: &str, i: usize) -> usize {
    let b = text.as_bytes();
    let mut at = i;
    while at < b.len() && matches!(b[at], b' ' | b'\t') {
        at += 1;
    }
    if b.get(at) == Some(&b'\n') {
        at += 1;
        while at < b.len() && matches!(b[at], b' ' | b'\t') {
            at += 1;
        }
    }
    // 2.8 looked 400 characters ahead at most
    if at - i > 400 { i } else { at }
}

/// An argument found in the text: its inside and where it ends (just past its closing bracket).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Arg {
    pub arg: String,
    pub end: usize,
}

/// The index of the `}` closing the `{` at start, or None.
pub(crate) fn match_brace(text: &str, start: usize) -> Option<usize> {
    let b = text.as_bytes();
    let mut depth = 0i32;
    let mut i = start;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// The `{…}` group at i (after spaces), or None.
pub(crate) fn brace_arg(text: &str, i: usize) -> Option<Arg> {
    let at = skip_space(text, i);
    if text.as_bytes().get(at) != Some(&b'{') {
        return None;
    }
    let close = match_brace(text, at)?;
    Some(Arg {
        arg: text[at + 1..close].to_owned(),
        end: close + 1,
    })
}

/// The `[…]` argument at i (after spaces), braces inside it kept whole, or None.
pub(crate) fn optional_arg(text: &str, i: usize) -> Option<Arg> {
    let at = skip_space(text, i);
    let b = text.as_bytes();
    if b.get(at) != Some(&b'[') {
        return None;
    }
    let mut depth = 0i32;
    let mut k = at + 1;
    while k < b.len() {
        match b[k] {
            b'\\' => k += 1,
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b']' if depth == 0 => {
                return Some(Arg {
                    arg: text[at + 1..k].to_owned(),
                    end: k + 1,
                });
            }
            _ => {}
        }
        k += 1;
    }
    None
}

/// A command's arguments read by [`command_args`]: each `o` or `m` in order (None for a missing
/// `[…]`) and where they end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Args {
    pub args: Vec<Option<String>>,
    pub end: usize,
}

impl Args {
    /// The n-th argument's text, "" when it was a missing `[…]`.
    pub(crate) fn get(&self, n: usize) -> &str {
        self.args.get(n).and_then(Option::as_deref).unwrap_or("")
    }
}

/// A command's arguments from i by spec, `o` for `[…]` and `m` for `{…}`, or None when a `{…}` is
/// missing.
pub(crate) fn command_args(text: &str, i: usize, spec: &str) -> Option<Args> {
    let mut args = Vec::new();
    let mut end = i;
    for kind in spec.chars() {
        let found = if kind == 'o' {
            optional_arg(text, end)
        } else {
            brace_arg(text, end)
        };
        if found.is_none() && kind == 'm' {
            return None;
        }
        if let Some(found) = &found {
            end = found.end;
        }
        args.push(found.map(|f| f.arg));
    }
    Some(Args { args, end })
}

/// `\begin{name}` or `\end{name}` at i: (is begin, the name, the tag's end).
fn tag_at(text: &str, i: usize) -> Option<(bool, &str, usize)> {
    let rest = &text[i..];
    let (begin, after) = match rest.strip_prefix("\\begin") {
        Some(r) => (true, r),
        None => (false, rest.strip_prefix("\\end")?),
    };
    let trimmed = after.trim_start_matches(char::is_whitespace);
    let inner = trimmed.strip_prefix('{')?;
    let close = inner.find('}')?;
    let end = text.len() - inner.len() + close + 1;
    Some((begin, &inner[..close], end))
}

/// The index and length of the `\end{name}` closing a `\begin{name}` whose body starts at from.
fn match_end(text: &str, name: &str, from: usize) -> Option<(usize, usize)> {
    let mut depth = 1;
    let mut i = from;
    while let Some(at) = text[i..].find('\\') {
        let k = i + at;
        if let Some((begin, found, end)) = tag_at(text, k)
            && found == name
        {
            depth += if begin { 1 } else { -1 };
            if depth == 0 {
                return Some((k, end - k));
            }
            i = end;
            continue;
        }
        i = k + 1;
    }
    None
}

/// One outermost `\begin{name}…\end{name}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Env {
    pub name: String,
    pub start: usize,
    pub body_start: usize,
    pub body: String,
    pub end: usize,
}

/// Each outermost `\begin{name}…\end{name}` of one of names, in order.
pub(crate) fn environments(text: &str, names: &[&str]) -> Vec<Env> {
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(at) = text[i..].find("\\begin") {
        let k = i + at;
        match tag_at(text, k) {
            Some((true, name, body_start)) if names.contains(&name) => {
                if let Some((close, length)) = match_end(text, name, body_start) {
                    found.push(Env {
                        name: name.to_owned(),
                        start: k,
                        body_start,
                        body: text[body_start..close].to_owned(),
                        end: close + length,
                    });
                    i = close + length;
                } else {
                    i = body_start;
                }
            }
            _ => i = k + 1,
        }
    }
    found
}

/// The outermost environment whose `\begin{name}` is at i.
pub(crate) fn environment_at(text: &str, i: usize) -> Option<Env> {
    let (true, name, body_start) = tag_at(text, i)? else {
        return None;
    };
    // code ends at the first \end of its name, whatever is in it
    let (close, length) = if CODE_ENVIRONMENTS.contains(&name) {
        let end = format!("\\end{{{name}}}");
        (body_start + text[body_start..].find(&end)?, end.len())
    } else {
        match_end(text, name, body_start)?
    };
    Some(Env {
        name: name.to_owned(),
        start: i,
        body_start,
        body: text[body_start..close].to_owned(),
        end: close + length,
    })
}

/// The environments whose text is typed as it is.
pub(crate) const CODE_ENVIRONMENTS: [&str; 11] = [
    "lstlisting",
    "verbatim",
    "verbatim*",
    "Verbatim",
    "Verbatim*",
    "BVerbatim",
    "BVerbatim*",
    "LVerbatim",
    "LVerbatim*",
    "minted",
    "alltt",
];

/// Where text typed as it is ends, when the `\` at i starts some: code (`\verb|…|`, a code
/// environment) or a web address, `\url{…}` or the first argument of `\href`. A `%` in it is no
/// comment.
pub(crate) fn literal_end(text: &str, i: usize) -> Option<usize> {
    let b = text.as_bytes();
    let rest = &text[i + 1..];
    let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let after = i + 1 + letters;
    let braced = |at: usize| (b.get(at) == Some(&b'{')).then(|| match_brace(text, at));
    let delimited = |at: usize| {
        let mark = text[at..].chars().next()?;
        if mark.is_whitespace() || mark.is_ascii_alphabetic() || matches!(mark, '{' | '}') {
            return None;
        }
        let from = at + mark.len_utf8();
        let line = text[from..].split('\n').next()?;
        Some(from + line.find(mark)? + mark.len_utf8())
    };
    match &rest[..letters] {
        "verb" => delimited(after + usize::from(b.get(after) == Some(&b'*'))),
        "lstinline" | "mintinline" => {
            let mut at = optional_arg(text, after).map_or(after, |o| o.end);
            if &rest[..letters] == "mintinline" {
                at = brace_arg(text, at)?.end;
            }
            braced(at).map_or_else(|| delimited(at), |close| Some(close? + 1))
        }
        "url" | "nolinkurl" | "path" => braced(after)?.map(|close| close + 1),
        "href" => {
            braced(optional_arg(text, after).map_or(after, |o| o.end))?.map(|close| close + 1)
        }
        "begin" => {
            let name = rest.strip_prefix("begin{")?.split('}').next()?;
            CODE_ENVIRONMENTS.contains(&name).then_some(())?;
            Some(environment_at(text, i)?.end)
        }
        _ => None,
    }
}

/// Where the comment whose `%` is at i ends: at its line's end.
pub(crate) fn comment_end(text: &str, i: usize) -> usize {
    text[i..].find('\n').map_or(text.len(), |at| i + at)
}

/// Each stretch of text typed as it is, outside comments: see [`literal_end`].
pub(crate) fn literals(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => i = comment_end(text, i),
            b'\\' => {
                let literal = literal_end(text, i);
                found.extend(literal.map(|end| (i, end)));
                i = literal.unwrap_or(i + 2);
            }
            _ => i += 1,
        }
    }
    found
}

/// A span of text to replace: something with a start and an end.
pub(crate) trait Span {
    fn start(&self) -> usize;
    fn end(&self) -> usize;
}

impl Span for (usize, usize) {
    fn start(&self) -> usize {
        self.0
    }
    fn end(&self) -> usize {
        self.1
    }
}

impl Span for Env {
    fn start(&self) -> usize {
        self.start
    }
    fn end(&self) -> usize {
        self.end
    }
}

/// text with each span [start, end) replaced by render(item); spans in order and apart.
pub(crate) fn splice<T: Span>(
    text: &str,
    items: &[T],
    mut render: impl FnMut(&T) -> String,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for item in items {
        out.push_str(&text[last..item.start()]);
        out.push_str(&render(item));
        last = item.end();
    }
    out.push_str(&text[last..]);
    out
}

/// text with each comment blanked to spaces, so constructs are found where TeX sees them and
/// positions stay.
pub(crate) fn mask_comments(text: &str) -> String {
    comments(text, true)
}

/// TeX comments taken out, escaped characters kept; line endings kept.
pub(crate) fn without_comments(text: &str) -> String {
    comments(text, false)
}

fn comments(text: &str, blank: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '\\' {
            // a % in code or a web address is no comment
            if let Some(end) = literal_end(text, i) {
                out.push_str(&text[i..end]);
                while chars.next_if(|&(k, _)| k < end).is_some() {}
                continue;
            }
            out.push(c);
            // an escaped character is kept, a % too
            if let Some((_, next)) = chars.next() {
                out.push(next);
            }
        } else if c == '%' {
            let mut len = 1;
            while let Some(&(_, n)) = chars.peek() {
                if n == '\n' || (!blank && n == '\r') {
                    break;
                }
                len += n.len_utf8();
                chars.next();
            }
            if blank {
                out.extend(std::iter::repeat_n(' ', len));
            }
        } else {
            out.push(c);
        }
    }
    out
}

const MATH_ENVS: &[&str] = &[
    "equation",
    "align",
    "alignat",
    "gather",
    "multline",
    "flalign",
    "eqnarray",
    "math",
    "displaymath",
];

/// The maths in text (comments already gone) as sorted [start, end) spans: `$…$`, `$$…$$`, `\(…\)`,
/// `\[…\]` and the maths environments.
pub(crate) fn math_spans(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => {
                let next = b.get(i + 1).copied();
                if matches!(next, Some(b'(' | b'[')) {
                    let tag = if next == Some(b'(') { "\\)" } else { "\\]" };
                    if let Some(close) = text[i + 2..].find(tag) {
                        let close = i + 2 + close;
                        spans.push((i, close + 2));
                        i = close + 2;
                        continue;
                    }
                }
                if let Some(env) = math_env_at(text, i) {
                    let tag = format!("\\end{{{env}}}");
                    if let Some(close) = text[i..].find(&tag) {
                        let end = i + close + tag.len();
                        spans.push((i, end));
                        i = end;
                        continue;
                    }
                }
                i += 2;
            }
            b'$' => {
                let len = if b.get(i + 1) == Some(&b'$') { 2 } else { 1 };
                let mut close = i + len;
                while close < b.len() && (b[close] != b'$' || b[close - 1] == b'\\') {
                    close += 1;
                }
                if close >= b.len() {
                    i += 1;
                    continue;
                }
                spans.push((i, close + len));
                i = close + len;
            }
            _ => i += 1,
        }
    }
    spans
}

/// The name (with its star) of the maths environment whose `\begin{…}` is at i.
fn math_env_at(text: &str, i: usize) -> Option<String> {
    let rest = text[i..].strip_prefix("\\begin{")?;
    let name = MATH_ENVS.iter().find(|n| rest.starts_with(*n))?;
    let after = &rest[name.len()..];
    if after.starts_with("*}") {
        Some(format!("{name}*"))
    } else if after.starts_with('}') {
        Some((*name).to_owned())
    } else {
        None
    }
}

/// Whether index is inside one of spans.
pub(crate) fn inside(spans: &[(usize, usize)], index: usize) -> bool {
    spans.iter().any(|&(s, e)| index >= s && index < e)
}

/// The groups of a list at depth 0: `a, {b, c}` gives `a` and ` {b, c}`.
pub(crate) fn split_top(text: &str, separator: u8) -> Vec<&str> {
    let b = text.as_bytes();
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'{' => depth += 1,
            b'}' => depth -= 1,
            c if c == separator && depth == 0 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(&text[start.min(text.len())..]);
    parts
}

/// `key = value` options in their order: `margin=25mm,hidelinks` gives margin → 25mm and
/// hidelinks → "". A key given twice keeps its last value at its first place, as a JS Map does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KeyValues(Vec<(String, String)>);

impl KeyValues {
    pub(crate) fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
    pub(crate) fn has(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }
}

/// `key = value` options read as [`KeyValues`].
pub(crate) fn key_values(text: &str) -> KeyValues {
    let mut out: Vec<(String, String)> = Vec::new();
    for part in split_top(text, b',') {
        let (key, value) = match part.find('=') {
            Some(at) => (part[..at].trim(), unbrace(part[at + 1..].trim())),
            None => (part.trim(), String::new()),
        };
        if key.is_empty() {
            continue;
        }
        if let Some(slot) = out.iter_mut().find(|(k, _)| k == key) {
            slot.1 = value;
        } else {
            out.push((key.to_owned(), value));
        }
    }
    KeyValues(out)
}

/// `{…}` around a whole value taken off.
fn unbrace(value: &str) -> String {
    value
        .strip_prefix('{')
        .and_then(|v| v.strip_suffix('}'))
        .unwrap_or(value)
        .to_owned()
}

static FILL: LazyLock<Regex> = LazyLock::new(|| regex(r"^\\(?:fill|stretch\{[^}]*\})$"));
static SHARE: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^(\d*\.?\d*)\s*\\(?:linewidth|textwidth|columnwidth|hsize)$"));
static LENGTH: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^(-?\d*\.?\d+)\s*(mm|cm|in|pt|bp|em|ex)$"));
static LENGTH_MM: LazyLock<Regex> = LazyLock::new(|| regex(r"^(-?\d*\.?\d+)\s*(mm|cm|in|pt|bp)$"));

/// A TeX length as Typst writes it: 25mm, 1.5cm, 12pt, 2em; `\textwidth` and `\linewidth` as a
/// share; `\fill` as 1fr.
pub(crate) fn typst_length(text: &str) -> Option<String> {
    let t = text.trim();
    if FILL.is_match(t) {
        return Some("1fr".into());
    }
    if let Some(m) = SHARE.captures(t) {
        let n: f64 = if m[1].is_empty() {
            1.0
        } else {
            m[1].parse().unwrap_or(f64::NAN)
        };
        return Some(format!(
            "{}%",
            crate::js::number(crate::js::round(n * 100.0))
        ));
    }
    let m = LENGTH.captures(t)?;
    let n: f64 = m[1].parse().ok()?;
    let number = crate::js::number(n);
    Some(match &m[2] {
        "ex" => format!("{}em", fixed(n / 2.0, 3)),
        "bp" => format!("{number}pt"),
        unit => format!("{number}{unit}"),
    })
}

/// A TeX length in millimetres, or None.
pub(crate) fn length_mm(text: &str) -> Option<f64> {
    let m = LENGTH_MM.captures(text.trim())?;
    let n: f64 = m[1].parse().ok()?;
    let per = BTreeMap::from([
        ("mm", 1.0),
        ("cm", 10.0),
        ("in", 25.4),
        ("pt", 25.4 / 72.27),
        ("bp", 25.4 / 72.0),
    ]);
    Some(n * per.get(&m[2])?)
}

/// Plain text for a TeX argument, keeping every character literal.
pub(crate) fn escape_tex_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '{' | '}' | '$' | '&' | '%' | '#' | '_' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2.8's convert.test.js: 'LaTeX reading: arguments, nested environments and where the maths is'
    #[test]
    fn arguments_nested_environments_and_maths() {
        let args = command_args("[t]{0.48\\linewidth} x", 0, "om").unwrap();
        assert_eq!(
            args.args,
            vec![Some("t".to_owned()), Some("0.48\\linewidth".to_owned())]
        );
        assert_eq!(
            command_args("[t] x", 0, "om"),
            None,
            "a missing {{argument}}"
        );
        let text = "a \\begin{figure}x \\begin{figure}y\\end{figure}\\end{figure} b \\begin{table}t\\end{table}";
        let found: Vec<(String, String)> = environments(text, &["figure", "table"])
            .into_iter()
            .map(|e| (e.name, e.body))
            .collect();
        assert_eq!(
            found,
            vec![
                ("figure".into(), "x \\begin{figure}y\\end{figure}".into()),
                ("table".into(), "t".into())
            ]
        );
        let maths = "x $a$ and \\[b\\] then \\begin{align*}c\\end{align*} \\$5";
        let spans: Vec<&str> = math_spans(maths)
            .iter()
            .map(|&(s, e)| &maths[s..e])
            .collect();
        assert_eq!(
            spans,
            vec!["$a$", "\\[b\\]", "\\begin{align*}c\\end{align*}"]
        );
    }

    #[test]
    fn comments_lengths_and_options() {
        assert_eq!(mask_comments("a % b\nc \\% d"), "a    \nc \\% d");
        assert_eq!(without_comments("a % b\r\nc \\% d"), "a \r\nc \\% d");
        for literal in [
            "\\url{a%20b}",
            "\\href{a%20b}{c}",
            "\\verb|50%|",
            "\\lstinline[language=C]{a%b}",
            "\\begin{verbatim}\n5 % 3\n\\end{verbatim}",
        ] {
            let text = format!("% \\url{{\n{literal} x % y");
            assert_eq!(without_comments(&text), format!("\n{literal} x "));
            assert_eq!(literals(&text).len(), 1, "{literal}");
        }
        assert_eq!(typst_length("0.5\\linewidth").as_deref(), Some("50%"));
        assert_eq!(typst_length("\\textwidth").as_deref(), Some("100%"));
        assert_eq!(typst_length("3ex").as_deref(), Some("1.5em"));
        assert_eq!(typst_length("12bp").as_deref(), Some("12pt"));
        assert_eq!(typst_length("\\fill").as_deref(), Some("1fr"));
        assert_eq!(typst_length("wide"), None);
        assert!((length_mm("1in").unwrap() - 25.4).abs() < 1e-9);
        let kv = key_values("margin=25mm, hidelinks, pdftitle={A, B}");
        assert_eq!(kv.get("margin"), Some("25mm"));
        assert_eq!(kv.get("hidelinks"), Some(""));
        assert_eq!(kv.get("pdftitle"), Some("A, B"));
        assert_eq!(
            escape_tex_text("50% {x} \\y"),
            "50\\% \\{x\\} \\textbackslash{}y"
        );
        assert_eq!(line_at("a\nb\nc", 2), 2);
    }
}
