//! Typst: comments, raw text and blocks, maths, calls and their arguments (but not the content in
//! `[…]`), labels, references and URLs are blanked. Headings keep their text, without `=`.

use super::{
    Out, at, at_line_start, char_len, find, find_byte, line_end, math_stop, paragraph_end,
    raw_stop, starts_url, url_stop,
};

/// Index just past the name at `i`: letters of any script, digits, `_` and `-`, as Typst has them.
fn name_stop(s: &[u8], i: usize, to: usize) -> usize {
    let mut j = i;
    while j < to {
        let next = to.min(j + char_len(s[j]));
        let part_of_name = std::str::from_utf8(&s[j..next]).is_ok_and(|c| {
            c.chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
        });
        if !part_of_name {
            break;
        }
        j = next;
    }
    j
}

fn is_label(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'.' | b'-')
}

/// Index just past the string starting at `i`, or the end of the range.
fn string_stop(s: &[u8], i: usize, end: usize) -> usize {
    let mut j = i + 1;
    while j < end && s[j] != b'"' {
        j += if s[j] == b'\\' { 2 } else { 1 };
    }
    end.min(j + 1)
}

/// Index just past the comment, raw text, maths, URL or (in code) string starting at `i`, if one does.
/// Raw text or maths nobody closed (it is being typed) ends with its paragraph.
fn opaque_stop(s: &[u8], i: usize, end: usize, code: bool) -> Option<usize> {
    match s[i] {
        b'/' if at(s, i + 1) == b'/' => Some(end.min(line_end(s, i))),
        b'/' if at(s, i + 1) == b'*' => find(s, b"*/", i + 2).map(|c| end.min(c + 2)),
        b'`' => Some(raw_stop(s, i, end).unwrap_or_else(|| paragraph_end(s, i, end))),
        b'$' => Some(math_stop(s, i, end).unwrap_or_else(|| paragraph_end(s, i, end))),
        b'"' if code => Some(string_stop(s, i, end)),
        b'h' if !code && starts_url(s, i) => Some(url_stop(s, i, end)),
        _ => None,
    }
}

/// Index of the closer of the balanced `(…)`, `{…}` or `[…]` at `i`. Escapes, comments, raw text,
/// maths and strings are skipped, and so are the groups of the other kind: content in code, and code
/// in content (after a `#`).
fn group_close(s: &[u8], i: usize, end: usize) -> Option<usize> {
    let open = s[i];
    let code = open != b'[';
    let close = match open {
        b'(' => b')',
        b'{' => b'}',
        _ => b']',
    };
    let mut depth = 0i32;
    let mut j = i;
    while j < end {
        let ch = s[j];
        if ch == b'\\' {
            j += 2;
            continue;
        }
        if let Some(stop) = opaque_stop(s, j, end, code) {
            j = stop;
            continue;
        }
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                return Some(j);
            }
        } else if code && ch == b'[' {
            j = group_close(s, j, end)?;
        } else if !code && ch == b'#' {
            let k = name_stop(s, j + 1, end);
            if k < end && matches!(s[k], b'(' | b'{') {
                j = group_close(s, k, end)?;
            }
        }
        j += 1;
    }
    None
}

struct Typst<'a> {
    s: &'a [u8],
    out: Out,
}

impl Typst<'_> {
    /// Blanks one piece of code at `j` (a comment, a string, a group, or a byte) and returns where the
    /// next starts. The prose of a content block in it is kept.
    fn code(&mut self, j: usize, to: usize) -> usize {
        let s = self.s;
        if let Some(stop) = opaque_stop(s, j, to, true) {
            self.out.blank(j, stop);
            return stop;
        }
        match s[j] {
            b'(' | b'{' => self.code_group(j, to),
            b'[' => self.content_block(j, to),
            b'#' => self.mask_call(j, to),
            _ => {
                self.out.blank(j, j + 1);
                j + 1
            }
        }
    }

    /// Blanks the `(…)` or `{…}` at `open`, to the end of the paragraph when it isn't closed.
    fn code_group(&mut self, open: usize, to: usize) -> usize {
        let close = group_close(self.s, open, to);
        let stop = close.unwrap_or_else(|| paragraph_end(self.s, open, to));
        self.out.blank(open, open + 1);
        let mut j = open + 1;
        while j < stop {
            j = self.code(j, stop);
        }
        close.map_or(stop, |close| {
            self.out.blank(close, close + 1);
            close + 1
        })
    }

    /// Blanks the brackets of the `[…]` at `open` and masks its prose; only the `[` when it isn't closed.
    fn content_block(&mut self, open: usize, to: usize) -> usize {
        self.out.blank(open, open + 1);
        let Some(close) = group_close(self.s, open, to) else {
            return open + 1;
        };
        self.mask_content(open + 1, close);
        self.out.blank(close, close + 1);
        close + 1
    }

    fn spaces(&self, mut k: usize, to: usize) -> usize {
        while k < to && self.s[k].is_ascii_whitespace() {
            k += 1;
        }
        k
    }

    /// `let`, `set`, `show` and the like: code up to the end of the line or a `;`. A line that ends
    /// in the middle of an expression goes on with the next.
    fn statement(&mut self, mut j: usize, to: usize) -> usize {
        let s = self.s;
        let mut last = b' ';
        while j < to {
            match s[j] {
                b'\n' if !matches!(last, b'=' | b'>' | b':' | b',' | b'+') => break,
                b';' => {
                    self.out.blank(j, j + 1);
                    return j + 1;
                }
                b'/' if matches!(at(s, j + 1), b'/' | b'*') => {}
                b if !b.is_ascii_whitespace() => last = b,
                _ => {}
            }
            j = self.code(j, to);
        }
        j
    }

    /// `if`, `for` and `while`: code up to the end of the body, and of each `else` after it.
    fn control(&mut self, mut j: usize, to: usize) -> usize {
        let s = self.s;
        while j < to && s[j] != b'\n' {
            let body = matches!(s[j], b'{' | b'[');
            j = self.code(j, to);
            if body {
                let k = self.spaces(j, to);
                if name_stop(s, k, to) != k + 4 || !s[k..].starts_with(b"else") {
                    break;
                }
                self.out.blank(k, k + 4);
                j = k + 4;
            }
        }
        j
    }

    /// Blanks the `#` at `i` and the code after it; the content blocks in or after it stay prose.
    fn mask_call(&mut self, i: usize, to: usize) -> usize {
        self.out.blank(i, i + 1);
        self.expression(i + 1, to)
    }

    fn expression(&mut self, j: usize, to: usize) -> usize {
        let s = self.s;
        let name = name_stop(s, j, to);
        self.out.blank(j, name);
        match &s[j..name] {
            b"let" | b"set" | b"show" | b"import" | b"include" | b"return" => {
                return self.statement(name, to);
            }
            b"if" | b"for" | b"while" => return self.control(name, to),
            b"context" => return self.expression(self.spaces(name, to), to),
            _ => {}
        }
        // its arguments, content blocks, and chained fields or methods, as in
        // #datetime.today().display(…)
        let mut k = name;
        while k < to {
            k = match s[k] {
                b'(' => self.code_group(k, to),
                b'{' if k == j => self.code_group(k, to),
                b'"' if k == j => self.code(k, to),
                b'[' => self.content_block(k, to),
                b'.' if k > j => {
                    let next = name_stop(s, k + 1, to);
                    if next == k + 1 {
                        break;
                    }
                    self.out.blank(k, next);
                    next
                }
                _ => break,
            };
        }
        k
    }

    fn mask_content(&mut self, from: usize, to: usize) {
        let s = self.s;
        let mut i = from;
        while i < to {
            let ch = s[i];
            if let Some(stop) = opaque_stop(s, i, to, false) {
                self.out.blank(i, stop);
                i = stop;
            } else if let Some(close) = (ch == b'<')
                .then(|| find_byte(s, b'>', i))
                .flatten()
                .filter(|&c| c > i + 1 && c < to && s[i + 1..c].iter().all(|&b| is_label(b)))
            {
                self.out.blank(i, close + 1);
                i = close + 1;
            } else if ch == b'@'
                && (i == from || !s[i - 1].is_ascii_alphanumeric())
                && is_label(at(s, i + 1))
                && i + 1 < to
            {
                let mut j = i + 1;
                while j < to && is_label(s[j]) {
                    j += 1;
                }
                self.out.blank(i, j);
                i = j;
            } else if ch == b'=' && at_line_start(s, i) {
                let mut j = i;
                while j < to && s[j] == b'=' {
                    j += 1;
                }
                self.out.blank(i, j);
                i = j;
            } else if ch == b'#' {
                i = self.mask_call(i, to);
            } else if ch == b'\\' {
                self.out.blank(i, i + 1);
                i += if at(s, i + 1) == b'\n' { 1 } else { 2 };
            } else {
                i += 1;
            }
        }
    }
}

pub(super) fn mask(source: &str) -> String {
    let mut m = Typst {
        s: source.as_bytes(),
        out: Out::new(source),
    };
    m.mask_content(0, source.len());
    m.out.finish()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{same_shape, words};
    use super::mask;

    #[test]
    fn keeps_prose_captions_and_headings_and_drops_markup() {
        let fence = "```";
        let source = [
            "= A Heading",
            "// hidden comment",
            "#let secret = \"hidden\"",
            "This is prose with @cite and <label>.",
            "#figure(image(\"fig.png\"), caption: [A caption with café.])",
            "$ x + y $",
            "/* block comment */",
            &format!("{fence}raw words{fence}"),
            "A \\# hashtag and https://example.com",
            "Text with #emph[emphasis] and #text(fill: red)[coloured words].",
            "#datetime.today().display(\"[day] [month repr:long] [year]\")",
            "",
        ]
        .join("\n");
        let masked = mask(&source);
        same_shape(&source, &masked);
        let kept = words(&masked);
        for word in [
            "Heading", "prose", "caption", "café", "hashtag", "emphasis", "coloured", "words",
        ] {
            assert!(kept.contains(&word), "{word} survives");
        }
        for word in [
            "comment", "secret", "hidden", "fig", "label", "cite", "raw", "example", "display",
            "month", "repr",
        ] {
            assert!(!kept.contains(&word), "{word} is masked");
        }
    }

    #[test]
    fn code_ends_where_typst_ends_it() {
        for (source, kept) in [
            // the text of content blocks in code is prose, and so is what follows the code
            (
                "#if big [Large one] else if x {\n [Mid]\n} else [Small] and on.",
                "Large one Mid Small and on",
            ),
            ("#for x in (1, 2) [Row #x here] after", "Row here after"),
            (
                "#let intro = [\n  Some words.\n\n  More.\n]\nAfter",
                "Some words More After",
            ),
            ("#let total =\n  sum(a)\nAfter", "After"),
            ("#import \"lib.typ\": *\nAfter", "After"),
            ("#set text(red); After", "After"),
            (
                "#show: doc => conf(\n  title: [The title],\n  doc,\n)\nAfter",
                "The title After",
            ),
            (
                "#{\n  let x = \"a ] b\" // it's } here\n  [Shown]\n}\nAfter",
                "Shown After",
            ),
            ("#context counter(page).get() pages", "pages"),
            // a bare name is only itself, in any script, and spaces end a call
            (
                "We ran #product. The #术语(1) and #版本, then #name (see below).",
                "We ran The and then see below",
            ),
            // brackets in strings, comments, raw text and maths close nothing
            (
                "#note[In $[0, 1)$ and `]` or #f(\"]\") it // ]\n holds] and on",
                "In and or it holds and on",
            ),
            (
                "#link(\"https://a.b/(c\")[The site] or https://a.b/c now",
                "The site or now",
            ),
            // a group nobody has closed yet hides its paragraph, not the file
            ("#figure(\n  image(\"a.png\"),\n\nAfter", "After"),
            ("Maths $x + y\n\nAfter", "Maths After"),
        ] {
            let masked = mask(source);
            same_shape(source, &masked);
            assert_eq!(words(&masked).join(" "), kept, "{source}");
        }
    }
}
