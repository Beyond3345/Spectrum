//! The palette's appearance commands: applied at once and kept, as Settings › Appearance keeps them.

use super::{Paths, ShellView};
use gpui_kit::App;
use spectrum_theme::{ColourStyle, SpectrumTheme, ThemeMode};

impl ShellView {
    pub(super) fn set_theme(mode: Option<ThemeMode>, style: Option<ColourStyle>, cx: &mut App) {
        let theme = cx.global::<SpectrumTheme>();
        let (mode, style) = (mode.unwrap_or(theme.mode), style.unwrap_or(theme.style));
        SpectrumTheme::apply(mode, style, cx);
        // kept, as Settings › Appearance keeps it
        let Some(file) = cx.try_global::<Paths>().map(|p| p.0.settings_file()) else {
            return;
        };
        cx.background_executor()
            .spawn(async move {
                use spectrum_core::settings::{ColourStyle as Style, Theme};
                let saved = spectrum_core::settings::update_app_settings(&file, |s| {
                    s.theme = match mode {
                        ThemeMode::Light => Theme::Light,
                        ThemeMode::Dark => Theme::Dark,
                        ThemeMode::System => Theme::System,
                    };
                    s.colour_style = match style {
                        ColourStyle::Spectrum => Style::Spectrum,
                        ColourStyle::Simple => Style::Simple,
                    };
                });
                if let Err(err) = saved {
                    tracing::warn!(%err, "can't keep the appearance");
                }
            })
            .detach();
    }
}
