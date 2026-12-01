//! The model's own search against a local server that answers with recorded replies and keeps what was sent.
//! No network: the request each API takes, the pages it reports become results, and what went wrong when not.

#![allow(clippy::pedantic)]
#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{Value, json};
use spectrum_ai::LlmConfig;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;
use crate::csl::year_of;
use crate::search::{Connection, SearchConfig};

/// One request as the server read it.
#[derive(Debug, Clone)]
struct Seen {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Value,
}

impl Seen {
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", String::as_str)
    }
}

type Handler = Arc<dyn Fn(&Seen) -> (u16, String) + Send + Sync>;

/// A local server: every request goes to `handler`, and what was sent stays for the test to read.
struct Server {
    base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

async fn start(handler: impl Fn(&Seen) -> (u16, String) + Send + Sync + 'static) -> Server {
    let handler: Handler = Arc::new(handler);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("addr"));
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
    let recorded = seen.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let handler = handler.clone();
            let recorded = recorded.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut chunk = [0u8; 8192];
                let head = loop {
                    let Ok(n) = socket.read(&mut chunk).await else {
                        return;
                    };
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        break at;
                    }
                };
                let text = String::from_utf8_lossy(&buf[..head]).into_owned();
                let mut lines = text.split("\r\n");
                let first: Vec<&str> = lines.next().unwrap_or("").split(' ').collect();
                let headers: HashMap<String, String> = lines
                    .filter_map(|line| line.split_once(':'))
                    .map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_owned()))
                    .collect();
                let length: usize = headers
                    .get("content-length")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                while buf.len() < head + 4 + length {
                    let Ok(n) = socket.read(&mut chunk).await else {
                        return;
                    };
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                let body = String::from_utf8_lossy(&buf[head + 4..]).into_owned();
                let request = Seen {
                    method: first.first().copied().unwrap_or("GET").to_owned(),
                    path: first.get(1).copied().unwrap_or("/").to_owned(),
                    headers,
                    body: serde_json::from_str(&body).unwrap_or(Value::Null),
                };
                recorded.lock().push(request.clone());
                let (status, answer) = handler(&request);
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                    answer.len()
                );
                let _ = socket.write_all(reply.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    Server { base, seen }
}

impl Server {
    fn hits(&self) -> Vec<Seen> {
        self.seen.lock().clone()
    }
}

fn openai(base: &str) -> LlmConfig {
    LlmConfig {
        endpoint: format!("{base}/v1/chat/completions"),
        api_key: "sk-model-123456".into(),
        model: "gpt-5".into(),
        provider: Some("openai".into()),
    }
}

fn claude(base: &str) -> LlmConfig {
    LlmConfig {
        endpoint: format!("{base}/v1/messages"),
        api_key: "sk-ant-123456".into(),
        model: "claude-opus-5-5".into(),
        provider: Some("anthropic".into()),
    }
}

/// A Responses reply: one search of two pages and the message written about them.
fn responses_answer() -> String {
    json!({
        "status": "completed",
        "output": [
            { "type": "web_search_call", "id": "ws_1", "status": "completed", "action": {
                "type": "search", "query": "attention",
                "sources": [
                    { "type": "url", "url": "https://arxiv.org/abs/1706.03762", "title": "Attention Is All You Need" },
                    { "type": "url", "url": "https://example.org/blog", "title": "A blog post" }
                ]
            } },
            { "type": "message", "role": "assistant", "content": [
                { "type": "output_text", "text": rows(), "annotations": [
                    { "type": "url_citation", "url": "https://arxiv.org/abs/1706.03762", "title": "Attention Is All You Need" }
                ] }
            ] }
        ]
    })
    .to_string()
}

/// The JSON rows behind those pages: one for the paper, one for a page the provider never reported.
fn rows() -> String {
    json!({
        "results": [
            { "title": "Attention Is All You Need", "url": "https://arxiv.org/abs/1706.03762",
              "summary": "The Transformer, without recurrence.", "authors": ["Ashish Vaswani", "Noam Shazeer"],
              "publishedDate": "2017-06-12", "doi": "10.48550/arXiv.1706.03762" },
            { "title": "A blog post", "url": "https://example.org/blog", "summary": "A post about attention.",
              "authors": [], "publishedDate": "", "doi": "" },
            { "title": "Made up", "url": "https://invented.example/paper", "summary": "Never read.",
              "authors": [], "publishedDate": "", "doi": "" }
        ]
    })
    .to_string()
}

#[tokio::test]
async fn the_model_searches_with_its_own_tool_and_its_sources_become_pages() {
    let server = start(move |_| (200, responses_answer())).await;
    let model = openai(&server.base);
    let hits = search(&Http::default(), &model, "attention", 5, true)
        .await
        .unwrap_or_else(|e| panic!("{e}"));

    let sent = &server.hits()[0];
    assert_eq!(sent.method, "POST");
    assert_eq!(sent.path, "/v1/responses");
    assert_eq!(sent.header("authorization"), "Bearer sk-model-123456");
    assert_eq!(sent.body["model"], "gpt-5");
    assert_eq!(
        sent.body["tools"],
        json!([{ "type": "web_search_preview" }])
    );
    assert_eq!(sent.body["tool_choice"], "required");
    assert!(
        sent.body["input"][0]["content"]
            .as_str()
            .unwrap_or_default()
            .contains("Request: attention")
    );

    // only the pages the provider reported; the invented row is not a result
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].rec.title, "Attention Is All You Need");
    assert_eq!(hits[0].rec.url, "https://arxiv.org/abs/1706.03762");
    assert_eq!(hits[0].rec.kind, "webpage");
    assert_eq!(hits[0].summary, "The Transformer, without recurrence.");
    assert_eq!(hits[0].rec.author.len(), 2);
    assert_eq!(hits[0].rec.author[0].family, "Vaswani");
    assert_eq!(year_of(&hits[0].rec), "2017");
    assert_eq!(hits[0].rec.doi, "10.48550/arXiv.1706.03762");
    assert!(
        hits.iter()
            .all(|hit| hit.rec.url != "https://invented.example/paper")
    );
    // a page with no row of its own keeps the title the provider gave it
    assert_eq!(hits[1].rec.title, "A blog post");
    assert_eq!(hits[1].rec.url, "https://example.org/blog");
    assert_eq!(hits[1].summary, "A post about attention.");
}

#[tokio::test]
async fn a_claude_search_reads_its_results_and_citations() {
    let answer = json!({
        "type": "message", "role": "assistant", "stop_reason": "end_turn",
        "content": [
            { "type": "server_tool_use", "id": "srvtoolu_1", "name": "web_search",
              "input": { "query": "attention" } },
            { "type": "web_search_tool_result", "tool_use_id": "srvtoolu_1", "content": [
                { "type": "web_search_result", "url": "https://arxiv.org/abs/1706.03762",
                  "title": "Attention Is All You Need", "encrypted_content": "abc" },
                { "type": "web_search_result", "url": "https://example.org/blog", "title": "A blog post" }
            ] },
            { "type": "text", "text": rows(), "citations": [
                { "type": "web_search_result_location", "url": "https://example.org/blog",
                  "title": "A blog post", "cited_text": "attention" }
            ] }
        ]
    })
    .to_string();
    let server = start(move |_| (200, answer.clone())).await;
    let model = claude(&server.base);
    let hits = search(&Http::default(), &model, "attention", 5, false)
        .await
        .unwrap_or_else(|e| panic!("{e}"));

    let sent = &server.hits()[0];
    assert_eq!(sent.path, "/v1/messages");
    assert_eq!(sent.header("x-api-key"), "sk-ant-123456");
    assert_eq!(sent.header("anthropic-version"), "2023-06-01");
    assert_eq!(
        sent.body["tools"],
        json!([{ "type": "web_search_20250305", "name": "web_search", "max_uses": 3 }])
    );
    // chat's purpose asks for the general web, not for citation metadata
    let prompt = sent.body["messages"][0]["content"]
        .as_str()
        .unwrap_or_default();
    assert!(prompt.contains("Search the general web"));
    assert!(!prompt.contains("citation metadata"));

    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].rec.author[1].family, "Shazeer");
    assert_eq!(hits[1].summary, "A post about attention.");
}

#[tokio::test]
async fn an_empty_search_says_so() {
    let quiet = start(|_| {
        (
            200,
            json!({ "status": "completed", "output": [] }).to_string(),
        )
    })
    .await;
    let error = search(&Http::default(), &openai(&quiet.base), "attention", 5, true)
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("no verified web sources"),
        "{error}"
    );

    let cut_off = start(|_| {
        (
            200,
            json!({ "status": "incomplete", "output": [] }).to_string(),
        )
    })
    .await;
    let error = search(
        &Http::default(),
        &openai(&cut_off.base),
        "attention",
        5,
        true,
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("cut off"), "{error}");
}

#[tokio::test]
async fn a_failed_search_says_what_went_wrong() {
    let refused = start(|_| {
        (
            401,
            json!({ "error": { "message": "Incorrect API key." } }).to_string(),
        )
    })
    .await;
    let error = search(
        &Http::default(),
        &openai(&refused.base),
        "attention",
        5,
        true,
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("401"), "{error}");

    let garbled = start(|_| (200, "<html>nope".to_owned())).await;
    let error = search(
        &Http::default(),
        &openai(&garbled.base),
        "attention",
        5,
        true,
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("couldn’t be read"), "{error}");

    // a format with no search of its own never reaches the network
    let chat = LlmConfig {
        endpoint: "https://api.deepseek.com/v1/chat/completions".into(),
        api_key: "sk-model-123456".into(),
        model: "deepseek-chat".into(),
        provider: Some("deepseek".into()),
    };
    let unanswered = start(|_| (500, String::new())).await;
    let error = search(&Http::default(), &chat, "attention", 5, true)
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("no verified built-in web search"),
        "{error}"
    );
    assert!(unanswered.hits().is_empty());

    // no model set up at all
    let error = search(
        &Http::default(),
        &LlmConfig::default(),
        "attention",
        5,
        true,
    )
    .await
    .unwrap_err();
    assert!(
        error.to_string().contains("No AI model is set up"),
        "{error}"
    );
}

#[tokio::test]
async fn the_llm_connection_asks_the_main_model() {
    let server = start(move |_| (200, responses_answer())).await;
    let model = openai(&server.base);
    let http = Http::default();
    let connection = Connection {
        provider: "llm".into(),
        api_key: String::new(),
        engine: String::new(),
    };
    let hits = super::super::records(&http, &connection, &model, "attention", 5, true)
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(hits.len(), 2);
    assert_eq!(server.hits()[0].path, "/v1/responses");
}

#[tokio::test]
async fn a_failure_never_shows_the_model_key() {
    let server = start(|_| {
        (
            500,
            json!({ "error": { "message": "Bad request for sk-model-123456." } }).to_string(),
        )
    })
    .await;
    let model = openai(&server.base);
    let config = SearchConfig {
        provider: "llm".into(),
        connections: vec![Connection {
            provider: "llm".into(),
            api_key: String::new(),
            engine: String::new(),
        }],
        model: model.clone(),
    };
    let http = Http::default();
    let error = super::super::try_connections(&config, |connection| {
        let http = http.clone();
        let model = model.clone();
        async move { super::super::records(&http, &connection, &model, "attention", 5, true).await }
    })
    .await
    .unwrap_err();
    let message = error.to_string();
    assert!(message.contains("[redacted]"), "{message}");
    assert!(!message.contains("sk-model-123456"), "{message}");
}
