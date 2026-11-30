//! The Markdown preview's reading of a pandoc Markdown document (2.8's `previewText.ts`): line for
//! line the same text, so each block keeps its source line, with what plain Markdown lacks made
//! plain first. Pure; tested below.
//!
//! - the front matter becomes blank lines, its title, authors and date read apart;
//! - `@fig:x`, `@tbl:x`, `@eq:x` and `@sec:x` become "Figure 1" and the like, numbered as
//!   crossref.lua numbers them; `[@key]` citations become `[key]`; `^[a note]` becomes `(a note)`;
//! - `{#…}` attributes go, a numbered heading gets its number, a `Table:` caption is marked;
//! - display maths `$$ … $$ {#eq:x}` keeps its lines; its number is kept by line.

use regex::{Captures, Regex};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Meta {
    pub title: String,
    pub authors: Vec<String>,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Label {
    word: &'static str,
    number: Option<String>,
    title: String,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Prepared {
    pub markdown: String,
    pub meta: Meta,
    /// By source line (1-based): the number and caption a picture or Mermaid block shows with.
    pub figures: HashMap<usize, (String, String)>,
    /// By source line (1-based) of a labelled display equation: its number.
    pub equations: HashMap<usize, String>,
    /// Lines (1-based) of `Table: …` captions, drawn as captions.
    pub captions: HashMap<usize, String>,
}

/// A fixed pattern, compiled once (the tests below run every one).
macro_rules! re {
    ($pattern:expr) => {
        LazyLock::new(|| {
            #[allow(clippy::unwrap_used)]
            Regex::new($pattern).unwrap()
        })
    };
}

static FENCE: LazyLock<Regex> = re!(r"^\s*(`{3,}|~{3,})(.*)$");
static HEADING: LazyLock<Regex> = re!(r"^(#{1,6})\s+(.*?)\s*(?:\{([^}]*)\})?\s*$");
static IMAGE: LazyLock<Regex> = re!(r"^\s*!\[([^\]]+)\]\(([^)]*)\)(\{[^}]*\})?\s*$");
static CAPTION: LazyLock<Regex> = re!(r"^\s*(?:Table)?:\s+(.*?)\s*(?:\{([^}]*)\})?\s*$");
static DISPLAY: LazyLock<Regex> = re!(r"\$\$([\s\S]+?)\$\$(?:[ \t]*\{#([^}\s]+)\})?");
static BRACKET: LazyLock<Regex> = re!(r"\[([^\[\]]*@[^\[\]]*)\]");
static REF: LazyLock<Regex> = re!(r"(^|[^\w@.])(-?)@((?:fig|tbl|tab|eq|sec)[:-][\w:.-]*\w)");
static NOTE: LazyLock<Regex> = re!(r"\^\[([^\]]*)\]");
static ATTRS: LazyLock<Regex> = re!(r"(!\[[^\]]*\]\([^)]*\))\{[^}]*\}");
static ID: LazyLock<Regex> = re!(r"#([^\s}]+)");
static MERMAID_CAPTION: LazyLock<Regex> = re!(r#"caption\s*=\s*"([^"]*)""#);
static KIND: LazyLock<Regex> = re!(r"^(fig|tbl|tab|eq|sec)[:-]");
static MERMAID_INFO: LazyLock<Regex> = re!(r"^\s*(?:mermaid\b|\{[^}]*\.mermaid\b[^}]*\})");

/// Each fenced block whose info is mermaid (```mermaid or ```{.mermaid …}): its code and the
/// 1-based line of its fence (2.8's `mermaidBlocks`).
pub(crate) fn mermaid_blocks(text: &str) -> Vec<(String, u32)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some(open) = FENCE.captures(lines[i]) else {
            i += 1;
            continue;
        };
        let fence = &open[1];
        let closes = |line: &str| {
            let line = line.trim();
            line.len() >= fence.len() && line.chars().all(|c| fence.starts_with(c))
        };
        let end = (i + 1..lines.len())
            .find(|&e| closes(lines[e]))
            .unwrap_or(lines.len());
        if MERMAID_INFO.is_match(&open[2]) {
            blocks.push((
                lines[i + 1..end].join("\n"),
                u32::try_from(i + 1).unwrap_or(u32::MAX),
            ));
        }
        i = end + 1;
    }
    blocks
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return v[1..v.len() - 1].to_owned();
        }
    }
    v.to_owned()
}

/// Drops an inline YAML comment (` #…`) only when outside single or double quotes.
fn strip_yaml_comment(v: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut prev_space = false;
    let mut escaped = false;
    for (i, c) in v.char_indices() {
        if escaped {
            escaped = false;
            prev_space = false;
            continue;
        }
        if quote == Some('"') && c == '\\' {
            escaped = true;
            prev_space = false;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == '#' && prev_space {
            return &v[..i];
        }
        prev_space = c.is_whitespace();
    }
    v
}

/// The front matter's line count, its meta and whether sections are numbered.
fn front_matter(lines: &[&str]) -> (usize, Meta, bool) {
    let mut meta = Meta::default();
    let mut numbered = false;
    if lines.first().map(|l| l.trim()) != Some("---") {
        return (0, meta, false);
    }
    let Some(end) = lines
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, l)| matches!(l.trim_end(), "---" | "..."))
        .map(|(i, _)| i)
    else {
        return (0, meta, false);
    };
    let mut field = String::new();
    for line in &lines[1..end] {
        let trimmed = line.trim_start();
        if let Some(item) = trimmed.strip_prefix("- ")
            && field == "author"
        {
            let item = item.trim_start();
            let item = item.strip_prefix("name:").unwrap_or(item);
            meta.authors.push(unquote(item));
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if !key.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            || !key
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        {
            continue;
        }
        key.clone_into(&mut field);
        let value = unquote(strip_yaml_comment(value));
        match key {
            "title" => meta.title = value,
            "date" => meta.date = value,
            "author" if !value.is_empty() => meta.authors.extend(
                value
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .split([',', ';'])
                    .flat_map(|a| a.split(" and "))
                    .map(unquote)
                    .filter(|a| !a.is_empty()),
            ),
            "numbersections" | "number-sections" => {
                numbered = matches!(value.to_ascii_lowercase().as_str(), "true" | "yes");
            }
            _ => {}
        }
    }
    (end + 1, meta, numbered)
}

/// The lines inside fenced code, which nothing reads.
fn in_code(lines: &[String]) -> Vec<bool> {
    let mut code = vec![false; lines.len()];
    let mut i = 0;
    while i < lines.len() {
        if let Some(open) = FENCE.captures(&lines[i]) {
            let fence = &open[1];
            let (mark, len) = (fence.as_bytes()[0], fence.len());
            let mut end = i + 1;
            while end < lines.len() {
                let t = lines[end].trim();
                if t.len() >= len && t.bytes().all(|b| b == mark) {
                    break;
                }
                end += 1;
            }
            for flag in code.iter_mut().take(end).skip(i + 1) {
                *flag = true;
            }
            i = end;
        }
        i += 1;
    }
    code
}

fn attribute_id(attrs: &str) -> String {
    ID.captures(attrs)
        .map(|c| c[1].to_owned())
        .unwrap_or_default()
}

#[allow(clippy::too_many_lines, reason = "2.8's one pass, in its order")]
pub(super) fn prepare(source: &str) -> Prepared {
    let text = source.replace("\r\n", "\n").replace('\r', "\n");
    let raw: Vec<&str> = text.split('\n').collect();
    let (end, meta, numbered) = front_matter(&raw);
    let mut lines: Vec<String> = raw.iter().map(|l| (*l).to_owned()).collect();
    for line in lines.iter_mut().take(end) {
        line.clear();
    }
    let code = in_code(&lines);
    let mut labels: HashMap<String, Label> = HashMap::new();
    let mut out = Prepared {
        meta,
        ..Prepared::default()
    };
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    let mut next = |word: &'static str| {
        let n = counts.entry(word).or_insert(0);
        *n += 1;
        n.to_string()
    };
    let mut label = |id: String, value: Label| {
        if KIND.is_match(&id) {
            labels.entry(id).or_insert(value);
        }
    };
    let mut sections: Vec<usize> = Vec::new();
    for i in end..lines.len() {
        if code[i] {
            continue;
        }
        let line = lines[i].clone();
        if let Some(fence) = FENCE.captures(&line) {
            let info = fence[2].to_owned();
            if info.contains(".mermaid")
                && let Some(caption) = MERMAID_CAPTION.captures(&info).map(|c| c[1].to_owned())
            {
                let number = next("Figure");
                out.figures.insert(i + 1, (number.clone(), caption));
                label(
                    attribute_id(&info),
                    Label {
                        word: "Figure",
                        number: Some(number),
                        title: String::new(),
                    },
                );
            }
            if info.trim_start().starts_with('{') && info.contains(".mermaid") {
                lines[i] = format!("{}mermaid", &fence[1]);
            }
            continue;
        }
        if let Some(h) = HEADING.captures(&line) {
            let attrs = h.get(3).map_or("", |m| m.as_str());
            let level = h[1].len();
            let unnumbered = attrs
                .split_whitespace()
                .any(|a| a == ".unnumbered" || a == "-");
            let mut number = None;
            if !unnumbered {
                sections.resize(level.max(sections.len()), 0);
                sections[level - 1] += 1;
                sections.truncate(level);
                if numbered {
                    number = Some(
                        sections
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join("."),
                    );
                }
            }
            label(
                attribute_id(attrs),
                Label {
                    word: "Section",
                    number: number.clone(),
                    title: h[2].to_owned(),
                },
            );
            lines[i] = match number {
                Some(n) => format!("{} {n} {}", &h[1], &h[2]),
                None => format!("{} {}", &h[1], &h[2]),
            };
            continue;
        }
        let blank = |j: Option<usize>| {
            j.and_then(|j| lines.get(j))
                .is_none_or(|l| l.trim().is_empty())
        };
        if let Some(img) = IMAGE.captures(&line)
            && blank(i.checked_sub(1))
            && blank(Some(i + 1))
        {
            let number = next("Figure");
            out.figures
                .insert(i + 1, (number.clone(), img[1].to_owned()));
            label(
                attribute_id(img.get(3).map_or("", |m| m.as_str())),
                Label {
                    word: "Figure",
                    number: Some(number),
                    title: String::new(),
                },
            );
        }
        let table_near = [i.checked_sub(2), i.checked_sub(1), Some(i + 1), Some(i + 2)]
            .into_iter()
            .flatten()
            .any(|j| {
                lines
                    .get(j)
                    .is_some_and(|l| l.trim_start().starts_with('|'))
            });
        if let Some(c) = CAPTION.captures(&line)
            && table_near
        {
            let number = next("Table");
            label(
                attribute_id(c.get(2).map_or("", |m| m.as_str())),
                Label {
                    word: "Table",
                    number: Some(number.clone()),
                    title: String::new(),
                },
            );
            out.captions
                .insert(i + 1, format!("Table {number}: {}", &c[1]));
            // a blank line ends the table it touches; the preview draws the caption
            lines[i] = String::new();
        }
    }
    // labelled equations, on one line or several, outside code
    let joined = lines.join("\n");
    let line_at = |at: usize| joined[..at].matches('\n').count();
    for m in DISPLAY.captures_iter(&joined) {
        let at = m.get(0).map_or(0, |m| m.start());
        if let Some(id) = m.get(2)
            && !code[line_at(at)]
        {
            let number = next("Equation");
            out.equations.insert(line_at(at) + 1, number.clone());
            label(
                id.as_str().to_owned(),
                Label {
                    word: "Equation",
                    number: Some(number),
                    title: String::new(),
                },
            );
        }
    }
    let word = |l: &Label| match (&l.number, l.word) {
        (None, "Section") => l.title.clone(),
        (n, "Equation") => format!("Equation ({})", n.clone().unwrap_or_default()),
        (n, w) => format!("{w} {}", n.clone().unwrap_or_default()),
    };
    let refs = |group: &str| -> String {
        let items: Vec<(bool, Option<&Label>)> = Regex::new(r"(-?)@([\w:.-]*\w)")
            .ok()
            .map(|r| {
                r.captures_iter(group)
                    .map(|c| (!c[1].is_empty(), labels.get(&c[2])))
                    .collect()
            })
            .unwrap_or_default();
        let same = items.len() > 1
            && items.iter().all(|(_, l)| {
                l.is_some_and(|l| l.number.is_some() && Some(l.word) == items[0].1.map(|f| f.word))
            });
        let parts: Vec<String> = items
            .iter()
            .map(|(minus, l)| match l {
                None => "??".to_owned(),
                Some(l) if *minus || same => {
                    if l.word == "Equation" {
                        format!("({})", l.number.clone().unwrap_or_default())
                    } else {
                        l.number.clone().unwrap_or_else(|| l.title.clone())
                    }
                }
                Some(l) => word(l),
            })
            .collect();
        let list = match parts.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            Some((last, _)) => last.clone(),
            None => String::new(),
        };
        match items.first().and_then(|(_, l)| *l) {
            Some(first) if same => format!("{}s {list}", first.word),
            _ => list,
        }
    };
    // the equation labels go; their lines stay
    let text = DISPLAY.replace_all(&joined, |c: &Captures| format!("$${}$$", &c[1]));
    let mut out_lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    for (i, line) in out_lines.iter_mut().enumerate().skip(end) {
        if code.get(i).copied().unwrap_or(false) || FENCE.is_match(line) {
            continue;
        }
        // text outside inline code only
        let parts: Vec<String> = split_code(line)
            .into_iter()
            .map(|(part, is_code)| {
                if is_code {
                    return part;
                }
                let part = BRACKET.replace_all(&part, |c: &Captures| {
                    let inner = &c[1];
                    let ids: Vec<&str> = inner
                        .split('@')
                        .skip(1)
                        .map(|s| {
                            s.split(|ch: char| !(ch.is_alphanumeric() || ":._-".contains(ch)))
                                .next()
                                .unwrap_or("")
                        })
                        .collect();
                    if !ids.is_empty() && ids.iter().all(|id| KIND.is_match(id)) {
                        refs(inner)
                    } else {
                        format!("[{}]", inner.replace('@', ""))
                    }
                });
                let part = REF.replace_all(&part, |c: &Captures| {
                    format!("{}{}", &c[1], refs(&c[0][c[1].len()..]))
                });
                let part = NOTE.replace_all(&part, "($1)");
                ATTRS.replace_all(&part, "$1").into_owned()
            })
            .collect();
        *line = parts.concat();
    }
    out.markdown = out_lines.join("\n");
    out
}

/// A line in pieces: (text, is inline code), code spans kept whole.
fn split_code(line: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find('`') {
        let ticks = rest[start..].bytes().take_while(|b| *b == b'`').count();
        let fence = &rest[start..start + ticks];
        let Some(close) = rest[start + ticks..].find(fence) else {
            break;
        };
        let end = start + ticks + close + ticks;
        out.push((rest[..start].to_owned(), false));
        out.push((rest[start..end].to_owned(), true));
        rest = &rest[end..];
    }
    out.push((rest.to_owned(), false));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_numbers_and_references_read_as_2_8_does() {
        let doc = "---\ntitle: \"A Study\"\nauthor:\n  - Ann\n  - name: Bo\ndate: 2026\nnumbersections: true\n---\n\n# Intro {#sec:intro}\n\nSee @fig:cat and [@fig:cat; @fig:dog], @eq:e and [@smith2020].\n\n![A cat](cat.png){#fig:cat}\n\n![A dog](dog.png){#fig:dog}\n\n$$ E = mc^2 $$ {#eq:e}\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nTable: Numbers {#tbl:n}\n\nA note^[quietly]. `@fig:cat stays`\n";
        let p = prepare(doc);
        assert_eq!(p.meta.title, "A Study");
        assert_eq!(p.meta.authors, ["Ann", "Bo"]);
        assert_eq!(p.meta.date, "2026");
        let lines: Vec<&str> = p.markdown.split('\n').collect();
        assert_eq!(lines.len(), doc.split('\n').count(), "line for line");
        assert_eq!(lines[9], "# 1 Intro");
        assert_eq!(
            lines[11],
            "See Figure 1 and Figures 1 and 2, Equation (1) and [smith2020]."
        );
        assert_eq!(
            p.figures.get(&14),
            Some(&("1".to_owned(), "A cat".to_owned()))
        );
        assert_eq!(lines[13], "![A cat](cat.png)");
        assert_eq!(p.equations.get(&18), Some(&"1".to_owned()));
        assert_eq!(lines[17], "$$ E = mc^2 $$");
        assert_eq!(
            p.captions.get(&24).map(String::as_str),
            Some("Table 1: Numbers")
        );
        assert_eq!(lines[25], "A note(quietly). `@fig:cat stays`");
    }

    #[test]
    fn mermaid_blocks_are_found_by_their_info() {
        let doc = "# T\n\n```mermaid\ngraph TD\n  A-->B\n```\n\n```mermaidish\nx\n```\n\n~~~{.mermaid caption=\"F\"}\npie\n~~~\n\n```python\nprint()\n```\n";
        assert_eq!(
            mermaid_blocks(doc),
            [("graph TD\n  A-->B".to_owned(), 3), ("pie".to_owned(), 12)]
        );
    }

    #[test]
    fn code_is_left_alone_and_a_captioned_mermaid_is_a_figure() {
        let doc = "```{.mermaid caption=\"Flow\" #fig:flow}\ngraph TD; A-->B\n```\n\n```\n@fig:flow\n```\n\nSee @fig:flow.";
        let p = prepare(doc);
        let lines: Vec<&str> = p.markdown.split('\n').collect();
        assert_eq!(lines[0], "```mermaid");
        assert_eq!(lines[5], "@fig:flow");
        assert_eq!(lines[8], "See Figure 1.");
        assert_eq!(
            p.figures.get(&1),
            Some(&("1".to_owned(), "Flow".to_owned()))
        );
    }

    #[test]
    fn front_matter_preserves_hashes_inside_quoted_values_and_strips_inline_comments() {
        let doc = "---\ntitle: \"Lab #3: MOSFET Biasing\"\ndate: 2026 # draft\n---\n\nBody.\n";
        let p = prepare(doc);
        assert_eq!(p.meta.title, "Lab #3: MOSFET Biasing");
        assert_eq!(p.meta.date, "2026");
    }
}
