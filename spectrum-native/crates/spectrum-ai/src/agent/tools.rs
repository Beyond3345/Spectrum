//! What each of the Spectrum agent's tools does in a turn.

use std::path::PathBuf;

use base64::Engine;
use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::build::{
    Built, CompileJob, SharedToolchain, ToolContext, build_errors, build_shown, compile, get_log,
};
use super::drafts::{Proposals, ToolError};
use super::edit::{apply_patch, path_from_patch, replace_exact};
use super::project::project_map;
use super::registry::{MAX_PLAN_STEPS, ToolSpec};
use super::search::{SearchQuery, search_shown, search_text, suggested_todo};
use super::{AgentEvent, Ask, PlanEntry, Shown, ToolHost, ToolImage};

/// At most this many lines to remember one turn may put forward.
const MAX_SUGGESTED: usize = 3;
// how sharp a picture is: a page at 130 ppi is about 1,100 by 1,500 pixels, inside what providers take without
// shrinking; a figure, smaller, at 200; the transcript's card a third of that
const PAGE_PPI: u32 = 130;
const FIGURE_PPI: u32 = 200;
const FIGURE: &str = "Look for labels that overlap or touch lines, text past the edge, parts too small to read and space wasted around it.";

/// What a tool answered: words or JSON for the model, a picture for one that reads them, and what its card shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToolAnswer {
    pub value: Value,
    pub image: Option<ToolImage>,
    pub show: Option<Shown>,
}

impl ToolAnswer {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            value: Value::String(text.into()),
            ..Self::default()
        }
    }

    pub fn json(value: Value) -> Self {
        Self {
            value,
            ..Self::default()
        }
    }

    fn shown(mut self, text: impl Into<String>) -> Self {
        self.show = Some(Shown {
            text: Some(text.into()),
            ..Shown::default()
        });
        self
    }
}

/// The last compile the agent ran: of which proposals, and how it went.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LastBuild {
    pub(crate) version: u64,
    pub(crate) ok: bool,
    pub(crate) errors: Vec<String>,
}

/// What the turn's tools change.
pub(crate) struct State {
    pub(crate) proposals: Proposals,
    /// What the turn ends with, for the user to answer: a question or a plan.
    pub(crate) asked: Option<Ask>,
    pub(crate) entries: Vec<PlanEntry>,
    pub(crate) suggested: Vec<String>,
    pub(crate) todos: Vec<Value>,
    pub(crate) last_build: Option<LastBuild>,
    /// The version of the proposals the copy at `work` holds.
    copied: Option<u64>,
}

impl State {
    pub(crate) fn new(proposals: Proposals, entries: Vec<PlanEntry>) -> Self {
        Self {
            proposals,
            asked: None,
            entries,
            suggested: Vec::new(),
            todos: Vec::new(),
            last_build: None,
            copied: None,
        }
    }
}

/// A turn's side of its tools.
pub(crate) struct Ctx<'a> {
    pub(crate) state: Mutex<State>,
    /// This run's own folder: the build, the last log, and a copy of the project with the proposals over it.
    pub(crate) state_dir: Option<PathBuf>,
    pub(crate) context: ToolContext,
    pub(crate) toolchain: Option<SharedToolchain>,
    pub(crate) host: &'a dyn ToolHost,
    pub(crate) cancel: CancellationToken,
    pub(crate) emit: &'a (dyn Fn(AgentEvent) + Send + Sync),
    /// One compile at a time: they share the run's build folder.
    pub(crate) building: tokio::sync::Mutex<()>,
}

fn text_of<'v>(input: &'v Value, name: &str) -> &'v str {
    input[name].as_str().unwrap_or_default()
}

fn count_of(input: &Value, name: &str) -> Option<usize> {
    input[name].as_u64().and_then(|n| usize::try_from(n).ok())
}

impl Ctx<'_> {
    /// The folder holding the project as the agent has it: the project's own while it has proposed nothing,
    /// else a copy with the proposals in it.
    fn root(&self) -> Result<PathBuf, ToolError> {
        let mut state = self.state.lock();
        if state.proposals.drafts.is_empty() {
            return Ok(state.proposals.root.clone());
        }
        let Some(work) = self.state_dir.as_ref().map(|dir| dir.join("work")) else {
            return Ok(state.proposals.root.clone());
        };
        if state.copied != Some(state.proposals.version) {
            state
                .proposals
                .sync_copy(&work)
                .map_err(|e| e.to_string())?;
            state.copied = Some(state.proposals.version);
        }
        Ok(work)
    }

    fn ask(&self, ask: Ask) -> Result<ToolAnswer, ToolError> {
        let mut state = self.state.lock();
        if state.asked.is_some() {
            return Err("One question or plan at a time: this turn already ends with one.".into());
        }
        let said = match ask {
            Ask::Plan { .. } => {
                "The plan is shown to the user. Your turn ends here. Their next message approves it, changes it or asks for another."
            }
            _ => {
                "The question is shown to the user. Your turn ends here: their answer is the next message."
            }
        };
        state.asked = Some(ask);
        Ok(ToolAnswer::text(said))
    }

    fn step_done(&self, n: usize) -> Result<ToolAnswer, ToolError> {
        let mut state = self.state.lock();
        let total = state.entries.len();
        if total == 0 {
            return Err("There is no approved plan to tick.".into());
        }
        if n > total {
            return Err(format!("The plan has {total} steps.").into());
        }
        state.entries[n - 1].completed = true;
        (self.emit)(AgentEvent::Plan {
            entries: state.entries.clone(),
        });
        let done = &state.entries[n - 1].content;
        let said = match state.entries.iter().position(|e| !e.completed) {
            None => format!(
                "Step {n} of {total} is ticked: {done}\nEvery step is done: finish with a short summary."
            ),
            Some(next) => format!(
                "Step {n} of {total} is ticked: {done}\nNext: {}. {}",
                next + 1,
                state.entries[next].content
            ),
        };
        Ok(ToolAnswer::text(said.clone()).shown(said))
    }

    fn files(&self, name: &str, input: &Value) -> Result<ToolAnswer, ToolError> {
        let mut state = self.state.lock();
        let p = &mut state.proposals;
        match name {
            "read_file" => {
                let rel = p.path(text_of(input, "path"))?;
                Ok(ToolAnswer::text(p.read(
                    &rel,
                    count_of(input, "offset"),
                    count_of(input, "line"),
                    count_of(input, "limit"),
                )?))
            }
            "list_files" => Ok(ToolAnswer::json(p.list(input["dir"].as_str())?)),
            "edit_file" => {
                let rel = p.path(text_of(input, "path"))?;
                let (old, new) = (text_of(input, "old"), text_of(input, "new"));
                let edit = replace_exact(&p.current(&rel)?, old, new, input["all"] == true, &rel)?;
                p.propose(&rel, edit.text)?;
                let more = match edit.count {
                    1 => String::new(),
                    2 => " and 1 more place".into(),
                    n => format!(" and {} more places", n - 1),
                };
                let mut answer = ToolAnswer::text(format!(
                    "Changed {rel} at line {}{more}. Awaiting user confirmation.",
                    edit.line
                ));
                answer.show = Some(Shown {
                    diff: Some((text_of(input, "path").into(), old.into(), new.into())),
                    ..Shown::default()
                });
                Ok(answer)
            }
            "propose_patch" => {
                let file = text_of(input, "path");
                let rel = p.path(file)?;
                if let Some(read) = p.partial.get(&rel) {
                    return Err(format!("You have read only the first {read} characters of {rel}, so a rewrite would drop the rest. Read on with read_file and offset, or use edit_file for this change.").into());
                }
                p.propose(&rel, text_of(input, "content").to_owned())?;
                Ok(ToolAnswer::text(format!(
                    "Change prepared for {file}. Awaiting user confirmation."
                )))
            }
            "apply_patch" => {
                let patch = text_of(input, "patch");
                let file = input["path"]
                    .as_str()
                    .map(str::to_owned)
                    .or_else(|| path_from_patch(patch))
                    .ok_or("Patch missing file path")?;
                let rel = p.path(&file)?;
                let patched =
                    apply_patch(&p.current(&rel)?, patch).ok_or("Failed to apply patch")?;
                p.propose(&rel, patched)?;
                Ok(ToolAnswer::text(format!(
                    "Patch applied in memory for {file}. Awaiting user confirmation."
                ))
                .shown(patch))
            }
            _ => {
                let file = text_of(input, "path");
                let rel = p.path(file)?;
                p.remove(&rel)?;
                Ok(ToolAnswer::text(format!(
                    "Deletion of {file} prepared. Awaiting user confirmation."
                )))
            }
        }
    }

    /// One compile of the proposals as they are; `main` and `inputs` for a figure on its own.
    pub(crate) async fn build(
        &self,
        main: Option<&str>,
        engine: Option<&str>,
        inputs: Vec<(String, String)>,
    ) -> Result<Built, ToolError> {
        let (Some(toolchain), Some(state_dir)) = (&self.toolchain, &self.state_dir) else {
            return Err("Compiling is not available in this conversation.".into());
        };
        let _one = self.building.lock().await;
        let before = self.state.lock().proposals.version;
        let root = self.root()?;
        let job = CompileJob {
            toolchain,
            root: &root,
            state: state_dir,
            context: &self.context,
            main,
            engine,
            typst_inputs: inputs,
            cancel: &self.cancel,
        };
        let built = compile(job).await;
        if main.is_none() {
            let errors = build_errors(&built.answer).into_iter().take(5).collect();
            self.state.lock().last_build = Some(LastBuild {
                version: before,
                ok: built.answer["ok"] == true,
                errors,
            });
        }
        Ok(built)
    }

    /// A page of a compiled PDF as a tool's answer: what the compile found, and the picture, which no answer's
    /// text carries.
    async fn pictured(
        &self,
        built: Built,
        page: u32,
        ppi: u32,
        about: String,
    ) -> Result<ToolAnswer, ToolError> {
        let Some(pdf) = &built.pdf else {
            return Err("There is no page to look at.".into());
        };
        let png = self.host.render_page(pdf, page, ppi).await?;
        let small = self.host.render_page(pdf, page, ppi / 3).await.ok();
        let encode = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
        let thumb = small.map(|bytes| format!("data:image/png;base64,{}", encode(&bytes)));
        let show = Shown {
            text: Some(build_shown(&built.answer)),
            image: thumb.clone(),
            ..Shown::default()
        };
        let image = ToolImage {
            media_type: "image/png".into(),
            data: encode(&png),
            about,
            thumb,
        };
        Ok(ToolAnswer {
            value: built.answer,
            image: Some(image),
            show: Some(show),
        })
    }

    async fn compiles(&self, name: &str, input: &Value) -> Result<ToolAnswer, ToolError> {
        match name {
            "compile" => {
                let built = self
                    .build(input["main"].as_str(), input["engine"].as_str(), Vec::new())
                    .await?;
                let shown = build_shown(&built.answer);
                Ok(ToolAnswer::json(built.answer).shown(shown))
            }
            "view_pdf_page" => {
                let page = input["page"]
                    .as_u64()
                    .and_then(|p| u32::try_from(p).ok())
                    .unwrap_or(1);
                let built = self.build(None, None, Vec::new()).await?;
                if built.pdf.is_none() {
                    let mut lines = vec![
                        "The document did not build, so there is no page to look at.".to_owned(),
                    ];
                    lines.extend(build_errors(&built.answer).into_iter().take(5));
                    return Err(lines.join("\n").into());
                }
                let about = format!("page {page} of {}", text_of(&built.answer, "mainFile"));
                let mut answer = self.pictured(built, page, PAGE_PPI, about).await?;
                answer.value["page"] = json!(page);
                Ok(answer)
            }
            _ => {
                let file = text_of(input, "file");
                let typst = super::project::has_extension(file, "typ");
                if !(typst || super::project::has_extension(file, "tex")) {
                    return Err("preview_figure compiles a .tex or .typ figure. A Mermaid diagram (.mmd) is drawn by the composer: read its text instead.".into());
                }
                // a Typst diagram of the composer's draws its page alone when told it stands alone
                let inputs = if typst {
                    vec![("spectrum-diagram".to_owned(), "standalone".to_owned())]
                } else {
                    Vec::new()
                };
                let built = self.build(Some(file), None, inputs).await?;
                if built.pdf.is_none() {
                    let mut lines = vec![format!(
                        "{file} did not build, so there is nothing to look at."
                    )];
                    lines.extend(build_errors(&built.answer).into_iter().take(5));
                    return Err(lines.join("\n").into());
                }
                self.pictured(built, 1, FIGURE_PPI, format!("{file}. {FIGURE}"))
                    .await
            }
        }
    }

    /// Runs one of the registry's tools with its checked input.
    pub(crate) async fn run(&self, tool: &ToolSpec, input: Value) -> Result<ToolAnswer, ToolError> {
        match tool.name {
            "read_file" | "list_files" | "edit_file" | "propose_patch" | "apply_patch"
            | "delete_file" => self.files(tool.name, &input),
            "compile" | "view_pdf_page" | "preview_figure" => {
                self.compiles(tool.name, &input).await
            }
            "get_log" => match &self.state_dir {
                Some(dir) => Ok(ToolAnswer::json(get_log(dir))),
                None => Err("Compiling is not available in this conversation.".into()),
            },
            "project_map" => Ok(ToolAnswer::json(project_map(
                &self.root()?,
                self.context.main_file.as_deref(),
                self.context.engine(),
            ))),
            "search_text" => {
                let found = search_text(&self.root()?, &SearchQuery::from_input(&input))?;
                let shown = search_shown(&found);
                Ok(ToolAnswer::json(found).shown(shown))
            }
            "list_todos" => Ok(ToolAnswer::json(
                json!({ "todos": self.host.todos().await }),
            )),
            "suggest_todo" => {
                let todo = suggested_todo(&input)?;
                self.state.lock().todos.push(todo.clone());
                (self.emit)(AgentEvent::Todo(todo));
                Ok(ToolAnswer::text(
                    "Suggested. The user sees it as a card and adds it if they want.",
                ))
            }
            "ask_user" => {
                let options = input["options"]
                    .as_array()
                    .map(|all| {
                        all.iter()
                            .filter_map(|o| o.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                self.ask(Ask::Question {
                    question: text_of(&input, "question").to_owned(),
                    options,
                })
            }
            "propose_plan" => {
                let steps: Vec<String> = input["steps"]
                    .as_array()
                    .map(|all| {
                        all.iter()
                            .filter_map(|s| s.as_str().map(str::to_owned))
                            .take(MAX_PLAN_STEPS)
                            .collect()
                    })
                    .unwrap_or_default();
                self.ask(Ask::Plan { steps })
            }
            "step_done" => self.step_done(count_of(&input, "step").unwrap_or(0).max(1)),
            "suggest_memory" => {
                let text = text_of(&input, "text").to_owned();
                let mut state = self.state.lock();
                if state.suggested.len() >= MAX_SUGGESTED {
                    return Err(format!("At most {MAX_SUGGESTED} suggestions a turn.").into());
                }
                state.suggested.push(text.clone());
                (self.emit)(AgentEvent::Instruction { text });
                Ok(ToolAnswer::text(
                    "Suggested. The user sees it as a card and adds it to the project’s memory if they want.",
                ))
            }
            // the rest are another part of Spectrum's
            name => {
                let root = self.root()?;
                Ok(self.host.call(name, input, &root).await?)
            }
        }
    }
}
