//! What the transcript shows (2.8's `transcript.ts`): a thread's saved messages as items, each reply
//! with its steps and what was said between them in their order, and a turn as it happens, folded from
//! the engine's events into the same items, so nothing moves when the turn ends.

use serde_json::Value;
use spectrum_ai::agent::{AgentEvent, Ask, PlanEntry, Step, StepStatus, UsageTotal};
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::i18n::{Locale, Message as _};

use super::thread::{ChatMessage, CheckpointMark, PlanItem, StoredAsk, StoredStep};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardStatus {
    Running,
    Done,
    Failed,
}

/// What a tool card opens to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CardBody {
    pub text: Option<String>,
    /// (path, old, new)
    pub diff: Option<(String, String, String)>,
    /// A page or figure the agent looked at, as a `data:` URL.
    pub image: Option<String>,
}

/// One tool call as its card shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// "read", "edit", "delete", "search", "execute", "fetch" or "other": its icon.
    pub kind: &'static str,
    pub title: String,
    pub status: CardStatus,
    pub ms: Option<u64>,
    pub body: CardBody,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    User {
        text: String,
        pictures: Vec<String>,
    },
    Assistant(String),
    /// The model's reasoning, folded.
    Thought(String),
    Tool(Card),
    /// A to-do the agent suggests, with Add.
    Todo(Value),
    /// A plan waiting for approval.
    Plan(Vec<String>),
    /// A question (with its choices) or "Go on to …?", waiting for an answer.
    Question(StoredAsk),
    /// A line the agent suggests to remember, with Add.
    Instruction(String),
    Notice {
        text: String,
        error: bool,
    },
    /// A "Before AI changes" checkpoint, with Restore.
    Checkpoint(CheckpointMark),
}

/// Each tool as a card says it: its kind, its title alone (`None`: the tool's own name), and with what it
/// was about.
fn step_words(tool: &str) -> (&'static str, Option<T>, Option<T>) {
    match tool {
        "read_file" => ("read", Some(T::StepReadFile), Some(T::StepRead)),
        "list_files" => ("search", Some(T::StepListFiles), Some(T::StepListFilesIn)),
        "edit_file" => ("edit", Some(T::StepEditFile), Some(T::StepEdit)),
        "propose_patch" | "apply_patch" => (
            "edit",
            Some(T::StepProposeChange),
            Some(T::StepProposeChangeTo),
        ),
        "delete_file" => (
            "delete",
            Some(T::StepProposeDeleteFile),
            Some(T::StepProposeDelete),
        ),
        "compile" => ("execute", Some(T::StepCompile), None),
        "get_log" | "get_compile_log" => ("read", Some(T::StepReadLog), None),
        "search_text" => (
            "search",
            Some(T::StepSearchProject),
            Some(T::StepSearchProjectFor),
        ),
        "project_map" => ("read", Some(T::StepProjectMap), None),
        "bib_entries" => ("read", Some(T::StepBibEntries), None),
        "bib_search" => ("search", Some(T::StepSearchBib), Some(T::StepSearchBibFor)),
        "web_search" => ("search", Some(T::StepSearchWeb), Some(T::StepSearchWebFor)),
        "literature_search" => (
            "search",
            Some(T::StepSearchLiterature),
            Some(T::StepSearchLiteratureFor),
        ),
        "fetch_bibtex" => ("fetch", Some(T::StepGetBibtex), Some(T::StepGetBibtexFor)),
        "check_references" => ("search", Some(T::StepCheckReferences), None),
        "read_source" => ("read", Some(T::StepReadPaper), Some(T::StepRead)),
        "record_claim" => (
            "other",
            Some(T::StepRecordClaim),
            Some(T::StepRecordClaimAt),
        ),
        "load_skill" => ("read", Some(T::StepLoadSkill), Some(T::StepLoadSkillNamed)),
        "read_skill_file" => (
            "read",
            Some(T::StepReadSkillFile),
            Some(T::StepReadSkillFileNamed),
        ),
        "list_todos" => ("read", Some(T::StepListTodos), None),
        "suggest_todo" => (
            "other",
            Some(T::StepSuggestTodo),
            Some(T::StepSuggestTodoNamed),
        ),
        "view_pdf_page" => ("read", Some(T::StepLookAtPage), Some(T::StepLookAt)),
        "preview_figure" => ("read", Some(T::StepLookAtFigure), Some(T::StepLookAt)),
        _ => ("other", None, None),
    }
}

/// Steps the plan strip or the card under them already shows: no card unless one failed; nor a change
/// held back by the pause before the next file.
fn quiet(tool: &str, ok: bool, paused: bool) -> bool {
    paused
        || (ok
            && matches!(
                tool,
                "ask_user" | "propose_plan" | "step_done" | "suggest_memory"
            ))
}

fn card(
    tool: &str,
    about: Option<&str>,
    status: CardStatus,
    ms: Option<u64>,
    body: CardBody,
    locale: Locale,
) -> Card {
    let (kind, alone, with) = step_words(tool);
    let built = (tool == "compile" && status == CardStatus::Done)
        .then(|| body.text.as_deref().and_then(|t| t.lines().next()))
        .flatten()
        .filter(|l| !l.is_empty());
    let title = match (built, with, about) {
        (Some(line), _, _) => T::StepCompiled.fill(locale, &[("line", &line)]),
        (None, Some(with), Some(about)) if !about.is_empty() => {
            with.fill(locale, &[("about", &about)])
        }
        _ => alone.map_or_else(|| tool.to_owned(), |t| t.text(locale).to_owned()),
    };
    Card {
        kind,
        title,
        status,
        ms,
        body,
    }
}

fn stored_body(show: Option<&Value>) -> CardBody {
    let Some(show) = show else {
        return CardBody::default();
    };
    let text = |v: &Value| v.as_str().map(str::to_owned);
    CardBody {
        text: show.get("text").and_then(text),
        diff: show.get("diff").and_then(Value::as_array).and_then(|d| {
            Some((
                text(d.first()?)?,
                text(d.get(1)?).unwrap_or_default(),
                text(d.get(2)?)?,
            ))
        }),
        image: show.get("image").and_then(text),
    }
}

fn stored_card(step: &StoredStep, locale: Locale) -> Card {
    card(
        &step.tool,
        step.about.as_deref(),
        if step.ok {
            CardStatus::Done
        } else {
            CardStatus::Failed
        },
        step.ms,
        stored_body(step.show.as_ref()),
        locale,
    )
}

/// A thread's messages as the transcript's items: each reply with its steps and what was said between
/// them, in their order.
pub fn thread_items(messages: &[ChatMessage], locale: Locale) -> Vec<Item> {
    let mut items = Vec::new();
    let last = messages.len().saturating_sub(1);
    for (i, m) in messages.iter().enumerate() {
        let meta = m.meta();
        let said = |items: &mut Vec<Item>, j: usize, end: bool| {
            for s in meta
                .says
                .iter()
                .filter(|s| if end { s.before >= j } else { s.before == j })
            {
                items.push(if s.user {
                    Item::User {
                        text: s.text.clone(),
                        pictures: Vec::new(),
                    }
                } else {
                    Item::Assistant(s.text.clone())
                });
            }
        };
        for (j, step) in meta.steps.iter().enumerate() {
            said(&mut items, j, false);
            if !quiet(&step.tool, step.ok, step.paused) {
                items.push(Item::Tool(stored_card(step, locale)));
            }
        }
        said(&mut items, meta.steps.len(), true);
        // a question or a plan waits while it is the thread's last word; after that it reads as text
        let ask = meta.ask.clone().filter(|a| !a.dismissed() && i == last);
        items.push(if m.user() {
            Item::User {
                text: m.content.clone(),
                pictures: meta.pictures.clone(),
            }
        } else if meta.error {
            Item::Notice {
                text: m.content.clone(),
                error: meta.resume.as_deref() != Some("stopped"),
            }
        } else {
            match ask {
                Some(StoredAsk::Plan { steps, .. }) => Item::Plan(steps),
                Some(ask) => Item::Question(ask),
                None => Item::Assistant(m.content.clone()),
            }
        });
        if !m.user() && meta.resume.as_deref() == Some("stopped") && !meta.error && i < last {
            items.push(Item::Notice {
                text: T::YouStoppedHere.text(locale).to_owned(),
                error: false,
            });
        }
        items.extend(meta.todos.iter().cloned().map(Item::Todo));
        items.extend(meta.instructions.iter().cloned().map(Item::Instruction));
        items.extend(meta.checkpoints.iter().cloned().map(Item::Checkpoint));
    }
    items
}

/// What the page says while the agent waits to try a busy provider again.
pub fn retry_line(attempt: u32, of: u32, wait_ms: u64, locale: Locale) -> String {
    if wait_ms >= 500 {
        T::RetryIn.fill(
            locale,
            &[
                ("s", &wait_ms.div_ceil(1000)),
                ("attempt", &attempt),
                ("of", &of),
            ],
        )
    } else {
        T::RetryNow.fill(locale, &[("attempt", &attempt), ("of", &of)])
    }
}

/// A turn as it happens: the same items a finished turn has, the line to show in place of "Working…",
/// the tokens so far and the approved plan once a step is ticked.
#[derive(Debug, Default, Clone)]
pub struct LiveRun {
    pub items: Vec<Item>,
    pub waiting: String,
    pub usage: Option<UsageTotal>,
    pub model: String,
    pub plan: Option<Vec<PlanItem>>,
    /// The language its cards and lines are in.
    pub locale: Locale,
    /// Each running step's place in `items`, by the engine's id.
    calls: Vec<(String, usize)>,
}

fn live_body(step: &Step) -> CardBody {
    step.show
        .as_ref()
        .map_or_else(CardBody::default, |s| CardBody {
            text: s.text.clone(),
            diff: s.diff.clone(),
            image: s.image.clone(),
        })
}

pub fn plan_items(entries: &[PlanEntry]) -> Vec<PlanItem> {
    entries
        .iter()
        .map(|e| PlanItem {
            content: e.content.clone(),
            status: if e.completed { "completed" } else { "pending" }.into(),
        })
        .collect()
}

impl LiveRun {
    pub fn new(locale: Locale) -> Self {
        Self {
            locale,
            ..Self::default()
        }
    }

    pub fn add(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::Usage { total, model, .. } => {
                self.usage = Some(total);
                self.model = model;
                return;
            }
            AgentEvent::Plan { entries } => {
                self.plan = Some(plan_items(&entries));
                return;
            }
            AgentEvent::Retry {
                attempt,
                of,
                wait_ms,
            } => {
                // the words of the try given up go: the next try says them again
                if matches!(self.items.last(), Some(Item::Assistant(_))) {
                    self.items.pop();
                }
                self.waiting = retry_line(attempt, of, wait_ms, self.locale);
                return;
            }
            AgentEvent::Text(text) => match self.items.last_mut() {
                Some(Item::Assistant(said)) => said.push_str(&text),
                _ => self.items.push(Item::Assistant(text)),
            },
            AgentEvent::Thinking(text) => match self.items.last_mut() {
                Some(Item::Thought(said)) => said.push_str(&text),
                _ => self.items.push(Item::Thought(text)),
            },
            AgentEvent::User { text, steered } => {
                if steered {
                    self.items.push(Item::User {
                        text,
                        pictures: Vec::new(),
                    });
                }
            }
            AgentEvent::Step { id, status, step } => self.step(id, status, &step),
            AgentEvent::Todo(todo) => self.items.push(Item::Todo(todo)),
            AgentEvent::Instruction { text } => self.items.push(Item::Instruction(text)),
            AgentEvent::Notice { message } => self.items.push(Item::Notice {
                text: message,
                error: false,
            }),
            // the reply's card comes with the result
            AgentEvent::Question(_) => {}
        }
        self.waiting.clear();
    }

    fn step(&mut self, id: String, status: StepStatus, step: &Step) {
        let held = self.calls.iter().position(|(c, _)| *c == id);
        if quiet(
            &step.tool,
            step.ok || status == StepStatus::Started,
            step.paused,
        ) {
            // a change that started and was then held back: its card goes
            if let Some(pos) = held {
                let (_, at) = self.calls.remove(pos);
                self.items.remove(at);
                for (_, later) in &mut self.calls {
                    if *later > at {
                        *later -= 1;
                    }
                }
            }
            return;
        }
        let status = match status {
            StepStatus::Started => CardStatus::Running,
            StepStatus::Done if step.ok => CardStatus::Done,
            _ => CardStatus::Failed,
        };
        let shown = Item::Tool(card(
            &step.tool,
            step.about.as_deref(),
            status,
            step.ms,
            live_body(step),
            self.locale,
        ));
        if let Some(pos) = held {
            self.items[self.calls[pos].1] = shown;
        } else {
            self.calls.push((id, self.items.len()));
            self.items.push(shown);
        }
    }

    /// The turn ended: no card is still running.
    pub fn end(&mut self) {
        for item in &mut self.items {
            if let Item::Tool(card) = item
                && card.status == CardStatus::Running
            {
                card.status = CardStatus::Failed;
            }
        }
    }
}

/// The engine's ask as a thread keeps it.
pub fn stored_ask(ask: &Ask) -> StoredAsk {
    match ask.clone() {
        Ask::Question { question, options } => StoredAsk::Question {
            question,
            options,
            dismissed: false,
        },
        Ask::Plan { steps } => StoredAsk::Plan {
            steps,
            dismissed: false,
        },
        Ask::Next { path } => StoredAsk::Next {
            path,
            dismissed: false,
        },
    }
}

/// What the user chose on a question's card, as their next message; `None` when there's nothing to send.
pub fn ask_answer(ask: &StoredAsk, answer: &str) -> Option<String> {
    match ask {
        StoredAsk::Next { path, .. } => Some(format!("Go on with {path}.")),
        _ => Some(answer.trim().to_owned()).filter(|a| !a.is_empty()),
    }
}

#[cfg(test)]
mod tests;
