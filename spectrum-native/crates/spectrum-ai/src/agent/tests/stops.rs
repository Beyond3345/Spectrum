//! Stop, Continue, steering and failures.

use super::*;

#[tokio::test]
async fn stop_ends_the_model_call_at_once_and_keeps_what_was_done_and_continue_goes_on_from_the_same_messages()
 {
    let p = Project::new(&[("main.tex", PAPER)]);
    let model = script(vec![
        Reply::Calls(vec![(
            "propose_patch",
            json!({ "path": "a.tex", "content": "A" }),
        )]),
        Reply::Hang("Half an answ"),
    ]);
    let mut conversation = Conversation::default();
    let cancel = CancellationToken::new();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let stopper = cancel.clone();
    let stop_when_heard = async move {
        while let Some(event) = rx.recv().await {
            if event == AgentEvent::Text("Half an answ".into()) {
                stopper.cancel();
            }
        }
    };
    let turn = run_turn(
        &model,
        &NoHost,
        p.turn("write a"),
        Some(&mut conversation),
        Some(tx),
        cancel,
        &Vec::new,
    );
    let (result, ()) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(turn, stop_when_heard)
    })
    .await
    .expect("Stop ended the call");
    assert_eq!(
        (result.ok, result.reply.as_str(), result.incomplete),
        (false, "Half an answ", Some(Incomplete::Stopped))
    );
    assert_eq!(result.changes.len(), 1, "what it prepared is kept");
    assert_eq!(conversation.ended, Some(Incomplete::Stopped));
    assert!(
        matches!(conversation.messages.last(), Some(Message::Assistant(m)) if m.text == "Half an answ")
    );

    // Continue: no new request, only a word to go on
    model
        .replies
        .lock()
        .push_back(Reply::Text("…er, finished."));
    let open = vec![OpenDraft {
        path: "a.tex".into(),
        original: None,
        proposed: "A".into(),
        deleted: false,
    }];
    let turn = Turn {
        resume: true,
        drafts: open,
        ..p.turn("ignored")
    };
    let (again, _) = go(&model, &NoHost, turn, Some(&mut conversation)).await;
    assert_eq!(again.reply, "…er, finished.");
    let requests = model.requests.lock();
    let texts = user_texts(requests.last().unwrap());
    assert_eq!(texts.last().unwrap(), "Continue from where you stopped.");
    assert_eq!(
        texts.iter().filter(|t| t.contains("User prompt:")).count(),
        1
    );
    drop(requests);

    // Stop while a tool runs: every call of the step still gets an answer, and the turn says it was stopped
    let model = script(vec![Reply::Calls(vec![
        ("literature_search", json!({ "query": "q" })),
        ("propose_patch", json!({ "path": "b.tex", "content": "B" })),
    ])]);
    let host = Host {
        together: Some(Arc::new(tokio::sync::Barrier::new(2))),
        ..Host::default()
    };
    let cancel = CancellationToken::new();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let stopper = cancel.clone();
    let stop_at_step = async move {
        while let Some(event) = rx.recv().await {
            if matches!(
                event,
                AgentEvent::Step {
                    status: StepStatus::Started,
                    ..
                }
            ) {
                stopper.cancel();
            }
        }
    };
    let mut thread = Conversation::default();
    let turn = run_turn(
        &model,
        &host,
        p.turn("search"),
        Some(&mut thread),
        Some(tx),
        cancel,
        &Vec::new,
    );
    let (result, ()) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(turn, stop_at_step)
    })
    .await
    .expect("Stop ended the tool");
    assert_eq!(
        (result.reply.as_str(), result.incomplete),
        ("", Some(Incomplete::Stopped))
    );
    let answers: Vec<String> = thread
        .messages
        .iter()
        .filter_map(|m| {
            if let Message::Tool { content, .. } = m {
                Some(content.clone())
            } else {
                None
            }
        })
        .collect();
    assert!(answers[0].contains("Error: Stopped by the user before this finished."));
    assert!(answers[1].contains("Error: Stopped by the user before this ran."));
    assert_eq!(result.changes, []);
}

#[tokio::test]
async fn a_message_steered_into_a_turn_is_read_between_its_steps_and_one_that_comes_too_late_is_handed_back()
 {
    let p = Project::new(&[("main.tex", PAPER)]);
    let model = script(vec![
        Reply::Calls(vec![("list_files", json!({}))]),
        Reply::Text("First answer."),
        Reply::Text("Second answer."),
    ]);
    let queue = Mutex::new(VecDeque::from([
        vec![],
        vec!["Also check the title.".to_owned()],
        vec!["And the abstract.".to_owned()],
        vec![],
        vec![],
        vec!["Too late.".to_owned()],
    ]));
    let steer = move || queue.lock().pop_front().unwrap_or_default();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let result = run_turn(
        &model,
        &NoHost,
        p.turn("go"),
        None,
        Some(tx),
        CancellationToken::new(),
        &steer,
    )
    .await;
    assert_eq!(result.reply, "Second answer.");
    assert_eq!(result.unsent, ["Too late."]);
    let said: Vec<(&str, bool)> = result
        .says
        .iter()
        .map(|s| (s.text.as_str(), s.user))
        .collect();
    assert_eq!(
        said,
        [
            ("Also check the title.", true),
            ("First answer.", false),
            ("And the abstract.", true)
        ]
    );
    let requests = model.requests.lock();
    assert!(user_texts(&requests[1]).contains(&"Also check the title.".to_owned()));
    assert!(user_texts(&requests[2]).contains(&"And the abstract.".to_owned()));
    let heard: Vec<AgentEvent> = std::iter::from_fn(|| rx.try_recv().ok())
        .filter(|e| matches!(e, AgentEvent::User { .. }))
        .collect();
    assert_eq!(heard.len(), 2);
}
