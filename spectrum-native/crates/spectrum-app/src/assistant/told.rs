//! What the Assistant and the Spectrum agent are told besides the request (session 6g): the persona picked
//! for the chat or thread (its instructions replace the default ones), a skill picked with `/` for one
//! request, and the project's approved `AGENTS.md` and remembered lines, last in the system text. The
//! composer's chip row shows them: the persona picker, the `AGENTS.md` chip (create, open, in use, Use it)
//! and the picked skill; typing `/` lists the skills on in the project. Both panels share this through
//! [`Telling`] (session 6e), so the agent's chips are the Assistant's.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement, SharedString,
    Styled, Window, div, prelude::*, px,
};
use spectrum_ai::instructions::{INSTRUCTIONS_FILE, InstructionsStatus, starter_instructions};
use spectrum_ai::personas::{Persona, personas, resolve_instructions, user_instructions};
use spectrum_core::settings::AppSettings;
use spectrum_theme::{SpectrumTheme, ToolbarSlot};
use spectrum_ui::i18n::agents::Key as Words;
use spectrum_ui::input::TextareaState;
use spectrum_ui::menu::PopupMenuItem;
use spectrum_ui::{Icon, IconName, SpectrumIcon, icon, menu_button, show_notice, tip, tr, tr_fill};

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

/// A panel with a message box that is told these things.
pub(crate) trait Telling: Sized + 'static {
    fn told(&self) -> &Told;
    fn told_mut(&mut self) -> &mut Told;
    fn told_input(&self) -> &Entity<TextareaState>;
    /// The element ids' prefix ("assistant", "agent").
    fn told_prefix(&self) -> &'static str;
    /// What the chips say the file is given to ("the assistant", "the agent").
    /// The AGENTS.md chip's tooltips: in use, and not used yet.
    fn told_tips(&self) -> [Words; 2];
    fn open_project_file(&mut self, rel: String, cx: &mut Context<Self>);
    fn show_instructions(&mut self, cx: &mut Context<Self>);
    /// The persona was picked in the chip's menu.
    fn persona_picked(&mut self, _cx: &mut Context<Self>) {}
}

impl Telling for AssistantPanel {
    fn told(&self) -> &Told {
        &self.told
    }

    fn told_mut(&mut self) -> &mut Told {
        &mut self.told
    }

    fn told_input(&self) -> &Entity<TextareaState> {
        &self.input
    }

    fn told_prefix(&self) -> &'static str {
        "assistant"
    }

    fn told_tips(&self) -> [Words; 2] {
        [
            Words::AgentsMdInUseAssistant,
            Words::AgentsMdUnusedAssistant,
        ]
    }

    fn open_project_file(&mut self, rel: String, cx: &mut Context<Self>) {
        cx.emit(AssistantEvent::OpenFile(rel));
    }

    fn show_instructions(&mut self, cx: &mut Context<Self>) {
        cx.emit(AssistantEvent::ShowInstructions);
    }

    /// A8: the chat keeps its persona (saved with it once it has messages).
    fn persona_picked(&mut self, cx: &mut Context<Self>) {
        self.save_chat(cx);
    }
}

/// The settings' personas (the starters while never set).
pub(crate) fn saved_personas(cx: &App) -> (Vec<Persona>, String) {
    cx.try_global::<crate::shell::Paths>()
        .and_then(|p| spectrum_core::settings::load_app_settings(&p.0.settings_file()).ok())
        .map_or_else(
            || (personas(&serde_json::Value::Null), String::new()),
            |s| (personas(&s.personas), s.default_instructions),
        )
}

fn link<T: Telling>(this: &T, cx: &App) -> Option<ProjectLink> {
    this.told().project.as_ref().and_then(|f| f(cx))
}

/// Reads `AGENTS.md`'s state, the project's notes and its skills again, off the UI thread. Deferred, as the
/// workspace that asks is still being updated and the project is read from it.
pub(crate) fn refresh<T: Telling>(cx: &mut Context<T>) {
    let this = cx.entity().downgrade();
    cx.defer(move |cx| {
        let _ = this.update(cx, |this, cx| read(this, cx));
    });
}

fn read<T: Telling>(this: &T, cx: &mut Context<T>) {
    let (Some(link), Some(paths)) = (
        link(this, cx),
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
            let told = this.told_mut();
            told.agents_md = status;
            told.notes = notes;
            told.skills = skills;
            cx.notify();
        });
    })
    .detach();
}

/// The system text's own part for a request: the persona's (or default) instructions and a `/` skill in
/// their marked blocks, then the project's notes.
pub(crate) fn instructions(told: &Told, settings: Option<&AppSettings>) -> String {
    let text = persona_text(told, settings);
    let skill = told
        .skill
        .as_ref()
        .map(|(id, body)| (id.as_str(), body.as_str()));
    [user_instructions(&text, skill), told.notes.clone()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The persona's (or default) instructions, unmarked.
pub(crate) fn persona_text(told: &Told, settings: Option<&AppSettings>) -> String {
    let (list, default) = settings.map_or_else(
        || (Vec::new(), String::new()),
        |s| (personas(&s.personas), s.default_instructions.clone()),
    );
    let persona = told.persona.as_ref().map(|p| p.id.as_str());
    resolve_instructions(&list, &default, persona)
}

/// The skills matching what follows the `/`, while one is being typed.
pub(crate) fn slash_matches(told: &Told) -> Vec<SkillItem> {
    let Some(query) = &told.slash else {
        return Vec::new();
    };
    let query = query.to_lowercase();
    told.skills
        .iter()
        .filter(|s| s.id.contains(&query) || s.name.to_lowercase().contains(&query))
        .take(6)
        .cloned()
        .collect()
}

/// The message box changed: a `/word` alone at its start opens the skills menu.
pub(crate) fn typed_changed<T: Telling>(this: &mut T, cx: &mut Context<T>) {
    let text = this.told_input().read(cx).value().to_string();
    let slash = text
        .strip_prefix('/')
        .filter(|rest| !rest.contains(char::is_whitespace))
        .map(str::to_owned);
    if slash != this.told().slash {
        this.told_mut().slash = slash;
        cx.notify();
    }
}

/// Whether a task's skill can be picked: it is on in this project, or the list isn't read yet, as in a panel
/// just opened (picking says so when it turns out to be off).
pub(crate) fn may_pick(told: &Told, skill: &str) -> bool {
    !skill.is_empty() && (told.skills.is_empty() || told.skills.iter().any(|s| s.id == skill))
}

/// Picks a skill for the next request: its instructions are read now, off the UI thread.
pub(crate) fn pick_skill<T: Telling>(
    this: &mut T,
    id: String,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    // the `/` typed to find it goes; words typed for the message stay
    if this.told_mut().slash.take().is_some() {
        this.told_input()
            .clone()
            .update(cx, |i, cx| i.set_value("", window, cx));
    }
    let Some(paths) = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()) else {
        return;
    };
    cx.spawn_in(window, async move |this, cx| {
        // the project is read from the workspace, which may be the one asking (a task from Research,
        // the import offer): read it once that update is over
        let Ok(root) = this.update(cx, |this, cx| link(this, cx).map(|l| l.root)) else {
            return;
        };
        let picked = cx
            .background_spawn(async move { skill_store(&paths).picked(&id, root.as_deref()) })
            .await;
        let _ = this.update_in(cx, |this, window, cx| match picked {
            Ok(skill) => {
                this.told_mut().skill = Some(skill);
                cx.notify();
            }
            Err(err) => show_notice(window, cx, &err.notice(), spectrum_ui::Tone::Error),
        });
    })
    .detach();
}

/// `AGENTS.md`'s chip: opens the file, or offers to make one to start from (approved, as the user's).
fn open_agents_md<T: Telling>(this: &mut T, window: &mut Window, cx: &mut Context<T>) {
    if this.told().agents_md.exists {
        this.open_project_file(INSTRUCTIONS_FILE.into(), cx);
        return;
    }
    let Some(link) = link(this, cx) else { return };
    let weak = cx.entity().downgrade();
    let (ask, detail, create) = (
        tr_fill(cx, Words::CreateFileAsk, &[("file", &INSTRUCTIONS_FILE)]),
        tr(cx, Words::CreateFileDetail),
        tr(cx, Words::Create),
    );
    spectrum_ui::confirm(
        window,
        cx,
        ask,
        detail.into(),
        create.into(),
        move |window, cx| {
            let link = link.clone();
            let _ = weak.update(cx, |_, cx| {
                cx.spawn_in(window, async move |this, cx| {
                    let made = cx
                        .background_spawn(async move { create_agents_md(&link) })
                        .await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        if let Err(err) = made {
                            show_notice(window, cx, &err.notice(), spectrum_ui::Tone::Error);
                        }
                        refresh(cx);
                        this.open_project_file(INSTRUCTIONS_FILE.into(), cx);
                    });
                })
                .detach();
            });
        },
    );
}

fn use_agents_md<T: Telling>(this: &T, cx: &mut Context<T>) {
    let (Some(link), hash) = (link(this, cx), this.told().agents_md.hash.clone()) else {
        return;
    };
    cx.spawn(async move |this, cx| {
        let done = cx
            .background_spawn(async move { link.instructions().approve(&hash) })
            .await;
        if let Err(err) = done {
            tracing::warn!(%err, "AGENTS.md wasn't approved");
            cx.update(|cx| crate::saving::say(&err.notice(), cx));
        }
        let _ = this.update(cx, |_, cx| refresh(cx));
    })
    .detach();
}

/// The chip row over the message box: persona, `AGENTS.md`, Memory, the picked skill. It wraps, never clips.
#[allow(clippy::too_many_lines)] // three chips and the persona menu
pub(crate) fn chips<T: Telling>(
    this: &T,
    theme: &SpectrumTheme,
    cx: &mut Context<T>,
) -> gpui_kit::Div {
    let prefix = this.told_prefix();
    let [in_use, unused] = this.told_tips();
    let told = this.told();
    let calm = theme.toolbar(ToolbarSlot::Assistant);
    let id = |part: &str| SharedString::from(format!("{prefix}-{part}"));
    let chip = |part: &str| {
        div()
            .id(id(part))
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
    let persona = told.persona.clone();
    let dot = |colour: &str, theme: &SpectrumTheme| {
        spectrum_ui::dot(crate::settings::tag_colour(theme, colour), 7.)
    };
    let weak = cx.entity().downgrade();
    let picker = menu_button(
        id("persona"),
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
                div()
                    .min_w_0()
                    .truncate()
                    .child(persona.as_ref().map_or_else(
                        || tr(cx, Words::DefaultInstructions).to_owned(),
                        |p| p.name.clone(),
                    )),
            )
            .child(icon(SpectrumIcon::ChevronDown, 10., theme.text_tertiary)),
        move |menu, _, cx| {
            let (list, _) = saved_personas(cx);
            let theme = cx.global::<SpectrumTheme>().clone();
            let chosen = persona.as_ref().map(|p| p.id.clone());
            let set = |p: Option<Persona>| {
                let weak = weak.clone();
                move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
                    let _ = weak.update(cx, |this, cx| {
                        this.told_mut().persona.clone_from(&p);
                        this.persona_picked(cx);
                        cx.notify();
                    });
                }
            };
            let mut menu = menu.item(
                PopupMenuItem::new(tr(cx, Words::DefaultInstructions))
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
                    PopupMenuItem::new(tr(cx, Words::EditPersonas)).on_click(|_, window, cx| {
                        cx.set_global(crate::settings::OpenAt(
                            crate::settings::catalogue::Pane::Personas,
                        ));
                        window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
                    }),
                )
        },
    );
    let md = &told.agents_md;
    let (glyph, tooltip): (Icon, String) = match (md.exists, md.approved) {
        (false, _) => (
            SpectrumIcon::FilePlus.into(),
            tr(cx, Words::CreateAgentsMdTip).into(),
        ),
        (true, true) => (SpectrumIcon::Check.into(), tr(cx, in_use).into()),
        (true, false) => (IconName::TriangleAlert.into(), tr(cx, unused).into()),
    };
    let unapproved = md.exists && !md.approved;
    let agents = chip("agents-md")
        .tooltip(tip(tooltip))
        .child(icon(
            glyph,
            11.,
            if unapproved { theme.amber } else { calm.fg },
        ))
        .child(INSTRUCTIONS_FILE)
        .on_click(cx.listener(|this, _, window, cx| open_agents_md(this, window, cx)));
    let use_it = unapproved.then(|| {
        chip("agents-md-use")
            .bg(calm.active)
            .text_color(theme.text)
            .child(tr(cx, Words::UseIt))
            .on_click(cx.listener(|this, _, _, cx| use_agents_md(this, cx)))
    });
    let skill = told.skill.as_ref().map(|(skill, _)| {
        chip("skill")
            .bg(calm.active)
            .text_color(theme.text)
            .tooltip(tip(tr(cx, Words::SkillChipTip)))
            .child(icon(SpectrumIcon::Skills, 11., calm.fg))
            .child(div().max_w(px(150.)).truncate().child(format!("/{skill}")))
            .child(icon(IconName::X, 10., theme.text_tertiary))
            .on_click(cx.listener(|this, _, _, cx| {
                this.told_mut().skill = None;
                cx.notify();
            }))
    });
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(chip("persona-chip").child(picker))
        .when(told.project.is_some(), |d| {
            d.child(agents).children(use_it).child(
                chip("memory")
                    .tooltip(tip(tr(cx, Words::MemoryTip)))
                    .child(icon(IconName::BookMarked, 11., calm.fg))
                    .child(tr(cx, Words::Memory))
                    .on_click(cx.listener(|this, _, _, cx| this.show_instructions(cx))),
            )
        })
        .children(skill)
}

/// The `/` menu over the message box, while a skill name is being typed.
pub(crate) fn slash_menu<T: Telling>(
    this: &T,
    theme: &SpectrumTheme,
    cx: &mut Context<T>,
) -> Option<AnyElement> {
    let told = this.told();
    told.slash.as_ref()?;
    let matches = slash_matches(told);
    let calm = theme.toolbar(ToolbarSlot::Assistant);
    let prefix = this.told_prefix();
    // over the thread, above the message box: it never pushes the box out of the panel
    // at most four rows high, so it never reaches the panel's header in the smallest window; more scroll
    let mut list = div()
        .id(SharedString::from(format!("{prefix}-slash")))
        .occlude()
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
                .child(tr(
                    cx,
                    if told.skills.is_empty() {
                        Words::NoSkillsOn
                    } else {
                        Words::NoSkillNamed
                    },
                )),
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
                    pick_skill(this, id.clone(), window, cx);
                })),
        );
    }
    Some(list.into_any_element())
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
        typed_changed(self, cx);
    }

    /// Reads `AGENTS.md`'s state, the project's notes and its skills again, off the UI thread.
    pub fn refresh_told(&mut self, cx: &mut Context<Self>) {
        refresh(cx);
    }

    pub fn pick_skill(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        pick_skill(self, id, window, cx);
    }

    pub(super) fn told_instructions(&self, settings: Option<&AppSettings>) -> String {
        instructions(&self.told, settings)
    }

    pub(super) fn slash_matches(&self) -> Vec<SkillItem> {
        slash_matches(&self.told)
    }

    pub(super) fn typed_changed(&mut self, cx: &mut Context<Self>) {
        typed_changed(self, cx);
    }

    pub(super) fn told_chips(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        chips(self, theme, cx).into_any_element()
    }

    pub(super) fn slash_menu(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        slash_menu(self, theme, cx)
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
