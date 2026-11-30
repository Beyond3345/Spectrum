//! What is underlined in one open file, by who found it: the last compile, the language server,
//! the spelling check and the grammar check. The editor holds one list, so the four are kept
//! apart here, carried through each edit, and merged whenever one of them changes. The server's
//! and the checks' marks keep what they say, for the hover and the quick-fix menu.

use spectrum_checkers::Lint;
use spectrum_compile::{Diagnostic, DiagnosticKind, Severity};
use spectrum_editor::{Bias, Buffer, Change, LineMarker, MarkerKind, Squiggle, SquiggleKind};
use std::ops::Range;

/// What a mark says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Note {
    /// A language server's message.
    Message(String),
    /// A spelling or grammar problem, with its fixes.
    Lint(Lint),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mark {
    pub squiggle: Squiggle,
    pub note: Note,
}

/// Whose diagnostics a file shows. Tinymist compiles what the last compile did, live and with
/// exact places, but only when the project is on the Typst inside it: then its marks replace the
/// compile's; on another Typst its own never show (2.8's `markFilter`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Owner {
    /// Both, a compile mark the server also made shown once (TexLab, or no server).
    #[default]
    Both,
    Server,
    Compile,
}

#[derive(Default)]
pub(super) struct Marks {
    pub owner: Owner,
    pub compile: Vec<Squiggle>,
    pub lsp: Vec<Mark>,
    pub spelling: Vec<Mark>,
    pub grammar: Vec<Mark>,
    /// The grammar panel's issues (session 5d).
    pub panel: Vec<Mark>,
}

impl Marks {
    fn layers(&mut self) -> [&mut Vec<Squiggle>; 1] {
        [&mut self.compile]
    }

    fn noted(&mut self) -> [&mut Vec<Mark>; 4] {
        [
            &mut self.lsp,
            &mut self.spelling,
            &mut self.grammar,
            &mut self.panel,
        ]
    }

    /// The server's and the checks' marks that touch `offset`.
    pub fn notes_at(&self, offset: usize) -> impl Iterator<Item = &Mark> {
        self.lsp()
            .iter()
            .chain(&self.spelling)
            .chain(&self.grammar)
            .chain(&self.panel)
            .filter(move |m| m.squiggle.range.start <= offset && offset <= m.squiggle.range.end)
    }

    /// The server's marks, unless the compile owns this file's.
    fn lsp(&self) -> &[Mark] {
        if self.owner == Owner::Compile {
            &[]
        } else {
            &self.lsp
        }
    }

    /// The compile's marks, unless the server owns this file's.
    pub fn compile(&self) -> &[Squiggle] {
        if self.owner == Owner::Server {
            &[]
        } else {
            &self.compile
        }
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
        for layer in self.noted() {
            for mark in layer.iter_mut() {
                let range = &mut mark.squiggle.range;
                *range = map(range.start, Bias::Right)..map(range.end, Bias::Left);
            }
            layer.retain(|m| m.squiggle.range.start < m.squiggle.range.end);
        }
    }

    /// Every layer, in the order of the text. A compile mark the language server also made (the
    /// same problem, found twice) is left out: the server's follows the text as it changes.
    pub fn merged(&self) -> Vec<Squiggle> {
        let overlaps = |a: &Range<usize>, b: &Range<usize>| a.start < b.end && b.start < a.end;
        let compile = self.compile().iter().filter(|c| {
            !self
                .lsp()
                .iter()
                .any(|l| overlaps(&c.range, &l.squiggle.range))
        });
        let mut all: Vec<Squiggle> = compile
            .cloned()
            .chain(
                [self.lsp(), &self.spelling, &self.grammar, &self.panel]
                    .into_iter()
                    .flatten()
                    .map(|m| m.squiggle.clone()),
            )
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
            .compile()
            .iter()
            .chain(self.lsp().iter().map(|m| &m.squiggle))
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
            spelling: vec![Mark {
                squiggle: Squiggle {
                    range: 11..16,
                    kind: SquiggleKind::Spelling,
                },
                note: Note::Message("gamma".into()),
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
        assert_eq!(
            marks.notes_at(17).count(),
            1,
            "the spelling mark moved with the text"
        );
        // the server finding the same problem hides the compile's copy
        marks.lsp.push(Mark {
            squiggle: Squiggle {
                range: 10..14,
                kind: SquiggleKind::Error,
            },
            note: Note::Message("Undefined".into()),
        });
        assert_eq!(marks.merged().len(), 2);
        let markers = marks.markers(document.buffer());
        assert_eq!(markers.len(), 1, "spelling has no gutter dot");
        assert_eq!((markers[0].line, markers[0].kind), (2, MarkerKind::Error));
        // Tinymist on the project's Typst: its marks only, the compile's all gone
        marks.lsp[0].squiggle.range = 0..3;
        assert_eq!(marks.merged().len(), 3);
        marks.owner = Owner::Server;
        assert_eq!(marks.merged().len(), 2);
        assert!(marks.merged().iter().all(|s| s.range != (10..20)));
        // on another Typst its own never show
        marks.owner = Owner::Compile;
        assert_eq!(marks.merged().len(), 2);
        assert!(marks.merged().iter().all(|s| s.range != (0..3)));
        assert_eq!(marks.notes_at(1).count(), 0);
        // other files' diagnostics aren't this file's
        assert_eq!(
            compile_squiggles(document.buffer(), &diagnostics, Path::new("b.tex"), true),
            []
        );
    }
}
