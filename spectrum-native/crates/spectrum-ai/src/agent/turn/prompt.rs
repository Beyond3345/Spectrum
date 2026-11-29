//! What a turn says to the model and shows of its steps: the instructions, the request, the tools offered.

#[allow(
    clippy::wildcard_imports,
    reason = "a part of the turn's own module, split off by size"
)]
use super::*;

pub(super) const BLIND: &str = "This model does not read images, so the picture was not sent. Tell the user that looking at pages and figures needs a model that reads images (Settings › Models), and go on from the text.";

// the skills list in the agent's instructions: one line for each (its description's first sentence), and all of
// them; load_skill answers with the whole description and the instructions
pub(super) const MAX_SKILL_LINE: usize = 110;

pub(super) const MAX_SKILL_LIST: usize = 6000;

/// A tool as this turn offers it.
pub(super) enum Offered {
    Own(ToolSpec),
    Extra(ExtraTool),
}

impl Offered {
    pub(super) fn name(&self) -> &str {
        match self {
            Self::Own(spec) => spec.name,
            Self::Extra(tool) => &tool.name,
        }
    }

    pub(super) fn read_only(&self) -> bool {
        match self {
            Self::Own(spec) => spec.read_only,
            Self::Extra(tool) => tool.read_only,
        }
    }

    pub(super) fn tool(&self) -> Tool {
        match self {
            Self::Own(spec) => spec.tool(),
            Self::Extra(t) => Tool {
                name: t.name.clone(),
                description: t.description.clone(),
                parameters: t.parameters.clone(),
            },
        }
    }
}

pub(crate) fn clip(text: String, max: usize) -> String {
    let length = text.chars().count();
    if length <= max {
        return text;
    }
    let head: String = text.chars().take(max).collect();
    format!(
        "{head}\n[The answer was {length} characters: the first {max} are shown. Ask for less at a time.]"
    )
}

pub(super) fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

pub(super) fn shown_of(show: Option<Shown>) -> Option<Shown> {
    let show = show?;
    Some(Shown {
        text: show.text.map(|t| cut(&t, MAX_SHOWN)),
        diff: show
            .diff
            .map(|(path, old, new)| (path, cut(&old, MAX_SHOWN), cut(&new, MAX_SHOWN))),
        // a small picture (a page's, a figure's), which the thread keeps with the step
        image: show
            .image
            .filter(|i| i.starts_with("data:image/png;base64,") && i.len() <= MAX_THUMB),
    })
}

/// What a call is about, for its card: the first of the input's fields that names something.
pub(super) fn about_of(input: &Value) -> Option<String> {
    let text = |name: &str| {
        input[name]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let file = text("file").map(|file| match input["line"].as_u64() {
        Some(line) if line > 0 => format!("{file}:{line}"),
        _ => file,
    });
    let found = [
        "path", "query", "id", "dir", "text", "main", "key", "doi", "arxiv",
    ]
    .iter()
    .find_map(|name| text(name));
    let page = input["page"].as_u64().map(|page| format!("page {page}"));
    found.or(file).or(page).map(|about| cut(&about, 200))
}

/// A question, a plan or a pause before the next file, as the thread's text keeps it (and a later run reads it).
pub(super) fn ask_text(ask: &Ask, ready: &[String]) -> String {
    match ask {
        Ask::Plan { steps } => {
            let lines: Vec<String> = steps
                .iter()
                .enumerate()
                .map(|(i, step)| format!("{}. {step}", i + 1))
                .collect();
            format!("Plan:\n{}", lines.join("\n"))
        }
        Ask::Next { path } => {
            let done = if ready.is_empty() {
                String::new()
            } else {
                format!("The changes to {} are ready to review. ", ready.join(", "))
            };
            format!("{done}Next: {path}.")
        }
        Ask::Question { question, options } => std::iter::once(question.clone())
            .chain(options.iter().map(|o| format!("- {o}")))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// The skills on in the project, for the agent's instructions: a line each, and it loads one when a task
/// matches.
pub(super) fn skills_list(skills: &[SkillLine]) -> String {
    if skills.is_empty() {
        return String::new();
    }
    let mut list = String::new();
    for s in skills {
        // the first sentence says what the skill is for; load_skill answers with all of it
        let ends = |(i, c): (usize, char)| {
            matches!(c, '.' | '!' | '?')
                && s.description[i + 1..]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace)
        };
        let stop = s
            .description
            .char_indices()
            .find(|pair| ends(*pair))
            .map_or(s.description.len(), |(i, _)| i + 1);
        let first = s.description[..stop]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let first = if first.chars().count() > MAX_SKILL_LINE {
            format!("{}…", cut(&first, MAX_SKILL_LINE - 1))
        } else {
            first
        };
        let line = format!("- {}: {first}\n", s.id);
        if list.len() + line.len() > MAX_SKILL_LIST {
            break;
        }
        list.push_str(&line);
    }
    format!(
        "Skills you can load with load_skill when a task matches one (read their other files with read_skill_file). Their scripts are for agents with a shell and can't run here: follow the instructions with your own tools instead.\n<skills>\n{list}</skills>"
    )
}

/// What the conversation costs to send: its text, and a picture at about what a page costs in tokens.
pub(crate) fn size_of(messages: &[Message]) -> usize {
    let part = |p: &Part| match p {
        Part::Text(text) => text.len(),
        Part::Image { .. } => IMAGE_COST,
    };
    messages
        .iter()
        .map(|m| match m {
            Message::User(parts) => parts.iter().map(part).sum(),
            Message::Assistant(a) => {
                a.text.len()
                    + a.tool_calls
                        .iter()
                        .map(|c| c.name.len() + c.arguments.to_string().len())
                        .sum::<usize>()
            }
            Message::Tool { content, .. } => content.len(),
        })
        .sum()
}

/// Past [`MAX_IMAGES`] pictures in the conversation, the oldest are taken out, a line saying one was there.
pub(crate) fn fewer_images(messages: &mut [Message]) {
    let count = |messages: &[Message]| -> usize {
        messages
            .iter()
            .map(|m| {
                if let Message::User(parts) = m {
                    parts
                        .iter()
                        .filter(|p| matches!(p, Part::Image { .. }))
                        .count()
                } else {
                    0
                }
            })
            .sum()
    };
    let mut over = count(messages).saturating_sub(MAX_IMAGES);
    for message in messages.iter_mut() {
        let Message::User(parts) = message else {
            continue;
        };
        for part in parts.iter_mut().filter(|p| matches!(p, Part::Image { .. })) {
            if over == 0 {
                return;
            }
            *part = Part::Text("[A picture shown earlier, no longer sent.]".into());
            over -= 1;
        }
    }
}

pub(super) fn data_url(media_type: &str, data: &str) -> Part {
    Part::Image {
        url: format!("data:{media_type};base64,{data}"),
    }
}

/// What the instructions say of the document's language: its name and its conventions.
pub(super) fn language_line(kind: DocKind) -> String {
    format!(
        "The document is written in {0}: write and keep its markup in {0}. {1}",
        kind.name(),
        kind.rules()
    )
}

/// The instructions of a turn, the same from turn to turn so a provider's cache keeps them.
pub(super) fn system_text(
    turn: &Turn,
    host: &dyn ToolHost,
    kind: Option<DocKind>,
    interactive: bool,
    search: bool,
) -> String {
    let language = kind.unwrap_or(DocKind::Latex);
    let skills = if turn.read_only {
        Vec::new()
    } else {
        host.skills()
    };
    let lines: Vec<String> = if turn.read_only {
        vec![
            "You are a helpful writing assistant in read-only chat mode. Answer normally; do not propose edits, patches or JSON.".into(),
            kind.map(language_line).unwrap_or_default(),
            "Use web_search when current information or a web lookup is needed.".into(),
            "Cite searched facts with clickable Markdown source links. If search fails, say so; never claim to have searched without successful tool results.".into(),
            DATA_RULE.into(),
        ]
    } else {
        let mut lines = vec![
            format!("You are a paper assistant for Spectrum, working on a {} project.", language.name()),
            language_line(language),
            if skills.iter().any(|s| s.id == language.skill()) { format!("For fixing a compile and the rest of {} in Spectrum, load the skill {}.", language.name(), language.skill()) } else { String::new() },
            "You work through tools and may call several at once: reads, searches and look-ups asked for together run together.".into(),
            "Find your way with project_map and search_text, and read with read_file (line or offset, and limit, for a long file).".into(),
            "Change a file with edit_file, which replaces exact text; use propose_patch only for a new file or a full rewrite, and delete_file to propose removing a file.".into(),
            "Nothing you do is written: the user reviews every change, so never say a change is applied.".into(),
            "If a request affects multiple files (e.g., sections + bib), inspect and update all relevant files.".into(),
            "After changing a source file, compile. If it fails, fix the first error and compile again; stop after three tries and say what is left. Say in your answer whether the document builds.".into(),
            "Files can change between your turns: read a file again before changing it in a later turn.".into(),
            "You can use literature_search and fetch_bibtex to find papers and their BibTeX; use bib_search before adding an entry.".into(),
            if search { "Use web_search for general web questions and cite its source links.".into() } else { String::new() },
            "Use suggest_todo for follow-up work the user should do; it never adds anything by itself.".into(),
        ];
        if interactive {
            lines.extend([
                "For a task that touches more than two files or rewrites a section, call propose_plan first and change nothing until the user approves it; do a smaller task straight away.".to_owned(),
                "When the request is unclear and a wrong guess would waste the work, ask with ask_user; otherwise decide, and say what you assumed.".to_owned(),
                "While you work from an approved plan, call step_done as each step is finished.".to_owned(),
                "When the user states a lasting rule or preference for this project, offer it with suggest_memory, for Spectrum to remember.".to_owned(),
            ]);
        }
        lines.push("Be concise. Provide a short summary in the final response.".into());
        lines.push(DATA_RULE.into());
        // said once: a skill picked with / brings the line with it
        if !skills.is_empty() && !turn.instructions.contains(SKILL_RULE) {
            lines.push(SKILL_RULE.into());
        }
        lines
    };
    let rules = lines
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let parts = [
        rules,
        skills_list(&skills),
        turn.instructions.clone(),
        host.project_notes(),
    ];
    parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// What the turn asks, said with the request so the instructions stay the same from turn to turn.
pub(super) fn user_input(
    turn: &Turn,
    planning: bool,
    interactive: bool,
    entries: &[PlanEntry],
    closed: &[String],
    project_text: &str,
) -> String {
    let unfinished = interactive && !planning && entries.iter().any(|e| !e.completed);
    let plan: Vec<String> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            format!(
                "{}. {}{}",
                i + 1,
                if e.completed { "[done] " } else { "" },
                e.content
            )
        })
        .collect();
    let some = |text: &Option<String>| text.clone().filter(|t| !t.is_empty());
    let parts = [
        Some(format!("Task: {}", if turn.task.is_empty() { "polish" } else { &turn.task })),
        some(&turn.active_path).map(|p| format!("Active file: {p}")),
        (!turn.prompt.is_empty()).then(|| format!("User prompt: {}", turn.prompt)),
        (!turn.skill_block.is_empty()).then(|| turn.skill_block.clone()),
        planning.then(|| "Plan is on for this request: you can only read in this turn. Find out what the task needs, then call propose_plan with the steps, or ask_user if you cannot plan without an answer. Change nothing, and do not write as if a change were made.".to_owned()),
        unfinished.then(|| format!("The approved plan, which step_done ticks:\n{}", plan.join("\n"))),
        (interactive && turn.each_file).then(|| "The user asked to review each file’s changes before the next: finish one file, and the run pauses by itself before another.".to_owned()),
        (!closed.is_empty()).then(|| format!("Your earlier proposals for {} are no longer open: the user applied or rejected them. Read a file again before you change it.", closed.join(", "))),
        (!project_text.is_empty()).then(|| format!("Project:\n{}", untrusted("project outline", project_text))),
        some(&turn.selection).map(|s| format!("Selection:\n{}", untrusted("selection", &s))),
        (turn.read_only && some(&turn.selection).is_none() && !turn.content.is_empty())
            .then(|| format!("Current file (read-only):\n{}", untrusted(turn.active_path.as_deref().filter(|p| !p.is_empty()).unwrap_or("current file"), &turn.content))),
        some(&turn.compile_log).map(|log| format!("Compile log:\n{}", untrusted("compile log", &log))),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join("\n\n")
}

/// The tools a turn has: every one whose part of Spectrum is here, and in a thread the user's MCP servers'.
pub(super) fn tools_of(turn: &Turn, host: &dyn ToolHost, interactive: bool) -> Vec<Offered> {
    let compiles = turn.toolchain.is_some();
    let has = |spec: &ToolSpec| {
        let name = spec.name;
        if turn.read_only {
            return name == "web_search" && host.offers(name);
        }
        (!HOST_TOOLS.contains(&name) || host.offers(name))
            && (interactive || !JOB_TOOLS.contains(&name))
            && (compiles
                || !matches!(
                    name,
                    "compile" | "get_log" | "view_pdf_page" | "preview_figure"
                ))
    };
    let mut mine: Vec<Offered> = agent_tools()
        .into_iter()
        .filter(has)
        .map(Offered::Own)
        .collect();
    if interactive {
        mine.extend(turn.extra_tools.iter().cloned().map(Offered::Extra));
    }
    mine
}
