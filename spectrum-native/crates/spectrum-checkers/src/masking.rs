//! Markup to plain prose for the spell and grammar checkers, ported from 2.8's `latex/mask.js`.
//! Markup, maths, comments, keys and code become spaces, every byte of a character becoming one
//! space, so a byte offset in the result is the same byte offset in the source and newlines stay
//! where they were. Prose inside `\section`, `\emph`, `#emph[…]`, link text and the like is kept.

mod latex;
mod markdown;
mod typst;

pub(crate) use markdown::blocks as markdown_blocks;

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::DocKind;

/// `source` with its markup blanked, the same length in bytes. Plain text comes back unchanged.
pub fn mask(source: &str, kind: DocKind) -> String {
    match kind {
        DocKind::Latex => latex::mask(source, false),
        DocKind::Typst => typst::mask(source),
        DocKind::Markdown => markdown::mask(source),
        DocKind::Plain => source.to_owned(),
    }
}

/// [`mask`] for the checkers: a word they can't read, as LaTeX's `Schr\"odinger`, is one `x` too, like a formula.
pub(crate) fn prose_of(source: &str, kind: DocKind) -> String {
    match kind {
        DocKind::Latex => latex::mask(source, true),
        _ => mask(source, kind),
    }
}

// letters of the scripts written without spaces between words make no words: a run of them is a
// sentence, not a word Hunspell could check
const LETTER: &str =
    r"[\p{L}\p{M}--[\p{Han}\p{Hiragana}\p{Katakana}\p{Thai}\p{Lao}\p{Khmer}\p{Myanmar}]]+";
static WORD: LazyLock<Regex> = LazyLock::new(|| {
    let part = format!(r"(?:{LETTER}|\p{{N}})+");
    Regex::new(&format!("{part}(?:['’]{part})*")).unwrap_or_else(|_| never())
});

static LETTERS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\A{LETTER}")).unwrap_or_else(|_| never()));

/// Index just past the letters at `i`, or `i` when there's none.
fn letters_end(source: &str, i: usize) -> usize {
    let found = source.get(i..).and_then(|rest| LETTERS.find(rest));
    i + found.map_or(0, |m| m.end())
}

/// The words of masked prose for the spell checker, as byte ranges (an apostrophe joins letters). One with a digit in
/// it (`utf8`, `IPv6`, 10km) is a name or a unit, and none of its letters are a word.
pub fn prose_words(masked: &str) -> Vec<Range<usize>> {
    WORD.find_iter(masked)
        .filter(|m| !m.as_str().contains(char::is_numeric))
        .map(|m| m.range())
        .collect()
}

/// [`prose_words`], with the words a character of `joiners` stands between made one, as a language's dictionary
/// writes them (its WORDCHARS: Catalan's `col·legi`, German's `Herz-Lungen`).
pub fn joined_words(masked: &str, joiners: &str) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for word in prose_words(masked) {
        if let Some(last) = out.last_mut() {
            let mut between = masked[last.end..word.start].chars();
            if let (Some(c), None) = (between.next(), between.next())
                && joiners.contains(c)
            {
                last.end = word.end;
                continue;
            }
        }
        out.push(word);
    }
    out
}

static PARAGRAPH_BREAK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\n[ \t\r]*\n").unwrap_or_else(|_| never()));
static LETTER_OR_DIGIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{L}\p{N}]").unwrap_or_else(|_| never()));

/// The masked prose cut into paragraphs at blank lines, leaving out those with no letters or digits.
pub(crate) fn paragraphs(prose: &str) -> Vec<Range<usize>> {
    let mut cuts = vec![0];
    cuts.extend(PARAGRAPH_BREAK.find_iter(prose).map(|m| m.start() + 1));
    cuts.push(prose.len());
    cuts.windows(2)
        .map(|w| w[0]..w[1])
        .filter(|r| LETTER_OR_DIGIT.is_match(&prose[r.clone()]))
        .collect()
}

/// Whether what follows `end` in the source, once the blanks are passed, is a formula, code or a
/// printed name: the prose holds nothing, or a stand-in, there, so how it is said (an $n$, a $k$) is unknown.
pub(crate) fn formula_follows(source: &str, prose: &str, end: usize) -> bool {
    let rest = prose.get(end..).unwrap_or_default();
    let next = end + rest.len() - rest.trim_start().len();
    source
        .get(end..next)
        .is_none_or(|gap| gap.contains(['$', '`']) || gap.contains("\\("))
        || source.as_bytes().get(next) != prose.as_bytes().get(next)
}

/// A regex that matches nothing, for a pattern that failed to compile (they are constants, tested).
pub(crate) fn never() -> Regex {
    Regex::new(r"[^\s\S]").unwrap_or_else(|_| unreachable!("a constant pattern"))
}

/// The output being built: a copy of the source whose bytes are blanked in place.
pub(crate) struct Out(Vec<u8>);

impl Out {
    fn new(source: &str) -> Self {
        Self(source.as_bytes().to_vec())
    }

    /// Spaces over `from..to`, newlines kept.
    fn blank(&mut self, from: usize, to: usize) {
        let to = to.min(self.0.len());
        for b in self.0.iter_mut().take(to).skip(from) {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    }

    fn finish(self) -> String {
        // every blanked range starts and ends at an ASCII byte or an end, so this is UTF-8; should a
        // bug ever split a character, its stray bytes go too rather than shifting any offset
        String::from_utf8(self.0).unwrap_or_else(|e| {
            e.into_bytes()
                .into_iter()
                .map(|b| if b < 0x80 { char::from(b) } else { ' ' })
                .collect()
        })
    }
}

/// The byte at `i`, or 0 past the end (JavaScript's `s[i]` being undefined).
fn at(s: &[u8], i: usize) -> u8 {
    s.get(i).copied().unwrap_or(0)
}

/// Index of `needle` at or after `from`.
fn find(s: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from > s.len() {
        return None;
    }
    s[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

fn find_byte(s: &[u8], byte: u8, from: usize) -> Option<usize> {
    s.get(from..)?
        .iter()
        .position(|&b| b == byte)
        .map(|p| p + from)
}

/// Index of the newline at or after `i`, or the end.
fn line_end(s: &[u8], i: usize) -> usize {
    find_byte(s, b'\n', i).unwrap_or(s.len())
}

/// Whether everything between the start of `i`'s line and `i` is spaces or tabs.
fn at_line_start(s: &[u8], i: usize) -> bool {
    s[..i]
        .iter()
        .rev()
        .take_while(|&&b| b != b'\n')
        .all(|&b| b == b' ' || b == b'\t')
}

/// The byte length of the UTF-8 character whose first byte is `b`.
fn char_len(b: u8) -> usize {
    match b {
        0xF0.. => 4,
        0xE0.. => 3,
        0xC0.. => 2,
        _ => 1,
    }
}

/// Index just past the URL starting at `i`: up to whitespace, `)`, `]` or `>`, or Chinese or Japanese (U+3000 to
/// U+9FFF and the full-width forms), which is written straight after an address.
fn url_stop(s: &[u8], i: usize, end: usize) -> usize {
    let mut j = i;
    while j < end
        && !matches!(
            s[j],
            b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C | b')' | b']' | b'>' | 0xE3..=0xE9
        )
        && !(s[j] == 0xEF && matches!(at(s, j + 1), 0xBC | 0xBD))
    {
        j += 1;
    }
    j
}

fn starts_url(s: &[u8], i: usize) -> bool {
    s[i..].starts_with(b"http://") || s[i..].starts_with(b"https://")
}

/// The end of the paragraph `i` is in: the last newline before a blank line, or `to`.
fn paragraph_end(s: &[u8], i: usize, to: usize) -> usize {
    let mut end = line_end(s, i);
    while end < to {
        let next = line_end(s, end + 1);
        if s[end + 1..next].iter().all(u8::is_ascii_whitespace) {
            break;
        }
        end = next;
    }
    to.min(end)
}

/// Index just past the raw text (or fenced block) whose backticks start at `i`; None when it has no end.
fn raw_stop(s: &[u8], i: usize, end: usize) -> Option<usize> {
    let run = s[i..].iter().take_while(|&&b| b == b'`').count();
    find(s, &s[i..i + run], i + run)
        .map(|close| close + run)
        .filter(|&stop| stop <= end)
}

/// Index just past `$…$` or `$$…$$` starting at `i` (a `\$` doesn't close); None when it has no end.
fn math_stop(s: &[u8], i: usize, end: usize) -> Option<usize> {
    let delim: &[u8] = if at(s, i + 1) == b'$' { b"$$" } else { b"$" };
    (i + delim.len()..end)
        .find(|&j| s[j..].starts_with(delim) && s[j - 1] != b'\\')
        .map(|j| end.min(j + delim.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn words(masked: &str) -> Vec<&str> {
        prose_words(masked)
            .into_iter()
            .map(|r| &masked[r])
            .collect()
    }

    pub(super) fn same_shape(source: &str, masked: &str) {
        assert_eq!(masked.len(), source.len(), "same length");
        let newlines = |s: &str| s.match_indices('\n').map(|(i, _)| i).collect::<Vec<_>>();
        assert_eq!(newlines(masked), newlines(source), "newlines in place");
    }

    #[test]
    fn runs_of_chinese_japanese_and_thai_make_no_words() {
        let text = "我们研究了这个问题的历史与发展。We tested it. 日本語の文章です。ภาษาไทยไม่มีช่องว่าง 한국어 문장 😀 don’t";
        assert_eq!(
            words(text),
            ["We", "tested", "it", "한국어", "문장", "don’t"]
        );
        let tex = "\\begin{document}\n研究結果顯示 the colour\\end{document}";
        assert_eq!(words(&mask(tex, DocKind::Latex)), ["the", "colour"]);
    }

    #[test]
    fn paragraphs_split_at_blank_lines_and_skip_empty_ones() {
        let prose = "One two.\nthree\n\n   \n\nFour.\n\n%%\n";
        let found: Vec<&str> = paragraphs(prose).into_iter().map(|r| &prose[r]).collect();
        assert_eq!(found, ["One two.\nthree\n", "\nFour.\n"]);
    }

    /// The words of `source` the checkers still see.
    fn seen(source: &str, kind: DocKind) -> Vec<&str> {
        prose_words(&mask(source, kind))
            .into_iter()
            .map(|r| &source[r])
            .collect()
    }

    /// checkers-08, from the 3.1 audit.
    #[test]
    fn a_percent_sign_in_an_address_hides_nothing() {
        for (source, kept) in [
            (
                "See \\url{https://ex.org/a%20bcd} for thier data 研究 😀 here.\nMore} text.",
                &["See", "for", "thier", "data", "here", "More", "text"][..],
            ),
            (
                "An \\href{https://ex.org/a%20bcd}{owne} page and \\nolinkurl{x%20y} too.",
                &["An", "owne", "page", "and", "too"],
            ),
            (
                "Text\\footnote{See \\url{https://ex.org/a%20b} thier.} goes on.",
                &["Text", "See", "thier", "goes", "on"],
            ),
            (
                "\\author{A \\href{https://ex.org/a%20b}{B} zzz} goes on.",
                &["goes", "on"],
            ),
            (
                "A \\url{https://ex.org/a\\%20b} and % a comment} here\nthier end.",
                &["A", "and", "thier", "end"],
            ),
            // a comment elsewhere still hides the brace in it
            (
                "\\emph{one % two }\nthree} four \\path{a%b} five",
                &["one", "three", "four", "five"],
            ),
        ] {
            let masked = mask(source, DocKind::Latex);
            same_shape(source, &masked);
            assert_eq!(seen(source, DocKind::Latex), kept, "{source}");
        }
        assert_eq!(
            seen(
                "See \\url{https://ex.org/a%20bcd} for thier data.",
                DocKind::Markdown
            ),
            ["See", "for", "thier", "data"]
        );
    }

    /// checkers-09, from the 3.1 audit: a word with an accent command in it is one the checkers can't read, so
    /// it is left out whole, and the words beside it are read.
    #[test]
    fn a_word_with_latex_accents_is_left_out_whole() {
        for word in [
            "Schr\\\"odinger",
            "Schr\\\"{o}dinger",
            "Schr{\\\"o}dinger",
            "Schr{\\\"{o}}dinger",
            "Erd\\H{o}s",
            "Erd{\\H o}s",
            "caf\\'e",
            "Poincar\\'e's",
            "na\\\"{\\i}ve",
            "na\\\"\\i ve",
            "\\v{C}ech",
            "Fran\\c{c}ois",
            "Fran\\c cois",
            "S{\\o}ren",
            "S\\o ren",
            "\\O{}rsted",
            "\\AA ngstr\\\"om",
            "stra\\ss e",
            "l'\\'ecole",
            "\\'Et\\'e",
            "co\\-op",
            "Łuk\\'aszé",
        ] {
            let source = format!("研究 thier {word} owne 😀 {{\\bf {word}, bothh}} end.");
            let masked = prose_of(&source, DocKind::Latex);
            same_shape(&source, &masked);
            let read: Vec<&str> = prose_words(&masked)
                .into_iter()
                .filter(|r| r.len() > 1) // the x in place of the word
                .map(|r| &source[r])
                .collect();
            assert_eq!(read, ["thier", "owne", "bothh", "end"], "{word}");
        }
        for (source, kept) in [
            (
                "a\\~{}b and 5\\,cm or R\\&D {word}s",
                "a b and cm or R D word s",
            ),
            (
                "First \\= Second and \\d{key} thing",
                "First Second and thing",
            ),
        ] {
            let prose = prose_of(source, DocKind::Latex);
            assert_eq!(words(&prose).join(" "), kept, "{source}");
        }
    }

    /// checkers-04, from the 3.1 audit.
    #[test]
    fn a_half_open_interval_or_a_quote_in_a_comment_hides_only_its_own_call() {
        for source in [
            "#figure(image(\"a.png\"), caption: [Values in $[0, 1)$ are kept.])\n\nThe rest is read.\n",
            "#table(\n  columns: 2, // 2\" wide\n  [a], [b],\n)\n\nThe rest is read.\n",
        ] {
            let words = seen(source, DocKind::Typst);
            assert!(
                words.ends_with(&["The", "rest", "is", "read"]),
                "{source}{words:?}"
            );
        }
    }

    /// checkers-05, from the 3.1 audit.
    #[test]
    fn a_price_in_markdown_is_not_the_start_of_maths() {
        let words = seen(
            "It costs $5 to run.\n\nThe rest is read.\n",
            DocKind::Markdown,
        );
        assert!(words.ends_with(&["The", "rest", "is", "read"]), "{words:?}");
    }

    /// checkers-14, from the 3.1 audit.
    #[test]
    fn nested_markdown_lists_are_prose_and_indented_code_is_not() {
        for (source, kept) in [
            (
                "- one\n    - nested itemm 研究\n        - deeper itemm\n\n          more of it\n\nAfter.\n",
                "one nested itemm deeper itemm more of it After",
            ),
            (
                "1. first\n\n    its second paragraf 😀\n\n2) second\n\n   more\n\n        a_code line\n\nAfter.\n",
                "first its second paragraf second more After",
            ),
            (
                "- item\n\n      code in it\n\n      more code\n\n  text\n\n    # Heading\n",
                "item text Heading",
            ),
            (
                "- item\n\n    ```\n    code in it\n\n    ```\n\n    text after\n\nAfter.\n",
                "item text after After",
            ),
            (
                "Text.\n\n    code one\n\n    code two\n    - code\nText\n    goes on.\n\n\tcode\n",
                "Text Text goes on",
            ),
            ("- item\n\nText.\n\n    code\n", "item Text"),
            ("* * *\n\n    code\n\n# Heading\n    code\n", "Heading"),
            (
                "A note.[^1]\n\n[^1]: The note.\n\n    More of it.\n",
                "A note The note More of it",
            ),
        ] {
            let masked = mask(source, DocKind::Markdown);
            same_shape(source, &masked);
            assert_eq!(
                seen(source, DocKind::Markdown).join(" "),
                kept,
                "{source}{masked}"
            );
        }
    }

    /// checkers-06, from the 3.1 audit.
    #[test]
    fn typst_code_over_several_lines_is_not_prose() {
        for source in [
            "#set page(\n  paper: \"a4\",\n  numbering: \"1\",\n)\nHello.\n",
            "#let note(body) = {\n  set text(fill: rgb(\"aabbcc\"))\n  block(inset: 8pt, body)\n}\nHello.\n",
            "#show heading: it => {\n  set align(center)\n  smallcaps(it.body)\n}\nHello.\n",
        ] {
            assert_eq!(seen(source, DocKind::Typst), ["Hello"], "{source}");
        }
        let words = seen("We tested #product and the rest is read.\n", DocKind::Typst);
        assert!(words.ends_with(&["rest", "is", "read"]), "{words:?}");
    }

    /// checkers-16
    #[test]
    fn a_word_that_touches_a_digit_is_none() {
        let text = "研究 utf8, sha256sum, IPv6 and 10km 😀 with 3 apples, x2y.";
        assert_eq!(words(text), ["and", "with", "apples"]);
        // a joiner doesn't make one of the letters beside it
        let joined = joined_words("utf8-lang und Herz-Lungen", "-");
        assert_eq!(joined.len(), 3, "{joined:?}");
    }

    /// checkers-17
    #[test]
    fn latex_code_and_formulas_are_not_prose() {
        for (source, kept) in [
            (
                "The \\lstinline|foo_bar baz| 研究 call \\lstinline[language=C]{int foo} ends.",
                &["The", "call", "ends"][..],
            ),
            (
                "The \\mintinline{python}{def foo bar} 😀 call \\mintinline[breaklines]{c}|int foo| ends.",
                &["The", "call", "ends"],
            ),
            (
                "Burn \\ce{2 H2 + O2 -> 2 H2O} here.",
                &["Burn", "x", "here"],
            ),
            (
                "One \\begin{IEEEeqnarray}{rCl} foo bar &=& baz \\end{IEEEeqnarray} two \\begin{dmath*} foo bar \\end{dmath*} three.",
                &["One", "two", "three"],
            ),
            (
                "One \\begin{alltt} foo bar \\end{alltt} two \\begin{tikzcd} foo bar \\end{tikzcd} three.",
                &["One", "two", "three"],
            ),
            (
                "\\begin{tabular}[t]{ll l} one \\end{tabular} \\begin{tabular*}{5 cm}[t]{l l} two \\end{tabular*} \\begin{tabularx}{5 cm}[t]{l X} three \\end{tabularx}",
                &["one", "two", "three"],
            ),
        ] {
            let masked = mask(source, DocKind::Latex);
            same_shape(source, &masked);
            assert_eq!(words(&masked), kept, "{source}");
        }
    }

    /// checkers-18
    #[test]
    fn the_title_before_the_document_is_prose() {
        let source = "\\documentclass{article}\n% \\title{Olde words}\n\\newcommand{\\mytitle}{no words}\n\\title[Short 研究]{A thier title\\thanks{With \\emph{owne} help 😀} of $n$\\\\ parts}\n\\author{A Nother and B Zzz}\n\\begin{document}\n\\maketitle\nThe rest.\n\\end{document}\n";
        let masked = mask(source, DocKind::Latex);
        assert_eq!(masked.len(), source.len());
        assert_eq!(
            seen(source, DocKind::Latex),
            [
                "Short", "A", "thier", "title", "With", "owne", "help", "of", "n", "parts", "The",
                "rest"
            ]
        );
        // a paragraph of its own, so the first sentence isn't read with it
        let paragraphs = paragraphs(&masked);
        assert_eq!(paragraphs.len(), 2, "{masked:?}");
    }

    /// checkers-18
    #[test]
    fn code_in_a_markdown_link_and_an_address_before_chinese() {
        for (source, kept) in [
            (
                "See [`foo_bar` thier 研究](https://ex.org/a_b) and [the $x$ [one]][ref] end.",
                &["See", "thier", "and", "the", "one", "end"][..],
            ),
            (
                "A [![built `foo_bar`](badge.svg)](https://ex.org) 😀 here.",
                &["A", "built", "here"],
            ),
            (
                "A ![plot of `foo_bar`](a.png) here.",
                &["A", "plot", "of", "here"],
            ),
            (
                "见https://ex.org/a，然後 thier data；及 https://ex.org/b研究 owne.",
                &["thier", "data", "owne"],
            ),
        ] {
            let masked = mask(source, DocKind::Markdown);
            same_shape(source, &masked);
            assert_eq!(words(&masked), kept, "{source}");
        }
        let typst = mask("见https://ex.org/a，然後 thier data.", DocKind::Typst);
        assert_eq!(typst.trim_start_matches(['见', ' ']), "，然後 thier data.");
    }
}
