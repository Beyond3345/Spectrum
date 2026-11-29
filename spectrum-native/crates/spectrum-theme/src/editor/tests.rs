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

/// Every theme of 2.8.1's `editorThemes.ts`, read from its source: same id (2.8's Spectrum pair as
/// the Classic ids), name, mode and colours in order. The Spectrum pair's selection is a
/// `color-mix` of the accent rather than a hex; ours is that mix with 2.8's default accent.
#[test]
fn every_2_8_theme_is_ported_exactly() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../apps/frontend/src/editor/editorThemes.ts"
    );
    let source = std::fs::read_to_string(path).unwrap();
    let mut seen = 0;
    for line in source
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("theme('"))
    {
        let quoted: Vec<&str> = line.split('\'').skip(1).step_by(2).collect();
        let (old_id, label, mode) = (quoted[0], quoted[1], quoted[2]);
        let (id, name) = match old_id {
            "spectrum-light" | "spectrum-dark" => {
                (format!("{old_id}-classic"), format!("{label} Classic"))
            }
            _ => (old_id.to_owned(), label.to_owned()),
        };
        let theme = EditorTheme::get(&id).unwrap_or_else(|| panic!("{id} missing"));
        assert_eq!(theme.name, name);
        assert_eq!(theme.dark, mode == "dark", "{id}");
        let colours = &line[line.find(&format!("'{mode}'")).unwrap() + mode.len() + 2..];
        let hexes: Vec<Option<u32>> = colours
            .split(", ")
            .skip(1)
            .map(|c| parse_hex(c.trim_end_matches([')', ',']).trim_matches('\'')))
            .collect();
        assert_eq!(hexes.len(), 12, "{id}");
        for (role, (theirs, ours)) in hexes.iter().zip(theme.colours).enumerate() {
            match theirs {
                Some(theirs) => assert_eq!(*theirs, ours, "{id} {}", EditorTheme::ROLES[role].0),
                // ACCENT_SELECTION: 22% of the accent #0a84ff
                None => assert_eq!((role, ours), (4, 0x0a84_ff38), "{id}"),
            }
        }
        seen += 1;
    }
    assert_eq!(seen, 28);
    assert_eq!(
        EDITOR_THEMES.len(),
        seen + 2,
        "2.8's themes and the new Spectrum pair"
    );
}

/// 2.8's `themeFor` and `chosenColours`: an unknown id or one of the other mode gives the mode's
/// default, `spectrum-light` / `spectrum-dark` are the new pair, and Settings' colours go on top.
#[test]
fn the_picker_resolves_as_2_8_did() {
    let mut prefs = EditorPrefs::default();
    assert_eq!(prefs.theme(false).id, "spectrum-light");
    assert_eq!(prefs.theme(true).id, "spectrum-dark");
    prefs.light = "solarized-light".into();
    prefs.dark = "github-light".into();
    assert_eq!(prefs.theme(false).id, "solarized-light");
    assert_eq!(
        prefs.theme(true).id,
        "spectrum-dark",
        "a light theme for dark"
    );
    prefs.dark = "no-such-theme".into();
    assert_eq!(prefs.theme(true).id, "spectrum-dark");
    prefs.dark = "spectrum-dark-classic".into();
    assert_eq!(prefs.theme(true).name, "Spectrum Dark Classic");

    let solarized = EditorTheme::get("solarized-light").unwrap().colours();
    prefs.set_override(false, "command", "#123456");
    prefs.set_override(false, "activeLine", "#11223344");
    prefs.set_override(false, "env", "red");
    prefs.set_override(false, "nonsense", "#000000");
    prefs.set_override(true, "bg", "#000000");
    let light = prefs.colours(false);
    assert_eq!(light.command, Hsla::from(rgba(0x1234_56ff)));
    assert_eq!(light.active_line, Hsla::from(rgba(0x1122_3344)));
    assert_eq!(light.environment, solarized.environment, "not a colour");
    assert_eq!(
        light.background, solarized.background,
        "dark's override stays dark's"
    );
    assert_eq!(
        light.scope_bar(0),
        light.command,
        "the bars follow the override"
    );
    assert_eq!(
        prefs.colours(true).background,
        Hsla::from(rgba(0x0000_00ff))
    );
}

#[test]
fn colours_parse_as_2_8_stored_them() {
    assert_eq!(parse_hex("#0A84ff"), Some(0x0a84_ffff));
    assert_eq!(parse_hex("#0a84ff38"), Some(0x0a84_ff38));
    for bad in ["0a84ff", "#0a84f", "#0a84ffz8", "#fff", "", "#+a84ff"] {
        assert_eq!(parse_hex(bad), None, "{bad}");
    }
}

/// 2.8's `editorFontFamily`: a typed name is used, stripped of control characters; an empty one or
/// an id this system lacks is the system font. Sizes stay in range.
#[test]
fn the_editor_font_resolves_as_2_8_did() {
    let mut f = EditorFont::default();
    assert_eq!(f.family(), EDITOR_FONTS[0].2);
    f.id = "fira-code".into();
    assert_eq!(f.family(), "Fira Code");
    f.id = "custom".into();
    f.custom_name = "  Iosevka\u{7}  ".into();
    assert_eq!(f.family(), "Iosevka");
    f.custom_name = " \n".into();
    assert_eq!(f.family(), EDITOR_FONTS[0].2);
    f.id = "no-such-font".into();
    assert_eq!(f.family(), EDITOR_FONTS[0].2);
    f.size = 100.;
    assert!((f.size() - 32.).abs() < f32::EPSILON);
    f.size = f32::NAN;
    assert!((f.size() - DEFAULT_FONT_SIZE).abs() < f32::EPSILON);
    for id in [
        "jetbrains-mono",
        "fira-code",
        "ibm-plex-mono",
        "source-code-pro",
    ] {
        assert!(
            EDITOR_FONTS.iter().any(|(i, ..)| *i == id),
            "{id} is bundled"
        );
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
