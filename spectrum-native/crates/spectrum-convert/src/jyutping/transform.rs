//! Auto mode's copy of a file: its body in `jyutpingscope`, every line where it was.

use super::js_trim;
use super::scan::scan_lines;

/// Which file of the document is being wrapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// the main file: additions before `\begin{document}`, the scope after it
    Main,
    /// a file the body includes: wrapped whole, or a subfile's `\begin{document}…\end{document}`
    Body,
}

const OPEN: &str = "\\begin{jyutpingscope}";
const CLOSE: &str = "\\end{jyutpingscope}";

#[derive(Debug, Clone, Copy)]
struct Gap {
    from: usize,
    to: usize,
}

/// The document with its body in jyutpingscope, every line where it was (text is only added to lines): `Main` puts
/// `additions` (preamble lines) just before `\begin{document}` and opens the scope after it; `Body` wraps the whole
/// file, or a subfile's `\begin{document}…\end{document}`. The scope is closed before and opened again on the line
/// after what it can't hold (verbatim, `\verb`, a `\url` with %, catcode changes, `\input` and the like), widened to
/// the outermost group or environment around it, as a scope must close where it opened.
#[allow(clippy::needless_range_loop)]
pub fn jyutping_transform(text: &str, role: Role, additions: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let scans = scan_lines(&lines);
    let begin = scans.iter().position(|s| s.begin.is_some());
    if role == Role::Main && begin.is_none() {
        return text.to_owned();
    }
    #[allow(clippy::single_match_else)]
    let (first, last) = match begin {
        Some(first) => {
            let last = scans
                .iter()
                .enumerate()
                .skip(first)
                .find(|(_, s)| s.close.is_some())
                .map_or(lines.len() - 1, |(n, _)| n);
            (first, last)
        }
        None => {
            // its last line with anything on it, so an error at the scope's end is reported there
            let last = scans
                .iter()
                .position(|s| s.endinput.is_some())
                .unwrap_or_else(|| {
                    lines
                        .iter()
                        .rposition(|l| !js_trim(l).is_empty())
                        .unwrap_or(0)
                });
            (0, last)
        }
    };

    // depth (groups and environments) at the start of each line of the body, from just after \begin{document}
    let mut depth = vec![0i64; last + 2];
    let mut level = 0i64;
    for n in first..=last {
        depth[n] = level;
        level = (level + scans[n].delta).max(0);
    }
    depth[last + 1] = level;
    let mut gaps: Vec<Gap> = Vec::new();
    if first != last {
        for n in first..=last {
            if !scans[n].is_unsafe {
                continue;
            }
            let (mut from, mut to) = (n, n);
            while from > first && depth[from] > 0 {
                from -= 1;
            }
            while to < last && depth[to + 1] > 0 {
                to += 1;
            }
            match gaps.last_mut() {
                Some(prev) if from <= prev.to + 1 => prev.to = prev.to.max(to),
                _ => gaps.push(Gap { from, to }),
            }
        }
    }

    // what goes into each line, at its place
    let mut inserts: Vec<Vec<(usize, String)>> = vec![Vec::new(); lines.len()];
    let mut at = |n: usize, index: usize, insert: &str| inserts[n].push((index, insert.to_owned()));
    let starts_open = !gaps.iter().any(|g| g.from == first);
    let ends_open = !gaps.iter().any(|g| g.to == last);
    let opening = scans[first].begin.map_or(0, |(_, end)| end);
    if let Some((start, _)) = scans[first].begin
        && !additions.is_empty()
    {
        at(first, start, additions);
    }
    if starts_open {
        at(first, opening, OPEN);
    }
    for gap in &gaps {
        if gap.from != first {
            at(gap.from, 0, CLOSE);
        }
        // on the next line: a fragile frame's or comment's end must be alone on its line
        if gap.to != last {
            at(gap.to + 1, 0, OPEN);
        }
    }
    // a scope is typeset once read whole, so TeX (its errors and SyncTeX) puts everything in it on the line that
    // closes it: one per paragraph, closed on the blank line after it, which ends the paragraph as the blank line did
    let in_gap = |n: usize| gaps.iter().any(|g| n + 1 >= g.from && n <= g.to);
    for n in first + 1..last {
        if js_trim(lines[n]).is_empty()
            && !js_trim(lines[n - 1]).is_empty()
            && depth[n] == 0
            && !in_gap(n)
        {
            at(n, 0, &format!("{CLOSE}{OPEN}"));
        }
    }
    if ends_open {
        let end = &scans[last];
        at(last, end.close.or(end.endinput).unwrap_or(end.end), CLOSE);
    }

    lines
        .iter()
        .zip(inserts)
        .map(|(line, mut here)| {
            // from the right, so earlier places stay put; at one place, in the order added
            here.reverse();
            here.sort_by_key(|h| std::cmp::Reverse(h.0));
            let mut out = (*line).to_owned();
            for (index, insert) in here {
                out.insert_str(index, &insert);
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}
