// Session 10a: Blueprint 14's entry points for a newer Spectrum — the sage pill before Compile in the
// workspace and the slim banner above Home's projects — at the default size and the narrowest (the
// 860 × 520 window, the sidebar at 200 px), light and dark.

use super::{
    AppPaths, ColourStyle, Path, ThemeMode, VisualTestAppContext, mockup_project, open_shell_sized,
    save, set_theme, settle,
};

pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    use spectrum_core::update::{UpdateCheck, now_ms};
    let current = spectrum_app::update::current();
    let newer = format!("{}.{}.0", current.major, current.minor + 1);
    let project = mockup_project(&dir.join("update"));
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        cx.update(|cx| {
            spectrum_app::update::set_for_test(
                UpdateCheck {
                    checked_at: Some(now_ms()),
                    version: newer.clone(),
                    ..UpdateCheck::default()
                },
                cx,
            );
        });
        for (name, width, height, sidebar) in [
            ("default", 1280., 800., None),
            ("narrow", 860., 520., Some(200.)),
        ] {
            let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
            settle(cx);
            save(cx, window, &format!("update-banner-{name}-{suffix}"));
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(project.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| {
                    w.open(Path::new("main.tex"), window, cx);
                    if let Some(width) = sidebar {
                        w.set_sidebar_width(width, window, cx);
                    }
                });
            })
            .unwrap();
            settle(cx);
            assert!(cx.read(spectrum_app::update::notice).is_some(), "the pill shows");
            save(cx, window, &format!("update-pill-{name}-{suffix}"));
        }
    }
}
