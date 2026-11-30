// Session fin-e (AX2, AX3, AX4): the Assistant's review bar focused, Home's keyboard cursor, and the
// workspace with the command palette open on solid surfaces (Reduce Transparency), at the default
// size and the narrowest, light and dark.

use super::{AppPaths, ColourStyle, Path, SpectrumTheme, ThemeMode, VisualTestAppContext, app_paths, open_shell_sized, save, set_theme, settle};

const SIZES: [(&str, f32, f32); 2] = [("default", 1280., 800.), ("narrow", 860., 520.)];

pub(super) fn screens(cx: &mut VisualTestAppContext, _: &AppPaths, dir: &Path) {
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (name, width, height) in SIZES {
            let root = dir.join(format!("fin-e-{suffix}-{name}"));
            let paths = app_paths(&root);
            std::fs::create_dir_all(&paths.data_dir).unwrap();
            for project in ["Thesis draft", "Lab 1", "Lab 2", "Week 3 notes", "IEEE paper"] {
                spectrum_app::home::new_project(&paths, project).unwrap();
            }
            home_keys(cx, &paths, name, width, height, suffix);
            let project = paths.projects_dir.join("Thesis draft");
            review_bar(cx, &paths, &project, name, width, height, suffix);
            cx.update(|cx| SpectrumTheme::set_reduce_transparency(true, cx));
            solid(cx, &paths, &project, name, width, height, suffix);
            cx.update(|cx| SpectrumTheme::set_reduce_transparency(false, cx));
        }
    }
}

/// Home with the keyboard's cursor on the second row's tile (↓ then →).
fn home_keys(cx: &mut VisualTestAppContext, paths: &AppPaths, name: &str, width: f32, height: f32, suffix: &str) {
    let (window, _) = open_shell_sized(cx, paths.clone(), width, height);
    settle(cx);
    cx.simulate_keystrokes(window.into(), "right down");
    save(cx, window, &format!("home-keys-{name}-{suffix}"));
}

/// The Assistant with two changes offered and its review bar focused.
fn review_bar(cx: &mut VisualTestAppContext, paths: &AppPaths, project: &Path, name: &str, width: f32, height: f32, suffix: &str) {
    let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
    let project = project.to_path_buf();
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |s, cx| s.open_project(project, window, cx));
    })
    .unwrap();
    settle(cx);
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        workspace.update(cx, |w, cx| w.set_assistant_open(true, window, cx));
    })
    .unwrap();
    settle(cx);
    let panel = cx.read(|cx| workspace.read(cx).assistant()).unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        panel.update(cx, |p, cx| {
            p.set_changes(2, cx);
            p.focus_review(window, cx);
        });
    })
    .unwrap();
    save(cx, window, &format!("assistant-review-bar-{name}-{suffix}"));
}

/// Reduce Transparency: the workspace and the command palette over it, every surface solid.
fn solid(cx: &mut VisualTestAppContext, paths: &AppPaths, project: &Path, name: &str, width: f32, height: f32, suffix: &str) {
    let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
    let project = project.to_path_buf();
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |s, cx| s.open_project(project, window, cx));
    })
    .unwrap();
    settle(cx);
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        workspace.update(cx, |w, cx| w.set_assistant_open(true, window, cx));
    })
    .unwrap();
    settle(cx);
    cx.simulate_keystrokes(window.into(), "cmd-shift-p");
    save(cx, window, &format!("solid-palette-{name}-{suffix}"));
}
