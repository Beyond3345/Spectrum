// Session fin-c's screens: `\cite{` completion with the Zotero library's items under the project's keys
// (Z4) in the editor at its default width and the editor pane's narrowest (280 px), and the syntax check's
// sheet before compiling (LS7) at the default window and its smallest (860 × 520), light and dark.

use super::{
    AppPaths, ColourStyle, EDITOR_WIDTH, Language, Path, ThemeMode, VisualTestAppContext,
    open_editor, open_shell_sized, save, set_theme, settle,
};
use spectrum_editor::{CompletionItem, CompletionKind};

const CITE: &str = "\\documentclass{article}\n\\begin{document}\nAttention, as in \\cite{vas}, is all.\n\\end{document}\n";

fn library_item(key: &str, title: &str, detail: &str) -> CompletionItem {
    let mut item = CompletionItem::new(key, CompletionKind::Citation, CITE.find("vas}").unwrap())
        .detail(detail);
    item.filter = Some(format!("{key} {title}"));
    item.documentation = Some(title.into());
    item.library = Some(format!("K{key}"));
    item
}

pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (size, width) in [("default", 820.), ("narrow", 280.)] {
            EDITOR_WIDTH.set(width);
            let (window, editor) = open_editor(cx, CITE, Language::Latex, "}, is all");
            cx.update(|cx| editor.update(cx, |v, cx| v.show_completions(false, cx)));
            settle(cx);
            let at = CITE.find("}, is all").unwrap();
            let own = CompletionItem::new("vasquez2019", CompletionKind::Citation, at - 3)
                .detail("Vasquez 2019");
            cx.update(|cx| {
                editor.update(cx, |v, cx| {
                    v.add_server_completions(at, vec![own], cx);
                    v.add_library_completions(
                        at,
                        vec![
                            library_item(
                                "vaswani2017",
                                "Attention Is All You Need",
                                "Vaswani 2017",
                            ),
                            library_item(
                                "vasilescu2021-a-much-longer-key",
                                "A study whose key and title run on past the list's edge",
                                "Vasilescu 2021",
                            ),
                        ],
                        cx,
                    );
                });
            });
            settle(cx);
            assert_eq!(
                cx.read(|cx| editor.read(cx).completion_labels()).len(),
                3,
                "the project's key, then Zotero's"
            );
            save(cx, window, &format!("editor-zotero-completion-{size}-{suffix}"));
        }
        EDITOR_WIDTH.set(820.);

        for (size, width, height) in [("default", 1280., 800.), ("narrow", 860., 520.)] {
            let root = dir.join(format!("fin-c-{suffix}-{size}")).join("thesis-2026");
            let write = |rel: &str, text: &str| {
                let file = root.join(rel);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, text).unwrap();
            };
            let mut main = String::from(
                "\\documentclass{article}\n\\begin{document}\n\\section{Energy\n\\input{chapters/intro}\n\\begin{itemize}\n\\item One\n\\end{enumerate}\n",
            );
            for n in 0..6 {
                use std::fmt::Write as _;
                let _ = writeln!(main, "Paragraph {n} ends here }}");
            }
            main.push_str("\\end{document}\n");
            write("main.tex", &main);
            write(
                "chapters/intro.tex",
                "Why energy matters }, and how it is kept.\n",
            );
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
                    w.compile(false, window, cx);
                });
            })
            .unwrap();
            for _ in 0..40 {
                settle(cx);
                if cx.read(|cx| workspace.read(cx).syntax_question().is_some()) {
                    break;
                }
            }
            assert!(
                cx.read(|cx| workspace.read(cx).syntax_question().is_some()),
                "the check asks"
            );
            save(cx, window, &format!("syntax-check-{size}-{suffix}"));
        }
    }
}
