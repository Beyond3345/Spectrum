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
use spectrum_theme::{RADIUS_CARD, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::Input;
use spectrum_ui::{
    IconName, PillButton, SpectrumIcon, Tone, choice_menu, confirm, field_box, icon,
    setting_heading, setting_row, toggle,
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
pub(crate) fn state_chip(theme: &SpectrumTheme, entry: &AgentEntry) -> AnyElement {
    let (text, tone) = entry.state.chip();
    let (fg, bg) = match tone {
        AgentTone::Good => (theme.green, theme.green_soft),
        AgentTone::Warn => (theme.amber, theme.amber_soft),
        AgentTone::Bad => (theme.red, theme.red_soft),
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
pub(crate) fn unconfined_notice(theme: &SpectrumTheme) -> gpui_kit::Div {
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
        .child(div().flex_1().min_w_0().child(words::UNCONFINED))
}

fn tilde(path: &std::path::Path) -> String {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    match home.and_then(|h| path.strip_prefix(h).ok().map(std::path::Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

type Job = Box<dyn FnOnce(&LocalAgents) -> Result<Option<String>, String> + Send>;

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
    fn agent_job(
        &mut self,
        id: &'static str,
        busy: &'static str,
        job: Job,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.agents.busy.is_some() {
            return;
        }
        self.state.agents.busy = Some((id, busy));
        let agents = self.agents();
        cx.spawn_in(window, async move |this, cx| {
            let done = cx.background_spawn(async move { job(&agents) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.state.agents.busy = None;
                match done {
                    Ok(Some(said)) => Self::say(
                        window,
                        cx,
                        &spectrum_core::UserNotice::new("Done", said),
                        Tone::Success,
                    ),
                    Ok(None) => {}
                    Err(why) => Self::say(
                        window,
                        cx,
                        &spectrum_core::UserNotice::new("That didn’t work", why),
                        Tone::Error,
                    ),
                }
                this.forget_fields("agent-");
                this.load_agents(cx);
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
            "Saving…",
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
        self.state.agents.busy = Some((id, "Testing…"));
        let agents = self.agents();
        cx.spawn_in(window, async move |this, cx| {
            let done = spawn_tokio(async move { agents.test(id).await }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.state.agents.busy = None;
                if let Ok(Err(why)) = done {
                    Self::say(
                        window,
                        cx,
                        &spectrum_core::UserNotice::new("That didn’t work", why),
                        Tone::Error,
                    );
                }
                this.load_agents(cx);
            });
        })
        .detach();
    }

    /// Asks first, naming the package and both versions, then installs (or updates to) the pinned adapter.
    fn agent_install(entry: &AgentEntry, window: &mut Window, cx: &mut Context<Self>) {
        let Some(a) = entry.profile.adapter else {
            return;
        };
        let id = entry.id();
        let update = entry.adapter_installed.is_some();
        let message = match &entry.adapter_installed {
            Some(old) => format!(
                "Spectrum replaces {} {old} with {}, from npm with its install scripts off, checked against the versions it pins ({}).",
                a.package, a.version, a.size
            ),
            None => format!(
                "Spectrum installs {} {} ({}) from npm with its install scripts off, checked against the versions it pins. It runs inside isolation like the agent.",
                a.package, a.version, a.size
            ),
        };
        let view = cx.entity().downgrade();
        confirm(
            window,
            cx,
            format!(
                "{} the {} adapter?",
                if update { "Update" } else { "Install" },
                entry.name()
            ),
            message,
            if update { "Update" } else { "Install" }.into(),
            move |window, cx| {
                let _ = view.update(cx, |v, cx| {
                    v.agent_job(
                        id,
                        if update {
                            "Updating…"
                        } else {
                            "Installing…"
                        },
                        Box::new(move |a| {
                            a.install_adapter(id)
                                .map(|()| None)
                                .map_err(|e| e.to_string())
                        }),
                        window,
                        cx,
                    );
                });
            },
        );
    }

    fn agent_choose(id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: cfg!(target_os = "macos"),
            multiple: false,
            prompt: Some("Choose".into()),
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
            Action::Copy => self.agent_job(
                id,
                "Copying…",
                Box::new(move |a| {
                    a.import_login(id)
                        .map(|n| {
                            Some(format!(
                                "Copied {n} login file{}. Press Test.",
                                if n == 1 { "" } else { "s" }
                            ))
                        })
                        .map_err(|e| e.to_string())
                }),
                window,
                cx,
            ),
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
            format!(
                "Agents run in Windows isolation (AppContainer or a low-integrity token), each in a home of its own. {}",
                words::WINDOWS_LIMITS
            )
        } else {
            "Agents run in macOS isolation (Seatbelt), each in a home of its own".to_owned()
        };
        let mut out = div().flex().flex_col().child(setting_row(
            theme,
            "Sandbox",
            sandbox,
            found,
            spectrum_ui::status_chip(
                theme,
                isolated,
                if isolated { "Active" } else { "Unavailable" },
            ),
        ));
        let Some(list) = self.state.agents.list.clone() else {
            return out
                .child(setting_row(
                    theme,
                    field.label,
                    "Looking for agents on this computer…",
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
            out = out.child(setting_heading(theme, group.title()));
            if group == Group::SetUp {
                out = out.child(
                    div()
                        .px(px(8.))
                        .pb(px(6.))
                        .text_size(px(11.))
                        .text_color(theme.text_secondary)
                        .child("These appear in the agent workspace."),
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
        let line = working.map_or_else(|| words::status_line(entry), str::to_owned);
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
                                if entry.profile.adapter.is_some() {
                                    "ACP adapter"
                                } else {
                                    "Native ACP"
                                },
                                entry.profile.support().label()
                            ))),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_secondary)
                            .child(line),
                    ),
            )
            .child(state_chip(theme, entry))
            .when(can_test, |d| {
                d.child(
                    PillButton::secondary(SharedString::from(format!("agent-test-{id}")), "Test")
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
                        if open { "Done" } else { "Set up" },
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
            card = card.child(unconfined_notice(theme));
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
        if let Some(why) = p.unavailable() {
            return out
                .child(setting_row(theme, "Unavailable", why, false, div()))
                .into_any_element();
        }
        // the one next step
        if let Some(step) = words::next_step(entry) {
            let mut control = div().flex().items_center().gap(px(6.));
            if let Some(code) = step.code.clone() {
                control = control.child(
                    PillButton::secondary(
                        SharedString::from(format!("agent-copy-{id}")),
                        "Copy command",
                    )
                    .on_click(move |_, _, cx: &mut App| {
                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(code.clone()));
                    }),
                );
            }
            if let Some(action) = step.action.filter(|a| *a != Action::Key) {
                let label = match action {
                    Action::Test => "Test",
                    Action::Install => "Install adapter",
                    Action::Update => "Update adapter",
                    Action::Copy => "Copy existing login",
                    Action::Choose => "Choose the program…",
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
            out = out.child(setting_row(theme, "Next step", help, false, control));
        }
        // the program
        let program = entry.found.as_ref().map_or_else(
            || "Not found".to_owned(),
            |f| format!("{} · {}", words::source_text(entry), tilde(&f.program)),
        );
        out = out.child(setting_row(
            theme,
            "Program",
            program,
            false,
            div()
                .flex()
                .gap(px(6.))
                .child(
                    PillButton::secondary(
                        SharedString::from(format!("agent-choose-{id}")),
                        "Choose…",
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
                            "Use the one found",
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
        let test = words::test_sentence(entry);
        if !test.is_empty() {
            out = out.child(setting_row(theme, "Last Test", test, false, div()));
        }
        // the adapter Spectrum pins
        if let Some(a) = p.adapter {
            let offered = words::next_step(entry)
                .and_then(|s| s.action)
                .is_some_and(|a| matches!(a, Action::Install | Action::Update));
            let installed = match &entry.adapter_installed {
                Some(v) if v == a.version => format!("Installed by Spectrum: {v}"),
                Some(v) => format!("Installed {v}, needs {}", a.version),
                None => "Not installed".to_owned(),
            };
            let e = entry.clone();
            out = out.child(setting_row(
                theme,
                "ACP adapter",
                format!(
                    "{} {} · {} · {} · {installed}",
                    a.package,
                    a.version,
                    if a.official { "Official" } else { "Community" },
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
                                    if entry.adapter_installed.is_some() {
                                        "Update adapter"
                                    } else {
                                        "Install adapter"
                                    },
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
                                "Remove",
                            )
                            .disabled(busy)
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.agent_job(
                                        id,
                                        "Removing…",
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
            let help = if entry.login_copied {
                "A copied login is in Spectrum."
            } else if entry.login_found {
                "A login was found on this computer. Spectrum copies it into the agent’s own home only when you ask."
            } else {
                "No login was found on this computer."
            };
            let help = match p.sign_in {
                Some(cmd) => format!("{help} Sign in with: {cmd}"),
                None => help.to_owned(),
            };
            out = out.child(setting_row(
                theme,
                "Login",
                help,
                false,
                PillButton::secondary(
                    SharedString::from(format!("agent-login-{id}")),
                    "Copy existing login",
                )
                .disabled(busy || !entry.login_found)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.agent_job(
                        id,
                        "Copying…",
                        Box::new(move |a| {
                            a.import_login(id)
                                .map(|n| {
                                    Some(format!(
                                        "Copied {n} login file{}. Press Test.",
                                        if n == 1 { "" } else { "s" }
                                    ))
                                })
                                .map_err(|e| e.to_string())
                        }),
                        window,
                        cx,
                    );
                })),
            ));
        }
        if let Some(with) = entry.sign_in_with.as_deref() {
            let login_word = if id == "codex" {
                "ChatGPT login"
            } else {
                "Copied login"
            };
            out = out.child(setting_row(
                theme,
                "Sign in with",
                "Both are in Spectrum: choose which the agent uses",
                false,
                choice_menu(
                    SharedString::from(format!("agent-with-{id}")),
                    theme,
                    vec![login_word.into(), p.key_word().to_owned().into()],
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
            let placeholder = if entry.has_key {
                "Saved on this computer".to_owned()
            } else {
                format!("Paste your {}", p.key_word())
            };
            let key = self.input(
                format!("agent-key-{id}"),
                "",
                &placeholder,
                true,
                commit,
                window,
                cx,
            );
            out = out.child(setting_row(
                theme,
                if p.key_word() == "API key" {
                    "API key"
                } else {
                    "Access token"
                },
                format!(
                    "Kept in the key store, given to the agent as {}",
                    entry.key_env
                ),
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
                                "Remove",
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
                "Network access",
                if net.listed {
                    format!(
                        "{} hosts: its provider’s, Spectrum’s tools’ and yours. If a task fails to connect, choose Any host again.",
                        net.all_hosts().len()
                    )
                } else if net.sure {
                    "Any public HTTPS host. Its documentation lists the hosts it needs, so it can be held to them.".to_owned()
                } else {
                    "Any public HTTPS host.".to_owned()
                },
                false,
                choice_menu(
                    SharedString::from(format!("agent-net-{id}")),
                    theme,
                    vec!["Listed hosts only".into(), "Any host".into()],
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
                            "Saving…",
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
                    "Add a host, such as gateway.example.com",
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
                out = out.child(setting_row(theme, "Hosts you added", "", false, control));
            }
        } else {
            out = out.child(setting_row(
                theme,
                "Network access",
                "Any public HTTPS host: Windows can’t hold an agent to a list of hosts.",
                false,
                div(),
            ));
        }
        if let Some((server, on)) = net.loopback {
            let view = cx.entity().downgrade();
            out = out.child(setting_row(
                theme,
                "Its own server",
                format!(
                    "Let {}’s {server} use a port on this computer",
                    entry.name()
                ),
                false,
                toggle(
                    SharedString::from(format!("agent-loopback-{id}")),
                    on,
                    "Its own server",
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
                match serde_json::from_str::<Vec<String>>(text.trim()) {
                    Ok(args) => v.agent_save(
                        id,
                        Setup {
                            args: Some(args),
                            ..Setup::default()
                        },
                        window,
                        cx,
                    ),
                    Err(_) => Self::say(
                        window,
                        cx,
                        &spectrum_core::UserNotice::new(
                            "Not saved",
                            "Launcher arguments must be a JSON list of strings, such as [\"acp\"].",
                        ),
                        Tone::Error,
                    ),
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
            "None",
            false,
            commit,
            window,
            cx,
        );
        let separator = if cfg!(windows) { ";" } else { ":" };
        div()
            .flex()
            .flex_col()
            .child(setting_heading(theme, "Advanced"))
            .child(setting_row(
                theme,
                "Launcher arguments",
                "A JSON list, after the program",
                false,
                field_box(theme, 200.).child(Input::new(&args).appearance(false)),
            ))
            .child(setting_row(
                theme,
                "Runtime folders",
                format!("More folders it may read, separated by {separator}"),
                false,
                field_box(theme, 200.).child(Input::new(&folders).appearance(false)),
            ))
            .into_any_element()
    }
}
