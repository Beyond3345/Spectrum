//! Checkpoints in the workspace: the Tools › Versions panel (made when the tab first shows), Save checkpoint
//! with its label and its "Name it" toast, restores (after saving the open files), the checkpoint after a
//! successful compile (Settings › Checkpoints, at most one per 10 minutes) with its warning when it fails or
//! leaves a file out, and the pre-2.1 layout move on compile.

use std::collections::HashSet;
use std::path::Path;

use gpui_kit::{AnyElement, AppContext, Context, Entity, Subscription, Window};
use spectrum_core::UserNotice;
use spectrum_git::history::{self, Reason};
use spectrum_i18n::research::Key as K;
use spectrum_i18n::{Locale, Message};
use spectrum_theme::ToolsTab;
use spectrum_ui::{Tone, ask, locale, show_action, show_notice, tr, tr_fill};

use super::WorkspaceView;
use crate::checkpoints::{CheckpointsEvent, CheckpointsPanel};

#[derive(Default)]
pub(super) struct CheckpointsGlue {
    panel: Option<(Entity<CheckpointsPanel>, Subscription)>,
    /// Files a compile's checkpoint left out that the user has been told about (2.8 says each once).
    told: HashSet<String>,
}

/// The warning after a compile's checkpoint (2.8's `checkpointProblem`); each left-out file is said once.
pub(super) fn compile_problem(
    made: &Result<history::Created, String>,
    told: &mut HashSet<String>,
    locale: Locale,
) -> Option<String> {
    let created = match made {
        Err(err) => return Some(K::CheckpointCompileFailed.fill(locale, &[("error", err)])),
        Ok(created) => created,
    };
    let new: Vec<&String> = created
        .skipped
        .iter()
        .filter(|f| !told.contains(*f))
        .collect();
    if new.is_empty() {
        return None;
    }
    told.extend(new.iter().map(|f| (*f).clone()));
    let join = K::CheckpointNamesJoin.text(locale);
    let names = if new.len() > 3 {
        let first: Vec<&str> = new[..3].iter().map(|s| s.as_str()).collect();
        K::CheckpointNamesMore.fill(
            locale,
            &[("names", &first.join(join)), ("n", &(new.len() - 3))],
        )
    } else {
        new.iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(join)
    };
    Some(K::CheckpointLeftOut.fill(locale, &[("names", &names)]))
}

/// What the pre-2.1 move says (2.8's notice after the compile that moved them).
pub(super) fn moved_notice(moved: usize, locale: Locale) -> String {
    let key = if moved == 1 {
        K::CheckpointMovedOne
    } else {
        K::CheckpointMovedMany
    };
    key.fill(
        locale,
        &[
            ("n", &moved),
            (
                "checkpoint",
                &spectrum_core::project::migrate_21::CHECKPOINT,
            ),
        ],
    )
}

impl WorkspaceView {
    pub fn checkpoints_panel(&self) -> Option<&Entity<CheckpointsPanel>> {
        self.checkpoints.panel.as_ref().map(|(p, _)| p)
    }

    /// The Tools › Versions tab's panel, made when the tab first shows; read again each time it shows.
    pub(super) fn ensure_checkpoints(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.checkpoints_panel().cloned() {
            panel.update(cx, CheckpointsPanel::reload);
            return;
        }
        let root = self.root.clone();
        let panel = cx.new(|cx| CheckpointsPanel::new(root, window, cx));
        let subscription = cx.subscribe_in(&panel, window, Self::on_checkpoints_event);
        self.checkpoints.panel = Some((panel, subscription));
    }

    /// A checkpoint was saved or restored here: the list reads again (when it's been made).
    pub(super) fn checkpoints_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(panel) = self.checkpoints_panel().cloned() {
            panel.update(cx, |p, cx| {
                p.set_busy(false, cx);
                p.reload(cx);
                p.reload_diff(cx);
            });
        }
    }

    fn on_checkpoints_event(
        &mut self,
        _: &Entity<CheckpointsPanel>,
        event: &CheckpointsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            CheckpointsEvent::Save(label) => self.save_checkpoint_as(label.clone(), window, cx),
            CheckpointsEvent::Restore { id, number, file } => {
                self.restore_checkpoint_from(*id, *number, file.clone(), window, cx);
            }
        }
    }

    /// The comparison sheet over the workspace, while one is open.
    pub(super) fn checkpoint_sheet(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel = self.checkpoints_panel()?.clone();
        panel.update(cx, |p, cx| p.diff_sheet(window, cx))
    }

    /// Save checkpoint (2.8's, also ⇧⌘S and the header button): writes the open files, then saves a manual
    /// checkpoint labelled `label`. Nothing changed: a typed label can go on the latest checkpoint instead.
    /// The toast offers to name an unnamed one.
    pub fn save_checkpoint_as(
        &mut self,
        label: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = self.save_all(window, cx);
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            saved.await;
            let typed = label.clone();
            let made = cx
                .background_executor()
                .spawn(async move { history::create(&root, &typed, Reason::Manual) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.checkpoints_changed(cx);
                let created = match made {
                    Ok(created) => created,
                    Err(err) => {
                        let notice = UserNotice::new(tr(cx, K::CheckpointCouldntSave), err.words());
                        show_notice(window, cx, &notice, Tone::Error);
                        return;
                    }
                };
                let number = created.checkpoint.number;
                if created.unchanged {
                    if label.is_empty() {
                        let notice = UserNotice::new(tr(cx, K::CheckpointNothingChanged), "");
                        show_notice(window, cx, &notice, Tone::Info);
                    } else {
                        this.label_latest(created.checkpoint.id, number, label, window, cx);
                    }
                    return;
                }
                if let Some(panel) = this.checkpoints_panel().cloned() {
                    panel.update(cx, |p, cx| p.label_used(&label, window, cx));
                }
                let message = match created.skipped.len() {
                    0 => tr_fill(cx, K::CheckpointSaved, &[("number", &number)]),
                    1 => tr_fill(
                        cx,
                        K::CheckpointSavedSkippedOne,
                        &[("number", &number), ("file", &created.skipped[0])],
                    ),
                    n => tr_fill(
                        cx,
                        K::CheckpointSavedSkippedMany,
                        &[("number", &number), ("n", &n)],
                    ),
                };
                let name_it = tr(cx, K::CheckpointNameIt);
                if label.is_empty() {
                    // CP3: the toast's Name it opens the checkpoint's name in Tools › Versions
                    let checkpoint = created.checkpoint;
                    let me = cx.entity().downgrade();
                    show_action(window, cx, message, name_it, move |window, cx| {
                        let _ = me.update(cx, |this, cx| {
                            this.name_checkpoint(&checkpoint, window, cx);
                        });
                    });
                } else {
                    show_notice(window, cx, &UserNotice::new(message, ""), Tone::Success);
                }
            });
        })
        .detach();
    }

    /// Save checkpoint with nothing new: "Label checkpoint N “…” instead?"
    fn label_latest(
        &mut self,
        id: u64,
        number: u64,
        label: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (root, me) = (self.root.clone(), cx.entity().downgrade());
        let question = tr_fill(
            cx,
            K::CheckpointLabelInstead,
            &[("number", &number), ("label", &label)],
        );
        let (title, add) = (
            tr(cx, K::CheckpointNothingChangedTitle),
            tr(cx, K::CheckpointAddLabel),
        );
        ask(
            window,
            cx,
            title.into(),
            question,
            add.into(),
            move |window, cx| {
                let (root, label) = (root.clone(), label.clone());
                let _ = me.update(cx, |_, cx| {
                    cx.spawn_in(window, async move |this, cx| {
                        let shown = label.clone();
                        let done = cx
                            .background_executor()
                            .spawn(async move { history::rename(&root, id, &label) })
                            .await;
                        let _ = this.update_in(cx, |this, window, cx| {
                            this.checkpoints_changed(cx);
                            match done {
                                Ok(_) => {
                                    if let Some(panel) = this.checkpoints_panel().cloned() {
                                        panel.update(cx, |p, cx| p.label_used(&shown, window, cx));
                                    }
                                    let notice = UserNotice::new(
                                        tr_fill(
                                            cx,
                                            K::CheckpointLabelled,
                                            &[("number", &number), ("label", &shown)],
                                        ),
                                        "",
                                    );
                                    show_notice(window, cx, &notice, Tone::Success);
                                }
                                Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
                            }
                        });
                    })
                    .detach();
                });
            },
        );
    }

    /// Name it: Tools › Versions, with the checkpoint's name field open.
    pub fn name_checkpoint(
        &mut self,
        checkpoint: &history::Checkpoint,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_tools_tab(ToolsTab::Versions, window, cx);
        if let Some(panel) = self.checkpoints_panel().cloned() {
            panel.update(cx, |p, cx| p.rename(checkpoint, window, cx));
        }
    }

    /// Restore (the user said yes in the panel): saves the open files, restores, then reads the files again.
    fn restore_checkpoint_from(
        &mut self,
        id: u64,
        number: u64,
        file: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = self.save_all(window, cx);
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            saved.await;
            let one = file.clone();
            let done = cx
                .background_executor()
                .spawn(async move { history::restore(&root, id, one.as_deref()) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                match done {
                    Ok(restored) => {
                        let what = file.clone().unwrap_or_else(|| {
                            tr_fill(cx, K::CheckpointNumber, &[("number", &number)])
                        });
                        let message = if restored.kept_aside.is_empty() {
                            tr_fill(cx, K::CheckpointRestored, &[("what", &what)])
                        } else {
                            let files = restored
                                .kept_aside
                                .join(K::CheckpointNamesJoin.text(locale(cx)));
                            tr_fill(
                                cx,
                                K::CheckpointRestoredKept,
                                &[("what", &what), ("files", &files)],
                            )
                        };
                        show_notice(window, cx, &UserNotice::new(message, ""), Tone::Success);
                    }
                    Err(err) => {
                        let notice =
                            UserNotice::new(tr(cx, K::CheckpointCouldntRestore), err.words());
                        show_notice(window, cx, &notice, Tone::Error);
                    }
                }
                this.refresh(window, cx);
                this.checkpoints_changed(cx);
            });
        })
        .detach();
    }

    /// After a successful compile (CE36, V5, V6): a compile checkpoint when Settings › Checkpoints says so
    /// (not at every pause of As you type); the store keeps one per 10 minutes.
    pub(super) fn checkpoint_after_compile(
        &mut self,
        auto: bool,
        as_you_type: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.settings.checkpoint_on_compile || (auto && as_you_type) {
            return;
        }
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let made =
                cx.background_executor()
                    .spawn(async move {
                        history::create(&root, "", Reason::Compile).map_err(|e| e.words())
                    })
                    .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if made.as_ref().is_ok_and(|c| !c.unchanged) {
                    this.checkpoints_changed(cx);
                }
                let locale = locale(cx);
                let problem = compile_problem(&made, &mut this.checkpoints.told, locale);
                if let Some(problem) = problem
                    && this.settings.checkpoint_notice
                {
                    show_notice(window, cx, &UserNotice::new(problem, ""), Tone::Error);
                }
            });
        })
        .detach();
    }
}

impl WorkspaceView {
    /// The pre-2.1 layout move a compile of `main` runs first, to run off the UI thread.
    pub(super) fn old_layout_move(
        &self,
        main: &Path,
    ) -> impl Future<Output = Result<usize, UserNotice>> + Send + use<> {
        let (root, main) = (self.root.clone(), main.to_path_buf());
        async move { migrate_before_compile(&root, &main) }
    }

    /// What the move did: said, and the files read again, when anything moved.
    pub(super) fn layout_moved(
        &mut self,
        moved: Result<usize, UserNotice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match moved {
            Ok(0) => return,
            Ok(n) => {
                let notice = UserNotice::new(moved_notice(n, locale(cx)), "");
                show_notice(window, cx, &notice, Tone::Success);
            }
            Err(notice) => show_notice(window, cx, &notice, Tone::Error),
        }
        self.refresh(window, cx);
        self.checkpoints_changed(cx);
    }
}

/// The pre-2.1 layout move before a compile (CE52), unless the document is itself a figure or diagram.
/// Blocking; returns how many files moved.
pub(super) fn migrate_before_compile(root: &Path, main: &Path) -> Result<usize, UserNotice> {
    let first = main
        .components()
        .next()
        .and_then(|c| c.as_os_str().to_str())
        .map(str::to_ascii_lowercase);
    if main.components().count() > 1 && matches!(first.as_deref(), Some("figures" | "diagrams")) {
        return Ok(0);
    }
    crate::file_ops::migrate_project_layout(root).map_err(|e| e.notice())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn created(skipped: &[&str]) -> Result<history::Created, String> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.tex"), "x").unwrap();
        let made = history::create(dir.path(), "", Reason::Compile).map_err(|e| e.to_string());
        made.map(|mut c| {
            c.skipped = skipped.iter().map(|s| (*s).to_owned()).collect();
            c
        })
    }

    #[test]
    fn a_compile_checkpoint_warns_once_per_left_out_file() {
        let mut told = HashSet::new();
        assert_eq!(
            compile_problem(&created(&[]), &mut told, Locale::EnAu),
            None
        );
        assert_eq!(
            compile_problem(&created(&["video.mov"]), &mut told, Locale::EnAu).as_deref(),
            Some(
                "The checkpoint after compiling left out video.mov, which can’t be saved (too large or unreadable)."
            )
        );
        assert_eq!(
            compile_problem(&created(&["video.mov"]), &mut told, Locale::EnAu),
            None
        );
        let many = compile_problem(
            &created(&["a", "b", "c", "d", "e"]),
            &mut told,
            Locale::EnAu,
        )
        .unwrap();
        assert!(many.contains("a, b, c and 2 more"), "{many}");
        assert_eq!(
            compile_problem(&Err("disk full".into()), &mut told, Locale::EnAu).as_deref(),
            Some("Couldn’t save a checkpoint after compiling: disk full")
        );
    }

    #[test]
    fn the_layout_move_skips_a_figure_compiled_on_its_own() {
        let dir = tempfile::tempdir().unwrap();
        // no project.json: nothing to move either way
        assert_eq!(
            migrate_before_compile(dir.path(), Path::new("figures/plot.tex")).unwrap(),
            0
        );
        assert_eq!(
            migrate_before_compile(dir.path(), Path::new("main.tex")).unwrap(),
            0
        );
        assert!(moved_notice(1, Locale::EnAu).contains("1 file was moved"));
        assert!(moved_notice(3, Locale::EnAu).contains("3 files were moved"));
    }
}
