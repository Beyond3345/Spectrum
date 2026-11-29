//! Explicit language markup, which wins over detection, ported from 2.8's `language/markup.js`: babel and
//! polyglossia in LaTeX, `text(lang:)` in Typst and Pandoc's `lang` attribute in Markdown. Byte offsets.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::DocKind;
use crate::catalogue::Catalogue;
use crate::masking::never;

/// A stretch whose language markup fixes, as a catalogue tag (or the BCP 47 tag as written for one it lacks).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marked {
    pub range: Range<usize>,
    pub lang: String,
}

/// The document's main language and its marked stretches (in order, not overlapping, innermost winning).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Markup {
    pub main: Option<String>,
    pub ranges: Vec<Marked>,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|_| never())
}

static BY_NAME: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    Catalogue::bundled()
        .languages
        .iter()
        .flat_map(|e| e.babel.iter().map(|n| (n.to_lowercase(), e.tag.clone())))
        .collect()
});
static BCP47: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)^([a-z]{2,3})(?:[-_]([a-z]{4}))?(?:[-_]([a-z]{2}|\d{3}))?$"));

/// A babel or polyglossia name, or a BCP 47 tag (with Typst's separate region), as a catalogue tag.
pub fn language_tag(name: &str, region: &str) -> Option<String> {
    let raw = name.trim();
    if let Some(tag) = BY_NAME.get(&raw.to_lowercase()) {
        return Some(tag.clone());
    }
    let m = BCP47.captures(raw)?;
    let lang = m[1].to_lowercase();
    let script = m.get(2).map_or(String::new(), |s| {
        let s = s.as_str().to_lowercase();
        let mut c = s.chars();
        c.next()
            .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    });
    let area = if region.is_empty() {
        m.get(3).map_or("", |a| a.as_str())
    } else {
        region
    }
    .to_uppercase();
    if lang == "zh" {
        if script == "Hant" || ["TW", "HK", "MO"].contains(&area.as_str()) {
            return Some("zh-TW".into());
        }
        if script == "Hans" || ["CN", "SG"].contains(&area.as_str()) {
            return Some("zh-CN".into());
        }
        return Some("zh".into());
    }
    let catalogue = Catalogue::bundled();
    for tag in [
        (!script.is_empty()).then(|| format!("{lang}-{script}")),
        (!area.is_empty()).then(|| format!("{lang}-{area}")),
    ]
    .into_iter()
    .flatten()
    {
        if catalogue.entry(&tag).is_some() {
            return Some(tag);
        }
    }
    Some(if catalogue.entry(&lang).is_some() || area.is_empty() {
        lang
    } else {
        format!("{lang}-{area}")
    })
}

/// The source with `%` comments blanked, so markup in a comment counts for nothing.
fn uncommented(s: &str) -> String {
    let mut b = s.as_bytes().to_vec();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'%' => {
                while i < b.len() && b[i] != b'\n' {
                    b[i] = b' ';
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    // only whole characters were blanked (to the end of a line)
    String::from_utf8(b).unwrap_or_default()
}

/// Just past the group opening at `i` (`{…}`, `[…]` or `(…)`), braces nesting.
fn close(s: &[u8], i: usize) -> Option<usize> {
    let open = *s.get(i)?;
    let shut = match open {
        b'{' => b'}',
        b'[' => b']',
        b'(' => b')',
        _ => return None,
    };
    let mut depth = 0usize;
    let mut j = i;
    while j < s.len() {
        let c = s[j];
        if c == b'\\' {
            j += 1;
        } else if c == b'"' && open == b'(' {
            j += 1;
            while j < s.len() && s[j] != b'"' {
                if s[j] == b'\\' {
                    j += 1;
                }
                j += 1;
            }
        } else if c == open {
            depth += 1;
        } else if c == shut {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(j + 1);
            }
        }
        j += 1;
    }
    None
}

fn skip_blank(s: &[u8], mut i: usize) -> usize {
    while s.get(i).is_some_and(u8::is_ascii_whitespace) {
        i += 1;
    }
    i
}

/// An optional `[…]` at `i`: its text and where it ends.
fn optional(s: &str, i: usize) -> (String, usize) {
    let b = s.as_bytes();
    let at = skip_blank(b, i);
    if b.get(at) != Some(&b'[') {
        return (String::new(), i);
    }
    close(b, at).map_or((String::new(), i), |end| {
        (s[at + 1..end - 1].to_owned(), end)
    })
}

/// A `{…}` at `i`: its text (trimmed), its content's range and where it ends.
fn argument(s: &str, i: usize) -> Option<(String, Range<usize>, usize)> {
    let b = s.as_bytes();
    let at = skip_blank(b, i);
    if b.get(at) != Some(&b'{') {
        return None;
    }
    let end = close(b, at)?;
    Some((s[at + 1..end - 1].trim().to_owned(), at + 1..end - 1, end))
}

static VARIANT: LazyLock<Regex> = LazyLock::new(|| re(r"variant\s*=\s*([\w-]+)"));

/// polyglossia's `variant=british` picks the variant; otherwise the language's own name.
fn named(name: &str, options: &str) -> Option<String> {
    VARIANT
        .captures(options)
        .and_then(|m| language_tag(&m[1], ""))
        .or_else(|| language_tag(name, ""))
}

static BABEL: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\usepackage\s*\[([^\]]*)\]\s*\{[^}]*\bbabel\b[^}]*\}"));
static SET_MAIN: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\set(?:main|default)language\s*(?:\[([^\]]*)\])?\s*\{([^}]*)\}"));
static SELECT: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\selectlanguage\s*(?:\[([^\]]*)\])?\s*\{([^}]*)\}"));
static FOREIGN: LazyLock<Regex> = LazyLock::new(|| re(r"\\foreignlanguage\b"));
static TEXT_NAME: LazyLock<Regex> = LazyLock::new(|| re(r"\\text([a-zA-Z]+)\b"));
static BEGIN: LazyLock<Regex> = LazyLock::new(|| re(r"\\begin\s*\{(otherlanguage\*?|[a-zA-Z]+)\}"));

fn latex(source: &str) -> (Option<String>, Vec<Marked>) {
    let s = uncommented(source);
    let mut ranges = Vec::new();
    let mut main = None;
    let mut push = |range: Range<usize>, lang: Option<String>| {
        if let Some(lang) = lang {
            ranges.push(Marked { range, lang });
        }
    };
    // babel's main= option, else its last language; polyglossia's \setmainlanguage
    for m in BABEL.captures_iter(&s) {
        let options: Vec<&str> = m[1]
            .split(',')
            .map(str::trim)
            .filter(|o| !o.is_empty())
            .collect();
        let chosen = options
            .iter()
            .find_map(|o| {
                o.strip_prefix("main")
                    .and_then(|r| r.trim_start().strip_prefix('='))
                    .map(str::trim)
            })
            .or_else(|| options.iter().rev().find(|o| !o.contains('=')).copied());
        main = chosen.and_then(|c| language_tag(c, "")).or(main);
    }
    for m in SET_MAIN.captures_iter(&s) {
        main = named(&m[2], m.get(1).map_or("", |o| o.as_str())).or(main);
    }
    // \selectlanguage holds until the next one
    let selects: Vec<_> = SELECT.captures_iter(&s).collect();
    for (k, m) in selects.iter().enumerate() {
        let whole = m.get(0).map_or(0..0, |w| w.range());
        let to = selects
            .get(k + 1)
            .and_then(|n| n.get(0))
            .map_or(s.len(), |n| n.start());
        push(
            whole.end..to,
            named(&m[2], m.get(1).map_or("", |o| o.as_str())),
        );
    }
    for m in FOREIGN.find_iter(&s) {
        let (opts, end) = optional(&s, m.end());
        if let Some((name, _, name_end)) = argument(&s, end)
            && let Some((_, body, _)) = argument(&s, name_end)
        {
            push(body, named(&name, &opts));
        }
    }
    for m in TEXT_NAME.captures_iter(&s) {
        if !BY_NAME.contains_key(&m[1].to_lowercase()) {
            continue;
        }
        let whole = m.get(0).map_or(0, |w| w.end());
        let (opts, end) = optional(&s, whole);
        if let Some((_, body, _)) = argument(&s, end) {
            push(body, named(&m[1], &opts));
        }
    }
    for m in BEGIN.captures_iter(&s) {
        let env = &m[1];
        let after = m.get(0).map_or(0, |w| w.end());
        let (lang, from) = if env.starts_with("otherlanguage") {
            let (opts, end) = optional(&s, after);
            let Some((name, _, name_end)) = argument(&s, end) else {
                continue;
            };
            (named(&name, &opts), name_end)
        } else {
            if !BY_NAME.contains_key(&env.to_lowercase()) {
                continue;
            }
            let (opts, end) = optional(&s, after);
            (named(env, &opts), end)
        };
        let pattern = re(&format!(r"\\(begin|end)\s*\{{{}\}}", regex::escape(env)));
        let mut depth = 1i32;
        let mut to = s.len();
        for e in pattern.captures_iter(&s[from..]) {
            depth += if &e[1] == "begin" { 1 } else { -1 };
            if depth == 0 {
                to = from + e.get(0).map_or(0, |w| w.start());
                break;
            }
        }
        push(from..to, lang);
    }
    (main, ranges)
}

static TYPST_LANG: LazyLock<Regex> = LazyLock::new(|| re(r#"\blang\s*:\s*"([^"]*)""#));
static TYPST_REGION: LazyLock<Regex> = LazyLock::new(|| re(r#"\bregion\s*:\s*"([^"]*)""#));
static SET_TEXT: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^#set\s+text\s*\("));
static TEXT_CALL: LazyLock<Regex> = LazyLock::new(|| re(r"#text\s*\("));

fn typst_lang(args: &str) -> Option<String> {
    let lang = TYPST_LANG.captures(args)?;
    let region = TYPST_REGION
        .captures(args)
        .map_or(String::new(), |r| r[1].to_owned());
    language_tag(&lang[1], &region)
}

fn typst(s: &str) -> (Option<String>, Vec<Marked>) {
    let b = s.as_bytes();
    let mut main = None;
    for m in SET_TEXT.find_iter(s) {
        if let Some(end) = close(b, m.end() - 1)
            && main.is_none()
        {
            main = typst_lang(&s[m.start()..end]);
        }
    }
    let mut ranges = Vec::new();
    for m in TEXT_CALL.find_iter(s) {
        let Some(end) = close(b, m.end() - 1) else {
            continue;
        };
        let at = skip_blank(b, end);
        if b.get(at) == Some(&b'[')
            && let Some(body) = close(b, at)
            && let Some(lang) = typst_lang(&s[m.start()..end])
        {
            ranges.push(Marked {
                range: at + 1..body - 1,
                lang,
            });
        }
    }
    (main, ranges)
}

static FRONT: LazyLock<Regex> =
    LazyLock::new(|| re(r"^---\r?\n((?s:.*?))\r?\n(?:---|\.\.\.)\r?\n"));
static FRONT_LANG: LazyLock<Regex> = LazyLock::new(|| re(r#"(?m)^lang\s*:\s*["']?([\w-]+)"#));
static SPAN: LazyLock<Regex> = LazyLock::new(|| re(r"\[([^\]\n]*)\]\{([^}\n]*)\}"));
static PANDOC_LANG: LazyLock<Regex> = LazyLock::new(|| re(r#"(?:^|\s)lang\s*=\s*["']?([\w-]+)"#));
static DIV: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^(:{3,})\s*\{([^}\n]*)\}[^\n]*\n"));

fn pandoc_lang(attrs: &str) -> Option<String> {
    language_tag(&PANDOC_LANG.captures(attrs)?[1], "")
}

fn markdown(s: &str) -> (Option<String>, Vec<Marked>) {
    let main = FRONT
        .captures(s)
        .and_then(|f| FRONT_LANG.captures(&f[1]).map(|l| l[1].to_owned()))
        .and_then(|l| language_tag(&l, ""));
    let mut ranges = Vec::new();
    for m in SPAN.captures_iter(s) {
        if let (Some(lang), Some(text)) = (pandoc_lang(&m[2]), m.get(1)) {
            ranges.push(Marked {
                range: text.range(),
                lang,
            });
        }
    }
    // ponytail: ends at the next bare fence, so a div nested inside one ends it early
    for m in DIV.captures_iter(s) {
        let Some(lang) = pandoc_lang(&m[2]) else {
            continue;
        };
        let from = m.get(0).map_or(0, |w| w.end());
        let fence = re(&format!(r"(?m)^:{{{},}}[ \t\r]*$", m[1].len()));
        let to = fence.find(&s[from..]).map_or(s.len(), |f| from + f.start());
        ranges.push(Marked {
            range: from..to,
            lang,
        });
    }
    (main, ranges)
}

/// The language markup in a file.
pub fn language_markup(source: &str, kind: DocKind) -> Markup {
    let (main, ranges) = match kind {
        DocKind::Latex => latex(source),
        DocKind::Typst => typst(source),
        DocKind::Markdown => markdown(source),
        DocKind::Plain => (None, Vec::new()),
    };
    Markup {
        main,
        ranges: flatten(
            &ranges
                .into_iter()
                .filter(|r| !r.lang.is_empty() && r.range.end > r.range.start)
                .collect::<Vec<_>>(),
        ),
    }
}

/// Nested ranges as one flat list, the one starting last (the innermost) winning.
/// ponytail: O(ranges²), fine for markup.
fn flatten(ranges: &[Marked]) -> Vec<Marked> {
    let mut cuts: Vec<usize> = ranges
        .iter()
        .flat_map(|r| [r.range.start, r.range.end])
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<Marked> = Vec::new();
    for w in cuts.windows(2) {
        let (from, to) = (w[0], w[1]);
        let inner = ranges
            .iter()
            .filter(|r| r.range.start <= from && r.range.end >= to)
            .max_by(|a, b| {
                a.range
                    .start
                    .cmp(&b.range.start)
                    .then(b.range.end.cmp(&a.range.end))
            });
        let Some(inner) = inner else { continue };
        match out.last_mut() {
            Some(last) if last.range.end == from && last.lang == inner.lang => last.range.end = to,
            _ => out.push(Marked {
                range: from..to,
                lang: inner.lang.clone(),
            }),
        }
    }
    out
}

static BLANK_LINE: LazyLock<Regex> = LazyLock::new(|| re(r"\n[ \t\r]*\n"));
static LETTER_OR_DIGIT: LazyLock<Regex> = LazyLock::new(|| re(r"[\p{L}\p{N}]"));

/// A piece of prose detection decides on its own, with the language markup gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub range: Range<usize>,
    pub lang: Option<String>,
}

/// The masked prose cut into paragraphs (at blank lines), cut again where markup's ranges start and end, leaving
/// out pieces with no letters or digits.
pub fn prose_pieces(prose: &str, ranges: &[Marked]) -> Vec<Piece> {
    let mut cuts = vec![0, prose.len()];
    for r in ranges {
        for at in [r.range.start, r.range.end] {
            if at > 0 && at < prose.len() {
                cuts.push(at);
            }
        }
    }
    cuts.extend(BLANK_LINE.find_iter(prose).map(|m| m.start() + 1));
    cuts.sort_unstable();
    cuts.dedup();
    let mut pieces = Vec::new();
    let mut r = 0;
    for w in cuts.windows(2) {
        let (start, end) = (w[0], w[1]);
        if !prose
            .get(start..end)
            .is_some_and(|t| LETTER_OR_DIGIT.is_match(t))
        {
            continue;
        }
        while r < ranges.len() && ranges[r].range.end <= start {
            r += 1;
        }
        let lang = ranges
            .get(r)
            .filter(|m| m.range.start <= start && m.range.end >= end)
            .map(|m| m.lang.clone());
        pieces.push(Piece {
            range: start..end,
            lang,
        });
    }
    pieces
}
