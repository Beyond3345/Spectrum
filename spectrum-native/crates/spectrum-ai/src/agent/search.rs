//! `search_text`: the lines of the project's text files that hold a query, and `suggest_todo`'s check.

use std::path::Path;

use serde_json::{Map, Value, json};

use super::project::visible_files;
use crate::workspace::{agent_hidden, safe_join};

// what a text search reads: files of at most this size that hold no NUL byte, and at most this many matches
const MAX_SEARCH_FILE: u64 = 2 * 1024 * 1024;
const MAX_MATCHES: usize = 100;

/// What to look for.
#[derive(Debug, Clone, Default)]
pub struct SearchQuery {
    pub query: String,
    pub regex: bool,
    pub case_sensitive: bool,
    pub whole_word: bool,
    /// A file or a folder to look in.
    pub path: String,
}

impl SearchQuery {
    pub(crate) fn from_input(input: &Value) -> Self {
        let flag = |name: &str| input[name].as_bool().unwrap_or(false);
        Self {
            query: input["query"].as_str().unwrap_or_default().to_owned(),
            regex: flag("regex"),
            case_sensitive: flag("caseSensitive"),
            whole_word: flag("wholeWord"),
            path: input["path"].as_str().unwrap_or_default().to_owned(),
        }
    }
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The lines of the project's text files that hold the query: plain text (any case unless `case_sensitive`), or
/// a regular expression; `whole_word` only where no letter, digit or _ touches it on either side. Returns
/// `{ matches: [{ file, line, text }], more? }`, the first 100. Hidden and secret files are never read, nor is
/// anything through a link out of the project. (Rust's expressions take time in proportion to the text, so none
/// can be written to never finish, which 2.8 had to stop after a second.)
pub fn search_text(root: &Path, q: &SearchQuery) -> Result<Value, String> {
    if q.query.is_empty() {
        return Err("Give text to search for.".into());
    }
    let source = if q.regex {
        q.query.clone()
    } else {
        regex::escape(&q.query)
    };
    let re = regex::RegexBuilder::new(&source)
        .case_insensitive(!q.case_sensitive)
        .build()
        .map_err(|e| format!("Not a regular expression: {e}"))?;
    let hit = |line: &str| {
        re.find_iter(line).any(|m| {
            !q.whole_word
                || (!line[..m.start()].chars().next_back().is_some_and(word)
                    && !line[m.end()..].chars().next().is_some_and(word))
        })
    };
    let files: Vec<String> = if q.path.is_empty() {
        visible_files(root)
    } else {
        let base = safe_join(root, &q.path).map_err(|e| e.to_string())?;
        let lexical_root = safe_join(root, "").map_err(|e| e.to_string())?;
        let prefix = super::drafts::slashed(base.strip_prefix(&lexical_root).unwrap_or(&base));
        match std::fs::symlink_metadata(&base) {
            Ok(meta) if meta.is_dir() => visible_files(root)
                .into_iter()
                .filter(|f| f.starts_with(&format!("{prefix}/")))
                .collect(),
            Ok(_) => vec![prefix],
            Err(_) => return Err(format!("No file or folder “{}”.", q.path)),
        }
    };
    let mut matches = Vec::new();
    let mut more = false;
    'files: for file in files {
        if agent_hidden(&file) {
            continue;
        }
        let abs = root.join(&file);
        let small = std::fs::symlink_metadata(&abs)
            .is_ok_and(|m| m.is_file() && m.len() <= MAX_SEARCH_FILE);
        let Some(text) = small
            .then(|| std::fs::read_to_string(&abs).ok())
            .flatten()
            .filter(|t| !t.contains('\0'))
        else {
            continue;
        };
        for (i, line) in text.split('\n').enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if !hit(line) {
                continue;
            }
            if matches.len() >= MAX_MATCHES {
                more = true;
                break 'files;
            }
            matches.push(json!({ "file": file, "line": i + 1, "text": line.trim().chars().take(300).collect::<String>() }));
        }
    }
    let mut out = Map::new();
    out.insert("matches".into(), Value::Array(matches));
    if more {
        out.insert("more".into(), json!(format!("Only the first {MAX_MATCHES} matches are listed. Narrow the search, or give a path.")));
    }
    Ok(Value::Object(out))
}

/// What the transcript's card for a search opens to.
pub(crate) fn search_shown(result: &Value) -> String {
    let lines: Vec<String> = result["matches"]
        .as_array()
        .map(|all| {
            all.iter()
                .take(20)
                .map(|m| {
                    format!(
                        "{}:{}: {}",
                        m["file"].as_str().unwrap_or_default(),
                        m["line"],
                        m["text"].as_str().unwrap_or_default()
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    if lines.is_empty() {
        "No match.".into()
    } else {
        lines.join("\n")
    }
}

/// A suggested to-do: `{ text, link?, group? }`, with only the link fields a to-do keeps; group is a group's
/// name.
pub fn suggested_todo(input: &Value) -> Result<Value, String> {
    let text = input["text"].as_str().unwrap_or_default();
    if text.trim().is_empty() || text.chars().count() > 2000 {
        return Err("A to-do is text of up to 2,000 characters.".into());
    }
    let link = &input["link"];
    let positive = |name: &str| link[name].as_i64().filter(|n| *n > 0);
    let kept = match (
        link["file"].as_str(),
        positive("line"),
        link["doc"].as_str(),
        positive("page"),
        link["key"].as_str(),
    ) {
        (Some(file), Some(at), ..) => Some(json!({ "file": file, "line": at })),
        (_, _, Some(doc), Some(page), _) => Some(json!({ "doc": doc, "page": page })),
        (.., Some(key)) if !key.is_empty() => Some(json!({ "key": key })),
        _ => None,
    };
    let group: String = input["group"]
        .as_str()
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(80)
        .collect();
    let mut todo = Map::new();
    todo.insert("text".into(), json!(text.trim()));
    if let Some(link) = kept {
        todo.insert("link".into(), link);
    }
    if !group.is_empty() {
        todo.insert("group".into(), json!(group));
    }
    Ok(Value::Object(todo))
}
