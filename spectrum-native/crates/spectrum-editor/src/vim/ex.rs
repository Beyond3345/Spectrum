//! Vim's `:` commands: `:w` (2.8's one addition, saving the file), `:wq` `:x` `:q`, `:N`, `:s` and
//! `:%s`, `:d`, `:g` and `:v` with either of those, `:noh`, `:u` `:red`. What isn't here changes
//! nothing and says so.

use std::ops::Range;

use super::{Ctx, Op, Outcome, Register, T, Vim, VimMode, cursor, motion as m};

/// Runs one command line (without its `:`).
pub(super) fn run(vim: &mut Vim, line: &str, ctx: &Ctx, out: &mut Outcome) {
    let line = line.trim();
    let text = ctx.text;
    let lines = line_ranges(text);
    let last = lines.len() - 1;
    let current = m::line_index(text, vim.cursor);
    let (range, command) = split_range(line, vim, current, text, last);
    if command.is_empty() {
        if let Some((_, to)) = range {
            let to = usize::try_from(to).unwrap_or(0).min(last);
            out.ops
                .push(cursor(m::first_non_blank(text, lines[to].start)));
        }
        return;
    }
    let picked = match range {
        None => None,
        Some((a, b)) => match (usize::try_from(a), usize::try_from(b)) {
            (Ok(a), Ok(b)) if a <= b && b <= last => Some(a..b + 1),
            _ => {
                vim.message = Some((T::VimNoSuchLines, line.to_owned()));
                return;
            }
        },
    };
    let here = || picked.clone().unwrap_or(current..current + 1).collect();
    match command {
        "w" | "write" | "w!" => out.ops.push(Op::Dispatch("spectrum::SaveFile")),
        "wq" | "x" | "xit" | "wq!" => {
            out.ops.push(Op::Dispatch("spectrum::SaveFile"));
            out.ops.push(Op::Dispatch("spectrum::CloseTab"));
        }
        "q" | "quit" | "q!" => out.ops.push(Op::Dispatch("spectrum::CloseTab")),
        "noh" | "nohlsearch" => {}
        "u" | "undo" => out.ops.push(Op::Undo),
        "red" | "redo" => out.ops.push(Op::Redo),
        "d" | "delete" => delete(vim, here(), &lines, text, out),
        _ if argument(command, "s").is_some() => {
            substitute(vim, &command[1..], here(), &lines, text, out);
        }
        _ => {
            let all = picked.unwrap_or(0..lines.len());
            let done = argument(command, "g!")
                .or_else(|| argument(command, "v"))
                .map(|rest| (rest, false))
                .or_else(|| argument(command, "g").map(|rest| (rest, true)))
                .is_some_and(|(rest, matching)| {
                    global(vim, rest, matching, all, &lines, text, out)
                });
            if !done {
                vim.message = Some((T::VimNotACommand, line.to_owned()));
            }
        }
    }
}

/// Each line's place, without its break.
fn line_ranges(text: &str) -> Vec<Range<usize>> {
    let mut at = 0;
    text.split('\n')
        .map(|line| {
            let range = at..at + line.len();
            at = range.end + 1;
            range
        })
        .collect()
}

/// What follows a command that takes `/pattern/`, from its delimiter.
fn argument<'a>(command: &'a str, name: &str) -> Option<&'a str> {
    command
        .strip_prefix(name)
        .filter(|rest| rest.starts_with(|c: char| !c.is_alphanumeric() && c != ' ' && c != '!'))
}

/// A leading `%`, `N` or `N,M` as 0-based lines, which may not be in the file, and the command
/// after it.
fn split_range<'a>(
    line: &'a str,
    vim: &Vim,
    current: usize,
    text: &str,
    last: usize,
) -> (Option<(isize, isize)>, &'a str) {
    let address = |s: &'a str| address(s, vim, current, text, last);
    if let Some(rest) = line.strip_prefix('%') {
        return (Some((0, last.cast_signed())), rest.trim_start());
    }
    let Some((from, rest)) = address(line) else {
        return (None, line);
    };
    let Some(after) = rest.strip_prefix(',') else {
        return (Some((from, from)), rest.trim_start());
    };
    let (to, rest) = address(after.trim_start()).unwrap_or((current.cast_signed(), after));
    (Some((from, to)), rest.trim_start())
}

/// One line at the front of `s`, and what follows it: a number, `.`, `$`, or `'<` and `'>` for the
/// lines selected; then any `+N` and `-N`.
fn address<'a>(
    s: &'a str,
    vim: &Vim,
    current: usize,
    text: &str,
    last: usize,
) -> Option<(isize, &'a str)> {
    let number = |s: &'a str| {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        let n = (end > 0).then(|| s[..end].parse::<isize>().unwrap_or(isize::MAX));
        (n, &s[end..])
    };
    let selected = matches!(vim.mode, VimMode::Visual | VimMode::VisualLine);
    let (line, rest) = if let Some(rest) = s.strip_prefix('.') {
        (current, rest)
    } else if let Some(rest) = s.strip_prefix('$') {
        (last, rest)
    } else if let Some(rest) = s.strip_prefix("'<").filter(|_| selected) {
        (m::line_index(text, vim.anchor.min(vim.cursor)), rest)
    } else if let Some(rest) = s.strip_prefix("'>").filter(|_| selected) {
        (m::line_index(text, vim.anchor.max(vim.cursor)), rest)
    } else if let (Some(n), rest) = number(s) {
        // line 0 is before the first
        return Some(offsets(n - 1, rest, number));
    } else if s.starts_with(['+', '-']) {
        (current, s)
    } else {
        return None;
    };
    Some(offsets(line.cast_signed(), rest, number))
}

/// The `+N` and `-N` after a line's number.
fn offsets<'a>(
    mut line: isize,
    mut rest: &'a str,
    number: impl Fn(&'a str) -> (Option<isize>, &'a str),
) -> (isize, &'a str) {
    while let Some(sign) = rest.chars().next().filter(|c| "+-".contains(*c)) {
        let (n, after) = number(&rest[1..]);
        let n = n.unwrap_or(1);
        line = line.saturating_add(if sign == '+' { n } else { -n });
        rest = after;
    }
    (line, rest)
}

/// Compiles a pattern, or the last one searched for when it is empty; says why it can't.
fn compile(vim: &mut Vim, pattern: &str, ignore_case: bool) -> Option<regex::Regex> {
    let pattern = if pattern.is_empty() {
        let Some((last, _)) = &vim.last_search else {
            vim.message = Some((T::VimNoSearch, String::new()));
            return None;
        };
        last.clone()
    } else {
        pattern.to_owned()
    };
    let flags = if ignore_case { "(?i)" } else { "" };
    if let Ok(re) = regex::Regex::new(&format!("{flags}{pattern}")) {
        vim.last_search = Some((pattern, true));
        Some(re)
    } else {
        vim.message = Some((T::VimBadPattern, pattern));
        None
    }
}

/// Takes whole lines out (`picked`, in order), into the register `p` puts back.
fn delete(
    vim: &mut Vim,
    picked: Vec<usize>,
    lines: &[Range<usize>],
    text: &str,
    out: &mut Outcome,
) {
    let taken: Vec<&str> = picked.iter().map(|l| &text[lines[*l].clone()]).collect();
    vim.store(
        Register {
            text: taken.join("\n"),
            linewise: true,
        },
        false,
    );
    let mut removed: Vec<Range<usize>> = Vec::new();
    for line in picked {
        let Range { start, end } = lines[line];
        match removed.last_mut() {
            Some(run) if run.end == start => run.end = end + 1,
            _ => removed.push(start..end + 1),
        }
    }
    // the last line has no break after it: the one before it goes
    if let Some(run) = removed.last_mut().filter(|run| run.end > text.len()) {
        *run = run.start.saturating_sub(1)..text.len();
    }
    let mut after = text.to_owned();
    for run in removed.iter().rev() {
        after.replace_range(run.clone(), "");
    }
    let earlier: usize = removed
        .iter()
        .rev()
        .skip(1)
        .map(ExactSizeIterator::len)
        .sum();
    let at = removed.last().map_or(0, |run| run.start - earlier);
    let at = m::first_non_blank(&after, m::line_start(&after, at.min(after.len())));
    out.ops.push(Op::Edit {
        edits: removed.into_iter().map(|r| (r, String::new())).collect(),
        cursor: at,
    });
}

/// `g/pattern/command` over a range: `:d` or `:s` on the lines with a match (`:v` and `:g!`,
/// those without). False for any other command.
fn global(
    vim: &mut Vim,
    rest: &str,
    matching: bool,
    range: Range<usize>,
    lines: &[Range<usize>],
    text: &str,
    out: &mut Outcome,
) -> bool {
    let parts = split_unescaped(rest, 2);
    let command = parts.get(1).map_or("", |c| c.trim());
    let deletes = matches!(command, "d" | "delete");
    if !deletes && argument(command, "s").is_none() {
        return false;
    }
    let Some(re) = compile(vim, &parts[0], false) else {
        return true;
    };
    let picked: Vec<usize> = range
        .filter(|l| re.is_match(&text[lines[*l].clone()]) == matching)
        .collect();
    if picked.is_empty() {
        vim.message = Some((T::VimPatternNotFound, parts[0].clone()));
    } else if deletes {
        delete(vim, picked, lines, text, out);
    } else {
        substitute(vim, &command[1..], picked, lines, text, out);
    }
    true
}

/// `s/pattern/replacement/flags` over some lines: `g` for every match on a line, `i` to ignore
/// case, `e` to say nothing when there is no match. `&` and `\1` in the replacement as in Vim.
fn substitute(
    vim: &mut Vim,
    rest: &str,
    picked: Vec<usize>,
    lines: &[Range<usize>],
    text: &str,
    out: &mut Outcome,
) {
    let parts = split_unescaped(rest, 3);
    let flags = parts.get(2).map_or("", |f| f.trim());
    if let Some(flag) = flags.chars().find(|c| !"giIe".contains(*c)) {
        vim.message = Some((T::VimBadFlag, flag.to_string()));
        return;
    }
    let Some(re) = compile(vim, &parts[0], flags.contains('i')) else {
        return;
    };
    let with = vim_replacement(parts.get(1).map_or("", String::as_str));
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for line in picked {
        let body = &text[lines[line].clone()];
        let replaced = if flags.contains('g') {
            re.replace_all(body, with.as_str())
        } else {
            re.replace(body, with.as_str())
        };
        if replaced != body {
            edits.push((lines[line].clone(), replaced.into_owned()));
        }
    }
    if let Some((last, before)) = edits.split_last() {
        // the cursor goes to the start of the last line changed (as moved by the edits above it)
        let shift: isize = before
            .iter()
            .map(|(r, t)| t.len().cast_signed() - r.len().cast_signed())
            .sum();
        let cursor = last.0.start.saturating_add_signed(shift);
        out.ops.push(Op::Edit { edits, cursor });
    } else if !flags.contains('e') {
        let pattern = vim.last_search.clone().map(|(p, _)| p).unwrap_or_default();
        vim.message = Some((T::VimPatternNotFound, pattern));
    }
}

/// The parts after a leading delimiter, split where it isn't escaped with a backslash (`\/` stays
/// a `/`); the last of `limit` parts is the rest as it stands.
fn split_unescaped(s: &str, limit: usize) -> Vec<String> {
    let mut chars = s.chars();
    let delim = chars.next();
    let mut parts = Vec::new();
    let mut part = String::new();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                next if next == delim => part.extend(next),
                next => {
                    part.push('\\');
                    part.extend(next);
                }
            }
        } else if Some(c) == delim {
            parts.push(std::mem::take(&mut part));
            if parts.len() + 1 == limit {
                part.push_str(chars.as_str());
                break;
            }
        } else {
            part.push(c);
        }
    }
    parts.push(part);
    parts
}

/// Vim's replacement (`&` the match, `\1` a group, `\&` a literal `&`, `\r` a new line) as the
/// regex crate's.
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
                Some('n' | 'r') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('$') => out.push_str("$$"),
                Some(other) => out.push(other),
                None => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    out
}
