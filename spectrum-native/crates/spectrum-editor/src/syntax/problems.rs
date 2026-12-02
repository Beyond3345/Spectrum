//! The syntax check before compiling (2.8's `syntaxErrors`, which asked TexLab): braces left open
//! or closing nothing, and environments ended by another's `\end`, in one LaTeX file. Pure and
//! blocking: run it off the UI thread. The syntax tree marks what to pass over (comments,
//! `\iffalse … \fi`, verbatim, listings and the other code environments the grammar knows); the
//! rest is paired by a scan, because tree-sitter's error recovery doesn't say where a brace is
//! missing (an open `{` turns the whole document into one error node).

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use spectrum_i18n::editor::Key as T;
use spectrum_i18n::{Locale, Message as _};
use tree_sitter::Node;

use super::{Language, new_parser};
use crate::completion::re;

/// What kind of mistake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    /// A `{` never closed.
    MissingBrace,
    /// A `}` that closes nothing.
    UnexpectedBrace,
    /// An `\end` that doesn't match its `\begin`, a `\begin` never ended, an `\end` with none.
    MismatchedEnvironment,
}

/// One mistake, where to fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxProblem {
    pub kind: ProblemKind,
    /// Byte offset into the text.
    pub offset: usize,
    /// From 0.
    pub line: usize,
    pub message: String,
}

/// Environments whose body is code, not LaTeX (2.8's `VERBATIM_ENVS` and `CODE_ENVS`).
const CODE_ENVS: [&str; 14] = [
    "verbatim",
    "verbatim*",
    "Verbatim",
    "Verbatim*",
    "BVerbatim",
    "LVerbatim",
    "SaveVerbatim",
    "VerbatimOut",
    "lstlisting",
    "minted",
    "comment",
    "filecontents",
    "filecontents*",
    "tcblisting",
];

/// What the grammar reads as comments or code.
const SKIPPED_NODES: [&str; 12] = [
    "line_comment",
    "block_comment",
    "comment_environment",
    "verbatim_environment",
    "listing_environment",
    "minted_environment",
    "pycode_environment",
    "luacode_environment",
    "sageblock_environment",
    "sagesilent_environment",
    "asy_environment",
    "asydef_environment",
];

/// The code environments a project defines: `\lstnewenvironment`'s, tcolorbox's and fancyvrb's,
/// and minted's `<lang>code` (2.8's `CODE_DEFINER`). Gather them from every file of the document.
pub fn code_environments(text: &str) -> Vec<String> {
    static DEFINER: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"\\(?:lstnewenvironment|(?:re)?newtcblisting|(?:New|Renew|Provide|Declare)TCBListing|(?:Define|Recustom)VerbatimEnvironment)\*?\s*(?:\[[^\]]*\]\s*)?\{\s*([^{}\s]+)\s*\}|\\newminted\s*(?:\[\s*([^\]\s]*)\s*\]\s*)?\{\s*([^{}\s]+)\s*\}",
        )
    });
    let mut out = Vec::new();
    for caps in DEFINER.captures_iter(text) {
        let name = match (caps.get(1), caps.get(2), caps.get(3)) {
            (Some(env), _, _) => env.as_str().to_owned(),
            (None, Some(env), _) if !env.as_str().is_empty() => env.as_str().to_owned(),
            (None, _, Some(lang)) => format!("{}code", lang.as_str()),
            _ => continue,
        };
        out.push(format!("{name}*"));
        out.push(name);
    }
    out
}

/// The text's brace and environment mistakes, in order. `code_envs`: the project's own code
/// environments ([`code_environments`]), passed over like `verbatim`. The messages are in `locale`.
pub fn latex_problems(text: &str, code_envs: &[String], locale: Locale) -> Vec<SyntaxProblem> {
    let mut scan = Scan {
        text,
        locale,
        skips: skipped(text),
        next_skip: 0,
        braces: Vec::new(),
        envs: Vec::new(),
        found: Vec::new(),
    };
    scan.run(code_envs);
    let Scan {
        mut found,
        braces,
        envs,
        ..
    } = scan;
    // a brace left open puts every \end after it at the wrong depth: the brace is the mistake
    let unended = if braces.is_empty() { envs } else { Vec::new() };
    for at in braces {
        found.push((
            ProblemKind::MissingBrace,
            at,
            T::SyntaxBraceNeverClosed.text(locale).to_owned(),
        ));
    }
    for open in unended.into_iter().filter(|o| o.depth == 0) {
        let message = never_ended(&open.name, locale);
        found.push((ProblemKind::MismatchedEnvironment, open.at, message));
    }
    found.sort_by_key(|(_, at, _)| *at);
    let starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    found
        .into_iter()
        .map(|(kind, offset, message)| SyntaxProblem {
            kind,
            offset,
            line: starts.partition_point(|&s| s <= offset).saturating_sub(1),
            message,
        })
        .collect()
}

/// What the tree marks as comments and code, in order.
fn skipped(text: &str) -> Vec<Range<usize>> {
    fn walk(node: Node<'_>, out: &mut Vec<Range<usize>>) {
        if SKIPPED_NODES.contains(&node.kind()) {
            out.push(node.byte_range());
            return;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            walk(child, out);
        }
    }
    let mut out = Vec::new();
    if let Some(tree) = new_parser(Language::Latex).and_then(|mut p| p.parse(text, None)) {
        walk(tree.root_node(), &mut out);
    }
    out
}

struct Open {
    name: String,
    at: usize,
    /// How many braces were open at its `\begin`.
    depth: usize,
}

/// `\begin{name} is never ended`, in `locale`.
fn never_ended(name: &str, locale: Locale) -> String {
    T::SyntaxNeverEnded.fill(locale, &[("begin", &format!("\\begin{{{name}}}"))])
}

struct Scan<'a> {
    text: &'a str,
    locale: Locale,
    skips: Vec<Range<usize>>,
    next_skip: usize,
    braces: Vec<usize>,
    envs: Vec<Open>,
    found: Vec<(ProblemKind, usize, String)>,
}

impl Scan<'_> {
    fn run(&mut self, code_envs: &[String]) {
        static ENV_NAME: LazyLock<Regex> = LazyLock::new(|| re(r"^[ \t]*\{([^{}\\%\n]*)\}"));
        let (text, bytes) = (self.text, self.text.as_bytes());
        let mut i = 0;
        while i < bytes.len() {
            if let Some(end) = self.skip_at(i) {
                i = end;
                continue;
            }
            match bytes[i] {
                b'%' => i = text[i..].find('\n').map_or(text.len(), |n| i + n),
                b'{' => {
                    self.braces.push(i);
                    i += 1;
                }
                b'}' => {
                    if self.braces.pop().is_some() {
                        // a \begin inside a group that closed (a definition's) is dropped
                        let depth = self.braces.len();
                        while self.envs.last().is_some_and(|o| o.depth > depth) {
                            self.envs.pop();
                        }
                    } else {
                        let message = T::SyntaxBraceClosesNothing.text(self.locale).to_owned();
                        self.found.push((ProblemKind::UnexpectedBrace, i, message));
                    }
                    i += 1;
                }
                b'\\' => {
                    let at = i;
                    let rest = &text[i + 1..];
                    let len = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
                    if len == 0 {
                        // \{, \}, \\, \%: escaped
                        i += 1 + rest.chars().next().map_or(0, char::len_utf8);
                        continue;
                    }
                    let name = &rest[..len];
                    i += 1 + len;
                    match name {
                        "verb" | "Verb" | "lstinline" | "mintinline" => {
                            i = inline_code_end(text, i, name);
                        }
                        "begin" | "end" => {
                            let Some(caps) = ENV_NAME.captures(&text[i..]) else {
                                continue;
                            };
                            let env = caps[1].trim().to_owned();
                            i += caps[0].len();
                            if name == "end" {
                                if self.end(&env, at) {
                                    // LaTeX reads nothing after \end{document}
                                    return;
                                }
                            } else if CODE_ENVS.contains(&env.as_str()) || code_envs.contains(&env)
                            {
                                let close = format!("\\end{{{env}}}");
                                let Some(n) = text[i..].find(&close) else {
                                    let message = never_ended(&env, self.locale);
                                    let kind = ProblemKind::MismatchedEnvironment;
                                    self.found.push((kind, at, message));
                                    return;
                                };
                                i += n + close.len();
                            } else {
                                let depth = self.braces.len();
                                self.envs.push(Open {
                                    name: env,
                                    at,
                                    depth,
                                });
                            }
                        }
                        _ => {}
                    }
                }
                _ => i += 1,
            }
        }
    }

    /// Where the comment or code holding `i` ends, if it does.
    fn skip_at(&mut self, i: usize) -> Option<usize> {
        while self.skips.get(self.next_skip).is_some_and(|r| r.end <= i) {
            self.next_skip += 1;
        }
        self.skips
            .get(self.next_skip)
            .filter(|r| r.start <= i)
            .map(|r| r.end)
    }

    /// `\end{name}` at `at`; `true` when it ends the document. Only environments begun at the
    /// same brace depth are paired: one in a definition's braces is left alone.
    fn end(&mut self, name: &str, at: usize) -> bool {
        let depth = self.braces.len();
        let line = |text: &str, at: usize| text[..at].matches('\n').count() + 1;
        let same_depth = self
            .envs
            .iter()
            .rev()
            .take_while(|o| o.depth == depth)
            .count();
        if same_depth == 0 {
            if depth == 0 {
                let message = T::SyntaxEndHasNoBegin.fill(
                    self.locale,
                    &[
                        ("end", &format!("\\end{{{name}}}")),
                        ("begin", &format!("\\begin{{{name}}}")),
                    ],
                );
                self.found
                    .push((ProblemKind::MismatchedEnvironment, at, message));
            }
            return false;
        }
        let top = self.envs.len() - 1;
        if self.envs[top].name == name {
            self.envs.pop();
            return name == "document" && depth == 0;
        }
        let matched = (self.envs.len() - same_depth..top)
            .rev()
            .find(|&ix| self.envs[ix].name == name);
        let Some(ix) = matched else {
            let open = self.envs.pop().map(|o| (o.name, o.at)).unwrap_or_default();
            let message = T::SyntaxEndMismatch.fill(
                self.locale,
                &[
                    ("end", &format!("\\end{{{name}}}")),
                    ("begin", &format!("\\begin{{{}}}", open.0)),
                    ("line", &line(self.text, open.1)),
                ],
            );
            self.found
                .push((ProblemKind::MismatchedEnvironment, at, message));
            return false;
        };
        // the ones begun since were never ended
        for open in self.envs.drain(ix..).skip(1) {
            let message = T::SyntaxNotEndedBefore.fill(
                self.locale,
                &[
                    ("begin", &format!("\\begin{{{}}}", open.name)),
                    ("end", &format!("\\end{{{name}}}")),
                    ("line", &line(self.text, at)),
                ],
            );
            self.found
                .push((ProblemKind::MismatchedEnvironment, open.at, message));
        }
        name == "document" && depth == 0
    }
}

/// Past `\verb|…|`, `\verb*`, `\Verb`, `\lstinline[…]{…}` or `\mintinline{lang}|…|` from `i`, just
/// after the command's name; `i` when it doesn't read as one on its line.
fn inline_code_end(text: &str, mut i: usize, name: &str) -> usize {
    let start = i;
    let line_end = text[i..].find('\n').map_or(text.len(), |n| i + n);
    let on_line = |from: usize, close: char| text[from..line_end].find(close).map(|n| from + n);
    if text[i..].starts_with('*') && name != "mintinline" {
        i += 1;
    }
    if !matches!(name, "verb" | "Verb") && text[i..].starts_with('[') {
        match on_line(i, ']') {
            Some(close) => i = close + 1,
            None => return start,
        }
    }
    if name == "mintinline" {
        if !text[i..].starts_with('{') {
            return start;
        }
        match on_line(i, '}') {
            Some(close) => i = close + 1,
            None => return start,
        }
    }
    let Some(delimiter) = text[i..].chars().next() else {
        return start;
    };
    let verb = name == "verb" || name == "Verb";
    if delimiter.is_alphabetic() || delimiter.is_whitespace() || (verb && delimiter == '{') {
        return start;
    }
    let close = if delimiter == '{' { '}' } else { delimiter };
    on_line(i + delimiter.len_utf8(), close).map_or(start, |end| end + close.len_utf8())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(ProblemKind, usize, String)> {
        latex_problems(text, &code_environments(text), Locale::EnAu)
            .into_iter()
            .map(|p| (p.kind, p.line, p.message))
            .collect()
    }

    /// The bundled templates (real papers' preambles, verbatim, definitions) pass.
    #[test]
    fn the_templates_pass() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../templates");
        let mut seen = 0;
        for dir in std::fs::read_dir(&root).into_iter().flatten().flatten() {
            for file in std::fs::read_dir(dir.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                let path = file.path();
                if path.extension().is_some_and(|e| e == "tex") {
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    assert_eq!(found(&text), [], "{}", path.display());
                    seen += 1;
                }
            }
        }
        assert!(seen > 10, "found the templates");
    }

    #[test]
    fn a_clean_document_passes() {
        let text = "\\documentclass{article}\n\\newcommand{\\bc}{\\begin{center}}\n\\newcommand{\\ec}{\\end{center}}\n\
                    \\begin{document}\n\\section{A} 50\\% \\{x\\} {\\bf b} \\\\\n% a { in a comment\n\
                    \\begin{itemize}\n\\item \\verb|{| and \\lstinline|}| x \\lstinline[style=c]{a{} y\n\\end{itemize}\n\
                    \\begin{verbatim}\n}{\n\\end{verbatim}\n\\iffalse { \\fi\n\\end{document}\nafter } the end\n";
        assert_eq!(found(text), []);
    }

    #[test]
    fn braces_left_open_or_closing_nothing() {
        let text = "\\begin{document}\nText \\textbf{a\n\nmore }}\n\\section{B\n\\end{document}\n";
        assert_eq!(
            found(text),
            [
                (
                    ProblemKind::UnexpectedBrace,
                    3,
                    "A } that closes nothing".into()
                ),
                (
                    ProblemKind::MissingBrace,
                    4,
                    "A { that’s never closed".into()
                ),
            ]
        );
    }

    #[test]
    fn environments_ended_by_another() {
        let typo =
            "\\begin{document}\n\\begin{itemize}\n\\item a\n\\end{enumerate}\n\\end{document}\n";
        assert_eq!(
            found(typo),
            [(
                ProblemKind::MismatchedEnvironment,
                3,
                "\\end{enumerate} doesn’t match \\begin{itemize} on line 2".into()
            )]
        );
        let forgot = "\\begin{document}\n\\begin{itemize}\n\\item a\n\\end{document}\n";
        assert_eq!(
            found(forgot),
            [(
                ProblemKind::MismatchedEnvironment,
                1,
                "\\begin{itemize} isn’t ended before \\end{document} on line 4".into()
            )]
        );
        let stray = "\\end{figure}\n\\begin{proof}\n";
        assert_eq!(
            found(stray),
            [
                (
                    ProblemKind::MismatchedEnvironment,
                    0,
                    "\\end{figure} has no \\begin{figure}".into()
                ),
                (
                    ProblemKind::MismatchedEnvironment,
                    1,
                    "\\begin{proof} is never ended".into()
                ),
            ]
        );
    }

    #[test]
    fn the_projects_own_code_environments_are_passed_over() {
        let text = "\\lstnewenvironment{py}{}{}\n\\newminted{python}{}\n\\begin{py}\n} {\n\\end{py}\n\
                    \\begin{pythoncode}\n}\n\\end{pythoncode}\n\\mintinline{c}|{| \\Verb+}+\n";
        assert_eq!(found(text), []);
        assert!(code_environments(text).contains(&"pythoncode".to_owned()));
        let open = "\\begin{verbatim}\n{\n";
        assert_eq!(
            found(open),
            [(
                ProblemKind::MismatchedEnvironment,
                0,
                "\\begin{verbatim} is never ended".into()
            )]
        );
    }
}
