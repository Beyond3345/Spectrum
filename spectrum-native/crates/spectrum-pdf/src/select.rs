//! Text selection on a page from its letters (PDFium's characters with their boxes, as Find reads them): which
//! letter a point falls before, a word and a line around a letter, and the text a selection copies. Plain
//! geometry: no PDFium here.

use crate::text::PageBox;

/// A page's letters in reading order; generated spaces and line breaks have no box.
pub type Letters = Vec<(char, Option<PageBox>)>;

fn middle(b: &PageBox) -> f32 {
    b.y + b.height / 2.
}

fn same_line(a: &PageBox, b: &PageBox) -> bool {
    let m = middle(b);
    m >= a.y && m <= a.y + a.height
}

/// Where a point (points from the page's top left) falls among the letters: the index of the letter it is
/// before, on the line nearest it; `None` on a page without text.
pub fn hit(letters: &[(char, Option<PageBox>)], x: f32, y: f32) -> Option<usize> {
    // the line: the letter whose box holds y, else the one whose middle is nearest
    let (_, line) = letters
        .iter()
        .enumerate()
        .filter_map(|(i, (_, b))| b.map(|b| (i, b)))
        .min_by(|(_, a), (_, b)| {
            let d = |b: &PageBox| {
                if y >= b.y && y <= b.y + b.height {
                    0.
                } else {
                    (middle(b) - y).abs()
                }
            };
            d(a).total_cmp(&d(b))
        })?;
    let on_line: Vec<(usize, PageBox)> = letters
        .iter()
        .enumerate()
        .filter_map(|(i, (_, b))| b.filter(|b| same_line(&line, b)).map(|b| (i, b)))
        .collect();
    let before = on_line
        .iter()
        .find(|(_, b)| x < b.x + b.width / 2.)
        .map(|(i, _)| *i);
    before.or_else(|| on_line.last().map(|(i, _)| i + 1))
}

/// The word around letter `ix` (letters and digits, with `'` and `-` inside a word).
pub fn word_at(letters: &[(char, Option<PageBox>)], ix: usize) -> std::ops::Range<usize> {
    let ix = ix.min(letters.len().saturating_sub(1));
    let is_word = |c: char| c.is_alphanumeric() || c == '\'' || c == '’' || c == '-';
    if letters.get(ix).is_none_or(|(c, _)| !is_word(*c)) {
        return ix..(ix + 1).min(letters.len());
    }
    let mut start = ix;
    while start > 0 && is_word(letters[start - 1].0) {
        start -= 1;
    }
    let mut end = ix + 1;
    while end < letters.len() && is_word(letters[end].0) {
        end += 1;
    }
    start..end
}

/// The typeset line around letter `ix`: up to the line breaks on either side.
pub fn line_at(letters: &[(char, Option<PageBox>)], ix: usize) -> std::ops::Range<usize> {
    if letters.is_empty() {
        return 0..0;
    }
    let ix = ix.min(letters.len() - 1);
    let anchor = letters[ix].1.or_else(|| {
        // Generated spaces have no box; look left then right before a line break.
        let left = (0..ix)
            .rev()
            .take_while(|&i| !matches!(letters[i].0, '\n' | '\r'))
            .find_map(|i| letters[i].1);
        left.or_else(|| {
            (ix + 1..letters.len())
                .take_while(|&i| !matches!(letters[i].0, '\n' | '\r'))
                .find_map(|i| letters[i].1)
        })
    });
    let Some(anchor) = anchor else {
        return ix..ix;
    };
    let on = |i: usize| {
        let (c, b) = letters[i];
        c != '\n' && c != '\r' && b.is_none_or(|b| same_line(&anchor, &b))
    };
    let mut start = ix;
    while start > 0 && on(start - 1) {
        start -= 1;
    }
    let mut end = if on(ix) { ix + 1 } else { ix };
    while end < letters.len() && on(end) {
        end += 1;
    }
    start..end
}

/// The text of a run of letters as it copies: a line break for PDFium's `\r\n`, no control characters, no
/// spaces at the ends of lines.
pub fn text_of(letters: &[(char, Option<PageBox>)]) -> String {
    let mut out = String::new();
    let mut last_cr = false;
    for (c, _) in letters {
        match c {
            '\n' if last_cr => {}
            '\r' | '\n' => out.push('\n'),
            // PDFium's soft hyphen at a line's end
            '\u{2}' => out.push('-'),
            c if c.is_control() && *c != '\t' => {}
            c => out.push(*c),
        }
        last_cr = *c == '\r';
    }
    out.lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "ab cd" on one line at y 0, then "ef" on a line at y 20, each letter 5 pt wide.
    fn page() -> Letters {
        let at = |x: f32, y: f32| {
            Some(PageBox {
                page: 0,
                x,
                y,
                width: 5.,
                height: 10.,
            })
        };
        vec![
            ('a', at(0., 0.)),
            ('b', at(5., 0.)),
            (' ', None),
            ('c', at(15., 0.)),
            ('d', at(20., 1.)),
            ('\r', None),
            ('\n', None),
            ('e', at(0., 20.)),
            ('f', at(5., 20.)),
        ]
    }

    #[test]
    fn a_point_falls_before_the_nearest_letter_on_its_line() {
        let p = page();
        assert_eq!(hit(&p, 1., 5.), Some(0));
        assert_eq!(hit(&p, 3., 5.), Some(1));
        assert_eq!(hit(&p, 16., 4.), Some(3));
        assert_eq!(
            hit(&p, 99., 5.),
            Some(5),
            "past the line's end: after its last letter"
        );
        assert_eq!(hit(&p, 6., 26.), Some(8));
        assert_eq!(hit(&p, 1., 200.), Some(7), "below the text: the last line");
        assert_eq!(hit(&[], 1., 1.), None);
    }

    #[test]
    fn words_and_lines_around_a_letter() {
        let p = page();
        assert_eq!(word_at(&p, 4), 3..5);
        assert_eq!(word_at(&p, 2), 2..3);
        assert_eq!(line_at(&p, 1), 0..5);
        assert_eq!(
            line_at(&p, 2),
            0..5,
            "triple-clicking a space selects its line"
        );
        assert_eq!(line_at(&p, 8), 7..9);
        assert_eq!(line_at(&[], 0), 0..0);
    }

    #[test]
    fn copied_text_has_plain_line_breaks() {
        let p = page();
        assert_eq!(text_of(&p), "ab cd\nef");
        assert_eq!(text_of(&p[1..4]), "b c");
        let hyphen = [
            ('x', None),
            ('\u{2}', None),
            ('\r', None),
            ('\n', None),
            ('y', None),
        ];
        assert_eq!(text_of(&hyphen), "x-\ny");
    }
}
