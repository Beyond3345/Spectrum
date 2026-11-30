//! The accounts and servers Settings talks to: GitHub (spectrum-git), Zotero (spectrum-references)
//! and the agents' MCP servers (spectrum-ai). Their calls run on the Tokio runtime.

use super::SettingsView;
use super::catalogue::Field;
use super::mcp_check::{self, CheckState, Probe};
use super::system::SettingsSync;
use crate::runtime::spawn_tokio;
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};
use spectrum_ai::mcp::{McpServer, McpServers, NewServer, VariableStore};
use spectrum_core::keystore::{KeyStore, SystemSecretStore};
use spectrum_core::{AppPaths, UserNotice};
use spectrum_git::github::{
    DevicePoll, GITHUB_API, GITHUB_WEB, GitHubAuth, start_device_sign_in, wait_for_device,
};
use spectrum_references::{Endpoints, Http, Zotero};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::input::Input;
use spectrum_ui::{PillButton, Tone, field_box, setting_row, status_chip, toggle};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

fn keys(paths: &AppPaths) -> KeyStore<SystemSecretStore> {
    KeyStore::new(SystemSecretStore::new(paths))
}

fn mcp(paths: &AppPaths) -> Arc<McpServers> {
    let store: Arc<dyn VariableStore> = Arc::new(keys(paths));
    McpServers::new(paths.data_dir.clone(), store)
}

/// A server as Check starts it: its program and arguments, and the values of the variables it needs.
fn probe_for(paths: &AppPaths, server: &McpServer) -> Probe {
    let values: BTreeMap<String, String> = if server.env.is_empty() {
        BTreeMap::new()
    } else if server.env_why.is_some() {
        // the key store would not hold them: they are in the file only this account reads
        std::fs::read(paths.data_dir.join("mcp-variables.json"))
            .ok()
            .and_then(|bytes| {
                serde_json::from_slice::<BTreeMap<String, BTreeMap<String, String>>>(&bytes).ok()
            })
            .and_then(|mut all| all.remove(&server.name))
            .unwrap_or_default()
    } else {
        keys(paths)
            .held_values(&format!("mcp:{}", server.name))
            .unwrap_or_default()
    };
    Probe {
        command: server.command.clone(),
        args: server.args.clone(),
        env: server
            .env
            .iter()
            .filter_map(|name| values.get(name).map(|value| (name.clone(), value.clone())))
            .collect(),
    }
}

fn zotero(paths: &AppPaths) -> Zotero {
    Zotero::new(Http::new(Endpoints::default()), &paths.data_dir)
}

impl SettingsView {
    pub(super) fn load_github(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let status = cx
                .background_spawn(async move { GitHubAuth::new(&paths, &keys(&paths)).status() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.state.github = Some(status);
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows `status` as the GitHub account without asking the keystore (snapshots).
    pub fn set_github_status(
        &mut self,
        status: spectrum_git::github::AuthStatus,
        cx: &mut Context<Self>,
    ) {
        self.state.github = Some(status);
        cx.notify();
    }

    fn github_token(&mut self, token: String, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let signed = spawn_tokio(async move {
                let keys = keys(&paths);
                GitHubAuth::new(&paths, &keys)
                    .sign_in_with_token(&token, GITHUB_API, GITHUB_WEB)
                    .await
            })
            .await;
            let _ = this.update_in(cx, |this, window, cx| {
                match signed {
                    Ok(Ok(status)) => {
                        this.state.github = Some(status);
                        // this computer's settings and personas join the settings repository now,
                        // before another computer's first share wins over them
                        this.sync_settings_now(window, cx);
                    }
                    Ok(Err(err)) => Self::say(window, cx, &err.notice(), Tone::Error),
                    Err(err) => tracing::error!(%err, "the sign-in didn't run"),
                }
                this.forget_fields("github-");
                this.state.device = None;
                cx.notify();
            });
        })
        .detach();
    }

    /// GitHub's device sign-in: shows the code, waits until it is entered, then keeps the token.
    fn github_device(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cancel = Arc::new(AtomicBool::new(false));
        self.state.device_cancel = Some(cancel.clone());
        cx.spawn_in(window, async move |this, cx| {
            let started = spawn_tokio(start_device_sign_in(GITHUB_WEB)).await;
            let mut code = match started {
                Ok(Ok(code)) => code,
                Ok(Err(err)) => {
                    let _ = this.update_in(cx, |_, window, cx| {
                        Self::say(window, cx, &err.notice(), Tone::Error);
                    });
                    return;
                }
                Err(_) => return,
            };
            let shown = (code.user_code.clone(), code.verification_uri.clone());
            let _ = this.update(cx, |this, cx| {
                cx.open_url(&shown.1);
                this.state.device = Some(shown);
                cx.notify();
            });
            let polled =
                spawn_tokio(async move { wait_for_device(GITHUB_WEB, &mut code, &cancel).await })
                    .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.state.device = None;
                cx.notify();
                match polled {
                    Ok(Ok(DevicePoll::Token(token))) => this.github_token(token, window, cx),
                    Ok(Ok(DevicePoll::Expired)) => Self::say(
                        window,
                        cx,
                        &UserNotice::new("The code ran out", "Sign in again for a new one."),
                        Tone::Error,
                    ),
                    Ok(Ok(DevicePoll::Denied)) => Self::say(
                        window,
                        cx,
                        &UserNotice::new("GitHub said no", "The sign-in was refused on GitHub."),
                        Tone::Error,
                    ),
                    Ok(Ok(DevicePoll::Failed(why))) if why != "Cancelled." => Self::say(
                        window,
                        cx,
                        &UserNotice::new("Couldn’t sign in", why),
                        Tone::Error,
                    ),
                    Ok(Err(err)) => Self::say(window, cx, &err.notice(), Tone::Error),
                    _ => {}
                }
            });
        })
        .detach();
    }

    fn github_change(&mut self, sign_out: bool, repo: Option<bool>, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let status = cx
                .background_spawn(async move {
                    let keys = keys(&paths);
                    let auth = GitHubAuth::new(&paths, &keys);
                    let done = if sign_out {
                        auth.sign_out()
                    } else {
                        repo.map_or(Ok(()), |on| auth.set_settings_repo(on))
                    };
                    if let Err(err) = done {
                        tracing::warn!(%err, "can't change the GitHub account");
                    }
                    auth.status()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.state.github = Some(status);
                cx.notify();
            });
        })
        .detach();
    }

    /// Sync settings now: the settings repository brought up to date both ways, then what it says.
    pub(super) fn sync_settings_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.settings_sync == SettingsSync::Running {
            return;
        }
        self.state.settings_sync = SettingsSync::Running;
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let done = spawn_tokio(crate::github::follow::follow(paths, false)).await;
            let _ = this.update(cx, |this, cx| {
                this.state.settings_sync = SettingsSync::Said(match done {
                    Ok(Ok(followed)) => {
                        if let Some(settings) = followed.settings {
                            this.settings = settings;
                            this.refresh_fields();
                            cx.emit(super::SettingsEvent::Changed(Box::new(
                                this.settings.clone(),
                            )));
                        }
                        followed.note
                    }
                    Ok(Err(err)) => format!("Couldn’t sync: {err}"),
                    Err(err) => format!("Couldn’t sync: {err}"),
                });
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn load_computer(&mut self, cx: &mut Context<Self>) {
        let data_dir = self.paths.data_dir.clone();
        cx.spawn(async move |this, cx| {
            let name = cx
                .background_spawn(
                    async move { spectrum_git::read_computer(&data_dir).map(|m| m.name) },
                )
                .await;
            let _ = this.update(cx, |this, cx| {
                this.state.computer = name.ok();
                this.inputs.remove("computer-name");
                cx.notify();
            });
        })
        .detach();
    }

    /// This computer's name, as commits and the settings repository say it; cleared, the system's name.
    pub(super) fn computer_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(name) = self.state.computer.clone() else {
            return setting_row(theme, field.label, field.help, found, div()).into_any_element();
        };
        let commit = Rc::new(
            |v: &mut SettingsView, text: String, _: &mut Window, cx: &mut Context<Self>| {
                if v.state.computer.as_deref() == Some(text.trim()) {
                    return;
                }
                let data_dir = v.paths.data_dir.clone();
                cx.spawn(async move |this, cx| {
                    let named = cx
                        .background_spawn(async move {
                            spectrum_git::set_machine_name(&data_dir, &text).map(|m| m.name)
                        })
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        match named {
                            Ok(name) => this.state.computer = Some(name),
                            Err(err) => tracing::warn!(%err, "can't keep this computer's name"),
                        }
                        // cleared, the field shows the system's name again
                        this.inputs.remove("computer-name");
                        cx.notify();
                    });
                })
                .detach();
            },
        );
        let input = self.input(
            "computer-name",
            &name,
            "This computer",
            false,
            commit,
            window,
            cx,
        );
        setting_row(
            theme,
            field.label,
            "How your other computers name this one, and what its backups to GitHub are called. Clear it to use the system’s name.",
            found,
            field_box(theme, 220.).child(Input::new(&input).appearance(false)),
        )
        .into_any_element()
    }

    pub(super) fn github_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(status) = self.state.github.clone() else {
            return setting_row(theme, field.label, "Looking…", found, div()).into_any_element();
        };
        if status.signed_in {
            let name = if status.name.is_empty() {
                status.login.clone()
            } else {
                format!("{} ({})", status.name, status.login)
            };
            return div()
                .child(setting_row(
                    theme,
                    field.label,
                    format!("Signed in as {name}"),
                    found,
                    div().flex().gap(px(6.)).child(status_chip(theme, true, "Connected")).child(
                        PillButton::secondary("github-out", "Sign out")
                            .on_click(cx.listener(|this, _, _, cx| this.github_change(true, None, cx))),
                    ),
                ))
                .child(setting_row(
                    theme,
                    "Keep my settings in a private repository",
                    "Appearance, editor, spelling, shortcuts, personas, your own skills, the folders on Home and tag colours follow you in spectrum-settings on GitHub. API keys, tokens and folders on disk stay on each computer.",
                    false,
                    toggle("github-repo", status.settings_repo, "Keep my settings in a private repository", {
                        let this = cx.entity().downgrade();
                        move |on, _, cx: &mut App| {
                            let on = *on;
                            let _ = this.update(cx, |v, cx| v.github_change(false, Some(on), cx));
                        }
                    }),
                ))
                .when(status.settings_repo, |d| {
                    let syncing = self.state.settings_sync == SettingsSync::Running;
                    let note = match &self.state.settings_sync {
                        SettingsSync::Running => "Syncing…".to_owned(),
                        SettingsSync::Said(said) => said.clone(),
                        SettingsSync::Idle => {
                            "Spectrum also syncs them at start and after each change".into()
                        }
                    };
                    d.child(setting_row(
                        theme,
                        "Sync settings now",
                        note,
                        false,
                        PillButton::secondary("github-sync-settings", "Sync now")
                            .disabled(syncing)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sync_settings_now(window, cx);
                            })),
                    ))
                })
                .into_any_element();
        }
        let commit = Rc::new(
            |v: &mut SettingsView, text: String, window: &mut Window, cx: &mut Context<Self>| {
                if !text.trim().is_empty() {
                    v.github_token(text, window, cx);
                }
            },
        );
        let token = self.input(
            "github-token",
            "",
            "Paste a token",
            true,
            commit,
            window,
            cx,
        );
        let device = self.state.device.clone();
        let mut out = div().child(setting_row(
            theme,
            "Sign in with GitHub",
            "Opens GitHub in your browser to enter a code",
            found,
            match &device {
                Some(_) => PillButton::secondary("github-cancel", "Cancel")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(c) = &this.state.device_cancel {
                            c.store(true, Ordering::Relaxed);
                        }
                        this.state.device = None;
                        cx.notify();
                    }))
                    .into_any_element(),
                None => PillButton::primary("github-in", "Sign in")
                    .disabled(!status.device_sign_in)
                    .on_click(cx.listener(|this, _, window, cx| this.github_device(window, cx)))
                    .into_any_element(),
            },
        ));
        if let Some((code, uri)) = device {
            out = out.child(setting_row(
                theme,
                format!("Enter {code}"),
                format!("at {uri}; Spectrum waits until you have"),
                true,
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .child(code.clone()),
            ));
        }
        out.child(setting_row(
            theme,
            "Token",
            "Or paste a fine-grained token with Contents read and write",
            false,
            field_box(theme, 220.).child(Input::new(&token).appearance(false)),
        ))
        .into_any_element()
    }

    pub(super) fn load_zotero(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let status = spawn_tokio(async move { zotero(&paths).status().await })
                .await
                .ok();
            let _ = this.update(cx, |this, cx| {
                this.state.zotero = status;
                cx.notify();
            });
        })
        .detach();
    }

    fn zotero_authorise(&mut self, forget: bool, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let done = spawn_tokio(async move {
                let z = zotero(&paths);
                if forget {
                    z.forget_key().await.map(|()| None)
                } else {
                    z.authorise().await.map(Some)
                }
            })
            .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Ok(Err(err)) = done {
                    Self::say(window, cx, &err.notice(), Tone::Error);
                }
                this.load_zotero(cx);
            });
        })
        .detach();
    }

    pub(super) fn zotero_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(z) = self.state.zotero.clone() else {
            return setting_row(theme, field.label, "Looking for Zotero…", found, div())
                .into_any_element();
        };
        let help = z.message.clone().unwrap_or_else(|| {
            let bbt = z.better_bibtex.as_ref().map_or_else(
                || "without Better BibTeX".to_owned(),
                |v| format!("Better BibTeX {v}"),
            );
            format!("Zotero {} · {bbt}", z.version)
        });
        let action = if z.authorised {
            PillButton::secondary("zotero-forget", "Forget access").on_click(
                cx.listener(|this, _, window, cx| this.zotero_authorise(true, window, cx)),
            )
        } else {
            PillButton::primary("zotero-allow", "Allow in Zotero…")
                .disabled(!z.running)
                .on_click(
                    cx.listener(|this, _, window, cx| this.zotero_authorise(false, window, cx)),
                )
        };
        div()
            .child(setting_row(
                theme,
                field.label,
                help,
                found,
                div()
                    .flex()
                    .gap(px(6.))
                    .child(status_chip(
                        theme,
                        z.running,
                        if z.running { "Running" } else { "Not open" },
                    ))
                    .child(
                        PillButton::secondary("zotero-check", "Check again")
                            .on_click(cx.listener(|this, _, _, cx| this.load_zotero(cx))),
                    )
                    .child(action),
            ))
            .into_any_element()
    }

    pub(super) fn load_mcp(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let list = cx.background_spawn(async move { mcp(&paths).list() }).await;
            let _ = this.update(cx, |this, cx| {
                this.state.mcp = Some(list);
                cx.notify();
            });
        })
        .detach();
    }

    /// Starts a stdio server off the UI thread and shows what it lists, or why it gave nothing.
    fn check_mcp(&mut self, server: McpServer, cx: &mut Context<Self>) {
        let name = server.name.clone();
        self.state
            .mcp_checks
            .insert(name.clone(), CheckState::Checking);
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let probe = cx
                .background_spawn(async move { probe_for(&paths, &server) })
                .await;
            let found = spawn_tokio(async move { mcp_check::check(&probe).await }).await;
            let state = match found {
                Ok(Ok(tools)) => CheckState::Found(tools),
                Ok(Err(why)) => CheckState::Failed(why.to_string()),
                Err(err) => CheckState::Failed(format!("The check couldn’t run: {err}")),
            };
            let _ = this.update(cx, |this, cx| {
                this.state.mcp_checks.insert(name, state);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Adds, removes or switches a server, then lists them again.
    fn mcp_change(&mut self, change: McpChange, window: &mut Window, cx: &mut Context<Self>) {
        // a removed server's last check goes with it, so a new server of that name doesn't wear it
        let removed = match &change {
            McpChange::Remove(name) => Some(name.clone()),
            _ => None,
        };
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let done = spawn_tokio(async move {
                let servers = mcp(&paths);
                match change {
                    McpChange::Add(new) => servers.add(new),
                    McpChange::Remove(name) => servers.remove(&name).await,
                    McpChange::On(name, on) => servers.set_on(&name, on).await,
                }
                .map_err(|e| e.to_string())
            })
            .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Ok(Err(err)) = done {
                    Self::say(
                        window,
                        cx,
                        &UserNotice::new("Couldn’t change the MCP servers", err),
                        Tone::Error,
                    );
                }
                this.forget_fields("mcp-");
                if let Some(name) = removed {
                    this.state.mcp_checks.remove(&name);
                }
                this.load_mcp(cx);
            });
        })
        .detach();
    }

    pub(super) fn mcp_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let nothing: super::Commit = Rc::new(|_, _, _, _| {});
        let name = self.input("mcp-name", "", "Name", false, nothing.clone(), window, cx);
        let command = self.input(
            "mcp-command",
            "",
            "Command and arguments, or https:// address",
            false,
            nothing,
            window,
            cx,
        );
        let servers = self.state.mcp.clone().unwrap_or_default();
        let on = servers.iter().filter(|s| s.on).count();
        let mut out = div().child(setting_row(
            theme,
            field.label,
            format!("{} · {on} of {} on", field.help, servers.len()),
            found,
            div(),
        ));
        for (ix, server) in servers.iter().enumerate() {
            let what = server.url.clone().unwrap_or_else(|| {
                std::iter::once(server.command.clone())
                    .chain(server.args.iter().cloned())
                    .collect::<Vec<_>>()
                    .join(" ")
            });
            let check = self.state.mcp_checks.get(&server.name);
            let checking = matches!(check, Some(CheckState::Checking));
            // the row keeps its command, and what Check found after it
            let help = match check {
                Some(CheckState::Found(tools)) => format!("{what} · {}", mcp_check::summary(tools)),
                Some(CheckState::Failed(why)) => format!("{what} · Check failed: {why}"),
                _ => what,
            };
            let (n1, n2) = (server.name.clone(), server.name.clone());
            let to_check = server.clone();
            let this = cx.entity().downgrade();
            let button = PillButton::secondary(
                SharedString::from(format!("mcp-check-{ix}")),
                if checking { "Checking…" } else { "Check" },
            )
            .disabled(checking)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.check_mcp(to_check.clone(), cx);
            }));
            out = out.child(setting_row(
                theme,
                server.name.clone(),
                help,
                false,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    // a Streamable HTTP address has no program to start
                    .when(server.url.is_none(), |d| d.child(button))
                    .child(toggle(
                        SharedString::from(format!("mcp-on-{ix}")),
                        server.on,
                        server.name.clone(),
                        move |on, window, cx: &mut App| {
                            let on = *on;
                            let name = n1.clone();
                            let _ = this.update(cx, |v, cx| {
                                v.mcp_change(McpChange::On(name, on), window, cx);
                            });
                        },
                    ))
                    .child(
                        PillButton::danger(
                            SharedString::from(format!("mcp-remove-{ix}")),
                            "Remove",
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.mcp_change(McpChange::Remove(n2.clone()), window, cx);
                            },
                        )),
                    ),
            ));
        }
        out.child(setting_row(
            theme,
            "Add server",
            "A program that speaks MCP over stdio, or a Streamable HTTP address",
            false,
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(field_box(theme, 110.).child(Input::new(&name).appearance(false)))
                .child(field_box(theme, 200.).child(Input::new(&command).appearance(false)))
                .child(
                    PillButton::secondary("mcp-add", "Add").on_click(cx.listener(
                        |this, _, window, cx| {
                            let name = this.typed("mcp-name", cx).trim().to_owned();
                            let typed = this.typed("mcp-command", cx).trim().to_owned();
                            if name.is_empty() || typed.is_empty() {
                                return;
                            }
                            let mut new = NewServer {
                                name,
                                ..NewServer::default()
                            };
                            if typed.starts_with("https://") || typed.starts_with("http://") {
                                new.url = Some(typed);
                            } else {
                                let mut words = typed.split_whitespace().map(str::to_owned);
                                new.command = words.next().unwrap_or_default();
                                new.args = words.collect();
                            }
                            this.mcp_change(McpChange::Add(new), window, cx);
                        },
                    )),
                ),
        ))
        .into_any_element()
    }
}

enum McpChange {
    Add(NewServer),
    Remove(String),
    On(String, bool),
}
