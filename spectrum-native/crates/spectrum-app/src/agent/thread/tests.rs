use super::*;
use spectrum_ui::Locale;

fn change(path: &str, original: &str, proposed: &str) -> StoredChange {
    StoredChange {
        file_path: path.into(),
        original: Some(original.into()),
        proposed: Some(proposed.into()),
        ..StoredChange::default()
    }
}

fn reply(changes: Vec<StoredChange>) -> ChatMessage {
    ChatMessage::new(
        false,
        "done",
        Some(Meta {
            changes,
            ..Meta::default()
        }),
    )
}

#[test]
fn reads_a_28_agent_thread_and_keeps_unknown_keys() {
    let json = r#"{"id":"lx1-abc","title":"Fix cites","mode":"assistant","createdAt":"2026-01-01T00:00:00.000Z",
      "updatedAt":"2026-01-02T00:00:00.000Z","agent":true,"persona":"p1","pinned":true,
      "messages":[{"role":"user","content":"Fix it","createdAt":"2026-01-01T00:00:00.000Z","meta":{"pictures":["data:x"]}},
      {"role":"assistant","content":"Done","createdAt":"2026-01-01T00:01:00.000Z","meta":{"run":"r:1",
       "changes":[{"filePath":"main.tex","original":"a\n","proposed":"b\n"}],
       "steps":[{"tool":"read_file","about":"main.tex","ok":true,"ms":12}],
       "ask":{"kind":"question","question":"Which?","options":["A","B"]},"future":{"x":1}}}]}"#;
    let thread: Thread = serde_json::from_str(json).expect("2.8's thread");
    assert!(thread.agent);
    assert_eq!(thread.extra.get("pinned"), Some(&Value::Bool(true)));
    let meta = thread.messages[1].meta();
    assert_eq!(meta.steps[0].tool, "read_file");
    assert!(meta.extra.contains_key("future"));
    assert_eq!(
        waiting_ask(&thread.messages),
        Some(StoredAsk::Question {
            question: "Which?".into(),
            options: vec!["A".into(), "B".into()],
            dismissed: false
        })
    );
    let back = serde_json::to_value(&thread).expect("written");
    assert_eq!(back["messages"][1]["meta"]["future"]["x"], 1);
    assert_eq!(
        back["messages"][1]["meta"]["changes"][0]["filePath"],
        "main.tex"
    );
}

#[test]
fn open_changes_are_each_files_latest() {
    let mut messages = vec![
        reply(vec![
            change("a.tex", "1\n", "2\n"),
            change("b.tex", "x\n", "y\n"),
        ]),
        reply(vec![change("a.tex", "1\n", "3\n")]),
    ];
    let open = open_changes(&messages);
    let shown: Vec<_> = open
        .iter()
        .map(|c| (c.path.as_str(), c.proposed.as_str()))
        .collect();
    assert_eq!(shown, [("a.tex", "3\n"), ("b.tex", "y\n")]);

    let last = close_changes(&mut messages, &["a.tex".into()], ChangeStatus::Applied);
    assert_eq!(last, Some(1));
    let open = open_changes(&messages);
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].path, "b.tex");
    assert_eq!(
        messages[0].meta().closed,
        [Closed {
            file_path: "a.tex".into(),
            status: ChangeStatus::Applied
        }]
    );
}

#[test]
fn a_patch_or_missing_base_reads_as_the_file_now() {
    let mut big = change("big.tex", "", "new\n");
    big.original_patch = Some("@@".into());
    let open = open_changes(&[reply(vec![big])]);
    assert_eq!(open[0].original, None);
}

#[test]
fn edit_chats_are_found_but_quick_ones_are_not() {
    let edit = vec![reply(vec![change("a.tex", "1\n", "2\n")])];
    assert!(is_edit_chat(&edit));
    let mut quick = reply(vec![change("a.tex", "1\n", "2\n")]);
    if let Some(m) = quick.meta.as_mut() {
        m.quick = true;
    }
    assert!(!is_edit_chat(&[quick]));
}

#[test]
fn threads_save_list_and_merge() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    let mut thread = Thread {
        id: new_id(),
        title: title_of("Fix the undefined citation on line 89"),
        agent: true,
        created_at: now(),
        updated_at: now(),
        messages: vec![ChatMessage::new(true, "Fix it", None)],
        ..Thread::default()
    };
    let saved = save(root, &thread, None, Locale::EnAu).expect("saved");
    let base = saved.updated_at.clone();
    // another computer adds a message meanwhile
    let mut other = saved.clone();
    other
        .messages
        .push(ChatMessage::new(false, "From the other one", None));
    other.updated_at = "2099-01-01T00:00:00.000Z".into();
    save(root, &other, Some(&base), Locale::EnAu).expect("other saved");
    thread
        .messages
        .push(ChatMessage::new(false, "From this one", None));
    let merged = save(root, &thread, Some(&base), Locale::EnAu).expect("merged");
    assert_eq!(merged.messages.len(), 3);
    let listed = list(root, Locale::EnAu);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].title, "Fix the undefined citation on line 89");
    assert_eq!(
        load(root, &thread.id, Locale::EnAu)
            .expect("loads")
            .messages
            .len(),
        3
    );
    assert!(load(root, "../x", Locale::EnAu).is_err());
}

#[test]
fn plan_resume_and_replies() {
    let approve = ChatMessage::new(
        true,
        "Approve, ask before each file",
        Some(Meta {
            plan: Some(vec![
                PlanItem {
                    content: "Read".into(),
                    status: "completed".into(),
                },
                PlanItem {
                    content: "Fix".into(),
                    status: "pending".into(),
                },
            ]),
            each_file: true,
            ..Meta::default()
        }),
    );
    let (entries, open, each) = plan_of(&[approve]);
    assert_eq!((entries.len(), open, each), (2, true, true));
    assert_eq!(
        plan_prompt(&["Fix".into()], true),
        "The plan is approved, as the user changed it: carry out its steps in order. The user left out, so do not do: Fix."
    );
    let meta = Meta {
        resume: Some("stopped".into()),
        steps: vec![StoredStep {
            tool: "read_file".into(),
            about: Some("main.tex".into()),
            ok: true,
            ..StoredStep::default()
        }],
        ..Meta::default()
    };
    let note = resume_note(&meta);
    assert!(note.starts_with("The user stopped your last run"));
    assert!(note.contains("read_file main.tex"));
    assert_eq!(
        turn_reply(true, "", false, true, Locale::EnAu).0,
        "The changes are ready to review."
    );
    assert_eq!(
        turn_reply(false, "busy", false, false, Locale::EnAu),
        ("Request failed: busy".into(), true)
    );
    assert!(turn_reply(false, "", true, false, Locale::EnAu).1);
    assert!(new_id().contains('-'));
}

/// panels-12: a thread past the size its file may have sheds the texts of changes that are no longer open
/// before it gives up, and what is open stays as it was.
#[test]
fn a_thread_too_large_sheds_the_texts_of_settled_changes() {
    let dir = tempfile::tempdir().unwrap();
    let long = "word ".repeat(300_000);
    let applied = StoredChange {
        status: Some(ChangeStatus::Applied),
        ..change("done.tex", &long, "new")
    };
    let mut thread = Thread {
        id: new_id(),
        agent: true,
        messages: vec![
            ChatMessage::new(true, "Fix it", None),
            // the same file proposed again and again, a settled one, and one message with a file twice
            reply(vec![change("main.tex", &long, "first"), applied]),
            reply(vec![change("main.tex", &long, "second")]),
            reply(vec![
                change("main.tex", &long, "third"),
                change("main.tex", &long, "fourth"),
                change("other.tex", "a", "b"),
            ]),
        ],
        ..Thread::default()
    };
    thread.updated_at = now();
    let open = open_changes(&thread.messages);
    assert_eq!(open.len(), 2);
    assert!(serde_json::to_vec(&thread).unwrap().len() > MAX_CHAT_BYTES);
    let saved = save(dir.path(), &thread, None, Locale::EnAu).expect("saved once it shed them");
    assert_eq!(open_changes(&saved.messages), open);
    let loaded = load(dir.path(), &thread.id, Locale::EnAu).unwrap();
    assert_eq!(open_changes(&loaded.messages), open);
    assert_eq!(loaded.messages.len(), 4);

    // nothing to shed: it still says so
    thread.messages[0].content = "word ".repeat(1_200_000);
    assert!(save(dir.path(), &thread, None, Locale::EnAu).is_err());
}
