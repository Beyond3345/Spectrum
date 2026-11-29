//! A language server's answers in the editor's terms: completion items, hover text, text edits,
//! a rename's files, the outline from document symbols. Pure: tested without a server.

use spectrum_editor::{
    Buffer, CompletionInsert, CompletionItem, CompletionKind, Edit, HoverKind, HoverSection,
    OutlineItem, OutlineKind, PointUtf16,
};
use spectrum_lsp::lsp_types::{
    self, CompletionItemKind, CompletionResponse, CompletionTextEdit, DocumentSymbol,
    DocumentSymbolResponse, Documentation, GotoDefinitionResponse, Hover, HoverContents,
    InsertTextFormat, MarkedString, Position, SymbolKind, TextEdit, Uri, WorkspaceEdit,
};

pub(super) fn position(buffer: &Buffer, offset: usize) -> Position {
    let p = buffer.offset_to_point_utf16(offset);
    Position {
        line: u32::try_from(p.line).unwrap_or(u32::MAX),
        character: u32::try_from(p.column).unwrap_or(u32::MAX),
    }
}

pub(super) fn offset(buffer: &Buffer, p: Position) -> usize {
    buffer.point_utf16_to_offset(PointUtf16 {
        line: p.line as usize,
        column: p.character as usize,
    })
}

fn range(buffer: &Buffer, r: lsp_types::Range) -> std::ops::Range<usize> {
    let (start, end) = (offset(buffer, r.start), offset(buffer, r.end));
    start..end.max(start)
}

fn kind(kind: Option<CompletionItemKind>) -> CompletionKind {
    match kind {
        Some(CompletionItemKind::FUNCTION | CompletionItemKind::METHOD) => CompletionKind::Function,
        Some(CompletionItemKind::CONSTRUCTOR | CompletionItemKind::CLASS) => {
            CompletionKind::Command
        }
        Some(
            CompletionItemKind::VARIABLE
            | CompletionItemKind::FIELD
            | CompletionItemKind::PROPERTY
            | CompletionItemKind::CONSTANT,
        ) => CompletionKind::Variable,
        Some(CompletionItemKind::KEYWORD) => CompletionKind::Keyword,
        Some(CompletionItemKind::SNIPPET) => CompletionKind::Snippet,
        Some(
            CompletionItemKind::FILE | CompletionItemKind::FOLDER | CompletionItemKind::MODULE,
        ) => CompletionKind::File,
        Some(CompletionItemKind::REFERENCE) => CompletionKind::Label,
        Some(CompletionItemKind::ENUM | CompletionItemKind::STRUCT) => CompletionKind::Environment,
        Some(CompletionItemKind::UNIT) => CompletionKind::Unit,
        _ => CompletionKind::Text,
    }
}

fn documentation(doc: Option<&Documentation>) -> Option<String> {
    match doc? {
        Documentation::String(s) => Some(s.clone()),
        Documentation::MarkupContent(m) => Some(
            markdown_sections(&m.value)
                .into_iter()
                .map(|s| s.text)
                .collect::<Vec<_>>()
                .join("\n\n"),
        ),
    }
}

/// An LSP snippet (`$1`, `${1:text}`, `${1|a,b|}`, `$0`, `\$`) as the editor reads snippets
/// (`${1}`, `${1:text}`, `${0}`); nested placeholders keep their text, variables go.
#[allow(clippy::format_push_string)]
pub(super) fn lsp_snippet(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    // for each open `${`: whether it was kept as a field
    let mut open: Vec<bool> = Vec::new();
    let mut i = 0;
    let digits = |from: usize| {
        chars[from..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count()
    };
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' if i + 1 < chars.len() && matches!(chars[i + 1], '$' | '}' | '\\' | ',' | '|') => {
                out.push(chars[i + 1]);
                i += 2;
            }
            '$' if i + 1 < chars.len() && chars[i + 1].is_ascii_digit() => {
                let n = digits(i + 1);
                let number: String = chars[i + 1..i + 1 + n].iter().collect();
                out.push_str(&format!("${{{number}}}"));
                i += 1 + n;
            }
            '$' if i + 1 < chars.len() && chars[i + 1] == '{' => {
                let n = digits(i + 2);
                let number: String = chars[i + 2..i + 2 + n].iter().collect();
                let after = chars.get(i + 2 + n).copied();
                if n > 0 && after == Some('}') {
                    out.push_str(&format!("${{{number}}}"));
                    i += 3 + n;
                } else if n > 0 && after == Some(':') && open.iter().all(|kept| !kept) {
                    out.push_str(&format!("${{{number}:"));
                    open.push(true);
                    i += 3 + n;
                } else if n > 0 && after == Some('|') {
                    // a choice: its first option
                    let rest: String = chars[i + 3 + n..].iter().collect();
                    let end = rest.find("|}").unwrap_or(rest.len());
                    let first = rest[..end].split(',').next().unwrap_or_default();
                    out.push_str(&format!("${{{number}:{first}}}"));
                    i += 3 + n + rest[..end].chars().count() + 2;
                } else {
                    // a nested placeholder or a variable: its text, if any, stays
                    let skip = chars[i + 2..]
                        .iter()
                        .take_while(|c| **c != ':' && **c != '}')
                        .count();
                    let stop = chars.get(i + 2 + skip).copied();
                    open.push(false);
                    i += 2 + skip + usize::from(stop == Some(':'));
                    if stop == Some('}') {
                        open.pop();
                        i += 1;
                    }
                }
            }
            '}' if !open.is_empty() => {
                if open.pop() == Some(true) {
                    out.push('}');
                }
                i += 1;
            }
            // a brace the editor would read as the end of a placeholder
            '{' | '}' if open.iter().any(|kept| *kept) => i += 1,
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The word (letters, digits, `_`) that ends at the cursor, as where it starts.
fn word_start(buffer: &Buffer, cursor: usize) -> usize {
    let line = buffer.line_range(buffer.offset_to_point(cursor).line);
    let before = buffer.slice(line.start..cursor).to_string();
    let len: usize = before
        .chars()
        .rev()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .map(char::len_utf8)
        .sum();
    cursor - len
}

/// A completion response as list items, in the server's order (its sort text).
pub(super) fn completion_items(
    buffer: &Buffer,
    response: CompletionResponse,
    cursor: usize,
) -> Vec<CompletionItem> {
    let mut items = match response {
        CompletionResponse::Array(items) => items,
        CompletionResponse::List(list) => list.items,
    };
    items.sort_by(|a, b| {
        a.sort_text
            .as_deref()
            .unwrap_or(&a.label)
            .cmp(b.sort_text.as_deref().unwrap_or(&b.label))
    });
    items
        .into_iter()
        .take(500)
        .map(|item| {
            let (from, end, text) = match &item.text_edit {
                Some(CompletionTextEdit::Edit(edit)) => {
                    let r = range(buffer, edit.range);
                    (r.start, r.end, edit.new_text.clone())
                }
                Some(CompletionTextEdit::InsertAndReplace(edit)) => {
                    let r = range(buffer, edit.replace);
                    (r.start, r.end, edit.new_text.clone())
                }
                None => (
                    word_start(buffer, cursor),
                    cursor,
                    item.insert_text
                        .clone()
                        .unwrap_or_else(|| item.label.clone()),
                ),
            };
            let snippet = item.insert_text_format == Some(InsertTextFormat::SNIPPET);
            let mut out = CompletionItem::new(&item.label, kind(item.kind), from.min(cursor));
            out.past = end.saturating_sub(cursor);
            out.insert = if snippet {
                CompletionInsert::Snippet(lsp_snippet(&text))
            } else {
                CompletionInsert::Text(text)
            };
            out.filter = item.filter_text.clone().filter(|f| *f != item.label);
            out.detail = item
                .label_details
                .as_ref()
                .and_then(|d| d.description.clone())
                .or_else(|| item.detail.clone())
                .filter(|d| !d.is_empty());
            out.documentation = documentation(item.documentation.as_ref());
            out.server = true;
            out
        })
        .collect()
}

/// Markdown as the hover shows it: paragraphs as text, fenced code as code, without the marks
/// that only style (`**`, `` ` ``, `#` headings, `[text](link)` keeps its text).
pub(super) fn markdown_sections(markdown: &str) -> Vec<HoverSection> {
    let mut sections = Vec::new();
    let mut text = String::new();
    let mut code: Option<String> = None;
    let flush = |kind, body: &mut String, sections: &mut Vec<HoverSection>| {
        let trimmed = body.trim_matches('\n').trim_end();
        if !trimmed.is_empty() {
            sections.push(HoverSection {
                kind,
                text: trimmed.to_owned(),
            });
        }
        body.clear();
    };
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            if let Some(mut body) = code.take() {
                flush(HoverKind::Code, &mut body, &mut sections);
            } else {
                flush(HoverKind::Text, &mut text, &mut sections);
                code = Some(String::new());
            }
            continue;
        }
        if let Some(body) = &mut code {
            body.push_str(line);
            body.push('\n');
        } else if line.trim() == "---" {
            flush(HoverKind::Text, &mut text, &mut sections);
        } else {
            let plain = line.trim_start_matches('#').trim_start();
            let plain = if plain.len() < line.len() {
                plain
            } else {
                line
            };
            text.push_str(&plain.replace("**", "").replace('`', ""));
            text.push('\n');
        }
    }
    if let Some(mut body) = code {
        flush(HoverKind::Code, &mut body, &mut sections);
    }
    flush(HoverKind::Text, &mut text, &mut sections);
    for section in &mut sections {
        if section.kind == HoverKind::Text {
            section.text = strip_links(&section.text);
        }
    }
    sections
}

/// `[text](target)` as its text: a click in the popover can't follow a link.
fn strip_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        match after.find("](").and_then(|mid| {
            after[mid + 2..]
                .find(')')
                .map(|close| (mid, mid + 2 + close))
        }) {
            Some((mid, close)) if !after[..mid].contains('[') => {
                out.push_str(&rest[..open]);
                out.push_str(&after[..mid]);
                rest = &after[close + 1..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub(super) fn hover_sections(hover: &Hover) -> Vec<HoverSection> {
    let marked = |m: &MarkedString| match m {
        MarkedString::String(s) => markdown_sections(s),
        MarkedString::LanguageString(code) => vec![HoverSection {
            kind: HoverKind::Code,
            text: code.value.trim_end().to_owned(),
        }],
    };
    match &hover.contents {
        HoverContents::Scalar(m) => marked(m),
        HoverContents::Array(all) => all.iter().flat_map(marked).collect(),
        HoverContents::Markup(m) if m.kind == lsp_types::MarkupKind::PlainText => {
            let text = m.value.trim();
            if text.is_empty() {
                Vec::new()
            } else {
                vec![HoverSection {
                    kind: HoverKind::Text,
                    text: text.to_owned(),
                }]
            }
        }
        HoverContents::Markup(m) => markdown_sections(&m.value),
    }
}

/// A server's edits to one document as byte ranges of its text, in order.
pub(super) fn text_edits(
    buffer: &Buffer,
    edits: &[TextEdit],
) -> Vec<(std::ops::Range<usize>, String)> {
    let mut out: Vec<(std::ops::Range<usize>, String)> = edits
        .iter()
        .map(|e| (range(buffer, e.range), e.new_text.clone()))
        .collect();
    out.sort_by_key(|(r, _)| r.start);
    out
}

/// The same as the editor's edits, for an open document (one undo step).
pub(super) fn editor_edits(buffer: &Buffer, edits: &[TextEdit]) -> Vec<Edit> {
    text_edits(buffer, edits)
        .into_iter()
        .map(|(r, text)| Edit::new(r, &text))
        .collect()
}

/// A closed file's text with a server's edits made.
pub(super) fn apply_text_edits(text: &str, edits: &[TextEdit]) -> String {
    let buffer = Buffer::from_text(text);
    let flat = buffer.text();
    let mut out = String::with_capacity(flat.len());
    let mut at = 0;
    for (r, new) in text_edits(&buffer, edits) {
        if r.start < at {
            continue;
        }
        out.push_str(&flat[at..r.start]);
        out.push_str(&new);
        at = r.end;
    }
    out.push_str(&flat[at..]);
    // the file keeps its line endings
    if buffer.line_ending() == spectrum_editor::LineEnding::CrLf {
        out.replace('\n', "\r\n")
    } else {
        out
    }
}

/// A rename's edits, by document.
pub(super) fn workspace_changes(edit: WorkspaceEdit) -> Vec<(Uri, Vec<TextEdit>)> {
    let mut all: Vec<(Uri, Vec<TextEdit>)> = edit.changes.unwrap_or_default().into_iter().collect();
    if let Some(changes) = edit.document_changes {
        let docs = match changes {
            lsp_types::DocumentChanges::Edits(edits) => edits,
            lsp_types::DocumentChanges::Operations(ops) => ops
                .into_iter()
                .filter_map(|op| match op {
                    lsp_types::DocumentChangeOperation::Edit(edit) => Some(edit),
                    lsp_types::DocumentChangeOperation::Op(_) => None,
                })
                .collect(),
        };
        for doc in docs {
            let edits = doc
                .edits
                .into_iter()
                .map(|e| match e {
                    lsp_types::OneOf::Left(edit) => edit,
                    lsp_types::OneOf::Right(annotated) => annotated.text_edit,
                })
                .collect();
            all.push((doc.text_document.uri, edits));
        }
    }
    all
}

pub(super) fn definition_target(
    response: GotoDefinitionResponse,
) -> Option<(Uri, lsp_types::Range)> {
    match response {
        GotoDefinitionResponse::Scalar(location) => Some((location.uri, location.range)),
        GotoDefinitionResponse::Array(all) => all.into_iter().next().map(|l| (l.uri, l.range)),
        GotoDefinitionResponse::Link(links) => links
            .into_iter()
            .next()
            .map(|l| (l.target_uri, l.target_selection_range)),
    }
}

/// The heading level of the sectioning command a range starts with, as the outline counts.
fn heading_level(text: &str) -> Option<u8> {
    let name: String = text
        .strip_prefix('\\')?
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    Some(match name.as_str() {
        "part" => 0,
        "chapter" => 1,
        "section" => 2,
        "subsection" => 3,
        "subsubsection" => 4,
        "paragraph" => 5,
        "subparagraph" => 6,
        _ => return None,
    })
}

/// TexLab's document symbols as the Outline: its sections (numbered once the document has
/// compiled) and its captioned floats a level below the heading before them.
pub(super) fn symbol_outline(
    buffer: &Buffer,
    response: DocumentSymbolResponse,
) -> Vec<OutlineItem> {
    fn walk(symbols: Vec<DocumentSymbol>, flat: &mut Vec<(SymbolKind, String, lsp_types::Range)>) {
        for symbol in symbols {
            flat.push((symbol.kind, symbol.name, symbol.range));
            walk(symbol.children.unwrap_or_default(), flat);
        }
    }
    let mut flat = Vec::new();
    match response {
        DocumentSymbolResponse::Nested(symbols) => walk(symbols, &mut flat),
        DocumentSymbolResponse::Flat(symbols) => {
            flat.extend(
                symbols
                    .into_iter()
                    .map(|s| (s.kind, s.name, s.location.range)),
            );
        }
    }
    flat.sort_by_key(|(_, _, r)| (r.start.line, r.start.character));
    let mut level = 1;
    flat.into_iter()
        .filter_map(|(kind, name, r)| {
            let bytes = range(buffer, r);
            let line = r.start.line as usize;
            match kind {
                SymbolKind::MODULE => {
                    let start = buffer
                        .slice(bytes.start..bytes.end.min(bytes.start + 40))
                        .to_string();
                    level = heading_level(start.trim_start())?;
                    Some(OutlineItem {
                        kind: OutlineKind::Heading,
                        level,
                        title: name,
                        detail: String::new(),
                        range: bytes,
                        line,
                        file: None,
                    })
                }
                SymbolKind::METHOD => Some(OutlineItem {
                    kind: OutlineKind::Float,
                    level: level + 1,
                    title: name,
                    detail: String::new(),
                    range: bytes,
                    line,
                    file: None,
                }),
                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
