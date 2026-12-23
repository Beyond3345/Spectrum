//! Spectrum's tools for an agent Spectrum did not start (AG39; 2.8's `routes/outsideTools.js`): Claude Code or
//! Codex in a terminal, Cursor, another editor's agent. The tools server's tools on one project, over MCP's
//! Streamable HTTP at `http://127.0.0.1:<port>/mcp`, stateless (every POST is a whole exchange, answered as
//! JSON). Off at every launch: the user turns it on for a project in the Local agents tab, which makes a new
//! secret to copy into that agent's configuration; turning it off, or quitting Spectrum, ends the secret. The
//! secret opens that project alone; a browser's request (one with `Origin` or `Sec-Fetch-Site`) is never an
//! agent's and is refused.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Weak};
use std::time::Duration;

use parking_lot::Mutex;
use rmcp::model::{CallToolResult, Implementation};
use rmcp::model::{ContentBlock, InitializeResult, ProtocolVersion, ServerCapabilities};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

use super::ToolsServer;
use crate::agent::{DATA_RULE, ToolContext, untrusted};

/// What such an agent gets: the project's own tools. `suggest_todo` and `load_skill` are left out, as they
/// need a session Spectrum started (it shows the one's cards and copies the other's skills into its home).
pub const OUTSIDE_TOOLS: [&str; 12] = [
    "compile",
    "view_pdf_page",
    "preview_figure",
    "get_log",
    "project_map",
    "bib_entries",
    "bib_search",
    "search_text",
    "literature_search",
    "fetch_bibtex",
    "check_references",
    "list_todos",
];

const HEAD: usize = 16 * 1024;
const BODY: usize = 4 * 1024 * 1024;
const READ: Duration = Duration::from_secs(30);

/// What the agent reads each call (the main file, compile choices, open to-dos), asked afresh each request.
pub type ContextFn = Arc<dyn Fn() -> ToolContext + Send + Sync>;

/// A project on offer: its secret and its tools (`root` the project folder, `state` Spectrum's cache folder
/// for it, where a compile builds and `context.json` is left).
struct Grant {
    token: String,
    server: ToolsServer,
    context: ContextFn,
}

/// What the user copies: the address and the secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub url: String,
    pub token: String,
}

impl Offer {
    /// Claude Code's command that adds the server.
    pub fn claude_command(&self) -> String {
        format!(
            "claude mcp add --transport http spectrum {} --header \"Authorization: Bearer {}\"",
            self.url, self.token
        )
    }

    /// The `mcpServers` entry Cursor and other agents read.
    pub fn json_config(&self) -> String {
        json!({ "mcpServers": { "spectrum": { "type": "http", "url": self.url, "headers": { "Authorization": format!("Bearer {}", self.token) } } } })
            .to_string()
    }
}

/// The listener and the projects on offer, for the life of the app.
#[derive(Default)]
pub struct OutsideTools {
    /// Project key → its grant.
    grants: Mutex<HashMap<String, Grant>>,
    /// The listener's port, which no isolated program may reach.
    port: tokio::sync::OnceCell<(u16, spectrum_core::net::OwnPort)>,
}

impl OutsideTools {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Offers a project's tools with a new secret (an earlier one for it stops working), starting the listener
    /// the first time. Runs on the Tokio runtime.
    pub async fn offer(
        self: &Arc<Self>,
        key: &str,
        server: ToolsServer,
        context: ContextFn,
    ) -> std::io::Result<Offer> {
        let port = self.port.get_or_try_init(|| self.listen()).await?.0;
        let token = spectrum_core::secret().map_err(|e| std::io::Error::other(e.to_string()))?;
        self.grants.lock().insert(
            key.to_owned(),
            Grant {
                token: token.clone(),
                server,
                context,
            },
        );
        Ok(Offer {
            url: format!("http://127.0.0.1:{port}/mcp"),
            token,
        })
    }

    /// Ends a project's offer; its secret stops working.
    pub fn withdraw(&self, key: &str) {
        self.grants.lock().remove(key);
    }

    /// The project's offer, if it is on.
    pub fn offered(&self, key: &str) -> Option<Offer> {
        let port = self.port.get()?.0;
        self.grants.lock().get(key).map(|g| Offer {
            url: format!("http://127.0.0.1:{port}/mcp"),
            token: g.token.clone(),
        })
    }

    async fn listen(self: &Arc<Self>) -> std::io::Result<(u16, spectrum_core::net::OwnPort)> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let weak = Arc::downgrade(self);
        tokio::spawn(accept(listener, weak));
        Ok((port, spectrum_core::net::own_port(port)))
    }

    /// The grant a bearer secret opens (compared in constant time).
    fn grant(&self, bearer: &str) -> Option<(ToolsServer, ContextFn)> {
        self.grants
            .lock()
            .values()
            .find(|g| same_secret(bearer, &g.token))
            .map(|g| (g.server.clone(), g.context.clone()))
    }
}

fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

async fn accept(listener: TcpListener, tools: Weak<OutsideTools>) {
    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(e) => {
                crate::network::accept_failed(&e).await;
                continue;
            }
        };
        let Some(tools) = tools.upgrade() else {
            return;
        };
        tokio::spawn(async move {
            if let Err(e) = connection(stream, &tools).await {
                tracing::debug!(%e, "an outside agent's request failed");
            }
        });
    }
}

/// A request as read: its method, path, headers (lower-case names) and body.
struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

/// An answer: status, extra headers, JSON body (none for 202 or 405).
struct Answer {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: Option<Value>,
}

impl Answer {
    fn refused(status: u16, message: &str) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Some(
                json!({ "jsonrpc": "2.0", "error": { "code": -32001, "message": message }, "id": null }),
            ),
        }
    }
}

async fn connection(mut stream: TcpStream, tools: &OutsideTools) -> std::io::Result<()> {
    let answer = match tokio::time::timeout(READ, read_request(&mut stream)).await {
        Ok(Ok(Some(request))) => {
            let port = stream.local_addr()?.port();
            handle(request, port, tools).await
        }
        Ok(Ok(None)) => Answer::refused(400, "That isn’t an HTTP request Spectrum understands."),
        Ok(Err(e)) => return Err(e),
        Err(_) => return Ok(()),
    };
    stream.write_all(&encode(&answer)).await?;
    stream.shutdown().await
}

/// Reads one request; `None` for one that isn't HTTP/1.1 with a length (a chunked body is refused).
async fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<Request>> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let end = loop {
        if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        if buf.len() > HEAD {
            return Ok(None);
        }
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let Some(request) = parse_head(&String::from_utf8_lossy(&buf[..end])) else {
        return Ok(None);
    };
    let (method, path, headers) = request;
    if headers.contains_key("transfer-encoding") {
        return Ok(None);
    }
    let length: usize = match headers.get("content-length") {
        Some(n) => match n.trim().parse() {
            Ok(n) if n <= BODY => n,
            _ => return Ok(None),
        },
        None => 0,
    };
    let mut body = buf[end + 4..].to_vec();
    while body.len() < length {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Ok(None);
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(length);
    Ok(Some(Request {
        method,
        path,
        headers,
        body,
    }))
}

type Head = (String, String, HashMap<String, String>);

fn parse_head(head: &str) -> Option<Head> {
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, target) = (first.next()?.to_owned(), first.next()?);
    let path = target.split('?').next().unwrap_or_default().to_owned();
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    Some((method, path, headers))
}

fn encode(answer: &Answer) -> Vec<u8> {
    let reason = match answer.status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let body = answer
        .body
        .as_ref()
        .map(|v| v.to_string().into_bytes())
        .unwrap_or_default();
    let mut out = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
        answer.status,
        body.len()
    );
    if answer.body.is_some() {
        out.push_str("Content-Type: application/json\r\n");
    }
    for (name, value) in &answer.headers {
        let _ = write!(out, "{name}: {value}\r\n");
    }
    out.push_str("\r\n");
    let mut bytes = out.into_bytes();
    bytes.extend(body);
    bytes
}

/// What one request gets: the checks of 2.8's route, then the JSON-RPC message (or batch) answered.
async fn handle(request: Request, port: u16, tools: &OutsideTools) -> Answer {
    if request.path != "/mcp" {
        return Answer::refused(404, "Spectrum’s tools are at /mcp.");
    }
    if request.method != "POST" {
        return Answer {
            status: 405,
            headers: vec![("Allow", "POST".to_owned())],
            body: None,
        };
    }
    // a browser's request is never an agent's; nor is one sent to another name for this computer
    let host_ok = request
        .headers
        .get("host")
        .is_some_and(|h| *h == format!("127.0.0.1:{port}") || *h == format!("localhost:{port}"));
    if request.headers.contains_key("origin")
        || request.headers.contains_key("sec-fetch-site")
        || !host_ok
    {
        return Answer::refused(
            403,
            "Spectrum’s tools answer agents on this computer, not web pages.",
        );
    }
    let bearer = request
        .headers
        .get("authorization")
        .and_then(|a| {
            let (scheme, token) = a.trim().split_once(' ')?;
            scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
        })
        .unwrap_or_default();
    let Some((server, context)) = tools.grant(bearer).filter(|_| !bearer.is_empty()) else {
        return Answer {
            headers: vec![("WWW-Authenticate", "Bearer".to_owned())],
            ..Answer::refused(
                401,
                "Turn on “Use from another agent” in Spectrum’s Local agents tab and copy the configuration again: the secret changes each time, and ends when Spectrum quits.",
            )
        };
    };
    let Ok(message) = serde_json::from_slice::<Value>(&request.body) else {
        return Answer {
            status: 400,
            headers: Vec::new(),
            body: Some(
                json!({ "jsonrpc": "2.0", "error": { "code": -32700, "message": "Parse error" }, "id": null }),
            ),
        };
    };
    if let Ok(bytes) = serde_json::to_vec(&context()) {
        let _ = std::fs::create_dir_all(&server.state);
        let _ = std::fs::write(server.state.join("context.json"), bytes);
    }
    let body = match message {
        Value::Array(batch) => {
            let mut out = Vec::new();
            for one in batch {
                out.extend(reply(&server, one).await);
            }
            (!out.is_empty()).then_some(Value::Array(out))
        }
        one => reply(&server, one).await,
    };
    Answer {
        status: if body.is_some() { 200 } else { 202 },
        headers: Vec::new(),
        body,
    }
}

/// The answer to one JSON-RPC message; `None` for a notification or a response.
async fn reply(server: &ToolsServer, message: Value) -> Option<Value> {
    let id = message.get("id").cloned()?;
    let method = message["method"].as_str()?.to_owned();
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match method.as_str() {
        "initialize" => Ok(initialize(server, params["protocolVersion"].as_str())),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": server.listed(|name| OUTSIDE_TOOLS.contains(&name)) })),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let arguments: Option<Map<String, Value>> = params["arguments"].as_object().cloned();
            let result = if OUTSIDE_TOOLS.contains(&name) {
                server.answer(name, arguments).await
            } else {
                CallToolResult::error(vec![ContentBlock::text(untrusted(
                    name,
                    &format!("Unknown tool {name}"),
                ))])
            };
            serde_json::to_value(result).map_err(|e| e.to_string())
        }
        _ => Err(format!("Method not found: {method}")),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(message) => {
            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": message } })
        }
    })
}

/// The server's half of the handshake: the client's protocol version when Spectrum knows it.
fn initialize(server: &ToolsServer, asked: Option<&str>) -> Value {
    let info = InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
        .with_server_info(Implementation::new("spectrum", env!("CARGO_PKG_VERSION")))
        .with_instructions(format!(
            "Spectrum’s tools for the project in {}. A compile builds into Spectrum’s own folder and writes nothing into the project. {DATA_RULE}",
            server.root.display()
        ));
    let mut value = serde_json::to_value(info).unwrap_or_else(|_| json!({}));
    let version = asked
        .filter(|v| {
            ProtocolVersion::KNOWN_VERSIONS
                .iter()
                .any(|k| k.as_str() == *v)
        })
        .map_or_else(
            || ProtocolVersion::LATEST.as_str().to_owned(),
            str::to_owned,
        );
    value["protocolVersion"] = json!(version);
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn post(port: u16, token: &str, extra: &str, body: &str) -> (u16, Value) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let request = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut out = String::new();
        stream.read_to_string(&mut out).await.unwrap();
        let status = out[9..12].parse().unwrap();
        let body = out.split_once("\r\n\r\n").unwrap().1;
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn an_outside_agent_with_the_secret_gets_the_projects_tools_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("thesis");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("main.tex"),
            "\\section{Intro}\\label{sec:intro}\n",
        )
        .unwrap();
        let server = ToolsServer::new(root.clone(), dir.path().join("cache/outside-tools"));
        let tools = OutsideTools::new();
        let context: ContextFn = Arc::new(|| ToolContext {
            main_file: Some("main.tex".into()),
            ..ToolContext::default()
        });
        let offer = tools.offer("p1", server, context).await.unwrap();
        assert_eq!(tools.offered("p1"), Some(offer.clone()));
        let port: u16 = offer.url[17..offer.url.len() - 4].parse().unwrap();
        assert!(offer.claude_command().starts_with(&format!(
            "claude mcp add --transport http spectrum http://127.0.0.1:{port}/mcp --header \"Authorization: Bearer "
        )));
        assert!(
            offer
                .json_config()
                .contains(&format!("\"Authorization\":\"Bearer {}\"", offer.token))
        );

        let (status, answer) = post(port, &offer.token, "", r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#).await;
        assert_eq!(status, 200);
        assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(answer["result"]["serverInfo"]["name"], "spectrum");
        let (status, _) = post(
            port,
            &offer.token,
            "",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        )
        .await;
        assert_eq!(status, 202);

        let (_, answer) = post(
            port,
            &offer.token,
            "",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        )
        .await;
        let names: Vec<&str> = answer["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert!(names.contains(&"project_map") && names.contains(&"list_todos"));
        assert!(!names.contains(&"suggest_todo") && !names.contains(&"load_skill"));
        let (_, answer) = post(port, &offer.token, "", r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"project_map","arguments":{}}}"#).await;
        assert!(
            answer["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("sec:intro")
        );
        let (_, answer) = post(port, &offer.token, "", r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"suggest_todo","arguments":{}}}"#).await;
        assert_eq!(answer["result"]["isError"], true);

        // a web page, a wrong secret, a withdrawn one
        let (status, _) = post(port, &offer.token, "Origin: https://example.com\r\n", "{}").await;
        assert_eq!(status, 403);
        let (status, _) = post(port, "nope", "", "{}").await;
        assert_eq!(status, 401);
        tools.withdraw("p1");
        let (status, _) = post(
            port,
            &offer.token,
            "",
            r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#,
        )
        .await;
        assert_eq!(status, 401);
        assert_eq!(tools.offered("p1"), None);
    }
}
