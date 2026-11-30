//! The Assistant's review keys acting on the changes in the editor (AX3): J and K move between them
//! (on to the next file with changes when this one has none left that way), A accepts, R rejects,
//! E accepts and selects the new text to edit it there, Escape gives the editor focus back.

use std::path::PathBuf;

use gpui_kit::{Context, Entity, Focusable as _, Window};
use spectrum_editor::{EditorView, HunkEvent, Selection, SelectionSet};

use super::super::WorkspaceView;
use crate::assistant::ReviewKey;

impl WorkspaceView {
    pub(super) fn assistant_review(
        &mut self,
        key: ReviewKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.active().map(|d| d.editor.clone()) else {
            return;
        };
        if key == ReviewKey::Close {
            window.focus(&editor.focus_handle(cx), cx);
            return;
        }
        let here = !editor.read(cx).hunk_blocks().is_empty();
        let moved = match key {
            ReviewKey::Next | ReviewKey::Previous if here => {
                editor.update(cx, |e, cx| e.step_hunk(key == ReviewKey::Next, cx))
            }
            ReviewKey::Accept | ReviewKey::Reject | ReviewKey::Edit if here => {
                self.press_review(&editor, key, cx);
                true
            }
            _ => false,
        };
        // nothing this way in this file: the next file with changes, as 2.8's J went on past the last
        if !moved
            && matches!(key, ReviewKey::Next | ReviewKey::Previous)
            && let Some(rel) = self.other_file_with_changes()
        {
            self.open(&rel, window, cx);
        }
        self.sync_review_count(cx);
    }

    fn press_review(
        &mut self,
        editor: &Entity<EditorView>,
        key: ReviewKey,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = editor.read(cx).hunk_at_cursor(cx) else {
            return;
        };
        let event = if key == ReviewKey::Reject {
            HunkEvent::Reject(id)
        } else {
            HunkEvent::Accept(id)
        };
        if key == ReviewKey::Edit
            && let Some(a) = &mut self.assistant
        {
            a.edit_after.insert(id);
        }
        editor.update(cx, |e, cx| e.press_hunk(event, cx));
    }

    fn other_file_with_changes(&self) -> Option<PathBuf> {
        let a = self.assistant.as_ref()?;
        let here = self.open_file.as_deref();
        let mut files: Vec<&PathBuf> = a
            .offered
            .values()
            .map(|o| &o.rel)
            .filter(|rel| Some(rel.as_path()) != here)
            .collect();
        files.sort();
        files.first().map(|rel| (*rel).clone())
    }

    /// The review bar shows while changes are offered, with their count.
    pub(super) fn sync_review_count(&self, cx: &mut Context<Self>) {
        if let Some(a) = &self.assistant {
            let n = a.offered.len();
            a.panel.update(cx, |p, cx| p.set_changes(n, cx));
        }
    }

    /// After E's Accept: the new text selected in the editor, which takes focus, to edit it there.
    pub(super) fn select_applied(
        editor: &Entity<EditorView>,
        start: usize,
        len: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        editor.update(cx, |e, cx| {
            e.set_selections(
                SelectionSet::new(vec![Selection::new(start, start + len)], 0),
                cx,
            );
        });
        window.focus(&editor.focus_handle(cx), cx);
    }
}
