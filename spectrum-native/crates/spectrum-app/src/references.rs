//! The Reference Helper (Blueprint 6B; 2.8's References mode and `ReferenceDraftCard.tsx`), separate from
//! Research and sharing the Assistant's place: a DOI, arXiv ID, link, ISBN, title, formatted citation, BibTeX
//! or RIS pasted and looked up (the quick `references` model splits free text), each new one a draft card with
//! its entry type, fields, key, locator and BibLaTeX (default) / BibTeX format, checked against the project's
//! `.bib`, then Add (& `\cite`). The Citation Standard menu rewrites the main document's bibliography setup.

mod card;
#[cfg(test)]
mod tests;
mod view;

use std::collections::HashSet;
use std::path::PathBuf;

use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle,
    Subscription, Window,
};
use spectrum_core::AppPaths;
use spectrum_i18n::research::Key as R;
use spectrum_references::{
    BibSetup, CitationStandard, DocLanguage, Draft, ItemResult, Locator, Resolved, Status, Style,
    commit_reference, detect_setup, new_entry, resolve_references, switch_standard,
};
use spectrum_ui::input::{InputEvent, TextareaState};
use spectrum_ui::{tr, tr_fill};

pub(crate) use card::DraftCard;

use crate::research::services;
use crate::runtime::spawn_tokio;

pub enum ReferencesEvent {
    /// Cite these keys at the cursor (with the locator on the last).
    Cite {
        keys: Vec<String>,
        locator: Option<Locator>,
    },
    /// Entries went into the `.bib` (the Zotero collection follows).
    BibWritten {
        added: Vec<String>,
    },
    /// Rewrite the main document's bibliography setup for this standard, with biblatex or natbib.
    SwitchStandard {
        standard: CitationStandard,
        biblatex: bool,
    },
    /// Research's Find citations for selection.
    FindCitations,
    /// The Assistant tag: show the Assistant in this place.
    ShowAssistant,
    Close,
}

/// What a standard change does to the main document, as −/+ lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StandardChange {
    /// What a change would do (ON STANDARD CHANGE), rather than what the last one did.
    pub preview: bool,
    /// The standard it changes from; `None` is the document's own style.
    pub from: Option<CitationStandard>,
    pub to: CitationStandard,
    pub removed: Vec<String>,
    pub added: Vec<String>,
}

/// The lines `new` lacks and the lines it gains, in order (blank lines left out).
pub(crate) fn changed_lines(old: &str, new: &str) -> (Vec<String>, Vec<String>) {
    let lacking = |from: &str, other: &str| {
        let has: HashSet<&str> = other.lines().collect();
        from.lines()
            .filter(|l| !l.trim().is_empty() && !has.contains(l))
            .map(str::to_owned)
            .collect()
    };
    (lacking(old, new), lacking(new, old))
}

// independent switches of the panel, not a state machine
#[allow(clippy::struct_excessive_bools)]
pub struct ReferenceHelper {
    focus_handle: FocusHandle,
    root: PathBuf,
    paths: Option<AppPaths>,
    input: Entity<TextareaState>,
    pub(crate) busy: bool,
    pub(crate) status: String,
    pub(crate) cards: Vec<DraftCard>,
    /// Results that aren't drafts: added, already in the `.bib`, to choose, not found.
    pub(crate) others: Vec<ItemResult>,
    pub(crate) bib_file: String,
    bib_included: bool,
    /// The project's keys, lower case.
    keys: Vec<String>,
    /// How the cards write entries: BibLaTeX (Biber) unless the project or the user says BibTeX.
    pub(crate) biblatex: bool,
    legacy_urls: bool,
    /// The main document's setup, as the workspace last read it.
    pub(crate) setup: BibSetup,
    pub(crate) model: String,
    pub(crate) auto_cite: bool,
    /// The Citation Standard list is open.
    pub(crate) standard_open: bool,
    /// ON STANDARD CHANGE: the lines a change takes out and puts in.
    pub(crate) change: Option<StandardChange>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ReferencesEvent> for ReferenceHelper {}

impl Focusable for ReferenceHelper {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ReferenceHelper {
    pub fn new(
        root: PathBuf,
        paths: Option<AppPaths>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 5)
                .submit_on_enter(true)
                .placeholder(tr(cx, R::RefInputPlaceholder))
        });
        let subscriptions =
            vec![
                cx.subscribe_in(&input, window, |this, _, e: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { shift: false, .. } = e {
                        this.resolve(window, cx);
                    }
                }),
            ];
        let mut this = Self {
            focus_handle: cx.focus_handle(),
            root,
            paths,
            input,
            busy: false,
            status: String::new(),
            cards: Vec::new(),
            others: Vec::new(),
            bib_file: String::new(),
            bib_included: true,
            keys: Vec::new(),
            biblatex: true,
            legacy_urls: false,
            setup: BibSetup::default(),
            model: String::new(),
            auto_cite: true,
            standard_open: false,
            change: None,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        this.read_settings(cx);
        this
    }

    /// The quick model's name and the Insert `\cite` setting.
    fn read_settings(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let loaded = services::load(paths.as_ref());
                    let model = loaded.model.map(|m| m.config.model).unwrap_or_default();
                    (model, loaded.settings.auto_insert_cite)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                (this.model, this.auto_cite) = read;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn focus_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |i, cx| i.focus(window, cx));
    }

    pub fn scroll_to_top(&self, cx: &mut Context<Self>) {
        self.scroll
            .set_offset(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.)));
        cx.notify();
    }

    /// Scrolls to the foot (the last draft card).
    pub fn scroll_to_end(&self, cx: &mut Context<Self>) {
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    /// Opens or closes the Citation Standard list.
    pub fn set_standard_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.standard_open = open;
        cx.notify();
    }

    /// Shows a lookup's drafts and results as a paste would (for a test, or a lookup made elsewhere).
    pub fn show_resolved(
        &mut self,
        resolved: Resolved,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.take(resolved, window, cx);
    }

    /// The main document as it is: its setup, and what changing its standard would do (APA 7 → IEEE, or
    /// IEEE → APA 7 for a document already on IEEE), shown before any change is made. `outside`: the files the
    /// document reads (`setup_files`).
    pub fn set_document(
        &mut self,
        text: &str,
        language: DocLanguage,
        outside: &[(String, String)],
        cx: &mut Context<Self>,
    ) {
        let setup = detect_setup(text, language);
        let from = setup.standard.unwrap_or_default();
        let to = if from == CitationStandard::Ieee {
            CitationStandard::Apa7
        } else {
            CitationStandard::Ieee
        };
        let biblatex = setup.biblatex.unwrap_or(self.biblatex);
        if self.change.as_ref().is_none_or(|c| c.preview) {
            self.change = switch_standard(text, language, to, biblatex, &[], outside)
                .ok()
                .map(|done| {
                    let (removed, added) = changed_lines(text, &done.text);
                    StandardChange {
                        preview: true,
                        from: Some(from),
                        to,
                        removed,
                        added,
                    }
                });
        }
        self.set_setup(setup, cx);
    }

    /// A change just made: its −/+ lines replace the preview.
    pub fn note_switch(
        &mut self,
        old: &str,
        new: &str,
        from: Option<CitationStandard>,
        to: CitationStandard,
        cx: &mut Context<Self>,
    ) {
        let (removed, added) = changed_lines(old, new);
        self.change = Some(StandardChange {
            preview: false,
            from,
            to,
            removed,
            added,
        });
        cx.notify();
    }

    /// The main document's bibliography setup; the cards follow its biblatex or BibTeX.
    pub fn set_setup(&mut self, setup: BibSetup, cx: &mut Context<Self>) {
        if let Some(b) = setup.biblatex {
            self.biblatex = b;
        }
        self.setup = setup;
        cx.notify();
    }

    pub(crate) fn style(&self) -> Style {
        Style {
            biblatex: self.biblatex,
            legacy_urls: self.legacy_urls && !self.biblatex,
        }
    }

    pub(crate) fn taken(&self) -> HashSet<String> {
        self.keys.iter().cloned().collect()
    }

    fn set_auto_cite(&mut self, on: bool, cx: &mut Context<Self>) {
        self.auto_cite = on;
        if let Some(paths) = self.paths.clone() {
            crate::saving::save_or_say(cx, move || {
                spectrum_core::settings::update_app_settings(&paths.settings_file(), |s| {
                    s.auto_insert_cite = on;
                })
                .map_err(|e| e.notice())
            });
        }
        cx.notify();
    }

    /// What a lookup gave: drafts become cards; the rest are listed.
    fn take(&mut self, resolved: Resolved, window: &mut Window, cx: &mut Context<Self>) {
        self.bib_file.clone_from(&resolved.bib_file);
        self.bib_included = resolved.bib_included;
        self.keys.clone_from(&resolved.keys);
        self.legacy_urls = resolved.style.legacy_urls;
        if self.setup.biblatex.is_none() {
            self.biblatex = resolved.style.biblatex;
        }
        let added = resolved.added();
        if !added.is_empty() {
            cx.emit(ReferencesEvent::BibWritten { added });
        }
        for r in resolved.results {
            if r.status == Status::Draft {
                if !r.work.is_empty() {
                    self.load_editions(&r, cx);
                }
                self.cards.push(DraftCard::new(r, window, cx));
            } else {
                self.others.push(r);
            }
        }
        cx.notify();
    }

    /// A book's editions (Open Library's work, Google Books' for its title and author), for its card's menu.
    fn load_editions(&self, r: &ItemResult, cx: &mut Context<Self>) {
        let draft = r.draft.clone().unwrap_or_default();
        let (work, of) = (r.work.clone(), r.work.clone());
        let title = draft.get("title").to_owned();
        let author = draft
            .get("author")
            .split(" and ")
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned();
        let paths = self.paths.clone();
        cx.spawn(async move |this, cx| {
            let found = spawn_tokio(async move {
                let loaded = tokio::task::spawn_blocking(move || services::load(paths.as_ref()))
                    .await
                    .ok()?;
                loaded
                    .resolver
                    .book_editions(&work, &title, &author)
                    .await
                    .ok()
            })
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                for card in this.cards.iter_mut().filter(|c| c.result.work == of) {
                    card.editions.clone_from(&found);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Looks up what's pasted; every new reference comes back as a draft to check.
    pub fn resolve(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().trim().to_owned();
        if text.is_empty() || self.busy {
            return;
        }
        self.busy = true;
        self.status = tr(cx, R::RefLookingUp).into();
        // cards being edited and questions not answered yet stay
        self.others.retain(|r| r.status == Status::Choose);
        cx.notify();
        let sent = text.clone();
        let (root, paths) = (self.root.clone(), self.paths.clone());
        cx.spawn_in(window, async move |this, cx| {
            let out = spawn_tokio(async move {
                let loaded = tokio::task::spawn_blocking(move || services::load(paths.as_ref()))
                    .await
                    .map_err(|e| e.to_string())?;
                resolve_references(
                    &loaded.resolver,
                    &root,
                    &text,
                    "",
                    loaded.model.as_ref(),
                    true,
                )
                .await
                .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update_in(cx, |this, window, cx| {
                this.resolved(&sent, out, window, cx);
            });
        })
        .detach();
    }

    /// The lookup of `sent` is back. What was typed in the box since stays.
    fn resolved(
        &mut self,
        sent: &str,
        out: Result<Resolved, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        match out {
            Ok(resolved) => {
                self.status.clear();
                if self.input.read(cx).value().trim() == sent {
                    self.input.update(cx, |i, cx| i.set_value("", window, cx));
                }
                self.take(resolved, window, cx);
            }
            Err(e) => self.status = e,
        }
        cx.notify();
    }

    /// A candidate picked from the title search of `input`, looked up as a draft.
    fn choose(
        &mut self,
        input: String,
        candidate: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        cx.notify();
        let (root, paths) = (self.root.clone(), self.paths.clone());
        cx.spawn_in(window, async move |this, cx| {
            let out = spawn_tokio(async move {
                let loaded = tokio::task::spawn_blocking(move || services::load(paths.as_ref()))
                    .await
                    .map_err(|e| e.to_string())?;
                spectrum_references::add_reference(&loaded.resolver, &root, &candidate, "", true)
                    .await
                    .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let _ = this.update_in(cx, |this, window, cx| {
                this.chosen(&input, out, window, cx);
            });
        })
        .detach();
    }

    /// The candidate picked for `input` is looked up: only that question is answered.
    fn chosen(
        &mut self,
        input: &str,
        out: Result<Resolved, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        match out {
            Ok(resolved) => {
                self.others
                    .retain(|r| r.status != Status::Choose || r.input != input);
                self.take(resolved, window, cx);
            }
            Err(e) => self.status = e,
        }
        cx.notify();
    }

    /// A blank card for an entry typed by hand.
    fn new_by_hand(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_of_kind("article", window, cx);
    }

    /// A blank card of an entry type (Try input's `@manual`).
    pub(crate) fn new_of_kind(
        &mut self,
        kind: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let made = cx
                .background_executor()
                .spawn(async move {
                    new_entry(&root, "").map(|mut r| {
                        for item in &mut r.results {
                            if let Some(draft) = &mut item.draft {
                                draft.kind = kind.into();
                            }
                        }
                        r
                    })
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match made {
                Ok(resolved) => this.take(resolved, window, cx),
                Err(e) => {
                    this.status = e.to_string();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Writes card `ix` into the `.bib` in the card's format; `cite` cites it at the cursor after.
    fn add(&mut self, ix: usize, cite: bool, cx: &mut Context<Self>) {
        let Some(card) = self.cards.get(ix) else {
            return;
        };
        let draft: Draft = card.draft(cx);
        let (locator, id) = (card.locator(cx), card.key.entity_id());
        let input = card.result.input.clone();
        let (root, bib, style) = (self.root.clone(), self.bib_file.clone(), self.style());
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let out = spawn_tokio(async move {
                commit_reference(&root, &draft, &bib, &input, Some(style)).await
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match out {
                    Ok(resolved) => {
                        let r = resolved.results.first();
                        let key = r.map(|r| r.key.clone()).unwrap_or_default();
                        let added = resolved.added();
                        match r.map(|r| r.status) {
                            Some(Status::Added | Status::Duplicate) if !key.is_empty() => {
                                this.status = if added.is_empty() {
                                    tr_fill(
                                        cx,
                                        R::RefAlreadyHas,
                                        &[("file", &resolved.bib_file), ("key", &key)],
                                    )
                                } else if resolved.bib_included {
                                    tr_fill(
                                        cx,
                                        R::ResearchAddedTo,
                                        &[("keys", &key), ("file", &resolved.bib_file)],
                                    )
                                } else {
                                    tr_fill(
                                        cx,
                                        R::RefAddedNotIncluded,
                                        &[("key", &key), ("file", &resolved.bib_file)],
                                    )
                                };
                                // by the card itself: others may have come or gone meanwhile
                                this.cards.retain(|c| c.key.entity_id() != id);
                                this.keys.push(key.to_lowercase());
                                if !added.is_empty() {
                                    cx.emit(ReferencesEvent::BibWritten { added });
                                }
                                if cite {
                                    cx.emit(ReferencesEvent::Cite {
                                        keys: vec![key],
                                        locator,
                                    });
                                }
                            }
                            _ => this.status = r.map(|r| r.message.clone()).unwrap_or_default(),
                        }
                    }
                    Err(e) => this.status = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn switch(&mut self, standard: CitationStandard, cx: &mut Context<Self>) {
        cx.emit(ReferencesEvent::SwitchStandard {
            standard,
            biblatex: self.biblatex,
        });
    }

    fn set_biblatex(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.biblatex == on {
            return;
        }
        self.biblatex = on;
        // a document already set up follows the format (BibLaTeX ↔ BibTeX), keeping its standard
        if self.setup.biblatex.is_some() {
            let standard = self.setup.standard.unwrap_or_default();
            cx.emit(ReferencesEvent::SwitchStandard {
                standard,
                biblatex: on,
            });
        }
        cx.notify();
    }
}
