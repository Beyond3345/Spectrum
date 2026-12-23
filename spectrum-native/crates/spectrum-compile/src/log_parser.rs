//! Compile logs as diagnostics: the TeX engines' (pdfLaTeX, XeLaTeX, LuaLaTeX, Latexmk,
//! Tectonic) and Typst's.

mod missing_char;
mod pinpoint;
mod tex;
mod typst;
pub(crate) mod wrapped;

use std::ops::Range;
use std::path::PathBuf;

pub use pinpoint::{find_char_occurrences, format_char_context, pinpoint_in_line};
pub(crate) use tex::{ends_pass, starts_pass};
pub use tex::{last_pass, parse_tex_log, project_file};
pub use typst::parse_typst_diagnostics;
pub use wrapped::joined_lines;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// What a diagnostic is about, for filtering and for the fix the app offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticKind {
    /// Any TeX error or warning without a finer kind.
    General,
    /// Overfull or underfull `\hbox` / `\vbox`.
    BadBox,
    UndefinedReference,
    UndefinedCitation,
    /// A file TeX or BibTeX couldn't find (`File ... not found`, `No file x.tex`).
    MissingFile,
    /// BibTeX or Biber.
    Bibliography,
    Typst,
    /// A line the app wrote into the log itself (`[spectrum] ...`).
    App,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Project-relative when the file is in the project, else as the log names it.
    pub path: Option<PathBuf>,
    /// From 1.
    pub line: Option<u32>,
    /// Typst's only: as Typst prints it, from 0 in characters.
    pub column: Option<u32>,
    pub severity: Severity,
    pub message: String,
    pub kind: DiagnosticKind,
    /// TeX's only: what it had read of the line when it stopped (its `l.N ...` line), the
    /// command at fault last.
    pub context: Option<String>,
}

impl Diagnostic {
    /// If this is a TeX `Missing character:` warning, returns the exact offending Unicode
    /// character (ignoring `nullfont` noise).
    pub fn missing_char(&self) -> Option<char> {
        missing_char::extract_char(&self.message)
    }

    /// Pinpoints the exact byte range of the offending character or token within `line`
    /// (without trailing newline), if it can be located.
    pub fn pinpoint_in_line(&self, line: &str) -> Option<Range<usize>> {
        pinpoint::pinpoint_in_line(line, self)
    }

    /// A plain-English interpretation of a cryptic TeX diagnostic (missing characters, unmatched
    /// braces/groups/delimiters), or `None` when the original message is already clear.
    pub fn interpreted_message(&self) -> Option<String> {
        missing_char::enrich(&self.message)
    }

    /// What the Logs panel displays: the interpreted explanation when `interpreted` is on and
    /// available, else the original engine message.
    pub fn display_message(&self, interpreted: bool) -> std::borrow::Cow<'_, str> {
        if interpreted && let Some(explained) = self.interpreted_message() {
            return std::borrow::Cow::Owned(explained);
        }
        std::borrow::Cow::Borrowed(&self.message)
    }
}

/// Lines split as JavaScript's `split(/\r?\n/)` does.
fn lines(log: &str) -> impl Iterator<Item = &str> + Clone {
    log.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}
