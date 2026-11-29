// Session 7c's Tools › Review: real runs of References and assets, Privacy and blind review and the AI review (a
// scripted model) on a small paper, at the default window and at its narrowest (860 × 520, sidebar 200 px), light
// and dark: the rows with their statuses, References' findings open, then the AI review's points.

use super::{
    AppPaths, ColourStyle, LATEX, Path, ThemeMode, VisualTestAppContext, open_shell_sized, save,
    set_theme, settle,
};

const REVIEW: &str = r#"{"summary": "A clear first draft; the method needs its assumptions stated.", "strengths": ["The aim is stated early"], "score": 6, "confidence": 3, "findings": [{"severity": "major", "category": "Logic", "file": "main.tex", "line": 9, "quote": "Let the inline maths flow", "issue": "The claim isn't supported by the data shown.", "suggestion": "Add the measurement or soften the claim."}, {"severity": "minor", "category": "Clarity", "file": "main.tex", "line": 4, "quote": "nothing here", "issue": "Define the abbreviation on first use.", "suggestion": ""}], "limits": ["Figures can't be seen from the source."]}"#;

pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    use futures::StreamExt as _;
    use spectrum_ai::{AssistantMessage, StopReason, StreamEvent};
    use spectrum_app::review::Check;
    use spectrum_references::review::Group;
    spectrum_app::runtime::init().unwrap();
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (narrow, width, height) in [(false, 1280., 800.), (true, 860., 520.)] {
            let root = dir
                .join(format!("review-{suffix}-{narrow}"))
                .join("thesis-2026");
            let main = LATEX.replace(
                "\\end{document}",
                "As \\cite{nobody99} shows. % TODO: tighten this\n\\end{document}",
            );
            for (rel, text) in [
                ("main.tex", main.as_str()),
                ("refs.bib", "@book{knuth84, title={The TeXbook}}\n"),
            ] {
                let file = root.join(rel);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, text).unwrap();
            }
            let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            cx.update(|cx| {
                workspace.update(cx, |w, _| {
                    w.set_assistant_source(std::rc::Rc::new(|_, _| {
                        let (tx, rx) = futures::channel::mpsc::unbounded();
                        tx.unbounded_send(StreamEvent::TextDelta(REVIEW.into()))
                            .unwrap();
                        tx.unbounded_send(StreamEvent::Stop {
                            reason: StopReason::EndTurn,
                            message: AssistantMessage {
                                text: String::new(),
                                tool_calls: Vec::new(),
                                replay: None,
                            },
                        })
                        .unwrap();
                        rx.boxed()
                    }));
                });
            });
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| {
                    w.open(Path::new("main.tex"), window, cx);
                    if narrow {
                        w.set_sidebar_width(200., window, cx);
                    }
                    w.set_tools_tab(spectrum_theme::ToolsTab::Review, window, cx);
                });
            })
            .unwrap();
            settle(cx);
            let panel = cx
                .read(|cx| workspace.read(cx).review_panel().cloned())
                .unwrap();
            let name = if narrow {
                format!("review-narrow-{suffix}")
            } else {
                format!("review-{suffix}")
            };
            save(cx, window, &format!("{name}-idle"));
            cx.update(|cx| {
                panel.update(cx, |p, cx| {
                    p.run(
                        vec![
                            Check::Group(Group::References),
                            Check::Group(Group::Privacy),
                            Check::Ai,
                        ],
                        cx,
                    );
                    p.set_open(Check::Group(Group::Privacy), false, cx);
                    p.set_open(Check::Ai, false, cx);
                });
            });
            for _ in 0..10 {
                settle(cx);
            }
            cx.update(|cx| {
                panel.update(cx, |p, cx| {
                    p.set_open(Check::Group(Group::References), true, cx);
                });
            });
            save(cx, window, &name);
            cx.update(|cx| {
                panel.update(cx, |p, cx| {
                    p.set_open(Check::Group(Group::References), false, cx);
                    p.set_open(Check::Ai, true, cx);
                    p.scroll_to_end();
                });
            });
            save(cx, window, &format!("{name}-ai"));
        }
    }
}
