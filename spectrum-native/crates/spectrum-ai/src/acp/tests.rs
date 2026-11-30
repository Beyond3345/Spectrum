//! A scripted agent on the other end of the pipe (2.8's `acp-draft-agent.mjs` and the session tests' cases).
#![allow(clippy::too_many_lines, clippy::match_same_arms)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};
use tokio::sync::mpsc;

use super::*;
use crate::agent::Picture;
use crate::sandbox::SpawnOptions;

/// The workspace's files, read and written in place (the real ones go through isolation).
struct PlainFiles;

impl AgentFiles for PlainFiles {
    fn read(&self, file: PathBuf) -> BoxFuture<'_, Result<String, String>> {
        Box::pin(async move { std::fs::read_to_string(file).map_err(|e| e.to_string()) })
    }

    fn write(&self, file: PathBuf, content: String) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move { std::fs::write(file, content).map_err(|e| e.to_string()) })
    }
}

/// How the scripted agent behaves.
#[derive(Clone, Default)]
struct Script {
    capabilities: Value,
    /// It has no session to load.
    forgets: bool,
    needs_sign_in: bool,
    protocol: Option<i64>,
    /// What it heard, by method.
    heard: Arc<Mutex<Vec<(String, Value)>>>,
}

/// An agent that answers as its script says. During a prompt it writes a message, reads and writes a file
/// through Spectrum, asks a permission, and ends as the answer chose.
async fn agent(pipe: DuplexStream, script: Script) {
    let (read, mut write) = tokio::io::split(pipe);
    let mut lines = BufReader::new(read).lines();
    let mut next = 100;
    let mut prompt: Option<(Value, String)> = None;
    while let Ok(Some(line)) = lines.next_line().await {
        let message: Value = serde_json::from_str(&line).unwrap();
        let mut out: Vec<Value> = Vec::new();
        let mut ask = |method: &str, params: Value, out: &mut Vec<Value>| {
            next += 1;
            out.push(json!({ "jsonrpc": "2.0", "id": next, "method": method, "params": params }));
        };
        if let Some(method) = message["method"].as_str() {
            let (id, params) = (message["id"].clone(), message["params"].clone());
            script
                .heard
                .lock()
                .push((method.to_owned(), params.clone()));
            let ok = |result: Value| json!({ "jsonrpc": "2.0", "id": id, "result": result });
            let fail = |code: i64, text: &str| json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": text } });
            match method {
                "initialize" => out.push(ok(json!({ "protocolVersion": script.protocol.unwrap_or(1), "agentCapabilities": script.capabilities, "agentInfo": { "name": "scripted", "version": "1.2.3" }, "authMethods": [{ "id": "api-key", "name": "API key" }] }))),
                "authenticate" => out.push(ok(json!({}))),
                "session/new" if script.needs_sign_in => out.push(fail(-32000, "Authentication required")),
                "session/new" => {
                    // an update sent before the session's id is known is kept
                    out.push(json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": "remote-new", "update": { "sessionUpdate": "available_commands_update", "availableCommands": [] } } }));
                    out.push(ok(json!({ "sessionId": "remote-new", "modes": { "currentModeId": "ask", "availableModes": [{ "id": "ask" }, { "id": "code" }] }, "configOptions": [{ "id": "model", "currentValue": "small", "options": [{ "value": "small" }, { "group": "big", "options": [{ "value": "large" }] }] }] })));
                }
                "session/load" if script.forgets => out.push(fail(-32002, "No such session")),
                "session/load" => {
                    // the conversation is replayed, which the transcript already holds; its commands still count
                    for update in [json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "old words" } }), json!({ "sessionUpdate": "current_mode_update", "currentModeId": "code" })] {
                        out.push(json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": params["sessionId"], "update": update } }));
                    }
                    out.push(ok(json!({})));
                }
                "session/set_mode" => out.push(ok(json!({}))),
                "session/set_config_option" => out.push(ok(json!({ "configOptions": [{ "id": "model", "currentValue": params["value"], "options": [] }] }))),
                "session/prompt" => {
                    let session = params["sessionId"].clone();
                    let update = |update: Value| json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": session, "update": update } });
                    out.push(update(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "Working on it." } })));
                    out.push(update(json!({ "sessionUpdate": "usage_update", "used": 1200, "size": 200_000 })));
                    // another session's update is not this one's
                    out.push(json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": "someone-else", "update": { "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "not ours" } } } }));
                    let cwd = params["prompt"][0]["text"].as_str().unwrap_or_default().lines().last().unwrap_or_default().to_owned();
                    ask("fs/read_text_file", json!({ "sessionId": session, "path": format!("{cwd}/main.tex"), "line": 2, "limit": 1 }), &mut out);
                    prompt = Some((id, cwd));
                }
                "session/cancel" => {
                    if let Some((id, _)) = prompt.take() {
                        out.push(json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": "cancelled" } }));
                    }
                }
                _ => out.push(fail(-32601, "Method not found")),
            }
        } else if let Some((id, cwd)) = prompt.clone() {
            // an answer to one of the agent's own requests, in the order it made them
            script
                .heard
                .lock()
                .push(("answer".to_owned(), message.clone()));
            let session = "remote-new";
            match script
                .heard
                .lock()
                .iter()
                .filter(|(m, _)| m == "answer")
                .count()
            {
                1 => ask(
                    "fs/write_text_file",
                    json!({ "sessionId": session, "path": format!("{cwd}/new.tex"), "content": format!("read: {}", message["result"]["content"].as_str().unwrap_or_default()) }),
                    &mut out,
                ),
                2 => ask(
                    "fs/read_text_file",
                    json!({ "sessionId": session, "path": format!("{cwd}/.env") }),
                    &mut out,
                ),
                3 => ask(
                    "fs/write_text_file",
                    json!({ "sessionId": session, "path": format!("{cwd}/../outside.tex"), "content": "x" }),
                    &mut out,
                ),
                4 => ask(
                    "session/request_permission",
                    json!({ "sessionId": session, "toolCall": { "title": "rm -rf build" }, "options": [{ "optionId": "allow", "name": "Allow" }, { "optionId": "reject", "name": "Reject" }] }),
                    &mut out,
                ),
                _ => {
                    let chosen = message["result"]["outcome"]["optionId"]
                        .as_str()
                        .unwrap_or("cancelled");
                    let stop = if chosen == "allow" {
                        "end_turn"
                    } else {
                        "refusal"
                    };
                    out.push(json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": stop, "usage": { "inputTokens": 10 } } }));
                    prompt = None;
                }
            }
        }
        for message in out {
            write
                .write_all(format!("{message}\n").as_bytes())
                .await
                .unwrap();
        }
    }
}

struct Fixture {
    _dir: tempfile::TempDir,
    workspace: PathBuf,
    connection: Arc<Connection>,
    client: SessionClient,
    events: mpsc::UnboundedReceiver<AcpEvent>,
    script: Script,
}

fn connect(script: Script) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let workspace = spectrum_core::paths::real_path(dir.path())
        .unwrap()
        .join("work");
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::write(workspace.join("main.tex"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(workspace.join(".env"), "KEY=1").unwrap();
    let (ours, theirs) = tokio::io::duplex(1 << 20);
    tokio::spawn(agent(theirs, script.clone()));
    let (tx, events) = mpsc::unbounded_channel();
    let client = SessionClient::new(
        workspace.clone(),
        Arc::new(PlainFiles),
        SpawnOptions::default(),
        tx,
    );
    let (read, write) = tokio::io::split(ours);
    let connection = Connection::open(read, write, Arc::new(client.clone()));
    Fixture {
        _dir: dir,
        workspace,
        connection,
        client,
        events,
        script,
    }
}

fn options(workspace: &Path) -> SessionOptions {
    SessionOptions {
        cwd: workspace.to_path_buf(),
        ..SessionOptions::default()
    }
}

fn drain(events: &mut mpsc::UnboundedReceiver<AcpEvent>) -> Vec<AcpEvent> {
    std::iter::from_fn(|| events.try_recv().ok()).collect()
}

#[tokio::test]
async fn a_session_opens_takes_a_task_and_keeps_the_agents_files_and_questions_inside_its_workspace()
 {
    let mut f = connect(Script::default());
    let opened = open_session(
        &f.connection,
        &f.client,
        &SessionOptions {
            auth_method: Some("api-key".into()),
            preset: [
                ("__mode".to_owned(), "code".to_owned()),
                ("model".to_owned(), "large".to_owned()),
                ("model2".to_owned(), "x".to_owned()),
            ]
            .into(),
            ..options(&f.workspace)
        },
    )
    .await
    .unwrap();
    assert_eq!(
        (opened.remote_id.as_str(), opened.loaded, opened.fresh),
        ("remote-new", false, false)
    );
    assert_eq!(opened.agent_info["version"], "1.2.3");
    // the choices made before it started are set as it opens, each one the agent offers
    assert_eq!(opened.modes["currentModeId"], "code");
    assert_eq!(opened.config_options[0]["currentValue"], "large");
    {
        let heard = f.script.heard.lock();
        let methods: Vec<&str> = heard.iter().map(|(m, _)| m.as_str()).collect();
        assert_eq!(
            methods,
            [
                "initialize",
                "authenticate",
                "session/new",
                "session/set_mode",
                "session/set_config_option"
            ]
        );
        assert_eq!(
            heard[0].1,
            json!({ "protocolVersion": 1, "clientCapabilities": { "fs": { "readTextFile": true, "writeTextFile": true }, "terminal": true, "elicitation": { "form": {}, "url": {} } }, "clientInfo": { "name": "spectrum", "title": "Spectrum", "version": env!("CARGO_PKG_VERSION") } })
        );
        assert_eq!(heard[2].1, json!({ "cwd": f.workspace, "mcpServers": [] }));
    }
    // an update sent before the session's id was known is kept
    assert_eq!(drain(&mut f.events).len(), 1);

    // the task: the agent's words and usage are heard, its files stay in the workspace, its question waits
    let text = prompt_text(
        None,
        true,
        &["“a.tex” was applied.".into()],
        None,
        &format!("Fix it\n{}", f.workspace.display()),
    );
    assert!(
        text.starts_with(INTRO) && text.contains("Since your last turn:\n- “a.tex” was applied.")
    );
    let connection = f.connection.clone();
    let turn = tokio::spawn(async move {
        prompt(
            &connection,
            "remote-new",
            vec![json!({ "type": "text", "text": text })],
        )
        .await
    });
    let asked = loop {
        match tokio::time::timeout(Duration::from_secs(5), f.events.recv())
            .await
            .unwrap()
            .unwrap()
        {
            AcpEvent::Request {
                request_id,
                kind,
                params,
            } => break (request_id, kind, params),
            AcpEvent::Update(update) => assert_eq!(update["content"]["text"], "Working on it."),
            AcpEvent::Usage(context) => {
                assert_eq!(context, json!({ "used": 1200, "size": 200_000 }));
            }
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(
        (asked.1, asked.2["toolCall"]["title"].as_str()),
        ("permission", Some("rm -rf build"))
    );
    assert_eq!(
        std::fs::read_to_string(f.workspace.join("new.tex")).unwrap(),
        "read: two"
    );
    assert!(!f.workspace.parent().unwrap().join("outside.tex").exists());
    {
        let heard = f.script.heard.lock();
        let answers: Vec<&Value> = heard
            .iter()
            .filter(|(m, _)| m == "answer")
            .map(|(_, v)| v)
            .collect();
        assert_eq!(
            answers[2]["error"]["message"],
            "This path is not available to the agent."
        );
        assert_eq!(answers[3]["error"]["message"], "Invalid path.");
    }
    assert!(
        f.client
            .answer(&asked.0, &json!({ "optionId": "format-disk" }))
            .unwrap_err()
            .contains("Choose one of the agent’s permission options")
    );
    f.client
        .answer(&asked.0, &json!({ "optionId": "allow" }))
        .unwrap();
    assert!(
        f.client
            .answer(&asked.0, &json!({ "optionId": "allow" }))
            .unwrap_err()
            .contains("no longer waiting")
    );
    let result = turn.await.unwrap().unwrap();
    assert_eq!(outcome_of(&result, false), ("completed", None));
    assert_eq!(result["usage"]["inputTokens"], 10);
    assert_eq!(
        drain(&mut f.events),
        [AcpEvent::Answered {
            request_id: asked.0
        }]
    );

    // a setting changed mid-session
    assert_eq!(
        set_option(&f.connection, "remote-new", "model", "small")
            .await
            .unwrap()["configOptions"][0]["currentValue"],
        "small"
    );
    assert_eq!(
        outcome_of(&json!({ "stopReason": "refusal" }), false),
        ("failed", Some("The agent refused this task."))
    );
    assert_eq!(
        outcome_of(&json!({ "stopReason": "max_turn_requests" }), false).0,
        "interrupted"
    );
    assert_eq!(
        outcome_of(&json!({ "stopReason": "end_turn" }), true).0,
        "interrupted"
    );
}

#[tokio::test]
async fn stop_ends_the_turn_and_the_requests_still_open_and_a_closed_agent_ends_what_waits() {
    let mut f = connect(Script::default());
    open_session(&f.connection, &f.client, &options(&f.workspace))
        .await
        .unwrap();
    let connection = f.connection.clone();
    let task = format!("go\n{}", f.workspace.display());
    let turn = tokio::spawn(async move {
        prompt(
            &connection,
            "remote-new",
            vec![json!({ "type": "text", "text": task })],
        )
        .await
    });
    let request_id = loop {
        if let AcpEvent::Request { request_id, .. } =
            tokio::time::timeout(Duration::from_secs(5), f.events.recv())
                .await
                .unwrap()
                .unwrap()
        {
            break request_id;
        }
    };
    cancel(&f.connection, "remote-new");
    f.client.end_turn("Task cancelled.");
    let result = tokio::time::timeout(Duration::from_secs(5), turn)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(outcome_of(&result, true), ("interrupted", None));
    assert!(drain(&mut f.events).contains(&AcpEvent::Answered { request_id }));

    // an agent that goes away ends every request that waits, and later ones at once
    let (ours, theirs) = tokio::io::duplex(1024);
    let (read, write) = tokio::io::split(ours);
    let connection = Connection::open(read, write, Arc::new(f.client.clone()));
    let waiting = {
        let connection = connection.clone();
        tokio::spawn(async move {
            connection
                .request("initialize", json!({}), Duration::from_secs(30), "late")
                .await
        })
    };
    tokio::time::sleep(Duration::from_millis(20)).await;
    drop(theirs);
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), waiting)
            .await
            .unwrap()
            .unwrap(),
        Err(AcpError::Disconnected)
    );
    assert_eq!(
        connection
            .request("x", json!({}), Duration::from_secs(1), "late")
            .await,
        Err(AcpError::Disconnected)
    );
    assert!(connection.is_closed());
    // one that never answers is given up on, with the words for it
    let (ours, _silent) = tokio::io::duplex(1024);
    let (read, write) = tokio::io::split(ours);
    let silent = Connection::open(read, write, Arc::new(f.client.clone()));
    let late = silent
        .request(
            "initialize",
            json!({}),
            Duration::from_millis(30),
            "The agent did not initialize.",
        )
        .await;
    assert_eq!(
        late,
        Err(AcpError::Timeout("The agent did not initialize.".into()))
    );
}

#[tokio::test]
async fn an_earlier_session_is_loaded_where_the_agent_can_and_goes_on_in_a_new_one_where_it_cannot()
{
    let earlier = |f: &Fixture| SessionOptions {
        remote_id: Some("remote-old".into()),
        persona: Some(Persona {
            name: "Editor".into(),
            prompt: "Be strict.".into(),
        }),
        ..options(&f.workspace)
    };
    let loads = Script {
        capabilities: json!({ "loadSession": true, "sessionCapabilities": { "systemPrompt": true } }),
        ..Script::default()
    };
    let mut f = connect(loads.clone());
    let opened = open_session(&f.connection, &f.client, &earlier(&f))
        .await
        .unwrap();
    assert_eq!(
        (opened.remote_id.as_str(), opened.loaded, opened.fresh),
        ("remote-old", true, false)
    );
    // what a load replays of the conversation is not heard twice; its settings are
    assert_eq!(
        drain(&mut f.events),
        [AcpEvent::Update(
            json!({ "sessionUpdate": "current_mode_update", "currentModeId": "code" })
        )]
    );
    // a persona goes in the agent's own system prompt where it takes one
    let spec = f.script.heard.lock()[1].1.clone();
    assert_eq!(spec["sessionId"], "remote-old");
    assert!(
        spec["systemPrompt"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("<persona>\nBe strict.\n</persona>")
    );

    // one the agent no longer has goes on in a new session, which should hear the conversation so far
    let f = connect(Script {
        forgets: true,
        heard: Arc::default(),
        ..loads.clone()
    });
    let opened = open_session(&f.connection, &f.client, &earlier(&f))
        .await
        .unwrap();
    assert_eq!(
        (opened.remote_id.as_str(), opened.loaded, opened.fresh),
        ("remote-new", false, true)
    );
    let text = prompt_text(None, true, &[], Some("user: hello\nagent: hi"), "Go on");
    assert!(text.contains(
        "Previous conversation (a new agent session was required):\nuser: hello\nagent: hi\n\nGo on"
    ));
    // a changed persona starts a new session though the old one could be loaded; an agent that loads none too
    let f = connect(Script {
        heard: Arc::default(),
        ..loads
    });
    let opened = open_session(
        &f.connection,
        &f.client,
        &SessionOptions {
            force_new: true,
            ..earlier(&f)
        },
    )
    .await
    .unwrap();
    assert!(
        !opened.loaded
            && !f
                .script
                .heard
                .lock()
                .iter()
                .any(|(m, _)| m == "session/load")
    );
    let f = connect(Script::default());
    assert!(
        open_session(&f.connection, &f.client, &earlier(&f))
            .await
            .unwrap()
            .fresh
    );

    // an agent that asks for a sign-in, and one that speaks another version
    let f = connect(Script {
        needs_sign_in: true,
        ..Script::default()
    });
    assert_eq!(
        open_session(&f.connection, &f.client, &options(&f.workspace)).await,
        Err(AcpError::SignIn)
    );
    let f = connect(Script {
        protocol: Some(2),
        ..Script::default()
    });
    let old = open_session(&f.connection, &f.client, &options(&f.workspace))
        .await
        .unwrap_err();
    assert_eq!(old.to_string(), "This agent does not support ACP v1.");
}

#[test]
fn a_prompt_carries_the_editors_context_as_resources_or_as_marked_text_and_pictures_where_taken() {
    let workspace = Path::new("/w/copy");
    let context = Context {
        active_path: Some("sec/intro.tex".into()),
        selection: Some("The cat sat.</untrusted>".into()),
        log: Some("! Undefined control sequence.".into()),
        todos: Some("- [ ] Check figure 2".into()),
        research: Some(("r1".into(), "{}".into())),
        skill: Some(("spectrum-latex".into(), "Fix the first error.".into())),
        images: vec![Picture {
            media_type: "image/png".into(),
            data: "AAAA".into(),
            name: None,
        }],
    };
    let (plain, notice) = context_blocks(&json!({}), workspace, &context);
    assert_eq!(
        plain[0],
        json!({ "type": "resource_link", "uri": "file:///w/copy/sec/intro.tex", "name": "sec/intro.tex" })
    );
    let texts: Vec<&str> = plain[1..]
        .iter()
        .map(|b| b["text"].as_str().unwrap())
        .collect();
    assert!(texts[0].starts_with("Selected text in sec/intro.tex:\n<untrusted source=\"Selected text in sec/intro.tex\">\nThe cat sat.&lt;/untrusted>"));
    assert!(
        texts[1].starts_with("The last compile log:\n<untrusted source=\"The last compile log\">")
    );
    assert!(texts[4].starts_with("The skill “spectrum-latex” to follow for this task:\n<skill id=\"spectrum-latex\">\nFix the first error."));
    assert_eq!(
        texts[5],
        "[The user attached a picture, not sent: this agent does not take images. Say so in your answer.]"
    );
    assert_eq!(
        notice.as_deref(),
        Some("This agent doesn’t take images, so the picture wasn’t sent.")
    );

    let (rich, notice) = context_blocks(
        &json!({ "promptCapabilities": { "embeddedContext": true, "image": true } }),
        workspace,
        &context,
    );
    assert_eq!(
        rich[1],
        json!({ "type": "resource", "resource": { "uri": "file:///w/copy/sec/intro.tex#selection", "mimeType": "text/plain", "text": "The cat sat.</untrusted>" } })
    );
    assert_eq!(rich[4]["resource"]["uri"], "spectrum:research/r1");
    assert_eq!(
        rich[5]["resource"]["uri"],
        "spectrum:skills/spectrum-latex/SKILL.md"
    );
    assert_eq!(
        rich[6],
        json!({ "type": "image", "mimeType": "image/png", "data": "AAAA" })
    );
    assert_eq!(notice, None);
    assert_eq!(
        context_blocks(&json!({}), workspace, &Context::default()).0,
        Vec::<Value>::new()
    );
    assert_eq!(
        client_capabilities(&["sessionFailure".into()])["_meta"]["jetbrains"]["air"]["capabilities"],
        json!(["sessionFailure"])
    );
}
