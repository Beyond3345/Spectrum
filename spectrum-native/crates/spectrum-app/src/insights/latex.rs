//! A LaTeX document's insights from its syntax tree: headings and floats from the outline; labels,
//! references, citations, numbered equations and the submission details from the tree's nodes.

use super::scan::{File, Insights, Refs, Row, Section, collapse, ref_mark, shortened, words_in};
use spectrum_checkers::{DocKind, mask, prose_words};
use spectrum_editor::OutlineKind;
use tree_sitter::Node;

/// The numbered displays (their starred forms aren't).
const EQUATIONS: [&str; 7] = [
    "equation", "align", "gather", "multline", "flalign", "alignat", "eqnarray",
];

pub(super) fn scan(chain: &[File], refs: &mut Refs) -> Insights {
    let mut out = Insights::default();
    for file in chain {
        let labels = nodes(file, &mut out, refs);
        outline(file, &labels, &mut out);
        words(file, &mut out);
    }
    out
}

/// A label definition: its name and where it is.
struct Label {
    name: String,
    offset: usize,
    line: usize,
}

fn text<'a>(file: &'a File, node: Node<'_>) -> &'a str {
    file.text.get(node.byte_range()).unwrap_or_default()
}

/// The text between a group's brackets.
fn inside<'a>(file: &'a File, group: Node<'_>) -> &'a str {
    let t = text(file, group);
    let t = t.strip_prefix(['{', '[']).unwrap_or(t);
    t.strip_suffix(['}', ']']).unwrap_or(t)
}

/// An environment's name (`figure*`) and its body between `\begin{…}[…]` and `\end{…}`.
fn environment<'a>(file: &'a File, env: Node<'_>) -> Option<(&'a str, usize, &'a str)> {
    let begin = env.child_by_field_name("begin")?;
    let name = begin.child_by_field_name("name")?;
    let end = env.child_by_field_name("end")?;
    let body = file.text.get(begin.end_byte()..end.start_byte())?;
    Some((inside(file, name).trim(), begin.end_byte(), body))
}

/// Walks every node of the file's tree, collecting what isn't in the outline.
#[allow(clippy::too_many_lines, reason = "one match over the node kinds")]
fn nodes(file: &File, out: &mut Insights, refs: &mut Refs) -> Vec<Label> {
    let mut labels = Vec::new();
    let Some(tree) = file.syntax.tree() else {
        return labels;
    };
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        let meta = &mut out.metadata;
        match node.kind() {
            "label_definition" => {
                if let Some(name) = node
                    .child_by_field_name("name")
                    .and_then(|g| g.child_by_field_name("label"))
                {
                    let name = text(file, name).trim().to_owned();
                    out.labels
                        .push(file.row(node.start_byte(), name.clone(), Some(name.clone())));
                    labels.push(Label {
                        name,
                        offset: node.start_byte(),
                        line: file.line_of(node.start_byte()),
                    });
                }
            }
            "label_reference" => {
                if let Some(names) = node.child_by_field_name("names") {
                    let mut walk = names.walk();
                    for label in names.children_by_field_name("label", &mut walk) {
                        let key = text(file, label).trim().to_owned();
                        refs.referred.insert(key.clone());
                        refs.references.push(key);
                    }
                }
            }
            "citation" => {
                if let Some(keys) = node.child_by_field_name("keys") {
                    for key in inside(file, keys).split(',').map(str::trim) {
                        if !key.is_empty() && key != "*" {
                            out.citations.push(super::scan::Citation {
                                key: key.to_owned(),
                                count: 1,
                                file: file.rel.clone(),
                                line: file.line_of(node.start_byte()),
                                missing: false,
                            });
                        }
                    }
                }
            }
            "math_environment" => {
                if let Some((name, start, body)) = environment(file, node) {
                    let bare = name.trim_end_matches('*');
                    if EQUATIONS.contains(&bare) || bare == "displaymath" {
                        out.words.maths_display += 1;
                    }
                    if EQUATIONS.contains(&name) {
                        equations(file, name, start, body, out);
                    }
                }
            }
            "inline_formula" => out.words.maths_inline += 1,
            "displayed_equation" => out.words.maths_display += 1,
            "title_declaration" if meta.title.is_empty() => {
                if let Some(t) = node.child_by_field_name("text") {
                    meta.title = plain_text(inside(file, t));
                }
            }
            "author_declaration" => {
                if let Some(list) = node.child_by_field_name("authors") {
                    // each name up to its first \\ (an affiliation follows)
                    let mut walk = list.walk();
                    for author in list
                        .named_children(&mut walk)
                        .filter(|n| n.kind() == "author")
                    {
                        let raw = text(file, author);
                        let name = plain_text(raw.split("\\\\").next().unwrap_or(raw));
                        if !name.is_empty() {
                            meta.authors.push(name);
                        }
                    }
                }
            }
            "generic_command" => {
                let name = node
                    .child_by_field_name("command")
                    .map(|c| text(file, c))
                    .unwrap_or_default();
                let mut walk = node.walk();
                let arg = node
                    .children_by_field_name("arg", &mut walk)
                    .next()
                    .map(|a| inside(file, a));
                match (name, arg) {
                    ("\\date", Some(arg)) if meta.date.is_empty() => meta.date = plain_text(arg),
                    ("\\keywords", Some(arg)) if meta.keywords.is_empty() => {
                        meta.keywords = keywords(arg);
                    }
                    ("\\abstract", Some(arg)) if meta.abstract_text.is_empty() => {
                        meta.abstract_text = plain_text(arg);
                    }
                    _ => {}
                }
            }
            "generic_environment" => match environment(file, node) {
                Some(("abstract", _, body)) if meta.abstract_text.is_empty() => {
                    meta.abstract_text = plain_text(body);
                }
                Some(("keywords" | "keyword" | "IEEEkeywords", _, body))
                    if meta.keywords.is_empty() =>
                {
                    meta.keywords = keywords(body);
                }
                _ => {}
            },
            _ => {}
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return labels;
            }
        }
    }
}

fn keywords(list: &str) -> Vec<String> {
    list.replace("\\sep", ",")
        .replace("\\and", ",")
        .split([',', ';', '·'])
        .map(plain_text)
        .filter(|k| !k.is_empty())
        .collect()
}

/// An equation or multline is one numbered row; an align, gather, flalign, alignat or eqnarray a
/// row for each line without `\nonumber` or `\notag`, a `\\` inside a nested environment (cases, a
/// matrix) not ending one.
// ponytail: eqnarray's lines are read as amsmath's, so its unnumbered ones are approximate
fn equations(file: &File, name: &str, mut start: usize, mut body: &str, out: &mut Insights) {
    let mut push = |at: usize, src: &str| {
        let label = first_label(src);
        let maths = without_labels(src);
        out.equations.push(file.row(at, shortened(&maths), label));
    };
    if name == "equation" || name == "multline" {
        push(start, body);
        return;
    }
    // alignat starts with the number of column pairs
    if name == "alignat"
        && let Some(rest) = body.trim_start().strip_prefix('{')
        && let Some(close) = rest.find('}')
    {
        let skipped = body.len() - rest.len() + close + 1;
        start += skipped;
        body = &body[skipped..];
    }
    let mut from = 0;
    for (end, next) in line_ends(body)
        .into_iter()
        .chain([(body.len(), body.len())])
    {
        let line = &body[from..end];
        if !line.trim().is_empty() && !line.contains("\\nonumber") && !line.contains("\\notag") {
            push(start + from + (line.len() - line.trim_start().len()), line);
        }
        from = next;
    }
}

/// Where the display's lines end: each top-level `\\` (with its `*` and `[2pt]`), as (start, after).
fn line_ends(body: &str) -> Vec<(usize, usize)> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"\\begin") {
            depth += 1;
            i += 6;
        } else if bytes[i..].starts_with(b"\\end") {
            depth = depth.saturating_sub(1);
            i += 4;
        } else if bytes[i..].starts_with(b"\\\\") {
            let mut after = i + 2;
            if bytes.get(after) == Some(&b'*') {
                after += 1;
            }
            if bytes.get(after) == Some(&b'[')
                && let Some(close) = bytes[after..].iter().position(|&b| b == b']')
            {
                after += close + 1;
            }
            if depth == 0 {
                out.push((i, after));
            }
            i = after;
        } else if bytes[i] == b'\\' {
            i += 1 + body
                .get(i + 1..)
                .and_then(|s| s.chars().next())
                .map_or(0, char::len_utf8);
        } else {
            i += body
                .get(i..)
                .and_then(|s| s.chars().next())
                .map_or(1, char::len_utf8);
        }
    }
    out
}

fn first_label(src: &str) -> Option<String> {
    let at = src.find("\\label")?;
    let rest = src[at + 6..].trim_start().strip_prefix('{')?;
    Some(rest[..rest.find('}')?].trim().to_owned())
}

fn without_labels(src: &str) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(at) = rest.find("\\label") {
        out.push_str(&rest[..at]);
        rest = &rest[at + 6..];
        if let Some(open) = rest.trim_start().strip_prefix('{')
            && let Some(close) = open.find('}')
        {
            rest = &open[close + 1..];
        }
    }
    out.push_str(rest);
    collapse(&out)
}

/// Headings and floats from the outline, each with its label.
fn outline(file: &File, labels: &[Label], out: &mut Insights) {
    let items = file.outline();
    let top = items
        .iter()
        .filter(|i| i.kind == OutlineKind::Heading)
        .map(|i| i.level)
        .min();
    for item in items {
        let at = item.range.start;
        match item.kind {
            OutlineKind::Heading => {
                let starred = file.text[at..]
                    .trim_start_matches('\\')
                    .trim_start_matches(char::is_alphabetic)
                    .starts_with('*');
                // \label{sec:x} on the heading's line, or alone on the next
                // ponytail: a title running over lines finds its label only when it ends on the next
                let label = (!starred)
                    .then(|| {
                        labels.iter().find(|l| {
                            l.offset > at
                                && (l.line == item.line
                                    || (l.line == item.line + 1
                                        && file.text[file.buffer.line_range(l.line)]
                                            .trim_start()
                                            .starts_with("\\label")))
                        })
                    })
                    .flatten()
                    .map(|l| l.name.clone());
                let row = Row {
                    level: Some(item.level),
                    starred,
                    ..file.row(at, item.title.clone(), label)
                };
                if Some(item.level) == top {
                    let words = prose(file, item.range.clone());
                    out.sections.push(Section {
                        heading: row.clone(),
                        words,
                    });
                }
                out.headings.push(row);
            }
            OutlineKind::Float => {
                let Some((kind, caption)) = item.title.split_once(": ") else {
                    continue;
                };
                // the last \caption is the float's own (sub-figures' come first); a label before
                // it is the fallback
                let body = &file.text[item.range.clone()];
                let caption_at = body.rfind("\\caption").map_or(at, |c| at + c);
                let inside: Vec<_> = labels
                    .iter()
                    .filter(|l| item.range.contains(&l.offset))
                    .collect();
                let label = inside
                    .iter()
                    .find(|l| l.offset > caption_at)
                    .or(inside.last())
                    .map(|l| l.name.clone());
                let row = file.row(at, caption.to_owned(), label);
                match kind {
                    "Figure" => out.figures.push(row),
                    "Table" => out.tables.push(row),
                    _ => {}
                }
            }
            OutlineKind::Entry => {}
        }
    }
}

/// The prose words of a range of the file, as the spell checker finds them.
fn prose(file: &File, range: std::ops::Range<usize>) -> usize {
    let slice = file.text.get(range).unwrap_or_default();
    prose_words(&mask(slice, DocKind::Latex)).len()
}

/// The estimate for when texcount can't count: the body's prose, its headings apart.
fn words(file: &File, out: &mut Insights) {
    let text = &file.text;
    let start = text
        .find("\\begin{document}")
        .map_or(0, |at| at + "\\begin{document}".len());
    let end = text
        .rfind("\\end{document}")
        .filter(|&e| e >= start)
        .unwrap_or(text.len());
    let headers: usize = file
        .outline()
        .iter()
        .filter(|i| i.kind == OutlineKind::Heading)
        .map(|i| words_in(&i.title))
        .sum();
    let all = prose(file, start..end);
    out.words.in_headers += headers;
    out.words.in_text += all.saturating_sub(headers);
    out.words.words += all.max(headers);
}

/// LaTeX made readable for a list (2.8's `plainText`): commands dropped and their arguments kept,
/// ties, control spaces and braces gone, paragraphs kept. Links keep their text,
/// `\texorpdfstring` its first form; URLs, images, spacing, labels, notes and citations go, and a
/// `\ref` waits for `with_numbers`.
#[allow(clippy::too_many_lines, reason = "one pass over the characters")]
pub(super) fn plain_text(tex: &str) -> String {
    const DROPPED: [&str; 10] = [
        "label",
        "index",
        "footnote",
        "thanks",
        "url",
        "includegraphics",
        "hspace",
        "vspace",
        "orcid",
        "email",
    ];
    const LOGOS: [&str; 7] = [
        "LaTeXe", "LaTeX", "TeX", "BibTeX", "XeLaTeX", "LuaLaTeX", "pdfLaTeX",
    ];
    let b = tex.as_bytes();
    let mut out = String::with_capacity(tex.len());
    let mut i = 0;
    let mut maths = false;
    // the group starting at `at` (after spaces): its text and where it ends
    let group = |at: usize| -> Option<(&str, usize)> {
        let open = at + tex[at..].len() - tex[at..].trim_start().len();
        if b.get(open) != Some(&b'{') {
            return None;
        }
        let mut depth = 0;
        for (j, &c) in b.iter().enumerate().skip(open) {
            match c {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((&tex[open + 1..j], j + 1));
                    }
                }
                _ => {}
            }
        }
        None
    };
    let options = |mut at: usize| {
        while let Some(rest) = tex.get(at..).map(str::trim_start)
            && rest.starts_with('[')
            && let Some(close) = rest.find(']')
        {
            at = tex.len() - rest.len() + close + 1;
        }
        at
    };
    while i < b.len() {
        match b[i] {
            b'%' => i = tex[i..].find('\n').map_or(b.len(), |n| i + n),
            b'$' => {
                maths = !maths;
                out.push('$');
                i += 1;
            }
            b'~' => {
                out.push(' ');
                i += 1;
            }
            b'{' | b'}' => i += 1,
            b'`' if !maths && tex[i..].starts_with("``") => {
                out.push('“');
                i += 2;
            }
            b'\'' if !maths && tex[i..].starts_with("''") => {
                out.push('”');
                i += 2;
            }
            b'-' if !maths && tex[i..].starts_with("---") => {
                out.push('—');
                i += 3;
            }
            b'-' if !maths && tex[i..].starts_with("--") => {
                out.push('–');
                i += 2;
            }
            b'\\' => {
                let name_len = tex[i + 1..]
                    .bytes()
                    .take_while(u8::is_ascii_alphabetic)
                    .count();
                if name_len == 0 {
                    match b.get(i + 1) {
                        Some(b'\\') => {
                            out.push(' ');
                            i = options(i + 2);
                        }
                        Some(&c) if b"&%$#_{} ,".contains(&c) => {
                            out.push(char::from(c));
                            i += 2;
                        }
                        _ => {
                            i += 1 + tex
                                .get(i + 1..)
                                .and_then(|s| s.chars().next())
                                .map_or(0, char::len_utf8);
                        }
                    }
                    continue;
                }
                let name = &tex[i + 1..i + 1 + name_len];
                let mut at = i + 1 + name_len;
                if b.get(at) == Some(&b'*') {
                    at += 1;
                }
                let refers = name.ends_with("ref") && !name.starts_with("hyper");
                if DROPPED.contains(&name) || name.to_ascii_lowercase().contains("cite") {
                    at = options(at);
                    i = group(at).map_or(at, |(_, end)| end);
                } else if refers {
                    i = match group(at) {
                        Some((keys, end)) => {
                            out.push_str(&ref_mark(name.starts_with("page"), keys));
                            end
                        }
                        None => at,
                    };
                } else if name == "href" {
                    let after = group(options(at)).map_or(at, |(_, end)| end);
                    i = after;
                } else if name == "texorpdfstring" {
                    i = match group(at) {
                        Some((first, end)) => {
                            out.push_str(&plain_text(first));
                            group(end).map_or(end, |(_, end)| end)
                        }
                        None => at,
                    };
                } else if let Some(logo) = LOGOS.iter().find(|&&l| l == name) {
                    out.push_str(if *logo == "LaTeXe" { "LaTeX2e" } else { logo });
                    i = at;
                    if tex[i..].starts_with("{}") {
                        i += 2;
                    } else if tex[i..].starts_with("\\ ") {
                        out.push(' ');
                        i += 2;
                    }
                } else {
                    i = options(at);
                }
            }
            _ => {
                let c = tex[i..].chars().next().unwrap_or(' ');
                out.push(c);
                i += c.len_utf8();
            }
        }
    }
    out.split("\n\n")
        .flat_map(|p| p.split("\n \n"))
        .map(collapse)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}
