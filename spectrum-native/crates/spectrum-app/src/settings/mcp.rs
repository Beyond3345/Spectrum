//! Settings › Agents › MCP servers (S-AG4, AG47–AG50; 2.8's `McpServers.tsx`): the user's own servers for the
//! Spectrum agent, each a card. Added off; Check starts one isolated and lists its tools, which On needs; Set up
//! shows where it may connect (its hosts or any host, the ports on this computer it may reach, never Spectrum's)
//! and its environment variables (names shown, values kept in the keychain or DPAPI and shown as dots). A command
//! that downloads its program (npx, uvx) is offered its registry before its first Check; a Check stopped by the
//! network gate names the hosts asked for, each with Allow, and Allow and check again; Details shows the
//! program's own words. The engine is spectrum-ai's `McpServers`, one per data folder for the app's life, so the
//! hosts the agent's calls were refused show here too.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};
use spectrum_ai::mcp::{McpError, McpServer, McpServers, NewServer, VariableStore};
use spectrum_core::{AppPaths, UserNotice};
use spectrum_i18n::Message as _;
use spectrum_i18n::settings::Key as S;
use spectrum_theme::{RADIUS_CARD, SpectrumTheme};
use spectrum_ui::{PillButton, Tone, setting_row, toggle, tr, tr_fill};

use super::SettingsView;
use super::catalogue::Field;
use super::mcp_check::{self, CheckState};
use crate::runtime::spawn_tokio;

/// The servers of a data folder, one engine for the app's life (Settings and the agent's turns share it).
pub(crate) fn servers(paths: &AppPaths) -> Arc<McpServers> {
    static SHARED: Mutex<Vec<(PathBuf, Arc<McpServers>)>> = Mutex::new(Vec::new());
    let mut shared = SHARED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, servers)) = shared.iter().find(|(dir, _)| *dir == paths.data_dir) {
        return servers.clone();
    }
    let store: Arc<dyn VariableStore> = Arc::new(super::people::keys(paths));
    let servers = McpServers::new(paths.data_dir.clone(), store);
    shared.push((paths.data_dir.clone(), servers.clone()));
    servers
}

/// A server as the section lists it: with the hosts it was refused that its list still leaves out.
#[derive(Debug, Clone)]
pub(crate) struct Listed {
    pub server: McpServer,
    pub refused: Vec<String>,
}

/// The section's state.
#[derive(Default)]
pub(crate) struct McpState {
    pub list: Option<Vec<Listed>>,
    /// Check's answer for each server, by name.
    pub checks: HashMap<String, CheckState>,
    /// The server whose Set up is open, and the one whose Details shows.
    pub open: Option<String>,
    pub details: Option<String>,
}

#[derive(Clone)]
pub(super) enum McpChange {
    Add(NewServer),
    Remove(String),
    On(String, bool),
    Network {
        name: String,
        hosts: Option<Vec<String>>,
        any_host: Option<bool>,
        ports: Option<Vec<i64>>,
    },
    Variables(String, BTreeMap<String, Option<String>>),
}

impl McpChange {
    fn name(&self) -> &str {
        match self {
            Self::Add(new) => &new.name,
            Self::Remove(name)
            | Self::On(name, _)
            | Self::Network { name, .. }
            | Self::Variables(name, _) => name,
        }
    }
}

pub(super) fn allow(name: &str, hosts: &[String], more: &[String]) -> McpChange {
    let mut all = hosts.to_vec();
    all.extend(more.iter().filter(|h| !hosts.contains(h)).cloned());
    McpChange::Network {
        name: name.to_owned(),
        hosts: Some(all),
        any_host: None,
        ports: None,
    }
}

pub(super) fn hint(text: impl Into<SharedString>, theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .text_size(px(11.))
        .text_color(theme.text_secondary)
        .child(text.into())
}

pub(super) fn mono(text: impl Into<SharedString>) -> gpui_kit::Div {
    div()
        .font_family(spectrum_theme::editor_font_family())
        .child(text.into())
}

impl SettingsView {
    pub(super) fn load_mcp(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_spawn(async move {
                    let servers = servers(&paths);
                    servers
                        .list()
                        .into_iter()
                        .map(|server| Listed {
                            refused: servers.refused_hosts(&server),
                            server,
                        })
                        .collect()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.state.mcp.list = Some(list);
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows a Check's answer without starting the server (snapshots); `open` opens its Set up.
    pub fn show_mcp_check(
        &mut self,
        name: &str,
        failed: Option<(String, Vec<String>, String)>,
        open: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some((message, refused, details)) = failed {
            self.state.mcp.checks.insert(
                name.to_owned(),
                CheckState::Failed {
                    message,
                    refused,
                    details,
                },
            );
            self.state.mcp.details = Some(name.to_owned());
        }
        if open {
            self.state.mcp.open = Some(name.to_owned());
        }
        self.load_mcp(cx);
        cx.notify();
    }

    /// Scrolls the pane to `from_bottom` px above its end (snapshots of the sections at the foot of a pane).
    pub fn scroll_pane_from_bottom(&mut self, from_bottom: f32, cx: &mut Context<Self>) {
        let end = self.scroll.max_offset().y;
        self.scroll.set_offset(gpui_kit::point(
            px(0.),
            -(end - px(from_bottom)).max(px(0.)),
        ));
        cx.notify();
    }

    /// Starts the server isolated, off the UI thread, and shows what it lists, or why it gave nothing; the
    /// tools it lists are pinned, so it can be switched on.
    fn check_mcp(&mut self, name: String, cx: &mut Context<Self>) {
        self.state
            .mcp
            .checks
            .insert(name.clone(), CheckState::Checking);
        let paths = self.paths.clone();
        let asked = name.clone();
        let locale = spectrum_ui::locale(cx);
        cx.spawn(async move |this, cx| {
            let found = spawn_tokio(async move {
                let servers = servers(&paths);
                let found = servers.check(&asked).await;
                servers.stop(&asked).await;
                found
            })
            .await;
            let state = match found {
                Ok(Ok(tools)) => CheckState::Found(tools.into_iter().map(Into::into).collect()),
                Ok(Err(McpError::Failed {
                    message,
                    refused,
                    details,
                })) => CheckState::Failed {
                    message,
                    refused,
                    details,
                },
                Ok(Err(why)) => CheckState::Failed {
                    message: why.to_string(),
                    refused: Vec::new(),
                    details: String::new(),
                },
                Err(err) => CheckState::Failed {
                    message: S::McpCheckFailed.fill(locale, &[("error", &err)]),
                    refused: Vec::new(),
                    details: String::new(),
                },
            };
            let _ = this.update(cx, |this, cx| {
                this.state.mcp.checks.insert(name, state);
                // what it was refused, now on the list
                this.load_mcp(cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Changes a server, then lists them again; `then_check` checks it once the change is made.
    pub(super) fn mcp_change(
        &mut self,
        change: McpChange,
        then_check: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = change.name().to_owned();
        let removed = matches!(change, McpChange::Remove(_));
        // the fields a change took, made afresh once it is made (a long key stays in its field if refused)
        let taken = match &change {
            McpChange::Add(_) => Some("mcp-new-".to_owned()),
            McpChange::Variables(..) => Some(format!("mcp-var-{name}.")),
            McpChange::Network { .. } => Some(format!("mcp-net-{name}.")),
            McpChange::Remove(_) | McpChange::On(..) => None,
        };
        let paths = self.paths.clone();
        cx.spawn_in(window, async move |this, cx| {
            let done = spawn_tokio(async move {
                let servers = servers(&paths);
                match change {
                    McpChange::Add(new) => servers.add(new),
                    McpChange::Remove(name) => servers.remove(&name).await,
                    McpChange::On(name, on) => servers.set_on(&name, on).await,
                    McpChange::Network {
                        name,
                        hosts,
                        any_host,
                        ports,
                    } => {
                        servers
                            .set_network(&name, hosts.as_deref(), any_host, ports.as_deref())
                            .await
                    }
                    McpChange::Variables(name, changes) => {
                        servers.set_variables(&name, &changes).await
                    }
                }
                .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update_in(cx, |this, window, cx| {
                if let Err(err) = &done {
                    let notice = UserNotice::new(tr(cx, S::McpCantChange), err.clone());
                    Self::say(window, cx, &notice, Tone::Error);
                } else {
                    if let Some(prefix) = &taken {
                        this.forget_fields(prefix);
                    }
                    // a removed server's last check goes with it, so a new one of that name doesn't wear it
                    if removed {
                        this.state.mcp.checks.remove(&name);
                    }
                    if then_check {
                        this.check_mcp(name.clone(), cx);
                    }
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
        let listed = self.state.mcp.list.clone().unwrap_or_default();
        let on = listed.iter().filter(|l| l.server.on).count();
        let mut out = div().flex().flex_col().child(setting_row(
            theme,
            field.label,
            tr_fill(
                cx,
                S::McpOnCount,
                &[("help", &field.help), ("on", &on), ("total", &listed.len())],
            ),
            found,
            div(),
        ));
        out = out.child(
            div()
                .px(px(8.))
                .py(px(6.))
                .child(hint(tr(cx, S::McpIntro), theme)),
        );
        for l in &listed {
            out = out.child(self.mcp_card(l, theme, window, cx));
        }
        out.child(self.mcp_add_row(theme, window, cx))
            .into_any_element()
    }

    /// A server's card: its name and command, Check, On, Set up, Remove; what a Check found or why it stopped;
    /// open, where it may connect and its variables.
    fn mcp_card(
        &mut self,
        l: &Listed,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let s = &l.server;
        let name = s.name.clone();
        let check = self.state.mcp.checks.get(&name).cloned();
        let open = self.state.mcp.open.as_deref() == Some(name.as_str());
        let head = Self::mcp_head(l, check.as_ref(), open, theme, cx);
        let (reads, asks) = (tr(cx, S::McpReadsOnly), tr(cx, S::McpAsksFirst));
        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(10.))
            .mb(px(8.))
            .rounded(px(RADIUS_CARD))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .child(head);
        card = card.children(Self::mcp_download(l, check.as_ref(), theme, cx));
        if let Some(CheckState::Failed {
            message,
            refused,
            details,
        }) = &check
        {
            card = card.child(self.mcp_failure(l, message, refused, details, theme, cx));
        }
        if let Some(CheckState::Found(tools)) = &check {
            for tool in tools {
                card = card.child(hint(
                    format!(
                        "{} · {}{}",
                        tool.name,
                        if tool.read_only { reads } else { asks },
                        if tool.description.is_empty() {
                            String::new()
                        } else {
                            format!(" · {}", tool.description)
                        }
                    ),
                    theme,
                ));
            }
        }
        if open {
            if !cfg!(windows) {
                card = card.child(self.mcp_network(l, check.as_ref(), theme, window, cx));
            }
            card = card.child(self.mcp_variables(s, theme, window, cx));
        }
        card.into_any_element()
    }

    /// The card's head: name, command and what it is doing; Check, On, Set up or Done, Remove.
    #[allow(clippy::too_many_lines)] // its words, its state and its four buttons
    fn mcp_head(
        l: &Listed,
        check: Option<&CheckState>,
        open: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let s = &l.server;
        let name = s.name.clone();
        let what = s.url.clone().unwrap_or_else(|| {
            std::iter::once(s.command.clone())
                .chain(s.args.iter().cloned())
                .collect::<Vec<_>>()
                .join(" ")
        });
        let checking = matches!(check, Some(CheckState::Checking));
        let status = match check {
            Some(CheckState::Found(tools)) => mcp_check::summary(tools, spectrum_ui::locale(cx)),
            Some(CheckState::Checking) => tr(cx, S::McpStarting).to_owned(),
            Some(CheckState::Failed { .. }) => tr(cx, S::McpStopped).to_owned(),
            None if s.on => tr(cx, S::McpOnHelp).to_owned(),
            None if s.tools.is_some() => tr(cx, S::McpChecked).to_owned(),
            None => tr(cx, S::McpNotChecked).to_owned(),
        };
        let view = cx.entity().downgrade();
        let (n_on, n_check, n_open, n_remove) =
            (name.clone(), name.clone(), name.clone(), name.clone());
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .text_size(px(12.5))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(name.clone()))
                            .child(
                                mono(what)
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_tertiary),
                            ),
                    )
                    .child(hint(status, theme)),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(spectrum_ui::status_chip(
                        theme,
                        s.on,
                        tr(
                            cx,
                            if s.on {
                                S::McpChipOn
                            } else if s.tools.is_some() {
                                S::McpChipOff
                            } else {
                                S::McpChipUnchecked
                            },
                        ),
                    ))
                    .child(
                        PillButton::secondary(
                            SharedString::from(format!("mcp-check-{name}")),
                            tr(cx, if checking { S::Checking } else { S::McpCheck }),
                        )
                        .disabled(checking)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.check_mcp(n_check.clone(), cx);
                        })),
                    )
                    .child(toggle(
                        SharedString::from(format!("mcp-on-{name}")),
                        s.on,
                        tr_fill(cx, S::McpSwitch, &[("name", &name)]),
                        move |on, window, cx: &mut App| {
                            let change = McpChange::On(n_on.clone(), *on);
                            let _ =
                                view.update(cx, |v, cx| v.mcp_change(change, false, window, cx));
                        },
                    ))
                    .child(
                        PillButton::secondary(
                            SharedString::from(format!("mcp-open-{name}")),
                            tr(cx, if open { S::Done } else { S::McpSetUp }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.mcp.open = (!open).then(|| n_open.clone());
                            cx.notify();
                        })),
                    )
                    .child(
                        PillButton::danger(
                            SharedString::from(format!("mcp-remove-{name}")),
                            tr(cx, S::Remove),
                        )
                        .on_click(cx.listener(move |_, _, window, cx| {
                            let view = cx.entity().downgrade();
                            let name = n_remove.clone();
                            let (title, detail, ok) = (
                                tr_fill(cx, S::McpRemoveAsk, &[("name", &name)]),
                                tr(cx, S::McpRemoveDetail).into(),
                                tr(cx, S::Remove).into(),
                            );
                            spectrum_ui::confirm(
                                window,
                                cx,
                                title,
                                detail,
                                ok,
                                move |window, cx| {
                                    let change = McpChange::Remove(name.clone());
                                    let _ = view.update(cx, |v, cx| {
                                        v.mcp_change(change, false, window, cx);
                                    });
                                },
                            );
                        })),
                    ),
            )
    }

    /// Before its first Check, a command that downloads its program is offered its registry's hosts.
    fn mcp_download(
        l: &Listed,
        check: Option<&CheckState>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let s = &l.server;
        if cfg!(windows) || s.any_host || s.tools.is_some() {
            return None;
        }
        let (tool, hosts) = mcp_check::download_hosts(&s.command, &s.args)?;
        let needs: Vec<String> = hosts
            .iter()
            .map(|h| (*h).to_owned())
            .filter(|h| !s.hosts.contains(h) && !l.refused.contains(h))
            // once refused, the failure's line offers it instead
            .filter(|h| !matches!(check, Some(CheckState::Failed { refused, .. }) if refused.contains(h)))
            .collect();
        if needs.is_empty() {
            return None;
        }
        let change = allow(&s.name, &s.hosts, &needs);
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .child(
                    hint(
                        tr_fill(
                            cx,
                            S::McpDownloads,
                            &[
                                ("tool", &tool),
                                (
                                    "hosts",
                                    &super::opening::and_list(&needs, spectrum_ui::locale(cx)),
                                ),
                            ],
                        ),
                        theme,
                    )
                    .flex_1()
                    .min_w(px(160.)),
                )
                .child(
                    PillButton::secondary(
                        SharedString::from(format!("mcp-download-{}", s.name)),
                        tr(
                            cx,
                            if needs.len() > 1 {
                                S::AllowBoth
                            } else {
                                S::Allow
                            },
                        ),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.mcp_change(change.clone(), false, window, cx);
                    })),
                )
                .into_any_element(),
        )
    }

    /// A stopped Check: the hosts it asked for, each with Allow, and Allow and check again; or its message;
    /// Details shows the program's own words.
    fn mcp_failure(
        &self,
        l: &Listed,
        message: &str,
        refused: &[String],
        details: &str,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let s = &l.server;
        let name = s.name.clone();
        let asked: Vec<String> = refused
            .iter()
            .filter(|h| !s.hosts.contains(h))
            .cloned()
            .collect();
        let mut out = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(8.))
            .rounded(px(8.))
            .bg(theme.red_soft);
        let red = theme.red_text();
        let error = |text: String| div().text_size(px(11.)).text_color(red).child(text);
        if refused.is_empty() {
            out = out.child(error(message.to_owned()));
        } else {
            let key = if refused.len() > 1 {
                S::McpRefusedMany
            } else {
                S::McpRefusedOne
            };
            let hosts = super::opening::and_list(refused, spectrum_ui::locale(cx));
            out = out.child(error(tr_fill(cx, key, &[("hosts", &hosts)])));
            for (ix, host) in asked.iter().enumerate() {
                let (owner, list, wanted) = (name.clone(), s.hosts.clone(), host.clone());
                out = out.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            mono(host.clone())
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.)),
                        )
                        .child(
                            PillButton::secondary(
                                SharedString::from(format!("mcp-allow-{name}-{ix}")),
                                tr(cx, S::Allow),
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.mcp_change(
                                        allow(&owner, &list, std::slice::from_ref(&wanted)),
                                        false,
                                        window,
                                        cx,
                                    );
                                },
                            )),
                        ),
                );
            }
            if asked.is_empty() {
                out = out.child(hint(tr(cx, S::McpAllowed), theme));
            } else {
                let (n, hosts) = (name.clone(), s.hosts.clone());
                out = out.child(
                    div().flex().child(
                        PillButton::primary(
                            SharedString::from(format!("mcp-allow-check-{name}")),
                            tr(cx, S::McpAllowCheck),
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.mcp_change(allow(&n, &hosts, &asked), true, window, cx);
                            },
                        )),
                    ),
                );
            }
        }
        if !details.is_empty() {
            let shown = self.state.mcp.details.as_deref() == Some(name.as_str());
            let n = name.clone();
            out = out
                .child(
                    div()
                        .id(SharedString::from(format!("mcp-details-{name}")))
                        .text_size(px(11.))
                        .text_color(theme.text_secondary)
                        .cursor_pointer()
                        .child(tr(
                            cx,
                            if shown {
                                S::McpDetailsOpen
                            } else {
                                S::McpDetailsClosed
                            },
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.mcp.details = (!shown).then(|| n.clone());
                            cx.notify();
                        })),
                )
                .when(shown, |d| {
                    d.child(
                        mono(details.to_owned())
                            .id(SharedString::from(format!("mcp-details-text-{name}")))
                            .max_h(px(180.))
                            .overflow_y_scroll()
                            .p(px(8.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(theme.bg_code_border)
                            .bg(theme.bg_code)
                            .text_size(px(10.5))
                            .text_color(theme.text),
                    )
                });
        }
        out.into_any_element()
    }
}
