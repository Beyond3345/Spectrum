//! Use from another agent (AG39; 2.8's `OutsideTools.tsx`): the Local agents row's button for Spectrum's tools in
//! an agent Spectrum did not start, and its card. Off at every launch; switched on, this project's tools are
//! offered at a local address with a new secret, and the card shows Claude Code's command and the MCP entry
//! Cursor and others read, each to copy. Off, or quitting Spectrum, ends the secret.

use std::sync::{Arc, OnceLock};

use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, div, prelude::*, px,
};
use spectrum_ai::agent::{ToolContext, ToolHost};
use spectrum_ai::mcp::{ContextFn, Offer, OutsideTools, ToolsServer};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{PillButton, toggle};

use super::panel::AgentPanel;
use super::view::{Tone, button, card_box};

/// The one listener for the app's life: quitting ends every secret.
fn tools() -> &'static Arc<OutsideTools> {
    static TOOLS: OnceLock<Arc<OutsideTools>> = OnceLock::new();
    TOOLS.get_or_init(OutsideTools::new)
}

/// The card's state in the Local agents tab.
#[derive(Default)]
pub(super) struct OutsideState {
    pub open: bool,
    pub offer: Option<Offer>,
    pub busy: bool,
    pub error: Option<String>,
}

impl AgentPanel {
    fn outside_key(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }

    /// Opens or shuts the card, showing whether this project is on offer.
    pub fn set_outside_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.local.outside.open = open;
        self.local.outside.offer = tools().offered(&self.outside_key());
        cx.notify();
    }

    /// The Local agents tab with no agent set up and the card open (snapshots: looking for agents reads the
    /// keychain, which a fresh test binary may not).
    pub fn show_outside_alone(&mut self, cx: &mut Context<Self>) {
        self.tab = super::panel::Tab::Local;
        self.local.agents = Some(Vec::new());
        self.set_outside_open(true, cx);
    }

    /// Shows `offer` as this project's without serving it (snapshots: the real one reads the keychain).
    pub fn show_outside_offer(&mut self, offer: Offer, cx: &mut Context<Self>) {
        self.local.outside.offer = Some(offer);
        cx.notify();
    }

    /// Switches the offer on (a new secret) or off.
    pub fn set_outside_offered(&mut self, on: bool, cx: &mut Context<Self>) {
        let key = self.outside_key();
        self.local.outside.error = None;
        if !on {
            tools().withdraw(&key);
            self.local.outside.offer = None;
            cx.notify();
            return;
        }
        let root = self.root.clone();
        let link = self.told.project.as_ref().and_then(|f| f(cx));
        let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
        let now = (self.context)(cx);
        let toolchain = self.toolchain.clone();
        // the build and the last log in Spectrum's cache for the project, never in the project itself
        let state = link.as_ref().map_or_else(
            || std::env::temp_dir().join("spectrum-outside-tools"),
            |l| l.cache_dir.join("outside-tools"),
        );
        self.local.outside.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let offered = crate::runtime::spawn_tokio(async move {
                let doc = now.main_file.clone();
                let (host_root, host_link) = (root.clone(), link.clone());
                let host = tokio::task::spawn_blocking(move || {
                    super::host::AppHost::gather(host_root, doc, host_link.as_ref(), paths.as_ref())
                })
                .await
                .map_err(|e| e.to_string())?;
                let mut server = ToolsServer::new(root.clone(), state);
                server.toolchain = toolchain;
                server.host = Arc::new(host) as Arc<dyn ToolHost>;
                server.home = None;
                let context: ContextFn = Arc::new(move || ToolContext {
                    main_file: now.main_file.clone(),
                    engine: now.engine.clone(),
                    todos: spectrum_core::todos::read_todos(&root)
                        .into_iter()
                        .filter(|t| !t.done)
                        .map(|t| t.to_value())
                        .collect(),
                    ..ToolContext::default()
                });
                tools()
                    .offer(&key, server, context)
                    .await
                    .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                this.local.outside.busy = false;
                match offered {
                    Ok(offer) => this.local.outside.offer = Some(offer),
                    Err(e) => {
                        this.local.outside.error = Some(format!("Couldn’t offer the tools: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The row's button: lit, and saying so, while this project's tools are offered.
    pub(super) fn outside_button(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on =
            self.local.outside.offer.is_some() || tools().offered(&self.outside_key()).is_some();
        button(
            "agent-local-outside",
            if on {
                "Another agent · on"
            } else {
                "Another agent"
            },
            Tone::Plain,
            theme,
        )
        .when(on, |b| b.bg(theme.green_soft).text_color(theme.green))
        .tooltip(spectrum_ui::tip(if on {
            "This project’s tools are offered to another agent"
        } else {
            "Use Spectrum’s tools from another agent"
        }))
        .on_click(cx.listener(|this, _, _, cx| {
            let open = !this.local.outside.open;
            this.set_outside_open(open, cx);
        }))
        .into_any_element()
    }

    /// The card under the row: what it does, the switch, and what to copy while it is on.
    pub(super) fn outside_card(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let state = &self.local.outside;
        let weak = cx.entity().downgrade();
        let hint = |text: &'static str| {
            div()
                .text_size(px(11.))
                .text_color(theme.text_tertiary)
                .child(text)
        };
        let mut card = card_box(theme)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Use from another agent"),
                    )
                    .child(
                        button("agent-outside-done", "Done", Tone::Plain, theme).on_click(
                            cx.listener(|this, _, _, cx| this.set_outside_open(false, cx)),
                        ),
                    ),
            )
            .child(div().text_color(theme.text_secondary).child(
                "An agent you run yourself, such as Claude Code or Codex in a terminal or Cursor, can use Spectrum’s tools on this project: compile it, read its outline, labels and bibliography, search its text and the literature. That agent works on the project folder itself, outside Spectrum’s isolation.",
            ))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .child(toggle(
                        "agent-outside-on",
                        state.offer.is_some(),
                        "Offer this project’s tools",
                        move |on, _, cx: &mut App| {
                            let on = *on;
                            let _ = weak.update(cx, |this, cx| this.set_outside_offered(on, cx));
                        },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(if state.busy {
                                "Offering…"
                            } else {
                                "Offer this project’s tools"
                            })
                            .child(hint("Only to programs on this computer that have the secret below. The secret is new each time you turn this on, and ends when you turn it off or quit Spectrum.")),
                    ),
            );
        if let Some(offer) = &state.offer {
            card = card
                .child(heading("Claude Code", theme))
                .child(code_box(
                    "agent-outside-claude",
                    offer.claude_command(),
                    "Copy command",
                    theme,
                ))
                .child(heading("Cursor and other agents", theme))
                .child(hint(
                    "The server’s entry for the agent’s MCP configuration file.",
                ))
                .child(code_box(
                    "agent-outside-json",
                    offer.json_config(),
                    "Copy configuration",
                    theme,
                ));
        }
        if let Some(error) = &state.error {
            card = card.child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.red)
                    .child(error.clone()),
            );
        }
        card.into_any_element()
    }
}

fn heading(text: &'static str, theme: &SpectrumTheme) -> impl IntoElement {
    div()
        .pt(px(2.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.text_secondary)
        .child(text)
}

/// Text to copy: wrapped in the code face, with its Copy button.
fn code_box(
    id: &'static str,
    code: String,
    label: &'static str,
    theme: &SpectrumTheme,
) -> impl IntoElement {
    let copied = code.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.bg_code_border)
        .bg(theme.bg_code)
        .child(
            div()
                .text_size(px(11.))
                .font_family(spectrum_theme::editor_font_family())
                .text_color(theme.text)
                .child(SharedString::from(code)),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .child(
                    PillButton::secondary(id, label).on_click(move |_, _, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                    }),
                ),
        )
}
