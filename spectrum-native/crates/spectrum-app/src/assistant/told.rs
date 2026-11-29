//! What the Assistant is told besides the request (session 6g): the persona picked for the chat (its
//! instructions replace the default ones), a skill picked with `/` for one request, and the project's approved
//! `AGENTS.md` and remembered lines, last in the system text. The composer's chip row shows them: the persona
//! picker, the `AGENTS.md` chip (create, open, in use, Use it) and the picked skill; typing `/` lists the
//! skills on in the project.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::*, px,
};
use spectrum_ai::instructions::{INSTRUCTIONS_FILE, InstructionsStatus, starter_instructions};
use spectrum_ai::personas::{Persona, personas, resolve_instructions, user_instructions};
use spectrum_core::settings::AppSettings;
use spectrum_theme::{SpectrumTheme, ToolbarSlot};
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{Icon, IconName, SpectrumIcon, icon, menu_button, show_notice, tip};

use super::{AssistantEvent, AssistantPanel};
use crate::instructions::{ProjectLink, skill_store};

/// The project a request is about, read from the workspace when needed.
pub type ProjectFn = Rc<dyn Fn(&App) -> Option<ProjectLink>>;

/// A skill on in the project, for the `/` menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkillItem {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Default)]
pub(crate) struct Told {
    pub project: Option<ProjectFn>,
    /// The chat's persona; `None` for the default instructions.
    pub persona: Option<Persona>,
    /// `AGENTS.md` as last read.
    pub agents_md: InstructionsStatus,
    /// The approved `AGENTS.md` and the remembered lines, as last read.
    pub notes: String,
    pub skills: Vec<SkillItem>,
    /// The skill picked with `/` for the next request, with its instructions.
    pub skill: Option<(String, String)>,
    /// What follows a `/` at the start of the message box.
    pub slash: Option<String>,
}

/// The settings' personas (the starters while never set).
fn saved_personas(cx: &App) -> (Vec<Persona>, String) {
    cx.try_global::<crate::shell::Paths>()
        .and_then(|p| spectrum_core::settings::load_app_settings(&p.0.settings_file()).ok())
        .map_or_else(
            || (personas(&serde_json::Value::Null), String::new()),
            |s| (personas(&s.personas), s.default_instructions),
        )
}

impl AssistantPanel {
    /// Where the panel reads the project from (the workspace sets it); reads what it is told there.
    pub fn set_project(&mut self, project: ProjectFn, cx: &mut Context<Self>) {
        self.told.project = Some(project);
        self.refresh_told(cx);
    }

    /// Picks the chat's persona (`None`: the default instructions).
    pub fn set_persona(&mut self, persona: Option<Persona>, cx: &mut Context<Self>) {
        self.told.persona = persona;
        cx.notify();
    }

    pub fn persona(&self) -> Option<&Persona> {
        self.told.persona.as_ref()
    }

    /// The skill picked with `/` for the next request, if any.
    pub fn picked_skill(&self) -> Option<&str> {
        self.told.skill.as_ref().map(|(id, _)| id.as_str())
    }

    /// Puts `text` in the message box (a task from elsewhere, a test), as if typed.
    pub fn set_message(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |i, cx| i.set_value(text.to_owned(), window, cx));
        self.typed_changed(cx);
    }

    fn link(&self, cx: &App) -> Option<ProjectLink> {
        self.told.project.as_ref().and_then(|f| f(cx))
    }

    /// Reads `AGENTS.md`'s state, the project's notes and its skills again, off the UI thread. Deferred, as
    /// the workspace that asks is still being updated and the project is read from it.
    pub fn refresh_told(&mut self, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = this.update(cx, Self::read_told);
        });
    }

    fn read_told(&mut self, cx: &mut Context<Self>) {
        let (Some(link), Some(paths)) = (
            self.link(cx),
            cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()),
        ) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let (status, notes, skills) = cx
                .background_spawn(async move {
                    let rules = link.instructions();
                    let notes = spectrum_ai::instructions::project_notes(
                        &link.root,
                        &link.cache_dir,
                        &paths.data_dir,
                        &link.id,
                    );
                    let skills = skill_store(&paths)
                        .list(Some(&link.root))
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|s| s.active)
                        .map(|s| SkillItem {
                            id: s.id,
                            name: s.name,
                            description: s.description,
                        })
                        .collect();
                    (rules.status(), notes, skills)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.told.agents_md = status;
                this.told.notes = notes;
                this.told.skills = skills;
                cx.notify();
            });
        })
        .detach();
    }

    /// The system text's own part for a request: the persona's (or default) instructions and a `/` skill in
    /// their marked blocks, then the project's notes.
    pub(super) fn told_instructions(&self, settings: Option<&AppSettings>) -> String {
        let (list, default) = settings.map_or_else(
            || (Vec::new(), String::new()),
            |s| (personas(&s.personas), s.default_instructions.clone()),
        );
        let persona = self.told.persona.as_ref().map(|p| p.id.as_str());
        let text = resolve_instructions(&list, &default, persona);
        let skill = self
            .told
            .skill
            .as_ref()
            .map(|(id, body)| (id.as_str(), body.as_str()));
        [user_instructions(&text, skill), self.told.notes.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// The skills matching what follows the `/`, while one is being typed.
    pub(super) fn slash_matches(&self) -> Vec<SkillItem> {
        let Some(query) = &self.told.slash else {
            return Vec::new();
        };
        let query = query.to_lowercase();
        self.told
            .skills
            .iter()
            .filter(|s| s.id.contains(&query) || s.name.to_lowercase().contains(&query))
            .take(6)
            .cloned()
            .collect()
    }

    /// The message box changed: a `/word` alone at its start opens the skills menu.
    pub(super) fn typed_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        let slash = text
            .strip_prefix('/')
            .filter(|rest| !rest.contains(char::is_whitespace))
            .map(str::to_owned);
        if slash != self.told.slash {
            self.told.slash = slash;
            cx.notify();
        }
    }

    /// Picks a skill for the next request: its instructions are read now, off the UI thread.
    pub fn pick_skill(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.told.slash = None;
        self.input.update(cx, |i, cx| i.set_value("", window, cx));
        let (Some(paths), root) = (
            cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()),
            self.link(cx).map(|l| l.root),
        ) else {
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_spawn(async move { skill_store(&paths).picked(&id, root.as_deref()) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match picked {
                Ok(skill) => {
                    this.told.skill = Some(skill);
                    cx.notify();
                }
                Err(err) => show_notice(window, cx, &err.notice(), spectrum_ui::Tone::Error),
            });
        })
        .detach();
    }

    /// `AGENTS.md`'s chip: opens the file, or offers to make one to start from (approved, as the user's).
    fn open_agents_md(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.told.agents_md.exists {
            cx.emit(AssistantEvent::OpenFile(INSTRUCTIONS_FILE.into()));
            return;
        }
        let Some(link) = self.link(cx) else { return };
        let this = cx.entity().downgrade();
        spectrum_ui::confirm(
            window,
            cx,
            format!("Create {INSTRUCTIONS_FILE}?"),
            "A short file at the top of the project for your standing instructions to agents: spelling, style, what never to touch. The assistant and the Spectrum agent are given it with every request, and most local agents read it themselves. It’s yours to edit.".into(),
            "Create".into(),
            move |window, cx| {
                let link = link.clone();
                let _ = this.update(cx, |_, cx| {
                    cx.spawn_in(window, async move |this, cx| {
                        let made = cx
                            .background_spawn(async move { create_agents_md(&link) })
                            .await;
                        let _ = this.update_in(cx, |this, window, cx| {
                            if let Err(err) = made {
                                show_notice(window, cx, &err.notice(), spectrum_ui::Tone::Error);
                            }
                            this.refresh_told(cx);
                            cx.emit(AssistantEvent::OpenFile(INSTRUCTIONS_FILE.into()));
                        });
                    })
                    .detach();
                });
            },
        );
    }

    fn use_agents_md(&mut self, cx: &mut Context<Self>) {
        let (Some(link), hash) = (self.link(cx), self.told.agents_md.hash.clone()) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_spawn(async move { link.instructions().approve(&hash) })
                .await;
            if let Err(err) = done {
                tracing::warn!(%err, "AGENTS.md wasn't approved");
            }
            let _ = this.update(cx, super::AssistantPanel::refresh_told);
        })
        .detach();
    }

    /// The chip row over the message box: persona, `AGENTS.md`, the picked skill. It wraps, never clips.
    #[allow(clippy::too_many_lines)] // three chips and the persona menu
    pub(super) fn told_chips(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let calm = theme.toolbar(ToolbarSlot::Assistant);
        let chip = |id: &'static str| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(5.))
                .h(px(22.))
                .px(px(8.))
                .rounded_full()
                .border_1()
                .border_color(theme.border)
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .cursor_pointer()
                .hover(move |s| s.bg(calm.hover))
        };
        let persona = self.told.persona.clone();
        let dot = |colour: &str, theme: &SpectrumTheme| {
            spectrum_ui::dot(crate::settings::tag_colour(theme, colour), 7.)
        };
        let this = cx.entity().downgrade();
        let picker = menu_button(
            "assistant-persona",
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .max_w(px(160.))
                .text_size(px(11.))
                .text_color(theme.text_secondary)
                .child(match &persona {
                    Some(p) => dot(&p.colour, theme).into_any_element(),
                    None => icon(SpectrumIcon::Personas, 11., calm.fg).into_any_element(),
                })
                .child(
                    div().min_w_0().truncate().child(
                        persona
                            .as_ref()
                            .map_or_else(|| "Default instructions".to_owned(), |p| p.name.clone()),
                    ),
                )
                .child(icon(SpectrumIcon::ChevronDown, 10., theme.text_tertiary)),
            move |menu, _, cx| {
                let (list, _) = saved_personas(cx);
                let theme = cx.global::<SpectrumTheme>().clone();
                let chosen = persona.as_ref().map(|p| p.id.clone());
                let set = |p: Option<Persona>| {
                    let this = this.clone();
                    move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
                        let _ = this.update(cx, |this, cx| {
                            this.told.persona.clone_from(&p);
                            cx.notify();
                        });
                    }
                };
                let mut menu = menu.item(
                    PopupMenuItem::new("Default instructions")
                        .checked(chosen.is_none())
                        .on_click(set(None)),
                );
                for p in list {
                    let colour = crate::settings::tag_colour(&theme, &p.colour);
                    menu = menu.item(
                        PopupMenuItem::element({
                            let name = p.name.clone();
                            move |_, _| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(spectrum_ui::dot(colour, 7.))
                                    .child(name.clone())
                            }
                        })
                        .checked(chosen.as_deref() == Some(p.id.as_str()))
                        .on_click(set(Some(p))),
                    );
                }
                menu.separator()
                    .item(
                        PopupMenuItem::new("Edit personas…").on_click(|_, window, cx| {
                            cx.set_global(crate::settings::OpenAt(
                                crate::settings::catalogue::Pane::Personas,
                            ));
                            window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
                        }),
                    )
            },
        );
        let md = &self.told.agents_md;
        let (glyph, tooltip): (Icon, &'static str) = match (md.exists, md.approved) {
            (false, _) => (
                SpectrumIcon::FilePlus.into(),
                "Create AGENTS.md: your standing instructions to agents in this project",
            ),
            (true, true) => (
                SpectrumIcon::Check.into(),
                "AGENTS.md is in use: the assistant is given it with every request",
            ),
            (true, false) => (
                IconName::TriangleAlert.into(),
                "AGENTS.md came with the project or changed outside Spectrum: it isn’t given to the assistant until you use it",
            ),
        };
        let unapproved = md.exists && !md.approved;
        let agents = chip("assistant-agents-md")
            .tooltip(tip(tooltip))
            .child(icon(
                glyph,
                11.,
                if unapproved { theme.amber } else { calm.fg },
            ))
            .child(INSTRUCTIONS_FILE)
            .on_click(cx.listener(|this, _, window, cx| this.open_agents_md(window, cx)));
        let use_it = unapproved.then(|| {
            chip("assistant-agents-md-use")
                .bg(calm.active)
                .text_color(theme.text)
                .child("Use it")
                .on_click(cx.listener(|this, _, _, cx| this.use_agents_md(cx)))
        });
        let skill = self.told.skill.as_ref().map(|(id, _)| {
            chip("assistant-skill")
                .bg(calm.active)
                .text_color(theme.text)
                .tooltip(tip(
                    "This skill goes with the next message; click to drop it",
                ))
                .child(icon(SpectrumIcon::Skills, 11., calm.fg))
                .child(div().max_w(px(150.)).truncate().child(format!("/{id}")))
                .child(icon(IconName::X, 10., theme.text_tertiary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.told.skill = None;
                    cx.notify();
                }))
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(chip("assistant-persona-chip").child(picker))
            .when(self.told.project.is_some(), |d| {
                d.child(agents).children(use_it).child(
                    chip("assistant-memory")
                        .tooltip(tip("Project instructions and memory: AGENTS.md, remembered lines, other agents’ files"))
                        .child(icon(IconName::BookMarked, 11., calm.fg))
                        .child("Memory")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(AssistantEvent::ShowInstructions))),
                )
            })
            .children(skill)
            .into_any_element()
    }

    /// The `/` menu over the message box, while a skill name is being typed.
    pub(super) fn slash_menu(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.told.slash.as_ref()?;
        let matches = self.slash_matches();
        let calm = theme.toolbar(ToolbarSlot::Assistant);
        // over the thread, above the message box: it never pushes the box out of the panel
        // at most four rows high, so it never reaches the panel's header in the smallest window; more scroll
        let mut list = div()
            .id("assistant-slash")
            .max_h(px(136.))
            .overflow_y_scroll()
            .absolute()
            .left(px(8.))
            .right(px(8.))
            .bottom(gpui_kit::relative(1.))
            .mb(px(4.))
            .p(px(4.))
            .rounded(px(10.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .shadow_md()
            .flex()
            .flex_col();
        if matches.is_empty() {
            list = list.child(
                div()
                    .px(px(8.))
                    .py(px(5.))
                    .text_size(px(11.5))
                    .text_color(theme.text_tertiary)
                    .child(if self.told.skills.is_empty() {
                        "No skills are on in this project. Switch them on in Settings › Skills."
                    } else {
                        "No skill has that name."
                    }),
            );
        }
        for (ix, skill) in matches.into_iter().enumerate() {
            let id = skill.id.clone();
            let hover = calm.hover;
            list = list.child(
                div()
                    .id(SharedString::from(format!("slash-{ix}")))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .text_size(px(12.))
                    .cursor_pointer()
                    .when(ix == 0, |d| d.bg(calm.active))
                    .hover(move |s| s.bg(hover))
                    .child(icon(SpectrumIcon::Skills, 12., calm.fg))
                    .child(div().flex_none().child(format!("/{}", skill.id)))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(theme.text_tertiary)
                            .child(if skill.name == skill.id {
                                skill.description
                            } else {
                                skill.name
                            }),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.pick_skill(id.clone(), window, cx);
                    })),
            );
        }
        Some(list.into_any_element())
    }
}

/// Writes the starter `AGENTS.md` unless one appeared since (never over it), and approves what was written.
fn create_agents_md(link: &ProjectLink) -> Result<(), spectrum_ai::StoreError> {
    use std::io::Write as _;
    let main = link.main_file.clone().unwrap_or_default();
    let language = match std::path::Path::new(&main)
        .extension()
        .and_then(|e| e.to_str())
    {
        Some("typ") => "Typst",
        Some("md" | "markdown") => "Markdown",
        _ => "LaTeX",
    };
    let text = starter_instructions(&main, language);
    let file = link.root.join(INSTRUCTIONS_FILE);
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
    {
        Ok(mut f) => {
            f.write_all(text.as_bytes())?;
            link.instructions().saved(INSTRUCTIONS_FILE, &text)
        }
        // one there already is opened as it is
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(err) => Err(err.into()),
    }
}
