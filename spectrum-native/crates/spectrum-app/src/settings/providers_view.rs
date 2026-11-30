//! Settings › Providers, › Models and the prices (Blueprint 12): connected providers as cards with
//! their line marks, the rest to connect; each role's model and effort; the models in the menus.

use super::SettingsView;
use super::catalogue::Field;
use super::providers::{
    self, CUSTOM, Connection, Use, connection_name, connections, disconnect_block, ready,
};
use super::rows::{key_placeholder, save_key};
use crate::runtime::spawn_tokio;
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};
use serde_json::{Value, json};
use spectrum_ai::{Preset, presets};
use spectrum_core::UserNotice;
use spectrum_core::settings::Logos;
use spectrum_theme::{RADIUS_CARD, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::Input;
use spectrum_ui::{
    PillButton, SpectrumIcon, Tone, choice_menu, field_box, icon, setting_heading, setting_row,
    status_chip, tip, toggle,
};
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

/// models.dev's kept price list, which carries each text model's context length. Read once per
/// run, off the UI thread, from `models-dev.json`; the Models rows draw without the tag until the
/// read lands and the pane redraws.
enum PricesState {
    Idle,
    Loading,
    Ready(Arc<spectrum_ai::PriceList>),
}

static PRICES: OnceLock<Mutex<PricesState>> = OnceLock::new();

/// A context length as the model rows show it: `128k`, `200k`, `1M`, `1.2M`. Whole millions have
/// no decimal; thousands round to the nearest thousand, and a length just under a million reads 1M.
fn format_context(tokens: u64) -> String {
    if tokens >= 1_000_000 {
        let whole = tokens / 1_000_000;
        let tenths = (tokens % 1_000_000 + 50_000) / 100_000;
        return match tenths {
            0 => format!("{whole}M"),
            10 => format!("{}M", whole + 1),
            n => format!("{whole}.{n}M"),
        };
    }
    if tokens >= 1000 {
        let thousands = (tokens + 500) / 1000;
        return if thousands >= 1000 {
            "1M".to_owned()
        } else {
            format!("{thousands}k")
        };
    }
    tokens.to_string()
}

/// A provider's line mark (`assets/icons/brands`).
pub(crate) fn brand_mark(id: &str) -> SpectrumIcon {
    match id {
        "openai" => SpectrumIcon::Openai,
        "anthropic" => SpectrumIcon::Anthropic,
        "gemini" | "google" => SpectrumIcon::Gemini,
        "deepseek" => SpectrumIcon::Deepseek,
        "glm" | "zhipu" | "zai" => SpectrumIcon::Glm,
        "meta" | "llama" => SpectrumIcon::Meta,
        "moonshot" | "kimi" => SpectrumIcon::Moonshot,
        "ollama" => SpectrumIcon::Ollama,
        "ollama-cloud" => SpectrumIcon::OllamaCloud,
        "openrouter" => SpectrumIcon::Openrouter,
        "qwen" | "dashscope" => SpectrumIcon::Qwen,
        _ => SpectrumIcon::Custom,
    }
}

fn api_name(p: Option<&Preset>) -> &'static str {
    match p.map(|p| p.api) {
        Some(spectrum_ai::Api::Anthropic) => "Messages API",
        Some(spectrum_ai::Api::Responses) => "Responses API",
        Some(_) => "Chat Completions",
        None => "OpenAI-compatible",
    }
}

/// A mark in a small tile: one line colour, or the AI band's colour for Full marks.
/// The pastel a provider’s mark is drawn in (Blueprint 12: `OpenAI` sage, Anthropic apricot, Gemini slate
/// blue …); the calm palette's, so Simple style draws them neutral.
fn brand_slot(id: &str) -> ToolbarSlot {
    match id {
        "openai" => ToolbarSlot::Diagram,
        "anthropic" => ToolbarSlot::Figure,
        "gemini" | "google" => ToolbarSlot::Grammar,
        "deepseek" => ToolbarSlot::Jyutping,
        "ollama" | "ollama-cloud" => ToolbarSlot::Assistant,
        "moonshot" | "kimi" => ToolbarSlot::Insights,
        "qwen" | "dashscope" => ToolbarSlot::Agent,
        "glm" | "zhipu" | "zai" => ToolbarSlot::Table,
        "meta" | "llama" => ToolbarSlot::Insert,
        _ => ToolbarSlot::Tools,
    }
}

/// A provider's line mark in its pastel; Full marks sit on a tile of that colour.
fn mark_tile(theme: &SpectrumTheme, id: &str, full: bool) -> gpui_kit::Div {
    let calm = theme.toolbar(brand_slot(id));
    div()
        .flex_none()
        .size(px(30.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .when(full, |d| {
            d.bg(calm.active).border_1().border_color(calm.hover)
        })
        .child(icon(brand_mark(id), 18., calm.fg))
}

fn card(theme: &SpectrumTheme) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(10.))
        .mb(px(8.))
        .rounded(px(RADIUS_CARD))
        .bg(theme.bg_subtle)
        .border_1()
        .border_color(theme.border)
}

impl SettingsView {
    /// models.dev's kept prices (its context lengths), started on the first Models render. `None`
    /// while the read is on its way; the next frame draws the tags.
    fn kept_prices(cx: &mut Context<Self>) -> Option<Arc<spectrum_ai::PriceList>> {
        let state = PRICES.get_or_init(|| Mutex::new(PricesState::Idle));
        {
            let Ok(mut slot) = state.lock() else {
                return None;
            };
            match &*slot {
                PricesState::Ready(list) => return Some(list.clone()),
                PricesState::Loading => return None,
                PricesState::Idle => *slot = PricesState::Loading,
            }
        }
        let empty = Arc::new(spectrum_ai::PriceList::default());
        let Some(data) = cx
            .try_global::<crate::shell::Paths>()
            .map(|p| p.0.data_dir.clone())
        else {
            if let Ok(mut slot) = state.lock() {
                *slot = PricesState::Ready(empty);
            }
            return None;
        };
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_executor()
                .spawn(async move {
                    std::fs::read(data.join("models-dev.json"))
                        .ok()
                        .and_then(|bytes| {
                            serde_json::from_slice::<spectrum_ai::PriceList>(&bytes).ok()
                        })
                        .unwrap_or_default()
                })
                .await;
            if let Ok(mut slot) = state.lock() {
                *slot = PricesState::Ready(Arc::new(list));
            }
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
        None
    }

    fn full_marks(&self) -> bool {
        self.settings.logos == Logos::Full
    }

    #[allow(clippy::too_many_lines)] // the card, its buttons and its form
    fn connection_card(
        &mut self,
        ix: usize,
        conn: &Connection,
        draft: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = conn.preset();
        let s = &self.settings;
        let running: Vec<String> = conn
            .uses
            .iter()
            .map(|u| {
                let model = match u {
                    Use::Main => s.llm_model.clone(),
                    Use::Quick => s.references_model.clone(),
                    Use::Vision => s.vision_model.clone(),
                };
                if model.is_empty() {
                    format!("{}: same as main", u.label())
                } else {
                    format!("{}: {model}", u.label())
                }
            })
            .collect();
        let sub = if running.is_empty() {
            p.map_or_else(|| providers::host_of(&conn.endpoint), |p| p.note.to_owned())
        } else {
            running.join(" · ")
        };
        let (ok, state) = if ready(conn) {
            (
                true,
                if p.is_some_and(|p| p.local) || conn.key.is_empty() {
                    "No key needed"
                } else {
                    "Connected"
                },
            )
        } else {
            (
                false,
                if p.is_some() || !conn.endpoint.is_empty() {
                    "Needs a key"
                } else {
                    "Needs an address"
                },
            )
        };
        let editing = draft || self.state.connecting.as_deref() == Some(conn.at.as_str());
        let block = disconnect_block(conn);
        let at = conn.at.clone();
        let mut out = card(theme).child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(mark_tile(theme, &conn.id, self.full_marks()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .text_size(px(12.5))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(connection_name(conn)),
                                )
                                .child(
                                    div()
                                        .text_color(theme.text_tertiary)
                                        .child(format!("· {}", api_name(p))),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.text_secondary)
                                .child(sub),
                        ),
                )
                .child(status_chip(theme, ok, state))
                .when(!draft, |d| {
                    d.child(
                        PillButton::secondary(
                            SharedString::from(format!("provider-edit-{ix}")),
                            if editing { "Done" } else { "Edit" },
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.connecting =
                                if this.state.connecting.as_deref() == Some(at.as_str()) {
                                    None
                                } else {
                                    Some(at.clone())
                                };
                            this.forget_fields("provider-");
                            cx.notify();
                        })),
                    )
                    .child({
                        let conn = conn.clone();
                        let button = PillButton::secondary(
                            SharedString::from(format!("provider-off-{ix}")),
                            "Disconnect",
                        )
                        .disabled(block.is_some())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let conn = conn.clone();
                            this.change(move |s| providers::disconnect(s, &conn), cx);
                        }));
                        div()
                            .id(SharedString::from(format!("provider-off-tip-{ix}")))
                            .when_some(block.clone(), |d, why| d.tooltip(tip(why)))
                            .child(button)
                    })
                }),
        );
        if editing {
            out = out.child(self.creds_form(ix, conn, theme, window, cx));
        }
        out.into_any_element()
    }

    /// The key, address and region of a connection.
    fn creds_form(
        &mut self,
        ix: usize,
        conn: &Connection,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = conn.preset();
        let mut out = div().flex().flex_col();
        if !p.is_some_and(|p| p.local) {
            let target = conn.clone();
            let commit = Rc::new(
                move |v: &mut SettingsView,
                      text: String,
                      window: &mut Window,
                      cx: &mut Context<Self>| {
                    let target = target.clone();
                    save_key(
                        v,
                        text,
                        move |s, reference| {
                            providers::set_creds(s, &target, None, Some(&reference));
                        },
                        window,
                        cx,
                    );
                    v.state.connecting = None;
                },
            );
            let key = self.input(
                format!("provider-key-{ix}"),
                "",
                key_placeholder(&conn.key),
                true,
                commit,
                window,
                cx,
            );
            let url = p.map(|p| p.key_url).filter(|u| !u.is_empty());
            out = out.child(setting_row(
                theme,
                "API key",
                url.map_or_else(
                    || "Kept in your keychain; sent only to this address".to_owned(),
                    |u| format!("Get one at {u}"),
                ),
                false,
                field_box(theme, 220.).child(Input::new(&key).appearance(false)),
            ));
        }
        if let Some(p) = p.filter(|p| !p.regions.is_empty()) {
            let mut options: Vec<(String, String)> =
                vec![(p.endpoint.to_owned(), "International".into())];
            options.extend(
                p.regions
                    .iter()
                    .map(|r| (r.endpoint.to_owned(), r.label.to_owned())),
            );
            let selected = options.iter().position(|(e, _)| *e == conn.endpoint);
            let values: Vec<String> = options.iter().map(|(e, _)| e.clone()).collect();
            let this = cx.entity().downgrade();
            let target = conn.clone();
            out = out.child(setting_row(
                theme,
                "Region",
                "Keys work only in the region they were made in",
                false,
                choice_menu(
                    SharedString::from(format!("provider-region-{ix}")),
                    theme,
                    options.into_iter().map(|(_, l)| l.into()).collect(),
                    selected,
                    move |i, _, cx: &mut App| {
                        if let Some(e) = values.get(i).cloned() {
                            let target = target.clone();
                            let _ = this.update(cx, |v, cx| {
                                v.change(
                                    move |s| providers::set_creds(s, &target, Some(&e), None),
                                    cx,
                                );
                            });
                        }
                    },
                ),
            ));
        }
        let target = conn.clone();
        let commit = Rc::new(
            move |v: &mut SettingsView, text: String, _: &mut Window, cx: &mut Context<Self>| {
                if text.trim() != target.endpoint {
                    let target = target.clone();
                    v.change(
                        move |s| providers::set_creds(s, &target, Some(text.trim()), None),
                        cx,
                    );
                }
            },
        );
        let placeholder = p.map_or("http://localhost:1234/v1", |p| p.endpoint);
        let endpoint = self.input(
            format!("provider-endpoint-{ix}"),
            &conn.endpoint,
            placeholder,
            false,
            commit,
            window,
            cx,
        );
        out.child(setting_row(
            theme,
            "Endpoint",
            if p.is_none() {
                "Any server that speaks the OpenAI chat completions API, such as LM Studio or vLLM"
            } else {
                ""
            },
            false,
            field_box(theme, 260.).child(Input::new(&endpoint).appearance(false)),
        ))
        .into_any_element()
    }

    pub(super) fn providers_section(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let conns = connections(&self.settings);
        let store = if cfg!(windows) {
            "Keys kept for your Windows account (DPAPI)"
        } else {
            "Keys kept in your keychain"
        };
        let mut out = div().child(setting_row(
            theme,
            "Providers",
            "Connect once with a key; it is sent only to the address it was entered for",
            false,
            status_chip(theme, true, store),
        ));
        out = out.child(setting_heading(theme, "Connected"));
        let shown: Vec<Connection> = conns
            .iter()
            .filter(|c| ready(c) || c.at == "main" || !c.key.is_empty())
            .cloned()
            .collect();
        for (ix, conn) in shown.iter().enumerate() {
            out = out.child(self.connection_card(ix, conn, false, theme, window, cx));
        }
        // a provider being connected, before its key is typed
        if let Some(id) = self
            .state
            .connecting
            .clone()
            .filter(|id| id.starts_with("new:"))
        {
            let id = id.trim_start_matches("new:");
            let draft = providers::draft(&self.settings, spectrum_ai::preset(id));
            out = out.child(self.connection_card(usize::MAX, &draft, true, theme, window, cx));
        }
        out = out.child(setting_heading(theme, "Available"));
        let taken: Vec<String> = shown.iter().map(|c| c.id.clone()).collect();
        let offered: Vec<(String, String, String)> = presets()
            .iter()
            .filter(|p| !taken.iter().any(|t| t == p.id))
            .map(|p| (p.id.to_owned(), p.name.to_owned(), p.note.to_owned()))
            .chain([(
                CUSTOM.to_owned(),
                "Custom endpoint".to_owned(),
                "OpenAI-compatible: LM Studio, vLLM and the like".to_owned(),
            )])
            .collect();
        for (id, name, note) in offered {
            let full = self.full_marks();
            let key = id.clone();
            out = out.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .py(px(6.))
                    .px(px(8.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(mark_tile(theme, &id, full))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text_secondary)
                                    .child(note),
                            ),
                    )
                    .child(
                        PillButton::secondary(
                            SharedString::from(format!("connect-{id}")),
                            "Connect",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let p = spectrum_ai::preset(&key);
                            let id = key.clone();
                            this.change(
                                move |s| providers::connect(s, spectrum_ai::preset(&id)),
                                cx,
                            );
                            // a provider that still needs its key shows its card for it
                            let still = !connections(&this.settings)
                                .iter()
                                .any(|c| c.id == key && ready(c));
                            this.state.connecting = (still && !p.is_some_and(|p| p.local))
                                .then(|| format!("new:{key}"));
                            this.forget_fields("provider-");
                            cx.notify();
                        })),
                    ),
            );
        }
        out.into_any_element()
    }

    #[allow(clippy::too_many_lines)] // the three roles, effort and the menus' models
    pub(super) fn models_section(
        &mut self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let prices = Self::kept_prices(cx);
        let conns = connections(&self.settings);
        // every model of every connection, as "Provider · model"
        let mut options: Vec<(usize, String, String)> = Vec::new();
        for (ix, c) in conns.iter().enumerate() {
            let name = connection_name(c);
            if let Some(p) = c.preset() {
                options.extend(
                    p.models
                        .iter()
                        .map(|m| (ix, m.id.clone(), format!("{name} · {}", m.label))),
                );
            } else {
                let model = if c.uses.contains(&Use::Main) {
                    self.settings.llm_model.clone()
                } else {
                    String::new()
                };
                if !model.is_empty() {
                    options.push((ix, model.clone(), format!("{name} · {model}")));
                }
            }
        }
        let mut out = div();
        for role in [Use::Main, Use::Quick, Use::Vision] {
            let (at, model) = match role {
                Use::Main => (0, self.settings.llm_model.clone()),
                _ => providers::role_at(&self.settings, &conns, role),
            };
            let mut list: Vec<(Option<usize>, String, String)> = Vec::new();
            if role != Use::Main {
                list.push((None, String::new(), "Same as the main model".into()));
            }
            list.extend(
                options
                    .iter()
                    .map(|(i, m, l)| (Some(*i), m.clone(), l.clone())),
            );
            let selected = list
                .iter()
                .position(|(i, m, _)| *m == model && i.is_none_or(|i| i == at));
            let picks: Vec<(Option<Connection>, String)> = list
                .iter()
                .map(|(i, m, _)| (i.and_then(|i| conns.get(i).cloned()), m.clone()))
                .collect();
            let this = cx.entity().downgrade();
            let (label, help) = match role {
                Use::Main => ("Main model", "The assistant and the Spectrum agent"),
                Use::Quick => ("Quick model", "Autocomplete and pasted references"),
                Use::Vision => ("Vision model", "Reads images when the main model can’t"),
            };
            out = out.child(setting_row(
                theme,
                label,
                help,
                false,
                choice_menu(
                    SharedString::from(format!("model-{}", role.label())),
                    theme,
                    list.into_iter().map(|(_, _, l)| l.into()).collect(),
                    selected,
                    move |ix, _, cx: &mut App| {
                        if let Some((conn, model)) = picks.get(ix).cloned() {
                            let _ = this.update(cx, |v, cx| {
                                v.change(
                                    move |s| match (role, &conn) {
                                        (Use::Main, Some(c)) => {
                                            providers::set_main_model(s, c, &model);
                                        }
                                        (Use::Main, None) => {}
                                        (_, c) => {
                                            providers::set_role_model(s, role, c.as_ref(), &model);
                                        }
                                    },
                                    cx,
                                );
                            });
                        }
                    },
                ),
            ));
        }
        // effort: the main model's own levels
        let main = conns
            .first()
            .and_then(super::providers::Connection::preset)
            .and_then(|p| p.model(&self.settings.llm_model).cloned());
        if let Some(m) = main.filter(|m| !m.levels.is_empty()) {
            let mut levels: Vec<(String, String)> = vec![(
                "default".into(),
                format!("Recommended ({})", m.effort.as_str()),
            )];
            levels.extend(
                m.levels
                    .iter()
                    .map(|l| (l.as_str().to_owned(), l.as_str().to_owned())),
            );
            let current = super::catalogue::stored(&self.settings.reasoning_effort);
            let selected = levels.iter().position(|(v, _)| *v == current);
            let values: Vec<String> = levels.iter().map(|(v, _)| v.clone()).collect();
            let this = cx.entity().downgrade();
            out = out.child(setting_row(
                theme,
                "Reasoning effort",
                "How long the main model thinks; only the levels it accepts",
                false,
                choice_menu(
                    "model-effort",
                    theme,
                    levels.into_iter().map(|(_, l)| l.into()).collect(),
                    selected,
                    move |ix, _, cx: &mut App| {
                        if let Some(v) = values.get(ix).and_then(|v| super::catalogue::parsed(v)) {
                            let _ = this
                                .update(cx, |s, cx| s.change(move |x| x.reasoning_effort = v, cx));
                        }
                    },
                ),
            ));
        }
        out = out.child(setting_heading(theme, "Models in the menus"));
        let used: Vec<(String, String)> = [Use::Main, Use::Quick, Use::Vision]
            .into_iter()
            .map(|r| {
                let (ix, model) = match r {
                    Use::Main => (0, self.settings.llm_model.clone()),
                    _ => providers::role_at(&self.settings, &conns, r),
                };
                (
                    conns.get(ix).map(|c| c.id.clone()).unwrap_or_default(),
                    model,
                )
            })
            .collect();
        for c in &conns {
            let Some(p) = c.preset() else { continue };
            for m in &p.models {
                let in_use = used.iter().any(|(id, model)| *id == c.id && *model == m.id);
                let hidden = providers::is_hidden(&self.settings, &c.id, &m.id);
                let (provider, model) = (c.id.clone(), m.id.clone());
                let this = cx.entity().downgrade();
                let note = if in_use {
                    "In use; choose another model above before switching this one off".to_owned()
                } else {
                    m.note.clone()
                };
                // models.dev's context window, when it knows the model and one was taken
                let context = prices
                    .as_ref()
                    .and_then(|list| list.price(&m.id).copied())
                    .and_then(|price| price.context)
                    .filter(|tokens| *tokens > 0);
                out = out.child(setting_row(
                    theme,
                    format!("{} · {}", connection_name(c), m.label),
                    note,
                    false,
                    div()
                        .flex()
                        .gap(px(6.))
                        .when_some(context, |d, tokens| {
                            d.child(
                                div()
                                    .font_family(spectrum_theme::editor_font_family())
                                    .text_size(px(11.))
                                    .text_color(theme.text_tertiary)
                                    .child(format!("{} context", format_context(tokens))),
                            )
                        })
                        .when(m.vision, |d| d.child(status_chip(theme, true, "Vision")))
                        .child(div().opacity(if in_use { 0.5 } else { 1.0 }).child(toggle(
                            SharedString::from(format!("menu-{provider}-{model}")),
                            !hidden,
                            m.label.clone(),
                            move |on, _, cx: &mut App| {
                                if in_use {
                                    return;
                                }
                                let (on, provider, model) = (*on, provider.clone(), model.clone());
                                let _ = this.update(cx, |v, cx| {
                                    v.change(
                                        move |s| providers::set_hidden(s, &provider, &model, !on),
                                        cx,
                                    );
                                });
                            },
                        ))),
                ));
            }
        }
        out.into_any_element()
    }

    pub(super) fn prices_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut models: Vec<String> = vec![
            self.settings.llm_model.clone(),
            self.settings.references_model.clone(),
            self.settings.vision_model.clone(),
        ];
        models.retain(|m| !m.is_empty() && !spectrum_ai::is_local_model(m));
        models.dedup();
        let mut out = div().child(setting_row(
            theme,
            field.label,
            format!("{} (US dollars per million tokens)", field.help),
            found,
            PillButton::secondary("prices-update", "Update now").on_click(cx.listener(
                |this, _, window, cx| {
                    let data = this.paths.data_dir.clone();
                    cx.spawn_in(window, async move |_, cx| {
                        let got = spawn_tokio(async move {
                            spectrum_ai::PriceCache::new(&data).prices(true).await
                        })
                        .await;
                        let _ = cx.update(|window, cx| {
                            let (title, tone) = if got.is_ok() {
                                ("Took the prices from models.dev", Tone::Success)
                            } else {
                                ("Couldn’t take the prices", Tone::Error)
                            };
                            Self::say(window, cx, &UserNotice::new(title, ""), tone);
                        });
                    })
                    .detach();
                },
            )),
        ));
        for model in models {
            let price = self
                .settings
                .model_prices
                .get(&model)
                .cloned()
                .unwrap_or(Value::Null);
            let mut boxes = div().flex().gap(px(6.));
            for part in ["input", "output"] {
                let shown = price
                    .get(part)
                    .and_then(Value::as_f64)
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                let id = model.clone();
                let commit = Rc::new(
                    move |v: &mut SettingsView,
                          text: String,
                          window: &mut Window,
                          cx: &mut Context<Self>| {
                        let text = text.trim().to_owned();
                        let number = text
                            .parse::<f64>()
                            .ok()
                            .filter(|n| n.is_finite() && *n >= 0.0);
                        if !text.is_empty() && number.is_none() {
                            Self::say(
                                window,
                                cx,
                                &UserNotice::new(
                                    "That isn’t a price",
                                    "Type a number, such as 2.5.",
                                ),
                                Tone::Error,
                            );
                            return;
                        }
                        let id = id.clone();
                        v.change(
                            move |s| {
                                let entry = s
                                    .model_prices
                                    .entry(id.clone())
                                    .or_insert_with(|| json!({}));
                                if let Some(map) = entry.as_object_mut() {
                                    match number {
                                        Some(n) => map.insert(part.to_owned(), json!(n)),
                                        None => map.remove(part),
                                    };
                                    if map.is_empty() {
                                        s.model_prices.remove(&id);
                                    }
                                }
                            },
                            cx,
                        );
                    },
                );
                let input = self.input(
                    format!("price-{model}-{part}"),
                    &shown,
                    if part == "input" { "In" } else { "Out" },
                    false,
                    commit,
                    window,
                    cx,
                );
                boxes =
                    boxes.child(field_box(theme, 70.).child(Input::new(&input).appearance(false)));
            }
            out = out.child(setting_row(
                theme,
                format!("Your price for {model}"),
                "In · out; empty takes models.dev’s",
                false,
                boxes,
            ));
        }
        out.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::format_context;

    #[test]
    fn context_lengths_read_as_128k_and_1m() {
        assert_eq!(format_context(0), "0");
        assert_eq!(format_context(512), "512");
        assert_eq!(format_context(8_192), "8k");
        assert_eq!(format_context(128_000), "128k");
        assert_eq!(format_context(200_000), "200k");
        assert_eq!(format_context(1_000_000), "1M");
        assert_eq!(format_context(1_048_576), "1M");
        assert_eq!(format_context(1_200_000), "1.2M");
        assert_eq!(format_context(2_000_000), "2M");
        assert_eq!(format_context(999_999), "1M");
    }
}
