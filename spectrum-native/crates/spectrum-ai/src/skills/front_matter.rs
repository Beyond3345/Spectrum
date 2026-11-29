//! SKILL.md's front matter, read as 2.8's `readFrontMatter` reads it.

use serde_json::{Map, Value};

/// A SKILL.md split: its front matter's strings (and one level of map, such as `metadata`, as an object of
/// strings) and the text after it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrontMatter {
    pub data: Map<String, Value>,
    pub body: String,
}

impl FrontMatter {
    /// A top-level string, '' when it is missing or not a string.
    pub fn text(&self, key: &str) -> &str {
        self.data.get(key).and_then(Value::as_str).unwrap_or("")
    }

    /// A string under `metadata`.
    pub fn meta(&self, key: &str) -> &str {
        self.data
            .get("metadata")
            .and_then(|m| m.get(key))
            .and_then(Value::as_str)
            .unwrap_or("")
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn key_of(line: &str) -> Option<(&str, &str)> {
    let (key, rest) = line.split_once(':')?;
    let ok = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'));
    (ok && (rest.is_empty() || rest.starts_with([' ', '\t']))).then_some((key, rest))
}

/// A string value: plain, quoted, or a `|` or `>` block; returns it and the last line it used.
fn scalar(lines: &[&str], i: usize, own: usize, raw: &str) -> (String, usize) {
    let raw = raw.trim();
    let mut next = i;
    let mut more = Vec::new();
    while let Some(line) = lines.get(next + 1)
        && (line.trim().is_empty() || indent(line) > own)
    {
        next += 1;
        more.push(*line);
    }
    let block = raw.len() <= 2
        && raw.starts_with(['|', '>'])
        && raw.chars().nth(1).is_none_or(|c| c == '-' || c == '+');
    if block {
        let min = more
            .iter()
            .filter(|l| !l.trim().is_empty())
            .map(|l| indent(l))
            .min()
            .unwrap_or(0);
        let text: Vec<&str> = more.iter().map(|l| l.get(min..).unwrap_or("")).collect();
        let value = if raw.starts_with('|') {
            text.join("\n")
        } else {
            text.join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        return (value.trim().to_owned(), next);
    }
    if raw.starts_with('"') {
        let value = serde_json::from_str::<String>(raw)
            .unwrap_or_else(|_| raw.trim_start_matches('"').trim_end_matches('"').to_owned());
        return (value, next);
    }
    if let Some(inner) = raw.strip_prefix('\'') {
        return (
            inner.strip_suffix('\'').unwrap_or(inner).replace("''", "'"),
            next,
        );
    }
    // a plain string may go on over more-indented lines; a ` #` starts a comment
    let first = raw.find(" #").map_or(raw, |at| &raw[..at]);
    let value = std::iter::once(first.trim())
        .chain(more.iter().map(|l| l.trim()))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (value, next)
}

/// The front matter and body of a SKILL.md. ponytail: a subset of YAML, enough for the keys Spectrum reads;
/// lists and deeper maps are passed over.
pub fn read_front_matter(text: &str) -> FrontMatter {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    else {
        return FrontMatter {
            body: text.to_owned(),
            ..FrontMatter::default()
        };
    };
    // the closing --- on a line of its own (trailing spaces allowed)
    let mut at = 0;
    let mut close = None;
    for line in rest.split_inclusive('\n') {
        if line
            .trim_end_matches(['\n', '\r'])
            .trim_end_matches([' ', '\t'])
            == "---"
        {
            close = Some((at, at + line.len()));
            break;
        }
        at += line.len();
    }
    let Some((head_end, body_start)) = close else {
        return FrontMatter {
            body: text.to_owned(),
            ..FrontMatter::default()
        };
    };
    let head = rest[..head_end].trim_end_matches(['\n', '\r']);
    let lines: Vec<&str> = head.lines().collect();
    let mut data = Map::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let Some((key, raw)) = (indent(line) == 0).then(|| key_of(line)).flatten() else {
            i += 1;
            continue;
        };
        if !raw.trim().is_empty() {
            let (value, next) = scalar(&lines, i, 0, raw);
            data.insert(key.to_owned(), Value::String(value));
            i = next + 1;
            continue;
        }
        // a map of strings one level down, or a plain string on the lines below
        let mut map = Map::new();
        let mut plain = Vec::new();
        let mut level = None;
        while let Some(next) = lines.get(i + 1)
            && (next.trim().is_empty() || next.starts_with([' ', '\t']))
        {
            i += 1;
            let own = indent(next);
            let entry = key_of(next.trim_start()).filter(|(_, v)| !v.trim().is_empty());
            if level.is_none() && entry.is_some() {
                level = Some(own);
            }
            match entry {
                Some((k, v)) if Some(own) == level => {
                    let (value, last) = scalar(&lines, i, own, v);
                    map.insert(k.to_owned(), Value::String(value));
                    i = last;
                }
                _ if level.is_none() && !next.trim().is_empty() => plain.push(next.trim()),
                _ => {}
            }
        }
        let value = if level.is_none() && plain.first().is_some_and(|p| !p.starts_with('-')) {
            Value::String(plain.join(" "))
        } else {
            Value::Object(map)
        };
        data.insert(key.to_owned(), value);
        i += 1;
    }
    FrontMatter {
        data,
        body: rest[body_start..].to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_bundled_shape() {
        let text = "---\nname: scientific-writing\ndescription: Drafts and audits.\nlicense: MIT\nmetadata:\n  version: \"2.3\"\n  skill-author: K-Dense Inc.\n---\n\n# Body\n";
        let fm = read_front_matter(text);
        assert_eq!(fm.text("name"), "scientific-writing");
        assert_eq!(fm.text("license"), "MIT");
        assert_eq!(fm.meta("version"), "2.3");
        assert_eq!(fm.meta("skill-author"), "K-Dense Inc.");
        assert_eq!(fm.body, "\n# Body\n");
    }

    #[test]
    fn reads_blocks_quotes_and_plain_runs() {
        let text = "\u{feff}---\r\ndescription: >\r\n  Folded\r\n  text\r\nnote: |\r\n  a\r\n  b\r\nquoted: 'it''s'\r\nrun: one # comment\r\n  two\r\nnext:\r\n  On the line below\r\nlist:\r\n  - a\r\n---\r\nBody";
        let fm = read_front_matter(text);
        assert_eq!(fm.text("description"), "Folded text");
        assert_eq!(fm.text("note"), "a\nb");
        assert_eq!(fm.text("quoted"), "it's");
        assert_eq!(fm.text("run"), "one two");
        assert_eq!(fm.text("next"), "On the line below");
        assert!(fm.data["list"].is_object());
        assert_eq!(fm.body, "Body");
    }

    #[test]
    fn no_front_matter_is_all_body() {
        assert_eq!(read_front_matter("# Hi").body, "# Hi");
        assert!(read_front_matter("---\nname: x\n").data.is_empty());
    }
}
