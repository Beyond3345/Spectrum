// Session fin-h (IM11): a project just imported opens with the offer to tidy it with the agent, and
// the agent once it's taken (a new thread, the import-refine skill picked, the message unsent), at the
// default size and the narrowest, light and dark.

use super::{AppPaths, ColourStyle, Path, ThemeMode, VisualTestAppContext, app_paths, open_shell_sized, save, set_theme, settle};

const SIZES: [(&str, f32, f32); 2] = [("default", 1280., 800.), ("narrow", 860., 520.)];

pub(super) fn screens(cx: &mut VisualTestAppContext, _: &AppPaths, dir: &Path) {
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (name, width, height) in SIZES {
            let paths = app_paths(&dir.join(format!("fin-h-{suffix}-{name}")));
            std::fs::create_dir_all(&paths.data_dir).unwrap();
            let project = spectrum_app::home::new_project(&paths, "Imported paper").unwrap();
            let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
            cx.update_window(window.into(), |_, window, cx| {
                spectrum_app::workspace::offer_import_tidy(&project, cx);
                shell.update(cx, |s, cx| s.open_project(project.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            save(cx, window, &format!("import-offer-{name}-{suffix}"));
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.take_import_offer(window, cx));
            })
            .unwrap();
            settle(cx);
            save(cx, window, &format!("import-offer-taken-{name}-{suffix}"));
        }
    }
}
