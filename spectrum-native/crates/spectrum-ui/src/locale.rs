//! The UI's language: the active [`Locale`], a GPUI global every UI crate reads through [`locale`]
//! and [`tr`], and [`set_locale`], which shows every window in another one without a restart.

use gpui_kit::{App, Global};
use spectrum_i18n::{Locale, Message};
use spectrum_theme::SpectrumTheme;
use std::fmt::Display;

struct ActiveLocale(Locale);

impl Global for ActiveLocale {}

/// The locale the UI is shown in (en-AU until [`set_locale`]).
pub fn locale(cx: &App) -> Locale {
    cx.try_global::<ActiveLocale>()
        .map_or(Locale::EnAu, |active| active.0)
}

/// `key`'s words in the UI's locale: `tr(cx, ui::Key::Cancel)`.
pub fn tr<K: Message>(cx: &App, key: K) -> &'static str {
    key.text(locale(cx))
}

/// A template's words in the UI's locale with each `{name}` filled:
/// `tr_fill(cx, shell::Key::BackTo, &[("name", &folder)])`.
pub fn tr_fill<K: Message>(cx: &App, key: K, args: &[(&str, &dyn Display)]) -> String {
    key.fill(locale(cx), args)
}

/// Shows the UI in `locale`: the global, the UI font ([`SpectrumTheme::set_locale`]), the kit's own
/// words (its input menus and dialogs) and every window redrawn. False when it was already shown.
/// Call after the theme is applied.
pub fn set_locale(locale: Locale, cx: &mut App) -> bool {
    if cx.try_global::<ActiveLocale>().map(|active| active.0) == Some(locale) {
        return false;
    }
    cx.set_global(ActiveLocale(locale));
    // the libraries' notices and errors
    spectrum_core::set_notice_locale(locale);
    // the kit falls back from a tag it hasn't (en-AU) to its English
    gpui_kit::component::set_locale(locale.tag());
    if cx.has_global::<SpectrumTheme>() {
        SpectrumTheme::set_locale(locale, cx);
    }
    cx.refresh_windows();
    true
}
