//! What the maths preview and Preview this figure show: the maths the cursor is in (2.8's
//! `mathsAt`) and the picture, table, float or display maths around it (2.8's `figureAt`).
//! Pure: no GPUI. Offsets are UTF-8 bytes.

use std::ops::Range;

use crate::tex_context::{math_opening, tex_context};

/// The maths at the cursor: its span with the delimiters, and the TeX to render.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MathsSpan {
    pub range: Range<usize>,
    pub tex: String,
    pub display: bool,
}

/// A piece of a LaTeX file to compile alone with the document's preamble.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FigurePiece {
    pub piece: String,
    /// The environment's name, or `selection`.
    pub name: String,
}

/// How far a closer is looked for, and back for a Markdown paragraph's start.
const REACH: usize = 20_000;

/// The text without `%` comments (an escaped `\%` stays).
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                out.push(c);
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            '%' => {
                for next in chars.by_ref() {
                    if next == '\n' || next == '\r' {
                        out.push(next);
                        break;
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// What `KaTeX` couldn't take and the picture is the same without: `\label{…}`, `\nonumber`, `\notag`.
fn drop_labels(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let name_len = after.bytes().take_while(u8::is_ascii_alphabetic).count();
        let name = &after[..name_len];
        let tail = &after[name_len..];
        if name == "label" {
            let arg = tail.trim_start();
            if let Some(body) = arg.strip_prefix('{')
                && let Some(end) = body.find(['{', '}'])
                && body.as_bytes()[end] == b'}'
            {
                rest = &body[end + 1..];
                continue;
            }
        } else if name == "nonumber" || name == "notag" {
            rest = tail;
            continue;
        }
        out.push('\\');
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Where `closer` next comes at or after `from`, not escaped, and not past a blank line for `$`.
fn closer_at(text: &str, closer: &str, from: usize) -> Option<usize> {
    let end = (from + REACH).min(text.len());
    let mut search = from;
    while let Some(n) = text.get(search..)?.find(closer) {
        let i = search + n;
        if i >= end {
            return None;
        }
        if closer == "$" && has_blank_line(&text[from..i]) {
            return None;
        }
        let slashes = text[..i].bytes().rev().take_while(|b| *b == b'\\').count();
        if slashes % 2 == 0 {
            return Some(i);
        }
        search = i + 1;
    }
    None
}

/// `\n[ \t]*\r?\n` somewhere in the text.
fn has_blank_line(text: &str) -> bool {
    text.split('\n')
        .skip(1)
        .collect::<Vec<_>>()
        .split_last()
        .is_some_and(|(_, inner)| {
            inner
                .iter()
                .any(|l| l.trim_matches([' ', '\t', '\r']).is_empty())
        })
}

/// Where a Markdown paragraph starts before `pos` (pandoc's maths never crosses a blank line).
pub fn paragraph_start(text: &str, pos: usize) -> usize {
    let mut from = pos.saturating_sub(REACH);
    while !text.is_char_boundary(from) {
        from -= 1;
    }
    let mut start = from;
    let bytes = text.as_bytes();
    for (i, b) in text[from..pos].bytes().enumerate() {
        if b != b'\n' {
            continue;
        }
        let rest = &bytes[from + i + 1..pos];
        let spaces = rest
            .iter()
            .take_while(|b| **b == b' ' || **b == b'\t' || **b == b'\r')
            .count();
        if rest.get(spaces) == Some(&b'\n') {
            start = from + i + 1 + spaces + 1;
        }
    }
    start
}

/// The maths at `pos` in LaTeX source (or a Markdown paragraph's, from `start`): an environment
/// as `\begin…\end` (equation and displaymath as their body; numbered ones starred), without
/// labels and comments. `None` outside maths, with no closer yet, or with nothing in it.
pub fn maths_at(text: &str, pos: usize, start: usize) -> Option<MathsSpan> {
    let open = math_opening(&text[start..], pos - start)?;
    let from = start + open.from;
    let env = !matches!(open.open.as_str(), "$" | "$$" | "\\(" | "\\[");
    let closer = if env {
        format!("\\end{{{}}}", open.open)
    } else {
        match open.open.as_str() {
            "\\(" => "\\)".to_owned(),
            "\\[" => "\\]".to_owned(),
            other => other.to_owned(),
        }
    };
    let end = closer_at(text, &closer, pos)?;
    let body = drop_labels(&without_comments(&text[from..end]));
    if body.trim().is_empty() {
        return None;
    }
    let plain = matches!(
        open.open.as_str(),
        "equation" | "equation*" | "displaymath" | "math"
    );
    let name = if matches!(
        open.open.as_str(),
        "align" | "alignat" | "gather" | "multline" | "flalign"
    ) {
        format!("{}*", open.open)
    } else {
        open.open.clone()
    };
    let tex = if env && !plain {
        format!("\\begin{{{name}}}{body}\\end{{{name}}}")
    } else {
        body
    };
    let opener = if env {
        format!("\\begin{{{}}}", open.open).len()
    } else {
        open.open.len()
    };
    Some(MathsSpan {
        range: from - opener..end + closer.len(),
        tex,
        display: if env {
            open.open != "math"
        } else {
            open.open == "$$" || open.open == "\\["
        },
    })
}

fn is_picture(name: &str) -> bool {
    let base = name.strip_suffix('*').unwrap_or(name);
    matches!(
        name,
        "tikzpicture"
            | "circuitikz"
            | "pgfpicture"
            | "tikzcd"
            | "tabularx"
            | "tabulary"
            | "tblr"
            | "longtblr"
    ) || matches!(
        base,
        "tabular"
            | "figure"
            | "table"
            | "equation"
            | "align"
            | "gather"
            | "multline"
            | "flalign"
            | "alignat"
    )
}

/// The piece Preview this figure compiles: the selection, else the innermost picture, table,
/// float or display maths open at the cursor, from its `\begin` to its `\end`. A float is its
/// body with `\@captype` set, so its `\caption` works outside it.
pub fn figure_at(text: &str, selection: Range<usize>) -> Option<FigurePiece> {
    if !selection.is_empty() {
        let piece = &text[selection];
        return (!piece.trim().is_empty()).then(|| FigurePiece {
            piece: piece.to_owned(),
            name: "selection".into(),
        });
    }
    let from = selection.start;
    let envs = tex_context(text, from).open_envs;
    for name in envs.iter().rev().filter(|n| is_picture(n)) {
        let begin = format!("\\begin{{{name}}}");
        let end = format!("\\end{{{name}}}");
        // the one still open at the cursor: a stack of its \begins, each \end taking one off
        let mut open = Vec::new();
        let mut events: Vec<(usize, bool)> = text[..from]
            .match_indices(&begin)
            .map(|(at, _)| (at, true))
            .chain(text[..from].match_indices(&end).map(|(at, _)| (at, false)))
            .collect();
        events.sort_unstable();
        for (at, is_begin) in events {
            if is_begin {
                open.push(at);
            } else {
                open.pop();
            }
        }
        let Some(start) = open.pop() else {
            continue;
        };
        // its \end, past any of the same name inside it
        let (mut depth, mut at) = (0, start);
        loop {
            let next_begin = text[at + 1..].find(&begin).map(|n| at + 1 + n);
            let next_end = text[at + 1..].find(&end).map(|n| at + 1 + n)?;
            match next_begin {
                Some(b) if b < next_end => {
                    depth += 1;
                    at = b;
                }
                _ if depth > 0 => {
                    depth -= 1;
                    at = next_end;
                }
                _ => {
                    at = next_end;
                    break;
                }
            }
        }
        let base = name.strip_suffix('*').unwrap_or(name);
        if base != "figure" && base != "table" {
            return Some(FigurePiece {
                piece: text[start..at + end.len()].to_owned(),
                name: name.clone(),
            });
        }
        // the body without the placement ([htbp])
        let body = &text[start + begin.len()..at];
        let trimmed = body.trim_start();
        let body = trimmed
            .strip_prefix('[')
            .and_then(|s| s.find(']').map(|n| &s[n + 1..]))
            .unwrap_or(body);
        return Some(FigurePiece {
            piece: format!("\\makeatletter\\def\\@captype{{{base}}}\\makeatother\n{body}"),
            name: name.clone(),
        });
    }
    None
}

#[cfg(test)]
// a list of one range is what these compare against
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    fn at(text: &str) -> Option<(String, bool, String)> {
        let pos = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        maths_at(&text, pos, 0).map(|s| (s.tex, s.display, text[s.range].to_owned()))
    }
    fn tex(text: &str) -> Option<String> {
        at(text).map(|t| t.0)
    }

    #[test]
    fn the_maths_at_the_cursor() {
        assert_eq!(
            at("Let $x^|2$ be"),
            Some(("x^2".into(), false, "$x^2$".into()))
        );
        assert_eq!(
            at("Let \\(a|+b\\) be"),
            Some(("a+b".into(), false, "\\(a+b\\)".into()))
        );
        assert_eq!(
            at("$$\\frac{1}{|2}$$"),
            Some(("\\frac{1}{2}".into(), true, "$$\\frac{1}{2}$$".into()))
        );
        assert_eq!(
            at("\\[ x |= 1 \\]"),
            Some((" x = 1 ".into(), true, "\\[ x = 1 \\]".into()))
        );
        assert_eq!(
            tex("\\begin{align}\n  a &= b \\label{eq:a}\\\\\n  c &|= d % note\n\\end{align}"),
            Some("\\begin{align*}\n  a &= b \\\\\n  c &= d \n\\end{align*}".into())
        );
        assert_eq!(
            tex("\\begin{equation}\n  E |= mc^2\n\\end{equation}"),
            Some("\n  E = mc^2\n".into())
        );
        assert_eq!(
            tex("\\begin{alignat}{2} a |&= b \\end{alignat}"),
            Some("\\begin{alignat*}{2} a &= b \\end{alignat*}".into())
        );
        assert_eq!(at("Text |here $x$"), None);
        assert_eq!(at("$x + |"), None, "no closer yet");
        assert_eq!(at("$x + |\n\nlater $y$"), None, "not past a blank line");
        assert_eq!(at("$|$"), None, "nothing in it");
        assert_eq!(at("$\\text{a |b}$"), None);
        assert_eq!(tex("$a \\$ |b$"), Some("a \\$ b".into()));
        assert_eq!(at("\\newcommand{\\x}{$a|$}"), None);
        let md = "Para.\n\nLet $x$ and $y$ be";
        let pos = "Para.\n\nLet $x$ and $".len() + 1;
        assert_eq!(paragraph_start(md, pos), "Para.\n\n".len());
        assert_eq!(
            maths_at(md, pos, paragraph_start(md, pos)).unwrap().tex,
            "y"
        );
    }

    #[test]
    fn the_figure_at_the_cursor() {
        let fig = |text: &str| {
            let pos = text.find('|').unwrap();
            figure_at(&text.replacen('|', "", 1), pos..pos)
        };
        let tikz = "\\begin{tikzpicture}\n  \\draw (0,0) -- (1,1);\n\\end{tikzpicture}";
        let doc = format!(
            "\\begin{{document}}\nText.\n\\begin{{figure}}[htbp]\n  \\centering\n  {tikz}\n  \\caption{{A line}}\n\\end{{figure}}\n\\end{{document}}"
        );
        let piece = fig(&doc.replace("(1,1)", "(1,|1)")).unwrap();
        assert_eq!(
            (piece.piece.as_str(), piece.name.as_str()),
            (tikz, "tikzpicture")
        );
        let float = fig(&doc.replace("\\caption{A", "\\caption{|A")).unwrap();
        assert_eq!(
            float.piece,
            format!(
                "\\makeatletter\\def\\@captype{{figure}}\\makeatother\n\n  \\centering\n  {tikz}\n  \\caption{{A line}}\n"
            )
        );
        assert_eq!(fig(&doc.replace("Text.", "Te|xt.")), None);
        assert_eq!(
            fig("\\begin{align*}\n a &= |b\n\\end{align*}")
                .unwrap()
                .name,
            "align*"
        );
        let nested = "\\begin{tabular}{l}\\begin{tabular}{l}x\\end{tabular} |y\\end{tabular}";
        assert_eq!(fig(nested).unwrap().piece, nested.replacen('|', "", 1));
        assert_eq!(fig("\\begin{tikzpicture} \\draw |(0,0);"), None);
        assert_eq!(figure_at("one two three", 4..7).unwrap().piece, "two");
        assert_eq!(figure_at("one   three", 3..6), None);
    }

    #[test]
    fn crlf_blank_line_stops_inline_maths_and_splits_markdown_paragraphs() {
        let crlf = "Price is $10\r\n\r\nAnother $20 here.";
        let pos = crlf.find("10").unwrap();
        assert_eq!(
            maths_at(crlf, pos, 0),
            None,
            "a CRLF blank line must stop inline $ maths just like LF does"
        );

        let md_crlf = "First paragraph.\r\n\r\nSecond $x + y$ paragraph.";
        let md_pos = md_crlf.find("x + y").unwrap();
        let expected_start = md_crlf.find("Second").unwrap();
        assert_eq!(
            paragraph_start(md_crlf, md_pos),
            expected_start,
            "paragraph_start must recognise CRLF blank lines on Windows"
        );
    }

    #[test]
    fn maths_at_handles_cjk_and_emoji_around_delimiters() {
        let text = "中文 🚀 $a^2 + b^2 = c^2$ 粵拼";
        let pos = text.find("b^2").unwrap();
        let span = maths_at(text, pos, 0).unwrap();
        assert_eq!(span.tex, "a^2 + b^2 = c^2");
        assert!(!span.display);
    }
}
