//! The project as an agent first sees it (2.8's `projectMap`): the main file and its language, the files it
//! reads, the outline, labels, citations and what does not resolve. From the files as saved, never a hidden or
//! secret one, nor through a link out of the project.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use regex::Regex;
use serde_json::{Map, Value, json};
use spectrum_core::project::{EntryKind, scan_tree};

use crate::workspace::{agent_hidden, safe_join};

#[allow(
    clippy::expect_used,
    reason = "constant patterns, each compiled by this module's tests"
)]
pub(crate) fn constant(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a pattern written in this crate")
}

macro_rules! pattern {
    ($name:ident, $re:expr) => {
        static $name: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| $crate::agent::project::constant($re));
    };
}
pub(crate) use pattern;

// \input, \include and \subfile, looked up from the main file's folder, then the root, as the compile does
pattern!(INPUT, r"\\(?:input|include|subfile)\{([^}]+)\}");
pattern!(
    HEADING,
    r"\\(part|chapter|section|subsection|subsubsection|paragraph)\*?\s*(?:\[[^\]]*\])?\s*\{([^}]*)\}"
);
pattern!(LABEL, r"\\label\{([^}]+)\}");
pattern!(
    REF,
    r"\\(?:ref|eqref|autoref|cref|Cref|pageref|nameref|vref|labelcref)\*?\{([^}]+)\}"
);
pattern!(
    CITE,
    r"\\(?:no)?(?:cite|citep|citet|citealp|citealt|citeauthor|citeyear|parencite|textcite|autocite|footcite|smartcite|supercite)\*?\s*(?:\[[^\]]*\]\s*){0,2}\{([^}]+)\}"
);
pattern!(
    BIBLIOGRAPHY,
    r"\\(?:bibliography|addbibresource|addglobalbib)\s*(?:\[[^\]]*\])?\{([^}]+)\}"
);
pattern!(DOCUMENTCLASS, r"\\documentclass\b");
pattern!(TEX_COMMENT, r"\\.|%[^\r\n]*");
// Typst: = headings, <label> (not #cite(<key>)), #include "…" and #import "…"; a package (@preview/…) is no file
pattern!(TYPST_HEADING, r"(?m)^(=+)[ \t]+(.*?)\s*$");
pattern!(TYPST_LABEL, r"<([A-Za-z_][A-Za-z0-9_:.-]*)>");
pattern!(TYPST_INCLUDE, r#"#(?:include|import)\s+"([^"@][^"]*)""#);
pattern!(TYPST_BLOCK_COMMENT, r"(?s)/\*.*?\*/");
pattern!(TYPST_LINE_COMMENT, r"(?m)(^|[^:])//.*$");
pattern!(
    TYPST_BIBLIOGRAPHY,
    r#"#bibliography\(\s*(\([^)]*\)|"[^"]*")"#
);
pattern!(QUOTED, r#""([^"]*)""#);
// Markdown: # headings, {#id} on a heading or figure. Both: @key, a label's or else a citation's
pattern!(
    MARKDOWN_HEADING,
    r"(?m)^(#{1,6})[ \t]+(.*?)(?:[ \t]+#+)?[ \t]*$"
);
pattern!(
    MARKDOWN_LABEL,
    r"\{[^}\n]*#([A-Za-z_][A-Za-z0-9_:.-]*)[^}\n]*\}"
);
pattern!(FENCE_TICKS, r"(?ms)^```[^\n]*\n.*?^```[^\n]*$");
pattern!(FENCE_TILDES, r"(?ms)^~~~[^\n]*\n.*?^~~~[^\n]*$");
pattern!(HTML_COMMENT, r"(?s)<!--.*?-->");
pattern!(
    AT_KEY,
    r"@([A-Za-z_][A-Za-z0-9_:.\-/]*[A-Za-z0-9_])|#cite\(\s*<([^>]+)>"
);
pattern!(TRAILING_MARK, r"\s*(?:<[^>]*>|\{[^}]*\})\s*$");
pattern!(BIB_ENTRY, r"@([A-Za-z]+)\s*[{(]\s*([^,\s{}()]+)\s*,");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocKind {
    Latex,
    Typst,
    Markdown,
}

impl DocKind {
    /// The kind of document a file is, by its extension; `None` for anything else (.bib, images).
    pub fn of(path: &str) -> Option<Self> {
        let ext = Path::new(path).extension()?.to_str()?.to_lowercase();
        match ext.as_str() {
            "tex" | "ltx" => Some(Self::Latex),
            "typ" => Some(Self::Typst),
            "md" | "markdown" => Some(Self::Markdown),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Latex => "LaTeX",
            Self::Typst => "Typst",
            Self::Markdown => "Markdown",
        }
    }

    /// The skill with the rest: fixing a compile, reading the log.
    pub fn skill(self) -> &'static str {
        match self {
            Self::Latex => "spectrum-latex",
            Self::Typst => "spectrum-typst",
            Self::Markdown => "spectrum-markdown",
        }
    }

    /// The language's conventions, so no skill has to be loaded to know them.
    pub fn rules(self) -> &'static str {
        match self {
            Self::Latex => {
                "LaTeX conventions: headings are \\section{…} and \\subsection{…}; files join with \\input{…} or \\include{…}; a label is \\label{key}, referred to with \\ref{key}; citations use the document’s own command (\\cite{key}, \\citep{key} or \\parencite{key}) with keys from its .bib files; maths is $…$ inline and an equation or align environment on display. Leave the preamble and its packages alone unless the task needs them changed."
            }
            Self::Typst => {
                "Typst conventions: headings are = Title and == Subtitle; *bold* and _emphasis_; code and function calls start with #, as in #figure(image(\"plot.png\"), caption: [A caption]); files join with #include \"file.typ\" and #import \"file.typ\"; a label <key> follows its element and is referred to with @key; citations are @key with keys from the file #bibliography(\"refs.bib\") reads; maths is $x^2$ inline and $ x^2 $, with a space inside each dollar sign, on display. Never write LaTeX commands such as \\section, \\textbf or \\cite."
            }
            Self::Markdown => {
                "Markdown conventions (pandoc turns it into the PDF): headings are # Title and ## Subtitle; *emphasis* and **bold**; the YAML front matter between --- lines holds title, author and bibliography; citations are [@key], several as [@a; @b], or @key in running text, with keys from the bibliography; a figure is ![Caption](path){#fig:id}; maths is $x^2$ inline and $$…$$ on display. Keep to Markdown: never write LaTeX commands such as \\section, \\textbf or \\cite."
            }
        }
    }
}

/// Whether a file's name ends in `.ext`, in any case.
pub(crate) fn has_extension(file: &str, ext: &str) -> bool {
    Path::new(file)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn kind_of(file: &str) -> DocKind {
    DocKind::of(file).unwrap_or(DocKind::Latex)
}

fn line_of(text: &str, index: usize) -> usize {
    text[..index].matches('\n').count() + 1
}

/// A file of the project as an agent may read it.
pub(crate) fn read_text(root: &Path, rel: &str) -> Result<String, String> {
    if agent_hidden(rel) {
        return Err("This path is not available to the agent.".into());
    }
    let file = safe_join(root, rel).map_err(|e| e.to_string())?;
    std::fs::read_to_string(file).map_err(|e| e.to_string())
}

/// Every file of the project an agent may see, '/' between names.
pub(crate) fn visible_files(root: &Path) -> Vec<String> {
    let entries = scan_tree(root).unwrap_or_default();
    let files = entries.iter().filter(|e| e.kind == EntryKind::File);
    files
        .map(|e| super::drafts::slashed(&e.rel))
        .filter(|rel| !agent_hidden(rel))
        .collect()
}

/// `path` with its `.` and `..` worked out, '/' between names (Node's `path.posix.normalize` on a relative path).
fn normal(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn folder(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn joined(dir: &str, name: &str) -> String {
    normal(&if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    })
}

fn base_name(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

fn blank(text: &str) -> String {
    text.chars().filter(|c| *c == '\n').collect()
}

/// TeX comments outside escaped characters; line endings kept.
pub(crate) fn without_tex_comments(text: &str) -> String {
    TEX_COMMENT
        .replace_all(text, |m: &regex::Captures<'_>| {
            if m[0].starts_with('%') {
                String::new()
            } else {
                m[0].to_owned()
            }
        })
        .into_owned()
}

fn without_typst_comments(text: &str) -> String {
    let blocks = TYPST_BLOCK_COMMENT.replace_all(text, |m: &regex::Captures<'_>| blank(&m[0]));
    TYPST_LINE_COMMENT.replace_all(&blocks, "$1").into_owned()
}

fn without_code(text: &str) -> String {
    let mut out = text.to_owned();
    for pattern in [&FENCE_TICKS, &FENCE_TILDES, &HTML_COMMENT] {
        out = pattern
            .replace_all(&out, |m: &regex::Captures<'_>| blank(&m[0]))
            .into_owned();
    }
    out
}

/// The main document: the project's, else the first .tex with `\documentclass` at the top level, else the first
/// .tex, else a Typst or Markdown document (one named main first).
pub fn main_file(root: &Path, named: Option<&str>) -> Option<String> {
    if let Some(named) = named.filter(|n| !n.is_empty())
        && safe_join(root, named).is_ok_and(|f| f.is_file())
    {
        return Some(named.to_owned());
    }
    let depth = |f: &String| f.split('/').count();
    let all = visible_files(root);
    let mut tex: Vec<&String> = all.iter().filter(|f| has_extension(f, "tex")).collect();
    tex.sort_by(|a, b| depth(a).cmp(&depth(b)).then_with(|| a.cmp(b)));
    for file in &tex {
        let head: String = read_text(root, file)
            .unwrap_or_default()
            .chars()
            .take(16384)
            .collect();
        if DOCUMENTCLASS.is_match(&without_tex_comments(&head)) {
            return Some((*file).clone());
        }
    }
    if let Some(first) = tex.first() {
        return Some((*first).clone());
    }
    let rank = |f: &String| {
        let name = base_name(f).to_lowercase();
        if name.starts_with("main.") {
            0
        } else if has_extension(f, "typ") {
            1
        } else if name.starts_with("readme.") {
            3
        } else {
            2
        }
    };
    let mut others: Vec<&String> = all
        .iter()
        .filter(|f| matches!(DocKind::of(f), Some(DocKind::Typst | DocKind::Markdown)))
        .collect();
    others.sort_by(|a, b| {
        depth(a)
            .cmp(&depth(b))
            .then(rank(a).cmp(&rank(b)))
            .then_with(|| a.cmp(b))
    });
    others.first().map(|f| (*f).clone())
}

struct DocFile {
    file: String,
    from: Option<String>,
    /// Its text without comments, each line kept so line numbers hold.
    text: String,
}

/// The document's files from its main file.
fn document_files(root: &Path, main: &str) -> Vec<DocFile> {
    fn visit(
        root: &Path,
        main: &str,
        rel: String,
        from: Option<&str>,
        depth: usize,
        seen: &mut HashSet<String>,
        files: &mut Vec<DocFile>,
    ) -> bool {
        if depth > 20 || seen.contains(&rel) {
            return true;
        }
        let Ok(text) = read_text(root, &rel) else {
            return false;
        };
        seen.insert(rel.clone());
        let from = from.map(str::to_owned);
        match kind_of(&rel) {
            DocKind::Markdown => files.push(DocFile {
                file: rel,
                from,
                text: without_code(&text),
            }),
            DocKind::Typst => {
                let clean = without_typst_comments(&text);
                let targets: Vec<String> = TYPST_INCLUDE
                    .captures_iter(&clean)
                    .map(|m| m[1].to_owned())
                    .collect();
                files.push(DocFile {
                    file: rel.clone(),
                    from,
                    text: clean,
                });
                for target in targets {
                    let next = target
                        .strip_prefix('/')
                        .map_or_else(|| joined(folder(&rel), &target), normal);
                    visit(root, main, next, Some(&rel), depth + 1, seen, files);
                }
            }
            DocKind::Latex => {
                let clean = without_tex_comments(&text);
                let targets: Vec<String> = INPUT
                    .captures_iter(&clean)
                    .map(|m| m[1].trim().to_owned())
                    .collect();
                files.push(DocFile {
                    file: rel.clone(),
                    from,
                    text: clean,
                });
                for target in targets {
                    let name = if Path::new(&target).extension().is_some() {
                        target
                    } else {
                        format!("{target}.tex")
                    };
                    if !visit(
                        root,
                        main,
                        joined(folder(main), &name),
                        Some(&rel),
                        depth + 1,
                        seen,
                        files,
                    ) {
                        visit(
                            root,
                            main,
                            normal(&name),
                            Some(&rel),
                            depth + 1,
                            seen,
                            files,
                        );
                    }
                }
            }
        }
        true
    }
    let (mut seen, mut files) = (HashSet::new(), Vec::new());
    visit(root, main, main.to_owned(), None, 0, &mut seen, &mut files);
    files
}

/// A Markdown document's front matter, its top-level `key: value` lines.
/// ponytail: plain scalars and one-line or dashed lists of them, which is what a title, an author and a
/// bibliography are; a nested YAML value is left out until spectrum-convert's reader is shared
fn front_matter(text: &str) -> Vec<(String, Vec<String>)> {
    let Some(rest) = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    else {
        return Vec::new();
    };
    let unquoted = |v: &str| v.trim().trim_matches(['"', '\'']).to_owned();
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    for line in rest.lines() {
        if line.trim_end() == "---" || line.trim_end() == "..." {
            break;
        }
        if let Some(item) = line
            .trim_start()
            .strip_prefix("- ")
            .filter(|_| line.starts_with([' ', '-']))
        {
            if let Some((_, values)) = found.last_mut() {
                values.push(unquoted(item));
            }
        } else if let Some((key, value)) = line
            .split_once(':')
            .filter(|_| !line.starts_with([' ', '\t', '#']))
        {
            let value = value.trim();
            let values = match value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
                Some(list) => list.split(',').map(unquoted).collect(),
                None if value.is_empty() => Vec::new(),
                None => vec![unquoted(value)],
            };
            found.push((key.trim().to_owned(), values));
        }
    }
    found
}

/// The .bib files a document's files name, each with the file that names it.
fn bib_names(files: &[DocFile]) -> Vec<(String, &str)> {
    let mut named = Vec::new();
    for doc in files {
        let found: Vec<String> = match kind_of(&doc.file) {
            DocKind::Latex => BIBLIOGRAPHY
                .captures_iter(&doc.text)
                .flat_map(|m| {
                    m[1].split(',')
                        .map(|n| n.trim().to_owned())
                        .collect::<Vec<_>>()
                })
                .filter(|n| !n.is_empty())
                .map(|n| {
                    if has_extension(&n, "bib") {
                        n
                    } else {
                        format!("{n}.bib")
                    }
                })
                .collect(),
            DocKind::Typst => TYPST_BIBLIOGRAPHY
                .captures_iter(&doc.text)
                .flat_map(|m| {
                    QUOTED
                        .captures_iter(&m[1])
                        .map(|q| q[1].to_owned())
                        .collect::<Vec<_>>()
                })
                .collect(),
            DocKind::Markdown => front_matter(&doc.text)
                .into_iter()
                .filter(|(k, _)| k == "bibliography")
                .flat_map(|(_, v)| v)
                .collect(),
        };
        named.extend(
            found
                .into_iter()
                .filter(|n| has_extension(n, "bib"))
                .map(|n| (n, doc.file.as_str())),
        );
    }
    named
}

/// The .bib files a document loads and the keys they hold. A name is looked up where its compile looks (a LaTeX
/// one from the main file's folder, a Typst or Markdown one from the file that names it, a leading / from the
/// project), else as any .bib of that name; a document that names none reads every .bib of the project.
/// ponytail: the keys only, which is what the map needs; an entry's fields are spectrum-references' to read
fn bibliography(root: &Path, files: &[DocFile]) -> (Vec<String>, BTreeSet<String>) {
    let all: Vec<String> = visible_files(root)
        .into_iter()
        .filter(|f| has_extension(f, "bib"))
        .collect();
    let named = bib_names(files);
    let mut bibs: Vec<String> = Vec::new();
    for (name, from) in &named {
        let dir = if kind_of(from) == DocKind::Latex {
            files.first().map_or("", |f| folder(&f.file))
        } else {
            folder(from)
        };
        let at = name
            .strip_prefix('/')
            .map_or_else(|| joined(dir, name), normal);
        let base = base_name(&name.replace('\\', "/")).to_lowercase();
        let hits: Vec<&String> = if all.contains(&at) {
            vec![&at]
        } else {
            all.iter()
                .filter(|f| base_name(f).to_lowercase() == base)
                .collect()
        };
        for hit in hits {
            if !bibs.contains(hit) {
                bibs.push(hit.clone());
            }
        }
    }
    if named.is_empty() {
        bibs = all;
    }
    let mut keys = BTreeSet::new();
    for file in &bibs {
        let text = read_text(root, file).unwrap_or_default();
        for entry in BIB_ENTRY.captures_iter(&text) {
            if !matches!(
                entry[1].to_lowercase().as_str(),
                "comment" | "string" | "preamble"
            ) {
                keys.insert(entry[2].to_owned());
            }
        }
    }
    (bibs, keys)
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

struct Marks {
    outline: Vec<Value>,
    labels: Vec<Value>,
    refs: Vec<Value>,
    cites: Vec<Value>,
    /// The labels' names.
    known: HashSet<String>,
}

/// What the document's files hold: headings, labels, references and citations, each with its place.
fn marks(files: &[DocFile]) -> Marks {
    let (mut outline, mut labels, mut refs, mut cites) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // (key, written as #cite(<key>), where)
    let mut at_keys: Vec<(String, bool, Value)> = Vec::new();
    for DocFile { file, text, .. } in files {
        let at = |index: usize| json!({ "file": file, "line": line_of(text, index) });
        let with = |mut place: Value, name: &str, value: Value| {
            place[name] = value;
            place
        };
        let kind = kind_of(file);
        if kind == DocKind::Latex {
            for m in HEADING.captures_iter(text) {
                outline.push(with(
                    with(at(m.get(0).map_or(0, |g| g.start())), "level", json!(&m[1])),
                    "title",
                    json!(m[2].trim()),
                ));
            }
            for m in LABEL.captures_iter(text) {
                labels.push(with(
                    at(m.get(0).map_or(0, |g| g.start())),
                    "label",
                    json!(m[1].trim()),
                ));
            }
            for (pattern, list) in [(&REF, &mut refs), (&CITE, &mut cites)] {
                for m in pattern.captures_iter(text) {
                    for key in m[1].split(',') {
                        list.push(with(
                            at(m.get(0).map_or(0, |g| g.start())),
                            "key",
                            json!(key.trim()),
                        ));
                    }
                }
            }
            continue;
        }
        // a heading's level as its depth: = or # is 1
        let (heading, label) = if kind == DocKind::Typst {
            (&TYPST_HEADING, &TYPST_LABEL)
        } else {
            (&MARKDOWN_HEADING, &MARKDOWN_LABEL)
        };
        for m in heading.captures_iter(text) {
            let title = TRAILING_MARK.replace(&m[2], "").trim().to_owned();
            outline.push(with(
                with(
                    at(m.get(0).map_or(0, |g| g.start())),
                    "level",
                    json!(m[1].len()),
                ),
                "title",
                json!(title),
            ));
        }
        for m in label.captures_iter(text) {
            let start = m.get(0).map_or(0, |g| g.start());
            // Typst's <label>, never the <key> of #cite(<key>) or a comparison
            if kind == DocKind::Typst
                && text[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c == '(' || word(c))
            {
                continue;
            }
            labels.push(with(at(start), "label", json!(&m[1])));
        }
        for m in AT_KEY.captures_iter(text) {
            let start = m.get(0).map_or(0, |g| g.start());
            match (m.get(1), m.get(2)) {
                (Some(key), _)
                    if !text[..start]
                        .chars()
                        .next_back()
                        .is_some_and(|c| word(c) || c == '.' || c == '@') =>
                {
                    at_keys.push((key.as_str().to_owned(), false, at(start)));
                }
                (None, Some(key)) => {
                    at_keys.push((key.as_str().trim().to_owned(), true, at(start)));
                }
                _ => {}
            }
        }
    }
    let known: HashSet<String> = labels
        .iter()
        .filter_map(|l| l["label"].as_str().map(str::to_owned))
        .collect();
    // Typst's and pandoc's @key is a reference to a label it names, else a citation
    for (key, cite, mut place) in at_keys {
        place["key"] = json!(key);
        if !cite && known.contains(&key) {
            refs.push(place);
        } else {
            cites.push(place);
        }
    }
    Marks {
        outline,
        labels,
        refs,
        cites,
        known,
    }
}

/// The document's language, outline, labels, inputs, citations, unresolved references and citations, main file
/// and engine. `named`: the main file the project's settings name; `engine`: its compile engine.
pub fn project_map(root: &Path, named: Option<&str>, engine: &str) -> Value {
    let Some(main) = main_file(root, named) else {
        return json!({ "mainFile": null, "note": "This project has no LaTeX, Typst or Markdown document." });
    };
    let files = document_files(root, &main);
    let (bibs, keys) = bibliography(root, &files);
    let Marks {
        outline,
        labels,
        refs,
        cites,
        known,
    } = marks(&files);
    let key_of = |v: &Value| v["key"].as_str().unwrap_or_default().to_owned();
    let mut cited_keys: Vec<String> = Vec::new();
    for key in cites
        .iter()
        .map(key_of)
        .filter(|k| !k.is_empty() && k != "*")
    {
        if !cited_keys.contains(&key) {
            cited_keys.push(key);
        }
    }
    let mut map = Map::new();
    map.insert("mainFile".into(), json!(main));
    map.insert("language".into(), json!(kind_of(&main).name()));
    map.insert(
        "engine".into(),
        json!(if engine.is_empty() { "auto" } else { engine }),
    );
    let listed: Vec<Value> = files
        .iter()
        .map(|f| {
            f.from.as_ref().map_or_else(
                || json!({ "file": f.file }),
                |from| json!({ "file": f.file, "includedFrom": from }),
            )
        })
        .collect();
    map.insert("files".into(), json!(listed));
    // a Markdown document's front matter: what pandoc reads its title, authors, bibliography and style from
    if kind_of(&main) == DocKind::Markdown {
        let front: Map<String, Value> = front_matter(&read_text(root, &main).unwrap_or_default())
            .into_iter()
            .filter(|(_, v)| v.len() == 1)
            .map(|(k, v)| (k, json!(v[0].chars().take(200).collect::<String>())))
            .collect();
        if !front.is_empty() {
            map.insert("frontMatter".into(), Value::Object(front));
        }
    }
    let unresolved_refs: Vec<&Value> = refs
        .iter()
        .filter(|r| !key_of(r).is_empty() && !known.contains(&key_of(r)))
        .collect();
    let unresolved_cites: Vec<&Value> = cites
        .iter()
        .filter(|c| !key_of(c).is_empty() && key_of(c) != "*" && !keys.contains(&key_of(c)))
        .collect();
    map.insert("unresolvedRefs".into(), json!(unresolved_refs));
    map.insert("unresolvedCites".into(), json!(unresolved_cites));
    map.insert("outline".into(), json!(outline));
    map.insert("labels".into(), json!(labels));
    map.insert("bibFiles".into(), json!(bibs));
    map.insert("citedKeys".into(), json!(cited_keys));
    Value::Object(map)
}
