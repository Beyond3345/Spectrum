//! The words the checks leave alone and the grammar rules a project turned off, in 2.8's files:
//! the user's dictionary (`DATA_DIR/dictionary.txt`), the project's (`.spectrum/dictionary.txt`),
//! one word a line, sorted; and `.spectrum/grammar.json` (`{ "ignoredRules": [...] }`). Blocking:
//! call off the UI thread.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

/// Harper rules renamed since a rule could be ignored: ignoring the old name ignores the new.
const RENAMED: &[(&str, &str)] = &[("NobelPeacePrize", "NobelNoble")];

pub(crate) fn user_dictionary(data_dir: &Path) -> PathBuf {
    data_dir.join("dictionary.txt")
}

pub(super) fn project_dictionary(root: &Path) -> PathBuf {
    root.join(".spectrum").join("dictionary.txt")
}

fn grammar_file(root: &Path) -> PathBuf {
    root.join(".spectrum").join("grammar.json")
}

/// A word as the lists keep it: curly apostrophes straight, no spaces around.
pub(super) fn word_key(word: &str) -> String {
    word.replace('’', "'").trim().to_owned()
}

pub(crate) fn read_words(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .map(|text| {
            text.lines()
                .map(word_key)
                .filter(|w| !w.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Adds a word to a list, keeping it sorted. Refuses what isn't one word.
pub(crate) fn add_word(file: &Path, word: &str) -> io::Result<()> {
    let word = word_key(word);
    if word.is_empty() || word.chars().count() > 100 || word.contains(char::is_whitespace) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            spectrum_core::notice_text(spectrum_ui::i18n::editor::Key::NotOneWord),
        ));
    }
    let mut words: Vec<String> = read_words(file);
    if !words.contains(&word) {
        words.push(word);
    }
    words.sort();
    words.dedup();
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = words.join("\n");
    text.push('\n');
    spectrum_core::write_atomic(file, text.as_bytes()).map_err(io::Error::other)
}

/// Takes a word off a list (Settings › Spelling & grammar › Your dictionary).
pub(crate) fn remove_word(file: &Path, word: &str) -> io::Result<()> {
    let word = word_key(word);
    let mut words = read_words(file);
    words.retain(|w| *w != word);
    let mut text = words.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    spectrum_core::write_atomic(file, text.as_bytes()).map_err(io::Error::other)
}

/// The user's words and the project's, as written (Harper matches by case).
pub(super) fn own_words(data_dir: Option<&Path>, root: &Path) -> Vec<String> {
    let mut words: Vec<String> = data_dir
        .map(|dir| read_words(&user_dictionary(dir)))
        .unwrap_or_default();
    words.extend(read_words(&project_dictionary(root)));
    let mut seen = HashSet::new();
    words.retain(|w| seen.insert(w.clone()));
    words
}

/// Whether a misspelt word is on the lists, as written or in lower case, without a full stop.
pub(super) fn is_own(word: &str, own: &HashSet<String>) -> bool {
    let word = word_key(word);
    let bare = word.strip_suffix('.').unwrap_or(&word);
    own.contains(bare) || own.contains(&bare.to_lowercase())
}

fn stored_rules(root: &Path) -> Vec<String> {
    std::fs::read_to_string(grammar_file(root))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|v| {
            v.get("ignoredRules")
                .and_then(|r| r.as_array())
                .map(|rules| {
                    rules
                        .iter()
                        .filter_map(|r| r.as_str().map(str::to_owned))
                        .collect()
                })
        })
        .unwrap_or_default()
}

/// The project's ignored rules, with the new names of renamed ones.
pub(super) fn ignored_rules(root: &Path) -> Vec<String> {
    let mut rules = stored_rules(root);
    let renamed: Vec<String> = rules
        .iter()
        .filter_map(|r| RENAMED.iter().find(|(old, _)| old == r))
        .map(|(_, new)| (*new).to_owned())
        .collect();
    rules.extend(renamed);
    rules.sort();
    rules.dedup();
    rules
}

pub(super) fn ignore_rule(root: &Path, rule: &str) -> io::Result<()> {
    let mut rules = stored_rules(root);
    rules.push(rule.chars().take(200).collect());
    rules.sort();
    rules.dedup();
    let file = grammar_file(root);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = serde_json::to_string_pretty(&serde_json::json!({ "ignoredRules": rules }))
        .map_err(io::Error::other)?;
    text.push('\n');
    spectrum_core::write_atomic(&file, text.as_bytes()).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_rules_round_trip_in_2_8s_files() {
        let dir = tempfile::tempdir().unwrap();
        let (data, root) = (dir.path().join("data"), dir.path().join("project"));
        add_word(&user_dictionary(&data), "Jyutping").unwrap();
        add_word(&project_dictionary(&root), "colour’d").unwrap();
        add_word(&project_dictionary(&root), "Abelian").unwrap();
        assert!(add_word(&project_dictionary(&root), "two words").is_err());
        assert_eq!(
            std::fs::read_to_string(project_dictionary(&root)).unwrap(),
            "Abelian\ncolour'd\n"
        );
        let own: HashSet<String> = own_words(Some(&data), &root).into_iter().collect();
        assert!(is_own("jyutping", &HashSet::from(["jyutping".to_owned()])));
        assert!(is_own("Jyutping.", &own));
        assert!(is_own("colour’d", &own));
        assert!(!is_own("colour", &own));

        ignore_rule(&root, "NobelPeacePrize").unwrap();
        ignore_rule(&root, "LongSentences").unwrap();
        assert_eq!(
            ignored_rules(&root),
            ["LongSentences", "NobelNoble", "NobelPeacePrize"]
        );
        let stored = std::fs::read_to_string(root.join(".spectrum/grammar.json")).unwrap();
        assert!(stored.contains("\"ignoredRules\""));
    }
}
