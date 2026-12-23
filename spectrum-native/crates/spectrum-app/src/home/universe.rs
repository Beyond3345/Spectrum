//! The Typst Universe browser (2.8's `UniverseSheet`): the templates in the Universe index that the
//! built-in Typst compiles, searchable, each with its licence (a non-MIT one noted); choosing one goes
//! back to New project with it. The index is fetched through `spectrum_core::net` on the Tokio runtime.

use super::HomeView;
use super::sheets::Sheet;
use crate::runtime::spawn_tokio;
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render,
    Styled, WeakEntity, Window, div, prelude::*, px,
};
use spectrum_core::AppPaths;
use spectrum_core::universe::{UniverseTemplate, universe_index};
use spectrum_i18n::shell::Key as K;
use spectrum_theme::{RADIUS_CARD, RADIUS_CONTROL, SpectrumTheme};
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{PillButton, SpectrumIcon, icon, sheet, sheet_actions};
use spectrum_ui::{tr, tr_fill};

enum Index {
    Loading,
    Loaded {
        templates: Vec<UniverseTemplate>,
        offline: bool,
    },
    Failed(String),
}

pub(crate) struct UniverseView {
    home: WeakEntity<HomeView>,
    index: Index,
    search: Entity<InputState>,
    _search_sub: gpui_kit::Subscription,
}

/// The Typst Spectrum compiles with, which a template must support.
fn typst_version() -> String {
    spectrum_compile::EngineManifest::bundled()
        .map_or_else(|_| "0.15.1".into(), |m| m.typst.built_in)
}

impl HomeView {
    pub(super) fn open_universe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (home, paths) = (cx.entity().downgrade(), self.paths.clone());
        let view = cx.new(|cx| UniverseView::new(home, paths, window, cx));
        self.sheet = Some(Sheet::Universe(view));
        cx.notify();
    }
}

impl UniverseView {
    fn new(
        home: WeakEntity<HomeView>,
        paths: AppPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = tr(cx, K::SearchUniverse);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        search.update(cx, |i, cx| i.focus(window, cx));
        let sub = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        });
        cx.spawn(async move |this, cx| {
            let fetched = spawn_tokio(async move { universe_index(&paths).await }).await;
            let version = typst_version();
            let _ = this.update(cx, |this, cx| {
                this.index = match fetched {
                    Ok(Ok(index)) => Index::Loaded {
                        templates: index.templates(&version),
                        offline: index.offline,
                    },
                    Ok(Err(err)) => Index::Failed(err.notice().detail),
                    Err(err) => Index::Failed(err.to_string()),
                };
                cx.notify();
            });
        })
        .detach();
        Self {
            home,
            index: Index::Loading,
            search,
            _search_sub: sub,
        }
    }

    fn pick(&self, t: &UniverseTemplate, window: &mut Window, cx: &mut Context<Self>) {
        let t = t.clone();
        if let Some(home) = self.home.upgrade() {
            home.update(cx, |home, cx| home.begin_new(None, Some(t), window, cx));
        }
    }

    fn row(
        &self,
        ix: usize,
        t: &UniverseTemplate,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let strong = theme.border_strong;
        let picked = t.clone();
        let licence = if t.mit_compatible {
            t.license.clone()
        } else {
            tr_fill(cx, K::LicenceNote, &[("licence", &t.license)])
        };
        div()
            .id(("universe", ix))
            .p(px(12.))
            .flex()
            .gap(px(12.))
            .rounded(px(RADIUS_CARD))
            .bg(theme.bg_subtle)
            .border_1()
            .border_color(theme.border)
            .hover(move |s| s.border_color(strong))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| this.pick(&picked, window, cx)))
            .child(icon(SpectrumIcon::EngineTypst, 20., theme.text_tertiary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text_tertiary)
                                    .child(t.version.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_secondary)
                            .child(t.description.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(if t.mit_compatible {
                                theme.text_tertiary
                            } else {
                                theme.amber_text()
                            })
                            .child(licence),
                    ),
            )
            .into_any_element()
    }
}

impl Render for UniverseView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<SpectrumTheme>().clone();
        let query = self.search.read(cx).value().trim().to_owned();
        let note = |text: String| {
            div()
                .h(px(160.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .text_color(theme.text_tertiary)
                .child(text)
                .into_any_element()
        };
        let (body, offline) = match &self.index {
            Index::Loading => (note(tr(cx, K::LoadingUniverse).into()), false),
            Index::Failed(why) => (
                note(tr_fill(cx, K::CouldntLoadUniverse, &[("reason", why)])),
                false,
            ),
            Index::Loaded { templates, offline } => {
                let shown: Vec<UniverseTemplate> = templates
                    .iter()
                    .filter(|t| query.is_empty() || t.matches(&query))
                    .cloned()
                    .collect();
                let rows: Vec<AnyElement> = shown
                    .iter()
                    .enumerate()
                    .map(|(ix, t)| self.row(ix, t, &theme, cx))
                    .collect();
                if rows.is_empty() {
                    (note(tr(cx, K::NoTemplateNamed).into()), *offline)
                } else {
                    (
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .children(rows)
                            .into_any_element(),
                        *offline,
                    )
                }
            }
        };
        let home = self.home.clone();
        let dismiss = move |window: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(home) = home.upgrade() {
                home.update(cx, |home, cx| home.close_sheet(window, cx));
            }
        };
        sheet(
            "universe-sheet",
            &theme,
            640.,
            "Typst Universe",
            dismiss,
            div()
                .child(
                    div()
                        .px(px(20.))
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            div()
                                .h(px(30.))
                                .px(px(9.))
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .rounded(px(RADIUS_CONTROL))
                                .bg(theme.bg_subtle)
                                .border_1()
                                .border_color(theme.border)
                                .text_size(px(12.))
                                .child(icon(SpectrumIcon::Search, 13., theme.text_tertiary))
                                .child(
                                    div()
                                        .flex_1()
                                        .child(Input::new(&self.search).appearance(false)),
                                ),
                        )
                        .when(offline, |d| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.text_tertiary)
                                    .child(tr(cx, K::UniverseOffline)),
                            )
                        })
                        .child(
                            div()
                                .id("universe-list")
                                .h(px(400.))
                                .overflow_y_scroll()
                                .child(body),
                        ),
                )
                .child(sheet_actions([PillButton::secondary(
                    "universe-close",
                    tr(cx, K::Close),
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    if let Some(home) = this.home.upgrade() {
                        home.update(cx, |home, cx| home.close_sheet(window, cx));
                    }
                }))
                .into_any_element()])),
        )
    }
}
