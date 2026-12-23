//! A proposed change to a file taken apart into its separate changes (2.8's `reviewHunks.ts`), so each
//! can be applied, rejected or edited by itself, shown against the file as it is now: the user's own
//! edits since stay, and where both changed the same lines the hunk carries `base` and offers Keep
//! mine, Use the agent's, Take both or Edit. Text in, text out.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

/// Lines `[start, end)` of a file (from 0) give way to `lines`, which keep their line ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub start: usize,
    pub end: usize,
    pub lines: Vec<String>,
    /// Set where the user changed these lines too after the agent read the file: what they held then.
    pub base: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eol {
    Lf,
    CrLf,
}

impl Eol {
    pub fn name(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::CrLf => "CRLF",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }
}

/// One file's change as its review shows it: against the file as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    /// The file as it is, in lines.
    pub mine: Vec<String>,
    /// The agent's changes to it, in order, none touching another.
    pub hunks: Vec<Hunk>,
    /// The agent also changed the line endings (from, to), which no hunk shows: one more change.
    pub eol: Option<(Eol, Eol)>,
}

/// A text's lines, each with its line end, so joining them gives the text back.
pub fn to_lines(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(str::to_owned).collect()
}

/// The changes from `a` to `b`, by whole lines (a line whose ending alone differs counts as changed).
pub fn hunks_of(a: &str, b: &str) -> Vec<Hunk> {
    if a == b {
        return Vec::new();
    }
    let new = to_lines(b);
    let mut out: Vec<Hunk> = Vec::new();
    for h in spectrum_git::diff_text(a, b).hunks {
        let lines = new[h.new_lines.clone()].to_vec();
        // a removal and an addition side by side are one change
        if let Some(last) = out.last_mut()
            && last.end == h.old_lines.start
        {
            last.end = h.old_lines.end;
            last.lines.extend(lines);
            continue;
        }
        out.push(Hunk {
            start: h.old_lines.start,
            end: h.old_lines.end,
            lines,
            base: None,
        });
    }
    out
}

/// `lines` with each hunk that `put` gives lines for replaced by them.
pub fn build(
    lines: &[String],
    hunks: &[Hunk],
    mut put: impl FnMut(usize, &Hunk) -> Option<Vec<String>>,
) -> String {
    let mut out = String::new();
    let mut at = 0;
    for (ix, h) in hunks.iter().enumerate() {
        let Some(taken) = put(ix, h) else { continue };
        out.extend(lines[at.min(h.start)..h.start].iter().map(String::as_str));
        out.extend(taken.iter().map(String::as_str));
        at = h.end;
    }
    out.extend(lines[at.min(lines.len())..].iter().map(String::as_str));
    out
}

/// A text's line ending when every line break in it is the same kind.
pub fn eol_of(text: &str) -> Option<Eol> {
    let all = text.matches('\n').count();
    let crlf = text.matches("\r\n").count();
    match (all, crlf) {
        (0, _) => None,
        (a, c) if a == c => Some(Eol::CrLf),
        (_, 0) => Some(Eol::Lf),
        _ => None,
    }
}

fn with_eol(text: &str, eol: Eol) -> String {
    text.replace("\r\n", "\n").replace('\n', eol.text())
}

/// Two changes to the same base meet where their lines overlap, or one adds lines inside or at the edge
/// of the other's.
fn meets(a: (usize, usize), b: (usize, usize)) -> bool {
    (a.0 < b.1 && b.0 < a.1)
        || (a.0 == a.1 && a.0 >= b.0 && a.0 <= b.1)
        || (b.0 == b.1 && b.0 >= a.0 && b.0 <= a.1)
}

/// The agent's change (`base` to `theirs`) as changes to the file as it is now (`mine`). Where the user
/// hasn't touched the lines, a change moves onto their file; where both changed the same lines
/// differently, the hunk replaces the user's lines with the agent's and carries `base`; where both made
/// the same change, nothing is left of it.
/// ponytail: where the base repeats a line the two diffs may place a change at different copies and call it
/// an overlap; the user then sees both versions and chooses, which is safe.
#[allow(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "line counts far below isize::MAX; shift keeps positions non-negative"
)]
pub fn review(base: &str, mine: &str, theirs: &str) -> Review {
    let own = eol_of(mine);
    let to = eol_of(theirs);
    let eol = match (own, to) {
        (Some(own), Some(to)) if own != to && eol_of(base) != Some(to) => Some((own, to)),
        _ => None,
    };
    let same = |text: &str| match (own, eol_of(text)) {
        (Some(own), Some(e)) if e != own => with_eol(text, own),
        _ => text.to_owned(),
    };
    let (base, theirs) = (same(base), same(theirs));
    let lines = to_lines(mine);
    if base == mine || mine == theirs {
        return Review {
            hunks: hunks_of(mine, &theirs),
            mine: lines,
            eol,
        };
    }
    let b = to_lines(&base);
    // the user's lines changed one for one are each a change of their own, so an edit of theirs on the
    // line after the agent's isn't drawn into an overlap
    let ours: Vec<Hunk> = hunks_of(&base, mine)
        .into_iter()
        .flat_map(|h| {
            if h.lines.len() > 1 && h.lines.len() == h.end - h.start {
                h.lines
                    .iter()
                    .enumerate()
                    .map(|(i, line)| Hunk {
                        start: h.start + i,
                        end: h.start + i + 1,
                        lines: vec![line.clone()],
                        base: None,
                    })
                    .collect()
            } else {
                vec![h]
            }
        })
        .collect();
    let agents = hunks_of(&base, &theirs);
    let span = |h: &Hunk| (h.start, h.end);
    let mut hunks = Vec::new();
    let (mut ai, mut k) = (0, 0);
    // how far the user's changes above have moved the lines below
    let mut shift: isize = 0;
    let moved = |at: usize, shift: isize| (at as isize + shift) as usize;
    while k < agents.len() {
        while ai < ours.len()
            && !meets(span(&ours[ai]), span(&agents[k]))
            && ours[ai].start < agents[k].start
        {
            shift += ours[ai].lines.len() as isize - (ours[ai].end - ours[ai].start) as isize;
            ai += 1;
        }
        let mut group = span(&agents[k]);
        let mut theirs_in = vec![&agents[k]];
        k += 1;
        let mut mine_in: Vec<&Hunk> = Vec::new();
        let mut grew = true;
        while grew {
            grew = false;
            while ai < ours.len() && meets(span(&ours[ai]), group) {
                group = (group.0.min(ours[ai].start), group.1.max(ours[ai].end));
                mine_in.push(&ours[ai]);
                ai += 1;
                grew = true;
            }
            while !mine_in.is_empty() && k < agents.len() && meets(span(&agents[k]), group) {
                group = (group.0.min(agents[k].start), group.1.max(agents[k].end));
                theirs_in.push(&agents[k]);
                k += 1;
                grew = true;
            }
        }
        if mine_in.is_empty() {
            let h = theirs_in[0];
            hunks.push(Hunk {
                start: moved(h.start, shift),
                end: moved(h.end, shift),
                lines: h.lines.clone(),
                base: None,
            });
            continue;
        }
        // each side's lines for the base lines the group covers
        let side = |list: &[&Hunk]| {
            let mut out: Vec<String> = Vec::new();
            let mut at = group.0;
            for h in list {
                out.extend_from_slice(&b[at..h.start]);
                out.extend(h.lines.iter().cloned());
                at = h.end;
            }
            out.extend_from_slice(&b[at..group.1]);
            out
        };
        let (my, their) = (side(&mine_in), side(&theirs_in));
        if my != their {
            hunks.push(Hunk {
                start: moved(group.0, shift),
                end: moved(group.0, shift) + my.len(),
                lines: their,
                base: Some(b[group.0..group.1].to_vec()),
            });
        }
        shift += my.len() as isize - (group.1 - group.0) as isize;
    }
    Review {
        mine: lines,
        hunks,
        eol,
    }
}

/// The file with every change taken: what the review shows on the right.
pub fn target(r: &Review) -> String {
    let text = build(&r.mine, &r.hunks, |_, h| Some(h.lines.clone()));
    match r.eol {
        Some((_, to)) => with_eol(&text, to),
        None => text,
    }
}

fn file_eol(lines: &[String]) -> Eol {
    if lines.iter().any(|l| l.ends_with("\r\n")) {
        Eol::CrLf
    } else {
        Eol::Lf
    }
}

/// Text typed in a hunk's editor as the lines that hunk puts in: the file's line endings, and a line end
/// after the last line where one belongs.
pub fn edited_lines(r: &Review, hunk: &Hunk, text: &str) -> Vec<String> {
    let eol = file_eol(&r.mine);
    let mut lines = to_lines(&with_eol(text, eol));
    let ends = match hunk.lines.last() {
        Some(last) => last.ends_with('\n'),
        None => hunk.end < r.mine.len() || r.mine.last().is_none_or(|l| l.ends_with('\n')),
    };
    if ends
        && let Some(last) = lines.last_mut()
        && !last.ends_with('\n')
    {
        last.push_str(eol.text());
    }
    lines
}

/// A hunk's lines as its editor shows them: without the last line's end.
pub fn edit_text(lines: &[String]) -> String {
    let joined = lines.concat().replace("\r\n", "\n");
    joined
        .strip_suffix('\n')
        .map_or(joined.clone(), str::to_owned)
}

/// The lines an overlap's Take both puts in: the user's own, then the agent's.
pub fn both(r: &Review, hunk: &Hunk) -> Vec<String> {
    let mut lines = r.mine[hunk.start..hunk.end].to_vec();
    if !hunk.lines.is_empty()
        && let Some(last) = lines.last_mut()
        && !last.ends_with('\n')
    {
        last.push_str(file_eol(&r.mine).text());
    }
    lines.extend(hunk.lines.iter().cloned());
    lines
}

/// What to do with some of a review's changes (hunks by index).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    /// Hunks to write to the file now.
    pub apply: Vec<usize>,
    /// Hunks to drop from the proposal.
    pub reject: Vec<usize>,
    /// Other lines for a hunk than the agent's (the user's edit, or Take both).
    pub lines: HashMap<usize, Vec<String>>,
    /// The change of line endings: `Some(true)` apply, `Some(false)` reject.
    pub eol: Option<bool>,
}

/// What a choice comes to. `content`: the file to write, when anything was applied. `original` and
/// `proposed`: what is left to review (equal once nothing is left); an overlap still open keeps the
/// base's lines in `original`, so it shows as an overlap again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    pub content: Option<String>,
    pub original: String,
    pub proposed: String,
}

pub fn settle(r: &Review, choice: &Choice) -> Settled {
    let put = |ix: usize, h: &Hunk| {
        choice
            .lines
            .get(&ix)
            .cloned()
            .unwrap_or_else(|| h.lines.clone())
    };
    let mine = r.mine.concat();
    let mut content = (!choice.apply.is_empty()).then(|| {
        build(&r.mine, &r.hunks, |ix, h| {
            choice.apply.contains(&ix).then(|| put(ix, h))
        })
    });
    let mut original = build(&r.mine, &r.hunks, |ix, h| {
        if choice.apply.contains(&ix) {
            Some(put(ix, h))
        } else if choice.reject.contains(&ix) {
            None
        } else {
            h.base.clone()
        }
    });
    let mut proposed = build(&r.mine, &r.hunks, |ix, h| {
        (!choice.reject.contains(&ix)).then(|| put(ix, h))
    });
    if let Some((_, to)) = r.eol {
        match choice.eol {
            Some(true) => {
                content = Some(with_eol(content.as_deref().unwrap_or(&mine), to));
                original = with_eol(&original, to);
                proposed = with_eol(&proposed, to);
            }
            // still open: the proposal keeps the agent's endings
            None => proposed = with_eol(&proposed, to),
            Some(false) => {}
        }
    }
    Settled {
        content: content.filter(|c| *c != mine),
        original,
        proposed,
    }
}

/// Lines added and removed by these changes.
pub fn count(hunks: &[Hunk]) -> (usize, usize) {
    hunks
        .iter()
        .fold((0, 0), |(a, r), h| (a + h.lines.len(), r + h.end - h.start))
}

/// "Lines 88 to 90", "Line 12", "After line 40", "At the top": where a hunk is in the file as it is.
#[cfg(test)]
pub(crate) fn place(h: &Hunk) -> String {
    place_in(h, spectrum_ui::i18n::Locale::EnAu)
}

/// [`place`] in `locale`'s words.
pub fn place_in(h: &Hunk, locale: spectrum_ui::i18n::Locale) -> String {
    use spectrum_ui::i18n::Message as _;
    use spectrum_ui::i18n::agents::Key as T;
    if h.end == h.start {
        return if h.start == 0 {
            T::AtTheTop.text(locale).into()
        } else {
            T::AfterLine.fill(locale, &[("line", &h.start)])
        };
    }
    if h.end - h.start == 1 {
        T::OneLine.fill(locale, &[("line", &(h.start + 1))])
    } else {
        T::LinesFromTo.fill(locale, &[("from", &(h.start + 1)), ("to", &h.end)])
    }
}

static HEADINGS: LazyLock<Vec<(Regex, Regex)>> = LazyLock::new(|| {
    [
        (
            r"(?i)\.(tex|ltx|sty|cls)$",
            r"^\s*\\(?:part|chapter|(?:sub){0,2}section)\*?\s*(?:\[[^\]]*\])?\{((?:[^{}]|\{[^{}]*\})*)\}",
        ),
        (r"(?i)\.typ$", r"^=+\s+(.+)"),
        (r"(?i)\.(md|markdown|qmd|rmd)$", r"^#{1,6}\s+(.+?)\s*#*\s*$"),
    ]
    .into_iter()
    .filter_map(|(file, heading)| Some((Regex::new(file).ok()?, Regex::new(heading).ok()?)))
    .collect()
});

/// The heading each hunk comes under (the nearest above it in a LaTeX, Typst or Markdown file; "" above
/// the first, and in any other file), for a long review's section rows.
/// ponytail: a `# comment` in a Markdown code block reads as a heading; a parser if that ever misleads.
pub fn sections(path: &str, r: &Review) -> Vec<String> {
    let Some((_, heading)) = HEADINGS.iter().find(|(file, _)| file.is_match(path)) else {
        return vec![String::new(); r.hunks.len()];
    };
    let mut at = 0;
    let mut title = String::new();
    r.hunks
        .iter()
        .map(|h| {
            // a heading the hunk itself replaces counts: the lines under it are what changed
            while at < h.end.min(r.mine.len()) {
                if let Some(c) = heading.captures(r.mine[at].trim_end()) {
                    c[1].trim().clone_into(&mut title);
                }
                at += 1;
            }
            title.clone()
        })
        .collect()
}

/// A review sitting, from when a review opens until it closes: only its first apply saves a "Before AI
/// changes" checkpoint (each apply does with `every`), so restoring it brings back the project as it was
/// before the sitting's first change. A save that fails applies nothing, and the next apply tries again.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Sitting {
    saved: bool,
}

impl Sitting {
    /// Whether this apply must save a checkpoint first.
    pub fn due(self, every: bool) -> bool {
        every || !self.saved
    }

    /// The checkpoint was saved.
    pub fn saved(&mut self) {
        self.saved = true;
    }
}

#[cfg(test)]
mod tests;
