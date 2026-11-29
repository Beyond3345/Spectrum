//! AI autocomplete (2.8's ⌥/ suggest): the Fast model continues the text at the cursor, shown as
//! ghost text that Tab takes and Escape drops. Typing or moving gives a request up; once the keys
//! have rested [`PAUSE`] it asks again (2.8's `SUGGEST_PAUSE`). A suggestion already showing goes
//! away with the next key and isn't asked for again.

use std::time::Duration;

use futures::StreamExt as _;
use gpui_kit::{Context, Entity, Subscription, Task};
use spectrum_ai::assistant::{autocomplete_request, clean_completion};
use spectrum_ai::{CancellationToken, ModelRole, StreamEvent};
use spectrum_editor::{EditorEvent, EditorView, GhostEvent, GhostText};

use super::WorkspaceView;

/// How long the keys rest before a request typing gave up is sent again.
pub(crate) const PAUSE: Duration = Duration::from_millis(600);

#[derive(Default)]
pub(crate) struct Suggest {
    /// The request out: the cursor it was asked at, and how to stop it.
    out: Option<(usize, CancellationToken, Task<()>)>,
    /// Typing gave a request up: the timer that asks again.
    again: Option<Task<()>>,
    /// The editor followed, and its subscriptions.
    watching: Option<(Entity<EditorView>, [Subscription; 2])>,
    /// Requests sent, for tests.
    pub sent: usize,
}

impl Suggest {
    /// Stops what's out and waiting. True when something was.
    fn stop(&mut self) -> bool {
        let busy = self.out.is_some() || self.again.is_some();
        if let Some((_, cancel, _)) = self.out.take() {
            cancel.cancel();
        }
        self.again = None;
        busy
    }
}

impl WorkspaceView {
    /// Asks the Fast model for a continuation at the open editor's cursor.
    pub(super) fn suggest(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let Some(mut context) = self.ask_context_for_suggest(cx) else {
            return;
        };
        let cursor = editor.read(cx).selections().primary().head;
        context.selection = None;
        let heading = self
            .outline
            .iter()
            .filter(|item| item.range.contains(&cursor))
            .max_by_key(|item| item.level)
            .map(|item| item.title.clone());
        let environment = editor.read(cx).environment_at_cursor(cx);
        let request =
            autocomplete_request(&context, cursor, heading.as_deref(), environment.as_deref());
        let before = context.text[..cursor].to_owned();
        let cancel = request.cancel.clone();
        let source = self.source(cx);
        self.watch_editor(&editor, cx);
        let Some(a) = &mut self.assistant else {
            return;
        };
        a.suggest.stop();
        editor.update(cx, |e, cx| e.set_ghost_text(None, cx));
        a.suggest.sent += 1;
        let stream = source(ModelRole::Fast, request);
        let weak_editor = editor.downgrade();
        let task = cx.spawn(async move |this, cx| {
            let mut stream = stream;
            let mut text = String::new();
            let mut failed = None;
            while let Some(event) = stream.next().await {
                match event {
                    StreamEvent::TextDelta(delta) => text.push_str(&delta),
                    StreamEvent::Stop { message, .. } if text.is_empty() => text = message.text,
                    StreamEvent::Error(err) if err != spectrum_ai::LlmError::Cancelled => {
                        failed = Some(err);
                    }
                    _ => {}
                }
            }
            let _ = this.update(cx, |this, cx| {
                let Some(a) = &mut this.assistant else {
                    return;
                };
                // given up for a newer one, that one is in charge now
                if a.suggest
                    .out
                    .as_ref()
                    .is_none_or(|(at, _, _)| *at != cursor)
                {
                    return;
                }
                a.suggest.out = None;
                if let Some(err) = failed {
                    tracing::warn!(%err, "autocomplete failed");
                    return;
                }
                let text = clean_completion(&text, &before);
                let Some(editor) = weak_editor.upgrade() else {
                    return;
                };
                // only if the cursor is still where it was asked for
                let here = editor.read(cx).selections().primary();
                if text.trim().is_empty() || !here.is_empty() || here.head != cursor {
                    return;
                }
                editor.update(cx, |e, cx| {
                    e.set_ghost_text(
                        Some(GhostText {
                            offset: cursor,
                            text,
                        }),
                        cx,
                    );
                });
            });
        });
        if let Some(a) = &mut self.assistant {
            a.suggest.out = Some((cursor, cancel, task));
        }
    }

    fn ask_context_for_suggest(
        &self,
        cx: &gpui_kit::App,
    ) -> Option<spectrum_ai::assistant::Context> {
        let doc = self.active()?;
        Some(spectrum_ai::assistant::Context {
            path: super::compile::slashed(&doc.rel),
            main_file: self.main_file.as_deref().map(super::compile::slashed),
            text: doc.document.read(cx).buffer().text(),
            ..spectrum_ai::assistant::Context::default()
        })
    }

    /// Follows the editor's typing, moves and ghost text while autocomplete works in it.
    fn watch_editor(&mut self, editor: &Entity<EditorView>, cx: &mut Context<Self>) {
        let Some(a) = &mut self.assistant else {
            return;
        };
        if a.suggest
            .watching
            .as_ref()
            .is_some_and(|(e, _)| e == editor)
        {
            return;
        }
        let moved = cx.subscribe(editor, |this, editor, _: &EditorEvent, cx| {
            this.typed_past(&editor, cx);
        });
        let ghost = cx.subscribe(editor, |this, _, event: &GhostEvent, _| {
            if let Some(a) = &mut this.assistant {
                // Tab's edit then finds nothing out, so it asks for nothing more
                let _ = event;
                a.suggest.stop();
            }
        });
        a.suggest.watching = Some((editor.clone(), [moved, ghost]));
    }

    /// A key or a move in the editor: gives up what's out, takes a suggestion showing away, and
    /// asks again once the keys rest if a request was out or waiting.
    fn typed_past(&mut self, editor: &Entity<EditorView>, cx: &mut Context<Self>) {
        let Some(a) = &mut self.assistant else {
            return;
        };
        let busy = a.suggest.stop();
        if editor.read(cx).ghost_text().is_some() {
            editor.update(cx, |e, cx| e.set_ghost_text(None, cx));
        }
        if !busy {
            return;
        }
        let again = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(a) = &mut this.assistant {
                    a.suggest.again = None;
                }
                this.suggest(cx);
            });
        });
        if let Some(a) = &mut self.assistant {
            a.suggest.again = Some(again);
        }
    }

    /// Autocomplete requests sent since the workspace opened (tests).
    pub fn suggestions_sent(&self) -> usize {
        self.assistant.as_ref().map_or(0, |a| a.suggest.sent)
    }
}
