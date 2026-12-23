//! One GitHub task with the questions it may need (2.8's `app/github.ts`), from wherever it's started:
//! the Tools › GitHub tab, a project's menu on Home, Home's GitHub view. Link shows what it would bring
//! before it writes anything; a pull that would delete many files at once asks first; a backup GitHub
//! already has from the other computer links to that instead; and a project in a sync app's folder is
//! offered the move to this computer.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::{App, AppContext, Window};
use spectrum_core::UserNotice;
use spectrum_git::{GitError, Moved, PullResult, PullState, RepoRef};
use spectrum_i18n::Message as _;
use spectrum_i18n::research::Key;
use spectrum_ui::{Tone, ask, locale, question, show_notice, tr, tr_fill};

use super::{Done, Job, count, hub, pull_summary};

/// How a task ended, for whoever started it (to reload what it shows).
pub enum Outcome {
    Pulled(PullResult),
    BackedUp,
    /// Move to this computer was agreed to and the copy begins: until `Moved` or `Stopped` follows,
    /// nothing may write the project. Not an end: another call follows.
    Moving,
    /// Moved to this computer: the project's new folder.
    Moved(PathBuf),
    Done,
    /// The user said no, or it failed (the notice has said why).
    Stopped,
}

pub type After = Rc<dyn Fn(&Outcome, &mut Window, &mut App)>;
/// Opens Settings › GitHub, for a task asked of a signed-out account.
pub type SignIn = Rc<dyn Fn(&mut Window, &mut App)>;

pub(crate) fn say(window: &mut Window, cx: &mut App, text: impl Into<String>, tone: Tone) {
    show_notice(window, cx, &UserNotice::new(text.into(), ""), tone);
}

/// The project a task is for: its folder and the name the questions call it by.
#[derive(Clone)]
pub struct Project {
    pub root: PathBuf,
    pub name: String,
}

/// Runs `job` for `project` through the hub, asking what needs asking, saying what it did, then calling
/// `after`. The caller has saved the project's open files.
pub fn run(project: Project, job: Job, after: After, window: &mut Window, cx: &mut App) {
    let running = hub(cx).update(cx, |hub, cx| hub.run(project.root.clone(), job.clone(), cx));
    window
        .spawn(cx, async move |cx| {
            let done = running.await;
            let _ = cx.update(|window, cx| finish(project, &job, done, after, window, cx));
        })
        .detach();
}

/// The same task again, allowed to delete.
fn allowing_deletions(job: &Job) -> Job {
    match job {
        Job::Pull { .. } => Job::Pull {
            allow_deletions: true,
        },
        Job::Link { target, .. } => Job::Link {
            target: target.clone(),
            preview: false,
            allow_deletions: true,
        },
        _ => Job::Sync {
            allow_deletions: true,
        },
    }
}

fn link_preview(target: Option<RepoRef>) -> Job {
    Job::Link {
        target,
        preview: true,
        allow_deletions: false,
    }
}

#[allow(clippy::too_many_lines)]
fn finish(
    project: Project,
    job: &Job,
    done: Result<Done, GitError>,
    after: After,
    window: &mut Window,
    cx: &mut App,
) {
    let name = &project.name;
    let locale = locale(cx);
    let files = |n| count(locale, n, Key::GitFilesOne, Key::GitFilesMany);
    match (job, done) {
        (
            Job::Link {
                target,
                preview: true,
                ..
            },
            Ok(Done::Pulled(preview)),
        ) => {
            let next = Job::Link {
                target: target.clone(),
                preview: false,
                allow_deletions: false,
            };
            let (p, again) = (project.clone(), after.clone());
            question(
                window,
                cx,
                Key::GitLinkTitle.fill(locale, &[("name", name)]),
                Key::GitLinkBody.fill(
                    locale,
                    &[
                        ("files", &files(preview.from_theirs)),
                        (
                            "conflicts",
                            &count(
                                locale,
                                preview.conflicts,
                                Key::GitConflictsOne,
                                Key::GitConflictsMany,
                            ),
                        ),
                    ],
                ),
                Key::GitLink.text(locale).into(),
                false,
                move |yes, window, cx| {
                    if yes {
                        run(p.clone(), next.clone(), again.clone(), window, cx);
                    } else {
                        again(&Outcome::Stopped, window, cx);
                    }
                },
            );
        }
        (_, Ok(Done::Pulled(result))) if result.state == PullState::Confirm => {
            let next = allowing_deletions(job);
            let (p, again) = (project.clone(), after.clone());
            question(
                window,
                cx,
                Key::GitDeleteFilesTitle.fill(locale, &[("files", &files(result.deleting))]),
                Key::GitDeleteFilesBody.text(locale).into(),
                Key::GitDelete.text(locale).into(),
                true,
                move |yes, window, cx| {
                    if yes {
                        run(p.clone(), next.clone(), again.clone(), window, cx);
                    } else {
                        again(&Outcome::Stopped, window, cx);
                    }
                },
            );
        }
        (_, Ok(Done::Pulled(result))) => {
            let summary = pull_summary(&result, locale);
            let text = match job {
                Job::Sync { .. } => {
                    Key::GitSyncedLead.fill(locale, &[("name", name), ("summary", &summary)])
                }
                Job::Link { .. } => {
                    Key::GitLinkedLead.fill(locale, &[("name", name), ("summary", &summary)])
                }
                _ => summary,
            };
            say(window, cx, text, Tone::Success);
            after(&Outcome::Pulled(result), window, cx);
        }
        (Job::Personal(_), Ok(Done::BackedUp(_))) => {
            say(
                window,
                cx,
                Key::GitPersonalBackedUp.text(locale),
                Tone::Success,
            );
            after(&Outcome::BackedUp, window, cx);
        }
        (_, Ok(Done::BackedUp(backup))) => {
            if backup.left.is_empty() {
                say(
                    window,
                    cx,
                    Key::GitBackedUp.fill(locale, &[("name", name)]),
                    Tone::Success,
                );
            } else {
                say(
                    window,
                    cx,
                    Key::GitBackedUpLeavingOut
                        .fill(locale, &[("name", name), ("left", &backup.left.join("; "))]),
                    Tone::Error,
                );
            }
            after(&Outcome::BackedUp, window, cx);
        }
        (Job::Initialise, Ok(_)) => {
            say(window, cx, Key::GitInitialised.text(locale), Tone::Success);
            after(&Outcome::Done, window, cx);
        }
        (_, Ok(_)) => after(&Outcome::Done, window, cx),
        // GitHub has it from the other computer: linked to that one instead, after its preview
        (Job::BackUp { .. }, Err(GitError::LinkFirst { owner, repo })) => run(
            project,
            link_preview(Some(RepoRef { owner, repo })),
            after,
            window,
            cx,
        ),
        (_, Err(GitError::Refused(why))) if why.contains("sync apps damage") => {
            ask_move(project, Some(why), after, window, cx);
        }
        (_, Err(err)) => {
            show_notice(window, cx, &err.notice(), Tone::Error);
            after(&Outcome::Stopped, window, cx);
        }
    }
}

/// Move to this computer, asked first (2.8's `moveOutOfSyncFolder`). `why`: what the question says first.
pub fn ask_move(
    project: Project,
    why: Option<String>,
    after: After,
    window: &mut Window,
    cx: &mut App,
) {
    let locale = locale(cx);
    let why = why.unwrap_or_else(|| Key::GitInSyncFolder.text(locale).into());
    question(
        window,
        cx,
        Key::GitMoveTitle.text(locale).into(),
        Key::GitMoveBody.fill(locale, &[("why", &why)]),
        Key::GitMoveButton.text(locale).into(),
        false,
        move |yes, window, cx| {
            if yes {
                move_here(project.clone(), after.clone(), window, cx);
            } else {
                after(&Outcome::Stopped, window, cx);
            }
        },
    );
}

/// The copy itself: every file compared, then the project listed from its new folder. Nothing may be
/// compiling or writing the project meanwhile: `after` hears `Outcome::Moving` first, so the project's
/// window can hold its saves.
pub fn move_here(project: Project, after: After, window: &mut Window, cx: &mut App) {
    let Some(paths) = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()) else {
        return;
    };
    after(&Outcome::Moving, window, cx);
    let engine = hub(cx).read(cx).engine();
    let root = project.root.clone();
    let locale = locale(cx);
    let moving = cx.background_spawn(async move {
        let parent = spectrum_core::settings::load_app_settings(&paths.settings_file())
            .ok()
            .map(|s| s.projects_dir)
            .filter(|d| !d.is_empty())
            .map_or_else(|| paths.projects_dir.clone(), PathBuf::from);
        let id = spectrum_core::project::read_meta(&root)?
            .map(|m| m.id)
            .unwrap_or_default();
        let engine = engine()?;
        let moved: Moved = spectrum_git::move_here(
            &root,
            &id,
            &parent,
            &paths.registry_file(),
            &engine.sync.home,
            &engine.sync.sync_roots,
        )?;
        // its SyncTeX names the old folder
        let _ = std::fs::remove_dir_all(paths.project_cache_dir(&id).join("synctex"));
        Ok::<_, GitError>(moved)
    });
    window
        .spawn(cx, async move |cx| {
            let moved = moving.await;
            let _ = cx.update(|window, cx| match moved {
                Ok(moved) => {
                    say(
                        window,
                        cx,
                        Key::GitMoved.fill(locale, &[("name", &project.name)]),
                        Tone::Success,
                    );
                    after(&Outcome::Moved(moved.root), window, cx);
                }
                Err(err) => {
                    say(
                        window,
                        cx,
                        Key::GitCouldntMove.fill(locale, &[("error", &err)]),
                        Tone::Error,
                    );
                    after(&Outcome::Stopped, window, cx);
                }
            });
        })
        .detach();
}

/// Sync with GitHub from a project's menu (2.8's `syncGitHub`): a linked project syncs; one GitHub has
/// from the other computer links, after its preview; any other is backed up to a new private repository,
/// after a yes. Signed out, `sign_in` opens Settings › GitHub.
pub fn sync_from_menu(
    project: Project,
    after: After,
    sign_in: SignIn,
    window: &mut Window,
    cx: &mut App,
) {
    let reading = hub(cx).update(cx, |hub, cx| hub.run(project.root.clone(), Job::Status, cx));
    window
        .spawn(cx, async move |cx| {
            let read = reading.await;
            let _ = cx.update(|window, cx| {
                let standing = match read {
                    Ok(Done::Status(standing)) => standing,
                    Ok(_) => return,
                    Err(err) => {
                        show_notice(window, cx, &err.notice(), Tone::Error);
                        return;
                    }
                };
                if !standing.signed_in {
                    sign_in(window, cx);
                    return;
                }
                let status = &standing.status;
                if let Some(why) = &status.refusal {
                    say(window, cx, why.clone(), Tone::Error);
                } else if status.linked {
                    let job = Job::Sync {
                        allow_deletions: false,
                    };
                    run(project, job, after, window, cx);
                } else if status.link.is_some() {
                    run(project, link_preview(None), after, window, cx);
                } else if let Some(app) = &status.sync_folder {
                    let why = tr_fill(cx, Key::GitInSyncApp, &[("app", app)]);
                    ask_move(project, Some(why), after, window, cx);
                } else {
                    let name = project.name.clone();
                    let (title, body, yes) = (
                        tr_fill(cx, Key::GitBackUpTitle, &[("name", &name)]),
                        tr(cx, Key::GitBackUpBody).into(),
                        tr(cx, Key::GitBackUp).into(),
                    );
                    ask(window, cx, title, body, yes, move |window, cx| {
                        let job = Job::BackUp {
                            label: String::new(),
                            idle: false,
                        };
                        run(project.clone(), job, after.clone(), window, cx);
                    });
                }
            });
        })
        .detach();
}
