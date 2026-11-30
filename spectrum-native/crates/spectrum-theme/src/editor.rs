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

mod prefs;

pub(crate) use prefs::BUNDLED_FONTS;
pub use prefs::{
    DEFAULT_FONT_SIZE, EDITOR_FONTS, EditorFont, EditorPrefs, editor_font_family, parse_hex,
};

use crate::Tokens;
use gpui_kit::{App, Hsla, rgba};
use std::time::Duration;

/// Defines the colour roles once: the raw table row and the same names as GPUI colours.
macro_rules! editor_colours {
    ($($field:ident $key:literal $label:literal;)*) => {
        /// A theme's colours ready to paint.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct EditorColours { $(pub $field: Hsla,)* }

        impl EditorTheme {
            /// `(key in 2.8's editorColours, label in Settings)` for every colour, in table order.
            pub const ROLES: &[(&str, &str)] = &[$(($key, $label),)*];
        }

        fn to_colours(raw: [u32; 12]) -> EditorColours {
            let [$($field,)*] = raw;
            EditorColours { $($field: rgba($field).into(),)* }
        }
    };
}

editor_colours! {
    background "bg" "Background";
    foreground "fg" "Text";
    gutter "gutter" "Line numbers";
    active_line "activeLine" "Current line";
    selection "selection" "Selection";
    cursor "cursor" "Cursor";
    command "command" "Commands";
    comment "comment" "Comments";
    bracket "bracket" "Brackets";
    math "math" "Maths";
    argument "arg" "Arguments";
    environment "env" "Environments";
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

/// Every editor theme: the defaults first, then the Classic pair, then 2.8.1's other themes.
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
    // 2.8.1's other themes, verbatim and in its order, with its notes on where each came from
    // GitHub: primer/github-vscode-theme 6.3.5 with @primer/primitives 7.10.0 (MIT)
    theme(
        "github-light",
        "GitHub Light",
        false,
        [
            0xffffffff, 0x24292fff, 0x8c959fff, 0xeaeef280, 0x0969da33, 0x0969daff, 0xcf222eff,
            0x6e7781ff, 0x953800ff, 0x0550aeff, 0x0a3069ff, 0x8250dfff,
        ],
    ),
    theme(
        "github-dark",
        "GitHub Dark",
        true,
        [
            0x0d1117ff, 0xc9d1d9ff, 0x6e7681ff, 0x6e76811a, 0x58a6ff33, 0x58a6ffff, 0xff7b72ff,
            0x8b949eff, 0xffa657ff, 0x79c0ffff, 0xa5d6ffff, 0xd2a8ffff,
        ],
    ),
    // One: atom/atom one-light-syntax and one-dark-syntax (MIT)
    theme(
        "one-light",
        "One Light",
        false,
        [
            0xfafafaff, 0x383a42ff, 0x9d9d9fff, 0x383a420d, 0xe5e5e6ff, 0x526fffff, 0xa626a4ff,
            0xa0a1a7ff, 0x0184bcff, 0xb76b01ff, 0x50a14fff, 0x4078f2ff,
        ],
    ),
    theme(
        "one-dark",
        "One Dark",
        true,
        [
            0x282c34ff, 0xabb2bfff, 0x636d83ff, 0x99bbff0a, 0x3e4451ff, 0x528bffff, 0xc678ddff,
            0x5c6370ff, 0x56b6c2ff, 0xd19a66ff, 0x98c379ff, 0x61afefff,
        ],
    ),
    // Solarized: altercation/solarized, mapped as in VS Code's theme-solarized (MIT)
    theme(
        "solarized-light",
        "Solarized Light",
        false,
        [
            0xfdf6e3ff, 0x657b83ff, 0x93a1a1ff, 0xeee8d5ff, 0x93a1a140, 0x657b83ff, 0x859900ff,
            0x93a1a1ff, 0xcb4b16ff, 0xd33682ff, 0x2aa198ff, 0x268bd2ff,
        ],
    ),
    theme(
        "solarized-dark",
        "Solarized Dark",
        true,
        [
            0x002b36ff, 0x839496ff, 0x586e75ff, 0x073642ff, 0x274642ff, 0xd30102ff, 0x859900ff,
            0x586e75ff, 0xcb4b16ff, 0xd33682ff, 0x2aa198ff, 0x268bd2ff,
        ],
    ),
    // Xcode: the colour values of Xcode's Default (Light) and Default (Dark)
    theme(
        "xcode-light",
        "Xcode Light",
        false,
        [
            0xffffffff, 0x262626ff, 0x8e8e93ff, 0xe8f2ffff, 0xa4cdffff, 0x000000ff, 0x9b2393ff,
            0x5d6c79ff, 0x643820ff, 0x1c00cfff, 0xc41a16ff, 0x0b4f79ff,
        ],
    ),
    theme(
        "xcode-dark",
        "Xcode Dark",
        true,
        [
            0x1f1f24ff, 0xdddddeff, 0x747478ff, 0x23252bff, 0x515b70ff, 0xffffffff, 0xfc5fa3ff,
            0x6c7986ff, 0xfd8f3fff, 0xd0bf69ff, 0xfc6a5dff, 0x5dd8ffff,
        ],
    ),
    // Tokyo Night: folke/tokyonight.nvim (Apache-2.0)
    theme(
        "tokyo-night-day",
        "Tokyo Night Day",
        false,
        [
            0xe1e2e7ff, 0x3760bfff, 0xa8aecbff, 0xc4c8daff, 0xb7c1e3ff, 0x3760bfff, 0x9854f1ff,
            0x848cb5ff, 0x006a83ff, 0xb15c00ff, 0x587539ff, 0x2e7de9ff,
        ],
    ),
    theme(
        "tokyo-night",
        "Tokyo Night",
        true,
        [
            0x1a1b26ff, 0xc0caf5ff, 0x3b4261ff, 0x292e42ff, 0x283457ff, 0xc0caf5ff, 0xbb9af7ff,
            0x565f89ff, 0x89ddffff, 0xff9e64ff, 0x9ece6aff, 0x7aa2f7ff,
        ],
    ),
    // Catppuccin: catppuccin/palette 1.8.0 and its style guide (MIT)
    theme(
        "catppuccin-latte",
        "Catppuccin Latte",
        false,
        [
            0xeff1f5ff, 0x4c4f69ff, 0x8c8fa1ff, 0x4c4f691a, 0x7c7f9340, 0xdc8a78ff, 0x8839efff,
            0x7c7f93ff, 0x7c7f93ff, 0xfe640bff, 0x40a02bff, 0x1e66f5ff,
        ],
    ),
    theme(
        "catppuccin-mocha",
        "Catppuccin Mocha",
        true,
        [
            0x1e1e2eff, 0xcdd6f4ff, 0x7f849cff, 0xcdd6f41a, 0x9399b240, 0xf5e0dcff, 0xcba6f7ff,
            0x9399b2ff, 0x9399b2ff, 0xfab387ff, 0xa6e3a1ff, 0x89b4faff,
        ],
    ),
    // Gruvbox: morhetz/gruvbox (MIT)
    theme(
        "gruvbox-light",
        "Gruvbox Light",
        false,
        [
            0xfbf1c7ff, 0x3c3836ff, 0xa89984ff, 0xebdbb2ff, 0xbdae93ff, 0x3c3836ff, 0x9d0006ff,
            0x928374ff, 0xaf3a03ff, 0x8f3f71ff, 0x79740eff, 0xb57614ff,
        ],
    ),
    theme(
        "gruvbox-dark",
        "Gruvbox Dark",
        true,
        [
            0x282828ff, 0xebdbb2ff, 0x7c6f64ff, 0x3c3836ff, 0x665c54ff, 0xebdbb2ff, 0xfb4934ff,
            0x928374ff, 0xfe8019ff, 0xd3869bff, 0xb8bb26ff, 0xfabd2fff,
        ],
    ),
    // Nord: nordtheme/nord (MIT). Nord has no light editor theme: this one uses Snow Storm with accents darkened to 4.5:1
    theme(
        "nord-light",
        "Nord Light",
        false,
        [
            0xeceff4ff, 0x2e3440ff, 0x8c93a1ff, 0xe5e9f0ff, 0xd8dee9ff, 0x5e81acff, 0x4d6e96ff,
            0x616e88ff, 0xaa5338ff, 0x8c5d83ff, 0x597442ff, 0x357587ff,
        ],
    ),
    theme(
        "nord",
        "Nord",
        true,
        [
            0x2e3440ff, 0xd8dee9ff, 0x4c566aff, 0x3b4252ff, 0x434c5ecc, 0xd8dee9ff, 0x81a1c1ff,
            0x616e88ff, 0x8fbcbbff, 0xb48eadff, 0xa3be8cff, 0x88c0d0ff,
        ],
    ),
    // Dracula and Alucard: draculatheme.com/spec (MIT)
    theme(
        "alucard",
        "Alucard",
        false,
        [
            0xfffbebff, 0x1f1f1fff, 0x6c664bff, 0xefeddcff, 0xcfcfdeff, 0x1f1f1fff, 0xa3144dff,
            0x6c664bff, 0xa34d14ff, 0x644ac9ff, 0x846e15ff, 0x036a96ff,
        ],
    ),
    theme(
        "dracula",
        "Dracula",
        true,
        [
            0x282a36ff, 0xf8f8f2ff, 0x6272a4ff, 0x44475a66, 0x44475aff, 0xf8f8f2ff, 0xff79c6ff,
            0x6272a4ff, 0xffb86cff, 0xbd93f9ff, 0xf1fa8cff, 0x8be9fdff,
        ],
    ),
    // Monokai: VS Code's theme-monokai (MIT), after Wimer Hazenberg's original
    theme(
        "monokai",
        "Monokai",
        true,
        [
            0x272822ff, 0xf8f8f2ff, 0x90908aff, 0x3e3d32ff, 0x878b9180, 0xf8f8f0ff, 0xf92672ff,
            0x88846fff, 0xfd971fff, 0xae81ffff, 0xe6db74ff, 0xa6e22eff,
        ],
    ),
    // Rosé Pine: rose-pine/neovim (MIT)
    theme(
        "rose-pine-dawn",
        "Rosé Pine Dawn",
        false,
        [
            0xfaf4edff, 0x464261ff, 0x9893a5ff, 0xf2e9e1ff, 0xdfdad9ff, 0x464261ff, 0x286983ff,
            0x9893a5ff, 0x797593ff, 0x56949fff, 0xea9d34ff, 0xd7827eff,
        ],
    ),
    theme(
        "rose-pine",
        "Rosé Pine",
        true,
        [
            0x191724ff, 0xe0def4ff, 0x6e6a86ff, 0x26233aff, 0x403d52ff, 0xe0def4ff, 0x31748fff,
            0x6e6a86ff, 0x908caaff, 0x9ccfd8ff, 0xf6c177ff, 0xebbcbaff,
        ],
    ),
    // Ayu: ayu-theme/ayu-colors 9.1.0 (MIT)
    theme(
        "ayu-light",
        "Ayu Light",
        false,
        [
            0xfcfcfcff, 0x5c6166ff, 0x828e9f66, 0x828e9f1a, 0x035bd626, 0xf29718ff, 0xfa8532ff,
            0xadaeb1ff, 0xf2a191ff, 0xa37accff, 0x86b300ff, 0x22a4e6ff,
        ],
    ),
    theme(
        "ayu-mirage",
        "Ayu Mirage",
        true,
        [
            0x242936ff, 0xcccac2ff, 0x707a8c80, 0x1a1f29ff, 0x409fff40, 0xffcc66ff, 0xffa659ff,
            0x6e7c8fff, 0xf29e74ff, 0xdfbfffff, 0xd5ff80ff, 0x73d0ffff,
        ],
    ),
    // Texifier-like: Spectrum's own, from Apple's system colours; nothing taken from Texifier
    theme(
        "texifier-light",
        "Texifier-like Light",
        false,
        [
            0xffffffff, 0x1d1d1fff, 0xaeaeb2ff, 0xf2f2f7ff, 0xb3d7ffff, 0x007affff, 0x0040ddff,
            0x8e8e93ff, 0x8944abff, 0x248a3dff, 0xc93400ff, 0x0071a4ff,
        ],
    ),
    theme(
        "texifier-dark",
        "Texifier-like Dark",
        true,
        [
            0x1e1e1eff, 0xe5e5e7ff, 0x636366ff, 0x2c2c2eff, 0x3f638bff, 0x0a84ffff, 0x409cffff,
            0x98989dff, 0xda8fffff, 0x30db5bff, 0xffb340ff, 0x5de6ffff,
        ],
    ),
    // Overleaf-like: Ace's TextMate theme (BSD-3-Clause), which Ace's LaTeX mode uses; nothing taken from Overleaf
    theme(
        "overleaf-light",
        "Overleaf-like Light",
        false,
        [
            0xffffffff, 0x000000ff, 0x333333ff, 0x00000012, 0xb5d5ffff, 0x000000ff, 0x0000ffff,
            0x4c886bff, 0x687687ff, 0x036a07ff, 0x000000ff, 0x318495ff,
        ],
    ),
    // the least alpha that still reaches the colour, then the colour that gives it at that alpha
    // Spectrum's selection is the accent mixed with transparent
    // System fonts are used by name and can't be bundled; ui-monospace is how WebKit reaches SF Mono.
    // Windows has its own ('system' there is Cascadia Mono, or Consolas where Windows has no Cascadia).
    // The open-source ones are bundled from @fontsource (latin, regular and italic) in main.tsx.
    // the tags lang.ts emits, by colour (as latexHighlight colours them)
];

impl EditorTheme {
    pub fn get(id: &str) -> Option<&'static EditorTheme> {
        EDITOR_THEMES.iter().find(|t| t.id == id)
    }

    /// The default theme for the app's appearance: Spectrum Light or Spectrum Dark.
    pub fn default_for(dark: bool) -> &'static EditorTheme {
        &EDITOR_THEMES[usize::from(dark)]
    }

    /// 2.8's `themeFor`: the theme saved for a mode, or the mode's default when the id is unknown
    /// or belongs to the other mode. `spectrum-light` / `spectrum-dark` are the new defaults
    /// (decision 46), so a 2.8 user who never chose sees 3.0.0's design.
    pub fn for_mode(id: &str, dark: bool) -> &'static EditorTheme {
        Self::get(id)
            .filter(|t| t.dark == dark)
            .unwrap_or_else(|| Self::default_for(dark))
    }

    pub fn colours(&self) -> EditorColours {
        to_colours(self.colours)
    }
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
mod tests;
