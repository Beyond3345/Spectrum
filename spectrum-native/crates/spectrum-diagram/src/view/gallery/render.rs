//! How the gallery is drawn: its cards, the symbols a search finds, the views down the side and
//! the new file's name.

use super::{Choice, Gallery, Shown};
use crate::catalogue::{FoundSymbol, Starter, categories, starter};
use crate::format::{DIAGRAM_FOLDER, DiagramLanguage};
use crate::i18n::{catalogue, t, tf};
use crate::view::widgets::{alpha, tag};
use crate::view::{ComposerView, GALLERY_CONTEXT, Screen};
use gpui_kit::{
    AnyElement, ClickEvent, Context, Entity, FontWeight, ImageSource, IntoElement, ParentElement,
    SharedString, Styled, Window, div, img, prelude::*, px,
};
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::i18n::diagram::gallery::Key;
use spectrum_ui::input::{Input, InputState};
use spectrum_ui::{PillButton, SpectrumIcon, icon};

/// A titled group of cards or chips.
fn section(
    theme: &SpectrumTheme,
    label: impl Into<SharedString>,
    body: impl IntoElement,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(7.))
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_secondary)
                .child(label.into()),
        )
        .child(body)
        .into_any_element()
}

impl ComposerView {
    fn card(
        &mut self,
        starter: &'static Starter,
        section: &str,
        selected: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let reason = self.unavailable(starter);
        let hue = starter
            .studio()
            .map_or(theme.text_tertiary, |s| theme.toolbar(s.slot()).text);
        let thumb = self.thumbs.get(
            starter,
            if reason.is_some() {
                theme.text_tertiary
            } else {
                hue
            },
        );
        let choice = Choice {
            starter: starter.id.clone(),
            tool: None,
        };
        let card = div()
            .id(SharedString::from(format!(
                "starter-{section}-{}",
                starter.id
            )))
            .flex()
            .flex_col()
            .gap(px(5.))
            .p(px(8.))
            .rounded(px(12.))
            .border_1()
            .border_color(if selected { hue } else { theme.border })
            .bg(if selected {
                alpha(hue, 0.08)
            } else {
                theme.bg_panel
            })
            .child(
                div()
                    .h(px(58.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.bg_app)
                    .child(img(ImageSource::Image(thumb)).w(px(64.)).h(px(40.))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(catalogue(&starter.title).to_owned()),
                    )
                    .child(tag(theme, starter.language().badge(), false)),
            )
            .child(
                div()
                    .h(px(30.))
                    .overflow_hidden()
                    .text_size(px(11.))
                    .line_height(px(15.))
                    .text_color(theme.text_secondary)
                    .child(
                        reason
                            .unwrap_or_else(|| catalogue(&starter.blurb))
                            .to_owned(),
                    ),
            )
            .child(
                div()
                    .truncate()
                    .font_family(editor_font_family())
                    .text_size(px(10.5))
                    .text_color(theme.text_tertiary)
                    .child(starter.packages().join(", ")),
            );
        if reason.is_some() {
            return card.opacity(0.55).into_any_element();
        }
        card.cursor_pointer()
            .hover(move |s| s.border_color(hue))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.choose(choice.clone(), window, cx);
                // a double-click makes it
                if event.click_count() > 1 {
                    this.create(window, cx);
                }
            }))
            .into_any_element()
    }

    /// The symbols a search found, each opening its starter with that tool in hand.
    fn symbol_chips(
        symbols: &[FoundSymbol],
        chosen: Option<&Choice>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        symbols
            .iter()
            .enumerate()
            .map(|(ix, found)| {
                let selected = chosen.is_some_and(|c| {
                    c.starter == found.starter.id && c.tool.as_ref() == Some(&found.tool)
                });
                let choice = Choice {
                    starter: found.starter.id.clone(),
                    tool: Some(found.tool.clone()),
                };
                let hue = found
                    .starter
                    .studio()
                    .map_or(theme.text_secondary, |s| theme.toolbar(s.slot()).text);
                div()
                    .id(("symbol", ix))
                    .px(px(9.))
                    .py(px(4.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(if selected { hue } else { theme.border })
                    .bg(if selected {
                        alpha(hue, 0.08)
                    } else {
                        theme.bg_panel
                    })
                    .text_size(px(11.5))
                    .cursor_pointer()
                    .child(tf(
                        Key::SymbolIn,
                        &[
                            ("label", &catalogue(&found.label)),
                            ("starter", &catalogue(&found.starter.title)),
                        ],
                    ))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.choose(choice.clone(), window, cx);
                        if event.click_count() > 1 {
                            this.create(window, cx);
                        }
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// The views, down the side.
    fn gallery_nav(
        &self,
        now: Shown,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // the views, down the side; a search lists everything it finds instead
        let mut views: Vec<(Shown, String)> = Vec::new();
        if self.prefs.recent.iter().any(|id| starter(id).is_some()) {
            views.push((Shown::Recent, t(Key::RecentlyUsed).into()));
        }
        views.push((Shown::Standard, t(Key::Standard).into()));
        views.push((Shown::All, t(Key::All).into()));
        views.extend(
            categories()
                .iter()
                .enumerate()
                .map(|(ix, c)| (Shown::Category(ix), catalogue(&c.label).to_owned())),
        );
        div()
            .w(px(150.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(views.into_iter().enumerate().map(|(ix, (shown, label))| {
                let on = now == shown;
                div()
                    .id(("gallery-view", ix))
                    .px(px(9.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .when(on, |d| {
                        d.bg(theme.bg_selected).font_weight(FontWeight::SEMIBOLD)
                    })
                    .text_color(if on { theme.text } else { theme.text_secondary })
                    .hover(|s| s.bg(theme.bg_hover))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Screen::Gallery(gallery) = &mut this.screen {
                            gallery.shown = shown;
                        }
                        this.gallery_follow(window, cx);
                        cx.notify();
                    }))
            }))
    }

    /// The new file's name, what stands in its way, and Create.
    fn gallery_footer(
        &self,
        gallery: &Gallery,
        chosen: Option<&Choice>,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let chosen_starter = chosen.and_then(|c| starter(&c.starter));
        let extension = chosen_starter
            .map_or(DiagramLanguage::Tikz, Starter::language)
            .extension();
        // a starter whose studio isn't here yet still makes its file: it opens as code
        let note = chosen_starter.and_then(|s| {
            let drawing = s.drawing()?;
            let studio = s.studio()?;
            self.options
                .studios
                .for_drawing(&drawing)
                .is_none()
                .then(|| tf(Key::NotBuilt, &[("studio", &studio.name())]))
        });
        let field = |input: &Entity<InputState>| {
            div()
                .rounded(px(8.))
                .border_1()
                .border_color(theme.border_strong)
                .bg(theme.bg_panel)
                .child(Input::new(input).appearance(false))
        };
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .pt(px(10.))
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(t(Key::Name)))
                    .child(
                        div()
                            .text_color(theme.text_tertiary)
                            .child(format!("{DIAGRAM_FOLDER}/")),
                    )
                    .child(field(&gallery.name).w(px(170.)))
                    .child(
                        div()
                            .text_color(theme.text_tertiary)
                            .child(format!(".{extension}")),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(140.))
                    .text_size(px(11.5))
                    .text_color(if gallery.error.is_empty() {
                        theme.text_tertiary
                    } else {
                        theme.red_text()
                    })
                    .child(if gallery.error.is_empty() {
                        note.unwrap_or_default()
                    } else {
                        gallery.error.clone()
                    }),
            )
            .child(
                PillButton::primary("create-diagram", t(Key::Create))
                    .disabled(gallery.busy || chosen.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.create(window, cx))),
            )
    }

    pub(in crate::view) fn gallery(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(listing) = self.listing() else {
            return div().into_any_element();
        };
        let columns: u16 = match f32::from(window.viewport_size().width) {
            w if w >= 1180. => 4,
            w if w >= 940. => 3,
            _ => 2,
        };
        let chosen = listing.chosen.clone();
        let is = |starter: &Starter| {
            chosen
                .as_ref()
                .is_some_and(|c| c.starter == starter.id && c.tool.is_none())
        };
        // each starter is chosen at its first card when a view lists it twice
        let mut marked = false;
        let mut sections: Vec<AnyElement> = Vec::new();
        for section_ in &listing.sections {
            let cards: Vec<AnyElement> = section_
                .starters
                .iter()
                .map(|s| {
                    let selected = !marked && is(s);
                    marked |= selected;
                    self.card(s, &section_.id, selected, theme, cx)
                })
                .collect();
            sections.push(section(
                theme,
                section_.label.clone(),
                div().grid().grid_cols(columns).gap(px(8.)).children(cards),
            ));
        }
        if !listing.symbols.is_empty() {
            let chips = Self::symbol_chips(&listing.symbols, chosen.as_ref(), theme, cx);
            sections.push(section(
                theme,
                t(Key::Symbols),
                div().flex().flex_wrap().gap(px(6.)).children(chips),
            ));
        }
        let Screen::Gallery(gallery) = &self.screen else {
            return div().into_any_element();
        };
        if listing.searching && listing.choices.is_empty() {
            sections.push(
                div()
                    .text_color(theme.text_tertiary)
                    .child(tf(Key::NoMatch, &[("query", &gallery.query)]))
                    .into_any_element(),
            );
        }
        let nav = (!listing.searching).then(|| self.gallery_nav(gallery.shown, theme, cx));
        let footer = self.gallery_footer(gallery, chosen.as_ref(), theme, cx);

        div()
            .id("composer-gallery")
            .key_context(GALLERY_CONTEXT)
            .on_action(cx.listener(Self::on_next_starter))
            .on_action(cx.listener(Self::on_previous_starter))
            .on_action(cx.listener(Self::on_create))
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(18.))
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .child(t(Key::DrawADiagram)),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .pl(px(9.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.border_strong)
                    .bg(theme.bg_panel)
                    .child(icon(SpectrumIcon::Search, 13., theme.text_tertiary))
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&gallery.search).appearance(false)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(14.))
                    .children(nav)
                    .child(
                        div()
                            .id("gallery-cards")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(14.))
                            .pr(px(4.))
                            .children(sections),
                    ),
            )
            .child(footer)
            .into_any_element()
    }
}
