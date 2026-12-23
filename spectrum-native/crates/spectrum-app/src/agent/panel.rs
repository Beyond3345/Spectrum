//! The agent workspace's state (Blueprint 5's agent half; 2.8's `AgentWorkspace` and `SpectrumAgentTab`): the
//! open thread and its file, a turn as it runs, the plan and question waiting, the changes tray, the review
//! sitting and what goes with the next message (chips, pictures, Plan). Drawn by `view.rs` and `review.rs`.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use base64::Engine as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle,
    Subscription, Task, Window,
};
use serde_json::Value;
use spectrum_ai::agent::{Model, Picture};
use spectrum_ai::{CancellationToken, Effort, EffortLevel};
use spectrum_core::UserNotice;
use spectrum_editor::SharedDocument;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::input::{InputEvent, TextareaState};
use spectrum_ui::tr;

use super::hunks::Sitting;
use super::run::{Kept, SteerQueue};
use super::thread::{self, PlanItem, Summary, Thread};
use super::transcript::LiveRun;
use super::tray::TrayChange;
use crate::assistant::told::{self, Telling, Told};

/// What the workspace tells the panel when a message is sent.
#[derive(Debug, Clone, Default)]
pub struct AgentContext {
    pub project_name: String,
    /// The open file, from the project.
    pub active_path: Option<String>,
    /// The open file's selected text, and the chip's words for it.
    pub selection: Option<(String, String)>,
    pub compile_log: String,
    pub main_file: Option<String>,
    pub engine: Option<String>,
    /// The project's open to-dos, as the agent reads them.
    pub todos: Vec<Value>,
    /// The open files, whose text is the file as it is now for the review.
    pub open: Vec<(String, Entity<SharedDocument>)>,
}

impl AgentContext {
    /// Each open file's text: a copy of them all, so read when a review needs it, not to draw the panel.
    pub fn open_texts(&self, cx: &App) -> HashMap<String, String> {
        let text = |d: &Entity<SharedDocument>| d.read(cx).buffer().text();
        self.open
            .iter()
            .map(|(p, d)| (p.clone(), text(d)))
            .collect()
    }

    /// The text of the open files with typing not saved yet, as a save would write it.
    pub fn unsaved_texts(&self, cx: &App) -> Vec<(String, String)> {
        self.open
            .iter()
            .filter(|(_, d)| d.read(cx).document().is_dirty())
            .map(|(p, d)| (p.clone(), d.read(cx).buffer().file_text()))
            .collect()
    }
}

pub type AgentContextFn = Rc<dyn Fn(&App) -> AgentContext>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Spectrum,
    Local,
}

/// The Agent button's dot (AG27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    Running,
    Waiting,
    Review,
}

/// One file of an apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    pub path: String,
    /// `None` moves the file to the Bin.
    pub content: Option<String>,
    /// The file's text `content` was worked out from ("" for no file). A file that differs from it by the
    /// time of the write gets the change moved onto its text as it is then; where both changed the same
    /// lines, or the file is to go to the Bin, nothing is written. `None`: not compared (a binary file).
    pub base: Option<String>,
}

/// Files to write for an apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyRequest {
    pub writes: Vec<Write>,
    /// Files written whole as they are (a local agent's binary files), never open in an editor.
    pub bytes: Vec<(String, Vec<u8>)>,
    /// Save a "Before AI changes" checkpoint first (one per review sitting, or each time).
    pub checkpoint: bool,
    /// A local agent's: its review hears how the apply went.
    pub local: bool,
}

pub enum AgentPanelEvent {
    /// The header's PDF: back to the PDF.
    ShowPdf,
    OpenFile(String),
    ShowInstructions,
    Apply(ApplyRequest),
    /// A checkpoint's Restore row.
    Restore(u64),
    /// The suggested to-dos and the plan's open steps to add to the To-dos tab.
    AddTodos(Vec<String>),
    /// Running, waiting or changes to review changed: the Agent button's dot.
    Changed,
    /// Something to tell the user that the panel has no place for (a thread that can't be saved or opened).
    Failed(UserNotice),
}

/// Which context goes with the next message (AG8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "the composer's four chips")]
pub struct Chips {
    pub file: bool,
    pub selection: bool,
    pub log: bool,
    pub todos: bool,
}

impl Default for Chips {
    fn default() -> Self {
        Self {
            file: true,
            selection: true,
            log: false,
            todos: true,
        }
    }
}

pub(super) struct Running {
    pub live: LiveRun,
    pub(super) cancel: CancellationToken,
    pub steer: SteerQueue,
    pub began: Instant,
    pub stopping: bool,
    pub(super) task: Task<()>,
}

/// A plan waiting for approval: its steps as the user left them.
#[derive(Default)]
pub(super) struct PlanDraft {
    pub unticked: BTreeSet<usize>,
    pub editing: Option<Entity<TextareaState>>,
}

/// What the next message carries besides its words.
#[derive(Default)]
pub(super) struct Next {
    pub plan: Option<Vec<PlanItem>>,
    pub each_file: bool,
    pub resume: bool,
}

/// What is left of a file's change once written: (original, proposed); `None` when nothing is.
pub(super) type Left = Option<(String, String)>;

pub struct AgentPanel {
    pub(super) focus_handle: FocusHandle,
    pub(super) input: Entity<TextareaState>,
    /// The question card's own words.
    pub(super) answer: Entity<TextareaState>,
    pub(super) root: PathBuf,
    pub(super) context: AgentContextFn,
    pub(super) told: Told,
    pub(super) tab: Tab,
    pub(super) thread: Thread,
    /// The thread file's `updatedAt` as last saved here, so a copy saved elsewhere since is merged.
    pub(super) base: Option<String>,
    pub(super) threads: Vec<Summary>,
    pub(super) running: Option<Running>,
    pub(super) kept: Kept,
    pub(super) plan_first: bool,
    pub(super) effort: Effort,
    pub(super) chips: Chips,
    pub(super) pictures: Vec<Picture>,
    /// The message box as a task from elsewhere left it ([`Self::set_message`]).
    placed: String,
    /// Suggested to-dos and lines to remember the user has added, by their words: their Add is spent.
    // ponytail: kept while the panel is open; a thread opened again after a restart offers them again
    pub(super) added: BTreeSet<String>,
    /// A research session sent with the next message (Research's tasks, RS9), as the agent reads it.
    pub(super) research: Option<String>,
    /// Messages sent while it works (AG15), kept in the thread's file.
    pub(super) queue: Vec<super::queue::Queued>,
    pub(super) plan: PlanDraft,
    /// The open changes, each against the file as it is now.
    pub(super) tray: Vec<TrayChange>,
    pub(super) tray_task: Task<()>,
    pub(super) open_task: Task<()>,
    /// The thread the user was last told isn't saved: said once a thread, and again after a save that worked.
    told_unsaved: Option<String>,
    /// Ends when the thread's save under way, and those waiting behind it, are done.
    saving: Option<futures::channel::oneshot::Receiver<()>>,
    pub(super) review: Option<super::review::ReviewState>,
    /// Open the review once the tray is read (the Assistant's changes, A4).
    pub(super) review_on_read: bool,
    /// The review's PDF before and after (AG24).
    pub(super) compare: Option<super::compare::Compare>,
    pub(super) sitting: Sitting,
    /// An apply the workspace is making: (paths, what is left of a single file's change once written).
    pub(super) applying: Option<(Vec<String>, Left)>,
    pub(super) fix_offer: bool,
    /// Thoughts the user opened.
    pub(super) open_thoughts: BTreeSet<usize>,
    pub(super) prices: Option<spectrum_ai::PriceList>,
    /// The user's own prices in Settings › Models and the pane's currency (AG5).
    pub(super) own_prices: (
        std::collections::BTreeMap<String, serde_json::Value>,
        spectrum_core::settings::Currency,
    ),
    pub(super) model: Option<Arc<dyn Model>>,
    /// The main provider's models for the model menu (AG3), and the one Settings names.
    pub(super) models: Vec<(String, String)>,
    pub(super) settings_model: String,
    pub(super) toolchain: Option<spectrum_ai::agent::SharedToolchain>,
    pub(super) scroll: ScrollHandle,
    /// The Local agents tab (session 6f).
    pub(super) local: super::local::LocalState,
    pub(super) _subscriptions: Vec<Subscription>,
}

impl EventEmitter<AgentPanelEvent> for AgentPanel {}

impl Focusable for AgentPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Telling for AgentPanel {
    fn told(&self) -> &Told {
        &self.told
    }

    fn told_mut(&mut self) -> &mut Told {
        &mut self.told
    }

    fn told_input(&self) -> &Entity<TextareaState> {
        &self.input
    }

    fn told_prefix(&self) -> &'static str {
        "agent"
    }

    fn told_tips(&self) -> [T; 2] {
        [T::AgentsMdInUseAgent, T::AgentsMdUnusedAgent]
    }

    fn open_project_file(&mut self, rel: String, cx: &mut Context<Self>) {
        cx.emit(AgentPanelEvent::OpenFile(rel));
    }

    fn show_instructions(&mut self, cx: &mut Context<Self>) {
        cx.emit(AgentPanelEvent::ShowInstructions);
    }

    fn persona_picked(&mut self, cx: &mut Context<Self>) {
        self.thread.persona = self.told.persona.as_ref().map(|p| p.id.clone());
        self.save_thread(cx);
    }
}

fn new_thread() -> Thread {
    let now = thread::now();
    Thread {
        id: thread::new_id(),
        mode: "assistant".into(),
        created_at: now.clone(),
        updated_at: now,
        agent: true,
        ..Thread::default()
    }
}

impl AgentPanel {
    pub fn new(
        root: PathBuf,
        context: AgentContextFn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
                .placeholder(tr(cx, T::AskPlaceholder))
        });
        let answer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 4)
                .submit_on_enter(true)
                .placeholder(tr(cx, T::AnswerPlaceholder))
        });
        let subscriptions =
            vec![
                cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                    match event {
                        InputEvent::PressEnter { shift: false, .. } if this.tab == Tab::Local => {
                            this.local_send(window, cx);
                        }
                        InputEvent::PressEnter { shift: false, .. } => this.send_typed(window, cx),
                        InputEvent::Change => told::typed_changed(this, cx),
                        _ => {}
                    }
                }),
                cx.subscribe_in(
                    &answer,
                    window,
                    |this, _, event: &InputEvent, window, cx| {
                        if let InputEvent::PressEnter { shift: false, .. } = event {
                            let text = this.answer.read(cx).value().to_string();
                            this.answer_ask(&text, window, cx);
                        }
                    },
                ),
            ];
        let mut panel = Self {
            focus_handle: cx.focus_handle(),
            input,
            answer,
            root,
            context,
            told: Told::default(),
            tab: Tab::Spectrum,
            thread: new_thread(),
            base: None,
            threads: Vec::new(),
            running: None,
            kept: Kept::default(),
            plan_first: false,
            effort: Effort::Default,
            chips: Chips::default(),
            pictures: Vec::new(),
            placed: String::new(),
            added: BTreeSet::new(),
            research: None,
            queue: Vec::new(),
            plan: PlanDraft::default(),
            tray: Vec::new(),
            tray_task: Task::ready(()),
            open_task: Task::ready(()),
            told_unsaved: None,
            saving: None,
            review: None,
            review_on_read: false,
            compare: None,
            sitting: Sitting::default(),
            applying: None,
            fix_offer: false,
            open_thoughts: BTreeSet::new(),
            prices: None,
            own_prices: Default::default(),
            model: None,
            models: Vec::new(),
            settings_model: String::new(),
            toolchain: None,
            scroll: ScrollHandle::new(),
            local: super::local::LocalState::default(),
            _subscriptions: subscriptions,
        };
        panel.read_models(cx);
        panel.load_threads(true, cx);
        Self::load_prices(cx);
        panel
    }

    /// Where the panel reads the project's instructions from; reads what it is told there.
    pub fn set_project(&mut self, project: crate::assistant::ProjectFn, cx: &mut Context<Self>) {
        self.told.project = Some(project);
        told::refresh(cx);
    }

    pub fn refresh_told(&mut self, cx: &mut Context<Self>) {
        self.read_models(cx);
        told::refresh(cx);
    }

    /// The model turns run with (a test's); the provider in Settings when never set.
    pub fn set_model(&mut self, model: Arc<dyn Model>) {
        self.model = Some(model);
    }

    pub fn set_toolchain(&mut self, toolchain: Option<spectrum_ai::agent::SharedToolchain>) {
        self.toolchain = toolchain;
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn thread(&self) -> &Thread {
        &self.thread
    }

    pub fn tray(&self) -> &[TrayChange] {
        &self.tray
    }

    pub fn reviewing(&self) -> bool {
        self.review.is_some()
    }

    /// The Agent button's dot: running, a question or plan waiting, or changes to review.
    pub fn dot(&self) -> Option<Dot> {
        if !self.local.waiting.is_empty() {
            // a local agent's question or permission holds its turn up
            Some(Dot::Waiting)
        } else if self.running.is_some() || self.local.busy.is_some() {
            Some(Dot::Running)
        } else if thread::waiting_ask(&self.thread.messages).is_some() {
            Some(Dot::Waiting)
        } else if !(self.tray.is_empty() && self.local.changes.is_empty()) {
            Some(Dot::Review)
        } else {
            None
        }
    }

    pub fn focus_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |i, cx| i.focus(window, cx));
    }

    /// Puts a task in the message box for the user to read, add to and send (Send to agent).
    pub fn set_message(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = Tab::Spectrum;
        self.review = None;
        // the user's own words stay under it; a task put there before and left as it was goes
        let typed = self.message(cx);
        let box_text = if typed.trim().is_empty() || typed == self.placed {
            text.to_owned()
        } else {
            format!("{text}\n\n{typed}")
        };
        self.placed.clone_from(&box_text);
        self.input
            .update(cx, |i, cx| i.set_value(box_text, window, cx));
        told::typed_changed(self, cx);
        self.focus_input(window, cx);
        cx.notify();
    }

    /// A task from elsewhere (Research's Deep research, Draft related work, Verify claims; RS9): a new thread
    /// unless one is running, its persona and skill picked, Plan on when it plans first, the research session
    /// to go with it; the words wait in the box for the user to read and send.
    #[allow(
        clippy::too_many_arguments,
        reason = "a task's parts, as Research gives them"
    )]
    pub fn take_task(
        &mut self,
        prompt: &str,
        skill: &str,
        persona: Option<&str>,
        plan: bool,
        research: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.running.is_none() {
            self.new_thread(cx);
            if let Some(id) = persona {
                self.told.persona = told::saved_personas(cx).0.into_iter().find(|p| p.id == id);
                self.thread.persona = self.told.persona.as_ref().map(|p| p.id.clone());
            }
        }
        if told::may_pick(&self.told, skill) {
            told::pick_skill(self, skill.to_owned(), window, cx);
        }
        self.plan_first = plan;
        self.research = research;
        self.set_message(prompt, window, cx);
    }

    /// The `/` skill going with the next message.
    pub fn picked_skill(&self) -> Option<&str> {
        self.told.skill.as_ref().map(|(id, _)| id.as_str())
    }

    /// What the message box holds.
    pub fn message(&self, cx: &gpui_kit::App) -> String {
        self.input.read(cx).value().to_string()
    }

    /// Sends `text` to the thread as the user's message (tests, a task from elsewhere).
    pub fn send_message(&mut self, text: &str, cx: &mut Context<Self>) {
        self.send(text.to_owned(), &Next::default(), cx);
    }

    /// Pictures that go with the next message (a page sent from the PDF), up to four.
    pub fn attach(&mut self, pictures: Vec<Picture>, cx: &mut Context<Self>) {
        if !pictures.is_empty() {
            self.take_pictures(pictures, cx);
        }
    }

    /// The document didn't build after applied changes: offer Fix with AI (AG30).
    pub fn offer_fix(&mut self, cx: &mut Context<Self>) {
        self.fix_offer = true;
        cx.notify();
    }

    pub(super) fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        if tab == Tab::Local {
            self.local_load(cx);
        }
        cx.notify();
    }

    fn load_prices(cx: &mut Context<Self>) {
        let Some(paths) = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()) else {
            return;
        };
        // with auto prices off, only what Update now fetched (S-MO4)
        let settings = spectrum_core::settings::load_app_settings(&paths.settings_file()).ok();
        let auto = settings.as_ref().is_none_or(|s| s.auto_prices);
        let own = settings.map(|s| (s.model_prices, s.currency));
        let data = paths.data_dir;
        let prices = crate::runtime::spawn_tokio(async move {
            let cache = spectrum_ai::PriceCache::new(&data);
            if auto {
                cache.prices(false).await
            } else {
                cache.cached().await
            }
        });
        cx.spawn(async move |this, cx| {
            let prices = prices.await.ok();
            let _ = this.update(cx, |this, cx| {
                if let Some(own) = own {
                    this.own_prices = own;
                }
                if let Some(prices) = &prices {
                    crate::settings::providers_view::use_prices(prices);
                }
                if prices.is_some() {
                    this.prices = prices;
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ── threads ──

    /// Reads the threads menu; `open_latest` opens the newest at start.
    pub(super) fn load_threads(&mut self, open_latest: bool, cx: &mut Context<Self>) {
        let (root, locale) = (self.root.clone(), spectrum_ui::locale(cx));
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_spawn(async move { thread::list(&root, locale) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let first = list.first().filter(|s| !s.edit_chat).map(|s| s.id.clone());
                this.threads = list;
                if open_latest
                    && this.thread.messages.is_empty()
                    && let Some(id) = first
                {
                    this.open_thread(id, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_thread(&mut self, id: String, cx: &mut Context<Self>) {
        if self.running.is_some() || id == self.thread.id {
            return;
        }
        let (root, locale) = (self.root.clone(), spectrum_ui::locale(cx));
        self.open_task = cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_spawn(async move { thread::load(&root, &id, locale) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.running.is_some() {
                    return;
                }
                match loaded {
                    Ok(mut t) => {
                        // a pre-2.0 Edit chat continues here as an agent thread (AG28)
                        t.agent = true;
                        this.base = Some(t.updated_at.clone());
                        this.told.persona = t.persona.as_ref().and_then(|id| {
                            told::saved_personas(cx).0.into_iter().find(|p| p.id == *id)
                        });
                        this.thread = t;
                        this.after_switch(cx);
                    }
                    Err(err) => {
                        tracing::warn!(%err, "thread not opened");
                        cx.emit(AgentPanelEvent::Failed(UserNotice::new(err, "")));
                    }
                }
            });
        });
    }

    pub fn new_thread(&mut self, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        self.open_task = Task::ready(());
        // it keeps the model, effort and persona chosen last, as the Assistant's new chat does
        self.thread = Thread {
            model: self.thread.model.take(),
            effort: self.thread.effort.take(),
            persona: self.told.persona.as_ref().map(|p| p.id.clone()),
            ..new_thread()
        };
        self.base = None;
        self.after_switch(cx);
    }

    pub(super) fn after_switch(&mut self, cx: &mut Context<Self>) {
        if let Some(effort) = self.thread.effort.as_deref().and_then(effort_of) {
            self.effort = effort;
        } else {
            self.read_models(cx);
        }
        self.queue = super::queue::read(&self.thread, self.running.is_some());
        self.kept = Kept::default();
        self.review = None;
        self.compare = None;
        self.sitting = Sitting::default();
        self.plan = PlanDraft::default();
        self.open_thoughts.clear();
        self.fix_offer = false;
        self.refresh_tray(cx);
        self.scroll.scroll_to_bottom();
        cx.emit(AgentPanelEvent::Changed);
        cx.notify();
    }

    /// Saves the thread off the UI thread (nothing while it has no message).
    pub(super) fn save_thread(&mut self, cx: &mut Context<Self>) {
        if self.thread.messages.is_empty() {
            return;
        }
        self.thread.updated_at = thread::now();
        if self.thread.title.is_empty()
            && let Some(first) = self.thread.messages.iter().find(|m| m.user())
        {
            self.thread.title = thread::title_of(&first.content);
        }
        let (root, copy, base) = (self.root.clone(), self.thread.clone(), self.base.clone());
        let (locale, id) = (spectrum_ui::locale(cx), self.thread.id.clone());
        // one save at a time, in the order asked for: a second one begun before the first is done took
        // the first's file for another computer's and merged it in, which reopened a settled change
        // (a save goes on after the panel is gone, so the turn is a channel and not a task held here)
        let (done, turn) = futures::channel::oneshot::channel::<()>();
        let before = self.saving.replace(turn);
        cx.spawn(async move |this, cx| {
            let _done = done;
            if let Some(before) = before {
                let _ = before.await;
            }
            // ponytail: the base the save before this one left; a thread left for another between two of
            // its saves keeps the older base (merged, as before). A base per thread id if that shows up.
            let base = this
                .update(cx, |this, _| {
                    (this.thread.id == copy.id).then(|| this.base.clone())
                })
                .ok()
                .flatten()
                .unwrap_or(base);
            let saved = cx
                .background_spawn(
                    async move { thread::save(&root, &copy, base.as_deref(), locale) },
                )
                .await;
            let _ = this.update(cx, |this, cx| match saved {
                Ok(saved) => {
                    if saved.id == this.thread.id {
                        this.base = Some(saved.updated_at.clone());
                        if saved.messages.len() > this.thread.messages.len() {
                            this.thread.messages = saved.messages;
                        }
                    }
                    if this.told_unsaved.as_ref() == Some(&saved.id) {
                        this.told_unsaved = None;
                    }
                    this.load_threads(false, cx);
                }
                Err(err) => {
                    tracing::warn!(%err, "thread not saved");
                    // every save from here on fails the same way: said once
                    if this.told_unsaved.as_ref() != Some(&id) {
                        let title = tr(cx, spectrum_ui::i18n::notices::Key::CouldntSave);
                        cx.emit(AgentPanelEvent::Failed(UserNotice::new(title, err)));
                        this.told_unsaved = Some(id);
                    }
                }
            });
        })
        .detach();
    }

    /// Fix with AI after a failed compile: the agent reads the log and fixes the first error.
    pub(super) fn fix_with_ai(&mut self, cx: &mut Context<Self>) {
        self.fix_offer = false;
        self.chips.log = true;
        self.send(
            "The document doesn’t build after the changes I applied. Read the compile log, find the cause and propose the smallest fix.".into(),
            &Next::default(),
            cx,
        );
    }

    /// Adds the pictures chosen (paste, drop or Choose), up to four (AG10).
    pub(super) fn add_pictures(files: Vec<PathBuf>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_spawn(async move {
                    files
                        .into_iter()
                        .filter_map(|f| {
                            let media = match f.extension()?.to_str()?.to_lowercase().as_str() {
                                "png" => "image/png",
                                "jpg" | "jpeg" => "image/jpeg",
                                "webp" => "image/webp",
                                "gif" => "image/gif",
                                _ => return None,
                            };
                            let bytes = std::fs::read(&f).ok()?;
                            Some(picture(
                                media,
                                &bytes,
                                f.file_name().map(|n| n.to_string_lossy().into_owned()),
                            ))
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| this.take_pictures(read, cx));
        })
        .detach();
    }

    /// Adds pictures up to the limit, leaving out any that isn't a picture the agent can read, and says so.
    pub(super) fn take_pictures(&mut self, new: Vec<Picture>, cx: &mut Context<Self>) {
        let (good, bad): (Vec<_>, Vec<_>) = new
            .into_iter()
            .partition(|p| spectrum_ai::agent::checked_images(vec![p.clone()]).is_ok());
        self.pictures.extend(good);
        let over = self.pictures.len() > spectrum_ai::agent::MAX_ATTACHED;
        self.pictures.truncate(spectrum_ai::agent::MAX_ATTACHED);
        if over || !bad.is_empty() {
            let why = if bad.is_empty() {
                T::PicturesTooMany
            } else {
                T::PictureUnreadable
            };
            cx.emit(AgentPanelEvent::Failed(UserNotice::new(
                tr(cx, T::PictureLeftOut),
                tr(cx, why),
            )));
        }
        cx.notify();
    }

    /// A paste into the message box (AG10): pictures and copied picture files become the message's
    /// pictures; `false` lets text through to the box.
    pub(super) fn paste(item: &gpui_kit::ClipboardItem, cx: &mut Context<Self>) -> bool {
        let (pictures, files) = pasted(item);
        if pictures.is_empty() && files.is_empty() {
            return false;
        }
        if !files.is_empty() {
            Self::add_pictures(files, cx);
        }
        if !pictures.is_empty() {
            let weak = cx.entity().downgrade();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |this, cx| this.take_pictures(pictures, cx));
            });
        }
        true
    }

    /// The model menu's list and the effort Settings gives, read again from Settings.
    pub(super) fn read_models(&mut self, cx: &mut Context<Self>) {
        let Some(settings) = cx
            .try_global::<crate::shell::Paths>()
            .and_then(|p| spectrum_core::settings::load_app_settings(&p.0.settings_file()).ok())
        else {
            return;
        };
        self.models = spectrum_ai::model_choices(&settings);
        self.settings_model.clone_from(&settings.llm_model);
        if self.thread.effort.is_none() {
            self.effort = spectrum_ai::ModelRole::Main.effort(&settings);
        }
        cx.notify();
    }

    /// The thread's model when its provider still offers it, else Settings' (AG3).
    pub(super) fn model_now(&self) -> &str {
        self.thread
            .model
            .as_deref()
            .filter(|m| self.models.iter().any(|(id, _)| id == m))
            .unwrap_or(&self.settings_model)
    }

    pub(super) fn set_model_choice(&mut self, model: String, cx: &mut Context<Self>) {
        self.thread.model = Some(model);
        self.save_thread(cx);
        cx.notify();
    }

    pub(super) fn set_effort(&mut self, effort: Effort, cx: &mut Context<Self>) {
        self.effort = effort;
        self.thread.effort = Some(match effort {
            Effort::Default => "default".into(),
            Effort::Fast => "fast".into(),
            Effort::Level(l) => l.as_str().into(),
        });
        self.save_thread(cx);
        cx.notify();
    }

    /// The context chips' state for the composer.
    pub(super) fn context_now(&self, cx: &App) -> AgentContext {
        (self.context)(cx)
    }

    /// Suggested to-dos go to the To-dos tab, each once.
    pub(super) fn add_todos(&mut self, texts: Vec<String>, cx: &mut Context<Self>) {
        let new: Vec<String> = texts
            .into_iter()
            .filter(|t| self.added.insert(t.clone()))
            .collect();
        if !new.is_empty() {
            cx.emit(AgentPanelEvent::AddTodos(new));
            cx.notify();
        }
    }

    /// A suggested line kept for the project's memory (AG20: only Add writes).
    pub(super) fn remember(&mut self, line: String, cx: &mut Context<Self>) {
        let (Some(project), Some(paths)) = (
            self.told.project.as_ref().and_then(|f| f(cx)),
            cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()),
        ) else {
            return;
        };
        self.added.insert(line.clone());
        cx.notify();
        let text = line.clone();
        cx.spawn(async move |this, cx| {
            let added = cx
                .background_spawn(async move {
                    spectrum_ai::memory::Memory::new(&paths.data_dir, &project.id).add(&text)
                })
                .await;
            if let Err(err) = added {
                tracing::warn!(%err, "memory line not added");
                cx.update(|cx| crate::saving::say(&err.notice(), cx));
                let _ = this.update(cx, |this, _| this.added.remove(&line));
            }
            let _ = this.update(cx, |_, cx| told::refresh(cx));
        })
        .detach();
    }
}

/// The level shown for an effort, and its colour slot.
/// A thread's saved effort (`"default"`, `"fast"` or a level).
pub(crate) fn effort_of(word: &str) -> Option<Effort> {
    match word {
        "default" => Some(Effort::Default),
        "fast" => Some(Effort::Fast),
        _ => EffortLevel::ALL
            .into_iter()
            .find(|l| l.as_str() == word)
            .map(Effort::Level),
    }
}

pub(crate) fn effort_word(effort: Effort) -> (T, usize) {
    match effort {
        Effort::Default => (T::EffortRecommended, 2),
        Effort::Fast => (T::EffortFast, 1),
        Effort::Level(l) => (
            match l {
                EffortLevel::None => T::EffortNone,
                EffortLevel::Minimal => T::EffortMinimal,
                EffortLevel::Low => T::EffortLow,
                EffortLevel::Medium => T::EffortMedium,
                EffortLevel::High => T::EffortHigh,
                EffortLevel::Xhigh => T::EffortXhigh,
                EffortLevel::Max => T::EffortMax,
            },
            l.colour_slot(),
        ),
    }
}

fn picture(media: &str, bytes: &[u8], name: Option<String>) -> Picture {
    Picture {
        media_type: media.into(),
        data: base64::engine::general_purpose::STANDARD.encode(bytes),
        name,
    }
}

/// What a paste brings: pictures (PNG, JPEG, WebP, GIF) and copied picture files.
pub(super) fn pasted(item: &gpui_kit::ClipboardItem) -> (Vec<Picture>, Vec<PathBuf>) {
    use gpui_kit::{ClipboardEntry, ImageFormat};
    let mut pictures = Vec::new();
    let mut files = Vec::new();
    for entry in item.entries() {
        match entry {
            ClipboardEntry::Image(image) => {
                let media = match image.format {
                    ImageFormat::Png => "image/png",
                    ImageFormat::Jpeg => "image/jpeg",
                    ImageFormat::Webp => "image/webp",
                    ImageFormat::Gif => "image/gif",
                    _ => continue,
                };
                pictures.push(picture(media, &image.bytes, Some("Pasted picture".into())));
            }
            ClipboardEntry::ExternalPaths(paths) => files.extend(
                paths
                    .paths()
                    .iter()
                    .filter(|p| {
                        p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                            matches!(
                                e.to_lowercase().as_str(),
                                "png" | "jpg" | "jpeg" | "webp" | "gif"
                            )
                        })
                    })
                    .cloned(),
            ),
            ClipboardEntry::String(_) => {}
        }
    }
    (pictures, files)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{ClipboardItem, Image, ImageFormat};

    use super::*;
    use gpui_kit::{TestAppContext, VisualTestContext};
    use spectrum_theme::{ColourStyle, ThemeMode};
    use std::cell::RefCell;

    /// A panel on an empty project, and what it told the workspace.
    fn panel(
        cx: &mut TestAppContext,
    ) -> (
        Entity<AgentPanel>,
        Rc<RefCell<Vec<String>>>,
        tempfile::TempDir,
        &mut VisualTestContext,
    ) {
        cx.update(|cx| crate::init(ThemeMode::Light, ColourStyle::Spectrum, cx));
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let (panel, cx) = cx.add_window_view(|window, cx| {
            AgentPanel::new(root, Rc::new(|_| AgentContext::default()), window, cx)
        });
        let told: Rc<RefCell<Vec<String>>> = Rc::default();
        let sink = told.clone();
        cx.update(|_, cx| {
            cx.subscribe(&panel, move |_, event, _| match event {
                AgentPanelEvent::Failed(n) => sink.borrow_mut().push(n.detail.clone()),
                AgentPanelEvent::AddTodos(t) => sink.borrow_mut().extend(t.clone()),
                _ => {}
            })
            .detach();
        });
        cx.run_until_parked();
        (panel, told, dir, cx)
    }

    /// panels-31
    #[gpui_kit::test]
    fn one_bad_picture_leaves_the_others_and_is_told(cx: &mut TestAppContext) {
        let (panel, told, _dir, cx) = panel(cx);
        let good = || picture("image/png", &[1, 2, 3], None);
        panel.update(cx, |p, cx| {
            p.attach(vec![good(), picture("image/tiff", &[1], None)], cx);
            assert_eq!(p.pictures.len(), 1, "the good one went too");
        });
        assert!(told.take()[0].contains("PNG"));
        panel.update(cx, |p, cx| {
            p.attach((0..5).map(|_| good()).collect(), cx);
            assert_eq!(p.pictures.len(), 4);
        });
        assert!(told.take()[0].contains("Up to 4"));
    }

    /// panels-31: what the header shows is what the thread's file says.
    #[gpui_kit::test]
    fn a_new_threads_file_has_the_persona_and_effort_shown(cx: &mut TestAppContext) {
        let (panel, _, dir, cx) = panel(cx);
        let say = |p: &mut AgentPanel, cx: &mut Context<AgentPanel>| {
            p.thread.messages = vec![thread::ChatMessage::new(true, "Hello", None)];
            p.save_thread(cx);
        };
        let high = Effort::Level(EffortLevel::High);
        panel.update(cx, |p, cx| {
            say(p, cx);
            p.told.persona = Some(spectrum_ai::personas::Persona {
                id: "reviewer".into(),
                name: "Reviewer".into(),
                colour: "blue".into(),
                prompt: "Read it.".into(),
            });
            p.persona_picked(cx);
            p.set_effort(high, cx);
        });
        cx.run_until_parked();
        let read = |id: &str| thread::load(dir.path(), id, spectrum_ui::Locale::EnAu).unwrap();
        let first = panel.update(cx, |p, _| p.thread.id.clone());
        assert_eq!(read(&first).effort.as_deref(), Some("high"));
        panel.update(cx, |p, cx| {
            p.new_thread(cx);
            assert_eq!(p.effort, high);
            say(p, cx);
        });
        cx.run_until_parked();
        let second = panel.update(cx, |p, _| p.thread.id.clone());
        assert_ne!(first, second);
        let kept = read(&second);
        assert_eq!(kept.persona.as_deref(), Some("reviewer"));
        assert_eq!(kept.effort.as_deref(), Some("high"));
    }

    /// panels-31
    #[gpui_kit::test]
    fn a_task_from_elsewhere_keeps_what_was_typed(cx: &mut TestAppContext) {
        let (panel, _, _dir, cx) = panel(cx);
        panel.update_in(cx, |p, window, cx| {
            p.input
                .update(cx, |i, cx| i.set_value("my own words", window, cx));
            p.take_task("Fix it.", "a-skill", None, false, None, window, cx);
            assert_eq!(p.message(cx), "Fix it.\n\nmy own words");
            // a task nobody touched gives way to the next
            p.input.update(cx, |i, cx| i.set_value("", window, cx));
            p.set_message("One.", window, cx);
            p.set_message("Two.", window, cx);
            assert_eq!(p.message(cx), "Two.");
        });
    }

    /// panels-31
    #[gpui_kit::test]
    fn a_suggested_todo_is_added_once(cx: &mut TestAppContext) {
        let (panel, told, _dir, cx) = panel(cx);
        for _ in 0..2 {
            panel.update(cx, |p, cx| p.add_todos(vec!["Check the units".into()], cx));
        }
        assert_eq!(told.take(), ["Check the units"]);
    }

    #[test]
    fn a_pasted_picture_is_kept_and_text_is_left_to_the_box() {
        let item = ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, vec![1, 2, 3]));
        let (pictures, files) = super::pasted(&item);
        assert_eq!(files.len(), 0);
        assert_eq!(pictures.len(), 1);
        assert_eq!(pictures[0].media_type, "image/png");
        assert_eq!(pictures[0].data, "AQID");
        let svg = ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Svg, vec![1]));
        assert_eq!(super::pasted(&svg).0, Vec::new());
        assert_eq!(
            super::effort_of("high"),
            Some(spectrum_ai::Effort::Level(spectrum_ai::EffortLevel::High))
        );
        assert_eq!(super::effort_of("fast"), Some(spectrum_ai::Effort::Fast));
        let text = ClipboardItem::new_string("words".into());
        assert_eq!(super::pasted(&text), (Vec::new(), Vec::new()));
    }
}
