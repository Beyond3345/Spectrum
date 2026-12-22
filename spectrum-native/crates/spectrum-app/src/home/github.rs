//! Home's GitHub view (2.8's `GitHubView.tsx`, in Blueprint 4's list rows): the user's repositories that
//! are Spectrum projects. One linked here shows how it stands, one whose project is here but not linked
//! offers Link…, and one not on this computer Get from GitHub, which clones it into the projects folder
//! with its own id. Also a project's Sync with GitHub (its ··· menu).

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Task,
    Window, div, prelude::*, px,
};
use spectrum_git::GitError;
use spectrum_i18n::shell::Key as K;
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme, ToolbarSlot, editor_font_family};
use spectrum_ui::menu::{PopupMenu, PopupMenuItem};
use spectrum_ui::{IconName, PillButton, SpectrumIcon, Tone, icon, icon_menu_button, more_dots};
use spectrum_ui::{tr, tr_fill};

use super::{HomeEvent, HomeView, Place, ProjectCard, time_ago};
use crate::github::flow::{self, After, Outcome, Project, say};
use crate::github::{Job, RepoRow, hub, standing_line};
use crate::tags::{badge, hue};

/// What the view has read.
#[derive(Default)]
pub(super) struct GitHubView {
    /// `None` until the first answer.
    rows: Option<Vec<RepoRow>>,
    signed_out: bool,
    error: Option<String>,
    /// The repository a Get, Link or Sync is running for (`owner/repo`).
    busy: Option<String>,
    reading: Option<Task<()>>,
}

fn key(row: &RepoRow) -> String {
    format!("{}/{}", row.repo.owner, row.repo.repo)
}

impl HomeView {
    /// Reads the user's repositories again.
    pub fn load_github(&mut self, cx: &mut Context<Self>) {
        let reading = hub(cx).update(cx, |hub, cx| hub.repos(self.paths.registry_file(), cx));
        self.github.reading = Some(cx.spawn(async move |this, cx| {
            let read = reading.await;
            let _ = this.update(cx, |this, cx| {
                this.github.reading = None;
                this.github.busy = None;
                match read {
                    Ok(rows) => {
                        this.github.rows = Some(rows);
                        this.github.signed_out = false;
                        this.github.error = None;
                    }
                    Err(GitError::SignedOut | GitError::SignInAgain) => {
                        this.github.rows = None;
                        this.github.signed_out = true;
                        this.github.error = None;
                    }
                    Err(err) => this.github.error = Some(err.words()),
                }
                cx.notify();
            });
        }));
    }

    /// The repositories the view lists, once read.
    pub fn github_rows(&self) -> Option<&[RepoRow]> {
        self.github.rows.as_deref()
    }

    /// Shows `rows` without asking GitHub (snapshots and tests).
    pub fn set_github_rows(&mut self, rows: Vec<RepoRow>, cx: &mut Context<Self>) {
        self.github = GitHubView {
            rows: Some(rows),
            ..GitHubView::default()
        };
        cx.notify();
    }

    /// Shows the view as it is signed out (snapshots and tests).
    pub fn set_github_signed_out(&mut self, cx: &mut Context<Self>) {
        self.github = GitHubView {
            signed_out: true,
            ..GitHubView::default()
        };
        cx.notify();
    }

    /// After a task: the repositories and the projects are read again.
    fn github_after(cx: &mut Context<Self>) -> After {
        let this = cx.entity().downgrade();
        Rc::new(
            move |outcome: &Outcome, window: &mut Window, cx: &mut App| {
                // not an end yet
                if matches!(outcome, Outcome::Moving) {
                    return;
                }
                let _ = this.update(cx, |this, cx| {
                    this.github.busy = None;
                    this.reload(window, cx);
                    if this.place == Place::GitHub {
                        this.load_github(cx);
                    }
                    cx.notify();
                });
            },
        )
    }

    fn open_github_settings(window: &mut Window, cx: &mut App) {
        cx.set_global(crate::settings::OpenAt(
            crate::settings::catalogue::Pane::GitHub,
        ));
        window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
    }

    /// A project's Sync with GitHub (P27): sync when it's linked, Link… when GitHub has it from the other
    /// computer, else back it up to a new private repository after a yes.
    pub(super) fn sync_project(
        &mut self,
        p: &ProjectCard,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = Project {
            root: p.path.clone(),
            name: p.name.clone(),
        };
        let after = Self::github_after(cx);
        flow::sync_from_menu(
            project,
            after,
            Rc::new(Self::open_github_settings),
            window,
            cx,
        );
    }

    fn get_from_github(&mut self, row: &RepoRow, window: &mut Window, cx: &mut Context<Self>) {
        self.github.busy = Some(key(row));
        let parent = spectrum_core::settings::load_app_settings(&self.paths.settings_file())
            .ok()
            .map(|s| s.projects_dir)
            .filter(|d| !d.is_empty())
            .map_or_else(|| self.paths.projects_dir.clone(), PathBuf::from);
        let getting = hub(cx).update(cx, |hub, cx| {
            hub.get(
                row.repo.owner.clone(),
                row.repo.repo.clone(),
                parent,
                self.paths.registry_file(),
                cx,
            )
        });
        let name = row.repo.name.clone();
        cx.spawn_in(window, async move |this, cx| {
            let got = getting.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match got {
                    Ok(_) => {
                        let line = tr_fill(cx, K::RepoHereNow, &[("name", &name)]);
                        say(window, cx, line, Tone::Success);
                    }
                    Err(err) => spectrum_ui::show_notice(window, cx, &err.notice(), Tone::Error),
                }
                this.github.busy = None;
                this.reload(window, cx);
                this.load_github(cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn run_for_repo(
        &mut self,
        row: &RepoRow,
        job: Job,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = row.local.clone() else {
            return;
        };
        self.github.busy = Some(key(row));
        let project = Project {
            root,
            name: row.repo.name.clone(),
        };
        let after = Self::github_after(cx);
        flow::run(project, job, after, window, cx);
        cx.notify();
    }

    fn link_repo(&mut self, row: &RepoRow, window: &mut Window, cx: &mut Context<Self>) {
        let job = Job::Link {
            target: Some(spectrum_git::RepoRef {
                owner: row.repo.owner.clone(),
                repo: row.repo.repo.clone(),
            }),
            preview: true,
            allow_deletions: false,
        };
        self.run_for_repo(row, job, window, cx);
    }

    fn sync_repo(&mut self, row: &RepoRow, window: &mut Window, cx: &mut Context<Self>) {
        let job = Job::Sync {
            allow_deletions: false,
        };
        self.run_for_repo(row, job, window, cx);
    }

    fn repo_menu(
        entity: &gpui_kit::Entity<Self>,
        row: &RepoRow,
        menu: PopupMenu,
        cx: &gpui_kit::App,
    ) -> PopupMenu {
        let item = |label: K, f: fn(&mut Self, &RepoRow, &mut Window, &mut Context<Self>)| {
            let (entity, row) = (entity.clone(), row.clone());
            PopupMenuItem::new(tr(cx, label)).on_click(move |_, window, cx| {
                entity.update(cx, |this, cx| f(this, &row, window, cx));
            })
        };
        let mut menu = menu.min_w(px(200.));
        if row.linked {
            menu = menu
                .item(item(K::Open, |this, row, _, cx| {
                    if let Some(root) = row.local.clone() {
                        cx.emit(HomeEvent::Open(root));
                    }
                    let _ = this;
                }))
                .item(item(K::CmdSyncGithub, Self::sync_repo));
        } else if row.local.is_some() {
            menu = menu.item(item(K::Link, Self::link_repo));
        } else {
            menu = menu.item(item(K::GetFromGithub, Self::get_from_github));
        }
        let url = row.repo.url.clone();
        menu.separator().item(
            PopupMenuItem::new(tr(cx, K::OpenOnGithub)).on_click(move |_, _, cx| cx.open_url(&url)),
        )
    }

    fn repo_row(
        &self,
        ix: usize,
        row: &RepoRow,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = self.github.busy.as_deref() == Some(key(row).as_str());
        let any_busy = self.github.busy.is_some();
        let indigo = hue(theme, ToolbarSlot::Tools);
        let mut path = key(row);
        if row.local.is_none() {
            path = tr_fill(cx, K::RepoNotHere, &[("path", &path)]);
        }
        if row.linked {
            let standing = standing_line(spectrum_ui::locale(cx), row.ahead, row.behind)
                .unwrap_or_else(|| tr(cx, K::UpToDateWhenChecked).into());
            path = tr_fill(
                cx,
                K::RepoStanding,
                &[("path", &path), ("standing", &standing)],
            );
        }
        let (for_get, for_link) = (row.clone(), row.clone());
        let action: Option<AnyElement> = if busy {
            Some(icon(SpectrumIcon::Spinner, 14., theme.text_tertiary).into_any_element())
        } else if row.local.is_none() {
            Some(
                PillButton::secondary(
                    SharedString::from(format!("repo-get-{ix}")),
                    tr(cx, K::GetFromGithub),
                )
                .disabled(any_busy)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.get_from_github(&for_get, window, cx);
                }))
                .into_any_element(),
            )
        } else if row.linked {
            None
        } else {
            Some(
                PillButton::secondary(
                    SharedString::from(format!("repo-link-{ix}")),
                    tr(cx, K::Link),
                )
                .disabled(any_busy)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.link_repo(&for_link, window, cx);
                }))
                .into_any_element(),
            )
        };
        let (entity, menu_row) = (cx.entity(), row.clone());
        let more = icon_menu_button(
            SharedString::from(format!("repo-more-{ix}")),
            tr(cx, K::RepoActions),
            div()
                .px(px(4.))
                .py(px(6.))
                .child(more_dots(theme.text_tertiary)),
            move |menu, _, cx| Self::repo_menu(&entity, &menu_row, menu, cx),
        );
        let hover = theme.bg_hover;
        let open = row.local.clone().filter(|_| row.linked);
        let when = time_ago(&row.repo.pushed_at, std::time::SystemTime::now());
        div()
            .id(("repo", ix))
            .min_h(px(48.))
            .px(px(10.))
            .py(px(5.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(RADIUS_CONTROL))
            .hover(move |s| s.bg(hover))
            .when(row.local.is_none(), |d| d.opacity(0.85))
            .when_some(open, |d, root| {
                d.cursor_pointer().on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(HomeEvent::Open(root.clone()));
                }))
            })
            .child(icon(SpectrumIcon::Github, 18., indigo.fg))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(row.repo.name.clone()),
                            )
                            .when(!row.repo.private, |d| {
                                d.child(badge(
                                    tr(cx, K::BadgePublic),
                                    hue(theme, ToolbarSlot::Figure),
                                ))
                            }),
                    )
                    .child(
                        div()
                            .truncate()
                            .font_family(editor_font_family())
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(path),
                    ),
            )
            .children(action)
            .child(
                div()
                    .flex_none()
                    .w(px(96.))
                    .text_size(px(12.))
                    .text_color(theme.text_tertiary)
                    .truncate()
                    .child(when),
            )
            .child(more)
            .into_any_element()
    }

    /// The rows the search leaves.
    fn shown_repos(&self, cx: &App) -> Vec<RepoRow> {
        let q = self.query(cx).to_lowercase();
        self.github
            .rows
            .iter()
            .flatten()
            .filter(|r| {
                q.is_empty()
                    || r.repo.name.to_lowercase().contains(&q)
                    || r.repo.repo.to_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }

    pub(super) fn github_count(&self, cx: &App) -> usize {
        self.shown_repos(cx).len()
    }

    fn github_note(
        theme: &SpectrumTheme,
        glyph: spectrum_ui::Icon,
        title: String,
        line: String,
        button: Option<AnyElement>,
    ) -> AnyElement {
        div()
            .flex_1()
            .px(px(24.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .child(icon(glyph, 30., theme.text_tertiary))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .max_w(px(460.))
                    .text_size(px(13.))
                    .text_color(theme.text_tertiary)
                    .child(line),
            )
            .children(button)
            .into_any_element()
    }

    /// The view's body, under Home's toolbar.
    pub(super) fn github_body(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        if self.github.signed_out {
            return Self::github_note(
                theme,
                SpectrumIcon::Github.into(),
                tr(cx, K::SignInGithub).into(),
                tr(cx, K::SignInGithubDetail).into(),
                Some(
                    PillButton::secondary("github-view-settings", tr(cx, K::SettingsGithub))
                        .on_click(|_, window, cx| Self::open_github_settings(window, cx))
                        .into_any_element(),
                ),
            );
        }
        if let (Some(error), None) = (&self.github.error, &self.github.rows) {
            return Self::github_note(
                theme,
                IconName::TriangleAlert.into(),
                tr(cx, K::CouldntReachGithub).into(),
                error.clone(),
                Some(
                    PillButton::secondary("github-view-again", tr(cx, K::TryAgain))
                        .on_click(cx.listener(|this, _, _, cx| this.load_github(cx)))
                        .into_any_element(),
                ),
            );
        }
        if self.github.rows.is_none() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .text_size(px(13.))
                .text_color(theme.text_tertiary)
                .child(icon(SpectrumIcon::Spinner, 14., theme.text_tertiary))
                .child(tr(cx, K::AskingGithub))
                .into_any_element();
        }
        let query = self.query(cx);
        let shown = self.shown_repos(cx);
        if shown.is_empty() {
            let (title, line) = if query.is_empty() {
                (
                    tr(cx, K::NoGithubProjects).to_owned(),
                    tr(cx, K::NoGithubProjectsDetail).to_owned(),
                )
            } else {
                (
                    tr_fill(cx, K::NoResultsFor, &[("query", &query.trim())]),
                    String::new(),
                )
            };
            return Self::github_note(theme, SpectrumIcon::Github.into(), title, line, None);
        }
        let rows: Vec<AnyElement> = shown
            .iter()
            .enumerate()
            .map(|(ix, row)| self.repo_row(ix, row, theme, cx))
            .collect();
        div()
            .id("home-repos")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(rows)
            .into_any_element()
    }
}
