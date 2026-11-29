//! A Markdown document's insights (2.8.1's `scanMarkdown`): headings from the outline; images,
//! pipe tables, `$$` equations, `[@key]` citations, `{#id}` labels and the front matter from the
//! source (the block grammar doesn't parse inline markup), across its `include:` files.

use super::scan::{
    Citation, File, Insights, Metadata, Refs, Row, Section, parsed, shortened, words_in,
};
use regex::Regex;
use spectrum_editor::{Language, OutlineKind};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

fn re(pattern: &str) -> Regex {
    // the patterns are constants, tested below
    Regex::new(pattern).unwrap_or_else(|_| Regex::new("$^").unwrap_or_else(|_| unreachable!()))
}

static LABEL: LazyLock<Regex> = LazyLock::new(|| re(r"\{#([A-Za-z0-9_:.-]+)"));
static IMAGE: LazyLock<Regex> =
    LazyLock::new(|| re(r#"!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)(?:\{([^}]*)\})?"#));
static RULE: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*\|?[\s:|-]*-[\s:|-]*\|?\s*$"));
static CAPTION: LazyLock<Regex> =
    LazyLock::new(|| re(r"^Table:\s*(.*?)(?:\s*\{#([A-Za-z0-9_:.-]+)\})?\s*$"));
static DISPLAY: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?s)\$\$(.*?)\$\$(?:[ \t]*\{#([A-Za-z0-9_:.-]+)\})?"));
static BRACKETED: LazyLock<Regex> = LazyLock::new(|| re(r"\[[^\]]*@[^\]]*\]"));
static KEY: LazyLock<Regex> = LazyLock::new(|| re(r"@([A-Za-z0-9_:.-]+)"));
static CROSS_REF: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:fig|tbl|tab|eq|sec)[:-]"));

/// The front matter's text, between its `---` lines.
fn front_matter(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("---\n")?;
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        let bare = line.trim_end();
        if bare == "---" || bare == "..." {
            return Some(&rest[..at]);
        }
        at += line.len();
    }
    None
}

/// The files the front matter's `include:` joins to the document, from its folder; one that leaves
/// the project is left out (2.8's `markdownIncludes`).
pub(super) fn includes(text: &str, doc: &Path) -> Vec<PathBuf> {
    let Some(front) = front_matter(text) else {
        return Vec::new();
    };
    let lines: Vec<&str> = front.lines().collect();
    let Some(ix) = lines
        .iter()
        .position(|l| l.trim_start_matches(' ').starts_with("include") && l.contains(':'))
    else {
        return Vec::new();
    };
    let value = lines[ix].split_once(':').map_or("", |(_, v)| v).trim();
    let names: Vec<String> = if value.is_empty() {
        lines[ix + 1..]
            .iter()
            .map_while(|l| l.trim_start().strip_prefix('-'))
            .map(|n| n.trim().to_owned())
            .collect()
    } else {
        value
            .trim_start_matches('[')
            .trim_end_matches(']')
            .split(',')
            .map(|n| n.trim().to_owned())
            .collect()
    };
    let mut out = Vec::new();
    for name in names {
        let name = name.trim_matches(['"', '\'']);
        if name.is_empty() || name.starts_with('/') {
            continue;
        }
        let mut parts: Vec<&str> = doc
            .parent()
            .map(|p| p.iter().filter_map(|s| s.to_str()).collect())
            .unwrap_or_default();
        let mut inside = true;
        for part in name.split('/') {
            match part {
                ".." => inside = parts.pop().is_some() && inside,
                "" | "." => {}
                _ => parts.push(part),
            }
        }
        if inside {
            out.push(parts.iter().collect());
        }
    }
    out
}

pub(super) fn chain(
    doc: &Path,
    files: &HashSet<PathBuf, impl std::hash::BuildHasher>,
    read: &mut dyn FnMut(&Path) -> Option<String>,
) -> Vec<File> {
    let Some(main) = read(doc) else {
        return Vec::new();
    };
    let more = includes(&main.replace("\r\n", "\n"), doc);
    let mut out = vec![parsed(
        doc.to_path_buf(),
        &main,
        Language::Markdown,
        Vec::new(),
    )];
    for (ix, rel) in more.into_iter().enumerate() {
        if files.contains(&rel)
            && let Some(text) = read(&rel)
        {
            out.push(parsed(
                rel,
                &text,
                Language::Markdown,
                vec![usize::MAX - 1000 + ix],
            ));
        }
    }
    out
}

#[allow(
    clippy::too_many_lines,
    reason = "each kind in its turn, as 2.8's scan"
)]
pub(super) fn scan(chain: &[File], refs: &mut Refs) -> Insights {
    let mut out = Insights::default();
    if let Some(main) = chain.first() {
        out.metadata = metadata(&main.text);
    }
    for file in chain {
        let text = &file.text;
        let lines: Vec<&str> = text.split('\n').collect();
        let label = |out: &mut Insights, line: usize, name: &str| {
            out.labels.push(Row {
                file: file.rel.clone(),
                line,
                text: name.to_owned(),
                label: Some(name.to_owned()),
                ..Row::default()
            });
        };
        let items = file.outline();
        let top = items
            .iter()
            .filter(|i| i.kind == OutlineKind::Heading)
            .map(|i| i.level)
            .min();
        let heads: Vec<_> = items
            .iter()
            .filter(|i| i.kind == OutlineKind::Heading)
            .collect();
        for (ix, item) in heads.iter().enumerate() {
            let name = LABEL
                .captures(lines.get(item.line).copied().unwrap_or_default())
                .map(|c| c[1].to_owned());
            if let Some(name) = &name {
                label(&mut out, item.line, name);
            }
            let row = Row {
                level: Some(item.level),
                ..file.row(item.range.start, item.title.clone(), name)
            };
            if Some(item.level) == top {
                let end = heads[ix + 1..]
                    .iter()
                    .find(|i| i.level <= item.level)
                    .map_or(text.len(), |i| i.range.start);
                out.sections.push(Section {
                    heading: row.clone(),
                    words: words(text.get(item.range.start..end).unwrap_or_default()).words,
                });
            }
            out.headings.push(row);
        }
        for c in IMAGE.captures_iter(text) {
            let at = c.get(0).map_or(0, |m| m.start());
            let name = c.get(3).and_then(|a| label_in_attrs(a.as_str()));
            if let Some(name) = &name {
                label(&mut out, file.line_of(at), name);
            }
            let alt = c[1].trim();
            out.figures.push(file.row(
                at,
                if alt.is_empty() {
                    "(untitled)".to_owned()
                } else {
                    alt.to_owned()
                },
                name,
            ));
        }
        let mut i = 0;
        while i + 1 < lines.len() {
            if !lines[i].trim_start().starts_with('|') || !RULE.is_match(lines[i + 1]) {
                i += 1;
                continue;
            }
            let header = lines[i]
                .split('|')
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            let mut j = i + 1;
            while j + 1 < lines.len() && lines[j + 1].trim_start().starts_with('|') {
                j += 1;
            }
            let mut caption_at = j + 1;
            while caption_at < lines.len() && lines[caption_at].trim().is_empty() {
                caption_at += 1;
            }
            let name = lines
                .get(caption_at)
                .and_then(|l| CAPTION.captures(l))
                .and_then(|c| c.get(2).map(|m| m.as_str().to_owned()));
            if let Some(name) = &name {
                label(&mut out, caption_at, name);
            }
            out.tables.push(Row {
                file: file.rel.clone(),
                line: i,
                text: header,
                label: name,
                ..Row::default()
            });
            i = j + 1;
        }
        for c in DISPLAY.captures_iter(text) {
            let at = c.get(0).map_or(0, |m| m.start());
            let name = c.get(2).map(|m| m.as_str().to_owned());
            if let Some(name) = &name {
                label(&mut out, file.line_of(at), name);
            }
            out.equations.push(file.row(at, shortened(&c[1]), name));
        }
        for group in BRACKETED.find_iter(text) {
            for key in KEY.captures_iter(group.as_str()) {
                // [@fig:x] is a cross-reference, not a citation
                if CROSS_REF.is_match(&key[1]) {
                    refs.referred.insert(key[1].to_owned());
                    refs.references.push(key[1].to_owned());
                    continue;
                }
                out.citations.push(Citation {
                    key: key[1].to_owned(),
                    count: 1,
                    file: file.rel.clone(),
                    line: file.line_of(group.start()),
                    missing: false,
                });
            }
        }
    }
    let all: String = chain
        .iter()
        .map(|f| f.text.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    out.words = words(&all);
    out
}

fn label_in_attrs(attrs: &str) -> Option<String> {
    attrs
        .split_whitespace()
        .find_map(|a| a.strip_prefix('#'))
        .map(str::to_owned)
}

fn yaml_value(value: &str) -> String {
    let t = value.trim();
    if t.len() > 1
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].to_owned()
    } else {
        t.to_owned()
    }
}

/// The front matter as submission metadata (2.8's `markdownMetadata`).
pub(super) fn metadata(text: &str) -> Metadata {
    let mut meta = Metadata::default();
    let Some(front) = front_matter(text) else {
        return meta;
    };
    let mut fields: Vec<(String, Vec<String>)> = Vec::new();
    // a | or > block scalar's key, whose indented lines are its text (an abstract, usually)
    let mut block = false;
    for line in front.lines() {
        if block && (line.starts_with(char::is_whitespace) || line.trim().is_empty()) {
            if let Some((_, values)) = fields.last_mut() {
                let joined = [values.join(" "), line.trim().to_owned()].join(" ");
                *values = vec![joined.trim().to_owned()];
            }
            continue;
        }
        block = false;
        if let Some(item) = line.trim_start().strip_prefix("- ")
            && let Some((_, values)) = fields.last_mut()
        {
            // pandoc's author list as - name: …
            let item = item.trim_start();
            values.push(yaml_value(item.strip_prefix("name:").unwrap_or(item)));
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if !key.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            continue;
        }
        let value = value.trim();
        let values = if matches!(value.trim_end_matches(['+', '-']), "|" | ">") {
            block = true;
            Vec::new()
        } else if value.is_empty() {
            Vec::new()
        } else if value.starts_with('[') && value.ends_with(']') {
            value[1..value.len() - 1]
                .split(',')
                .map(yaml_value)
                .collect()
        } else {
            vec![yaml_value(value)]
        };
        fields.push((key.to_owned(), values));
    }
    let many = |name: &str| -> Vec<String> {
        fields
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let one = |name: &str| many(name).into_iter().next().unwrap_or_default();
    meta.title = one("title");
    meta.date = one("date");
    meta.abstract_text = one("abstract");
    meta.authors = many("author")
        .iter()
        .flat_map(|a| a.split(" and ").flat_map(|a| a.split(';')))
        .map(|a| a.trim().to_owned())
        .filter(|a| !a.is_empty())
        .collect();
    meta.keywords = many("keywords")
        .iter()
        .flat_map(|k| k.split([',', ';']))
        .map(|k| k.trim().to_owned())
        .filter(|k| !k.is_empty())
        .collect();
    meta
}

static FENCE: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^(```+|~~~+)[^\n]*\n"));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)<!--.*?-->"));
static DISPLAY_ANY: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)\$\$.*?\$\$"));
static INLINE: LazyLock<Regex> =
    LazyLock::new(|| re(r"\$[^\s$\\](?:\\.|[^$\\\n])*?\$|\$[^\s$\\]\$"));
static CODE: LazyLock<Regex> = LazyLock::new(|| re(r"`+[^`]*`+"));
static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"</?[A-Za-z][^>]*>"));
static IMG: LazyLock<Regex> = LazyLock::new(|| re(r"!\[[^\]]*\]\([^)]*\)"));
static TARGET: LazyLock<Regex> = LazyLock::new(|| re(r"\]\([^)]*\)"));
static CITE: LazyLock<Regex> =
    LazyLock::new(|| re(r"\[[^\]]*@[^\]]*\]|(?:^|[^\w.])@[A-Za-z0-9_][\w:.-]*"));
static ATTRS: LazyLock<Regex> = LazyLock::new(|| re(r"\{[#.][^}]*\}"));
static HEADING: LazyLock<Regex> = LazyLock::new(|| re(r"^ {0,3}#{1,6}\s+(.*)$"));
static MARKER: LazyLock<Regex> = LazyLock::new(|| re(r"^ {0,3}(?:[-*+]|\d+[.)]|>)\s+"));

/// A Markdown document's words: the prose alone, without the front matter, code, maths, comments,
/// tags, image paths, link targets and citations; headings counted apart, as texcount does
/// (2.8's `markdownWords`).
// ponytail: indented code blocks count as prose; fenced ones, which pandoc's authors mostly use, do not
pub(super) fn words(source: &str) -> super::scan::Words {
    let source = source.replace("\r\n", "\n");
    let mut text = match front_matter(&source) {
        Some(front) => source[4 + front.len()..]
            .split_once('\n')
            .map_or("", |(_, rest)| rest)
            .to_owned(),
        None => source.clone(),
    };
    // fenced code: each opening fence to its closing one
    let mut kept = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(open) = FENCE.find(rest) {
        kept.push_str(&rest[..open.start()]);
        let fence: String = open
            .as_str()
            .chars()
            .take_while(|c| *c == '`' || *c == '~')
            .collect();
        let after = &rest[open.end()..];
        rest = after
            .match_indices(&fence)
            .find(|(at, _)| *at == 0 || after.as_bytes()[at - 1] == b'\n')
            .map_or("", |(at, _)| {
                after[at..].split_once('\n').map_or("", |(_, r)| r)
            });
        kept.push(' ');
    }
    kept.push_str(rest);
    text = COMMENT.replace_all(&kept, " ").into_owned();
    let maths_display = DISPLAY_ANY.find_iter(&text).count();
    text = DISPLAY_ANY.replace_all(&text, " ").into_owned();
    let maths_inline = INLINE.find_iter(&text).count();
    for pattern in [&*INLINE, &*CODE, &*TAG, &*IMG] {
        text = pattern.replace_all(&text, " ").into_owned();
    }
    text = TARGET.replace_all(&text, "]").into_owned();
    for pattern in [&*CITE, &*ATTRS] {
        text = pattern.replace_all(&text, " ").into_owned();
    }
    let (mut headers, mut words) = (0, 0);
    for line in text.split('\n') {
        if let Some(c) = HEADING.captures(line) {
            headers += words_in(&c[1]);
        } else if !RULE.is_match(line) || !line.contains('-') {
            words += words_in(&MARKER.replace(line, ""));
        }
    }
    super::scan::Words {
        words: words + headers,
        in_text: words,
        in_headers: headers,
        outside_text: None,
        maths_inline,
        maths_display,
    }
}
