// the `_task` is held to keep the scan waiting; assigning another cancels it
#![allow(clippy::used_underscore_binding)]

//! To-dos in the text: words a to-do was added on, washed in its colour until it is ticked off
//! (2.8's `todoHighlights.ts`), and the `TODO` / `\todo` forms the file leaves for later, washed
//! in the To-dos tab's colour. Also the LaTeX environment at the cursor, for the status line.

use std::ops::Range;
use std::time::Duration;

use gpui::{Context, Task};

use super::EditorView;
use crate::tex_context::tex_context;
use crate::{Bias, Change, Language, todos};

/// The forms are found again this long after typing stops.
const TODOS_DELAY: Duration = Duration::from_millis(300);

/// Why a to-do's words are no longer highlighted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TodoGone {
    /// The person deleted them here.
    Removed,
    /// Another change (a pull, an agent, a reload) altered them and they are nowhere else.
    Changed,
}

/// A to-do's words in this file, in its colour (an index into the 11 hues of the Spectrum
/// wheel, as 2.8's `TODO_HUES`), with its text for the tooltip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TodoMark {
    pub id: String,
    pub range: Range<usize>,
    pub hue: usize,
    pub title: String,
    pub words: String,
    pub gone: Option<TodoGone>,
}

#[derive(Default)]
pub(crate) struct TodoState {
    pub marks: Vec<TodoMark>,
    /// The `TODO` and `\todo` forms: the marker word or command.
    pub forms: Vec<Range<usize>>,
    _task: Option<Task<()>>,
}

/// The words where they were if they are still there, else the nearest place they are; `None`
/// when they are nowhere (no other words are taken for them).
// ponytail: a scan of the file per changed mark, as 2.8; an index if files grow to megabytes
fn find_words(text: &str, words: &str, near: usize) -> Option<Range<usize>> {
    if words.is_empty() {
        return None;
    }
    if text.get(near..).is_some_and(|rest| rest.starts_with(words)) {
        return Some(near..near + words.len());
    }
    text.match_indices(words)
        .map(|(at, _)| at)
        .min_by_key(|at| at.abs_diff(near))
        .map(|at| at..at + words.len())
}

impl EditorView {
    /// The open file's to-do highlights; replaces the ones there. Their ranges follow edits:
    /// typing just before or after one leaves it, typing inside widens it.
    pub fn set_todo_marks(&mut self, marks: Vec<TodoMark>, cx: &mut Context<Self>) {
        self.todos.marks = marks;
        cx.notify();
    }

    /// The highlights as they are now, for the To-dos list to write back moved ranges.
    pub fn todo_marks(&self) -> &[TodoMark] {
        &self.todos.marks
    }

    pub(crate) fn todo_forms(&self) -> &[Range<usize>] {
        &self.todos.forms
    }

    /// Moves the highlights through changes. `by_person`: typing, deleting, undo in a view;
    /// otherwise a program changed the text and changed words are looked for again.
    pub(crate) fn follow_todo_marks(
        &mut self,
        changes: &[Change],
        by_person: bool,
        cx: &mut Context<Self>,
    ) {
        if self.todos.marks.is_empty() {
            return;
        }
        let map = |offset: usize, bias: Bias| {
            changes
                .iter()
                .fold(offset, |at, change| change.map_offset(at, bias))
        };
        let buffer = self.document.read(cx).buffer();
        let text = buffer.text();
        let inserted = changes.iter().map(|c| c.inserted.len()).max().unwrap_or(0);
        for mark in &mut self.todos.marks {
            if mark.gone.is_some() {
                let at = map(mark.range.start, Bias::Left);
                // an edit that brought the words back (Undo) brings the highlight back
                match (inserted >= mark.words.len())
                    .then(|| find_words(&text, &mark.words, at))
                    .flatten()
                {
                    Some(found) => {
                        mark.range = found;
                        mark.gone = None;
                    }
                    None => mark.range = at..at,
                }
                continue;
            }
            let from = map(mark.range.start, Bias::Right);
            let to = map(mark.range.end, Bias::Left).max(from);
            let words = &text[from..to];
            if words == mark.words {
                mark.range = from..to;
            } else if by_person {
                if to > from {
                    words.clone_into(&mut mark.words);
                    mark.range = from..to;
                } else {
                    mark.range = from..from;
                    mark.gone = Some(TodoGone::Removed);
                }
            } else if let Some(found) = find_words(&text, &mark.words, from) {
                mark.range = found;
            } else {
                mark.range = from..from;
                mark.gone = Some(TodoGone::Changed);
            }
        }
    }

    /// Finds the `TODO` forms again once typing stops.
    pub(crate) fn rescan_todos(&mut self, cx: &mut Context<Self>) {
        let settle = cx.background_executor().timer(TODOS_DELAY);
        self.todos._task = Some(cx.spawn(async move |this, cx| {
            settle.await;
            let _ = this.update(cx, |this, cx| {
                // ponytail: 3 ms at 20,000 lines on the UI thread, once edits settle
                let document = this.document.read(cx);
                let forms = document.language().map_or_else(Vec::new, |language| {
                    todos(language, document.buffer())
                        .into_iter()
                        .map(|t| {
                            let command = !t.kind.chars().all(|c| c.is_ascii_uppercase());
                            t.offset..t.offset + t.kind.len() + usize::from(command)
                        })
                        .collect()
                });
                if forms != this.todos.forms {
                    this.todos.forms = forms;
                    cx.notify();
                }
            });
        }));
    }

    /// The innermost LaTeX environment open at the primary cursor (`align*`, `itemize`), for
    /// the status line. Scans the file to the cursor: call it when the cursor settles.
    pub fn environment_at_cursor(&self, cx: &gpui::App) -> Option<String> {
        let document = self.document.read(cx);
        if document.language() != Some(Language::Latex) {
            return None;
        }
        let text = document.buffer().text();
        tex_context(&text, self.selections.primary().head)
            .open_envs
            .pop()
    }
}

#[cfg(test)]
mod tests {
    use super::find_words;

    #[test]
    fn words_are_found_where_they_were_or_nearest() {
        let text = "result one, result two";
        assert_eq!(find_words(text, "result", 12), Some(12..18));
        assert_eq!(find_words(text, "result", 10), Some(12..18));
        assert_eq!(find_words(text, "result", 2), Some(0..6));
        assert_eq!(find_words(text, "gone", 2), None);
    }
}
