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
            sheets(cx, window, &shell, &newer, &format!("{name}-{suffix}"));
        }
    }
}

/// Session 10e: the Update sheet over the workspace in each of its states.
fn sheets(
    cx: &mut VisualTestAppContext,
    window: gpui_kit::WindowHandle<gpui_kit::base::Root>,
    shell: &gpui_kit::Entity<spectrum_app::shell::ShellView>,
    newer: &str,
    suffix: &str,
) {
    use spectrum_app::update::{Handoff, Stage, close_sheet, show_sheet_for_test};
    use spectrum_core::update::Version;
    use spectrum_core::update::manifest::{Asset, Release};
    let release = Release {
        version: Version::parse(newer).unwrap(),
        published_at: Some("2026-12-01T00:00:00Z".into()),
        notes: vec![
            "Bidirectional Code ↔ Canvas sync across all 5 Diagram Composer studios.".into(),
            "Citation Standard switcher with automatic preamble rewrite & stale-code cleanup.".into(),
            "Sync-safe .spectrum/tex-build/ sweep for OneDrive & Windows.".into(),
        ],
        asset: Asset {
            url: format!(
                "https://github.com/Beyond3345/Spectrum/releases/download/v{newer}/Spectrum_{newer}_aarch64.app.tar.gz"
            ),
            sha256: "ab".repeat(32),
            size: 44_144_435,
        },
    };
    let cases = [
        ("ready", Some(release.clone()), Stage::Ready),
        (
            "downloading",
            Some(release.clone()),
            Stage::Downloading {
                done: 30_828_134,
                total: 44_144_435,
            },
        ),
        (
            "restart",
            Some(release.clone()),
            Stage::Restart(Handoff::Setup("Spectrum-setup.exe".into())),
        ),
        (
            "ineligible",
            Some(release.clone()),
            Stage::Ineligible(
                "Move Spectrum to Applications to update in place. This copy runs from a disk image or a quarantined folder that can’t be changed.".into(),
            ),
        ),
        (
            "fallback",
            None,
            Stage::PageOnly(
                "This release has no signed update, so it installs from its release page.".into(),
            ),
        ),
    ];
    for (state, release, stage) in cases {
        cx.update(|cx| {
            show_sheet_for_test(release, stage, cx);
            // the offscreen window draws on a notify, not on refresh_windows
            shell.update(cx, |_, cx| cx.notify());
        });
        save(cx, window, &format!("update-sheet-{state}-{suffix}"));
    }
    cx.update(close_sheet);
}
