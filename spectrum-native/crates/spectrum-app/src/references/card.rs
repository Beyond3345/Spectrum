//! A draft card's state: its entry type, key and fields as editable boxes, and its locator.

use gpui_kit::{App, AppContext as _, Context, Entity, Window};
use spectrum_i18n::research::Key as R;
use spectrum_i18n::{Locale, Message as _};
use spectrum_references::{
    Draft, Edition, FIELD_HINTS, FIELD_LABELS, ItemResult, Locator, LocatorKind, fields_shown,
    suggest_key,
};
use spectrum_ui::input::InputState;

use super::ReferenceHelper;

pub(crate) struct DraftCard {
    pub result: ItemResult,
    pub kind: String,
    pub key: Entity<InputState>,
    /// Field name and its box, in the card's order.
    pub fields: Vec<(String, Entity<InputState>)>,
    pub locator_kind: Option<LocatorKind>,
    pub locator: Entity<InputState>,
    /// The fields are open for editing.
    pub editing: bool,
    /// A book's editions, for the Edition menu (R8).
    pub editions: Vec<Edition>,
}

/// The card's fields in order: the year (a web page's date), title, authors, then the rest the type shows.
pub(crate) fn card_order(kind: &str, fields: &[(String, String)]) -> Vec<String> {
    let shown = fields_shown(kind, fields);
    let when = if shown.iter().any(|f| f == "date") && !shown.iter().any(|f| f == "year") {
        "date"
    } else {
        "year"
    };
    let mut order: Vec<String> = [when, "title", "author"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    for f in shown {
        if !order.contains(&f) {
            order.push(f);
        }
    }
    order
}

/// A field's label: the known `.bib` fields in the UI's language, the rest by their own names.
pub(crate) fn label_of(name: &str, locale: Locale) -> String {
    let key = match name {
        "author" => R::RefAuthorsLabel,
        "editor" => R::RefFieldEditor,
        "title" => R::RefFieldTitle,
        "journal" => R::RefFieldJournal,
        "booktitle" => R::RefFieldBooktitle,
        "chapter" => R::RefFieldChapter,
        "edition" => R::RefFieldEdition,
        "version" => R::RefFieldVersion,
        "type" => R::RefFieldKind,
        "year" => R::RefFieldYear,
        "date" => R::RefFieldDate,
        "organization" => R::RefFieldOrganisation,
        "volume" => R::RefFieldVolume,
        "number" => R::RefFieldNumber,
        "series" => R::RefFieldSeries,
        "pages" => R::RefFieldPages,
        "publisher" => R::RefFieldPublisher,
        "institution" => R::RefFieldInstitution,
        "school" => R::RefFieldSchool,
        "address" => R::RefFieldPlace,
        "howpublished" => R::RefFieldHowPublished,
        "url" => R::RefFieldUrl,
        "urldate" => R::RefFieldAccessed,
        "note" => R::RefFieldNote,
        // ISBN, DOI, arXiv ID: names in every language
        _ => {
            return FIELD_LABELS
                .iter()
                .find(|(n, _)| *n == name)
                .map_or_else(|| name.to_owned(), |(_, l)| (*l).to_owned());
        }
    };
    key.text(locale).to_owned()
}

fn hint_of(name: &str) -> &'static str {
    FIELD_HINTS
        .iter()
        .find(|(n, _)| *n == name)
        .map_or("", |(_, h)| *h)
}

fn field_box(name: &str, value: &str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    let (hint, value) = (hint_of(name).to_owned(), value.to_owned());
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(hint)
            .default_value(value)
    })
}

impl DraftCard {
    pub fn new(result: ItemResult, window: &mut Window, cx: &mut Context<ReferenceHelper>) -> Self {
        let draft = result.draft.clone().unwrap_or(Draft {
            kind: "article".into(),
            ..Draft::default()
        });
        let suggested = suggest_key(&draft.fields);
        let key_value = draft.key.clone();
        let key = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(suggested)
                .default_value(key_value)
        });
        let mut fields = Vec::new();
        for name in card_order(&draft.kind, &draft.fields) {
            let b = field_box(&name, draft.get(&name), window, cx);
            fields.push((name, b));
        }
        // a field the entry holds that the type doesn't show stays with it
        for (name, value) in &draft.fields {
            if !fields.iter().any(|(n, _)| n == name) {
                let b = field_box(name, value, window, cx);
                fields.push((name.clone(), b));
            }
        }
        let locator = cx.new(|cx| InputState::new(window, cx).placeholder("42"));
        Self {
            kind: draft.kind,
            result,
            key,
            fields,
            locator_kind: None,
            locator,
            editing: false,
            editions: Vec::new(),
        }
    }

    /// The draft as the boxes hold it now (empty fields left out).
    pub fn draft(&self, cx: &App) -> Draft {
        let fields: Vec<(String, String)> = self
            .fields
            .iter()
            .map(|(n, b)| (n.clone(), b.read(cx).value().trim().to_owned()))
            .filter(|(_, v)| !v.is_empty())
            .collect();
        let key = self.key.read(cx).value().trim().to_owned();
        Draft {
            kind: self.kind.clone(),
            key: if key.is_empty() {
                suggest_key(&fields)
            } else {
                key
            },
            fields,
        }
    }

    pub fn locator(&self, cx: &App) -> Option<Locator> {
        let value = self.locator.read(cx).value().trim().to_owned();
        self.locator_kind
            .filter(|_| !value.is_empty())
            .map(|kind| Locator { kind, value })
    }

    /// Another entry type: the fields it shows gain boxes; what was typed stays.
    pub fn set_kind(&mut self, kind: &str, window: &mut Window, cx: &mut Context<ReferenceHelper>) {
        kind.clone_into(&mut self.kind);
        let now = self.draft(cx).fields;
        for name in card_order(kind, &now) {
            if !self.fields.iter().any(|(n, _)| *n == name) {
                let b = field_box(&name, "", window, cx);
                self.fields.push((name, b));
            }
        }
        let order = card_order(kind, &now);
        self.fields
            .sort_by_key(|(n, _)| order.iter().position(|o| o == n).unwrap_or(usize::MAX));
    }

    /// An edition picked from the menu: its year, publisher, place, ISBN and edition fill the boxes.
    pub fn use_edition(
        &mut self,
        e: &Edition,
        window: &mut Window,
        cx: &mut Context<ReferenceHelper>,
    ) {
        let mut now = self.draft(cx);
        self.key.read(cx).value().trim().clone_into(&mut now.key);
        let next = spectrum_references::apply_edition(&now, e);
        for name in ["year", "publisher", "address", "isbn", "edition"] {
            let value = next.get(name).to_owned();
            match self.fields.iter().find(|(n, _)| n == name) {
                Some((_, b)) => b.update(cx, |b, cx| b.set_value(value, window, cx)),
                None if !value.is_empty() => {
                    let b = field_box(name, &value, window, cx);
                    self.fields.push((name.to_owned(), b));
                }
                None => {}
            }
        }
        if !next.key.is_empty() {
            self.key
                .update(cx, |b, cx| b.set_value(next.key.clone(), window, cx));
        }
    }
}
