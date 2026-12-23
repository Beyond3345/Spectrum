//! Pushes Spectrum's tokens into the component kit's theme, so kit widgets (buttons, inputs,
//! lists, popovers) draw in Spectrum's colours and radii instead of the kit's defaults.

use crate::{RADIUS_CARD, RADIUS_CONTROL, SpectrumTheme};
use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::{App, px, white};
use spectrum_i18n::Locale;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// The plan's `--font-ui` and `--font-mono`, named as the platform knows them. Naming them up
/// front stops the kit enumerating every installed font (about 120 ms at startup) to find a
/// fallback for its defaults.
#[cfg(target_os = "macos")]
pub(crate) const FONTS: (&str, &str) = (".AppleSystemUIFont", "SF Mono");
#[cfg(windows)]
pub(crate) const FONTS: (&str, &str) = ("Segoe UI", "Consolas");
#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) const FONTS: (&str, &str) = ("DejaVu Sans", "DejaVu Sans Mono");

/// Messages' distance from the window's top: under the title bar (36) and a pane's bar in it (8 + 40).
const NOTICE_TOP: f32 = 92.;

/// Traditional Chinese (Taiwan) in the platform's own UI face for it: the system font would fall
/// back to a Simplified Chinese face, whose glyphs differ.
#[cfg(target_os = "macos")]
const ZH_TW_FONT: &str = "PingFang TC";
#[cfg(windows)]
const ZH_TW_FONT: &str = "Microsoft JhengHei UI";
#[cfg(not(any(target_os = "macos", windows)))]
const ZH_TW_FONT: &str = "Noto Sans CJK TC";

/// Traditional Chinese (Hong Kong): Chiron Hei HK when bundled beside the app (loaded lazily by
/// [`register_zh_hk_fonts`]), else the platform's HK/TC UI face.
const ZH_HK_FONT: &str = "Chiron Hei HK";
#[cfg(target_os = "macos")]
const ZH_HK_FALLBACK: &str = "PingFang HK";
#[cfg(windows)]
const ZH_HK_FALLBACK: &str = "Microsoft JhengHei UI";
#[cfg(not(any(target_os = "macos", windows)))]
const ZH_HK_FALLBACK: &str = "Noto Sans CJK HK";

/// Simplified Chinese (Mainland) in the platform's own UI face.
#[cfg(target_os = "macos")]
const ZH_CN_FONT: &str = "PingFang SC";
#[cfg(windows)]
const ZH_CN_FONT: &str = "Microsoft YaHei UI";
#[cfg(not(any(target_os = "macos", windows)))]
const ZH_CN_FONT: &str = "Noto Sans CJK SC";

static CHIRON_HK_LOADED: AtomicBool = AtomicBool::new(false);

/// Loads bundled `Chiron Hei HK` OTF weights from `fonts_dir` into GPUI's text system once.
/// Returns `true` when `Chiron Hei HK` is registered and ready for [`ui_font_family`].
pub fn register_zh_hk_fonts(fonts_dir: &Path, cx: &mut App) -> bool {
    if CHIRON_HK_LOADED.load(Ordering::Relaxed) {
        return true;
    }
    let mut loaded = Vec::new();
    for file in ["ChironHeiHK-R.otf", "ChironHeiHK-B.otf"] {
        if let Ok(bytes) = std::fs::read(fonts_dir.join(file)) {
            loaded.push(std::borrow::Cow::Owned(bytes));
        }
    }
    if loaded.is_empty() {
        return false;
    }
    match cx.text_system().add_fonts(loaded) {
        Ok(()) => {
            CHIRON_HK_LOADED.store(true, Ordering::Relaxed);
            true
        }
        Err(err) => {
            tracing::warn!(%err, "can't load bundled Chiron Hei HK fonts");
            false
        }
    }
}

/// The UI's family for `locale`, the one place a locale picks its face: en-AU keeps the plan's
/// `--font-ui`; zh-TW draws in `PingFang TC` (macOS) or `Microsoft JhengHei UI` (Windows); zh-HK
/// draws in `Chiron Hei HK` when bundled (else `PingFang HK` / `Microsoft JhengHei UI`).
/// [`SpectrumTheme::set_locale`] applies it to every window.
pub fn ui_font_family(locale: Locale) -> &'static str {
    match locale {
        Locale::EnAu => FONTS.0,
        Locale::ZhTw => ZH_TW_FONT,
        Locale::ZhHk => {
            if CHIRON_HK_LOADED.load(Ordering::Relaxed) {
                ZH_HK_FONT
            } else {
                ZH_HK_FALLBACK
            }
        }
        Locale::ZhCn => ZH_CN_FONT,
    }
}

/// The families Projects Home draws in, for `TextSystem::prewarm_fonts` on a spare thread while the
/// window is made: loading a family opens each of its font files (SF Mono's sixteen take about
/// 15 ms), which the first frame would otherwise wait for.
pub fn first_frame_fonts(locale: Locale) -> [gpui_kit::Font; 2] {
    [
        gpui_kit::font(ui_font_family(locale)),
        gpui_kit::font(FONTS.1),
    ]
}

/// Initialises the component kit with Spectrum's fonts already set. Call instead of
/// `gpui_kit::init`, before [`SpectrumTheme::apply`].
pub fn init(cx: &mut App) {
    let mut theme = Theme::default();
    theme.font_family = FONTS.0.into();
    theme.mono_font_family = FONTS.1.into();
    cx.set_global(theme);
    gpui_kit::init(cx);
    // 2.8's four bundled editor fonts, from memory: no file to find beside the app
    let fonts = crate::editor::BUNDLED_FONTS
        .iter()
        .map(|bytes| std::borrow::Cow::Borrowed(*bytes))
        .collect();
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        tracing::warn!(%err, "can't load the bundled editor fonts");
    }
    // a theme installed before init has no registered light and dark configs; take the kit's
    let registry = ThemeRegistry::global(cx);
    let (light, dark) = (
        registry.default_light_theme().clone(),
        registry.default_dark_theme().clone(),
    );
    Theme::update(cx, |k| {
        k.light_theme = light;
        k.dark_theme = dark;
    });
    // the kit loads its own theme over ours whenever its registry changes, a second init included;
    // this observer comes after the kit's, so Spectrum's colours go back on top
    cx.observe_global::<ThemeRegistry>(|cx| {
        if let Some(theme) = cx.try_global::<SpectrumTheme>().cloned() {
            sync(&theme, cx);
        }
    })
    .detach();
}

pub(crate) fn sync(theme: &SpectrumTheme, cx: &mut App) {
    let mode = if theme.is_dark() {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    // change() loads the kit's base theme for the mode; the colours go in a second update,
    // as Theme::update's docs ask
    Theme::change(mode, None, cx);
    let c = **theme;
    Theme::update(cx, |k| {
        // the plan's body text is 14 px (its `body { font: 14px … }`); the kit defaults to 16
        k.font_size = px(14.);
        k.font_family = theme.ui_font.into();
        k.radius = px(RADIUS_CONTROL);
        k.radius_lg = px(RADIUS_CARD);
        // messages come in under the title bar and a pane's bar, whose buttons they would cover
        k.notification.margins.top = px(NOTICE_TOP);

        k.colors.background = c.bg_panel;
        k.colors.foreground = c.text;
        k.colors.border = c.border;
        k.colors.input = c.border_strong;
        k.colors.ring = c.accent;
        k.colors.caret = c.accent;
        k.colors.selection = c.accent_soft;
        k.colors.overlay = c.bg_selected;
        k.colors.window_border = c.border_strong;

        k.colors.muted = c.bg_subtle;
        k.colors.muted_foreground = c.text_secondary;
        k.colors.accent = c.bg_hover;
        k.colors.accent_foreground = c.text;
        k.colors.secondary = c.bg_subtle;
        k.colors.secondary_hover = c.bg_hover;
        k.colors.secondary_active = c.bg_selected;
        k.colors.secondary_foreground = c.text;
        k.colors.primary = c.accent;
        k.colors.primary_hover = theme.surface_fill(c.accent.opacity(0.9));
        k.colors.primary_active = theme.surface_fill(c.accent.opacity(0.8));
        k.colors.primary_foreground = if theme.is_dark() {
            c.bg_canvas
        } else {
            white()
        };

        k.colors.popover = c.bg_panel;
        k.colors.popover_foreground = c.text;
        k.colors.list = c.bg_panel;
        k.colors.list_hover = c.bg_hover;
        k.colors.list_active = c.accent_soft;
        k.colors.list_active_border = c.accent;
        k.colors.list_even = c.bg_panel;
        k.colors.list_head = c.bg_subtle;
        k.colors.table = c.bg_panel;
        k.colors.table_hover = c.bg_hover;
        k.colors.table_active = c.accent_soft;
        k.colors.table_active_border = c.accent;
        k.colors.table_even = c.bg_panel;
        k.colors.table_head = c.bg_subtle;
        k.colors.table_head_foreground = c.text_secondary;
        k.colors.table_row_border = c.border;

        k.colors.sidebar = c.bg_app;
        k.colors.sidebar_foreground = c.text;
        k.colors.sidebar_border = c.border;
        k.colors.sidebar_accent = c.bg_selected;
        k.colors.sidebar_accent_foreground = c.text;
        k.colors.sidebar_primary = c.accent;
        k.colors.sidebar_primary_foreground = white();
        k.colors.title_bar = c.bg_app;
        k.colors.title_bar_border = c.border;
        k.colors.status_bar = c.bg_app;
        k.colors.status_bar_border = c.border;
        k.colors.tab_bar = c.bg_subtle;
        k.colors.tab_bar_segmented = c.bg_subtle;
        k.colors.tab = c.bg_subtle;
        k.colors.tab_active = c.bg_panel;
        k.colors.tab_foreground = c.text_secondary;
        k.colors.tab_active_foreground = c.text;

        k.colors.link = c.accent;
        k.colors.link_hover = theme.surface_fill(c.accent.opacity(0.85));
        k.colors.link_active = c.accent;
        k.colors.danger = c.red;
        k.colors.danger_hover = theme.surface_fill(c.red.opacity(0.9));
        k.colors.danger_active = theme.surface_fill(c.red.opacity(0.8));
        k.colors.success = c.green;
        k.colors.success_hover = theme.surface_fill(c.green.opacity(0.9));
        k.colors.success_active = theme.surface_fill(c.green.opacity(0.8));
        k.colors.warning = c.amber;
        k.colors.warning_hover = theme.surface_fill(c.amber.opacity(0.9));
        k.colors.warning_active = theme.surface_fill(c.amber.opacity(0.8));
        k.colors.info = c.teal;
        k.colors.info_hover = theme.surface_fill(c.teal.opacity(0.9));
        k.colors.info_active = theme.surface_fill(c.teal.opacity(0.8));
        k.colors.progress_bar = c.accent;
        k.colors.switch = c.border_strong;
        k.colors.slider_bar = c.accent;
        k.colors.skeleton = c.bg_subtle;
        k.colors.scrollbar_thumb = theme.surface_fill(c.text_tertiary.opacity(0.5));
        k.colors.scrollbar_thumb_hover = c.text_tertiary;
        k.colors.drag_border = c.accent;
        k.colors.drop_target = c.accent_soft;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColourStyle, ThemeMode as Mode};
    use gpui_kit::TestAppContext;

    /// What the kit draws a slider, a switch, a primary button and body text with, beside Spectrum's own.
    fn assert_ours(cx: &mut TestAppContext, when: &str) {
        cx.run_until_parked();
        cx.update(|cx| {
            let (kit, ours) = (Theme::global(cx), cx.global::<SpectrumTheme>());
            assert_eq!(kit.colors.slider_bar, ours.colours.accent, "slider, {when}");
            assert_eq!(kit.colors.primary, ours.colours.accent, "primary, {when}");
            assert_eq!(kit.colors.switch, ours.border_strong, "switch, {when}");
            assert_eq!(
                kit.tokens.primary,
                ours.colours.accent.into(),
                "token, {when}"
            );
            assert_eq!(kit.font_size, px(14.), "font size, {when}");
            assert_eq!(kit.is_dark(), ours.is_dark(), "mode, {when}");
        });
    }

    #[gpui_kit::test]
    fn the_kit_keeps_spectrums_colours(cx: &mut TestAppContext) {
        let start = |mode, cx: &mut TestAppContext| {
            cx.update(|cx| {
                init(cx);
                SpectrumTheme::apply(mode, ColourStyle::Spectrum, cx);
            });
        };
        start(Mode::Light, cx);
        assert_ours(cx, "at the start");
        for mode in [Mode::Dark, Mode::Light] {
            cx.update(|cx| SpectrumTheme::apply(mode, ColourStyle::Spectrum, cx));
            assert_ours(cx, "light and dark switched");
        }
        // the kit loads its own theme again whenever its registry changes
        cx.update(|cx| {
            ThemeRegistry::global_mut(cx);
        });
        assert_ours(cx, "the kit's themes reloaded");
        start(Mode::Dark, cx);
        assert_ours(cx, "started a second time");
    }
}
