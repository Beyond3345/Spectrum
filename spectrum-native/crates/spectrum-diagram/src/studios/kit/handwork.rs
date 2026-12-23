//! Hand-written lines in a picture that is worked out, not transcribed (N21). A structure's code
//! is its solved drawing and a form's is computed from its fields, so there is no reading a typed
//! line back into the model. What is typed is kept instead as the difference from the picture the
//! drawing writes by itself: lines added stay after the line they followed, and a line changed
//! or removed stays so for as long as the drawing still writes the line it replaced. Putting the
//! difference back gives the typed text exactly. When the drawing changes, the frame moves the
//! difference onto the new picture ([`carried`]): an added line stays where it was, and a line
//! the hand changed follows the drawing's line, keeping what was typed into it.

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

/// A word or number, or one other character: what a changed line is merged by.
fn tokens(text: &str) -> Vec<&str> {
    let word = |c: char| c.is_alphanumeric() || c == '.';
    let (mut out, mut start, mut in_word) = (Vec::new(), 0, false);
    for (at, c) in text.char_indices() {
        if at > start && !(in_word && word(c)) {
            out.push(&text[start..at]);
            start = at;
        }
        in_word = word(c);
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// A three-way merge: what `ours` and `theirs` each changed in `base`, with `both` asked for a
/// stretch they changed differently.
fn merge3(
    base: &[&str],
    ours: &[&str],
    theirs: &[&str],
    both: impl Fn(&[&str], &[&str], &[&str]) -> String,
) -> String {
    let in_theirs: HashMap<usize, usize> = common(base, theirs).into_iter().collect();
    // a stretch ends at a piece all three share
    let ends = common(base, ours)
        .into_iter()
        .filter_map(|(i, j)| Some((i, j, *in_theirs.get(&i)?)))
        .chain([(base.len(), ours.len(), theirs.len())]);
    let mut out = String::new();
    let (mut b, mut o, mut t) = (0, 0, 0);
    for (i, j, k) in ends {
        let (was, mine, new) = (&base[b..i], &ours[o..j], &theirs[t..k]);
        if mine == was || mine == new {
            out.push_str(&new.concat());
        } else if new == was {
            out.push_str(&mine.concat());
        } else {
            out.push_str(&both(was, mine, new));
        }
        out.push_str(base.get(i).copied().unwrap_or_default());
        (b, o, t) = (i + 1, j + 1, k + 1);
    }
    out
}

/// More pieces than this in a stretch and it isn't merged word by word (the diff is quadratic).
const MERGE_LIMIT: usize = 4_000_000;

/// Lines the hand and the drawing both changed. While the hand's are still the drawing's old
/// lines with something typed into them, the two are merged word by word, and the drawing's word
/// wins where both changed it (a point moved on the canvas after its number was typed). Lines
/// typed in place of the drawing's, or removed, stay as they are.
fn both_changed(was: &[&str], mine: &[&str], new: &[&str]) -> String {
    let (was, mine, new) = (was.concat(), mine.concat(), new.concat());
    let (was_words, mine_words, new_words) = (tokens(&was), tokens(&mine), tokens(&new));
    if was_words.len() * mine_words.len().max(new_words.len()) > MERGE_LIMIT {
        return mine;
    }
    let word = |token: &str| token.starts_with(|c: char| c.is_alphanumeric() || c == '.');
    let kept = common(&was_words, &mine_words)
        .iter()
        .filter(|(i, _)| word(was_words[*i]))
        .count();
    if kept * 2 < was_words.iter().filter(|token| word(token)).count() {
        return mine;
    }
    let merged = merge3(&was_words, &mine_words, &new_words, |_, _, new| {
        new.concat()
    });
    // `{sqrt(2)}` typed for a number leaves half its brackets behind: the drawing's line is whole
    if brackets(&merged) == brackets(&new) || brackets(&merged) == brackets(&mine) {
        merged
    } else {
        new
    }
}

/// How many more of each bracket are opened than closed.
fn brackets(text: &str) -> [i32; 3] {
    let left = |open: char, close: char| {
        text.chars()
            .map(|c| i32::from(c == open) - i32::from(c == close))
            .sum()
    };
    [left('(', ')'), left('[', ']'), left('{', '}')]
}

/// The hand edits kept against the picture the drawing wrote (`before`), moved onto the one it
/// writes now: nothing typed is written twice, and nothing the drawing took away comes back.
pub(crate) fn carried(before: &str, after: &str, raw: &[RawBlock]) -> Vec<RawBlock> {
    let ours = |block: &RawBlock| match &block.anchor {
        Anchor::In(key) => Some(key.is_empty() || key.starts_with(['=', '+'])),
        _ => None,
    };
    // a block that isn't a difference (a plot's whole pasted source) is left alone
    if before == after || raw.iter().any(|block| ours(block) == Some(false)) {
        return raw.to_vec();
    }
    let typed = with_hand_edits(before, raw);
    let lines = |text| str::split_inclusive(text, '\n').collect::<Vec<_>>();
    let merged = merge3(&lines(before), &lines(&typed), &lines(after), both_changed);
    let mut kept: Vec<RawBlock> = raw
        .iter()
        .filter(|block| ours(block).is_none())
        .cloned()
        .collect();
    kept.extend(hand_edits(after, &merged));
    kept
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
        assert_eq!(round_trip(OWN), []);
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

    /// The typed picture after the drawing's own went from `OWN` to `after`.
    fn carried_text(typed: &str, after: &str) -> String {
        let raw = carried(OWN, after, &hand_edits(OWN, typed));
        with_hand_edits(after, &raw)
    }

    #[test]
    fn a_line_changed_by_hand_follows_the_drawings_line() {
        let red = OWN.replace("\\draw (0,0)", "\\draw[red] (0,0)");
        // the drawing changes another word of the line: both changes are there, once
        assert_eq!(
            carried_text(&red, &OWN.replace("(1,0)", "(3,0)")),
            OWN.replace("\\draw (0,0) -- (1,0)", "\\draw[red] (0,0) -- (3,0)")
        );
        // the drawing takes the line away: the hand's goes with it
        let gone = OWN.replace("\\draw (0,0) -- (1,0);\n", "");
        assert_eq!(carried_text(&red, &gone), gone);
        // both changed the same number: the drawing's is the later one
        let typed = OWN.replace("(1,0)", "(1, 0)").replace("{A}", "{B}");
        assert_eq!(
            carried_text(&typed, &OWN.replace("(1,0)", "(1,7)")),
            OWN.replace("(1,0)", "(1,7)").replace("{A}", "{B}")
        );
    }

    #[test]
    fn lines_typed_or_removed_by_hand_stay_so_when_the_drawing_changes() {
        let moved = OWN.replace("(1,0)", "(3,0)");
        // a note beside the line that changed, and a line of the hand's own in its place
        let note = OWN.replace("\\draw", "% a note\n\\draw");
        assert_eq!(
            carried_text(&note, &moved),
            moved.replace("\\draw", "% a note\n\\draw")
        );
        for typed in [
            OWN.replace("\\draw (0,0) -- (1,0);", "\\fill circle (2pt);"),
            OWN.replace("\\draw (0,0) -- (1,0);\n", ""),
            "something else entirely".to_owned(),
        ] {
            assert_eq!(carried_text(&typed, &moved), typed);
        }
        // the same line twice: the drawing adds a third, and the note stays after the second
        let after_second = OWN.replace(
            "\\end{scope}\n\\end{tikzpicture}",
            "\\end{scope}\n% after the second\n\\end{tikzpicture}",
        );
        let more = OWN.replace("\\draw", "\\end{scope}\n\\draw");
        assert_eq!(
            carried_text(&after_second, &more),
            after_second.replace("\\draw", "\\end{scope}\n\\draw")
        );
    }

    #[test]
    fn a_picture_is_the_body_with_one_line_break() {
        assert_eq!(picture_of("a\nb\n\n"), "a\nb\n");
        assert_eq!(picture_of("a\nb"), "a\nb\n");
    }
}
