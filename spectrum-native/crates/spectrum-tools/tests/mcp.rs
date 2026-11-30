//! A server the user added, run for real: Spectrum's own tools server as the program, started inside isolation
//! on this Mac, checked, switched on and called (2.8's `mcp-servers.test.js`).
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::json;
use spectrum_ai::CancellationToken;
use spectrum_ai::mcp::{McpError, McpServers, NewServer, VariableStore};

const TOOLS: &str = env!("CARGO_BIN_EXE_spectrum-tools");

struct NoStore;

impl VariableStore for NoStore {
    fn held(&self, _: &str) -> Result<BTreeMap<String, String>, String> {
        Ok(BTreeMap::new())
    }

    fn hold(&self, _: &str, _: &BTreeMap<String, String>) -> Result<(), String> {
        Ok(())
    }
}

fn confines() -> bool {
    let able = std::process::Command::new("/usr/bin/sandbox-exec")
        .args(["-p", "(version 1)(allow default)", "/usr/bin/true"])
        .status()
        .is_ok_and(|s| s.success());
    if !able {
        eprintln!("skipped: sandbox-exec can't confine here (already inside a sandbox)");
    }
    able
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_the_user_added_runs_only_once_checked_and_on_isolated_with_its_tools_pinned() {
    if !confines() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let (data, paper) = (base.join("data"), base.join("paper"));
    std::fs::create_dir_all(paper.join("copy")).unwrap();
    std::fs::create_dir_all(paper.join("state")).unwrap();
    std::fs::write(
        paper.join("copy/main.tex"),
        "\\documentclass{article}\n\\section{Method}\n",
    )
    .unwrap();
    let servers = McpServers::new(data.clone(), Arc::new(NoStore));
    let args = |root: &str| {
        vec![
            "--root".to_owned(),
            paper.join(root).to_string_lossy().into_owned(),
            "--state".to_owned(),
            paper.join("state").to_string_lossy().into_owned(),
        ]
    };
    servers
        .add(NewServer {
            name: "papers".into(),
            command: TOOLS.into(),
            args: args("copy"),
            ..NewServer::default()
        })
        .unwrap();

    // off and unchecked, it gives the agent nothing and nothing is started
    let (tools, notes) = servers.server_tools().await;
    assert!(tools.is_empty() && notes.is_empty());
    assert!(!data.join("mcp/papers").exists());

    // Check starts it and shows its tools, which are then pinned
    let shown = servers.check("papers").await.unwrap();
    let names: Vec<&str> = shown.iter().map(|t| t.name.as_str()).collect();
    assert!(
        names.contains(&"search_text") && names.contains(&"suggest_todo"),
        "{names:?}"
    );
    // the program adds spectrum-references' tools (AG38)
    for tool in [
        "bib_entries",
        "bib_search",
        "literature_search",
        "fetch_bibtex",
    ] {
        assert!(names.contains(&tool), "{tool} in {names:?}");
    }
    assert!(
        shown
            .iter()
            .find(|t| t.name == "search_text")
            .unwrap()
            .read_only
    );
    assert!(
        !shown
            .iter()
            .find(|t| t.name == "suggest_todo")
            .unwrap()
            .read_only
    );
    assert!(servers.list()[0].tools.is_some());
    assert!(data.join("mcp/papers/home/tmp").is_dir() && data.join("mcp/papers/work").is_dir());

    servers.set_on("papers", true).await.unwrap();
    let (tools, notes) = servers.server_tools().await;
    assert_eq!(notes, Vec::<String>::new());
    let search = tools
        .iter()
        .find(|t| t.name == "papers__search_text")
        .unwrap();
    assert!(
        search.read_only
            && search
                .description
                .starts_with("From the user’s MCP server “papers”: Find text")
    );
    assert_eq!(
        (search.server.as_str(), search.tool.as_str()),
        ("papers", "search_text")
    );
    let found = (search.run)(json!({ "query": "method" }), CancellationToken::new())
        .await
        .unwrap();
    assert!(
        found.contains("\"file\":\"main.tex\"") && found.contains("\\\\section{Method}"),
        "{found}"
    );
    // a tool's own failure is the answer's error
    let failed = (search.run)(
        json!({ "query": "(", "regex": true }),
        CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert!(failed.contains("Not a regular expression"), "{failed}");
    // it ran inside isolation: the folder it was pointed at is read-only to it
    let todo = tools
        .iter()
        .find(|t| t.name == "papers__suggest_todo")
        .unwrap();
    let refused = (todo.run)(json!({ "text": "x" }), CancellationToken::new())
        .await
        .unwrap_err();
    assert!(
        refused.contains("Operation not permitted") || refused.contains("denied"),
        "{refused}"
    );
    assert!(!paper.join("state/suggestions.jsonl").exists());

    // a server whose tools changed since the Check gives none until it is checked again
    let mut list: serde_json::Value =
        serde_json::from_slice(&std::fs::read(data.join("mcp-servers.json")).unwrap()).unwrap();
    list["servers"][0]["tools"] = json!("another hash");
    std::fs::write(data.join("mcp-servers.json"), list.to_string()).unwrap();
    let (tools, notes) = servers.server_tools().await;
    assert!(tools.is_empty());
    assert!(
        notes[0].contains("“papers” changed its tools since you checked it"),
        "{notes:?}"
    );

    // a program that is no MCP server fails its Check with its own words kept as details
    servers
        .add(NewServer {
            name: "broken".into(),
            command: "/bin/sh".into(),
            args: vec!["-c".into(), "echo 'cannot find module' >&2; exit 3".into()],
            ..NewServer::default()
        })
        .unwrap();
    let Err(McpError::Failed {
        message,
        details,
        refused,
    }) = servers.check("broken").await
    else {
        panic!("the Check passed")
    };
    assert!(
        message.starts_with("“broken” did not start as an MCP server:"),
        "{message}"
    );
    assert!(
        details.contains("cannot find module") && refused.is_empty(),
        "{details}"
    );
    servers.stop_all().await;
}
