//! Settings › Agents' agent cards (Blueprint 12; 2.8's `AgentSettings.tsx`): every local agent grouped by
//! where it stands, each a card with its line mark, its state's chip and one line; open, its program, the
//! adapter Spectrum pins, its sign-in and key, its network rule and the one next step.

use super::SettingsView;
use super::catalogue::Field;
use crate::runtime::spawn_tokio;
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};
use spectrum_ai::agents::words::{self, Action};
use spectrum_ai::agents::{
    AgentEntry, Group, LocalAgents, Places, Platform, Setup, Tone as AgentTone,
};
use spectrum_core::AppPaths;
use spectrum_core::keystore::{KeyStore, SystemSecretStore};
use spectrum_i18n::Message as _;
use spectrum_i18n::settings::Key as S;
use spectrum_theme::{RADIUS_CARD, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::Input;
use spectrum_ui::{
    CopyButton, IconName, PillButton, SpectrumIcon, Tone, choice_menu, confirm, field_box, icon,
    setting_heading, setting_row, toggle, tr, tr_fill,
};
use std::rc::Rc;
use std::sync::Arc;

/// What the Agents pane looked up and is doing.
#[derive(Default)]
pub(crate) struct AgentsState {
    pub list: Option<Vec<AgentEntry>>,
    /// The card open.
    pub open: Option<&'static str>,
    /// The agent being worked on, and what is happening ("Testing…").
    pub busy: Option<(&'static str, &'static str)>,
    /// Changes asked for while another was under way, in order.
    pub(super) waiting: std::collections::VecDeque<(&'static str, &'static str, Job)>,
    /// Where to look instead of this computer (snapshots: fake install trees).
    pub places: Option<Places>,
}

/// Spectrum's local agents, keys in the key store.
pub(crate) fn local_agents(paths: &AppPaths) -> LocalAgents {
    LocalAgents::new(
        paths.data_dir.clone(),
        Arc::new(KeyStore::new(SystemSecretStore::new(paths))),
    )
}

/// An agent's line mark (`assets/icons/brands/agent-*.svg`).
pub(crate) fn agent_mark(id: &str) -> SpectrumIcon {
    match id {
        "claude" => SpectrumIcon::AgentClaudeCode,
        "codex" => SpectrumIcon::AgentCodex,
        "opencode" => SpectrumIcon::AgentOpencode,
        "gemini" => SpectrumIcon::AgentGeminiCli,
        "antigravity" => SpectrumIcon::AgentAntigravity,
        "copilot" => SpectrumIcon::AgentCopilot,
        "cursor" => SpectrumIcon::AgentCursor,
        "kimi" => SpectrumIcon::AgentKimiCode,
        "pi" => SpectrumIcon::AgentPi,
        "deepseek" => SpectrumIcon::AgentDeepseekHarness,
        "zcode" => SpectrumIcon::AgentZcode,
        _ => SpectrumIcon::Agent,
    }
}

/// The pastel an agent's mark is drawn in (Blueprint 12: Claude apricot, Codex sage, `OpenCode` indigo …).
pub(crate) fn agent_slot(id: &str) -> ToolbarSlot {
    match id {
        "claude" => ToolbarSlot::Figure,
        "codex" => ToolbarSlot::Diagram,
        "opencode" | "kimi" => ToolbarSlot::Insights,
        "gemini" | "antigravity" => ToolbarSlot::Grammar,
        "deepseek" => ToolbarSlot::Jyutping,
        "cursor" => ToolbarSlot::Table,
        "pi" => ToolbarSlot::Insert,
        "zcode" => ToolbarSlot::Agent,
        _ => ToolbarSlot::Tools,
    }
}

/// A state's chip, in words and colour.
pub(crate) fn state_chip(theme: &SpectrumTheme, entry: &AgentEntry, cx: &App) -> AnyElement {
    let (text, tone) = entry.state.chip(spectrum_ui::locale(cx));
    let (fg, bg) = match tone {
        AgentTone::Good => (theme.green_text(), theme.green_soft),
        AgentTone::Warn => (theme.amber_text(), theme.amber_soft),
        AgentTone::Bad => (theme.red_text(), theme.red_soft),
        AgentTone::Plain => (theme.text_secondary, theme.bg_hover),
    };
    div()
        .flex_none()
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .child(text)
        .into_any_element()
}

/// The Windows notice for a Node-based agent, which runs with the user's normal access.
pub(crate) fn unconfined_notice(theme: &SpectrumTheme, cx: &App) -> gpui_kit::Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .p(px(8.))
        .rounded(px(RADIUS_CARD))
        .bg(theme.amber_soft)
        .text_size(px(11.5))
        .text_color(theme.text)
        .child(
            div()
                .flex_none()
                .pt(px(1.))
                .child(icon(IconName::TriangleAlert, 13., theme.amber)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(words::unconfined(spectrum_ui::locale(cx))),
        )
}

/// What an agent's key is called (`profile.key_word()`): in a menu, in its field, as its row.
fn key_words(word: &str) -> (S, S, S) {
    if word == "API key" {
        (S::ApiKey, S::PasteApiKey, S::ApiKey)
    } else {
        (S::PersonalAccessToken, S::PasteAccessToken, S::AccessToken)
    }
}

fn tilde(path: &std::path::Path) -> String {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    match home.and_then(|h| path.strip_prefix(h).ok().map(std::path::Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

pub(super) type Job = Box<dyn FnOnce(&LocalAgents) -> Result<Option<String>, String> + Send>;

/// What Copy existing login says it copied.
fn copied_logins(n: usize, locale: spectrum_i18n::Locale) -> String {
    if n == 1 {
        S::CopiedLogin.text(locale).to_owned()
    } else {
        S::CopiedLogins.fill(locale, &[("count", &n)])
    }
}

impl SettingsView {
    fn agents(&self) -> LocalAgents {
        let agents = local_agents(&self.paths);
        match &self.state.agents.places {
            Some(places) => agents.with_places(places.clone()),
            None => agents,
        }
    }

    /// Looks for the agents again (in the background).
    pub(super) fn load_agents(&mut self, cx: &mut Context<Self>) {
        let agents = self.agents();
        cx.spawn(async move |this, cx| {
            let list = cx.background_spawn(async move { agents.list() }).await;
            let _ = this.update(cx, |this, cx| {
                this.state.agents.list = Some(list.unwrap_or_default());
                cx.notify();
            });
        })
        .detach();
    }

    /// Looks in other places than this computer: snapshots' fake install trees.
    pub fn set_agent_places(
        &mut self,
        places: Places,
        open: Option<&'static str>,
        cx: &mut Context<Self>,
    ) {
        self.state.agents.places = Some(places);
        self.state.agents.open = open;
        self.load_agents(cx);
    }

    /// Runs a blocking change for one agent, says how it went, then lists the agents again.
    pub(super) fn agent_job(
        &mut self,
        id: &'static str,
        busy: &'static str,
        job: Job,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // a key or a host entered meanwhile waits its turn
        if self.state.agents.busy.is_some() {
            self.state.agents.waiting.push_back((id, busy, job));
            return;
        }
        self.state.agents.busy = Some((id, busy));
        let agents = self.agents();
        cx.spawn_in(window, async move |this, cx| {
            let done = cx.background_spawn(async move { job(&agents) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.state.agents.busy = None;
                match done {
                    Ok(Some(said)) => {
                        let notice = spectrum_core::UserNotice::new(tr(cx, S::Done), said);
                        Self::say(window, cx, &notice, Tone::Success);
                    }
                    Ok(None) => {}
                    Err(why) => {
                        let notice = spectrum_core::UserNotice::new(tr(cx, S::DidntWork), why);
                        Self::say(window, cx, &notice, Tone::Error);
                    }
                }
                // what was typed for another agent stays
                this.inputs.retain(|field, _| {
                    !(field.starts_with("agent-") && field.ends_with(&format!("-{id}")))
                });
                this.load_agents(cx);
                this.next_agent_job(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn agent_save(
        &mut self,
        id: &'static str,
        setup: Setup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.agent_job(
            id,
            tr(cx, S::Saving),
            Box::new(move |a| a.save(id, &setup).map(|()| None).map_err(|e| e.to_string())),
            window,
            cx,
        );
    }

    /// Starts the agent in isolation and opens a session without a prompt.
    fn agent_test(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.agents.busy.is_some() {
            return;
        }
        self.state.agents.busy = Some((id, tr(cx, S::Testing)));
        let agents = self.agents();
        cx.spawn_in(window, async move |this, cx| {
            let done = spawn_tokio(async move { agents.test(id).await }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.state.agents.busy = None;
                if let Ok(Err(why)) = done {
                    let notice = spectrum_core::UserNotice::new(tr(cx, S::DidntWork), why);
                    Self::say(window, cx, &notice, Tone::Error);
                }
                this.load_agents(cx);
                this.next_agent_job(window, cx);
            });
        })
        .detach();
    }

    fn next_agent_job(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((id, busy, job)) = self.state.agents.waiting.pop_front() {
            self.agent_job(id, busy, job, window, cx);
        }
    }

    /// Asks first, naming the package and both versions, then installs (or updates to) the pinned adapter.
    fn agent_install(entry: &AgentEntry, window: &mut Window, cx: &mut Context<Self>) {
        let Some(a) = entry.profile.adapter else {
            return;
        };
        let id = entry.id();
        let update = entry.adapter_installed.is_some();
        let message = match &entry.adapter_installed {
            Some(old) => tr_fill(
                cx,
                S::AdapterReplaces,
                &[
                    ("package", &a.package),
                    ("old", old),
                    ("version", &a.version),
                    ("size", &a.size),
                ],
            ),
            None => tr_fill(
                cx,
                S::AdapterInstalls,
                &[
                    ("package", &a.package),
                    ("version", &a.version),
                    ("size", &a.size),
                ],
            ),
        };
        let view = cx.entity().downgrade();
        let (title, ok) = if update {
            (S::AdapterUpdateAsk, S::Update)
        } else {
            (S::AdapterInstallAsk, S::Install)
        };
        let (title, ok) = (
            tr_fill(cx, title, &[("name", &entry.name())]),
            tr(cx, ok).into(),
        );
        confirm(window, cx, title, message, ok, move |window, cx| {
            let _ = view.update(cx, |v, cx| {
                v.agent_job(
                    id,
                    tr(cx, if update { S::Updating } else { S::Installing }),
                    Box::new(move |a| {
                        a.install_adapter(id)
                            .map(|()| None)
                            .map_err(|e| e.to_string())
                    }),
                    window,
                    cx,
                );
            });
        });
    }

    fn agent_choose(id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: cfg!(target_os = "macos"),
            multiple: false,
            prompt: Some(tr(cx, S::Choose).into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(files))) = picked.await
                && let Some(file) = files.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| {
                    let setup = Setup {
                        command: Some(file.to_string_lossy().into_owned()),
                        ..Setup::default()
                    };
                    this.agent_save(id, setup, window, cx);
                });
            }
        })
        .detach();
    }

    fn agent_action(
        &mut self,
        entry: &AgentEntry,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = entry.id();
        match action {
            Action::Test => self.agent_test(id, window, cx),
            Action::Install | Action::Update => Self::agent_install(entry, window, cx),
            Action::Choose => Self::agent_choose(id, window, cx),
            Action::Copy => {
                let (copying, locale) = (tr(cx, S::Copying), spectrum_ui::locale(cx));
                self.agent_job(
                    id,
                    copying,
                    Box::new(move |a| {
                        a.import_login(id)
                            .map(|n| Some(copied_logins(n, locale)))
                            .map_err(|e| e.to_string())
                    }),
                    window,
                    cx,
                );
            }
            Action::Key => {
                self.state.agents.open = Some(id);
                cx.notify();
            }
        }
    }

    /// Settings › Agents: isolation, then the agents in their groups.
    pub(super) fn local_agents_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let agents = self.agents();
        let isolated = agents.isolated();
        // AG53: on Windows the row also says what local agents don't get there
        let sandbox = if agents.places().platform() == Platform::Windows {
            tr_fill(
                cx,
                S::SandboxWindows,
                &[("limits", &words::windows_limits(spectrum_ui::locale(cx)))],
            )
        } else {
            tr(cx, S::SandboxMac).to_owned()
        };
        let mut out = div().flex().flex_col().child(setting_row(
            theme,
            tr(cx, S::Sandbox),
            sandbox,
            found,
            spectrum_ui::status_chip(
                theme,
                isolated,
                tr(cx, if isolated { S::Active } else { S::Unavailable }),
            ),
        ));
        let Some(list) = self.state.agents.list.clone() else {
            return out
                .child(setting_row(
                    theme,
                    field.label,
                    tr(cx, S::LookingAgents),
                    false,
                    div(),
                ))
                .into_any_element();
        };
        for group in Group::ORDER {
            let members: Vec<&AgentEntry> = list.iter().filter(|e| Group::of(e) == group).collect();
            if members.is_empty() {
                continue;
            }
            out = out.child(setting_heading(theme, group.title(spectrum_ui::locale(cx))));
            if group == Group::SetUp {
                out = out.child(
                    div()
                        .px(px(8.))
                        .pb(px(6.))
                        .text_size(px(11.))
                        .text_color(theme.text_secondary)
                        .child(tr(cx, S::AgentsAppear)),
                );
            }
            for entry in members {
                out = out.child(self.agent_card(entry, theme, window, cx));
            }
        }
        out.into_any_element()
    }

    fn agent_card(
        &mut self,
        entry: &AgentEntry,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = entry.id();
        let open = self.state.agents.open == Some(id);
        let busy = self.state.agents.busy;
        let working = busy.filter(|(b, _)| *b == id).map(|(_, w)| w);
        let line = working.map_or_else(
            || words::status_line(entry, spectrum_ui::locale(cx)),
            str::to_owned,
        );
        let can_test = entry.supported && entry.found.is_some() && entry.profile.planned.is_none();
        let head = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex_none()
                    .size(px(30.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(agent_mark(id), 18., theme.toolbar(agent_slot(id)).fg)),
            )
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
                            .gap(px(6.))
                            .text_size(px(12.5))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(entry.name()))
                            .child(div().text_color(theme.text_tertiary).child(format!(
                                "· {} · {}",
                                tr(
                                    cx,
                                    if entry.profile.adapter.is_some() {
                                        S::AcpAdapter
                                    } else {
                                        S::NativeAcp
                                    }
                                ),
                                entry.profile.support().label(spectrum_ui::locale(cx))
                            ))),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_secondary)
                            .child(line),
                    ),
            )
            .child(state_chip(theme, entry, cx))
            .when(can_test, |d| {
                d.child(
                    PillButton::secondary(
                        SharedString::from(format!("agent-test-{id}")),
                        tr(cx, S::Test),
                    )
                    .disabled(busy.is_some())
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.agent_test(id, window, cx)),
                    ),
                )
            })
            .when(entry.profile.planned.is_none(), |d| {
                d.child(
                    PillButton::secondary(
                        SharedString::from(format!("agent-open-{id}")),
                        tr(cx, if open { S::Done } else { S::McpSetUp }),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.agents.open = if this.state.agents.open == Some(id) {
                            None
                        } else {
                            Some(id)
                        };
                        this.forget_fields("agent-");
                        cx.notify();
                    })),
                )
            });
        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(10.))
            .mb(px(8.))
            .rounded(px(RADIUS_CARD))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .child(head);
        if entry.unconfined && entry.profile.unavailable().is_none() {
            card = card.child(unconfined_notice(theme, cx));
        }
        if open {
            card = card.child(self.agent_form(entry, theme, window, cx));
        }
        card.into_any_element()
    }

    #[allow(clippy::too_many_lines)] // the open card's rows, in 2.8's order
    fn agent_form(
        &mut self,
        entry: &AgentEntry,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = entry.id();
        let p = entry.profile;
        let busy = self.state.agents.busy.is_some();
        let mut out = div().flex().flex_col();
        if let Some(why) = words::unavailable(p, spectrum_ui::locale(cx)) {
            return out
                .child(setting_row(
                    theme,
                    tr(cx, S::Unavailable),
                    why,
                    false,
                    div(),
                ))
                .into_any_element();
        }
        // the one next step
        if let Some(step) = words::next_step(entry, spectrum_ui::locale(cx)) {
            let mut control = div().flex().items_center().gap(px(6.));
            if let Some(code) = step.code.clone() {
                let key = SharedString::from(format!("agent-copy-{id}"));
                let label = tr(cx, S::CopyCommand);
                control = control.child(CopyButton::new(
                    key.clone(),
                    code,
                    13.,
                    theme.text_secondary,
                    move |glyph, copy| {
                        PillButton::secondary(key, label)
                            .glyph(glyph)
                            .on_click(move |e, window, cx| copy(e, window, cx))
                            .into_any_element()
                    },
                ));
            }
            if let Some(action) = step.action.filter(|a| *a != Action::Key) {
                let label = match action {
                    Action::Test => tr(cx, S::Test),
                    Action::Install => tr(cx, S::InstallAdapter),
                    Action::Update => tr(cx, S::UpdateAdapter),
                    Action::Copy => tr(cx, S::CopyLogin),
                    Action::Choose => tr(cx, S::ChooseProgram),
                    Action::Key => "",
                };
                let e = entry.clone();
                control = control.child(
                    PillButton::primary(SharedString::from(format!("agent-step-{id}")), label)
                        .disabled(busy)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.agent_action(&e, action, window, cx);
                        })),
                );
            }
            let help = match &step.code {
                Some(code) => format!("{} {code}", step.text),
                None => step.text.clone(),
            };
            out = out.child(setting_row(
                theme,
                tr(cx, S::NextStep),
                help,
                false,
                control,
            ));
        }
        if let Some(why) = p.experimental {
            out = out.child(setting_row(
                theme,
                tr(cx, S::Experimental),
                tr(cx, why),
                false,
                div(),
            ));
        }
        // the program
        let program = entry.found.as_ref().map_or_else(
            || tr(cx, S::ToolMissing).to_owned(),
            |f| {
                format!(
                    "{} · {}",
                    words::source_text(entry, spectrum_ui::locale(cx)),
                    tilde(&f.program)
                )
            },
        );
        out = out.child(setting_row(
            theme,
            tr(cx, S::Program),
            program,
            false,
            div()
                .flex()
                .gap(px(6.))
                .child(
                    PillButton::secondary(
                        SharedString::from(format!("agent-choose-{id}")),
                        tr(cx, S::ChooseMore),
                    )
                    .disabled(busy)
                    .on_click(
                        cx.listener(move |_, _, window, cx| Self::agent_choose(id, window, cx)),
                    ),
                )
                .when(!entry.command.is_empty(), |d| {
                    d.child(
                        PillButton::secondary(
                            SharedString::from(format!("agent-found-{id}")),
                            tr(cx, S::UseFound),
                        )
                        .disabled(busy)
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                let setup = Setup {
                                    command: Some(String::new()),
                                    ..Setup::default()
                                };
                                this.agent_save(id, setup, window, cx);
                            },
                        )),
                    )
                }),
        ));
        let test = words::test_sentence(entry, spectrum_ui::locale(cx));
        if !test.is_empty() {
            out = out.child(setting_row(theme, tr(cx, S::LastTest), test, false, div()));
        }
        // the adapter Spectrum pins
        if let Some(a) = p.adapter {
            let offered = words::next_step(entry, spectrum_ui::locale(cx))
                .and_then(|s| s.action)
                .is_some_and(|a| matches!(a, Action::Install | Action::Update));
            let installed = match &entry.adapter_installed {
                Some(v) if v == a.version => tr_fill(cx, S::InstalledBySpectrum, &[("version", v)]),
                Some(v) => tr_fill(
                    cx,
                    S::InstalledNeeds,
                    &[("version", v), ("needed", &a.version)],
                ),
                None => tr(cx, S::NotInstalled).to_owned(),
            };
            let e = entry.clone();
            out = out.child(setting_row(
                theme,
                tr(cx, S::AcpAdapter),
                format!(
                    "{} {} · {} · {} · {installed}",
                    a.package,
                    a.version,
                    tr(
                        cx,
                        if a.official {
                            S::Official
                        } else {
                            S::Community
                        }
                    ),
                    a.size
                ),
                false,
                div()
                    .flex()
                    .gap(px(6.))
                    // the next step's button already offers it
                    .when(
                        entry.adapter_installed.as_deref() != Some(a.version) && !offered,
                        |d| {
                            d.child(
                                PillButton::secondary(
                                    SharedString::from(format!("agent-install-{id}")),
                                    tr(
                                        cx,
                                        if entry.adapter_installed.is_some() {
                                            S::UpdateAdapter
                                        } else {
                                            S::InstallAdapter
                                        },
                                    ),
                                )
                                .disabled(busy)
                                .on_click(cx.listener(
                                    move |_, _, window, cx| Self::agent_install(&e, window, cx),
                                )),
                            )
                        },
                    )
                    .when(entry.adapter_installed.is_some(), |d| {
                        d.child(
                            PillButton::danger(
                                SharedString::from(format!("agent-remove-{id}")),
                                tr(cx, S::Remove),
                            )
                            .disabled(busy)
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.agent_job(
                                        id,
                                        tr(cx, S::Removing),
                                        Box::new(move |a| {
                                            a.remove_adapter(id)
                                                .map(|()| None)
                                                .map_err(|e| e.to_string())
                                        }),
                                        window,
                                        cx,
                                    );
                                },
                            )),
                        )
                    }),
            ));
        }
        // sign-in: the agent's own command, the copied login, the key
        if entry.can_import {
            let help = tr(
                cx,
                if entry.login_copied {
                    S::LoginCopied
                } else if entry.login_found {
                    S::LoginFound
                } else {
                    S::LoginMissing
                },
            );
            let help = match p.sign_in {
                Some(cmd) => tr_fill(cx, S::SignInCommand, &[("help", &help), ("command", &cmd)]),
                None => help.to_owned(),
            };
            out = out.child(setting_row(
                theme,
                tr(cx, S::Login),
                help,
                false,
                PillButton::secondary(
                    SharedString::from(format!("agent-login-{id}")),
                    tr(cx, S::CopyLogin),
                )
                .disabled(busy || !entry.login_found)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let locale = spectrum_ui::locale(cx);
                    this.agent_job(
                        id,
                        tr(cx, S::Copying),
                        Box::new(move |a| {
                            a.import_login(id)
                                .map(|n| Some(copied_logins(n, locale)))
                                .map_err(|e| e.to_string())
                        }),
                        window,
                        cx,
                    );
                })),
            ));
        }
        if let Some(with) = entry.sign_in_with.as_deref() {
            let login_word = tr(
                cx,
                if id == "codex" {
                    S::ChatGptLogin
                } else {
                    S::CopiedLoginChoice
                },
            );
            let key_word = tr(cx, key_words(p.key_word()).0);
            out = out.child(setting_row(
                theme,
                tr(cx, S::SignInWith),
                tr(cx, S::SignInWithHelp),
                false,
                choice_menu(
                    SharedString::from(format!("agent-with-{id}")),
                    theme,
                    vec![login_word.into(), key_word.into()],
                    Some(usize::from(with == "key")),
                    {
                        let view = cx.entity().downgrade();
                        move |ix, window, cx: &mut App| {
                            let setup = Setup {
                                sign_in_with: Some(if ix == 0 { "login" } else { "key" }.into()),
                                ..Setup::default()
                            };
                            let _ = view.update(cx, |v, cx| v.agent_save(id, setup, window, cx));
                        }
                    },
                ),
            ));
        }
        if !entry.key_envs.is_empty() {
            let commit: super::Commit = Rc::new(move |v, text, window, cx| {
                let key = text.trim().to_owned();
                if !key.is_empty() {
                    v.agent_save(
                        id,
                        Setup {
                            api_key: Some(key),
                            ..Setup::default()
                        },
                        window,
                        cx,
                    );
                }
            });
            let (_, paste, row) = key_words(p.key_word());
            let placeholder = tr(cx, if entry.has_key { S::SavedHere } else { paste });
            let key = self.input(
                format!("agent-key-{id}"),
                "",
                placeholder,
                true,
                commit,
                window,
                cx,
            );
            out = out.child(setting_row(
                theme,
                tr(cx, row),
                tr_fill(cx, S::KeptAsEnv, &[("env", &entry.key_env)]),
                false,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(field_box(theme, 190.).child(Input::new(&key).appearance(false)))
                    .when(entry.has_key, |d| {
                        d.child(
                            PillButton::secondary(
                                SharedString::from(format!("agent-forget-{id}")),
                                tr(cx, S::Remove),
                            )
                            .disabled(busy)
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    let setup = Setup {
                                        api_key: Some(String::new()),
                                        ..Setup::default()
                                    };
                                    this.agent_save(id, setup, window, cx);
                                },
                            )),
                        )
                    }),
            ));
        }
        out = out.child(self.agent_network(entry, theme, window, cx));
        out = out.child(self.agent_advanced(entry, theme, window, cx));
        out.into_any_element()
    }

    /// Network access: held to its list or any host, the hosts the user added, its own server's port.
    #[allow(clippy::too_many_lines)] // the rule, its hosts and its own server, as drawn
    fn agent_network(
        &mut self,
        entry: &AgentEntry,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = entry.id();
        let net = &entry.network;
        let mut out = div().flex().flex_col();
        if net.enforced {
            let view = cx.entity().downgrade();
            out = out.child(setting_row(
                theme,
                tr(cx, S::NetworkAccess),
                if net.listed {
                    tr_fill(cx, S::ListedHostsHelp, &[("count", &net.all_hosts().len())])
                } else if net.sure {
                    tr(cx, S::AnyHostSure).to_owned()
                } else {
                    tr(cx, S::AnyHttpsHost).to_owned()
                },
                false,
                choice_menu(
                    SharedString::from(format!("agent-net-{id}")),
                    theme,
                    vec![tr(cx, S::ListedHostsOnly).into(), tr(cx, S::AnyHost).into()],
                    Some(usize::from(!net.listed)),
                    move |ix, window, cx: &mut App| {
                        let setup = Setup {
                            network_mode: Some(if ix == 0 { "hosts" } else { "any" }.into()),
                            ..Setup::default()
                        };
                        let _ = view.update(cx, |v, cx| v.agent_save(id, setup, window, cx));
                    },
                ),
            ));
            if net.listed {
                let hosts = net.hosts.clone();
                let commit: super::Commit = Rc::new(move |v, text, window, cx| {
                    let host = text.trim().to_owned();
                    if !host.is_empty() {
                        v.agent_job(
                            id,
                            tr(cx, S::Saving),
                            Box::new(move |a| {
                                a.allow_host(id, &host)
                                    .map(|_| None)
                                    .map_err(|e| e.to_string())
                            }),
                            window,
                            cx,
                        );
                    }
                });
                let add = self.input(
                    format!("agent-host-{id}"),
                    "",
                    tr(cx, S::AddHostHint),
                    false,
                    commit,
                    window,
                    cx,
                );
                let mut control = div().flex().flex_wrap().items_center().gap(px(6.));
                for (ix, host) in hosts.iter().enumerate() {
                    let rest: Vec<String> = hosts.iter().filter(|h| *h != host).cloned().collect();
                    control = control.child(
                        PillButton::secondary(
                            SharedString::from(format!("agent-host-{id}-{ix}")),
                            format!("{host} ×"),
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                let setup = Setup {
                                    network_hosts: Some(rest.clone()),
                                    ..Setup::default()
                                };
                                this.agent_save(id, setup, window, cx);
                            },
                        )),
                    );
                }
                control =
                    control.child(field_box(theme, 200.).child(Input::new(&add).appearance(false)));
                out = out.child(setting_row(
                    theme,
                    tr(cx, S::HostsYouAdded),
                    "",
                    false,
                    control,
                ));
            }
        } else {
            out = out.child(setting_row(
                theme,
                tr(cx, S::NetworkAccess),
                tr(cx, S::WindowsAnyHost),
                false,
                div(),
            ));
        }
        if let Some((server, on)) = net.loopback {
            let view = cx.entity().downgrade();
            out = out.child(setting_row(
                theme,
                tr(cx, S::OwnServer),
                tr_fill(
                    cx,
                    S::OwnServerHelp,
                    &[("name", &entry.name()), ("server", &server)],
                ),
                false,
                toggle(
                    SharedString::from(format!("agent-loopback-{id}")),
                    on,
                    tr(cx, S::OwnServer),
                    move |on, window, cx: &mut App| {
                        let setup = Setup {
                            loopback: Some(*on),
                            ..Setup::default()
                        };
                        let _ = view.update(cx, |v, cx| v.agent_save(id, setup, window, cx));
                    },
                ),
            ));
        }
        out.into_any_element()
    }

    /// Advanced: launcher arguments (a JSON list) and runtime folders.
    fn agent_advanced(
        &mut self,
        entry: &AgentEntry,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = entry.id();
        let args_now = serde_json::to_string(&entry.args).unwrap_or_default();
        let commit: super::Commit = Rc::new({
            let now = args_now.clone();
            move |v, text, window, cx| {
                if text.trim() == now {
                    return;
                }
                if let Ok(args) = serde_json::from_str::<Vec<String>>(text.trim()) {
                    v.agent_save(
                        id,
                        Setup {
                            args: Some(args),
                            ..Setup::default()
                        },
                        window,
                        cx,
                    );
                } else {
                    let notice =
                        spectrum_core::UserNotice::new(tr(cx, S::NotSaved), tr(cx, S::ArgsNotJson));
                    Self::say(window, cx, &notice, Tone::Error);
                }
            }
        });
        let args = self.input(
            format!("agent-args-{id}"),
            &args_now,
            "[\"acp\"]",
            false,
            commit,
            window,
            cx,
        );
        let paths_now = std::env::join_paths(&entry.runtime_paths)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let commit: super::Commit = Rc::new({
            let now = paths_now.clone();
            move |v, text, window, cx| {
                if text.trim() == now {
                    return;
                }
                let folders: Vec<String> = std::env::split_paths(text.trim())
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                v.agent_save(
                    id,
                    Setup {
                        runtime_paths: Some(folders),
                        ..Setup::default()
                    },
                    window,
                    cx,
                );
            }
        });
        let folders = self.input(
            format!("agent-paths-{id}"),
            &paths_now,
            tr(cx, S::None),
            false,
            commit,
            window,
            cx,
        );
        let separator = if cfg!(windows) { ";" } else { ":" };
        div()
            .flex()
            .flex_col()
            .child(setting_heading(theme, tr(cx, S::Advanced)))
            .child(setting_row(
                theme,
                tr(cx, S::LauncherArgs),
                tr(cx, S::LauncherArgsHelp),
                false,
                field_box(theme, 200.).child(Input::new(&args).appearance(false)),
            ))
            .child(setting_row(
                theme,
                tr(cx, S::RuntimeFolders),
                tr_fill(cx, S::RuntimeFoldersHelp, &[("separator", &separator)]),
                false,
                field_box(theme, 200.).child(Input::new(&folders).appearance(false)),
            ))
            .into_any_element()
    }
}
