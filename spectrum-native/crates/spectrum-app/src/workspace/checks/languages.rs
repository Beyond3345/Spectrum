//! The checks in each listed language (session 5d): detection gives each paragraph its language, English
//! paragraphs go to the English speller and Harper, a downloaded language's to its dictionary, Traditional
//! Chinese gets its stray Simplified characters marked; paragraphs in no listed language are left alone.

use super::Checkers;
use spectrum_checkers::catalogue::{
    Catalogue, DictionaryState, dictionary_state, downloads_dir, language_name,
};
use spectrum_checkers::detect::{
    LanguageRuns, VoteAnswer, script_of, stray_simplified, traditional_of,
};
use spectrum_checkers::{
    Dialect, DocKind, DownloadedSpeller, Fix, Lint, LintSource, joined_words, left_alone,
};
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

impl Checkers {
    /// A downloaded language's dictionary, when it's on this computer.
    pub(in crate::workspace) fn other(&self, tag: &str) -> Option<Arc<Mutex<DownloadedSpeller>>> {
        let data = self.data_dir.as_deref()?;
        let mut others = self.others.lock().unwrap_or_else(PoisonError::into_inner);
        // asked for every word, so a folder that had no good dictionary is read again only once a download has
        // put another in its place
        let changed = || {
            std::fs::metadata(downloads_dir(data).join(tag))
                .and_then(|folder| folder.modified())
                .ok()
        };
        match others.get(tag) {
            Some(Ok(found)) => return Some(found.clone()),
            Some(Err(at)) if *at == changed() => return None,
            _ => {}
        }
        let entry = Catalogue::bundled().entry(tag)?;
        let at = changed();
        let opened = if dictionary_state(data, entry) == DictionaryState::Downloaded {
            spectrum_checkers::install::open_dictionary(
                data,
                tag,
                super::dictionaries_dir().as_deref(),
            )
            .map(|c| Arc::new(Mutex::new(c)))
            .map_err(|err| {
                tracing::warn!(%err, tag, "a downloaded dictionary didn't open");
                at
            })
        } else {
            Err(at)
        };
        others.insert(tag.to_owned(), opened.clone());
        opened.ok()
    }

    /// Whether a word passes in `tag`; None when no dictionary of it is here.
    fn accepts(&self, tag: &str, word: &str) -> Option<bool> {
        if Dialect::from_tag(tag).is_some() {
            let speller = self.speller.as_ref()?;
            return Some(
                speller
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .is_correct(word),
            );
        }
        let checker = self.other(tag)?;
        let checker = checker.lock().unwrap_or_else(PoisonError::into_inner);
        Some(checker.is_correct(word))
    }

    /// Detection's vote: how many of the words each candidate's dictionary accepts; a dictionary that can be
    /// downloaded but isn't is missing. A word the checks leave alone (NASA, iPhone) has no vote: every dictionary
    /// would pass it.
    fn vote(&self, words: &[String], candidates: &[String]) -> VoteAnswer {
        let words: Vec<&String> = words.iter().filter(|w| !left_alone(w)).collect();
        let mut answer = VoteAnswer {
            words: words.len(),
            ..VoteAnswer::default()
        };
        for tag in candidates {
            let state = self
                .data_dir
                .as_deref()
                .zip(Catalogue::bundled().entry(tag))
                .map(|(d, e)| dictionary_state(d, e));
            if state == Some(DictionaryState::Available) {
                answer.missing.push(tag.clone());
                continue;
            }
            let answers: Vec<Option<bool>> = words.iter().map(|w| self.accepts(tag, w)).collect();
            if answers.iter().any(Option::is_some) {
                let n = answers.iter().filter(|a| **a == Some(true)).count();
                answer.accepted.insert(tag.clone(), n);
            }
        }
        answer
    }
}

/// Which listed language each paragraph of `text` is in.
pub(in crate::workspace) fn language_runs(
    checkers: &Checkers,
    text: &str,
    kind: DocKind,
    languages: &[String],
) -> LanguageRuns {
    checkers
        .detector
        .runs(text, kind, languages, &mut |w, c| Some(checkers.vote(w, c)))
}

fn spelling_lint(range: Range<usize>, message: String, tag: &str, suggestions: Vec<Fix>) -> Lint {
    Lint {
        range,
        message,
        suggestions,
        fixable: true,
        source: LintSource::Spelling,
        // the fix menu asks this language's dictionary for suggestions
        rule: format!("Spelling:{tag}"),
        kind: "Spelling".to_owned(),
    }
}

/// The script English is written in, as [`script_of`] and the catalogue name it.
const LATIN: &str = "Latin";

/// Spelling by paragraph, each in its language. A word in another script goes to the first listed
/// language of its script, as 2.8.
pub(super) fn spell_by_language(
    checkers: &Checkers,
    text: &str,
    kind: DocKind,
    runs: &LanguageRuns,
    languages: &[String],
) -> Vec<Lint> {
    let catalogue = Catalogue::bundled();
    let script_in = |tag: &str| catalogue.entry(tag).and_then(|e| e.script.as_deref());
    let first_of_script = |script: Option<&str>| {
        languages
            .iter()
            .find(|t| script_in(t.as_str()) == script)
            .cloned()
    };
    // the pieces whose Latin words are English: the English ones, and the ones in another script when
    // English is the first Latin language listed
    let latin_is_english =
        first_of_script(Some(LATIN)).is_some_and(|t| Dialect::from_tag(&t).is_some());
    let takes_english = |lang: &str| {
        Dialect::from_tag(lang).is_some()
            || (latin_is_english && !lang.is_empty() && script_in(lang) != Some(LATIN))
    };
    let english_at = |at: usize| {
        runs.pieces
            .iter()
            .any(|(r, l)| r.contains(&at) && takes_english(l))
    };
    let mut out: Vec<Lint> = match &checkers.speller {
        Some(speller) if runs.pieces.iter().any(|(_, l)| takes_english(l)) => speller
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .check(text, kind)
            .into_iter()
            .filter(|l| {
                english_at(l.range.start)
                    && matches!(script_of(&text[l.range.clone()]), None | Some(LATIN))
            })
            .collect(),
        _ => Vec::new(),
    };
    for (range, lang) in &runs.pieces {
        if lang.is_empty() {
            continue;
        }
        let piece = &runs.prose[range.clone()];
        if lang == "zh-TW" {
            for r in stray_simplified(piece) {
                let ch = &piece[r.clone()];
                let forms = traditional_of(ch).into_iter().map(Fix::Replace).collect();
                out.push(spelling_lint(
                    range.start + r.start..range.start + r.end,
                    spectrum_core::notice_fill(
                        spectrum_core::notices::checkers::Key::SimplifiedCharacter,
                        &[("character", &ch)],
                    ),
                    lang,
                    forms,
                ));
            }
        }
        let own_script = script_in(lang);
        let joiners = catalogue
            .entry(lang)
            .map_or("", |entry| entry.word_chars.as_str());
        for word in joined_words(piece, joiners) {
            let w = &piece[word.clone()];
            if left_alone(w) {
                continue;
            }
            let script = script_of(w);
            let target = if script == own_script {
                Some(lang.clone())
            } else {
                first_of_script(script)
            };
            // English words are the English speller's, above
            let Some(target) = target.filter(|t| Dialect::from_tag(t).is_none()) else {
                continue;
            };
            // a word before a full stop may be an abbreviation the dictionary keeps with it (usw.)
            let dotted = piece.as_bytes().get(word.end) == Some(&b'.')
                && checkers.accepts(&target, &format!("{w}.")) == Some(true);
            if checkers.accepts(&target, w) == Some(false) && !dotted {
                out.push(spelling_lint(
                    range.start + word.start..range.start + word.end,
                    spectrum_core::notice_fill(
                        spectrum_core::notices::checkers::Key::NotInDictionary,
                        &[("word", &w), ("dictionary", &language_name(&target))],
                    ),
                    &target,
                    Vec::new(),
                ));
            }
        }
    }
    out.sort_by_key(|l| l.range.start);
    out
}

/// The English dialects found, each with its paragraphs, for Harper.
pub(super) fn english_runs(runs: &LanguageRuns) -> Vec<(Dialect, Vec<Range<usize>>)> {
    runs.languages()
        .into_iter()
        .filter_map(|l| Dialect::from_tag(&l).map(|d| (d, runs.runs_of(&l))))
        .collect()
}
