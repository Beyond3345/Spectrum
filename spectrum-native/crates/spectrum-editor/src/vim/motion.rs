//! Where Vim's motions and text objects land, on the text as a string with byte offsets.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Space,
    Word,
    Punct,
}

fn class(c: char, big: bool) -> Class {
    if c.is_whitespace() {
        Class::Space
    } else if big || c.is_alphanumeric() || c == '_' {
        Class::Word
    } else {
        Class::Punct
    }
}

/// The place after the character at `at`: a letter with its accents, or a whole emoji.
pub(super) fn next(text: &str, at: usize) -> usize {
    text[at..]
        .graphemes(true)
        .next()
        .map_or(at, |g| at + g.len())
}

pub(super) fn prev(text: &str, at: usize) -> usize {
    text[..at]
        .graphemes(true)
        .next_back()
        .map_or(at, |g| at - g.len())
}

fn char_at(text: &str, at: usize) -> Option<char> {
    text[at..].chars().next()
}

pub(super) fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// The line's end: its `\n`, or the end of the text.
pub(super) fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

pub(super) fn line_index(text: &str, at: usize) -> usize {
    text[..at].bytes().filter(|b| *b == b'\n').count()
}

pub(super) fn line_count(text: &str) -> usize {
    text.bytes().filter(|b| *b == b'\n').count() + 1
}

pub(super) fn line_offset(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    text.match_indices('\n')
        .nth(line - 1)
        .map_or_else(|| line_start(text, text.len()), |(i, _)| i + 1)
}

/// The last character of the line (where Normal mode's cursor stops), or its start when empty.
pub(super) fn last_char(text: &str, at: usize) -> usize {
    let (start, end) = (line_start(text, at), line_end(text, at));
    if end == start { start } else { prev(text, end) }
}

pub(super) fn first_non_blank(text: &str, at: usize) -> usize {
    let start = line_start(text, at);
    let end = line_end(text, at);
    text[start..end]
        .char_indices()
        .find(|(_, c)| !c.is_whitespace())
        .map_or(end, |(i, _)| start + i)
}

/// The column in characters.
pub(super) fn column(text: &str, at: usize) -> usize {
    text[line_start(text, at)..at].graphemes(true).count()
}

/// The offset at a character column of line `line`, clamped to its last character.
pub(super) fn at_column(text: &str, line: usize, column: usize, past_end: bool) -> usize {
    let start = line_offset(text, line);
    let end = line_end(text, start);
    let at = text[start..end]
        .grapheme_indices(true)
        .nth(column)
        .map_or(end, |(i, _)| start + i);
    if past_end || at < end {
        at
    } else {
        last_char(text, start)
    }
}

/// `w` / `W`: the start of the next word; an empty line counts as one.
pub(super) fn word_forward(text: &str, at: usize, big: bool) -> usize {
    let mut i = at;
    if let Some(c) = char_at(text, i) {
        let start = class(c, big);
        if start != Class::Space {
            while char_at(text, i).is_some_and(|c| class(c, big) == start) {
                i = next(text, i);
            }
        }
    }
    while let Some(c) = char_at(text, i) {
        if c == '\n' {
            i += 1;
            // an empty line stops the motion
            if char_at(text, i) == Some('\n') {
                return i;
            }
        } else if c.is_whitespace() {
            i += c.len_utf8();
        } else {
            break;
        }
    }
    i
}

/// `e` / `E`: the end of this word, or of the next one when already at an end.
pub(super) fn word_end(text: &str, at: usize, big: bool) -> usize {
    let mut i = next(text, at);
    while char_at(text, i).is_some_and(char::is_whitespace) {
        i = next(text, i);
    }
    let Some(c) = char_at(text, i) else {
        return prev(text, text.len()).max(at);
    };
    let run = class(c, big);
    loop {
        let n = next(text, i);
        match char_at(text, n) {
            Some(c) if class(c, big) == run => i = n,
            _ => return i,
        }
    }
}

/// `b` / `B`: the start of this word, or of the one before when already at a start.
pub(super) fn word_back(text: &str, at: usize, big: bool) -> usize {
    let mut i = prev(text, at);
    while i > 0 && char_at(text, i).is_some_and(char::is_whitespace) {
        // an empty line stops the motion
        if text[..i].ends_with('\n') && char_at(text, i) == Some('\n') {
            return i;
        }
        i = prev(text, i);
    }
    let Some(c) = char_at(text, i) else { return 0 };
    let run = class(c, big);
    while i > 0 {
        let p = prev(text, i);
        match char_at(text, p) {
            Some(c) if class(c, big) == run => i = p,
            _ => break,
        }
    }
    i
}

/// `ge` / `gE`: the end of the word before.
pub(super) fn word_end_back(text: &str, at: usize, big: bool) -> usize {
    let mut i = at;
    if let Some(run) = char_at(text, at)
        .map(|c| class(c, big))
        .filter(|run| *run != Class::Space)
    {
        while i > 0 && char_at(text, i).is_some_and(|c| class(c, big) == run) {
            i = prev(text, i);
        }
    } else {
        i = prev(text, i);
    }
    // an empty line counts as a word
    while i > 0
        && char_at(text, i).is_some_and(char::is_whitespace)
        && !(text[i..].starts_with('\n') && text[..i].ends_with('\n'))
    {
        i = prev(text, i);
    }
    i
}

/// `f` `F` `t` `T`: the `count`th `target` on this line, or `None`.
pub(super) fn find_char(
    text: &str,
    at: usize,
    target: char,
    forward: bool,
    till: bool,
    count: usize,
) -> Option<usize> {
    let (start, end) = (line_start(text, at), line_end(text, at));
    let found = if forward {
        let from = next(text, at);
        // `t` again from just before a match looks past it
        let from = if till && char_at(text, from) == Some(target) {
            next(text, from)
        } else {
            from
        };
        // an empty line has nothing after the cursor
        text.get(from..end)?
            .match_indices(target)
            .nth(count - 1)
            .map(|(i, _)| from + i)?
    } else {
        let to = if till && at > start && char_at(text, prev(text, at)) == Some(target) {
            prev(text, at)
        } else {
            at
        };
        text[start..to]
            .rmatch_indices(target)
            .nth(count - 1)
            .map(|(i, _)| start + i)?
    };
    Some(match (till, forward) {
        (false, _) => found,
        (true, true) => prev(text, found),
        (true, false) => next(text, found),
    })
}

const PAIRS: [(char, char); 4] = [('(', ')'), ('[', ']'), ('{', '}'), ('<', '>')];

/// The bracket pairing the one at `at`, scanning in its direction.
fn pair_of(text: &str, at: usize) -> Option<usize> {
    let c = char_at(text, at)?;
    let &(open, close) = PAIRS[..3].iter().find(|(o, cl)| c == *o || c == *cl)?;
    let mut depth = 0i32;
    if c == open {
        for (i, ch) in text[at..].char_indices() {
            depth += i32::from(ch == open) - i32::from(ch == close);
            if depth == 0 {
                return Some(at + i);
            }
        }
    } else {
        for (i, ch) in text[..=at].char_indices().rev() {
            depth += i32::from(ch == close) - i32::from(ch == open);
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// `%`: the first bracket from the cursor to the line's end, then the one pairing it.
pub(super) fn matching(text: &str, at: usize) -> Option<usize> {
    let end = line_end(text, at);
    let (i, _) = text[at..end]
        .char_indices()
        .find(|(_, c)| "()[]{}".contains(*c))?;
    pair_of(text, at + i)
}

/// `}` / `{`: the next (or previous) empty line, or the text's end (start).
pub(super) fn paragraph(text: &str, at: usize, forward: bool) -> usize {
    let mut line = line_index(text, at);
    let last = line_count(text) - 1;
    let empty = |l: usize| {
        let s = line_offset(text, l);
        line_end(text, s) == s
    };
    // leave the empty lines the cursor is in first
    loop {
        if forward {
            if line >= last {
                return text.len();
            }
            line += 1;
        } else {
            if line == 0 {
                return 0;
            }
            line -= 1;
        }
        if empty(line) && !(empty(if forward { line - 1 } else { line + 1 })) {
            return line_offset(text, line);
        }
    }
}

/// `iw` `aw` (`iW` `aW`): the word (or the white space) at `at`; `around` takes the white space
/// after it, or before it when there is none after.
pub(super) fn word_object(text: &str, at: usize, big: bool, around: bool) -> Range<usize> {
    let (ls, le) = (line_start(text, at), line_end(text, at));
    let Some(c) = char_at(text, at).filter(|c| *c != '\n') else {
        return at..at;
    };
    let run = class(c, big);
    let same = |c: char| c != '\n' && class(c, big) == run;
    let mut start = at;
    while start > ls && char_at(text, prev(text, start)).is_some_and(same) {
        start = prev(text, start);
    }
    let mut end = at;
    while end < le && char_at(text, end).is_some_and(same) {
        end = next(text, end);
    }
    if around {
        let blank = |c: char| c != '\n' && c.is_whitespace();
        let mut after = end;
        while after < le && char_at(text, after).is_some_and(blank) {
            after = next(text, after);
        }
        if after > end && run != Class::Space {
            end = after;
        } else {
            while start > ls && char_at(text, prev(text, start)).is_some_and(blank) {
                start = prev(text, start);
            }
        }
    }
    start..end
}

/// `ip` `ap`: the lines round the cursor up to a blank one, or the blank ones it is in; `around`
/// takes those that follow too, or come before when none do.
pub(super) fn paragraph_object(text: &str, at: usize, around: bool) -> Range<usize> {
    let lines: Vec<&str> = text.split('\n').collect();
    let blank = |l: usize| lines[l].trim().is_empty();
    let grow = |mut first: usize, mut last: usize, kind: bool| {
        while first > 0 && blank(first - 1) == kind {
            first -= 1;
        }
        while last + 1 < lines.len() && blank(last + 1) == kind {
            last += 1;
        }
        (first, last)
    };
    let here = line_index(text, at);
    let kind = blank(here);
    let (mut first, mut last) = grow(here, here, kind);
    if around {
        if last + 1 < lines.len() {
            last = grow(last + 1, last + 1, !kind).1;
        } else if first > 0 && !kind {
            first = grow(first - 1, first - 1, true).0;
        }
    }
    line_offset(text, first)..line_end(text, line_offset(text, last))
}

/// `i(` `a(` and the other pairs: inside (or with) the innermost pair around `at`.
pub(super) fn pair_object(text: &str, at: usize, open: char, around: bool) -> Option<Range<usize>> {
    let &(open, close) = PAIRS.iter().find(|(o, c)| open == *o || open == *c)?;
    let mut depth = 0i32;
    let mut start = None;
    let from = if char_at(text, at) == Some(close) {
        at
    } else {
        next(text, at)
    };
    for (i, c) in text[..from].char_indices().rev() {
        if c == close && i != at {
            depth += 1;
        } else if c == open {
            if depth == 0 {
                start = Some(i);
                break;
            }
            depth -= 1;
        }
    }
    let start = start?;
    let mut depth = 0i32;
    let mut end = None;
    for (i, c) in text[start..].char_indices() {
        depth += i32::from(c == open) - i32::from(c == close);
        if depth == 0 {
            end = Some(start + i);
            break;
        }
    }
    let end = end?;
    Some(if around {
        start..end + close.len_utf8()
    } else {
        start + open.len_utf8()..end
    })
}

/// `i"` `a"` and the other quotes, on the cursor's line.
pub(super) fn quote_object(
    text: &str,
    at: usize,
    quote: char,
    around: bool,
) -> Option<Range<usize>> {
    let (ls, le) = (line_start(text, at), line_end(text, at));
    let marks: Vec<usize> = text[ls..le]
        .match_indices(quote)
        .map(|(i, _)| ls + i)
        .collect();
    let pair = marks
        .chunks(2)
        .filter(|p| p.len() == 2)
        .find(|p| p[0] <= at && at <= p[1])
        .or_else(|| marks.chunks(2).find(|p| p.len() == 2 && p[0] > at))?;
    let (open, close) = (pair[0], pair[1]);
    Some(if around {
        open..close + quote.len_utf8()
    } else {
        open + quote.len_utf8()..close
    })
}
