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

/// The libraries word their notices in one language for the whole process: one test at a time.
static LANGUAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
    let _one = LANGUAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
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

/// settings-06: the offer to move a project out of a sync folder doesn't hang on the message's language.
#[gpui_kit::test]
fn a_project_in_a_sync_folder_is_offered_the_move_in_chinese_too(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt;
    use spectrum_app::github::{Engine, Job, flow, set_engine};
    use spectrum_core::paths::{SyncProvider, SyncRoot};

    let _one = LANGUAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    cx.executor().allow_parking();
    let _ = spectrum_app::runtime::init();
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let root = base.join("Dropbox/Paper");
    std::fs::create_dir_all(root.join(".spectrum")).unwrap();
    std::fs::write(
        root.join(".spectrum/project.json"),
        r#"{"id":"p1","name":"Paper"}"#,
    )
    .unwrap();
    let paths = AppPaths::new(base.join("data"), base.join("logs"), base.join("Spectrum"));
    std::fs::create_dir_all(&paths.data_dir).unwrap();
    std::fs::write(paths.settings_file(), r#"{ "uiLanguage": "zh-CN" }"#).unwrap();
    cx.update(|cx| spectrum_app::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| ShellView::new(paths, window, cx));
        Root::new(view, window, cx)
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    let home = base.clone();
    cx.update(|window, cx| {
        spectrum_ui::set_locale(Locale::ZhCn, cx);
        set_engine(
            std::sync::Arc::new(move || {
                let nowhere = "http://127.0.0.1:9";
                Ok(Engine {
                    sync: spectrum_git::ProjectSync {
                        github: spectrum_git::github::GitHub::with_bases(nowhere, nowhere, "t")?,
                        author: spectrum_git::Author {
                            name: "The Octocat".into(),
                            email: "octocat@users.noreply.github.com".into(),
                        },
                        machine_name: "Mac".into(),
                        home: home.clone(),
                        sync_roots: vec![SyncRoot {
                            path: home.join("Dropbox"),
                            provider: SyncProvider::Dropbox,
                        }],
                        data_dir: None,
                        research_merge: None,
                    },
                    signed_in: false,
                })
            }),
            cx,
        );
        let project = flow::Project {
            root,
            name: "Paper".into(),
        };
        flow::run(
            project,
            Job::Initialise,
            std::rc::Rc::new(|_, _, _| {}),
            window,
            cx,
        );
    });
    for _ in 0..300 {
        cx.run_until_parked();
        if cx.update(WindowExt::has_active_dialog) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the move wasn't offered");
}

/// visual-zh-01: why a conversion can't be done, in the UI's language.
#[test]
fn a_refused_conversion_says_why_in_the_uis_language() {
    use spectrum_compile::{EngineManifest, Engines, LatexEngine, Toolchain};
    use spectrum_convert::{ConvertOptions, Target, convert_project};

    let _one = LANGUAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let paths = AppPaths::new(at("data"), at("logs"), at("Spectrum"));
    let manifest = EngineManifest::bundled().unwrap();
    let options = ConvertOptions {
        toolchain: Toolchain::new(
            Engines::new(&paths, None, "/nowhere".into(), &manifest),
            dir.path(),
        ),
        engine: LatexEngine::default(),
        typst_version: String::new(),
        font_dirs: Vec::new(),
        today: String::new(),
    };
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let said = [Locale::ZhTw, Locale::ZhCn, Locale::EnAu].map(|locale| {
        spectrum_core::set_notice_locale(locale);
        let asked = convert_project(
            &paths,
            dir.path(),
            "main.tex",
            Target::Typst,
            &options,
            &|_| {},
        );
        let refused = runtime.block_on(asked).unwrap_err();
        (refused.notice().title, refused.to_string())
    });
    let of = |title: &str, why: &str| (title.to_owned(), why.to_owned());
    assert_eq!(
        said,
        [
            of("無法轉換這份文件", "該文件不存在。"),
            of("无法转换这个文档", "该文档不存在。"),
            of("This can’t be converted", "That document doesn’t exist."),
        ]
    );
}

/// content-11, workspace-35: a notice's reason is in the UI's language as its title is. Here the reason a debug
/// build gives for leaving the Mac's default apps alone.
#[cfg(target_os = "macos")]
#[test]
fn why_the_default_apps_didnt_change_is_told_in_the_uis_language() {
    let _one = LANGUAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let said = [Locale::ZhTw, Locale::ZhCn, Locale::EnAu].map(|locale| {
        spectrum_core::set_notice_locale(locale);
        spectrum_app::default_apps::claim(dir.path(), &["tex"]).unwrap_err()
    });
    assert_eq!(
        said,
        [
            "偵錯版本不會更改這台 Mac 的預設 App。",
            "调试版本不会更改这台 Mac 的默认 App。",
            "A debug build leaves this Mac’s defaults alone.",
        ]
    );
}

/// B-322: nothing is added to a `.bib` that isn't UTF-8, and the Add list says why in words the user reads.
#[test]
fn why_nothing_was_added_to_a_latin_1_bib_is_told_in_the_uis_language() {
    use spectrum_references::{ReadyEntry, append_entries};

    let _one = LANGUAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let latin1: &[u8] =
        b"@book{Muller1999,\n  author = {M\xFCller, J\xF6rg},\n  year = {1999}\n}\n";
    std::fs::write(dir.path().join("old.bib"), latin1).unwrap();
    std::fs::write(dir.path().join("main.tex"), "\\bibliography{old}\n").unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let said = [Locale::ZhTw, Locale::ZhHk, Locale::ZhCn, Locale::EnAu].map(|locale| {
        spectrum_core::set_notice_locale(locale);
        let entry = ReadyEntry {
            input: "Knuth".into(),
            bibtex: "@book{Knuth1984,\n  title = {The TeXbook},\n  year = {1984}\n}".into(),
            key: "Knuth1984".into(),
            error: String::new(),
        };
        let done = runtime
            .block_on(append_entries(dir.path(), "old.bib", vec![entry]))
            .unwrap();
        done.results[0].message.clone()
    });
    assert_eq!(
        said,
        [
            "無法寫入 old.bib：它不是以 UTF-8 儲存（較舊的檔案常是 Latin-1），因此沒有加入任何內容。請先將它轉換為 UTF-8。",
            "無法寫入 old.bib：它不是以 UTF-8 儲存（較舊的檔案常是 Latin-1），因此沒有加入任何內容。請先將它轉換為 UTF-8。",
            "无法写入 old.bib：它不是以 UTF-8 保存的（较旧的文件常是 Latin-1），因此没有添加任何内容。请先将它转换为 UTF-8。",
            "Couldn’t write to old.bib: it isn’t saved as UTF-8 (older files are often Latin-1), so nothing was added. Convert it to UTF-8 first.",
        ]
    );
    assert_eq!(std::fs::read(dir.path().join("old.bib")).unwrap(), latin1);
}

/// B-337: the references library's own messages are in the UI's language, names and links as they are.
#[test]
fn a_lookup_and_a_standard_switch_speak_the_uis_language() {
    use spectrum_references::{
        CitationStandard, DocLanguage, Endpoints, Http, RefError, Resolver, switch_standard,
    };

    let _one = LANGUAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let resolver = Resolver::new(Http::new(Endpoints::default()));
    let said = [Locale::ZhTw, Locale::ZhHk, Locale::ZhCn, Locale::EnAu].map(|locale| {
        spectrum_core::set_notice_locale(locale);
        // refused before anything is sent
        let local = runtime
            .block_on(resolver.record_from_url("http://127.0.0.1/x"))
            .unwrap_err();
        let switched = switch_standard(
            "\\documentclass{article}\n\\usepackage{cite}\n\\begin{document}\n\\end{document}\n",
            DocLanguage::Latex,
            CitationStandard::Apa7,
            false,
            &[],
            &[],
        )
        .unwrap();
        [
            local.to_string(),
            RefError::Cancelled.to_string(),
            switched.summary,
        ]
    });
    assert_eq!(
        said,
        [
            [
                "該連結指向這台電腦或區域網路，因此沒有開啟。",
                "已取消。",
                "已改為 APA 7，使用 natbib 與 BibTeX，apalike。已移除 cite。",
            ],
            [
                "該連結指向這台電腦或區域網絡，因此沒有開啟。",
                "已取消。",
                "已改為 APA 7，使用 natbib 與 BibTeX，apalike。已移除 cite。",
            ],
            [
                "该链接指向这台电脑或局域网，因此没有打开。",
                "已取消。",
                "已改为 APA 7，使用 natbib 与 BibTeX，apalike。已移除 cite。",
            ],
            [
                "That link points to this computer or the local network, so it wasn’t opened.",
                "Cancelled.",
                "Now APA 7 with natbib and BibTeX, apalike. Took out cite.",
            ],
        ]
    );
}
