//! The UI's language from Settings' `uiLanguage`, applied live: the locale global and UI font
//! (`spectrum_ui::set_locale`, which redraws every window) and the macOS menu bar, rebuilt in the
//! new language. No restart.

use gpui_kit::App;
use spectrum_core::AppSettings;
use spectrum_core::settings::UiLanguage;
use spectrum_i18n::Locale;
use std::sync::OnceLock;

static PINNED: OnceLock<Locale> = OnceLock::new();

/// Shows every window in `locale` whatever the setting says: the snapshot harness's
/// `SPECTRUM_SNAPSHOT_LOCALE`. The first pin holds for the process.
pub fn pin(locale: Locale) {
    let _ = PINNED.set(locale);
}

/// The locale `language` shows: Auto asks the system (its first language Spectrum has).
pub fn resolve(language: UiLanguage) -> Locale {
    if let Some(&pinned) = PINNED.get() {
        return pinned;
    }
    language.resolve(spectrum_i18n::system_languages)
}

/// Shows the UI in the settings' language. Once the menu bar is up, a change rebuilds it in the
/// new language.
pub fn apply(settings: &AppSettings, cx: &mut App) {
    let locale = resolve(settings.ui_language);
    if spectrum_ui::set_locale(locale, cx) && cx.get_menus().is_some_and(|m| !m.is_empty()) {
        crate::menus::show(cx);
    }
}

/// A Tools panel tab's name: its strip and the palette's "Tools: …" rows.
pub fn tools_tab(tab: spectrum_theme::ToolsTab) -> spectrum_i18n::shell::Key {
    use spectrum_i18n::shell::Key;
    use spectrum_theme::ToolsTab;
    match tab {
        ToolsTab::Logs => Key::ToolsLogs,
        ToolsTab::Review => Key::ToolsReview,
        ToolsTab::Versions => Key::ToolsVersions,
        ToolsTab::Github => Key::ToolsGithub,
    }
}
