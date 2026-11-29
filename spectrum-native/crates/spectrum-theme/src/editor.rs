//! Editor themes: a table of named themes, each the twelve colours 2.8's themes set
//! (`apps/frontend/src/editor/editorThemes.ts`), in the same order, so a 2.8 theme is one row.
//!
//! The first two rows are 3.0.0's own Spectrum Light and Dark (the defaults), from the plan's
//! editor design: the `bg-code` surface, commands green, brackets amber, environment names purple,
//! maths magenta. Then 2.8.1's Spectrum pair, verbatim, as Spectrum Light Classic and Spectrum Dark
//! Classic. Each theme's scope gutter bars come from its own syntax colours
//! ([`EditorColours::scope_bar`]), so switching theme changes the bars with the code.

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

impl EditorColours {
    /// The scope gutter rail for nesting `level` (0 = outermost; cycles every six): the theme's own
    /// command, environment, maths, bracket, argument and cursor colours, in that order. Depth 0
    /// takes the command colour as 2.8.1's first bar did, so a bar matches the code it encloses in
    /// LaTeX, Typst and Markdown alike, in every theme. The gutter draws it at partial opacity.
    pub fn scope_bar(&self, level: usize) -> Hsla {
        let rails = [
            self.command,
            self.environment,
            self.math,
            self.bracket,
            self.argument,
            self.cursor,
        ];
        rails[level % rails.len()]
    }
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

/// Every editor theme, the defaults first, then the Classic pair; session 2e adds 2.8's other themes.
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
    // 2.8.1's Spectrum Light and Dark, verbatim (`editorThemes.ts`); the selection is 2.8's
    // `color-mix(accent 22%)` with its default accent `#0a84ff`
    theme(
        "spectrum-light-classic",
        "Spectrum Light Classic",
        false,
        [
            0xffffffff, 0x0d0d0dff, 0xa1a1a6ff, 0x00000009, 0x0a84ff38, 0x0d0d0dff, 0x116329ff,
            0x8c959fff, 0x9a6700ff, 0xbf3989ff, 0x0550aeff, 0x8250dfff,
        ],
    ),
    theme(
        "spectrum-dark-classic",
        "Spectrum Dark Classic",
        true,
        [
            0x0f0f0fff, 0xecececff, 0x6e6e73ff, 0xffffff0a, 0x0a84ff38, 0xecececff, 0x7ee787ff,
            0x8b949eff, 0xf2cc60ff, 0xff9bceff, 0x79c0ffff, 0xd2a8ffff,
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

    use crate::tests::contrast;

    /// Every text colour of the new Spectrum themes reads at 4.5:1 on the code surface and on the
    /// current line.
    #[test]
    fn new_spectrum_text_meets_aa() {
        for dark in [false, true] {
            let c = EditorTheme::default_for(dark).colours();
            let roles = [
                ("text", c.foreground),
                ("command", c.command),
                ("comment", c.comment),
                ("bracket", c.bracket),
                ("math", c.math),
                ("argument", c.argument),
                ("environment", c.environment),
            ];
            for (name, fg) in roles {
                for (surface, bg) in [("bg-code", c.background), ("active line", c.active_line)] {
                    let ratio = contrast(fg, bg, c.background);
                    assert!(ratio >= 4.5, "dark={dark} {name} on {surface}: {ratio:.2}");
                }
            }
        }
    }

    /// The Classic pair is 2.8.1's Spectrum Light and Dark exactly, read from 2.8's own source.
    #[test]
    fn classic_is_2_8_1_verbatim() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../apps/frontend/src/editor/editorThemes.ts"
        );
        let source = std::fs::read_to_string(path).unwrap();
        for (old_id, new_id) in [
            ("spectrum-light", "spectrum-light-classic"),
            ("spectrum-dark", "spectrum-dark-classic"),
        ] {
            let line = source
                .lines()
                .find(|l| l.contains(&format!("theme('{old_id}'")))
                .unwrap();
            let hexes: Vec<u32> = line
                .split('\'')
                .filter_map(|part| part.strip_prefix('#'))
                .map(|h| {
                    let v = u32::from_str_radix(h, 16).unwrap();
                    if h.len() == 6 { (v << 8) | 0xff } else { v }
                })
                .collect();
            let theme = EditorTheme::get(new_id).unwrap();
            // 2.8's selection is a colour-mix of the accent (not a hex), so the row has 11 hexes;
            // compare every other role in order
            let ours: Vec<u32> = theme
                .colours
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != 4)
                .map(|(_, c)| *c)
                .collect();
            assert_eq!(ours, hexes, "{new_id}");
            assert_eq!(theme.dark, old_id.ends_with("dark"));
        }
    }

    /// Scope bars follow the active editor theme: depth 0 is the theme's command colour, and the
    /// Classic and new Spectrum themes give different rails.
    #[test]
    fn scope_bars_follow_the_editor_theme() {
        for id in [
            "spectrum-light",
            "spectrum-light-classic",
            "spectrum-dark",
            "spectrum-dark-classic",
        ] {
            let c = EditorTheme::get(id).unwrap().colours();
            assert_eq!(c.scope_bar(0), c.command, "{id}");
            assert_eq!(c.scope_bar(1), c.environment, "{id}");
            assert_eq!(c.scope_bar(6), c.scope_bar(0), "{id}");
        }
        let new = EditorTheme::get("spectrum-light").unwrap().colours();
        let classic = EditorTheme::get("spectrum-light-classic")
            .unwrap()
            .colours();
        assert!((0..6).any(|l| new.scope_bar(l) != classic.scope_bar(l)));
        assert_ne!(new.scope_bar(0), classic.scope_bar(0));
    }
}
