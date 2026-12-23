//! Find and replace, as 2.8's `CodeMirror` search did it: literal text, match case, whole word, and
//! regular expressions with `$&` and `$1` in the replacement. Unlike 2.8, a backslash is always
//! itself, so `\textbf` finds `\textbf` (`CodeMirror` read `\t` there as a tab). Pure: no GPUI.

use std::ops::Range;

use regex::{Regex, RegexBuilder};

/// What the find bar asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchQuery {
    pub text: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SearchError {
    #[error("This pattern isn’t a regular expression Spectrum can read: {0}")]
    Pattern(String),
}

/// A query made ready to run.
#[derive(Clone, Debug)]
pub struct Matcher {
    regex: Regex,
    whole_word: bool,
    is_regex: bool,
}

fn is_word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

impl SearchQuery {
    /// `None` for an empty query.
    pub fn matcher(&self) -> Option<Result<Matcher, SearchError>> {
        if self.text.is_empty() {
            return None;
        }
        let pattern = if self.regex {
            self.text.clone()
        } else {
            regex::escape(&self.text)
        };
        Some(
            RegexBuilder::new(&pattern)
                .case_insensitive(!self.case_sensitive)
                .multi_line(true)
                .build()
                .map(|regex| Matcher {
                    regex,
                    whole_word: self.whole_word,
                    is_regex: self.regex,
                })
                .map_err(|e| SearchError::Pattern(e.to_string())),
        )
    }
}

impl Matcher {
    /// Every match in `text`, in order. Empty matches are places: they count only when an anchored
    /// pattern (`^`, `$`) finds nothing else, not for `x*` between the letters. With whole word, a
    /// match must not continue a word at either end.
    pub fn find_all(&self, text: &str) -> Vec<Range<usize>> {
        let mut found: Vec<_> = self
            .regex
            .find_iter(text)
            .map(|m| m.range())
            .filter(|r| !self.whole_word || Self::stands_alone(text, r))
            .collect();
        if found.iter().any(|r| !r.is_empty()) {
            found.retain(|r| !r.is_empty());
        } else if !self.regex.as_str().contains(['^', '$']) {
            found.clear();
        }
        found
    }

    fn stands_alone(text: &str, range: &Range<usize>) -> bool {
        let found = &text[range.clone()];
        let (before, after) = (
            text[..range.start].chars().next_back(),
            text[range.end..].chars().next(),
        );
        let joins_before = is_word(before) && is_word(found.chars().next());
        let joins_after = is_word(found.chars().next_back()) && is_word(after);
        !joins_before && !joins_after
    }

    /// What `replace` becomes for the match at `range` of `text`: in a regular expression `$&`
    /// is the match, `$1`–`$99` its groups and `$$` a dollar.
    pub fn replacement(&self, text: &str, range: Range<usize>, replace: &str) -> String {
        let Some(captures) = self
            .regex
            .captures_at(text, range.start)
            .filter(|_| self.is_regex)
        else {
            return replace.to_owned();
        };
        let mut out = String::with_capacity(replace.len());
        let mut rest = replace;
        while let Some(at) = rest.find('$') {
            out.push_str(&rest[..at]);
            let after = &rest[at + 1..];
            let digits = after.bytes().take_while(u8::is_ascii_digit).count().min(2);
            if let Some(after) = after.strip_prefix('$') {
                out.push('$');
                rest = after;
            } else if let Some(after) = after.strip_prefix('&') {
                out.push_str(&captures[0]);
                rest = after;
            } else if digits > 0 {
                // $12 is group 12 when there is one, else group 1 and a "2"
                let two = after[..digits].parse::<usize>().unwrap_or(0);
                let (group, used) = if digits == 2 && two < captures.len() {
                    (two, 2)
                } else {
                    (usize::from(after.as_bytes()[0] - b'0'), 1)
                };
                if group > 0 && group < captures.len() {
                    if let Some(m) = captures.get(group) {
                        out.push_str(m.as_str());
                    }
                } else {
                    out.push_str(&rest[at..at + 1 + used]);
                }
                rest = &after[used..];
            } else {
                out.push('$');
                rest = after;
            }
        }
        out.push_str(rest);
        out
    }
}

#[cfg(test)]
// a list of one range is what these compare against
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    fn query(text: &str) -> SearchQuery {
        SearchQuery {
            text: text.into(),
            ..SearchQuery::default()
        }
    }

    fn find(q: &SearchQuery, text: &str) -> Vec<Range<usize>> {
        q.matcher().unwrap().unwrap().find_all(text)
    }

    #[test]
    fn literal_case_and_whole_word() {
        let text = "Domain, domain and subdomain. DOMAIN";
        assert_eq!(find(&query("domain"), text).len(), 4);
        let case = SearchQuery {
            case_sensitive: true,
            ..query("domain")
        };
        assert_eq!(find(&case, text), [8..14, 22..28]);
        let word = SearchQuery {
            whole_word: true,
            ..query("domain")
        };
        assert_eq!(find(&word, text).len(), 3, "not subdomain");
        // a query that starts or ends with a non-word character still matches beside words
        let word = SearchQuery {
            whole_word: true,
            ..query("\\cite")
        };
        assert_eq!(find(&word, "see\\cite{x} \\citep"), [3..8]);
        assert_eq!(
            find(&query("a.b"), "axb a.b"),
            [4..7],
            "literal, not a pattern"
        );
        assert_eq!(
            find(&query("\\textbf"), "a\\textbf"),
            [1..8],
            "a backslash is itself"
        );
        assert!(query("").matcher().is_none());
    }

    #[test]
    fn regular_expressions_and_their_replacements() {
        let q = SearchQuery {
            regex: true,
            ..query(r"\\(textbf|emph)\{(\w+)\}")
        };
        let m = q.matcher().unwrap().unwrap();
        let text = "a \\textbf{bold} and \\emph{this}";
        let found = m.find_all(text);
        assert_eq!(found.len(), 2);
        assert_eq!(
            m.replacement(text, found[0].clone(), "\\textit{$2} ($1, $$, $&)"),
            "\\textit{bold} (textbf, $, \\textbf{bold})"
        );
        assert_eq!(m.replacement(text, found[1].clone(), "$9$x"), "$9$x");
        let line = SearchQuery {
            regex: true,
            ..query("^%.*$")
        };
        assert_eq!(find(&line, "a\n% note\nb"), [2..8], "^ and $ are per line");
        let place = |p: &str| {
            find(
                &SearchQuery {
                    regex: true,
                    ..query(p)
                },
                "a\n\nb",
            )
        };
        assert_eq!(place("^"), [0..0, 2..2, 3..3], "every line's start");
        assert_eq!(place("$"), [1..1, 2..2, 4..4], "every line's end");
        assert_eq!(place("^$"), [2..2], "the empty line");
        let bad = SearchQuery {
            regex: true,
            ..query("(")
        };
        assert!(bad.matcher().unwrap().is_err());
        assert_eq!(
            find(
                &SearchQuery {
                    regex: true,
                    ..query("x*")
                },
                "ab"
            ),
            Vec::<Range<usize>>::new()
        );
    }

    #[test]
    fn regex_replacement_clears_unmatched_optional_capture_group() {
        let q = SearchQuery {
            text: "(foo)(bar)?".into(),
            regex: true,
            ..SearchQuery::default()
        };
        let m = q.matcher().unwrap().unwrap();
        let found = m.find_all("foo");
        assert_eq!(found, [0..3]);
        assert_eq!(
            m.replacement("foo", found[0].clone(), "$1-$2"),
            "foo-",
            "an existing optional capture group that did not match should expand to empty"
        );
    }
}
