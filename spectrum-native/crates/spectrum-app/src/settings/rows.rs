//! A catalogue row drawn as its control: a switch, a segmented choice or menu, a field, a masked key,
//! a number with − and +. Keys typed into a masked field go to the keystore; the settings keep only
//! the reference.

use super::SettingsView;
use super::catalogue::{Field, Kind};
use gpui_kit::{
    AnyElement, App, Context, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px,
};
use serde_json::Value;
use spectrum_core::keystore::{KeyStore, SystemSecretStore, ref_id};
use spectrum_core::{AppPaths, AppSettings, CoreError};
use spectrum_i18n::settings::Key as S;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::input::Input;
use spectrum_ui::{
    Segmented, Tone, choice_menu, field_box, setting_heading, setting_row, status_chip, toggle,
};
use std::rc::Rc;

/// Every `spectrum-key:` reference the settings hold, for the keystore to keep.
pub(crate) fn key_refs(settings: &AppSettings) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) if ref_id(s).is_some() => out.push(s.clone()),
            Value::Array(items) => items.iter().for_each(|x| walk(x, out)),
            Value::Object(map) => map.values().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    if let Ok(value) = serde_json::to_value(settings) {
        walk(&value, &mut out);
    }
    out
}

/// The references in `before` that `after` no longer holds.
pub(crate) fn dropped_refs(before: &[String], after: &[String]) -> Vec<String> {
    let gone = before.iter().filter(|r| !after.contains(r));
    gone.cloned().collect()
}

/// After Forget or Disconnect: the keys the settings named `before` and no longer name leave the keychain
/// too, off the UI thread. Only their references went before, and the keys stayed for good.
pub(crate) fn forget_keys(view: &SettingsView, before: &[String], cx: &mut Context<SettingsView>) {
    let keep = key_refs(&view.settings);
    let gone = dropped_refs(before, &keep);
    if gone.is_empty() {
        return;
    }
    let paths = view.paths.clone();
    crate::saving::save_or_say(cx, move || {
        KeyStore::new(SystemSecretStore::new(&paths))
            .forget(&gone, &keep)
            .map_err(|err| err.notice())
    });
}

/// A colour as typed, as `#rrggbb` (or with its opacity, `#rrggbbaa`): the `#` can be left out and three
/// digits stand for six.
pub(super) fn typed_colour(typed: &str) -> Option<String> {
    let hex = typed.trim().trim_start_matches('#').to_lowercase();
    let hex = if hex.len() == 3 {
        hex.chars().flat_map(|c| [c, c]).collect()
    } else {
        hex
    };
    let colour = format!("#{hex}");
    spectrum_theme::parse_hex(&colour).map(|_| colour)
}

/// Says a colour typed isn't one.
pub(super) fn not_a_colour(window: &mut Window, cx: &mut App) {
    let notice = spectrum_core::UserNotice::new(
        spectrum_ui::tr(cx, S::NotAColour),
        spectrum_ui::tr(cx, S::NotAColourDetail),
    );
    spectrum_ui::show_notice(window, cx, &notice, spectrum_ui::Tone::Error);
}

/// Keeps `key` in the keychain (DPAPI on Windows) and returns its reference. Blocking: background only.
pub(crate) fn store_key(paths: &AppPaths, key: &str, keep: &[String]) -> Result<String, CoreError> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let store = KeyStore::new(SystemSecretStore::new(paths));
    let refs = store.store_keys(&[key.trim().to_owned()], keep, now)?;
    refs.into_iter().next().ok_or(CoreError::InvalidKey)
}

/// Saves a typed key and points the setting at it (`set` gets the reference); an empty field forgets it.
pub(crate) fn save_key(
    view: &mut SettingsView,
    typed: String,
    set: impl Fn(&mut AppSettings, String) + Send + Sync + Clone + 'static,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) {
    if typed.trim().is_empty() {
        return;
    }
    let paths = view.paths.clone();
    let keep = key_refs(&view.settings);
    cx.spawn_in(window, async move |this, cx| {
        let stored = cx
            .background_spawn(async move { store_key(&paths, &typed, &keep) })
            .await;
        let _ = this.update_in(cx, |this, window, cx| match stored {
            Ok(reference) => {
                this.change(move |s| set(s, reference.clone()), cx);
                this.refresh_fields();
            }
            Err(err) => SettingsView::say(window, cx, &err.notice(), Tone::Error),
        });
    })
    .detach();
}

/// What a masked field says while it is empty.
pub(crate) fn key_placeholder(current: &str, cx: &App) -> &'static str {
    spectrum_ui::tr(
        cx,
        if current.is_empty() {
            S::KeyNotSet
        } else if cfg!(windows) {
            S::KeyKeptWindows
        } else {
            S::KeyInKeychain
        },
    )
}

fn number_text(value: f64, unit: &str) -> String {
    let n = if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    };
    if unit.is_empty() {
        n
    } else if unit == "%" {
        format!("{n}%")
    } else {
        format!("{n} {unit}")
    }
}

fn step_button(
    id: SharedString,
    label: &'static str,
    theme: &SpectrumTheme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = theme.bg_hover;
    div()
        .id(id)
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border_strong)
        .text_size(px(13.))
        .text_color(theme.text_secondary)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label)
}

/// A row for a catalogue field of any kind but a section.
#[allow(clippy::too_many_lines)] // one arm per kind of control
pub(super) fn field_row(
    view: &mut SettingsView,
    field: &Field,
    ix: usize,
    found: bool,
    theme: &SpectrumTheme,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let id: SharedString = format!("{:?}-{ix}", view.pane()).into();
    let this = cx.entity().downgrade();
    let control: AnyElement = match field.kind {
        Kind::Heading | Kind::Section(_) => {
            return setting_heading(theme, field.label).into_any_element();
        }
        Kind::Toggle(get, set) => toggle(
            id,
            get(&view.settings),
            field.label,
            move |on, _, cx: &mut App| {
                let on = *on;
                let _ = this.update(cx, |v, cx| v.change(move |s| set(s, on), cx));
            },
        )
        .into_any_element(),
        Kind::Choice(options, get, set) => {
            let options = options(spectrum_ui::locale(cx));
            let current = get(&view.settings);
            let selected = options.iter().position(|(v, _)| *v == current);
            let values: Rc<Vec<String>> = Rc::new(options.iter().map(|(v, _)| v.clone()).collect());
            let pick = move |ix: usize, cx: &mut App| {
                if let Some(value) = values.get(ix).cloned() {
                    let _ = this.update(cx, |v, cx| v.change(move |s| set(s, &value), cx));
                }
            };
            // a CJK character is about two Latin letters wide
            let width = |l: &str| {
                l.chars()
                    .map(|c| if c.is_ascii() { 1 } else { 2 })
                    .sum::<usize>()
            };
            let short = options.len() <= 4 && options.iter().all(|(_, l)| width(l) <= 14);
            if field.keys == ["accent"] {
                // Blueprint 3: the accent's own colour behind its name
                let pick = Rc::new(pick);
                let labels: Vec<SharedString> =
                    options.iter().map(|(_, l)| l.clone().into()).collect();
                let current = selected
                    .and_then(|ix| labels.get(ix).cloned())
                    .unwrap_or_default();
                spectrum_ui::menu_button(
                    id,
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(10.))
                        .py(px(3.))
                        .rounded(px(6.))
                        .bg(theme.accent_muted)
                        .text_size(px(12.))
                        .text_color(theme.accent_muted_label)
                        .child(current)
                        .child(spectrum_ui::icon(
                            spectrum_ui::SpectrumIcon::ChevronDown,
                            11.,
                            theme.accent_muted_label,
                        )),
                    move |menu, _, _| {
                        labels.iter().enumerate().fold(menu, |menu, (ix, label)| {
                            let pick = pick.clone();
                            menu.item(
                                spectrum_ui::menu::PopupMenuItem::new(label.clone())
                                    .checked(selected == Some(ix))
                                    .on_click(move |_, _, cx| pick(ix, cx)),
                            )
                        })
                    },
                )
                .into_any_element()
            } else if short {
                options
                    .iter()
                    .fold(Segmented::new(id), |seg, (_, label)| {
                        seg.item(label.clone())
                    })
                    .selected(selected.unwrap_or(usize::MAX))
                    .on_select(move |&ix, _, cx| pick(ix, cx))
                    .into_any_element()
            } else {
                choice_menu(
                    id,
                    theme,
                    options.into_iter().map(|(_, l)| l.into()).collect(),
                    selected,
                    move |ix, _, cx| pick(ix, cx),
                )
                .into_any_element()
            }
        }
        Kind::Text {
            get,
            set,
            placeholder,
        } => {
            let colour = matches!(field.keys, ["accentCustom" | "syncHighlightCustom"]);
            let own = id.clone();
            let commit = Rc::new(
                move |v: &mut SettingsView,
                      mut text: String,
                      window: &mut Window,
                      cx: &mut Context<SettingsView>| {
                    if text == get(&v.settings) {
                        return;
                    }
                    if colour && !text.trim().is_empty() {
                        match typed_colour(&text).filter(|c| c.len() == 7) {
                            Some(hex) => {
                                // the box shows it as it is kept
                                if let Some(input) = v.inputs.get(&own) {
                                    let shown = hex.clone();
                                    input.update(cx, |i, cx| i.set_value(shown, window, cx));
                                }
                                text = hex;
                            }
                            None => return not_a_colour(window, cx),
                        }
                    }
                    v.change(move |s| set(s, text.clone()), cx);
                },
            );
            let input = view.input(
                id,
                &get(&view.settings),
                placeholder,
                false,
                commit,
                window,
                cx,
            );
            field_box(theme, 240.)
                .child(Input::new(&input).appearance(false))
                .into_any_element()
        }
        Kind::LongText {
            get,
            set,
            placeholder,
        } => {
            let commit = Rc::new(
                move |v: &mut SettingsView,
                      text: String,
                      _: &mut Window,
                      cx: &mut Context<SettingsView>| {
                    if text != get(&v.settings) {
                        v.change(move |s| set(s, text.clone()), cx);
                    }
                },
            );
            let area = view.textarea(id, &get(&view.settings), placeholder, commit, window, cx);
            return div()
                .py(px(9.))
                .px(px(8.))
                .border_b_1()
                .border_color(theme.border)
                .when(found, |d| d.bg(theme.accent_soft))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    setting_row(theme, field.label, field.help, false, div())
                        .border_b_0()
                        .py_0()
                        .px_0(),
                )
                .child(text_area(theme, &area))
                .into_any_element();
        }
        Kind::Secret(get, set) => {
            let current = get(&view.settings);
            let commit = Rc::new(
                move |v: &mut SettingsView,
                      text: String,
                      window: &mut Window,
                      cx: &mut Context<SettingsView>| {
                    save_key(v, text, set, window, cx);
                },
            );
            let input = view.input(
                id.clone(),
                "",
                key_placeholder(&current, cx),
                true,
                commit,
                window,
                cx,
            );
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(field_box(theme, 200.).child(Input::new(&input).appearance(false)))
                .when(!current.is_empty(), |d| {
                    d.child(
                        spectrum_ui::PillButton::secondary(
                            SharedString::from(format!("{id}-forget")),
                            spectrum_ui::tr(cx, S::Forget),
                        )
                        .on_click(move |_, _, cx| {
                            let _ = this.update(cx, |v, cx| {
                                let before = key_refs(&v.settings);
                                v.change(move |s| set(s, String::new()), cx);
                                forget_keys(v, &before, cx);
                                v.refresh_fields();
                            });
                        }),
                    )
                })
                .into_any_element()
        }
        Kind::Number {
            get,
            set,
            min,
            max,
            step,
            unit,
        } => {
            let value = get(&view.settings);
            let nudge = move |by: f64| {
                let this = this.clone();
                move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
                    let next = (value + by).clamp(min, max);
                    let _ = this.update(cx, |v, cx| v.change(move |s| set(s, next), cx));
                }
            };
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(step_button(format!("{id}-less").into(), "−", theme).on_click(nudge(-step)))
                .child(
                    div()
                        .min_w(px(44.))
                        .flex()
                        .justify_center()
                        .text_size(px(12.))
                        .text_color(theme.text)
                        .child(number_text(value, unit)),
                )
                .child(step_button(format!("{id}-more").into(), "+", theme).on_click(nudge(step)))
                .into_any_element()
        }
    };
    setting_row(theme, field.label, field.help, found, control).into_any_element()
}

/// A bordered box holding a several-line field.
pub(crate) fn text_area(
    theme: &SpectrumTheme,
    area: &gpui_kit::Entity<spectrum_ui::input::TextareaState>,
) -> gpui_kit::Div {
    div()
        .w_full()
        .min_h(px(72.))
        // the field has room of its own at the sides
        .py(px(4.))
        .rounded(px(spectrum_theme::RADIUS_CONTROL))
        .border_1()
        .border_color(theme.border_strong)
        .bg(theme.bg_panel)
        .text_size(px(12.))
        .child(spectrum_ui::input::Textarea::new(area).appearance(false))
}

/// A row for something a later part of 3.0 brings: it says so rather than offering a dead control.
pub(super) fn not_yet(field: &Field, found: bool, theme: &SpectrumTheme, cx: &App) -> AnyElement {
    setting_row(
        theme,
        field.label,
        field.help,
        found,
        status_chip(theme, false, spectrum_ui::tr(cx, S::NotYet)),
    )
    .into_any_element()
}
