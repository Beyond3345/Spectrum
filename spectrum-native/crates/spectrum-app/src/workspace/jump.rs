//! Jumps between the source and the PDF. LaTeX uses SyncTeX both ways. Typst and Markdown have
//! none, so their PDF's words find the source line and a source line's words find their place in
//! the PDF, as in 2.8 (which also falls back to words when SyncTeX has no answer).

use super::WorkspaceView;
use super::compile::{is_document, slashed};
use gpui_kit::{Context, Focusable, Hsla, Window};
use spectrum_core::UserNotice;
use spectrum_core::settings::{AppSettings, SyncHighlight};
use spectrum_editor::{Selection, SelectionSet};
use spectrum_pdf::PageBox;
use spectrum_pdf::text::{find_words, line_at};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{Tone, show_notice, tr};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where in a file to land.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Jump {
    /// A line, from 0.
    Line(usize),
    /// Text to select (bytes).
    Range(Range<usize>),
    /// Text to select in a line (from 0), its bytes counted from the line's start: Search's In text.
    InLine { line: usize, range: Range<usize> },
    /// Pinpoints and selects the exact offending character or token for a diagnostic.
    Diagnostic(spectrum_compile::Diagnostic),
}

/// Which files a PDF's words are looked for in: the ones written in its document's markup.
pub(super) fn markup(rel: &Path) -> &'static str {
    match rel
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .as_deref()
    {
        Some("typ") => "typst",
        Some("md" | "markdown") => "markdown",
        Some("tex" | "ltx") => "latex",
        _ => "",
    }
}

/// The first place `words` stand in `text` in order with only white space between them.
fn find_run(text: &str, words: &[&str]) -> Option<Range<usize>> {
    let (first, rest) = words.split_first()?;
    text.match_indices(first).find_map(|(start, _)| {
        let mut at = start + first.len();
        for word in rest {
            let gap = text[at..].len() - text[at..].trim_start().len();
            if gap == 0 || !text[at + gap..].starts_with(word) {
                return None;
            }
            at += gap + word.len();
        }
        Some(start..at)
    })
}

/// Where a line of the PDF's text is in a source (2.8's `findInSource`): source line breaks may
/// sit anywhere, a hyphenated last word won't match and macros change the text, so shorter runs
/// of words are tried when the whole line isn't found.
pub(super) fn find_in_source(pdf_line: &str, source: &str) -> Option<Range<usize>> {
    let mut words: Vec<&str> = pdf_line.split_whitespace().collect();
    if words.last().is_some_and(|w| w.ends_with('-')) {
        words.pop();
    }
    let mut tried = Vec::new();
    for len in [words.len(), 6, 4] {
        let run = &words[..len.min(words.len())];
        if run.join(" ").len() < 4 || tried.contains(&run.len()) {
            continue;
        }
        tried.push(run.len());
        if let Some(found) = find_run(source, run) {
            return Some(found);
        }
    }
    None
}

/// A source line's words as the PDF sets them (2.8's `lineWords`): commands, Typst function
/// calls and markup characters out, punctuation trimmed off each word.
pub(super) fn line_words(line: &str) -> Vec<String> {
    let mut plain = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                // \command, \command* or one escaped character
                if chars
                    .peek()
                    .is_some_and(|n| n.is_ascii_alphabetic() || *n == '@')
                {
                    while chars
                        .peek()
                        .is_some_and(|n| n.is_ascii_alphabetic() || *n == '@')
                    {
                        chars.next();
                    }
                    if chars.peek() == Some(&'*') {
                        chars.next();
                    }
                } else {
                    chars.next();
                }
                plain.push(' ');
            }
            '#' if chars.peek().is_some_and(char::is_ascii_alphabetic) => {
                while chars
                    .peek()
                    .is_some_and(|n| n.is_alphanumeric() || *n == '_' || *n == '-')
                {
                    chars.next();
                }
                if chars.peek() == Some(&'(') {
                    let mut depth = 0usize;
                    for n in chars.by_ref() {
                        match n {
                            '(' => depth += 1,
                            ')' => {
                                depth = depth.saturating_sub(1);
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                plain.push(' ');
            }
            '{' | '}' | '[' | ']' | '$' | '*' | '_' | '<' | '>' | '|' => plain.push(' '),
            other => plain.push(other),
        }
    }
    plain
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_owned())
        .filter(|w| !w.is_empty())
        .collect()
}

/// The pulse's colour: Settings' choice in the theme's calm tokens, never a brighter one.
fn pulse_colour(settings: &AppSettings, theme: &SpectrumTheme) -> Hsla {
    match settings.sync_highlight_colour {
        SyncHighlight::Yellow => theme.amber,
        SyncHighlight::Accent => theme.accent_muted,
        SyncHighlight::Green => theme.green,
        SyncHighlight::Pink => theme.magenta,
        SyncHighlight::Blue => theme.accent,
        SyncHighlight::Custom => {
            u32::from_str_radix(settings.sync_highlight_custom.trim_start_matches('#'), 16)
                .map_or(theme.accent_muted, |hex| gpui_kit::rgb(hex).into())
        }
    }
}

/// SyncTeX's box (page from 1) as the PDF pane's (page from 0).
// points on a page are far inside f32's exact range
#[allow(clippy::cast_possible_truncation)]
fn page_box(b: &spectrum_compile::SyncBox) -> PageBox {
    PageBox {
        page: usize::try_from(b.page - 1).unwrap_or(0),
        x: b.x as f32,
        y: b.y as f32,
        width: b.width as f32,
        height: b.height as f32,
    }
}

impl WorkspaceView {
    /// Opens a project file and lands on a line or selects a range there.
    pub fn jump_to(&mut self, rel: &Path, jump: Jump, window: &mut Window, cx: &mut Context<Self>) {
        if !self.items.iter().any(|i| i.rel == rel && !i.is_dir()) {
            return;
        }
        if self.view == super::ViewMode::Pdf {
            self.view = super::ViewMode::Split;
        }
        self.pending_jump = Some((rel.to_path_buf(), jump));
        self.open(rel, window, cx);
        self.land(window, cx);
    }

    /// Makes the jump that waited for its file to open.
    pub(super) fn land(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((rel, _)) = &self.pending_jump else {
            return;
        };
        let Some(ix) = self.doc_index(rel) else {
            return;
        };
        let Some((_, jump)) = self.pending_jump.take() else {
            return;
        };
        let editor = self.docs[ix].editor.clone();
        // a jump from the PDF lights the line it lands on, as long as Settings says (2.8)
        let flash = std::mem::take(&mut self.flash_landing).then(|| {
            (
                pulse_colour(&self.settings, cx.global::<SpectrumTheme>()),
                Duration::from_secs(u64::from(self.settings.sync_highlight_seconds)),
            )
        });
        editor.update(cx, |editor, cx| match jump {
            Jump::Line(line) => {
                let last = editor
                    .document()
                    .read(cx)
                    .buffer()
                    .len_lines()
                    .saturating_sub(1);
                editor.go_to_line(line.min(last), cx);
                if let Some((colour, hold)) = flash {
                    editor.flash_line(line.min(last), colour, hold, cx);
                }
            }
            Jump::InLine { line, range } => {
                let (start, end) = {
                    let buffer = editor.document().read(cx).buffer();
                    let at = buffer.line_range(line);
                    (
                        buffer.clip(at.start + range.start),
                        buffer.clip((at.start + range.end).min(at.end)),
                    )
                };
                editor.set_selections(
                    SelectionSet::new(vec![Selection::new(start, end.max(start))], 0),
                    cx,
                );
            }
            Jump::Range(range) => {
                editor.set_selections(
                    SelectionSet::new(vec![Selection::new(range.start, range.end)], 0),
                    cx,
                );
                if let Some((colour, hold)) = flash {
                    let line = editor
                        .document()
                        .read(cx)
                        .buffer()
                        .offset_to_point(range.start)
                        .line;
                    editor.flash_line(line, colour, hold, cx);
                }
            }
            Jump::Diagnostic(diagnostic) => {
                let theme = cx.global::<SpectrumTheme>();
                let diag_colour = if diagnostic.severity == spectrum_compile::Severity::Error {
                    theme.red
                } else {
                    theme.amber
                };
                let hold =
                    Duration::from_secs(u64::from(self.settings.sync_highlight_seconds.max(2)));
                let target_range = {
                    let buffer = editor.document().read(cx).buffer();
                    super::marks::diagnostic_range(buffer, &diagnostic)
                };
                if let Some(range) = target_range {
                    let line = editor
                        .document()
                        .read(cx)
                        .buffer()
                        .offset_to_point(range.start)
                        .line;
                    editor.set_selections(
                        SelectionSet::new(vec![Selection::new(range.start, range.end)], 0),
                        cx,
                    );
                    editor.flash_line(line, diag_colour, hold, cx);
                } else if let Some(line) = diagnostic.line.map(|l| (l as usize).saturating_sub(1)) {
                    let last = editor
                        .document()
                        .read(cx)
                        .buffer()
                        .len_lines()
                        .saturating_sub(1);
                    let clamped = line.min(last);
                    editor.go_to_line(clamped, cx);
                    editor.flash_line(clamped, diag_colour, hold, cx);
                }
            }
        });
        editor.focus_handle(cx).focus(window, cx);
    }

    /// The project's files written in `doc`'s markup, the open file first: where a PDF line's
    /// words are looked for. Open files give their text as it stands; the rest are read later.
    fn sources_like(
        &self,
        doc: &Path,
        cx: &Context<Self>,
    ) -> Vec<(PathBuf, Result<String, PathBuf>)> {
        let kind = markup(doc);
        let mut files: Vec<&PathBuf> = self
            .items
            .iter()
            .filter(|i| !i.is_dir() && markup(&i.rel) == kind)
            .map(|i| &i.rel)
            .collect();
        files.sort_by_key(|rel| self.open_file.as_ref() != Some(rel));
        files
            .into_iter()
            .map(|rel| {
                let text = match self.doc_index(rel) {
                    Some(ix) => Ok(self.docs[ix].document.read(cx).buffer().text()),
                    None => Err(self.root.join(rel)),
                };
                (rel.clone(), text)
            })
            .collect()
    }

    /// A double-click on the PDF: the source line SyncTeX gives for that spot, else the text
    /// there found in the source.
    pub fn jump_from_pdf(
        &mut self,
        page: usize,
        x: f32,
        y: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self
            .pdf_doc
            .clone()
            .filter(|_| self.settings.sync_double_click)
        else {
            return;
        };
        let store = self.synctex.clone().filter(|_| markup(&doc) == "latex");
        let lines = self.pdf.read(cx).page_lines(page);
        let frame = self.pdf.read(cx).page_frame(page);
        let sources = self.sources_like(&doc, cx);
        let name = slashed(&doc);
        cx.spawn_in(window, async move |this, cx| {
            let hit = match store {
                Some(store) => {
                    // SyncTeX counts on the sheet TeX set, before the page was turned or cropped
                    let (x, y) = frame.await.map_or((x, y), |f| f.to_tex(x, y));
                    cx.background_executor()
                        .spawn(async move {
                            store
                                .edit(
                                    &name,
                                    i64::try_from(page).unwrap_or(0) + 1,
                                    f64::from(x),
                                    f64::from(y),
                                )
                                .ok()
                        })
                        .await
                }
                None => None,
            };
            if let Some(hit) = hit {
                let line = usize::try_from(hit.line - 1).unwrap_or(0);
                let _ = this.update_in(cx, |this, window, cx| {
                    this.flash_landing = true;
                    this.jump_to(Path::new(&hit.file), Jump::Line(line), window, cx);
                });
                return;
            }
            let Some(lines) = lines else { return };
            let Ok(lines) = lines.await else { return };
            let Some(text) = line_at(&lines, y)
                .map(|l| l.text.clone())
                .filter(|t| t.len() >= 3)
            else {
                return;
            };
            let found = cx
                .background_executor()
                .spawn(async move {
                    sources.into_iter().find_map(|(rel, source)| {
                        let source = source.or_else(std::fs::read_to_string).ok()?;
                        // an open file holds LF only; a file from disk is matched the same way
                        let source = source.replace("\r\n", "\n");
                        find_in_source(&text, &source).map(|range| (rel, range))
                    })
                })
                .await;
            if let Some((rel, range)) = found {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.flash_landing = true;
                    this.jump_to(&rel, Jump::Range(range), window, cx);
                });
            }
        })
        .detach();
    }

    /// Says a jump found nothing, once for the same file and reason: a double-click is also how
    /// a word is selected, so the same notice doesn't come back every time (2.8).
    fn jump_missed(
        &mut self,
        file: &Path,
        why: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = format!("{}\n{why}", file.display());
        if self.jump_notice.as_ref() != Some(&key) {
            show_notice(window, cx, &UserNotice::new(why, ""), Tone::Info);
        }
        self.jump_notice = Some(key);
    }

    /// A double-click (or Cmd/Ctrl-click) in a document: where the cursor's line went, pulsed in
    /// the PDF beside it.
    pub fn show_in_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(doc), Some(pdf_doc)) = (self.active(), self.pdf_doc.clone()) else {
            return;
        };
        let file = doc.rel.clone();
        if !self.settings.sync_double_click
            || self.view != super::ViewMode::Split
            || !is_document(&file)
            || self.pdf.read(cx).page().is_none()
        {
            return;
        }
        let state = doc.document.read(cx);
        let head = doc.editor.read(cx).selections().primary().head;
        let line = state.buffer().offset_to_point(head).line;
        let text = state.buffer().line(line).to_string();
        let colour = pulse_colour(&self.settings, cx.global::<SpectrumTheme>());
        let hold = Duration::from_secs(u64::from(self.settings.sync_highlight_seconds));

        if markup(&file) == "latex" {
            let Some(store) = self.synctex.clone() else {
                return;
            };
            let (doc_name, file_name) = (slashed(&pdf_doc), slashed(&file));
            cx.spawn_in(window, async move |this, cx| {
                let boxes = cx
                    .background_executor()
                    .spawn(async move {
                        store.view(&doc_name, &file_name, i64::try_from(line).unwrap_or(0) + 1)
                    })
                    .await;
                let boxes = match boxes {
                    Ok(boxes) => {
                        let mut placed = Vec::new();
                        for b in boxes.iter().map(page_box) {
                            let frame =
                                this.read_with(cx, |this, cx| this.pdf.read(cx).page_frame(b.page));
                            let frame = match frame {
                                Ok(frame) => frame.await,
                                Err(_) => None,
                            };
                            placed.push(frame.map_or(b, |f| f.from_tex(&b)));
                        }
                        Ok(placed)
                    }
                    Err(err) => Err(err),
                };
                let _ = this.update_in(cx, |this, window, cx| match boxes {
                    Ok(boxes) => {
                        this.jump_notice = None;
                        this.pdf
                            .update(cx, |pdf, cx| pdf.pulse(boxes, colour, hold, cx));
                    }
                    Err(err) => this.jump_missed(&file, err.to_string(), window, cx),
                });
            })
            .detach();
            return;
        }

        // Typst and Markdown: the line's words, found in the PDF's text
        let words = line_words(&text);
        let panel = self.pdf.read(cx);
        let pages = panel.page().map_or(0, |(_, count)| count);
        // ponytail: every page's text is read until one matches; keep the lines per PDF if a
        // long Typst document makes this slow
        let reads: Vec<_> = (0..pages).filter_map(|p| panel.page_lines(p)).collect();
        cx.spawn_in(window, async move |this, cx| {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let mut runs: Vec<&[&str]> = Vec::new();
            for len in [words.len(), 8, 4] {
                let run = &words[..len.min(words.len())];
                if run.len() >= 2 && !runs.contains(&run) {
                    runs.push(run);
                }
            }
            let mut found = Vec::new();
            let mut pages = Vec::new();
            for read in reads {
                pages.push(read.await.unwrap_or_default());
            }
            'runs: for run in runs {
                for (page, lines) in pages.iter().enumerate() {
                    if let Some(hit) = find_words(lines, run) {
                        found = lines[hit]
                            .iter()
                            .map(|l| PageBox {
                                page,
                                x: l.x,
                                y: l.y,
                                width: l.width,
                                height: l.height,
                            })
                            .collect();
                        break 'runs;
                    }
                }
            }
            let _ = this.update_in(cx, |this, window, cx| {
                if found.is_empty() {
                    let why = tr(cx, spectrum_i18n::pdf::Key::LineNotInPdf).to_owned();
                    this.jump_missed(&file, why, window, cx);
                } else {
                    this.jump_notice = None;
                    this.pdf
                        .update(cx, |pdf, cx| pdf.pulse(found, colour, hold, cx));
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pdf_line_finds_its_source_across_line_breaks() {
        let source =
            "= Domains\nA function sends every element\nof its domain to one of its co-\ndomain.\n";
        let found = find_in_source("A function sends every element of its domain", source).unwrap();
        assert_eq!(&source[found.clone()][..10], "A function");
        assert!(source[found].ends_with("its domain"));
        // the hyphenated last word is left out, then shorter runs are tried
        let found = find_in_source(
            "sends every element of its domain to one of its co-",
            source,
        );
        assert!(found.is_some());
        let partial =
            find_in_source("A function sends every thing we said before", source).unwrap();
        assert_eq!(&source[partial], "A function sends every");
        assert_eq!(find_in_source("nothing like it here", source), None);
        assert_eq!(find_in_source("a b", source), None, "too short to trust");
    }

    #[test]
    fn a_source_lines_words_lose_their_markup() {
        assert_eq!(
            line_words(r"  \item Find the \emph{domain} of $f$, (see \ref{x})."),
            ["Find", "the", "domain", "of", "f", "see", "x"]
        );
        assert_eq!(
            line_words("+ Sketch the *graph* of #link(\"u\")[this] _now_."),
            ["Sketch", "the", "graph", "of", "this", "now"]
        );
        assert!(line_words(r"\begin{align*}").iter().all(|w| w == "align"));
    }

    #[test]
    fn files_are_grouped_by_markup() {
        assert_eq!(markup(Path::new("a/b.TYP")), "typst");
        assert_eq!(markup(Path::new("notes.markdown")), "markdown");
        assert_eq!(markup(Path::new("main.tex")), "latex");
        assert_eq!(markup(Path::new("refs.bib")), "");
    }

    #[test]
    fn typst_nested_parens_do_not_leak_arguments_into_line_words() {
        assert_eq!(
            line_words(r#"#text(fill: rgb(1, 2, 3), weight: "bold")[Hello world]"#),
            ["Hello", "world"],
            "nested parentheses inside a Typst function call should all be skipped"
        );
    }
}
