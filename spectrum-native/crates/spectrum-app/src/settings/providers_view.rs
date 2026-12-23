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
    AnyElement, App, Context, Entity, FontWeight, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::*, px,
};
use serde_json::{Value, json};
use spectrum_ai::{Preset, presets};
use spectrum_core::UserNotice;
use spectrum_core::settings::{AppSettings, Currency, Logos};
use spectrum_i18n::settings::Key as S;
use spectrum_i18n::{Locale, Message as _};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{
    PillButton, SpectrumIcon, Tone, choice_menu, field_box, icon, setting_heading, setting_row,
    status_chip, tip, toggle, tr, tr_fill,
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

/// A list just fetched takes the place of the one read from the file.
pub(crate) fn use_prices(list: &spectrum_ai::PriceList) {
    let state = PRICES.get_or_init(|| Mutex::new(PricesState::Idle));
    if let Ok(mut slot) = state.lock() {
        *slot = PricesState::Ready(Arc::new(list.clone()));
    }
}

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

fn api_name(p: Option<&Preset>, locale: Locale) -> &'static str {
    match p.map(|p| p.api) {
        Some(spectrum_ai::Api::Anthropic) => "Messages API",
        Some(spectrum_ai::Api::Responses) => "Responses API",
        Some(_) => "Chat Completions",
        None => S::OpenAiCompatible.text(locale),
    }
}

/// A currency's name as the picker shows it.
fn currency_label(currency: Currency, locale: Locale) -> String {
    let name = match currency {
        Currency::Usd => S::CurUsd,
        Currency::Cny => S::CurCny,
        Currency::Eur => S::CurEur,
        Currency::Gbp => S::CurGbp,
        Currency::Aud => S::CurAud,
        Currency::Nzd => S::CurNzd,
        Currency::Cad => S::CurCad,
        Currency::Sgd => S::CurSgd,
        Currency::Hkd => S::CurHkd,
        Currency::Twd => S::CurTwd,
        Currency::Jpy => S::CurJpy,
        Currency::Krw => S::CurKrw,
        Currency::Inr => S::CurInr,
        Currency::Chf => S::CurChf,
    };
    S::CurrencyLabel.fill(
        locale,
        &[
            ("name", &name.text(locale)),
            ("mark", &currency.symbol().trim()),
        ],
    )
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

/// Whether a model stays under the Models pane's filter: a blank filter keeps every model; otherwise
/// the connection's name, the model's label, its id or its note holds the query, letters compared
/// case-insensitively.
fn matches_model_filter(query: &str, provider: &str, label: &str, id: &str, note: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || [provider, label, id, note]
            .iter()
            .any(|text| text.to_lowercase().contains(&query))
}

/// Every model the Prices pane lists: each connection's models, then the models in use that no preset
/// lists (a custom endpoint's) and any already priced. Prices are kept by model id, so a model two
/// providers offer is one row, named for the first; a local model is never priced.
fn price_models(
    settings: &AppSettings,
    conns: &[Connection],
    locale: Locale,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut add = |id: &str, name: String| {
        if !id.is_empty() && !spectrum_ai::is_local_model(id) && seen.insert(id.to_owned()) {
            out.push((id.to_owned(), name));
        }
    };
    for conn in conns {
        let Some(preset) = conn.preset() else {
            continue;
        };
        let provider = connection_name(conn, locale);
        for model in &preset.models {
            add(&model.id, format!("{provider} · {}", model.label));
        }
    }
    for model in [
        &settings.llm_model,
        &settings.references_model,
        &settings.vision_model,
    ] {
        add(model, model.clone());
    }
    for id in settings.model_prices.keys() {
        add(id, id.clone());
    }
    out
}

/// A price's input and output as its row reads them, in `currency`: `US$2.50 in · US$10.00 out`,
/// whichever of the two is set.
fn price_pair(currency: Currency, price: &Value, locale: Locale) -> Option<String> {
    let input = price.get("input").and_then(Value::as_f64);
    let output = price.get("output").and_then(Value::as_f64);
    match (input, output) {
        (Some(input), Some(output)) => Some(in_out(
            &currency.price(input),
            &currency.price(output),
            locale,
        )),
        (Some(input), None) => Some(S::PriceIn.fill(locale, &[("input", &currency.price(input))])),
        (None, Some(output)) => {
            Some(S::PriceOut.fill(locale, &[("output", &currency.price(output))]))
        }
        (None, None) => None,
    }
}

/// `US$2.50 in · US$10.00 out`.
fn in_out(input: &str, output: &str, locale: Locale) -> String {
    S::PriceInOut.fill(locale, &[("input", &input), ("output", &output)])
}

/// What a price row says under its name: the price typed, then models.dev's reference price in US
/// dollars — or which of them is missing.
fn price_help(own: Option<String>, auto: Option<String>, locale: Locale) -> String {
    match (own, auto) {
        (Some(own), Some(auto)) => S::PriceOwnAuto.fill(locale, &[("own", &own), ("auto", &auto)]),
        (Some(own), None) => S::PriceOwn.fill(locale, &[("own", &own)]),
        (None, Some(auto)) => S::PriceAuto.fill(locale, &[("auto", &auto)]),
        (None, None) => S::PriceNone.text(locale).to_owned(),
    }
}

/// Writes one side of a price and the currency it was typed in (2.8 keeps a currency on a price only
/// when it isn't US dollars). `true` when nothing is left of the price.
fn set_price(price: &mut Value, part: &str, number: Option<f64>, currency: Currency) -> bool {
    let Some(map) = price.as_object_mut() else {
        return false;
    };
    match number {
        Some(number) => {
            map.insert(part.to_owned(), json!(number));
        }
        None => {
            map.remove(part);
        }
    }
    let empty = map.is_empty();
    if !empty {
        if currency == Currency::Usd {
            map.remove("currency");
        } else {
            map.insert("currency".to_owned(), json!(currency.code()));
        }
    }
    empty
}

/// The Prices pane's currency: every price is read in it, so each price entry names it too (2.8 keeps a
/// currency on a price only when it isn't US dollars).
fn set_currency(settings: &mut AppSettings, currency: Currency) {
    settings.currency = currency;
    for price in settings.model_prices.values_mut() {
        let Some(map) = price.as_object_mut() else {
            continue;
        };
        if currency == Currency::Usd {
            map.remove("currency");
        } else {
            map.insert("currency".to_owned(), json!(currency.code()));
        }
    }
}

impl SettingsView {
    /// models.dev's kept prices (its context lengths), started on the first Models render. `None`
    /// while the read is on its way; the next frame draws the tags.
    pub(super) fn kept_prices(cx: &mut Context<Self>) -> Option<Arc<spectrum_ai::PriceList>> {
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
            // a list fetched meanwhile is newer than the file that was read
            if let Ok(mut slot) = state.lock()
                && matches!(*slot, PricesState::Loading)
            {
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

    /// The Models pane's filter field (S-MO3): the text lives in the input, which the list reads each
    /// frame; a change of it redraws the pane. Made on its first draw.
    fn models_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(input) = self.state.models_filter.clone() {
            return input;
        }
        let placeholder = tr(cx, S::FilterModels);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |_: &mut Self,
             _: &Entity<InputState>,
             event: &InputEvent,
             _: &mut Window,
             cx: &mut Context<Self>| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        );
        self.subscriptions.push(subscription);
        self.state.models_filter = Some(input.clone());
        input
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
        let locale = spectrum_ui::locale(cx);
        let running: Vec<String> = conn
            .uses
            .iter()
            .map(|u| {
                let model = match u {
                    Use::Main => s.llm_model.clone(),
                    Use::Quick => s.references_model.clone(),
                    Use::Vision => s.vision_model.clone(),
                };
                let role = u.words().0.text(locale);
                if model.is_empty() {
                    S::RoleSameAsMain.fill(locale, &[("role", &role)])
                } else {
                    S::RoleModel.fill(locale, &[("role", &role), ("model", &model)])
                }
            })
            .collect();
        let sub = if running.is_empty() {
            p.map_or_else(
                || providers::host_of(&conn.endpoint),
                |p| spectrum_ai::note_words(p.note),
            )
        } else {
            running.join(" · ")
        };
        let (ok, state) = if ready(conn) {
            (
                true,
                tr(
                    cx,
                    if p.is_some_and(|p| p.local) || conn.key.is_empty() {
                        S::NoKeyNeeded
                    } else {
                        S::Connected
                    },
                ),
            )
        } else {
            (
                false,
                tr(
                    cx,
                    if p.is_some() || !conn.endpoint.is_empty() {
                        S::NeedsKey
                    } else {
                        S::NeedsAddress
                    },
                ),
            )
        };
        let editing = draft || self.state.connecting.as_deref() == Some(conn.at.as_str());
        let block = disconnect_block(conn, locale);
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
                                        .child(connection_name(conn, locale)),
                                )
                                .child(
                                    div()
                                        .text_color(theme.text_tertiary)
                                        .child(format!("· {}", api_name(p, locale))),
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
                            tr(cx, if editing { S::Done } else { S::Edit }),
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
                            tr(cx, S::Disconnect),
                        )
                        .disabled(block.is_some())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let conn = conn.clone();
                            let before = super::rows::key_refs(&this.settings);
                            this.change(move |s| providers::disconnect(s, &conn), cx);
                            super::rows::forget_keys(this, &before, cx);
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

    /// The key, address and region of a connection, and Test connection.
    #[allow(clippy::too_many_lines)]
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
                    // left empty on the way to the address: the card stays
                    if text.trim().is_empty() {
                        return;
                    }
                    let target = providers::now(&v.settings, &target);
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
                key_placeholder(&conn.key, cx),
                true,
                commit,
                window,
                cx,
            );
            let url = p.map(|p| p.key_url).filter(|u| !u.is_empty());
            out = out.child(setting_row(
                theme,
                tr(cx, S::ApiKey),
                url.map_or_else(
                    || tr(cx, S::KeyKeptHere).to_owned(),
                    |u| tr_fill(cx, S::GetKeyAt, &[("url", &u)]),
                ),
                false,
                field_box(theme, 220.).child(Input::new(&key).appearance(false)),
            ));
        }
        if let Some(p) = p.filter(|p| !p.regions.is_empty()) {
            let mut options: Vec<(String, String)> =
                vec![(p.endpoint.to_owned(), tr(cx, S::International).into())];
            options.extend(
                p.regions
                    .iter()
                    .map(|r| (r.endpoint.to_owned(), spectrum_ai::note_words(r.label))),
            );
            let selected = options.iter().position(|(e, _)| *e == conn.endpoint);
            let values: Vec<String> = options.iter().map(|(e, _)| e.clone()).collect();
            let this = cx.entity().downgrade();
            let target = conn.clone();
            let address = format!("provider-endpoint-{ix}");
            out = out.child(setting_row(
                theme,
                tr(cx, S::Region),
                tr(cx, S::RegionHelp),
                false,
                choice_menu(
                    SharedString::from(format!("provider-region-{ix}")),
                    theme,
                    options.into_iter().map(|(_, l)| l.into()).collect(),
                    selected,
                    move |i, _, cx: &mut App| {
                        if let Some(e) = values.get(i).cloned() {
                            let _ = this.update(cx, |v, cx| {
                                let target = providers::now(&v.settings, &target);
                                // it shows the address, which is the region's from now on
                                v.forget_fields(&address);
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
                let target = providers::now(&v.settings, &target);
                if text.trim() != target.endpoint {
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
        let test = self.state.tests.get(&conn.at).cloned();
        let testing = matches!(test, Some(None));
        let said = test.flatten();
        let target = conn.clone();
        out.child(setting_row(
            theme,
            tr(cx, S::Endpoint),
            if p.is_none() {
                tr(cx, S::EndpointHelp)
            } else {
                ""
            },
            false,
            field_box(theme, 260.).child(Input::new(&endpoint).appearance(false)),
        ))
        .child(setting_row(
            theme,
            tr(cx, S::TestConnection),
            tr(cx, S::TestConnectionHelp),
            false,
            PillButton::secondary(
                SharedString::from(format!("provider-test-{ix}")),
                tr(
                    cx,
                    if testing {
                        S::Testing
                    } else {
                        S::TestConnection
                    },
                ),
            )
            .disabled(testing)
            .on_click(cx.listener(move |this, _, _, cx| this.test_connection(&target, cx))),
        ))
        .when_some(said, |d, t| {
            d.child(
                div()
                    .px(px(8.))
                    .pb(px(6.))
                    .text_size(px(11.))
                    .text_color(if t.ok {
                        theme.green_text()
                    } else {
                        theme.red_text()
                    })
                    .child(t.message),
            )
        })
        .into_any_element()
    }

    /// Test connection: the provider's model list asked for with the saved key; nothing is sent to a model.
    fn test_connection(&mut self, conn: &Connection, cx: &mut Context<Self>) {
        let at = conn.at.clone();
        if matches!(self.state.tests.get(&at), Some(None)) {
            return;
        }
        self.state.tests.insert(at.clone(), None);
        cx.notify();
        let (paths, provider, endpoint, key) = (
            self.paths.clone(),
            conn.id.clone(),
            conn.endpoint.clone(),
            conn.key.clone(),
        );
        cx.spawn(async move |this, cx| {
            let key = cx
                .background_spawn(async move {
                    let keys = spectrum_core::keystore::KeyStore::new(
                        spectrum_core::keystore::SystemSecretStore::new(&paths),
                    );
                    match keys.with_keys(Value::String(key)) {
                        Ok(Value::String(k)) => k,
                        _ => String::new(),
                    }
                })
                .await;
            let provider = if provider == CUSTOM {
                String::new()
            } else {
                provider
            };
            let result = spawn_tokio(async move {
                spectrum_ai::test_connection(&provider, &endpoint, &key).await
            })
            .await
            .unwrap_or_else(|e| spectrum_ai::ConnectionTest {
                message: e.to_string(),
                ..spectrum_ai::ConnectionTest::default()
            });
            let _ = this.update(cx, |v, cx| {
                v.state.tests.insert(at, Some(result));
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens a connection's form with a Test connection answer (snapshots).
    pub fn show_connection_test(
        &mut self,
        at: &str,
        result: spectrum_ai::ConnectionTest,
        cx: &mut Context<Self>,
    ) {
        self.state.connecting = Some(at.to_owned());
        self.state.tests.insert(at.to_owned(), Some(result));
        cx.notify();
    }

    /// Asks a live provider (Ollama) for the models it has now.
    fn refresh_live(&mut self, conn: &Connection, cx: &mut Context<Self>) {
        let Some(preset) = conn.preset().filter(|p| p.live) else {
            return;
        };
        let (at, endpoint) = (conn.at.clone(), conn.endpoint.clone());
        self.state
            .live
            .insert(at.clone(), Err(tr(cx, S::AskingModels).into()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let found = spawn_tokio(async move {
                spectrum_ai::LlmClient::new()
                    .list_live_models(preset, &endpoint)
                    .await
                    .map(|l| l.models)
                    .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update(cx, |v, cx| {
                v.state.live.insert(at, found);
                cx.notify();
            });
        })
        .detach();
    }

    /// A connection's models: a live server's own list once it answered, else the preset's; then the ids Test
    /// connection found that neither has, plainly by id.
    fn models_of(&self, c: &Connection) -> Vec<spectrum_ai::Model> {
        let mut out = match (self.state.live.get(&c.at), c.preset()) {
            (Some(Ok(live)), _) => live.clone(),
            (_, Some(p)) => p.models.clone(),
            (_, None) => Vec::new(),
        };
        if let Some(Some(test)) = self.state.tests.get(&c.at) {
            for id in &test.models {
                if !out.iter().any(|m| m.id == *id) {
                    out.push(spectrum_ai::Model {
                        id: id.clone(),
                        label: id.clone(),
                        note: String::new(),
                        vision: false,
                        levels: Vec::new(),
                        effort: spectrum_ai::EffortLevel::Medium,
                    });
                }
            }
        }
        out
    }

    pub(super) fn providers_section(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let conns = connections(&self.settings);
        let store = tr(
            cx,
            if cfg!(windows) {
                S::KeysWindows
            } else {
                S::KeysKeychain
            },
        );
        let mut out = div().child(setting_row(
            theme,
            tr(cx, S::PaneProviders),
            tr(cx, S::ProvidersHelp),
            false,
            status_chip(theme, true, store),
        ));
        out = out.child(setting_heading(theme, tr(cx, S::Connected)));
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
        out = out.child(setting_heading(theme, tr(cx, S::Available)));
        let taken: Vec<String> = shown.iter().map(|c| c.id.clone()).collect();
        let offered: Vec<(String, String, String)> = presets()
            .iter()
            .filter(|p| !taken.iter().any(|t| t == p.id))
            .map(|p| {
                (
                    p.id.to_owned(),
                    p.name.to_owned(),
                    spectrum_ai::note_words(p.note),
                )
            })
            .chain([(
                CUSTOM.to_owned(),
                tr(cx, S::CustomEndpoint).to_owned(),
                tr(cx, S::CustomEndpointNote).to_owned(),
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
                            tr(cx, S::Connect),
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let prices = Self::kept_prices(cx);
        let conns = connections(&self.settings);
        let filter = self.models_filter(window, cx);
        let locale = spectrum_ui::locale(cx);
        let query = filter.read(cx).value().trim().to_owned();
        // every model of every connection, as "Provider · model"
        let mut options: Vec<(usize, String, String)> = Vec::new();
        for (ix, c) in conns.iter().enumerate() {
            let name = connection_name(c, locale);
            let models = self.models_of(c);
            options.extend(
                models
                    .iter()
                    .map(|m| (ix, m.id.clone(), format!("{name} · {}", m.label))),
            );
            // a model typed for a server Spectrum has no list of stays in the menu
            let typed = &self.settings.llm_model;
            if c.preset().is_none()
                && c.uses.contains(&Use::Main)
                && !typed.is_empty()
                && !models.iter().any(|m| m.id == *typed)
            {
                options.push((ix, typed.clone(), format!("{name} · {typed}")));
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
                list.push((None, String::new(), tr(cx, S::SameAsMain).into()));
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
                Use::Main => (S::MainModel, S::MainModelHelp),
                Use::Quick => (S::QuickModel, S::QuickModelHelp),
                Use::Vision => (S::VisionModel, S::VisionModelHelp),
            };
            out = out.child(setting_row(
                theme,
                tr(cx, label),
                tr(cx, help),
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
                tr_fill(cx, S::Recommended, &[("level", &m.effort.as_str())]),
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
                tr(cx, S::ReasoningEffort),
                tr(cx, S::ReasoningEffortHelp),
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
        out = out.child(setting_heading(theme, tr(cx, S::ModelsInMenus)));
        out = out.child(
            div()
                .mx(px(8.))
                .my(px(4.))
                .h(px(26.))
                .w(px(260.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(8.))
                .bg(theme.bg_subtle)
                .border_1()
                .border_color(theme.border)
                .text_size(px(12.))
                .child(icon(SpectrumIcon::Search, 12., theme.text_tertiary))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&filter).appearance(false)),
                ),
        );
        let mut shown = 0_usize;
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
            let provider_name = connection_name(c, locale);
            if c.preset().is_some_and(|p| p.live) {
                if !self.state.live.contains_key(&c.at) {
                    self.refresh_live(c, cx);
                }
                let said = match self.state.live.get(&c.at) {
                    Some(Err(why)) => why.clone(),
                    Some(Ok(list)) => tr_fill(cx, S::LiveModels, &[("count", &list.len())]),
                    None => String::new(),
                };
                let target = c.clone();
                out = out.child(setting_row(
                    theme,
                    provider_name.clone(),
                    said,
                    false,
                    PillButton::secondary(
                        SharedString::from(format!("live-refresh-{}", c.at)),
                        tr(cx, S::Refresh),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.refresh_live(&target, cx))),
                ));
            }
            for m in &self.models_of(c) {
                if !matches_model_filter(&query, &provider_name, &m.label, &m.id, &m.note) {
                    continue;
                }
                shown += 1;
                let in_use = used.iter().any(|(id, model)| *id == c.id && *model == m.id);
                let hidden = providers::is_hidden(&self.settings, &c.id, &m.id);
                let (provider, model) = (c.id.clone(), m.id.clone());
                let this = cx.entity().downgrade();
                let note = if in_use {
                    tr(cx, S::ModelInUse).to_owned()
                } else {
                    spectrum_ai::note_words(&m.note)
                };
                // models.dev's context window, when it knows the model and one was taken
                let context = prices
                    .as_ref()
                    .and_then(|list| list.price(&m.id).copied())
                    .and_then(|price| price.context)
                    .filter(|tokens| *tokens > 0);
                out = out.child(setting_row(
                    theme,
                    format!("{} · {}", connection_name(c, locale), m.label),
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
                                    .child(
                                        S::Context
                                            .fill(locale, &[("size", &format_context(tokens))]),
                                    ),
                            )
                        })
                        .when(m.vision, |d| {
                            d.child(status_chip(theme, true, S::UseVision.text(locale)))
                        })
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
        if shown == 0 && !query.is_empty() {
            out = out.child(
                div()
                    .px(px(8.))
                    .py(px(12.))
                    .text_size(px(12.))
                    .text_color(theme.text_tertiary)
                    .child(tr_fill(cx, S::NoModelMatches, &[("query", &query)])),
            );
        }
        out.into_any_element()
    }

    #[allow(clippy::too_many_lines)] // the picker, Update now and every model's row
    pub(super) fn prices_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let prices = Self::kept_prices(cx);
        let conns = connections(&self.settings);
        let currency = self.settings.currency;
        let locale = spectrum_ui::locale(cx);
        let this = cx.entity().downgrade();
        let options: Vec<SharedString> = Currency::ALL
            .iter()
            .map(|currency| SharedString::from(currency_label(*currency, locale)))
            .collect();
        let selected = Currency::ALL.iter().position(|c| *c == currency);
        let picker = choice_menu(
            "prices-currency",
            theme,
            options,
            selected,
            move |ix, _, cx: &mut App| {
                if let Some(picked) = Currency::ALL.get(ix).copied() {
                    let _ = this.update(cx, |v, cx| {
                        v.change(move |s| set_currency(s, picked), cx);
                    });
                }
            },
        );
        let update = PillButton::secondary("prices-update", tr(cx, S::UpdateNow)).on_click(
            cx.listener(|this, _, window, cx| {
                let data = this.paths.data_dir.clone();
                cx.spawn_in(window, async move |_, cx| {
                    let got = spawn_tokio(async move {
                        spectrum_ai::PriceCache::new(&data).prices(true).await
                    })
                    .await;
                    let _ = cx.update(|window, cx| {
                        // without an answer the list is the old one, with why in `error`
                        let fetched = got.ok().filter(|list| list.error.is_none());
                        if let Some(list) = &fetched {
                            use_prices(list);
                            cx.refresh_windows();
                        }
                        let (title, tone) = if fetched.is_some() {
                            (tr(cx, S::TookPrices), Tone::Success)
                        } else {
                            (tr(cx, S::CantTakePrices), Tone::Error)
                        };
                        Self::say(window, cx, &UserNotice::new(title, ""), tone);
                    });
                })
                .detach();
            }),
        );
        let mut out = div().child(setting_row(
            theme,
            field.label,
            tr_fill(
                cx,
                S::PricesHelp,
                &[("help", &field.help), ("currency", &currency.code())],
            ),
            found,
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(picker)
                .child(update),
        ));
        for (model, name) in price_models(&self.settings, &conns, locale) {
            let price = self
                .settings
                .model_prices
                .get(&model)
                .cloned()
                .unwrap_or(Value::Null);
            let auto = prices.as_ref().and_then(|list| list.price(&model).copied());
            let auto_text = auto.map(|price| {
                let (input, output) = (
                    Currency::Usd.price(price.input),
                    Currency::Usd.price(price.output),
                );
                in_out(&input, &output, locale)
            });
            let help = price_help(price_pair(currency, &price, locale), auto_text, locale);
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
                            let notice =
                                UserNotice::new(tr(cx, S::NotAPrice), tr(cx, S::NotAPriceDetail));
                            Self::say(window, cx, &notice, Tone::Error);
                            return;
                        }
                        let id = id.clone();
                        v.change(
                            move |s| {
                                let entry = s
                                    .model_prices
                                    .entry(id.clone())
                                    .or_insert_with(|| json!({}));
                                if set_price(entry, part, number, currency) {
                                    s.model_prices.remove(&id);
                                }
                            },
                            cx,
                        );
                    },
                );
                let input = self.input(
                    format!("price-{model}-{part}"),
                    &shown,
                    tr(
                        cx,
                        if part == "input" {
                            S::PriceInField
                        } else {
                            S::PriceOutField
                        },
                    ),
                    false,
                    commit,
                    window,
                    cx,
                );
                boxes = boxes.child(
                    field_box(theme, 96.)
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.text_tertiary)
                                .child(currency.symbol().trim().to_owned()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(Input::new(&input).appearance(false)),
                        ),
                );
            }
            out = out.child(setting_row(theme, name, help, false, boxes));
        }
        out.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        format_context, matches_model_filter, price_help, price_pair, set_currency, set_price,
    };
    use serde_json::json;
    use spectrum_core::AppSettings;
    use spectrum_core::settings::Currency;
    use spectrum_i18n::Locale;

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

    #[test]
    fn the_model_filter_reads_provider_label_id_and_note() {
        let (provider, label, id, note) = ("OpenAI", "GPT-5", "gpt-5", "Flagship model");
        assert!(matches_model_filter("", provider, label, id, note));
        assert!(matches_model_filter("   ", provider, label, id, note));
        assert!(matches_model_filter("openai", provider, label, id, note));
        assert!(matches_model_filter("GPT", provider, label, id, note));
        assert!(matches_model_filter("gpt-5", provider, label, id, note));
        assert!(matches_model_filter("flagship", provider, label, id, note));
        assert!(matches_model_filter("  MOD  ", provider, label, id, note));
        assert!(!matches_model_filter("claude", provider, label, id, note));
    }

    #[test]
    fn price_rows_read_in_and_out_in_the_selected_currency() {
        let price = json!({ "input": 2.5, "output": 10.0 });
        assert_eq!(
            price_pair(Currency::Usd, &price, Locale::EnAu).as_deref(),
            Some("US$2.50 in · US$10.00 out")
        );
        assert_eq!(
            price_pair(Currency::Eur, &price, Locale::EnAu).as_deref(),
            Some("€2.50 in · €10.00 out")
        );
        assert_eq!(
            price_pair(Currency::Jpy, &price, Locale::EnAu).as_deref(),
            Some("JP¥3 in · JP¥10 out")
        );
        assert_eq!(
            price_pair(Currency::Chf, &price, Locale::EnAu).as_deref(),
            Some("CHF 2.50 in · CHF 10.00 out")
        );
        assert_eq!(
            price_pair(Currency::Usd, &json!({ "input": 0.075 }), Locale::EnAu).as_deref(),
            Some("US$0.075 in")
        );
        assert_eq!(
            price_pair(Currency::Usd, &json!({ "output": 1.0 }), Locale::EnAu).as_deref(),
            Some("US$1.00 out")
        );
        assert_eq!(price_pair(Currency::Usd, &json!({}), Locale::EnAu), None);
    }

    #[test]
    fn a_price_row_says_where_its_empty_fields_come_from() {
        let own = "US$2.50 in · US$10.00 out".to_owned();
        let auto = "US$1.25 in · US$5.00 out".to_owned();
        assert_eq!(
            price_help(Some(own.clone()), Some(auto.clone()), Locale::EnAu),
            "US$2.50 in · US$10.00 out per million tokens; models.dev US$1.25 in · US$5.00 out"
        );
        assert_eq!(
            price_help(Some(own), None, Locale::EnAu),
            "US$2.50 in · US$10.00 out per million tokens"
        );
        assert_eq!(
            price_help(None, Some(auto), Locale::EnAu),
            "Empty takes models.dev’s US$1.25 in · US$5.00 out per million tokens"
        );
        assert_eq!(
            price_help(None, None, Locale::EnAu),
            "Empty takes models.dev’s, which doesn’t list this model"
        );
    }

    #[test]
    fn typing_a_price_keeps_its_currency_and_clearing_it_drops_the_entry() {
        let mut price = json!({});
        assert!(!set_price(&mut price, "input", Some(2.5), Currency::Eur));
        assert_eq!(price, json!({ "input": 2.5, "currency": "EUR" }));
        assert!(!set_price(&mut price, "output", Some(10.0), Currency::Eur));
        assert_eq!(
            price,
            json!({ "input": 2.5, "output": 10.0, "currency": "EUR" })
        );
        // back to US dollars: 2.8 keeps a currency on a price only when it isn't US dollars
        assert!(!set_price(&mut price, "input", Some(3.0), Currency::Usd));
        assert_eq!(price, json!({ "input": 3.0, "output": 10.0 }));
        assert!(!set_price(&mut price, "input", None, Currency::Usd));
        assert!(set_price(&mut price, "output", None, Currency::Usd));
    }

    #[test]
    fn choosing_a_currency_names_it_on_every_price() {
        let mut settings = AppSettings {
            model_prices: serde_json::from_value(json!({
                "a": { "input": 1.0, "output": 2.0, "currency": "EUR" },
                "b": { "input": 3.0 }
            }))
            .unwrap(),
            ..AppSettings::default()
        };
        set_currency(&mut settings, Currency::Jpy);
        assert_eq!(settings.currency, Currency::Jpy);
        assert_eq!(
            settings.model_prices["a"],
            json!({ "input": 1.0, "output": 2.0, "currency": "JPY" })
        );
        assert_eq!(
            settings.model_prices["b"],
            json!({ "input": 3.0, "currency": "JPY" })
        );
        // US dollars are 2.8's default, so no price names them
        set_currency(&mut settings, Currency::Usd);
        assert_eq!(
            settings.model_prices["a"],
            json!({ "input": 1.0, "output": 2.0 })
        );
        assert_eq!(settings.model_prices["b"], json!({ "input": 3.0 }));
    }
}
