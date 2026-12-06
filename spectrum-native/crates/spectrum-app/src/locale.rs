//! The UI's language from Settings' `uiLanguage`, applied live: the locale global and UI font
//! (`spectrum_ui::set_locale`, which redraws every window) and the macOS menu bar, rebuilt in the
//! new language. No restart.

use gpui_kit::App;
use spectrum_core::AppSettings;
use spectrum_core::settings::UiLanguage;
use spectrum_i18n::Locale;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

static PINNED: OnceLock<Locale> = OnceLock::new();
/// The locale last shown, for [`current`]: 0 = en-AU, 1 = zh-TW, 2 = zh-HK, 3 = zh-CN.
static CURRENT: AtomicU8 = AtomicU8::new(0);

/// The locale last shown, for words made where there is no `App` (file actions on the background
/// executor). Views use `spectrum_ui::tr` instead.
pub fn current() -> Locale {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Locale::ZhTw,
        2 => Locale::ZhHk,
        3 => Locale::ZhCn,
        _ => Locale::EnAu,
    }
}

fn remember(locale: Locale) {
    let code = match locale {
        Locale::EnAu => 0,
        Locale::ZhTw => 1,
        Locale::ZhHk => 2,
        Locale::ZhCn => 3,
    };
    CURRENT.store(code, Ordering::Relaxed);
}

/// Shows every window in `locale` whatever the setting says: the snapshot harness's
/// `SPECTRUM_SNAPSHOT_LOCALE`. The first pin holds for the process.
pub fn pin(locale: Locale) {
    if PINNED.set(locale).is_ok() {
        remember(locale);
    }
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
    remember(locale);
    if locale == Locale::ZhHk
        && let Some(dir) = crate::workspace::jyutping_compile::bundled_cjk_fonts()
    {
        spectrum_theme::register_zh_hk_fonts(&dir, cx);
    }
    if spectrum_ui::set_locale(locale, cx) && cx.get_menus().is_some_and(|m| !m.is_empty()) {
        crate::menus::show(cx);
    }
}

/// The words this platform uses: Finder or File Explorer, the Bin or the Recycle Bin.
pub const fn per_os(
    mac: spectrum_i18n::shell::Key,
    windows: spectrum_i18n::shell::Key,
) -> spectrum_i18n::shell::Key {
    if cfg!(windows) { windows } else { mac }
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
