//! The Local agents tab (2.8's `LocalAgentTab.tsx`, session 6f): a row of the agents set up on this computer,
//! a session with the one picked in an isolated copy of the project, its messages, thoughts and tool calls as
//! the Spectrum agent's are drawn, its questions answered here, its own model and effort menus, Stop and New
//! session; the changes it made applied through the workspace (a "Before AI changes" checkpoint first).

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, FontWeight, IntoElement, ParentElement,
    ScrollHandle, SharedString, Styled, Task, Window, div, prelude::*, px,
};
use serde_json::{Value, json};
use spectrum_ai::acp::{AcpEvent, Persona};
use spectrum_ai::agents::{
    AgentEntry, Control, LocalSession, Places, Platform, Prompt, Start, TurnEnd, policy,
    shown_agents,
};
use spectrum_ai::workspace::{Change, Mode};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme};
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::i18n::{Locale, Message as _};
use spectrum_ui::{IconName, SpectrumIcon, icon, pick_menu, tip, tr, tr_fill};

use super::panel::{AgentPanel, AgentPanelEvent};
use super::transcript::{Card, CardBody, CardStatus, Item};
use super::view::{Tone, button, card_box, muted};
use crate::settings::agents::{agent_mark, agent_slot, local_agents, unconfined_notice};

/// Local items' indices start here, so a thought opened in one tab isn't opened in the other.
pub(super) const OFFSET: usize = 100_000;

pub(super) type Shared = Arc<tokio::sync::Mutex<LocalSession>>;

/// How long an agent waits connected between turns before it is stopped (2.8's `IDLE`); its next turn starts
/// it again, going on with the same session where it can (AG34).
const IDLE: std::time::Duration = std::time::Duration::from_mins(5);

/// How long an agent told to stop has to end its turn itself, once its session is left.
const STOP_GRACE: std::time::Duration = std::time::Duration::from_secs(5);

/// Something the agent waits on: a permission, a plan, a form, or a host it was refused.
#[derive(Debug, Clone)]
pub(super) struct Waiting {
    pub id: String,
    pub kind: &'static str,
    pub params: Value,
}

#[derive(Default)]
pub(super) struct LocalState {
    pub agents: Option<Vec<AgentEntry>>,
    pub picked: Option<&'static str>,
    session: Option<Shared>,
    pub(super) session_agent: Option<&'static str>,
    control: Option<Control>,
    pub items: Vec<Item>,
    tools: HashMap<String, usize>,
    plan_at: Option<usize>,
    pub waiting: Vec<Waiting>,
    /// The agent's menus: `{ configOptions, modes }`.
    pub menus: Value,
    /// Choices made before a session started, applied as it opens (AG43).
    preset: BTreeMap<String, String>,
    /// "Starting…", "Working…".
    pub busy: Option<&'static str>,
    pub changes: Vec<Change>,
    /// The inputs of the forms that wait.
    pub(super) forms: super::local_form::Forms,
    /// The changes under review, hunk by hunk, and whether this review wrote anything yet.
    pub(super) review: Option<Vec<super::local_review::LocalFile>>,
    pub(super) review_written: bool,
    /// Applies the workspace hasn't answered yet, oldest first: the files each settles whole once written,
    /// with the project's file as it then is.
    pub(super) applying: std::collections::VecDeque<Vec<(String, Option<Vec<u8>>)>>,
    /// Applies this project's sessions left unfinished (AG32).
    pub(super) leftovers: Vec<super::local_recover::Leftover>,
    /// The hunk J and K move between in that review: (file, hunk) (AX3).
    pub(super) review_cursor: (usize, usize),
    /// The tab's list, and whether it has yet to show that hunk.
    pub(super) scroll: ScrollHandle,
    pub(super) reveal: Rc<Cell<bool>>,
    /// The keep-alive: stops the agent after [`IDLE`] without a turn.
    idle: Option<Task<()>>,
    /// This project's past sessions (AG31), this one's start, and a reopened session's transcript.
    pub(super) sessions: Vec<super::local_history::History>,
    pub(super) created_at: Option<String>,
    pub(super) earlier: Vec<super::local_history::Said>,
    /// Direct (AG33): the agent edits the project itself, a checkpoint saved before each task; else Isolated.
    pub(super) direct: bool,
    /// Use from another agent's card (AG39).
    pub(super) outside: super::outside::OutsideState,
    /// Where to look instead of this computer (snapshots).
    places: Option<Places>,
    load: Option<Task<()>>,
    events: Option<Task<()>>,
    turn: Option<Task<()>>,
}

/// ACP's tool kinds as a card's icon.
fn kind_of(kind: &str) -> &'static str {
    match kind {
        "read" => "read",
        "edit" | "move" => "edit",
        "delete" => "delete",
        "search" => "search",
        "execute" => "execute",
        "fetch" => "fetch",
        _ => "other",
    }
}

fn status_of(status: &str) -> CardStatus {
    match status {
        "completed" => CardStatus::Done,
        "failed" => CardStatus::Failed,
        _ => CardStatus::Running,
    }
}

fn plan_text(entries: &[Value]) -> String {
    let lines: Vec<String> = entries
        .iter()
        .map(|e| {
            let done = if e["status"] == "completed" { "x" } else { " " };
            format!("- [{done}] {}", e["content"].as_str().unwrap_or_default())
        })
        .collect();
    format!("**Plan**\n{}", lines.join("\n"))
}

impl LocalState {
    /// Folds one of the agent's events into the transcript, as it comes.
    pub(super) fn fold(&mut self, event: AcpEvent, locale: Locale) {
        match event {
            AcpEvent::Update(u) => self.update(&u, locale),
            AcpEvent::Request {
                request_id,
                kind,
                params,
            } => self.waiting.push(Waiting {
                id: request_id,
                kind,
                params,
            }),
            AcpEvent::Answered { request_id } => self.waiting.retain(|w| w.id != request_id),
            AcpEvent::Terminal { command, args, .. } => self.items.push(Item::Notice {
                text: T::LocalRan.fill(
                    locale,
                    &[(
                        "command",
                        &std::iter::once(command)
                            .chain(args)
                            .collect::<Vec<_>>()
                            .join(" "),
                    )],
                ),
                error: false,
            }),
            AcpEvent::Notice(n) => {
                if let Some(host) = n["refusedHost"].as_str() {
                    let id = format!("host:{host}");
                    if !self.waiting.iter().any(|w| w.id == id) {
                        self.waiting.push(Waiting {
                            id,
                            kind: "host",
                            params: json!({ "host": host }),
                        });
                    }
                } else if let Some(text) = n["message"].as_str() {
                    self.items.push(Item::Notice {
                        text: spectrum_ai::agents::words::shown(text, locale),
                        error: false,
                    });
                }
            }
            AcpEvent::Usage(_) => {}
        }
    }

    fn update(&mut self, u: &Value, locale: Locale) {
        let text = u["content"]["text"].as_str().unwrap_or_default();
        match u["sessionUpdate"].as_str().unwrap_or_default() {
            "agent_message_chunk" => {
                let last = self.items.len().checked_sub(1);
                match self.items.last_mut() {
                    // never into the plan, which is drawn as a message
                    Some(Item::Assistant(said)) if last != self.plan_at => said.push_str(text),
                    _ => self.items.push(Item::Assistant(text.to_owned())),
                }
            }
            "agent_thought_chunk" => match self.items.last_mut() {
                Some(Item::Thought(said)) => said.push_str(text),
                _ => self.items.push(Item::Thought(text.to_owned())),
            },
            "tool_call" => {
                let id = u["toolCallId"].as_str().unwrap_or_default().to_owned();
                self.tools.insert(id, self.items.len());
                self.items.push(Item::Tool(Card {
                    kind: kind_of(u["kind"].as_str().unwrap_or_default()),
                    title: u["title"]
                        .as_str()
                        .unwrap_or(T::ATool.text(locale))
                        .to_owned(),
                    status: status_of(u["status"].as_str().unwrap_or_default()),
                    ms: None,
                    body: CardBody::default(),
                }));
            }
            "tool_call_update" => {
                let at = u["toolCallId"]
                    .as_str()
                    .and_then(|id| self.tools.get(id))
                    .copied();
                if let Some(Some(Item::Tool(card))) = at.map(|ix| self.items.get_mut(ix)) {
                    if let Some(status) = u["status"].as_str() {
                        card.status = status_of(status);
                    }
                    if let Some(title) = u["title"].as_str() {
                        title.clone_into(&mut card.title);
                    }
                }
            }
            "plan" => {
                let plan = Item::Assistant(plan_text(
                    u["entries"].as_array().map_or(&[][..], Vec::as_slice),
                ));
                if let Some(ix) = self.plan_at.filter(|ix| *ix < self.items.len()) {
                    self.items[ix] = plan;
                } else {
                    self.plan_at = Some(self.items.len());
                    self.items.push(plan);
                }
            }
            _ => {}
        }
    }

    /// A turn's end: its words where it didn't end well, and the changes to apply.
    fn ended(&mut self, end: TurnEnd) {
        use spectrum_ai::agents::Outcome;
        let failed = !matches!(end.outcome, Outcome::Completed(None));
        if let Some(words) = end.words.filter(|_| failed) {
            let error = matches!(end.outcome, Outcome::Failed(_) | Outcome::SignIn);
            self.items.push(Item::Notice { text: words, error });
        }
        self.changes = end.changes;
        self.plan_at = None;
        self.tools.clear();
    }

    /// The menus as they show before a session: the agent's last, with the choices made since.
    fn shown_menus(&self) -> Value {
        let mut menus = self.menus.clone();
        if let Some(all) = menus["configOptions"].as_array_mut() {
            for o in all {
                if let Some(v) = o["id"].as_str().and_then(|id| self.preset.get(id)) {
                    o["currentValue"] = json!(v);
                }
            }
        }
        if let Some(mode) = self.preset.get("__mode") {
            menus["modes"]["currentModeId"] = json!(mode);
        }
        menus
    }
}

/// A select option's choices, flattened out of their groups: (value, name).
fn choices(option: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for o in option["options"].as_array().into_iter().flatten() {
        if let Some(group) = o["options"].as_array() {
            out.extend(group.iter().map(pair));
        } else {
            out.push(pair(o));
        }
    }
    out
}

fn pair(c: &Value) -> (String, String) {
    let value = c["value"]
        .as_str()
        .or_else(|| c["id"].as_str())
        .unwrap_or_default()
        .to_owned();
    let name = c["name"]
        .as_str()
        .map_or_else(|| value.clone(), str::to_owned);
    (value, name)
}

/// What a session starts with, gathered on the UI thread.
struct StartWith {
    agents: spectrum_ai::agents::LocalAgents,
    id: &'static str,
    link: Option<crate::instructions::ProjectLink>,
    root: std::path::PathBuf,
    paths: Option<spectrum_core::AppPaths>,
    persona: Option<Persona>,
    preset: BTreeMap<String, String>,
    direct: bool,
}

/// Starts a session on Tokio: the project's active skills, its instruction files the user hasn't allowed
/// left out of the copy (6g's `Instructions::withheld`), a run folder of its own.
async fn start_session(w: StartWith) -> Result<LocalSession, String> {
    crate::runtime::spawn_tokio(async move {
        let skills = w
            .paths
            .as_ref()
            .and_then(|p| {
                crate::instructions::skill_store(p)
                    .active(Some(&w.root))
                    .ok()
            })
            .unwrap_or_default();
        let instructions = w.link.map(|l| l.instructions());
        let withheld: spectrum_ai::agents::session::Withheld = Arc::new(move |files| {
            instructions
                .as_ref()
                .map(|i| i.withheld(files))
                .unwrap_or_default()
        });
        let run_dir = w.agents.run_dir(&spectrum_ai::workspace::unique_id());
        w.agents
            .start(Start {
                agent_id: w.id.to_owned(),
                root: w.root,
                run_dir,
                mode: if w.direct {
                    Mode::Direct
                } else {
                    Mode::Isolated
                },
                persona: w.persona,
                preset: w.preset,
                skills,
                withheld,
            })
            .await
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r)
}

/// Stops an agent nobody will hear any more: asked to end its turn, then cut off if it hasn't.
fn end_agent(control: Control, cx: &App) {
    control.stop();
    let grace = cx.background_executor().timer(STOP_GRACE);
    cx.background_spawn(async move {
        grace.await;
        control.close();
    })
    .detach();
}

impl AgentPanel {
    pub(super) fn agents_here(&self, cx: &App) -> Option<spectrum_ai::agents::LocalAgents> {
        let paths = cx.try_global::<crate::shell::Paths>()?;
        let agents = local_agents(&paths.0);
        Some(match &self.local.places {
            Some(p) => agents.with_places(p.clone()),
            None => agents,
        })
    }

    /// Looks for the agents (in the background), keeping the one picked if it's still there.
    pub(super) fn local_load(&mut self, cx: &mut Context<Self>) {
        self.local_find_leftovers(cx);
        let Some(agents) = self.agents_here(cx) else {
            self.local.agents = Some(Vec::new());
            return;
        };
        self.local.load = Some(cx.spawn(async move |this, cx| {
            let list = cx
                .background_spawn(async move { agents.list() })
                .await
                .unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                let local = &mut this.local;
                let shown: Vec<&'static str> = shown_agents(&list, local.session_agent)
                    .iter()
                    .map(|a| a.id())
                    .collect();
                if local.picked.is_none_or(|p| !shown.contains(&p)) {
                    local.picked = shown.first().copied();
                }
                local.agents = Some(list);
                this.local_menus_from_saved();
                if this.local.sessions.is_empty() {
                    this.local_list_sessions(cx);
                }
                cx.notify();
            });
        }));
    }

    /// Shows the Local agents tab, looking in other places than this computer (snapshots' fake install trees).
    pub fn set_local_places(&mut self, places: Places, cx: &mut Context<Self>) {
        self.local.places = Some(places);
        self.tab = super::panel::Tab::Local;
        self.local_load(cx);
    }

    /// Shows a session's events without an agent (snapshots).
    pub fn show_local_events(&mut self, task: &str, events: Vec<AcpEvent>, cx: &mut Context<Self>) {
        self.local.items.push(Item::User {
            text: task.to_owned(),
            pictures: Vec::new(),
        });
        let locale = spectrum_ui::locale(cx);
        for e in events {
            self.local.fold(e, locale);
        }
        cx.notify();
    }

    pub(super) fn local_session(&self) -> Option<Shared> {
        self.local.session.clone()
    }

    /// Between turns: the agent stays connected for [`IDLE`], then is stopped; the session stays.
    fn local_keep_alive(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.local.session.clone() else {
            return;
        };
        self.local.idle = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(IDLE).await;
            let rest = this
                .update(cx, |this, _| this.local.busy.is_none())
                .unwrap_or(false);
            if rest {
                let _ = crate::runtime::spawn_tokio(async move {
                    let mut s = session.lock().await;
                    if s.is_connected() {
                        s.stop();
                    }
                })
                .await;
            }
        }));
    }

    /// Whether this platform offers Direct (AG53: not on Windows); the snapshots' places say which platform.
    fn local_offers_direct(&self) -> bool {
        let platform = self
            .local
            .places
            .as_ref()
            .map_or(Platform::current(), Places::platform);
        policy(platform).direct
    }

    /// Isolated or Direct: chips before a session, then said; where Direct isn't offered (Windows), Isolated
    /// alone, its tooltip saying why, or "Works on a copy" for an agent that isn't sandboxed there.
    fn local_mode(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let offers_direct = self.local_offers_direct();
        let direct = self.local.direct && offers_direct;
        let unconfined = self.picked_entry().is_some_and(|e| e.unconfined);
        let mode = match (direct, unconfined) {
            (true, _) => T::Direct,
            (false, true) => T::WorksOnCopy,
            (false, false) => T::Isolated,
        };
        if self.local.session.is_some() || !offers_direct {
            return vec![
                div()
                    .id("agent-local-mode")
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .when(!offers_direct, |d| d.tooltip(tip(tr(cx, T::WindowsLimits))))
                    .child(tr(cx, mode))
                    .into_any_element(),
            ];
        }
        let tip_text = tr(cx, T::LocalModeTip);
        [
            ("agent-local-isolated", tr(cx, T::Isolated), false),
            ("agent-local-direct", tr(cx, T::Direct), true),
        ]
        .into_iter()
        .map(|(id, label, on)| {
            super::composer::chip(id, direct == on, theme)
                .tooltip(tip(tip_text))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.local.direct = on;
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect()
    }

    fn picked_entry(&self) -> Option<&AgentEntry> {
        let id = self.local.picked?;
        self.local.agents.as_ref()?.iter().find(|a| a.id() == id)
    }

    /// Before a session, the menus the agent showed at its last Test.
    fn local_menus_from_saved(&mut self) {
        if self.local.session.is_none() {
            self.local.menus = self
                .picked_entry()
                .and_then(|e| e.options.clone())
                .unwrap_or(Value::Null);
        }
    }

    /// Runs `leave`, which ends the session, at once when nothing goes with it; else after a yes: a turn that
    /// runs, or changes in the agent's own copy nobody has settled (Direct's are in the project already).
    pub(super) fn local_leaving(
        &mut self,
        leave: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let local = &self.local;
        let unsettled = !local.changes.is_empty() && !local.direct;
        if local.session_agent.is_none() || !(unsettled || local.busy.is_some()) {
            leave(self, cx);
            return;
        }
        let this = cx.entity().downgrade();
        let [title, body, end] =
            [T::EndSessionTitle, T::EndSessionBody, T::EndSession].map(|k| tr(cx, k).into());
        spectrum_ui::confirm(window, cx, title, body, end, move |_, cx| {
            let _ = this.update(cx, &leave);
        });
    }

    fn local_pick(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if (self.local.session.is_some() || self.local.turn.is_some())
            && self.local.picked != Some(id)
        {
            self.local_new_session(cx);
        }
        self.local.picked = Some(id);
        self.local.preset.clear();
        self.local_menus_from_saved();
        cx.notify();
    }

    /// Ends the session: the next message starts a new one.
    pub(super) fn local_new_session(&mut self, cx: &mut Context<Self>) {
        if let Some(control) = self.local.control.take() {
            end_agent(control, cx);
        }
        // the session ends its agent when dropped, once a turn running lets go of it
        drop(self.local.session.take());
        let keep = (
            self.local.agents.take(),
            self.local.picked,
            self.local.places.take(),
            std::mem::take(&mut self.local.sessions),
            self.local.direct,
        );
        self.local = LocalState::default();
        (
            self.local.agents,
            self.local.picked,
            self.local.places,
            self.local.sessions,
            self.local.direct,
        ) = keep;
        self.local_menus_from_saved();
        cx.notify();
    }

    pub(super) fn local_stop(&mut self, cx: &mut Context<Self>) {
        if let Some(control) = &self.local.control {
            control.stop();
            self.local.busy = Some(tr(cx, T::Stopping));
            cx.notify();
        } else if self.local.busy.take().is_some() {
            // still starting: nobody waits for it any more, and an agent nobody holds ends once it has started
            self.local.turn = None;
            self.local.items.push(Item::Notice {
                text: tr(cx, T::Stopped).into(),
                error: false,
            });
            cx.emit(AgentPanelEvent::Changed);
            cx.notify();
        }
    }

    /// The project closes: the agent is stopped. Its turn, when one runs, to wait for; one whose agent is
    /// still starting ends here, and the agent with it.
    pub(super) fn local_leave(&mut self, cx: &mut Context<Self>) -> Vec<Task<()>> {
        let turn = self.local.turn.take();
        let Some(control) = self.local.control.take() else {
            return Vec::new();
        };
        if self.local.busy.is_none() {
            return Vec::new();
        }
        end_agent(control, cx);
        turn.into_iter().collect()
    }

    /// The turn's request: the task, the context the chips say, the chat's persona (AG45).
    fn local_prompt(&mut self, task: String, cx: &App) -> Prompt {
        let ctx = self.context_now(cx);
        let chips = self.chips;
        let context = spectrum_ai::acp::Context {
            active_path: ctx.active_path.filter(|_| chips.file),
            selection: ctx.selection.map(|(s, _)| s).filter(|_| chips.selection),
            log: Some(ctx.compile_log).filter(|l| chips.log && !l.trim().is_empty()),
            skill: self.told.skill.take(),
            ..spectrum_ai::acp::Context::default()
        };
        let persona = self.told.persona.as_ref().map(|p| Persona {
            name: p.name.clone(),
            prompt: p.prompt.clone(),
        });
        Prompt {
            task,
            context,
            persona,
            earlier: None,
        }
    }

    /// Sends the message box's text to the picked agent, starting a session first when there is none.
    #[allow(clippy::too_many_lines)]
    pub(super) fn local_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let task = self.input.read(cx).value().trim().to_owned();
        if task.is_empty() || self.local.busy.is_some() {
            return;
        }
        let Some(id) = self.local.picked else {
            return;
        };
        let Some(agents) = self.agents_here(cx) else {
            return;
        };
        self.input
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        self.local.idle = None;
        self.local.items.push(Item::User {
            text: task.clone(),
            pictures: Vec::new(),
        });
        self.local.changes.clear();
        self.local.review = None;
        let mut prompt = self.local_prompt(task, cx);
        let persona = prompt.persona.clone();
        let existing = self.local.session.clone();
        // a reopened session: the agent starts again, told what was said
        if existing.is_none() && !self.local.earlier.is_empty() {
            prompt.task = format!(
                "Earlier in this session:\n\n{}\n\nNow: {}",
                super::local_history::earlier(&self.local.earlier),
                prompt.task
            );
        }
        let start = existing.is_none().then(|| {
            let link = self.told.project.as_ref().and_then(|f| f(cx));
            let root = self.root.clone();
            let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
            (link, root, paths)
        });
        // kept until the session has them, for a start that is stopped or fails
        let preset = self.local.preset.clone();
        let direct = self.local.direct;
        self.local.busy = Some(tr(
            cx,
            if existing.is_some() {
                T::Working
            } else {
                T::Starting
            },
        ));
        cx.emit(AgentPanelEvent::Changed);
        cx.notify();
        let turn = cx.spawn_in(window, async move |this, cx| {
            let session = match (existing, start) {
                (Some(session), _) => Ok(session),
                (None, Some((link, root, paths))) => {
                    let started = start_session(StartWith {
                        agents,
                        id,
                        link,
                        root,
                        paths,
                        persona,
                        preset,
                        direct,
                    })
                    .await;
                    match started {
                        Ok(mut s) => {
                            let events = s.take_events();
                            let control = s.control();
                            let menus = s.menus().clone();
                            let direct = s.mode() == Mode::Direct;
                            let shared: Shared = Arc::new(tokio::sync::Mutex::new(s));
                            let _ = this.update(cx, |this, cx| {
                                this.local_listen(events, cx);
                                // Isolated where Direct isn't offered (Windows)
                                this.local.direct = direct;
                                this.local.session = Some(shared.clone());
                                this.local.session_agent = Some(id);
                                this.local.control = Some(control);
                                this.local.menus = menus;
                                this.local.preset.clear();
                                this.local.busy = Some(tr(cx, T::Working));
                                cx.notify();
                            });
                            Ok(shared)
                        }
                        Err(e) => Err(e),
                    }
                }
                (None, None) => Err(String::new()),
            };
            let session = match session {
                Ok(s) => s,
                Err(why) => {
                    let _ = this.update(cx, |this, cx| {
                        this.local.busy = None;
                        this.local.items.push(Item::Notice {
                            // empty: no session and nothing to start one with
                            text: if why.is_empty() {
                                tr(cx, T::CouldNotStart).to_owned()
                            } else {
                                why
                            },
                            error: true,
                        });
                        this.local_load(cx);
                        cx.notify();
                    });
                    return;
                }
            };
            let done = crate::runtime::spawn_tokio(async move {
                let mut s = session.lock().await;
                let end = s.prompt(prompt).await;
                (end, s.menus().clone())
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.local.busy = None;
                match done {
                    Ok((end, menus)) => {
                        this.local.ended(end);
                        this.local.menus = menus;
                    }
                    Err(e) => this.local.items.push(Item::Notice {
                        text: e.to_string(),
                        error: true,
                    }),
                }
                // a sign-in or a Test result changes the agent's card
                this.local_load(cx);
                this.local_keep_alive(cx);
                this.local_save_history(cx);
                cx.emit(AgentPanelEvent::Changed);
                cx.notify();
            });
        });
        self.local.turn = Some(turn);
    }

    fn local_listen(
        &mut self,
        events: Option<tokio::sync::mpsc::UnboundedReceiver<AcpEvent>>,
        cx: &mut Context<Self>,
    ) {
        let Some(mut events) = events else {
            return;
        };
        self.local.events = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = events.recv().await {
                if this
                    .update(cx, |this, cx| {
                        let waiting = this.local.waiting.len();
                        this.local.fold(event, spectrum_ui::locale(cx));
                        // the Agent button's dot
                        if this.local.waiting.len() != waiting {
                            cx.emit(AgentPanelEvent::Changed);
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    /// Answers what the agent waits on.
    pub(super) fn local_answer(
        &mut self,
        waiting: &Waiting,
        answer: &Value,
        cx: &mut Context<Self>,
    ) {
        let id = waiting.id.clone();
        self.local.waiting.retain(|w| w.id != id);
        if waiting.kind == "host" {
            let (Some(agents), Some(agent)) = (self.agents_here(cx), self.local.session_agent)
            else {
                return;
            };
            let host = waiting.params["host"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            cx.spawn(async move |this, cx| {
                let saved = cx
                    .background_spawn(async move { agents.allow_host(agent, &host) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    let (text, error) = match saved {
                        Ok(_) => (tr(cx, T::HostAllowed).to_owned(), false),
                        Err(why) => (
                            spectrum_ai::agents::words::shown(
                                &why.to_string(),
                                spectrum_ui::locale(cx),
                            ),
                            true,
                        ),
                    };
                    this.local.items.push(Item::Notice { text, error });
                    cx.notify();
                });
            })
            .detach();
        } else if let Some(control) = &self.local.control
            && let Err(why) = control.answer(&id, answer)
        {
            self.local.items.push(Item::Notice {
                text: why,
                error: true,
            });
        }
        cx.emit(AgentPanelEvent::Changed);
        cx.notify();
    }

    /// Changes one of the agent's menus: now in the session, else when it starts.
    fn local_option(&mut self, config_id: String, value: String, cx: &mut Context<Self>) {
        let Some(session) = self.local.session.clone() else {
            self.local.preset.insert(config_id, value);
            self.local.menus = self.local.shown_menus();
            cx.notify();
            return;
        };
        let set = crate::runtime::spawn_tokio(async move {
            session.lock().await.set_option(&config_id, &value).await
        });
        cx.spawn(async move |this, cx| {
            let done = set.await;
            let _ = this.update(cx, |this, cx| {
                match done {
                    Ok(Ok(menus)) => this.local.menus = menus,
                    Ok(Err(e)) => this.local.items.push(Item::Notice {
                        text: e,
                        error: true,
                    }),
                    Err(e) => this.local.items.push(Item::Notice {
                        text: e.to_string(),
                        error: true,
                    }),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ── drawing ──

    /// The tab's body: the agents row, the transcript, what the agent waits on and its changes.
    pub(super) fn local_body(
        &mut self,
        theme: &SpectrumTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.local_form_inputs(window, cx);
        let mut items: Vec<AnyElement> = Vec::new();
        let list = self.local.agents.clone().unwrap_or_default();
        let shown = shown_agents(&list, self.local.session_agent);
        if self.local.agents.is_some() && shown.is_empty() {
            let leftovers = self.local_leftovers_view(theme, cx);
            let stacked = self.local.outside.open || !leftovers.is_empty();
            return div()
                .id("agent-local")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .when(!leftovers.is_empty(), |d| {
                    d.child(
                        div()
                            .flex_none()
                            .px(px(12.))
                            .pt(px(10.))
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .children(leftovers),
                    )
                })
                .child(
                    Self::local_empty(theme, cx)
                        .when(stacked, gpui_kit::Styled::flex_none)
                        .child(self.outside_button(theme, cx)),
                )
                .when(self.local.outside.open, |d| {
                    d.child(
                        div()
                            .px(px(12.))
                            .pb(px(10.))
                            .child(self.outside_card(theme, cx)),
                    )
                })
                .into_any_element();
        }
        if let Some(e) = self.picked_entry().filter(|e| e.unconfined) {
            let _ = e;
            items.push(unconfined_notice(theme, cx).into_any_element());
        }
        items.extend(self.local_leftovers_view(theme, cx));
        if self.local.items.is_empty() && self.local.session.is_none() {
            let ask = self.picked_entry().map_or_else(
                || tr(cx, T::AskAgentForTask).to_owned(),
                |e| tr_fill(cx, T::AskNamedForTask, &[("name", &e.name())]),
            );
            items.push(
                muted(SpectrumIcon::Agent, theme.text_tertiary, ask, theme).into_any_element(),
            );
        }
        let local_items = self.local.items.clone();
        for (ix, item) in local_items.iter().enumerate() {
            if let Some(el) = self.item(OFFSET + ix, item, theme, cx) {
                items.push(el);
            }
        }
        for w in self.local.waiting.clone() {
            items.push(if w.kind == "question" {
                card_box(theme)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .child(icon(IconName::CircleAlert, 13., theme.amber))
                            .child(
                                div().flex_1().min_w_0().child(
                                    w.params["message"]
                                        .as_str()
                                        .unwrap_or(tr(cx, T::AgentNeedsInput))
                                        .to_owned(),
                                ),
                            ),
                    )
                    .child(self.local_form(&w, theme, cx))
                    .into_any_element()
            } else {
                Self::local_waiting(&w, theme, cx)
            });
        }
        if let Some(busy) = self.local.busy {
            items.push(
                muted(SpectrumIcon::Spinner, theme.text_tertiary, busy, theme).into_any_element(),
            );
        } else if let Some(review) = self.local_review_view(theme, cx) {
            items.push(review);
        } else if !self.local.changes.is_empty() {
            items.push(self.local_changes(theme, cx));
        }
        div()
            .id("agent-local")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.local.scroll)
            .px(px(12.))
            .py(px(10.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(self.local_row(&shown, theme, cx))
            .when(self.local.outside.open, |d| {
                d.child(self.outside_card(theme, cx))
            })
            .children(items)
            .into_any_element()
    }

    fn local_empty(theme: &SpectrumTheme, cx: &App) -> gpui_kit::Div {
        div()
            .flex_1()
            .min_h_0()
            .p(px(20.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .child(icon(SpectrumIcon::Agent, 28., theme.text_tertiary))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_secondary)
                    .child(tr(cx, T::NoLocalAgent)),
            )
            .child(
                div()
                    .max_w(px(320.))
                    .text_size(px(12.))
                    .text_color(theme.text_tertiary)
                    .text_center()
                    .child(tr(cx, T::NoLocalAgentHelp)),
            )
            .child(
                button(
                    "agent-local-settings",
                    tr(cx, T::SetUpAgents),
                    Tone::Plain,
                    theme,
                )
                .on_click(|_, window, cx| {
                    cx.set_global(crate::settings::OpenAt(
                        crate::settings::catalogue::Pane::Agents,
                    ));
                    window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
                }),
            )
    }

    /// The agents set up, as chips; the open session's agent stays listed.
    fn local_row(
        &self,
        shown: &[&AgentEntry],
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut row = div().flex().flex_wrap().items_center().gap(px(4.));
        for a in shown {
            let id = a.id();
            let on = self.local.picked == Some(id);
            row = row.child(
                super::composer::chip(format!("agent-local-{id}"), on, theme)
                    .tooltip(tip(spectrum_ai::agents::words::status_line(
                        a,
                        spectrum_ui::locale(cx),
                    )))
                    .child(icon(agent_mark(id), 12., theme.toolbar(agent_slot(id)).fg))
                    .child(a.name())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.local.picked != Some(id) {
                            this.local_leaving(move |this, cx| this.local_pick(id, cx), window, cx);
                        }
                    })),
            );
        }
        if self.local.session.is_some() || !self.local.earlier.is_empty() {
            row = row.child(
                button("agent-local-new", tr(cx, T::NewSession), Tone::Plain, theme).on_click(
                    cx.listener(|this, _, window, cx| {
                        this.local_leaving(Self::local_new_session, window, cx);
                    }),
                ),
            );
        }
        if let Some(menu) = self.local_sessions_menu(theme, cx) {
            row = row.child(menu);
        }
        row.child(self.outside_button(theme, cx))
            .child(
                div()
                    .id("agent-local-settings-link")
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .cursor_pointer()
                    .child(tr(cx, T::SettingsAgents))
                    .on_click(|_, window, cx| {
                        cx.set_global(crate::settings::OpenAt(
                            crate::settings::catalogue::Pane::Agents,
                        ));
                        window.dispatch_action(Box::new(crate::actions::ShowSettings), cx);
                    }),
            )
            .into_any_element()
    }

    fn local_waiting(w: &Waiting, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let p = &w.params;
        let (title, answers): (String, Vec<(String, Value)>) = match w.kind {
            "permission" => (
                p["toolCall"]["title"].as_str().map_or_else(
                    || tr(cx, T::AllowThisStep).to_owned(),
                    |step| tr_fill(cx, T::AllowStep, &[("step", &step)]),
                ),
                p["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|o| {
                        (
                            o["name"].as_str().unwrap_or(tr(cx, T::Allow)).to_owned(),
                            json!({ "optionId": o["optionId"] }),
                        )
                    })
                    .chain([(
                        tr(cx, spectrum_ui::i18n::ui::Key::Cancel).to_owned(),
                        json!({ "cancelled": true }),
                    )])
                    .collect(),
            ),
            "plan" => (
                tr(cx, T::ApprovePlanAsk).to_owned(),
                vec![
                    (tr(cx, T::Approve).to_owned(), json!({ "approved": true })),
                    (tr(cx, T::Reject).to_owned(), json!({ "approved": false })),
                ],
            ),
            "host" => (
                tr_fill(
                    cx,
                    T::HostRefused,
                    &[("host", &p["host"].as_str().unwrap_or_default())],
                ),
                vec![(tr(cx, T::AllowIt).to_owned(), Value::Null)],
            ),
            "cursor-question" => (
                p["title"]
                    .as_str()
                    .unwrap_or(tr(cx, T::AgentAsksQuestion))
                    .to_owned(),
                vec![(tr(cx, T::Skip).to_owned(), json!({ "content": {} }))],
            ),
            _ => (
                p["message"]
                    .as_str()
                    .unwrap_or(tr(cx, T::AgentAsksDetails))
                    .to_owned(),
                vec![
                    (
                        tr(cx, T::Decline).to_owned(),
                        json!({ "action": "decline" }),
                    ),
                    (
                        tr(cx, spectrum_ui::i18n::ui::Key::Cancel).to_owned(),
                        json!({ "action": "cancel" }),
                    ),
                ],
            ),
        };
        let mut buttons = div().flex().flex_wrap().gap(px(6.));
        for (ix, (label, answer)) in answers.into_iter().enumerate() {
            let w2 = w.clone();
            buttons = buttons.child(
                button(
                    SharedString::from(format!("agent-local-answer-{}-{ix}", w.id)),
                    label,
                    if ix == 0 { Tone::Apply } else { Tone::Plain },
                    theme,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.local_answer(&w2, &answer, cx))),
            );
        }
        card_box(theme)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .child(icon(IconName::CircleAlert, 13., theme.amber))
                    .child(div().flex_1().min_w_0().child(title)),
            )
            .child(buttons)
            .into_any_element()
    }

    fn local_changes(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let n = self.local.changes.len();
        let direct = self.local.direct && self.local.session.is_some();
        let names: Vec<&str> = self
            .local
            .changes
            .iter()
            .take(4)
            .map(|c| c.path.as_str())
            .collect();
        div()
            .p(px(10.))
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg_subtle)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.))
            .child(icon(SpectrumIcon::FileText, 14., theme.text_secondary))
            .child(div().flex_1().min_w(px(140.)).child({
                let mut list = names.join(tr(cx, T::ListSeparator));
                if n > 4 {
                    list.push_str(tr(cx, T::ListMore));
                }
                // Direct: already in the project, the checkpoint before the task holds what was there
                let key = match (n, direct) {
                    (1, false) => T::OneFileChanged,
                    (1, true) => T::OneFileChangedInProject,
                    (_, false) => T::FilesChanged,
                    (_, true) => T::FilesChangedInProject,
                };
                tr_fill(cx, key, &[("n", &n), ("files", &list)])
            }))
            .when(!direct, |d| {
                d.child(
                    button("agent-local-review", tr(cx, T::Review), Tone::Plain, theme).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.local_review_open(cx);
                            // the review's keys answer the panel
                            window.focus(&this.focus_handle, cx);
                        }),
                    ),
                )
                .child(
                    button("agent-local-apply", tr(cx, T::ApplyAll), Tone::Apply, theme)
                        .on_click(cx.listener(|this, _, _, cx| this.local_apply(cx))),
                )
            })
            .child(
                button(
                    "agent-local-discard",
                    tr(cx, if direct { T::Done } else { T::NotNow }),
                    Tone::Plain,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.local.changes.clear();
                    cx.emit(AgentPanelEvent::Changed);
                    cx.notify();
                })),
            )
            .into_any_element()
    }

    /// The message box with the agent's own menus (model, effort, mode), Send or Stop.
    pub(super) fn local_composer(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = self.local.busy.is_some();
        let can_send = self.local.picked.is_some();
        let send = if busy {
            spectrum_ui::PillButton::secondary("agent-local-send", tr(cx, T::Stop))
                .on_click(cx.listener(|this, _, _, cx| this.local_stop(cx)))
        } else {
            spectrum_ui::PillButton::primary("agent-local-send", tr(cx, T::Send))
                .disabled(!can_send)
                .on_click(cx.listener(|this, _, window, cx| this.local_send(window, cx)))
        };
        let menus = if self.local.session.is_some() {
            self.local.menus.clone()
        } else {
            self.local.shown_menus()
        };
        let direct = self.local.direct && self.local_offers_direct();
        let mut tuning = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .children(self.local_mode(theme, cx));
        for (n, option) in menus["configOptions"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let list = choices(option);
            if list.is_empty() {
                continue;
            }
            let id = option["id"].as_str().unwrap_or_default().to_owned();
            let current = option["currentValue"].as_str().unwrap_or_default();
            let at = list.iter().position(|(v, _)| v == current);
            let label = at.map_or_else(
                || {
                    option["name"]
                        .as_str()
                        .unwrap_or(tr(cx, T::ChooseShort))
                        .to_owned()
                },
                |ix| list[ix].1.clone(),
            );
            tuning = tuning.child(Self::local_menu(
                format!("agent-local-opt-{n}"),
                label,
                id,
                list,
                at,
                busy,
                theme,
                cx,
            ));
        }
        if let Some(modes) = menus["modes"]["availableModes"]
            .as_array()
            .filter(|m| m.len() > 1)
        {
            let list: Vec<(String, String)> = modes.iter().map(pair).collect();
            let current = menus["modes"]["currentModeId"].as_str().unwrap_or_default();
            let at = list.iter().position(|(v, _)| v == current);
            let label = at.map_or_else(|| tr(cx, T::Mode).to_owned(), |ix| list[ix].1.clone());
            tuning = tuning.child(Self::local_menu(
                "agent-local-mode".into(),
                label,
                "__mode".into(),
                list,
                at,
                busy,
                theme,
                cx,
            ));
        }
        div()
            .flex_none()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(crate::assistant::told::chips(self, theme, cx))
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(spectrum_ui::input::Textarea::new(&self.input)),
                    )
                    .child(send),
            )
            .child(tuning)
            .when(direct && self.local.session.is_none(), |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text_tertiary)
                        .child(tr(cx, T::DirectHelp)),
                )
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)] // a menu's id, words, option and choices
    fn local_menu(
        element: String,
        label: String,
        config_id: String,
        list: Vec<(String, String)>,
        at: Option<usize>,
        busy: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let weak = cx.entity().downgrade();
        let names: Vec<SharedString> = list.iter().map(|(_, n)| n.clone().into()).collect();
        div()
            .id(SharedString::from(format!("{element}-tip")))
            .when(busy, |d| d.opacity(0.5))
            .child(pick_menu(
                SharedString::from(element),
                theme,
                label,
                names,
                at,
                move |ix, _, cx: &mut App| {
                    if busy {
                        return;
                    }
                    let (config, value) = (config_id.clone(), list[ix].0.clone());
                    let _ = weak.update(cx, |this, cx| this.local_option(config, value, cx));
                },
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agents_updates_fold_into_messages_thoughts_tool_cards_and_a_plan() {
        let mut s = LocalState::default();
        let up = |u: Value| AcpEvent::Update(u);
        for e in [
            up(
                json!({ "sessionUpdate": "agent_thought_chunk", "content": { "text": "Look at " } }),
            ),
            up(
                json!({ "sessionUpdate": "agent_thought_chunk", "content": { "text": "main.tex" } }),
            ),
            up(
                json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Read main.tex", "kind": "read", "status": "pending" }),
            ),
            up(
                json!({ "sessionUpdate": "plan", "entries": [{ "content": "Fix the typo", "status": "pending" }] }),
            ),
            up(
                json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed" }),
            ),
            up(
                json!({ "sessionUpdate": "plan", "entries": [{ "content": "Fix the typo", "status": "completed" }] }),
            ),
            up(json!({ "sessionUpdate": "agent_message_chunk", "content": { "text": "Done" } })),
            up(json!({ "sessionUpdate": "agent_message_chunk", "content": { "text": "." } })),
            AcpEvent::Notice(json!({ "refusedHost": "example.com" })),
            AcpEvent::Request {
                request_id: "r1".into(),
                kind: "permission",
                params: json!({}),
            },
            AcpEvent::Answered {
                request_id: "r1".into(),
            },
        ] {
            s.fold(e, Locale::EnAu);
        }
        assert_eq!(s.items.len(), 4, "{:?}", s.items);
        assert_eq!(s.items[0], Item::Thought("Look at main.tex".into()));
        match &s.items[1] {
            Item::Tool(card) => {
                assert_eq!(
                    (card.kind, card.title.as_str(), card.status),
                    ("read", "Read main.tex", CardStatus::Done)
                );
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            s.items[2],
            Item::Assistant("**Plan**\n- [x] Fix the typo".into()),
            "the plan is updated in place"
        );
        assert_eq!(s.items[3], Item::Assistant("Done.".into()));
        assert_eq!(
            s.waiting.len(),
            1,
            "the answered permission is gone, the refused host waits"
        );
        assert_eq!(s.waiting[0].kind, "host");
    }

    #[test]
    fn a_choice_before_the_session_shows_and_is_kept_for_its_start() {
        let mut s = LocalState {
            menus: json!({ "configOptions": [{ "id": "model", "currentValue": "a", "options": [{ "group": "x", "options": [{ "value": "a", "name": "A" }, { "value": "b", "name": "B" }] }] }] }),
            ..LocalState::default()
        };
        assert_eq!(
            choices(&s.menus["configOptions"][0]),
            [
                ("a".to_owned(), "A".to_owned()),
                ("b".to_owned(), "B".to_owned())
            ]
        );
        s.preset.insert("model".into(), "b".into());
        assert_eq!(s.shown_menus()["configOptions"][0]["currentValue"], "b");
    }

    /// panels-26: Stop while the agent starts, the button's dot, and leaving a session with changes to review.
    #[gpui_kit::test]
    #[allow(clippy::unwrap_used, reason = "a test")]
    fn starting_can_be_stopped_and_leaving_asks_first(cx: &mut gpui_kit::TestAppContext) {
        use super::super::panel::Dot;
        let mut t = crate::workspace::tests::open(&[("main.tex", "One.\n")], cx);
        let panel = t.update(|w, window, cx| {
            w.set_agent_open(true, window, cx);
            w.agent().unwrap()
        });
        t.cx.update(|_, cx| {
            panel.update(cx, |p, cx| {
                p.local.busy = Some("Starting…");
                p.local.turn = Some(Task::ready(()));
                p.local.preset.insert("model".into(), "b".into());
                assert!(matches!(p.dot(), Some(Dot::Running)));
                p.local_stop(cx);
                assert!(
                    p.local.busy.is_none() && p.local.turn.is_none(),
                    "it still starts"
                );
                assert_eq!(p.local.preset["model"], "b", "the choice for the next try");
                p.local.waiting.push(Waiting {
                    id: "r".into(),
                    kind: "permission",
                    params: json!({}),
                });
                assert!(matches!(p.dot(), Some(Dot::Waiting)));
                p.local.waiting.clear();
                // a session with a change nobody has settled
                p.local.session_agent = Some("codex");
                p.local.changes.push(Change {
                    path: "main.tex".into(),
                    kind: spectrum_ai::workspace::ChangeKind::Modified,
                    binary: false,
                    before_hash: None,
                    after_hash: None,
                    size: 5,
                    original: Some("One.\n".into()),
                    proposed: Some("Two.\n".into()),
                });
                assert!(matches!(p.dot(), Some(Dot::Review)));
            });
        });
        for (key, left) in [("escape", 1), ("enter", 0)] {
            t.cx.update(|window, cx| {
                panel.update(cx, |p, cx| {
                    p.local_leaving(AgentPanel::local_new_session, window, cx);
                });
            });
            t.cx.run_until_parked();
            assert_eq!(
                panel.read_with(t.cx, |p, _| p.local.changes.len()),
                1,
                "asked first"
            );
            t.cx.simulate_keystrokes(key);
            t.cx.run_until_parked();
            let changes = panel.read_with(t.cx, |p, _| p.local.changes.len());
            assert_eq!(changes, left, "after {key}");
        }
    }
}
