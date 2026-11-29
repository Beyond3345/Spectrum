//! Typst's and Markdown's own completions (2.8's `languages.ts`): after `@` the project's citation
//! keys and labels, and in Typst the project's `#let` definitions with the common built-ins
//! after `#`. Tinymist's items join these when it runs.

use std::collections::HashSet;

use super::{CompletionItem, CompletionKind, ProjectWords};

/// The functions and keywords most papers use, for when Tinymist isn't there.
const BUILT_INS: &[(&str, &str)] = &[
    ("let", "Define a variable or a function"),
    ("set", "Set a style rule"),
    ("show", "Transform how something shows"),
    ("import", "Import from a module or package"),
    ("include", "Include another file"),
    ("if", "Conditional"),
    ("for", "Loop over a collection"),
    ("while", "Loop while a condition holds"),
    ("context", "Read the document's state here"),
    ("text", "Text with a style"),
    ("emph", "Emphasis"),
    ("strong", "Strong emphasis"),
    ("heading", "A section heading"),
    ("par", "A paragraph"),
    ("figure", "A figure with a caption"),
    ("image", "A picture from a file"),
    ("table", "A table"),
    ("grid", "Content in a grid"),
    ("align", "Align content"),
    ("block", "A block-level container"),
    ("box", "An inline container"),
    ("page", "Page setup"),
    ("pagebreak", "Start a new page"),
    ("colbreak", "Start a new column"),
    ("columns", "Content in columns"),
    ("v", "Vertical space"),
    ("h", "Horizontal space"),
    ("pad", "Space around content"),
    ("stack", "Content stacked in a direction"),
    ("place", "Place content at a position"),
    ("rect", "A rectangle"),
    ("circle", "A circle"),
    ("line", "A line"),
    ("raw", "Raw text or code"),
    ("link", "A link"),
    ("list", "A bullet list"),
    ("enum", "A numbered list"),
    ("terms", "A list of terms"),
    ("quote", "A quotation"),
    ("footnote", "A footnote"),
    ("outline", "A table of contents"),
    ("bibliography", "The bibliography"),
    ("cite", "A citation"),
    ("ref", "A reference to a label"),
    ("label", "A label"),
    ("lorem", "Placeholder text"),
    ("linebreak", "A line break"),
    ("smallcaps", "Small capitals"),
    ("sub", "Subscript"),
    ("super", "Superscript"),
    ("underline", "Underline"),
    ("overline", "Overline"),
    ("strike", "Strike through"),
    ("highlight", "Highlight"),
    ("rotate", "Rotate content"),
    ("scale", "Scale content"),
    ("move", "Move content"),
    ("counter", "A counter"),
    ("state", "Document state"),
    ("numbering", "Format a number"),
    ("datetime", "A date and time"),
    ("read", "Read a file"),
    ("csv", "Read a CSV file"),
    ("json", "Read a JSON file"),
    ("yaml", "Read a YAML file"),
    ("toml", "Read a TOML file"),
    ("calc", "Maths functions"),
    ("math", "Maths functions and symbols"),
];

/// The word (letters, digits, `_`, `-`) that ends at `pos`, as where it starts.
fn word_start(text: &str, pos: usize) -> usize {
    text[..pos]
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphanumeric() || *c == '_' || *c == '-')
        .last()
        .map_or(pos, |(at, _)| at)
}

/// Markdown's cross-reference labels: `{#fig:x}`, `{#tbl:x}`, `{#eq:x}`, `{#sec:x}`.
fn markdown_labels(text: &str) -> Vec<&str> {
    let mut labels = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("{#") {
        let after = &rest[at + 2..];
        let len = after
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '-')))
            .unwrap_or(after.len());
        let label = after[..len].trim_end_matches(['.', ':', '-']);
        let prefixed = ["fig", "tbl", "tab", "eq", "sec"].iter().any(|p| {
            label.len() > p.len() + 1
                && label.starts_with(p)
                && matches!(label.as_bytes()[p.len()], b':' | b'-')
        });
        if prefixed {
            labels.push(label);
        }
        rest = &after[len..];
    }
    labels
}

/// After `@` (not inside a word, which an email address is): keys and labels.
pub(super) fn references(
    text: &str,
    pos: usize,
    project: &ProjectWords,
    file: &str,
    markdown: bool,
) -> Vec<CompletionItem> {
    let from = text[..pos]
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '+' | '-'))
        .last()
        .map_or(pos, |(at, _)| at);
    if !text[..from].ends_with('@') {
        return Vec::new();
    }
    let before = text[..from - 1].chars().next_back();
    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    if markdown {
        for label in markdown_labels(text) {
            if seen.insert(label.to_owned()) {
                items.push(CompletionItem::new(label, CompletionKind::Label, from).detail("label"));
            }
        }
        // keys only inside brackets: [@key], [-@key], [@a; @b]
        let upto = &text[..from - 1];
        let inside = upto.rfind('[').map(|a| a + 1) > upto.rfind(']').map(|a| a + 1);
        let opener = matches!(before, Some('[' | '-')) || upto.ends_with("; ");
        if !(inside && opener) {
            return items;
        }
    }
    for entry in &project.bib {
        if seen.insert(entry.key.clone()) {
            items.push(
                CompletionItem::new(&entry.key, CompletionKind::Citation, from)
                    .detail(&entry.detail),
            );
        }
    }
    if !markdown {
        let own = own_labels(text);
        let others = project
            .typst_labels
            .iter()
            .filter(|(f, _)| f != file)
            .map(|(_, l)| l.as_str());
        for label in own.into_iter().chain(others) {
            if seen.insert(label.to_owned()) {
                items.push(CompletionItem::new(label, CompletionKind::Label, from).detail("label"));
            }
        }
    }
    items
}

/// Typst `<label>`s in a text.
pub fn own_labels(text: &str) -> Vec<&str> {
    let mut labels = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let after = &rest[at + 1..];
        let len = after
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '-')))
            .unwrap_or(after.len());
        if len > 0 && after[len..].starts_with('>') {
            labels.push(&after[..len]);
        }
        rest = &after[len..];
    }
    labels
}

/// Typst `#let` definitions: the name and whether it takes arguments.
pub fn definitions_in(text: &str) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    let mut rest = text;
    let mut offset = 0;
    while let Some(at) = rest.find("let") {
        let start = offset + at;
        let before = text[..start].chars().next_back();
        let after = &rest[at + 3..];
        offset = start + 3;
        rest = after;
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-') {
            continue;
        }
        let trimmed = after.trim_start();
        if trimmed.len() == after.len() {
            continue;
        }
        let len = trimmed
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
            .unwrap_or(trimmed.len());
        let name = &trimmed[..len];
        if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit() || c == '-') {
            continue;
        }
        match trimmed[len..].trim_start().chars().next() {
            Some('(') => found.push((name.to_owned(), true)),
            Some('=') => found.push((name.to_owned(), false)),
            _ => {}
        }
    }
    found
}

/// After `#` in markup, or a word in code on that line: definitions and built-ins.
pub(super) fn definitions(
    text: &str,
    pos: usize,
    project: &ProjectWords,
    file: &str,
) -> Vec<CompletionItem> {
    let from = word_start(text, pos);
    let line_start = text[..from].rfind('\n').map_or(0, |at| at + 1);
    let before = &text[line_start..from];
    // markup needs a #; a call's arguments (an open paren on the line after a #) are code
    let code = before.ends_with('#')
        || (before.contains('#') && before.matches('(').count() > before.matches(')').count());
    if !code || (from == pos && !before.ends_with('#')) {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    let own = definitions_in(text);
    let others = project
        .typst_defs
        .iter()
        .filter(|(f, _, _)| f != file)
        .map(|(_, n, f)| (n.clone(), *f));
    for (name, function) in own.into_iter().chain(others) {
        if seen.insert(name.clone()) {
            let mut item = CompletionItem::new(&name, CompletionKind::Variable, from)
                .detail("this project")
                .boost(2);
            if function {
                item.kind = CompletionKind::Function;
                item = item.snippet(format!("{name}(${{1}})${{0}}"));
            }
            items.push(item);
        }
    }
    for (name, doc) in BUILT_INS {
        if seen.insert((*name).to_owned()) {
            let mut item =
                CompletionItem::new(*name, CompletionKind::Function, from).detail("Typst");
            item.documentation = Some((*doc).to_owned());
            items.push(item);
        }
    }
    items
}
