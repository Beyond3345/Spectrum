//! The sources row: the pinned pills (`researchPinnedSources`), and the `+ Sources` popover with the discipline
//! presets, every other source, the five key sources with their keys (into the keystore) and pinning.

use gpui_kit::{
    AnyElement, AppContext as _, Context, FontWeight, IntoElement, ParentElement, Styled, Window,
    div, prelude::*, px,
};
use serde_json::Value;
use spectrum_references::research::set_source_key;
use spectrum_references::research::sources::{Preset, Source, all_sources, source};
use spectrum_theme::{SidebarTab, SpectrumTheme};
use spectrum_ui::input::{Input, InputState};
use spectrum_ui::{PillButton, SpectrumIcon, Tone, icon, show_notice};

use super::ResearchPanel;
use crate::runtime::spawn_tokio;

/// A pill: on (tinted, with a check) or off, its label always there.
pub(super) fn chip(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<gpui_kit::SharedString>,
    on: bool,
    theme: &SpectrumTheme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let calm = theme.sidebar_tab(SidebarTab::Research);
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(24.))
        .px(px(9.))
        .rounded_full()
        .border_1()
        .border_color(if on { calm.fg } else { theme.border })
        .bg(if on { calm.active } else { theme.bg_panel })
        .text_size(px(12.))
        .text_color(if on { calm.text } else { theme.text_secondary })
        .cursor_pointer()
        .hover(move |s| s.bg(calm.hover))
        .when(on, |d| d.child(icon(SpectrumIcon::Check, 11., calm.fg)))
        .child(label.into())
}

fn small_label(text: &'static str, theme: &SpectrumTheme) -> impl IntoElement + use<> {
    div()
        .pt(px(4.))
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.text_tertiary)
        .child(text)
}

impl ResearchPanel {
    fn toggle_source(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.chosen.remove(id) {
            self.chosen.insert(id.to_owned());
        }
        cx.notify();
    }

    fn use_preset(&mut self, preset: Preset, cx: &mut Context<Self>) {
        self.chosen = preset
            .sources()
            .iter()
            .filter(|id| source(id).is_some_and(|s| !s.needs_key() || self.keyed.contains(**id)))
            .map(|s| (*s).to_owned())
            .collect();
        cx.notify();
    }

    /// Pins or unpins a source (kept in `researchPinnedSources`, which Settings › Search & Web also edits).
    fn toggle_pin(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(at) = self.pinned.iter().position(|p| p == id) {
            self.pinned.remove(at);
        } else {
            self.pinned.push(id.to_owned());
        }
        let (Some(paths), pinned) = (self.paths.clone(), self.pinned.clone()) else {
            cx.notify();
            return;
        };
        cx.background_executor()
            .spawn(async move {
                let saved =
                    spectrum_core::settings::update_app_settings(&paths.settings_file(), |s| {
                        s.extra.insert(
                            "researchPinnedSources".into(),
                            Value::Array(pinned.into_iter().map(Value::String).collect()),
                        );
                    });
                if let Err(err) = saved {
                    tracing::warn!(%err, "couldn't save the pinned sources");
                }
            })
            .detach();
        cx.notify();
    }

    fn begin_key(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let label = source(id).map_or(id, |s| s.label());
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(format!("{label} API key"))
                .masked(true)
        });
        input.update(cx, |i, cx| i.focus(window, cx));
        self.key_entry = Some((id, input));
        cx.notify();
    }

    /// Saves (or with an empty box, forgets) the key being typed: into the keystore, its reference into settings.
    fn save_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, input)) = self.key_entry.take() else {
            return;
        };
        let key = input.read(cx).value().trim().to_owned();
        let Some(paths) = self.paths.clone() else {
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let saved = spawn_tokio(async move {
                tokio::task::spawn_blocking(move || {
                    let keys = spectrum_core::keystore::KeyStore::new(
                        spectrum_core::keystore::SystemSecretStore::new(&paths),
                    );
                    set_source_key(&paths.settings_file(), &keys, id, &key)
                        .map(|()| !key.is_empty())
                })
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()))
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update_in(cx, |this, window, cx| {
                match saved {
                    Ok(true) => {
                        this.keyed.insert(id.to_owned());
                        this.chosen.insert(id.to_owned());
                    }
                    Ok(false) => {
                        this.keyed.remove(id);
                        this.chosen.remove(id);
                    }
                    Err(e) => {
                        let notice = spectrum_core::UserNotice::new("Couldn’t keep the key", e);
                        show_notice(window, cx, &notice, Tone::Error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// "Pinned: 5 of 21 • ⚙ Pin in Settings", the pinned pills and `+ Sources ▾`.
    pub(super) fn sources_row(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let total = all_sources().len();
        let pills = self.pinned.iter().filter_map(|id| source(id)).map(|s| {
            let id = s.id();
            let on = self.chosen.contains(id) && (!s.needs_key() || self.keyed.contains(id));
            chip(("pin", id.as_ptr() as usize), s.label(), on, theme).on_click(cx.listener(
                move |this, _, window, cx| {
                    if source(id)
                        .is_some_and(spectrum_references::research::sources::Source::needs_key)
                        && !this.keyed.contains(id)
                    {
                        this.sources_open = true;
                        this.begin_key(id, window, cx);
                    } else {
                        this.toggle_source(id, cx);
                    }
                },
            ))
        });
        let open = self.sources_open;
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(format!(
                        "Pinned: {} of {total} · {} on",
                        self.pinned.len(),
                        self.ready_sources().len()
                    )),
            )
            .child(
                div().flex().flex_wrap().gap(px(4.)).children(pills).child(
                    chip("sources-more", "+ Sources", open, theme)
                        .child(icon(SpectrumIcon::ChevronDown, 10., theme.text_tertiary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sources_open = !this.sources_open;
                            cx.notify();
                        })),
                ),
            )
            .when(open, |d| d.child(self.sources_popover(theme, cx)))
            .into_any_element()
    }

    fn source_line(
        &self,
        s: &'static dyn Source,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = s.id();
        let keyed = !s.needs_key() || self.keyed.contains(id);
        let on = keyed && self.chosen.contains(id);
        let pinned = self.pinned.iter().any(|p| p == id);
        let link = |label: &'static str, key: &'static str| {
            div()
                .id((key, id.as_ptr() as usize))
                .text_size(px(11.))
                .text_color(theme.text_tertiary)
                .cursor_pointer()
                .hover(|s| s.text_color(theme.text))
                .child(label)
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(
                chip(("src", id.as_ptr() as usize), s.label(), on, theme)
                    .when(!keyed, |d| d.opacity(0.6))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.keyed.contains(id)
                            || !source(id).is_some_and(
                                spectrum_references::research::sources::Source::needs_key,
                            )
                        {
                            this.toggle_source(id, cx);
                        } else {
                            this.begin_key(id, window, cx);
                        }
                    })),
            )
            .child(div().flex_1())
            .when(s.needs_key(), |d| {
                d.child(
                    link(if keyed { "Key ✓" } else { "Add key…" }, "key").on_click(
                        cx.listener(move |this, _, window, cx| this.begin_key(id, window, cx)),
                    ),
                )
            })
            .child(
                link(if pinned { "Unpin" } else { "Pin" }, "pinlink")
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_pin(id, cx))),
            )
            .into_any_element()
    }

    fn sources_popover(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let presets = Preset::ALL.iter().map(|p| {
            let p = *p;
            chip(("preset", p as usize), p.label(), false, theme)
                .on_click(cx.listener(move |this, _, _, cx| this.use_preset(p, cx)))
        });
        let (keyed, free): (Vec<&'static dyn Source>, Vec<&'static dyn Source>) =
            all_sources().iter().copied().partition(|s| s.needs_key());
        let key_box = self.key_entry.as_ref().map(|(id, input)| {
            let label = source(id).map_or(*id, |s| s.label());
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .p(px(8.))
                .rounded(px(10.))
                .bg(theme.bg_subtle)
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text_secondary)
                        .child(format!("{label}: the key stays in this computer’s keychain. Leave it empty to forget it.")),
                )
                .child(
                    div()
                        .h(px(28.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(theme.border_strong)
                        .bg(theme.bg_panel)
                        .text_size(px(12.))
                        .child(Input::new(input).appearance(false)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .child(PillButton::primary("key-save", "Save key").on_click(cx.listener(
                            |this, _, window, cx| this.save_key(window, cx),
                        )))
                        .child(PillButton::secondary("key-cancel", "Cancel").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.key_entry = None;
                                cx.notify();
                            },
                        ))),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .p(px(8.))
            .rounded(px(12.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .child(small_label("PRESETS", theme))
            .child(div().flex().flex_wrap().gap(px(4.)).children(presets))
            .child(small_label("ZERO-KEY SOURCES", theme))
            .children(free.into_iter().map(|s| self.source_line(s, theme, cx)))
            .child(small_label("OPTIONAL KEY (KEYCHAIN / DPAPI)", theme))
            .children(keyed.into_iter().map(|s| self.source_line(s, theme, cx)))
            .children(key_box)
            .into_any_element()
    }
}
