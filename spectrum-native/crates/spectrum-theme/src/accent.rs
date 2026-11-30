//! The accent colour (Settings › Appearance): Calm Slate keeps the plan's own tokens; any other choice
//! recolours Compile, focus rings and selections. 2.8's choices and colours (`appearance.ts` ACCENTS).

use crate::{SpectrumTheme, hex, tint};
use gpui_kit::{App, Hsla, WindowAppearance};

/// An accent: Calm Slate (the plan's tokens), or one colour (`0xRRGGBB`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Accent {
    /// The plan's Calm Slate Compile with its blue focus ring: no override.
    #[default]
    CalmSlate,
    /// One colour for Compile, rings and selections.
    Colour(u32),
}

/// `(settings value, label, colour)`; `None` where the colour comes from elsewhere. 2.8's "system" followed
/// the macOS accent, which GPUI can't read, so it is the default look: Calm Slate (the plan's tokens).
/// "custom" is the user's own colour.
pub const ACCENTS: &[(&str, &str, Option<u32>)] = &[
    ("system", "Calm Slate", None),
    ("spectrum", "Spectrum", Some(0x47_73b5)),
    ("blue", "Blue", Some(0x0a_84ff)),
    ("purple", "Purple", Some(0xa5_50a7)),
    ("pink", "Pink", Some(0xf7_4f9e)),
    ("red", "Red", Some(0xe0_383e)),
    ("orange", "Orange", Some(0xf7_821b)),
    ("yellow", "Yellow", Some(0xff_c600)),
    ("green", "Green", Some(0x62_ba46)),
    ("graphite", "Graphite", Some(0x8c_8c8c)),
    ("custom", "Custom", None),
];

impl Accent {
    /// The accent for a settings value and the custom `#rrggbb`.
    pub fn from_setting(value: &str, custom: &str) -> Self {
        if value == "custom" {
            return crate::parse_hex(custom)
                .map_or(Self::CalmSlate, |rgba| Self::Colour(rgba >> 8));
        }
        ACCENTS
            .iter()
            .find(|(id, _, _)| *id == value)
            .and_then(|(_, _, colour)| *colour)
            .map_or(Self::CalmSlate, Self::Colour)
    }
}

/// Whether dark text reads better than white on `c`.
fn light_fill(c: Hsla) -> bool {
    let c = c.to_rgb();
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b > 0.6
}

impl SpectrumTheme {
    /// Sets the accent and redraws every window; [`SpectrumTheme::apply`] keeps it.
    pub fn set_accent(accent: Accent, cx: &mut App) {
        let mut theme = cx.global::<Self>().clone();
        theme.recolour(accent);
        crate::kit::sync(&theme, cx);
        cx.set_global(theme);
        cx.refresh_windows();
    }

    pub fn accent_choice(&self) -> Accent {
        self.accent
    }

    /// Puts `accent` over the plan's tokens, restored first so a change back to Calm Slate undoes it.
    pub(crate) fn recolour(&mut self, accent: Accent) {
        let appearance = if self.dark {
            WindowAppearance::Dark
        } else {
            WindowAppearance::Light
        };
        let plain = Self::new(self.mode, self.style, appearance);
        self.colours.accent = plain.colours.accent;
        self.colours.accent_soft = plain.colours.accent_soft;
        self.accent_muted = plain.accent_muted;
        self.accent_muted_label = plain.accent_muted_label;
        self.accent = accent;
        if let Accent::Colour(rgb) = accent {
            let colour = hex(rgb);
            self.colours.accent = colour;
            self.colours.accent_soft = tint(colour, if self.dark { 0.16 } else { 0.12 });
            self.accent_muted = colour;
            self.accent_muted_label = if light_fill(colour) {
                hex(0x0d_0d10)
            } else {
                hex(0xff_ffff)
            };
        }
        self.colours.accent_soft = self.surface_fill(self.colours.accent_soft);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColourStyle, ThemeMode};

    #[test]
    fn calm_slate_keeps_the_plan_tokens_and_others_recolour() {
        let plain = SpectrumTheme::new(
            ThemeMode::Light,
            ColourStyle::Spectrum,
            WindowAppearance::Light,
        );
        let mut theme = plain.clone();
        theme.recolour(Accent::from_setting("yellow", ""));
        assert_ne!(theme.accent_muted, plain.accent_muted);
        assert_eq!(
            theme.accent_muted_label,
            hex(0x0d_0d10),
            "dark text on yellow"
        );
        theme.recolour(Accent::from_setting("system", ""));
        assert_eq!(theme.accent_muted, plain.accent_muted);
        assert_eq!(theme.accent, plain.accent);
        assert_eq!(
            Accent::from_setting("custom", "#112233"),
            Accent::Colour(0x11_2233)
        );
        assert_eq!(Accent::from_setting("custom", "nope"), Accent::CalmSlate);
        assert_eq!(Accent::from_setting("unknown", ""), Accent::CalmSlate);
    }
}
