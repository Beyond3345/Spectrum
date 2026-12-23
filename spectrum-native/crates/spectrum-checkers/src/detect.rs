//! Which of the user's languages a piece of prose is in, ported from 2.8's `language/detect.js`. Never one they
//! didn't list: markup decides first, then the script, then (for languages that share a script) `OpenCC`'s tables
//! or the candidates' own dictionaries. A piece that can't be decided takes the language of the piece before it,
//! else the document's fallback.

mod markup;
mod opencc;

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::LazyLock;

use parking_lot::Mutex;
use regex::Regex;

pub use markup::{Marked, Markup, Piece, language_markup, language_tag, prose_pieces};
pub use opencc::{chinese_forms, stray_simplified, traditional_of};

use crate::DocKind;
use crate::catalogue::Catalogue;
use crate::masking::{never, prose_of, prose_words};

/// How many of a piece's words the dictionaries vote on.
const VOTE_WORDS: usize = 40;

/// The base language of a tag: variants of one language are chosen by the list, as text can't tell them apart.
fn base_of(tag: &str) -> &str {
    if tag == "hyw" {
        return "hy";
    }
    tag.split('-').next().unwrap_or(tag)
}

/// A tag the markup named, as one of the listed languages: itself, or a listed variant.
pub fn listed_for(tag: &str, languages: &[String]) -> Option<String> {
    if tag.is_empty() {
        return None;
    }
    if languages.iter().any(|l| l == tag) {
        return Some(tag.to_owned());
    }
    languages
        .iter()
        .find(|l| base_of(l) == base_of(tag))
        .cloned()
}

/// The document's fallback: its main language as a listed one, else the first listed.
pub fn fallback_of(languages: &[String], main: Option<&str>) -> String {
    main.and_then(|m| listed_for(m, languages))
        .or_else(|| languages.first().cloned())
        .unwrap_or_default()
}

struct Scripts {
    names: Vec<String>,
    run: Regex,
}

static SCRIPTS: LazyLock<Scripts> = LazyLock::new(|| {
    let mut names: Vec<String> = Vec::new();
    for e in &Catalogue::bundled().languages {
        if let Some(s) = &e.script
            && !names.contains(s)
        {
            names.push(s.clone());
        }
    }
    let run = names
        .iter()
        .map(String::as_str)
        .chain(["Hiragana", "Katakana"])
        .map(|n| format!(r"(\p{{Script={n}}}+)"))
        .collect::<Vec<_>>()
        .join("|");
    Scripts {
        run: Regex::new(&run).unwrap_or_else(|_| never()),
        names,
    }
});

/// Letters by script, kana counted as `Kana`.
fn script_counts(text: &str) -> HashMap<String, usize> {
    let scripts = &*SCRIPTS;
    let mut counts = HashMap::new();
    for m in scripts.run.captures_iter(text) {
        let Some((k, run)) = m
            .iter()
            .skip(1)
            .enumerate()
            .find_map(|(k, g)| g.map(|g| (k, g)))
        else {
            continue;
        };
        let name = scripts.names.get(k).map_or("Kana", String::as_str);
        *counts.entry(name.to_owned()).or_insert(0) += run.as_str().chars().count();
    }
    counts
}

/// The script of a word (its first letter's).
pub fn script_of(word: &str) -> Option<&'static str> {
    let first = word.chars().next()?.to_string();
    let scripts = &*SCRIPTS;
    let m = scripts.run.captures(&first)?;
    let k = m.iter().skip(1).position(|g| g.is_some())?;
    scripts.names.get(k).map(String::as_str)
}

/// One piece's language from its own text alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// A listed language.
    Lang(String),
    /// In no listed language: left unchecked.
    Unlisted,
    /// Can't be told: takes the language of the piece before it.
    Undecided,
}

/// What the dictionaries on this computer say about some words: how many each candidate accepts, and the
/// candidates whose dictionary isn't here yet.
#[derive(Debug, Clone, Default)]
pub struct VoteAnswer {
    pub words: usize,
    pub accepted: HashMap<String, usize>,
    pub missing: Vec<String>,
}

/// Asks the candidates' dictionaries about the words; None when spelling isn't running.
pub type Vote<'a> = dyn FnMut(&[String], &[String]) -> Option<VoteAnswer> + 'a;

/// Detection with a cache of final verdicts by text, the list and the main language.
#[derive(Default)]
pub struct Detector {
    cache: Mutex<HashMap<u64, Verdict>>,
}

// ponytail: cleared whole when full, an LRU if editing long documents shows it
const CACHE_ENTRIES: usize = 20_000;

impl Detector {
    pub fn new() -> Self {
        Self::default()
    }

    /// A piece's verdict: `explicit` is the tag markup gave it, `main` the document's main language.
    pub fn verdict(
        &self,
        text: &str,
        languages: &[String],
        main: Option<&str>,
        explicit: Option<&str>,
        vote: &mut Vote<'_>,
    ) -> Verdict {
        if let Some(tag) = explicit {
            return listed_for(tag, languages).map_or(Verdict::Unlisted, Verdict::Lang);
        }
        let mut hasher = DefaultHasher::new();
        (text, main, languages).hash(&mut hasher);
        let key = hasher.finish();
        if let Some(found) = self.cache.lock().get(&key) {
            return found.clone();
        }
        let (value, last) = decide(text, languages, main, vote);
        if last {
            let mut cache = self.cache.lock();
            if cache.len() > CACHE_ENTRIES {
                cache.clear();
            }
            cache.insert(key, value.clone());
        }
        value
    }
}

fn decide(
    text: &str,
    languages: &[String],
    main: Option<&str>,
    vote: &mut Vote<'_>,
) -> (Verdict, bool) {
    let counts = script_counts(text);
    let Some((top, _)) = counts.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))) else {
        return (Verdict::Undecided, true);
    };
    let kana = counts.contains_key("Kana");
    let script = if top == "Kana" { "Han" } else { top.as_str() };
    let catalogue = Catalogue::bundled();
    let mut candidates: Vec<&String> = languages
        .iter()
        .filter(|t| catalogue.entry(t).and_then(|e| e.script.as_deref()) == Some(script))
        .collect();
    // Han with kana is Japanese; without, Chinese
    if script == "Han" {
        candidates.retain(|t| (t.as_str() == "ja") == kana);
    }
    if candidates.is_empty() {
        return (Verdict::Unlisted, true);
    }
    // one language per base, the variant being the main language if listed, else the first listed; the two
    // Chinese forms are told apart by their characters instead
    let preferred = main.and_then(|m| listed_for(m, languages));
    let groups: Vec<String> = if script == "Han" {
        candidates.into_iter().cloned().collect()
    } else {
        let mut bases: Vec<&str> = Vec::new();
        for t in &candidates {
            if !bases.contains(&base_of(t)) {
                bases.push(base_of(t));
            }
        }
        bases
            .into_iter()
            .filter_map(|base| {
                preferred
                    .as_ref()
                    .filter(|p| base_of(p) == base)
                    .cloned()
                    .or_else(|| {
                        candidates
                            .iter()
                            .find(|t| base_of(t) == base)
                            .map(|t| (*t).clone())
                    })
            })
            .collect()
    };
    if groups.len() == 1 {
        return (Verdict::Lang(groups[0].clone()), true);
    }
    if script == "Han" {
        let (simplified, traditional) = chinese_forms(text);
        let winner = match simplified.cmp(&traditional) {
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some("zh-CN"),
            std::cmp::Ordering::Less => Some("zh-TW"),
        };
        return (
            winner
                .filter(|w| groups.iter().any(|g| g == w))
                .map_or(Verdict::Undecided, |w| Verdict::Lang(w.to_owned())),
            true,
        );
    }
    voted(text, &groups, vote)
}

/// The candidates' dictionaries vote on the first 40 words: the one that accepts most wins if it accepts at least
/// half and leads the next by a quarter of the words (one at least). While a candidate's dictionary is missing,
/// the winner must accept 80 per cent, else the piece waits.
fn voted(text: &str, candidates: &[String], vote: &mut Vote<'_>) -> (Verdict, bool) {
    let words: Vec<String> = prose_words(text)
        .into_iter()
        .take(VOTE_WORDS)
        .map(|r| text[r].to_owned())
        .collect();
    if words.is_empty() {
        return (Verdict::Undecided, true);
    }
    let Some(answer) = vote(&words, candidates).filter(|a| a.words > 0) else {
        return (Verdict::Undecided, false);
    };
    #[allow(clippy::cast_precision_loss)]
    let n = answer.words as f64;
    let mut ranked: Vec<(&String, usize)> = answer.accepted.iter().map(|(k, v)| (k, *v)).collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let last = answer.missing.is_empty();
    let Some(&(best, top)) = ranked.first() else {
        return (Verdict::Undecided, last);
    };
    let second = ranked.get(1).map_or(0, |r| r.1);
    #[allow(clippy::cast_precision_loss)]
    let (top_f, lead) = (top as f64, (top - second) as f64);
    if top_f < n / 2.0 || lead < (n / 4.0).max(1.0) || (!last && top_f < 0.8 * n) {
        return (Verdict::Undecided, last);
    }
    (Verdict::Lang(best.clone()), last)
}

/// Verdicts in document order resolved: an undecided piece takes the language before it, else the fallback;
/// an unlisted one is "" (left unchecked).
pub fn resolve(verdicts: &[Verdict], fallback: &str) -> Vec<String> {
    let mut previous = fallback.to_owned();
    verdicts
        .iter()
        .map(|v| match v {
            Verdict::Undecided => previous.clone(),
            Verdict::Unlisted => String::new(),
            Verdict::Lang(l) => {
                previous.clone_from(l);
                l.clone()
            }
        })
        .collect()
}

/// A file's prose, by the listed language each piece is in.
#[derive(Debug, Clone, Default)]
pub struct LanguageRuns {
    /// The masked source (same byte length).
    pub prose: String,
    /// Each piece's byte range and its language, "" for a piece in no listed language.
    pub pieces: Vec<(Range<usize>, String)>,
}

impl LanguageRuns {
    /// The pieces in `lang`.
    pub fn runs_of(&self, lang: &str) -> Vec<Range<usize>> {
        self.pieces
            .iter()
            .filter(|(_, l)| l == lang)
            .map(|(r, _)| r.clone())
            .collect()
    }

    /// The languages found, in order of first appearance, without "".
    pub fn languages(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (_, l) in &self.pieces {
            if !l.is_empty() && !out.contains(l) {
                out.push(l.clone());
            }
        }
        out
    }
}

impl Detector {
    /// Masks `source`, cuts it into pieces and gives each its listed language.
    pub fn runs(
        &self,
        source: &str,
        kind: DocKind,
        languages: &[String],
        vote: &mut Vote<'_>,
    ) -> LanguageRuns {
        let prose = prose_of(source, kind);
        let found = language_markup(source, kind);
        let pieces = prose_pieces(&prose, &found.ranges);
        let main = found.main.as_deref();
        let verdicts: Vec<Verdict> = pieces
            .iter()
            .map(|p| {
                self.verdict(
                    &prose[p.range.clone()],
                    languages,
                    main,
                    p.lang.as_deref(),
                    vote,
                )
            })
            .collect();
        let langs = resolve(&verdicts, &fallback_of(languages, main));
        LanguageRuns {
            pieces: pieces.into_iter().map(|p| p.range).zip(langs).collect(),
            prose,
        }
    }
}

#[cfg(test)]
mod tests;
