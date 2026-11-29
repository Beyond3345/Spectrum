//! What Settings chooses for the editor: a theme per appearance, colours changed per role, the
//! font and its size (2.8's `editorThemeLight`, `editorThemeDark`, `editorColours`, `editorFont`,
//! `editorFontCustom`, `editorFontSize`).

use gpui_kit::{App, Font, FontFallbacks, SharedString, font};

use super::{EditorColours, EditorTheme, to_colours};
use crate::SpectrumTheme;

/// A colour as 2.8's settings keep it, `#rrggbb` or `#rrggbbaa`, as `0xRRGGBBAA`.
pub fn parse_hex(colour: &str) -> Option<u32> {
    let hex = colour.strip_prefix('#')?;
    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(if hex.len() == 6 {
        (value << 8) | 0xff
    } else {
        value
    })
}

/// 2.8's editor text size.
pub const DEFAULT_FONT_SIZE: f32 = 13.;

/// The editor fonts Settings offers on this system, `(id, label, family)`: 2.8's `EDITOR_FONTS`.
/// The last four are bundled ([`init`](crate::init) registers them); the others are the system's.
#[cfg(target_os = "macos")]
pub const EDITOR_FONTS: &[(&str, &str, &str)] = &[
    ("system", "SF Mono (System)", crate::kit::FONTS.1),
    ("menlo", "Menlo", "Menlo"),
    ("monaco", "Monaco", "Monaco"),
    ("pt-mono", "PT Mono", "PT Mono"),
    ("andale-mono", "Andale Mono", "Andale Mono"),
    ("courier-new", "Courier New", "Courier New"),
    ("jetbrains-mono", "JetBrains Mono", "JetBrains Mono"),
    ("fira-code", "Fira Code", "Fira Code"),
    ("ibm-plex-mono", "IBM Plex Mono", "IBM Plex Mono"),
    ("source-code-pro", "Source Code Pro", "Source Code Pro"),
];
/// The editor fonts Settings offers on this system, `(id, label, family)`: 2.8's `EDITOR_FONTS`.
/// The last four are bundled ([`init`](crate::init) registers them); the others are the system's.
#[cfg(not(target_os = "macos"))]
pub const EDITOR_FONTS: &[(&str, &str, &str)] = &[
    ("system", "Cascadia Mono (System)", "Cascadia Mono"),
    ("consolas", "Consolas", "Consolas"),
    ("courier-new", "Courier New", "Courier New"),
    ("jetbrains-mono", "JetBrains Mono", "JetBrains Mono"),
    ("fira-code", "Fira Code", "Fira Code"),
    ("ibm-plex-mono", "IBM Plex Mono", "IBM Plex Mono"),
    ("source-code-pro", "Source Code Pro", "Source Code Pro"),
];

/// 2.8's bundled editor fonts: Fontsource 5.3.0's Latin regular and italic, unpacked from WOFF
/// to the font file each was packed from (DirectWrite reads no WOFF). Their OFL texts sit beside
/// them in `assets/fonts/`.
pub(crate) const BUNDLED_FONTS: [&[u8]; 7] = [
    include_bytes!("../../../../assets/fonts/jetbrains-mono-latin-400-normal.ttf"),
    include_bytes!("../../../../assets/fonts/jetbrains-mono-latin-400-italic.ttf"),
    include_bytes!("../../../../assets/fonts/fira-code-latin-400-normal.ttf"),
    include_bytes!("../../../../assets/fonts/ibm-plex-mono-latin-400-normal.ttf"),
    include_bytes!("../../../../assets/fonts/ibm-plex-mono-latin-400-italic.ttf"),
    include_bytes!("../../../../assets/fonts/source-code-pro-latin-400-normal.ttf"),
    include_bytes!("../../../../assets/fonts/source-code-pro-latin-400-italic.ttf"),
];

/// The editor's font: an id from [`EDITOR_FONTS`] or `custom` for a typed name, and its size.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorFont {
    pub id: String,
    pub custom_name: String,
    pub size: f32,
}

impl Default for EditorFont {
    fn default() -> Self {
        Self {
            id: "system".into(),
            custom_name: String::new(),
            size: DEFAULT_FONT_SIZE,
        }
    }
}

impl EditorFont {
    /// The family to draw with: 2.8's `editorFontFamily`. A typed name loses its control
    /// characters; an empty one, or an id this system doesn't offer, is the system font.
    pub fn family(&self) -> SharedString {
        let typed: String = self
            .custom_name
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let typed = typed.trim();
        if self.id == "custom" && !typed.is_empty() {
            return typed.to_owned().into();
        }
        EDITOR_FONTS
            .iter()
            .find(|(id, ..)| *id == self.id)
            .unwrap_or(&EDITOR_FONTS[0])
            .2
            .into()
    }

    /// The font, falling back to the plan's mono where the family isn't installed (Windows 10
    /// has no Cascadia Mono; 2.8's list fell back to Consolas the same way).
    pub fn font(&self) -> Font {
        let mut font = font(self.family());
        font.fallbacks = Some(FontFallbacks::from_fonts(vec![
            crate::kit::FONTS.1.to_owned(),
        ]));
        font
    }

    /// The size in pixels, within what Settings allows (2.8 took any finite number).
    pub fn size(&self) -> f32 {
        if self.size.is_finite() {
            self.size.clamp(8., 32.)
        } else {
            DEFAULT_FONT_SIZE
        }
    }
}

/// What Settings chose for the editor.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorPrefs {
    /// The theme id for each appearance.
    pub light: String,
    pub dark: String,
    /// Per mode (light, dark), each role's own colour in [`EditorTheme::ROLES`] order.
    pub overrides: [[Option<u32>; 12]; 2],
    pub font: EditorFont,
}

impl Default for EditorPrefs {
    fn default() -> Self {
        Self {
            light: "spectrum-light".into(),
            dark: "spectrum-dark".into(),
            overrides: [[None; 12]; 2],
            font: EditorFont::default(),
        }
    }
}

impl EditorPrefs {
    /// Sets one role's colour for a mode from 2.8's key (`bg`, `activeLine`, …) and `#rrggbb[aa]`.
    /// An unknown key or a malformed colour is left out, as 2.8's settings loader drops it.
    pub fn set_override(&mut self, dark: bool, key: &str, colour: &str) {
        let role = EditorTheme::ROLES.iter().position(|(k, _)| *k == key);
        if let (Some(role), Some(value)) = (role, parse_hex(colour)) {
            self.overrides[usize::from(dark)][role] = Some(value);
        }
    }

    pub fn theme(&self, dark: bool) -> &'static EditorTheme {
        EditorTheme::for_mode(if dark { &self.dark } else { &self.light }, dark)
    }

    /// 2.8's `chosenColours`: the chosen theme's colours with the ones changed in Settings on top.
    /// An opaque current line needs no thinning (2.8's `overBackground`): selections paint over it.
    pub fn colours(&self, dark: bool) -> EditorColours {
        let mut raw = self.theme(dark).colours;
        for (slot, own) in raw.iter_mut().zip(self.overrides[usize::from(dark)]) {
            if let Some(own) = own {
                *slot = own;
            }
        }
        to_colours(raw)
    }
}

impl SpectrumTheme {
    /// The editor colours in use: the theme chosen for this appearance, with Settings' colours.
    pub fn editor(&self) -> EditorColours {
        self.editor_prefs.colours(self.is_dark())
    }

    /// The editor theme chosen for this appearance.
    pub fn editor_theme(&self) -> &'static EditorTheme {
        self.editor_prefs.theme(self.is_dark())
    }

    pub fn editor_prefs(&self) -> &EditorPrefs {
        &self.editor_prefs
    }

    /// Replaces the editor's theme, colour and font choices; open editors redraw with them.
    pub fn set_editor_prefs(prefs: EditorPrefs, cx: &mut App) {
        let mut theme = cx.global::<Self>().clone();
        theme.editor_prefs = prefs;
        cx.set_global(theme);
        cx.refresh_windows();
    }
}

/// The plan's `--font-mono`, for code shown outside the editor (logs, paths).
pub fn editor_font_family() -> SharedString {
    crate::kit::FONTS.1.into()
}
