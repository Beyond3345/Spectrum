//! Vim's `:` commands: `:w` (2.8's one addition, saving the file), `:wq` `:x` `:q`, `:N`, `:s` and
//! `:%s`, `:noh`, `:u` `:red`, `:d`.

use super::{Ctx, Op, Outcome, Vim, cursor, motion as m};

/// Runs one command line (without its `:`).
pub(super) fn run(vim: &mut Vim, line: &str, ctx: &Ctx, out: &mut Outcome) {
    let line = line.trim();
    let text = ctx.text;
    if let Ok(n) = line.parse::<usize>() {
        let line = n.saturating_sub(1).min(m::line_count(text) - 1);
        out.ops
            .push(cursor(m::first_non_blank(text, m::line_offset(text, line))));
        return;
    }
    let (range, command) = split_range(line, ctx);
    match command {
        "w" | "write" | "w!" => out.ops.push(Op::Dispatch("spectrum::SaveFile")),
        "wq" | "x" | "xit" | "wq!" => {
            out.ops.push(Op::Dispatch("spectrum::SaveFile"));
            out.ops.push(Op::Dispatch("spectrum::CloseTab"));
        }
        "q" | "quit" | "q!" => out.ops.push(Op::Dispatch("spectrum::CloseTab")),
        "" | "noh" | "nohlsearch" => {}
        "u" | "undo" => out.ops.push(Op::Undo),
        "red" | "redo" => out.ops.push(Op::Redo),
        "d" | "delete" => {
            let (first, last) = range.unwrap_or_else(|| {
                let l = m::line_index(text, ctx.cursor);
                (l, l)
            });
            let start = m::line_offset(text, first);
            let end = m::line_end(text, m::line_offset(text, last));
            let removed = if end < text.len() {
                start..end + 1
            } else {
                start.saturating_sub(usize::from(start > 0))..end
            };
            let after = format!("{}{}", &text[..removed.start], &text[removed.end..]);
            let at = m::first_non_blank(
                &after,
                m::line_start(&after, removed.start.min(after.len())),
            );
            out.ops.push(Op::Edit {
                edits: vec![(removed, String::new())],
                cursor: at,
            });
        }
        s if s.starts_with('s') && s[1..].starts_with(|c: char| !c.is_alphanumeric()) => {
            substitute(vim, &s[1..], range, ctx, out);
        }
        _ => vim.message = Some(format!("Not an editor command: {line}")),
    }
}

/// A leading `%`, `.`, `N` or `N,M` as 0-based lines, and the command after it.
fn split_range<'a>(line: &'a str, ctx: &Ctx) -> (Option<(usize, usize)>, &'a str) {
    let text = ctx.text;
    let last = m::line_count(text) - 1;
    if let Some(rest) = line.strip_prefix('%') {
        return (Some((0, last)), rest);
    }
    let current = m::line_index(text, ctx.cursor);
    let number = |s: &str| -> Option<usize> {
        if s == "." {
            Some(current)
        } else if s == "$" {
            Some(last)
        } else {
            s.parse::<usize>()
                .ok()
                .map(|n| n.saturating_sub(1).min(last))
        }
    };
    let end = line
        .find(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.' || c == '$'))
        .unwrap_or(line.len());
    let (spec, rest) = line.split_at(end);
    if spec.is_empty() {
        return (None, rest);
    }
    let range = match spec.split_once(',') {
        Some((a, b)) => number(a).zip(number(b)),
        None => number(spec).map(|n| (n, n)),
    };
    (range, rest)
}

/// `s/pattern/replacement/flags` over the lines in range (the cursor's line by default): `g` for
/// every match on a line, `i` to ignore case. `&` and `\1` in the replacement as in Vim.
fn substitute(
    vim: &mut Vim,
    rest: &str,
    range: Option<(usize, usize)>,
    ctx: &Ctx,
    out: &mut Outcome,
) {
    let text = ctx.text;
    let Some(delim) = rest.chars().next() else {
        return;
    };
    let parts = split_unescaped(&rest[delim.len_utf8()..], delim);
    let pattern = parts.first().cloned().unwrap_or_default();
    let replacement = parts.get(1).cloned().unwrap_or_default();
    let flags = parts.get(2).cloned().unwrap_or_default();
    let pattern = if pattern.is_empty() {
        vim.last_search.clone().map(|(p, _)| p).unwrap_or_default()
    } else {
        pattern
    };
    let pattern = if flags.contains('i') {
        format!("(?i){pattern}")
    } else {
        pattern
    };
    let Ok(re) = regex::Regex::new(&pattern) else {
        vim.message = Some(format!("Bad pattern: {pattern}"));
        return;
    };
    let with = vim_replacement(&replacement);
    let (first, last) = range.unwrap_or_else(|| {
        let l = m::line_index(text, ctx.cursor);
        (l, l)
    });
    let mut edits = Vec::new();
    let mut last_line_start = None;
    for line in first..=last {
        let start = m::line_offset(text, line);
        let end = m::line_end(text, start);
        let body = &text[start..end];
        let replaced = if flags.contains('g') {
            re.replace_all(body, with.as_str())
        } else {
            re.replace(body, with.as_str())
        };
        if replaced != body {
            edits.push((start..end, replaced.into_owned()));
            last_line_start = Some(start);
        }
    }
    match last_line_start {
        Some(_) => {
            // the cursor goes to the start of the last line changed (as moved by the edits above it)
            let shift: isize = edits[..edits.len() - 1]
                .iter()
                .map(|(r, t): &(std::ops::Range<usize>, String)| {
                    t.len().cast_signed() - r.len().cast_signed()
                })
                .sum();
            let (r, _) = &edits[edits.len() - 1];
            let at = r.start.saturating_add_signed(shift);
            out.ops.push(Op::Edit { edits, cursor: at });
        }
        None => vim.message = Some(format!("Pattern not found: {pattern}")),
    }
}

/// Splits on `delim` where it isn't escaped with a backslash (`\/` stays a `/`).
fn split_unescaped(s: &str, delim: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some(n) if n == delim => parts.last_mut().map(|p| p.push(n)),
                Some(n) => parts.last_mut().map(|p| {
                    p.push('\\');
                    p.push(n);
                }),
                None => None,
            };
        } else if c == delim {
            parts.push(String::new());
        } else if let Some(p) = parts.last_mut() {
            p.push(c);
        }
    }
    parts
}

/// Vim's replacement (`&` the match, `\1` a group, `\&` a literal `&`) as the regex crate's.
fn vim_replacement(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '$' => out.push_str("$$"),
            '&' => out.push_str("${0}"),
            '\\' => match chars.next() {
                Some(d) if d.is_ascii_digit() => {
                    out.push_str("${");
                    out.push(d);
                    out.push('}');
                }
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    out
}
