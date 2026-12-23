//! The Typst side: `#bibliography(…)` and `#set bibliography(…)` calls outside comments, and their `style:`.

use std::ops::Range;

use super::{BibSetup, CitationStandard, Switched, apply};
use spectrum_core::notice_fill;
use spectrum_core::notices::references::Key as K;

/// Typst's own default when a bibliography names no style.
const DEFAULT_STYLE: &str = "ieee";

/// The text with comments blanked (strings kept: a URL in one isn't a comment).
fn mask(text: &str) -> Vec<u8> {
    let b = text.as_bytes();
    let mut out = b.to_vec();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' && b[i] != b'\n' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
            }
            // a link's `https://` in markup isn't a comment
            b'/' if b.get(i + 1) == Some(&b'/') && (i == 0 || b[i - 1] != b':') => {
                while i < b.len() && b[i] != b'\n' {
                    out[i] = b' ';
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                while i < b.len() && !(b[i] == b'*' && b.get(i + 1) == Some(&b'/')) {
                    if b[i] != b'\n' {
                        out[i] = b' ';
                    }
                    i += 1;
                }
                out[i.min(b.len())..(i + 2).min(b.len())].fill(b' ');
                i += 2;
            }
            _ => i += 1,
        }
    }
    out
}

/// A `bibliography(…)` call: whether it's a set rule, its arguments' ranges and where `)` is.
struct Call {
    set: bool,
    args: Vec<Range<usize>>,
    close: usize,
}

fn ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')
}

fn calls(m: &[u8]) -> Vec<Call> {
    let needle = b"bibliography(";
    let mut out = Vec::new();
    let mut i = 0;
    while i + needle.len() <= m.len() {
        if &m[i..i + needle.len()] != needle || (i > 0 && ident(m[i - 1])) {
            i += 1;
            continue;
        }
        let before = String::from_utf8_lossy(&m[..i]);
        let set = before.trim_end().ends_with("set");
        let open = i + needle.len() - 1;
        let (mut depth, mut j, mut start) = (0i32, open, open + 1);
        let mut args = Vec::new();
        let mut close = None;
        while j < m.len() {
            match m[j] {
                b'"' => {
                    j += 1;
                    while j < m.len() && m[j] != b'"' {
                        j += if m[j] == b'\\' { 2 } else { 1 };
                    }
                }
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        args.push(start..j);
                        close = Some(j);
                        break;
                    }
                }
                b',' if depth == 1 => {
                    args.push(start..j);
                    start = j + 1;
                }
                _ => {}
            }
            j += 1;
        }
        if let Some(close) = close {
            args.retain(|r| m[r.clone()].iter().any(|c| !c.is_ascii_whitespace()));
            out.push(Call { set, args, close });
            i = close;
        } else {
            i += 1;
        }
    }
    out
}

/// The value's range of a `style: …` argument.
fn style_value(text: &str, arg: &Range<usize>) -> Option<Range<usize>> {
    let a = &text[arg.clone()];
    let lead = a.len() - a.trim_start().len();
    let rest = a.trim_start().strip_prefix("style")?;
    let rest_trim = rest.trim_start();
    let after = rest_trim.strip_prefix(':')?;
    let value_start = arg.start + lead + "style".len() + (rest.len() - rest_trim.len()) + 1;
    let pad = after.len() - after.trim_start().len();
    let value = after.trim();
    let start = value_start + pad;
    Some(start..start + value.len())
}

fn quoted(s: &str) -> Vec<String> {
    s.split('"').skip(1).step_by(2).map(str::to_owned).collect()
}

pub(super) fn detect(text: &str) -> BibSetup {
    let m = mask(text);
    let found = calls(&m);
    if found.is_empty() {
        return BibSetup::default();
    }
    let style = found
        .iter()
        .flat_map(|c| c.args.iter())
        .find_map(|a| style_value(text, a))
        .map_or_else(
            || DEFAULT_STYLE.to_owned(),
            |r| text[r].trim_matches('"').to_owned(),
        );
    let bib_files = found
        .iter()
        .find(|c| !c.set)
        .and_then(|c| c.args.first())
        .filter(|a| style_value(text, a).is_none())
        .map(|a| quoted(&text[a.clone()]))
        .unwrap_or_default();
    BibSetup {
        standard: CitationStandard::from_typst(&style),
        style,
        biblatex: None,
        bib_files,
    }
}

pub(super) fn switch(text: &str, to: CitationStandard, bibs: &[String]) -> Switched {
    let m = mask(text);
    let found = calls(&m);
    let value = format!("\"{}\"", to.typst_style());
    let mut edits: Vec<(Range<usize>, String)> = found
        .iter()
        .flat_map(|c| c.args.iter())
        .filter_map(|a| style_value(text, a))
        .map(|r| (r, value.clone()))
        .collect();
    if edits.is_empty() {
        if let Some(call) = found.iter().find(|c| !c.set).or(found.first()) {
            let before = text[..call.close].trim_end();
            let sep = if before.ends_with(',') || before.ends_with('(') {
                " "
            } else {
                ", "
            };
            let at = before.len();
            edits.push((at..at, format!("{sep}style: {value}")));
        } else {
            let files: Vec<String> = if bibs.is_empty() {
                vec!["references.bib".into()]
            } else {
                bibs.to_vec()
            };
            let path = if files.len() == 1 {
                format!("\"{}\"", files[0])
            } else {
                format!(
                    "({})",
                    files
                        .iter()
                        .map(|f| format!("\"{f}\""))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            let lead = if text.is_empty() || text.ends_with("\n\n") {
                ""
            } else if text.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
            edits.push((
                text.len()..text.len(),
                format!("{lead}#bibliography({path}, style: {value})\n"),
            ));
        }
    }
    let new = apply(text, edits);
    let way = notice_fill(K::SwitchTypst, &[("style", &value)]);
    let summary = super::summary(new != text, to, &way, Vec::new());
    Switched { text: new, summary }
}
