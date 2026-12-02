//! The language the libraries word their notices and user-facing errors in: the UI's, which the app
//! sets with [`set_notice_locale`] (as `net` keeps the proxy), so an error put into words deep in a
//! lookup or a background task reads like the window it lands in. Log lines and developer errors stay
//! in English.

use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering};

pub use spectrum_i18n::notices;
use spectrum_i18n::{Locale, Message};

/// An index into `Locale::ALL`.
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Words later notices in `locale` (the UI calls this when its language changes).
pub fn set_notice_locale(locale: Locale) {
    let index = Locale::ALL.iter().position(|l| *l == locale).unwrap_or(0);
    CURRENT.store(index, Ordering::Relaxed);
}

/// The locale notices are worded in (en-AU until [`set_notice_locale`]).
pub fn notice_locale() -> Locale {
    Locale::ALL
        .get(CURRENT.load(Ordering::Relaxed))
        .copied()
        .unwrap_or_default()
}

/// `key`'s words in the notice locale: `notice_text(notices::Key::NoHomeFolder)`.
pub fn notice_text<K: Message>(key: K) -> &'static str {
    key.text(notice_locale())
}

/// A template's words in the notice locale with each `{name}` filled:
/// `notice_fill(notices::Key::Couldnt, &[("path", &path.display())])`.
pub fn notice_fill<K: Message>(key: K, args: &[(&str, &dyn Display)]) -> String {
    key.fill(notice_locale(), args)
}
