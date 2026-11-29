// Session 11c: the To-dos tab on a project with 2.8.1's own files (to-dos in `.spectrum/todos`, groups in the
// project settings, marks in the source), in the workspace at its default size and at its narrowest (the 860 × 520
// window, the sidebar at 200 px), light and dark.

use super::{
    AppPaths, ColourStyle, Path, ThemeMode, VisualTestAppContext, open_shell_sized, save,
    set_theme, settle,
};

const MAIN: &str = r"\documentclass{article}
\usepackage{todonotes}
\begin{document}
\section{Background}
The EKV model describes weak inversion with one exponential.
\todo{Cite the EKV paper}
% TODO add the CD4007UB schematic figure
Below threshold the drain current depends exponentially on the gate voltage.
\end{document}
";

/// Three to-dos as 2.8.1 writes them: one on words in main.tex, one in a group with a note, one done.
const TODOS: [(&str, &str); 3] = [
    (
        "5b0c7d2e-1f3a-4c8b-9e6d-2a1b3c4d5e6f",
        r#"{"id":"5b0c7d2e-1f3a-4c8b-9e6d-2a1b3c4d5e6f","text":"Check the weak-inversion claim","done":false,"createdAt":"2026-03-01T10:00:00.000Z","updatedAt":"2026-03-01T10:00:00.000Z","link":{"file":"main.tex","line":5,"snippet":"The EKV model","col":4,"endLine":5,"endCol":13,"text":"EKV model"}}"#,
    ),
    (
        "7c1d8e3f-2a4b-4d9c-8f7e-3b2c4d5e6f70",
        r#"{"id":"7c1d8e3f-2a4b-4d9c-8f7e-3b2c4d5e6f70","text":"Spell out CMOS on first use","done":false,"createdAt":"2026-03-02T10:00:00.000Z","updatedAt":"2026-03-02T10:00:00.000Z","group":"g1","note":"Ask Dan whether the abstract counts as first use"}"#,
    ),
    (
        "8d2e9f40-3b5c-4eaf-9a8b-4c3d5e6f7081",
        r#"{"id":"8d2e9f40-3b5c-4eaf-9a8b-4c3d5e6f7081","text":"Add the bias table","done":true,"createdAt":"2026-03-03T10:00:00.000Z","updatedAt":"2026-03-04T10:00:00.000Z","link":{"doc":"main.tex","page":2}}"#,
    ),
];

pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    use spectrum_theme::SidebarTab;
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        let root = dir.join(format!("todos-{suffix}")).join("amplifier");
        let todos = root.join(".spectrum/todos");
        std::fs::create_dir_all(&todos).unwrap();
        std::fs::write(root.join("main.tex"), MAIN).unwrap();
        for (id, json) in TODOS {
            std::fs::write(todos.join(format!("{id}.json")), json).unwrap();
        }
        std::fs::write(
            root.join(".spectrum/settings.json"),
            r#"{"todoGroups":{"g1":{"name":"Spelling","order":1,"hue":1}}}"#,
        )
        .unwrap();
        for (name, width, height, sidebar) in [
            ("default", 1280., 800., None),
            ("narrow", 860., 520., Some(200.)),
        ] {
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
                    w.show_sidebar_tab(SidebarTab::Todos, window, cx);
                    if let Some(width) = sidebar {
                        w.set_sidebar_width(width, window, cx);
                    }
                });
            })
            .unwrap();
            settle(cx);
            std::thread::sleep(std::time::Duration::from_millis(600));
            settle(cx);
            let (mine, source) = cx.read(|cx| {
                let store = workspace.read(cx).todo_store().read(cx);
                (store.mine().len(), store.source().len())
            });
            assert_eq!(mine, 3, "2.8.1's to-do files are read");
            assert_eq!(source, 2, "the \\todo and the TODO comment are found");
            save(cx, window, &format!("todos-{name}-{suffix}"));
        }
    }
}
