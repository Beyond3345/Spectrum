//! The Assistant (2.8's Composer, Blueprint 5): what it asks the model for the chat about the open
//! file, the quick actions (Polish, Rewrite, Restructure, Translate), Explain and Fix for the compile
//! log, and AI autocomplete. Edits come back as SEARCH/REPLACE blocks ([`parse_answer`]), placed in
//! the open file as line hunks ([`place`]) for the editor to offer one by one. Pure: the app streams
//! the [`Request`]s with [`crate::LlmClient`].

mod edits;

use std::ops::Range;

pub use edits::{Answer, Placed, ProposedEdit, SearchReplace, parse_answer, place};

use crate::agent::{DATA_RULE, DocKind, untrusted};
use crate::{Effort, Message, Request};

/// The languages Translate offers (2.8's list).
pub const LANGUAGES: [&str; 7] = [
    "English", "Chinese", "Japanese", "Korean", "French", "German", "Spanish",
];

/// How much of the compile log goes with a request: its end, where the errors are.
const LOG_TAIL: usize = 12_000;
/// Earlier messages sent with a chat message (2.8's 8).
const HISTORY: usize = 8;
/// Autocomplete reads this much before the cursor and after it (2.8's).
const BEFORE_CURSOR: usize = 4000;
const AFTER_CURSOR: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickAction {
    Polish,
    Rewrite,
    Restructure,
    /// To the language named.
    Translate(String),
}

/// What the user asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// A message typed in the box.
    Chat(String),
    /// A quick action on the selection, or the open file without one, with a note typed in the box.
    Quick { action: QuickAction, note: String },
    /// Explain the errors in the compile log.
    ExplainLog,
    /// Fix the errors in the compile log (2.8's Fix with AI).
    FixLog,
}

impl Ask {
    /// Whether the answer must hold edits (a chat answer may).
    pub fn wants_edits(&self) -> bool {
        matches!(self, Self::Quick { .. } | Self::FixLog)
    }

    /// The user's line in the chat, as 2.8 wrote it.
    pub fn label(&self, selection: bool) -> String {
        let what = if selection {
            "the selection"
        } else {
            "the current file"
        };
        let (head, note) = match self {
            Self::Chat(text) => return text.clone(),
            Self::Quick { action, note } => (
                match action {
                    QuickAction::Polish => format!("Polish {what}"),
                    QuickAction::Rewrite => format!("Rewrite {what}"),
                    QuickAction::Restructure => format!("Restructure {what}"),
                    QuickAction::Translate(to) => format!("Translate {what} to {to}"),
                },
                note.as_str(),
            ),
            Self::ExplainLog => ("Explain the compile errors".to_owned(), ""),
            Self::FixLog => ("Fix with AI".to_owned(), ""),
        };
        if note.trim().is_empty() {
            head
        } else {
            format!("{head}\n\n{}", note.trim())
        }
    }
}

/// What a request is about: the open file as it is now.
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// The open file, '/' between names; empty when none is open.
    pub path: String,
    pub main_file: Option<String>,
    pub text: String,
    /// The selected text's range in `text`, when the user sends it (2.8's "with selection").
    pub selection: Option<Range<usize>>,
    pub compile_log: String,
    /// The persona's instructions (session 6g), added to the system text.
    pub instructions: String,
}

impl Context {
    fn kind(&self) -> Option<DocKind> {
        DocKind::of(&self.path).or_else(|| self.main_file.as_deref().and_then(DocKind::of))
    }

    fn selected(&self) -> Option<&str> {
        self.selection
            .as_ref()
            .and_then(|r| self.text.get(r.clone()))
            .filter(|s| !s.trim().is_empty())
    }
}

/// One earlier message of the chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub user: bool,
    pub text: String,
}

fn language_line(kind: DocKind) -> String {
    format!(
        "The document is written in {0}: write and keep its markup in {0}. {1}",
        kind.name(),
        kind.rules()
    )
}

/// What a rewrite or translation must leave as it is (2.8's `keep`).
fn keep(kind: DocKind) -> &'static str {
    match kind {
        DocKind::Latex => "LaTeX commands, environments, labels and citation keys",
        DocKind::Typst => "Typst markup, # function calls, <labels> and @references",
        DocKind::Markdown => "Markdown markup, the YAML front matter, [@key] citations and maths",
    }
}

/// Translate's Whole project scope, a task for the Spectrum agent (2.8's `translatePrompt('project', …)`), in
/// the words of the open file's language.
pub fn translate_project_prompt(path: &str, to: &str, note: &str) -> String {
    let kind = DocKind::of(path).unwrap_or(DocKind::Latex);
    let files = match kind {
        DocKind::Latex => ".tex files",
        DocKind::Typst => ".typ files",
        DocKind::Markdown => ".md files",
    };
    let mut out = format!(
        "Translate all {files} in the project to {to}. Preserve {}.",
        keep(kind)
    );
    if !note.trim().is_empty() {
        out.push_str("\nUser note: ");
        out.push_str(note.trim());
    }
    out
}

/// What autocomplete may write besides paragraphs (2.8's `block`).
fn block(kind: DocKind) -> &'static str {
    match kind {
        DocKind::Latex => "a full environment",
        DocKind::Typst => "a full list, figure or function call",
        DocKind::Markdown => "a full list or table",
    }
}

const EDIT_FORMAT: &str = "Give each change as a block in exactly this form, outside any other text:\n<<<<<<< SEARCH\nlines copied exactly from the current file\n=======\nthe lines to put in their place\n>>>>>>> REPLACE\nCopy the SEARCH lines character for character, whole lines, and enough of them to be found once. Keep each block small: several blocks for changes far apart. A change is only offered to the user, never made, so never say it is done.";

fn tail(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut at = text.len() - max;
    while !text.is_char_boundary(at) {
        at += 1;
    }
    &text[at..]
}

/// The request for an [`Ask`] about `context`, after the chat's earlier messages.
pub fn request(ask: &Ask, context: &Context, history: &[Said], effort: Effort) -> Request {
    let kind = context.kind();
    let language = kind.unwrap_or(DocKind::Latex);
    let file = context.path.rsplit('/').next().unwrap_or_default();
    let mut system = vec![
        format!(
            "You are the writing assistant in Spectrum, an editor for papers{}.",
            if file.is_empty() {
                String::new()
            } else {
                format!(", looking at {file} with the user")
            }
        ),
        kind.map(language_line).unwrap_or_default(),
    ];
    match ask {
        Ask::Chat(_) | Ask::ExplainLog => system.push(format!(
            "Answer in Markdown. Only when the user asks you to change the open file, add the changes. {EDIT_FORMAT}"
        )),
        Ask::Quick { .. } | Ask::FixLog => system.push(format!(
            "Say in one or two sentences what you changed, then give the changes. {EDIT_FORMAT}"
        )),
    }
    system.push("Be concise.".into());
    system.push(DATA_RULE.into());
    let mut system = system
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if !context.instructions.trim().is_empty() {
        system.push_str("\n\n");
        system.push_str(context.instructions.trim());
    }

    let selected = context.selected();
    let task = match ask {
        Ask::Chat(text) => text.clone(),
        Ask::Quick { action, note } => {
            let what = if selected.is_some() {
                "the selected text"
            } else {
                "the current file"
            };
            let mut task = match action {
                QuickAction::Polish => format!(
                    "Polish {what}: fix grammar, spelling and awkward phrasing, keeping the meaning, the voice and {}.",
                    keep(language)
                ),
                QuickAction::Rewrite => format!(
                    "Rewrite {what} to read more clearly and concisely, keeping the meaning and {}.",
                    keep(language)
                ),
                QuickAction::Restructure => format!(
                    "Restructure {what}: reorder and regroup its sentences and paragraphs so the argument flows, keeping {}.",
                    keep(language)
                ),
                QuickAction::Translate(to) => {
                    format!("Translate {what} to {to}. Preserve {}.", keep(language))
                }
            };
            if selected.is_some() {
                task.push_str(" Change only text inside the selection.");
            }
            if !note.trim().is_empty() {
                task.push_str("\nUser note: ");
                task.push_str(note.trim());
            }
            task
        }
        Ask::ExplainLog => "Explain the errors in the compile log: what each means and how to fix it. Ignore warnings.".into(),
        Ask::FixLog => "Diagnose the errors in the compile log and fix them in the current file. Ignore warnings.".into(),
    };
    let mut parts = vec![format!("Task: {task}")];
    if !context.path.is_empty() {
        parts.push(format!("Active file: {}", context.path));
    }
    if let Some(selected) = selected {
        parts.push(format!("Selection:\n{}", untrusted("selection", selected)));
    }
    if !context.path.is_empty() {
        parts.push(format!(
            "Current file:\n{}",
            untrusted(&context.path, &context.text)
        ));
    }
    let log = context.compile_log.trim();
    let wants_log = matches!(ask, Ask::ExplainLog | Ask::FixLog | Ask::Chat(_));
    if wants_log && !log.is_empty() {
        parts.push(format!(
            "Compile log:\n{}",
            untrusted("compile log", tail(log, LOG_TAIL))
        ));
    }

    let mut messages: Vec<Message> = Vec::new();
    if matches!(ask, Ask::Chat(_)) {
        let from = history.len().saturating_sub(HISTORY);
        for said in &history[from..] {
            messages.push(if said.user {
                Message::user(said.text.clone())
            } else {
                Message::Assistant(crate::AssistantMessage {
                    text: said.text.clone(),
                    tool_calls: Vec::new(),
                    replay: None,
                })
            });
        }
    }
    messages.push(Message::user(parts.join("\n\n")));
    let mut request = Request::new(system, messages);
    request.effort = effort;
    request
}

/// AI autocomplete's request (2.8's `autocompletePrompt`): the text around `cursor` in `context`,
/// the heading above it and, in LaTeX, the environment it is in. Send it to the Fast model.
pub fn autocomplete_request(
    context: &Context,
    cursor: usize,
    heading: Option<&str>,
    environment: Option<&str>,
) -> Request {
    let language = context.kind().unwrap_or(DocKind::Latex);
    let system = [
        format!("You are a {} writing assistant.", language.name()),
        format!(
            "Continue after <CURSOR> with a coherent next block (1-2 paragraphs or {}).",
            block(language)
        ),
        heading
            .filter(|h| !h.is_empty())
            .map(|h| format!("Current section: {h}."))
            .unwrap_or_default(),
        environment
            .filter(|e| !e.is_empty())
            .map(|e| format!("You are inside the {e} environment."))
            .unwrap_or_default(),
        "Preserve style and formatting.".into(),
        "Return only the continuation text, no commentary.".into(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" ");
    let text = &context.text;
    let cursor = cursor.min(text.len());
    let mut from = cursor.saturating_sub(BEFORE_CURSOR);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let mut to = (cursor + AFTER_CURSOR).min(text.len());
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    let around = format!("{}<CURSOR>{}", &text[from..cursor], &text[cursor..to]);
    let mut request = Request::new(system, vec![Message::user(around)]);
    request.effort = Effort::Fast;
    request.max_tokens = Some(600);
    request
}

/// The model's continuation as text to show at the cursor: no fences or echoed marker, and a space
/// when it would run into the word before the cursor.
pub fn clean_completion(answer: &str, before_cursor: &str) -> String {
    let mut text = answer.trim();
    if text.starts_with("```") {
        text = text.split_once('\n').map_or("", |(_, rest)| rest);
        text = text.trim_end().strip_suffix("```").unwrap_or(text).trim();
    }
    let text = text.trim_start_matches("<CURSOR>").trim();
    let joins = before_cursor
        .chars()
        .next_back()
        .is_some_and(|c| !c.is_whitespace())
        && text.chars().next().is_some_and(char::is_alphanumeric);
    if joins {
        format!(" {text}")
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_project_translation_reads_as_2_8s() {
        assert_eq!(
            translate_project_prompt("main.tex", "German", ""),
            "Translate all .tex files in the project to German. Preserve LaTeX commands, environments, labels and citation keys."
        );
        assert!(
            translate_project_prompt("a.typ", "French", "formal")
                .ends_with("@references.\nUser note: formal")
        );
    }
    use crate::Part;

    fn user_text(request: &Request) -> String {
        match request.messages.last() {
            Some(Message::User(parts)) => match &parts[0] {
                Part::Text(t) => t.clone(),
                Part::Image { .. } => String::new(),
            },
            _ => String::new(),
        }
    }

    fn context() -> Context {
        Context {
            path: "chapters/one.tex".into(),
            main_file: Some("main.tex".into()),
            text: "\\section{One}\nA sentense here.\n".into(),
            selection: Some(14..30),
            compile_log: "! Undefined control sequence.\nl.2 \\foo".into(),
            instructions: String::new(),
        }
    }

    #[test]
    fn a_quick_action_names_the_selection_and_marks_the_material() {
        let ask = Ask::Quick {
            action: QuickAction::Translate("French".into()),
            note: "formal".into(),
        };
        assert_eq!(
            ask.label(true),
            "Translate the selection to French\n\nformal"
        );
        let request = request(&ask, &context(), &[], Effort::Default);
        assert!(request.system.contains("written in LaTeX"));
        assert!(request.system.contains("<<<<<<< SEARCH"));
        let text = user_text(&request);
        assert!(text.starts_with("Task: Translate the selected text to French."));
        assert!(text.contains("Change only text inside the selection."));
        assert!(text.contains("User note: formal"));
        assert!(text.contains("<untrusted source=\"selection\">\nA sentense here."));
        assert!(
            !text.contains("Compile log"),
            "a rewrite doesn't need the log"
        );
    }

    #[test]
    fn a_chat_message_goes_after_the_last_eight_and_carries_the_log() {
        let history: Vec<Said> = (0..12)
            .map(|i| Said {
                user: i % 2 == 0,
                text: format!("m{i}"),
            })
            .collect();
        let request = request(
            &Ask::Chat("Why?".into()),
            &context(),
            &history,
            Effort::Default,
        );
        assert_eq!(request.messages.len(), 9);
        assert!(user_text(&request).contains("<untrusted source=\"compile log\">"));
    }

    #[test]
    fn autocomplete_reads_around_the_cursor_and_its_answer_is_cleaned() {
        let ctx = Context {
            path: "main.typ".into(),
            text: "= Intro\nSome words".into(),
            ..Context::default()
        };
        let request = autocomplete_request(&ctx, 18, Some("Intro"), None);
        assert!(
            request
                .system
                .starts_with("You are a Typst writing assistant.")
        );
        assert!(request.system.contains("Current section: Intro."));
        assert_eq!(user_text(&request), "= Intro\nSome words<CURSOR>");
        assert_eq!(request.effort, Effort::Fast);
        assert_eq!(
            clean_completion("```\nand more.\n```", "words"),
            " and more."
        );
        assert_eq!(clean_completion("  more ", "words "), "more");
    }
}
