//! A Typst document's insights from its syntax tree: headings and figures from the outline;
//! labels, references, citations, block equations and `#set document(…)` from the tree's nodes.

use super::scan::{Citation, File, Insights, Refs, Row, Section, collapse, shortened};
use spectrum_checkers::{DocKind, mask, prose_words};
use spectrum_editor::OutlineKind;
use std::collections::HashSet;
use tree_sitter::Node;

pub(super) fn scan(chain: &[File], refs: &mut Refs) -> Insights {
    let mut out = Insights::default();
    let mut labels: Vec<(String, usize, usize)> = Vec::new();
    let mut cited: Vec<(String, &File, usize)> = Vec::new();
    for file in chain {
        let mut own = Vec::new();
        nodes(file, &mut own, &mut cited, &mut out);
        outline(file, &own, &mut out);
        // the source's prose, for when Tinymist hasn't counted the PDF
        let words = prose_words(&mask(&file.text, DocKind::Typst)).len();
        out.words.words += words;
        out.words.in_text += words;
        for (name, offset, _) in &own {
            out.labels
                .push(file.row(*offset, name.clone(), Some(name.clone())));
        }
        labels.extend(own);
    }
    let defined: HashSet<&str> = labels.iter().map(|(n, ..)| n.as_str()).collect();
    // an @key is a reference when a label has that name, else a citation
    for (key, file, offset) in cited {
        if defined.contains(key.as_str()) {
            refs.referred.insert(key.clone());
            refs.references.push(key);
        } else {
            out.citations.push(Citation {
                key,
                count: 1,
                file: file.rel.clone(),
                line: file.line_of(offset),
                missing: false,
            });
        }
    }
    out
}

fn text<'a>(file: &'a File, node: Node<'_>) -> &'a str {
    file.text.get(node.byte_range()).unwrap_or_default()
}

/// A call's callee name (`figure`, `cite`, `document`).
fn callee<'a>(file: &'a File, call: Node<'_>) -> Option<&'a str> {
    call.child_by_field_name("item")
        .filter(|i| i.kind() == "ident")
        .map(|i| text(file, i))
}

fn nodes<'f>(
    file: &'f File,
    labels: &mut Vec<(String, usize, usize)>,
    cited: &mut Vec<(String, &'f File, usize)>,
    out: &mut Insights,
) {
    let Some(tree) = file.syntax.tree() else {
        return;
    };
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        match node.kind() {
            "label" => {
                let name = text(file, node).trim_matches(['<', '>']).trim().to_owned();
                // #cite(<key>): a key, not a label
                let in_cite = node
                    .parent()
                    .and_then(|g| g.parent())
                    .filter(|c| c.kind() == "call")
                    .and_then(|c| callee(file, c))
                    == Some("cite");
                if in_cite {
                    cited.push((name, file, node.start_byte()));
                } else if !name.is_empty() {
                    labels.push((name, node.start_byte(), file.line_of(node.start_byte())));
                }
            }
            "ref" => {
                let raw = text(file, node);
                let key = raw
                    .trim_start_matches('@')
                    .split('[')
                    .next()
                    .unwrap_or_default()
                    // a reference ends before a full stop or colon that ends the sentence
                    .trim_end_matches(['.', ':'])
                    .to_owned();
                if !key.is_empty() {
                    cited.push((key, file, node.start_byte()));
                }
            }
            "math" => {
                // a block equation has space inside both dollars
                let maths = text(file, node);
                let inner = maths.strip_prefix('$').and_then(|m| m.strip_suffix('$'));
                match inner {
                    Some(m)
                        if m.starts_with(char::is_whitespace)
                            && m.ends_with(char::is_whitespace) =>
                    {
                        out.equations
                            .push(file.row(node.start_byte(), shortened(m), None));
                        out.words.maths_display += 1;
                    }
                    _ => out.words.maths_inline += 1,
                }
            }
            "set" => {
                if let Some(call) = node.named_child(0).filter(|c| c.kind() == "call")
                    && callee(file, call) == Some("document")
                {
                    document(file, call, out);
                }
            }
            _ => {}
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}

/// `#set document(title: …, author: …, keywords: …, date: "…")`: the first wins.
fn document(file: &File, call: Node<'_>, out: &mut Insights) {
    let mut walk = call.walk();
    let Some(args) = call.children(&mut walk).find(|c| c.kind() == "group") else {
        return;
    };
    let meta = &mut out.metadata;
    let mut walk = args.walk();
    for arg in args
        .named_children(&mut walk)
        .filter(|a| a.kind() == "tagged")
    {
        let key = arg.child_by_field_name("field").map(|k| text(file, k));
        let Some(value) = arg.named_child(1) else {
            continue;
        };
        let values = values(file, value);
        let one = values.first().cloned().unwrap_or_default();
        match key {
            Some("title") if meta.title.is_empty() => meta.title = one,
            Some("date") if meta.date.is_empty() => meta.date = one,
            Some("author") if meta.authors.is_empty() => {
                meta.authors = values
                    .iter()
                    .flat_map(|a| a.split(" and ").flat_map(|a| a.split(';')))
                    .map(|a| a.trim().to_owned())
                    .filter(|a| !a.is_empty())
                    .collect();
            }
            Some("keywords") if meta.keywords.is_empty() => {
                meta.keywords = values
                    .iter()
                    .flat_map(|k| k.split([',', ';']))
                    .map(|k| k.trim().to_owned())
                    .filter(|k| !k.is_empty())
                    .collect();
            }
            _ => {}
        }
    }
}

/// A value's text: a string's, content's prose, or each string of an array.
fn values(file: &File, value: Node<'_>) -> Vec<String> {
    match value.kind() {
        "string" => vec![text(file, value).trim_matches('"').replace("\\\"", "\"")],
        "content" => vec![prose(
            text(file, value)
                .trim_start_matches('[')
                .trim_end_matches(']'),
        )],
        "group" => {
            let mut walk = value.walk();
            value
                .named_children(&mut walk)
                .flat_map(|v| values(file, v))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Typst content as prose: calls, labels and markup go (2.8's `typstProse`).
fn prose(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '#' => {
                while chars
                    .next_if(|n| n.is_alphanumeric() || *n == '-' || *n == '_')
                    .is_some()
                {}
                if chars.peek() == Some(&'(') {
                    for n in chars.by_ref() {
                        if n == ')' {
                            break;
                        }
                    }
                }
                out.push(' ');
            }
            '<' => {
                for n in chars.by_ref() {
                    if n == '>' {
                        break;
                    }
                }
                out.push(' ');
            }
            '*' | '_' | '`' | '$' => out.push(' '),
            _ => out.push(c),
        }
    }
    collapse(&out)
}

/// Headings and figures from the outline, each with the label after it.
fn outline(file: &File, labels: &[(String, usize, usize)], out: &mut Insights) {
    let items = file.outline();
    let top = items
        .iter()
        .filter(|i| i.kind == OutlineKind::Heading)
        .map(|i| i.level)
        .min();
    for (ix, item) in items.iter().enumerate() {
        match item.kind {
            OutlineKind::Heading => {
                let label = labels
                    .iter()
                    .find(|(_, offset, line)| *line == item.line && *offset > item.range.start)
                    .map(|(n, ..)| n.clone());
                let row = Row {
                    level: Some(item.level),
                    ..file.row(item.range.start, item.title.clone(), label)
                };
                if Some(item.level) == top {
                    // to the next heading at its level
                    let end = items[ix + 1..]
                        .iter()
                        .find(|i| i.kind == OutlineKind::Heading && i.level <= item.level)
                        .map_or(file.text.len(), |i| i.range.start);
                    let slice = file.text.get(item.range.start..end).unwrap_or_default();
                    out.sections.push(Section {
                        heading: row.clone(),
                        words: prose_words(&mask(slice, DocKind::Typst)).len(),
                    });
                }
                out.headings.push(row);
            }
            OutlineKind::Float => {
                let Some((kind, caption)) = item.title.split_once(": ") else {
                    continue;
                };
                let label = labels
                    .iter()
                    .find(|(_, offset, _)| {
                        *offset >= item.range.end
                            && file.text[item.range.end..*offset].trim().is_empty()
                    })
                    .map(|(n, ..)| n.clone());
                let row = file.row(item.range.start, caption.to_owned(), label);
                if kind == "Table" {
                    out.tables.push(row);
                } else if kind == "Figure" {
                    out.figures.push(row);
                }
            }
            OutlineKind::Entry => {}
        }
    }
}
