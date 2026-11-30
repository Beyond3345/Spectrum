//! Check in Settings › Agents › MCP servers: starts a stdio server for a moment, asks it for its tools and
//! stops it again (2.8's `checkServer`). The server's output is newline-delimited JSON-RPC: an `initialize`
//! request answered with the session's version, `notifications/initialized`, then `tools/list` answered with
//! the tools. Everything is bounded by [`TIMEOUT`], and the process is ended whether it answered or not.

use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};
use tokio::task::JoinHandle;
use tokio::time::timeout;

/// How long a Check waits for the server's answers.
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// How long a server that has everything it was asked gets to end by itself before it is stopped.
const GRACE: Duration = Duration::from_secs(1);
/// How long a server that stopped first is given to say why.
const LAST_WORDS: Duration = Duration::from_millis(500);
/// A line longer than this is not a message.
const LONGEST_LINE: usize = 1 << 20;
/// The most an error shows of what a server said, and a tool's description keeps.
const KEPT: usize = 300;
/// How much of a server's standard error is kept while it runs, so a full pipe never blocks it.
const KEPT_ERROR: usize = 4096;
/// The most tools a row names before it says how many are left.
const NAMED: usize = 4;

/// A stdio server as Check starts it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Probe {
    pub command: String,
    pub args: Vec<String>,
    /// The values of the server's variables, given to this process alone.
    pub env: Vec<(String, String)>,
}

/// One tool the server listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    pub name: String,
    pub description: String,
}

/// What a row shows of its server's check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckState {
    /// The server is being started and asked.
    Checking,
    /// The tools it listed.
    Found(Vec<Tool>),
    /// Why it gave none.
    Failed(String),
}

/// Why a Check found no tools. `Display` is what the row says.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CheckError {
    #[error("There is no command to run.")]
    NoCommand,
    #[error("“{command}” couldn’t start: {why}.")]
    Start { command: String, why: String },
    #[error("The server didn’t answer within {secs} seconds.")]
    TimedOut { secs: u64 },
    #[error("The server stopped before it answered.")]
    Stopped,
    #[error("The server stopped before it answered: {0}")]
    StoppedSaying(String),
    #[error("The server said no: {0}")]
    Said(String),
    #[error("The server’s answer wasn’t JSON-RPC: {0}")]
    Protocol(String),
    #[error("The server’s answer had no list of tools.")]
    NoToolList,
}

/// Starts `probe`'s server, asks it for its tools and stops it again. Waits [`TIMEOUT`] at most.
pub async fn check(probe: &Probe) -> Result<Vec<Tool>, CheckError> {
    if probe.command.trim().is_empty() {
        return Err(CheckError::NoCommand);
    }
    let mut child = start(probe)?;
    let answered = timeout(TIMEOUT, exchange(&mut child)).await;
    // its input is closed by now, so it may end on its own; one that doesn't is stopped
    end(&mut child).await;
    match answered {
        Ok(answer) => answer,
        Err(_) => Err(CheckError::TimedOut {
            secs: TIMEOUT.as_secs(),
        }),
    }
}

fn start(probe: &Probe) -> Result<Child, CheckError> {
    let mut command = Command::new(&probe.command);
    command
        .args(&probe.args)
        .envs(
            probe
                .env
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        // tokio's own method; no CommandExt import needed on Windows
        command.creation_flags(0x0800_0000);
    }
    command.spawn().map_err(|err| CheckError::Start {
        command: probe.command.clone(),
        why: if err.kind() == std::io::ErrorKind::NotFound {
            "it isn’t installed, or isn’t on the path".to_owned()
        } else {
            err.to_string()
        },
    })
}

/// Lets a finished server end by itself, then stops one that doesn't.
async fn end(child: &mut Child) {
    if timeout(GRACE, child.wait()).await.is_err() {
        let _ = child.kill().await;
    }
}

async fn exchange(child: &mut Child) -> Result<Vec<Tool>, CheckError> {
    let Some(mut stdin) = child.stdin.take() else {
        return Err(CheckError::Protocol("its input couldn’t be opened".into()));
    };
    let Some(stdout) = child.stdout.take() else {
        return Err(CheckError::Protocol("its output couldn’t be opened".into()));
    };
    // drained as it comes, so a server that logs a lot never waits on its own error pipe
    let mut stderr = child.stderr.take().map(drain_stderr);
    let mut lines = BufReader::new(stdout).lines();
    send(&mut stdin, &initialize(1)).await?;
    answer(&mut lines, 1, &mut stderr).await?;
    send(&mut stdin, &initialized()).await?;
    send(&mut stdin, &list_tools(2)).await?;
    let result = answer(&mut lines, 2, &mut stderr).await?;
    tools_of(&result)
}

/// Reads a server's standard error as it comes, keeping its end: all a failure shows of it.
fn drain_stderr(mut stderr: ChildStderr) -> JoinHandle<String> {
    tokio::spawn(async move {
        let mut kept: Vec<u8> = Vec::new();
        let mut chunk = [0_u8; 1024];
        loop {
            match stderr.read(&mut chunk).await {
                Ok(0) | Err(_) => break,
                Ok(read) => {
                    kept.extend_from_slice(&chunk[..read]);
                    if kept.len() > KEPT_ERROR {
                        kept.drain(..kept.len() - KEPT_ERROR);
                    }
                }
            }
        }
        String::from_utf8_lossy(&kept).into_owned()
    })
}

async fn send(stdin: &mut ChildStdin, message: &Value) -> Result<(), CheckError> {
    let mut line = message.to_string();
    line.push('\n');
    stdin
        .write_all(line.as_bytes())
        .await
        .map_err(|err| CheckError::StoppedSaying(short(&err.to_string())))?;
    stdin
        .flush()
        .await
        .map_err(|err| CheckError::StoppedSaying(short(&err.to_string())))
}

/// The result of the reply with `id`, skipping whatever else the server says meanwhile.
async fn answer(
    lines: &mut Lines<BufReader<ChildStdout>>,
    id: u64,
    stderr: &mut Option<JoinHandle<String>>,
) -> Result<Value, CheckError> {
    loop {
        let line = match lines.next_line().await {
            Ok(Some(line)) => line,
            Ok(None) => return Err(stopped(stderr.take()).await),
            Err(err) => {
                return Err(CheckError::Protocol(short(&format!(
                    "its answer couldn’t be read: {err}"
                ))));
            }
        };
        if line.len() > LONGEST_LINE {
            return Err(CheckError::Protocol(
                "its answer was too long to be a message".into(),
            ));
        }
        if let Some(result) = reply_of(&line, id)? {
            return Ok(result);
        }
    }
}

/// What the server said as it stopped, if anything: its own words are what makes a failure useful.
async fn stopped(stderr: Option<JoinHandle<String>>) -> CheckError {
    let said = match stderr {
        Some(stderr) => timeout(LAST_WORDS, stderr)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default(),
        None => String::new(),
    };
    // its last line is its verdict; a banner above it is not worth the row
    match said.lines().map(str::trim).rfind(|line| !line.is_empty()) {
        Some(said) => CheckError::StoppedSaying(short(said)),
        None => CheckError::Stopped,
    }
}

/// One message, when `line` is one: a server's own logging, or a blank line, is skipped.
fn message(line: &str) -> Result<Option<Value>, CheckError> {
    let line = line.trim();
    // a line that starts a message and doesn't parse is a broken answer, not logging
    if !line.starts_with('{') {
        return Ok(None);
    }
    let Ok(value) = serde_json::from_str::<Value>(line) else {
        return Err(CheckError::Protocol(short(line)));
    };
    // an object that isn't a JSON-RPC message is another of its log lines
    if value.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Ok(None);
    }
    Ok(Some(value))
}

/// The result of the reply with `id`, or `None` for a message that isn't it.
fn reply_of(line: &str, id: u64) -> Result<Option<Value>, CheckError> {
    let Some(message) = message(line)? else {
        return Ok(None);
    };
    // a request or notification from the server is not the reply we wait for
    if message.get("method").is_some() || message.get("id").and_then(Value::as_u64) != Some(id) {
        return Ok(None);
    }
    if let Some(error) = message.get("error") {
        let why = error
            .get("message")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|why| !why.is_empty())
            .unwrap_or("it gave no reason");
        return Err(CheckError::Said(short(why)));
    }
    match message.get("result") {
        Some(result) => Ok(Some(result.clone())),
        None => Err(CheckError::Protocol(
            "its reply had neither a result nor an error".into(),
        )),
    }
}

/// The tools a `tools/list` result lists, by name and description.
fn tools_of(result: &Value) -> Result<Vec<Tool>, CheckError> {
    let Some(list) = result.get("tools").and_then(Value::as_array) else {
        return Err(CheckError::NoToolList);
    };
    Ok(list.iter().filter_map(tool_of).collect())
}

fn tool_of(value: &Value) -> Option<Tool> {
    let name = value.get("name").and_then(Value::as_str)?.trim();
    if name.is_empty() {
        return None;
    }
    let description = value
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default();
    Some(Tool {
        name: name.chars().take(KEPT).collect(),
        description: description.trim().chars().take(KEPT).collect(),
    })
}

/// What the row says once Check has run: `3 tools: read_file, search, write_file`.
pub fn summary(tools: &[Tool]) -> String {
    match tools.len() {
        0 => "No tools.".to_owned(),
        1 => format!("1 tool: {}", tools[0].name),
        count => {
            let shown: Vec<&str> = tools
                .iter()
                .take(NAMED)
                .map(|tool| tool.name.as_str())
                .collect();
            let mut text = shown.join(", ");
            if count > shown.len() {
                text.push_str(", …");
            }
            format!("{count} tools: {text}")
        }
    }
}

/// What an error shows of a line: one line, [`KEPT`] characters at most.
fn short(text: &str) -> String {
    let text = text.trim();
    let cut: String = text.chars().take(KEPT).collect();
    if cut.chars().count() < text.chars().count() {
        format!("{cut}…")
    } else {
        cut
    }
}

fn initialize(id: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "spectrum", "version": env!("CARGO_PKG_VERSION") },
        },
    })
}

fn initialized() -> Value {
    json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
}

fn list_tools(id: u64) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/list", "params": {} })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(name: &str, description: &str) -> Value {
        json!({ "name": name, "description": description, "inputSchema": { "type": "object" } })
    }

    fn tools(names: &[&str]) -> Vec<Tool> {
        names
            .iter()
            .map(|name| Tool {
                name: (*name).to_owned(),
                description: String::new(),
            })
            .collect()
    }

    #[test]
    fn a_tools_list_response_names_each_tool() {
        let result =
            json!({ "tools": [listed("read_file", "Reads a file"), listed("search", "")] });
        assert_eq!(
            tools_of(&result).unwrap(),
            [
                Tool {
                    name: "read_file".into(),
                    description: "Reads a file".into(),
                },
                Tool {
                    name: "search".into(),
                    description: String::new(),
                },
            ]
        );
    }

    #[test]
    fn tools_without_a_name_are_left_out() {
        let result = json!({
            "tools": [
                { "description": "Nameless" },
                listed("search", ""),
                { "name": "   " },
            ],
        });
        assert_eq!(tools_of(&result).unwrap(), tools(&["search"]));
    }

    #[test]
    fn a_result_without_a_tool_list_is_an_error() {
        assert_eq!(
            tools_of(&json!({ "notTools": [] })).unwrap_err(),
            CheckError::NoToolList
        );
    }

    #[test]
    fn a_reply_is_the_one_with_our_number() {
        let line = r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#;
        assert_eq!(reply_of(line, 2).unwrap(), Some(json!({ "tools": [] })));
        assert_eq!(reply_of(line, 1).unwrap(), None);
    }

    #[test]
    fn a_servers_own_noise_is_not_a_message() {
        assert_eq!(reply_of("Starting server…", 1).unwrap(), None);
        assert_eq!(reply_of("", 1).unwrap(), None);
        assert_eq!(
            reply_of(
                r#"{"jsonrpc":"2.0","method":"notifications/message","params":{}}"#,
                1
            )
            .unwrap(),
            None
        );
        assert_eq!(reply_of(r#"{"hello":"world"}"#, 1).unwrap(), None);
    }

    #[test]
    fn a_broken_answer_says_what_it_was() {
        let err = reply_of(r#"{"jsonrpc":"2.0","id":1,"result":"#, 1).unwrap_err();
        assert!(matches!(err, CheckError::Protocol(_)));
        assert!(err.to_string().contains("wasn’t JSON-RPC"));
    }

    #[test]
    fn a_reply_with_neither_result_nor_error_is_an_error() {
        let err = reply_of(r#"{"jsonrpc":"2.0","id":1}"#, 1).unwrap_err();
        assert!(matches!(err, CheckError::Protocol(_)));
    }

    #[test]
    fn a_refusal_carries_the_servers_reason() {
        let line = r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32601,"message":"No such method"}}"#;
        assert_eq!(
            reply_of(line, 2).unwrap_err(),
            CheckError::Said("No such method".into())
        );
        assert_eq!(
            CheckError::Said("No such method".into()).to_string(),
            "The server said no: No such method"
        );
    }

    #[test]
    fn the_row_counts_and_names_the_tools() {
        assert_eq!(summary(&[]), "No tools.");
        assert_eq!(summary(&tools(&["read_file"])), "1 tool: read_file");
        assert_eq!(
            summary(&tools(&["read_file", "search", "write"])),
            "3 tools: read_file, search, write"
        );
        assert_eq!(
            summary(&tools(&["a", "b", "c", "d", "e", "f"])),
            "6 tools: a, b, c, d, …"
        );
    }

    #[test]
    fn the_failures_read_as_sentences() {
        assert_eq!(
            CheckError::TimedOut {
                secs: TIMEOUT.as_secs()
            }
            .to_string(),
            "The server didn’t answer within 10 seconds."
        );
        assert_eq!(
            CheckError::NoCommand.to_string(),
            "There is no command to run."
        );
        assert_eq!(
            CheckError::Stopped.to_string(),
            "The server stopped before it answered."
        );
        assert_eq!(
            CheckError::StoppedSaying("boom".into()).to_string(),
            "The server stopped before it answered: boom"
        );
        assert_eq!(
            CheckError::Start {
                command: "npx".into(),
                why: "it isn’t installed, or isn’t on the path".into(),
            }
            .to_string(),
            "“npx” couldn’t start: it isn’t installed, or isn’t on the path."
        );
        assert_eq!(
            CheckError::Protocol("it said no".into()).to_string(),
            "The server’s answer wasn’t JSON-RPC: it said no"
        );
    }

    #[tokio::test]
    async fn an_empty_command_is_never_started() {
        assert_eq!(
            check(&Probe::default()).await.unwrap_err(),
            CheckError::NoCommand
        );
    }
}
