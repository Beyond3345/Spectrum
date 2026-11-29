// Session 5d: Check grammar in the PDF's place (English checked by Harper, a German paragraph waiting for
// LanguageTool, a Korean one with no checker) and Settings › Spelling & grammar's languages and
// LanguageTool rows, at the default window and its smallest (860 × 520), light and dark.
// `SPECTRUM_SNAPSHOT=grammar` renders these alone. (Included by `snapshot.rs` into `mod mac::grammar`.)

use super::{
    ColourStyle, Path, ThemeMode, VisualTestAppContext, app_paths, open_shell_sized,
    save, set_theme, settle,
};
use std::time::Duration;

const MAIN: &str = r"\documentclass{article}
\usepackage[ngerman,english]{babel}
\title{Field Notes}
\begin{document}
\section{Method}
This are the readings we took at the the river mouth over three weeks. Each sample were dried and weighed before it was logged.

\begin{otherlanguage}{ngerman}
Die Proben wurden jeden Morgen genommen und im Labor getrocknet.
\end{otherlanguage}

\foreignlanguage{korean}{시료는 매일 아침 채취했습니다.}
\end{document}
";

pub(super) fn grammar(cx: &mut VisualTestAppContext, dir: &Path) {
    use spectrum_app::settings::catalogue::Pane;
    cx.update(spectrum_editor::init);
    spectrum_app::runtime::init().unwrap();
    let paths = app_paths(&dir.join("grammar"));
    std::fs::create_dir_all(&paths.data_dir).unwrap();
    std::fs::write(
        paths.settings_file(),
        r#"{ "languages": ["en-AU", "de", "ko"] }"#,
    )
    .unwrap();
    let root = dir.join("grammar-project").join("field-notes");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tex"), MAIN).unwrap();
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (name, (width, height)) in [("default", (1280., 800.)), ("narrow", (860., 520.))] {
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
                    w.set_grammar_open(true, window, cx);
                });
            })
            .unwrap();
            // Harper and detection run in the background
            for _ in 0..40 {
                settle(cx);
                let done = cx.read(|cx| {
                    workspace.read(cx).grammar().is_some_and(|p| {
                        *p.read(cx).state() == spectrum_app::grammar::State::Done
                    })
                });
                if done {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let issues = cx.read(|cx| {
                workspace
                    .read(cx)
                    .grammar()
                    .map_or(0, |p| p.read(cx).issues().len())
            });
            assert!(issues > 0, "Harper found nothing in the English paragraph");
            save(cx, window, &format!("grammar-workspace-{name}-{suffix}"));

            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.show_settings(Some(Pane::Language), window, cx));
            })
            .unwrap();
            settle(cx);
            save(cx, window, &format!("settings-language-{name}-{suffix}"));
        }
    }
}
