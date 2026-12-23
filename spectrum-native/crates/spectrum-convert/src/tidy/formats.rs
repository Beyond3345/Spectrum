//! The formatting on each word of a region (2.8's `formats` and `checkFormats` in `convertTidy.js`): an answer
//! keeps every format the converted text has on a word, and adds one only where the original has it.

use std::sync::LazyLock;

use regex::Regex;
use spectrum_checkers::{DocKind, mask, prose_words};

use crate::js::regex;
use crate::latex_read::mask_comments;

const ALIGNS: [&str; 3] = ["right alignment", "left alignment", "centring"];

fn is_align(f: &str) -> bool {
    ALIGNS.contains(&f)
}

/// What a LaTeX command with an argument sets.
fn latex_span(name: &str) -> Option<&'static str> {
    Some(match name {
        "textbf" => "bold",
        "emph" | "textit" | "textsl" => "italic",
        "underline" | "uline" => "underline",
        "sout" | "st" | "xout" => "strike",
        "hl" | "colorbox" | "fcolorbox" => "highlight",
        "textsc" => "small caps",
        "texttt" => "monospace",
        "textcolor" => "colour",
        _ => return None,
    })
}

/// What a LaTeX declaration sets, to the end of its group.
fn latex_decl(name: &str) -> Option<&'static str> {
    Some(match name {
        "bfseries" | "bf" => "bold",
        "itshape" | "it" | "em" | "slshape" => "italic",
        "scshape" | "sc" => "small caps",
        "ttfamily" | "tt" => "monospace",
        "color" => "colour",
        "fontsize" | "tiny" | "scriptsize" | "footnotesize" | "small" | "normalsize" | "large"
        | "Large" | "LARGE" | "huge" | "Huge" => "size",
        "raggedleft" => "right alignment",
        "raggedright" => "left alignment",
        "centering" => "centring",
        _ => return None,
    })
}

fn latex_env(name: &str) -> Option<&'static str> {
    Some(match name {
        "flushright" => "right alignment",
        "flushleft" => "left alignment",
        "center" => "centring",
        _ => return None,
    })
}

fn typst_call(name: &str) -> Option<&'static str> {
    Some(match name {
        "strong" => "bold",
        "emph" => "italic",
        "underline" => "underline",
        "strike" => "strike",
        "highlight" => "highlight",
        "smallcaps" => "small caps",
        "raw" => "monospace",
        _ => return None,
    })
}

static RIGHT: LazyLock<Regex> = LazyLock::new(|| regex(r"\b(?:right|end)\b"));
static LEFT: LazyLock<Regex> = LazyLock::new(|| regex(r"\b(?:left|start)\b"));
static CENTER: LazyLock<Regex> = LazyLock::new(|| regex(r"\bcenter\b"));
static FILL: LazyLock<Regex> = LazyLock::new(|| regex(r"\bfill\s*:"));
static WEIGHT: LazyLock<Regex> =
    LazyLock::new(|| regex(r#"\bweight\s*:\s*(?:"([^"]*)"|([0-9]+))"#));
static ITALIC: LazyLock<Regex> = LazyLock::new(|| regex(r#"\bstyle\s*:\s*"(?:italic|oblique)""#));
static SIZE: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\bsize\s*:|^\s*[0-9.]+(?:pt|em|mm|cm|in)\b"));

/// `weight: "bold"` or 600 and over is bold; thin to medium is not.
fn heavy(args: &str) -> bool {
    WEIGHT
        .captures_iter(args)
        .any(|c| match (c.get(1), c.get(2)) {
            (Some(name), _) => !matches!(
                name.as_str(),
                "thin" | "extralight" | "light" | "regular" | "medium"
            ),
            (_, Some(n)) => {
                let n = n.as_str();
                n.len() >= 4 || (n.len() == 3 && n.starts_with(['6', '7', '8', '9']))
            }
            _ => false,
        })
}

/// What a `#text`, `#align`, `#box` or `#block` call's name and arguments set; `None` for a call this
/// doesn't know.
fn typst_call_formats(name: &str, args: &str) -> Option<Vec<&'static str>> {
    if let Some(f) = typst_call(name) {
        return Some(vec![f]);
    }
    match name {
        "align" => Some(
            if RIGHT.is_match(args) {
                Some("right alignment")
            } else if LEFT.is_match(args) {
                Some("left alignment")
            } else if CENTER.is_match(args) {
                Some("centring")
            } else {
                None
            }
            .into_iter()
            .collect(),
        ),
        "box" | "block" => Some(if FILL.is_match(args) {
            vec!["highlight"]
        } else {
            Vec::new()
        }),
        "text" => Some(
            [
                (heavy(args), "bold"),
                (ITALIC.is_match(args), "italic"),
                (FILL.is_match(args), "colour"),
                (SIZE.is_match(args), "size"),
            ]
            .into_iter()
            .filter_map(|(on, f)| on.then_some(f))
            .collect(),
        ),
        _ => None,
    }
}

static LATEX_COMMAND: LazyLock<Regex> = LazyLock::new(|| regex(r"\\[A-Za-z@]+\*?"));
static TYPST_COMMENT: LazyLock<Regex> = LazyLock::new(|| regex(r"(^|[^:\\])(//[^\n]*)"));
static TYPST_HASH: LazyLock<Regex> = LazyLock::new(|| regex(r"#[A-Za-z_][A-Za-z0-9_.-]*"));
static TYPST_KEY: LazyLock<Regex> = LazyLock::new(|| regex(r"[A-Za-z_][A-Za-z0-9_-]*\s*:"));

fn spaces(n: usize) -> String {
    " ".repeat(n)
}

/// Every word of a region's source with its byte offset, its commands' arguments too (`\fbox{Reset}`,
/// `#kbd("Ctrl")`), which a replacement may bring back. `latex`: the source is LaTeX.
pub(super) fn source_prose(original: &str, latex: bool) -> Vec<(String, usize)> {
    let text = if latex {
        LATEX_COMMAND
            .replace_all(&mask_comments(original), |c: &regex::Captures<'_>| {
                spaces(c[0].len())
            })
            .into_owned()
    } else {
        let t = TYPST_COMMENT.replace_all(original, |c: &regex::Captures<'_>| {
            format!("{}{}", &c[1], spaces(c[2].len()))
        });
        let t = TYPST_HASH.replace_all(&t, |c: &regex::Captures<'_>| spaces(c[0].len()));
        TYPST_KEY
            .replace_all(&t, |c: &regex::Captures<'_>| spaces(c[0].len()))
            .into_owned()
    };
    let text: String = text
        .chars()
        .map(|c| if "{}[]()\"#$\\".contains(c) { ' ' } else { c })
        .collect();
    words_at(&text)
}

// what the spell checker's words leave out and an answer must keep all the same: a number, with its minus
// sign, and each character of a script written without spaces
static NUMBER_OR_CHARACTER: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"[-−]?\p{N}+(?:[.,]\p{N}+)*|[\p{Han}\p{Hiragana}\p{Katakana}\p{Thai}\p{Lao}\p{Khmer}\p{Myanmar}]",
    )
});

/// The words, numbers and Chinese, Japanese or Thai characters of masked prose, in order.
fn words_at(masked: &str) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = prose_words(masked)
        .into_iter()
        .map(|r| (masked[r.clone()].to_owned(), r.start))
        .chain(
            NUMBER_OR_CHARACTER
                .find_iter(masked)
                .map(|m| (m.as_str().replace('−', "-"), m.start())),
        )
        .collect();
    out.sort_by_key(|(_, at)| *at);
    out
}

/// LaTeX's words line by line (a `{…}` on the next line is no argument of the line before), offsets in the
/// whole text.
pub(super) fn latex_words(code: &str) -> Vec<(String, usize)> {
    let mut offset = 0;
    let mut out = Vec::new();
    for line in code.split('\n') {
        out.extend(
            words_at(&mask(line, DocKind::Latex))
                .into_iter()
                .map(|(w, at)| (w, offset + at)),
        );
        offset += line.len() + 1;
    }
    out
}

pub(super) fn typst_words(text: &str) -> Vec<(String, usize)> {
    words_at(&mask(text, DocKind::Typst))
}

#[derive(Clone, PartialEq, Eq)]
enum Close {
    Char(char),
    Env(String),
}

#[derive(Clone)]
struct Frame {
    close: Option<Close>,
    markup: bool,
    /// In the order set, as 2.8's Set kept them.
    set: Vec<&'static str>,
    align: Option<&'static str>,
    /// What a group straight after this one inherits.
    chain: Option<Vec<&'static str>>,
}

impl Frame {
    fn new(close: Close, markup: bool) -> Self {
        Self {
            close: Some(close),
            markup,
            set: Vec::new(),
            align: None,
            chain: None,
        }
    }

    fn with(close: Close, markup: bool, list: &[&'static str]) -> Self {
        Self {
            set: list
                .iter()
                .copied()
                .filter(|f| !is_align(f))
                .fold(Vec::new(), |mut set, f| {
                    if !set.contains(&f) {
                        set.push(f);
                    }
                    set
                }),
            align: list.iter().copied().find(|f| is_align(f)),
            chain: Some(list.to_vec()),
            ..Self::new(close, markup)
        }
    }

    fn add(&mut self, list: &[&'static str]) {
        for &f in list {
            if is_align(f) {
                self.align = Some(f);
            } else if !self.set.contains(&f) {
                self.set.push(f);
            }
        }
    }
}

static NAME: LazyLock<Regex> = LazyLock::new(|| regex(r"^[A-Za-z]+"));
static ENV: LazyLock<Regex> = LazyLock::new(|| regex(r"^\s*\{([^}]*)\}"));
static MARKUP_CALL: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^#([A-Za-z_][A-Za-z0-9_-]*(?:\.[A-Za-z_][A-Za-z0-9_-]*)*)"));
static CODE_CALL: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^([A-Za-z_][A-Za-z0-9_-]*(?:\.[A-Za-z_][A-Za-z0-9_-]*)*)"));
static SET_RULE: LazyLock<Regex> = LazyLock::new(|| regex(r"^\s+([A-Za-z_][A-Za-z0-9_-]*)\s*\("));

fn word_char(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The text from char `i`, at most `n` chars of it.
fn from(cs: &[char], i: usize, n: usize) -> String {
    cs[i.min(cs.len())..i.saturating_add(n).min(cs.len())]
        .iter()
        .collect()
}

fn find(cs: &[char], i: usize, what: &str) -> Option<usize> {
    let w: Vec<char> = what.chars().collect();
    (i..cs.len()).find(|&j| cs[j..].starts_with(&w))
}

/// Char index just past the Typst string at `i`.
fn string_stop_at(cs: &[char], i: usize) -> usize {
    let mut j = i + 1;
    while j < cs.len() && cs[j] != '"' {
        j += if cs[j] == '\\' { 2 } else { 1 };
    }
    j + 1
}

/// Char index of the `)` closing the `(` at `i`, strings and nested brackets skipped.
fn group_close_at(cs: &[char], i: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut j = i;
    while j < cs.len() {
        match cs[j] {
            '"' => j = string_stop_at(cs, j) - 1,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
        j += 1;
    }
    None
}

/// Each prose word of a region with the formatting on it, as `word\tformat`, once per word and format. A
/// word has at most one alignment, the innermost. `latex`: the text is LaTeX. In the ORIGINAL (`wild`), what
/// a command or function this doesn't know holds may take any format (`*`).
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "2.8's one scanner, kept whole to read beside it"
)]
pub(super) fn formats(text: &str, latex: bool, wild: bool) -> Vec<String> {
    let typst = !latex;
    let s = if typst {
        text.to_owned()
    } else {
        mask_comments(text)
    };
    let words = if wild {
        source_prose(text, latex)
    } else if typst {
        typst_words(&s)
    } else {
        latex_words(&s)
    };
    // byte offsets to char indices
    let mut at_char = std::collections::HashMap::new();
    for (ci, (bi, _)) in s.char_indices().enumerate() {
        at_char.insert(bi, ci);
    }
    let starts: std::collections::HashMap<usize, String> = words
        .into_iter()
        .filter_map(|(w, at)| Some((*at_char.get(&at)?, w)))
        .collect();
    let cs: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut stack = vec![Frame {
        close: None,
        markup: true,
        set: Vec::new(),
        align: None,
        chain: None,
    }];
    let record = |stack: &[Frame], i: usize, out: &mut Vec<String>| {
        let Some(word) = starts.get(&i) else { return };
        let mut set: Vec<&str> = Vec::new();
        let align = stack.iter().rev().find_map(|f| f.align);
        for f in stack
            .iter()
            .flat_map(|f| f.set.iter().copied())
            .chain(align)
        {
            if !set.contains(&f) {
                set.push(f);
            }
        }
        out.extend(set.into_iter().map(|f| format!("{word}\t{f}")));
    };
    let open = if typst { '[' } else { '{' };
    let mut chain: Option<Vec<&'static str>> = None;
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        record(&stack, i, &mut out);
        // a group straight after a command or call (spaces apart) has its formats; anything else ends the chain
        if let Some(list) = chain.as_ref().filter(|_| c == open) {
            let close = if typst { ']' } else { '}' };
            stack.push(Frame::with(Close::Char(close), true, list));
            chain = None;
            i += 1;
            continue;
        }
        if chain.is_some() && c != ' ' && c != '\t' && (c != '[' || typst) {
            chain = None;
        }
        let top = stack.len() - 1;
        if !typst {
            if c == '\\' {
                let Some(name) = NAME
                    .find(&from(&cs, i + 1, 39))
                    .map(|m| m.as_str().to_owned())
                else {
                    i += 2;
                    continue;
                };
                i += 1 + name.chars().count();
                if name == "begin" || name == "end" {
                    let rest = from(&cs, i, usize::MAX);
                    let Some(env) = ENV.captures(&rest) else {
                        continue;
                    };
                    i += env[0].chars().count();
                    let close = Close::Env(env[1].to_owned());
                    if name == "begin" {
                        let mut frame = Frame::new(close, true);
                        frame.align = latex_env(&env[1]);
                        stack.push(frame);
                    } else if stack.iter().any(|f| f.close.as_ref() == Some(&close)) {
                        while stack.pop().and_then(|f| f.close) != Some(close.clone()) {}
                    }
                    continue;
                }
                if let Some(f) = latex_decl(&name) {
                    stack[top].add(&[f]);
                } else if let Some(f) = latex_span(&name) {
                    chain = Some(vec![f]);
                } else if wild {
                    chain = Some(vec!["*"]);
                }
                continue;
            }
            if c == '[' && chain.is_some() {
                // a command's options
                i = find(&cs, i, "]").map_or(cs.len(), |e| e + 1);
                continue;
            }
            if c == '{' {
                stack.push(Frame::new(Close::Char('}'), true));
            } else if c == '}'
                && stack[top].close == Some(Close::Char('}'))
                && let Some(next) = stack.pop().and_then(|f| f.chain)
            {
                chain = Some(next);
            }
            i += 1;
            continue;
        }
        // Typst: markup in [ ], code in ( ) and { }
        let markup = stack[top].markup;
        if c == '"' && !markup {
            i = string_stop_at(&cs, i);
            continue;
        }
        if c == '\\' && markup {
            i += 2;
            continue;
        }
        if cs[i..].starts_with(&['/', '/']) && (markup || i == 0 || cs[i - 1] != ':') {
            i = find(&cs, i, "\n").unwrap_or(cs.len());
            continue;
        }
        if (c == '`' || c == '$') && markup {
            let fence = if c == '`' && cs[i..].starts_with(&['`', '`', '`']) {
                "```"
            } else if c == '`' {
                "`"
            } else {
                "$"
            };
            let n = fence.len();
            i = find(&cs, i + n, fence).map_or(cs.len(), |e| e + n);
            continue;
        }
        if stack[top].close == Some(Close::Char(c)) {
            if let Some(f) = stack.pop()
                && f.chain.is_some()
            {
                chain = f.chain;
            }
            i += 1;
            continue;
        }
        let before = i.checked_sub(1).map(|j| cs[j]);
        let word_around = word_char(before) && word_char(cs.get(i + 1).copied());
        if (c == '*' || c == '_') && markup && !word_around {
            let f = if c == '*' { "bold" } else { "italic" };
            let set = &mut stack[top].set;
            match set.iter().position(|x| *x == f) {
                Some(at) => {
                    set.remove(at);
                }
                None => set.push(f),
            }
            i += 1;
            continue;
        }
        let ahead = from(&cs, i, 80);
        let call = if markup {
            MARKUP_CALL.captures(&ahead)
        } else {
            CODE_CALL.captures(&ahead)
        };
        let lone = markup || !before.is_some_and(|b| b == '.' || word_char(Some(b)));
        if let Some(call) = call.filter(|_| lone) {
            i += call[0].chars().count();
            let name = call[1].to_owned();
            if matches!(name.as_str(), "show" | "let" | "import" | "include") {
                // a whole line of code, with no prose in it
                if markup {
                    i = find(&cs, i, "\n").unwrap_or(cs.len());
                }
                continue;
            }
            let rest = from(&cs, i, usize::MAX);
            let set = (name == "set")
                .then(|| SET_RULE.captures(&rest))
                .flatten()
                .map(|c| (c[0].chars().count(), c[1].to_owned()));
            let func = set.as_ref().map_or(name.clone(), |(_, f)| f.clone());
            if let Some((len, _)) = &set {
                i += len - 1;
            }
            let close = if cs.get(i) == Some(&'(') {
                group_close_at(&cs, i)
            } else {
                None
            };
            let args = close
                .filter(|&e| e > i)
                .map(|e| cs[i + 1..e].iter().collect::<String>())
                .unwrap_or_default();
            let found = typst_call_formats(&func, &args).unwrap_or_else(|| {
                if wild && set.is_none() {
                    vec!["*"]
                } else {
                    Vec::new()
                }
            });
            if set.is_some() {
                stack[top].add(&found);
                if let Some(e) = close.filter(|&e| e > i) {
                    i = e + 1;
                }
                continue;
            }
            // the arguments' content blocks have the call's formats, and so do the blocks after them
            match cs.get(i) {
                Some('(') => {
                    stack.push(Frame::with(Close::Char(')'), false, &found));
                    i += 1;
                }
                Some('[') => {
                    stack.push(Frame::with(Close::Char(']'), true, &found));
                    i += 1;
                }
                _ => {}
            }
            continue;
        }
        if c == '[' {
            stack.push(Frame::new(Close::Char(']'), true));
        } else if c == '(' && !markup {
            stack.push(Frame::new(Close::Char(')'), false));
        } else if c == '{' && !markup {
            stack.push(Frame::new(Close::Char('}'), false));
        }
        i += 1;
    }
    out
}

/// Each key's count, in the order first seen.
pub(super) fn counts(list: Vec<String>) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for key in list {
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => out.push((key, 1)),
        }
    }
    out
}

pub(super) fn count_of(list: &[(String, usize)], key: &str) -> usize {
    list.iter().find(|(k, _)| k == key).map_or(0, |(_, n)| *n)
}

fn split(key: &str) -> (&str, &str) {
    key.split_once('\t').unwrap_or((key, ""))
}

/// The formatting check: every format the converted text (`before`) has on a word stays on it, and a format
/// is added only where the original has it on that word. Alignment counts on title pages only. The fault,
/// or `None`. `latex`: the region is LaTeX.
pub(super) fn check_formats(
    before: &str,
    after: &str,
    latex: bool,
    original: &str,
    kind: Option<&str>,
) -> Option<String> {
    let keep = |list: Vec<String>| -> Vec<String> {
        if kind == Some("titlepage") {
            list
        } else {
            list.into_iter().filter(|k| !is_align(split(k).1)).collect()
        }
    };
    let had = counts(keep(formats(before, latex, false)));
    let has = counts(keep(formats(after, latex, false)));
    let source = counts(formats(original, !latex, true));
    let in_source = |key: &str| count_of(&source, key) > 0;
    let allowed = |key: &str| {
        let (word, f) = split(key);
        in_source(key) || (!is_align(f) && in_source(&format!("{word}\t*")))
    };
    let added: Vec<&String> = has
        .iter()
        .filter(|(k, n)| *n > count_of(&had, k))
        .map(|(k, _)| k)
        .collect();
    // a word may lose its alignment for the one the ORIGINAL gives it (the converter centred a \raggedright
    // minipage)
    let lost: Vec<&String> = had
        .iter()
        .filter(|(k, n)| count_of(&has, k) < *n)
        .map(|(k, _)| k)
        .filter(|k| {
            let (word, f) = split(k);
            !(is_align(f)
                && added.iter().any(|a| {
                    let (aw, af) = split(a);
                    aw == word && is_align(af) && in_source(a)
                }))
        })
        .collect();
    // the longest word, as a stray letter such as tabular's [t] says little
    let longest = |keys: &[&String]| -> Option<(String, String)> {
        let mut keys: Vec<(&str, &str)> = keys.iter().map(|k| split(k)).collect();
        keys.sort_by_key(|(w, _)| std::cmp::Reverse(w.chars().count()));
        keys.first()
            .map(|(w, f)| ((*w).to_owned(), (*f).to_owned()))
    };
    let sentence = ": keep every format the CONVERTED text has on the same words, and add only formats the ORIGINAL has.";
    if let Some((word, f)) = longest(&lost) {
        return Some(format!(
            "The formatting changed (“{word}” lost its {f}){sentence}"
        ));
    }
    let wrong: Vec<&String> = added.into_iter().filter(|k| !allowed(k)).collect();
    longest(&wrong).map(|(word, f)| {
        format!(
            "The formatting changed (“{word}” got {f} that the ORIGINAL does not have){sentence}"
        )
    })
}
