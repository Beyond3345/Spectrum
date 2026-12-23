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

/// WCAG relative luminance of an opaque colour.
fn luminance(c: Hsla) -> f32 {
    let c = c.to_rgb();
    let lin = |v: f32| {
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// WCAG contrast of `fg` on `bg`, a tint laid over the opaque `base`.
pub(crate) fn contrast(fg: Hsla, bg: Hsla, base: Hsla) -> f32 {
    let (a, b) = (luminance(fg), luminance(base.blend(bg)));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// White or near-black, whichever reads better on `fill`.
pub fn ink_on(fill: Hsla) -> Hsla {
    let inks = [hex(0xff_ffff), hex(0x0d_0d10)];
    let ratio = |ink| contrast(ink, fill, fill);
    if ratio(inks[0]) >= ratio(inks[1]) {
        inks[0]
    } else {
        inks[1]
    }
}

/// The least contrast words need with what is behind them (WCAG 1.4.3).
const WORDS: f32 = 4.5;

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

    /// `colour` for words (the accent for icons and rings too): darker in light mode, or lighter in dark, until it
    /// reads on every surface and on `soft`, the tint behind it.
    pub fn words(&self, colour: Hsla, soft: Hsla) -> Hsla {
        let surfaces = [self.bg_panel, self.bg_app, self.bg_subtle];
        let reads = |c: &Hsla| {
            surfaces.iter().all(|s| {
                [*s, soft]
                    .iter()
                    .all(|fill| contrast(*c, *fill, *s) >= WORDS)
            })
        };
        let end = if self.dark { 1. } else { 0. };
        (0..=100_u8)
            .map(|step| Hsla {
                l: colour.l + (end - colour.l) * f32::from(step) / 100.,
                ..colour
            })
            .find(reads)
            .unwrap_or(self.text)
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
            self.colours.accent_soft = tint(colour, if self.dark { 0.16 } else { 0.12 });
            self.accent_muted = colour;
            self.accent_muted_label = ink_on(colour);
            self.colours.accent = self.words(colour, self.colours.accent_soft);
        }
        self.colours.accent_soft = self.surface_fill(self.colours.accent_soft);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColourStyle, ThemeMode};

    /// editor-13: every colour offered, and a few of a person's own, in both modes.
    #[test]
    fn every_accent_can_be_read() {
        let own = [0x00_0000, 0xff_ffff, 0x00_00ff, 0x80_8080, 0x11_2233].map(Accent::Colour);
        let offered = ACCENTS.iter().filter_map(|(_, _, c)| c.map(Accent::Colour));
        for accent in offered.chain(own) {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                let mut theme =
                    SpectrumTheme::new(mode, ColourStyle::Spectrum, WindowAppearance::Light);
                theme.recolour(accent);
                let label = contrast(theme.accent_muted_label, theme.accent_muted, theme.bg_app);
                // the best there is on a middling red is 4.4
                assert!(label >= 4.3, "{accent:?} label {label:.2}");
                for surface in [theme.bg_panel, theme.bg_app, theme.bg_subtle] {
                    for fill in [surface, theme.accent_soft] {
                        let word = contrast(theme.colours.accent, fill, surface);
                        assert!(word >= 4.5, "{accent:?} {mode:?} word {word:.2}");
                    }
                }
            }
        }
        let mut theme = SpectrumTheme::new(
            ThemeMode::Dark,
            ColourStyle::Spectrum,
            WindowAppearance::Light,
        );
        theme.recolour(Accent::from_setting("yellow", ""));
        assert_eq!(
            theme.colours.accent,
            hex(0xff_c600),
            "one that reads stays itself"
        );
    }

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
