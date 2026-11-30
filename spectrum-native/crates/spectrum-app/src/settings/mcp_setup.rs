//! An MCP server's Set up (AG48–AG50; 2.8's `McpServers.tsx`): where it may connect (any host, or its hosts;
//! the ports on this computer it may reach) and its environment variables; and the row that adds a server.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Context, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};
use spectrum_ai::mcp::{McpServer, NewServer};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::input::Input;
use spectrum_ui::{PillButton, field_box, setting_row, toggle};

use super::mcp::{Listed, McpChange, allow, hint};
use super::mcp_check::{self, CheckState};
use super::{Commit, SettingsView};

fn hosts_change(name: &str, hosts: Vec<String>) -> McpChange {
    McpChange::Network {
        name: name.to_owned(),
        hosts: Some(hosts),
        any_host: None,
        ports: None,
    }
}

fn ports_change(name: &str, ports: Vec<i64>) -> McpChange {
    McpChange::Network {
        name: name.to_owned(),
        hosts: None,
        any_host: None,
        ports: Some(ports),
    }
}

/// A list's items as pills that remove themselves (`label ×`), then the field and button that add one.
fn chips_and_field(
    items: impl IntoIterator<Item = AnyElement>,
    field: AnyElement,
    add: AnyElement,
) -> gpui_kit::Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .children(items)
        .child(field)
        .child(add)
}

impl SettingsView {
    /// Any host, or the hosts it may reach (and those it was refused, each with Allow); the ports on this
    /// computer it may reach.
    pub(super) fn mcp_network(
        &mut self,
        l: &Listed,
        check: Option<&CheckState>,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let s = &l.server;
        let name = s.name.clone();
        let view = cx.entity().downgrade();
        let n = name.clone();
        let mut out = div().flex().flex_col().child(setting_row(
            theme,
            "Any host",
            if s.any_host {
                "It reaches every public host over HTTPS."
            } else if s.hosts.is_empty() {
                "It reaches no host. Add the ones it needs."
            } else {
                "It reaches only the hosts below, over HTTPS."
            },
            false,
            toggle(
                SharedString::from(format!("mcp-any-{name}")),
                s.any_host,
                "Any host",
                move |on, window, cx: &mut App| {
                    let change = McpChange::Network {
                        name: n.clone(),
                        hosts: None,
                        any_host: Some(*on),
                        ports: None,
                    };
                    let _ = view.update(cx, |v, cx| v.mcp_change(change, false, window, cx));
                },
            ),
        ));
        if !s.any_host {
            out = out.child(setting_row(
                theme,
                "Hosts",
                "",
                false,
                self.mcp_list_field(
                    &name,
                    "host",
                    &s.hosts,
                    "api.example.com",
                    "Add host",
                    window,
                    cx,
                ),
            ));
            // the hosts it asked for since Spectrum started, said in the failure instead when a Check stopped
            let in_failure = match check {
                Some(CheckState::Failed { refused, .. }) => refused.as_slice(),
                _ => &[],
            };
            for (ix, host) in l
                .refused
                .iter()
                .filter(|h| !in_failure.contains(h))
                .enumerate()
            {
                let (owner, list, wanted) = (name.clone(), s.hosts.clone(), host.clone());
                out = out.child(
                    div()
                        .px(px(8.))
                        .py(px(4.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            hint(
                                format!("It asked for {host}, which is not on its list."),
                                theme,
                            )
                            .flex_1()
                            .min_w(px(160.)),
                        )
                        .child(
                            PillButton::secondary(
                                SharedString::from(format!("mcp-asked-{name}-{ix}")),
                                "Allow",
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
        }
        let ports: Vec<String> = s.ports.iter().map(u16::to_string).collect();
        out.child(setting_row(
            theme,
            "Ports on this computer",
            if ports.is_empty() {
                "It reaches no service on this computer (127.0.0.1). Add the port of one it needs, such as 23119 for Zotero. A local service you allow does whatever it does for any program that asks it: Zotero’s reads your whole library."
            } else {
                "On this computer (127.0.0.1) it reaches only these ports. Spectrum’s own are never allowed."
            },
            false,
            self.mcp_list_field(&name, "port", &ports, "23119", "Add port", window, cx),
        ))
        .into_any_element()
    }

    /// The hosts (or ports) as `item ×` pills, a field that adds what is typed (Return or the button).
    #[allow(clippy::too_many_arguments)] // the server, which list, its items and the field's words
    fn mcp_list_field(
        &mut self,
        name: &str,
        kind: &'static str,
        items: &[String],
        placeholder: &str,
        label: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let field_id = format!("mcp-net-{name}.{kind}");
        let change = move |name: &str, list: Vec<String>| {
            if kind == "port" {
                ports_change(name, mcp_check::port_words(&list.join(" ")))
            } else {
                hosts_change(name, list)
            }
        };
        let (n, current) = (name.to_owned(), items.to_vec());
        let commit: Commit = Rc::new(move |v, text, window, cx| {
            let words = mcp_check::host_words(&text);
            if !words.is_empty() {
                let mut list = current.clone();
                list.extend(words);
                v.mcp_change(change(&n, list), false, window, cx);
            }
        });
        let input = self.input(
            field_id.clone(),
            "",
            placeholder,
            false,
            commit.clone(),
            window,
            cx,
        );
        let pills = items.iter().enumerate().map(|(ix, item)| {
            let rest: Vec<String> = items.iter().filter(|i| *i != item).cloned().collect();
            let n = name.to_owned();
            PillButton::secondary(
                SharedString::from(format!("mcp-{kind}-{name}-{ix}")),
                format!("{item} ×"),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.mcp_change(change(&n, rest.clone()), false, window, cx);
            }))
            .into_any_element()
        });
        let add = PillButton::secondary(SharedString::from(format!("{field_id}.add")), label)
            .on_click(cx.listener(move |this, _, window, cx| {
                let text = this.typed(&field_id, cx);
                commit(this, text, window, cx);
            }));
        chips_and_field(
            pills.collect::<Vec<_>>(),
            field_box(&theme, 150.)
                .child(Input::new(&input).appearance(false))
                .into_any_element(),
            add.into_any_element(),
        )
        .into_any_element()
    }

    /// Its environment variables: names with their values as dots, each removable; a name and a value add or
    /// replace one. Kept in the keychain (DPAPI on Windows), or a file only this account reads.
    pub(super) fn mcp_variables(
        &mut self,
        s: &McpServer,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = s.name.clone();
        let nothing: Commit = Rc::new(|_, _, _, _| {});
        let (name_id, value_id) = (
            format!("mcp-var-{name}.name"),
            format!("mcp-var-{name}.value"),
        );
        let name_input = self.input(
            name_id.clone(),
            "",
            "NAME",
            false,
            nothing.clone(),
            window,
            cx,
        );
        let value_input = self.input(value_id.clone(), "", "Value", true, nothing, window, cx);
        let typed = self.typed(&name_id, cx);
        let replacing = s.env.iter().any(|e| *e == typed.trim());
        let kept = if cfg!(windows) {
            "kept encrypted for your Windows account"
        } else {
            "kept in the keychain"
        };
        let help = if s.env.is_empty() {
            "Environment variables, such as an API key it needs.".to_owned()
        } else if s.env_why.is_some() {
            "Its environment variables, given to this server alone. Adding, replacing or removing one switches it off until you check it again.".to_owned()
        } else {
            format!(
                "Its environment variables, {kept} and given to this server alone. Adding, replacing or removing one switches it off until you check it again."
            )
        };
        let pills = s.env.iter().enumerate().map(|(ix, var)| {
            let (n, var2) = (name.clone(), var.clone());
            PillButton::secondary(
                SharedString::from(format!("mcp-env-{name}-{ix}")),
                format!("{var} •••••••• ×"),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                let change =
                    McpChange::Variables(n.clone(), BTreeMap::from([(var2.clone(), None)]));
                this.mcp_change(change, false, window, cx);
            }))
            .into_any_element()
        });
        let n = name.clone();
        let add = PillButton::secondary(
            SharedString::from(format!("mcp-var-{name}.add")),
            if replacing { "Replace" } else { "Add variable" },
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            let var = this.typed(&name_id, cx).trim().to_owned();
            let value = this.typed(&value_id, cx);
            if var.is_empty() || value.is_empty() {
                return;
            }
            let change = McpChange::Variables(n.clone(), BTreeMap::from([(var, Some(value))]));
            this.mcp_change(change, false, window, cx);
        }));
        let mut out = div().flex().flex_col().child(setting_row(
            theme,
            "Environment variables",
            help,
            false,
            div(),
        ));
        out = out.child(
            div().px(px(8.)).pb(px(6.)).child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .children(pills)
                    .child(field_box(theme, 130.).child(Input::new(&name_input).appearance(false)))
                    .child(field_box(theme, 170.).child(Input::new(&value_input).appearance(false)))
                    .child(add),
            ),
        );
        if let Some(why) = &s.env_why {
            out = out.child(
                div().px(px(8.)).pb(px(6.)).text_size(px(11.)).text_color(theme.red).child(format!(
                    "They are in a file in Spectrum’s data folder that only your account can read, as Spectrum could not keep them with your API keys: {why}"
                )),
            );
        }
        out.into_any_element()
    }

    /// The row that adds a server (off): its name, its command (or https:// address), the hosts it may reach.
    pub(super) fn mcp_add_row(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let nothing: Commit = Rc::new(|_, _, _, _| {});
        let name = self.input(
            "mcp-new-name",
            "",
            "Name",
            false,
            nothing.clone(),
            window,
            cx,
        );
        let command = self.input(
            "mcp-new-command",
            "",
            "Command, such as npx -y some-mcp-server, or https:// address",
            false,
            nothing.clone(),
            window,
            cx,
        );
        let hosts = (!cfg!(windows)).then(|| {
            self.input(
                "mcp-new-hosts",
                "",
                "Hosts it may reach, such as api.example.com",
                false,
                nothing,
                window,
                cx,
            )
        });
        let add =
            PillButton::secondary("mcp-add", "Add").on_click(cx.listener(|this, _, window, cx| {
                let name = this.typed("mcp-new-name", cx).trim().to_lowercase();
                let typed = this.typed("mcp-new-command", cx).trim().to_owned();
                if name.is_empty() || typed.is_empty() {
                    return;
                }
                let mut new = NewServer {
                    name,
                    hosts: mcp_check::host_words(&this.typed("mcp-new-hosts", cx)),
                    ..NewServer::default()
                };
                if typed.starts_with("https://") || typed.starts_with("http://") {
                    new.url = Some(typed);
                } else {
                    let mut words = mcp_check::command_words(&typed).into_iter();
                    new.command = words.next().unwrap_or_default();
                    new.args = words.collect();
                }
                this.mcp_change(McpChange::Add(new), false, window, cx);
            }));
        let footer = if cfg!(windows) {
            "A server is added off. Check starts it and lists its tools; switch it on to give them to the agent. If its tools change later, the agent gets none until you check it again. It cannot read your projects or the rest of your files, and reaches the internet at any public address: on Windows, isolation cannot hold a server to a list of hosts yet. Nor can it reach a service on this computer, such as Zotero, as Windows isolation refuses every address of the computer itself."
        } else {
            "A server is added off. Check starts it and lists its tools; switch it on to give them to the agent. If its tools change later, the agent gets none until you check it again. It cannot read your projects or the rest of your files, and reaches only the hosts you list for it, over HTTPS, and the ports on this computer you add. A server started with npx or uvx needs its package registry (registry.npmjs.org, or pypi.org and files.pythonhosted.org), which Spectrum offers before its first Check. When a Check stops, it says what the server asked for, with a button that allows it."
        };
        div()
            .flex()
            .flex_col()
            .child(setting_row(
                theme,
                "Add server",
                "A program that speaks MCP over stdio, or a Streamable HTTP address",
                false,
                div(),
            ))
            .child(
                div()
                    .px(px(8.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(field_box(theme, 120.).child(Input::new(&name).appearance(false)))
                    .child(field_box(theme, 280.).child(Input::new(&command).appearance(false)))
                    .children(
                        hosts.map(|h| {
                            field_box(theme, 220.).child(Input::new(&h).appearance(false))
                        }),
                    )
                    .child(add),
            )
            .child(div().px(px(8.)).py(px(8.)).child(hint(footer, theme)))
            .into_any_element()
    }
}
