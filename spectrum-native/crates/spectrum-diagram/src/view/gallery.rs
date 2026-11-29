//! The gallery a new diagram starts from (2.8's chooser, in the plan's design language): search,
//! the views (Recently used, Standard, All and the five categories), the starters as cards with
//! their line drawings, the symbols a search finds, and the new file's name.

use super::widgets::{alpha, tag};
use super::{
    ComposerEvent, ComposerView, CreateDiagram, GALLERY_CONTEXT, NextStarter, PreviousStarter,
    Screen,
};
use crate::catalogue::{
    self, Found, FoundSymbol, NAME_HELP, Section, Starter, View, categories, free_name, name_ok,
    new_file_text, path_for, sections_for, standard, starter, used_now,
};
use crate::files;
use crate::format::{DIAGRAM_FOLDER, DiagramLanguage};
use crate::studio::CodeContext;
use gpui_kit::{
    AnyElement, AppContext as _, ClickEvent, Context, Entity, FontWeight, ImageSource, IntoElement,
    ParentElement, SharedString, Styled, Subscription, Task, Window, div, img, prelude::*, px,
};
use spectrum_theme::{SpectrumTheme, editor_font_family};
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{PillButton, SpectrumIcon, icon};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    Recent,
    Standard,
    All,
    Category(usize),
}

/// A starter, and the tool its drawing opens with when it was found through one of its symbols.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub starter: String,
    pub tool: Option<String>,
}

pub(crate) struct Gallery {
    pub shown: Shown,
    pub search: Entity<InputState>,
    /// What's typed in the search field, trimmed.
    pub query: String,
    pub name: Entity<InputState>,
    /// The name was typed: it stays when another starter is chosen.
    pub typed: bool,
    pub choice: Option<Choice>,
    /// The names taken in the diagrams folder; `None` until they are read.
    pub taken: Option<HashSet<String>>,
    pub error: String,
    pub busy: bool,
    _subscriptions: Vec<Subscription>,
    _tasks: Vec<Task<()>>,
}

/// What the gallery lists now, worked out once a frame.
struct Listing {
    sections: Vec<Section>,
    symbols: Vec<FoundSymbol>,
    searching: bool,
    /// Every card and symbol in the order shown, for the arrow keys.
    choices: Vec<Choice>,
    chosen: Option<Choice>,
}

impl Gallery {
    pub fn new(view: &ComposerView, window: &mut Window, cx: &mut Context<ComposerView>) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search diagrams and symbols"));
        let name = cx.new(|cx| InputState::new(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(
                &search,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let query = input.read(cx).value().trim().to_owned();
                        if let Screen::Gallery(gallery) = &mut this.screen {
                            gallery.query = query;
                        }
                        this.gallery_follow(window, cx);
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.create(window, cx),
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &name,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        // set from here (a free name offered) isn't typing
                        let value = input.read(cx).value().to_string();
                        if let Screen::Gallery(gallery) = &mut this.screen {
                            if gallery.offered().as_deref() != Some(value.as_str()) {
                                gallery.typed = true;
                            }
                            gallery.error.clear();
                        }
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.create(window, cx),
                    _ => {}
                },
            ),
        ];
        let recent = view.prefs.recent.iter().find_map(|id| starter(id));
        // what the open document can take comes first: a Typst document's own diagrams
        let first = if view.options.typst_document {
            starter("flowchart-typst")
        } else {
            recent.or_else(|| starter("circuit"))
        };
        let root = view.options.root.clone();
        let reading = cx.background_spawn(async move { files::taken_names(&root) });
        let task = cx.spawn_in(window, async move |this, cx| {
            let taken = reading.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Screen::Gallery(gallery) = &mut this.screen {
                    gallery.taken = Some(taken);
                }
                this.gallery_follow(window, cx);
                cx.notify();
            });
        });
        search.update(cx, |state, cx| state.focus(window, cx));
        Self {
            shown: if recent.is_some() {
                Shown::Recent
            } else {
                Shown::All
            },
            search,
            query: String::new(),
            name,
            typed: false,
            choice: first.map(|s| Choice {
                starter: s.id.clone(),
                tool: None,
            }),
            taken: None,
            error: String::new(),
            busy: false,
            _subscriptions: subscriptions,
            _tasks: vec![task],
        }
    }

    /// The free name offered for the chosen starter, once the folder has been read.
    fn offered(&self) -> Option<String> {
        let base = self
            .choice
            .as_ref()
            .and_then(|c| starter(&c.starter))
            .map_or("diagram", |s| s.file.as_str());
        Some(free_name(base, self.taken.as_ref()?))
    }
}

impl ComposerView {
    fn unavailable(&self, starter: &Starter) -> Option<&'static str> {
        (starter.language() == DiagramLanguage::Typst && !self.options.typst_built_in)
            .then_some("Needs Spectrum’s built-in Typst")
    }

    fn listing(&self) -> Option<Listing> {
        let Screen::Gallery(gallery) = &self.screen else {
            return None;
        };
        let typst = self.options.typst_document;
        let fit_first = |mut list: Vec<&'static Starter>| {
            list.sort_by_key(|s| (s.language() == DiagramLanguage::Typst) != typst);
            list
        };
        let query = gallery.query.clone();
        let found: Option<Found> =
            (!query.is_empty()).then(|| catalogue::search(&query, &self.prefs.styles_off));
        let section = |id: &str, label: &str, starters: Vec<&'static Starter>| Section {
            id: id.to_owned(),
            label: label.to_owned(),
            starters,
        };
        let recent: Vec<&'static Starter> = self
            .prefs
            .recent
            .iter()
            .filter_map(|id| starter(id))
            .collect();
        let sections = match (&found, gallery.shown) {
            (Some(found), _) if found.starters.is_empty() => Vec::new(),
            (Some(found), _) => vec![section(
                "found",
                "Diagrams",
                fit_first(found.starters.clone()),
            )],
            (None, Shown::Recent) => vec![section("recent", "Recently used", recent)],
            (None, Shown::Standard) => vec![section("standard", "Standard", fit_first(standard()))],
            (None, shown) => {
                let view = match shown {
                    Shown::Category(ix) => categories()
                        .get(ix)
                        .map_or(View::All, |c| View::Category(&c.id)),
                    _ => View::All,
                };
                sections_for(view)
                    .into_iter()
                    .map(|s| Section {
                        starters: fit_first(s.starters),
                        ..s
                    })
                    .collect()
            }
        };
        let symbols = found.map(|f| f.symbols).unwrap_or_default();
        let choices: Vec<Choice> = sections
            .iter()
            .flat_map(|s| &s.starters)
            .map(|s| (*s, None))
            .chain(symbols.iter().map(|s| (s.starter, Some(s.tool.clone()))))
            .filter(|(s, _)| self.unavailable(s).is_none())
            .map(|(s, tool)| Choice {
                starter: s.id.clone(),
                tool,
            })
            .collect();
        // the choice stays while it's shown; a search picks its first match
        let chosen = gallery
            .choice
            .clone()
            .filter(|c| choices.contains(c))
            .or_else(|| {
                (!query.is_empty())
                    .then(|| choices.first().cloned())
                    .flatten()
            });
        Some(Listing {
            sections,
            symbols,
            searching: !query.is_empty(),
            choices,
            chosen,
        })
    }

    /// The name field follows the choice until a name is typed.
    fn gallery_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.listing().and_then(|l| l.chosen);
        let Screen::Gallery(gallery) = &mut self.screen else {
            return;
        };
        if chosen.is_some() {
            gallery.choice = chosen;
        }
        if gallery.typed {
            return;
        }
        if let Some(name) = gallery.offered() {
            let input = gallery.name.clone();
            if input.read(cx).value().as_ref() != name {
                input.update(cx, |state, cx| state.set_value(name, window, cx));
            }
        }
    }

    fn choose(&mut self, choice: Choice, window: &mut Window, cx: &mut Context<Self>) {
        if let Screen::Gallery(gallery) = &mut self.screen {
            gallery.choice = Some(choice);
            gallery.error.clear();
        }
        self.gallery_follow(window, cx);
        cx.notify();
    }

    fn step_choice(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(listing) = self.listing() else {
            return;
        };
        if listing.choices.is_empty() {
            return;
        }
        let at = listing
            .chosen
            .and_then(|c| listing.choices.iter().position(|x| *x == c))
            .unwrap_or(0);
        let to = at.saturating_add_signed(by).min(listing.choices.len() - 1);
        self.choose(listing.choices[to].clone(), window, cx);
    }

    pub(super) fn on_next_starter(
        &mut self,
        _: &NextStarter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_choice(1, window, cx);
    }

    pub(super) fn on_previous_starter(
        &mut self,
        _: &PreviousStarter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_choice(-1, window, cx);
    }

    pub(super) fn on_create(
        &mut self,
        _: &CreateDiagram,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.create(window, cx);
    }

    /// Makes the chosen starter's file under the name given, never over one that is there, and
    /// opens it.
    pub(super) fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(choice) = self.listing().and_then(|l| l.chosen) else {
            return;
        };
        let Some(starter) = starter(&choice.starter) else {
            return;
        };
        let context = CodeContext {
            typst_version: self.options.typst_version.clone(),
        };
        let text = new_file_text(
            starter,
            &self.prefs.defaults,
            &self.options.studios,
            &context,
        );
        let root = self.options.root.clone();
        let Screen::Gallery(gallery) = &mut self.screen else {
            return;
        };
        if gallery.busy {
            return;
        }
        let name = gallery.name.read(cx).value().trim().to_owned();
        if !name_ok(&name) {
            gallery.error = NAME_HELP.to_owned();
            cx.notify();
            return;
        }
        let Some(text) = text else {
            gallery.error = "This starter’s drawing couldn’t be read.".to_owned();
            cx.notify();
            return;
        };
        let rel = path_for(starter, &name);
        gallery.busy = true;
        gallery.error.clear();
        let making = {
            let rel = rel.clone();
            cx.background_spawn(async move { files::create(&root, &rel, &text) })
        };
        let id = starter.id.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            let made = making.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Screen::Gallery(gallery) = &mut this.screen else {
                    return;
                };
                gallery.busy = false;
                match made {
                    Ok(true) => {
                        let recent = used_now(&this.prefs.recent, &id);
                        this.change_prefs(|p| p.recent = recent, cx);
                        this.first_tool = choice.tool;
                        cx.emit(ComposerEvent::Saved(rel.clone()));
                        this.open(rel, window, cx);
                    }
                    Ok(false) => {
                        gallery.error = format!("There’s already a {rel}. Choose another name.")
                    }
                    Err(why) => gallery.error = why,
                }
                cx.notify();
            });
        });
        if let Screen::Gallery(gallery) = &mut self.screen {
            gallery._tasks.push(task);
        }
        cx.notify();
    }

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
                            .child(starter.title.clone()),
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
                    .child(reason.map_or_else(|| starter.blurb.clone(), str::to_owned)),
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

    pub(super) fn gallery(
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
        let is = |starter: &Starter, tool: Option<&String>| {
            chosen
                .as_ref()
                .is_some_and(|c| c.starter == starter.id && c.tool.as_ref() == tool)
        };
        // each starter is chosen at its first card when a view lists it twice
        let mut marked = false;
        let mut sections: Vec<AnyElement> = Vec::new();
        for section in &listing.sections {
            let cards: Vec<AnyElement> = section
                .starters
                .iter()
                .map(|s| {
                    let selected = !marked && is(s, None);
                    marked |= selected;
                    self.card(s, &section.id, selected, theme, cx)
                })
                .collect();
            sections.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(7.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_secondary)
                            .child(section.label.clone()),
                    )
                    .child(div().grid().grid_cols(columns).gap(px(8.)).children(cards))
                    .into_any_element(),
            );
        }
        if !listing.symbols.is_empty() {
            let chips: Vec<AnyElement> = listing
                .symbols
                .iter()
                .enumerate()
                .map(|(ix, found)| {
                    let selected = is(found.starter, Some(&found.tool));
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
                        .child(format!("{}, in {}", found.label, found.starter.title))
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            this.choose(choice.clone(), window, cx);
                            if event.click_count() > 1 {
                                this.create(window, cx);
                            }
                        }))
                        .into_any_element()
                })
                .collect();
            sections.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(7.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_secondary)
                            .child("Symbols"),
                    )
                    .child(div().flex().flex_wrap().gap(px(6.)).children(chips))
                    .into_any_element(),
            );
        }
        let Screen::Gallery(gallery) = &self.screen else {
            return div().into_any_element();
        };
        if listing.searching && listing.choices.is_empty() {
            sections.push(
                div()
                    .text_color(theme.text_tertiary)
                    .child(format!("No diagram or symbol matches “{}”", gallery.query))
                    .into_any_element(),
            );
        }

        // the views, down the side; a search lists everything it finds instead
        let mut views: Vec<(Shown, String)> = Vec::new();
        if self.prefs.recent.iter().any(|id| starter(id).is_some()) {
            views.push((Shown::Recent, "Recently used".into()));
        }
        views.push((Shown::Standard, "Standard".into()));
        views.push((Shown::All, "All".into()));
        views.extend(
            categories()
                .iter()
                .enumerate()
                .map(|(ix, c)| (Shown::Category(ix), c.label.clone())),
        );
        let nav = (!listing.searching).then(|| {
            div()
                .w(px(150.))
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(2.))
                .children(views.into_iter().enumerate().map(|(ix, (shown, label))| {
                    let on = gallery.shown == shown;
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
        });

        let chosen_starter = chosen.as_ref().and_then(|c| starter(&c.starter));
        let extension = chosen_starter
            .map_or(DiagramLanguage::Tikz, Starter::language)
            .extension();
        // a starter whose studio isn't here yet still makes its file: it opens as code
        let note = chosen_starter.and_then(|s| {
            let drawing = s.drawing()?;
            let studio = s.studio()?;
            self.options.studios.for_drawing(&drawing).is_none().then(|| {
                format!("{} isn’t in this build yet: this starter opens as code, ready to compile and insert.", studio.name())
            })
        });
        let field = |input: &Entity<InputState>| {
            div()
                .rounded(px(8.))
                .border_1()
                .border_color(theme.border_strong)
                .bg(theme.bg_panel)
                .child(Input::new(input).appearance(false))
        };
        let footer = div()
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
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Name"))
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
                        theme.red
                    })
                    .child(if gallery.error.is_empty() {
                        note.unwrap_or_default()
                    } else {
                        gallery.error.clone()
                    }),
            )
            .child(
                PillButton::primary("create-diagram", "Create")
                    .disabled(gallery.busy || chosen.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.create(window, cx))),
            );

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
                    .child("Draw a diagram"),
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
