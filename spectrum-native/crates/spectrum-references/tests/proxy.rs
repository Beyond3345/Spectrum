//! FR3: every source goes through the proxy in use (`spectrum_core::net`): DOI and Crossref, arXiv, a web
//! page, Zotero, and the model's own web search. A stand-in proxy on this computer sees each request. One test,
//! as the proxy is global.

#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use spectrum_ai::LlmConfig;
use spectrum_core::net::{Proxy, ProxySource, parse_proxy, use_proxy};
use spectrum_references::{
    Connection, Endpoints, Http, Resolver, SearchConfig, Zotero, search_arxiv, web_search,
};

/// A stand-in HTTP proxy answering every request with an empty page; each request line comes back.
fn stand_in_proxy() -> (u16, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if first.is_empty() {
                    line.trim_end().clone_into(&mut first);
                }
            }
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            let _ = tx.send(first);
        }
    });
    (port, rx)
}

#[tokio::test]
async fn every_source_goes_through_the_proxy_in_use() {
    let dir = tempfile::tempdir().unwrap();
    // made before the proxy is found, as the app's are
    let http = Http::new(Endpoints::local("http://refs.test"));
    let (port, seen) = stand_in_proxy();
    use_proxy(Some(Proxy {
        server: parse_proxy(&format!("http://127.0.0.1:{port}"), false).unwrap(),
        no_proxy: Vec::new(),
        source: ProxySource::Typed,
    }));
    let resolver = Resolver::new(http.clone());
    let _ = resolver.record_from_doi("10.1234/x").await;
    let _ = resolver.record_from_url("http://page.test/a").await;
    let _ = search_arxiv(&http, "rooftop solar", 1, None, None).await;
    let _ = Zotero::new(http.clone(), dir.path()).status().await;
    // the model's own search asks its provider, through the same client
    let search = SearchConfig {
        provider: "llm".into(),
        connections: vec![Connection {
            provider: "llm".into(),
            api_key: String::new(),
            engine: String::new(),
        }],
        model: LlmConfig {
            endpoint: "http://model.test/v1/chat/completions".into(),
            api_key: "sk-test-123456".into(),
            model: "gpt-5".into(),
            provider: Some("openai".into()),
        },
    };
    let _ = web_search(&resolver, &search, "attention", 3).await;
    use_proxy(None);

    let lines: Vec<String> = seen.try_iter().collect();
    for asked in [
        "GET http://refs.test/",
        "GET http://page.test/a",
        "GET http://refs.test/arxiv",
        "http://refs.test/zotero",
        "POST http://model.test/v1/responses",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(asked)),
            "{asked} not through the proxy: {lines:?}"
        );
    }
}
