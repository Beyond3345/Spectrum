//! The panel with a scripted model (no network): an answer drawn as it streams, its edits handed
//! on when it ends, Stop, and errors.
#![allow(clippy::unwrap_used, reason = "test helpers")]

use std::cell::RefCell;
use std::rc::Rc;

use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedSender;
use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use spectrum_ai::assistant::{Ask, Context as AskContext, QuickAction};
use spectrum_ai::{AssistantMessage, ModelRole, Request, StopReason, StreamEvent};
use spectrum_i18n::Locale;
use spectrum_theme::{ColourStyle, ThemeMode};

use super::markdown::Block;
use super::{AssistantEvent, AssistantPanel, Source};

type Calls = Rc<RefCell<Vec<(ModelRole, Request, UnboundedSender<StreamEvent>)>>>;

/// A model whose answers the test writes: each request gets a channel.
#[derive(Clone, Default)]
pub(crate) struct Script {
    pub calls: Calls,
}

impl Script {
    pub fn source(&self) -> Source {
        let calls = self.calls.clone();
        Rc::new(move |role, request| {
            let (tx, rx) = futures::channel::mpsc::unbounded();
            calls.borrow_mut().push((role, request, tx));
            rx.boxed()
        })
    }

    pub fn say(&self, call: usize, text: &str) {
        let calls = self.calls.borrow();
        calls[call]
            .2
            .unbounded_send(StreamEvent::TextDelta(text.into()))
            .unwrap();
    }

    pub fn end(&self, call: usize, reason: StopReason) {
        let calls = self.calls.borrow();
        let tx = &calls[call].2;
        let message = AssistantMessage {
            text: String::new(),
            tool_calls: Vec::new(),
            replay: None,
        };
        tx.unbounded_send(StreamEvent::Stop { reason, message })
            .unwrap();
        calls[call].2.close_channel();
    }
}

const FILE: &str = "\\section{One}\nA sentense with a typo.\n";

fn panel(cx: &mut TestAppContext) -> (Entity<AssistantPanel>, Script, &mut VisualTestContext) {
    cx.update(|cx| crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
    let script = Script::default();
    let source = script.source();
    let (panel, cx) = cx.add_window_view(|window, cx| {
        let context = Rc::new(|_: &gpui_kit::App| {
            Some(AskContext {
                path: "main.tex".into(),
                text: FILE.into(),
                selection: Some(14..38),
                compile_log: "! Undefined control sequence.".into(),
                ..AskContext::default()
            })
        });
        let selection = Rc::new(|_: &gpui_kit::App| Some("main.tex · 1 line selected".into()));
        AssistantPanel::new(context, selection, source, window, cx)
    });
    (panel, script, cx)
}

fn events(
    panel: &Entity<AssistantPanel>,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<AssistantEvent>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    cx.update(|_, cx| {
        cx.subscribe(panel, move |_, event: &AssistantEvent, _| {
            if let AssistantEvent::Edits {
                entry,
                path,
                blocks,
                selection,
            } = event
            {
                sink.borrow_mut().push(AssistantEvent::Edits {
                    entry: *entry,
                    path: path.clone(),
                    blocks: blocks.clone(),
                    selection: selection.clone(),
                });
            }
        })
        .detach();
    });
    seen
}

fn answer(
    panel: &Entity<AssistantPanel>,
    cx: &mut VisualTestContext,
) -> (Vec<Block>, bool, String) {
    cx.read(|cx| {
        let p = panel.read(cx);
        let e = p.entries.last().unwrap();
        (e.blocks.clone(), e.preparing, e.text.clone())
    })
}

#[gpui_kit::test]
fn an_answer_is_drawn_as_it_streams_and_its_edits_go_out_at_the_end(cx: &mut TestAppContext) {
    let (panel, script, cx) = panel(cx);
    let seen = events(&panel, cx);
    cx.update(|_, cx| {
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
    cx.run_until_parked();
    {
        let calls = script.calls.borrow();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, ModelRole::Main);
    }
    let label = cx.read(|cx| panel.read(cx).entries[0].text.clone());
    assert_eq!(label, "Polish the selection");

    script.say(0, "I fixed **one** typo");
    cx.run_until_parked();
    let (blocks, preparing, _) = answer(&panel, cx);
    assert!(matches!(&blocks[..], [Block::Paragraph(p)] if p.text == "I fixed one typo"));
    assert!(!preparing);

    // a block on its way is hidden and said to be coming
    script.say(0, ".\n\n<<<<<<< SEARCH\nA sentense with a typo.\n=====");
    cx.run_until_parked();
    let (blocks, preparing, _) = answer(&panel, cx);
    assert!(matches!(&blocks[..], [Block::Paragraph(p)] if p.text == "I fixed one typo."));
    assert!(preparing);
    assert!(seen.borrow().is_empty(), "nothing goes out before the end");

    script.say(0, "==\nA sentence with a typo.\n>>>>>>> REPLACE\n");
    script.end(0, StopReason::EndTurn);
    cx.run_until_parked();
    assert!(!cx.read(|cx| panel.read(cx).is_running()));
    let seen = seen.borrow();
    let [
        AssistantEvent::Edits {
            entry,
            path,
            blocks,
            selection,
        },
    ] = &seen[..]
    else {
        panic!("one Edits event");
    };
    assert_eq!((*entry, path.as_str()), (1, "main.tex"));
    assert_eq!(blocks[0].replace, "A sentence with a typo.");
    assert_eq!(selection.clone(), Some(14..38));
    drop(seen);

    // edits placed in the editor offer Review side by side, until they move to the agent's review
    let review = |cx: &mut VisualTestContext| cx.read(|cx| panel.read(cx).entries[1].review);
    cx.update(|_, cx| panel.update(cx, |p, cx| p.note_edits(1, 1, 0, 0, "main.tex", cx)));
    assert!(review(cx));
    cx.update(|_, cx| panel.update(cx, |p, cx| p.edits_moved(1, 1, cx)));
    assert!(!review(cx));
    let note = cx.read(|cx| panel.read(cx).entries[1].note.clone());
    assert_eq!(
        note.as_deref(),
        Some("1 change moved to the agent’s review, beside the PDF.")
    );
}

#[gpui_kit::test]
fn stop_keeps_what_was_said_and_cancels_the_request(cx: &mut TestAppContext) {
    let (panel, script, cx) = panel(cx);
    cx.update(|_, cx| panel.update(cx, |p, cx| p.send(Ask::Chat("Why?".into()), cx)));
    cx.run_until_parked();
    script.say(0, "Because");
    cx.run_until_parked();
    cx.update(|_, cx| panel.update(cx, AssistantPanel::stop));
    assert!(script.calls.borrow()[0].1.cancel.is_cancelled());
    // words that come after Stop are not drawn
    let _ = script.calls.borrow()[0]
        .2
        .unbounded_send(StreamEvent::TextDelta(" more".into()));
    cx.run_until_parked();
    let (_, _, text) = answer(&panel, cx);
    assert_eq!(text, "Because");
    // the chat goes on with the words said so far
    cx.update(|_, cx| panel.update(cx, |p, cx| p.send(Ask::Chat("And?".into()), cx)));
    cx.run_until_parked();
    assert_eq!(script.calls.borrow()[1].1.messages.len(), 3);
}

#[gpui_kit::test]
fn a_cut_answer_and_an_error_are_said(cx: &mut TestAppContext) {
    let (panel, script, cx) = panel(cx);
    cx.update(|_, cx| panel.update(cx, |p, cx| p.send(Ask::ExplainLog, cx)));
    cx.run_until_parked();
    script.say(0, "The error means");
    script.end(0, StopReason::MaxTokens);
    cx.run_until_parked();
    assert!(cx.read(|cx| panel.read(cx).entries[1].cut));

    cx.update(|_, cx| panel.update(cx, |p, cx| p.send(Ask::Chat("Hi".into()), cx)));
    cx.run_until_parked();
    let _ = script.calls.borrow()[1]
        .2
        .unbounded_send(StreamEvent::Error(spectrum_ai::LlmError::NoKey));
    script.calls.borrow()[1].2.close_channel();
    cx.run_until_parked();
    let (_, _, text) = answer(&panel, cx);
    assert!(text.starts_with("Request failed: No AI model is set up yet."));
    assert!(cx.read(|cx| panel.read(cx).entries[3].error));
}

/// A7, A9, A15: a chat is kept in `.spectrum/chats` after its answer with the model chosen in its menu, listed for
/// History, opened again with its messages, and deleted.
#[gpui_kit::test]
fn a_chat_is_kept_with_its_model_and_opened_again(cx: &mut TestAppContext) {
    let (panel, script, cx) = panel(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.set_root(root.clone(), cx);
            p.chats.models = vec![("m-1".into(), "One".into()), ("m-2".into(), "Two".into())];
            p.chats.thread.model = Some("m-2".into());
            // A8: the persona picked is kept with the chat
            let starter = spectrum_ai::personas::personas(&serde_json::Value::Null)[1].clone();
            p.set_persona(Some(starter), cx);
            p.send(Ask::Chat("What does this section say?".into()), cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(script.calls.borrow()[0].1.model.as_deref(), Some("m-2"));
    script.say(0, "It names **one** thing.");
    script.end(0, StopReason::EndTurn);
    cx.run_until_parked();
    let listed = crate::agent::thread::list_chats(&root, Locale::EnAu);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].title, "What does this section say?");
    let saved = crate::agent::thread::load(&root, &listed[0].id, Locale::EnAu).unwrap();
    assert_eq!(saved.model.as_deref(), Some("m-2"));
    let persona = spectrum_ai::personas::personas(&serde_json::Value::Null)[1]
        .id
        .clone();
    assert_eq!(saved.persona.as_deref(), Some(persona.as_str()));
    assert_eq!(saved.messages.len(), 2);
    // not one of the agent's threads
    assert_eq!(crate::agent::thread::list(&root, Locale::EnAu).len(), 0);

    cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.new_chat(cx);
            p.set_persona(None, cx);
        });
    });
    assert!(cx.read(|cx| panel.read(cx).entries.is_empty()));
    let id = listed[0].id.clone();
    cx.update(|_, cx| panel.update(cx, |p, cx| p.open_chat(&id, cx)));
    cx.run_until_parked();
    cx.read(|cx| {
        let p = panel.read(cx);
        assert_eq!(p.entries.len(), 2);
        assert!(p.entries[0].user && !p.entries[1].user);
        assert_eq!(p.chats.thread.id, id);
        assert_eq!(p.persona().map(|p| p.id.as_str()), Some(persona.as_str()));
    });
    cx.update(|_, cx| panel.update(cx, |p, cx| p.remove_chat(id.clone(), cx)));
    cx.run_until_parked();
    assert_eq!(
        crate::agent::thread::list_chats(&root, Locale::EnAu).len(),
        0
    );
}

/// A7: History's search keeps the chats whose title holds the words, ignoring case; a chat other than the
/// open one is deleted from its row and the open chat stays.
#[gpui_kit::test]
fn history_finds_chats_by_title_and_deletes_one_from_its_row(cx: &mut TestAppContext) {
    use crate::agent::thread::{self, ChatMessage, Thread};
    let summary = |id: &str, title: &str| thread::Summary {
        id: id.into(),
        title: title.into(),
        updated_at: String::new(),
        edit_chat: false,
        references: false,
    };
    let list = [
        summary("a", "Fix the Introduction"),
        summary("b", "Shorten the abstract"),
    ];
    let found = super::chats::matching(&list, "  INTRO ");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "a");
    assert_eq!(super::chats::matching(&list, "").len(), 2);
    assert_eq!(super::chats::matching(&list, "methods").len(), 0);

    let (panel, _, cx) = panel(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    for (id, mode) in [("c1", "assistant"), ("c2", "references")] {
        let chat = Thread {
            id: id.into(),
            title: format!("Chat {id}"),
            mode: mode.into(),
            created_at: "2026-01-01".into(),
            updated_at: "2026-01-01".into(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content: "Hi".into(),
                created_at: "2026-01-01".into(),
                meta: None,
            }],
            ..Thread::default()
        };
        thread::save(&root, &chat, None, spectrum_ui::Locale::EnAu).unwrap();
    }
    let listed = thread::list_chats(&root, Locale::EnAu);
    assert!(listed.iter().any(|s| s.id == "c2" && s.references));
    cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.set_root(root.clone(), cx);
            p.chats.thread.id = "c1".into();
            p.remove_chat("c2".into(), cx);
        });
    });
    cx.run_until_parked();
    let left: Vec<String> = thread::list_chats(&root, Locale::EnAu)
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(left, ["c1"]);
    assert_eq!(cx.read(|cx| panel.read(cx).chats.thread.id.clone()), "c1");
}

/// A2: Translate with the Whole project scope goes to the Spectrum agent as a task; no model is asked here.
#[gpui_kit::test]
fn a_whole_project_translation_goes_to_the_agent(cx: &mut TestAppContext) {
    let (panel, script, cx) = panel(cx);
    let tasks = Rc::new(RefCell::new(Vec::new()));
    let sink = tasks.clone();
    cx.update(|_, cx| {
        cx.subscribe(&panel, move |_, event: &AssistantEvent, _| {
            if let AssistantEvent::AgentTask(prompt) = event {
                sink.borrow_mut().push(prompt.clone());
            }
        })
        .detach();
    });
    cx.update(|window, cx| {
        panel.update(cx, |p, cx| {
            p.translate_project = true;
            p.quick(QuickAction::Translate("German".into()), window, cx);
        });
    });
    cx.run_until_parked();
    assert!(script.calls.borrow().is_empty());
    assert_eq!(
        tasks.borrow().as_slice(),
        [
            "Translate all .tex files in the project to German. Preserve LaTeX commands, environments, labels and citation keys."
        ]
    );
}
