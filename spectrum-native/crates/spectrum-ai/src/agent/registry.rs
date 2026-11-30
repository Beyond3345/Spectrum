//! One registry for both agents (2.8's `TOOLS` in `mcp/tools.js` and `OWN_TOOLS` in `agentService.js`): each tool's name,
//! description and input, exactly as 2.8 offered them. The Spectrum agent has every one; a local agent gets the
//! shared ones from Spectrum's tools server and does the rest with tools of its own.

use serde_json::{Map, Value, json};

/// The shape of one input field: what the model is told (a JSON Schema) and what the input is checked against.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Text,
    /// Trimmed, 1 to `max` characters; `one_line` refuses a line break.
    Short {
        max: usize,
        one_line: bool,
    },
    /// A whole number in a range; a number written as text is taken too.
    Int {
        min: i64,
        max: Option<i64>,
    },
    Bool,
    OneOf(&'static [&'static str]),
    TextOrNumber,
    List {
        of: Box<Kind>,
        min: usize,
        max: Option<usize>,
    },
    Object(Vec<Field>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: &'static str,
    pub kind: Kind,
    pub required: bool,
}

/// A tool as the registry has it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: String,
    pub fields: Vec<Field>,
    /// It changes nothing the run keeps, so it can run beside the other read-only calls of the same step.
    pub read_only: bool,
    /// Shared with local agents through Spectrum's tools server.
    pub shared: bool,
}

fn req(name: &'static str, kind: Kind) -> Field {
    Field {
        name,
        kind,
        required: true,
    }
}

fn opt(name: &'static str, kind: Kind) -> Field {
    Field {
        name,
        kind,
        required: false,
    }
}

const COUNT: Kind = Kind::Int { min: 0, max: None };

fn short(max: usize) -> Kind {
    Kind::Short {
        max,
        one_line: false,
    }
}

impl Kind {
    fn schema(&self) -> Value {
        match self {
            Self::Text => json!({ "type": "string" }),
            Self::Short { max, .. } => {
                json!({ "type": "string", "minLength": 1, "maxLength": max })
            }
            Self::Int { min, max } => {
                let mut out = json!({ "type": "integer" });
                if *min != i64::MIN {
                    out["minimum"] = json!(min);
                }
                if let Some(max) = max {
                    out["maximum"] = json!(max);
                }
                out
            }
            Self::Bool => json!({ "type": "boolean" }),
            Self::OneOf(values) => json!({ "type": "string", "enum": values }),
            Self::TextOrNumber => json!({ "anyOf": [{ "type": "string" }, { "type": "number" }] }),
            Self::List { of, min, max } => {
                let mut out = json!({ "type": "array", "items": of.schema() });
                if *min > 0 {
                    out["minItems"] = json!(min);
                }
                if let Some(max) = max {
                    out["maxItems"] = json!(max);
                }
                out
            }
            Self::Object(fields) => object_schema(fields),
        }
    }

    /// `value` as the tool takes it, or what is wrong with it.
    fn checked(&self, value: &Value) -> Result<Value, String> {
        match (self, value) {
            (Self::Text, Value::String(_))
            | (Self::Bool, Value::Bool(_))
            | (Self::TextOrNumber, Value::String(_) | Value::Number(_)) => Ok(value.clone()),
            (Self::Short { max, one_line }, Value::String(text)) => {
                let text = text.trim();
                if text.is_empty() || text.chars().count() > *max {
                    Err(format!("give text of 1 to {max} characters"))
                } else if *one_line && text.contains(['\r', '\n']) {
                    Err("one line".into())
                } else {
                    Ok(json!(text))
                }
            }
            (Self::Int { min, max }, Value::Number(_) | Value::String(_)) => {
                let number = value
                    .as_i64()
                    .or_else(|| value.as_str().and_then(|s| s.trim().parse().ok()));
                match number {
                    Some(n) if n >= *min && max.is_none_or(|max| n <= max) => Ok(json!(n)),
                    _ => Err(match max {
                        Some(max) => format!("give a whole number from {min} to {max}"),
                        None => format!("give a whole number of {min} or more"),
                    }),
                }
            }
            (Self::OneOf(values), Value::String(text)) if values.contains(&text.as_str()) => {
                Ok(value.clone())
            }
            (Self::OneOf(values), _) => Err(format!("give one of {}", values.join(", "))),
            (Self::List { of, min, max }, Value::Array(items)) => {
                if items.len() < *min || max.is_some_and(|max| items.len() > max) {
                    return Err(match max {
                        Some(max) => format!("give {min} to {max} items"),
                        None => format!("give at least {min} items"),
                    });
                }
                items
                    .iter()
                    .map(|item| of.checked(item))
                    .collect::<Result<Vec<_>, _>>()
                    .map(Value::Array)
            }
            (Self::Object(fields), Value::Object(map)) => {
                checked_object(fields, map).map(Value::Object)
            }
            (Self::Text | Self::Short { .. }, _) => Err("give text".into()),
            (Self::Int { .. }, _) => Err("give a whole number".into()),
            (Self::Bool, _) => Err("give true or false".into()),
            (Self::TextOrNumber, _) => Err("give text or a number".into()),
            (Self::List { .. }, _) => Err("give a list".into()),
            (Self::Object(_), _) => Err("give an object".into()),
        }
    }
}

fn object_schema(fields: &[Field]) -> Value {
    let properties: Map<String, Value> = fields
        .iter()
        .map(|f| (f.name.to_owned(), f.kind.schema()))
        .collect();
    let required: Vec<&str> = fields
        .iter()
        .filter(|f| f.required)
        .map(|f| f.name)
        .collect();
    json!({ "type": "object", "properties": properties, "required": required })
}

/// The fields a tool knows, checked; what it doesn't know is left out, as zod's objects leave it.
fn checked_object(
    fields: &[Field],
    input: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    let mut wrong = Vec::new();
    for field in fields {
        match input.get(field.name).filter(|v| !v.is_null()) {
            Some(value) => match field.kind.checked(value) {
                Ok(value) => {
                    out.insert(field.name.to_owned(), value);
                }
                Err(why) => wrong.push(format!("{}: {why}", field.name)),
            },
            None if field.required => wrong.push(format!("{}: required", field.name)),
            None => {}
        }
    }
    if wrong.is_empty() {
        Ok(out)
    } else {
        Err(wrong.join("; "))
    }
}

impl ToolSpec {
    /// The input's JSON Schema, as a model's request lists it.
    pub fn parameters(&self) -> Value {
        object_schema(&self.fields)
    }

    /// The tool as a request to the model carries it.
    pub fn tool(&self) -> crate::Tool {
        crate::Tool {
            name: self.name.to_owned(),
            description: self.description.clone(),
            parameters: self.parameters(),
        }
    }

    /// A tool's input checked against its fields; the error says what is wrong, in words a model can act on.
    pub fn checked_input(&self, input: &Value) -> Result<Value, String> {
        let empty = Map::new();
        let map = match input {
            Value::Object(map) => map,
            Value::Null => &empty,
            _ => return Err(format!("Invalid input for {}: give an object.", self.name)),
        };
        checked_object(&self.fields, map)
            .map(Value::Object)
            .map_err(|wrong| format!("Invalid input for {}: {wrong}", self.name))
    }
}

/// What one `read_file` call returns unless it asks for less or more; a longer file is read on with offset.
pub const MAX_READ: usize = 20_000;
pub const MAX_READ_LIMIT: usize = 60_000;
/// A plan the user approves: its steps, each short enough for a line of the plan strip.
pub const MAX_PLAN_STEPS: usize = 12;
pub const MAX_PLAN_STEP: usize = 300;
/// One line of the project's memory.
pub const MAX_MEMORY_CHARS: usize = 300;
pub const RATINGS: [&str; 5] = [
    "supported",
    "partly",
    "unsupported",
    "needs-source",
    "not-checkable",
];
pub const ENGINES: [&str; 6] = [
    "auto", "pdflatex", "xelatex", "lualatex", "latexmk", "tectonic",
];
const FIGURE: &str = "Look for labels that overlap or touch lines, text past the edge, parts too small to read and space wasted around it.";
// the document whose bibliography a tool reads, for a project with more than one
const BIB_FILE: &str = "file: the document whose bibliography to read, by its main file (such as paper.tex, which loads its own .bib); the project’s main file when left out.";

/// Offered only where there is a thread to answer in.
pub const JOB_TOOLS: [&str; 4] = ["ask_user", "propose_plan", "step_done", "suggest_memory"];
/// What a Plan turn has besides the tools that only read.
pub const PLAN_TOOLS: [&str; 2] = ["ask_user", "propose_plan"];
/// What these answer is a skill's own text, a method to follow; every other tool's answer is material to read.
pub const SKILL_TOOLS: [&str; 2] = ["load_skill", "read_skill_file"];
/// The tools whose work is another part of Spectrum's (search connections, references, skills, research, the
/// PDF renderer): offered when the host has them ([`super::ToolHost::offers`]).
pub const HOST_TOOLS: [&str; 12] = [
    "web_search",
    "read_skill_file",
    "read_source",
    "record_claim",
    "view_pdf_page",
    "preview_figure",
    "bib_entries",
    "bib_search",
    "literature_search",
    "fetch_bibtex",
    "check_references",
    "load_skill",
];

fn own(
    name: &'static str,
    description: impl Into<String>,
    fields: Vec<Field>,
    read_only: bool,
) -> ToolSpec {
    ToolSpec {
        name,
        description: description.into(),
        fields,
        read_only,
        shared: false,
    }
}

fn shared(
    name: &'static str,
    description: impl Into<String>,
    fields: Vec<Field>,
    read_only: bool,
) -> ToolSpec {
    ToolSpec {
        name,
        description: description.into(),
        fields,
        read_only,
        shared: true,
    }
}

/// The tools that are the Spectrum agent's alone: the project's files with the run's proposals over them, which
/// a local agent reads and changes with tools of its own, and the thread's plan, question and memory.
#[allow(clippy::too_many_lines, reason = "one table, a tool an entry")]
fn own_tools() -> Vec<ToolSpec> {
    let source = Kind::Object(vec![
        opt("key", Kind::Text),
        opt("doi", Kind::Text),
        opt("arxiv", Kind::Text),
        opt("path", Kind::Text),
    ]);
    vec![
        own(
            "web_search",
            "Search the web through the configured connections. Returns source links and summaries.",
            vec![req("query", Kind::Text)],
            true,
        ),
        own(
            "read_file",
            format!(
                "Read a text file of the project, with the changes you proposed. Returns {MAX_READ} characters, or limit (up to {MAX_READ_LIMIT}); a longer file ends with a note on where to read on. Start at offset (in characters) or at line."
            ),
            vec![
                req("path", Kind::Text),
                opt("offset", COUNT),
                opt("line", COUNT),
                opt("limit", COUNT),
            ],
            true,
        ),
        own(
            "list_files",
            "List the files under a folder (dir), with the ones you proposed.",
            vec![opt("dir", Kind::Text)],
            true,
        ),
        own(
            "edit_file",
            "Change a file by replacing exact text: old must be in it exactly once (copy it from read_file, with enough around it), or pass all to replace every one. The way to make a local change. Not written: the user reviews it.",
            vec![
                req("path", Kind::Text),
                req("old", Kind::Text),
                req("new", Kind::Text),
                opt("all", Kind::Bool),
            ],
            false,
        ),
        own(
            "propose_patch",
            "Propose a whole file: a new one, or a full rewrite. Not written. Refused for a file you have read only part of: read the rest, or use edit_file.",
            vec![req("path", Kind::Text), req("content", Kind::Text)],
            false,
        ),
        own(
            "apply_patch",
            "Apply a unified diff to a file as you changed it so far (edit_file is surer). Not written.",
            vec![req("patch", Kind::Text), opt("path", Kind::Text)],
            false,
        ),
        own(
            "delete_file",
            "Propose deleting a file. Not deleted: the user reviews it.",
            vec![req("path", Kind::Text)],
            false,
        ),
        own(
            "read_skill_file",
            "Read one of a skill’s files (up to 192 KB), by its path in the skill.",
            vec![req("id", Kind::Text), req("path", Kind::Text)],
            true,
        ),
        own(
            "read_source",
            "Read a paper’s full text, page by page: its open copy from arXiv or from an open-access location OpenAlex knows, or a PDF in the project; without an open copy, its abstract. Give doi, arxiv, key (a .bib entry’s) or path (a PDF in the project), and pages (\"3\" or \"3-6\"; 1 to 4 unless you say, 8 at most). The answer starts with what was read and a \"Read:\" line to copy into a note.",
            vec![
                opt("doi", Kind::Text),
                opt("arxiv", Kind::Text),
                opt("key", Kind::Text),
                opt("path", Kind::Text),
                opt("pages", Kind::TextOrNumber),
            ],
            true,
        ),
        own(
            "record_claim",
            format!(
                "Record one checked claim in the project’s claims ledger, which the user sees in Research as a table. file and line: where the claim is; claim: its words; keys: the citations it carries; rating: {}. For supported, partly and unsupported give quote, the source’s own words (six or more, copied from read_source’s text), and source ({{ key }}, {{ doi }}, {{ arxiv }} or {{ path }}), with page when you know it. Spectrum checks the claim is at that line and the quote is in the source, and finds its page; what it cannot find is refused.",
                RATINGS.join(", ")
            ),
            vec![
                req("file", Kind::Text),
                req("line", Kind::Int { min: 1, max: None }),
                req("claim", Kind::Text),
                opt(
                    "keys",
                    Kind::List {
                        of: Box::new(Kind::Text),
                        min: 0,
                        max: Some(20),
                    },
                ),
                req("rating", Kind::OneOf(&RATINGS)),
                opt("quote", Kind::Text),
                opt("source", source),
                opt("page", Kind::Int { min: 1, max: None }),
                opt("note", Kind::Text),
            ],
            false,
        ),
        // The four below are a job's alone (a thread the user can answer in). The first two end the turn: what
        // they show waits in the thread, with no model call open, and the user's next message is the answer.
        own(
            "ask_user",
            "Ask the user one question, when the request is unclear and a wrong guess would waste the work. options: up to 6 short answers to choose from. Your turn ends here: the answer is the user’s next message.",
            vec![
                req("question", short(600)),
                opt(
                    "options",
                    Kind::List {
                        of: Box::new(short(120)),
                        min: 0,
                        max: Some(6),
                    },
                ),
            ],
            false,
        ),
        own(
            "propose_plan",
            format!(
                "Show the user a plan before a larger task: up to {MAX_PLAN_STEPS} short steps in the order you would do them, each naming its file. Change nothing before it is approved. Your turn ends here: the user approves the plan, changes it or asks for another."
            ),
            vec![req(
                "steps",
                Kind::List {
                    of: Box::new(short(MAX_PLAN_STEP)),
                    min: 1,
                    max: Some(MAX_PLAN_STEPS),
                },
            )],
            false,
        ),
        own(
            "step_done",
            "Tick off a step of the approved plan, by its number, when it is finished.",
            vec![req("step", Kind::Int { min: 1, max: None })],
            false,
        ),
        own(
            "suggest_memory",
            "Suggest one short line for Spectrum to remember for this project, when the user states a lasting rule or preference (spelling, style, what never to touch). It is not kept: the user sees it as a card and adds it to the project’s memory if they want.",
            vec![req(
                "text",
                Kind::Short {
                    max: MAX_MEMORY_CHARS,
                    one_line: true,
                },
            )],
            false,
        ),
    ]
}

/// The tools both agents have.
#[allow(clippy::too_many_lines, reason = "one table, a tool an entry")]
pub fn shared_tools() -> Vec<ToolSpec> {
    let link = Kind::Object(vec![
        opt("file", Kind::Text),
        opt(
            "line",
            Kind::Int {
                min: i64::MIN,
                max: None,
            },
        ),
        opt("doc", Kind::Text),
        opt(
            "page",
            Kind::Int {
                min: i64::MIN,
                max: None,
            },
        ),
        opt("key", Kind::Text),
    ]);
    vec![
        shared(
            "compile",
            "Compile the project as you have changed it (LaTeX, Typst, or Markdown through pandoc). Returns whether it built, each error as file:line, the undefined citations and references, and the warning count. Writes nothing into the project. engine is for LaTeX only.",
            vec![
                opt("main", Kind::Text),
                opt("engine", Kind::OneOf(&ENGINES)),
            ],
            // it writes this run's build folder and log, so two never run at once
            false,
        ),
        shared(
            "view_pdf_page",
            "Look at a page of the document as it builds with your changes: compiles it and returns the page as a picture, with the compile’s errors. For a task about how the page looks: a table or equation past the margin, where a figure lands, the layout.",
            vec![req(
                "page",
                Kind::Int {
                    min: 1,
                    max: Some(9999),
                },
            )],
            false,
        ),
        shared(
            "preview_figure",
            format!(
                "Look at a figure: compiles one standalone .tex or .typ file on its own (a diagram the composer saved in diagrams/, or a figure of its own) and returns its first page as a picture, with the errors. {FIGURE} Fix what you see and look again, three times at most."
            ),
            vec![req("file", Kind::Text)],
            false,
        ),
        shared(
            "get_log",
            "The last compile’s errors as file:line, its undefined citations and references, and the end of its log.",
            vec![],
            true,
        ),
        shared(
            "project_map",
            "The main file and engine, the files it includes, the outline and labels with file and line, the bibliography files, the keys cited, and the references and citations that do not resolve. A Typst or Markdown heading’s level is its depth.",
            vec![],
            true,
        ),
        shared(
            "bib_entries",
            format!(
                "Every bibliography entry: key, type, title, authors, year, DOI and file. {BIB_FILE}"
            ),
            vec![opt("file", Kind::Text)],
            true,
        ),
        shared(
            "bib_search",
            format!(
                "Bibliography entries whose key, title, authors, DOI or year hold every word of the query. Search before adding an entry, so a work never gets a second key. {BIB_FILE}"
            ),
            vec![req("query", Kind::Text), opt("file", Kind::Text)],
            true,
        ),
        shared(
            "search_text",
            "Find text in the project’s files: file, line and the line for each match. Plain text in any case, or a regular expression with regex; wholeWord for whole words only. path: a file or folder to look in.",
            vec![
                req("query", Kind::Text),
                opt("regex", Kind::Bool),
                opt("caseSensitive", Kind::Bool),
                opt("wholeWord", Kind::Bool),
                opt("path", Kind::Text),
            ],
            true,
        ),
        shared(
            "literature_search",
            "Search scholarly databases (OpenAlex, then Semantic Scholar, then arXiv): titles, authors, years, venues, DOIs and summaries. limit: up to 10.",
            vec![
                req("query", Kind::Text),
                opt(
                    "limit",
                    Kind::Int {
                        min: 1,
                        max: Some(10),
                    },
                ),
            ],
            true,
        ),
        shared(
            "fetch_bibtex",
            "BibTeX for a DOI, an arXiv id or link, or else for a title (the title alone in id, with the first author’s surname and the year when you know them). Returns the BibTeX, how well the work found matches (exact or close) and what was found; a title with no close match is refused with the nearest works listed.",
            vec![
                req("id", Kind::Text),
                opt("author", Kind::Text),
                opt("year", Kind::TextOrNumber),
            ],
            true,
        ),
        shared(
            "check_references",
            format!(
                "Check the bibliography against the sources, by code: each entry’s DOI in Crossref or doi.org, its arXiv id in arXiv, or its title in OpenAlex, comparing title, first author and year and reading retractions. Returns the keys found as they are, and for each other entry its status (differs, not-found, retracted, unchecked), what differs, the record read and where. keys: only these entries. Slow for a long bibliography: check the keys you need. Says which document and .bib files it read. {BIB_FILE}"
            ),
            vec![
                opt(
                    "keys",
                    Kind::List {
                        of: Box::new(Kind::Text),
                        min: 0,
                        max: Some(300),
                    },
                ),
                opt("file", Kind::Text),
            ],
            true,
        ),
        shared(
            "list_todos",
            "The project’s open to-dos, with where each points and the name of the group the user put it in, if any.",
            vec![],
            true,
        ),
        shared(
            "suggest_todo",
            "Suggest a to-do. It is not added: the user sees it as a card and adds it if they want. link: { file, line } for a source line, { doc, page } for a PDF page or { key } for a reference. group: the name of the group it belongs in, one list_todos shows or a new one such as Checking, Spelling, References or Still to write.",
            vec![
                req("text", Kind::Text),
                opt("link", link),
                opt("group", Kind::Text),
            ],
            false,
        ),
        shared(
            "load_skill",
            "Load one of the project’s skills: its full instructions and the files it has.",
            vec![req("id", Kind::Text)],
            true,
        ),
    ]
}

/// Every tool the Spectrum agent has: its own, then the shared ones.
pub fn agent_tools() -> Vec<ToolSpec> {
    let mut all = own_tools();
    all.extend(shared_tools());
    all
}

#[cfg(test)]
mod tests;
