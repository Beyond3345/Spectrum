//! Settings applied live, as 2.8 applied them: the appearance (theme, colour style, accent, the
//! see-through window), the editor (look, typing, keys) and what the open workspace reads.

use gpui_kit::{App, Global};
use spectrum_core::AppSettings;
use spectrum_core::settings::{ColourStyle as Style, Logos, Theme};
use spectrum_theme::{Accent, ColourStyle, SpectrumTheme, ThemeMode};

mod transparency;

/// The see-through window and the provider marks' look: read where the window and the marks are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookPrefs {
    pub glass: bool,
    pub reduce_transparency: bool,
    /// 0 = least see-through, 100 = clearest.
    pub clarity: f32,
    pub full_marks: bool,
}

impl Global for LookPrefs {}

impl LookPrefs {
    /// How opaque the window's own canvas is: solid when transparency is reduced or glass is off.
    pub fn canvas_alpha(self) -> f32 {
        if self.glass && !self.reduce_transparency {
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
    let reduce_transparency = transparency::reduce_transparency();
    SpectrumTheme::set_reduce_transparency(reduce_transparency, cx);
    let accent = accent(settings);
    if cx.global::<SpectrumTheme>().accent_choice() != accent {
        SpectrumTheme::set_accent(accent, cx);
    }
    #[allow(clippy::cast_possible_truncation)]
    let look = LookPrefs {
        glass: settings.glass,
        reduce_transparency,
        clarity: settings.glass_clarity as f32,
        full_marks: settings.logos == Logos::Full,
    };
    if cx.try_global::<LookPrefs>() != Some(&look) {
        cx.set_global(look);
        cx.refresh_windows();
    }
    crate::editor_settings::apply(settings, cx);
    crate::locale::apply(settings, cx);
}

/// Re-read the system preference when the window comes forward.
pub(crate) fn refresh_transparency(cx: &mut App) {
    let reduce = transparency::reduce_transparency();
    SpectrumTheme::set_reduce_transparency(reduce, cx);
    if let Some(&look) = cx.try_global::<LookPrefs>()
        && look.reduce_transparency != reduce
    {
        cx.set_global(LookPrefs {
            reduce_transparency: reduce,
            ..look
        });
        cx.refresh_windows();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduced_transparency_overrides_glass_at_full_clarity() {
        let look = LookPrefs {
            glass: true,
            reduce_transparency: true,
            clarity: 100.0,
            full_marks: false,
        };
        assert_eq!(look.canvas_alpha(), 1.0);
        assert_eq!(
            LookPrefs {
                reduce_transparency: false,
                ..look
            }
            .canvas_alpha(),
            0.6
        );
    }
}
