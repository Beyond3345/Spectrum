// A4: an Assistant answer's edits in the editor with Review side by side under its note, then the same edits in
// the agent's review beside the editor; AG32's unfinished apply offered in the Local agents tab. At the default
// size and the narrowest, light and dark. No model is asked and no agent is listed.

use futures::StreamExt as _;
use spectrum_ai::assistant::Ask;
use spectrum_ai::{AssistantMessage, StopReason, StreamEvent};

use super::{AppPaths, ColourStyle, Path, ThemeMode, VisualTestAppContext, app_paths, open_shell_sized, save, set_theme, settle};

const SIZES: [(&str, f32, f32); 2] = [("default", 1280., 800.), ("narrow", 860., 520.)];
const MAIN: &str = "\\documentclass{article}\n\\begin{document}\nA function sends every element of its domain to exactly one element of its co-domain.\n\nThe questions below follow the course notes.\n\\end{document}\n";
const ANSWER: &str = "I tightened two sentences.\n<<<<<<< SEARCH\nA function sends every element of its domain to exactly one element of its co-domain.\n=======\nA function sends each element of its domain to exactly one element of its co-domain.\n>>>>>>> REPLACE\n<<<<<<< SEARCH\nThe questions below follow the course notes.\n=======\nThe questions below follow the course notes from week 3.\n>>>>>>> REPLACE\n";

pub(super) fn screens(cx: &mut VisualTestAppContext, _: &AppPaths, dir: &Path) {
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (name, width, height) in SIZES {
            let root = dir.join(format!("assistant-review-{suffix}-{name}"));
            let paths = app_paths(&root);
            std::fs::create_dir_all(&paths.data_dir).unwrap();
            let project = root.join("thesis");
            std::fs::create_dir_all(&project).unwrap();
            std::fs::write(project.join("main.tex"), MAIN).unwrap();
            let (window, shell) = open_shell_sized(cx, paths.clone(), width, height);
            cx.update_window(window.into(), |_, window, cx| {
                shell.update(cx, |s, cx| s.open_project(project.clone(), window, cx));
            })
            .unwrap();
            settle(cx);
            let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
            let sender = std::rc::Rc::new(std::cell::RefCell::new(None));
            let keep = sender.clone();
            cx.update(|cx| {
                workspace.update(cx, |w, _| {
                    w.set_assistant_source(std::rc::Rc::new(move |_, _| {
                        let (tx, rx) = futures::channel::mpsc::unbounded();
                        *keep.borrow_mut() = Some(tx);
                        rx.boxed()
                    }));
                });
            });
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| {
                    w.open(Path::new("main.tex"), window, cx);
                    w.set_assistant_open(true, window, cx);
                    if name == "narrow" {
                        w.set_sidebar_width(200., window, cx);
                    }
                });
            })
            .unwrap();
            settle(cx);
            let panel = cx.read(|cx| workspace.read(cx).assistant()).unwrap();
            cx.update(|cx| panel.update(cx, |p, cx| p.send(Ask::Chat("Tighten the opening.".into()), cx)));
            settle(cx);
            if let Some(tx) = sender.borrow_mut().take() {
                tx.unbounded_send(StreamEvent::TextDelta(ANSWER.into())).unwrap();
                let message = AssistantMessage { text: String::new(), tool_calls: Vec::new(), replay: None };
                tx.unbounded_send(StreamEvent::Stop { reason: StopReason::EndTurn, message }).unwrap();
            }
            settle(cx);
            save(cx, window, &format!("assistant-review-offer-{name}-{suffix}"));
            cx.update_window(window.into(), |_, window, cx| {
                workspace.update(cx, |w, cx| w.review_assistant_edits(1, window, cx));
            })
            .unwrap();
            for _ in 0..5 {
                settle(cx);
            }
            save(cx, window, &format!("assistant-review-agent-{name}-{suffix}"));

            // AG32: an apply 2.8 left unfinished in one of this project's sessions, offered in the Local agents tab
            let run = paths.data_dir.join("agents/runs/0123abcd-0123-4abc-8abc-0123456789ab");
            std::fs::create_dir_all(run.join("apply-1123abcd-0123-4abc-8abc-0123456789ab")).unwrap();
            let canonical = std::fs::canonicalize(&project).unwrap();
            std::fs::write(run.join("history.json"), serde_json::json!({ "root": canonical }).to_string()).unwrap();
            let journal = serde_json::json!({ "state": "partial", "files": [
                { "path": "main.tex", "before": null, "after": null, "applied": true },
                { "path": "figures/results-plot-final-version.png", "before": null, "after": null, "applied": false },
                { "path": "refs.bib", "before": null, "after": null, "applied": false },
            ] });
            std::fs::write(run.join("apply-1123abcd-0123-4abc-8abc-0123456789ab/journal.json"), journal.to_string()).unwrap();
            let agent = cx.read(|cx| workspace.read(cx).agent()).unwrap();
            cx.update(|cx| agent.update(cx, spectrum_app::agent::AgentPanel::show_leftovers_alone));
            for _ in 0..5 {
                settle(cx);
            }
            save(cx, window, &format!("agent-leftovers-{name}-{suffix}"));
        }
    }
}
