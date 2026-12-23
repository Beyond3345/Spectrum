//! The checks of the conversion design's section 6.2, the parts both directions share: what came
//! through (labels, references, citations, numbered equations, floats, words) counted on each
//! side. 2.8's `convertService.js` "Checks".

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use spectrum_checkers::{DocKind, mask, prose_words};

use super::unknown::{SETTING, arguments_at, text_args};
use crate::js::{regex, trim};
use crate::latex_read::{brace_arg, environments, key_values, literals, math_spans, optional_arg};

/// A compile message the checks report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckMessage {
    pub severity: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
}

/// How many of the source's labels the output still has.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LabelCheck {
    pub source: usize,
    pub kept: usize,
    pub missing: Vec<String>,
}

/// How many of the source's uses (references or citations) the output still has.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UseCheck {
    pub source: usize,
    pub kept: usize,
    pub lost: Vec<String>,
    /// Citations only: keys the output cites that the source doesn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invented: Option<Vec<String>>,
}

/// A count on each side; `None` when that side couldn't be counted (it didn't compile).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Count {
    pub source: Option<usize>,
    pub output: Option<usize>,
}

/// What share of the source's words the output still has.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordCheck {
    pub coverage: f64,
    pub lowest_section: Option<f64>,
    pub lost: Vec<String>,
}

/// The kinds of float the checks count, in 2.8's order.
pub const FLOAT_KINDS: [&str; 6] = [
    "figure",
    "subfigure",
    "table",
    "listing",
    "algorithm",
    "theorem",
];

/// A conversion's checks, as the record and `conversion/notes.md` keep them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checks {
    pub compiles: bool,
    pub diagnostics: Vec<CheckMessage>,
    pub labels: LabelCheck,
    pub references: UseCheck,
    pub citations: UseCheck,
    pub equations: Count,
    /// By kind, in [`FLOAT_KINDS`] order.
    pub floats: BTreeMap<String, Count>,
    pub words: WordCheck,
    /// Typst to LaTeX only: LaTeX said a reference was undefined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undefined_references: Option<bool>,
    pub ok: bool,
}

impl Checks {
    /// The floats in [`FLOAT_KINDS`] order.
    pub fn floats_in_order(&self) -> Vec<(&'static str, Count)> {
        FLOAT_KINDS
            .iter()
            .map(|k| (*k, self.floats.get(*k).copied().unwrap_or_default()))
            .collect()
    }
}

/// Each value's count, in the order first seen (as a JS Map keeps it).
pub(crate) fn tally<T: AsRef<str>>(list: &[T]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for x in list {
        match out.iter_mut().find(|(k, _)| k == x.as_ref()) {
            Some(slot) => slot.1 += 1,
            None => out.push((x.as_ref().to_owned(), 1)),
        }
    }
    out
}

fn count_of(map: &[(String, usize)], key: &str) -> usize {
    map.iter().find(|(k, _)| k == key).map_or(0, |(_, n)| *n)
}

/// How many of before's items after still has, counted with repeats.
pub(crate) fn kept(before: &[(String, usize)], after: &[(String, usize)]) -> usize {
    before
        .iter()
        .map(|(x, k)| (*k).min(count_of(after, x)))
        .sum()
}

pub(crate) fn total(map: &[(String, usize)]) -> usize {
    map.iter().map(|(_, n)| n).sum()
}

/// The source's uses against the output's: { source, kept, lost } and, for citations, invented.
pub(crate) fn use_check(source: &[String], output: &[String], citations: bool) -> UseCheck {
    let (s, o) = (tally(source), tally(output));
    UseCheck {
        source: total(&s),
        kept: kept(&s, &o),
        lost: s
            .iter()
            .filter(|(t, n)| count_of(&o, t) < *n)
            .map(|(t, _)| t.clone())
            .collect(),
        invented: citations.then(|| {
            o.iter()
                .filter(|(k, _)| count_of(&s, k) == 0)
                .map(|(k, _)| k.clone())
                .collect()
        }),
    }
}

static ROW_BREAK: LazyLock<fancy_regex::Regex> =
    LazyLock::new(|| crate::js::fancy(r"\\\\(?![^{]*\})"));
static NONUMBER: LazyLock<fancy_regex::Regex> =
    LazyLock::new(|| crate::js::fancy(r"\\(?:nonumber|notag)(?![A-Za-z])"));

/// Each source the LaTeX's citation commands name: its pages, as `[p. 5]` or `[{p. [5]}]`, and its
/// keys; every source's of one such as `\parencites[p. 5]{a}[p. 9]{b}`.
fn citations(latex: &str) -> Vec<(Vec<String>, String)> {
    static CITE: LazyLock<Regex> = LazyLock::new(|| regex(r"\\[A-Za-z]*cite([A-Za-z]*)\*?"));
    let mut out = Vec::new();
    for m in CITE.captures_iter(latex) {
        let mut at = m.get(0).map_or(0, |whole| whole.end());
        loop {
            let mut pages = Vec::new();
            while let Some(page) = optional_arg(latex, at) {
                pages.push(page.arg);
                at = page.end;
            }
            let Some(keys) = brace_arg(latex, at) else {
                break;
            };
            at = keys.end;
            out.push((pages, keys.arg));
            if &m[1] != "s" {
                break;
            }
        }
    }
    out
}

/// The keys the LaTeX cites, in order.
pub(crate) fn cited_keys(latex: &str) -> Vec<String> {
    citations(latex)
        .iter()
        .flat_map(|(_, keys)| keys.split(','))
        .map(|key| trim(key).to_owned())
        .filter(|key| !key.is_empty() && key != "*")
        .collect()
}

/// The pages the LaTeX's citations give, `p. 5` or `ch. 2`, a line each.
pub(crate) fn cited_pages(latex: &str) -> String {
    citations(latex)
        .into_iter()
        .flat_map(|(pages, _)| pages)
        .flat_map(|page| ["\n".to_owned(), page])
        .collect()
}

static DISPLAY: LazyLock<Regex> = LazyLock::new(|| regex(r"\\\[[\s\S]*?\\\]|\$\$[\s\S]*?\$\$"));
static TAG: LazyLock<Regex> = LazyLock::new(|| regex(r"\\tag\b"));

/// A LaTeX text's numbered display maths lines.
pub(crate) fn numbered_equations(text: &str) -> usize {
    let mut count = 0;
    let envs = [
        "equation", "align", "alignat", "gather", "multline", "flalign", "eqnarray",
    ];
    for env in environments(text, &envs) {
        if env.name == "equation" || env.name == "multline" {
            count += 1;
            continue;
        }
        let rows = split_fancy(&ROW_BREAK, &env.body);
        count += rows
            .iter()
            .filter(|row| !row.trim().is_empty() && !crate::js::is_match(&NONUMBER, row))
            .count();
    }
    // and an unnumbered display's lines with a \tag
    let tags = |part: &str| TAG.find_iter(part).count();
    let starred = envs.map(|env| format!("{env}*"));
    let starred: Vec<&str> = starred.iter().map(String::as_str).collect();
    count
        + environments(text, &starred)
            .iter()
            .map(|env| tags(&env.body))
            .sum::<usize>()
        + DISPLAY
            .find_iter(text)
            .map(|m| tags(m.as_str()))
            .sum::<usize>()
}

/// `text.split(re)` for a look-around pattern.
pub(crate) fn split_fancy<'t>(re: &fancy_regex::Regex, text: &'t str) -> Vec<&'t str> {
    let mut out = Vec::new();
    let mut last = 0;
    for m in re.find_iter(text).map_while(Result::ok) {
        out.push(&text[last..m.start()]);
        last = m.end();
    }
    out.push(&text[last..]);
    out
}

/// A LaTeX document's figures as Typst counts them: one each, or one for each captioned minipage
/// side by side.
pub(crate) fn latex_figures(text: &str) -> usize {
    environments(text, &["figure", "figure*"])
        .iter()
        .map(|env| {
            environments(&env.body, &["minipage"])
                .iter()
                .filter(|m| m.body.contains("\\caption"))
                .count()
                .max(1)
        })
        .sum()
}

/// The options of each `lstlisting` and `\lstinputlisting`, in order.
pub(crate) fn listing_options(text: &str) -> Vec<String> {
    static LISTING: LazyLock<Regex> =
        LazyLock::new(|| regex(r"\\(?:begin\{lstlisting\}|lstinputlisting\b)"));
    LISTING
        .find_iter(text)
        .filter_map(|m| Some(optional_arg(text, m.end())?.arg))
        .collect()
}

/// The floats of a LaTeX document by kind, as Typst counts its figures; theorems: the names the
/// document gives its theorem environments.
pub(crate) fn latex_floats(text: &str, theorems: &[String]) -> BTreeMap<String, usize> {
    let count = |names: &[&str]| environments(text, names).len();
    let theorem_names: Vec<&str> = theorems.iter().map(String::as_str).collect();
    BTreeMap::from([
        ("figure".to_owned(), latex_figures(text)),
        (
            "subfigure".to_owned(),
            environments(text, &["figure", "figure*"])
                .iter()
                .map(|env| environments(&env.body, &["subfigure"]).len())
                .sum(),
        ),
        ("table".to_owned(), count(&["table", "table*", "xltabular"])),
        (
            "listing".to_owned(),
            listing_options(text)
                .iter()
                .map(|options| key_values(options))
                .filter(|kv| kv.has("caption"))
                .count(),
        ),
        ("algorithm".to_owned(), count(&["algorithm"])),
        (
            "theorem".to_owned(),
            if theorem_names.is_empty() {
                0
            } else {
                count(&theorem_names)
            },
        ),
    ])
}

/// The characters of the scripts written without spaces, which the spell checker's words leave out.
static UNSPACED: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"[\p{Han}\p{Hiragana}\p{Katakana}\p{Thai}\p{Lao}\p{Khmer}\p{Myanmar}]")
});

/// The words of masked prose, lower case, longer than one letter (a lone letter is a variable more
/// often than a word), and each Chinese, Japanese or Thai character, in the order they come. Not its
/// numbers: a quantity is prose on one side and `\qty` or maths on the other.
pub(crate) fn words_of(masked: &str) -> Vec<String> {
    let mut found: Vec<(usize, String)> = prose_words(masked)
        .into_iter()
        .map(|r| (r.start, masked[r].to_lowercase()))
        .filter(|(_, w)| w.chars().count() > 1)
        .chain(
            UNSPACED
                .find_iter(masked)
                .map(|m| (m.start(), m.as_str().to_owned())),
        )
        .collect();
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, word)| word).collect()
}

/// Typst masked for the word check.
pub(crate) fn mask_typst(text: &str) -> String {
    mask(text, DocKind::Typst)
}

fn blank(text: &str, spans: &[(usize, usize)]) -> String {
    let mut out = text.to_owned();
    blank_in(&mut out, spans);
    out
}

/// Each span of text made spaces, in place: the text keeps its length.
fn blank_in(text: &mut String, spans: &[(usize, usize)]) {
    for &(start, end) in spans {
        let start = crate::latex_read::floor_char(text, start);
        let end = crate::latex_read::floor_char(text, end);
        text.replace_range(start..end, &" ".repeat(end - start));
    }
}

/// LaTeX with the code it prints blanked, in which nothing is a figure or a citation; a listing's
/// options stay.
pub(crate) fn without_code(text: &str) -> String {
    let code: Vec<(usize, usize)> = literals(text)
        .into_iter()
        .filter(|(start, _)| {
            ["\\url", "\\nolinkurl", "\\path", "\\href"]
                .iter()
                .all(|link| !text[*start..].starts_with(link))
        })
        .map(|(start, end)| {
            let listing = "\\begin{lstlisting}";
            let from = if text[start..].starts_with(listing) {
                let after = start + listing.len();
                optional_arg(text, after).map_or(after, |o| o.end)
            } else {
                start
            };
            (from, end)
        })
        .collect();
    blank(text, &code)
}

static RULE_TRIM: LazyLock<Regex> = LazyLock::new(|| regex(r"\\cmidrule\s*\([lr]*\)"));
static PDF_STRING: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(\\texorpdfstring\s*\{(?:[^{}]|\{[^{}]*\})*\})(\s*\{(?:[^{}]|\{[^{}]*\})*\})")
});

static FORMULA: LazyLock<Regex> = LazyLock::new(|| regex(r"\\ce\{(?:[^{}]|\{[^{}]*\})*\}"));

/// LaTeX with its pictures, code, web addresses and maths blanked too, which the word check leaves out on both
/// sides, then masked. texts: commands whose last argument is text, `\fbox{Reset}`, which the mask
/// would take for a key: their command and other arguments go.
pub(crate) fn latex_prose(text: &str, texts: &[String]) -> String {
    let pictures: Vec<(usize, usize)> =
        environments(text, &["tikzpicture", "circuitikz", "algorithmic"])
            .iter()
            .map(|e| (e.start, e.end))
            .collect();
    // \href keeps its command and braces: with them gone, the link's text would be taken for one
    // more argument of a command before it, `\hspace{1em} \href{…}{text}`
    let typed: Vec<(usize, usize)> = literals(text)
        .into_iter()
        .flat_map(|(start, end)| {
            if !text[start..].starts_with(r"\href") {
                return vec![(start, end)];
            }
            let after = start + r"\href".len();
            let open = optional_arg(text, after).map_or(after, |o| o.end);
            vec![(after, open), (open + 1, end - 1)]
        })
        .collect();
    let mut out = blank(text, &typed);
    out = blank(&out, &pictures);
    out = RULE_TRIM
        .replace_all(&out, |c: &regex::Captures<'_>| " ".repeat(c[0].len()))
        .into_owned();
    out = PDF_STRING
        .replace_all(&out, |c: &regex::Captures<'_>| {
            format!("{}{}", &c[1], " ".repeat(c[2].len()))
        })
        .into_owned();
    // the spelling mask takes a formula for no words, but its letters come over as text: `\ce{NO3^-}`, NO#sub[3]
    out = FORMULA
        .replace_all(&out, |c: &regex::Captures<'_>| {
            let letter = |b: u8| {
                if b.is_ascii_alphabetic() {
                    char::from(b)
                } else {
                    ' '
                }
            };
            format!("    {}", c[0][4..].bytes().map(letter).collect::<String>())
        })
        .into_owned();
    let names: Vec<&str> = texts
        .iter()
        .map(String::as_str)
        .filter(|n| !SETTING.is_match(n))
        .collect();
    if !names.is_empty() {
        let escaped: Vec<String> = names.iter().map(|n| regex::escape(n)).collect();
        let pattern = crate::js::fancy(&format!(r"\\(?:{})(?![A-Za-z@])\*?", escaped.join("|")));
        let found: Vec<(usize, usize)> = pattern
            .find_iter(&out)
            .map_while(Result::ok)
            .map(|m| (m.start(), m.end()))
            .collect();
        for (start, end) in found {
            let args = arguments_at(&out, end);
            let wordy = text_args(&args);
            if wordy.is_empty() {
                continue;
            }
            let mut spans = vec![(start, end)];
            for a in &args {
                if wordy.contains(&a) {
                    spans.push((a.start, a.start + 1));
                    spans.push((a.end - 1, a.end));
                } else {
                    spans.push((a.start, a.end));
                }
            }
            blank_in(&mut out, &spans);
        }
    }
    let maths = math_spans(&out);
    mask(&blank(&out, &maths), DocKind::Latex)
}

/// before's words that after lacks, repeats counted, each named once in the order they come.
pub(crate) fn lost_words(before: &[String], after: &[String]) -> Vec<String> {
    let mut left = tally(after);
    let mut lost: Vec<String> = Vec::new();
    for word in before {
        match left.iter_mut().find(|(k, _)| k == word) {
            Some(slot) if slot.1 > 0 => slot.1 -= 1,
            _ => {
                if !lost.contains(word) {
                    lost.push(word.clone());
                }
            }
        }
    }
    lost
}

/// The share of before's words that after still has, repeats counted, order ignored; 1 for none.
pub(crate) fn coverage(before: &[String], after: &[String]) -> f64 {
    if before.is_empty() {
        return 1.0;
    }
    #[allow(clippy::cast_precision_loss, reason = "word counts are far below 2^52")]
    let share = kept(&tally(before), &tally(after)) as f64 / before.len() as f64;
    share
}

static RAW: LazyLock<Regex> =
    LazyLock::new(|| regex(r#"```[\s\S]*?```|`[^`\n]*`|"(?:[^"\\\n]|\\.)*""#));

/// Typst source without its raw text, where an @ or a < is code, not a reference or a label.
pub(crate) fn without_raw(text: &str) -> String {
    RAW.replace_all(text, |c: &regex::Captures<'_>| " ".repeat(c[0].len()))
        .into_owned()
}

static PASS: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?m)^This is (?:pdfTeX|XeTeX|LuaHBTeX|LuaTeX|e-TeX)"));

/// The LaTeX log's last pass: the warnings that are still there once every pass has run.
pub(crate) fn last_pass(log: &str) -> &str {
    PASS.split(log).last().unwrap_or(log)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_links_text_is_prose_and_its_address_is_not() {
        for link in [
            r"\hspace{1em} \href{https://a.au/b%20c}{Jane}",
            r"\href[x=y]{mailto:j}{Jane}",
        ] {
            assert_eq!(prose_words(&latex_prose(link, &[])).len(), 1, "{link}");
        }
    }

    #[test]
    fn counts_with_repeats() {
        let s = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
        let check = use_check(&s(&["a", "a", "b"]), &s(&["a", "c"]), true);
        assert_eq!((check.source, check.kept), (3, 1));
        assert_eq!(check.lost, s(&["a", "b"]));
        assert_eq!(check.invented, Some(s(&["c"])));
        assert_eq!(lost_words(&s(&["x", "y", "x"]), &s(&["x"])), s(&["y", "x"]));
        assert!((coverage(&s(&["x", "y"]), &s(&["x"])) - 0.5).abs() < 1e-9);
    }

    // convert-b-04
    #[test]
    fn each_source_of_a_run_is_cited() {
        let text = r"\parencites[p. 5]{a}[see][9]{b} \cite{c, d}{e} \citep*[x]{f}\nocite{*} \cite[{*a* [b]}]{g}";
        assert_eq!(cited_keys(text), ["a", "b", "c", "d", "f", "g"]);
        assert_eq!(cited_pages(text), "\np. 5\nsee\n9\nx\n{*a* [b]}");
    }

    #[test]
    fn numbered_lines_figures_and_floats() {
        let text = "\\begin{align}a\\\\ b \\nonumber \\\\ c_{x\\\\y}\\end{align}\\begin{equation}e\\end{equation}";
        assert_eq!(numbered_equations(text), 3);
        let figs = "\\begin{figure}\\begin{minipage}{x}\\caption{a}\\end{minipage}\\begin{minipage}{y}\\caption{b}\\end{minipage}\\end{figure}\\begin{figure}x\\end{figure}";
        assert_eq!(latex_figures(figs), 3);
        let floats = latex_floats(
            "\\begin{lstlisting}[caption={x}]\\end{lstlisting}\\begin{thm}a\\end{thm}",
            &["thm".to_owned()],
        );
        assert_eq!((floats["listing"], floats["theorem"]), (1, 1));
        assert_eq!(
            without_raw("a `@x` \"<y>\" @z"),
            "a      \"   \" @z".replace('"', " ")
        );
        assert_eq!(
            last_pass("This is pdfTeX one\nwarn\nThis is pdfTeX two\nlast"),
            " two\nlast"
        );
    }

    #[test]
    fn prose_leaves_out_code_maths_and_a_commands_other_arguments() {
        let masked = latex_prose(
            "Press \\fbox{Reset} and $x$ \\verb|code| now.",
            &["fbox".to_owned()],
        );
        assert_eq!(words_of(&masked), vec!["press", "reset", "and", "now"]);
        assert_eq!(
            words_of("用 BERT 模型。かな"),
            vec!["用", "bert", "模", "型", "か", "な"]
        );
    }
}
