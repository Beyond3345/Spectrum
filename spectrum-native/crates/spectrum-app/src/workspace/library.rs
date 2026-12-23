//! `\cite{` completion from the Zotero library (2.8's `editor/zotero.ts`, Z4): once three letters of a
//! key are typed, and Settings › Zotero's switch is on, the library is searched a moment after the last
//! letter and what it has that the project's `.bib` hasn't lists under the project's own keys. Picking
//! one puts its key in and its entry into the `.bib`; when the `.bib` has the work under another key,
//! that key takes its place.

use std::collections::HashSet;
use std::time::Duration;

use gpui_kit::{Context, Window};
use spectrum_core::UserNotice;
use spectrum_editor::{
    CompletionItem, CompletionKind, Edit, EditKind, Language, SelectionSet, Transaction,
    library_query,
};
use spectrum_i18n::research::Key as R;
use spectrum_references::{LibraryItem, Status};
use spectrum_ui::{Tone, show_notice, tr};

use super::WorkspaceView;
use crate::research::services;
use crate::runtime::spawn_tokio;

/// A moment after the last letter, so typing on doesn't ask Zotero on every one.
const QUIET: Duration = Duration::from_millis(250);
/// How many items a search lists (2.8's `searchLibrary`).
const LIMIT: usize = 20;
/// How far back the `\cite{` is looked for (the completion's own window).
const WINDOW: usize = 2000;

/// "Vaswani 2017": the first author's surname and the year, else the title cut short (2.8's `hitDetail`).
pub(super) fn item_detail(item: &LibraryItem) -> String {
    let author = item
        .authors
        .first()
        .and_then(|a| a.split(' ').next_back())
        .unwrap_or_default();
    if !author.is_empty() || !item.year.is_empty() {
        return [author, item.year.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
    }
    if item.title.chars().count() > 40 {
        format!(
            "{}…",
            item.title.chars().take(39).collect::<String>().trim()
        )
    } else {
        item.title.clone()
    }
}

/// The library's items for the list, less those whose key the project has (`own`, lower case). Matched
/// against the key, title, authors and year, as Zotero searched them; the key is what shows and goes in.
pub(super) fn library_items(
    found: &[LibraryItem],
    own: &HashSet<String>,
    from: usize,
) -> Vec<CompletionItem> {
    found
        .iter()
        .filter(|item| !item.key.is_empty() && !own.contains(&item.key.to_lowercase()))
        .map(|item| {
            let mut out = CompletionItem::new(&item.key, CompletionKind::Citation, from)
                .detail(item_detail(item));
            let filter: Vec<&str> = std::iter::once(item.key.as_str())
                .chain([item.title.as_str()])
                .chain(item.authors.iter().map(String::as_str))
                .chain([item.year.as_str()])
                .filter(|s| !s.is_empty())
                .collect();
            out.filter = Some(filter.join(" "));
            out.documentation = (!item.title.is_empty()).then(|| item.title.clone());
            out.library = Some(item.item_key.clone());
            out
        })
        .collect()
}

impl WorkspaceView {
    /// The list asked for at `offset` in editor `ix`: the library's items when the cursor is in a
    /// citation's braces with three letters typed, else none (each answer replaces the last).
    pub(super) fn library_completions(&mut self, ix: usize, offset: usize, cx: &mut Context<Self>) {
        let doc = &self.docs[ix];
        let editor = doc.editor.downgrade();
        let latex = doc.document.read(cx).language() == Some(Language::Latex);
        let buffer = doc.document.read(cx).buffer();
        let start = buffer.clip(offset.saturating_sub(WINDOW));
        let before = buffer.slice(start..offset).to_string();
        let query = library_query(&before, before.len())
            .filter(|_| latex && self.settings.zotero_completion)
            .map(|(from, typed)| (start + from, typed.to_owned()));
        let Some((from, typed)) = query else {
            self.lang.library = None;
            let _ = editor.update(cx, |e, cx| {
                e.add_library_completions(offset, Vec::new(), cx);
            });
            return;
        };
        let own: HashSet<String> = self
            .lang
            .words
            .bib
            .iter()
            .map(|b| b.key.to_lowercase())
            .collect();
        let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
        self.lang.library = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(QUIET).await;
            let zotero = services::zotero(paths.as_ref());
            let found =
                spawn_tokio(async move { zotero.search_library(&typed, LIMIT, true).await }).await;
            // Zotero closed or the key refused: nothing from the library, quietly
            let Ok(Ok(found)) = found else { return };
            let items = library_items(&found, &own, from);
            let _ = editor.update(cx, |e, cx| e.add_library_completions(offset, items, cx));
        }));
    }

    /// A library item was picked in editor `ix`: its entry goes into the `.bib`, and the key it is
    /// under there takes the place of `key` at `at` when they differ.
    pub(super) fn library_picked(
        &mut self,
        ix: usize,
        item_key: String,
        key: String,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editor = self.docs[ix].editor.downgrade();
        let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let zotero = services::zotero(paths.as_ref());
            let out =
                spawn_tokio(async move { zotero.import_refs(&root, &[item_key], &[], "").await })
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update_in(cx, |this, window, cx| {
                let result = match out {
                    Ok(resolved) => resolved.results.first().map(|r| {
                        (
                            r.status,
                            r.key.clone(),
                            r.message.clone(),
                            resolved.bib_file.clone(),
                        )
                    }),
                    Err(e) => Some((Status::Error, String::new(), e, String::new())),
                };
                match result {
                    Some((status @ (Status::Added | Status::Duplicate), new_key, _, bib))
                        if !new_key.is_empty() =>
                    {
                        if status == Status::Added {
                            let notice = UserNotice::new(
                                spectrum_core::notice_fill(
                                    spectrum_core::notices::references::Key::AddedFromZotero,
                                    &[("key", &new_key), ("bib", &bib)],
                                ),
                                "",
                            );
                            show_notice(window, cx, &notice, Tone::Success);
                            this.bib_written(vec![new_key.clone()], cx);
                        }
                        this.reload_language_words(cx);
                        if new_key != key {
                            let _ = editor.update(cx, |e, cx| swap_key(e, at, &key, &new_key, cx));
                        }
                    }
                    other => {
                        let why = other
                            .map(|(_, _, message, _)| message)
                            .filter(|m| !m.is_empty())
                            .unwrap_or_else(|| tr(cx, R::ZoteroNoEntry).into());
                        let notice = UserNotice::new(tr(cx, R::ZoteroCouldntAdd), why);
                        show_notice(window, cx, &notice, Tone::Error);
                    }
                }
            });
        })
        .detach();
    }
}

/// `key` at `at` becomes `new_key`, only where it still is, unmoved; the cursor follows when it was
/// just after it.
fn swap_key(
    editor: &mut spectrum_editor::EditorView,
    at: usize,
    key: &str,
    new_key: &str,
    cx: &mut Context<spectrum_editor::EditorView>,
) {
    let end = at + key.len();
    let buffer = editor.document().read(cx).buffer();
    if end > buffer.len() || buffer.slice(at..end) != key {
        return;
    }
    let primary = editor.selections().primary();
    let mut tx = Transaction::new(vec![Edit::new(at..end, new_key)]).with_kind(EditKind::Other);
    if primary.is_empty() && primary.head == end {
        tx = tx.with_selections(SelectionSet::cursor(at + new_key.len()));
    }
    editor.edit(tx, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, title: &str, authors: &[&str], year: &str) -> LibraryItem {
        LibraryItem {
            item_key: format!("K{key}"),
            key: key.into(),
            title: title.into(),
            authors: authors.iter().map(|a| (*a).to_owned()).collect(),
            year: year.into(),
            ..LibraryItem::default()
        }
    }

    #[test]
    fn items_say_who_and_when_and_leave_the_projects_own_out() {
        let found = [
            item(
                "vaswani2017",
                "Attention Is All You Need",
                &["Ashish Vaswani"],
                "2017",
            ),
            item("Knuth84", "The TeXbook", &["Donald Knuth"], "1984"),
            item(
                "anon",
                "A very long title that goes on well past forty characters",
                &[],
                "",
            ),
        ];
        let own: HashSet<String> = ["knuth84".to_owned()].into();
        let items = library_items(&found, &own, 6);
        let keys: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(keys, ["vaswani2017", "anon"]);
        assert_eq!(items[0].detail.as_deref(), Some("Vaswani 2017"));
        assert_eq!(
            items[0].filter.as_deref(),
            Some("vaswani2017 Attention Is All You Need Ashish Vaswani 2017")
        );
        assert_eq!(items[0].library.as_deref(), Some("Kvaswani2017"));
        assert_eq!(items[0].from, 6);
        assert_eq!(
            items[1].detail.as_deref(),
            Some("A very long title that goes on well pas…")
        );
    }
}
