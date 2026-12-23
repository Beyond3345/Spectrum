//! The Assistant's edits: SEARCH/REPLACE blocks in its answer, placed in the open file as line hunks.

use std::ops::Range;

/// One block as the model wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchReplace {
    pub search: String,
    pub replace: String,
}

/// An answer taken apart: the words to show, and the blocks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub prose: String,
    pub blocks: Vec<SearchReplace>,
    /// A block was still being written (while streaming) or never closed.
    pub open_block: bool,
}

/// One change to the file: `range` (whole lines; empty where lines are only put in, at a line
/// start) becomes `text` (whole lines).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedEdit {
    pub range: Range<usize>,
    pub text: String,
}

/// The edits placed in the file, how many blocks couldn't be, and how many of those placed are at the first of
/// several places with their text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Placed {
    pub edits: Vec<ProposedEdit>,
    pub unplaced: usize,
    pub repeated: usize,
}

fn marker(line: &str, ch: char, word: &str) -> bool {
    let line = line.trim();
    let run = line.chars().take_while(|&c| c == ch).count();
    (5..=9).contains(&run) && line[run..].trim().eq_ignore_ascii_case(word)
}

fn is_fence(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

/// Splits an answer (whole, or as much as has streamed) into prose and blocks. A code fence that
/// only wraps blocks is dropped with them.
pub fn parse_answer(text: &str) -> Answer {
    enum State {
        Prose,
        Search(Vec<String>),
        Replace(Vec<String>, Vec<String>),
    }
    let mut answer = Answer::default();
    let mut prose: Vec<&str> = Vec::new();
    let mut state = State::Prose;
    // a block just closed: a bare fence before the next words closed the block's
    let mut closed = false;
    for line in text.split('\n') {
        state = match state {
            State::Prose if marker(line, '<', "SEARCH") => {
                // a fence opened just for the block goes with it
                if prose.last().is_some_and(|l| is_fence(l)) {
                    prose.pop();
                }
                State::Search(Vec::new())
            }
            State::Prose => {
                if !(closed && line.trim() == "```") {
                    prose.push(line);
                }
                closed &= line.trim().is_empty();
                State::Prose
            }
            State::Search(lines) if marker(line, '=', "") => State::Replace(lines, Vec::new()),
            State::Search(mut lines) => {
                lines.push(line.to_owned());
                State::Search(lines)
            }
            State::Replace(search, replace) if marker(line, '>', "REPLACE") => {
                answer.blocks.push(SearchReplace {
                    search: search.join("\n"),
                    replace: replace.join("\n"),
                });
                prose.push("\u{0}");
                closed = true;
                State::Prose
            }
            State::Replace(search, mut replace) => {
                replace.push(line.to_owned());
                State::Replace(search, replace)
            }
        };
    }
    answer.open_block = !matches!(state, State::Prose);
    let joined = prose.join("\n");
    // where a block stood, at most one blank line
    let mut out = String::with_capacity(joined.len());
    for piece in joined.split('\u{0}') {
        let piece = piece.trim_matches('\n');
        if piece.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(piece);
    }
    answer.prose = out;
    answer
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i + 1)
}

/// Where `search` is in `text`: as written, or else with other spaces at the ends of its lines.
/// Inside `within` first when there are several; whether it was only the first of several is told too.
fn find(text: &str, search: &str, within: Option<&Range<usize>>) -> Option<(Range<usize>, bool)> {
    let exact: Vec<Range<usize>> = text
        .match_indices(search)
        .map(|(at, m)| at..at + m.len())
        .collect();
    let found = if exact.is_empty() {
        let loose: Vec<String> = search
            .split('\n')
            .map(|l| regex::escape(l.trim_end_matches([' ', '\t', '\r'])))
            .collect();
        let pattern = format!(r"{}[ \t]*", loose.join(r"[ \t]*\r?\n"));
        regex::Regex::new(&pattern).map_or_else(
            |_| Vec::new(),
            |re| re.find_iter(text).map(|m| m.range()).collect(),
        )
    } else {
        exact
    };
    let mut inside = found
        .iter()
        .filter(|r| within.is_some_and(|w| r.start < w.end && w.start < r.end));
    match inside.next() {
        Some(first) => Some((first.clone(), inside.next().is_some())),
        None => found.first().map(|r| (r.clone(), found.len() > 1)),
    }
}

/// Places blocks in the file as line hunks (a block's change is diffed line by line, so each
/// changed stretch is a hunk of its own). Blocks that overlap one placed before are not placed.
pub fn place(text: &str, blocks: &[SearchReplace], within: Option<&Range<usize>>) -> Placed {
    let mut placed = Placed::default();
    let mut taken: Vec<Range<usize>> = Vec::new();
    for block in blocks {
        let search = block.search.trim_matches('\n');
        let Some((found, repeated)) = (!search.trim().is_empty())
            .then(|| find(text, search, within))
            .flatten()
        else {
            placed.unplaced += 1;
            continue;
        };
        let start = line_start(text, found.start);
        let end = if text[..found.end].ends_with('\n') {
            found.end
        } else {
            line_end(text, found.end)
        };
        if taken.iter().any(|t| t.start < end && start < t.end) {
            placed.unplaced += 1;
            continue;
        }
        taken.push(start..end);
        placed.repeated += usize::from(repeated);
        let old = &text[start..end];
        let mut new = format!(
            "{}{}{}",
            &text[start..found.start],
            block.replace.trim_matches('\n'),
            &text[found.end..end]
        );
        // a block that took the file's last line break with it keeps it
        if old.ends_with('\n') && !new.ends_with('\n') {
            new.push('\n');
        }
        for hunk in spectrum_git::diff_text(old, &new).hunks {
            placed.edits.push(ProposedEdit {
                range: start + hunk.old.start..start + hunk.old.end,
                text: new[hunk.new].to_owned(),
            });
        }
    }
    placed.edits.sort_by_key(|e| e.range.start);
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = "I tightened the wording.\n\n```latex\n<<<<<<< SEARCH\nA function sends every element\nof its domain.\n=======\nA function maps each element\nof its domain.\n>>>>>>> REPLACE\n```\n\nAnd fixed the key.\n<<<<<<< SEARCH\n\\cite{tiCd}\n=======\n\\cite{ti_cd}\n>>>>>>> REPLACE\n";

    #[test]
    fn blocks_come_out_of_the_prose_with_their_fences() {
        let answer = parse_answer(ANSWER);
        assert_eq!(
            answer.prose,
            "I tightened the wording.\n\nAnd fixed the key."
        );
        assert_eq!(answer.blocks.len(), 2);
        assert_eq!(answer.blocks[1].replace, "\\cite{ti_cd}");
        assert!(!answer.open_block);
    }

    #[test]
    fn a_block_still_streaming_is_hidden() {
        let cut = &ANSWER[..ANSWER.find("A function maps").unwrap()];
        let answer = parse_answer(cut);
        assert_eq!(answer.prose, "I tightened the wording.");
        assert_eq!(answer.blocks, Vec::new());
        assert!(answer.open_block);
    }

    #[test]
    fn blocks_become_line_hunks_in_the_file() {
        let text = "\\section{One}\nA function sends every element\nof its domain.\nSee \\cite{tiCd} here.\nEnd.\n";
        let answer = parse_answer(ANSWER);
        let placed = place(text, &answer.blocks, None);
        assert_eq!(placed.unplaced, 0);
        // the first block changes only its first line; the second, a part of a line
        assert_eq!(
            placed.edits,
            vec![
                ProposedEdit {
                    range: 14..45,
                    text: "A function maps each element\n".into()
                },
                ProposedEdit {
                    range: 60..82,
                    text: "See \\cite{ti_cd} here.\n".into()
                },
            ]
        );
    }

    #[test]
    fn trailing_spaces_differ_and_the_selection_picks_between_copies() {
        let text = "x = 1  \ny\nx = 1\ny\n";
        let blocks = [SearchReplace {
            search: "x = 1\ny".into(),
            replace: "x = 2\ny".into(),
        }];
        let placed = place(text, &blocks, Some(&(10..15)));
        assert_eq!(placed.edits[0].range, 10..16);
        let missing = [SearchReplace {
            search: "z".into(),
            replace: "w".into(),
        }];
        assert_eq!(place(text, &missing, None).unplaced, 1);
        // in the file twice, and nothing says which: the first, and it is told
        let twice = "x = 1\ny\nx = 1\ny\n";
        assert_eq!(place(twice, &blocks, Some(&(8..13))).repeated, 0);
        assert_eq!(place(twice, &blocks, None).repeated, 1);
    }

    #[test]
    fn lines_put_in_are_an_empty_range_at_a_line_start() {
        let text = "a\nb\n";
        let blocks = [SearchReplace {
            search: "a".into(),
            replace: "a\nnew".into(),
        }];
        let placed = place(text, &blocks, None);
        assert_eq!(
            placed.edits,
            vec![ProposedEdit {
                range: 2..2,
                text: "new\n".into()
            }]
        );
    }

    /// ai-09
    #[test]
    fn a_block_ending_in_a_letter_of_several_bytes_is_placed() {
        for end in ["。", "é", "”", "—"] {
            let text = format!("Before.\nOld words{end}\nAfter.\n");
            let block = SearchReplace {
                search: format!("Old words{end}"),
                replace: format!("New words{end}"),
            };
            let placed = place(&text, &[block], None);
            assert_eq!(
                placed.edits,
                vec![ProposedEdit {
                    range: 8..8 + "Old words\n".len() + end.len(),
                    text: format!("New words{end}\n")
                }]
            );
        }
    }
}
