//! Editor themes: a table of named themes, each the twelve colours 2.8's themes set
//! (`apps/frontend/src/editor/editorThemes.ts`), in the same order, so a 2.8 theme is one row.
//!
//! The first two rows are 3.0.0's own Spectrum Light and Dark, from the plan's editor design:
//! the `bg-code` surface, commands green, brackets amber, environment names purple, maths magenta.

// colours read as CSS writes them (0xRRGGBBAA), not in clippy's groups of four
#![allow(clippy::unreadable_literal)]

use crate::{SpectrumTheme, Tokens};
use gpui_kit::{App, Hsla, SharedString, rgba};
use std::time::Duration;

/// Defines the colour roles once: the raw table row and the same names as GPUI colours.
macro_rules! editor_colours {
    ($($field:ident $label:literal;)*) => {
        /// A theme's colours ready to paint.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct EditorColours { $(pub $field: Hsla,)* }

        impl EditorTheme {
            /// `(field, label in Settings)` for every colour, in table order.
            pub const ROLES: &[(&str, &str)] = &[$((stringify!($field), $label),)*];

            pub fn colours(&self) -> EditorColours {
                let [$($field,)*] = self.colours;
                EditorColours { $($field: rgba($field).into(),)* }
            }
        }
    };
}

editor_colours! {
    background "Background";
    foreground "Text";
    gutter "Line numbers";
    active_line "Current line";
    selection "Selection";
    cursor "Cursor";
    command "Commands";
    comment "Comments";
    bracket "Brackets";
    math "Maths";
    argument "Arguments";
    environment "Environments";
}

/// One editor theme. `colours` are `0xRRGGBBAA` in [`EditorTheme::ROLES`] order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditorTheme {
    /// The id kept in settings (`editorThemeLight` / `editorThemeDark` in 2.8).
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    pub colours: [u32; 12],
}

const fn theme(
    id: &'static str,
    name: &'static str,
    dark: bool,
    colours: [u32; 12],
) -> EditorTheme {
    EditorTheme {
        id,
        name,
        dark,
        colours,
    }
}

/// Every editor theme, the defaults first. Session 2e adds 2.8's themes below these two.
///
/// Spectrum Light deepens the plan's light hues (`--green` `#2f9e44` and the rest give 3.2–4.4:1
/// on `bg-code`) until each reaches 4.5:1 on the surface and on the current line; the dark hues
/// are the plan's own. Comments are a slate between `text-secondary` and `text-tertiary`.
pub const EDITOR_THEMES: &[EditorTheme] = &[
    theme(
        "spectrum-light",
        "Spectrum Light",
        false,
        [
            Tokens::LIGHT.bg_code,
            Tokens::LIGHT.text,
            0x6c6c75ff,
            Tokens::LIGHT.bg_hover,
            0x0073df38,
            Tokens::LIGHT.accent,
            0x257a38ff,
            0x626871ff,
            0x8a5c04ff,
            0x9044b0ff,
            0x0a7373ff,
            0x6654ccff,
        ],
    ),
    theme(
        "spectrum-dark",
        "Spectrum Dark",
        true,
        [
            Tokens::DARK.bg_code,
            Tokens::DARK.text,
            Tokens::DARK.text_tertiary,
            Tokens::DARK.bg_hover,
            0x7ab4fe47,
            Tokens::DARK.accent,
            Tokens::DARK.green,
            0x8b949eff,
            Tokens::DARK.amber,
            Tokens::DARK.magenta,
            Tokens::DARK.teal,
            Tokens::DARK.purple,
        ],
    ),
];

impl EditorTheme {
    pub fn get(id: &str) -> Option<&'static EditorTheme> {
        EDITOR_THEMES.iter().find(|t| t.id == id)
    }

    /// The default theme for the app's appearance: Spectrum Light or Spectrum Dark.
    pub fn default_for(dark: bool) -> &'static EditorTheme {
        &EDITOR_THEMES[usize::from(dark)]
    }
}

impl SpectrumTheme {
    /// The editor theme in use. Until 2e adds the picker this is the Spectrum pair.
    pub fn editor(&self) -> &'static EditorTheme {
        EditorTheme::default_for(self.is_dark())
    }
}

/// The editor's font: the plan's `--font-mono` until 2e brings the bundled fonts and the setting.
pub fn editor_font_family() -> SharedString {
    crate::kit::FONTS.1.into()
}

/// How long the caret stays in each blink phase, from the kit's cursor blink setting; `None`
/// when the caret is steady. Before the kit is initialised it is the kit's default.
pub fn cursor_blink_interval(cx: &App) -> Option<Duration> {
    cx.try_global::<gpui_kit::component::Theme>()
        .map(|theme| theme.cursor_blink)
        .unwrap_or_default()
        .interval()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_have_unique_ids_and_the_defaults_come_first() {
        for (i, theme) in EDITOR_THEMES.iter().enumerate() {
            assert_eq!(EditorTheme::get(theme.id), Some(theme));
            assert!(EDITOR_THEMES[..i].iter().all(|t| t.id != theme.id));
        }
        assert_eq!(EditorTheme::default_for(false).id, "spectrum-light");
        assert_eq!(EditorTheme::default_for(true).id, "spectrum-dark");
        assert!(EditorTheme::default_for(true).dark);
        assert_eq!(EditorTheme::ROLES.len(), 12);
    }

    #[test]
    fn spectrum_sits_on_the_plans_code_surface() {
        let light = EditorTheme::default_for(false).colours();
        let dark = EditorTheme::default_for(true).colours();
        assert_eq!(light.background, Hsla::from(rgba(Tokens::LIGHT.bg_code)));
        assert_eq!(dark.background, Hsla::from(rgba(Tokens::DARK.bg_code)));
        assert_eq!(dark.command, Hsla::from(rgba(Tokens::DARK.green)));
    }
}
