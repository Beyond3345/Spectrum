//! Check grammar (session 5d), in the PDF pane's place like Document insights: the open file's issues, each
//! paragraph in the listed language detection gives it (English through Harper or LanguageTool, other
//! languages through LanguageTool when it's on this computer), listed with the sentence around each and
//! underlined in the editor. The list follows edits; a fix, Ignore or Ignore rule takes an issue off it.
//! What wasn't checked, and why, is said at the end: a check that couldn't run never says no issues were found.

mod view;

use crate::rows::RowKeys;
use gpui_kit::{Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, Window};
use spectrum_checkers::catalogue::language_name;
use spectrum_checkers::{Fix, Lint};
use spectrum_core::settings::OxfordComma;
use spectrum_editor::{Bias, Change, SharedDocument};
use spectrum_i18n::research::Key;
use spectrum_i18n::{Locale, Message};
use std::ops::Range;

/// Who checked an issue's language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Harper,
    LanguageTool,
}

/// One issue in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub id: usize,
    pub lint: Lint,
    /// The language tag its paragraph is in.
    pub lang: String,
    pub engine: Engine,
}

/// How far one listed language found in the file was checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageState {
    Checked,
    /// No grammar checker reads it.
    NoChecker,
    /// LanguageTool would check it but is off.
    Off,
    NotDownloaded,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    pub lang: String,
    pub engine: Option<Engine>,
    pub pieces: usize,
    pub parts: usize,
    pub done: usize,
    pub state: CoverageState,
    pub message: String,
    /// English LanguageTool couldn't check, which Harper checked instead: why LanguageTool didn't.
    pub fallback: Option<(CoverageState, String)>,
}

/// What a check found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GrammarResult {
    pub issues: Vec<Issue>,
    pub coverage: Vec<Coverage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Checking {
        languagetool: bool,
    },
    Done,
    /// Not a LaTeX, Typst, Markdown or `.txt` file.
    Unsupported,
    Error(String),
    Cancelled,
}

/// What a note at the end of the list offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteAction {
    OpenSettings,
    DownloadLanguageTool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub action: Option<NoteAction>,
    pub details: Option<String>,
}

fn paragraphs(n: usize, locale: Locale) -> String {
    if n == 1 {
        Key::GrammarParagraphsOne.text(locale).to_owned()
    } else {
        Key::GrammarParagraphsMany.fill(locale, &[("count", &n)])
    }
}

/// What wasn't checked and why, as 2.8's panel says it.
pub fn coverage_notes(coverage: &[Coverage], locale: Locale) -> Vec<Note> {
    let mut notes: Vec<Note> = Vec::new();
    let mut download = false;
    for c in coverage {
        let name = language_name(&c.lang);
        let note = |text: String, action| Note {
            text,
            action,
            details: None,
        };
        match c.state {
            CoverageState::NoChecker => notes.push(note(
                Key::GrammarNoChecker.fill(
                    locale,
                    &[
                        ("paragraphs", &paragraphs(c.pieces, locale)),
                        ("language", &name),
                    ],
                ),
                None,
            )),
            CoverageState::Off => notes.push(note(
                Key::GrammarNeedsLanguageTool.fill(locale, &[("language", &name)]),
                Some(NoteAction::OpenSettings),
            )),
            CoverageState::NotDownloaded if !download => {
                download = true;
                notes.push(note(
                    Key::GrammarNotDownloaded.text(locale).into(),
                    Some(NoteAction::DownloadLanguageTool),
                ));
            }
            CoverageState::Failed | CoverageState::Cancelled => {
                let message = if !c.message.is_empty() {
                    c.message.clone()
                } else if c.state == CoverageState::Cancelled {
                    Key::GrammarCancelledParts
                        .fill(locale, &[("done", &c.done), ("parts", &c.parts)])
                } else {
                    Key::GrammarStoppedEarly.text(locale).to_owned()
                };
                let mut text = Key::GrammarLanguageMessage
                    .fill(locale, &[("language", &name), ("message", &message)]);
                if c.parts > 1 && c.state == CoverageState::Failed {
                    text = Key::GrammarPartsChecked.fill(
                        locale,
                        &[("message", &text), ("done", &c.done), ("parts", &c.parts)],
                    );
                }
                notes.push(note(text, None));
            }
            _ => {}
        }
        if let Some((state, message)) = &c.fallback {
            let key = match state {
                CoverageState::Off => Key::GrammarFallbackOff,
                CoverageState::NotDownloaded => Key::GrammarFallbackNotDownloaded,
                _ => Key::GrammarFallback,
            };
            notes.push(Note {
                text: key.fill(locale, &[("language", &name)]),
                action: None,
                details: Some(message.clone()).filter(|m| !m.is_empty()),
            });
        }
    }
    notes
}

/// Harper's kinds (and LanguageTool's, given Harper's names) in the panel's words.
pub fn kind_label(kind: &str, locale: Locale) -> &str {
    let key = match kind {
        "Agreement" => Key::GrammarKindAgreement,
        "BoundaryError" => Key::GrammarKindWordBoundary,
        "Capitalization" => Key::GrammarKindCapitalisation,
        "Eggcorn" | "Malapropism" | "WordChoice" => Key::GrammarKindWordChoice,
        "Enhancement" => Key::GrammarKindClarity,
        "Formatting" => Key::GrammarKindFormatting,
        "Grammar" | "Miscellaneous" => Key::GrammarKindGrammar,
        "Nonstandard" => Key::GrammarKindNonstandard,
        "Punctuation" => Key::GrammarKindPunctuation,
        "Readability" => Key::GrammarKindReadability,
        "Redundancy" => Key::GrammarKindRedundancy,
        "Regionalism" => Key::GrammarKindRegionalWord,
        "Repetition" => Key::GrammarKindRepetition,
        "Spelling" => Key::GrammarKindSpelling,
        "Style" => Key::GrammarKindStyle,
        "Typo" => Key::GrammarKindTypo,
        "Usage" => Key::GrammarKindUsage,
        "WordOrder" => Key::GrammarKindWordOrder,
        other => return other,
    };
    key.text(locale)
}

/// Harper's CamelCase rule names for display: `NoOxfordComma` reads "No Oxford comma".
pub fn rule_label(rule: &str) -> String {
    let chars: Vec<char> = rule.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next = chars.get(i + 1).copied();
        let split = c.is_uppercase()
            && (prev.is_some_and(char::is_lowercase)
                || (prev.is_some_and(char::is_uppercase) && next.is_some_and(char::is_lowercase)));
        if split && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        word.push(c);
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let acronym = w.chars().count() > 1 && w.chars().all(|c| !c.is_lowercase());
            if i == 0 || acronym || w == "Oxford" {
                w.clone()
            } else {
                w.to_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A fix as its button reads.
pub fn fix_label(fix: &Fix, locale: Locale) -> String {
    match fix {
        Fix::Remove => Key::GrammarFixRemove.text(locale).into(),
        Fix::InsertAfter(text) => Key::GrammarFixAdd.fill(locale, &[("text", text)]),
        Fix::Replace(text) if text.trim().is_empty() => Key::GrammarFixRemove.text(locale).into(),
        Fix::Replace(text) => Key::GrammarFixReplace.fill(locale, &[("text", text)]),
    }
}

/// Moves issues through an edit; one whose text was deleted goes (a point issue stays).
pub fn follow(issues: &mut Vec<Issue>, changes: &[Change]) {
    let map = |at: usize, bias: Bias| changes.iter().fold(at, |at, c| c.map_offset(at, bias));
    issues.retain_mut(|issue| {
        let range = &issue.lint.range;
        let point = range.is_empty();
        let start = map(range.start, Bias::Right);
        let moved = start..if point {
            start
        } else {
            map(range.end, Bias::Left)
        };
        if moved.start > moved.end || (!point && moved.is_empty()) {
            return false;
        }
        issue.lint.range = moved;
        true
    });
}

/// What the panel asks the workspace to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrammarEvent {
    /// Select the issue's text in the editor.
    Select(usize),
    /// Apply the issue's fix (by index) to the editor.
    Apply(usize, usize),
    /// Stop flagging the issue's rule in this project.
    IgnoreRule(usize),
    Recheck,
    Cancel,
    Close,
    OpenSettings,
    DownloadLanguageTool,
    SetStyle(bool),
    SetOxford(OxfordComma),
}

pub struct GrammarPanel {
    focus_handle: FocusHandle,
    /// The issues' keys, top to bottom.
    pub(crate) rows: RowKeys,
    state: State,
    /// The file checked, as the header names it.
    file: String,
    /// The language list in effect, until a check says which were found.
    languages: Vec<String>,
    issues: Vec<Issue>,
    coverage: Vec<Coverage>,
    /// Edited during a check whose results were mapped onto the text as it now is.
    changed: bool,
    /// The edits made while a check runs: its results are for the text before them.
    during: Vec<Change>,
    active: Option<usize>,
    /// The checked file's text, for the sentence around each issue.
    document: Option<Entity<SharedDocument>>,
    style: bool,
    oxford: OxfordComma,
}

impl EventEmitter<GrammarEvent> for GrammarPanel {}

impl Focusable for GrammarPanel {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl GrammarPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            rows: RowKeys::default(),
            state: State::Unsupported,
            file: String::new(),
            languages: Vec::new(),
            issues: Vec::new(),
            coverage: Vec::new(),
            changed: false,
            during: Vec::new(),
            active: None,
            document: None,
            style: false,
            oxford: OxfordComma::Avoid,
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn issues(&self) -> &[Issue] {
        &self.issues
    }

    pub fn coverage(&self) -> &[Coverage] {
        &self.coverage
    }

    /// The issues in the order the panel lists them, that of the text.
    fn listed(&self) -> Vec<&Issue> {
        let mut listed: Vec<&Issue> = self.issues.iter().collect();
        listed.sort_by_key(|i| i.lint.range.start);
        listed
    }

    /// ↑ ↓ Home and End go through the issues, Enter goes to one's place in the text, 1 to 3 make its fixes.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.rows.on_key(event, &self.focus_handle, window, cx)
            || event.keystroke.modifiers.modified()
        {
            return;
        }
        let k = match event.keystroke.key.as_str() {
            "1" => 0,
            "2" => 1,
            "3" => 2,
            _ => return,
        };
        let listed = self.listed();
        let Some(issue) = self.rows.at(window).and_then(|ix| listed.get(ix)) else {
            return;
        };
        if issue.lint.fixable && k < issue.lint.suggestions.len() {
            cx.stop_propagation();
            cx.emit(GrammarEvent::Apply(issue.id, k));
        }
    }

    pub fn issue(&self, id: usize) -> Option<&Issue> {
        self.issues.iter().find(|i| i.id == id)
    }

    /// The footer's switches, as the settings have them.
    pub fn set_rules(&mut self, style: bool, oxford: OxfordComma, cx: &mut Context<Self>) {
        (self.style, self.oxford) = (style, oxford);
        cx.notify();
    }

    /// A check has started on `file` (or can't: `state` says why).
    pub fn start(
        &mut self,
        file: String,
        languages: Vec<String>,
        document: Option<Entity<SharedDocument>>,
        state: State,
        cx: &mut Context<Self>,
    ) {
        self.file = file;
        self.languages = languages;
        self.document = document;
        self.state = state;
        self.issues.clear();
        self.coverage.clear();
        self.changed = false;
        self.during.clear();
        self.active = None;
        cx.notify();
    }

    pub fn finish(&mut self, result: GrammarResult, changed: bool, cx: &mut Context<Self>) {
        self.issues = result.issues;
        follow(&mut self.issues, &std::mem::take(&mut self.during));
        self.coverage = result.coverage;
        self.changed = changed;
        self.state = State::Done;
        cx.notify();
    }

    pub fn fail(&mut self, state: State, cx: &mut Context<Self>) {
        self.state = state;
        cx.notify();
    }

    /// The checked file was edited.
    pub fn follow(&mut self, changes: &[Change], cx: &mut Context<Self>) {
        if matches!(self.state, State::Checking { .. }) {
            self.during.extend_from_slice(changes);
        }
        follow(&mut self.issues, changes);
        cx.notify();
    }

    /// Takes issues off the list (fixed, ignored, or their rule ignored).
    pub fn drop_issues(&mut self, ids: &[usize], cx: &mut Context<Self>) {
        self.issues.retain(|i| !ids.contains(&i.id));
        cx.notify();
    }

    pub fn set_active(&mut self, id: Option<usize>, cx: &mut Context<Self>) {
        self.active = id;
        cx.notify();
    }

    /// The text around an issue on its line: (before, the issue, after), cut to about 60 characters a side.
    fn excerpt(
        &self,
        range: &Range<usize>,
        cx: &gpui_kit::App,
    ) -> Option<(String, String, String)> {
        let buffer = self.document.as_ref()?.read(cx).buffer();
        let range = buffer.clip_range(range.clone());
        let line = buffer.line_range(buffer.offset_to_point(range.start).line);
        let text = buffer.slice(line.clone()).to_string();
        let (from, to) = (
            range.start - line.start,
            range.end.min(line.end).max(range.start) - line.start,
        );
        let cut = |s: &str, keep_end: bool| -> String {
            let chars: Vec<char> = s.chars().collect();
            if chars.len() <= 60 {
                return s.to_owned();
            }
            if keep_end {
                format!("…{}", chars[chars.len() - 60..].iter().collect::<String>())
            } else {
                format!("{}…", chars[..60].iter().collect::<String>())
            }
        };
        Some((
            cut(text.get(..from)?, true),
            text.get(from..to)?.to_owned(),
            cut(text.get(to..)?.trim_end_matches('\n'), false),
        ))
    }
}

#[cfg(test)]
mod tests;
