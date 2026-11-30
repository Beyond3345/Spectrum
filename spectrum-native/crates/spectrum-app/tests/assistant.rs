//! The Assistant in the workspace with a scripted model (no network): an answer's edits shown as
//! hunks, Accept after a checkpoint, Reject, undo, and autocomplete's pause before it asks again.
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedSender;
use gpui_kit::base::Root;
use gpui_kit::{
    AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext, px, size,
};
use spectrum_ai::assistant::{Ask, QuickAction};
use spectrum_ai::{AssistantMessage, ModelRole, StopReason, StreamEvent};
use spectrum_app::actions::SuggestCompletion;
use spectrum_app::shell::ShellView;
use spectrum_app::workspace::WorkspaceView;
use spectrum_core::AppPaths;
use spectrum_editor::{EditorView, HunkEvent};
use spectrum_theme::{ColourStyle, ThemeMode};

const MAIN: &str = "\\documentclass{article}\n\\begin{document}\nA sentense with a typo.\n\nAnother pargraph here.\n\\end{document}\n";
const ANSWER: &str = "Fixed two typos.\n<<<<<<< SEARCH\nA sentense with a typo.\n=======\nA sentence with a typo.\n>>>>>>> REPLACE\n<<<<<<< SEARCH\nAnother pargraph here.\n=======\nAnother paragraph here.\n>>>>>>> REPLACE\n";

type Calls = Rc<RefCell<Vec<(ModelRole, UnboundedSender<StreamEvent>)>>>;

struct Setup<'a> {
    cx: &'a mut VisualTestContext,
    workspace: Entity<WorkspaceView>,
    calls: Calls,
    root: PathBuf,
    _dir: tempfile::TempDir,
}

fn open(cx: &mut TestAppContext) -> Setup<'_> {
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let root = base.join("project");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tex"), MAIN).unwrap();
    let data = base.join("data");
    std::fs::create_dir_all(&data).unwrap();
    // no compile after an Accept here: there may be no engine
    std::fs::write(
        data.join("settings.json"),
        r#"{"compileAfterApply": false}"#,
    )
    .unwrap();
    let paths = AppPaths::new(data.clone(), data.join("logs"), base.join("Spectrum"));
    cx.update(|cx| spectrum_app::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let mut shell = None;
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| ShellView::new(paths, window, cx));
        shell = Some(view.clone());
        Root::new(view, window, cx)
    });
    let shell = shell.unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1280.), px(800.)));
    let project = root.clone();
    cx.update(|window, cx| shell.update(cx, |s, cx| s.open_project(project, window, cx)));
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    let calls: Calls = Rc::default();
    let sink = calls.clone();
    cx.update(|_, cx| {
        workspace.update(cx, |w, _| {
            w.set_assistant_source(Rc::new(move |role, _| {
                let (tx, rx) = futures::channel::mpsc::unbounded();
                sink.borrow_mut().push((role, tx));
                rx.boxed()
            }));
        });
    });
    let mut setup = Setup {
        cx,
        workspace,
        calls,
        root,
        _dir: dir,
    };
    setup.wait(|w, _| w.editor().is_some());
    setup
}

impl Setup<'_> {
    fn wait(&mut self, done: impl Fn(&WorkspaceView, &gpui_kit::App) -> bool) {
        for _ in 0..200 {
            self.cx.executor().advance_clock(Duration::from_millis(50));
            self.cx.run_until_parked();
            let workspace = self.workspace.clone();
            if self.cx.read(|cx| done(workspace.read(cx), cx)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("timed out");
    }

    fn editor(&mut self) -> Entity<EditorView> {
        self.cx.read(|cx| self.workspace.read(cx).editor()).unwrap()
    }

    fn text(&mut self) -> String {
        let editor = self.editor();
        self.cx
            .read(|cx| editor.read(cx).document().read(cx).buffer().text())
    }

    fn answer(&mut self, call: usize, text: &str) {
        let calls = self.calls.borrow();
        let tx = &calls[call].1;
        tx.unbounded_send(StreamEvent::TextDelta(text.into()))
            .unwrap();
        let message = AssistantMessage {
            text: String::new(),
            tool_calls: Vec::new(),
            replay: None,
        };
        tx.unbounded_send(StreamEvent::Stop {
            reason: StopReason::EndTurn,
            message,
        })
        .unwrap();
        tx.close_channel();
    }

    fn press(&mut self, event: HunkEvent) {
        let editor = self.editor();
        self.cx
            .update(|_, cx| editor.update(cx, |e, cx| e.press_hunk(event, cx)));
    }
}

#[gpui_kit::test]
fn an_answers_edits_are_hunks_accepted_after_a_checkpoint_or_rejected(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    spectrum_app::runtime::init().unwrap();
    let mut s = open(cx);
    s.cx.update(|window, cx| {
        s.workspace
            .update(cx, |w, cx| w.set_assistant_open(true, window, cx));
    });
    let panel = s.cx.read(|cx| s.workspace.read(cx).assistant()).unwrap();
    s.cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.send(
                Ask::Quick {
                    action: QuickAction::Polish,
                    note: String::new(),
                },
                cx,
            );
        });
    });
    s.cx.run_until_parked();
    assert_eq!(s.calls.borrow()[0].0, ModelRole::Main);
    s.answer(0, ANSWER);
    s.cx.run_until_parked();

    let main = PathBuf::from("main.tex");
    assert_eq!(s.cx.read(|cx| s.workspace.read(cx).offered_in(&main)), 2);
    let editor = s.editor();
    let ids: Vec<u64> =
        s.cx.read(|cx| editor.read(cx).hunk_blocks().iter().map(|b| b.id).collect());
    assert_eq!(ids.len(), 2);
    assert_eq!(s.text(), MAIN, "nothing changes before Accept");

    // Accept saves the checkpoint first, then makes the edit
    s.press(HunkEvent::Accept(ids[0]));
    s.wait(|w, _| w.offered_in(&PathBuf::from("main.tex")) == 1);
    assert!(s.text().contains("A sentence with a typo."));
    let checkpoints = spectrum_git::history::list(&s.root).unwrap();
    assert_eq!(checkpoints.len(), 1);

    s.press(HunkEvent::Reject(ids[1]));
    s.cx.run_until_parked();
    assert_eq!(s.cx.read(|cx| s.workspace.read(cx).offered_in(&main)), 0);
    assert!(s.text().contains("Another pargraph here."));

    // an Accept is one undo step
    let document = s.cx.read(|cx| editor.read(cx).document().clone());
    s.cx.update(|_, cx| document.update(cx, |d, cx| d.undo(None, cx)));
    assert_eq!(s.text(), MAIN);
}

#[gpui_kit::test]
fn autocomplete_waits_for_the_keys_to_rest_and_tab_takes_it(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    spectrum_app::runtime::init().unwrap();
    let mut s = open(cx);
    let editor = s.editor();
    let at = MAIN.find("typo.").unwrap() + 5;
    s.cx.update(|window, cx| {
        editor.update(cx, |e, cx| {
            e.set_selections(spectrum_editor::SelectionSet::cursor(at), cx);
        });
        window.focus(&editor.focus_handle(cx), cx);
    });
    s.cx.dispatch_action(SuggestCompletion);
    s.cx.run_until_parked();
    let sent = |s: &mut Setup| s.cx.read(|cx| s.workspace.read(cx).suggestions_sent());
    assert_eq!(sent(&mut s), 1);
    assert_eq!(s.calls.borrow()[0].0, ModelRole::Fast);

    // typing gives it up; it asks again only once the keys have rested 600 ms
    s.cx.simulate_input(" It");
    s.cx.executor().advance_clock(Duration::from_millis(400));
    s.cx.run_until_parked();
    s.cx.simulate_input("s");
    s.cx.executor().advance_clock(Duration::from_millis(400));
    s.cx.run_until_parked();
    assert_eq!(sent(&mut s), 1, "still typing");
    s.cx.executor().advance_clock(Duration::from_millis(300));
    s.cx.run_until_parked();
    assert_eq!(sent(&mut s), 2);
    assert!(
        s.calls.borrow()[0].1.is_closed(),
        "the first request was stopped"
    );

    s.answer(1, " meaning is clear.");
    s.cx.run_until_parked();
    let ghost =
        s.cx.read(|cx| editor.read(cx).ghost_text().map(|g| g.text.clone()));
    assert_eq!(ghost.as_deref(), Some(" meaning is clear."));
    s.cx.simulate_keystrokes("tab");
    assert!(s.text().contains("typo. Its meaning is clear.\n"));
    s.cx.executor().advance_clock(Duration::from_secs(1));
    s.cx.run_until_parked();
    assert_eq!(sent(&mut s), 2, "taking it asks for nothing more");
}

/// AX3: the review bar's keys, 2.8's J K A R E and Escape, act on the changes in the editor.
#[gpui_kit::test]
fn the_review_keys_move_accept_edit_and_reject_without_a_mouse(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    spectrum_app::runtime::init().unwrap();
    let mut s = open(cx);
    s.cx.update(|window, cx| {
        s.workspace
            .update(cx, |w, cx| w.set_assistant_open(true, window, cx));
    });
    let panel = s.cx.read(|cx| s.workspace.read(cx).assistant()).unwrap();
    s.cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.send(
                Ask::Quick {
                    action: QuickAction::Polish,
                    note: String::new(),
                },
                cx,
            );
        });
    });
    s.cx.run_until_parked();
    s.answer(0, ANSWER);
    s.cx.run_until_parked();
    let main = PathBuf::from("main.tex");
    assert_eq!(s.cx.read(|cx| s.workspace.read(cx).offered_in(&main)), 2);
    let focus_review = |s: &mut Setup| {
        s.cx.update(|window, cx| panel.update(cx, |p, cx| p.focus_review(window, cx)));
    };
    let editor = s.editor();
    let caret_line = |s: &mut Setup| {
        s.cx.read(|cx| {
            let e = editor.read(cx);
            let head = e.selections().primary().head;
            e.document().read(cx).buffer().offset_to_point(head).line
        })
    };

    // Escape gives the editor focus back
    let editor_focused = |s: &mut Setup| {
        s.cx.update(|window, cx| editor.read(cx).focus_handle(cx).is_focused(window))
    };
    focus_review(&mut s);
    s.cx.simulate_keystrokes("escape");
    assert!(editor_focused(&mut s));

    // J on to the second change, K back to the first
    focus_review(&mut s);
    s.cx.simulate_keystrokes("j");
    assert_eq!(caret_line(&mut s), 4, "the second change's line");
    s.cx.simulate_keystrokes("k");
    assert_eq!(caret_line(&mut s), 2, "the first change's line");

    // E accepts (after the checkpoint) and selects the new text in the editor, which has focus
    s.cx.simulate_keystrokes("e");
    s.wait(|w, _| w.offered_in(&PathBuf::from("main.tex")) == 1);
    let (selected, focused) = s.cx.update(|window, cx| {
        let e = editor.read(cx);
        let range = e.selections().primary().range();
        let text = e.document().read(cx).buffer().slice(range).to_string();
        (text, e.focus_handle(cx).is_focused(window))
    });
    assert_eq!(selected, "A sentence with a typo.\n");
    assert!(focused, "the editor takes focus to edit the change");

    // R rejects the change at the caret, the next one; with none left the editor has focus again
    focus_review(&mut s);
    s.cx.simulate_keystrokes("r");
    s.cx.run_until_parked();
    assert_eq!(s.cx.read(|cx| s.workspace.read(cx).offered_in(&main)), 0);
    assert!(s.text().contains("Another pargraph here."));
    assert!(editor_focused(&mut s));
}

#[gpui_kit::test]
fn review_side_by_side_moves_an_answers_edits_to_the_agents_review(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    spectrum_app::runtime::init().unwrap();
    let mut s = open(cx);
    s.cx.update(|window, cx| {
        s.workspace
            .update(cx, |w, cx| w.set_assistant_open(true, window, cx));
    });
    let panel = s.cx.read(|cx| s.workspace.read(cx).assistant()).unwrap();
    s.cx.update(|_, cx| panel.update(cx, |p, cx| p.send(Ask::Chat("Fix the typos".into()), cx)));
    s.cx.run_until_parked();
    s.answer(0, ANSWER);
    s.cx.run_until_parked();
    let main = PathBuf::from("main.tex");
    assert_eq!(s.cx.read(|cx| s.workspace.read(cx).offered_in(&main)), 2);

    // the answer's hunks leave the editor for the agent's review, opened once its tray is read
    s.cx.update(|window, cx| {
        s.workspace
            .update(cx, |w, cx| w.review_assistant_edits(1, window, cx));
    });
    s.wait(|w, cx| w.agent().is_some_and(|p| p.read(cx).reviewing()));
    assert_eq!(s.cx.read(|cx| s.workspace.read(cx).offered_in(&main)), 0);
    let editor = s.editor();
    assert!(s.cx.read(|cx| editor.read(cx).hunk_blocks().is_empty()));
    assert_eq!(s.text(), MAIN, "nothing changes before Accept");
    let agent = s.cx.read(|cx| s.workspace.read(cx).agent()).unwrap();
    let tray = s.cx.read(|cx| agent.read(cx).tray().to_vec());
    assert_eq!(tray.len(), 1);
    assert_eq!(
        (tray[0].path.as_str(), tray[0].counts()),
        ("main.tex", (2, 2))
    );

    // each applied or rejected as the agent's are, after one checkpoint
    s.cx.update(|_, cx| agent.update(cx, |p, cx| p.apply_hunk(0, 0, None, cx)));
    s.wait(|w, cx| {
        w.agent().is_some_and(|p| {
            p.read(cx)
                .tray()
                .first()
                .is_some_and(|c| c.counts() == (1, 1))
        })
    });
    assert!(s.text().contains("A sentence with a typo."));
    s.cx.update(|_, cx| agent.update(cx, |p, cx| p.reject_hunk(0, 0, cx)));
    s.wait(|w, cx| w.agent().is_some_and(|p| p.read(cx).tray().is_empty()));
    assert!(s.text().contains("Another pargraph here."));
    assert_eq!(spectrum_git::history::list(&s.root).unwrap().len(), 1);
}
