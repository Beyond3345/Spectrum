//! Switching the UI's language in Settings, in a headless window: the locale global, the menu bar,
//! the UI font and what the window draws all follow at once, with no restart.

use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, TestAppContext, VisualTestContext};
use spectrum_app::settings::catalogue::Pane;
use spectrum_app::shell::ShellView;
use spectrum_core::AppPaths;
use spectrum_core::settings::UiLanguage;
use spectrum_i18n::Locale;
use spectrum_theme::{ColourStyle, ThemeMode};

/// The menu bar's menus and items, as the platform was given them.
fn menu_words(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        cx.get_menus()
            .unwrap_or_default()
            .into_iter()
            .flat_map(|menu| {
                let items = menu.items.into_iter().filter_map(|item| match item {
                    gpui_kit::OwnedMenuItem::Action { name, .. } => Some(name),
                    _ => None,
                });
                std::iter::once(menu.name.to_string()).chain(items)
            })
            .collect()
    })
}

/// The accessible name the window drew on Appearance's Window vibrancy switch.
fn vibrancy_label(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, cx| {
        window.render_frame(cx);
        window
            .try_find("Appearance-6")
            .and_then(|switch| switch.label().map(str::to_owned))
    })
}

#[gpui_kit::test]
fn switching_the_language_redraws_every_window_without_a_restart(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::new(
        dir.path().join("data"),
        dir.path().join("logs"),
        dir.path().join("Spectrum"),
    );
    std::fs::create_dir_all(&paths.data_dir).unwrap();
    // English chosen, so the computer's own language doesn't matter
    std::fs::write(paths.settings_file(), r#"{ "uiLanguage": "en-AU" }"#).unwrap();
    cx.update(|cx| spectrum_app::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let mut shell = None;
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| ShellView::new(paths, window, cx));
        shell = Some(view.clone());
        Root::new(view, window, cx)
    });
    let shell = shell.unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.update(|_, cx| spectrum_app::menus::show(cx));
    cx.update(|window, cx| {
        shell.update(cx, |s, cx| {
            s.show_settings(Some(Pane::Appearance), window, cx);
        });
    });
    cx.run_until_parked();

    assert_eq!(cx.update(|_, cx| spectrum_ui::locale(cx)), Locale::EnAu);
    assert!(menu_words(cx).iter().any(|w| w == "File"));
    assert_eq!(vibrancy_label(cx).as_deref(), Some("Window vibrancy"));

    // Settings › Appearance › Language: 繁體中文（台灣）
    let settings = cx.read(|cx| shell.read(cx).settings()).unwrap();
    cx.update(|_, cx| {
        settings.update(cx, |s, cx| {
            s.change(|s| s.ui_language = UiLanguage::ZhTw, cx);
        });
    });
    cx.run_until_parked();

    assert_eq!(cx.update(|_, cx| spectrum_ui::locale(cx)), Locale::ZhTw);
    let words = menu_words(cx);
    for word in ["檔案", "編輯", "視窗", "結束 Spectrum", "設定⋯"] {
        assert!(words.iter().any(|w| w == word), "{word} isn't in {words:?}");
    }
    assert!(!words.iter().any(|w| w == "File"), "{words:?}");
    assert_eq!(
        cx.update(|_, cx| gpui_kit::component::Theme::global(cx)
            .font_family
            .to_string()),
        spectrum_theme::ui_font_family(Locale::ZhTw)
    );
    assert_eq!(vibrancy_label(cx).as_deref(), Some("視窗透明效果"));

    // Settings › Appearance › Language: 繁體中文（香港）
    cx.update(|_, cx| {
        settings.update(cx, |s, cx| {
            s.change(|s| s.ui_language = UiLanguage::ZhHk, cx);
        });
    });
    cx.run_until_parked();

    assert_eq!(cx.update(|_, cx| spectrum_ui::locale(cx)), Locale::ZhHk);
    let hk_words = menu_words(cx);
    for word in ["檔案", "新增項目⋯", "最小化", "設定⋯"] {
        assert!(
            hk_words.iter().any(|w| w == word),
            "{word} isn't in {hk_words:?}"
        );
    }
    assert_eq!(
        cx.update(|_, cx| gpui_kit::component::Theme::global(cx)
            .font_family
            .to_string()),
        spectrum_theme::ui_font_family(Locale::ZhHk)
    );

    // Settings › Appearance › Language: 简体中文
    cx.update(|_, cx| {
        settings.update(cx, |s, cx| {
            s.change(|s| s.ui_language = UiLanguage::ZhCn, cx);
        });
    });
    cx.run_until_parked();

    assert_eq!(cx.update(|_, cx| spectrum_ui::locale(cx)), Locale::ZhCn);
    let cn_words = menu_words(cx);
    for word in ["文件", "新建项目…", "最小化", "设置…"] {
        assert!(
            cn_words.iter().any(|w| w == word),
            "{word} isn't in {cn_words:?}"
        );
    }
    assert_eq!(
        cx.update(|_, cx| gpui_kit::component::Theme::global(cx)
            .font_family
            .to_string()),
        spectrum_theme::ui_font_family(Locale::ZhCn)
    );

    // and back
    cx.update(|_, cx| {
        settings.update(cx, |s, cx| {
            s.change(|s| s.ui_language = UiLanguage::EnAu, cx);
        });
    });
    cx.run_until_parked();
    assert!(menu_words(cx).iter().any(|w| w == "File"));
    assert_eq!(vibrancy_label(cx).as_deref(), Some("Window vibrancy"));
}
