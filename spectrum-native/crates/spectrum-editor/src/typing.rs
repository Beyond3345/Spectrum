//! Smarter typing, as 2.8's `smartTyping.ts` and `CodeMirror`'s `closeBrackets` and Markdown list
//! keys did it: Return carries a list on, maths delimiters come in pairs, brackets close
//! themselves. Each function looks at one cursor and returns the one edit to make instead of the
//! plain one, or `None` to type as usual. Pure: no GPUI.

#[cfg(test)]
mod tests;

use std::ops::Range;

use crate::tex_context::{Mode, tex_context};
use crate::{Buffer, Language};

/// One edit and where the cursor goes after it (an offset in the text after the edit).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Typed {
    pub range: Range<usize>,
    pub text: String,
    pub cursor: usize,
}

impl Typed {
    pub(crate) fn insert(at: usize, text: impl Into<String>, cursor_after: usize) -> Self {
        Self {
            range: at..at,
            text: text.into(),
            cursor: at + cursor_after,
        }
    }

    /// No edit: the cursor moves from `at` to `to`.
    fn step(at: usize, to: usize) -> Self {
        Self {
            range: at..at,
            text: String::new(),
            cursor: to,
        }
    }
}

/// What a sized delimiter on the left is closed by on the right.
const SIZED: [(&str, &str); 5] = [
    ("\\left", "\\right"),
    ("\\bigl", "\\bigr"),
    ("\\Bigl", "\\Bigr"),
    ("\\biggl", "\\biggr"),
    ("\\Biggl", "\\Biggr"),
];
const DELIMS: [(&str, &str); 4] = [("(", ")"), ("[", "]"), ("|", "|"), ("\\{", "\\}")];

/// The line around `pos`: (where it starts, the text before `pos`, the text after it).
fn around(buffer: &Buffer, pos: usize) -> (usize, String, String) {
    let line = buffer.line_range(buffer.offset_to_point(pos).line);
    (
        line.start,
        buffer.slice(line.start..pos).to_string(),
        buffer.slice(pos..line.end).to_string(),
    )
}

/// Whether the text ends in an odd run of backslashes: what comes next is a command (`\(`), not
/// text after a line break (`\\[2pt]`).
fn odd_slashes(before: &str) -> bool {
    before.bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 1
}

/// How often a command appears, not as the start of a longer name.
fn count_command(text: &str, name: &str) -> usize {
    text.match_indices(name)
        .filter(|(at, _)| {
            text.as_bytes()
                .get(at + name.len())
                .is_none_or(|b| !(b.is_ascii_alphabetic() || *b == b'@'))
        })
        .count()
}

/// Whether the end of `text` is in Typst maths: an odd number of unescaped `$`.
// ponytail: a $ in a raw block or a string counts too, as in 2.8
fn typst_in_maths(text: &str) -> bool {
    let mut inside = false;
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b == b'\\' {
            bytes.next();
        } else if b == b'$' {
            inside = !inside;
        }
    }
    inside
}

fn maths_mode(language: Language, buffer: &Buffer, pos: usize) -> Mode {
    if language == Language::Latex {
        // ponytail: scans the file to the cursor (a few ms at 20,000 lines), on `$` and Return only
        tex_context(&buffer.text(), pos).mode
    } else if typst_in_maths(&buffer.slice(0..pos).to_string()) {
        Mode::Math
    } else {
        Mode::Text
    }
}

/// Typing `typed` at a cursor when maths delimiters pair (LaTeX and Typst; Markdown's `$` is
/// often money). `$` outside maths before a space or the end of a phrase gives `$$`; `$` in
/// `$|$` makes display maths (LaTeX); `$` before a closing `$` steps over it; `\(` and `\[`
/// bring `\)` and `\]`; `( [ |` and `\{` after `\left` or `\bigl` and the like bring `\right`
/// or `\bigr` with the same; typing a closer that is already there steps over it. A pair is
/// only added while its line has fewer closers than openers.
pub(crate) fn paired_input(
    language: Language,
    buffer: &Buffer,
    pos: usize,
    typed: &str,
) -> Option<Typed> {
    if !matches!(language, Language::Latex | Language::Typst) {
        return None;
    }
    let (_, before, after) = around(buffer, pos);
    let latex = language == Language::Latex;
    if typed == "$" {
        let mode = if odd_slashes(&before) {
            Mode::Both
        } else {
            maths_mode(language, buffer, pos)
        };
        if mode == Mode::Both {
            return None;
        }
        if mode == Mode::Math && after.starts_with('$') {
            // an empty $|$ becomes display maths; otherwise this $ is the closer that's there
            let mut back = before.bytes().rev();
            let empty = latex
                && back.next() == Some(b'$')
                && back.next().is_none_or(|b| b != b'\\' && b != b'$');
            return Some(if empty {
                Typed::insert(pos, "$$", 1)
            } else {
                Typed::step(pos, pos + 1)
            });
        }
        let ends_phrase = after.chars().next().is_none_or(|c| {
            c.is_whitespace() || matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}')
        });
        return (mode == Mode::Text && ends_phrase).then(|| Typed::insert(pos, "$$", 1));
    }
    if !latex {
        return None;
    }
    // a closer that's there already: typing it steps over (\ then ) over \), \right) over \right)
    if matches!(typed, ")" | "]" | "|" | "}") {
        let prefixes = std::iter::once("\\".to_owned()).chain(
            SIZED
                .iter()
                .flat_map(|(_, right)| [(*right).to_owned(), format!("{right}\\")]),
        );
        for prefix in prefixes {
            let closer = format!("{prefix}{typed}");
            if !before.ends_with(&prefix) || !after.starts_with(&closer) {
                continue;
            }
            if prefix == "\\" && !odd_slashes(&before) {
                continue;
            }
            return Some(Typed {
                range: pos..pos + closer.len(),
                text: typed.to_owned(),
                cursor: pos + 1,
            });
        }
    }
    let line = format!("{before}{after}");
    if matches!(typed, "(" | "[") && odd_slashes(&before) {
        let closer = if typed == "(" { "\\)" } else { "\\]" };
        let open = line.matches(&format!("\\{typed}")).count() + 1;
        return Some(if open > line.matches(closer).count() {
            Typed::insert(pos, format!("{typed}{closer}"), 1)
        } else {
            Typed::insert(pos, typed, 1)
        });
    }
    // \left( and the like; \left\{ is typed as \left\ then {
    for (left, right) in SIZED {
        let brace = typed == "{" && before.ends_with(&format!("{left}\\"));
        if !(brace || before.ends_with(left) && matches!(typed, "(" | "[" | "|")) {
            continue;
        }
        // \\left is a line break and the word "left"
        if odd_slashes(&before[..before.len() - left.len() - usize::from(brace)]) {
            continue;
        }
        let pair = count_command(&line, left) > count_command(&line, right);
        let closer = if brace {
            "\\}"
        } else {
            DELIMS
                .iter()
                .find(|(o, _)| *o == typed)
                .map_or("", |(_, c)| c)
        };
        return Some(if pair {
            Typed::insert(pos, format!("{typed}{right}{closer}"), 1)
        } else {
            Typed::insert(pos, typed, 1)
        });
    }
    None
}

/// Backspace in an empty pair takes its closer too: `$|$`, `\(|\)`, `\[|\]`, `\left(|\right)`
/// and the like.
pub(crate) fn delete_pair(language: Language, buffer: &Buffer, pos: usize) -> Option<Typed> {
    if pos == 0 || !matches!(language, Language::Latex | Language::Typst) {
        return None;
    }
    let (_, before, after) = around(buffer, pos);
    let mut closer = String::new();
    // an opening $ (maths starts at the cursor), not the closer of $x$|$y$
    if before.ends_with('$')
        && after.starts_with('$')
        && !odd_slashes(&before[..before.len() - 1])
        && maths_mode(language, buffer, pos) == Mode::Math
    {
        closer.push('$');
    } else if language == Language::Latex {
        if (before.ends_with('(') || before.ends_with('['))
            && before[..before.len() - 1].ends_with('\\')
            && odd_slashes(&before[..before.len() - 1])
        {
            if before.ends_with('(') { "\\)" } else { "\\]" }.clone_into(&mut closer);
        }
        for (left, right) in SIZED {
            for (open, close) in DELIMS {
                if before.ends_with(&format!("{left}{open}"))
                    && after.starts_with(&format!("{right}{close}"))
                {
                    closer = format!("{right}{close}");
                }
            }
        }
        if !after.starts_with(&closer) {
            closer.clear();
        }
    }
    if closer.is_empty() {
        return None;
    }
    // the opener's last character (\left\{ goes back to \left\), and the whole closer
    let start = before
        .char_indices()
        .next_back()
        .map_or(pos, |(at, _)| pos - (before.len() - at));
    Some(Typed {
        range: start..pos + closer.len(),
        text: String::new(),
        cursor: start,
    })
}

/// The list kinds Return carries on.
fn list_item(language: Language, line: &str) -> Option<(usize, String, usize, bool)> {
    // (indent length, marker as typed, length of indent + marker + spaces, empty marker label)
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    let rest = &line[indent..];
    let spaces = |s: &str| s.len() - s.trim_start_matches([' ', '\t']).len();
    match language {
        Language::Latex => {
            let after = rest.strip_prefix("\\item")?;
            if after
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'@')
            {
                return None;
            }
            let label = after
                .strip_prefix('[')
                .and_then(|s| s.find([']', '\n']).filter(|n| s.as_bytes()[*n] == b']'))
                .map_or(0, |n| n + 2);
            let marker = &rest[..5 + label];
            let len = indent + marker.len() + spaces(&after[label..]);
            Some((indent, marker.to_owned(), len, label == 0 || label == 2))
        }
        Language::Typst => {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            let marker_len = if digits > 0 && rest.as_bytes().get(digits) == Some(&b'.') {
                digits + 1
            } else if rest.starts_with(['-', '+', '/']) {
                1
            } else {
                return None;
            };
            let gap = spaces(&rest[marker_len..]);
            (gap > 0).then(|| {
                (
                    indent,
                    rest[..marker_len].to_owned(),
                    indent + marker_len + gap,
                    true,
                )
            })
        }
        _ => None,
    }
}

/// Return at a cursor on a list item: the next item at the same indent, taking what was after
/// the cursor with it. An item with nothing in it ends the list: its marker goes. In LaTeX only
/// in itemize, enumerate or description (the innermost environment), where a description's
/// next item is `\item[]` with the cursor in the brackets; Typst's `-`, `+`, `1.` and `/`.
pub(crate) fn continue_list(language: Language, buffer: &Buffer, pos: usize) -> Option<Typed> {
    if language == Language::Markdown {
        return continue_markdown(buffer, pos);
    }
    let (start, before, after) = around(buffer, pos);
    let line = format!("{before}{after}");
    let (indent, marker, len, label_empty) = list_item(language, &line)?;
    if before.len() < len {
        return None;
    }
    let mut env = String::new();
    if language == Language::Latex {
        let context = tex_context(&buffer.text(), pos);
        env = context.open_envs.last().cloned().unwrap_or_default();
        let list = ["itemize", "enumerate", "description"]
            .iter()
            .any(|l| env == *l || env.strip_suffix('*') == Some(l));
        if !list || context.mode != Mode::Text {
            return None;
        }
    }
    if line[len..].trim().is_empty() && label_empty {
        let at = start + indent;
        return Some(Typed {
            range: at..start + line.len(),
            text: String::new(),
            cursor: at,
        });
    }
    let next = match language {
        Language::Typst => marker
            .strip_suffix('.')
            .and_then(|n| n.parse::<u64>().ok())
            .map_or(marker.clone(), |n| format!("{}.", n + 1)),
        _ if env.starts_with("description") => "\\item[]".to_owned(),
        _ => "\\item".to_owned(),
    };
    // spaces before the cursor stay out of the new item
    let from = start + before.trim_end().len();
    let text = format!("\n{}{next} ", &line[..indent]);
    let cursor = from + text.len() - if next == "\\item[]" { 2 } else { 0 };
    Some(Typed {
        range: from..pos,
        text,
        cursor,
    })
}

/// Return at the end of `\begin{name}` (with any `[options]` or `{arguments}`) closes the
/// environment at the same indent, the cursor on an indented line between, unless the document
/// already closes it: 2.8's `closeEnvironment`.
pub(crate) fn close_environment(buffer: &Buffer, pos: usize) -> Option<Typed> {
    let (_, before, after) = around(buffer, pos);
    if !after.is_empty() {
        return None;
    }
    let code = crate::completion::without_comments(&before);
    let rest = code.trim_end();
    let open = rest.rfind("\\begin{")?;
    let name_end = open + 7 + rest[open + 7..].find('}')?;
    let name = &rest[open + 7..name_end];
    if name.is_empty() || name.contains('{') || !only_arguments(&rest[name_end + 1..]) {
        return None;
    }
    let text = buffer.text();
    let count = |word: &str| text.matches(&format!("\\{word}{{{name}}}")).count();
    if count("begin") <= count("end") {
        return None;
    }
    let base: String = before
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    let inner = format!("{base}    ");
    Some(Typed::insert(
        pos,
        format!("\n{inner}\n{base}\\end{{{name}}}"),
        1 + inner.len(),
    ))
}

/// Whether `rest` is nothing but `[options]` and `{arguments}` (no nesting), as 2.8's pattern.
fn only_arguments(rest: &str) -> bool {
    let mut s = rest.trim_start();
    while !s.is_empty() {
        let close = match s.as_bytes()[0] {
            b'[' => ']',
            b'{' => '}',
            _ => return false,
        };
        let Some(end) = s.find(close) else {
            return false;
        };
        if close == '}' && s[1..end].contains('{') {
            return false;
        }
        s = s[end + 1..].trim_start();
    }
    true
}

/// Markdown, as `CodeMirror`'s Markdown mode carried lists and quotes on: `-`, `*`, `+`, `1.` and
/// `1)` (counting on), task items (a new one unticked) and `>` quotes. Not in a code fence.
fn continue_markdown(buffer: &Buffer, pos: usize) -> Option<Typed> {
    let (start, before, after) = around(buffer, pos);
    // ponytail: counts fences above the cursor on every Return in a list; a tree query if slow
    let fences = (0..buffer.offset_to_point(start).line)
        .filter(|line| {
            let text = buffer.line(*line).to_string();
            let text = text.trim_start();
            text.starts_with("```") || text.starts_with("~~~")
        })
        .count();
    if fences % 2 == 1 {
        return None;
    }
    let line = format!("{before}{after}");
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    let rest = &line[indent..];
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let (marker, next) = if digits > 0 && matches!(rest.as_bytes().get(digits), Some(b'.' | b')')) {
        let n: u64 = rest[..digits].parse().ok()?;
        let delimiter = &rest[digits..=digits];
        (&rest[..=digits], format!("{}{delimiter}", n + 1))
    } else if rest.starts_with(['-', '*', '+', '>']) {
        (&rest[..1], rest[..1].to_owned())
    } else {
        return None;
    };
    let after_marker = &rest[marker.len()..];
    let gap = after_marker.len() - after_marker.trim_start_matches([' ', '\t']).len();
    if gap == 0 && marker != ">" {
        return None;
    }
    let spacing = &after_marker[..gap];
    let mut len = indent + marker.len() + gap;
    let mut next = format!("{next}{spacing}");
    let task = &line[len..];
    if marker != ">"
        && (task.starts_with("[ ] ") || task.starts_with("[x] ") || task.starts_with("[X] "))
    {
        len += 4;
        next.push_str("[ ] ");
    }
    if before.len() < len {
        return None;
    }
    if line[len..].trim().is_empty() {
        return Some(Typed {
            range: start + indent..start + line.len(),
            text: String::new(),
            cursor: start + indent,
        });
    }
    let from = start + before.trim_end().len();
    let text = format!("\n{}{next}", &line[..indent]);
    Some(Typed {
        range: from..pos,
        cursor: from + text.len(),
        text,
    })
}

/// The brackets that close themselves, per kind of file (2.8's `PAIRS`; `CodeMirror`'s default
/// for others). `'` is an apostrophe or a closing quote in writing, so `''` gives two quotes.
fn pairs(language: Option<Language>) -> &'static [(char, char)] {
    match language {
        Some(Language::Latex | Language::Markdown) => &[('(', ')'), ('[', ']'), ('{', '}')],
        Some(Language::Typst) => &[('(', ')'), ('[', ']'), ('{', '}'), ('"', '"')],
        _ => &[('(', ')'), ('[', ']'), ('{', '}'), ('\'', '\''), ('"', '"')],
    }
}

/// What a bracket typed at a cursor does (`CodeMirror`'s `closeBrackets`): an opener before white
/// space, a closer or the end of the line brings its closer; a closer this editor added steps
/// over itself (`closed` holds where those are). `Some((edit, closer added at))`.
pub(crate) fn bracket_input(
    language: Option<Language>,
    buffer: &Buffer,
    pos: usize,
    typed: &str,
    closed: &[usize],
) -> Option<(Typed, Option<usize>)> {
    let mut chars = typed.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let pairs = pairs(language);
    let (_, before, after) = around(buffer, pos);
    let next = after.chars().next();
    if next == Some(c) && closed.contains(&pos) && pairs.iter().any(|(_, close)| *close == c) {
        return Some((Typed::step(pos, pos + c.len_utf8()), None));
    }
    let (open, close) = *pairs.iter().find(|(open, _)| *open == c)?;
    let free = next.is_none_or(|n| n.is_whitespace() || ")]}:;>".contains(n));
    if open == close {
        // a quote: not straight after a word, nor before one
        let prev = before.chars().next_back();
        if !free || prev.is_some_and(|p| p.is_alphanumeric() || p == open) {
            return None;
        }
    } else if !free {
        return None;
    }
    Some((
        Typed::insert(pos, format!("{open}{close}"), open.len_utf8()),
        Some(pos + open.len_utf8()),
    ))
}

/// The pair a bracket typed over a selection wraps it in (and `$` in LaTeX and Typst).
pub(crate) fn wrapping(language: Option<Language>, typed: &str) -> Option<(char, char)> {
    let mut chars = typed.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if c == '$' && matches!(language, Some(Language::Latex | Language::Typst)) {
        return Some(('$', '$'));
    }
    pairs(language).iter().copied().find(|(open, _)| *open == c)
}

/// Backspace between an opener and its closer (`(|)`) takes both, as `CodeMirror`'s did.
pub(crate) fn bracket_backspace(
    language: Option<Language>,
    buffer: &Buffer,
    pos: usize,
) -> Option<Typed> {
    let (_, before, after) = around(buffer, pos);
    let open = before.chars().next_back()?;
    let close = after.chars().next()?;
    pairs(language).contains(&(open, close)).then(|| Typed {
        range: pos - open.len_utf8()..pos + close.len_utf8(),
        text: String::new(),
        cursor: pos - open.len_utf8(),
    })
}
