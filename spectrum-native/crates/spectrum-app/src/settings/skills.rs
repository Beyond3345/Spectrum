//! Settings › Skills (session 6g): every skill in its group with a search, a switch for every project or the
//! open one, your own skills' files, Create / Add folder / Duplicate / Delete, and sharing with other agents.
//! Cards follow Blueprint 12's provider cards: a line mark on a pastel tile, the name with its author, the
//! status on the right, quiet pills under it.

use super::SettingsView;
use crate::instructions::skill_store;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement,
    SharedString, Styled, Window, div, prelude::*, px,
};
use spectrum_ai::StoreError;
use spectrum_ai::skills::{NewSkill, ShareStatus, Skill, SkillSource, group_skills, skill_id};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::{Input, InputEvent, InputState, Textarea};
use spectrum_ui::{
    PillButton, Segmented, SpectrumIcon, Tone, field_box, icon, setting_heading, setting_row,
    status_chip, toggle,
};
use std::path::PathBuf;
use std::rc::Rc;

/// What the pane shows besides the list.
#[derive(Default)]
pub(crate) enum SkillView {
    #[default]
    List,
    Create,
    /// A skill's files: the list, the one open and its text as last saved.
    Files {
        skill: Box<Skill>,
        files: Vec<String>,
        path: String,
        saved: Option<String>,
    },
}

/// The pane's own state.
#[derive(Default)]
pub(crate) struct SkillsState {
    pub list: Option<Vec<Skill>>,
    pub share: Option<ShareStatus>,
    /// Switches change the open project alone.
    pub in_project: bool,
    pub query: String,
    pub search: Option<Entity<InputState>>,
    pub view: SkillView,
    pub busy: bool,
}

fn tile(theme: &SpectrumTheme, own: bool) -> gpui_kit::Div {
    let calm = theme.toolbar(if own {
        ToolbarSlot::Figure
    } else {
        ToolbarSlot::Assistant
    });
    div()
        .flex_none()
        .size(px(30.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(calm.active)
        .child(icon(SpectrumIcon::Skills, 16., calm.fg))
}

fn card(theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(10.))
        .mb(px(8.))
        .rounded(px(RADIUS_CARD))
        .bg(theme.bg_subtle)
        .border_1()
        .border_color(theme.border)
}

fn plural(n: usize, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

impl SettingsView {
    /// The open project, whose own skill choices Settings can change (the shell sets it).
    pub fn set_project(&mut self, project: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.project != project {
            self.project = project;
            self.state.skills.in_project = false;
            self.state.skills.list = None;
            cx.notify();
        }
    }

    /// Opens a listed skill's files (tests, and a skill's link from elsewhere).
    pub fn open_skill(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let found = self
            .state
            .skills
            .list
            .as_ref()
            .and_then(|l| l.iter().find(|s| s.id == id).cloned());
        if let Some(skill) = found {
            self.open_files(skill, window, cx);
        }
    }

    /// Shows the form for a new skill of the user's own.
    pub fn new_skill(&mut self, cx: &mut Context<Self>) {
        self.forget_fields("skill-new");
        self.state.skills.view = SkillView::Create;
        cx.notify();
    }

    /// The skills as last listed (`None` while they are read).
    pub fn skills(&self) -> Option<&[Skill]> {
        self.state.skills.list.as_deref()
    }

    pub(super) fn load_skills(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        let project = self.project.clone();
        cx.spawn(async move |this, cx| {
            let (list, share) = cx
                .background_spawn(async move {
                    let store = skill_store(&paths);
                    let list = store.list(project.as_deref());
                    (list, store.share_status())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match list {
                    Ok(list) => this.state.skills.list = Some(list),
                    Err(err) => tracing::warn!(%err, "can't list the skills"),
                }
                this.state.skills.share = Some(share);
                this.state.skills.busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs a change to the skills off the UI thread, then lists them again; `then` gets its result.
    fn skill_change<T: Send + 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(spectrum_ai::skills::SkillStore) -> Result<T, StoreError> + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let paths = self.paths.clone();
        self.state.skills.busy = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let done = cx
                .background_spawn(async move { f(skill_store(&paths)) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                match done {
                    Ok(value) => then(this, value, window, cx),
                    Err(err) => Self::say(window, cx, &err.notice(), Tone::Error),
                }
                this.load_skills(cx);
            });
        })
        .detach();
    }

    fn switch_skill(
        &mut self,
        skill: &Skill,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = skill.id.clone();
        match (self.state.skills.in_project, self.project.clone()) {
            (true, Some(root)) => {
                // the same as Settings: the project follows Settings again
                let choice = (on != skill.enabled).then_some(on);
                self.skill_change(
                    window,
                    cx,
                    move |_| spectrum_ai::skills::set_project_skill(&root, &id, choice),
                    |_, (), _, _| {},
                );
            }
            _ => self.skill_change(
                window,
                cx,
                move |s| s.set_enabled(&id, on),
                |_, (), _, _| {},
            ),
        }
    }

    fn open_files(&mut self, skill: Skill, window: &mut Window, cx: &mut Context<Self>) {
        let id = skill.id.clone();
        self.skill_change(
            window,
            cx,
            move |s| {
                let files = s.files(&id)?;
                let text = s.read_file(&id, "SKILL.md").ok();
                Ok((files, text))
            },
            move |this, (files, text), _, cx| {
                this.forget_fields("skill-file");
                this.state.skills.view = SkillView::Files {
                    skill: Box::new(skill),
                    files: files.into_iter().map(|(p, _)| p).collect(),
                    path: "SKILL.md".into(),
                    saved: text,
                };
                cx.notify();
            },
        );
    }

    fn open_skill_file(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        let SkillView::Files { skill, .. } = &self.state.skills.view else {
            return;
        };
        let id = skill.id.clone();
        let rel = path.clone();
        self.skill_change(
            window,
            cx,
            move |s| s.read_file(&id, &rel).map(Some).or(Ok(None)),
            move |this, text, _, cx| {
                if let SkillView::Files {
                    path: open, saved, ..
                } = &mut this.state.skills.view
                {
                    *open = path;
                    *saved = text;
                }
                this.forget_fields("skill-file");
                cx.notify();
            },
        );
    }

    fn save_skill_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let SkillView::Files { skill, path, .. } = &self.state.skills.view else {
            return;
        };
        let (id, rel) = (skill.id.clone(), path.clone());
        let text = self.typed("skill-file", cx);
        let kept = text.clone();
        self.skill_change(
            window,
            cx,
            move |s| s.write_file(&id, &rel, &text),
            move |this, (), _, cx| {
                if let SkillView::Files { saved, .. } = &mut this.state.skills.view {
                    *saved = Some(kept);
                }
                cx.notify();
            },
        );
    }

    fn create_skill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.typed("skill-new-name", cx).trim().to_owned();
        let new = NewSkill {
            id: skill_id(&name),
            name,
            description: self.typed("skill-new-description", cx),
            body: self.typed("skill-new-body", cx),
        };
        if new.id.is_empty() || new.body.trim().is_empty() {
            Self::say(
                window,
                cx,
                &spectrum_core::UserNotice::new(
                    "A skill needs a name, a description and instructions",
                    "",
                ),
                Tone::Error,
            );
            return;
        }
        self.skill_change(
            window,
            cx,
            move |s| s.create(&new),
            |this, _, _, cx| {
                this.forget_fields("skill-new");
                this.state.skills.view = SkillView::List;
                cx.notify();
            },
        );
    }

    fn add_skill_folder(window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Add skill".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(folders))) = picked.await else {
                return;
            };
            let Some(folder) = folders.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.skill_change(window, cx, move |s| s.import(&folder), |_, _, _, _| {});
            });
        })
        .detach();
    }

    fn search_box(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(search) = &self.state.skills.search {
            return search.clone();
        }
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search skills"));
        let sub = cx.subscribe(&search, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.state.skills.query = input.read(cx).value().to_string();
                cx.notify();
            }
        });
        self.subscriptions.push(sub);
        self.state.skills.search = Some(search.clone());
        search
    }

    pub(super) fn skills_section(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match &self.state.skills.view {
            SkillView::Create => return self.create_form(theme, window, cx),
            SkillView::Files { .. } => return self.files_view(theme, window, cx),
            SkillView::List => {}
        }
        let busy = self.state.skills.busy;
        let search = self.search_box(window, cx);
        let in_project = self.state.skills.in_project && self.project.is_some();
        let mut out = div().flex().flex_col().child(setting_row(
            theme,
            "Skills",
            "Instructions in the Agent Skills format: a folder with a SKILL.md. The assistant sees each skill’s name and description and reads the rest when it needs it, or straight away when you type /skill-id. Local agents get the ones switched on in their private home.",
            false,
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(6.))
                .child(
                    PillButton::secondary("skills-add-folder", "Add folder…")
                        .icon(SpectrumIcon::FolderPlus)
                        .disabled(busy)
                        .on_click(cx.listener(|_, _, window, cx| Self::add_skill_folder(window, cx))),
                )
                .child(
                    PillButton::primary("skills-create", "Create skill")
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.forget_fields("skill-new");
                            this.state.skills.view = SkillView::Create;
                            cx.notify();
                        })),
                ),
        ));
        let scope = self.project.is_some().then(|| {
            Segmented::new("skills-scope")
                .item("All projects")
                .item("This project")
                .selected(usize::from(in_project))
                .on_select(cx.listener(|this, ix: &usize, _, cx| {
                    this.state.skills.in_project = *ix == 1;
                    cx.notify();
                }))
        });
        out = out.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .pt(px(10.))
                .child(
                    div().flex_1().min_w(px(180.)).child(
                        field_box(theme, 0.)
                            .w_full()
                            .gap(px(6.))
                            .child(icon(SpectrumIcon::Search, 13., theme.text_tertiary))
                            .child(div().flex_1().child(Input::new(&search).appearance(false))),
                    ),
                )
                .children(scope),
        );
        out = out.child(
            div()
                .px(px(8.))
                .pt(px(6.))
                .pb(px(4.))
                .text_size(px(11.))
                .text_color(theme.text_tertiary)
                .child(if in_project {
                    "Switches change this project alone. Its choices travel with the project."
                } else if self.project.is_some() {
                    "Switches change every project that hasn’t made its own choice."
                } else {
                    "Switches change every project. Open Settings from a project to change one project alone."
                }),
        );
        match &self.state.skills.list {
            None => {
                out = out.child(
                    div()
                        .p(px(8.))
                        .text_size(px(12.))
                        .text_color(theme.text_tertiary)
                        .child("Reading the skills…"),
                );
            }
            Some(list) => {
                let list = list.clone();
                let groups = group_skills(&list, &self.state.skills.query);
                if groups.is_empty() {
                    out = out.child(
                        div()
                            .p(px(8.))
                            .text_size(px(12.))
                            .text_color(theme.text_tertiary)
                            .child("No skills match."),
                    );
                }
                for (group, skills) in groups {
                    out = out.child(setting_heading(theme, group.to_uppercase()));
                    for skill in skills {
                        out = out.child(self.skill_card(skill, in_project, theme, cx));
                    }
                }
            }
        }
        out.child(self.share_rows(theme, cx)).into_any_element()
    }

    #[allow(clippy::too_many_lines)] // the card, its meta lines and its buttons
    fn skill_card(
        &self,
        skill: &Skill,
        in_project: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = self.state.skills.busy;
        let own = skill.source == SkillSource::Own;
        let on = if in_project {
            skill.project.unwrap_or(skill.enabled)
        } else {
            skill.enabled
        };
        let key = skill.id.clone();
        let meta = [
            skill.licence.clone(),
            if skill.version.is_empty() {
                String::new()
            } else {
                format!("Version {}", skill.version)
            },
            plural(skill.files, "file"),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        let toggled = skill.clone();
        let this = cx.entity().downgrade();
        let switch = toggle(
            SharedString::from(format!("skill-on-{key}")),
            on,
            format!(
                "Use {} {}",
                skill.name,
                if in_project {
                    "in this project"
                } else {
                    "in every project"
                }
            ),
            move |on, window, cx| {
                let skill = toggled.clone();
                let _ = this.update(cx, |this, cx| this.switch_skill(&skill, *on, window, cx));
            },
        );
        let files = skill.clone();
        let mut buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .child(
                PillButton::secondary(
                    SharedString::from(format!("skill-files-{key}")),
                    if own { "Edit files" } else { "Files" },
                )
                .icon(SpectrumIcon::FileText)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_files(files.clone(), window, cx);
                })),
            )
            .child({
                let id = skill.id.clone();
                PillButton::secondary(SharedString::from(format!("skill-copy-{key}")), "Duplicate")
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = id.clone();
                        this.skill_change(window, cx, move |s| s.duplicate(&id), |_, _, _, _| {});
                    }))
            });
        if own {
            let (id, name) = (skill.id.clone(), skill.name.clone());
            buttons = buttons.child(
                PillButton::danger(SharedString::from(format!("skill-delete-{key}")), "Delete")
                    .disabled(busy)
                    .on_click(cx.listener(move |_, _, window, cx| {
                        let id = id.clone();
                        let this = cx.entity().downgrade();
                        spectrum_ui::confirm(
                            window,
                            cx,
                            format!("Delete “{name}”?"),
                            "Its folder and every file in it are deleted from this computer. This can’t be undone.".into(),
                            "Delete".into(),
                            move |window, cx| {
                                let id = id.clone();
                                let _ = this.update(cx, |this, cx| {
                                    this.skill_change(window, cx, move |s| s.delete(&id), |_, (), _, _| {});
                                });
                            },
                        );
                    })),
            );
        }
        let follow = (in_project && skill.project.is_some()).then(|| {
            let id = skill.id.clone();
            let root = self.project.clone();
            PillButton::secondary(
                SharedString::from(format!("skill-follow-{key}")),
                "Follow Settings",
            )
            .disabled(busy)
            .on_click(cx.listener(move |this, _, window, cx| {
                let (id, root) = (id.clone(), root.clone());
                this.skill_change(
                    window,
                    cx,
                    move |_| match root {
                        Some(root) => spectrum_ai::skills::set_project_skill(&root, &id, None),
                        None => Ok(()),
                    },
                    |_, (), _, _| {},
                );
            }))
        });
        card(theme)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(tile(theme, own))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_x(px(6.))
                                    .text_size(px(12.5))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(skill.name.clone()),
                                    )
                                    .when(!skill.author.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_color(theme.text_tertiary)
                                                .child(format!("· {}", skill.author)),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text_secondary)
                                    .child(meta),
                            ),
                    )
                    .when(skill.project.is_some() && in_project, |d| {
                        d.child(status_chip(theme, false, "Changed for this project"))
                    })
                    .child(switch),
            )
            .when(!skill.description.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .line_clamp(3)
                        .child(skill.description.clone()),
                )
            })
            .when(!skill.compatibility.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text_tertiary)
                        .line_clamp(2)
                        .child(format!("Needs: {}", skill.compatibility)),
                )
            })
            .child(buttons.children(follow))
            .into_any_element()
    }

    fn share_rows(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let Some(share) = self.state.skills.share.clone() else {
            return div().into_any_element();
        };
        let linked = share.targets.iter().filter(|(_, _, l)| *l).count();
        let this = cx.entity().downgrade();
        let busy = self.state.skills.busy;
        let mut out = div()
            .flex()
            .flex_col()
            .child(setting_heading(theme, "SHARE WITH OTHER AGENTS"))
            .child(setting_row(
                theme,
                "Share skills with other agents on this computer",
                "Your own skills that are switched on, linked into the folders below where that agent’s folder already exists. Nothing already there is replaced. Agents started from Spectrum don’t need this.",
                false,
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(status_chip(
                        theme,
                        linked > 0,
                        format!("{linked} of {} linked", share.targets.len()),
                    ))
                    .child(toggle("skills-share", share.enabled, "Share skills", move |on, window, cx| {
                        let on = *on;
                        if busy {
                            return;
                        }
                        let _ = this.update(cx, |this, cx| {
                            this.skill_change(window, cx, move |s| s.set_sharing(on), |this, status, _, cx| {
                                this.state.skills.share = Some(status);
                                cx.notify();
                            });
                        });
                    })),
            ));
        for (target, present, linked) in share.targets {
            let home = std::env::home_dir().unwrap_or_default();
            let shown = target.dir.strip_prefix(&home).map_or_else(
                |_| target.dir.display().to_string(),
                |rel| format!("~/{}", rel.display()),
            );
            let state = if linked {
                "Linked"
            } else if present {
                "Not linked"
            } else {
                "Not on this computer"
            };
            out = out.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .py(px(7.))
                    .border_b_1()
                    .border_color(theme.border)
                    .text_size(px(12.))
                    .child(icon(SpectrumIcon::Folder, 13., theme.text_tertiary))
                    .child(
                        div()
                            .w(px(56.))
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .child(target.agent),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(spectrum_theme::editor_font_family())
                            .text_size(px(11.))
                            .text_color(theme.text_secondary)
                            .child(shown),
                    )
                    .child(status_chip(theme, linked, state)),
            );
        }
        out.into_any_element()
    }

    fn create_form(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let nothing: super::Commit = Rc::new(|_, _, _, _| {});
        let name = self.input(
            "skill-new-name",
            "",
            "Lab style guide",
            false,
            nothing.clone(),
            window,
            cx,
        );
        let description = self.textarea(
            "skill-new-description",
            "",
            "What it does and when to use it",
            nothing.clone(),
            window,
            cx,
        );
        let body = self.textarea(
            "skill-new-body",
            "",
            "In Markdown, saved as the skill’s SKILL.md",
            nothing,
            window,
            cx,
        );
        let id = skill_id(&name.read(cx).value());
        let label = |text: &'static str| {
            div()
                .pt(px(6.))
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .child(text)
        };
        let hint = |text: SharedString| {
            div()
                .text_size(px(11.))
                .text_color(theme.text_tertiary)
                .child(text)
        };
        card(theme)
            .m(px(8.))
            .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child("New skill"))
            .child(label("Name"))
            .child(field_box(theme, 0.).w_full().child(Input::new(&name).appearance(false)))
            .child(hint(if id.is_empty() {
                "Its folder is named from this.".into()
            } else {
                format!("Saved as {id}/SKILL.md").into()
            }))
            .child(label("Description"))
            .child(Textarea::new(&description))
            .child(hint(
                "The assistant reads only this until it needs the skill, so name the tasks it’s for.".into(),
            ))
            .child(label("Instructions"))
            .child(Textarea::new(&body))
            .child(
                div()
                    .pt(px(6.))
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(PillButton::secondary("skill-new-cancel", "Cancel").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.state.skills.view = SkillView::List;
                            cx.notify();
                        },
                    )))
                    .child(
                        PillButton::primary("skill-new-save", "Create skill")
                            .disabled(self.state.skills.busy)
                            .on_click(cx.listener(|this, _, window, cx| this.create_skill(window, cx))),
                    ),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // the back bar, the file list and the editor
    fn files_view(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let SkillView::Files {
            skill,
            files,
            path,
            saved,
        } = &self.state.skills.view
        else {
            return div().into_any_element();
        };
        let (skill, files, path, saved) =
            (skill.clone(), files.clone(), path.clone(), saved.clone());
        let own = skill.source == SkillSource::Own;
        let nothing: super::Commit = Rc::new(|_, _, _, _| {});
        let text = saved.clone().unwrap_or_default();
        let area = self.textarea("skill-file", &text, "", nothing, window, cx);
        let back = cx.listener(move |this, _, window, cx| {
            let changed = own
                && matches!(&this.state.skills.view, SkillView::Files { saved: Some(saved), .. }
                    if *saved != this.typed("skill-file", cx));
            let leave = |this: &mut Self, cx: &mut Context<Self>| {
                this.state.skills.view = SkillView::List;
                this.forget_fields("skill-file");
                cx.notify();
            };
            if changed {
                let this = cx.entity().downgrade();
                spectrum_ui::confirm(
                    window,
                    cx,
                    "Discard your changes?".into(),
                    "The file’s unsaved changes are lost.".into(),
                    "Discard".into(),
                    move |_, cx| {
                        let _ = this.update(cx, |this, cx| leave(this, cx));
                    },
                );
            } else {
                leave(this, cx);
            }
        });
        let mut list = div()
            .id("skill-file-list")
            .w(px(180.))
            .flex_none()
            .max_h(px(420.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.));
        for (ix, file) in files.iter().enumerate() {
            let on = *file == path;
            let open = file.clone();
            let hover = theme.bg_hover;
            list = list.child(
                div()
                    .id(SharedString::from(format!("skill-file-{ix}")))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .text_size(px(12.))
                    .cursor_pointer()
                    .when(on, |d| d.bg(theme.toolbar(ToolbarSlot::Assistant).active))
                    .when(!on, |d| d.hover(move |s| s.bg(hover)))
                    .child(icon(SpectrumIcon::FileText, 13., theme.text_tertiary))
                    .child(div().min_w_0().truncate().child(file.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if !on {
                            this.open_skill_file(open.clone(), window, cx);
                        }
                    })),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .child(PillButton::secondary("skill-files-back", "Skills").on_click(back))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(120.))
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(skill.name.clone()),
                    )
                    .when(!own, |d| {
                        d.child(status_chip(theme, false, "Built in: duplicate it to make changes"))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .px(px(8.))
                    .child(list)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(260.))
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_family(spectrum_theme::editor_font_family())
                                    .text_color(theme.text_tertiary)
                                    .child(path.clone()),
                            )
                            .child(if saved.is_some() {
                                Textarea::new(&area).disabled(!own).into_any_element()
                            } else {
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.text_tertiary)
                                    .child("This file can’t be shown: it isn’t text, or it’s over 1 MB.")
                                    .into_any_element()
                            }),
                    ),
            )
            .when(own, |d| {
                d.child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .px(px(8.))
                        .child(
                            PillButton::secondary("skill-file-revert", "Revert")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.forget_fields("skill-file");
                                    cx.notify();
                                })),
                        )
                        .child(
                            PillButton::primary("skill-file-save", "Save")
                                .on_click(cx.listener(|this, _, window, cx| this.save_skill_file(window, cx))),
                        ),
                )
            })
            .into_any_element()
    }
}
