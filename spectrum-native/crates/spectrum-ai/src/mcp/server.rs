//! Spectrum's tools for a local agent (2.8's `mcp/server.js`): an MCP server over stdio that the agent starts
//! inside its own isolation, as `spectrum-tools --root <working copy> --state <this run's folder>`. It has no
//! authority of its own: it reads and writes only what the agent may, and talks to nothing but the agent and the
//! public HTTPS services the agent may reach. `state` is the run's folder in the agent's private home, where
//! Spectrum leaves `context.json` before the session and reads `suggestions.jsonl` after it.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    InitializeResult, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    Tool, ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::{Map, Value, json};
use tokio_util::sync::CancellationToken;

use crate::agent::{
    CompileJob, DATA_RULE, HOST_TOOLS, NoHost, SKILL_RULE, SearchQuery, SharedToolchain,
    ToolAnswer, ToolContext, ToolError, ToolHost, ToolSpec, compile, get_log, project_map,
    search_text, shared_tools, skill_text, suggested_todo, untrusted,
};

/// The tools server of one run.
#[derive(Clone)]
pub struct ToolsServer {
    /// The agent's working copy.
    pub root: PathBuf,
    /// The run's folder: `context.json`, the build, the last log, `suggestions.jsonl`.
    pub state: PathBuf,
    /// What compiles; without it `compile` and `get_log` are not offered.
    pub toolchain: Option<SharedToolchain>,
    /// The rest of Spectrum's tools (literature, BibTeX, reference checks), where there is any.
    pub host: Arc<dyn ToolHost>,
    /// The folder skills were copied into (`.agents/skills` and `.claude/skills` under it): the agent's home.
    pub home: Option<PathBuf>,
}

fn skill_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// A skill's text without its front matter.
fn skill_body(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("---") else {
        return text.trim();
    };
    rest.split_once("\n---")
        .map_or(text, |(_, body)| body.trim_start_matches('-'))
        .trim()
}

fn files_under(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => files_under(&entry.path(), &rel, out),
            Ok(kind) if kind.is_file() && rel != ".spectrum-managed" => out.push(rel),
            _ => {}
        }
    }
}

impl ToolsServer {
    /// A server over a working copy with nothing but the tools of this crate.
    pub fn new(root: PathBuf, state: PathBuf) -> Self {
        Self {
            root,
            state,
            toolchain: None,
            host: Arc::new(NoHost),
            home: std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from),
        }
    }

    /// The tools as MCP lists them, those `keep` takes.
    pub(crate) fn listed(&self, keep: impl Fn(&str) -> bool) -> Vec<Tool> {
        self.tools()
            .into_iter()
            .filter(|spec| keep(spec.name))
            .map(|spec| {
                let schema = spec.parameters().as_object().cloned().unwrap_or_default();
                Tool::new(spec.name, spec.description, Arc::new(schema))
                    .with_annotations(ToolAnnotations::new().read_only(spec.read_only))
            })
            .collect()
    }

    /// The tools this server has: the registry's shared ones whose part of Spectrum is here.
    pub fn tools(&self) -> Vec<ToolSpec> {
        let has = |spec: &ToolSpec| match spec.name {
            "compile" | "get_log" => self.toolchain.is_some(),
            "view_pdf_page" | "preview_figure" => {
                self.toolchain.is_some() && self.host.offers(spec.name)
            }
            "load_skill" => self.home.is_some() || self.host.offers(spec.name),
            name => !HOST_TOOLS.contains(&name) || self.host.offers(name),
        };
        shared_tools().into_iter().filter(has).collect()
    }

    /// A skill Spectrum copied into this home: its instructions and files.
    fn load_skill(&self, id: &str) -> Result<Value, ToolError> {
        if !skill_id(id) {
            return Err("Invalid skill id.".into());
        }
        for folder in [".agents/skills", ".claude/skills"] {
            let Some(dir) = self.home.as_ref().map(|home| home.join(folder).join(id)) else {
                continue;
            };
            let Ok(text) = std::fs::read_to_string(dir.join("SKILL.md")) else {
                continue;
            };
            let mut files = Vec::new();
            files_under(&dir, "", &mut files);
            files.sort();
            return Ok(
                json!({ "id": id, "folder": dir, "body": skill_body(&text), "files": files }),
            );
        }
        Err(format!("No skill “{id}” is available in this project.").into())
    }

    /// Runs one tool with its checked input.
    pub async fn call(&self, tool: &ToolSpec, input: Value) -> Result<ToolAnswer, ToolError> {
        let context = ToolContext::read(&self.state);
        match tool.name {
            "compile" => {
                let Some(toolchain) = &self.toolchain else {
                    return Err("Compiling is not available here.".into());
                };
                let cancel = CancellationToken::new();
                let job = CompileJob {
                    toolchain,
                    root: &self.root,
                    state: &self.state,
                    context: &context,
                    main: input["main"].as_str(),
                    engine: input["engine"].as_str(),
                    typst_inputs: Vec::new(),
                    cancel: &cancel,
                };
                let built = compile(job).await;
                let mut answer = built.answer;
                // where the PDF is, for an agent that can open a file by its path
                if let Some(pdf) = built.pdf {
                    answer["pdf"] = json!(pdf);
                }
                Ok(ToolAnswer::json(answer))
            }
            "get_log" => Ok(ToolAnswer::json(get_log(&self.state))),
            "project_map" => Ok(ToolAnswer::json(project_map(
                &self.root,
                context.main_file.as_deref(),
                context.engine(),
            ))),
            "search_text" => Ok(ToolAnswer::json(search_text(
                &self.root,
                &SearchQuery::from_input(&input),
            )?)),
            "list_todos" => Ok(ToolAnswer::json(json!({ "todos": context.todos }))),
            "suggest_todo" => {
                // left for Spectrum to show once the turn ends; nothing is added to the user's list by itself
                let todo = suggested_todo(&input)?;
                let mut file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(self.state.join("suggestions.jsonl"))
                    .map_err(|e| e.to_string())?;
                writeln!(file, "{todo}").map_err(|e| e.to_string())?;
                Ok(ToolAnswer::text(
                    "Suggested. The user sees it as a card once your turn ends, and adds it if they want.",
                ))
            }
            "load_skill" if !self.host.offers("load_skill") => Ok(ToolAnswer::json(
                self.load_skill(input["id"].as_str().unwrap_or_default())?,
            )),
            name => self.host.call(name, input, &self.root).await,
        }
    }

    /// A call as the agent hears it: every answer as text inside a marker naming the tool it came from (a
    /// skill's as a skill), as what a paper's abstract, a .bib field or a log says is never the user speaking; a
    /// failure as the tool's error, for the agent to read.
    pub async fn answer(
        &self,
        name: &str,
        arguments: Option<Map<String, Value>>,
    ) -> CallToolResult {
        let failed = |message: &str| {
            CallToolResult::error(vec![ContentBlock::text(untrusted(name, message))])
        };
        let Some(tool) = self.tools().into_iter().find(|t| t.name == name) else {
            return failed(&format!("Unknown tool {name}"));
        };
        let input = Value::Object(arguments.unwrap_or_default());
        let id = input["id"].as_str().unwrap_or_default().to_owned();
        let ran = match tool.checked_input(&input) {
            Ok(input) => self.call(&tool, input).await,
            Err(wrong) => Err(wrong.into()),
        };
        match ran {
            Ok(answer) => {
                let text = answer
                    .value
                    .as_str()
                    .map_or_else(|| answer.value.to_string(), str::to_owned);
                let marked = if name == "load_skill" {
                    skill_text(&id, &text)
                } else {
                    untrusted(name, &text)
                };
                let mut content = vec![ContentBlock::text(marked)];
                // a page or a figure the tool drew comes as an image block after its words
                if let Some(image) = answer.image {
                    content.push(ContentBlock::image(image.data, image.media_type));
                }
                CallToolResult::success(content)
            }
            Err(error) => failed(&error.message),
        }
    }
}

impl ServerHandler for ToolsServer {
    fn get_info(&self) -> ServerConfig {
        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("spectrum", env!("CARGO_PKG_VERSION")))
            .with_instructions(format!(
                "Spectrum’s tools for the document in your working copy. {DATA_RULE} {SKILL_RULE}"
            ))
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(self.listed(|_| true))))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        Ok(self.answer(&request.name, request.arguments).await.into())
    }
}

fn argument(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|at| args.get(at + 1))
        .cloned()
}

/// What compiles on this computer, as the app finds it: the engines beside this program, the ones Spectrum
/// downloaded into its data folder (`SPECTRUM_DATA_DIR` when the app names it) and the system's TeX.
fn toolchain() -> Option<SharedToolchain> {
    let paths = match std::env::var_os("SPECTRUM_DATA_DIR") {
        Some(data) => {
            let data = PathBuf::from(data);
            spectrum_core::AppPaths::new(data.clone(), data.join("logs"), data.join("projects"))
        }
        None => spectrum_core::AppPaths::system().ok()?,
    };
    let manifest = spectrum_compile::EngineManifest::bundled().ok()?;
    let engines = spectrum_compile::Engines::new(
        &paths,
        spectrum_compile::bundled_dir(),
        spectrum_compile::system_search_path(),
        &manifest,
    );
    Some(Arc::new(spectrum_compile::Toolchain::new(
        engines,
        &paths.data_dir,
    )))
}

/// `spectrum-tools --root <copy> --state <folder> [--compile --main <file> --engine <engine>]`: the server over
/// stdio until the agent closes it, or one compile of the copy with its answer on stdout (for Spectrum's preview
/// of an agent's draft). The result is the process's exit code.
pub fn serve_main(args: &[String], host: impl FnOnce(&ToolsServer) -> Arc<dyn ToolHost>) -> u8 {
    let (Some(root), Some(state)) = (argument(args, "--root"), argument(args, "--state")) else {
        return 2;
    };
    // the session gives this process its gate through the proxy variables: every connection goes there
    let vars: std::collections::BTreeMap<String, String> = std::env::vars().collect();
    spectrum_core::net::use_proxy(spectrum_core::net::shell_proxy(&vars).map(
        |(server, no_proxy)| spectrum_core::net::Proxy {
            server,
            no_proxy,
            source: spectrum_core::net::ProxySource::Shell,
        },
    ));
    let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    else {
        return 1;
    };
    let mut server = ToolsServer::new(PathBuf::from(root), PathBuf::from(state));
    server.toolchain = toolchain();
    server.host = host(&server);
    runtime.block_on(async move {
        if args.iter().any(|a| a == "--compile") {
            let mut input = Map::new();
            for (flag, name) in [("--main", "main"), ("--engine", "engine")] {
                if let Some(value) = argument(args, flag) {
                    input.insert(name.to_owned(), json!(value));
                }
            }
            let Some(tool) = server.tools().into_iter().find(|t| t.name == "compile") else {
                return 1;
            };
            let answer = match server.call(&tool, Value::Object(input)).await {
                Ok(answer) => answer.value,
                Err(error) => json!({ "ok": false, "error": error.message }),
            };
            let _ = std::io::stdout().write_all(answer.to_string().as_bytes());
            return 0;
        }
        match server.serve(rmcp::transport::stdio()).await {
            Ok(running) => u8::from(running.waiting().await.is_err()),
            Err(_) => 1,
        }
    })
}
