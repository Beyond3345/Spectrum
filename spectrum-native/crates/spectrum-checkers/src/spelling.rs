//! English spelling over the bundled `dictionaries/` folder, ported from 2.8's `spellWorker.mjs`.
//! Australian English keeps its chain: `en_AU` decides, `AussieDic` adds Australian words, and `en_US` only
//! says which of those are American spellings (so `color` is still flagged). Every dialect gets
//! Spectrum's supplement; Australian English also gets the Australian one.

use spectrum_core::notice_fill;
use spectrum_core::notices::checkers::Key as K;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};

use regex::Regex;

use crate::masking::{never, prose_of, prose_words};
use crate::{CheckerError, Dialect, DocKind, Lint, LintSource, SpellChecker};

enum Chain {
    One(SpellChecker),
    Australian {
        au: SpellChecker,
        aussie: SpellChecker,
        us: SpellChecker,
    },
}

/// One English dialect's speller. Like [`SpellChecker`] it is `Send` but not `Sync`.
pub struct EnglishSpeller {
    dialect: Dialect,
    chain: Chain,
    own: HashSet<String>,
    dir: PathBuf,
    blocked: OnceLock<HashSet<String>>,
}

static ALL_CAPS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[\p{Lu}']+|\p{Lu}{2,}'?s)$").unwrap_or_else(|_| never()));
static CAMEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{Ll}\p{Lu}").unwrap_or_else(|_| never()));

/// Words the checker leaves alone: initials, acronyms (APIs too), camelCase names, anything with a digit.
fn skip(word: &str) -> bool {
    word.chars().count() < 2
        || word.chars().any(|c| c.is_ascii_digit())
        || ALL_CAPS.is_match(word)
        || CAMEL.is_match(word)
}

/// Misspellings `AussieDic` takes for Australian words.
const NOT_AUSTRALIAN: [&str; 3] = ["paragraf", "quantitive", "hight"];

/// Whether the checkers leave `word` alone in every language, so no dictionary has a say about it.
pub fn left_alone(word: &str) -> bool {
    skip(&clean(word))
}

/// A word as the dictionaries spell it: straight apostrophes, none at either end.
fn clean(raw: &str) -> String {
    raw.replace('’', "'").trim_matches('\'').to_owned()
}

impl EnglishSpeller {
    /// Opens `dialect` from `dictionaries` (the bundled folder) and checks it answers its self-test,
    /// since a half-loaded dictionary only shows up as wrong answers.
    pub fn open(dictionaries: &Path, dialect: Dialect) -> Result<Self, CheckerError> {
        let extra = dictionaries.join("spectrum-extra.dic");
        let scowl = |name: &str| -> Result<SpellChecker, CheckerError> {
            let folder = dictionaries.join(name);
            SpellChecker::new(
                &folder.join(format!("{name}.aff")),
                &folder.join(format!("{name}.dic")),
            )
        };
        let with_extra = |mut checker: SpellChecker| -> Result<SpellChecker, CheckerError> {
            checker.add_dic(&extra)?;
            Ok(checker)
        };
        let (chain, self_test): (Chain, &[(&str, bool)]) = match dialect {
            Dialect::EnAu => {
                let mut au = with_extra(scowl("en_AU")?)?;
                au.add_dic(&dictionaries.join("spectrum-extra-au.dic"))?;
                let aussie_dir = dictionaries.join("aussiedic");
                let aussie = SpellChecker::new(
                    &aussie_dir.join("AussieDic.aff"),
                    &aussie_dir.join("AussieDic.dic"),
                )?;
                let chain = Chain::Australian {
                    au,
                    aussie,
                    us: scowl("en_US")?,
                };
                (
                    chain,
                    &[
                        ("colour", true),
                        ("color", false),
                        ("organise", true),
                        ("organize", false),
                        ("defence", true),
                    ],
                )
            }
            Dialect::EnUs => (
                Chain::One(with_extra(scowl("en_US")?)?),
                &[
                    ("color", true),
                    ("colour", false),
                    ("defense", true),
                    ("defence", false),
                ],
            ),
            Dialect::EnGb | Dialect::EnIn => (
                Chain::One(with_extra(scowl("en_GB")?)?),
                &[
                    ("colour", true),
                    ("color", false),
                    ("defence", true),
                    ("defense", false),
                ],
            ),
            Dialect::EnCa => (
                Chain::One(with_extra(scowl("en_CA")?)?),
                &[
                    ("colour", true),
                    ("organize", true),
                    ("organise", false),
                    ("tyre", false),
                ],
            ),
        };
        let speller = Self {
            dialect,
            chain,
            own: HashSet::new(),
            dir: dictionaries.to_owned(),
            blocked: OnceLock::new(),
        };
        let failed: Vec<&str> = self_test
            .iter()
            .filter(|(w, ok)| speller.spell(w) != *ok)
            .map(|(w, _)| *w)
            .collect();
        if !failed.is_empty() {
            return Err(CheckerError::SelfTest {
                dialect: dialect.tag(),
                words: failed.join(", "),
            });
        }
        Ok(speller)
    }

    pub fn dialect(&self) -> Dialect {
        self.dialect
    }

    /// Adds a personal word (the user's or the project's) for as long as this speller is open.
    pub fn add_word(&mut self, word: &str) -> Result<(), CheckerError> {
        let word = clean(word);
        match &mut self.chain {
            Chain::One(checker) | Chain::Australian { au: checker, .. } => checker.add(&word)?,
        }
        self.own.insert(word);
        Ok(())
    }

    /// The dictionaries' answer, without the skip rules or personal words.
    fn spell(&self, word: &str) -> bool {
        match &self.chain {
            Chain::One(checker) => checker.check(word),
            Chain::Australian { au, aussie, us } => {
                au.check(word)
                    || (aussie.check(word)
                        && !us.check(word)
                        && !NOT_AUSTRALIAN.contains(&word.to_lowercase().trim_end_matches('.')))
            }
        }
    }

    /// Whether `word` passes: skipped, a personal word (as written or in lower case), or spelt right.
    pub fn is_correct(&self, word: &str) -> bool {
        let word = clean(word);
        skip(&word)
            || self.own.contains(&word)
            || self.own.contains(&word.to_lowercase())
            || self.spell(&word)
    }

    /// Up to eight suggestions, each one the dictionary accepts and none of SCOWL's never-suggest
    /// words. From `AussieDic`, which has no such marks, only proper nouns are offered.
    pub fn suggest(&self, word: &str) -> Vec<String> {
        let w = word.replace('’', "'");
        let all: Vec<String> = match &self.chain {
            Chain::One(checker) => checker.suggest(&w),
            Chain::Australian { au, aussie, .. } => {
                let mut found = au.suggest(&w);
                found.extend(
                    aussie
                        .suggest(&w)
                        .into_iter()
                        .filter(|s| s.chars().next().is_some_and(char::is_uppercase)),
                );
                found
            }
        };
        let blocked = self.blocked.get_or_init(|| blocked_words(&self.dir));
        offered(all, |s| self.spell(s), blocked)
    }

    /// The misspelt words of `source`, masked as `kind`. A word before a full stop is right as
    /// itself or, failing that, with the stop (an abbreviation). Suggestions come from
    /// [`Self::suggest`] when asked for, as in 2.8, since Hunspell can take a while over one.
    pub fn check(&self, source: &str, kind: DocKind) -> Vec<Lint> {
        let prose = prose_of(source, kind);
        prose_words(&prose)
            .into_iter()
            .filter(|range| {
                let word = &prose[range.clone()];
                !self.is_correct(word)
                    && (prose.as_bytes().get(range.end) != Some(&b'.')
                        || !self.spell(&format!("{}.", clean(word))))
            })
            .map(|range| Lint {
                message: notice_fill(
                    K::NotInDictionary,
                    &[
                        ("word", &&source[range.clone()]),
                        ("dictionary", &self.dialect.tag()),
                    ],
                ),
                range,
                suggestions: Vec::new(),
                fixable: true,
                source: LintSource::Spelling,
                rule: "Spelling".to_owned(),
                kind: "Spelling".to_owned(),
            })
            .collect()
    }
}

/// A downloaded language's speller: its dictionary and Spectrum's supplement, by the rules English is checked by.
/// Like [`SpellChecker`] it is `Send` but not `Sync`.
pub struct DownloadedSpeller {
    checker: SpellChecker,
    blocked: HashSet<String>,
}

impl DownloadedSpeller {
    /// Opens the dictionary in `folder`. `bundled` is the bundled dictionaries' folder, for the supplement.
    pub(crate) fn open(folder: &Path, bundled: Option<&Path>) -> Result<Self, CheckerError> {
        let mut checker = SpellChecker::new(
            &folder.join("dictionary.aff"),
            &folder.join("dictionary.dic"),
        )?;
        if let Some(dir) = bundled {
            checker.add_dic(&dir.join("spectrum-extra.dic"))?;
        }
        Ok(Self {
            checker,
            blocked: bundled.map(blocked_words).unwrap_or_default(),
        })
    }

    /// Whether `word` passes: left alone, or spelt right.
    pub fn is_correct(&self, word: &str) -> bool {
        let word = clean(word);
        skip(&word) || self.checker.check(&word)
    }

    /// Up to eight suggestions, each one the dictionary accepts.
    pub fn suggest(&self, word: &str) -> Vec<String> {
        let found = self.checker.suggest(&word.replace('’', "'"));
        offered(found, |s| self.checker.check(s), &self.blocked)
    }
}

/// The first eight of `found` to offer: each once, right, and none of SCOWL's never-suggest words.
fn offered(
    found: Vec<String>,
    right: impl Fn(&str) -> bool,
    blocked: &HashSet<String>,
) -> Vec<String> {
    let mut seen = HashSet::new();
    found
        .into_iter()
        .filter(|s| seen.insert(s.clone()) && right(s) && !is_blocked(blocked, s))
        .take(8)
        .collect()
}

/// SCOWL marks slurs with the never-suggest flag (`!`).
fn blocked_words(dir: &Path) -> HashSet<String> {
    let mut blocked = HashSet::new();
    for name in ["en_AU", "en_US", "en_GB", "en_CA"] {
        let Ok(bytes) = std::fs::read(dir.join(name).join(format!("{name}.dic"))) else {
            continue;
        };
        for line in String::from_utf8_lossy(&bytes).lines() {
            if let Some((word, flags)) = line.split_once('/')
                && !word.is_empty()
                && flags.contains('!')
            {
                blocked.insert(word.to_lowercase());
            }
        }
    }
    blocked
}

fn is_blocked(blocked: &HashSet<String>, word: &str) -> bool {
    let w = word.to_lowercase();
    blocked.contains(&w)
        || ["'s", "es", "s"].iter().any(|end| {
            w.strip_suffix(end)
                .is_some_and(|stem| blocked.contains(stem))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn dictionaries() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../dictionaries")
    }

    fn misspelt(speller: &EnglishSpeller, words: &[&str]) -> Vec<String> {
        let mut out: Vec<String> = words
            .iter()
            .filter(|w| !speller.is_correct(w))
            .map(|w| (*w).to_owned())
            .collect();
        out.sort();
        out
    }

    #[test]
    fn australian_english_by_its_chain() {
        let au = EnglishSpeller::open(&dictionaries(), Dialect::EnAu).unwrap();
        let words = [
            "colour",
            "color",
            "organise",
            "organize",
            "defence",
            "defense",
            "recieve",
            "Centrelink",
            "LaTeX",
            "arXiv",
        ];
        assert_eq!(
            misspelt(&au, &words),
            ["color", "defense", "organize", "recieve"]
        );
        assert!(au.suggest("recieve").contains(&"receive".to_owned()));
        assert!(au.suggest("organize").contains(&"organise".to_owned()));
    }

    #[test]
    fn each_bundled_english_and_the_supplement_in_all() {
        let words = [
            "colour",
            "color",
            "organise",
            "organize",
            "defence",
            "defense",
            "LaTeX",
            "arXiv",
            "Centrelink",
            "recieve",
        ];
        let open = |d| EnglishSpeller::open(&dictionaries(), d).unwrap();
        assert_eq!(
            misspelt(&open(Dialect::EnUs), &words),
            ["Centrelink", "colour", "defence", "organise", "recieve"]
        );
        assert_eq!(
            misspelt(&open(Dialect::EnGb), &words),
            ["Centrelink", "color", "defense", "recieve"]
        );
        assert_eq!(
            misspelt(&open(Dialect::EnIn), &words),
            ["Centrelink", "color", "defense", "recieve"]
        );
        assert_eq!(
            misspelt(&open(Dialect::EnCa), &words),
            ["Centrelink", "organise", "recieve"]
        );
        assert!(
            open(Dialect::EnUs)
                .suggest("colur")
                .contains(&"color".to_owned())
        );
    }

    #[test]
    fn a_personal_word_passes_and_skip_rules_hold() {
        let mut au = EnglishSpeller::open(&dictionaries(), Dialect::EnAu).unwrap();
        assert!(!au.is_correct("Spectrumish"));
        au.add_word("Spectrumish").unwrap();
        assert!(au.is_correct("Spectrumish"));
        for word in ["NASA", "iPhone", "x", "don’t", "'colour'"] {
            assert!(au.is_correct(word), "{word}");
        }
    }

    #[test]
    fn checks_a_latex_file_at_source_offsets() {
        let au = EnglishSpeller::open(&dictionaries(), Dialect::EnAu).unwrap();
        let tex = "\\begin{document}\n研究 The colour and color, \\cite{recieve} recieve e.g. this.\n\\end{document}";
        let lints = au.check(tex, DocKind::Latex);
        let found: Vec<&str> = lints.iter().map(|l| &tex[l.range.clone()]).collect();
        assert_eq!(found, ["color", "recieve"]);
        assert!(
            lints
                .iter()
                .all(|l| l.source == LintSource::Spelling && l.suggestions.is_empty())
        );
    }

    /// checkers-08, checkers-09: the words beside an address with `%` in it and a name with accents are still
    /// checked, at their own places in the source.
    #[test]
    fn mistakes_beside_an_address_or_an_accented_name_are_still_found() {
        let au = EnglishSpeller::open(&dictionaries(), Dialect::EnAu).unwrap();
        for (tex, wrong) in [
            (
                "研究 See \\url{https://ex.org/a%20bcd} for thier 😀 data.",
                &["thier"][..],
            ),
            (
                "The 薛定諤 Schr\\\"odinger equaton 😀 and Erd\\H{o}s\\footnote{As caf\\'e recieve.} agree wiht it.",
                &["equaton", "recieve", "wiht"],
            ),
        ] {
            let found: Vec<&str> = au
                .check(tex, DocKind::Latex)
                .into_iter()
                .map(|l| &tex[l.range])
                .collect();
            assert_eq!(found, wrong, "{tex}");
        }
    }

    /// checkers-16, checkers-18
    #[test]
    fn plural_acronyms_and_names_with_digits_pass_and_aussiedics_mistakes_do_not() {
        let au = EnglishSpeller::open(&dictionaries(), Dialect::EnAu).unwrap();
        let text = "研究 APIs, GPUs, CNNs, API’s, utf8 and IPv6 😀 in one paragraf, a quantitive hight. Iss.";
        let wrong: Vec<&str> = au
            .check(text, DocKind::Plain)
            .into_iter()
            .map(|l| &text[l.range])
            .collect();
        assert_eq!(wrong, ["paragraf", "quantitive", "hight", "Iss"]);
        assert!(!au.is_correct("Paragraf"));
    }
}
