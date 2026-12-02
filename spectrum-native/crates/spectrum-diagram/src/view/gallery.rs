//! The gallery a new diagram starts from (2.8's chooser, in the plan's design language): search,
//! the views (Recently used, Standard, All and the five categories), the starters as cards with
//! their line drawings, the symbols a search finds, and the new file's name.

mod render;

use super::{ComposerEvent, ComposerView, CreateDiagram, NextStarter, PreviousStarter, Screen};
use crate::catalogue::{
    self, Found, FoundSymbol, Section, Starter, View, categories, free_name, name_ok,
    new_file_text, path_for, sections_for, standard, starter, used_now,
};
use crate::files;
use crate::format::DiagramLanguage;
use crate::i18n::{t, tf};
use crate::studio::CodeContext;
use gpui_kit::{AppContext as _, Context, Entity, Subscription, Task, Window};
use spectrum_ui::i18n::diagram::gallery::Key;
use spectrum_ui::input::{InputEvent, InputState};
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
    tasks: Vec<Task<()>>,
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
            cx.new(|cx| InputState::new(window, cx).placeholder(t(Key::SearchPlaceholder)));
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
            tasks: vec![task],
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
            .then_some(t(Key::NeedsTypst))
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
                t(Key::Diagrams),
                fit_first(found.starters.clone()),
            )],
            (None, Shown::Recent) => vec![section("recent", t(Key::RecentlyUsed), recent)],
            (None, Shown::Standard) => {
                vec![section("standard", t(Key::Standard), fit_first(standard()))]
            }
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
            t(Key::NameHelp).clone_into(&mut gallery.error);
            cx.notify();
            return;
        }
        let Some(text) = text else {
            t(Key::StarterUnreadable).clone_into(&mut gallery.error);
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
                        gallery.error = tf(Key::AlreadyExists, &[("rel", &rel)]);
                    }
                    Err(why) => gallery.error = why,
                }
                cx.notify();
            });
        });
        if let Screen::Gallery(gallery) = &mut self.screen {
            gallery.tasks.push(task);
        }
        cx.notify();
    }
}
