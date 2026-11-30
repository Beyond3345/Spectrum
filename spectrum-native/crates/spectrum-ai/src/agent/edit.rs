//! How the Spectrum agent changes text: an exact replacement (`edit_file`), or a unified diff (`apply_patch`).

use std::collections::HashSet;

/// What [`replace_exact`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replaced {
    pub text: String,
    /// The line of the first place changed, from 1.
    pub line: usize,
    pub count: usize,
}

fn line_at(text: &str, index: usize) -> usize {
    text[..index].matches('\n').count() + 1
}

fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| w.len() > 2)
}

/// The lines of `text` nearest to what an edit looked for, numbered, so the model can copy them as they are.
fn nearest_lines(text: &str, old: &str) -> String {
    let wanted: Vec<&str> = old.lines().filter(|l| !l.trim().is_empty()).collect();
    let sought: HashSet<&str> = words(wanted.first().copied().unwrap_or_default()).collect();
    let lines: Vec<&str> = text.split('\n').collect();
    let mut best: Option<(usize, usize)> = None;
    for (i, line) in lines.iter().enumerate() {
        let shared = words(line)
            .filter(|w| sought.contains(w))
            .collect::<HashSet<_>>()
            .len();
        if shared > best.map_or(0, |(_, most)| most) {
            best = Some((i, shared));
        }
    }
    let Some((best, _)) = best else {
        return String::new();
    };
    let from = best.saturating_sub(1);
    let to = (best + wanted.len().max(1) + 1).min(lines.len());
    let numbered: Vec<String> = lines[from..to]
        .iter()
        .enumerate()
        .map(|(i, line)| format!("{}: {line}", from + i + 1))
        .collect();
    numbered.join("\n").chars().take(1500).collect()
}

/// Where `old` is in `text`: as written, or else with other spaces at the ends of its lines and other line
/// endings.
fn spans_of(text: &str, old: &str) -> Vec<(usize, usize)> {
    let exact: Vec<(usize, usize)> = text
        .match_indices(old)
        .map(|(at, m)| (at, at + m.len()))
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    let loose: Vec<String> = old
        .split('\n')
        .map(|line| {
            regex::escape(
                line.strip_suffix('\r')
                    .unwrap_or(line)
                    .trim_end_matches([' ', '\t']),
            )
        })
        .collect();
    regex::Regex::new(&loose.join(r"[ \t]*\r?\n")).map_or_else(
        |_| Vec::new(),
        |re| {
            re.find_iter(text)
                .filter(|m| !m.is_empty())
                .map(|m| (m.start(), m.end()))
                .collect()
        },
    )
}

/// `text` with `old` replaced by `next`: once, and `old` must then be there exactly once, or with `all` every
/// time. The error says what to do: the nearest lines when it isn't there, where it is when it is there more
/// than once. `name` is the file's, for the message.
pub fn replace_exact(
    text: &str,
    old: &str,
    next: &str,
    all: bool,
    name: &str,
) -> Result<Replaced, String> {
    if old.is_empty() {
        return Err("Give the text to replace in old. For a new file, or a full rewrite, use propose_patch.".into());
    }
    if old == next {
        return Err("old and new are the same, so nothing would change.".into());
    }
    let spans = spans_of(text, old);
    if spans.is_empty() {
        let near = nearest_lines(text, old);
        let shown = if near.is_empty() {
            " ".to_owned()
        } else {
            format!(" The nearest lines are:\n{near}\n")
        };
        return Err(format!(
            "The text in old was not found in {name}, so nothing was changed.{shown}Copy the text from the file as it is (read_file {{ path, line }}), or give a shorter piece that is there once."
        ));
    }
    if spans.len() > 1 && !all {
        let lines: Vec<String> = spans
            .iter()
            .take(8)
            .map(|(at, _)| line_at(text, *at).to_string())
            .collect();
        return Err(format!(
            "The text in old is in {name} {} times (lines {}), so nothing was changed. Add the text around the one you mean so it is found once, or pass all: true to change every one.",
            spans.len(),
            lines.join(", ")
        ));
    }
    // a file with Windows line endings keeps them
    let put = if text.contains("\r\n") {
        next.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        next.to_owned()
    };
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (start, end) in &spans {
        out.push_str(&text[from..*start]);
        out.push_str(&put);
        from = *end;
    }
    out.push_str(&text[from..]);
    Ok(Replaced {
        text: out,
        line: line_at(text, spans[0].0),
        count: spans.len(),
    })
}

/// The file a unified diff names: its `+++` line, else its `---` line, without git's `a/` and `b/`.
pub fn path_from_patch(patch: &str) -> Option<String> {
    for (mark, prefix) in [("+++ ", "b/"), ("--- ", "a/")] {
        if let Some(line) = patch.lines().find_map(|l| l.strip_prefix(mark)) {
            let named = line.trim();
            return Some(named.strip_prefix(prefix).unwrap_or(named).to_owned())
                .filter(|p| !p.is_empty());
        }
    }
    None
}

struct Hunk<'a> {
    /// The line of the file it starts at, from 0.
    start: usize,
    old: Vec<&'a str>,
    new: Vec<&'a str>,
}

fn hunks(patch: &str) -> Option<Vec<Hunk<'_>>> {
    let mut found: Vec<Hunk<'_>> = Vec::new();
    for line in patch.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(head) = line.strip_prefix("@@ -") {
            let start: usize = head.split([',', ' ']).next()?.parse().ok()?;
            found.push(Hunk {
                start: start.saturating_sub(1),
                old: Vec::new(),
                new: Vec::new(),
            });
            continue;
        }
        let Some(hunk) = found.last_mut() else {
            continue;
        };
        match line.chars().next() {
            Some(' ') => {
                hunk.old.push(&line[1..]);
                hunk.new.push(&line[1..]);
            }
            Some('-') => hunk.old.push(&line[1..]),
            Some('+') => hunk.new.push(&line[1..]),
            // "\ No newline at end of file", and the blank line a patch ends with
            _ => {}
        }
    }
    (!found.is_empty()).then_some(found)
}

/// `text` with a unified diff applied, or `None` when a hunk's lines are not found: each hunk goes where it
/// says, else at the nearest place its lines are, and never where they differ.
/// ponytail: line endings are compared without `\r`, and a change of the last line's newline is not carried;
/// `edit_file` is the surer tool and the one the agent is told to use
pub fn apply_patch(text: &str, patch: &str) -> Option<String> {
    let crlf = text.contains("\r\n");
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_owned())
        .collect();
    let mut moved: isize = 0;
    for hunk in hunks(patch)? {
        let fits = |at: usize| {
            at + hunk.old.len() <= lines.len()
                && lines[at..at + hunk.old.len()]
                    .iter()
                    .zip(&hunk.old)
                    .all(|(a, b)| a == b)
        };
        let wanted = hunk
            .start
            .checked_add_signed(moved)
            .unwrap_or(0)
            .min(lines.len());
        let at = (0..=lines.len())
            .flat_map(|d| {
                [
                    wanted.checked_sub(d),
                    wanted.checked_add(d).filter(|_| d > 0),
                ]
            })
            .flatten()
            .find(|at| fits(*at))?;
        lines.splice(
            at..at + hunk.old.len(),
            hunk.new.iter().map(|l| (*l).to_owned()),
        );
        moved += isize::try_from(hunk.new.len()).ok()? - isize::try_from(hunk.old.len()).ok()?;
    }
    Some(lines.join(if crlf { "\r\n" } else { "\n" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_file_replaces_exact_text_tolerant_of_spaces_at_line_ends_and_says_where_to_look_when_it_cannot()
     {
        let text = "\\section{Intro}\nThe cat sat.  \nThe dog ran.\n\\section{End}\nThe cat sat.\n";
        let done =
            replace_exact(text, "The dog ran.", "The dog walked.", false, "main.tex").unwrap();
        assert_eq!((done.line, done.count), (3, 1));
        assert!(done.text.contains("The dog walked.\n\\section{End}"));
        // other spaces at the ends of its lines
        let loose = replace_exact(
            text,
            "The cat sat.\nThe dog ran.",
            "One line.",
            false,
            "main.tex",
        )
        .unwrap();
        assert_eq!(
            loose.text,
            "\\section{Intro}\nOne line.\n\\section{End}\nThe cat sat.\n"
        );
        let twice = replace_exact(text, "\\section", "\\chapter", false, "main.tex").unwrap_err();
        assert!(
            twice.contains("is in main.tex 2 times (lines 1, 4)"),
            "{twice}"
        );
        assert_eq!(
            replace_exact(text, "\\section", "\\chapter", true, "main.tex")
                .unwrap()
                .count,
            2
        );
        let missing =
            replace_exact(text, "The dog sprinted away.", "x", false, "main.tex").unwrap_err();
        assert!(missing.contains("was not found in main.tex"), "{missing}");
        assert!(missing.contains("3: The dog ran."), "{missing}");
        assert!(
            replace_exact(text, "zzz qqq", "x", false, "f")
                .unwrap_err()
                .contains("nothing was changed. Copy")
        );
        assert!(
            replace_exact(text, "", "x", false, "f")
                .unwrap_err()
                .contains("Give the text to replace")
        );
        assert!(
            replace_exact(text, "a", "a", false, "f")
                .unwrap_err()
                .contains("the same")
        );
        // a file with Windows line endings keeps them, and is matched from text copied without them
        let windows = replace_exact("a\r\nb\r\nc\r\n", "a\nb", "x\ny", false, "f").unwrap();
        assert_eq!(windows.text, "x\r\ny\r\nc\r\n");
        // a pattern's own characters are text
        assert_eq!(
            replace_exact("f(x)[1] + $a$", "(x)[1]", "(y)", false, "f")
                .unwrap()
                .text,
            "f(y) + $a$"
        );
    }

    #[test]
    fn a_unified_diff_applies_where_its_lines_are_and_nowhere_else() {
        let text = "one\ntwo\nthree\nfour\nfive\n";
        let patch = "--- a/sub/main.tex\n+++ b/sub/main.tex\n@@ -2,3 +2,3 @@\n two\n-three\n+THREE\n four\n";
        assert_eq!(path_from_patch(patch).as_deref(), Some("sub/main.tex"));
        assert_eq!(
            apply_patch(text, patch).unwrap(),
            "one\ntwo\nTHREE\nfour\nfive\n"
        );
        // a hunk whose line numbers are off still finds its lines; one whose lines differ does not
        let off = "@@ -40,2 +40,3 @@\n four\n+four and a half\n five\n";
        assert_eq!(
            apply_patch(text, off).unwrap(),
            "one\ntwo\nthree\nfour\nfour and a half\nfive\n"
        );
        assert_eq!(
            apply_patch(text, "@@ -1,2 +1,2 @@\n one\n-zwei\n+2\n"),
            None
        );
        assert_eq!(apply_patch(text, "not a patch"), None);
        let two = "@@ -1,1 +1,2 @@\n one\n+one and a half\n@@ -5,1 +6,1 @@\n-five\n+FIVE\n";
        assert_eq!(
            apply_patch(text, two).unwrap(),
            "one\none and a half\ntwo\nthree\nfour\nFIVE\n"
        );
        assert_eq!(
            apply_patch("a\r\nb\r\n", "@@ -1,2 +1,2 @@\n a\n-b\n+c\n").unwrap(),
            "a\r\nc\r\n"
        );
        assert_eq!(path_from_patch("@@ -1 +1 @@\n-a\n+b\n"), None);
    }
}
