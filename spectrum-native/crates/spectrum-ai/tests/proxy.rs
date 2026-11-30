//! FR3: the model calls, models.dev and the MCP servers reached by URL go through the proxy in use
//! (`spectrum_core::net`), as a stand-in proxy on this computer sees. One test, as the proxy is global.

#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, mpsc};

use futures::StreamExt;
use spectrum_ai::mcp::{McpServers, NewServer, VariableStore};
use spectrum_ai::{LlmClient, LlmConfig, Message, PriceCache, Request, StreamEvent};
use spectrum_core::net::{Proxy, ProxySource, parse_proxy, use_proxy};

/// A stand-in HTTP proxy that answers every request itself; each request line comes back on the channel.
fn stand_in_proxy() -> (u16, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if first.is_empty() {
                    line.trim_end().clone_into(&mut first);
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0; length];
            let _ = reader.read_exact(&mut body);
            let (kind, reply) = if first.contains("/chat/completions") {
                (
                    "text/event-stream",
                    "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"hi\"}}]}\n\n\
                     data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
                     data: [DONE]\n\n",
                )
            } else {
                ("application/json", "{}")
            };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
            let _ = tx.send(first);
        }
    });
    (port, rx)
}

struct NoVariables;

impl VariableStore for NoVariables {
    fn held(&self, _: &str) -> Result<BTreeMap<String, String>, String> {
        Ok(BTreeMap::new())
    }
    fn hold(&self, _: &str, _: &BTreeMap<String, String>) -> Result<(), String> {
        Ok(())
    }
}

#[tokio::test]
async fn every_request_goes_through_the_proxy_in_use() {
    let dir = tempfile::tempdir().unwrap();
    // made before the proxy is found, as the app's are
    let client = LlmClient::new();
    let prices = PriceCache::with_url(dir.path(), "http://prices.test/api.json");
    let (port, seen) = stand_in_proxy();
    use_proxy(Some(Proxy {
        server: parse_proxy(&format!("http://127.0.0.1:{port}"), false).unwrap(),
        no_proxy: Vec::new(),
        source: ProxySource::Typed,
    }));

    let config = LlmConfig {
        endpoint: "http://models.test/v1".into(),
        api_key: "sk-test-1234567890".into(),
        model: "m".into(),
        provider: None,
    };
    let mut stream = client.stream(config, Request::new("Be brief.", vec![Message::user("Hi")]));
    let mut text = String::new();
    while let Some(event) = stream.next().await {
        if let StreamEvent::TextDelta(t) = event {
            text.push_str(&t);
        }
    }
    assert_eq!(text, "hi");

    let _ = prices.prices(true).await;

    let servers = McpServers::new(dir.path().to_path_buf(), Arc::new(NoVariables));
    servers
        .add(NewServer {
            name: "web".into(),
            command: String::new(),
            args: Vec::new(),
            hosts: Vec::new(),
            any_host: false,
            url: Some("http://mcp.test/mcp".into()),
        })
        .unwrap();
    // the stand-in is no MCP server: what counts is that the request reached it
    let _ = servers.check("web").await;
    use_proxy(None);

    let lines: Vec<String> = seen.try_iter().collect();
    for asked in [
        "POST http://models.test/v1/chat/completions",
        "GET http://prices.test/api.json",
        "POST http://mcp.test/mcp",
    ] {
        assert!(
            lines.iter().any(|l| l.starts_with(asked)),
            "{asked} not through the proxy: {lines:?}"
        );
    }
}
