//! What is underlined in one open file, by who found it: the last compile, the language server,
//! the spelling check and the grammar check. The editor holds one list, so the four are kept
//! apart here, carried through each edit, and merged whenever one of them changes.

use spectrum_compile::{Diagnostic, DiagnosticKind, Severity};
use spectrum_editor::{Bias, Buffer, Change, LineMarker, MarkerKind, Squiggle, SquiggleKind};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Marks {
    pub compile: Vec<Squiggle>,
    pub lsp: Vec<Squiggle>,
    pub spelling: Vec<Squiggle>,
    pub grammar: Vec<Squiggle>,
}

impl Marks {
    fn layers(&mut self) -> [&mut Vec<Squiggle>; 4] {
        [
            &mut self.compile,
            &mut self.lsp,
            &mut self.spelling,
            &mut self.grammar,
        ]
    }

    /// Moves every mark through an edit, as the editor moves the ones it shows.
    pub fn follow(&mut self, changes: &[Change]) {
        let map = |offset: usize, bias: Bias| {
            changes
                .iter()
                .fold(offset, |at, change| change.map_offset(at, bias))
        };
        for layer in self.layers() {
            for squiggle in layer.iter_mut() {
                squiggle.range =
                    map(squiggle.range.start, Bias::Right)..map(squiggle.range.end, Bias::Left);
            }
            layer.retain(|s| s.range.start < s.range.end);
        }
    }

    /// Every layer, in the order of the text.
    pub fn merged(&self) -> Vec<Squiggle> {
        let mut all: Vec<Squiggle> = [&self.compile, &self.lsp, &self.spelling, &self.grammar]
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        all.sort_by_key(|s| (s.range.start, s.range.end));
        all
    }

    /// A gutter dot for each line the compile or the language server marked: the worst on a line.
    pub fn markers(&self, buffer: &Buffer) -> Vec<LineMarker> {
        let rank = |kind: MarkerKind| match kind {
            MarkerKind::Error => 0,
            MarkerKind::Warning => 1,
            MarkerKind::Info | MarkerKind::Todo => 2,
        };
        let mut markers: Vec<LineMarker> = self
            .compile
            .iter()
            .chain(&self.lsp)
            .map(|s| LineMarker {
                line: buffer.offset_to_point(s.range.start).line,
                kind: match s.kind {
                    SquiggleKind::Error => MarkerKind::Error,
                    SquiggleKind::Warning => MarkerKind::Warning,
                    _ => MarkerKind::Info,
                },
            })
            .collect();
        markers.sort_by_key(|m| (m.line, rank(m.kind)));
        markers.dedup_by_key(|m| m.line);
        markers
    }
}

/// The text a diagnostic underlines: from its column when it has one (Typst), else the command
/// TeX stopped at when the line holds it, else the whole line without its indent.
pub(super) fn diagnostic_range(buffer: &Buffer, diagnostic: &Diagnostic) -> Option<Range<usize>> {
    let line = (diagnostic.line? as usize).checked_sub(1)?;
    if line >= buffer.len_lines() {
        return None;
    }
    let range = buffer.line_range(line);
    let text = buffer.slice(range.clone()).to_string();
    let indent = text.len() - text.trim_start().len();
    let end = range.start + text.trim_end().len();
    let mut start = range.start + indent;
    if let Some(column) = diagnostic.column {
        // Typst counts characters from 0
        let at = text
            .char_indices()
            .nth(column as usize)
            .map_or(text.len(), |(i, _)| i);
        start = (range.start + at).min(end);
        let word = text[at.min(text.len())..]
            .find(|c: char| c.is_whitespace())
            .map_or(end, |len| range.start + at + len);
        return (start < end).then_some(start..word.max(start + 1).min(end));
    }
    // TeX's `l.12 some text \badcommand`: the command at fault is last
    if let Some(token) = diagnostic
        .context
        .as_deref()
        .and_then(|c| c.split_whitespace().last())
        .filter(|t| t.len() > 1)
        && let Some(at) = text.rfind(token)
    {
        return Some(range.start + at..range.start + at + token.len());
    }
    (start < end).then_some(start..end)
}

pub(super) fn squiggle_kind(severity: Severity) -> SquiggleKind {
    match severity {
        Severity::Error => SquiggleKind::Error,
        Severity::Warning => SquiggleKind::Warning,
    }
}

/// The compile's underlines for one file. Overfull and underfull boxes are underlined only
/// when the setting asks (2.8's `underlineBoxWarnings`); they stay in the Logs list either way.
pub(super) fn compile_squiggles(
    buffer: &Buffer,
    diagnostics: &[Diagnostic],
    rel: &std::path::Path,
    box_warnings: bool,
) -> Vec<Squiggle> {
    diagnostics
        .iter()
        .filter(|d| d.path.as_deref() == Some(rel))
        .filter(|d| box_warnings || d.kind != DiagnosticKind::BadBox)
        .filter_map(|d| {
            Some(Squiggle {
                range: diagnostic_range(buffer, d)?,
                kind: squiggle_kind(d.severity),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectrum_editor::{Document, Edit, SelectionSet, Transaction};
    use std::path::{Path, PathBuf};
    use std::time::Instant;

    fn diagnostic(line: u32, column: Option<u32>, context: Option<&str>) -> Diagnostic {
        Diagnostic {
            path: Some(PathBuf::from("main.tex")),
            line: Some(line),
            column,
            severity: Severity::Error,
            message: "Undefined control sequence".into(),
            kind: DiagnosticKind::General,
            context: context.map(Into::into),
        }
    }

    #[test]
    fn a_diagnostic_underlines_the_command_the_column_or_the_line() {
        let document = Document::from_text("one\n  Some \\badcommand here\nlast");
        let buffer = document.buffer();
        let text = buffer.text();
        let slice = |r: Range<usize>| text[r].to_owned();
        let tex = diagnostic(2, None, Some("l.2   Some \\badcommand"));
        assert_eq!(
            slice(diagnostic_range(buffer, &tex).unwrap()),
            "\\badcommand"
        );
        let whole = diagnostic(2, None, None);
        assert_eq!(
            slice(diagnostic_range(buffer, &whole).unwrap()),
            "Some \\badcommand here"
        );
        let typst = diagnostic(2, Some(7), None);
        assert_eq!(
            slice(diagnostic_range(buffer, &typst).unwrap()),
            "\\badcommand"
        );
        assert_eq!(diagnostic_range(buffer, &diagnostic(9, None, None)), None);
        assert_eq!(diagnostic_range(buffer, &diagnostic(0, None, None)), None);
    }

    #[test]
    fn marks_follow_edits_and_give_one_dot_a_line() {
        let mut document = Document::from_text("alpha\nbeta gamma\n");
        let diagnostics = [diagnostic(2, None, None)];
        let mut marks = Marks {
            compile: compile_squiggles(
                document.buffer(),
                &diagnostics,
                Path::new("main.tex"),
                true,
            ),
            spelling: vec![Squiggle {
                range: 11..16,
                kind: SquiggleKind::Spelling,
            }],
            ..Marks::default()
        };
        assert_eq!(marks.compile[0].range, 6..16);
        // a line typed above pushes both down
        let applied = document.apply(
            Transaction::new(vec![Edit::new(0..0, "new\n")]),
            &SelectionSet::default(),
            Instant::now(),
        );
        marks.follow(&applied.changes);
        assert_eq!(marks.compile[0].range, 10..20);
        assert_eq!(marks.merged().len(), 2);
        let markers = marks.markers(document.buffer());
        assert_eq!(markers.len(), 1, "spelling has no gutter dot");
        assert_eq!((markers[0].line, markers[0].kind), (2, MarkerKind::Error));
        // other files' diagnostics aren't this file's
        assert_eq!(
            compile_squiggles(document.buffer(), &diagnostics, Path::new("b.tex"), true),
            []
        );
    }
}
