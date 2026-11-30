//! Hand-written lines in a picture that is worked out, not transcribed (N21). A structure's code
//! is its solved drawing and a form's is computed from its fields, so there is no reading a typed
//! line back into the model. What is typed is kept instead as the difference from the picture the
//! drawing writes by itself: lines added stay after the line they followed, and a line changed
//! or removed stays so for as long as the drawing still writes the line it replaced. Putting the
//! difference back gives the typed text exactly, and after the drawing changes no kept line is
//! lost: one whose place is gone goes just above the picture's last line.

use crate::format::js_trim_end;
use crate::studio::{Anchor, RawBlock};
use std::collections::HashMap;

/// A picture as the frame hands it to `parse`: the body the studio writes, ending in one line break.
pub(crate) fn picture_of(body: &str) -> String {
    format!("{}\n", js_trim_end(body))
}

/// Each line with which of its like it is: the second `\end{scope}` is `("\end{scope}", 1)`.
fn numbered(text: &str) -> Vec<(&str, usize)> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    text.split_inclusive('\n')
        .map(|line| {
            let n = seen.entry(line).or_insert(0);
            *n += 1;
            (line, *n - 1)
        })
        .collect()
}

fn key(op: char, (line, nth): (&str, usize)) -> String {
    format!("{op}{nth}:{}", line.trim_end_matches('\n'))
}

/// The lines two texts share, in order: pairs of indices (a longest common subsequence).
fn common(own: &[&str], typed: &[&str]) -> Vec<(usize, usize)> {
    let (n, m) = (own.len(), typed.len());
    let mut longest = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            longest[i][j] = if own[i] == typed[j] {
                longest[i + 1][j + 1] + 1
            } else {
                longest[i + 1][j].max(longest[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut pairs) = (0, 0, Vec::new());
    while i < n && j < m {
        if own[i] == typed[j] {
            pairs.push((i, j));
            i += 1;
            j += 1;
        } else if longest[i + 1][j] >= longest[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

/// What turns the drawing's own picture into the typed one, as blocks for the frame to keep.
pub(crate) fn hand_edits(own: &str, typed: &str) -> Vec<RawBlock> {
    if own == typed {
        return Vec::new();
    }
    let own_lines = numbered(own);
    let typed_lines: Vec<&str> = typed.split_inclusive('\n').collect();
    let only: Vec<&str> = own_lines.iter().map(|(line, _)| *line).collect();
    let mut pairs = common(&only, &typed_lines);
    pairs.push((own_lines.len(), typed_lines.len()));
    let mut raw = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (next_i, next_j) in pairs {
        let added: String = typed_lines[j..next_j].concat();
        if i < next_i {
            // the first line gone takes what was typed in its place; the rest are just gone
            for (ix, line) in own_lines[i..next_i].iter().enumerate() {
                raw.push(RawBlock {
                    anchor: Anchor::In(key('=', *line)),
                    text: if ix == 0 {
                        added.clone()
                    } else {
                        String::new()
                    },
                });
            }
        } else if !added.is_empty() {
            let anchor = match i.checked_sub(1) {
                Some(before) => key('+', own_lines[before]),
                None => String::new(),
            };
            raw.push(RawBlock {
                anchor: Anchor::In(anchor),
                text: added,
            });
        }
        (i, j) = (next_i + 1, next_j + 1);
    }
    raw
}

/// The drawing's own picture with the hand edits put back.
pub(crate) fn with_hand_edits(own: &str, raw: &[RawBlock]) -> String {
    let mut edits: HashMap<&str, &str> = HashMap::new();
    for block in raw {
        if let Anchor::In(anchor) = &block.anchor {
            edits.insert(anchor.as_str(), block.text.as_str());
        }
    }
    if edits.is_empty() {
        return own.to_owned();
    }
    let lines = numbered(own);
    let mut out = String::with_capacity(own.len() + 64);
    if let Some(first) = edits.remove("") {
        out.push_str(first);
    }
    let mut written: Vec<(usize, usize)> = Vec::with_capacity(lines.len());
    for line in &lines {
        let start = out.len();
        match edits.remove(key('=', *line).as_str()) {
            Some(instead) => out.push_str(instead),
            None => out.push_str(line.0),
        }
        if let Some(after) = edits.remove(key('+', *line).as_str()) {
            out.push_str(after);
        }
        written.push((start, out.len()));
    }
    if edits.is_empty() {
        return out;
    }
    // lines whose place the drawing no longer writes: above the picture's last line, in the
    // order they were kept
    let orphans: String = raw
        .iter()
        .filter_map(|block| match &block.anchor {
            Anchor::In(anchor) if edits.contains_key(anchor.as_str()) => Some(block.text.as_str()),
            _ => None,
        })
        .collect();
    let at = written.last().map_or(out.len(), |(start, _)| *start);
    out.insert_str(at, &orphans);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: &str = "\\begin{tikzpicture}\n\\draw (0,0) -- (1,0);\n\\end{scope}\n\\node at (0,0) {A};\n\\end{scope}\n\\end{tikzpicture}\n";

    fn round_trip(typed: &str) -> Vec<RawBlock> {
        let raw = hand_edits(OWN, typed);
        assert_eq!(with_hand_edits(OWN, &raw), typed, "{typed}");
        raw
    }

    #[test]
    fn what_is_typed_comes_back_exactly() {
        assert!(round_trip(OWN).is_empty());
        // a line added, at the start, in the middle and after a line that repeats
        round_trip(&format!("% mine\n{OWN}"));
        round_trip(&OWN.replace("\\node", "\\fill (2,2) circle (1pt);\n\\node"));
        let raw = round_trip(&OWN.replace(
            "\\end{scope}\n\\end{tikzpicture}",
            "\\end{scope}\n% after the second\n\\end{tikzpicture}",
        ));
        assert_eq!(raw[0].anchor, Anchor::In("+1:\\end{scope}".into()));
        // a line changed, a line removed, everything replaced, no line break at the end
        round_trip(&OWN.replace("{A}", "{B}"));
        round_trip(&OWN.replace("\\draw (0,0) -- (1,0);\n", ""));
        round_trip("\\begin{tikzpicture}\n\\end{tikzpicture}\n");
        round_trip("something else entirely");
        round_trip("");
    }

    #[test]
    fn kept_lines_survive_a_change_to_the_drawing() {
        let typed = OWN
            .replace("{A}", "{B}")
            .replace("\\draw", "% a note\n\\draw");
        let raw = hand_edits(OWN, &typed);
        // the drawing moves another line: the note and the changed node line stay where they were
        let moved = OWN.replace("(1,0)", "(3,0)");
        let again = with_hand_edits(&moved, &raw);
        assert_eq!(
            again,
            "\\begin{tikzpicture}\n% a note\n\\draw (0,0) -- (3,0);\n\\end{scope}\n\\node at (0,0) {B};\n\\end{scope}\n\\end{tikzpicture}\n"
        );
        // the drawing rewrites the line that was changed by hand: the hand's goes above the last line
        let gone = OWN.replace("\\node at (0,0) {A};\n", "\\node at (5,5) {A};\n");
        let again = with_hand_edits(&gone, &raw);
        assert!(again.contains("% a note\n\\draw"));
        assert!(again.ends_with("\\node at (0,0) {B};\n\\end{tikzpicture}\n"));
        assert!(again.contains("\\node at (5,5) {A};\n"));
    }

    #[test]
    fn a_picture_is_the_body_with_one_line_break() {
        assert_eq!(picture_of("a\nb\n\n"), "a\nb\n");
        assert_eq!(picture_of("a\nb"), "a\nb\n");
    }
}
