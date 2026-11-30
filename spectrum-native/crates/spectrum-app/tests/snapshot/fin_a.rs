// Session fin-a's screens: a Files row dragged over a folder (its ring) and over a file (the line it would go
// before), then dropped, so the move runs through rename's path for real; and Save as template… from the
// editor's project menu (P30). At the default window and its narrowest (860 × 520, sidebar 200 px), light
// and dark.

use super::{
    AppPaths, ColourStyle, LATEX, Path, ThemeMode, VisualTestAppContext, open_shell_sized, save,
    set_theme, settle,
};
use gpui_kit::{Modifiers, MouseButton, point, px};

fn project(dir: &Path, name: &str) -> std::path::PathBuf {
    let root = dir.join(name).join("thesis-2026");
    let write = |rel: &str, text: &str| {
        let file = root.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write("main.tex", &LATEX.replace("\\end{document}", "\\input{intro}\n\\end{document}"));
    write("intro.tex", "\\section{Introduction}\n");
    write("refs.bib", "@book{knuth84, title={The TeXbook}}\n");
    write("chapters/methods.tex", "\\section{Methods}\n");
    write("figures/plot.png", "png");
    write(".spectrum/project.json", r#"{"id":"fin-a","name":"thesis-2026"}"#);
    root
}

/// The centre of a Files row: rows are 28 px with a 2 px gap under the sidebar's header.
fn row(ix: usize, sidebar: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    #[allow(clippy::cast_precision_loss)]
    let y = FIRST_ROW + ix as f32 * 30.;
    point(px(sidebar / 2.), px(y))
}

const FIRST_ROW: f32 = 173.;

pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (narrow, width, height) in [(false, 1280., 800.), (true, 860., 520.)] {
            let size = if narrow { "narrow-" } else { "" };
            let sidebar = if narrow { 200. } else { 268. };
            let root = project(dir, &format!("fin-a-{suffix}-{narrow}"));
            let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| {
                    w.open(Path::new("main.tex"), window, cx);
                    if narrow {
                        w.set_sidebar_width(sidebar, window, cx);
                    }
                    w.set_expanded(Path::new("chapters"), true, cx);
                });
            })
            .unwrap();
            for _ in 0..4 {
                settle(cx);
            }
            // rows: intro.tex, main.tex, refs.bib, chapters, methods.tex, figures
            let window_any: gpui_kit::AnyWindowHandle = window.into();
            let none = Modifiers::none();
            cx.simulate_mouse_down(window_any, row(2, sidebar), MouseButton::Left, none);
            let mut at = row(2, sidebar);
            at.y += px(12.);
            cx.simulate_mouse_move(window_any, at, MouseButton::Left, none);
            cx.simulate_mouse_move(window_any, row(3, sidebar), MouseButton::Left, none);
            cx.simulate_mouse_move(window_any, row(3, sidebar), MouseButton::Left, none);
            save(cx, window, &format!("files-drag-folder-{size}{suffix}"));
            cx.simulate_mouse_move(window_any, row(4, sidebar), MouseButton::Left, none);
            cx.simulate_mouse_move(window_any, row(4, sidebar), MouseButton::Left, none);
            save(cx, window, &format!("files-drag-before-{size}{suffix}"));
            cx.simulate_mouse_up(window_any, row(4, sidebar), MouseButton::Left, none);
            for _ in 0..6 {
                settle(cx);
            }
            assert!(
                root.join("chapters/refs.bib").is_file(),
                "the drop moved refs.bib into chapters"
            );
            let json = std::fs::read_to_string(root.join(".spectrum/project.json")).unwrap();
            assert!(json.contains(r#""refs.bib",
      "methods.tex""#), "the drop kept its place: {json}");
            save(cx, window, &format!("files-dropped-{size}{suffix}"));

            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.begin_save_as_template(window, cx));
            })
            .unwrap();
            for _ in 0..3 {
                settle(cx);
            }
            save(cx, window, &format!("save-template-{size}{suffix}"));
            // Save template makes it and closes the sheet
            let view = cx.read(|cx| workspace.read(cx).save_template_view().cloned()).unwrap();
            cx.update_window(window.into(), |_, window, cx| view.update(cx, |v, cx| v.save(window, cx)))
                .unwrap();
            for _ in 0..4 {
                settle(cx);
            }
            assert!(
                cx.read(|cx| workspace.read(cx).save_template_view().is_none()),
                "the template was saved"
            );
        }
    }
}
