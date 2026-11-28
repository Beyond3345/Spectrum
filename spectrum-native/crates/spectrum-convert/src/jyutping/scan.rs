//! A line as TeX reads it: where its comment starts, its group depth change, what it holds that a scope can't, the
//! files it `\input`s and where `\begin{document}`, `\end{document}` and `\endinput` are. Byte offsets.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::{js_trim, re};

/// A file the body includes: `{ command, file }`, the file as written (with `dir/` for `\import`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyInput {
    pub command: String,
    pub file: String,
}

/// What is still open at a line's end: an environment of [`VERBATIM`], or a catcode region (until its closer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum State {
    Verbatim(String),
    Catcode(&'static str),
}

#[derive(Debug, Clone)]
pub(crate) struct Scan {
    /// where its comment starts, or its length without a `\r`
    pub end: usize,
    pub delta: i64,
    pub is_unsafe: bool,
    pub inputs: Vec<BodyInput>,
    /// `\begin{document}`'s start and end
    pub begin: Option<(usize, usize)>,
    /// `\end{document}`'s start
    pub close: Option<usize>,
    pub endinput: Option<usize>,
    pub state: Option<State>,
}

// environments whose body TeX reads with other catcodes, which a scope (read whole, as an argument) can't hold
const VERBATIM: &[&str] = &[
    "verbatim",
    "verbatim*",
    "Verbatim",
    "Verbatim*",
    "BVerbatim",
    "LVerbatim",
    "SaveVerbatim",
    "VerbatimOut",
    "lstlisting",
    "minted",
    "comment",
    "alltt",
    "tcblisting",
    "filecontents",
    "filecontents*",
    "luacode",
    "luacode*",
    "pycode",
    "sagesilent",
    "sageblock",
];
const INLINE_VERBATIM: &[&str] = &["verb", "Verb", "lstinline", "mintinline", "spverb"];
const INCLUDES: &[&str] = &[
    "input",
    "include",
    "subfile",
    "import",
    "subimport",
    "inputfrom",
    "subinputfrom",
    "includefrom",
    "subincludefrom",
];

static NAME: LazyLock<Regex> = LazyLock::new(|| re(r"^\\([A-Za-z@]+)"));
static ENV: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*\{([^{}]*)\}"));
static INCLUDE_ARGS: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\*?\s*(?:\{([^{}]*)\}\s*)?(?:\{([^{}]*)\})?"));

/// The catcode change a command starts, and the command that ends it.
fn catcode_closer(name: &str) -> Option<&'static str> {
    match name {
        "makeatletter" => Some("makeatother"),
        "ExplSyntaxOn" => Some("ExplSyntaxOff"),
        _ => None,
    }
}

/// The end of a group's argument from its opening brace at `i`: the index after its closing brace (or the line's end).
pub(crate) fn braced(line: &str, i: usize) -> usize {
    let b = line.as_bytes();
    let mut depth = 0;
    let mut j = i;
    while j < b.len() {
        match b[j] {
            b'\\' => j += 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return j + 1;
                }
            }
            _ => {}
        }
        j += 1;
    }
    b.len()
}

fn find_from(line: &str, from: usize, pat: &str) -> Option<usize> {
    line.get(from..)?.find(pat).map(|p| p + from)
}

/// One line as TeX reads it, from the state the line before left.
#[allow(clippy::too_many_lines)]
pub(crate) fn scan_line(line: &str, state: Option<&State>) -> Scan {
    let b = line.as_bytes();
    let mut out = Scan {
        end: line.strip_suffix('\r').unwrap_or(line).len(),
        delta: 0,
        is_unsafe: false,
        inputs: Vec::new(),
        begin: None,
        close: None,
        endinput: None,
        state: state.cloned(),
    };
    let mut i = 0;
    if let Some(State::Verbatim(env)) = state {
        let closer = format!("\\end{{{env}}}");
        out.is_unsafe = true;
        let Some(end) = line.find(&closer) else {
            return out;
        };
        i = end + closer.len();
        out.state = None;
    }
    if matches!(out.state, Some(State::Catcode(_))) {
        out.is_unsafe = true;
    }
    while i < out.end {
        let c = b[i];
        if c == b'%' {
            out.end = i;
            break;
        }
        if c == b'{' || c == b'}' {
            out.delta += if c == b'{' { 1 } else { -1 };
            i += 1;
            continue;
        }
        if c != b'\\' {
            i += 1;
            continue;
        }
        let Some(name) = NAME
            .captures(&line[i..])
            .and_then(|m| m.get(1))
            .map(|m| m.as_str())
        else {
            i += 2;
            continue;
        };
        let at = i;
        i += 1 + name.len();
        if INLINE_VERBATIM.contains(&name) {
            out.is_unsafe = true;
            if b.get(i) == Some(&b'*') {
                i += 1;
            }
            if b.get(i) == Some(&b'[') {
                i = find_from(line, i, "]").map_or(out.end, |p| p + 1);
            }
            if name == "mintinline" && b.get(i) == Some(&b'{') {
                i = braced(line, i);
            }
            i = match line.get(i..).and_then(|rest| rest.chars().next()) {
                Some('{') => braced(line, i),
                Some(delim) => line[i + delim.len_utf8()..]
                    .find(delim)
                    .map_or(line.len(), |p| i + delim.len_utf8() + p + delim.len_utf8()),
                None => line.len(),
            };
            continue;
        }
        if matches!(name, "url" | "href" | "path") && b.get(i) == Some(&b'{') {
            let after = braced(line, i);
            // url reads its argument verbatim, which a scope's argument can't
            if line[i..after].contains(['%', '#']) {
                out.is_unsafe = true;
            }
            i = after;
            continue;
        }
        if name == "begin" || name == "end" {
            let Some(env) = ENV.captures(&line[i..]) else {
                continue;
            };
            let (whole, env) = (
                env.get(0).map_or(0, |m| m.len()),
                env.get(1).map_or("", |m| m.as_str()),
            );
            i += whole;
            if env == "document" {
                if name == "begin" {
                    out.begin = Some((at, i));
                } else {
                    out.close = Some(at);
                }
                continue;
            }
            if env == "jyutpingscope" {
                continue;
            }
            out.delta += if name == "begin" { 1 } else { -1 };
            if name == "begin" && VERBATIM.contains(&env) {
                out.is_unsafe = true;
                let Some(end) = find_from(line, i, &format!("\\end{{{env}}}")) else {
                    out.state = Some(State::Verbatim(env.to_owned()));
                    out.delta -= 1;
                    return out;
                };
                i = end;
            }
            continue;
        }
        if let Some(closer) = catcode_closer(name) {
            out.is_unsafe = true;
            out.state = Some(State::Catcode(closer));
        } else if matches!(out.state, Some(State::Catcode(closer)) if closer == name) {
            out.is_unsafe = true;
            out.state = None;
        } else if name == "catcode" {
            out.is_unsafe = true;
        } else if name == "endinput" && out.endinput.is_none() {
            out.endinput = Some(at);
        } else if INCLUDES.contains(&name) {
            out.is_unsafe = true;
            let Some(args) = INCLUDE_ARGS.captures(&line[i..]) else {
                continue;
            };
            let group = |n| args.get(n).map(|m| m.as_str());
            let (dir, file) = if name.contains("import") || name.ends_with("from") {
                (group(1).unwrap_or(""), group(2))
            } else {
                ("", group(1))
            };
            if let Some(file) = file.filter(|f| !f.is_empty()) {
                let dir = if dir.is_empty() || dir.ends_with('/') {
                    dir.to_owned()
                } else {
                    format!("{dir}/")
                };
                out.inputs.push(BodyInput {
                    command: name.to_owned(),
                    file: format!("{dir}{}", js_trim(file)),
                });
            }
            i += args.get(0).map_or(0, |m| m.len());
        }
    }
    out
}

/// Every line, read in turn.
pub(crate) fn scan_lines<S: AsRef<str>>(lines: &[S]) -> Vec<Scan> {
    let mut state = None;
    lines
        .iter()
        .map(|line| {
            let scan = scan_line(line.as_ref(), state.as_ref());
            state.clone_from(&scan.state);
            scan
        })
        .collect()
}

/// The code of each line: the line without its comment.
pub(crate) fn code_of<S: AsRef<str>>(lines: &[S]) -> Vec<&str> {
    scan_lines(lines)
        .iter()
        .zip(lines)
        .map(|(scan, line)| &line.as_ref()[..scan.end])
        .collect()
}

/// The line `\begin{document}` is on.
pub(crate) fn begin_line<S: AsRef<str>>(lines: &[S]) -> Option<usize> {
    scan_lines(lines).iter().position(|s| s.begin.is_some())
}

/// The files a document's body `\input`s, `\include`s, `\subfile`s or `\import`s, outside comments and verbatim: from
/// `\begin{document}` on, or the whole file when it has none (an included one).
pub fn body_inputs(text: &str) -> Vec<BodyInput> {
    let lines: Vec<&str> = text.split('\n').collect();
    let scans = scan_lines(&lines);
    let from = scans.iter().position(|s| s.begin.is_some()).unwrap_or(0);
    scans
        .into_iter()
        .skip(from)
        .flat_map(|s| s.inputs)
        .collect()
}
