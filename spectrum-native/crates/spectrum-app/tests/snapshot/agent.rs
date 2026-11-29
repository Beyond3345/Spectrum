// Session 6e: the agent workspace in the PDF's place: the start screen, a thread with tool cards, the answer and
// the changes tray, and the review with an overlap, at the default size and at the narrowest (860 × 520, the
// sidebar at 200 px), light and dark. A scripted model answers; nothing goes to the network.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use futures::StreamExt as _;
use spectrum_ai::agent::Model;
use spectrum_ai::{AssistantMessage, EventStream, Request, StopReason, StreamEvent, ToolCall};

use super::{
    AppPaths, ColourStyle, Path, ThemeMode, VisualTestAppContext, open_shell_sized, save,
    set_theme, settle,
};

const MAIN: &str = r"\documentclass{article}
\begin{document}
\section{Results}
The amplifier's gain matches the model within 3\% across the band.
Below threshold the drain current depends exponentially on the voltage (\parencite{tiCd4007ub2003}).
\end{document}
";

struct Script(Mutex<VecDeque<AssistantMessage>>);

impl Model for Script {
    fn stream(&self, _: Request) -> EventStream {
        let message = self.0.lock().unwrap().pop_front().unwrap_or(AssistantMessage {
            text: "Nothing more.".into(),
            tool_calls: Vec::new(),
            replay: None,
        });
        let reason = if message.tool_calls.is_empty() {
            StopReason::EndTurn
        } else {
            StopReason::ToolUse
        };
        let mut events = Vec::new();
        if !message.text.is_empty() {
            events.push(StreamEvent::TextDelta(message.text.clone()));
        }
        events.push(StreamEvent::Stop { reason, message });
        futures::stream::iter(events).boxed()
    }

    fn key(&self) -> String {
        "snapshot\nscripted".into()
    }

    fn name(&self) -> String {
        "scripted".into()
    }

    fn reads_images(&self) -> futures::future::BoxFuture<'_, bool> {
        Box::pin(async { false })
    }
}

fn call(name: &str, arguments: serde_json::Value) -> AssistantMessage {
    AssistantMessage {
        text: String::new(),
        tool_calls: vec![ToolCall {
            id: format!("call-{name}"),
            name: name.to_owned(),
            arguments,
        }],
        replay: None,
    }
}

fn script() -> Arc<dyn Model> {
    Arc::new(Script(Mutex::new(VecDeque::from([
        call("search_text", serde_json::json!({ "query": "tiCd4007ub2003" })),
        call(
            "edit_file",
            serde_json::json!({
                "path": "main.tex",
                "old": "(\\parencite{tiCd4007ub2003})",
                "new": "(\\parencite{ti_cd4007ub_2003})",
            }),
        ),
        AssistantMessage {
            text: "The key in `main.tex` didn’t match the bibliography’s `ti_cd4007ub_2003`, so the citation was undefined. I changed the key on line 5; review it in the tray below.".into(),
            tool_calls: Vec::new(),
            replay: None,
        },
    ]))))
}

pub(super) fn screens(cx: &mut VisualTestAppContext, paths: &AppPaths, dir: &Path) {
    for (suffix, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        set_theme(cx, mode, ColourStyle::Spectrum);
        for (name, width, height, sidebar) in [
            ("default", 1280., 800., None),
            ("narrow", 860., 520., Some(200.)),
        ] {
            let root = dir.join(format!("agent-{name}-{suffix}")).join("amplifier");
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join("main.tex"), MAIN).unwrap();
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
                    w.set_agent_model(script(), cx);
                    w.set_agent_open(true, window, cx);
                    if let Some(width) = sidebar {
                        w.set_sidebar_width(width, window, cx);
                    }
                });
            })
            .unwrap();
            settle(cx);
            save(cx, window, &format!("agent-start-{name}-{suffix}"));

            let panel = cx.read(|cx| workspace.read(cx).agent()).unwrap();
            cx.update(|cx| {
                panel.update(cx, |p, cx| {
                    p.send_message("Fix the undefined citation on line 5.", cx);
                });
            });
            for _ in 0..100 {
                settle(cx);
                if cx.read(|cx| !panel.read(cx).is_running() && !panel.read(cx).tray().is_empty()) {
                    break;
                }
            }
            assert_eq!(cx.read(|cx| panel.read(cx).tray().len()), 1, "the change waits in the tray");
            save(cx, window, &format!("agent-thread-{name}-{suffix}"));

            // the user edits the same line before reviewing: the review offers Keep mine and the rest
            std::fs::write(root.join("main.tex"), MAIN.replace("depends exponentially", "rises exponentially")).unwrap();
            settle(cx);
            cx.update(|cx| panel.update(cx, spectrum_app::agent::AgentPanel::refresh_tray));
            settle(cx);
            cx.update_window(window.into(), |_, window, cx| {
                panel.update(cx, |p, cx| p.open_review(window, cx));
            })
            .unwrap();
            save(cx, window, &format!("agent-review-{name}-{suffix}"));
        }
    }
}
