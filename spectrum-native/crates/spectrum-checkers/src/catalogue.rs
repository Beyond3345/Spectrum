//! The languages Spectrum knows, from 2.8's `data/languages.json` (copied into `assets/`): each one's tag, its
//! babel and polyglossia names, its script, which grammar checkers read it, and its spelling dictionary (bundled,
//! or pinned files from `wooorm`'s or `LibreOffice`'s collections that download when asked).

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::Deserialize;

mod names;
pub use names::{language_name, names_list};

/// A downloadable file: its URL, SHA-256 (lowercase hex) and size in bytes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Pinned(pub String, pub String, pub u64);

impl Pinned {
    pub fn url(&self) -> &str {
        &self.0
    }
    pub fn sha256(&self) -> &str {
        &self.1
    }
    pub fn bytes(&self) -> u64 {
        self.2
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DictionaryFiles {
    pub aff: Pinned,
    pub dic: Pinned,
    pub licence: Pinned,
}

/// A dictionary that downloads when asked.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    /// `LibreOffice/dictionaries` or `wooorm/dictionaries`.
    pub source: String,
    pub commit: String,
    pub files: DictionaryFiles,
    pub encoding: String,
    /// The SPDX licence.
    pub licence: String,
    /// Words the dictionary must accept, or it isn't installed.
    pub self_test: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Spelling {
    /// One of the bundled English dictionaries (`en_AU`).
    Bundled {
        bundled: String,
    },
    Download(Box<Download>),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageEntry {
    pub tag: String,
    /// babel and polyglossia names (`french`, `australian`).
    pub babel: Vec<String>,
    /// Harper's dialect name; only the five English ones have one.
    pub harper: Option<String>,
    /// LanguageTool's language code.
    pub language_tool: Option<String>,
    /// The Unicode script its words are written in.
    pub script: Option<String>,
    /// The dictionary's WORDCHARS punctuation, which joins letters inside a word.
    pub word_chars: String,
    pub spelling: Option<Spelling>,
}

impl LanguageEntry {
    /// The download, for a language whose dictionary isn't bundled.
    pub fn download(&self) -> Option<&Download> {
        match &self.spelling {
            Some(Spelling::Download(d)) => Some(d),
            _ => None,
        }
    }

    /// The bytes its dictionary's download takes (0 when it has none).
    pub fn download_bytes(&self) -> u64 {
        self.download().map_or(0, |d| {
            d.files.aff.bytes() + d.files.dic.bytes() + d.files.licence.bytes()
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Catalogue {
    pub languages: Vec<LanguageEntry>,
}

/// The most languages a list keeps.
pub const MAX_LANGUAGES: usize = 20;

static BUNDLED: LazyLock<Catalogue> = LazyLock::new(|| {
    Catalogue::parse(include_str!("../assets/languages.json")).unwrap_or_else(|err| {
        tracing::error!(%err, "the bundled language catalogue didn't parse");
        Catalogue {
            languages: Vec::new(),
        }
    })
});

impl Catalogue {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// The catalogue Spectrum ships (90 languages).
    pub fn bundled() -> &'static Self {
        &BUNDLED
    }

    pub fn entry(&self, tag: &str) -> Option<&LanguageEntry> {
        self.languages.iter().find(|e| e.tag == tag)
    }

    /// A list as kept, as 2.8's `listedLanguages`: catalogue tags once each, at most 20, else Australian English.
    pub fn listed(&self, value: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for tag in value {
            if self.entry(tag).is_some() && !out.contains(tag) {
                out.push(tag.clone());
            }
        }
        out.truncate(MAX_LANGUAGES);
        if out.is_empty() {
            out.push("en-AU".to_owned());
        }
        out
    }
}

/// A language's dictionary on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictionaryState {
    /// One of the bundled English dictionaries.
    Bundled,
    Downloaded,
    /// Downloads when asked.
    Available,
    /// The language has no spelling dictionary.
    None,
}

/// `DATA_DIR/dictionaries`, where downloaded dictionaries live, one folder per tag (2.8's layout).
pub fn downloads_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("dictionaries")
}

/// What a download's `source.json` says: a dictionary repinned since no longer matches what's on disk.
pub(crate) fn source_json(entry: &LanguageEntry, d: &Download) -> serde_json::Value {
    serde_json::json!({
        "tag": entry.tag,
        "source": d.source,
        "commit": d.commit,
        "files": {
            "dictionary.aff": d.files.aff.sha256(),
            "dictionary.dic": d.files.dic.sha256(),
            "LICENSE": d.files.licence.sha256(),
        }
    })
}

/// Whether `entry`'s pinned dictionary is installed under `data_dir` (2.8's downloads count).
pub fn is_installed(data_dir: &Path, entry: &LanguageEntry) -> bool {
    let Some(d) = entry.download() else {
        return false;
    };
    std::fs::read_to_string(downloads_dir(data_dir).join(&entry.tag).join("source.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .is_some_and(|found| found == source_json(entry, d))
}

pub fn dictionary_state(data_dir: &Path, entry: &LanguageEntry) -> DictionaryState {
    match &entry.spelling {
        None => DictionaryState::None,
        Some(Spelling::Bundled { .. }) => DictionaryState::Bundled,
        Some(Spelling::Download(_)) if is_installed(data_dir, entry) => DictionaryState::Downloaded,
        Some(Spelling::Download(_)) => DictionaryState::Available,
    }
}

/// The SET line of an `.aff` file (ISO8859-1 when it has none), as 2.8 read it before installing.
pub fn aff_encoding(aff: &[u8]) -> String {
    let text: String = aff.iter().map(|&b| char::from(b)).collect();
    let text = text.strip_prefix("\u{ef}\u{bb}\u{bf}").unwrap_or(&text);
    text.lines()
        .find_map(|line| {
            let rest = line.strip_prefix("SET")?;
            rest.starts_with([' ', '\t'])
                .then(|| rest.split_whitespace().next().map(str::to_owned))
                .flatten()
        })
        .unwrap_or_else(|| "ISO8859-1".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_catalogue_parses_whole() {
        let c = Catalogue::bundled();
        assert_eq!(c.languages.len(), 90);
        let au = c.entry("en-AU").unwrap();
        assert_eq!(au.harper.as_deref(), Some("Australian"));
        assert_eq!(
            au.spelling,
            Some(Spelling::Bundled {
                bundled: "en_AU".into()
            })
        );
        let af = c.entry("af").unwrap();
        let d = af.download().unwrap();
        assert_eq!(d.files.aff.bytes(), 4969);
        assert_eq!(d.files.aff.sha256().len(), 64);
        assert!(
            d.files
                .dic
                .url()
                .starts_with("https://raw.githubusercontent.com/")
        );
        assert_eq!(af.download_bytes(), 4969 + 1_214_886 + 31_492);
        assert!(c.entry("zh-TW").unwrap().spelling.is_none());
        assert_eq!(c.entry("ja").unwrap().script.as_deref(), Some("Han"));
        assert!(
            c.languages.iter().all(|e| language_name(&e.tag) != e.tag),
            "every language named"
        );
        let tags = ["en-AU".to_owned(), "zh-TW".to_owned(), "fr".to_owned()];
        assert_eq!(
            names_list(&tags),
            "Australian English, Traditional Chinese and French"
        );
        assert_eq!(names_list(&tags[..1]), "Australian English");
    }

    #[test]
    fn a_list_keeps_known_tags_once_at_most_twenty() {
        let c = Catalogue::bundled();
        let list = |v: &[&str]| c.listed(&v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        assert_eq!(list(&["fr", "fr", "not a tag", "de"]), ["fr", "de"]);
        assert_eq!(list(&[]), ["en-AU"]);
        let many: Vec<String> = c.languages.iter().map(|e| e.tag.clone()).collect();
        assert_eq!(c.listed(&many).len(), MAX_LANGUAGES);
    }

    #[test]
    fn installed_only_when_source_json_matches_the_pins() {
        let dir = std::env::temp_dir().join(format!("spectrum-cat-{}", std::process::id()));
        let c = Catalogue::bundled();
        let af = c.entry("af").unwrap();
        assert_eq!(dictionary_state(&dir, af), DictionaryState::Available);
        let folder = downloads_dir(&dir).join("af");
        std::fs::create_dir_all(&folder).unwrap();
        let mut source = source_json(af, af.download().unwrap());
        std::fs::write(folder.join("source.json"), source.to_string()).unwrap();
        assert_eq!(dictionary_state(&dir, af), DictionaryState::Downloaded);
        source["commit"] = "older".into();
        std::fs::write(folder.join("source.json"), source.to_string()).unwrap();
        assert_eq!(dictionary_state(&dir, af), DictionaryState::Available);
        assert_eq!(
            dictionary_state(&dir, c.entry("en-GB").unwrap()),
            DictionaryState::Bundled
        );
        assert_eq!(
            dictionary_state(&dir, c.entry("ja").unwrap()),
            DictionaryState::None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn aff_encoding_from_its_set_line() {
        assert_eq!(aff_encoding(b"\xEF\xBB\xBFSET UTF-8\nTRY abc\n"), "UTF-8");
        assert_eq!(aff_encoding(b"# none\nTRY abc\n"), "ISO8859-1");
        assert_eq!(aff_encoding(b"SETTING x\nSET\tKOI8-R\n"), "KOI8-R");
    }
}
