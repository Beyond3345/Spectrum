//! A page's text as lines with their boxes: what a double-click on a page reads (the line under
//! it) and where a run of words is on a page. Typst and Markdown have no SyncTeX, so their jumps
//! between source and PDF match words, as 2.8 did. Plain geometry and strings: no PDFium here.

/// A rectangle on a page, in points from its top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageBox {
    /// 0-based.
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// One typeset line of a page (or, before [`join_lines`], one run of it).
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl TextLine {
    fn middle(&self) -> f32 {
        self.y + self.height / 2.
    }
}

/// Joins PDFium's text runs into lines, top to bottom: a run whose middle is inside the line
/// being built belongs to it (an equation's sub- and superscripts stay with their line).
pub fn join_lines(mut runs: Vec<TextLine>) -> Vec<TextLine> {
    runs.retain(|r| !r.text.trim().is_empty());
    runs.sort_by(|a, b| a.middle().total_cmp(&b.middle()));
    let mut lines: Vec<Vec<TextLine>> = Vec::new();
    for run in runs {
        match lines.last_mut() {
            Some(line)
                if line
                    .iter()
                    .any(|l| run.middle() >= l.y && run.middle() <= l.y + l.height) =>
            {
                line.push(run);
            }
            _ => lines.push(vec![run]),
        }
    }
    lines
        .into_iter()
        .map(|mut line| {
            line.sort_by(|a, b| a.x.total_cmp(&b.x));
            let x = line.iter().map(|r| r.x).fold(f32::MAX, f32::min);
            let y = line.iter().map(|r| r.y).fold(f32::MAX, f32::min);
            let right = line.iter().map(|r| r.x + r.width).fold(0., f32::max);
            let bottom = line.iter().map(|r| r.y + r.height).fold(0., f32::max);
            let text = line
                .iter()
                .map(|r| r.text.split_whitespace().collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join(" ");
            TextLine {
                text,
                x,
                y,
                width: right - x,
                height: bottom - y,
            }
        })
        .collect()
}

/// The line at height `y` of a page: the one that holds it, else the nearest within a line's
/// height.
pub fn line_at(lines: &[TextLine], y: f32) -> Option<&TextLine> {
    let distance = |l: &TextLine| {
        if y < l.y {
            l.y - y
        } else {
            (y - l.y - l.height).max(0.)
        }
    };
    lines
        .iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .filter(|l| distance(l) <= l.height)
}

/// The lines (by index) the words run across, in order with only white space between them: the
/// first place they are found. A source line can be set over several lines of the page.
pub fn find_words(lines: &[TextLine], words: &[&str]) -> Option<std::ops::Range<usize>> {
    let (first, rest) = words.split_first()?;
    // every word of the page with the line it is on
    let page: Vec<(usize, &str)> = lines
        .iter()
        .enumerate()
        .flat_map(|(i, l)| l.text.split_whitespace().map(move |w| (i, w)))
        .collect();
    (0..page.len()).find_map(|start| {
        let end = start + rest.len();
        let hit = page[start].1.ends_with(first)
            && end < page.len()
            && rest[..rest.len().saturating_sub(1)]
                .iter()
                .zip(&page[start + 1..])
                .all(|(w, (_, p))| w == p)
            // the last word may run on (a full stop, a closing bracket)
            && rest.last().is_none_or(|w| page[end].1.starts_with(w));
        hit.then(|| page[start].0..page[end].0 + 1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, x: f32, y: f32, width: f32) -> TextLine {
        TextLine {
            text: text.into(),
            x,
            y,
            width,
            height: 10.,
        }
    }

    #[test]
    fn runs_on_one_baseline_join_into_a_line() {
        let lines = join_lines(vec![
            run("second line", 20., 40., 80.),
            run("domain is", 70., 20., 50.),
            run("The", 20., 21., 20.),
            // a superscript sits higher but its middle is inside the line
            run("2", 122., 16., 4.),
            run("  ", 0., 80., 4.),
        ]);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "The domain is 2");
        assert_eq!((lines[0].x, lines[0].y), (20., 16.));
        assert_eq!(lines[0].width, 106.);
        assert_eq!(lines[1].text, "second line");
    }

    #[test]
    fn finds_the_line_under_a_point_and_none_far_from_text() {
        let lines = join_lines(vec![run("one", 0., 10., 30.), run("two", 0., 40., 30.)]);
        assert_eq!(line_at(&lines, 15.).map(|l| l.text.as_str()), Some("one"));
        assert_eq!(line_at(&lines, 36.).map(|l| l.text.as_str()), Some("two"));
        assert_eq!(line_at(&lines, 200.), None);
    }

    #[test]
    fn finds_words_across_a_line_break() {
        let lines = join_lines(vec![
            run("Find the domain of f and", 0., 10., 100.),
            run("sketch it. The domain is", 0., 30., 100.),
            run("all of R.", 0., 50., 100.),
        ]);
        assert_eq!(find_words(&lines, &["domain", "of", "f"]), Some(0..1));
        assert_eq!(find_words(&lines, &["and", "sketch", "it"]), Some(0..2));
        assert_eq!(find_words(&lines, &["domain", "is", "all"]), Some(1..3));
        assert_eq!(find_words(&lines, &["domain", "of", "g"]), None);
        assert_eq!(find_words(&lines, &[]), None);
    }
}
