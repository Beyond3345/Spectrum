//! Settings → editor: the themes, colours and font (spectrum-theme), smart typing, and the keys
//! (shortcuts, Vim or Emacs). Read once when the window opens; call [`apply`] again after Settings
//! changes them.

use gpui_kit::App;
use spectrum_core::AppSettings;
use spectrum_theme::{EditorFont, EditorPrefs, SpectrumTheme};

/// 2.8's editor settings as the theme's choices.
pub fn editor_prefs(settings: &AppSettings) -> EditorPrefs {
    let mut prefs = EditorPrefs {
        light: settings.editor_theme_light.clone(),
        dark: settings.editor_theme_dark.clone(),
        font: EditorFont {
            id: settings.editor_font.clone(),
            custom_name: settings.editor_font_custom.clone(),
            #[allow(clippy::cast_possible_truncation)]
            size: settings.editor_font_size as f32,
        },
        ..EditorPrefs::default()
    };
    for (dark, colours) in [
        (false, &settings.editor_colours.light),
        (true, &settings.editor_colours.dark),
    ] {
        for (key, colour) in colours {
            prefs.set_override(dark, key, colour);
        }
    }
    prefs
}

/// Hands the editor settings to the editor: its look and its smart typing.
pub fn apply(settings: &AppSettings, cx: &mut App) {
    SpectrumTheme::set_editor_prefs(editor_prefs(settings), cx);
    cx.set_global(spectrum_editor::TypingSettings::from_settings(settings));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_2_8s_editor_settings() {
        let settings = AppSettings::from_value(serde_json::json!({
            "editorThemeLight": "gruvbox-light",
            "editorThemeDark": "spectrum-dark",
            "editorColours": { "light": { "cursor": "#ff0000" }, "dark": { "bg": "nope" } },
            "editorFont": "jetbrains-mono",
            "editorFontSize": 15
        }))
        .unwrap();
        let prefs = editor_prefs(&settings);
        assert_eq!(prefs.theme(false).id, "gruvbox-light");
        assert_eq!(prefs.theme(true).id, "spectrum-dark", "the new default");
        assert_eq!(prefs.overrides[0][5], Some(0xff00_00ff));
        assert_eq!(prefs.overrides[1], [None; 12]);
        assert_eq!(prefs.font.family(), "JetBrains Mono");
        assert!((prefs.font.size() - 15.).abs() < f32::EPSILON);
    }
}
