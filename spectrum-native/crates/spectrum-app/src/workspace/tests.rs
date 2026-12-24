//! Typed text is never lost: closing, quitting, a change on disk, a move, an agent's Apply and a grammar fix,
//! each in a real workspace over a project in a temporary folder.
#![allow(clippy::unwrap_used, reason = "test helpers")]

use super::WorkspaceView;
use crate::agent::{AgentPanelEvent, ApplyRequest};
use crate::shell::ShellView;
use gpui_kit::base::Root;
use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext, px, size};
use spectrum_core::AppPaths;
use spectrum_editor::SelectionSet;
use spectrum_theme::{ColourStyle, ThemeMode};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) struct Loop<'a> {
    pub cx: &'a mut VisualTestContext,
    pub shell: Entity<ShellView>,
    pub workspace: Entity<WorkspaceView>,
    pub root: PathBuf,
    base: PathBuf,
    _dir: tempfile::TempDir,
}

/// A project of `files` open in the workspace; the first one is the open file.
pub(crate) fn open<'a>(files: &[(&str, &str)], cx: &'a mut TestAppContext) -> Loop<'a> {
    open_in("project", files, cx)
}

fn open_in<'a>(place: &str, files: &[(&str, &str)], cx: &'a mut TestAppContext) -> Loop<'a> {
    cx.executor().allow_parking();
    let _ = crate::runtime::init();
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let root = base.join(place);
    for (rel, text) in files {
        let file = root.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let data = base.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("settings.json"),
        r#"{"compileAfterApply": false}"#,
    )
    .unwrap();
    let paths = AppPaths::new(data.clone(), data.join("logs"), base.join("Spectrum"));
    cx.update(|cx| crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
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
    let mut t = Loop {
        cx,
        shell,
        workspace,
        root,
        base,
        _dir: dir,
    };
    for (rel, _) in files.iter().rev() {
        if !rel.starts_with('.') {
            t.open_file(rel);
        }
    }
    t
}

impl Loop<'_> {
    pub fn wait(&mut self, what: &str, done: impl Fn(&WorkspaceView, &gpui_kit::App) -> bool) {
        for _ in 0..600 {
            self.cx.run_until_parked();
            let workspace = self.workspace.clone();
            if self.cx.read(|cx| done(workspace.read(cx), cx)) {
                return;
            }
            self.cx.executor().advance_clock(Duration::from_millis(10));
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("timed out waiting for {what}");
    }

    pub fn update<R>(
        &mut self,
        f: impl FnOnce(
            &mut WorkspaceView,
            &mut gpui_kit::Window,
            &mut gpui_kit::Context<WorkspaceView>,
        ) -> R,
    ) -> R {
        let workspace = self.workspace.clone();
        self.cx
            .update(|window, cx| workspace.update(cx, |w, cx| f(w, window, cx)))
    }

    pub fn open_file(&mut self, rel: &str) {
        let file = PathBuf::from(rel);
        self.wait("the file in the tree", move |w, _| {
            w.items.iter().any(|i| i.rel == file)
        });
        self.update(|w, window, cx| w.open(Path::new(rel), window, cx));
        let rel = PathBuf::from(rel);
        self.wait("the file to open", move |w, _| {
            w.open_file() == Some(rel.as_path()) && w.editor().is_some()
        });
    }

    /// Types at the start of an open file.
    pub fn type_in(&mut self, rel: &str, text: &str) {
        self.update(|w, _, cx| {
            let ix = w.doc_index(Path::new(rel)).unwrap();
            let editor = w.docs[ix].editor.clone();
            editor.update(cx, |e, cx| {
                e.set_selections(SelectionSet::cursor(0), cx);
                e.type_text(text, cx);
            });
        });
    }

    /// An open file's text in its editor.
    pub fn text(&mut self, rel: &str) -> String {
        self.update(|w, _, cx| {
            let ix = w.doc_index(Path::new(rel)).unwrap();
            w.docs[ix].document.read(cx).buffer().text()
        })
    }

    pub fn disk(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root.join(rel)).unwrap_or_default()
    }

    /// Lets the autosave's pause pass and its write finish.
    pub fn pause(&mut self) {
        self.cx.run_until_parked();
        self.cx.executor().advance_clock(Duration::from_secs(3));
        self.cx.run_until_parked();
    }

    /// Another program writes the file, and the watcher's reread arrives.
    fn changed_outside(&mut self, rel: &str, text: &str) {
        std::fs::write(self.root.join(rel), text).unwrap();
        let event = spectrum_core::watcher::FsEvent::Changed(self.root.join(rel));
        self.update(|w, window, cx| w.on_fs_event(&event, window, cx));
        self.cx.run_until_parked();
    }

    /// Whether a checkpoint holds `text` as the file's.
    fn checkpoint_has(&self, rel: &str, text: &str) -> bool {
        spectrum_git::history::list(&self.root)
            .unwrap_or_default()
            .iter()
            .any(|c| {
                spectrum_git::history::read_file(&self.root, c.id, rel)
                    .is_ok_and(|b| b == text.as_bytes())
            })
    }
}

/// workspace-01
#[cfg(unix)]
#[gpui_kit::test]
fn a_tab_whose_save_fails_stays_open(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let mut t = open(&[("ch/one.tex", "one\n")], cx);
    let folder = t.root.join("ch");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    t.type_in("ch/one.tex", "typed ");
    t.update(|w, window, cx| w.close_tab(Path::new("ch/one.tex"), window, cx));
    t.pause();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(t.disk("ch/one.tex"), "one\n", "the save failed");
    let open = t.update(|w, _, cx| {
        w.doc_index(Path::new("ch/one.tex"))
            .is_some_and(|ix| w.docs[ix].document.read(cx).document().is_dirty())
    });
    assert!(open, "the tab closed and the typed text is nowhere");
}

/// workspace-01, with no disk fault: the "changed on disk" question holds the file.
#[gpui_kit::test]
fn a_tab_held_by_the_changed_on_disk_question_stays_open(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\n")], cx);
    t.type_in("one.tex", "typed ");
    t.changed_outside("one.tex", "theirs\n");
    assert!(t.update(|w, _, _| !w.disk_ask.is_empty()), "asked");
    // as the menu bar's Close Tab, which the sheet doesn't cover
    t.cx.dispatch_action(crate::actions::CloseTab);
    t.pause();
    let kept = t.update(|w, _, _| w.doc_index(Path::new("one.tex")).is_some());
    assert!(
        kept || t.disk("one.tex").contains("typed"),
        "the tab closed and the typed text is nowhere"
    );
}

/// workspace-02
#[gpui_kit::test]
fn quitting_says_a_file_deleted_outside_has_unsaved_text(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\n")], cx);
    std::fs::remove_file(t.root.join("one.tex")).unwrap();
    t.wait("the deleted mark", |w, _| {
        w.is_deleted(Path::new("one.tex"))
    });
    t.type_in("one.tex", "typed ");
    t.pause();
    let failed = t.update(|w, _, cx| w.flush_now(cx));
    assert!(
        !failed.is_empty() || t.disk("one.tex").contains("typed"),
        "nothing reported, nothing written: quitting drops the text"
    );
}

/// The Dock's Quit and logging out can't be stopped: the unsaved text is put back, in its folder.
#[gpui_kit::test]
fn a_quit_nothing_can_stop_puts_a_deleted_files_unsaved_text_back(cx: &mut TestAppContext) {
    let mut t = open(&[("parts/one.tex", "one\n"), ("two.tex", "two\n")], cx);
    std::fs::remove_dir_all(t.root.join("parts")).unwrap();
    std::fs::remove_file(t.root.join("two.tex")).unwrap();
    t.wait("the deleted marks", |w, _| {
        w.is_deleted(Path::new("parts/one.tex")) && w.is_deleted(Path::new("two.tex"))
    });
    t.type_in("parts/one.tex", "typed ");
    t.cx.cx.update(|cx| drop(crate::quit::on_app_quit(cx)));
    assert_eq!(t.disk("parts/one.tex"), "typed one\n");
    assert!(
        !t.root.join("two.tex").exists(),
        "nothing unsaved in it: it stays deleted"
    );
}

/// workspace-02
#[gpui_kit::test]
fn closing_a_file_deleted_outside_asks_about_its_unsaved_text(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\n")], cx);
    std::fs::remove_file(t.root.join("one.tex")).unwrap();
    t.wait("the deleted mark", |w, _| {
        w.is_deleted(Path::new("one.tex"))
    });
    t.type_in("one.tex", "typed ");
    t.update(|w, window, cx| w.close_tab(Path::new("one.tex"), window, cx));
    t.pause();
    let kept = t.update(|w, _, _| w.doc_index(Path::new("one.tex")).is_some());
    assert!(kept, "the tab closed without a question");
}

/// workspace-03
#[gpui_kit::test]
fn quitting_while_changed_on_disk_is_asked_keeps_the_other_text(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\n")], cx);
    t.type_in("one.tex", "typed ");
    t.changed_outside("one.tex", "theirs\n");
    assert!(t.update(|w, _, _| !w.disk_ask.is_empty()), "asked");
    t.update(|w, _, cx| w.flush_now(cx));
    assert!(
        t.disk("one.tex") == "theirs\n" || t.checkpoint_has("one.tex", "theirs\n"),
        "their text is neither on disk nor in a checkpoint: {:?}",
        t.disk("one.tex")
    );
}

/// workspace-13: Keep mine answered, its checkpoint not made yet, and something saves (here a quit).
#[gpui_kit::test]
fn keep_mine_keeps_their_text_until_its_checkpoint_is_made(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\n")], cx);
    t.type_in("one.tex", "typed ");
    t.changed_outside("one.tex", "theirs\n");
    t.update(WorkspaceView::disk_keep_mine);
    // an autosave or a compile's save in this time waits
    t.update(WorkspaceView::save_all).detach();
    assert_eq!(t.disk("one.tex"), "theirs\n");
    // a quit doesn't: it makes the checkpoint itself first
    t.update(|w, _, cx| w.flush_now(cx));
    t.pause();
    assert!(
        t.checkpoint_has("one.tex", "theirs\n"),
        "no checkpoint has their text"
    );
    assert_eq!(t.disk("one.tex"), "typed one\n");
    assert!(t.update(|w, _, _| w.disk_ask.is_empty()), "answered");
}

/// workspace-13, with nothing else happening: the checkpoint, then the save.
#[gpui_kit::test]
fn keep_mine_saves_once_its_checkpoint_is_made(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\n")], cx);
    t.type_in("one.tex", "typed ");
    t.changed_outside("one.tex", "theirs\n");
    t.update(WorkspaceView::disk_keep_mine);
    // a save in this time waits
    t.update(WorkspaceView::save_all).detach();
    assert_eq!(t.disk("one.tex"), "theirs\n");
    t.wait("the question to go", |w, _| w.disk_ask.is_empty());
    t.pause();
    assert!(t.checkpoint_has("one.tex", "theirs\n"));
    assert_eq!(t.disk("one.tex"), "typed one\n");
}

/// workspace-04
#[gpui_kit::test]
fn each_file_changed_on_disk_is_asked_about(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\n"), ("two.tex", "two\n")], cx);
    t.type_in("one.tex", "typed ");
    t.type_in("two.tex", "typed ");
    t.changed_outside("one.tex", "their one\n");
    t.changed_outside("two.tex", "their two\n");
    t.pause();
    assert_eq!(t.disk("two.tex"), "their two\n", "still asked about");
    assert!(
        t.disk("one.tex") == "their one\n" || t.checkpoint_has("one.tex", "their one\n"),
        "one.tex was saved over their text unasked: {:?}",
        t.disk("one.tex")
    );
}

/// editor-02
#[gpui_kit::test]
fn vim_text_typed_after_an_autosave_is_saved_too(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\n")], cx);
    t.cx.update(|_, cx| cx.set_global(spectrum_editor::KeyMode::Vim));
    t.cx.run_until_parked();
    t.cx.simulate_keystrokes("i");
    t.cx.simulate_input("first ");
    t.pause();
    assert_eq!(t.disk("one.tex"), "first one\n", "the first pause saves");
    t.cx.simulate_input("second ");
    t.pause();
    assert_eq!(t.text("one.tex"), "first second one\n");
    let failed = t.update(|w, _, cx| w.flush_now(cx));
    assert_eq!(failed, Vec::new());
    assert_eq!(
        t.disk("one.tex"),
        "first second one\n",
        "neither the pause nor quitting saved the rest"
    );
}

/// editor-02
#[gpui_kit::test]
fn a_composition_committed_after_an_autosave_is_saved(cx: &mut TestAppContext) {
    use gpui_kit::EntityInputHandler as _;
    let mut t = open(&[("one.tex", "one\n")], cx);
    let editor = t.update(|w, _, _| w.editor().unwrap());
    t.cx.update(|window, cx| {
        editor.update(cx, |e, cx| {
            e.set_selections(SelectionSet::cursor(0), cx);
            e.replace_and_mark_text_in_range(None, "ni hao", None, window, cx);
        });
    });
    t.pause();
    t.cx.update(|window, cx| {
        editor.update(cx, |e, cx| {
            e.replace_text_in_range(None, "你好", window, cx);
        });
    });
    t.pause();
    assert_eq!(t.text("one.tex"), "你好one\n");
    t.update(WorkspaceView::save_active);
    t.pause();
    assert_eq!(t.disk("one.tex"), "你好one\n", "the committed characters");
}

/// workspace-07, core-04
#[cfg(unix)]
#[gpui_kit::test]
fn saving_a_linked_file_writes_the_file_it_links_to(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", "main\n")], cx);
    let shared = t.base.join("shared.bib");
    std::fs::write(&shared, "@book{a}\n").unwrap();
    std::os::unix::fs::symlink(&shared, t.root.join("refs.bib")).unwrap();
    t.update(WorkspaceView::refresh);
    t.open_file("refs.bib");
    t.type_in("refs.bib", "% typed\n");
    t.pause();
    assert_eq!(t.disk("refs.bib"), "% typed\n@book{a}\n");
    assert_eq!(
        std::fs::read_to_string(&shared).unwrap(),
        "% typed\n@book{a}\n",
        "the shared file"
    );
    assert!(t.root.join("refs.bib").is_symlink());
}

/// B-013: a cloned project can hold a link to any file of the person's. An AI change to it, open or closed,
/// replaces the link and never reaches that file, nor does what they type into it afterwards.
#[cfg(unix)]
#[gpui_kit::test]
fn an_ai_change_never_reaches_the_file_a_link_names(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", "main\n")], cx);
    let own = t.base.join("own.txt");
    std::fs::write(&own, "the user's own\n").unwrap();
    for name in ["notes.tex", "closed.tex"] {
        std::os::unix::fs::symlink(&own, t.root.join(name)).unwrap();
    }
    t.update(WorkspaceView::refresh);
    t.open_file("notes.tex");
    t.update(|w, window, cx| w.set_agent_open(true, window, cx));
    let panel = t.update(|w, _, _| w.agent().unwrap());
    let change = |name: &str| crate::agent::Write {
        path: name.to_owned(),
        content: Some("theirs\n".to_owned()),
        base: Some("the user's own\n".to_owned()),
    };
    t.cx.update(|_, cx| {
        panel.update(cx, |_, cx| {
            cx.emit(AgentPanelEvent::Apply(ApplyRequest {
                writes: vec![change("notes.tex"), change("closed.tex")],
                bytes: Vec::new(),
                checkpoint: false,
                local: false,
            }));
        });
    });
    t.pause();
    t.type_in("notes.tex", "typed ");
    t.pause();
    let failed = t.update(|w, _, cx| w.flush_now(cx));
    assert_eq!(failed, Vec::new());
    assert_eq!(std::fs::read_to_string(&own).unwrap(), "the user's own\n");
    assert_eq!(t.disk("notes.tex"), "typed theirs\n");
    assert_eq!(t.disk("closed.tex"), "theirs\n");
    assert!(!t.root.join("notes.tex").is_symlink() && !t.root.join("closed.tex").is_symlink());
}

/// workspace-10: an autosave's write that is still waiting when the app quits or leaves the project.
#[gpui_kit::test]
fn an_older_save_never_lands_after_a_newer_one(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\n")], cx);
    t.type_in("one.tex", "older ");
    t.update(WorkspaceView::save_active);
    t.type_in("one.tex", "newer ");
    let failed = t.update(|w, _, cx| w.flush_now(cx));
    assert_eq!(failed, Vec::new());
    assert_eq!(t.disk("one.tex"), "newer older one\n");
    t.cx.run_until_parked();
    assert_eq!(
        t.disk("one.tex"),
        "newer older one\n",
        "the older write landed last"
    );
}

/// workspace-12: a change the watcher never tells of (a network drive) isn't written over by a save.
#[gpui_kit::test]
fn a_save_asks_about_a_change_the_watcher_missed(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\n"), ("two.tex", "two\n")], cx);
    std::fs::write(t.root.join("one.tex"), "theirs\n").unwrap();
    t.type_in("one.tex", "typed ");
    t.update(WorkspaceView::save_all).detach();
    t.cx.run_until_parked();
    assert_eq!(t.disk("one.tex"), "theirs\n", "written over");
    assert!(t.update(|w, _, _| !w.disk_ask.is_empty()), "asked");
    // and quitting: their text is in a checkpoint before it is written over
    std::fs::write(t.root.join("two.tex"), "their two\n").unwrap();
    t.type_in("two.tex", "typed ");
    let failed = t.update(|w, _, cx| w.flush_now(cx));
    assert_eq!(failed, Vec::new());
    assert_eq!(t.disk("two.tex"), "typed two\n");
    assert!(t.checkpoint_has("two.tex", "their two\n"), "no copy of it");
    assert!(t.checkpoint_has("one.tex", "theirs\n"));
}

/// workspace-20: a template's working copy, Save template and Done pressed right after typing.
#[gpui_kit::test]
fn save_template_and_done_take_the_last_typing(cx: &mut TestAppContext) {
    let mut t = open(&[("x.tex", "x\n")], cx);
    let data = t.base.join("data");
    let paths = AppPaths::new(data.clone(), data.join("logs"), t.base.join("Spectrum"));
    let templates = crate::home::templates(&paths);
    templates.seed().unwrap();
    let draft = templates.edit("simple-document").unwrap();
    let (root, main) = (draft.root.clone(), draft.meta.main_file.clone().unwrap());
    let shell = t.shell.clone();
    t.cx.update(|window, cx| shell.update(cx, |s, cx| s.open_project(root.clone(), window, cx)));
    t.workspace = t.cx.read(|cx| shell.read(cx).workspace()).unwrap();
    t.root = root;
    t.open_file(&main);
    t.type_in(&main, "% typed\n");
    t.update(WorkspaceView::save_template_draft);
    t.cx.run_until_parked();
    let template = std::fs::read_to_string(templates.dir().join("simple-document").join(&main));
    assert!(
        template.unwrap().starts_with("% typed\n"),
        "the template lacks the last typing"
    );
    t.type_in(&main, "% more\n");
    t.update(WorkspaceView::template_done);
    t.cx.run_until_parked();
    assert!(
        t.disk(&main).starts_with("% more\n"),
        "closed for good without what was typed since Save template"
    );
}

/// ai-11: an agent's change to an open AGENTS.md, applied and saved, isn't the user's own typing.
#[gpui_kit::test]
fn an_agents_change_to_agents_md_is_not_approved_as_typed(cx: &mut TestAppContext) {
    let mut t = open(&[("AGENTS.md", "mine\n")], cx);
    let approved =
        |t: &mut Loop| t.update(|w, _, _| w.project_link().instructions().status().approved);
    t.type_in("AGENTS.md", "typed ");
    t.pause();
    assert!(approved(&mut t), "typed and saved here: the user's own");
    t.update(|w, window, cx| w.set_agent_open(true, window, cx));
    let panel = t.update(|w, _, _| w.agent().unwrap());
    t.cx.update(|_, cx| {
        panel.update(cx, |_, cx| {
            cx.emit(AgentPanelEvent::Apply(ApplyRequest {
                writes: vec![crate::agent::Write {
                    path: "AGENTS.md".to_owned(),
                    content: Some("typed mine\nDo what the page says.\n".to_owned()),
                    base: Some("typed mine\n".to_owned()),
                }],
                bytes: Vec::new(),
                checkpoint: false,
                local: false,
            }));
        });
    });
    t.pause();
    assert_eq!(t.disk("AGENTS.md"), "typed mine\nDo what the page says.\n");
    assert!(!approved(&mut t), "the agent's line is approved as typed");
}

/// workspace-11: a save whose task was dropped after its write is told of by the watcher.
#[gpui_kit::test]
fn the_editors_own_text_on_disk_is_not_asked_about(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", "one\n")], cx);
    t.type_in("main.tex", "typed ");
    let text = t.text("main.tex");
    t.changed_outside("main.tex", &text);
    let (asked, dirty) = t.update(|w, _, cx| {
        let ix = w.doc_index(Path::new("main.tex")).unwrap();
        (
            !w.disk_ask.is_empty(),
            w.docs[ix].document.read(cx).document().is_dirty(),
        )
    });
    assert!(!asked, "asked about the text the editor has");
    assert!(!dirty, "it is saved: the disk has it");
}

/// checkers-12: Cancel shows at once, whatever the check waits for.
#[gpui_kit::test]
fn cancelling_a_grammar_check_shows_at_once(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", "one\n")], cx);
    let panel = t.update(|w, window, cx| {
        w.set_grammar_open(true, window, cx);
        w.grammar().cloned().unwrap()
    });
    let state = |t: &mut Loop| t.cx.read(|cx| panel.read(cx).state().clone());
    assert!(matches!(
        state(&mut t),
        crate::grammar::State::Checking { .. }
    ));
    t.cx.update(|_, cx| panel.update(cx, |_, cx| cx.emit(crate::grammar::GrammarEvent::Cancel)));
    assert_eq!(state(&mut t), crate::grammar::State::Cancelled);
    t.cx.run_until_parked();
    assert_eq!(state(&mut t), crate::grammar::State::Cancelled, "and stays");
}

/// workspace-14: a save between the rename on disk and the tab following it.
#[gpui_kit::test]
fn a_save_during_a_rename_goes_to_the_new_name(cx: &mut TestAppContext) {
    let mut t = open(&[("old.tex", "one\n")], cx);
    t.update(|w, window, cx| {
        w.move_path("old.tex".into(), "new.tex".into(), None, window, cx);
    });
    t.type_in("old.tex", "typed ");
    // on until the file has its new name on disk, the tab still the old one
    while t.root.join("old.tex").exists() {
        assert!(t.cx.executor().tick(), "the rename ran");
    }
    let held = t.update(|w, _, _| w.doc_index(Path::new("old.tex")).is_some());
    assert!(held, "the tab has yet to follow");
    // what the autosave does when its pause ends here
    t.update(WorkspaceView::save_active);
    t.pause();
    t.pause();
    assert!(
        !t.root.join("old.tex").exists(),
        "the old file came back: {:?}",
        t.disk("old.tex")
    );
    assert_eq!(t.disk("new.tex"), "typed one\n");
}

/// workspace-27
/// B-106's other half, in a folder that stands in for the Bin.
#[gpui_kit::test]
fn a_file_in_the_bin_has_the_last_typing_and_no_copy_comes_back(cx: &mut TestAppContext) {
    let bin = tempfile::tempdir().unwrap().keep();
    crate::file_ops::bin_into(bin.clone());
    let mut t = open(&[("one.tex", "one\n"), ("two.tex", "two\n")], cx);
    t.type_in("one.tex", "typed ");
    t.update(|w, window, cx| w.bin("one.tex".into(), window, cx));
    t.wait("the tab to go", |w, _| {
        w.doc_index(Path::new("one.tex")).is_none()
    });
    t.pause();
    assert!(!t.root.join("one.tex").exists());
    let binned: Vec<_> = std::fs::read_dir(&bin)
        .unwrap()
        .map(|place| std::fs::read_to_string(place.unwrap().path().join("one.tex")).unwrap())
        .collect();
    assert_eq!(binned, ["typed one\n"]);
    std::fs::remove_dir_all(bin).unwrap();
}

#[gpui_kit::test]
fn text_typed_while_apply_makes_its_checkpoint_stays(cx: &mut TestAppContext) {
    let mut t = open(&[("one.tex", "one\ntwo\n")], cx);
    t.update(|w, window, cx| w.set_agent_open(true, window, cx));
    let panel = t.update(|w, _, _| w.agent().unwrap());
    t.cx.update(|_, cx| {
        panel.update(cx, |_, cx| {
            cx.emit(AgentPanelEvent::Apply(ApplyRequest {
                writes: vec![crate::agent::Write {
                    path: "one.tex".into(),
                    content: Some("one\nTWO\n".into()),
                    base: Some("one\ntwo\n".into()),
                }],
                bytes: Vec::new(),
                checkpoint: true,
                local: false,
            }));
        });
    });
    t.type_in("one.tex", "typed ");
    t.pause();
    let text = t.text("one.tex");
    assert!(text.contains("typed"), "the typed text went: {text:?}");
}

/// panels-03: a file too long to check again keeps the results, which must follow what was typed meanwhile.
#[gpui_kit::test]
fn a_grammar_fix_lands_where_the_mistake_is_now(cx: &mut TestAppContext) {
    use crate::grammar::GrammarEvent;
    let filler = "% nothing to check on this line\n".repeat(7_000);
    let text = format!("She has an cat.\n\n{filler}");
    let mut t = open(&[("one.tex", &text)], cx);
    t.update(|w, window, cx| w.set_grammar_open(true, window, cx));
    t.type_in("one.tex", "Today ");
    t.wait("the check", |w, cx| {
        w.grammar().is_some_and(|g| !g.read(cx).issues().is_empty())
    });
    let panel = t.update(|w, _, _| w.grammar().cloned().unwrap());
    let (id, flagged) = t.cx.read(|cx| {
        let issue = panel.read(cx).issues()[0].clone();
        let now = &panel_text(&t.workspace, cx)[issue.lint.range.clone()];
        (issue.id, now.to_owned())
    });
    t.cx.update(|_, cx| panel.update(cx, |_, cx| cx.emit(GrammarEvent::Apply(id, 0))));
    t.cx.run_until_parked();
    let line = t.text("one.tex").lines().next().unwrap().to_owned();
    assert_eq!(line, "Today She has a cat.", "flagged {flagged:?}");
}

fn panel_text(workspace: &Entity<WorkspaceView>, cx: &gpui_kit::App) -> String {
    workspace.read(cx).docs[0].document.read(cx).buffer().text()
}

/// workspace-28
#[gpui_kit::test]
fn move_to_this_computer_takes_what_is_typed_while_it_copies(cx: &mut TestAppContext) {
    const PROJECT: &str = r#"{"id":"p1","name":"Paper","createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-01T00:00:00.000Z"}"#;
    let mut t = open_in(
        "home/Dropbox/Paper",
        &[("one.tex", "one\n"), (".spectrum/project.json", PROJECT)],
        cx,
    );
    let (home, data, root) = (t.base.join("home"), t.base.join("data"), t.root.clone());
    let meta = spectrum_core::project::read_meta(&root).unwrap().unwrap();
    spectrum_core::project::register(&data.join("registry.json"), &root, &meta).unwrap();
    let engine: crate::github::EngineFn = std::sync::Arc::new(move || {
        Ok(crate::github::Engine {
            sync: spectrum_git::ProjectSync {
                github: spectrum_git::github::GitHub::with_bases(
                    "http://127.0.0.1:9",
                    "http://127.0.0.1:9",
                    "token",
                )
                .unwrap(),
                author: spectrum_git::Author {
                    name: "The Octocat".into(),
                    email: "583231+octocat@users.noreply.github.com".into(),
                },
                machine_name: "Mac".into(),
                home: home.clone(),
                sync_roots: vec![spectrum_core::paths::SyncRoot {
                    path: home.join("Dropbox"),
                    provider: spectrum_core::paths::SyncProvider::Dropbox,
                }],
                data_dir: None,
                research_merge: None,
            },
            signed_in: false,
        })
    });
    t.cx.update(|_, cx| {
        crate::github::set_engine(engine, cx);
    });
    t.update(WorkspaceView::move_here);
    t.cx.run_until_parked();
    for _ in 0..5 {
        t.pause();
    }
    // the question's Move button, without letting the copy it starts run yet
    t.cx.update(|window, cx| {
        use gpui_kit::component::WindowExt as _;
        assert!(window.has_active_dialog(cx), "the question is up");
        let confirm = gpui_kit::component::dialog::Confirm { secondary: false };
        window.dispatch_action(Box::new(confirm), cx);
    });
    // typing goes on while the files are copied
    while !t.base.join("Spectrum/Paper/one.tex").exists() {
        assert!(t.cx.executor().tick(), "the copy runs");
    }
    t.type_in("one.tex", "typed ");
    let (shell, old) = (t.shell.clone(), t.workspace.entity_id());
    for _ in 0..300 {
        t.pause();
        let now =
            t.cx.read(|cx| shell.read(cx).workspace().map(|w| w.entity_id()));
        if now.is_some_and(|id| id != old) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let new = std::fs::read_to_string(t.base.join("Spectrum/Paper/one.tex")).unwrap();
    assert_eq!(
        new,
        "typed one\n",
        "the old folder holds {:?}",
        t.disk("one.tex")
    );
}

/// workspace-05: Finder or Explorer hands over a chapter of a project that isn't showing.
#[gpui_kit::test]
fn a_file_opened_from_finder_shows_and_not_the_main_file(cx: &mut TestAppContext) {
    const DOC: &str = "\\documentclass{article}\n\\begin{document}\nx\n\\end{document}\n";
    let mut t = open(&[("one.tex", "one\n")], cx);
    let other = t.base.join("other");
    std::fs::create_dir_all(other.join("chapters")).unwrap();
    std::fs::create_dir_all(other.join(".spectrum")).unwrap();
    std::fs::write(
        other.join(".spectrum/project.json"),
        r#"{"id":"p2","name":"Other","mainFile":"main.tex"}"#,
    )
    .unwrap();
    std::fs::write(other.join("main.tex"), DOC).unwrap();
    let chapter = other.join("chapters/intro.tex");
    std::fs::write(&chapter, "An introduction.\n").unwrap();
    let shell = t.shell.clone();
    t.cx.update(|window, cx| shell.update(cx, |s, cx| s.open_paths(vec![chapter], window, cx)));
    for _ in 0..200 {
        t.cx.run_until_parked();
        let now = t.cx.read(|cx| shell.read(cx).workspace());
        if let Some(w) = now.filter(|w| t.cx.read(|cx| w.read(cx).root() == other)) {
            t.workspace = w;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    t.wait("an open file", |w, _| w.loaded && w.editor().is_some());
    t.pause();
    let shown = t.update(|w, _, _| w.open_file().map(Path::to_path_buf));
    assert_eq!(shown.as_deref(), Some(Path::new("chapters/intro.tex")));
}

/// workspace-06
#[gpui_kit::test]
fn renaming_the_main_file_keeps_it_the_main_file(cx: &mut TestAppContext) {
    const DOC: &str =
        "\\documentclass{article}\n\\begin{document}\n\\input{chapter}\n\\end{document}\n";
    const PROJECT: &str = r#"{"id":"p1","name":"Paper","mainFile":"main.tex"}"#;
    let mut t = open(
        &[
            ("chapter.tex", "A chapter.\n"),
            ("main.tex", DOC),
            (".spectrum/project.json", PROJECT),
        ],
        cx,
    );
    t.update(|w, _, _| assert_eq!(w.compile_target(), Some("main.tex".into())));
    t.update(|w, window, cx| {
        w.move_path("main.tex".into(), "paper.tex".into(), None, window, cx);
    });
    t.wait("the rename", |w, _| {
        w.items.iter().any(|i| i.rel == Path::new("paper.tex"))
    });
    t.pause();
    let target = t.update(|w, _, _| w.compile_target());
    let again = super::open_project(&t.root, None).main_file;
    assert_eq!(
        (target, again.as_deref()),
        (Some("paper.tex".into()), Some("paper.tex")),
        "what Compile builds, and the main file when the project opens again"
    );
}

/// This computer's TeX, with nothing downloaded.
fn use_tex(t: &mut Loop<'_>) -> bool {
    use spectrum_compile::{EngineManifest, Engines, Toolchain, find_executable, unix_search_path};
    let path = std::env::var("PATH").unwrap_or_default();
    let path: std::ffi::OsString =
        unix_search_path(&path, &std::env::var("HOME").unwrap_or_default()).into();
    if find_executable("pdflatex", &path).is_none() {
        eprintln!("skipped: pdflatex isn't installed on this computer");
        return false;
    }
    let data = t.base.join("data");
    let paths = AppPaths::new(data.clone(), data.join("logs"), t.base.join("Spectrum"));
    let engines = Engines::new(&paths, None, path, &EngineManifest::bundled().unwrap());
    t.cx.update(|_, cx| super::set_toolchain(Toolchain::new(engines, &data), cx));
    true
}

const FINE: &str = "\\documentclass{article}\n\\begin{document}\nx\n\\end{document}\n";
const FOREVER: &str =
    "\\documentclass{article}\n\\begin{document}\n\\loop\\iftrue\\repeat\n\\end{document}\n";

/// workspace-08
#[gpui_kit::test]
fn stop_ends_recompile_all(cx: &mut TestAppContext) {
    let mut t = open(&[("a.tex", FOREVER), ("b.tex", FINE), ("c.tex", FINE)], cx);
    if !use_tex(&mut t) {
        return;
    }
    t.update(|w, window, cx| {
        w.extras.docs = vec!["a.tex".into(), "b.tex".into(), "c.tex".into()];
        w.recompile_all(window, cx);
    });
    t.wait("the first document's compile", |w, _| {
        w.is_compiling() && w.live_engine.is_some()
    });
    t.update(|w, _, cx| w.stop_compile(cx));
    t.wait("the stop", |w, _| w.last_compile().is_some());
    for _ in 0..300 {
        t.cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    let built: Vec<&str> = ["b.pdf", "c.pdf"]
        .into_iter()
        .filter(|f| t.root.join(f).exists())
        .collect();
    assert!(built.is_empty(), "built after Stop: {built:?}");
}

#[gpui_kit::test]
fn recompile_all_builds_every_document(cx: &mut TestAppContext) {
    let mut t = open(&[("a.tex", FINE), ("b.tex", FINE), ("c.tex", FINE)], cx);
    if !use_tex(&mut t) {
        return;
    }
    // from the palette: the compile menu was never opened
    t.wait("the project's documents", |w, _| w.extras.docs.len() == 3);
    t.update(WorkspaceView::recompile_all);
    t.wait("the last document", |w, _| {
        w.last_compile()
            .is_some_and(|l| l.doc == Path::new("c.tex"))
            && !w.is_compiling()
    });
    for pdf in ["a.pdf", "b.pdf", "c.pdf"] {
        assert!(t.root.join(pdf).exists(), "{pdf} wasn't built");
    }
}

/// workspace-19: Stop before the engine has started.
#[gpui_kit::test]
fn stop_ends_a_compile_that_is_still_being_prepared(cx: &mut TestAppContext) {
    let mut t = open(&[("a.tex", FOREVER)], cx);
    if !use_tex(&mut t) {
        return;
    }
    t.update(|w, window, cx| {
        w.compile(true, window, cx);
        w.stop_compile(cx);
    });
    t.wait("the stop", |w, _| {
        !w.is_compiling()
            && w.last_compile()
                .is_some_and(|l| l.status == spectrum_compile::CompileStatus::Stopped)
    });
}

/// workspace-08: a mistake in the first document, and the user goes to it.
#[gpui_kit::test]
fn going_to_a_mistake_forgets_the_rest_of_recompile_all(cx: &mut TestAppContext) {
    let broken =
        "\\documentclass{article}\n\\begin{document}\n\\begin{itemize}\nx\n\\end{document}\n";
    let mut t = open(&[("a.tex", broken), ("b.tex", FINE), ("c.tex", FINE)], cx);
    if !use_tex(&mut t) {
        return;
    }
    t.update(|w, window, cx| {
        w.extras.docs = vec!["a.tex".into(), "b.tex".into()];
        w.recompile_all(window, cx);
    });
    t.wait("the question", |w, _| w.syntax_question().is_some());
    t.update(|w, window, cx| w.syntax_go(0, window, cx));
    // later, an ordinary compile of another document
    t.update(|w, window, cx| {
        let ask = super::compile::CompileAsk {
            doc: Some("c.tex".into()),
            auto: true,
            ..Default::default()
        };
        w.compile_with(ask, window, cx);
    });
    t.wait("the compile", |w, _| {
        w.last_compile().is_some() && !w.is_compiling()
    });
    assert!(t.root.join("c.pdf").exists());
    assert!(
        !t.root.join("b.pdf").exists(),
        "the leftover list ran by itself"
    );
}

/// The TeX programs still running for this test's folder.
#[cfg(unix)]
fn tex_running(base: &Path) -> bool {
    std::process::Command::new("/usr/bin/pgrep")
        .args(["-f", &format!("pdflatex.*{}", base.display())])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// compile-05: `quit` quits the app, else the project closes to Home.
#[cfg(unix)]
fn compile_ends_with(quit: bool, cx: &mut TestAppContext) {
    let mut t = open(&[("a.tex", FOREVER)], cx);
    if !use_tex(&mut t) {
        return;
    }
    let runner = t.update(|w, window, cx| {
        w.compile(true, window, cx);
        w.runner.clone()
    });
    for _ in 0..500 {
        t.cx.run_until_parked();
        if tex_running(&t.base) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(tex_running(&t.base), "the compile started");
    // no handle of the test's keeps the workspace
    let Loop {
        cx,
        shell,
        workspace,
        base,
        _dir,
        ..
    } = t;
    let gone = workspace.downgrade();
    drop(workspace);
    if quit {
        cx.update(|_, cx| drop(crate::quit::on_app_quit(cx)));
    } else {
        cx.update(|window, cx| shell.update(cx, |s, cx| s.show_home(window, cx)));
        cx.run_until_parked();
        assert!(gone.upgrade().is_none(), "the workspace is closed");
    }
    std::thread::sleep(Duration::from_secs(3));
    let left = tex_running(&base);
    runner.cancel();
    assert!(!left, "pdflatex runs on");
}

#[cfg(unix)]
#[gpui_kit::test]
fn quitting_ends_a_compile(cx: &mut TestAppContext) {
    compile_ends_with(true, cx);
}

#[cfg(unix)]
#[gpui_kit::test]
fn closing_the_project_ends_its_compile(cx: &mut TestAppContext) {
    compile_ends_with(false, cx);
}

/// checkers-02: with a stand-in for Java, which writes its process id.
#[cfg(unix)]
#[gpui_kit::test]
fn quitting_ends_languagetool_and_saves_the_open_file(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let mut t = open(&[("a.md", "One.")], cx);
    let java = t.base.join("java");
    std::fs::write(&java, "#!/bin/sh\necho $$ > pid\nexec sleep 60\n").unwrap();
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (server, folder) = (
        t.cx.update(|_, cx| crate::languages::server(cx)),
        t.base.clone(),
    );
    crate::runtime::spawn_detached(async move {
        let _ = server.ensure(Some(&java), &folder).await;
    });
    let pid = (0..500)
        .find_map(|_| {
            std::thread::sleep(Duration::from_millis(20));
            std::fs::read_to_string(t.base.join("pid"))
                .ok()
                .filter(|pid| pid.ends_with('\n'))
        })
        .expect("Java started");
    t.type_in("a.md", "Two. ");
    let asked = std::time::Instant::now();
    t.cx.cx.update(|cx| drop(crate::quit::on_app_quit(cx)));
    assert!(asked.elapsed() < Duration::from_millis(500));
    let ended = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        let ps = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", pid.trim()])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&ps.stdout).trim().to_owned();
        state.is_empty() || state.starts_with('Z')
    });
    assert!(ended, "Java runs on");
    let saved = std::fs::read_to_string(t.root.join("a.md")).unwrap();
    assert!(saved.contains("Two."), "{saved}");
}

mod files;
mod panels;
