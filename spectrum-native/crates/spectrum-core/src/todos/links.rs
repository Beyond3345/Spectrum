//! Finding what a to-do links to once the text has moved (2.8's `findLine`, `findRange`, `rangeLink`), and what a
//! row says it points at. Lines count from 1; columns are UTF-16 units from 0, as 2.8's JavaScript kept them; the
//! offsets here are UTF-8 bytes.

use super::{LineLink, MAX_TEXT, Range, truncate};

/// A range's words are at most this long; a longer selection links its line.
pub const MAX_RANGE_TEXT: usize = MAX_TEXT;

/// What a to-do keeps of its line to find it again: the line's text, trimmed, up to 120 characters.
pub fn snippet_of(line: &str) -> String {
    truncate(line.trim(), 120)
}

/// The line a to-do links to now: the line itself when it still starts with the snippet, else the nearest line
/// that does, else the line as it was.
pub fn find_line(text: &str, line: u32, snippet: Option<&str>) -> u32 {
    let Some(want) = snippet.map(str::trim).filter(|s| !s.is_empty()) else {
        return line;
    };
    let lines: Vec<&str> = text.split('\n').collect();
    let same = |n: u32| {
        n >= 1
            && lines
                .get(n as usize - 1)
                .is_some_and(|l| l.trim().starts_with(want))
    };
    if same(line) {
        return line;
    }
    (1..=u32::try_from(lines.len()).unwrap_or(u32::MAX))
        .filter(|n| same(*n))
        .min_by_key(|n| n.abs_diff(line))
        .unwrap_or(line)
}

/// A line (from 1) and its UTF-16 column (from 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// The byte offset of a line (from 1) and UTF-16 column (from 0); `None` when the text has no such place.
fn offset_of(text: &str, line: u32, col: u32) -> Option<usize> {
    let mut start = 0;
    for _ in 1..line {
        start += text[start..].find('\n')? + 1;
    }
    let end = text[start..].find('\n').map_or(text.len(), |p| start + p);
    let mut units = 0;
    for (i, c) in text[start..end].char_indices() {
        if units == col as usize {
            return Some(start + i);
        }
        units += c.len_utf16();
    }
    (units == col as usize).then_some(end)
}

fn line_col(text: &str, at: usize) -> (u32, u32) {
    let head = &text[..at];
    let line = head.matches('\n').count() + 1;
    let col = utf16_len(&head[head.rfind('\n').map_or(0, |p| p + 1)..]);
    (
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(col).unwrap_or(u32::MAX),
    )
}

/// Where byte offsets `from` and `to` are as a link keeps them.
pub fn place_of(text: &str, from: usize, to: usize) -> Place {
    let (line, col) = line_col(text, from);
    let (end_line, end_col) = line_col(text, to);
    Place {
        line,
        col,
        end_line,
        end_col,
    }
}

/// The words a range link holds, in text as it is now: where they were when they are still there, else the place
/// nearest to it, else `None` (they changed or went; no other words are taken for them).
// ponytail: a scan of the whole text per to-do; fine for a thesis, an index if files grow to megabytes
pub fn find_range(text: &str, line: u32, range: &Range) -> Option<std::ops::Range<usize>> {
    let want = range.text.as_str();
    if want.is_empty() {
        return None;
    }
    let was = offset_of(text, line, range.col);
    if let Some(at) = was
        && text[at..].starts_with(want)
    {
        return Some(at..at + want.len());
    }
    let near = was.unwrap_or(text.len());
    text.match_indices(want)
        .map(|(at, _)| at)
        .min_by_key(|at| at.abs_diff(near))
        .map(|at| at..at + want.len())
}

/// A link to the words `from..to` (bytes) of `file`: the range, its words and its first line's snippet.
pub fn range_link(text: &str, file: &str, from: usize, to: usize) -> LineLink {
    let place = place_of(text, from, to);
    let start = text[..from].rfind('\n').map_or(0, |p| p + 1);
    let end = text[from..].find('\n').map_or(text.len(), |p| from + p);
    LineLink {
        file: file.to_owned(),
        line: place.line,
        snippet: Some(snippet_of(&text[start..end])),
        range: Some(Range {
            col: place.col,
            end_line: place.end_line,
            end_col: place.end_col,
            text: text[from..to].to_owned(),
        }),
        removed: false,
        extra: serde_json::Map::new(),
    }
}

/// A link to the line holding byte offset `at`.
pub fn line_link(text: &str, file: &str, at: usize) -> LineLink {
    let at = at.min(text.len());
    let start = text[..at].rfind('\n').map_or(0, |p| p + 1);
    let end = text[at..].find('\n').map_or(text.len(), |p| at + p);
    LineLink {
        file: file.to_owned(),
        line: line_col(text, at).0,
        snippet: Some(snippet_of(&text[start..end])),
        ..LineLink::default()
    }
}

/// The words as a row quotes them: one line, at most 40 characters.
pub fn quote_of(words: &str) -> String {
    let one = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 40 {
        format!("“{}…”", truncate(&one, 39).trim_end())
    } else {
        format!("“{one}”")
    }
}

/// What a row says a line link points at: `main.tex:33`, or for a range its line or lines and its words, or that
/// they were removed (here) or changed (elsewhere) since.
pub fn range_label(
    name: &str,
    link: &LineLink,
    start: u32,
    end_line: Option<u32>,
    found: bool,
) -> String {
    let Some(range) = &link.range else {
        return format!("{name}:{start}");
    };
    let end = end_line.unwrap_or(start);
    let lines = if end > start {
        format!("lines {start} to {end}")
    } else {
        format!("line {start}")
    };
    let what = if found {
        quote_of(&range.text)
    } else if link.removed {
        "text removed".to_owned()
    } else {
        "text changed".to_owned()
    };
    format!("{name}, {lines}: {what}")
}

fn is_bib(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("bib"))
}

/// Where a key is defined: its `\label` in a `.tex` file, else its entry in a `.bib` file. (file, line from 1).
pub fn find_key<'a>(files: &[(&'a str, &str)], key: &str) -> Option<(&'a str, u32)> {
    let line_at = |text: &str, at: usize| line_col(text, at).0;
    for (path, text) in files.iter().filter(|(p, _)| !is_bib(p)) {
        let mut from = 0;
        while let Some(p) = text[from..].find("\\label") {
            let at = from + p;
            let rest = text[at + 6..].trim_start();
            if let Some(inner) = rest.strip_prefix('{')
                && let Some(close) = inner.find('}')
                && inner[..close].trim() == key
            {
                return Some((path, line_at(text, at)));
            }
            from = at + 6;
        }
    }
    for (path, text) in files
        .iter()
        .filter(|(p, _)| p.to_ascii_lowercase().ends_with(".bib"))
    {
        let mut from = 0;
        while let Some(p) = text[from..].find('@') {
            let at = from + p;
            let rest = &text[at + 1..];
            let kind = rest.len()
                - rest
                    .trim_start_matches(|c: char| c.is_alphanumeric() || c == '_')
                    .len();
            let after = rest[kind..].trim_start();
            if kind > 0
                && let Some(body) = after.strip_prefix(['{', '('])
                && let Some(comma) = body.find(',')
                && body[..comma].trim() == key
            {
                return Some((path, line_at(text, at)));
            }
            from = at + 1;
        }
    }
    None
}
