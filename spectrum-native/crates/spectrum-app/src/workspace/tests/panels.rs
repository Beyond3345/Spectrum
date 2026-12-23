//! What the 3.1 audit found in the panels beside the editor: the Assistant's offers and checkpoints, Review's
//! runs, a research task's skill, and the files a watcher tells of.

use super::{Loop, open};
use crate::review::Check;
use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedSender;
use gpui_kit::{Resource, TestAppContext, px, size};
use spectrum_ai::assistant::{Ask, QuickAction};
use spectrum_ai::{AssistantMessage, StopReason, StreamEvent};
use spectrum_core::watcher::FsEvent;
use spectrum_editor::{HunkEvent, SelectionSet};
use spectrum_references::review::Group;
use spectrum_theme::ToolsTab;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

type Calls = Rc<RefCell<Vec<UnboundedSender<StreamEvent>>>>;

impl Loop<'_> {
    /// The Assistant, open, answering what [`Loop::answer`] says.
    fn assistant(&mut self) -> Calls {
        let calls: Calls = Rc::default();
        let sink = calls.clone();
        self.update(|w, window, cx| {
            w.set_assistant_source(Rc::new(move |_, _| {
                let (tx, rx) = futures::channel::mpsc::unbounded();
                sink.borrow_mut().push(tx);
                rx.boxed()
            }));
            w.set_assistant_open(true, window, cx);
        });
        calls
    }

    fn ask(&mut self) {
        let panel = self.update(|w, _, _| w.assistant()).unwrap();
        self.cx.update(|_, cx| {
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
        self.cx.run_until_parked();
    }

    /// The last question's answer: `old` becomes `new`.
    fn answer(&mut self, calls: &Calls, old: &str, new: &str) {
        self.answer_all(calls, &[(old, new)]);
    }

    /// The last question's answer, with an edit for each pair.
    fn answer_all(&mut self, calls: &Calls, edits: &[(&str, &str)]) {
        let tx = calls.borrow().last().unwrap().clone();
        let mut text = String::from("Here.\n");
        for (old, new) in edits {
            text += &[
                "<<<<<<< SEARCH\n",
                old,
                "\n=======\n",
                new,
                "\n>>>>>>> REPLACE\n",
            ]
            .concat();
        }
        tx.unbounded_send(StreamEvent::TextDelta(text)).unwrap();
        tx.unbounded_send(StreamEvent::Stop {
            reason: StopReason::EndTurn,
            message: AssistantMessage {
                text: String::new(),
                tool_calls: Vec::new(),
                replay: None,
            },
        })
        .unwrap();
        tx.close_channel();
        self.cx.run_until_parked();
    }

    /// Accepts the first change shown in the open file.
    fn accept(&mut self) {
        let editor = self.update(|w, _, _| w.editor()).unwrap();
        self.cx.update(|_, cx| {
            editor.update(cx, |e, cx| {
                let id = e.hunk_blocks()[0].id;
                e.press_hunk(HunkEvent::Accept(id), cx);
            });
        });
    }

    fn wait_text(&mut self, rel: &str, has: &str) -> bool {
        for _ in 0..200 {
            self.cx.run_until_parked();
            if self.text(rel).contains(has) {
                return true;
            }
            self.cx
                .executor()
                .advance_clock(std::time::Duration::from_millis(50));
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }

    fn told(&mut self, event: &FsEvent) {
        self.update(|w, window, cx| w.on_fs_event(event, window, cx));
        self.cx.run_until_parked();
    }
}

const TEXT: &str = "one\ntwo\nthree\nfour\n";

/// panels-07
#[gpui_kit::test]
fn a_new_chats_first_accept_saves_its_own_checkpoint(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let calls = t.assistant();
    let count = |t: &Loop| {
        spectrum_git::history::list(&t.root)
            .unwrap_or_default()
            .iter()
            .filter(|c| c.label == "Before AI changes")
            .count()
    };
    t.ask();
    t.answer(&calls, "one", "ONE");
    t.accept();
    assert!(t.wait_text("main.tex", "ONE"));
    assert_eq!(count(&t), 1);
    let panel = t.update(|w, _, _| w.assistant()).unwrap();
    t.cx.update(|_, cx| panel.update(cx, crate::assistant::AssistantPanel::new_chat));
    t.ask();
    t.answer(&calls, "two", "TWO");
    t.accept();
    assert!(t.wait_text("main.tex", "TWO"));
    assert_eq!(count(&t), 2, "the second chat's Accept saved no checkpoint");
}

/// workspace-32
#[gpui_kit::test]
fn a_second_quick_accept_waits_for_the_answers_checkpoint(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let calls = t.assistant();
    t.ask();
    t.answer_all(&calls, &[("one", "ONE"), ("two", "TWO")]);
    let editor = t.update(|w, _, _| w.editor()).unwrap();
    t.cx.update(|_, cx| {
        editor.update(cx, |e, cx| {
            let ids: Vec<u64> = e.hunk_blocks().iter().map(|b| b.id).collect();
            assert_eq!(ids.len(), 2);
            for id in ids {
                e.press_hunk(HunkEvent::Accept(id), cx);
            }
        });
    });
    // nothing has run yet: the checkpoint isn't made
    assert_eq!(
        t.text("main.tex"),
        TEXT,
        "an edit was made before the checkpoint"
    );
    assert!(t.wait_text("main.tex", "ONE") && t.wait_text("main.tex", "TWO"));
    let made = spectrum_git::history::list(&t.root).unwrap_or_default();
    let before: Vec<_> = made
        .iter()
        .filter(|c| c.label == "Before AI changes")
        .collect();
    assert_eq!(before.len(), 1, "one checkpoint for the answer");
}

/// panels-11
#[gpui_kit::test]
fn an_answer_leaves_the_cursor_where_the_user_is_typing(cx: &mut TestAppContext) {
    let mut t = open(&[("other.tex", "mine\n"), ("main.tex", TEXT)], cx);
    let calls = t.assistant();
    t.open_file("main.tex");
    t.ask();
    // the user goes on writing in another file
    t.open_file("other.tex");
    t.type_in("other.tex", "typed ");
    t.answer(&calls, "three", "THREE");
    let file = t.update(|w, _, _| w.open_file().map(Path::to_path_buf));
    assert_eq!(
        file,
        Some(PathBuf::from("other.tex")),
        "the answer took the user to its file"
    );
}

/// panels-11, in the file asked about
#[gpui_kit::test]
fn an_answer_leaves_the_cursor_in_the_line_being_typed(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let calls = t.assistant();
    t.ask();
    t.type_in("main.tex", "typed ");
    let editor = t.update(|w, _, _| w.editor()).unwrap();
    let cursor = |t: &mut Loop| t.cx.read(|cx| editor.read(cx).selections().clone());
    let before = cursor(&mut t);
    assert_eq!(before, SelectionSet::cursor("typed ".len()));
    t.answer(&calls, "three", "THREE");
    assert_eq!(cursor(&mut t), before, "the cursor moved to the change");
}

/// workspace-24
#[gpui_kit::test]
fn accept_works_in_a_tab_closed_and_opened_again(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let calls = t.assistant();
    t.ask();
    t.answer(&calls, "one", "ONE");
    t.update(|w, window, cx| w.close_tab(Path::new("main.tex"), window, cx));
    t.pause();
    t.open_file("main.tex");
    t.ask();
    t.answer(&calls, "two", "TWO");
    let offered = t.update(|w, _, _| w.offered_in(Path::new("main.tex")));
    t.accept();
    assert!(
        t.wait_text("main.tex", "TWO"),
        "Accept did nothing ({offered} changes still counted, one shown)"
    );
}

/// panels-10: as Research's "Draft related work", before the Agent was opened in this project.
#[gpui_kit::test]
fn a_research_tasks_skill_is_picked_the_first_time(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let give = |t: &mut Loop| {
        t.update(|w, window, cx| {
            w.set_agent_open(true, window, cx);
            let panel = w.agent().unwrap();
            panel.update(cx, |p, cx| {
                p.take_task(
                    "Draft it",
                    "spectrum-related-work",
                    None,
                    false,
                    None,
                    window,
                    cx,
                );
            });
        });
        for _ in 0..60 {
            t.cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        t.update(|w, _, cx| {
            w.agent()
                .unwrap()
                .read(cx)
                .picked_skill()
                .map(str::to_owned)
        })
    };
    let first = give(&mut t);
    let second = give(&mut t);
    assert_eq!(second.as_deref(), Some("spectrum-related-work"));
    assert_eq!(first, second, "the first task went without its skill");
}

/// panels-09
#[gpui_kit::test]
fn a_check_waiting_for_its_compile_ends_when_another_is_run(cx: &mut TestAppContext) {
    waiting_check(cx, true);
}

/// The control: run alone, it goes on once the other compile ends.
#[gpui_kit::test]
fn a_check_waiting_for_its_compile_goes_on_after_it(cx: &mut TestAppContext) {
    waiting_check(cx, false);
}

fn waiting_check(cx: &mut TestAppContext, another: bool) {
    const DOC: &str = "\\documentclass{article}\n\\begin{document}\nHi.\n\\end{document}\n";
    let mut t = open(&[("main.tex", DOC)], cx);
    t.update(|w, window, cx| w.set_tools_tab(ToolsTab::Review, window, cx));
    t.wait("Review", |w, _| w.review_panel().is_some());
    let panel = t.update(|w, _, _| w.review_panel().cloned()).unwrap();
    let (pdf, source) = (
        Check::Group(Group::Accessibility),
        Check::Group(Group::References),
    );
    // another compile is under way, so the PDF half waits
    t.update(|w, _, cx| w.set_compiling(true, cx));
    let run = |t: &mut Loop, check| {
        t.cx.update(|_, cx| panel.update(cx, |p, cx| p.run(vec![check], cx)));
    };
    run(&mut t, pdf);
    let waits = panel.clone();
    t.wait("the source half", move |_, cx| {
        let p = waits.read(cx);
        p.running(pdf) && p.results().groups.contains_key(&Group::Accessibility)
    });
    if another {
        run(&mut t, source);
        let done = panel.clone();
        t.wait("References", move |_, cx| !done.read(cx).running(source));
    }
    t.update(|w, _, cx| w.set_compiling(false, cx));
    let started = t.update(|w, _, _| w.compile_id);
    for _ in 0..200 {
        if t.update(|w, _, _| w.compile_id != started) {
            break;
        }
        t.cx.run_until_parked();
        t.cx.executor()
            .advance_clock(std::time::Duration::from_millis(50));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (running, compiled) =
        t.update(|w, _, cx| (panel.read(cx).running(pdf), w.compile_id != started));
    assert!(
        !running || compiled,
        "Accessibility says Running… with nothing working on it"
    );
}

/// workspace-15
#[gpui_kit::test]
fn a_folder_renamed_outside_is_noticed_for_its_open_files(cx: &mut TestAppContext) {
    let mut t = open(&[("chapters/one.tex", "one\n")], cx);
    std::fs::rename(t.root.join("chapters"), t.root.join("parts")).unwrap();
    // what macOS reports: the two folders, no file
    let (gone, new) = (t.root.join("chapters"), t.root.join("parts"));
    t.told(&FsEvent::Changed(gone.clone()));
    t.told(&FsEvent::Removed(gone));
    t.told(&FsEvent::Changed(new));
    t.pause();
    let marked = t.update(|w, _, _| w.is_deleted(Path::new("chapters/one.tex")));
    t.type_in("chapters/one.tex", "typed ");
    t.pause();
    assert!(
        !t.root.join("chapters").exists(),
        "the autosave made the old folder again (marked as deleted: {marked})"
    );
}

/// workspace-26
#[gpui_kit::test]
fn a_picture_drawn_again_is_shown_again(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let file = t.root.join("plot.png");
    image::RgbaImage::new(3, 3).save(&file).unwrap();
    t.wait("the picture in the tree", |w, _| {
        w.items.iter().any(|i| i.rel == Path::new("plot.png"))
    });
    let source = Resource::Path(file.clone().into());
    // the width of the picture as the preview's `img` has it
    let width = |t: &mut Loop| {
        for _ in 0..100 {
            let found = t.cx.update(|_, cx| {
                cx.fetch_asset::<gpui_kit::ImgResourceLoader>(&source)
                    .map(|image| image.unwrap().size(0).width.0)
            });
            if let Some(width) = found {
                return width;
            }
            t.cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the picture never loaded");
    };
    t.update(|w, window, cx| w.open(Path::new("plot.png"), window, cx));
    t.cx.run_until_parked();
    assert!(
        t.cx.update(|_, cx| cx.has_asset::<gpui_kit::ImgResourceLoader>(&source)),
        "the preview loaded it"
    );
    assert_eq!(width(&mut t), 3);
    image::RgbaImage::new(7, 7).save(&file).unwrap();
    t.told(&FsEvent::Changed(file));
    t.pause();
    t.update(|w, window, cx| {
        w.open(Path::new("main.tex"), window, cx);
        w.open(Path::new("plot.png"), window, cx);
    });
    t.pause();
    assert_eq!(width(&mut t), 7, "the old picture is still shown");
}

/// visual-01
#[gpui_kit::test]
fn every_toolbar_button_can_be_reached_in_a_small_window(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let reachable = |t: &mut Loop| {
        let pane = t.cx.debug_bounds("editor-toolbar").unwrap();
        ["Insert", "Tools", "Assistant", "Agent"].map(|name| {
            let button = t.cx.debug_bounds(name);
            (
                name,
                button
                    .is_some_and(|b| pane.contains(&b.origin) && pane.contains(&b.bottom_right())),
            )
        })
    };
    let wide = reachable(&mut t);
    assert!(wide.iter().all(|b| b.1), "in a wide window: {wide:?}");
    t.cx.simulate_resize(size(px(860.), px(520.)));
    t.cx.run_until_parked();
    let small = reachable(&mut t);
    assert!(small.iter().all(|b| b.1), "in a small window: {small:?}");
    // the others show whole or not at all (Insert's menu has them)
    let row = t.cx.debug_bounds("Insert").unwrap();
    let end = t.cx.debug_bounds("Assistant").unwrap().left();
    for name in ["Figure", "Table", "Diagram", "Jyutping"] {
        let b = t.cx.debug_bounds(name).unwrap();
        let shown = b.top() < row.bottom();
        assert!(!shown || b.right() <= end, "{name} is cut off");
    }
}

/// visual-02
#[gpui_kit::test]
fn the_assistants_tabs_can_be_read(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let _calls = t.assistant();
    let labels = |t: &mut Loop, width: f32| {
        t.cx.simulate_resize(size(px(width), px(800.)));
        t.cx.run_until_parked();
        ["assistant-tab-label", "references-tab-label"]
            .map(|l| t.cx.debug_bounds(l).unwrap().size.width)
    };
    let whole = labels(&mut t, 2600.);
    assert_eq!(labels(&mut t, 1280.), whole, "at the default size");
    assert_eq!(labels(&mut t, 860.), whole, "in the smallest window");
}

/// visual-17
#[gpui_kit::test]
fn the_assistants_send_button_shows_in_the_smallest_window(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let calls = t.assistant();
    t.ask();
    t.answer(&calls, "two", "zwei");
    t.pause();
    let changes = t.update(|w, _, cx| w.assistant().unwrap().read(cx).changes);
    assert!(changes > 0, "the review bar shows");
    t.cx.simulate_resize(size(px(860.), px(520.)));
    t.cx.run_until_parked();
    let panel = t.cx.debug_bounds("assistant-panel").unwrap();
    let send = t.cx.debug_bounds("assistant-send-button").unwrap();
    assert!(
        send.bottom() <= panel.bottom(),
        "{send:?} is below {panel:?}"
    );
    let thread = t.cx.debug_bounds("assistant-thread").unwrap();
    assert!(thread.size.height >= px(60.), "the thread has {thread:?}");
}

/// More words than the Assistant's thread is tall.
fn long(from: u32) -> String {
    (from..from + 60).fold(String::new(), |all, n| {
        all + "Paragraph " + &n.to_string() + ".\n\n"
    })
}

impl Loop<'_> {
    fn stream(&mut self, calls: &Calls, text: &str) {
        let tx = calls.borrow().last().unwrap().clone();
        tx.unbounded_send(StreamEvent::TextDelta(text.into()))
            .unwrap();
        // the words, then what they do to the layout
        for _ in 0..3 {
            self.cx.run_until_parked();
            self.cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    /// Whether a file under the project's `.spectrum` holds `text`.
    fn kept(&self, text: &str) -> bool {
        fn holds(dir: &Path, text: &str) -> bool {
            std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .any(|e| {
                    let path = e.path();
                    if path.is_dir() {
                        holds(&path, text)
                    } else {
                        std::fs::read_to_string(&path).is_ok_and(|t| t.contains(text))
                    }
                })
        }
        holds(&self.root.join(".spectrum"), text)
    }

    fn wait_kept(&mut self, text: &str) -> bool {
        for _ in 0..100 {
            self.cx.run_until_parked();
            if self.kept(text) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }
}

/// panels-20
#[gpui_kit::test]
fn an_answer_read_from_its_start_isnt_pulled_to_its_end(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let calls = t.assistant();
    t.ask();
    t.stream(&calls, &long(0));
    assert!(t.cx.debug_bounds("thread-latest").is_none(), "it follows");
    let thread = t.cx.debug_bounds("assistant-thread").unwrap();
    t.cx.simulate_event(gpui_kit::ScrollEvent {
        position: thread.center(),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(400.))),
        ..gpui_kit::ScrollEvent::default()
    });
    t.stream(&calls, &long(60));
    let latest = t.cx.debug_bounds("thread-latest");
    assert!(latest.is_some(), "the answer pulled the reader to its end");
    t.cx.simulate_click(latest.unwrap().center(), gpui_kit::Modifiers::default());
    t.stream(&calls, "More.\n");
    assert!(
        t.cx.debug_bounds("thread-latest").is_none(),
        "followed again"
    );
}

/// panels-21
#[gpui_kit::test]
fn a_stopped_answer_and_a_failed_ones_question_are_kept(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let calls = t.assistant();
    let panel = t.update(|w, _, _| w.assistant()).unwrap();
    t.ask();
    t.stream(&calls, "Half an answer");
    t.cx.update(|_, cx| panel.update(cx, crate::assistant::AssistantPanel::stop));
    assert!(t.wait_kept("Half an answer"), "the stopped answer is lost");
    t.cx.update(|_, cx| panel.update(cx, crate::assistant::AssistantPanel::new_chat));

    let question = |t: &mut Loop<'_>, text: &str| {
        let ask = Ask::Chat(text.into());
        t.cx.update(|_, cx| panel.update(cx, |p, cx| p.send(ask, cx)));
        t.cx.run_until_parked();
    };
    question(&mut t, "Why is it so?");
    let tx = calls.borrow().last().unwrap().clone();
    tx.unbounded_send(StreamEvent::Error(spectrum_ai::LlmError::Unreadable))
        .unwrap();
    tx.close_channel();
    assert!(t.wait_kept("Why is it so?"), "the failed question is lost");
}

/// panels-29
#[gpui_kit::test]
fn an_answer_and_its_code_can_be_copied(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    let calls = t.assistant();
    t.ask();
    t.stream(&calls, "Use this:\n\n```latex\n\\alpha\n```\n");
    let tx = calls.borrow().last().unwrap().clone();
    tx.unbounded_send(StreamEvent::Stop {
        reason: StopReason::EndTurn,
        message: AssistantMessage {
            text: String::new(),
            tool_calls: Vec::new(),
            replay: None,
        },
    })
    .unwrap();
    tx.close_channel();
    t.cx.run_until_parked();
    t.cx.update(|window, cx| window.draw(cx).clear(cx));
    let mut copied = |id: &'static str| {
        let button = t.cx.debug_bounds(id).unwrap_or_else(|| panic!("no {id}"));
        t.cx.simulate_click(button.center(), gpui_kit::Modifiers::default());
        let item = t.cx.update(|_, cx| cx.read_from_clipboard());
        item.and_then(|i| i.text()).unwrap_or_default()
    };
    assert_eq!(copied("m1-1-copy").trim_end(), "\\alpha");
    assert_eq!(copied("m1-copy"), "Use this:\n\n```latex\n\\alpha\n```");
}

/// panels-15
#[gpui_kit::test]
fn the_reference_helper_follows_the_main_documents_setup(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT), ("two.tex", "\\cite{b}\n")], cx);
    t.update(|w, window, cx| w.show_reference_helper(true, window, cx));
    t.pause();
    let files = |t: &mut Loop<'_>| {
        t.update(|w, _, cx| {
            let h = w.refs.helper.clone().unwrap();
            format!("{:?}", h.read(cx).setup)
        })
    };
    let before = files(&mut t);
    t.type_in(
        "main.tex",
        "\\bibliographystyle{IEEEtran}\n\\bibliography{refs}\n",
    );
    t.pause();
    assert_ne!(
        files(&mut t),
        before,
        "the setup is as it was before typing"
    );
}

/// The syncs start by themselves (B-311).
#[gpui_kit::test]
fn a_zotero_sync_that_fails_says_so_once(cx: &mut TestAppContext) {
    use spectrum_references::SyncOutcome;
    let mut t = open(&[("main.tex", TEXT)], cx);
    let told = |t: &mut Loop<'_>, why: &str| {
        t.cx.update(|_, cx| {
            cx.set_global(spectrum_ui::LastNotice(
                spectrum_core::UserNotice::new("", ""),
                spectrum_ui::Tone::Info,
            ));
        });
        let outcome = SyncOutcome::Error(why.into());
        t.update(|w, _, cx| w.zotero_synced(&outcome, cx));
        t.cx.run_until_parked();
        t.cx.read(|cx| {
            let notice = &cx.global::<spectrum_ui::LastNotice>().0;
            spectrum_ui::notice_message(notice)
        })
    };
    assert_eq!(told(&mut t, "Zotero said no."), "Zotero said no.");
    assert_eq!(told(&mut t, "Zotero said no."), "", "the same fault again");
    assert_eq!(told(&mut t, "Disk full."), "Disk full.");
    t.update(|w, _, cx| w.zotero_synced(&SyncOutcome::Unreachable("closed".into()), cx));
}

/// settings-03: a caller that waits (the repository's spinner) hears a no.
#[gpui_kit::test]
fn a_no_to_moving_a_project_is_heard(cx: &mut TestAppContext) {
    use crate::github::flow::{Outcome, Project, ask_move};
    let mut t = open(&[("main.tex", TEXT)], cx);
    // what opening the project still does, which may move the focus
    t.pause();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let sink = heard.clone();
    let project = Project {
        root: t.root.clone(),
        name: "Paper".into(),
    };
    t.cx.update(|window, cx| {
        let after = Rc::new(
            move |o: &Outcome, _: &mut gpui_kit::Window, _: &mut gpui_kit::App| {
                sink.borrow_mut().push(matches!(o, Outcome::Stopped));
            },
        );
        ask_move(project, None, after, window, cx);
    });
    t.cx.run_until_parked();
    let up = |t: &mut Loop<'_>| {
        t.cx.update(gpui_kit::component::WindowExt::has_active_dialog)
    };
    assert!(up(&mut t), "the question is up");
    t.cx.simulate_keystrokes("escape");
    t.cx.run_until_parked();
    assert!(!up(&mut t), "Escape didn't reach the question");
    assert_eq!(*heard.borrow(), [true]);
}

/// patterns-12, from the 3.1 audit: a choice the file wouldn't take was back to the old one next time, unsaid.
#[gpui_kit::test]
fn a_choice_that_couldnt_be_saved_is_said(cx: &mut TestAppContext) {
    use spectrum_ui::{LastNotice, Tone};

    let mut t = open(&[("main.tex", "Text.\n")], cx);
    // a folder where each settings file goes: nothing can be written there
    let app = t.base.join("data/settings.json");
    std::fs::remove_file(&app).unwrap();
    std::fs::create_dir_all(app.join("x")).unwrap();
    std::fs::create_dir_all(t.root.join(".spectrum/settings.json/x")).unwrap();
    let mut told = |what: &str, change: &dyn Fn(&mut Loop<'_>)| {
        t.cx.update(|_, cx| {
            if cx.has_global::<LastNotice>() {
                cx.remove_global::<LastNotice>();
            }
        });
        change(&mut t);
        t.wait(what, |_, cx| {
            cx.try_global::<LastNotice>()
                .is_some_and(|n| matches!(n.1, Tone::Error))
        });
    };
    told("the project's choice", &|t| {
        t.update(|w, _, cx| w.set_compile_option("timer", Some(true.into()), cx));
    });
    told("the app's switch", &|t| {
        t.update(|w, _, cx| w.set_app_compile_switch("syntaxCheck", true, cx));
    });
    told("the project's Assistant instructions", &|t| {
        std::fs::remove_dir_all(t.base.join("data")).unwrap();
        std::fs::write(t.base.join("data"), "").unwrap();
        std::fs::write(t.root.join("AGENTS.md"), "Be brief.").unwrap();
        t.update(|w, _, cx| w.instructions_saved("AGENTS.md".into(), "Be brief.".into(), cx));
    });
}

/// core-07, from the 3.1 audit: a silent Windows update that failed was never mentioned.
#[gpui_kit::test]
fn a_failed_update_is_told_at_the_next_start_once(cx: &mut TestAppContext) {
    use spectrum_ui::{LastNotice, Tone};

    let t = open(&[("main.tex", "Text.\n")], cx);
    let local = t.base.join("local");
    std::fs::create_dir_all(&local).unwrap();
    std::fs::write(local.join("update-failed.txt"), "The disk is full.").unwrap();
    let paths = spectrum_core::AppPaths::new(
        t.base.join("data"),
        local.join("logs"),
        t.base.join("projects"),
    );
    t.cx.update(|window, cx| {
        crate::update::tell_failure(&paths, window, cx);
        let told = cx.remove_global::<LastNotice>();
        assert_eq!(told.0.title, "The update wasn’t installed");
        assert_eq!(told.0.detail, "The disk is full.");
        assert!(matches!(told.1, Tone::Error));
        crate::update::tell_failure(&paths, window, cx);
        assert!(!cx.has_global::<LastNotice>());
    });
}

/// compile-17, from the 3.1 audit: a report about the text before an edit doesn't move the marks.
#[gpui_kit::test]
fn a_report_about_an_older_text_is_dropped(cx: &mut TestAppContext) {
    use spectrum_lsp::lsp_types::{Diagnostic, Position, PublishDiagnosticsParams, Range};

    let mut t = open(&[("main.tex", "one two three\n")], cx);
    let uri = spectrum_lsp::file_uri(&t.root.join("main.tex")).unwrap();
    let report = |version, from, to| PublishDiagnosticsParams {
        uri: uri.clone(),
        version,
        diagnostics: vec![Diagnostic {
            range: Range::new(Position::new(0, from), Position::new(0, to)),
            message: "a mark".into(),
            ..Diagnostic::default()
        }],
    };
    let marked = |w: &super::WorkspaceView| {
        let marks = w.docs[0].marks.lsp.iter();
        marks
            .map(|m| (m.squiggle.range.start, m.squiggle.range.end))
            .collect::<Vec<_>>()
    };
    t.update(|w, _, cx| {
        w.docs[0].lsp_version = 2;
        w.lsp_diagnostics(&report(Some(2), 4, 7), cx);
        assert_eq!(marked(w), [(4, 7)]);
        w.lsp_diagnostics(&report(Some(1), 0, 3), cx);
        assert_eq!(marked(w), [(4, 7)], "from the text before the edit");
        // a server that gives no version is taken at its word
        w.lsp_diagnostics(&report(None, 8, 13), cx);
        assert_eq!(marked(w), [(8, 13)]);
    });
}

/// workspace-34, from the 3.1 audit: Compile's menu answers the keys as the app's other menus do.
#[gpui_kit::test]
fn the_compile_menu_answers_the_keyboard(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", "Text.\n")], cx);
    let before = t.cx.update(|window, cx| window.focused(cx));
    let auto = |t: &mut Loop<'_>| t.update(|w, _, _| w.project_compile.clone());
    let show = |t: &mut Loop<'_>| {
        t.update(|w, window, cx| {
            w.toggle_compile_menu(cx);
            w.focus_compile_menu(window, cx);
        });
        t.cx.run_until_parked();
    };
    show(&mut t);
    t.cx.simulate_keystrokes("escape");
    t.cx.run_until_parked();
    assert!(!t.update(|w, _, _| w.is_compile_menu_open()));
    assert_eq!(t.cx.update(|window, cx| window.focused(cx)), before);

    show(&mut t);
    let was = auto(&mut t);
    // down from the first item, choosing nothing that compiles: the second engine
    t.cx.simulate_keystrokes("home down enter");
    t.cx.run_until_parked();
    assert_ne!(auto(&mut t), was, "Enter chose the highlighted line");
    t.cx.simulate_keystrokes("escape");
    t.cx.run_until_parked();
    assert_eq!(t.cx.update(|window, cx| window.focused(cx)), before);
}

/// workspace-34, from the 3.1 audit: ⌃Tab and ⌃⇧Tab go round the tabs.
#[gpui_kit::test]
fn control_tab_goes_round_the_tabs(cx: &mut TestAppContext) {
    let files = [("a.tex", "a\n"), ("b.tex", "b\n"), ("c.tex", "c\n")];
    let mut t = open(&files, cx);
    let tabs = t.update(|w, _, _| w.tabs());
    let at = |t: &mut Loop<'_>| {
        let shown = t
            .update(|w, _, _| w.open_file().map(Path::to_path_buf))
            .unwrap();
        tabs.iter().position(|f| *f == shown).unwrap()
    };
    let start = at(&mut t);
    for step in 1..=3 {
        t.cx.simulate_keystrokes("ctrl-tab");
        t.cx.run_until_parked();
        assert_eq!(at(&mut t), (start + step) % 3);
    }
    t.cx.simulate_keystrokes("ctrl-shift-tab");
    t.cx.run_until_parked();
    assert_eq!(at(&mut t), (start + 2) % 3);
}

/// workspace-34, from the 3.1 audit: File › New Project in a project goes Home with the sheet open.
#[gpui_kit::test]
fn new_project_in_a_project_opens_homes_sheet(cx: &mut TestAppContext) {
    let t = open(&[("main.tex", "Text.\n")], cx);
    t.cx.dispatch_action(crate::actions::NewProject);
    t.cx.run_until_parked();
    let home = t.cx.read(|cx| t.shell.read(cx).home()).expect("Home shows");
    assert!(t.cx.read(|cx| home.read(cx).has_sheet()));
}

/// panels-32, from the 3.1 audit: the grammar panel without a mouse.
#[gpui_kit::test]
fn grammar_issues_are_walked_and_fixed_by_key(cx: &mut TestAppContext) {
    let text = "This is an test. We saw the the cat. It was an dog.\n";
    let mut t = open(&[("main.tex", text)], cx);
    t.update(|w, window, cx| w.set_grammar_open(true, window, cx));
    t.wait("the check", |w, cx| {
        w.grammar().is_some_and(|g| g.read(cx).issues().len() >= 2)
    });
    let panel = t.update(|w, _, _| w.grammar().cloned().unwrap());
    let left = |t: &mut Loop<'_>| t.cx.read(|cx| panel.read(cx).issues().len());
    let at = |t: &mut Loop<'_>| t.cx.update(|window, cx| panel.read(cx).rows.at(window));
    let count = left(&mut t);
    t.cx.update(|window, cx| {
        let focus = gpui_kit::Focusable::focus_handle(panel.read(cx), cx);
        focus.focus(window, cx);
    });
    t.cx.run_until_parked();
    t.cx.simulate_keystrokes("down");
    assert_eq!(at(&mut t), Some(0));
    t.cx.simulate_keystrokes("end down");
    assert_eq!(at(&mut t), Some(count - 1), "stops at the last");
    t.cx.simulate_keystrokes("1");
    t.cx.run_until_parked();
    assert_eq!(left(&mut t), count - 1, "1 made the first fix");
    assert_ne!(t.text("main.tex"), text);
    assert_eq!(
        at(&mut t),
        Some(count - 2),
        "and the keys are still in the list"
    );
    // Enter goes to the issue's place in the text
    t.cx.simulate_keystrokes("home");
    crate::rows::press_enter(t.cx);
    assert_eq!(at(&mut t), None);
}

/// panels-32, from the 3.1 audit: a row of Insights goes to its place by key too.
#[gpui_kit::test]
fn an_insights_row_opens_its_place_by_key(cx: &mut TestAppContext) {
    let files = [
        ("main.tex", "\\section{One}\nWords.\n\\input{two}\n"),
        ("two.tex", "\\section{Two}\nMore words.\n"),
    ];
    let mut t = open(&files, cx);
    t.update(|w, window, cx| w.set_insights_open(true, window, cx));
    t.wait("the report", |w, cx| {
        w.insights().is_some_and(|p| {
            let report = p.read(cx).report();
            report.is_some_and(|r| r.insights.sections.len() == 2)
        })
    });
    t.cx.update(|window, cx| {
        let panel = t.workspace.read(cx).insights().cloned().unwrap();
        let focus = gpui_kit::Focusable::focus_handle(panel.read(cx), cx);
        focus.focus(window, cx);
    });
    t.cx.run_until_parked();
    t.cx.simulate_keystrokes("down down");
    crate::rows::press_enter(t.cx);
    let shown = t.update(|w, _, _| w.open_file().map(Path::to_path_buf));
    assert_eq!(shown, Some(PathBuf::from("two.tex")));
}

/// panels-31: issues found in a text whose tab was closed don't point into the one opened after it.
#[gpui_kit::test]
fn a_checked_file_opened_again_is_checked_again(cx: &mut TestAppContext) {
    let mut t = open(
        &[("main.tex", "This is an test.\n"), ("b.tex", "Fine.\n")],
        cx,
    );
    t.update(|w, window, cx| w.set_grammar_open(true, window, cx));
    t.wait("the check", |w, cx| {
        w.grammar().is_some_and(|g| !g.read(cx).issues().is_empty())
    });
    t.update(|w, window, cx| w.close_tab(Path::new("main.tex"), window, cx));
    t.pause();
    let before = "A longer line than there was.\n";
    std::fs::write(
        t.root.join("main.tex"),
        format!("{before}This is an test.\n"),
    )
    .unwrap();
    t.open_file("main.tex");
    t.wait("the issue where it is now", |w, cx| {
        w.grammar().is_some_and(|g| {
            let issues = g.read(cx).issues();
            !issues.is_empty() && issues.iter().all(|i| i.lint.range.start > before.len())
        })
    });
}

/// panels-31: a line the project's memory refuses stays in its box.
#[gpui_kit::test]
fn a_refused_memory_line_stays_typed(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    t.update(super::super::WorkspaceView::show_instructions);
    let sheet = t.update(|w, _, _| w.instructions_sheet()).unwrap();
    let long = "word ".repeat(400);
    let after = |t: &mut Loop, line: &str| {
        t.cx.update(|window, cx| {
            sheet.update(cx, |s, cx| s.type_line(line, window, cx));
        });
        for _ in 0..40 {
            t.cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        t.cx.read(|cx| sheet.read(cx).typed_line(cx))
    };
    assert_eq!(after(&mut t, &long), long, "refused, and lost");
    assert_eq!(
        after(&mut t, "Use SI units"),
        "",
        "kept, so the box is free"
    );
}

/// settings-21: a checkpoint's label stays in its box until the checkpoint is saved.
#[gpui_kit::test]
fn a_label_stays_until_its_checkpoint_is_saved(cx: &mut TestAppContext) {
    let mut t = open(&[("main.tex", TEXT)], cx);
    t.update(|w, window, cx| w.open_tools_tab(ToolsTab::Versions, window, cx));
    t.wait("the panel", |w, _| w.checkpoints_panel().is_some());
    let panel = t.update(|w, _, _| w.checkpoints_panel().cloned()).unwrap();
    let typed = |t: &mut Loop| t.cx.read(|cx| panel.read(cx).typed_label(cx));
    t.cx.update(|window, cx| {
        panel.update(cx, |p, cx| {
            p.type_label("Draft", window, cx);
            p.save(cx);
        });
    });
    assert_eq!(typed(&mut t), "Draft", "gone before it was saved");
    let now = panel.clone();
    t.wait("the label to be used", move |_, cx| {
        now.read(cx).typed_label(cx).is_empty()
    });
    let saved = spectrum_git::history::list(&t.root).unwrap();
    assert!(saved.iter().any(|c| c.label == "Draft"));
}
