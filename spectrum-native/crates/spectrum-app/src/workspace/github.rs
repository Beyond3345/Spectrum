//! GitHub in the workspace (session 8b): the Tools › GitHub tab's panel and what its buttons run, the pull
//! when the project opens, the backup a minute after a save and on leaving, the conflicted-copy banner,
//! Move to this computer, and the sheets that ask before anything is written (Link's preview, many
//! deletions at once, a backup's label). Every task saves the open files first and goes through the hub.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Styled,
    Subscription, Window, div, prelude::*, px,
};
use spectrum_git::{GitError, PullState};
use spectrum_i18n::research::Key;
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{
    IconName, PillButton, Tone, ask, confirm, icon, locale, sheet, sheet_actions, show_notice, tr,
    tr_fill,
};

use super::compile::slashed;
use super::{WorkspaceEvent, WorkspaceView};
use crate::file_ops;
use crate::github::flow::{self, After, Outcome, Project, say};
use crate::github::{
    CompareLine, CopyBanner, Done, GitHubPanel, GitHubPanelEvent, Hub, HubEvent, Job, compare,
    conflict_copies_in, count, hub, name_of, pull_summary, use_copy,
};

enum Sheet {
    /// Back up…: a label for the backup, if the user likes.
    Label {
        input: Entity<InputState>,
        _subscription: Subscription,
    },
    Compare {
        copy: String,
        original: String,
        lines: Vec<CompareLine>,
    },
}

#[derive(Default)]
pub(super) struct GitHubGlue {
    panel: Option<(Entity<GitHubPanel>, Subscription)>,
    hub: Option<(Entity<Hub>, Subscription)>,
    /// The conflicted copies in the project, each with its original.
    conflicts: BTreeMap<String, String>,
    /// The system's names for the user's computers, which OneDrive's conflict copies carry.
    machine_names: Vec<String>,
    sheet: Option<Sheet>,
    /// A copy is being used or deleted.
    copy_busy: bool,
    /// Being copied to this computer: saves and compiles wait, as a file written meanwhile would be
    /// left out of the copy or stop it.
    moving: bool,
    /// Leaving the project backs it up.
    release: Option<Subscription>,
}

impl WorkspaceView {
    /// The app's hub, followed for this project's pulls.
    fn github_hub(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Hub> {
        if let Some((hub, _)) = &self.github.hub {
            return hub.clone();
        }
        let hub = hub(cx);
        let subscription = cx.subscribe_in(&hub, window, Self::on_hub_event);
        self.github.hub = Some((hub.clone(), subscription));
        hub
    }

    pub fn github_panel(&self) -> Option<&Entity<GitHubPanel>> {
        self.github.panel.as_ref().map(|(p, _)| p)
    }

    /// The Tools › GitHub tab's panel, made when the tab first shows.
    pub(super) fn ensure_github(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.github_panel().cloned() {
            panel.update(cx, GitHubPanel::read);
            return;
        }
        let (root, hub) = (self.root.clone(), self.github_hub(window, cx));
        let panel = cx.new(|cx| GitHubPanel::new(root, hub, cx));
        let subscription = cx.subscribe_in(&panel, window, Self::on_github_panel_event);
        self.github.panel = Some((panel, subscription));
    }

    fn on_github_panel_event(
        &mut self,
        _: &Entity<GitHubPanel>,
        event: &GitHubPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use GitHubPanelEvent as E;
        match event {
            E::Sync => self.sync_with_github(window, cx),
            E::Pull => self.github_run(
                Job::Pull {
                    allow_deletions: false,
                },
                window,
                cx,
            ),
            E::BackUp => self.ask_backup_label(window, cx),
            E::Create => self.back_up_to_github(window, cx),
            E::Link => self.github_run(
                Job::Link {
                    target: None,
                    preview: true,
                    allow_deletions: false,
                },
                window,
                cx,
            ),
            E::MoveHere => self.move_here(window, cx),
            E::Initialise => self.github_run(Job::Initialise, window, cx),
            E::Personal(yes) => self.github_run(Job::Personal(*yes), window, cx),
            E::OpenSettings => {
                cx.set_global(crate::settings::OpenAt(
                    crate::settings::catalogue::Pane::GitHub,
                ));
                window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
            }
            E::OpenOnGitHub(url) => cx.open_url(url),
        }
    }

    /// Sync with GitHub (the tab's button, the palette and the project's menu): back up, pull, push.
    pub fn sync_with_github(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let job = Job::Sync {
            allow_deletions: false,
        };
        self.github_run(job, window, cx);
    }

    /// The palette's Sync with GitHub, as a project's menu does it on Home: sync when linked, Link… when
    /// GitHub has it from the other computer, else back it up after a yes.
    pub fn sync_from_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.save_all(window, cx);
        let (project, after) = (self.project(), Self::github_after(cx));
        cx.spawn_in(window, async move |_, cx| {
            saved.await;
            let _ = cx.update(|window, cx| {
                let sign_in: flow::SignIn = Rc::new(|window, cx| {
                    cx.set_global(crate::settings::OpenAt(
                        crate::settings::catalogue::Pane::GitHub,
                    ));
                    window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
                });
                flow::sync_from_menu(project, after, sign_in, window, cx);
            });
        })
        .detach();
    }

    /// Back up to GitHub: a private repository for a project that has none yet, or a backup now.
    pub fn back_up_to_github(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let job = Job::BackUp {
            label: String::new(),
            idle: false,
        };
        self.github_run(job, window, cx);
    }

    /// Whether the project is being copied to this computer (Move to this computer, after the yes).
    pub(super) fn moving(&self) -> bool {
        self.github.moving
    }

    /// A compile asked for while the project is copied: it writes nothing there meanwhile, and says so
    /// unless it was automatic.
    pub(super) fn waits_for_move(&self, auto: bool, window: &mut Window, cx: &mut App) -> bool {
        if self.github.moving && !auto {
            say(window, cx, tr(cx, Key::GitMoving), Tone::Info);
        }
        self.github.moving
    }

    fn project(&self) -> Project {
        Project {
            root: self.root.clone(),
            name: self.name.clone(),
        }
    }

    /// What a finished task does here: the tab reads the repository again, and a project moved to this
    /// computer opens from its new folder.
    fn github_after(cx: &mut Context<Self>) -> After {
        let this = cx.entity().downgrade();
        Rc::new(
            move |outcome: &Outcome, window: &mut Window, cx: &mut App| {
                let _ = this.update(cx, |this, cx| {
                    if matches!(outcome, Outcome::Moving) {
                        this.github.moving = true;
                        return;
                    }
                    let held = std::mem::take(&mut this.github.moving);
                    if let Outcome::Moved(root) = outcome {
                        // what was typed while it was copied goes with it
                        this.write_into(root, window, cx);
                        cx.emit(WorkspaceEvent::Switch(crate::switcher::SwitchTo::Project(
                            root.clone(),
                        )));
                    } else {
                        if held {
                            this.save_all(window, cx).detach();
                        }
                        if let Some(panel) = this.github_panel().cloned() {
                            panel.update(cx, GitHubPanel::read);
                        }
                    }
                    cx.notify();
                });
            },
        )
    }

    /// Saves the open files, then runs `job` through the hub with the questions it may need (Link's
    /// preview, many deletions at once, the move out of a sync app's folder), and says what it did.
    pub fn github_run(&mut self, job: Job, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.save_all(window, cx);
        let (project, after) = (self.project(), Self::github_after(cx));
        cx.spawn_in(window, async move |_, cx| {
            saved.await;
            let _ = cx.update(|window, cx| flow::run(project, job, after, window, cx));
        })
        .detach();
    }

    /// The project opened: GitHub's changes come in when it's linked (2.8's `opened`), and leaving it
    /// backs it up.
    pub(super) fn github_opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.read_machine_names(cx);
        // a project that was never a repository has nothing to pull, and nothing reads the keystore
        if !self.root.join(".git").exists() {
            return;
        }
        let (hub, root, me) = (
            self.github_hub(window, cx),
            self.root.clone(),
            cx.entity().downgrade(),
        );
        let left = root.clone();
        self.github.release = Some(cx.on_release(move |_, cx| {
            crate::github::hub(cx).update(cx, |hub, cx| hub.left(&left, cx));
        }));
        let opening = hub.update(cx, |hub, cx| hub.opened(&root, me, cx));
        cx.spawn_in(window, async move |this, cx| {
            let done = opening.await;
            let _ = this.update_in(cx, |this, window, cx| match done {
                // it would delete many files at once: Sync asks before it does
                Ok(Done::Pulled(result)) if result.state == PullState::Confirm => {
                    this.sync_with_github(window, cx);
                }
                Ok(Done::Pulled(result)) if result.from_theirs + result.conflicts > 0 => {
                    let summary = pull_summary(&result, locale(cx));
                    say(window, cx, summary, Tone::Info);
                }
                Err(GitError::Offline) => {
                    let line = tr(cx, Key::GitCouldntCheck);
                    say(window, cx, line, Tone::Info);
                }
                Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
                Ok(_) => {}
            });
        })
        .detach();
    }

    /// A file was saved: the backup a minute after the last save (a linked project's).
    pub(super) fn github_saved(&mut self, cx: &mut Context<Self>) {
        if self.root.join(".git").exists() {
            let root = self.root.clone();
            hub(cx).update(cx, |hub, cx| hub.backup_soon(&root, cx));
        }
    }

    fn on_hub_event(
        &mut self,
        _: &Entity<Hub>,
        event: &HubEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let HubEvent::Pulled { root, result } = event else {
            return;
        };
        if *root != self.root {
            return;
        }
        // the file tree follows, and the panels that read .spectrum reload (G12)
        self.refresh(window, cx);
        if result.changed_app {
            self.project_data_changed(cx);
        }
        // the other computer's collection may have come with it, or new entries (Z7)
        self.zotero_follow(cx);
        for problem in &result.problems {
            say(window, cx, problem.clone(), Tone::Error);
        }
    }

    /// A pull changed the project's own data (chats, to-dos, notes, research, settings): what shows it
    /// reads it again.
    fn project_data_changed(&mut self, cx: &mut Context<Self>) {
        // the To-dos tab and the PDF's notes (the marks in the source follow the file tree's refresh)
        self.todos.store.update(cx, crate::todos::TodoStore::load);
        if let Some(research) = self.refs.research.clone() {
            research.update(cx, crate::research::ResearchPanel::reload);
        }
        cx.notify();
    }

    // ----- conflicted copies -----

    fn read_machine_names(&mut self, cx: &mut Context<Self>) {
        let Some(paths) = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()) else {
            return;
        };
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let names = cx
                .background_spawn(async move {
                    spectrum_git::known_machine_names(&root, &paths.data_dir)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.github.machine_names = names;
                this.note_conflicts();
                cx.notify();
            });
        })
        .detach();
    }

    /// The file list changed: which of its files are conflicted copies.
    pub(super) fn note_conflicts(&mut self) {
        let files: Vec<String> = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .map(|i| slashed(&i.rel))
            .collect();
        self.github.conflicts = conflict_copies_in(&files, &self.github.machine_names);
    }

    /// The conflicted copies in the project, each with its original ('/'-separated paths).
    pub fn conflict_copies(&self) -> &BTreeMap<String, String> {
        &self.github.conflicts
    }

    /// Compare: the original and its copy, line by line, in a sheet.
    pub fn compare_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(banner) = CopyBanner::first(&self.github.conflicts) else {
            return;
        };
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let (copy, original) = (banner.copy.clone(), banner.original.clone());
            let lines = cx
                .background_spawn(async move {
                    let read =
                        |rel: &str| std::fs::read_to_string(root.join(rel)).unwrap_or_default();
                    compare(&read(&original), &read(&copy))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.github.sheet = Some(Sheet::Compare {
                    copy: banner.copy,
                    original: banner.original,
                    lines,
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Use this copy, asked first.
    pub fn ask_use_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(banner) = CopyBanner::first(&self.github.conflicts) else {
            return;
        };
        self.github.sheet = None;
        let this = cx.entity().downgrade();
        let (copy, original) = (banner.copy.clone(), banner.original.clone());
        let (title, body, yes) = (
            tr_fill(
                cx,
                Key::GitUseCopyTitle,
                &[("name", &name_of(&banner.copy))],
            ),
            tr_fill(cx, Key::GitUseCopyBody, &[("file", &banner.original)]),
            tr(cx, Key::GitUseCopy).into(),
        );
        ask(window, cx, title, body, yes, move |window, cx| {
            let _ = this.update(cx, |this, cx| {
                this.use_copy(copy.clone(), original.clone(), window, cx);
            });
        });
        cx.notify();
    }

    /// Use this copy: a checkpoint, then the copy takes its original's place.
    pub fn use_copy(
        &mut self,
        copy: String,
        original: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.github.copy_busy = true;
        // what's typed in the original goes into the checkpoint with it
        let saved = self.save_all(window, cx);
        let root = self.root.clone();
        let failed = tr(cx, Key::GitCouldntUseCopy);
        cx.spawn_in(window, async move |this, cx| {
            saved.await;
            let (c, o) = (copy.clone(), original.clone());
            let used = cx
                .background_spawn(async move { use_copy(&root, &c, &o, failed) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.github.copy_busy = false;
                match used {
                    Ok(()) => {
                        this.github.conflicts.remove(&copy);
                        let line = tr_fill(cx, Key::GitCopyUsed, &[("name", &name_of(&original))]);
                        say(window, cx, line, Tone::Success);
                        this.refresh(window, cx);
                    }
                    Err(notice) => show_notice(window, cx, &notice, Tone::Error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Delete copy: to the Bin; when that can't be done, gone for good only once the user says so.
    pub fn delete_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(banner) = CopyBanner::first(&self.github.conflicts) else {
            return;
        };
        self.github.copy_busy = true;
        let (root, copy) = (self.root.clone(), banner.copy);
        cx.spawn_in(window, async move |this, cx| {
            let rel = PathBuf::from(&copy);
            let binned = cx
                .background_spawn(async move { file_ops::move_to_bin(&root, &rel) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.github.copy_busy = false;
                match binned {
                    Ok(()) => {
                        this.github.conflicts.remove(&copy);
                        let moved = if cfg!(windows) {
                            Key::GitMovedToRecycleBin
                        } else {
                            Key::GitMovedToBin
                        };
                        let line = tr_fill(cx, moved, &[("name", &name_of(&copy))]);
                        say(window, cx, line, Tone::Info);
                        this.refresh(window, cx);
                    }
                    Err(notice) => {
                        let me = cx.entity().downgrade();
                        let failed = if cfg!(windows) {
                            Key::GitRecycleBinFailed
                        } else {
                            Key::GitBinFailed
                        };
                        let (title, body, yes) = (
                            tr_fill(cx, Key::GitDeleteCopyTitle, &[("name", &name_of(&copy))]),
                            tr_fill(cx, failed, &[("why", &notice.detail)]),
                            tr(cx, Key::GitDelete).into(),
                        );
                        confirm(window, cx, title, body, yes, move |window, cx| {
                            let _ = me.update(cx, |this, cx| {
                                this.delete_copy_for_good(copy.clone(), window, cx);
                            });
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn delete_copy_for_good(&mut self, copy: String, window: &mut Window, cx: &mut Context<Self>) {
        let abs = self.root.join(&copy);
        cx.spawn_in(window, async move |this, cx| {
            let gone = cx
                .background_spawn(async move { std::fs::remove_file(abs) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match gone {
                Ok(()) => {
                    this.github.conflicts.remove(&copy);
                    this.refresh(window, cx);
                }
                Err(err) => {
                    let line = tr_fill(cx, Key::GitCouldntDeleteCopy, &[("error", &err)]);
                    say(window, cx, line, Tone::Error);
                }
            });
        })
        .detach();
    }

    /// The banner over the workspace for the first conflicted copy (2.8's, a copy at a time).
    pub(super) fn copy_banner(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let banner = CopyBanner::first(&self.github.conflicts)?;
        let busy = self.github.copy_busy;
        let compare = banner.comparable.then(|| {
            PillButton::secondary("copy-compare", tr(cx, Key::GitCompare))
                .disabled(busy)
                .on_click(cx.listener(|this, _, window, cx| this.compare_copy(window, cx)))
        });
        Some(
            div()
                .id("copy-banner")
                .flex_none()
                .min_h(px(40.))
                .px(px(14.))
                .py(px(5.))
                .flex()
                .items_center()
                .gap(px(8.))
                .bg(theme.amber_soft)
                .border_b_1()
                .border_color(theme.border)
                .text_size(px(13.))
                .child(icon(IconName::Copy, 15., theme.amber))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(banner.line(locale(cx))),
                )
                .children(compare)
                .child(
                    PillButton::secondary("copy-delete", tr(cx, Key::GitDeleteCopy))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| this.delete_copy(window, cx))),
                )
                .child(
                    PillButton::primary("copy-use", tr(cx, Key::GitUseCopy))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.ask_use_copy(window, cx);
                        })),
                )
                .into_any_element(),
        )
    }

    // ----- Move to this computer -----

    /// Move to this computer (P34), asked first: the project copied out of the sync app's folder, every
    /// file checked, then opened from its new place.
    pub fn move_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_compiling() {
            let line = tr_fill(cx, Key::GitCompiling, &[("name", &self.name)]);
            say(window, cx, line, Tone::Error);
            return;
        }
        let saved = self.save_all(window, cx);
        let (project, after) = (self.project(), Self::github_after(cx));
        cx.spawn_in(window, async move |_, cx| {
            saved.await;
            let _ = cx.update(|window, cx| flow::ask_move(project, None, after, window, cx));
        })
        .detach();
    }

    // ----- sheets -----

    fn ask_backup_label(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = tr(cx, Key::GitLabelPlaceholder);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        input.update(cx, |i, cx| i.focus(window, cx));
        let subscription =
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.confirm_github_sheet(window, cx);
                }
            });
        self.github.sheet = Some(Sheet::Label {
            input,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// A GitHub sheet is over the workspace (asking, or comparing a copy).
    pub fn github_sheet_open(&self) -> bool {
        self.github.sheet.is_some()
    }

    pub fn close_github_sheet(&mut self, cx: &mut Context<Self>) {
        self.github.sheet = None;
        cx.notify();
    }

    /// Back up…'s yes: the backup, with its label.
    pub fn confirm_github_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Sheet::Label { input, .. }) = self.github.sheet.take() {
            let label = input.read(cx).value().trim().to_owned();
            self.github_run(Job::BackUp { label, idle: false }, window, cx);
        }
        cx.notify();
    }

    pub(super) fn compare_body(
        lines: &[CompareLine],
        theme: &SpectrumTheme,
        cx: &App,
    ) -> AnyElement {
        let row = |mark: &'static str, text: String, bg: Option<gpui_kit::Hsla>, colour| {
            div()
                .flex()
                .gap(px(8.))
                .px(px(10.))
                .when_some(bg, gpui_kit::Styled::bg)
                .text_color(colour)
                .child(div().flex_none().w(px(10.)).child(mark))
                .child(div().min_w_0().child(if text.is_empty() {
                    " ".to_owned()
                } else {
                    text
                }))
        };
        let rows = lines.iter().map(|line| match line {
            CompareLine::Same(t) => row(" ", t.clone(), None, theme.text_secondary),
            CompareLine::Removed(t) => row("−", t.clone(), Some(theme.red_soft), theme.text),
            CompareLine::Added(t) => row("+", t.clone(), Some(theme.green_soft), theme.text),
            CompareLine::Gap(n) => row(
                "⋯",
                tr_fill(
                    cx,
                    Key::GitLinesSame,
                    &[(
                        "lines",
                        &count(locale(cx), *n, Key::GitLinesOne, Key::GitLinesMany),
                    )],
                ),
                None,
                theme.text_tertiary,
            ),
        });
        let same = lines.is_empty().then(|| {
            div()
                .px(px(10.))
                .py(px(8.))
                .text_color(theme.text_secondary)
                .child(tr(cx, Key::GitSameText))
        });
        div()
            .id("copy-compare-lines")
            .mx(px(20.))
            .max_h(px(300.))
            .overflow_y_scroll()
            .py(px(6.))
            .rounded(px(10.))
            .border_1()
            .border_color(theme.bg_code_border)
            .bg(theme.bg_code)
            .font_family(editor_font_family())
            .text_size(px(11.5))
            .line_height(px(17.))
            .children(same)
            .children(rows)
            .into_any_element()
    }

    /// The GitHub sheet over the workspace, when one is asked.
    pub(super) fn github_sheet(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let asked = self.github.sheet.as_ref()?;
        let this = cx.entity().downgrade();
        let dismiss = move |_: &mut Window, cx: &mut App| {
            let _ = this.update(cx, Self::close_github_sheet);
        };
        let cancel = |label: &'static str, cx: &mut Context<Self>| {
            PillButton::secondary("github-sheet-cancel", label)
                .on_click(cx.listener(|this, _, _, cx| this.close_github_sheet(cx)))
                .into_any_element()
        };
        let text = |message: String| {
            div()
                .px(px(20.))
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(theme.text_secondary)
                .child(message)
        };
        let (title, width, body) = match asked {
            Sheet::Label { input, .. } => {
                let body = div()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(text(tr(cx, Key::GitLabelHelp).into()))
                            .child(div().px(px(20.)).child(Input::new(input))),
                    )
                    .child(sheet_actions([
                        cancel(tr(cx, Key::GitCancel), cx),
                        PillButton::primary("github-sheet-ok", tr(cx, Key::GitBackUp))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.confirm_github_sheet(window, cx);
                            }))
                            .into_any_element(),
                    ]));
                (tr(cx, Key::GitBackUpToGitHub).to_owned(), 420., body)
            }
            Sheet::Compare {
                copy,
                original,
                lines,
            } => {
                let legend = div()
                    .px(px(20.))
                    .pb(px(8.))
                    .flex()
                    .flex_wrap()
                    .gap(px(12.))
                    .text_size(px(11.5))
                    .child(
                        div()
                            .flex()
                            .gap(px(5.))
                            .text_color(theme.red_text())
                            .child(div().font_weight(FontWeight::BOLD).child("−"))
                            .child(original.clone()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .gap(px(5.))
                            .text_color(theme.green_text())
                            .child(div().font_weight(FontWeight::BOLD).child("+"))
                            .child(div().min_w_0().truncate().child(name_of(copy).to_owned())),
                    );
                let busy = self.github.copy_busy;
                let body = div()
                    .child(legend)
                    .child(Self::compare_body(lines, theme, cx))
                    .child(sheet_actions([
                        cancel(tr(cx, Key::GitClose), cx),
                        PillButton::secondary("compare-delete", tr(cx, Key::GitDeleteCopy))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_github_sheet(cx);
                                this.delete_copy(window, cx);
                            }))
                            .into_any_element(),
                        PillButton::primary("compare-use", tr(cx, Key::GitUseCopy))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.ask_use_copy(window, cx);
                            }))
                            .into_any_element(),
                    ]));
                (
                    tr_fill(cx, Key::GitCompareTitle, &[("file", original)]),
                    760.,
                    body,
                )
            }
        };
        Some(sheet("github-sheet", theme, width, title, dismiss, body).into_any_element())
    }
}
