//! Tools › GitHub (2.8's `GitHubTab.tsx`, in Blueprint 7's rows): how the project stands on GitHub, with
//! Sync, Pull, Back up… and Open on GitHub once it's linked, Back up to GitHub (a private repository) or
//! Link… before, the question for a shared repository, and the warning for a project in a sync app's
//! folder. The panel only shows and asks; the workspace runs what it emits (it saves first).

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    IntoElement, ParentElement, Render, ScrollHandle, SharedString, Styled, Subscription, Task,
    Window, div, prelude::*, px,
};
use spectrum_theme::{SpectrumTheme, ToolsTab, editor_font_family};
use spectrum_ui::{Icon, IconName, SpectrumIcon, icon};

use super::{Done, Hub, HubEvent, Job, Standing, count};
use crate::tags::{Look, tag};

/// The backup a minute after typing stops happens without the tab, so it reads again now and then.
const READ_EVERY: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHubPanelEvent {
    Sync,
    Pull,
    /// Back up…, which asks for a label first.
    BackUp,
    /// Back up to GitHub: a private repository for a project that has none.
    Create,
    Link,
    MoveHere,
    Initialise,
    /// The answer for a shared repository.
    Personal(bool),
    OpenSettings,
    OpenOnGitHub(String),
}

pub struct GitHubPanel {
    root: PathBuf,
    hub: Entity<Hub>,
    standing: Option<Standing>,
    error: Option<String>,
    focus_handle: FocusHandle,
    scroll: ScrollHandle,
    reading: Option<Task<()>>,
    _poll: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<GitHubPanelEvent> for GitHubPanel {}

impl Focusable for GitHubPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// "3 commits to back up · 1 commit to pull", or `None` when there are none either way.
pub(crate) fn standing_line(ahead: usize, behind: usize) -> Option<String> {
    let parts: Vec<String> = [
        (ahead > 0).then(|| format!("{} to back up", count(ahead, "commit", "commits"))),
        (behind > 0).then(|| format!("{} to pull", count(behind, "commit", "commits"))),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn ago(iso: &str) -> String {
    crate::home::time_ago(iso, std::time::SystemTime::now()).to_lowercase()
}

impl GitHubPanel {
    pub fn new(root: PathBuf, hub: Entity<Hub>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&hub, |this, _, event: &HubEvent, cx| {
            let (HubEvent::Changed(root) | HubEvent::Pulled { root, .. }) = event;
            if *root == this.root {
                // a task finished: how the project stands has changed
                if this.hub.read(cx).running(&this.root).is_none() {
                    this.read(cx);
                }
                cx.notify();
            }
        });
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(READ_EVERY).await;
                if this.update(cx, Self::read).is_err() {
                    break;
                }
            }
        });
        let mut this = Self {
            root,
            hub,
            standing: None,
            error: None,
            focus_handle: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            reading: None,
            _poll: poll,
            _subscriptions: vec![subscription],
        };
        this.read(cx);
        this
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// How the project stands, as last read.
    pub fn standing(&self) -> Option<&Standing> {
        self.standing.as_ref()
    }

    /// Shows `standing` without asking (snapshots and tests).
    pub fn set_standing(&mut self, standing: Standing, cx: &mut Context<Self>) {
        self.reading = None;
        self.standing = Some(standing);
        self.error = None;
        cx.notify();
    }

    /// Reads how the project stands again (checking GitHub when signed in).
    pub fn read(&mut self, cx: &mut Context<Self>) {
        let status = self
            .hub
            .update(cx, |hub, cx| hub.run(self.root.clone(), Job::Status, cx));
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = status.await;
            let _ = this.update(cx, |this, cx| {
                match read {
                    Ok(Done::Status(standing)) => {
                        this.standing = Some(*standing);
                        this.error = None;
                    }
                    Ok(_) => {}
                    Err(err) => this.error = Some(err.to_string()),
                }
                this.reading = None;
                cx.notify();
            });
        }));
    }

    fn busy(&self, cx: &App) -> Option<&'static str> {
        self.hub.read(cx).running(&self.root)
    }

    /// A row's button: the tab's tint for what the row is for, plain for the rest; a spinner while its
    /// task runs, dimmed while any does.
    #[allow(clippy::too_many_arguments)]
    fn button(
        &self,
        id: &'static str,
        label: &'static str,
        glyph: Option<Icon>,
        main: bool,
        task: &'static str,
        event: GitHubPanelEvent,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let calm = theme.tools_tab(ToolsTab::Github);
        let busy = self.busy(cx);
        let (look, colour) = if main {
            (Look::Tint(calm), calm.fg)
        } else {
            (Look::Plain, theme.text_secondary)
        };
        let glyph = if busy == Some(task) {
            Some(SpectrumIcon::Spinner.into())
        } else {
            glyph
        };
        tag(id, "", look, theme)
            .children(glyph.map(|g| icon(g, 11., colour)))
            .child(label)
            .when(busy.is_some(), |d| d.opacity(0.45))
            .when(busy.is_none(), |d| {
                d.on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
            })
            .into_any_element()
    }

    /// One of the tab's rows: an icon and a bold title on the subtle surface, what it means under it, and
    /// its buttons, which wrap when the panel is narrow.
    fn card(
        id: &'static str,
        glyph: Icon,
        colour: gpui_kit::Hsla,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        buttons: Vec<AnyElement>,
        theme: &SpectrumTheme,
    ) -> AnyElement {
        // the words take the row's width and the buttons sit at its end; in a narrow panel they wrap under
        div()
            .id(id)
            .px(px(9.))
            .py(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(10.))
            .gap_y(px(5.))
            .rounded(px(8.))
            .bg(theme.bg_subtle)
            .text_size(px(11.5))
            .child(
                div()
                    .flex_1()
                    .min_w(px(240.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(icon(glyph, 13., colour))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text)
                                    .child(title.into()),
                            ),
                    )
                    .child(
                        div()
                            .text_color(theme.text_secondary)
                            .line_height(px(16.))
                            .child(detail.into()),
                    ),
            )
            .when(!buttons.is_empty(), |d| {
                d.child(
                    div()
                        .flex_none()
                        .max_w_full()
                        .flex()
                        .flex_wrap()
                        .gap(px(5.))
                        .children(buttons),
                )
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)]
    fn cards(
        &self,
        s: &Standing,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        use GitHubPanelEvent as E;
        let calm = theme.tools_tab(ToolsTab::Github);
        let hub = self.hub.read(cx);
        let (problem, left) = (
            hub.problem(&self.root).cloned(),
            hub.left_out(&self.root).to_vec(),
        );
        let st = &s.status;
        let repo_name = st.link.as_ref().map(|l| format!("{}/{}", l.owner, l.repo));
        let settings = |this: &Self, cx: &mut Context<Self>| {
            this.button(
                "github-settings",
                "Settings › GitHub…",
                None,
                false,
                "",
                E::OpenSettings,
                theme,
                cx,
            )
        };
        let mut out = Vec::new();
        if let Some(why) = &st.refusal {
            out.push(Self::card(
                "github-refusal",
                IconName::TriangleAlert.into(),
                theme.amber,
                "Spectrum leaves this repository alone",
                why.clone(),
                Vec::new(),
                theme,
            ));
        }
        if let Some(app) = st.sync_folder.as_ref().filter(|_| !st.linked) {
            out.push(Self::card(
                "github-sync-folder",
                IconName::TriangleAlert.into(),
                theme.amber,
                format!("In {app}"),
                format!(
                    "Sync apps damage Git repositories, so Spectrum won’t back this project up to GitHub from {app}. Move it to this computer first: Spectrum copies it into your projects folder, and the copy in {app} stays as it is."
                ),
                vec![self.button(
                    "github-move",
                    "Move to this computer…",
                    None,
                    true,
                    "move",
                    E::MoveHere,
                    theme,
                    cx,
                )],
                theme,
            ));
        }
        if let Some(problem) = &problem {
            let title = match &st.last_backup {
                Some(at) => format!("Not backed up since {}", ago(at)),
                None => "Not backed up yet".to_owned(),
            };
            let sign_in = problem.message.to_lowercase().contains("sign in");
            out.push(Self::card(
                "github-problem",
                IconName::TriangleAlert.into(),
                if problem.waiting {
                    theme.amber
                } else {
                    theme.red
                },
                title,
                problem.message.clone(),
                if sign_in {
                    vec![settings(self, cx)]
                } else {
                    Vec::new()
                },
                theme,
            ));
        }
        if !s.signed_in {
            out.push(Self::card(
                "github-sign-in",
                SpectrumIcon::Github.into(),
                calm.fg,
                "Keep this project on GitHub",
                "Projects go between your computers through GitHub. Sign in to GitHub first.",
                vec![settings(self, cx)],
                theme,
            ));
        }
        if let (true, true, Some(name)) = (s.signed_in, st.linked, &repo_name) {
            let mut detail = standing_line(st.ahead, st.behind).unwrap_or_else(|| {
                if left.is_empty() {
                    "Up to date with GitHub".to_owned()
                } else {
                    format!("Not on GitHub: {}", left.join("; "))
                }
            });
            if let Some(at) = &st.last_backup {
                detail = format!("{detail} · Last change on GitHub {}", ago(at));
            }
            let mut buttons = vec![
                self.button(
                    "github-sync",
                    "Sync",
                    Some(SpectrumIcon::Refresh.into()),
                    true,
                    "sync",
                    E::Sync,
                    theme,
                    cx,
                ),
                self.button(
                    "github-pull",
                    "Pull",
                    Some(SpectrumIcon::Download.into()),
                    false,
                    "pull",
                    E::Pull,
                    theme,
                    cx,
                ),
                self.button(
                    "github-backup",
                    "Back up…",
                    Some(IconName::Upload.into()),
                    false,
                    "backup",
                    E::BackUp,
                    theme,
                    cx,
                ),
            ];
            if let Some(url) = &s.url {
                // a link, not a task: it stays live while one runs
                let url = url.clone();
                buttons.push(
                    tag("github-open", "", Look::Plain, theme)
                        .child(icon(IconName::Globe, 11., theme.text_secondary))
                        .child("Open on GitHub")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(E::OpenOnGitHub(url.clone()));
                        }))
                        .into_any_element(),
                );
            }
            out.push(Self::card(
                "github-linked",
                SpectrumIcon::Github.into(),
                calm.fg,
                name.clone(),
                detail,
                buttons,
                theme,
            ));
            if st.ask_personal {
                out.push(Self::card(
                    "github-shared",
                    IconName::Info.into(),
                    calm.fg,
                    "Shared repository",
                    format!(
                        "{name} is public or has other collaborators, so this project’s chats, to-dos, PDF notes and research sessions stay on your computers. Back them up there too?"
                    ),
                    vec![
                        self.button(
                            "github-personal-yes",
                            "Back them up",
                            None,
                            false,
                            "personal",
                            E::Personal(true),
                            theme,
                            cx,
                        ),
                        self.button(
                            "github-personal-no",
                            "Leave them out",
                            None,
                            false,
                            "personal",
                            E::Personal(false),
                            theme,
                            cx,
                        ),
                    ],
                    theme,
                ));
            }
        }
        if let (true, false, Some(name), None) = (s.signed_in, st.linked, &repo_name, &st.refusal) {
            out.push(Self::card(
                "github-link",
                IconName::Link.into(),
                calm.fg,
                name.clone(),
                format!(
                    "This project is on GitHub as {name}, from your other computer. Link it to bring the two together: Spectrum shows what would come from GitHub before it writes anything."
                ),
                vec![self.button(
                    "github-link-go",
                    "Link…",
                    Some(IconName::Link.into()),
                    true,
                    "link",
                    E::Link,
                    theme,
                    cx,
                )],
                theme,
            ));
        }
        if s.signed_in
            && !st.linked
            && st.link.is_none()
            && st.refusal.is_none()
            && st.sync_folder.is_none()
        {
            let copy = st.copy_of.as_ref().map_or_else(String::new, |c| {
                format!(
                    "This is a copy of the project on GitHub as {}/{}. ",
                    c.owner, c.repo
                )
            });
            let mut buttons = vec![self.button(
                "github-create",
                "Back up to GitHub",
                Some(IconName::Upload.into()),
                true,
                "backup",
                E::Create,
                theme,
                cx,
            )];
            if !st.repo {
                buttons.push(self.button(
                    "github-init",
                    "Initialise only",
                    None,
                    false,
                    "init",
                    E::Initialise,
                    theme,
                    cx,
                ));
            }
            out.push(Self::card(
                "github-create-card",
                IconName::Upload.into(),
                calm.fg,
                "Back up to GitHub",
                format!(
                    "{copy}Spectrum makes a private repository for this project on your GitHub and keeps it up to date: it pulls when you open the project and backs up a minute after you stop typing."
                ),
                buttons,
                theme,
            ));
        }
        if !s.signed_in && !st.repo && st.sync_folder.is_none() {
            out.push(
                div()
                    .px(px(4.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child("Or make it a Git repository on this computer only:")
                    .child(self.button(
                        "github-init-only",
                        "Initialise",
                        None,
                        false,
                        "init",
                        E::Initialise,
                        theme,
                        cx,
                    ))
                    .into_any_element(),
            );
        }
        out
    }

    fn top_bar(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let linked = self.standing.as_ref().is_some_and(|s| s.status.linked);
        let checking = self.reading.is_some();
        let working = self.busy(cx).is_some();
        let what = match self.busy(cx) {
            Some("sync") => "Syncing…",
            Some("pull") => "Pulling…",
            Some("backup") => "Backing up…",
            Some("link") => "Linking…",
            Some("move") => "Moving…",
            Some(_) => "Working…",
            None if checking && self.standing.is_some() => "Checking GitHub…",
            None => "",
        };
        div()
            .flex_none()
            .px(px(8.))
            .pt(px(6.))
            .pb(px(2.))
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text)
                            .child("GitHub"),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_family(editor_font_family())
                            .text_size(px(11.))
                            .text_color(theme.text_secondary)
                            .child(what),
                    ),
            )
            .when(linked, |d| {
                d.child(
                    tag("github-check", "", Look::Plain, theme)
                        .child(icon(
                            if checking {
                                SpectrumIcon::Spinner
                            } else {
                                SpectrumIcon::Refresh
                            },
                            11.,
                            theme.text_secondary,
                        ))
                        .child("Check again")
                        .when(working || checking, |d| d.opacity(0.45))
                        .when(!working && !checking, |d| {
                            d.on_click(cx.listener(|this, _, _, cx| this.read(cx)))
                        }),
                )
            })
    }
}

impl Render for GitHubPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let small = |text: SharedString, colour| {
            div()
                .px(px(4.))
                .text_size(px(11.))
                .line_height(px(15.))
                .text_color(colour)
                .child(text)
        };
        let cards = match self.standing.clone() {
            Some(standing) => self.cards(&standing, &theme, cx),
            None => Vec::new(),
        };
        let loading = (self.standing.is_none() && self.error.is_none()).then(|| {
            div()
                .px(px(4.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icon(SpectrumIcon::Spinner, 12., theme.text_tertiary))
                .child(small("Reading the repository…".into(), theme.text_tertiary))
        });
        let error = self
            .error
            .clone()
            .map(|e| small(e.into(), theme.red).py(px(4.)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus_handle)
            .key_context("GitHubTab")
            .child(self.top_bar(&theme, cx))
            .child(
                div()
                    .id("github-rows")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(8.))
                    .pt(px(4.))
                    .pb(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .children(error)
                    .children(loading)
                    .children(cards)
                    .child(small(
                        "GitHub gets the sources, figures and .bib, with the project’s settings, chats, to-dos, PDF notes and research. Checkpoints, compiled PDFs, TeX’s build files, files that look like keys and files over 100 MB stay on this computer.".into(),
                        theme.text_tertiary,
                    )),
            )
    }
}
