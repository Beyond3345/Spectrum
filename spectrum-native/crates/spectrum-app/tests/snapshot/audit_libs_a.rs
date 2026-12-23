// The audit's lane libs-a: the PDF pane before and during the first compile, a message with the Compile menu
// up and without, the keyboard's ring and a yellow accent, at the default window and its smallest.

use super::{
    AppPaths, ColourStyle, Path, ThemeMode, VisualTestAppContext, mockup_project, open_shell_sized,
    save, set_theme,
};
use gpui_kit::Focusable as _;
use spectrum_theme::{Accent, SpectrumTheme};

pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    let project = mockup_project(dir);
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        for (size, width, height) in [("default", 1280., 800.), ("narrow", 860., 520.)] {
            set_theme(cx, mode, ColourStyle::Spectrum);
            let name = |what: &str| format!("libs-a-{what}-{size}-{suffix}");
            let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(project.clone(), window, cx));
            })
            .unwrap();
            save(cx, window, &name("no-pdf"));
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update(|cx| workspace.update(cx, |w, cx| w.set_compiling(true, cx)));
            save(cx, window, &name("compiling"));
            cx.update(|cx| workspace.update(cx, |w, cx| w.set_compiling(false, cx)));
            let notice = spectrum_core::UserNotice::new(
                "The compile didn’t finish cleanly",
                "1 error in the log.",
            );
            cx.update_window(window.into(), |_, window, cx| {
                spectrum_ui::show_notice(window, cx, &notice, spectrum_ui::Tone::Error);
            })
            .unwrap();
            save(cx, window, &name("message"));
            cx.update(|cx| workspace.update(cx, spectrum_app::workspace::WorkspaceView::toggle_compile_menu));
            save(cx, window, &name("message-menu"));
            cx.update(|cx| workspace.update(cx, spectrum_app::workspace::WorkspaceView::toggle_compile_menu));
            // the keys' ring, on the PDF pane's Compile
            cx.update_window(window.into(), |_, window, cx| {
                window.activate_window();
                workspace.read(cx).pdf().focus_handle(cx).focus(window, cx);
            })
            .unwrap();
            cx.simulate_keystrokes(window.into(), "tab");
            save(cx, window, &name("ring"));

            // a bright accent: its label, and words and the ring in it
            let bright = AppPaths::new(
                dir.join("yellow"),
                dir.join("yellow-logs"),
                dir.join("Spectrum"),
            );
            std::fs::create_dir_all(dir.join("yellow")).unwrap();
            std::fs::write(bright.settings_file(), r#"{ "accent": "yellow" }"#).unwrap();
            cx.update(|cx| SpectrumTheme::set_accent(Accent::from_setting("yellow", ""), cx));
            let (window, shell) = open_shell_sized(cx, bright, width, height);
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(project.clone(), window, cx));
            })
            .unwrap();
            save(cx, window, &name("yellow"));
            cx.update(|cx| SpectrumTheme::set_accent(Accent::CalmSlate, cx));
        }
    }
}
