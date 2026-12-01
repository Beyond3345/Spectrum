// Session fin-g: the maths preview over an align* block, drawn by this computer's TeX and PDFium and
// trimmed to the maths, at the default size and the narrowest, light and dark.

use super::{
    AppPaths, ColourStyle, Duration, LOOP_TEX, Path, SelectionSet, ThemeMode, VisualTestAppContext,
    maths_preview_on, open_shell_sized, save, set_theme, settle,
};

const SIZES: [(&str, f32, f32); 2] = [("default", 1280., 800.), ("narrow", 860., 520.)];

pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (name, width, height) in SIZES {
            let root = dir.join(format!("fin-g-{suffix}-{name}")).join("thesis-2026");
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join("main.tex"), LOOP_TEX).unwrap();
            let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            maths_preview_on(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update(|cx| {
                let editor = workspace.read(cx).editor().unwrap();
                editor.update(cx, |e, cx| {
                    let at = e.document().read(cx).buffer().text().find("\\text{Domain}").unwrap();
                    e.set_selections(SelectionSet::cursor(at), cx);
                });
            });
            // the preview waits for the cursor to rest (250 ms, on the test's clock)
            cx.advance_clock(Duration::from_millis(300));
            for _ in 0..400 {
                settle(cx);
                if cx.read(|cx| workspace.read(cx).maths_rendered() > 0) {
                    break;
                }
            }
            save(cx, window, &format!("maths-align-{name}-{suffix}"));
        }
    }
}
