//! The changes tray and its review's writes: the open changes against the files as they are now, a hunk's
//! settled change handed to the workspace to write after the sitting's checkpoint, Apply all and Reject all.

use gpui_kit::{App, AppContext as _, Context, Window};

use super::hunks::Sitting;
use super::panel::{AgentPanel, AgentPanelEvent, ApplyRequest, Write};
use super::thread::{self, ChangeStatus, CheckpointMark, Meta};
use super::tray::{self, TrayChange};

impl AgentPanel {
    /// The open changes against the files as they are now: open files' text, else read off the UI thread.
    /// Deferred, as the workspace that asks may still be being updated and the open files are read from it.
    pub fn refresh_tray(&mut self, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = this.update(cx, Self::read_tray);
        });
    }

    fn read_tray(&mut self, cx: &mut Context<Self>) {
        let open = thread::open_changes(&self.thread.messages);
        let texts = (self.context)(cx).open_texts(cx);
        let root = self.root.clone();
        self.tray_task = cx.spawn(async move |this, cx| {
            let changes = cx
                .background_spawn(async move {
                    open.into_iter()
                        .map(|c| {
                            let current = texts.get(&c.path).cloned().or_else(|| {
                                std::fs::read(root.join(&c.path))
                                    .ok()
                                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                            });
                            TrayChange {
                                kind: tray::kind_of(c.original.as_deref(), c.deleted),
                                original: c
                                    .original
                                    .or_else(|| current.clone())
                                    .unwrap_or_default(),
                                proposed: if c.deleted { String::new() } else { c.proposed },
                                current,
                                path: c.path,
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let changes = tray::ordered(changes);
                if this.tray != changes
                    && let Some(compare) = &mut this.compare
                {
                    compare.stale = true;
                }
                this.tray = changes;
                if let Some(review) = &mut this.review {
                    review.sync(&this.tray);
                }
                let wanted = std::mem::take(&mut this.review_on_read);
                if this.tray.is_empty() {
                    this.review = None;
                } else if wanted {
                    this.sitting = Sitting::default();
                    this.review = Some(super::review::ReviewState::new(&this.tray, cx));
                }
                cx.emit(AgentPanelEvent::Changed);
                cx.notify();
            });
        });
    }

    /// The Assistant's suggested edits to review here (A4, 2.8's Review diff): a thread of their own holding them as
    /// a proposal, `(path, file now, proposed)` each, whose review opens once the tray is read. They are applied,
    /// rejected or edited as the agent's own are, after the sitting's checkpoint. `false` while a turn runs.
    pub fn review_offered(
        &mut self,
        changes: Vec<(String, String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.running.is_some() || changes.is_empty() {
            return false;
        }
        self.new_thread(cx);
        let names: Vec<&str> = changes
            .iter()
            .map(|(p, _, _)| p.rsplit('/').next().unwrap_or(p))
            .collect();
        let ask = format!("Review the Assistant’s changes to {}.", names.join(", "));
        let changes = changes
            .into_iter()
            .map(|(file_path, original, proposed)| thread::StoredChange {
                file_path,
                original: Some(original),
                proposed: Some(proposed),
                ..thread::StoredChange::default()
            })
            .collect();
        self.thread.messages = vec![
            thread::ChatMessage::new(true, ask, None),
            thread::ChatMessage::new(
                false,
                "The Assistant’s suggested changes, to apply, reject or edit one at a time.",
                Some(Meta {
                    changes,
                    ..Meta::default()
                }),
            ),
        ];
        self.tab = super::panel::Tab::Spectrum;
        self.review_on_read = true;
        self.save_thread(cx);
        self.refresh_tray(cx);
        window.focus(&self.focus_handle, cx);
        true
    }

    pub fn open_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tray.is_empty() {
            return;
        }
        self.sitting = Sitting::default();
        self.review = Some(super::review::ReviewState::new(&self.tray, cx));
        // the tray was read when the turn ended: the review follows the files as they are now
        self.refresh_tray(cx);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(super) fn close_review(&mut self, cx: &mut Context<Self>) {
        self.review = None;
        self.compare = None;
        cx.notify();
    }

    /// Writes a file's settled change (`content`, worked out from the file as `base`; `None` sends the file
    /// to the Bin), keeping what is left of the change (`left`: original and proposed) once the workspace
    /// has written it.
    pub(super) fn write_change(
        &mut self,
        path: String,
        content: Option<String>,
        base: String,
        left: Option<(String, String)>,
        every: bool,
        cx: &mut Context<Self>,
    ) {
        if self.applying.is_some() {
            return;
        }
        let checkpoint = self.sitting.due(every);
        self.applying = Some((vec![path.clone()], left));
        cx.emit(AgentPanelEvent::Apply(ApplyRequest {
            writes: vec![Write {
                path,
                content,
                base: Some(base),
            }],
            bytes: Vec::new(),
            checkpoint,
            local: false,
        }));
    }

    /// What is left of a file's change without writing anything (a reject).
    pub(super) fn settle_change(
        &mut self,
        path: &str,
        left: Option<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        self.keep_left(path, left, ChangeStatus::Rejected);
        self.save_thread(cx);
        self.refresh_tray(cx);
    }

    fn keep_left(&mut self, path: &str, left: Option<(String, String)>, done: ChangeStatus) {
        match left.filter(|(o, p)| o != p) {
            None => {
                thread::close_changes(&mut self.thread.messages, &[path.to_owned()], done);
            }
            Some((original, proposed)) => {
                // the latest open proposal for the file holds what is left
                if let Some(change) = self
                    .thread
                    .messages
                    .iter_mut()
                    .rev()
                    .filter_map(|m| m.meta.as_mut())
                    .flat_map(|m| m.changes.iter_mut())
                    .find(|c| c.file_path == path && c.status.is_none())
                {
                    change.original = Some(original);
                    change.original_patch = None;
                    change.proposed = Some(proposed);
                    change.deleted = false;
                }
            }
        }
    }

    /// The workspace wrote (or didn't write) the apply asked for; `checkpoint`: the one it saved first.
    pub fn applied(
        &mut self,
        result: Result<Option<CheckpointMark>, String>,
        cx: &mut Context<Self>,
    ) {
        let Some((paths, left)) = self.applying.take() else {
            return;
        };
        match result {
            Ok(mark) => {
                if let Some(mark) = mark {
                    self.sitting.saved();
                    if let Some(last) = self.thread.messages.last_mut() {
                        last.meta
                            .get_or_insert_with(Meta::default)
                            .checkpoints
                            .push(mark);
                    }
                }
                for path in &paths {
                    self.keep_left(path, left.clone(), ChangeStatus::Applied);
                }
                self.save_thread(cx);
            }
            Err(err) => tracing::warn!(%err, "change not applied"),
        }
        self.refresh_tray(cx);
        cx.notify();
    }

    /// Apply all or Reject all: every open change, whole.
    pub fn settle_all(&mut self, apply: bool, cx: &mut Context<Self>) {
        if self.applying.is_some() {
            return;
        }
        let paths: Vec<String> = self.tray.iter().map(|c| c.path.clone()).collect();
        if !apply {
            thread::close_changes(&mut self.thread.messages, &paths, ChangeStatus::Rejected);
            self.review = None;
            self.save_thread(cx);
            self.refresh_tray(cx);
            return;
        }
        let writes = self
            .tray
            .iter()
            .map(|c| Write {
                path: c.path.clone(),
                content: (c.kind != tray::ChangeKind::Deleted)
                    .then(|| super::hunks::target(&c.review())),
                // the tray's copy may be old by now: the workspace compares it with the file as it writes
                base: Some(c.current.clone().unwrap_or_default()),
            })
            .collect();
        let every = Self::every_apply(cx);
        // closed once written: a failed write leaves them to review
        self.applying = Some((paths, None));
        let checkpoint = self.sitting.due(every);
        self.review = None;
        cx.emit(AgentPanelEvent::Apply(ApplyRequest {
            writes,
            bytes: Vec::new(),
            checkpoint,
            local: false,
        }));
    }

    pub(super) fn every_apply(cx: &App) -> bool {
        cx.try_global::<crate::shell::Paths>()
            .and_then(|p| spectrum_core::settings::load_app_settings(&p.0.settings_file()).ok())
            .is_some_and(|s| s.checkpoint_every_apply)
    }
}
