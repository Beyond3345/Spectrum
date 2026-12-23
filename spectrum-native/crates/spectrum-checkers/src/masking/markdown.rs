//! Markdown: front matter, fenced and indented code, inline code, HTML, maths, URLs and link
//! targets, images, citations and `{#attributes}` are blanked; link text and prose stay.

use std::ops::Range;
use std::sync::LazyLock;

use regex::bytes::Regex;

use super::latex::{SKIP_ENVS, SPECS, Spec, group_end};
use super::{
    Out, at, at_line_start, find, find_byte, line_end, math_stop, paragraph_end, raw_stop,
    starts_url, url_stop,
};

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|_| {
        Regex::new(r"[^\s\S]").unwrap_or_else(|_| unreachable!("a constant pattern"))
    })
}

static FRONT: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?msR)\A---[ \t]*\r?\n.*?\r?\n(?:---|\.\.\.)[ \t]*$"));
static FENCE: LazyLock<Regex> = LazyLock::new(|| re(r"\A[ \t]{0,3}(`{3,}|~{3,})"));
static HEADING: LazyLock<Regex> = LazyLock::new(|| re(r"\A#{1,6}[ \t]+"));
static QUOTE: LazyLock<Regex> = LazyLock::new(|| re(r"\A[ \t]{0,3}>[ \t]?"));
static ITEM: LazyLock<Regex> = LazyLock::new(|| re(r"\A[ \t]{0,3}(?:[-*+]|\d+[.)])[ \t]+"));
static NOTE: LazyLock<Regex> = LazyLock::new(|| re(r"\A\[\^[^\]\s]+\]:"));
/// `* * *`, a line across the page and no list.
static RULE: LazyLock<Regex> =
    LazyLock::new(|| re(r"\A(?:(?:\*[ \t]*){3,}|(?:-[ \t]*){3,}|(?:_[ \t]*){3,})\r?(?:\n|\z)"));
static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"\A</?[A-Za-z][^>]*>"));
static KEY: LazyLock<Regex> = LazyLock::new(|| re(r"(?-u)\A@\w(?:[\w:.#$%&+?<>~/-]*\w)?"));
static BRACKET_CITE: LazyLock<Regex> = LazyLock::new(|| re(r"\A\[[^\]]*@[^\]]*\]"));
static ATTRIBUTES: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?-u)\A\{(?:[#.]|[A-Za-z][\w-]*=)[^}]*\}"));
static COMMAND: LazyLock<Regex> = LazyLock::new(|| re(r"\A\\([A-Za-z]+)\*?"));

/// Index just past a link's `(…)` target, balanced for parentheses in a URL.
fn paren_stop(s: &[u8], open: usize, end: usize) -> usize {
    let mut depth = 0i32;
    let mut j = open;
    while j < end {
        match s[j] {
            b'\\' => j += 1,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return j + 1;
                }
            }
            _ => {}
        }
        j += 1;
    }
    end
}

/// Index just past the maths starting at `i`, by Pandoc's rule, so a price isn't one: no space after the
/// opening `$`, none before the closing one and no digit after it, and no blank line between.
fn dollar_stop(s: &[u8], i: usize, end: usize) -> Option<usize> {
    let end = paragraph_end(s, i, end);
    if at(s, i + 1) == b'$' {
        return math_stop(s, i, end);
    }
    if at(s, i + 1).is_ascii_whitespace() {
        return None;
    }
    let close = (i + 2..end).find(|&j| s[j] == b'$' && s[j - 1] != b'\\')?;
    (!s[close - 1].is_ascii_whitespace() && !at(s, close + 1).is_ascii_digit()).then_some(close + 1)
}

/// Whether the character before `i` is a letter, digit or underscore.
fn word_before(s: &[u8], i: usize) -> bool {
    let Some(start) = (0..i).rev().find(|&k| s[k] & 0xC0 != 0x80) else {
        return false;
    };
    std::str::from_utf8(&s[start..i])
        .ok()
        .and_then(|c| c.chars().next())
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// Whether the `*`, `_` or `~` at `i` is one of a run that sets text off (`*so*`, `__so__`, `~~so~~`): not one with
/// space on both sides, as in 2 * 3, nor a lone `~` or a `_` inside a name.
fn emphasis_stop(s: &[u8], i: usize) -> Option<usize> {
    let ch = s[i];
    let stop = i + s[i..].iter().take_while(|&&b| b == ch).count();
    let before = i > 0 && !s[i - 1].is_ascii_whitespace();
    let after = stop < s.len() && !s[stop].is_ascii_whitespace();
    let letter_after = s
        .get(stop)
        .is_some_and(|b| b.is_ascii_alphanumeric() || *b >= 0x80);
    let marks = match ch {
        b'_' => !(word_before(s, i) && letter_after),
        b'~' => stop - i == 2,
        _ => true,
    };
    ((before || after) && marks).then_some(stop)
}

/// Index of the `]` that closes the `[` at `open`, in its paragraph: brackets in between come in pairs, and none in
/// code or after a backslash counts.
fn bracket_close(s: &[u8], open: usize, n: usize) -> Option<usize> {
    let end = paragraph_end(s, open, n);
    let mut depth = 0usize;
    let mut j = open;
    while j < end {
        match s[j] {
            b'\\' => j += 1,
            b'`' => {
                let run = s[j..end].iter().take_while(|&&b| b == b'`').count();
                j = raw_stop(s, j, end).unwrap_or(j + run);
                continue;
            }
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
        j += 1;
    }
    None
}

/// What a line-start construct at `i` blanks, and where scanning goes on; None when there is none.
fn line_start(s: &[u8], i: usize) -> Option<(usize, usize)> {
    let rest = &s[i..];
    if let Some(fence) = FENCE.captures(rest) {
        let run = fence.get(1)?.as_bytes();
        // in a list item it closes as far in as it opened
        let deep = s[..i]
            .iter()
            .rev()
            .take_while(|&&b| b == b' ' || b == b'\t')
            .count()
            + 3;
        let close = re(&format!(
            r"(?m)^[ \t]{{0,{deep}}}{}{{{},}}[ \t]*$",
            regex::escape(&char::from(run[0]).to_string()),
            run.len()
        ));
        let stop = close
            .find_at(s, i + fence.get(0)?.end())
            .map_or(s.len(), |m| m.end());
        return Some((stop, stop));
    }
    [&*HEADING, &*QUOTE, &*ITEM]
        .into_iter()
        .find_map(|r| r.find(rest))
        .map(|m| (i + m.end(), i + m.end()))
}

static BLOCK: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?m)^[ \t]*(?:#{1,6}[ \t].*\n?|(?:[-*+]|\d+[.)])[ \t]|\|)")
        .unwrap_or_else(|_| super::never())
});

/// `run` cut where a list item or a table's row starts and round a heading: each is read on its own, or the end of
/// one would be a sentence with the start of the next.
pub(crate) fn blocks(source: &str, run: &Range<usize>) -> Vec<Range<usize>> {
    let mut cuts = vec![run.start];
    for m in BLOCK.find_iter(&source[run.clone()]) {
        cuts.push(run.start + m.start());
        if m.as_str().trim_start().starts_with('#') {
            cuts.push(run.start + m.end());
        }
    }
    cuts.push(run.end);
    cuts.dedup();
    cuts.windows(2).map(|w| w[0]..w[1]).collect()
}

/// The list items open where the scan is, which decide whether an indented line is code or text in one of them.
#[derive(Default)]
struct Lists {
    /// The column each open item's text starts at, outermost first.
    open: Vec<usize>,
}

impl Lists {
    /// Whether the line starting at `i` is indented code: four columns further in than the item it is in, after a
    /// blank line, a heading, or a line with nothing left to read (more code, a comment).
    fn code_line(&mut self, s: &[u8], i: usize, out: &Out) -> bool {
        let end = line_end(s, i);
        let mut column = 0;
        let mut text = i;
        while text < end && matches!(s[text], b' ' | b'\t') {
            column = if s[text] == b'\t' {
                (column / 4 + 1) * 4
            } else {
                column + 1
            };
            text += 1;
        }
        if s[text..end].iter().all(u8::is_ascii_whitespace) {
            return false;
        }
        let before = s[..i.saturating_sub(1)]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |n| n + 1);
        let blank = |line: &[u8]| line.iter().all(u8::is_ascii_whitespace);
        let ends_paragraph =
            i == 0 || blank(&out.0[before..i]) || HEADING.is_match(s[before..i].trim_ascii_start());
        let rest = &s[text..];
        let item = ITEM.find(rest).filter(|_| !RULE.is_match(rest));
        if ends_paragraph || item.is_some() || HEADING.is_match(rest) {
            while self.open.last().is_some_and(|&at| at > column) {
                self.open.pop();
            }
        }
        let far = column - self.open.last().map_or(0, |&at| at.min(column)) >= 4;
        if !far {
            if let Some(item) = item {
                self.open.push(column + item.end());
            } else if NOTE.is_match(rest) {
                self.open.push(column + 4);
            }
        }
        far && ends_paragraph
    }
}

pub(super) fn mask(source: &str) -> String {
    let s = source.as_bytes();
    let n = s.len();
    let mut out = Out::new(source);
    let mut i = 0;
    if let Some(front) = FRONT.find(s) {
        out.blank(0, front.end());
        i = front.end();
    }
    scan(s, i, n, 0, &mut Lists::default(), &mut out);
    out.finish()
}

/// How deep a link's text or an image's description is read inside another's: a badge in a link is one.
const DEEP: u8 = 3;

/// Blanks what isn't prose in `i..n`, the text of a link or image when `deep` isn't 0.
fn scan(s: &[u8], mut i: usize, n: usize, deep: u8, lists: &mut Lists, out: &mut Out) {
    while i < n {
        if (i == 0 || s[i - 1] == b'\n') && lists.code_line(s, i, out) {
            let stop = line_end(s, i);
            out.blank(i, stop);
            i = stop;
            continue;
        }
        if at_line_start(s, i)
            && let Some((stop, next)) = line_start(s, i)
        {
            out.blank(i, stop);
            i = next;
            continue;
        }
        let ch = s[i];
        let rest = &s[i..];
        if ch == b'`' {
            // three or more are a fence (in a quote or a list), which blank lines don't end
            let run = rest.iter().take_while(|&&b| b == b'`').count();
            let end = if run < 3 { paragraph_end(s, i, n) } else { n };
            let stop = raw_stop(s, i, end).unwrap_or(i + run);
            out.blank(i, stop);
            i = stop;
        } else if ch == b'$' {
            if let Some(stop) = dollar_stop(s, i, n) {
                out.blank(i, stop);
                i = stop;
            } else {
                i += if at(s, i + 1) == b'$' { 2 } else { 1 };
            }
        } else if let Some(stop) = matches!(ch, b'*' | b'_' | b'~')
            .then(|| emphasis_stop(s, i))
            .flatten()
        {
            out.blank(i, stop);
            i = stop;
        } else if rest.starts_with(b"<!--") {
            let stop = find(s, b"-->", i + 4).map_or(n, |c| c + 3);
            out.blank(i, stop);
            i = stop;
        } else if let Some(tag) = (ch == b'<').then(|| TAG.find(rest)).flatten() {
            let stop = i + tag.end();
            out.blank(i, stop);
            i = stop;
        } else if let Some(alt_end) = rest
            .starts_with(b"![")
            .then(|| bracket_close(s, i + 1, n))
            .flatten()
            .filter(|&e| at(s, e + 1) == b'(')
        {
            // an image's description is its caption, which is prose as LaTeX's \caption is
            let stop = paren_stop(s, alt_end + 1, n);
            out.blank(i, i + 2);
            out.blank(alt_end, stop);
            if deep < DEEP {
                scan(s, i + 2, alt_end, deep + 1, lists, out);
            }
            i = stop;
        } else if let Some(key) = (ch == b'@' && !word_before(s, i))
            .then(|| KEY.find(&s[i..n.min(i + 200)]))
            .flatten()
        {
            // a citation without brackets, @key, as pandoc reads one
            out.blank(i, i + key.end());
            i += key.end();
        } else if ch == b'[' {
            i = bracket(s, i, n, deep, lists, out);
        } else if let Some(attr) = (ch == b'{').then(|| ATTRIBUTES.find(rest)).flatten() {
            out.blank(i, i + attr.end());
            i += attr.end();
        } else if ch == b'h' && starts_url(s, i) {
            let j = url_stop(s, i, n);
            out.blank(i, j);
            i = j;
        } else if ch == b'\\' {
            // raw LaTeX: the command's name, and the keys after \ref, \cite and the like
            if let Some(command) = COMMAND.captures(&s[i..n.min(i + 64)]) {
                let name = command
                    .get(1)
                    .map(|m| std::str::from_utf8(m.as_bytes()).unwrap_or_default())
                    .unwrap_or_default();
                let mut stop = i + command.get(0).map_or(1, |m| m.end());
                if (name == "begin" || name == "end")
                    && at(s, stop) == b'{'
                    && let Some(end) = group_end(s, stop)
                {
                    let env = String::from_utf8_lossy(&s[stop + 1..end - 1]).into_owned();
                    stop = end;
                    if name == "begin" && SKIP_ENVS.contains(&env) {
                        let close = format!("\\end{{{env}}}");
                        stop = find(s, close.as_bytes(), end).map_or(end, |c| c + close.len());
                    }
                }
                if matches!(SPECS.get(name), Some(Spec::Keys)) {
                    while matches!(at(s, stop), b'{' | b'[') {
                        let Some(end) = group_end(s, stop) else { break };
                        stop = end;
                    }
                }
                out.blank(i, stop);
                i = stop;
            } else {
                out.blank(i, i + 1);
                i += if at(s, i + 1) == b'\n' { 1 } else { 2 };
            }
        } else {
            i += 1;
        }
    }
}

/// A `[`: a bracketed citation, a link's or a reference link's text (kept), or just a bracket.
fn bracket(s: &[u8], i: usize, n: usize, deep: u8, lists: &mut Lists, out: &mut Out) -> usize {
    if let Some(cite) = BRACKET_CITE.find(&s[i..]) {
        out.blank(i, i + cite.end());
        return i + cite.end();
    }
    let Some(text_end) = bracket_close(s, i, n) else {
        return i + 1;
    };
    let stop = match at(s, text_end + 1) {
        b'(' => paren_stop(s, text_end + 1, n),
        b'[' => find_byte(s, b']', text_end + 2).map_or(text_end + 1, |end| end + 1),
        _ => return i + 1,
    };
    out.blank(i, i + 1);
    out.blank(text_end, stop);
    if deep < DEEP {
        scan(s, i + 1, text_end, deep + 1, lists, out);
    }
    stop
}

#[cfg(test)]
mod tests {
    use super::super::tests::{same_shape, words};
    use super::mask;

    #[test]
    fn keeps_prose_and_link_text_and_drops_front_matter_code_maths_urls_and_citations() {
        let fence = "```";
        let source = [
            "---",
            "title: Secret",
            "---",
            "# A Heading",
            "Some prose with [a link](https://example.com) and `code_word`.",
            "$$",
            "x + y",
            "$$",
            "![alt text](image.png){#fig:x}",
            "<!-- hidden comment -->",
            "    indented code",
            "[@citation]",
            "- a list item",
            "",
            &format!("{fence}fenced code\n= not a heading\n{fence}"),
            "An escape \\* and a plain_word.",
            "",
        ]
        .join("\n");
        let masked = mask(&source);
        same_shape(&source, &masked);
        let kept = words(&masked);
        for word in [
            "Heading", "prose", "link", "list", "item", "escape", "plain", "word", "alt",
        ] {
            assert!(kept.contains(&word), "{word} survives");
        }
        for word in [
            "Secret",
            "code_word",
            "image",
            "hidden",
            "comment",
            "indented",
            "citation",
            "fenced",
            "heading",
            "example",
        ] {
            assert!(!kept.contains(&word), "{word} is masked");
        }
    }

    #[test]
    fn a_dollar_or_backtick_alone_is_only_a_character() {
        for (source, kept) in [
            (
                "From $5 to $10, or $5-$10 with $y$, or 5$ each.",
                "From to or with or each",
            ),
            (
                "With $x^2$ and $$a\n+ b$$ and \\$5 left.",
                "With and and left",
            ),
            (
                "A stray ` here.\n\nThe `code` rest.",
                "A stray here The rest",
            ),
            ("Open $$ here.\n\nThe rest$$.", "Open here The rest"),
            ("> ```\n> code\n\n> more\n> ```\n\nAfter.", "After"),
        ] {
            let masked = mask(source);
            same_shape(source, &masked);
            assert_eq!(words(&masked).join(" "), kept, "{source}");
        }
    }

    #[test]
    fn raw_latex_keys_bare_cites_and_attributes_are_masked_and_captions_kept() {
        let source = "See Table \\ref{tbl:use} and \\eqref{eq:flow}, as @smith2020 found, mail a@b.org.\n![Meter locatoins](figures/m.png){width=50%} \\emph{Kept} text {.unnumbered}\n";
        let masked = mask(source);
        assert_eq!(masked.len(), source.len());
        assert_eq!(
            words(&masked),
            [
                "See",
                "Table",
                "and",
                "as",
                "found",
                "mail",
                "a",
                "b",
                "org",
                "Meter",
                "locatoins",
                "Kept",
                "text"
            ]
        );
    }
}
