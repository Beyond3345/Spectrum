//! The editor's language requests answered: the language server's completions merged into the
//! list, hovers (with the underline's own message), Go to definition, Format, the Outline from
//! TexLab's symbols, the quick-fix menu from the checks, and what completions name from the
//! project (labels, citations, files), scanned off the UI thread. Rename is `rename.rs`.

use super::WorkspaceView;
use super::lsp_items::{
    completion_items, definition_target, editor_edits, hover_sections, position, symbol_outline,
};
use super::marks::{Mark, Note, diagnostic_range};
use super::words;
use crate::runtime::spawn_tokio;
use gpui_kit::{Context, Entity, Task, Window};
use spectrum_checkers::{Fix, LintSource};
use spectrum_editor::{
    BibKey, Buffer, EditKind, EditorView, FixAction, FixItem, FixKind, FixMenu, HoverInfo,
    HoverKind, HoverSection, Language, LanguageEvent, OutlineKind, ProjectWords, SquiggleKind,
    Transaction, scan_tex, typst_definitions, typst_labels,
};
use spectrum_lsp::ServerKind;
use spectrum_lsp::lsp_types::{
    DocumentFormattingParams, FormattingOptions, TextDocumentIdentifier, WorkDoneProgressParams,
    request::Formatting,
};
use spectrum_ui::i18n::editor::Key as T;
use spectrum_ui::i18n::{Locale, Message as _};
use spectrum_ui::{Tone, show_notice, tr, tr_fill};
use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The project's words for completions, the checks' own words and ignored rules, and the
/// requests in flight (each replaced, so cancelled, by the next of its kind).
#[derive(Default)]
pub(super) struct LanguageGlue {
    pub words: Arc<ProjectWords>,
    pub own_words: Arc<Vec<String>>,
    pub ignored_rules: Arc<Vec<String>>,
    words_task: Option<Task<()>>,
    completion: Option<Task<()>>,
    /// The Zotero library's search for `\cite{` completion (`library.rs`).
    pub library: Option<Task<()>>,
    hover: Option<Task<()>>,
    fixes: Option<Task<()>>,
    symbols: Option<Task<()>>,
    pub(super) other: Option<Task<()>>,
    pub rename: Option<super::rename::RenameSheet>,
}

fn rel_string(rel: &Path) -> String {
    rel.to_string_lossy().replace('\\', "/")
}

/// A Bib entry as the citation list shows it: the first author's surname and the year, else
/// the title shortened (2.8's `parseBib`).
fn bib_key(entry: &spectrum_references::BibEntry) -> BibKey {
    let names = if entry.get("author").is_empty() {
        entry.get("editor")
    } else {
        entry.get("author")
    };
    let clean = |s: &str| {
        s.replace(['{', '}'], "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let first = clean(names.split(" and ").next().unwrap_or_default());
    let author = if first.contains(',') {
        first
            .split(',')
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned()
    } else {
        first.split(' ').next_back().unwrap_or_default().to_owned()
    };
    let year: String = if entry.get("year").is_empty() {
        entry.get("date")
    } else {
        entry.get("year")
    }
    .chars()
    .take(4)
    .collect();
    let title = clean(entry.get("title"));
    let detail = if author.is_empty() {
        if title.chars().count() > 40 {
            format!("{}…", title.chars().take(39).collect::<String>().trim())
        } else {
            title
        }
    } else {
        format!("{author} {year}").trim().to_owned()
    };
    BibKey {
        key: entry.key.clone(),
        detail,
    }
}

/// What the project's files hold for completions. Blocking: reads every TeX, Bib and Typst file.
pub(super) fn scan_project(root: &Path, files: &[PathBuf], main: Option<&Path>) -> ProjectWords {
    // ponytail: every TeX file is scanned, not only those the main file pulls in; follow \input
    // if unrelated files' labels turn up in the list
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    let mut words = ProjectWords {
        main_file: main.map(rel_string).unwrap_or_default(),
        ..ProjectWords::default()
    };
    for rel in files {
        let name = rel_string(rel);
        words.files.push(name.clone());
        let ext = rel
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "tex" | "ltx" | "sty" | "cls" | "bib" | "typ") {
            continue;
        }
        let abs = root.join(rel);
        if std::fs::metadata(&abs).map_or(true, |m| m.len() > MAX_BYTES) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&abs) else {
            continue;
        };
        match ext.as_str() {
            "bib" => words.bib.extend(
                spectrum_references::parse_bib_entries(&text)
                    .iter()
                    .map(bib_key),
            ),
            "typ" => {
                for label in typst_labels(&text) {
                    words.typst_labels.push((name.clone(), label.to_owned()));
                }
                for (def, function) in typst_definitions(&text) {
                    words.typst_defs.push((name.clone(), def, function));
                }
            }
            _ => words.scans.push(scan_tex(&name, &text)),
        }
    }
    // `\ref{notes:` lists a linked `\externaldocument`'s labels
    spectrum_editor::link_external_labels(&mut words.scans);
    words
}

/// The word (or command, or key) around `offset`, for a hover with no range of its own.
fn word_range(buffer: &Buffer, offset: usize) -> Range<usize> {
    let line = buffer.line_range(buffer.offset_to_point(offset).line);
    let text = buffer.slice(line.clone()).to_string();
    let at = offset - line.start;
    let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '\\');
    let start = text[..at]
        .char_indices()
        .rev()
        .take_while(|(_, c)| part(*c))
        .last()
        .map_or(at, |(i, _)| i);
    let end = text[at..]
        .find(|c: char| !part(c))
        .map_or(text.len(), |i| at + i);
    line.start + start..line.start + end.max(start)
}

/// The text of `word_range`.
pub(super) fn word_at(buffer: &Buffer, offset: usize) -> String {
    buffer.slice(word_range(buffer, offset)).to_string()
}

/// The last compile's messages for the place under the pointer in `rel`, with what each underlines.
fn compile_sections(
    buffer: &Buffer,
    diagnostics: &[spectrum_compile::Diagnostic],
    rel: &Path,
    offset: usize,
) -> Vec<(Range<usize>, HoverSection)> {
    diagnostics
        .iter()
        .filter(|d| d.path.as_deref() == Some(rel))
        .filter_map(|d| {
            let r = diagnostic_range(buffer, d).filter(|r| r.start <= offset && offset <= r.end)?;
            let kind = match d.severity {
                spectrum_compile::Severity::Error => HoverKind::Error,
                spectrum_compile::Severity::Warning => HoverKind::Warning,
            };
            Some((
                r,
                HoverSection {
                    kind,
                    text: d.message.clone(),
                },
            ))
        })
        .collect()
}

fn hover_kind(kind: SquiggleKind) -> HoverKind {
    match kind {
        SquiggleKind::Error => HoverKind::Error,
        SquiggleKind::Warning => HoverKind::Warning,
        SquiggleKind::Info => HoverKind::Info,
        SquiggleKind::Spelling => HoverKind::Spelling,
        SquiggleKind::Grammar => HoverKind::Grammar,
    }
}

/// What an underline says in the hover.
fn mark_section(mark: &Mark, buffer: &Buffer, locale: Locale) -> HoverSection {
    let text = match &mark.note {
        Note::Message(message) => message.clone(),
        Note::Lint(lint) if lint.source == LintSource::Spelling => {
            let word = buffer.slice(mark.squiggle.range.clone()).to_string();
            T::NotInDictionaryHover.fill(locale, &[("word", &word)])
        }
        Note::Lint(lint) => lint.message.clone(),
    };
    HoverSection {
        kind: hover_kind(mark.squiggle.kind),
        text,
    }
}

/// The fixes a grammar problem offers, when its range is all prose.
fn grammar_fixes(mark: &Mark, buffer: &Buffer, locale: Locale) -> Vec<FixItem> {
    let Note::Lint(lint) = &mark.note else {
        return Vec::new();
    };
    let range = mark.squiggle.range.clone();
    let mut items: Vec<FixItem> = if lint.fixable {
        lint.suggestions
            .iter()
            .take(6)
            .map(|fix| match fix {
                Fix::Replace(text) => FixItem {
                    label: text.clone(),
                    kind: FixKind::Suggestion,
                    action: FixAction::Replace(text.clone()),
                },
                Fix::Remove => FixItem {
                    label: T::RemoveText.fill(locale, &[("text", &buffer.slice(range.clone()))]),
                    kind: FixKind::Suggestion,
                    action: FixAction::Replace(String::new()),
                },
                Fix::InsertAfter(text) => FixItem {
                    label: T::AddText.fill(locale, &[("text", text)]),
                    kind: FixKind::Suggestion,
                    action: FixAction::Edit(range.end..range.end, text.clone()),
                },
            })
            .collect()
    } else {
        Vec::new()
    };
    if !lint.rule.is_empty() {
        items.push(FixItem {
            label: T::IgnoreRule.text(locale).into(),
            kind: FixKind::Ignore,
            action: FixAction::Command(format!("ignore:{}", lint.rule)),
        });
    }
    items
}

impl WorkspaceView {
    /// Reads what completions name from the project's files again, and the checks' own words
    /// and ignored rules, then hands them to every open editor.
    pub(super) fn reload_language_words(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let files: Vec<PathBuf> = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .map(|i| i.rel.clone())
            .collect();
        let main = self.main_file.clone();
        let data_dir = cx
            .try_global::<crate::shell::Paths>()
            .map(|p| p.0.data_dir.clone());
        let work = cx.background_executor().spawn(async move {
            let words = scan_project(&root, &files, main.as_deref());
            let own = words::own_words(data_dir.as_deref(), &root);
            let ignored = words::ignored_rules(&root);
            (words, own, ignored)
        });
        self.lang.words_task = Some(cx.spawn(async move |this, cx| {
            let (words, own, ignored) = work.await;
            let _ = this.update(cx, |this, cx| {
                this.lang.words = Arc::new(words);
                this.lang.own_words = Arc::new(own);
                this.lang.ignored_rules = Arc::new(ignored);
                for ix in 0..this.docs.len() {
                    this.give_words(ix, cx);
                }
            });
        }));
    }

    /// One editor gets the project's words.
    pub(super) fn give_words(&mut self, ix: usize, cx: &mut Context<Self>) {
        let doc = &self.docs[ix];
        let (words, file) = (self.lang.words.clone(), rel_string(&doc.rel));
        doc.editor
            .update(cx, |editor, _| editor.set_completion_project(words, file));
    }

    pub(super) fn on_language_event(
        &mut self,
        editor: &Entity<EditorView>,
        event: &LanguageEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.docs.iter().position(|d| d.editor == *editor) else {
            return;
        };
        match event {
            LanguageEvent::Complete { offset, .. } => {
                self.server_completions(ix, *offset, cx);
                self.library_completions(ix, *offset, cx);
            }
            LanguageEvent::Hover { offset } => self.hover(ix, *offset, cx),
            LanguageEvent::Definition { offset } => self.go_to_definition(ix, *offset, window, cx),
            LanguageEvent::References { offset } => {
                self.find_references(ix, *offset, window, cx);
            }
            LanguageEvent::Rename { offset } => self.start_rename(ix, *offset, window, cx),
            LanguageEvent::Fixes { offset } => self.fixes(ix, *offset, cx),
            LanguageEvent::FixCommand(command) => self.fix_command(command, window, cx),
            LanguageEvent::Format => self.format(ix, window, cx),
            LanguageEvent::LibraryPicked { item_key, key, at } => {
                self.library_picked(ix, item_key.clone(), key.clone(), *at, window, cx);
            }
        }
    }

    fn server_completions(&mut self, ix: usize, offset: usize, cx: &mut Context<Self>) {
        let Some((server, uri, _)) = self.doc_server(ix) else {
            return;
        };
        let server = server.clone();
        let doc = &self.docs[ix];
        let at = position(doc.document.read(cx).buffer(), offset);
        let editor = doc.editor.downgrade();
        self.lang.completion = Some(cx.spawn(async move |_, cx| {
            let answer = spawn_tokio(async move { server.completion(&uri, at).await }).await;
            let Ok(Ok(Some(response))) = answer else {
                return;
            };
            let _ = editor.update(cx, |editor, cx| {
                let items = completion_items(editor.document().read(cx).buffer(), response, offset);
                editor.add_server_completions(offset, items, cx);
            });
        }));
    }

    fn hover(&mut self, ix: usize, offset: usize, cx: &mut Context<Self>) {
        let locale = spectrum_ui::locale(cx);
        let doc = &self.docs[ix];
        let buffer = doc.document.read(cx).buffer();
        let mut sections: Vec<HoverSection> = Vec::new();
        let mut range: Option<Range<usize>> = None;
        let widen = |r: &Range<usize>, range: &mut Option<Range<usize>>| {
            *range = Some(match range.take() {
                Some(old) => old.start.min(r.start)..old.end.max(r.end),
                None => r.clone(),
            });
        };
        for mark in doc.marks.notes_at(offset) {
            sections.push(mark_section(mark, buffer, locale));
            widen(&mark.squiggle.range, &mut range);
        }
        // the last compile's message, unless the server said it already
        if doc.marks.owner != super::marks::Owner::Server
            && !doc
                .marks
                .lsp
                .iter()
                .any(|m| m.squiggle.range.contains(&offset))
        {
            for (r, section) in compile_sections(buffer, &self.diagnostics, &doc.rel, offset) {
                sections.push(section);
                widen(&r, &mut range);
            }
        }
        let word = word_range(buffer, offset);
        let editor = doc.editor.downgrade();
        let Some((server, uri, _)) = self.doc_server(ix) else {
            if !sections.is_empty() {
                let info = HoverInfo {
                    range: range.unwrap_or(word),
                    sections,
                };
                doc.editor.update(cx, |e, cx| e.show_hover(info, cx));
            }
            return;
        };
        let server = server.clone();
        let at = position(buffer, offset);
        self.lang.hover = Some(cx.spawn(async move |_, cx| {
            let answer = spawn_tokio(async move { server.hover(&uri, at).await }).await;
            let _ = editor.update(cx, |editor, cx| {
                if let Ok(Ok(Some(hover))) = answer {
                    let found = hover_sections(&hover);
                    if !found.is_empty() {
                        if let Some(r) = hover.range {
                            let buffer = editor.document().read(cx).buffer();
                            let r = super::lsp_items::offset(buffer, r.start)
                                ..super::lsp_items::offset(buffer, r.end);
                            widen(&r, &mut range);
                        }
                        sections.extend(found);
                    }
                }
                if !sections.is_empty() {
                    let info = HoverInfo {
                        range: range.unwrap_or(word),
                        sections,
                    };
                    editor.show_hover(info, cx);
                }
            });
        }));
    }

    /// The project path a server's URI names, if it is one of the project's files.
    pub(super) fn rel_of_uri(&self, uri: &spectrum_lsp::lsp_types::Uri) -> Option<PathBuf> {
        let roots = [Some(&self.root), self.real_root.as_ref()];
        self.items.iter().filter(|i| !i.is_dir()).find_map(|item| {
            roots
                .iter()
                .flatten()
                .any(|root| spectrum_lsp::file_uri(&root.join(&item.rel)).is_ok_and(|u| u == *uri))
                .then(|| item.rel.clone())
        })
    }

    pub(super) fn missing_server_notice(
        &self,
        ix: usize,
        what: T,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let server = match self.docs[ix].rel.extension().and_then(|e| e.to_str()) {
            Some("typ") => "Tinymist",
            _ => "TexLab",
        };
        let what = tr(cx, what);
        let notice = spectrum_core::UserNotice::new(
            tr_fill(cx, T::NeedsServer, &[("what", &what), ("server", &server)]),
            tr_fill(cx, T::ServerNotRunning, &[("server", &server)]),
        );
        show_notice(window, cx, &notice, Tone::Info);
    }

    fn go_to_definition(
        &mut self,
        ix: usize,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // a project file's quoted path in Typst opens it, with or without Tinymist (2.8)
        let rel = self.docs[ix].rel.clone();
        if Language::from_path(&rel) == Some(Language::Typst) {
            let text = self.docs[ix].document.read(cx).buffer().text();
            if let Some(name) = spectrum_editor::typst_string_at(&text, offset) {
                let files: HashSet<PathBuf> = self
                    .items
                    .iter()
                    .filter(|i| !i.is_dir())
                    .map(|i| i.rel.clone())
                    .collect();
                let main = self.main_file.clone().unwrap_or_else(|| rel.clone());
                if let Some(path) =
                    spectrum_editor::resolve_include(Language::Typst, &rel, &main, name, &files)
                {
                    self.open(&path, window, cx);
                    return;
                }
            }
        }
        let Some((server, uri, _)) = self.doc_server(ix) else {
            self.missing_server_notice(ix, T::GoToDefinition, window, cx);
            return;
        };
        let server = server.clone();
        let at = position(self.docs[ix].document.read(cx).buffer(), offset);
        self.lang.other = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = spawn_tokio(async move { server.definition(&uri, at).await }).await;
            let Some((uri, range)) = answer
                .ok()
                .and_then(Result::ok)
                .flatten()
                .and_then(definition_target)
            else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(rel) = this.rel_of_uri(&uri) else {
                    return;
                };
                let jump = match this.doc_index(&rel) {
                    Some(ix) => {
                        let buffer = this.docs[ix].document.read(cx).buffer();
                        let start = super::lsp_items::offset(buffer, range.start);
                        super::Jump::Range(start..start)
                    }
                    None => super::Jump::Line(range.start.line as usize),
                };
                this.jump_to(&rel, jump, window, cx);
            });
        }));
    }

    fn format(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if Language::from_path(&self.docs[ix].rel) != Some(Language::Typst) {
            return;
        }
        let Some((server, uri, _)) = self.doc_server(ix) else {
            self.missing_server_notice(ix, T::FormatDocument, window, cx);
            return;
        };
        let server = server.clone();
        let doc = &self.docs[ix];
        let (editor, version) = (
            doc.editor.downgrade(),
            doc.document.read(cx).document().version(),
        );
        let params = DocumentFormattingParams {
            text_document: TextDocumentIdentifier::new(uri),
            options: FormattingOptions {
                tab_size: 2,
                insert_spaces: true,
                ..FormattingOptions::default()
            },
            work_done_progress_params: WorkDoneProgressParams::default(),
        };
        self.lang.other = Some(cx.spawn(async move |_, cx| {
            let answer =
                spawn_tokio(async move { server.request::<Formatting>(params).await }).await;
            let Ok(Ok(Some(edits))) = answer else { return };
            let _ = editor.update(cx, |editor, cx| {
                let document = editor.document().read(cx);
                // typed into meanwhile: the edits are for text that has gone
                if document.document().version() != version || edits.is_empty() {
                    return;
                }
                let edits = editor_edits(document.buffer(), &edits);
                let selections = editor.selections().clone();
                editor.edit(
                    Transaction::new(edits)
                        .with_selections(selections)
                        .with_kind(EditKind::Other),
                    cx,
                );
            });
        }));
    }

    /// TexLab's symbols in place of the syntax tree's outline when they have the same headings or
    /// more: they carry the section numbers of the last compile.
    pub(super) fn outline_from_server(&mut self, cx: &mut Context<Self>) {
        let Some(ix) = self
            .open_file
            .as_deref()
            .and_then(|rel| self.doc_index(rel))
        else {
            return;
        };
        let Some((server, uri, _)) = self.doc_server(ix) else {
            return;
        };
        if server.kind() != ServerKind::TexLab
            || Language::from_path(&self.docs[ix].rel) != Some(Language::Latex)
        {
            return;
        }
        let server = server.clone();
        let (rel, version) = (
            self.docs[ix].rel.clone(),
            self.docs[ix].document.read(cx).document().version(),
        );
        self.lang.symbols = Some(cx.spawn(async move |this, cx| {
            let answer = spawn_tokio(async move { server.document_symbol(&uri).await }).await;
            let Ok(Ok(Some(symbols))) = answer else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let Some(ix) = this
                    .doc_index(&rel)
                    .filter(|_| this.open_file.as_ref() == Some(&rel))
                else {
                    return;
                };
                let document = this.docs[ix].document.read(cx);
                if document.document().version() != version {
                    return;
                }
                let outline = symbol_outline(document.buffer(), symbols);
                let headings = |items: &[spectrum_editor::OutlineItem]| {
                    items
                        .iter()
                        .filter(|i| i.kind == OutlineKind::Heading)
                        .count()
                };
                // the open file's own items: the included files' are spliced in again below
                let own: Vec<_> = this
                    .outline
                    .iter()
                    .filter(|i| i.file.is_none())
                    .cloned()
                    .collect();
                if !outline.is_empty() && headings(&outline) >= headings(&own) {
                    this.outline = outline;
                    this.whole_outline(cx);
                    cx.notify();
                }
            });
        }));
    }

    fn fixes(&mut self, ix: usize, offset: usize, cx: &mut Context<Self>) {
        let locale = spectrum_ui::locale(cx);
        let doc = &self.docs[ix];
        let buffer = doc.document.read(cx).buffer();
        let marks: Vec<Mark> = doc.marks.notes_at(offset).cloned().collect();
        let spelling = marks
            .iter()
            .find(|m| m.squiggle.kind == SquiggleKind::Spelling);
        let editor = doc.editor.downgrade();
        if let Some(mark) = spelling {
            let word = buffer.slice(mark.squiggle.range.clone()).to_string();
            let range = mark.squiggle.range.clone();
            let dialect = super::checks::dialect(&self.settings);
            let lang = match &mark.note {
                Note::Lint(lint) => lint.rule.strip_prefix("Spelling:").map(str::to_owned),
                Note::Message(_) => None,
            };
            let suggest = super::checks::suggestions(word.clone(), dialect, lang, cx);
            self.lang.fixes = Some(cx.spawn(async move |_, cx| {
                let suggestions = suggest.await;
                let mut items: Vec<FixItem> = suggestions
                    .into_iter()
                    .take(6)
                    .map(|s| FixItem {
                        label: s.clone(),
                        kind: FixKind::Suggestion,
                        action: FixAction::Replace(s),
                    })
                    .collect();
                items.push(FixItem {
                    label: T::AddToUserDictionary.text(locale).into(),
                    kind: FixKind::Dictionary,
                    action: FixAction::Command(format!("word:user:{word}")),
                });
                items.push(FixItem {
                    label: T::AddToProjectDictionary.text(locale).into(),
                    kind: FixKind::Dictionary,
                    action: FixAction::Command(format!("word:project:{word}")),
                });
                let menu = FixMenu {
                    range,
                    title: T::NotInDictionary.fill(locale, &[("word", &word)]),
                    items,
                };
                let _ = editor.update(cx, |e, cx| e.show_fixes(menu, cx));
            }));
            return;
        }
        let Some(mark) = marks
            .iter()
            .find(|m| m.squiggle.kind == SquiggleKind::Grammar)
            .or_else(|| marks.first())
        else {
            return;
        };
        let title = match &mark.note {
            Note::Message(m) => m.clone(),
            Note::Lint(lint) => lint.message.clone(),
        };
        let menu = FixMenu {
            range: mark.squiggle.range.clone(),
            title,
            items: grammar_fixes(mark, buffer, locale),
        };
        doc.editor.update(cx, |e, cx| e.show_fixes(menu, cx));
    }

    fn fix_command(&mut self, command: &str, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let data_dir = cx
            .try_global::<crate::shell::Paths>()
            .map(|p| p.0.data_dir.clone());
        let command = command.to_owned();
        let unknown = tr(cx, T::AppFolderUnknown);
        let work = cx.background_executor().spawn(async move {
            if let Some(word) = command.strip_prefix("word:user:") {
                let dir = data_dir.ok_or_else(|| std::io::Error::other(unknown))?;
                words::add_word(&words::user_dictionary(&dir), word)
            } else if let Some(word) = command.strip_prefix("word:project:") {
                words::add_word(&words::project_dictionary(&root), word)
            } else if let Some(rule) = command.strip_prefix("ignore:") {
                words::ignore_rule(&root, rule)
            } else {
                Ok(())
            }
        });
        self.lang.other = Some(cx.spawn_in(window, async move |this, cx| {
            let done = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Err(err) = done {
                    let notice =
                        spectrum_core::UserNotice::new(tr(cx, T::CouldntSaveThat), err.to_string());
                    show_notice(window, cx, &notice, Tone::Error);
                    return;
                }
                this.recheck_with_new_words(window, cx);
            });
        }));
    }

    /// The lists changed: read them again, then check every open file.
    pub(super) fn recheck_with_new_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let data_dir = cx
            .try_global::<crate::shell::Paths>()
            .map(|p| p.0.data_dir.clone());
        let work = cx.background_executor().spawn(async move {
            (
                words::own_words(data_dir.as_deref(), &root),
                words::ignored_rules(&root),
            )
        });
        self.lang.words_task = Some(cx.spawn_in(window, async move |this, cx| {
            let (own, ignored) = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.lang.own_words = Arc::new(own);
                this.lang.ignored_rules = Arc::new(ignored);
                for ix in 0..this.docs.len() {
                    this.schedule_check(ix, std::time::Duration::ZERO, window, cx);
                }
            });
        }));
    }

    /// The checks' own words as a set, for the spelling filter.
    pub(super) fn own_word_set(&self) -> Arc<HashSet<String>> {
        Arc::new(self.lang.own_words.iter().cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_project_is_scanned_for_labels_keys_and_definitions() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("main.tex"), "\\input{intro}\\usepackage{siunitx}").unwrap();
        std::fs::write(root.join("intro.tex"), "\\section{A}\\label{sec:a}").unwrap();
        std::fs::write(
            root.join("refs.bib"),
            "@article{knuth84, author = {Knuth, Donald E.}, year = 1984, title = {Literate}}\n@book{anon, title = {A very long title that goes on and on past forty}}",
        )
        .unwrap();
        std::fs::write(root.join("notes.typ"), "#let f(x) = x\n= A <intro>").unwrap();
        let files: Vec<PathBuf> = ["main.tex", "intro.tex", "refs.bib", "notes.typ", "pic.png"]
            .into_iter()
            .map(PathBuf::from)
            .collect();
        let words = scan_project(root, &files, Some(Path::new("main.tex")));
        assert_eq!(words.files.len(), 5);
        assert_eq!(words.scans.len(), 2);
        assert!(words.scans.iter().any(|s| s.labels == ["sec:a"]));
        assert_eq!(words.bib[0].detail, "Knuth 1984");
        assert_eq!(
            words.bib[1].detail,
            "A very long title that goes on and on p…"
        );
        assert_eq!(words.typst_labels, [("notes.typ".into(), "intro".into())]);
        assert_eq!(words.typst_defs, [("notes.typ".into(), "f".into(), true)]);
    }

    #[test]
    fn hovering_a_compile_underline_shows_its_message() {
        let buffer = Buffer::from_text("one\n  Some \\badcommand here\n");
        let diagnostic = spectrum_compile::Diagnostic {
            path: Some(PathBuf::from("main.tex")),
            line: Some(2),
            column: None,
            severity: spectrum_compile::Severity::Error,
            message: "Undefined control sequence".into(),
            kind: spectrum_compile::DiagnosticKind::General,
            context: Some("l.2   Some \\badcommand".into()),
        };
        let at = buffer.text().find("bad").unwrap();
        let one = std::slice::from_ref(&diagnostic);
        let found = compile_sections(&buffer, one, Path::new("main.tex"), at);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1.text, "Undefined control sequence");
        assert_eq!(found[0].1.kind, HoverKind::Error);
        assert_eq!(
            compile_sections(&buffer, one, Path::new("main.tex"), 1).len(),
            0
        );
        assert_eq!(
            compile_sections(&buffer, one, Path::new("b.tex"), at).len(),
            0
        );
    }

    #[test]
    fn a_hover_without_a_range_takes_the_word() {
        let buffer = Buffer::from_text("see \\ref{sec:a} now");
        let text = buffer.text();
        assert_eq!(&text[word_range(&buffer, 6)], "\\ref");
        assert_eq!(&text[word_range(&buffer, 11)], "sec:a");
    }
}
