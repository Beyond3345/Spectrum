//! LaTeX back together: pandoc's text with the pieces taken out, each block in its token's place
//! and each inline token's LaTeX in its place.

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::inline_code::inline_code;
use super::jsre::re;
use super::regions::region;
use super::state::{Ctx, Kind, State, typst_path};
use crate::floats::graphics_path;
use crate::js::{is_space, trim};

/// One file's LaTeX being put together: pandoc's pieces, by number, with the file's pre-pass and
/// the conversion.
pub(super) struct Assembler<'a> {
    pub pieces: Vec<Option<String>>,
    pub st: &'a State,
    pub ctx: &'a mut Ctx,
}

static PICTURE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(\\includegraphics\[[^\]]*keepaspectratio\])\{([^{}]+)\}"));
static ESCAPED: LazyLock<Regex> = LazyLock::new(|| re(r"\\([%#&_$])"));

const START: &str = "SPXPIECESTART";
const END: &str = "SPXPIECEEND";

/// Where a piece that starts at `at` (a line's start) ends: its number, its body's span and the
/// index past its end marker; None when none starts there.
fn piece_at(latex: &str, at: usize) -> Option<(usize, (usize, usize), usize)> {
    let rest = latex[at..].strip_prefix(START)?;
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 || !rest[digits..].starts_with('\n') {
        return None;
    }
    let number = &rest[..digits];
    let body = at + START.len() + digits + 1;
    let marker = format!("{END}{number}");
    // the end marker on a line of its own, with the space after it up to its last line break
    let mut from = body;
    loop {
        let found = latex[from..].find(&marker)? + from;
        from = found + 1;
        if found > 0 && latex.as_bytes()[found - 1] != b'\n' {
            continue;
        }
        let after = found + marker.len();
        let space = latex[after..]
            .find(|c: char| !is_space(c))
            .map_or(latex.len(), |n| after + n);
        let end = if space == latex.len() {
            space
        } else if let Some(line) = latex[after..space].rfind('\n') {
            after + line + 1
        } else {
            continue;
        };
        return Some((number.parse().ok()?, (body, found), end));
    }
}

/// The held pieces in pandoc's LaTeX, by number, and the text without them.
fn take_pieces(latex: &str) -> (Vec<Option<String>>, String) {
    let mut pieces: Vec<Option<String>> = Vec::new();
    let mut text = String::with_capacity(latex.len());
    let mut last = 0;
    let mut at = 0;
    while let Some(found) = latex[at..].find(START).map(|n| at + n) {
        at = found + 1;
        if found > 0 && latex.as_bytes()[found - 1] != b'\n' {
            continue;
        }
        let Some((number, (from, to), end)) = piece_at(latex, found) else {
            continue;
        };
        if pieces.len() <= number {
            pieces.resize(number + 1, None);
        }
        pieces[number] = Some(trim(&latex[from..to]).to_owned());
        text.push_str(&latex[last..found]);
        last = end;
        at = end;
    }
    text.push_str(&latex[last..]);
    (pieces, text)
}

static ENDS_WORD: LazyLock<Regex> = LazyLock::new(|| re(r"\\[A-Za-z]+$"));
static TEXT_SPACES: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\text\{\s+([^{}]*?)\s*\}|\\text\{([^{}]*?)\s+\}"));
static LEFT_DOT: LazyLock<Regex> = LazyLock::new(|| re(r"\\left\.\s*\\left"));
static RIGHT_DOT: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\right(\\?[)\]}|]|\\rbrack|\\rangle)\s*\\right\."));
static ITEM_ALONE: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^(\s*)\\item(\[[^\]]*\])?\n[ \t]*"));
static ITEM: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^\\item\b"));
static URL_END: LazyLock<Regex> = LazyLock::new(|| re(r"\\url\{([^}]*?)([.,;:])\}"));

/// A list item's text on its `\item` line: `\item` alone on a line takes the line after it.
fn items_on_their_lines(latex: &str) -> String {
    let mut out = String::with_capacity(latex.len());
    let mut last = 0;
    let mut at = 0;
    while at <= latex.len()
        && let Some(m) = ITEM_ALONE.captures_at(latex, at)
    {
        let whole = m.get(0).map_or(0..0, |w| w.range());
        // only before text: a blank line after \item leaves it as it is
        if latex[whole.end..].chars().next().is_none_or(is_space) {
            at = whole.start + 1;
            while !latex.is_char_boundary(at) {
                at += 1;
            }
            continue;
        }
        out.push_str(&latex[last..whole.start]);
        out.push_str(&m[1]);
        out.push_str("\\item");
        out.push_str(m.get(2).map_or("", |g| g.as_str()));
        out.push(' ');
        last = whole.end;
        at = whole.end.max(whole.start + 1);
    }
    out.push_str(&latex[last..]);
    out
}

/// pandoc's LaTeX, tidied: its maths' `\text{ x }` spaces, ≔, list items on their `\item` line.
fn tidy(latex: &str) -> String {
    let out = TEXT_SPACES.replace_all(latex, |m: &Captures<'_>| {
        format!(
            "\\text{{{}}}",
            m.get(1).or(m.get(2)).map_or("", |g| g.as_str())
        )
    });
    let out = out.replace('≔', "\\coloneqq ");
    // Typst's lr(…, size: #120%), which pandoc writes as \left. \left( … \right) \right.
    let out = LEFT_DOT.replace_all(&out, "\\bigl");
    let out = RIGHT_DOT.replace_all(&out, |m: &Captures<'_>| format!("\\bigr{}", &m[1]));
    let out = out.replace('≕', "\\eqqcolon ");
    // a picture of no size outside a figure, as wide as one in a figure
    let out = out.replace(
        "\\pandocbounded{\\includegraphics[keepaspectratio]",
        "{\\includegraphics[width=0.75\\linewidth]",
    );
    let out = items_on_their_lines(&out);
    let out = ITEM.replace_all(&out, "  \\item");
    URL_END
        .replace_all(&out, |m: &Captures<'_>| {
            format!("\\url{{{}}}{}", &m[1], &m[2])
        })
        .into_owned()
}

static BLOCK_TOKEN: LazyLock<Regex> = LazyLock::new(|| re(r"SPXB(\d+)X"));
static INLINE_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\(?:text|mathrm)\{\s*SPXI(\d+)X\s*\}(?:\\ )?|\\ SPXI(\d+)X|SPXI(\d+)X"));
static ANY_INLINE: LazyLock<Regex> = LazyLock::new(|| re(r"SPXI\d+X"));
static CALL_MATHS: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\Call\{([^{}]*)\}\{\\\(([\s\S]*?)\\\)\}"));
static COMMENT_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| re(r"([^\n]*?)[ \t]*SPXC(\d+)X[ \t]*([^\n]*)"));
static PAGE_AFTER_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?m)((?:\\end\{titlepage\}|^SPXV\d+X)\n(?:[ \t]*(?:%[^\n]*)?\n)*)[ \t]*\\clearpage\n")
});
static PAGES: LazyLock<Regex> = LazyLock::new(|| re(r"\\clearpage(?:\s*\\clearpage)+"));
static LINE_END_SPACE: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)[ \t]+$"));
static BLANK_LINES: LazyLock<Regex> = LazyLock::new(|| re(r"\n{3,}"));

impl Assembler<'_> {
    /// A piece's LaTeX, its own blocks in their places; empty for none.
    pub(super) fn piece_text(&mut self, n: Option<usize>) -> String {
        let piece = n
            .and_then(|n| self.pieces.get(n).cloned().flatten())
            .unwrap_or_default();
        self.resolve(&piece)
    }

    /// Text with each block's token swapped for the block as LaTeX.
    fn resolve(&mut self, source: &str) -> String {
        let mut out = String::with_capacity(source.len());
        let mut last = 0;
        for m in BLOCK_TOKEN.captures_iter(source) {
            let whole = m.get(0).map_or(0..0, |w| w.range());
            let Some(record) = m[1]
                .parse::<usize>()
                .ok()
                .and_then(|n| self.st.blocks.get(n))
            else {
                continue;
            };
            let rendered = self.render_block(record);
            let marked = region(record, rendered, self.st, self.ctx);
            let code = matches!(record.kind, Kind::Listing { .. });
            out.push_str(&source[last..whole.start]);
            // a listing starts and ends on lines of its own: LaTeX drops what follows it on one
            if code && !out.trim_end_matches([' ', '\t']).ends_with('\n') && !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&self.resolve(&marked));
            last = whole.end;
            if code
                && !source[last..]
                    .trim_start_matches([' ', '\t'])
                    .starts_with('\n')
            {
                out.push('\n');
            }
        }
        out.push_str(&source[last..]);
        out
    }

    /// Text with each inline token's LaTeX in its place, tokens inside tokens too.
    fn inlines(&self, latex: &str) -> String {
        let mut out = latex.to_owned();
        for _ in 0..3 {
            if !ANY_INLINE.is_match(&out) {
                break;
            }
            out = INLINE_TOKEN
                .replace_all(&out, |m: &Captures<'_>| {
                    let n = m.get(1).or(m.get(2)).or(m.get(3));
                    let mut latex = n
                        .and_then(|n| n.as_str().parse::<usize>().ok())
                        .and_then(|n| self.st.inlines.get(n).cloned())
                        .unwrap_or_else(|| "undefined".to_owned());
                    // a letter after a command would be read as more of its name
                    let next = m.get(0).and_then(|whole| out[whole.end()..].chars().next());
                    if next.is_some_and(|c| c.is_ascii_alphabetic()) && ENDS_WORD.is_match(&latex) {
                        latex.push_str("{}");
                    }
                    latex
                })
                .into_owned();
        }
        out
    }
}

/// The file's LaTeX: pandoc's text with the pieces taken out, each block in its token's place,
/// each inline token's LaTeX in its place.
pub(crate) fn assemble_latex(latex: &str, st: &State, ctx: &mut Ctx) -> String {
    // pandoc's pictures, those of no figure: named from the project's folder, and without the
    // escapes of text, which \includegraphics can't read
    let latex = PICTURE.replace_all(latex, |m: &Captures<'_>| {
        let path = typst_path(&ESCAPED.replace_all(&m[2], "$1"), &st.file);
        format!("{}{{{}}}", &m[1], graphics_path(&path))
    });
    let (pieces, text) = take_pieces(&tidy(&latex));
    let mut a = Assembler { pieces, st, ctx };
    // the title block's text, which \maketitle and the preamble print
    if let Some(title) = st.title_piece {
        let title = a.piece_text(Some(title));
        a.ctx.title_latex = Some(title);
    }
    let edge = |edge: Option<(char, usize)>, a: &mut Assembler<'_>| {
        let (side, piece) = edge?;
        let text = a.piece_text(Some(piece));
        Some((side, a.inlines(&text).replace('\n', " ")))
    };
    if st.header_piece.is_some() || st.footer_piece.is_some() {
        a.ctx.header_latex = edge(st.header_piece, &mut a);
        a.ctx.footer_latex = edge(st.footer_piece, &mut a);
    }
    let out = a.resolve(&text);
    let out = a.inlines(&out);
    a.ctx.title_latex = a.ctx.title_latex.as_deref().map(|text| a.inlines(text));
    a.ctx.author_latex = a.ctx.author_latex.as_deref().map(|text| a.inlines(text));
    a.ctx.date_latex = a.ctx.date_latex.as_deref().map(|text| a.inlines(text));
    // \Call's arguments go through \ifthenelse, which takes $…$ but not \(…\)
    let out = CALL_MATHS.replace_all(&out, |m: &Captures<'_>| {
        format!("\\Call{{{}}}{{${}$}}", &m[1], &m[2])
    });
    let out = inline_code(&out, a.ctx);
    let out = COMMENT_TOKEN.replace_all(&out, |m: &Captures<'_>| {
        let comment = m[2]
            .parse::<usize>()
            .ok()
            .and_then(|n| st.comments.get(n))
            .map_or("", String::as_str);
        [&m[1], comment, &m[3]]
            .into_iter()
            .filter(|s| !trim(s).is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    });
    // a new page once: after a title page, which ends its own, or where a #pagebreak and new
    // numbering meet
    let out = PAGE_AFTER_TITLE.replace_all(&out, |m: &Captures<'_>| m[1].to_owned());
    let out = PAGES.replace_all(&out, "\\clearpage");
    let out = LINE_END_SPACE.replace_all(&out, "");
    let out = BLANK_LINES.replace_all(&out, "\n\n");
    format!("{}\n", trim(&out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::to_latex::prepare_typst;

    #[test]
    fn pieces_are_taken_out_by_number() {
        let latex = "Body\n\nSPXPIECESTART0\n\nOne\n\nSPXPIECEEND0\n\n\nSPXPIECESTART10\n\nTen \\& more\n\nSPXPIECEEND10\n";
        let (pieces, text) = take_pieces(latex);
        assert_eq!(text, "Body\n\n");
        assert_eq!(pieces[0].as_deref(), Some("One"));
        assert_eq!(pieces[10].as_deref(), Some("Ten \\& more"));
        assert!(pieces[1].is_none());
        // an end marker with text after it on its line isn't one, nor is a start without its end
        let (pieces, text) = take_pieces("SPXPIECESTART1\na\nSPXPIECEEND1 x\nSPXPIECEEND1\nrest");
        assert_eq!(pieces[1].as_deref(), Some("a\nSPXPIECEEND1 x"));
        assert_eq!(text, "rest");
        assert_eq!(
            take_pieces("SPXPIECESTART2\nopen").1,
            "SPXPIECESTART2\nopen"
        );
    }

    #[test]
    fn pandocs_latex_is_tidied() {
        assert_eq!(
            tidy(
                "\\begin{itemize}\n\\item\n  One\n\\item[Term]\n  Two\n\\item\n\n\\item\n  Three\n\\end{itemize}"
            ),
            "\\begin{itemize}\n  \\item One\n  \\item[Term] Two\n  \\item\n\n  \\item Three\n\\end{itemize}"
        );
        assert_eq!(
            tidy("$x ≔ \\text{ if }$ \\left. \\left( a \\right) \\right. \\url{https://a.b/c.}"),
            "$x \\coloneqq  \\text{if}$ \\bigl( a \\bigr) \\url{https://a.b/c}."
        );
    }

    #[test]
    fn blocks_tokens_and_comments_go_back_in_their_places() {
        let mut ctx = Ctx {
            main: "main.typ".to_owned(),
            labels: vec!["sec:a".to_owned()],
            ..Ctx::default()
        };
        let source = "= One <sec:a>\n\nSee @sec:a for 4.7~kΩ\n// a comment\nand `x = 1`.\n\n$ a = b \\ c = d $\n";
        let prepared = prepare_typst(source, &mut ctx, "main.typ");
        // what pandoc writes for the input
        let pandoc = "SPXB0X\n\nSee SPXI0X for SPXI1X\nSPXC0X\nand \\texttt{x\\ =\\ 1}.\n\nSPXB1X\n\nSPXPIECESTART0\n\nOne\n\nSPXPIECEEND0\n\nSPXPIECESTART1\n\n\\[a = b \\\\ c = d\\]\n\nSPXPIECEEND1\n";
        let latex = assemble_latex(pandoc, &prepared.state, &mut ctx);
        assert_eq!(
            latex,
            "\\section{One}\\label{sec:a}\n\nSee \\cref{sec:a} for \\qty{4.7}{\\kilo\\ohm}\n% a comment\nand \\lstinline|x = 1|.\n\n\\[\n  \\begin{aligned}\n    a = b \\\\\n    c = d\n  \\end{aligned}\n\\]\n"
        );
        assert!(ctx.used.has("code") && ctx.units);
    }
}
