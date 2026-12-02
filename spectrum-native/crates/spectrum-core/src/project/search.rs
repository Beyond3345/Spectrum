//! Blocking search of the project's on-disk text, for the Files sidebar.

use std::fs::{self, File};
use std::io::Read;
use std::ops::Range;
use std::path::{Path, PathBuf};

use fancy_regex::{Regex, RegexBuilder};

use super::tree::{EntryKind, hidden_name, slash_path};
use crate::CoreError;

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const PREVIEW_UTF16_UNITS: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub max_matches: usize,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            case_sensitive: false,
            whole_word: false,
            regex: false,
            max_matches: 100,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SearchResults {
    pub files: Vec<FileMatches>,
    pub total_matches: usize,
    /// There is at least one matching line beyond the returned results.
    pub truncated: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FileMatches {
    pub relative_path: PathBuf,
    pub matches: Vec<LineMatch>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LineMatch {
    /// One-based line number.
    pub line: usize,
    /// The first match's zero-based UTF-8 byte range within the original line.
    pub byte_range: Range<usize>,
    /// A trimmed, shortened copy of the line for display.
    pub preview: String,
    /// The match within `preview` (empty when the shortening cut it off), for highlighting.
    pub preview_range: Range<usize>,
}

#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error("Give text to search for.")]
    EmptyQuery,
    #[error("Not a regular expression: {0}")]
    InvalidRegex(#[source] fancy_regex::Error),
    #[error("The expression could not finish on {path}. Write a simpler one.")]
    Match {
        path: PathBuf,
        #[source]
        source: fancy_regex::Error,
    },
    #[error(transparent)]
    Project(#[from] CoreError),
}

impl SearchError {
    /// The user's copy (Display) in the UI's language; Display stays English for the logs.
    pub fn words(&self) -> String {
        use crate::notices::Key as K;
        match self {
            Self::EmptyQuery => crate::notice_text(K::SearchEmpty).to_owned(),
            Self::InvalidRegex(error) => crate::notice_fill(K::SearchBadRegex, &[("error", error)]),
            Self::Match { path, .. } => {
                crate::notice_fill(K::SearchTooSlow, &[("path", &path.display())])
            }
            Self::Project(error) => error.words(),
        }
    }
}

/// Finds matching lines in path order, as in 2.8. Each line contributes its first match.
/// Run this off the foreground thread. Links and unreadable or non-text files are skipped.
pub fn search(
    root: &Path,
    query: &str,
    options: SearchOptions,
) -> Result<SearchResults, SearchError> {
    if query.is_empty() {
        return Err(SearchError::EmptyQuery);
    }
    let pattern = Pattern::new(query, options)?;
    let root = fs::canonicalize(root).map_err(|err| CoreError::io("couldn’t find", root, err))?;
    let mut files = Vec::new();
    collect_files(&root, &root, &mut files)?;
    files.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));

    let mut result = SearchResults::default();
    for (_, path) in files {
        let Some(text) = read_text(&root.join(&path)) else {
            continue;
        };
        let mut hits = Vec::new();
        for (index, line) in text.split('\n').enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let found = pattern.find(line).map_err(|source| SearchError::Match {
                path: path.clone(),
                source,
            })?;
            if let Some(byte_range) = found {
                if result.total_matches == options.max_matches {
                    result.truncated = true;
                    break;
                }
                result.total_matches += 1;
                let preview = preview(line);
                let preview_range = in_preview(line, &byte_range, &preview);
                hits.push(LineMatch {
                    line: index + 1,
                    byte_range,
                    preview,
                    preview_range,
                });
            }
        }
        if !hits.is_empty() {
            result.files.push(FileMatches {
                relative_path: path,
                matches: hits,
            });
        }
        if result.truncated {
            break;
        }
    }
    Ok(result)
}

enum Pattern<'a> {
    Literal(&'a str),
    Lowercase(String),
    Regex(Regex),
}

impl<'a> Pattern<'a> {
    fn new(query: &'a str, options: SearchOptions) -> Result<Self, SearchError> {
        if !options.regex && !options.whole_word {
            return Ok(if options.case_sensitive {
                Self::Literal(query)
            } else {
                Self::Lowercase(query.to_lowercase())
            });
        }

        let source = if options.regex {
            query.to_owned()
        } else {
            regex::escape(query)
        };
        let pattern = if options.whole_word {
            format!(r"(?<![\p{{L}}\p{{N}}_])(?:{source})(?![\p{{L}}\p{{N}}_])")
        } else {
            source
        };
        RegexBuilder::new(&pattern)
            .case_insensitive(!options.case_sensitive)
            .build()
            .map(Self::Regex)
            .map_err(SearchError::InvalidRegex)
    }

    fn find(&self, line: &str) -> Result<Option<Range<usize>>, fancy_regex::Error> {
        match self {
            Self::Literal(needle) => Ok(line.find(needle).map(|start| start..start + needle.len())),
            Self::Lowercase(needle) => Ok(find_lowercase(line, needle)),
            Self::Regex(re) => re.find(line).map(|found| found.map(|m| m.range())),
        }
    }
}

/// 2.8 lowercases literal searches. Map back to the original bytes because a character such as
/// İ expands when lowercased. Greek sigma changes according to context but keeps its byte length.
fn find_lowercase(line: &str, needle: &str) -> Option<Range<usize>> {
    let start = line.to_lowercase().find(needle)?;
    let end = start + needle.len();
    if line.is_ascii() {
        return Some(start..end);
    }

    let mut folded = 0;
    let mut original_start = None;
    for (offset, ch) in line.char_indices() {
        folded += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
        if start < folded {
            let from = *original_start.get_or_insert(offset);
            if end <= folded {
                return Some(from..offset + ch.len_utf8());
            }
        }
    }
    None
}

/// The match's bytes in the trimmed preview; both ends are char boundaries of the line, so of the preview too.
fn in_preview(line: &str, found: &Range<usize>, preview: &str) -> Range<usize> {
    let lead = line.len() - line.trim_start().len();
    let start = found.start.saturating_sub(lead).min(preview.len());
    let end = found.end.saturating_sub(lead).min(preview.len());
    start..end.max(start)
}

fn preview(line: &str) -> String {
    let mut remaining = PREVIEW_UTF16_UNITS;
    line.trim()
        .chars()
        .take_while(|ch| {
            if let Some(left) = remaining.checked_sub(ch.len_utf16()) {
                remaining = left;
                true
            } else {
                false
            }
        })
        .collect()
}

fn collect_files(
    root: &Path,
    dir: &Path,
    files: &mut Vec<(String, PathBuf)>,
) -> Result<(), CoreError> {
    let entries = fs::read_dir(dir).map_err(|err| CoreError::io("couldn’t list", dir, err))?;
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name();
        if excluded(&name.to_string_lossy(), kind.is_dir()) {
            continue;
        }
        let path = entry.path();
        if kind.is_dir() && real_path_is(&path) {
            collect_files(root, &path, files)?;
        } else if kind.is_file()
            && let Ok(rel) = path.strip_prefix(root)
            && let Some(key) = slash_path(rel)
        {
            files.push((key, rel.to_path_buf()));
        }
    }
    Ok(())
}

fn excluded(original: &str, directory: bool) -> bool {
    let name = original.to_lowercase();
    let kind = if directory {
        EntryKind::Dir
    } else {
        EntryKind::File
    };
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    name.starts_with('.')
        || hidden_name(original, kind)
        || hidden_name(&name, kind)
        || name == "icon\r"
        || matches!(
            name.as_str(),
            "thumbs.db" | "id_rsa" | "id_dsa" | "id_ecdsa" | "id_ed25519"
        )
        || matches!(
            ext,
            "pem" | "p12" | "pfx" | "keystore" | "jks" | "ppk" | "key"
        )
        || if directory {
            matches!(name.as_str(), "build" | "dist")
        } else {
            matches!(
                ext,
                "pdf"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "gif"
                    | "svg"
                    | "webp"
                    | "bmp"
                    | "tiff"
                    | "tif"
                    | "ico"
                    | "heic"
                    | "avif"
                    | "eps"
                    | "ps"
                    | "zip"
            )
        }
}

/// Reject aliases, including junctions and paths whose parent is now a link.
fn real_path_is(path: &Path) -> bool {
    fs::canonicalize(path).is_ok_and(|real| real == path)
}

fn read_text(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES || !real_path_is(path) {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_FILE_BYTES || bytes.contains(&0) {
        return None;
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: impl AsRef<[u8]>) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn match_case_and_return_the_first_range_in_utf8_bytes() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "paper.tex", "   é Aa Aa\r\naa\r\n");
        let exact = search(
            dir.path(),
            "Aa",
            SearchOptions {
                case_sensitive: true,
                ..SearchOptions::default()
            },
        )
        .unwrap();
        assert_eq!(exact.total_matches, 1);
        assert_eq!(
            exact.files[0].matches,
            [LineMatch {
                line: 1,
                byte_range: 6..8,
                preview: "é Aa Aa".to_owned(),
                preview_range: 3..5,
            }]
        );
        let folded = search(dir.path(), "Aa", SearchOptions::default()).unwrap();
        assert_eq!(folded.total_matches, 2);
        assert_eq!(folded.files[0].matches[1].line, 2);
    }

    #[test]
    fn lowercase_literal_keeps_ranges_through_expansions() {
        assert_eq!(find_lowercase("İa", "i"), Some(0..2));
        assert_eq!(find_lowercase("İa", "a"), Some(2..3));
        assert_eq!(find_lowercase("ΟΣ", "ος"), Some(0..4));
    }

    #[test]
    fn whole_words_use_unicode_letters_numbers_and_underscore() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "paper.tex",
            "xabc éab abⅧ ab_\nabab (ab)\nab\u{301}\n",
        );
        let options = SearchOptions {
            whole_word: true,
            ..SearchOptions::default()
        };
        let result = search(dir.path(), "ab", options).unwrap();
        assert_eq!(
            result.files[0]
                .matches
                .iter()
                .map(|m| (m.line, m.byte_range.clone()))
                .collect::<Vec<_>>(),
            [(2, 6..8), (3, 0..2)]
        );
        let result = search(
            dir.path(),
            "a|ab",
            SearchOptions {
                regex: true,
                ..options
            },
        )
        .unwrap();
        assert_eq!(result.files[0].matches[0].byte_range, 6..8);
    }

    #[test]
    fn regex_matches_lines_and_reports_invalid_patterns() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a.txt", "abab\nxx");
        let regex = SearchOptions {
            regex: true,
            ..SearchOptions::default()
        };
        let result = search(dir.path(), ".*", regex).unwrap();
        assert_eq!(result.total_matches, 2);
        assert_eq!(result.files[0].matches[0].byte_range, 0..4);
        let result = search(dir.path(), r"(?<=a)(b)\w\1", regex).unwrap();
        assert_eq!(result.files[0].matches[0].byte_range, 1..4);
        assert!(matches!(
            search(dir.path(), "[", regex),
            Err(SearchError::InvalidRegex(_))
        ));
        assert!(matches!(
            search(dir.path(), "", regex),
            Err(SearchError::EmptyQuery)
        ));
        assert_eq!(
            search(dir.path(), ".*", SearchOptions::default())
                .unwrap()
                .total_matches,
            0
        );
    }

    #[test]
    fn truncates_only_after_finding_an_extra_line() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a.txt", "match match\n".repeat(100));
        let options = SearchOptions::default();
        let exact = search(dir.path(), "match", options).unwrap();
        assert_eq!(exact.total_matches, 100);
        assert!(!exact.truncated);
        write(dir.path(), "z.txt", "match");
        let truncated = search(dir.path(), "match", options).unwrap();
        assert_eq!(truncated.total_matches, 100);
        assert_eq!(truncated.files.len(), 1);
        assert!(truncated.truncated);
        let zero = search(
            dir.path(),
            "match",
            SearchOptions {
                max_matches: 0,
                ..options
            },
        )
        .unwrap();
        assert_eq!(zero.total_matches, 0);
        assert!(zero.files.is_empty() && zero.truncated);
    }

    #[test]
    fn skips_hidden_build_binary_large_and_secret_files() {
        let dir = tempfile::tempdir().unwrap();
        for rel in [
            ".scratch/probe.tex",
            ".git/HEAD",
            ".SPECTRUM/project.json",
            "node_modules/paper.tex",
            "build/paper.tex",
            "target/paper.tex",
            "_minted-paper/output",
            "paper.aux",
            "paper.PDF",
            "figure.svg",
            "figure.png",
            "id_rsa",
            "cert.pem",
            "paper.tex",
        ] {
            write(dir.path(), rel, "match");
        }
        write(dir.path(), "strange", b"match\0");
        write(dir.path(), "encoding", b"match\xff");
        let large = File::create(dir.path().join("large.txt")).unwrap();
        large.set_len(MAX_FILE_BYTES + 1).unwrap();
        let result = search(dir.path(), "match", SearchOptions::default()).unwrap();
        assert_eq!(result.total_matches, 1);
        assert_eq!(result.files[0].relative_path, Path::new("paper.tex"));
    }

    #[test]
    fn groups_results_in_relative_path_order() {
        let dir = tempfile::tempdir().unwrap();
        for rel in ["Z.tex", "a/z.tex", "a.tex", "a/A.tex", "b.tex"] {
            write(dir.path(), rel, "match");
        }
        let result = search(dir.path(), "match", SearchOptions::default()).unwrap();
        let paths: Vec<_> = result
            .files
            .iter()
            .map(|file| slash_path(&file.relative_path).unwrap())
            .collect();
        assert_eq!(paths, ["Z.tex", "a.tex", "a/A.tex", "a/z.tex", "b.tex"]);
    }

    #[cfg(unix)]
    #[test]
    fn skips_links_with_targets_inside_and_outside_the_project() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        write(&root, "inside.txt", "match");
        write(dir.path(), "outside/outside.txt", "match");
        symlink(root.join("inside.txt"), root.join("alias.txt")).unwrap();
        symlink(
            dir.path().join("outside/outside.txt"),
            root.join("external.txt"),
        )
        .unwrap();
        symlink(dir.path().join("outside"), root.join("external")).unwrap();
        symlink(&root, root.join("loop")).unwrap();
        let result = search(&root, "match", SearchOptions::default()).unwrap();
        assert_eq!(result.total_matches, 1);
        assert_eq!(result.files[0].relative_path, Path::new("inside.txt"));
    }
}
