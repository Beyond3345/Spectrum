//! pandoc's `\texttt` for code in a sentence as the LaTeX style writes it, `\lstinline|…|`, or as
//! the LaTeX it came from, where `\lstinline` works: in a paragraph, not in a command's argument
//! (a caption, a footnote) or a table, which read their text before listings can.

use std::sync::LazyLock;

use regex::Regex;

use super::jsre::re;
use super::state::Ctx;
use crate::latex_read::{brace_arg, environments};

static CODE_PART: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\\(?:textbackslash|textasciitilde|textless|textgreater|textbar|textquotesingle|textasciigrave)\{\}|\\\^\{\}|\\/|\\([{}$%&#_ ])|\\[A-Za-z]+|\\.|[^\\]",
    )
});

/// pandoc's escapes in `\texttt`, and the characters they stand for.
fn code_escape(escape: &str) -> Option<&'static str> {
    Some(match escape {
        "\\textbackslash{}" => "\\",
        "\\textasciitilde{}" => "~",
        "\\^{}" => "^",
        "\\textless{}" => "<",
        "\\textgreater{}" => ">",
        "\\textbar{}" => "|",
        "\\textquotesingle{}" => "'",
        "\\textasciigrave{}" => "`",
        "\\/" => "",
        _ => return None,
    })
}

/// The text of pandoc's `\texttt{…}` argument, or None for anything but its escapes.
fn code_text(arg: &str) -> Option<String> {
    let mut out = String::new();
    for m in CODE_PART.captures_iter(arg) {
        let whole = &m[0];
        if let Some(escaped) = m.get(1) {
            out.push_str(escaped.as_str());
        } else if let Some(character) = code_escape(whole) {
            out.push_str(character);
        } else if whole.starts_with('\\') {
            return None;
        } else {
            out.push_str(whole);
        }
    }
    Some(out)
}

/// The LaTeX with each `\texttt` of code in a paragraph as `\lstinline`, or as the record of the
/// LaTeX it came from has it.
pub(super) fn inline_code(latex: &str, ctx: &mut Ctx) -> String {
    const TEXTTT: &str = "\\texttt";
    let skip: Vec<(usize, usize)> = environments(
        latex,
        &[
            "tabular",
            "tabularx",
            "xltabular",
            "tabular*",
            "lstlisting",
            "verbatim",
        ],
    )
    .iter()
    .map(|e| (e.start, e.end))
    .collect();
    let mut out = String::with_capacity(latex.len());
    let mut depth = 0usize;
    let mut chars = latex.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if ch == '\\'
            && depth == 0
            && latex[i..].starts_with("\\texttt{")
            && !skip.iter().any(|&(s, e)| i >= s && i < e)
            && let Some(arg) = brace_arg(latex, i + TEXTTT.len())
            && let Some(code) = code_text(&arg.arg)
            && let Some(mark) = "|!+@=".chars().find(|c| !code.contains(*c))
            && !code.contains('\n')
            // listings reads plain ASCII only under pdfLaTeX, and \texttt any letter
            && (code.is_ascii() || ctx.inline_code.contains_key(&code))
        {
            let written = ctx
                .inline_code
                .get(&code)
                .cloned()
                .unwrap_or_else(|| format!("\\lstinline{mark}{code}{mark}"));
            if written.starts_with("\\lstinline") {
                ctx.used.add("code");
            }
            out.push_str(&written);
            while chars.next_if(|&(k, _)| k < arg.end).is_some() {}
            continue;
        }
        out.push(ch);
        match ch {
            '\\' => {
                if let Some((_, escaped)) = chars.next() {
                    out.push(escaped);
                }
            }
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            '\n' if chars.peek().is_some_and(|&(_, c)| c == '\n') => depth = 0,
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texttt_in_a_paragraph_becomes_lstinline() {
        let mut ctx = Ctx::default();
        ctx.inline_code
            .insert("x = 1".to_owned(), "\\verb!x = 1!".to_owned());
        let out = inline_code(
            "Run \\texttt{a\\_b|c} or \\texttt{x = 1}, not \\emph{\\texttt{d}} or \\texttt{\\emph{e}}.",
            &mut ctx,
        );
        assert_eq!(
            out,
            "Run \\lstinline!a_b|c! or \\verb!x = 1!, not \\emph{\\texttt{d}} or \\texttt{\\emph{e}}."
        );
        assert!(ctx.used.has("code"));
        assert_eq!(
            code_text("a\\textbackslash{}b\\/\\$").as_deref(),
            Some("a\\b$")
        );
    }
}
