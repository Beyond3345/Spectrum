//! The sources row: the pinned pills (`researchPinnedSources`), and the `+ Sources` popover with the discipline
//! presets, every other source, the five key sources with their keys (into the keystore) and pinning.

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, FontWeight, IntoElement, ParentElement, Styled,
    Window, div, prelude::*, px,
};
use serde_json::Value;
use spectrum_i18n::research::Key as R;
use spectrum_references::research::set_source_key;
use spectrum_references::research::sources::{Preset, Source, all_sources, source};
use spectrum_theme::{SidebarTab, SpectrumTheme, ToolbarSlot};
use spectrum_ui::input::{Input, InputState};
use spectrum_ui::{PillButton, Tone, show_notice, tr, tr_fill};

use super::ResearchPanel;
use super::view::source_label;
use crate::runtime::spawn_tokio;
use crate::tags::{Look, hue, tag};

/// A switch in the plan's `.tag` look: on is the Research teal tint, off plain.
pub(super) fn chip(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<gpui_kit::SharedString>,
    on: bool,
    theme: &SpectrumTheme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let look = if on {
        Look::Tint(theme.sidebar_tab(SidebarTab::Research))
    } else {
        Look::Plain
    };
    tag(id, label, look, theme)
}

/// A discipline preset's name.
fn preset_label(preset: Preset, cx: &App) -> &'static str {
    tr(
        cx,
        match preset {
            Preset::General => R::SourcePresetGeneral,
            Preset::CsEng => R::SourcePresetCsEng,
            Preset::PhysicsAstro => R::SourcePresetPhysicsAstro,
            Preset::Biomed => R::SourcePresetBiomed,
            Preset::BooksHumanities => R::SourcePresetBooksHumanities,
            Preset::DatasetsCode => R::SourcePresetDatasetsCode,
        },
    )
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
                .placeholder(tr_fill(cx, R::SourceApiKey, &[("source", &label)]))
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
                        let notice = spectrum_core::UserNotice::new(tr(cx, R::SourceKeyFailed), e);
                        show_notice(window, cx, &notice, Tone::Error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The pinned pills, each in its own pastel (struck through when off), and `+ Sources ▾`.
    pub(super) fn sources_row(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let pills = self.pinned.iter().filter_map(|id| source(id)).map(|s| {
            let id = s.id();
            let on = self.chosen.contains(id) && (!s.needs_key() || self.keyed.contains(id));
            let look = if on {
                Look::Text(source_hue(id, theme).text)
            } else {
                Look::Plain
            };
            tag(("pin", source_ix(id)), source_label(id, cx), look, theme)
                .when(!on, |d| d.line_through().text_color(theme.text_tertiary))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if source(id).is_some_and(Source::needs_key) && !this.keyed.contains(id) {
                        this.sources_open = true;
                        this.begin_key(id, window, cx);
                    } else {
                        this.toggle_source(id, cx);
                    }
                }))
        });
        let open = self.sources_open;
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div().flex().flex_wrap().gap(px(4.)).children(pills).child(
                    tag(
                        "sources-more",
                        tr_fill(
                            cx,
                            R::SourceMore,
                            &[("arrow", &if open { "▴" } else { "▾" })],
                        ),
                        Look::Subtle,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sources_open = !this.sources_open;
                        cx.notify();
                    })),
                ),
            )
            .child(if open {
                self.sources_popover(theme, cx)
            } else {
                self.sources_summary(theme, cx)
            })
            .into_any_element()
    }

    /// Blueprint 6's dashed box: the +8 zero-key and +5 key sources and the presets, each name a switch.
    fn sources_summary(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let name = |s: &'static dyn Source, this: &Self, cx: &mut Context<Self>| {
            let id = s.id();
            let ready = !s.needs_key() || this.keyed.contains(id);
            let on = ready && this.chosen.contains(id);
            div()
                .id(("summary", source_ix(id)))
                .cursor_pointer()
                .text_color(if on {
                    source_hue(id, theme).text
                } else {
                    theme.text_secondary
                })
                .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(source_label(id, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if source(id).is_some_and(Source::needs_key) && !this.keyed.contains(id) {
                        this.sources_open = true;
                        this.begin_key(id, window, cx);
                    } else {
                        this.toggle_source(id, cx);
                    }
                }))
                .into_any_element()
        };
        let pinned = |id: &str| self.pinned.iter().any(|p| p == id);
        let local = ["web", "zotero", "bib"];
        let (keyed, free): (Vec<&'static dyn Source>, Vec<&'static dyn Source>) = all_sources()
            .iter()
            .copied()
            .filter(|s| !pinned(s.id()) && !local.contains(&s.id()))
            .partition(|s| s.needs_key());
        let line = |head: String, names: Vec<AnyElement>, theme: &SpectrumTheme| {
            let mut row = div().flex().flex_wrap().gap_x(px(4.)).child(
                div()
                    .min_w_0()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text)
                    .child(head),
            );
            for (i, n) in names.into_iter().enumerate() {
                if i > 0 {
                    row = row.child(div().text_color(theme.text_tertiary).child("·"));
                }
                row = row.child(n);
            }
            row
        };
        let free_names: Vec<AnyElement> = free.iter().map(|s| name(*s, self, cx)).collect();
        let key_names: Vec<AnyElement> = keyed.iter().map(|s| name(*s, self, cx)).collect();
        let presets = Preset::ALL.iter().map(|p| {
            let p = *p;
            div()
                .id(("preset-name", p as usize))
                .cursor_pointer()
                .text_color(theme.text_secondary)
                .hover(|s| s.text_color(theme.text))
                .child(preset_label(p, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.use_preset(p, cx)))
        });
        let mut preset_row = div()
            .flex()
            .flex_wrap()
            .gap_x(px(4.))
            .text_color(theme.text_tertiary)
            .child(tr(cx, R::SourcePresets));
        for (i, p) in presets.enumerate() {
            if i > 0 {
                preset_row = preset_row.child("·");
            }
            preset_row = preset_row.child(p);
        }
        div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .px(px(9.))
            .py(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_dashed()
            .border_color(theme.border)
            .bg(theme.bg_subtle)
            .text_size(px(10.5))
            .text_color(theme.text_secondary)
            .child(line(
                tr_fill(cx, R::SourceZeroKeyCount, &[("count", &free.len())]),
                free_names,
                theme,
            ))
            .child(line(
                tr_fill(cx, R::SourceOptionalKeyCount, &[("count", &keyed.len())]),
                key_names,
                theme,
            ))
            .child(preset_row)
            .into_any_element()
    }

    fn source_line(
        &self,
        s: &'static dyn Source,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = s.id();
        let ix = source_ix(id);
        let keyed = !s.needs_key() || self.keyed.contains(id);
        let on = keyed && self.chosen.contains(id);
        let pinned = self.pinned.iter().any(|p| p == id);
        let link = |label: &'static str, key: &'static str| {
            div()
                .id((key, ix))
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
                tag(
                    ("src", ix),
                    source_label(id, cx),
                    if on {
                        Look::Text(source_hue(id, theme).text)
                    } else {
                        Look::Plain
                    },
                    theme,
                )
                .when(!on, |d| d.line_through().text_color(theme.text_tertiary))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.keyed.contains(id) || !source(id).is_some_and(Source::needs_key) {
                        this.toggle_source(id, cx);
                    } else {
                        this.begin_key(id, window, cx);
                    }
                })),
            )
            .child(div().flex_1())
            .when(s.needs_key(), |d| {
                d.child(
                    link(
                        tr(
                            cx,
                            if keyed {
                                R::SourceKeySet
                            } else {
                                R::SourceAddKey
                            },
                        ),
                        "key",
                    )
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.begin_key(id, window, cx)),
                    ),
                )
            })
            .child(
                link(
                    tr(cx, if pinned { R::SourceUnpin } else { R::SourcePin }),
                    "pinlink",
                )
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_pin(id, cx))),
            )
            .into_any_element()
    }

    fn sources_popover(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let presets = Preset::ALL.iter().map(|p| {
            let p = *p;
            tag(
                ("preset", p as usize),
                preset_label(p, cx),
                Look::Plain,
                theme,
            )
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
                .rounded(px(8.))
                .bg(theme.bg_subtle)
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text_secondary)
                        .child(tr_fill(cx, R::SourceKeyHelp, &[("source", &label)])),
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
                        .flex_wrap()
                        .gap(px(6.))
                        .child(
                            PillButton::primary("key-save", tr(cx, R::SourceSaveKey)).on_click(
                                cx.listener(|this, _, window, cx| this.save_key(window, cx)),
                            ),
                        )
                        .child(
                            PillButton::secondary("key-cancel", tr(cx, R::SourceCancel)).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.key_entry = None;
                                    cx.notify();
                                }),
                            ),
                        ),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(9.))
            .py(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_dashed()
            .border_color(theme.border)
            .bg(theme.bg_subtle)
            .child(small_label(tr(cx, R::SourcePresetsHeading), theme))
            .child(div().flex().flex_wrap().gap(px(4.)).children(presets))
            .child(small_label(tr(cx, R::SourceZeroKeyHeading), theme))
            .children(free.into_iter().map(|s| self.source_line(s, theme, cx)))
            .child(small_label(tr(cx, R::SourceOptionalKeyHeading), theme))
            .children(keyed.into_iter().map(|s| self.source_line(s, theme, cx)))
            .children(key_box)
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_tertiary)
                    .child(tr(cx, R::SourcePinHelp)),
            )
            .into_any_element()
    }
}

/// A source's place in the list, for element ids.
fn source_ix(id: &str) -> usize {
    all_sources().iter().position(|s| s.id() == id).unwrap_or(0)
}

/// Each source's pastel: Blueprint 6's five (OpenAlex blue, Semantic Scholar teal, arXiv red, Crossref
/// apricot, PubMed green), the rest through the other calm hues.
pub(super) fn source_hue(id: &str, theme: &SpectrumTheme) -> spectrum_theme::Calm {
    use ToolbarSlot::{
        Agent, Assistant, Diagram, Figure, Grammar, Insert, Insights, Jyutping, Table, Tools,
    };
    let slot = match id {
        "openalex" => Grammar,
        "semanticscholar" => Jyutping,
        "arxiv" => Insert,
        "crossref" => Figure,
        "pubmed" => Diagram,
        _ => [Insights, Tools, Assistant, Agent, Table][source_ix(id) % 5],
    };
    hue(theme, slot)
}
