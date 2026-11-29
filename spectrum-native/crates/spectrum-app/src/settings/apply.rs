//! Settings applied live, as 2.8 applied them: the appearance (theme, colour style, accent, the
//! see-through window), the editor (look, typing, keys) and what the open workspace reads.

use gpui_kit::{App, Global};
use spectrum_core::AppSettings;
use spectrum_core::settings::{ColourStyle as Style, Logos, Theme};
use spectrum_theme::{Accent, ColourStyle, SpectrumTheme, ThemeMode};

/// The see-through window and the provider marks' look: read where the window and the marks are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookPrefs {
    pub glass: bool,
    /// 0 = least see-through, 100 = clearest.
    pub clarity: f32,
    pub full_marks: bool,
}

impl Global for LookPrefs {}

impl LookPrefs {
    /// How opaque the window's own canvas is: solid without glass, down to 60% at full clarity.
    pub fn canvas_alpha(self) -> f32 {
        if self.glass {
            1.0 - 0.4 * (self.clarity / 100.0).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

pub fn theme_mode(settings: &AppSettings) -> ThemeMode {
    match settings.theme {
        Theme::System => ThemeMode::System,
        Theme::Light => ThemeMode::Light,
        Theme::Dark => ThemeMode::Dark,
    }
}

pub fn colour_style(settings: &AppSettings) -> ColourStyle {
    match settings.colour_style {
        Style::Spectrum => ColourStyle::Spectrum,
        Style::Simple => ColourStyle::Simple,
    }
}

pub fn accent(settings: &AppSettings) -> Accent {
    Accent::from_setting(
        &super::catalogue::stored(&settings.accent),
        &settings.accent_custom,
    )
}

/// Everything app-wide a setting changes, after every change in Settings.
pub fn apply(settings: &AppSettings, cx: &mut App) {
    let theme = cx.global::<SpectrumTheme>();
    let (mode, style) = (theme_mode(settings), colour_style(settings));
    if theme.mode != mode || theme.style != style {
        SpectrumTheme::apply(mode, style, cx);
    }
    apply_rest(settings, cx);
}

/// All but the theme and colour style, which `spectrum_app::init` is given at start (main.rs reads them).
pub fn apply_rest(settings: &AppSettings, cx: &mut App) {
    let accent = accent(settings);
    if cx.global::<SpectrumTheme>().accent_choice() != accent {
        SpectrumTheme::set_accent(accent, cx);
    }
    #[allow(clippy::cast_possible_truncation)]
    let look = LookPrefs {
        glass: settings.glass,
        clarity: settings.glass_clarity as f32,
        full_marks: settings.logos == Logos::Full,
    };
    if cx.try_global::<LookPrefs>() != Some(&look) {
        cx.set_global(look);
        cx.refresh_windows();
    }
    crate::editor_settings::apply(settings, cx);
}
