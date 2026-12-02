//! Rename (F2): a label, citation key or command renamed across the project, `.bib` included,
//! by the language server. A sheet takes the new name; open files change as one undo step each,
//! closed files are written atomically, and if one write fails the ones already written are put
//! back. A "Before rename" checkpoint is saved first. A notice says how many places in how many files changed.

use super::WorkspaceView;
use super::lsp_items::{apply_text_edits, editor_edits, position, workspace_changes};
use crate::runtime::spawn_tokio;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Styled as _,
    Subscription, Window, div, px,
};
use spectrum_editor::{EditKind, Transaction};
use spectrum_lsp::lsp_types::{TextEdit, Uri};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::editor::Key as T;
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{PillButton, Tone, sheet, sheet_actions, show_notice, tr, tr_fill};
use std::path::PathBuf;

pub(super) struct RenameSheet {
    rel: PathBuf,
    offset: usize,
    old: String,
    input: Entity<InputState>,
    busy: bool,
    error: Option<String>,
    _subscription: Subscription,
}

/// What the server asked to change in one closed file: its new text, and its old to put back.
struct Written {
    abs: PathBuf,
    old: String,
}

/// Writes every closed file's new text; on a failure, puts back the ones written and says why.
fn write_all(changes: Vec<(PathBuf, Vec<TextEdit>)>) -> Result<usize, String> {
    let mut written: Vec<Written> = Vec::new();
    let undo = |written: &[Written]| {
        for w in written {
            let _ = spectrum_core::write_atomic(&w.abs, w.old.as_bytes());
        }
    };
    for (abs, edits) in changes {
        let old = match std::fs::read_to_string(&abs) {
            Ok(old) => old,
            Err(err) => {
                undo(&written);
                return Err(format!("{}: {err}", abs.display()));
            }
        };
        let new = apply_text_edits(&old, &edits);
        if let Err(err) = spectrum_core::write_atomic(&abs, new.as_bytes()) {
            undo(&written);
            return Err(format!("{}: {err}", abs.display()));
        }
        written.push(Written { abs, old });
    }
    Ok(written.len())
}

impl WorkspaceView {
    pub(super) fn start_rename(
        &mut self,
        ix: usize,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.doc_server(ix).is_none() {
            self.missing_server_notice(
                ix,
                spectrum_ui::i18n::editor::Key::RenameSymbol,
                window,
                cx,
            );
            return;
        }
        let buffer = self.docs[ix].document.read(cx).buffer();
        let word = super::language::word_at(buffer, offset);
        let old = word.trim_start_matches('\\').to_owned();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(old.clone()));
        input.update(cx, |i, cx| i.focus(window, cx));
        let subscription =
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.finish_rename(window, cx);
                }
            });
        self.lang.rename = Some(RenameSheet {
            rel: self.docs[ix].rel.clone(),
            offset,
            old,
            input,
            busy: false,
            error: None,
            _subscription: subscription,
        });
        cx.notify();
    }

    fn cancel_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.lang.rename.take()
            && let Some(ix) = self.doc_index(&sheet.rel)
        {
            let focus = gpui_kit::Focusable::focus_handle(self.docs[ix].editor.read(cx), cx);
            focus.focus(window, cx);
        }
        cx.notify();
    }

    fn finish_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = &mut self.lang.rename else {
            return;
        };
        let name = sheet
            .input
            .read(cx)
            .value()
            .trim()
            .trim_start_matches('\\')
            .to_owned();
        if sheet.busy || name.is_empty() || name == sheet.old {
            if name == sheet.old {
                self.cancel_rename(window, cx);
            }
            return;
        }
        let (rel, offset) = (sheet.rel.clone(), sheet.offset);
        let label = tr_fill(
            cx,
            T::RenameCheckpoint,
            &[("old", &sheet.old), ("name", &name)],
        );
        sheet.busy = true;
        let Some(ix) = self.doc_index(&rel) else {
            return;
        };
        let Some((server, uri, _)) = self.doc_server(ix) else {
            return;
        };
        let server = server.clone();
        let at = position(self.docs[ix].document.read(cx).buffer(), offset);
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let answer = spawn_tokio(async move { server.rename(&uri, at, &name).await }).await;
            let _ = this.update_in(cx, |this, window, cx| match answer {
                Ok(Ok(Some(edit))) => {
                    this.apply_rename(workspace_changes(edit), label, window, cx);
                }
                Ok(Ok(None)) => this.rename_failed(tr(cx, T::NothingToRename).into(), cx),
                Ok(Err(err)) => this.rename_failed(err.to_string(), cx),
                Err(err) => this.rename_failed(err.to_string(), cx),
            });
        })
        .detach();
    }

    fn rename_failed(&mut self, error: String, cx: &mut Context<Self>) {
        if let Some(sheet) = &mut self.lang.rename {
            sheet.busy = false;
            sheet.error = Some(error);
        }
        cx.notify();
    }

    /// Saves the open files and a "Before rename" checkpoint (2.8 renamed nothing without it),
    /// then writes the closed files and edits the open ones.
    fn apply_rename(
        &mut self,
        changes: Vec<(Uri, Vec<TextEdit>)>,
        label: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let places: usize = changes.iter().map(|(_, e)| e.len()).sum();
        let mut open = Vec::new();
        let mut closed = Vec::new();
        for (uri, edits) in changes {
            let Some(rel) = self.rel_of_uri(&uri) else {
                continue;
            };
            match self.doc_index(&rel) {
                Some(ix) => open.push((ix, edits)),
                None => closed.push((self.root.join(&rel), edits)),
            }
        }
        let files = open.len() + closed.len();
        let saved = self.save_all(window, cx);
        let root = self.root.clone();
        let locale = spectrum_ui::locale(cx);
        cx.spawn_in(window, async move |this, cx| {
            saved.await;
            let written = cx
                .background_executor()
                .spawn(async move {
                    spectrum_git::history::create(
                        &root,
                        &label,
                        spectrum_git::history::Reason::Manual,
                    )
                    .map_err(|e| {
                        spectrum_ui::i18n::Message::fill(
                            T::RenameCheckpointFailed,
                            locale,
                            &[("error", &e)],
                        )
                    })?;
                    write_all(closed)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Err(err) = written {
                    this.rename_failed(tr_fill(cx, T::NothingRenamed, &[("error", &err)]), cx);
                    return;
                }
                // the closed files are safely written: the open ones change in the editor
                for (ix, edits) in open {
                    let editor = this.docs[ix].editor.clone();
                    editor.update(cx, |editor, cx| {
                        let edits = editor_edits(editor.document().read(cx).buffer(), &edits);
                        let selections = editor.selections().clone();
                        editor.edit(
                            Transaction::new(edits)
                                .with_selections(selections)
                                .with_kind(EditKind::Other),
                            cx,
                        );
                    });
                }
                this.cancel_rename(window, cx);
                // ⇧F12's list named the old name on lines that have moved
                this.usages = None;
                let detail = match (places, files) {
                    (1, 1) => tr(cx, T::RenamedOnePlace).to_owned(),
                    (_, 1) => tr_fill(cx, T::RenamedPlacesOneFile, &[("places", &places)]),
                    _ => tr_fill(
                        cx,
                        T::RenamedPlacesFiles,
                        &[("places", &places), ("files", &files)],
                    ),
                };
                let notice = spectrum_core::UserNotice::new(tr(cx, T::Renamed), detail);
                show_notice(window, cx, &notice, Tone::Success);
                this.reload_language_words(cx);
            });
        })
        .detach();
    }

    /// The sheet over the workspace while a rename is asked for.
    pub(super) fn rename_sheet(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sheet_state = self.lang.rename.as_ref()?;
        let this = cx.entity().downgrade();
        let dismiss = move |window: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| this.cancel_rename(window, cx));
            }
        };
        let body = div()
            .child(
                div()
                    .px(px(20.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_secondary)
                            .child(tr_fill(cx, T::RenameExplain, &[("name", &sheet_state.old)])),
                    )
                    .child(Input::new(&sheet_state.input))
                    .children(
                        sheet_state
                            .error
                            .clone()
                            .map(|e| div().text_size(px(12.)).text_color(theme.red).child(e)),
                    ),
            )
            .child(sheet_actions([
                PillButton::secondary("rename-cancel", tr(cx, spectrum_ui::i18n::ui::Key::Cancel))
                    .on_click(cx.listener(|this, _, window, cx| this.cancel_rename(window, cx)))
                    .into_any_element(),
                PillButton::primary("rename-ok", tr(cx, T::RenameSymbol))
                    .disabled(sheet_state.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.finish_rename(window, cx)))
                    .into_any_element(),
            ]));
        Some(
            sheet(
                "rename-sheet",
                theme,
                420.,
                tr(cx, T::RenameSymbol),
                dismiss,
                body,
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_write_puts_back_what_was_written() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.tex");
        std::fs::write(&a, "\\label{old}\r\n").unwrap();
        let edit = |line, from, to| TextEdit {
            range: spectrum_lsp::lsp_types::Range {
                start: spectrum_lsp::lsp_types::Position {
                    line,
                    character: from,
                },
                end: spectrum_lsp::lsp_types::Position {
                    line,
                    character: to,
                },
            },
            new_text: "new".into(),
        };
        // the second file isn't there: the first goes back
        let missing = dir.path().join("gone.tex");
        let result = write_all(vec![(a.clone(), vec![edit(0, 7, 10)]), (missing, vec![])]);
        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "\\label{old}\r\n");
        assert_eq!(write_all(vec![(a.clone(), vec![edit(0, 7, 10)])]), Ok(1));
        // CRLF stays CRLF
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "\\label{new}\r\n");
    }
}
