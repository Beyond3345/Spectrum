//! The composer's words in the UI's language (`spectrum_i18n::diagram` and its submodules).
//!
//! Studios are pure and have no `cx`, so the view records the UI's locale here whenever it is
//! made or drawn, and every label a studio builds reads it: `t(Key::Thing)`, or
//! `tf(Key::Template, &[("name", &value)])`. One UI language serves every window, so one value is
//! enough. Tests that never set it get en-AU.

#![allow(dead_code)] // REMOVE when every part uses these (i18n-diagram merge)

use spectrum_ui::i18n::{Locale, Message, diagram::gallery};
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

static LOCALE: AtomicUsize = AtomicUsize::new(0);

/// Shows every label built from now on in `locale` (the view calls it with `spectrum_ui::locale`).
pub(crate) fn set_locale(locale: Locale) {
    let at = Locale::ALL.iter().position(|l| *l == locale).unwrap_or(0);
    LOCALE.store(at, Ordering::Relaxed);
}

/// The UI's locale, as the view last recorded it.
pub(crate) fn locale() -> Locale {
    Locale::ALL
        .get(LOCALE.load(Ordering::Relaxed))
        .copied()
        .unwrap_or_default()
}

/// `key`'s words in the UI's locale.
pub(crate) fn t<K: Message>(key: K) -> &'static str {
    key.text(locale())
}

/// A template's words in the UI's locale with each `{name}` filled.
pub(crate) fn tf<K: Message>(key: K, args: &[(&str, &dyn Display)]) -> String {
    key.fill(locale(), args)
}

/// Words from the catalogue's JSON (a starter's title, a part's label, a group) in the UI's
/// locale: the `gallery` key whose en-AU words they are; words with no key show as they are.
pub(crate) fn catalogue(en: &str) -> &str {
    // each en-AU text's place in `gallery::Key::ALL`
    static BY_WORDS: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    let keys = gallery::Key::ALL;
    let by_words = BY_WORDS.get_or_init(|| {
        keys.iter()
            .enumerate()
            .map(|(ix, k)| (k.text(Locale::EnAu), ix))
            .collect()
    });
    by_words
        .get(en)
        .and_then(|&ix| keys.get(ix))
        .map_or(en, |k| k.text(locale()))
}
