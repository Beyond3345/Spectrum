//! Smart typing and snippets in the view: the keys a person types go through here (the input
//! handler's typing, Return, Backspace, Tab), and `crate::typing` and `crate::snippets` decide.

use std::ops::Range;
use std::rc::Rc;

use gpui::{App, Context, Global};
use spectrum_core::AppSettings;

use super::EditorView;
use crate::buffer::normalise;
use crate::snippets::{UserSnippet, clean_snippets, default_snippets, expand, trigger_before};
use crate::typing::{
    Typed, bracket_backspace, bracket_input, close_environment, continue_list, delete_pair,
    paired_input, wrapping,
};
use crate::{Bias, Change, Edit, EditKind, Language, Selection, SelectionSet, Transaction};

/// Settings › Editor › Typing and Settings › Snippets, as the editor reads them. Set it as a
/// global whenever settings change; until then everything but the maths preview is on, with the starter snippets.
#[derive(Clone, Debug)]
pub struct TypingSettings {
    pub continue_lists: bool,
    pub close_maths: bool,
    pub maths_preview: bool,
    pub snippets: Rc<[UserSnippet]>,
}

impl Global for TypingSettings {}

impl Default for TypingSettings {
    fn default() -> Self {
        Self {
            continue_lists: true,
            close_maths: true,
            maths_preview: false,
            snippets: default_snippets().into(),
        }
    }
}

impl TypingSettings {
    pub fn from_settings(settings: &AppSettings) -> Self {
        Self {
            continue_lists: settings.continue_lists,
            close_maths: settings.close_maths,
            maths_preview: settings.math_preview,
            snippets: clean_snippets(&settings.snippets).into(),
        }
    }

    /// The settings in force: the global, or the defaults.
    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }
}

/// A snippet being filled in: each tab stop's ranges, in Tab's order, and the one at the cursor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SnippetSession {
    pub fields: Vec<Vec<Range<usize>>>,
    pub active: usize,
}

impl SnippetSession {
    /// Typing at either edge of the field at the cursor grows it; the ones it touches make way.
    pub fn map(&mut self, changes: &[Change]) {
        for (ix, field) in self.fields.iter_mut().enumerate() {
            let (left, right) = if ix == self.active {
                (Bias::Left, Bias::Right)
            } else {
                (Bias::Right, Bias::Left)
            };
            for range in field {
                let (mut start, mut end) = (range.start, range.end);
                for change in changes {
                    start = change.map_offset(start, left);
                    end = change.map_offset(end, right);
                }
                // an empty field where the text went in: before or after it, as in Tab's order
                *range = if start > end && ix < self.active {
                    end..end
                } else {
                    start..end.max(start)
                };
            }
        }
    }
}

impl EditorView {
    pub(super) fn language(&self, cx: &App) -> Option<Language> {
        self.document.read(cx).language()
    }

    /// The single cursor smart typing works at: `None` with a selection or several cursors.
    fn lone_cursor(&self) -> Option<usize> {
        let s = self.selections.primary();
        (self.selections.len() == 1 && s.is_empty()).then_some(s.head)
    }

    /// Makes one edit per cursor; each `Typed`'s cursor is as if it were the only edit.
    fn apply_typed(&mut self, mut typed: Vec<Typed>, kind: EditKind, cx: &mut Context<Self>) {
        typed.sort_by_key(|t| t.range.start);
        let mut shift = 0isize;
        let mut cursors = Vec::with_capacity(typed.len());
        let mut edits = Vec::with_capacity(typed.len());
        for t in typed {
            cursors.push(Selection::cursor(t.cursor.saturating_add_signed(shift)));
            #[allow(clippy::cast_possible_wrap)]
            {
                shift += t.text.len() as isize - t.range.len() as isize;
            }
            edits.push(Edit::new(t.range, &t.text));
        }
        let primary = self.selections.primary_index().min(cursors.len() - 1);
        let tx = Transaction::new(edits)
            .with_selections(SelectionSet::new(cursors, primary))
            .with_kind(kind);
        self.edit_own(tx, cx);
    }

    /// What the keyboard types: [`EditorView::type_text`] with 2.8's smart typing first (paired
    /// maths delimiters, closing brackets, a bracket or `$` wrapping a selection).
    pub(crate) fn type_keys(&mut self, text: &str, cx: &mut Context<Self>) {
        let settings = TypingSettings::get(cx);
        let language = self.language(cx);
        if self.selections.iter().any(|s| !s.is_empty()) {
            if let Some((open, close)) = wrapping(language, text)
                && (open != '$' || settings.close_maths)
            {
                self.wrap_selections(open, close, cx);
                return;
            }
            self.type_text(text, cx);
            return;
        }
        if settings.close_maths
            && let Some(pos) = self.lone_cursor()
            && let Some(language) = language
            && let Some(typed) = paired_input(language, self.document.read(cx).buffer(), pos, text)
        {
            self.apply_typed(vec![typed], EditKind::Insert, cx);
            return;
        }
        let buffer = self.document.read(cx).buffer();
        let brackets: Vec<Option<(Typed, Option<usize>)>> = self
            .selections
            .iter()
            .map(|s| bracket_input(language, buffer, s.head, text, &self.closed_brackets))
            .collect();
        if brackets.iter().all(Option::is_none) {
            self.type_text(text, cx);
            return;
        }
        // each cursor for itself: one steps over its closer where another only types the letter
        let brackets: Vec<(Typed, Option<usize>)> = brackets
            .into_iter()
            .zip(&self.selections)
            .map(|(typed, s)| {
                typed.unwrap_or_else(|| (Typed::insert(s.head, text.to_owned(), text.len()), None))
            })
            .collect();
        // where the closers land once every earlier cursor's pair is in
        let mut shift = 0;
        let mut added = Vec::new();
        for (typed, closer) in &brackets {
            if let Some(at) = closer {
                added.push(at + shift);
            }
            shift += typed.text.len();
        }
        let typed = brackets.into_iter().map(|(t, _)| t).collect();
        self.apply_typed(typed, EditKind::Insert, cx);
        self.closed_brackets.extend(added);
    }

    /// Each selection between `open` and `close`, still selected.
    fn wrap_selections(&mut self, open: char, close: char, cx: &mut Context<Self>) {
        let (o, c) = (open.len_utf8(), close.len_utf8());
        let mut edits = Vec::new();
        let mut selections = Vec::new();
        let mut shift = 0;
        for s in &self.selections {
            edits.push(Edit::new(s.start()..s.start(), &open.to_string()));
            edits.push(Edit::new(s.end()..s.end(), &close.to_string()));
            let (anchor, head) = (s.anchor + shift + o, s.head + shift + o);
            selections.push(Selection::new(anchor, head));
            shift += o + c;
        }
        let tx = Transaction::new(edits)
            .with_selections(SelectionSet::new(
                selections,
                self.selections.primary_index(),
            ))
            .with_kind(EditKind::Other);
        self.edit_own(tx, cx);
    }

    /// Return: carries a list on, else a line break that keeps the indent.
    pub(crate) fn smart_newline(&mut self, cx: &mut Context<Self>) -> bool {
        let settings = TypingSettings::get(cx);
        let Some(pos) = self.lone_cursor() else {
            return false;
        };
        let Some(language) = self.language(cx) else {
            return false;
        };
        // after \begin{…} the matching \end{…}, whatever the setting, as 2.8
        if language == Language::Latex
            && let Some(typed) = close_environment(self.document.read(cx).buffer(), pos)
        {
            self.apply_typed(vec![typed], EditKind::Other, cx);
            return true;
        }
        // Markdown's lists carried on whatever the setting, as `CodeMirror`'s Markdown mode did
        if !settings.continue_lists && language != Language::Markdown {
            return false;
        }
        let Some(typed) = continue_list(language, self.document.read(cx).buffer(), pos) else {
            return false;
        };
        self.apply_typed(vec![typed], EditKind::Other, cx);
        true
    }

    /// Backspace in an empty pair: `$|$`, `\(|\)`, `\left(|\right)`, `(|)`.
    pub(crate) fn smart_backspace(&mut self, cx: &mut Context<Self>) -> bool {
        let settings = TypingSettings::get(cx);
        let language = self.language(cx);
        let buffer = self.document.read(cx).buffer();
        if settings.close_maths
            && let (Some(pos), Some(language)) = (self.lone_cursor(), language)
            && let Some(typed) = delete_pair(language, buffer, pos)
        {
            self.apply_typed(vec![typed], EditKind::DeleteBackward, cx);
            return true;
        }
        if self.selections.iter().any(|s| !s.is_empty()) {
            return false;
        }
        let pairs: Option<Vec<Typed>> = self
            .selections
            .iter()
            .map(|s| bracket_backspace(language, buffer, s.head))
            .collect();
        match pairs {
            Some(pairs) => {
                self.apply_typed(pairs, EditKind::DeleteBackward, cx);
                true
            }
            None => false,
        }
    }

    /// Tab: the next field of the snippet being filled in, else a snippet whose trigger is
    /// before the cursor.
    pub(crate) fn snippet_tab(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        if let Some(session) = &self.snippet {
            let head = self.selections.primary().head;
            let inside = session.fields[session.active]
                .iter()
                .any(|r| r.start <= head && head <= r.end);
            if inside {
                let next = if forward {
                    session.active + 1
                } else {
                    session.active.saturating_sub(1)
                };
                if next < session.fields.len() {
                    self.select_field(next, cx);
                }
                return true;
            }
            self.snippet = None;
        }
        if !forward {
            return false;
        }
        let Some(pos) = self.lone_cursor() else {
            return false;
        };
        let Some(language) = self.language(cx) else {
            return false;
        };
        let settings = TypingSettings::get(cx);
        let buffer = self.document.read(cx).buffer();
        let line = buffer.line_range(buffer.offset_to_point(pos).line);
        let before = buffer.slice(line.start..pos).to_string();
        let Some(snippet) = trigger_before(&before, language, &settings.snippets) else {
            return false;
        };
        let start = pos - snippet.trigger.len();
        let snippet = snippet.clone();
        self.insert_snippet(&snippet, start..pos, cx)
    }

    /// Puts a snippet in place of `range` at its line's indent, its first field selected.
    /// The Insert menu uses this too.
    pub fn insert_snippet(
        &mut self,
        snippet: &UserSnippet,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.insert_snippet_body(&snippet.body, range, cx)
    }

    /// A body with tab stops put in place of `range`, laid out at its line's indent. `false`
    /// when the body doesn't read.
    pub(crate) fn insert_snippet_body(
        &mut self,
        body: &str,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> bool {
        let buffer = self.document.read(cx).buffer();
        let line = buffer.slice(buffer.line_range(buffer.offset_to_point(range.start).line));
        let indent: String = line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        // the fields are offsets, so the body is read as it will stand in the text
        let Ok(expansion) = expand(&normalise(body), &indent) else {
            return false;
        };
        let start = range.start;
        self.edit_own(Transaction::replace(range, &expansion.text), cx);
        self.document.update(cx, |d, _| d.break_undo_group());
        let fields: Vec<Vec<Range<usize>>> = expansion
            .fields
            .into_iter()
            .map(|ranges| {
                ranges
                    .into_iter()
                    .map(|r| r.start + start..r.end + start)
                    .collect()
            })
            .collect();
        if !fields.is_empty() {
            self.snippet = Some(SnippetSession { fields, active: 0 });
            self.select_field(0, cx);
        }
        true
    }

    /// Selects every range of a field; reaching the last one ends the snippet.
    fn select_field(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(session) = &mut self.snippet else {
            return;
        };
        session.active = index;
        let ranges = session.fields[index].clone();
        if index + 1 >= session.fields.len() {
            self.snippet = None;
        }
        let selections = ranges
            .iter()
            .map(|r| Selection::new(r.start, r.end))
            .collect();
        self.set_selections(SelectionSet::new(selections, 0), cx);
    }

    /// The snippet's fields, for the element to tint while it is filled in.
    pub(crate) fn snippet_fields(&self) -> impl Iterator<Item = &Range<usize>> {
        self.snippet.iter().flat_map(|s| s.fields.iter().flatten())
    }
}
