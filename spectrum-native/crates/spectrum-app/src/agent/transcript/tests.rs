use super::*;
use crate::agent::thread::{Meta, StoredSaid};

fn step(tool: &str, about: Option<&str>, ok: bool) -> Step {
    Step {
        tool: tool.into(),
        about: about.map(str::to_owned),
        ok,
        ms: Some(40),
        show: None,
        paused: false,
    }
}

#[test]
fn a_saved_reply_shows_its_steps_and_words_in_order() {
    let reply = ChatMessage::new(
        false,
        "Fixed the citation.",
        Some(Meta {
            steps: vec![
                StoredStep {
                    tool: "read_file".into(),
                    about: Some("refs.bib".into()),
                    ok: true,
                    ..StoredStep::default()
                },
                StoredStep {
                    tool: "step_done".into(),
                    ok: true,
                    ..StoredStep::default()
                },
                StoredStep {
                    tool: "compile".into(),
                    ok: true,
                    show: Some(serde_json::json!({ "text": "0 errors\nmore" })),
                    ..StoredStep::default()
                },
            ],
            says: vec![StoredSaid {
                before: 1,
                text: "Now compiling.".into(),
                user: false,
            }],
            todos: vec![serde_json::json!({ "text": "Check Fig. 2" })],
            ..Meta::default()
        }),
    );
    let items = thread_items(
        &[ChatMessage::new(true, "Fix it", None), reply],
        Locale::EnAu,
    );
    let titles: Vec<String> = items
        .iter()
        .map(|i| match i {
            Item::User { text, .. } => format!("you: {text}"),
            Item::Assistant(t) => format!("says: {t}"),
            Item::Tool(c) => format!("card: {}", c.title),
            Item::Todo(_) => "todo".into(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        titles,
        [
            "you: Fix it",
            "card: Read “refs.bib”",
            "says: Now compiling.",
            "card: Compiled the draft: 0 errors",
            "says: Fixed the citation.",
            "todo"
        ]
    );
}

#[test]
fn a_waiting_question_is_a_card_only_while_it_is_the_last_word() {
    let ask = |dismissed| {
        ChatMessage::new(
            false,
            "Which style?",
            Some(Meta {
                ask: Some(StoredAsk::Question {
                    question: "Which style?".into(),
                    options: vec!["APA".into()],
                    dismissed,
                }),
                ..Meta::default()
            }),
        )
    };
    assert!(matches!(
        thread_items(&[ask(false)], Locale::EnAu)[0],
        Item::Question(_)
    ));
    assert!(matches!(
        thread_items(&[ask(true)], Locale::EnAu)[0],
        Item::Assistant(_)
    ));
    let later = thread_items(
        &[ask(false), ChatMessage::new(true, "APA", None)],
        Locale::EnAu,
    );
    assert!(matches!(later[0], Item::Assistant(_)));
    assert_eq!(
        ask_answer(
            &StoredAsk::Next {
                path: "b.tex".into(),
                dismissed: false
            },
            ""
        ),
        Some("Go on with b.tex.".into())
    );
    assert_eq!(
        ask_answer(
            &StoredAsk::Question {
                question: "?".into(),
                options: Vec::new(),
                dismissed: false
            },
            "  "
        ),
        None
    );
}

#[test]
fn a_live_turn_updates_its_cards_in_place() {
    let mut live = LiveRun::default();
    live.add(AgentEvent::Thinking("Let me ".into()));
    live.add(AgentEvent::Thinking("look.".into()));
    live.add(AgentEvent::Step {
        id: "1".into(),
        status: StepStatus::Started,
        step: step("read_file", Some("main.tex"), true),
    });
    live.add(AgentEvent::Text("Reading".into()));
    live.add(AgentEvent::Text(" it.".into()));
    live.add(AgentEvent::Step {
        id: "1".into(),
        status: StepStatus::Done,
        step: step("read_file", Some("main.tex"), true),
    });
    live.add(AgentEvent::Step {
        id: "2".into(),
        status: StepStatus::Started,
        step: step("compile", None, true),
    });
    assert_eq!(live.items.len(), 4);
    assert_eq!(live.items[0], Item::Thought("Let me look.".into()));
    assert!(
        matches!(&live.items[1], Item::Tool(c) if c.status == CardStatus::Done && c.title == "Read “main.tex”")
    );
    assert_eq!(live.items[2], Item::Assistant("Reading it.".into()));
    live.end();
    assert!(matches!(&live.items[3], Item::Tool(c) if c.status == CardStatus::Failed));
}

#[test]
fn a_held_back_change_loses_its_card_and_a_retry_its_words() {
    let mut live = LiveRun::default();
    live.add(AgentEvent::Step {
        id: "1".into(),
        status: StepStatus::Started,
        step: step("apply_patch", Some("b.tex"), true),
    });
    live.add(AgentEvent::Text("half".into()));
    let mut paused = step("apply_patch", Some("b.tex"), true);
    paused.paused = true;
    live.add(AgentEvent::Step {
        id: "1".into(),
        status: StepStatus::Done,
        step: paused,
    });
    assert_eq!(live.items, [Item::Assistant("half".into())]);
    live.add(AgentEvent::Retry {
        attempt: 1,
        of: 2,
        wait_ms: 2000,
    });
    assert_eq!(live.items, Vec::new());
    assert_eq!(
        live.waiting,
        "The provider is busy. Retrying in 2 s, 1 of 2…"
    );
    live.add(AgentEvent::Plan {
        entries: vec![PlanEntry {
            content: "Read".into(),
            completed: true,
        }],
    });
    assert_eq!(
        live.plan.as_ref().map(|p| p[0].status.as_str()),
        Some("completed")
    );
}
