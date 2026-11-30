// Session 11g-3's Tools › Versions: a project with five checkpoints (named, edited, before AI changes, after a
// compile, the first), at the default window and at its narrowest (860 × 520, sidebar 200 px), light and dark;
// then What changed for the latest, over the workspace, with a binary file in the list.

use super::{
    AppPaths, ColourStyle, LATEX, Path, ThemeMode, VisualTestAppContext, open_shell_sized, save,
    set_theme, settle,
};
use spectrum_git::history::{self, Reason};

fn project(dir: &Path, name: &str) -> std::path::PathBuf {
    let root = dir.join(name).join("thesis-2026");
    let write = |rel: &str, text: &[u8]| {
        let file = root.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write("main.tex", LATEX.as_bytes());
    write("refs.bib", b"@book{knuth84, title={The TeXbook}}\n");
    history::create(&root, "", Reason::Manual).unwrap();
    write(
        "main.tex",
        LATEX
            .replace("\\end{document}", "A second paragraph.\n\\end{document}")
            .as_bytes(),
    );
    history::create(&root, "", Reason::Compile).unwrap();
    write("intro.tex", b"\\section{Introduction}\nWhy this matters.\n");
    history::create(&root, "", Reason::BeforeAi).unwrap();
    write("intro.tex", b"\\section{Introduction}\nWhy this matters so much.\n");
    history::create(&root, "", Reason::Manual).unwrap();
    write(
        "main.tex",
        LATEX
            .replace("\\end{document}", "A second paragraph, longer now.\n\\input{intro}\n\\end{document}")
            .as_bytes(),
    );
    write("figures/logo.png", &[0x89, b'P', b'N', b'G', 0, 1, 2, 3]);
    history::create(&root, "Sent to my supervisor", Reason::Manual).unwrap();
    root
}

pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    use spectrum_app::checkpoints::CompareKind;
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (narrow, width, height) in [(false, 1280., 800.), (true, 860., 520.)] {
            let size = if narrow { "narrow-" } else { "" };
            let root = project(dir, &format!("checkpoints-{suffix}-{narrow}"));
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
                        w.set_sidebar_width(200., window, cx);
                    }
                    w.set_tools_tab(spectrum_theme::ToolsTab::Versions, window, cx);
                });
            })
            .unwrap();
            for _ in 0..4 {
                settle(cx);
            }
            save(cx, window, &format!("checkpoints-tab-{size}{suffix}"));

            let panel = cx
                .read(|cx| workspace.read(cx).checkpoints_panel().cloned())
                .unwrap();
            let latest = cx.read(|cx| panel.read(cx).checkpoints().unwrap()[0].id);
            cx.update(|cx| panel.update(cx, |p, cx| p.show_diff(CompareKind::Changes, latest, cx)));
            for _ in 0..4 {
                settle(cx);
            }
            cx.update(|cx| panel.update(cx, |p, cx| p.select_file("main.tex".into(), cx)));
            for _ in 0..4 {
                settle(cx);
            }
            save(cx, window, &format!("checkpoints-changes-{size}{suffix}"));
            cx.update(|cx| {
                panel.update(cx, |p, cx| p.select_file("figures/logo.png".into(), cx));
            });
            for _ in 0..4 {
                settle(cx);
            }
            if !narrow {
                save(cx, window, &format!("checkpoints-binary-{suffix}"));
            }
        }
    }
}
