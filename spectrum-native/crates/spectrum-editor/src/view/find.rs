// the `_task` is held to keep the search running; assigning another cancels it
#![allow(clippy::used_underscore_binding)]

//! Find and replace in the view: ⌘F opens the bar (with the selection as the query), the matches
//! are found off the UI thread and drawn, ⌘G / F3 walk them, Replace takes the current one and
//! All replaces every match as one undo step.

use std::ops::Range;

use gpui::{AppContext as _, Context, Entity, Focusable, Subscription, Task, Window};

use super::EditorView;
use super::find_bar::{FindBar, FindEvent, FindStatus};
use crate::{Edit, Matcher, SearchQuery, Selection, Transaction};

#[derive(Default)]
pub(crate) struct Find {
    pub bar: Option<Entity<FindBar>>,
    query: SearchQuery,
    matcher: Option<Matcher>,
    error: Option<String>,
    /// The buffer version the matches were found in.
    version: Option<u64>,
    /// How many Replace all replaced, and the buffer version it left.
    replaced: Option<(usize, u64)>,
    _task: Option<Task<()>>,
    _subscription: Option<Subscription>,
}

impl EditorView {
    /// ⌘F: opens the find bar, or focuses it, with a one-line selection as the query.
    pub fn deploy_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let primary = self.selections.primary();
        let selected = self
            .document
            .read(cx)
            .buffer()
            .slice(primary.range())
            .to_string();
        let query = (!selected.is_empty() && !selected.contains('\n')).then_some(selected);
        if let Some(bar) = self.find.bar.clone() {
            bar.update(cx, |bar, cx| bar.focus_find(query.as_deref(), window, cx));
            return;
        }
        let bar = cx.new(|cx| FindBar::new(query.as_deref().unwrap_or(""), window, cx));
        self.find._subscription = Some(cx.subscribe_in(&bar, window, Self::on_find_event));
        bar.update(cx, |bar, cx| bar.focus_find(None, window, cx));
        let query = bar.read(cx).query(cx);
        self.find.bar = Some(bar);
        self.set_search_query(query, cx);
        cx.notify();
    }

    fn on_find_event(
        &mut self,
        _: &Entity<FindBar>,
        event: &FindEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            FindEvent::Query(query) => self.set_search_query(query.clone(), cx),
            FindEvent::Next => self.find_next(true, cx),
            FindEvent::Previous => self.find_next(false, cx),
            FindEvent::Replace(text) => self.replace_next(text, cx),
            FindEvent::ReplaceAll(text) => {
                self.replace_all(text, cx);
            }
            FindEvent::Close => self.close_find(window, cx),
        }
    }

    /// Closes the bar, takes the matches away and gives the text the focus back.
    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find = Find::default();
        self.set_search_matches(Vec::new(), None, cx);
        window.focus(&self.focus_handle(cx), cx);
    }

    /// Whether the matches shown are those of this version of the text.
    pub(super) fn found_in(&self, version: u64) -> bool {
        self.find.version == Some(version)
    }

    pub fn is_finding(&self) -> bool {
        self.find.bar.is_some()
    }

    /// Searches for `query` (an empty one clears the matches).
    pub fn set_search_query(&mut self, query: SearchQuery, cx: &mut Context<Self>) {
        self.find.query = query;
        self.find.replaced = None;
        match self.find.query.matcher() {
            None => {
                self.find.matcher = None;
                self.find.error = None;
            }
            Some(Ok(matcher)) => {
                self.find.matcher = Some(matcher);
                self.find.error = None;
            }
            Some(Err(error)) => {
                self.find.matcher = None;
                self.find.error = Some(error.to_string());
            }
        }
        self.find.version = None;
        self.search_again(cx);
    }

    /// Finds the matches again on the background executor; the result is dropped if the text
    /// changed meanwhile (that change searches again).
    pub(crate) fn search_again(&mut self, cx: &mut Context<Self>) {
        let Some(matcher) = self.find.matcher.clone() else {
            self.find._task = None;
            self.decorations.search_matches.clear();
            self.decorations.active_match = None;
            self.push_find_status(cx);
            cx.notify();
            return;
        };
        let buffer = self.document.read(cx).buffer();
        let (rope, version) = (buffer.rope().clone(), buffer.version());
        let found = cx.background_spawn(async move { matcher.find_all(&rope.to_string()) });
        self.find._task = Some(cx.spawn(async move |this, cx| {
            let ranges = found.await;
            let _ = this.update(cx, |this, cx| {
                if this.document.read(cx).buffer().version() == version {
                    this.take_matches(ranges, version, cx);
                }
            });
        }));
    }

    fn take_matches(&mut self, matches: Vec<Range<usize>>, version: u64, cx: &mut Context<Self>) {
        let primary = self.selections.primary().range();
        self.decorations.active_match = matches.iter().position(|m| *m == primary);
        self.decorations.search_matches = matches;
        self.find.version = Some(version);
        self.push_find_status(cx);
        cx.notify();
    }

    /// The matches as of now: found again here, at once, when the text moved on since.
    fn current_matches(&mut self, cx: &mut Context<Self>) -> Option<Matcher> {
        let matcher = self.find.matcher.clone()?;
        let buffer = self.document.read(cx).buffer();
        let version = buffer.version();
        if self.find.version != Some(version) {
            let ranges = matcher.find_all(&buffer.text());
            self.find._task = None;
            self.take_matches(ranges, version, cx);
        }
        Some(matcher)
    }

    fn push_find_status(&self, cx: &mut Context<Self>) {
        let Some(bar) = self.find.bar.clone() else {
            return;
        };
        let status = FindStatus {
            total: self.decorations.search_matches.len(),
            active: self.decorations.active_match,
            error: self.find.error.clone(),
            replaced: self
                .find
                .replaced
                .filter(|(_, version)| *version == self.document.read(cx).buffer().version())
                .map(|(count, _)| count),
        };
        // the bar may be what sent the event this answers; tell it after
        cx.defer(move |cx| bar.update(cx, |bar, cx| bar.set_status(status, cx)));
    }

    /// Selects the next match after the selection (or the one before it), round the end.
    pub fn find_next(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.current_matches(cx).is_none() {
            return;
        }
        let matches = &self.decorations.search_matches;
        if matches.is_empty() {
            return;
        }
        let primary = self.selections.primary();
        let at = if forward {
            let from = if primary.is_empty() {
                primary.head
            } else {
                primary.end()
            };
            // a place (`^`) the cursor is at is behind it
            let next =
                matches.partition_point(|m| m.start < from || (m.is_empty() && m.start == from));
            if next == matches.len() { 0 } else { next }
        } else {
            let to = primary.start();
            matches
                .partition_point(|m| m.end <= to && m.start < to)
                .checked_sub(1)
                .unwrap_or(matches.len() - 1)
        };
        let found = matches[at].clone();
        self.decorations.active_match = Some(at);
        self.find.replaced = None;
        self.set_selections(Selection::new(found.start, found.end).into(), cx);
        self.push_find_status(cx);
    }

    /// Replaces the selected match and selects the next; with no match selected, selects the
    /// next first, as 2.8 did.
    pub fn replace_next(&mut self, replacement: &str, cx: &mut Context<Self>) {
        let Some(matcher) = self.current_matches(cx) else {
            return;
        };
        let primary = self.selections.primary().range();
        if !self.decorations.search_matches.contains(&primary) {
            self.find_next(true, cx);
            return;
        }
        let text = self.document.read(cx).buffer().text();
        let with = matcher.replacement(&text, primary.clone(), replacement);
        self.edit_own(Transaction::replace(primary, &with), cx);
        self.document.update(cx, |d, _| d.break_undo_group());
        self.find_next(true, cx);
    }

    /// Replaces every match as one undo step. Returns how many.
    pub fn replace_all(&mut self, replacement: &str, cx: &mut Context<Self>) -> usize {
        let Some(matcher) = self.current_matches(cx) else {
            return 0;
        };
        let text = self.document.read(cx).buffer().text();
        let edits: Vec<Edit> = self
            .decorations
            .search_matches
            .iter()
            .map(|m| {
                Edit::new(
                    m.clone(),
                    &matcher.replacement(&text, m.clone(), replacement),
                )
            })
            .collect();
        let count = edits.len();
        if count > 0 {
            self.document.update(cx, |d, _| d.break_undo_group());
            self.edit_own(Transaction::new(edits), cx);
            self.document.update(cx, |d, _| d.break_undo_group());
        }
        self.find.replaced = Some((count, self.document.read(cx).buffer().version()));
        self.push_find_status(cx);
        count
    }
}
