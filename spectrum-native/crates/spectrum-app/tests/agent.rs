//! The agent workspace with a scripted model (no network): a turn's proposal waits in the tray, the thread
//! is kept in 2.8's chat file, Apply all saves one "Before AI changes" checkpoint and writes the file, an
//! overlap with the user's edits keeps theirs on Keep mine, a proposed deletion goes to the Bin, and Reject
//! all leaves the files alone.
#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::StreamExt as _;
use futures::future::BoxFuture;
use gpui_kit::base::Root;
use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use spectrum_ai::agent::Model;
use spectrum_ai::{AssistantMessage, EventStream, Request, StopReason, StreamEvent, ToolCall};
use spectrum_app::agent::AgentPanel;
use spectrum_app::shell::ShellView;
use spectrum_app::workspace::WorkspaceView;
use spectrum_core::AppPaths;
use spectrum_theme::{ColourStyle, ThemeMode};

/// Each call's reply: a tool call or the last words.
enum Reply {
    Call(&'static str, Value),
    Text(&'static str),
}

struct Script(Mutex<VecDeque<Reply>>);

impl Model for Script {
    fn stream(&self, _: Request) -> EventStream {
        let (reason, message) = match self.0.lock().unwrap().pop_front() {
            Some(Reply::Call(name, arguments)) => (
                StopReason::ToolUse,
                AssistantMessage {
                    text: String::new(),
                    tool_calls: vec![ToolCall {
                        id: format!("call-{name}"),
                        name: name.to_owned(),
                        arguments,
                    }],
                    replay: None,
                },
            ),
            Some(Reply::Text(text)) => (
                StopReason::EndTurn,
                AssistantMessage {
                    text: text.to_owned(),
                    tool_calls: Vec::new(),
                    replay: None,
                },
            ),
            None => (
                StopReason::EndTurn,
                AssistantMessage {
                    text: "Nothing more.".into(),
                    tool_calls: Vec::new(),
                    replay: None,
                },
            ),
        };
        let mut events = Vec::new();
        if !message.text.is_empty() {
            events.push(StreamEvent::TextDelta(message.text.clone()));
        }
        events.push(StreamEvent::Stop { reason, message });
        futures::stream::iter(events).boxed()
    }

    fn key(&self) -> String {
        "test\nscripted".into()
    }

    fn name(&self) -> String {
        "scripted".into()
    }

    fn reads_images(&self) -> BoxFuture<'_, bool> {
        Box::pin(async { false })
    }
}

const NOTES: &str = "First line.\nA sentense with a typo.\nLast line.\n";

struct Setup<'a> {
    cx: &'a mut VisualTestContext,
    shell: Entity<ShellView>,
    workspace: Entity<WorkspaceView>,
    panel: Entity<AgentPanel>,
    root: PathBuf,
    _dir: tempfile::TempDir,
}

/// Where these tests' deletions go: never the Bin of whoever runs them.
fn test_bin() -> &'static std::path::Path {
    static BIN: std::sync::LazyLock<PathBuf> = std::sync::LazyLock::new(|| {
        let bin = tempfile::tempdir().unwrap().keep();
        spectrum_app::file_ops::bin_into(bin.clone());
        bin
    });
    &BIN
}

fn open(cx: &mut TestAppContext, replies: Vec<Reply>) -> Setup<'_> {
    cx.executor().allow_parking();
    let _ = spectrum_app::runtime::init();
    test_bin();
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let root = base.join("project");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("notes.txt"), NOTES).unwrap();
    std::fs::write(root.join("old.txt"), "Not needed.\n").unwrap();
    let data = base.join("data");
    std::fs::create_dir_all(&data).unwrap();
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
    let shell_view = shell.clone();
    cx.update(|window, cx| shell.update(cx, |s, cx| s.open_project(project, window, cx)));
    let workspace = cx.read(|cx| shell.read(cx).workspace()).unwrap();
    let model: Arc<dyn Model> = Arc::new(Script(Mutex::new(replies.into())));
    cx.update(|window, cx| {
        workspace.update(cx, |w, cx| {
            w.set_agent_model(model, cx);
            w.set_agent_open(true, window, cx);
        });
    });
    let panel = cx.read(|cx| workspace.read(cx).agent()).unwrap();
    Setup {
        cx,
        shell: shell_view,
        workspace,
        panel,
        root,
        _dir: dir,
    }
}

impl Setup<'_> {
    fn wait(&mut self, what: &str, done: impl Fn(&AgentPanel, &PathBuf) -> bool) {
        for _ in 0..400 {
            self.cx.executor().advance_clock(Duration::from_millis(50));
            self.cx.run_until_parked();
            let panel = self.panel.clone();
            if self.cx.read(|cx| done(panel.read(cx), &self.root)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let panel = self.panel.clone();
        let state = self.cx.read(|cx| {
            let p = panel.read(cx);
            format!(
                "running {} messages {:?}",
                p.is_running(),
                p.thread().messages
            )
        });
        panic!("timed out waiting for {what}: {state}");
    }

    fn send(&mut self, text: &str) {
        let panel = self.panel.clone();
        self.cx
            .update(|_, cx| panel.update(cx, |p, cx| p.send_message(text, cx)));
        self.wait("the turn to end", |p, _| !p.is_running());
    }

    fn checkpoints(&self) -> usize {
        spectrum_git::history::list(&self.root)
            .unwrap_or_default()
            .iter()
            .filter(|c| c.label == "Before AI changes")
            .count()
    }
}

fn read(root: &std::path::Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_default()
}

#[gpui_kit::test]
fn a_proposal_waits_in_the_tray_and_apply_all_writes_it_after_one_checkpoint(
    cx: &mut TestAppContext,
) {
    let mut s = open(
        cx,
        vec![
            Reply::Call(
                "edit_file",
                json!({ "path": "notes.txt", "old": "A sentense with a typo.", "new": "A sentence with a typo." }),
            ),
            Reply::Text("Fixed the typo."),
        ],
    );
    s.send("Fix the typo in notes.txt");
    s.wait("the tray", |p, _| p.tray().len() == 1);
    assert_eq!(
        read(&s.root, "notes.txt"),
        NOTES,
        "nothing written before the review"
    );
    let thread = s.cx.read(|cx| s.panel.read(cx).thread().clone());
    assert!(thread.agent);
    assert_eq!(thread.messages.len(), 2);
    assert_eq!(thread.messages[1].content, "Fixed the typo.");
    let id = thread.id.clone();
    s.wait("the thread file", move |_, root| {
        root.join(".spectrum/chats")
            .join(format!("{id}.json"))
            .exists()
    });
    // the Agent button's dot says there is something to review
    let dot = s.cx.read(|cx| s.workspace.read(cx).agent_dot(cx));
    assert_eq!(dot, Some(spectrum_app::agent::Dot::Review));

    let panel = s.panel.clone();
    s.cx.update(|_, cx| panel.update(cx, |p, cx| p.settle_all(true, cx)));
    s.wait("the write", |p, root| {
        p.tray().is_empty() && read(root, "notes.txt").contains("sentence")
    });
    assert_eq!(
        read(&s.root, "notes.txt"),
        "First line.\nA sentence with a typo.\nLast line.\n"
    );
    assert_eq!(s.checkpoints(), 1, "one Before AI changes checkpoint");
}

#[gpui_kit::test]
fn keep_mine_keeps_the_users_overlapping_edit_and_a_deletion_goes_to_the_bin(
    cx: &mut TestAppContext,
) {
    let mut s = open(
        cx,
        vec![
            Reply::Call(
                "edit_file",
                json!({ "path": "notes.txt", "old": "A sentense with a typo.", "new": "A sentence with a typo." }),
            ),
            Reply::Call("delete_file", json!({ "path": "old.txt" })),
            Reply::Text("Fixed the typo and removed old.txt."),
        ],
    );
    s.send("Tidy up");
    s.wait("the tray", |p, _| p.tray().len() == 2);
    // the user changes the same line before reviewing
    std::fs::write(
        s.root.join("notes.txt"),
        "First line.\nMy own words.\nLast line.\n",
    )
    .unwrap();
    let panel = s.panel.clone();
    s.cx.update(|_, cx| panel.update(cx, AgentPanel::refresh_tray));
    s.wait("the overlap", |p, _| {
        p.tray()
            .iter()
            .any(spectrum_app::agent::tray::TrayChange::overlaps)
    });
    s.cx.update(|window, cx| panel.update(cx, |p, cx| p.open_review(window, cx)));
    s.cx.run_until_parked();
    // the review lists the change first, then the deletion: Keep mine on the change
    s.cx.update(|_, cx| panel.update(cx, |p, cx| p.reject_hunk(0, 0, cx)));
    s.wait("the change closed", |p, _| p.tray().len() == 1);
    assert_eq!(
        read(&s.root, "notes.txt"),
        "First line.\nMy own words.\nLast line.\n"
    );
    s.cx.update(|_, cx| panel.update(cx, |p, cx| p.settle_all(true, cx)));
    s.wait("the deletion", |p, root| {
        p.tray().is_empty() && !root.join("old.txt").exists()
    });
    let binned = std::fs::read_dir(test_bin())
        .unwrap()
        .any(|place| place.unwrap().path().join("old.txt").exists());
    assert!(binned, "the deleted file is in the Bin");
    assert_eq!(s.checkpoints(), 1);
}

#[gpui_kit::test]
fn reject_all_leaves_the_files_alone(cx: &mut TestAppContext) {
    let mut s = open(
        cx,
        vec![
            Reply::Call(
                "edit_file",
                json!({ "path": "notes.txt", "old": "Last line.", "new": "The end." }),
            ),
            Reply::Text("Changed the last line."),
        ],
    );
    s.send("Change the ending");
    s.wait("the tray", |p, _| p.tray().len() == 1);
    let panel = s.panel.clone();
    s.cx.update(|_, cx| panel.update(cx, |p, cx| p.settle_all(false, cx)));
    s.wait("the tray to empty", |p, _| p.tray().is_empty());
    assert_eq!(read(&s.root, "notes.txt"), NOTES);
    assert_eq!(s.checkpoints(), 0);
}

/// panels-22: Reject all pressed while the save that ended the turn is still being written.
#[gpui_kit::test]
fn a_change_settled_during_a_save_stays_settled(cx: &mut TestAppContext) {
    let mut s = open(
        cx,
        vec![
            Reply::Call(
                "edit_file",
                json!({ "path": "notes.txt", "old": "Last line.", "new": "The end." }),
            ),
            Reply::Text("Changed the last line."),
        ],
    );
    let panel = s.panel.clone();
    s.cx.update(|_, cx| panel.update(cx, |p, cx| p.send_message("Change the ending", cx)));
    // on, one step at a time, until the turn has ended: its save has yet to be written
    let ended = |s: &mut Setup| {
        s.cx.read(|cx| !panel.read(cx).is_running() && panel.read(cx).tray().len() == 1)
    };
    for _ in 0..100_000 {
        if ended(&mut s) {
            break;
        }
        if !s.cx.executor().tick() {
            s.cx.executor().advance_clock(Duration::from_millis(20));
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert!(ended(&mut s), "the turn ended with its change in the tray");
    s.cx.update(|_, cx| panel.update(cx, |p, cx| p.settle_all(false, cx)));
    s.wait("the tray to empty", |p, _| p.tray().is_empty());
    s.cx.run_until_parked();
    let id = s.cx.read(|cx| panel.read(cx).thread().id.clone());
    let saved =
        spectrum_app::agent::thread::load(&s.root, &id, spectrum_i18n::Locale::EnAu).unwrap();
    let open = spectrum_app::agent::thread::open_changes(&saved.messages);
    assert!(
        open.is_empty(),
        "the rejected change is open again: {open:?}"
    );
}

/// AX3: the review from the keyboard. E opens the edit, Escape puts it away with the review's keys
/// working again, A accepts the change under the cursor.
#[gpui_kit::test]
fn the_review_keys_work_without_a_mouse(cx: &mut TestAppContext) {
    let mut s = open(
        cx,
        vec![
            Reply::Call(
                "edit_file",
                json!({ "path": "notes.txt", "old": "A sentense with a typo.", "new": "A sentence with a typo." }),
            ),
            Reply::Text("Fixed the typo."),
        ],
    );
    s.send("Fix the typo");
    s.wait("the tray", |p, _| p.tray().len() == 1);
    let panel = s.panel.clone();
    s.cx.update(|window, cx| panel.update(cx, |p, cx| p.open_review(window, cx)));
    s.cx.run_until_parked();
    let panel_focused = |s: &mut Setup| {
        s.cx.update(|window, cx| {
            gpui_kit::Focusable::focus_handle(panel.read(cx), cx).is_focused(window)
        })
    };
    assert!(panel_focused(&mut s), "the review takes focus");
    s.cx.simulate_keystrokes("e");
    assert!(!panel_focused(&mut s), "the edit's box has focus");
    s.cx.simulate_keystrokes("escape");
    assert!(panel_focused(&mut s), "back to the review");
    assert_eq!(read(&s.root, "notes.txt"), NOTES, "Escape changed nothing");
    s.cx.simulate_keystrokes("a");
    s.wait("the change applied", |p, _| p.tray().is_empty());
    assert_eq!(
        read(&s.root, "notes.txt"),
        "First line.\nA sentence with a typo.\nLast line.\n"
    );
}

/// IM11: a project opened as it is shows no offer; one just imported does, once. Tidy with the agent
/// opens the agent on a new thread with the import-refine skill picked and the message in its box, unsent.
#[gpui_kit::test]
fn an_import_offers_to_tidy_it_with_the_agent(cx: &mut TestAppContext) {
    let mut s = open(cx, vec![]);
    assert!(!s.cx.read(|cx| s.workspace.read(cx).import_offered()));

    // what Home's .zip and arXiv imports and Convert's Open new project do once the project is made
    let (shell, root) = (s.shell.clone(), s.root.clone());
    s.cx.update(|window, cx| {
        spectrum_app::workspace::offer_import_tidy(&root, cx);
        shell.update(cx, |sh, cx| sh.open_project(root.clone(), window, cx));
    });
    let workspace = s.cx.read(|cx| shell.read(cx).workspace()).unwrap();
    assert!(s.cx.read(|cx| workspace.read(cx).import_offered()));

    s.cx.update(|window, cx| workspace.update(cx, |w, cx| w.take_import_offer(window, cx)));
    let w = s.cx.read(|cx| workspace.read(cx).agent_open());
    assert!(w, "the agent opens in the PDF's place");
    s.panel = s.cx.read(|cx| workspace.read(cx).agent()).unwrap();
    s.workspace = workspace.clone();
    s.wait("the skill", |p, _| {
        p.picked_skill() == Some(spectrum_app::workspace::IMPORT_SKILL)
    });
    let (message, messages) = s.cx.read(|cx| {
        let p = s.panel.read(cx);
        (p.message(cx), p.thread().messages.len())
    });
    assert!(
        message.starts_with("Tidy this imported project"),
        "{message}"
    );
    assert_eq!(messages, 0, "a new thread, nothing sent");
    assert!(
        !s.cx.read(|cx| workspace.read(cx).import_offered()),
        "offered once"
    );

    // opened again, it isn't offered again
    s.cx.update(|window, cx| shell.update(cx, |sh, cx| sh.open_project(root.clone(), window, cx)));
    let again = s.cx.read(|cx| shell.read(cx).workspace()).unwrap();
    assert!(!s.cx.read(|cx| again.read(cx).import_offered()));
}

/// panels-01: the tray was read when the turn ended; what the user writes after that stays, whichever way
/// the change is accepted.
fn typed_after_the_turn(cx: &mut TestAppContext, open_file: bool, review: bool) {
    const MINE: &str = "My own words.\n";
    let mut s = open(
        cx,
        vec![
            Reply::Call(
                "edit_file",
                json!({ "path": "notes.txt", "old": "A sentense with a typo.", "new": "A sentence with a typo." }),
            ),
            Reply::Text("Fixed the typo."),
        ],
    );
    let workspace = s.workspace.clone();
    if open_file {
        // once the tree lists it
        while s.cx.read(|cx| workspace.read(cx).editor().is_none()) {
            s.cx.update(|window, cx| {
                workspace.update(cx, |w, cx| {
                    w.open(std::path::Path::new("notes.txt"), window, cx);
                });
            });
            s.cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    s.send("Fix the typo");
    s.wait("the tray", |p, _| p.tray().len() == 1);
    if open_file {
        let editor = s.cx.read(|cx| workspace.read(cx).editor()).unwrap();
        s.cx.update(|_, cx| {
            editor.update(cx, |e, cx| {
                e.set_selections(spectrum_editor::SelectionSet::cursor(NOTES.len()), cx);
                e.type_text(MINE, cx);
            });
        });
    } else {
        std::fs::write(s.root.join("notes.txt"), format!("{NOTES}{MINE}")).unwrap();
    }
    // time enough for a watcher or an autosave to tell the tray
    s.wait("the text on disk", |_, root| {
        read(root, "notes.txt").contains(MINE)
    });
    for _ in 0..50 {
        s.cx.executor().advance_clock(Duration::from_millis(100));
        s.cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(20));
    }
    let panel = s.panel.clone();
    s.cx.update(|window, cx| {
        panel.update(cx, |p, cx| {
            if review {
                p.open_review(window, cx);
                p.apply_hunk(0, 0, None, cx);
            } else {
                p.settle_all(true, cx);
            }
        });
    });
    s.wait("the write", |p, root| {
        p.tray().is_empty() && read(root, "notes.txt").contains("sentence")
    });
    assert_eq!(
        read(&s.root, "notes.txt"),
        format!("First line.\nA sentence with a typo.\nLast line.\n{MINE}")
    );
}

#[gpui_kit::test]
fn apply_all_keeps_what_was_typed_since_the_turn(cx: &mut TestAppContext) {
    typed_after_the_turn(cx, true, false);
}

#[gpui_kit::test]
fn apply_all_keeps_what_was_synced_since_the_turn(cx: &mut TestAppContext) {
    typed_after_the_turn(cx, false, false);
}

#[gpui_kit::test]
fn accepting_a_change_keeps_what_was_typed_since_the_turn(cx: &mut TestAppContext) {
    typed_after_the_turn(cx, true, true);
}

/// A model that never answers, and says when its request ends.
struct Waits(Arc<Mutex<(usize, usize)>>);

struct Ended(Arc<Mutex<(usize, usize)>>);

impl Drop for Ended {
    fn drop(&mut self) {
        self.0.lock().unwrap().1 += 1;
    }
}

impl Model for Waits {
    fn stream(&self, request: Request) -> EventStream {
        self.0.lock().unwrap().0 += 1;
        let ended = Ended(self.0.clone());
        // as the real client: the stream ends when the request is cancelled
        futures::stream::once(async move {
            request.cancel.cancelled().await;
            drop(ended);
            StreamEvent::Stop {
                reason: StopReason::EndTurn,
                message: AssistantMessage {
                    text: String::new(),
                    tool_calls: Vec::new(),
                    replay: None,
                },
            }
        })
        .boxed()
    }

    fn key(&self) -> String {
        "test\nwaits".into()
    }

    fn name(&self) -> String {
        "waits".into()
    }

    fn reads_images(&self) -> BoxFuture<'_, bool> {
        Box::pin(async { false })
    }
}

/// panels-08; `stop` presses Stop instead, which shows the request does end.
fn request_ends(stop: bool, cx: &mut TestAppContext) {
    let mut s = open(cx, Vec::new());
    let calls = Arc::new(Mutex::new((0, 0)));
    let model: Arc<dyn Model> = Arc::new(Waits(calls.clone()));
    let (workspace, panel) = (s.workspace.clone(), s.panel.clone());
    s.cx.update(|_, cx| {
        workspace.update(cx, |w, cx| w.set_agent_model(model, cx));
        panel.update(cx, |p, cx| p.send_message("Fix the typo", cx));
    });
    let asked = calls.clone();
    s.wait("the request", move |_, _| asked.lock().unwrap().0 == 1);
    if stop {
        s.cx.update(|_, cx| panel.update(cx, AgentPanel::stop));
    } else {
        drop((workspace, panel));
        let shell = s.shell.clone();
        s.cx.update(|window, cx| shell.update(cx, |s, cx| s.show_home(window, cx)));
        assert!(s.cx.read(|cx| shell.read(cx).workspace().is_none()));
    }
    // the test's own handles keep nothing alive
    let Setup {
        cx,
        workspace,
        panel,
        _dir,
        ..
    } = s;
    drop((workspace, panel));
    for _ in 0..100 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(20));
        if calls.lock().unwrap().1 == 1 {
            return;
        }
    }
    panic!(
        "the model's request goes on: (started, ended) = {:?}",
        *calls.lock().unwrap()
    );
}

#[gpui_kit::test]
fn stop_ends_the_agents_request(cx: &mut TestAppContext) {
    request_ends(true, cx);
}

#[gpui_kit::test]
fn leaving_the_project_ends_the_agents_request(cx: &mut TestAppContext) {
    request_ends(false, cx);
}

/// The turn that was running is in the thread's file, stopped, so it can go on when the project is opened again.
#[gpui_kit::test]
fn leaving_the_project_keeps_what_the_turn_did(cx: &mut TestAppContext) {
    let mut s = open(cx, Vec::new());
    let calls = Arc::new(Mutex::new((0, 0)));
    let model: Arc<dyn Model> = Arc::new(Waits(calls.clone()));
    let (workspace, panel) = (s.workspace.clone(), s.panel.clone());
    let id = s.cx.update(|_, cx| {
        workspace.update(cx, |w, cx| w.set_agent_model(model, cx));
        panel.update(cx, |p, cx| p.send_message("Fix the typo", cx));
        panel.read(cx).thread().id.clone()
    });
    s.wait("the request", move |_, _| calls.lock().unwrap().0 == 1);
    drop((workspace, panel));
    let (shell, root) = (s.shell.clone(), s.root.clone());
    s.cx.update(|window, cx| shell.update(cx, |s, cx| s.show_home(window, cx)));
    // the test's own handles keep nothing alive
    let Setup {
        cx,
        workspace,
        panel,
        _dir,
        ..
    } = s;
    drop((workspace, panel));
    let stopped = || {
        std::fs::read_dir(root.join(".spectrum/chats")).is_ok_and(|d| {
            d.flatten()
                .filter(|f| f.file_name().to_string_lossy().contains(&id))
                .filter_map(|f| std::fs::read_to_string(f.path()).ok())
                .any(|text| text.contains("\"stopped\""))
        })
    };
    for _ in 0..100 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(20));
        if stopped() {
            return;
        }
    }
    panic!("the stopped turn isn't in the thread's file");
}

/// panels-12: past the size a thread file may have, nothing is saved; the user must hear of it.
#[gpui_kit::test]
fn a_thread_too_long_to_save_says_so(cx: &mut TestAppContext) {
    saved_or_told(cx, 1_200_000);
}

/// The control: a shorter one is saved.
#[gpui_kit::test]
fn a_long_thread_is_saved(cx: &mut TestAppContext) {
    saved_or_told(cx, 100_000);
}

fn saved_or_told(cx: &mut TestAppContext, words: usize) {
    use gpui_kit::component::WindowExt as _;
    let mut s = open(cx, vec![Reply::Text("Read it.")]);
    let long = "word ".repeat(words);
    s.send(&long);
    for _ in 0..100 {
        s.cx.executor().advance_clock(Duration::from_millis(20));
        s.cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
    let id = s.cx.read(|cx| s.panel.read(cx).thread().id.clone());
    let saved = std::fs::read_dir(s.root.join(".spectrum/chats")).is_ok_and(|d| {
        d.flatten()
            .any(|f| f.file_name().to_string_lossy().contains(&id))
    });
    let told = s.cx.update(|window, cx| window.notifications(cx).len());
    assert!(
        saved || told > 0,
        "the thread isn't saved, and nothing says so"
    );
}

/// The review of one change to notes.txt.
fn offer(s: &mut Setup<'_>, now: &str, proposed: &str) {
    let change = vec![("notes.txt".into(), now.into(), proposed.into())];
    let panel = s.panel.clone();
    let shown =
        s.cx.update(|window, cx| panel.update(cx, |p, cx| p.review_offered(change, window, cx)));
    assert!(shown);
}

/// panels-24: J brings the change it goes to into view, and an edit half typed outlives a refresh of the tray.
#[gpui_kit::test]
fn the_review_shows_its_cursor_and_keeps_a_half_typed_edit(cx: &mut TestAppContext) {
    let old: String = (0..400).fold(String::new(), |all, n| all + &format!("Line {n}\n"));
    let new: String = (0..400).fold(String::new(), |all, n| {
        all + &if n % 10 == 5 {
            format!("LINE {n}\n")
        } else {
            format!("Line {n}\n")
        }
    });
    let mut s = open(cx, Vec::new());
    std::fs::write(s.root.join("notes.txt"), &old).unwrap();
    offer(&mut s, &old, &new);
    s.wait("the tray", |p, _| p.tray().len() == 1);
    let panel = s.panel.clone();
    s.cx.run_until_parked();
    let keys = ["j"; 30].join(" ");
    s.cx.simulate_keystrokes(&keys);
    s.cx.run_until_parked();
    let list = s.cx.debug_bounds("agent-review-list").unwrap();
    let row = s.cx.debug_bounds("agent-hunk-0-30").unwrap();
    assert!(
        row.top() >= list.top() && row.bottom() <= list.bottom(),
        "the change is at {row:?}, outside {list:?}"
    );

    s.cx.simulate_keystrokes("e");
    s.cx.simulate_input("Mine: ");
    s.cx.update(|_, cx| panel.update(cx, AgentPanel::refresh_tray));
    for _ in 0..20 {
        s.cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    s.cx.simulate_keystrokes("secondary-enter");
    s.wait("the edit saved", |_, root| {
        read(root, "notes.txt").contains("Mine: ")
    });
}

/// panels-24: a change of line endings alone answers A and R.
#[gpui_kit::test]
fn the_review_keys_settle_a_change_of_line_endings(cx: &mut TestAppContext) {
    let mut s = open(cx, Vec::new());
    offer(&mut s, NOTES, &NOTES.replace('\n', "\r\n"));
    s.wait("the tray", |p, _| p.tray().len() == 1);
    s.cx.run_until_parked();
    s.cx.simulate_keystrokes("a");
    s.wait("the endings changed", |p, root| {
        p.tray().is_empty() && read(root, "notes.txt").contains("\r\n")
    });
}
