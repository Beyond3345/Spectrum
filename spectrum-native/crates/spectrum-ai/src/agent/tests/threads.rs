//! Threads: plans, questions, pauses, the user's MCP servers and pictures.

use super::*;

#[tokio::test]
async fn plan_turns_only_read_a_plan_or_a_question_ends_the_turn_and_approved_steps_are_ticked() {
    let p = Project::new(&[("main.tex", PAPER)]);
    let mut thread = Conversation::default();
    let model = script(vec![
        Reply::Calls(vec![
            (
                "edit_file",
                json!({ "path": "main.tex", "old": "cat", "new": "dog" }),
            ),
            (
                "propose_plan",
                json!({ "steps": ["Rewrite the intro in main.tex", " Add a figure "] }),
            ),
            ("ask_user", json!({ "question": "Which?" })),
        ]),
        Reply::Text("not reached"),
    ]);
    let (result, events) = go(
        &model,
        &NoHost,
        Turn {
            plan_first: true,
            ..p.turn("Restructure")
        },
        Some(&mut thread),
    )
    .await;
    let plan = Ask::Plan {
        steps: vec![
            "Rewrite the intro in main.tex".into(),
            "Add a figure".into(),
        ],
    };
    assert_eq!(result.ask, Some(plan.clone()));
    assert_eq!(
        result.reply,
        "Plan:\n1. Rewrite the intro in main.tex\n2. Add a figure"
    );
    assert_eq!((result.changes.len(), model.requests.lock().len()), (0, 1));
    assert_eq!(events.last(), Some(&AgentEvent::Question(plan)));
    {
        let requests = model.requests.lock();
        let names: Vec<&str> = requests[0].tools.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "read_file",
                "list_files",
                "ask_user",
                "propose_plan",
                "project_map",
                "search_text",
                "list_todos"
            ]
        );
        assert!(
            user_texts(&requests[0])[0]
                .contains("Plan is on for this request: you can only read in this turn.")
        );
    }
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
    assert!(answers[0].contains(
        "Error: Plan is on: this turn only reads. Put this step in the plan (propose_plan)."
    ));
    assert!(answers[1].contains("The plan is shown to the user. Your turn ends here."));
    assert!(answers[2].contains("Error: One question or plan at a time"));

    // approved: the steps are named with the request and ticked as the run goes
    let entries = vec![
        PlanEntry {
            content: "Rewrite the intro in main.tex".into(),
            completed: false,
        },
        PlanEntry {
            content: "Add a figure".into(),
            completed: false,
        },
    ];
    model.replies.lock().clear();
    model.replies.lock().extend([
        Reply::Calls(vec![
            ("step_done", json!({ "step": 1 })),
            ("step_done", json!({ "step": "2" })),
            ("step_done", json!({ "step": 3 })),
        ]),
        Reply::Text("Both done."),
    ]);
    let (result, events) = go(
        &model,
        &NoHost,
        Turn {
            plan: entries,
            ..p.turn("Approve and run")
        },
        Some(&mut thread),
    )
    .await;
    assert!(result.plan.iter().all(|e| e.completed));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, AgentEvent::Plan { .. }))
            .count(),
        2
    );
    let requests = model.requests.lock();
    assert!(user_texts(&requests[1]).last().unwrap().contains("The approved plan, which step_done ticks:\n1. Rewrite the intro in main.tex\n2. Add a figure"));
    let answers = tool_answers(requests.last().unwrap());
    let n = answers.len();
    assert!(
        answers[n - 3].contains(
            "Step 1 of 2 is ticked: Rewrite the intro in main.tex\nNext: 2. Add a figure"
        )
    );
    assert!(answers[n - 2].contains("Every step is done: finish with a short summary."));
    assert!(answers[n - 1].contains("Error: The plan has 2 steps."));
    drop(requests);

    // a question ends the turn with its choices; the answer is the next message of the same conversation
    model.replies.lock().extend([Reply::Calls(vec![("ask_user", json!({ "question": "British or American spelling?", "options": ["British", "American"] })), ("suggest_memory", json!({ "text": "Use British spelling." }))]), Reply::Text("British it is.")]);
    let (asked, events) = go(
        &model,
        &NoHost,
        p.turn("Fix the spelling"),
        Some(&mut thread),
    )
    .await;
    assert_eq!(
        asked.reply,
        "British or American spelling?\n- British\n- American"
    );
    assert_eq!(asked.instructions, ["Use British spelling."]);
    assert!(events.contains(&AgentEvent::Instruction {
        text: "Use British spelling.".into()
    }));
    let (answered, _) = go(&model, &NoHost, p.turn("British"), Some(&mut thread)).await;
    assert_eq!(answered.reply, "British it is.");
    assert!(
        user_texts(model.requests.lock().last().unwrap())
            .last()
            .unwrap()
            .contains("User prompt: British")
    );
}

#[tokio::test]
async fn ask_before_each_file_ends_the_turn_before_a_second_new_file_and_memory_takes_three_lines_a_turn()
 {
    let p = Project::new(&[("main.tex", PAPER), ("open.tex", "o")]);
    let mut thread = Conversation::default();
    let memory = |n: u8| ("suggest_memory", json!({ "text": format!("Line {n}") }));
    let model = script(vec![
        Reply::Calls(vec![
            (
                "edit_file",
                json!({ "path": "open.tex", "old": "o!", "new": "O" }),
            ),
            (
                "propose_patch",
                json!({ "path": "one.tex", "content": "1" }),
            ),
            (
                "edit_file",
                json!({ "path": "one.tex", "old": "1", "new": "one" }),
            ),
            (
                "propose_patch",
                json!({ "path": "two.tex", "content": "2" }),
            ),
            memory(1),
            memory(2),
            memory(3),
            memory(4),
        ]),
        Reply::Text("not reached"),
    ]);
    // a file with an open proposal is no new file
    let open = vec![OpenDraft {
        path: "open.tex".into(),
        original: Some("o".into()),
        proposed: "o!".into(),
        deleted: false,
    }];
    let (result, _) = go(
        &model,
        &NoHost,
        Turn {
            each_file: true,
            drafts: open,
            ..p.turn("Write both")
        },
        Some(&mut thread),
    )
    .await;
    assert_eq!(
        result.ask,
        Some(Ask::Next {
            path: "two.tex".into()
        })
    );
    assert_eq!(
        result.reply,
        "The changes to one.tex, open.tex are ready to review. Next: two.tex."
    );
    assert_eq!(
        result
            .changes
            .iter()
            .map(|c| c.path.as_str())
            .collect::<Vec<_>>(),
        ["one.tex", "open.tex"]
    );
    assert!(result.steps[3].paused && !result.steps[3].ok);
    assert_eq!(result.instructions.len(), 3);
    assert!(
        result.steps[7]
            .show
            .as_ref()
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .contains("At most 3 suggestions a turn.")
    );
    assert!(
        user_texts(&model.requests.lock()[0])[0]
            .contains("The user asked to review each file’s changes before the next")
    );
}

#[tokio::test]
async fn a_run_whose_provider_fails_part_way_keeps_its_steps_and_an_answer_cut_off_is_marked() {
    let p = Project::new(&[("main.tex", PAPER)]);
    let model = script(vec![
        Reply::Calls(vec![(
            "propose_patch",
            json!({ "path": "a.tex", "content": "A" }),
        )]),
        Reply::Fail,
    ]);
    let mut thread = Conversation::default();
    let (result, _) = go(&model, &NoHost, p.turn("write"), Some(&mut thread)).await;
    assert_eq!(
        (result.ok, result.incomplete),
        (false, Some(Incomplete::Failed))
    );
    assert!(result.reply.contains("the server is on fire"));
    assert_eq!((result.steps.len(), result.changes.len()), (1, 1));
    // Continue after a failure only sends the request again
    model
        .replies
        .lock()
        .push_back(Reply::Cut("The first half of a long ans"));
    let open = vec![OpenDraft {
        path: "a.tex".into(),
        original: None,
        proposed: "A".into(),
        deleted: false,
    }];
    let (cut, _) = go(
        &model,
        &NoHost,
        Turn {
            resume: true,
            drafts: open.clone(),
            ..p.turn("")
        },
        Some(&mut thread),
    )
    .await;
    assert_eq!((cut.ok, cut.incomplete), (true, Some(Incomplete::Cut)));
    assert!(
        !user_texts(model.requests.lock().last().unwrap())
            .iter()
            .any(|t| t.contains("Continue from where you stopped"))
    );
    model.replies.lock().push_back(Reply::Text("wer."));
    go(
        &model,
        &NoHost,
        Turn {
            resume: true,
            drafts: open,
            ..p.turn("")
        },
        Some(&mut thread),
    )
    .await;
    assert_eq!(
        user_texts(model.requests.lock().last().unwrap())
            .last()
            .unwrap(),
        "Your answer was cut off by the output limit. Go on from where it stops, without repeating it."
    );
    // another model's turn starts from the thread's texts, as its conversation is not this one's
    let other = Script {
        name: "another",
        ..script(vec![Reply::Text("fresh")])
    };
    let history = vec![
        HistoryMessage {
            assistant: false,
            text: "Earlier question".into(),
        },
        HistoryMessage {
            assistant: true,
            text: "Earlier answer".into(),
        },
    ];
    go(
        &other,
        &NoHost,
        Turn {
            history,
            ..p.turn("new model")
        },
        Some(&mut thread),
    )
    .await;
    let requests = other.requests.lock();
    assert_eq!(requests[0].messages.len(), 3);
    assert!(
        tool_answers(&requests[0]).is_empty() && user_texts(&requests[0])[0] == "Earlier question"
    );
}

#[tokio::test]
async fn a_read_only_chat_has_the_search_alone_and_a_turn_without_a_project_is_refused() {
    let model = script(vec![Reply::Text("An answer.")]);
    let turn = Turn {
        read_only: true,
        prompt: "What is a float?".into(),
        active_path: Some("notes.md".into()),
        content: "# Notes".into(),
        instructions: "<user-instructions>Be brief.</user-instructions>".into(),
        ..Turn::default()
    };
    let (result, _) = go(&model, &Host::default(), turn, None).await;
    assert_eq!(result.reply, "An answer.");
    let requests = model.requests.lock();
    assert_eq!(
        requests[0]
            .tools
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>(),
        ["web_search"]
    );
    assert!(
        requests[0]
            .system
            .starts_with("You are a helpful writing assistant in read-only chat mode.")
    );
    assert!(
        requests[0]
            .system
            .contains("The document is written in Markdown")
            && requests[0]
                .system
                .contains("<user-instructions>Be brief.</user-instructions>")
    );
    assert!(requests[0].cache_key.is_none());
    assert!(user_texts(&requests[0])[0].contains(
        "Current file (read-only):\n<untrusted source=\"notes.md\">\n# Notes\n</untrusted>"
    ));
    let refused = go(&script(vec![]), &NoHost, Turn::default(), None).await.0;
    assert_eq!(
        (refused.ok, refused.reply.as_str()),
        (false, "Missing projectId, so tools mode is unavailable.")
    );
}

#[tokio::test]
async fn a_tool_of_the_users_mcp_server_that_may_change_something_asks_first_once_a_thread() {
    let p = Project::new(&[("main.tex", PAPER)]);
    let ran = Arc::new(AtomicBool::new(false));
    let flag = ran.clone();
    let extra = |name: &str, read_only: bool| ExtraTool {
        name: format!("zotero__{name}"),
        description: format!("From the user’s MCP server “zotero”: {name}"),
        parameters: json!({ "type": "object", "properties": {} }),
        read_only,
        server: "zotero".into(),
        tool: name.into(),
        run: {
            let flag = flag.clone();
            Arc::new(move |input, _| {
                flag.store(true, Ordering::SeqCst);
                Box::pin(async move { Ok(format!("ran with {input}")) })
            })
        },
    };
    let tools = vec![extra("search", true), extra("add_item", false)];
    let model = script(vec![
        Reply::Calls(vec![
            ("zotero__search", json!({ "q": "cats" })),
            ("zotero__add_item", json!({ "title": "Cats" })),
        ]),
        Reply::Text("not reached"),
    ]);
    let mut thread = Conversation::default();
    let (asked, _) = go(
        &model,
        &NoHost,
        Turn {
            extra_tools: tools.clone(),
            ..p.turn("Add it to Zotero")
        },
        Some(&mut thread),
    )
    .await;
    let Some(Ask::Question { question, options }) = asked.ask else {
        panic!("no question")
    };
    assert!(
        question.starts_with("May the agent use “add_item” from your MCP server “zotero”?")
            && question.ends_with("{\"title\":\"Cats\"}")
    );
    assert_eq!(options, ["Allow", "Don’t allow"]);
    assert_eq!(thread.mcp_waiting.as_deref(), Some("zotero__add_item"));
    assert!(
        tool_answers(&Request::new("", thread.messages.clone()))[0]
            .contains("<untrusted source=\"zotero__search\">\nran with {\"q\":\"cats\"}")
    );
    // anything but Allow leaves it refused; Allow lets it run for the rest of the thread
    ran.store(false, Ordering::SeqCst);
    model.replies.lock().clear();
    model.replies.lock().extend([
        Reply::Calls(vec![("zotero__add_item", json!({ "title": "Cats" }))]),
        Reply::Text("not reached"),
    ]);
    let (again, _) = go(
        &model,
        &NoHost,
        Turn {
            extra_tools: tools.clone(),
            ..p.turn("no thanks")
        },
        Some(&mut thread),
    )
    .await;
    assert!(again.ask.is_some() && !ran.load(Ordering::SeqCst));
    model.replies.lock().clear();
    model.replies.lock().extend([
        Reply::Calls(vec![("zotero__add_item", json!({ "title": "Cats" }))]),
        Reply::Text("Added."),
    ]);
    let (allowed, _) = go(
        &model,
        &NoHost,
        Turn {
            extra_tools: tools.clone(),
            ..p.turn(" Allow ")
        },
        Some(&mut thread),
    )
    .await;
    assert!(
        allowed.ask.is_none()
            && ran.load(Ordering::SeqCst)
            && thread.mcp_allowed.contains("zotero__add_item")
    );
    // outside a thread there is nowhere to ask, so the servers' tools are not offered
    let alone = script(vec![Reply::Text("ok")]);
    go(
        &alone,
        &NoHost,
        Turn {
            extra_tools: tools,
            ..p.turn("x")
        },
        None,
    )
    .await;
    assert!(
        !alone.requests.lock()[0]
            .tools
            .iter()
            .any(|t| t.name.starts_with("zotero__"))
    );
}

#[tokio::test]
async fn pictures_go_to_a_model_that_reads_them_and_the_conversation_keeps_the_newest_six() {
    let p = Project::new(&[("main.tex", PAPER)]);
    let png = |n: u8| Picture {
        media_type: "image/png".into(),
        data: format!("AAA{n}"),
        name: Some("shot.png".into()),
    };
    let images = |request: &Request| {
        request
            .messages
            .iter()
            .map(|m| {
                if let Message::User(parts) = m {
                    parts
                        .iter()
                        .filter(|p| matches!(p, Part::Image { .. }))
                        .count()
                } else {
                    0
                }
            })
            .sum::<usize>()
    };
    let seeing = Script {
        sees: true,
        ..script(vec![Reply::Text("I see them.")])
    };
    go(
        &seeing,
        &NoHost,
        Turn {
            images: vec![png(1), png(2)],
            ..p.turn("Look")
        },
        None,
    )
    .await;
    assert_eq!(images(&seeing.requests.lock()[0]), 2);
    let blind = script(vec![Reply::Text("I cannot see.")]);
    let (_, events) = go(
        &blind,
        &NoHost,
        Turn {
            images: vec![png(1)],
            ..p.turn("Look")
        },
        None,
    )
    .await;
    assert_eq!(images(&blind.requests.lock()[0]), 0);
    assert!(user_texts(&blind.requests.lock()[0])[0].ends_with("[The user attached a picture, not sent: this model does not read images. Say so in your answer.]"));
    assert!(events.contains(&AgentEvent::Notice { message: "This model doesn’t read images, so the picture wasn’t sent. Choose one that does in the model menu.".into() }));

    let mut many: Vec<Message> = (0..8)
        .map(|n| {
            Message::User(vec![
                Part::Text(format!("t{n}")),
                Part::Image {
                    url: format!("data:image/png;base64,{n}"),
                },
            ])
        })
        .collect();
    fewer_images(&mut many);
    let kept: Vec<bool> = many
        .iter()
        .map(|m| matches!(m, Message::User(parts) if matches!(parts[1], Part::Image { .. })))
        .collect();
    assert_eq!(kept, [false, false, true, true, true, true, true, true]);
    assert!(
        matches!(&many[0], Message::User(parts) if parts[1] == Part::Text("[A picture shown earlier, no longer sent.]".into()))
    );
    assert!(size_of(&many) >= 6 * IMAGE_COST);

    assert!(
        checked_images(vec![png(1); 5])
            .unwrap_err()
            .contains("Up to 4 pictures")
    );
    let bad = |media_type: &str, data: &str| {
        checked_images(vec![Picture {
            media_type: media_type.into(),
            data: data.into(),
            name: None,
        }])
    };
    assert!(
        bad("image/svg+xml", "AAAA").is_err()
            && bad("image/png", "").is_err()
            && bad("image/png", "not base64!").is_err()
    );
    assert_eq!(bad("image/jpeg", "AAAA==").unwrap().len(), 1);
}
