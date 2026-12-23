//! The Assistant panel (Blueprint 5; 2.8's Composer card at the foot of the editor column): a chat
//! about the open file, its selection and compile log, streamed as it is written and drawn as
//! Markdown; the quick actions (Polish, Rewrite, Restructure, Translate) and Explain/Fix for the
//! log. Edits come back as SEARCH/REPLACE blocks, which the workspace shows in the editor as hunks to
//! accept or reject. The words of every request are `spectrum_ai::assistant`'s.

mod chats;
pub(crate) mod markdown;
pub(crate) mod maths;
mod review;
#[cfg(test)]
mod tests;
pub(crate) mod told;
mod view;

pub use review::ReviewKey;
pub use told::ProjectFn;

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use futures::StreamExt as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle,
    Subscription, Task, Window,
};
use spectrum_ai::assistant::{self, Ask, Context as AskContext, Said, SearchReplace};
use spectrum_ai::{
    CancellationToken, EventStream, LlmError, ModelRole, Request, StopReason, StreamEvent,
};
use spectrum_core::AppPaths;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::input::{InputEvent, InputState, TextareaState};
use spectrum_ui::{Message as _, tr, tr_fill};

use markdown::Block;

use crate::agent::thread as agent_thread;

/// Where a request's answer comes from: the provider the settings name for `role` (see
/// [`provider_source`]), or a scripted model in a test.
pub type Source = Rc<dyn Fn(ModelRole, Request) -> EventStream>;

/// What a request is about, read from the workspace when one is sent.
pub type ContextFn = Rc<dyn Fn(&App) -> Option<AskContext>>;

/// The selection chip's words ("main.tex · 3 lines selected"), when there is a selection.
pub type SelectionFn = Rc<dyn Fn(&App) -> Option<String>>;

pub enum AssistantEvent {
    /// A question was sent: whether the editor is used from here on decides if its answer may move there.
    Asked,
    /// The answer of message `entry` holds edits for the file at `path`: place them in the file as
    /// it is now (in the selection first, where one was sent).
    Edits {
        entry: usize,
        path: String,
        blocks: Vec<SearchReplace>,
        selection: Option<Range<usize>>,
    },
    /// The panel's close button.
    Close,
    /// Open this project file in the editor (the `AGENTS.md` chip).
    OpenFile(String),
    /// Show the Project instructions sheet (`AGENTS.md`, memory, other agents' files).
    ShowInstructions,
    /// The header's References Helper tab.
    ShowReferences,
    /// A task for the Spectrum agent (Translate's Whole project, A2).
    AgentTask(String),
    /// This chat goes on in the Spectrum agent, as a thread there (A5).
    ContinueInAgent(String),
    /// Review side by side (A4, 2.8's Review diff): the edits of message `entry` still waiting in the editor go
    /// to the agent's review.
    ReviewEdits(usize),
    /// A review key on the review bar, for the changes shown in the editor (AX3).
    Review(ReviewKey),
    /// The chat couldn't be saved: a notice, once a chat.
    Failed(spectrum_core::UserNotice),
}

/// One message of the chat.
// independent marks of one message, not a state machine
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Entry {
    pub user: bool,
    pub text: String,
    /// The answer's words as blocks, kept up to date while it streams.
    pub blocks: Vec<Block>,
    /// Those words as written, without the edits: what Copy copies.
    pub prose: String,
    /// Blocks of edits still being written.
    pub preparing: bool,
    pub error: bool,
    /// The answer stopped at the model's output limit (2.8's note).
    pub cut: bool,
    /// What became of its edits.
    pub note: Option<String>,
    /// Its edits wait in the editor: Review side by side is offered.
    pub review: bool,
}

impl Entry {
    fn user(text: String) -> Self {
        Self {
            user: true,
            text,
            blocks: Vec::new(),
            prose: String::new(),
            preparing: false,
            error: false,
            cut: false,
            note: None,
            review: false,
        }
    }
}

enum MathsState {
    Drawing,
    /// The picture and its size in pixels, known before GPUI decodes it, so the thread's height
    /// is right in the frame it arrives and the scroll to the foot lands there.
    Ready(Arc<gpui_kit::Image>, (f32, f32)),
    Failed,
}

struct Running {
    entry: usize,
    ask: Ask,
    path: String,
    selection: Option<Range<usize>>,
    cancel: CancellationToken,
    _task: Task<()>,
}

// independent facts of the panel, not a state machine
#[allow(clippy::struct_excessive_bools)]
pub struct AssistantPanel {
    focus_handle: FocusHandle,
    /// The review bar's focus, and how many changes the editor shows (AX3).
    review_focus: FocusHandle,
    pub(crate) changes: usize,
    /// The panel was too short for all of it when last drawn (`view.rs`).
    short: bool,
    input: Entity<TextareaState>,
    pub(crate) entries: Vec<Entry>,
    /// Counts the chats shown: with it the workspace tells one chat's answers from the next one's,
    /// which have the same numbers.
    pub(crate) chat_no: u64,
    running: Option<Running>,
    /// Send the selection with the message (2.8's chip, on by default).
    use_selection: bool,
    context: ContextFn,
    selection: SelectionFn,
    source: Source,
    typst: Option<PathBuf>,
    maths: HashMap<String, MathsState>,
    /// The document didn't build after an applied change: offer Fix with AI.
    fix_offer: bool,
    /// The effort of the last request and what this chat has cost (Blueprint 5's header status).
    effort: Option<spectrum_ai::Effort>,
    /// What the answers that came with a cost add up to.
    spent: Option<f64>,
    scroll: ScrollHandle,
    /// The persona, a `/` skill and the project's notes (session 6g).
    told: told::Told,
    /// The chat as kept with the project, the others, and the model menu (A7, A9, A15).
    chats: chats::Chats,
    /// History's search field (A7).
    history_search: Entity<InputState>,
    /// Translate's scope: the whole project (the agent's) rather than the selection or file.
    pub(crate) translate_project: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<AssistantEvent> for AssistantPanel {}

impl Focusable for AssistantPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl AssistantPanel {
    pub fn new(
        context: ContextFn,
        selection: SelectionFn,
        source: Source,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 6)
                .submit_on_enter(true)
                .placeholder(tr(cx, T::AssistantPlaceholder))
        });
        let history_search =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(cx, T::SearchChats)));
        let subscriptions =
            vec![
                cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                    match event {
                        InputEvent::PressEnter { shift: false, .. } => this.send_typed(window, cx),
                        InputEvent::Change => this.typed_changed(cx),
                        _ => {}
                    }
                }),
                cx.subscribe(&history_search, |_, _, _: &InputEvent, cx| cx.notify()),
            ];
        Self {
            history_search,
            focus_handle: cx.focus_handle(),
            review_focus: cx.focus_handle(),
            changes: 0,
            short: false,
            input,
            entries: Vec::new(),
            chat_no: 0,
            running: None,
            use_selection: true,
            context,
            selection,
            source,
            typst: None,
            maths: HashMap::new(),
            fix_offer: false,
            effort: None,
            spent: None,
            scroll: ScrollHandle::new(),
            told: told::Told::default(),
            chats: chats::Chats::default(),
            translate_project: false,
            _subscriptions: subscriptions,
        }
    }

    /// The Typst that draws display maths (the bundled one), once the engines are found.
    pub fn set_typst(&mut self, typst: Option<PathBuf>) {
        self.typst = typst;
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn focus_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn send_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().trim().to_owned();
        // Return in the `/` menu picks its first skill
        if let Some(first) = self.slash_matches().into_iter().next() {
            self.pick_skill(first.id, window, cx);
            return;
        }
        let text = if text.is_empty() && self.told.skill.is_some() {
            "Follow the skill’s instructions for this file.".to_owned()
        } else {
            text
        };
        if text.is_empty() || self.running.is_some() {
            return;
        }
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.send(Ask::Chat(text), cx);
    }

    /// A quick action with what's typed in the box as its note.
    pub(crate) fn quick(
        &mut self,
        action: assistant::QuickAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.running.is_some() {
            return;
        }
        let note = self.input.read(cx).value().trim().to_owned();
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        // the whole project is the agent's work: it reads and edits every file
        if let (true, assistant::QuickAction::Translate(to)) = (self.translate_project, &action) {
            let path = (self.context)(cx).map(|c| c.path).unwrap_or_default();
            cx.emit(AssistantEvent::AgentTask(
                assistant::translate_project_prompt(&path, to, &note),
            ));
            return;
        }
        self.send(Ask::Quick { action, note }, cx);
    }

    /// Sends a request about the open file as it is now.
    pub fn send(&mut self, ask: Ask, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        let Some(mut context) = (self.context)(cx) else {
            self.say_error(tr(cx, T::OpenFileFirst), cx);
            return;
        };
        if !self.use_selection {
            context.selection = None;
        }
        let selection = context
            .selection
            .clone()
            .filter(|r| !context.text[r.clone()].trim().is_empty());
        context.selection.clone_from(&selection);
        if matches!(ask, Ask::ExplainLog | Ask::FixLog) && context.compile_log.trim().is_empty() {
            self.say_error(tr(cx, T::NoCompileLog), cx);
            return;
        }
        self.fix_offer = false;
        let history: Vec<Said> = self
            .entries
            .iter()
            .filter(|e| !e.error && !e.text.is_empty())
            .map(|e| Said {
                user: e.user,
                text: e.text.clone(),
            })
            .collect();
        let settings = cx
            .try_global::<crate::shell::Paths>()
            .and_then(|p| spectrum_core::settings::load_app_settings(&p.0.settings_file()).ok());
        self.read_models(cx);
        let effort = if settings.is_some() {
            self.chat_effort()
        } else {
            spectrum_ai::Effort::Default
        };
        self.effort = Some(effort);
        context.instructions = self.told_instructions(settings.as_ref());
        // a `/` skill goes with this request only
        self.told.skill = None;
        let mut request = assistant::request(&ask, &context, &history, effort);
        request.model = self.chat_model();
        let cancel = request.cancel.clone();
        self.entries
            .push(Entry::user(ask.label(selection.is_some())));
        self.entries.push(Entry {
            user: false,
            ..Entry::user(String::new())
        });
        let entry = self.entries.len() - 1;
        let stream = (self.source)(ModelRole::Main, request);
        let task = cx.spawn(async move |this, cx| {
            let mut stream = stream;
            while let Some(event) = stream.next().await {
                let alive = this.update(cx, |this, cx| this.heard(entry, event, cx));
                if alive.is_err() {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| this.finished(entry, cx));
        });
        self.running = Some(Running {
            entry,
            ask,
            path: context.path,
            selection,
            cancel,
            _task: task,
        });
        cx.emit(AssistantEvent::Asked);
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    /// Stops the answer being written; the question and what it said so far stay, in the kept chat too.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if self.cut_off(cx) {
            self.save_chat(cx);
        }
    }

    /// Stops the answer being written, if one is.
    fn cut_off(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(running) = self.running.take() else {
            return false;
        };
        running.cancel.cancel();
        if let Some(entry) = self.entries.get_mut(running.entry) {
            entry.preparing = false;
            if entry.text.is_empty() {
                entry.text = tr(cx, T::Stopped).into();
                entry.error = true;
            }
        }
        cx.notify();
        true
    }

    pub fn new_chat(&mut self, cx: &mut Context<Self>) {
        self.stop(cx);
        self.entries.clear();
        self.chat_no += 1;
        self.fix_offer = false;
        self.spent = None;
        let model = self.chats.thread.model.take();
        let effort = self.chats.thread.effort.take();
        // a new chat keeps the model and effort chosen last
        self.chats.thread = agent_thread::Thread {
            model,
            effort,
            ..agent_thread::Thread::default()
        };
        self.chats.reset_base();
        cx.notify();
    }

    fn say_error(&mut self, text: &str, cx: &mut Context<Self>) {
        self.entries.push(Entry {
            user: false,
            text: text.to_owned(),
            error: true,
            ..Entry::user(String::new())
        });
        cx.notify();
    }

    fn heard(&mut self, entry: usize, event: StreamEvent, cx: &mut Context<Self>) {
        if self.running.as_ref().is_none_or(|r| r.entry != entry) {
            return;
        }
        let Some(e) = self.entries.get_mut(entry) else {
            return;
        };
        match event {
            StreamEvent::TextDelta(text) => {
                e.text.push_str(&text);
                self.reparse(entry, cx);
                crate::foot::follow(&self.scroll);
            }
            StreamEvent::Stop { reason, message } => {
                // a provider that sent its answer whole
                if e.text.is_empty() && !message.text.is_empty() {
                    e.text = message.text;
                    self.reparse(entry, cx);
                }
                if let Some(e) = self.entries.get_mut(entry) {
                    e.cut = reason == StopReason::MaxTokens;
                }
            }
            StreamEvent::Error(error) => {
                if error != LlmError::Cancelled {
                    e.text = tr_fill(cx, T::RequestFailed, &[("error", &error.words())]);
                    e.error = true;
                    e.blocks = markdown::parse(&e.text);
                }
            }
            StreamEvent::Usage(usage) => {
                if let Some(cost) = usage.cost {
                    *self.spent.get_or_insert(0.) += cost;
                }
            }
            StreamEvent::ReasoningDelta(_)
            | StreamEvent::ToolCall(_)
            | StreamEvent::Retrying { .. } => {}
        }
        cx.notify();
    }

    fn reparse(&mut self, entry: usize, cx: &mut Context<Self>) {
        let Some(e) = self.entries.get_mut(entry) else {
            return;
        };
        let answer = assistant::parse_answer(&e.text);
        e.preparing = answer.open_block;
        e.blocks = markdown::parse(&answer.prose);
        e.prose = answer.prose;
        for tex in markdown::display_maths(&e.blocks) {
            self.draw_maths(tex, cx);
        }
    }

    fn finished(&mut self, entry: usize, cx: &mut Context<Self>) {
        let Some(running) = self.running.take_if(|r| r.entry == entry) else {
            return;
        };
        let Some(e) = self.entries.get_mut(entry) else {
            return;
        };
        e.preparing = false;
        let failed = e.error;
        // a failed answer's question too
        self.save_chat(cx);
        if failed {
            cx.notify();
            return;
        }
        let Some(e) = self.entries.get_mut(entry) else {
            return;
        };
        crate::foot::follow(&self.scroll);
        let answer = assistant::parse_answer(&e.text);
        if answer.blocks.is_empty() {
            if running.ask.wants_edits() {
                e.note = Some(tr(cx, T::NoChangesOffered).into());
            } else if e.text.trim().is_empty() {
                e.text = tr(cx, T::EmptyAnswer).into();
                e.error = true;
                e.blocks = markdown::parse(&e.text);
            }
        } else {
            // the history keeps the words, not the blocks
            cx.emit(AssistantEvent::Edits {
                entry,
                path: running.path,
                blocks: answer.blocks,
                selection: running.selection,
            });
        }
        cx.notify();
    }

    /// Says what became of an answer's edits (the workspace placed them in the editor).
    pub fn note_edits(
        &mut self,
        entry: usize,
        placed: usize,
        unplaced: usize,
        repeated: usize,
        file: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(e) = self.entries.get_mut(entry) else {
            return;
        };
        let said = |n: usize, one: T, many: T| {
            (n > 0).then(|| {
                tr_fill(
                    cx,
                    if n == 1 { one } else { many },
                    &[("n", &n), ("file", &file)],
                )
            })
        };
        let note = [
            said(placed, T::PlacedOne, T::PlacedMany),
            said(repeated, T::RepeatedOne, T::RepeatedMany),
            said(unplaced, T::UnplacedOne, T::UnplacedMany),
        ]
        .into_iter()
        .flatten()
        .reduce(|first, second| {
            tr_fill(
                cx,
                T::TwoSentences,
                &[("first", &first), ("second", &second)],
            )
        })
        .unwrap_or_default();
        e.note = Some(note);
        e.review = placed > 0;
        crate::foot::follow(&self.scroll);
        cx.notify();
    }

    /// None of the answer's edits wait in the editor any more (each accepted or rejected there).
    pub fn edits_settled(&mut self, entry: usize, cx: &mut Context<Self>) {
        if let Some(e) = self.entries.get_mut(entry) {
            e.review = false;
            cx.notify();
        }
    }

    /// The answer's edits went to the agent's review (`moved`: how many; none when they were settled already).
    pub fn edits_moved(&mut self, entry: usize, moved: usize, cx: &mut Context<Self>) {
        let Some(e) = self.entries.get_mut(entry) else {
            return;
        };
        e.review = false;
        e.note = Some(match moved {
            0 => tr(cx, T::AlreadySettled).into(),
            1 => tr(cx, T::MovedOne).into(),
            n => tr_fill(cx, T::MovedMany, &[("n", &n)]),
        });
        cx.notify();
    }

    /// The document doesn't build after applied changes (Settings: compile after apply, offer a
    /// fix): a card with Fix with AI, never sent by itself.
    pub fn offer_fix(&mut self, cx: &mut Context<Self>) {
        self.fix_offer = true;
        crate::foot::follow(&self.scroll);
        cx.notify();
    }

    fn draw_maths(&mut self, tex: String, cx: &mut Context<Self>) {
        let hex = hex_of(cx.global::<SpectrumTheme>().text);
        let key = format!("{hex}{tex}");
        if self.maths.contains_key(&key) {
            return;
        }
        let Some(typst) = self.typst.clone() else {
            self.maths.insert(key, MathsState::Failed);
            return;
        };
        self.maths.insert(key.clone(), MathsState::Drawing);
        let drawing = cx.background_executor().spawn(async move {
            let typst_maths =
                maths::tex_to_typst(&tex).ok_or_else(|| "not translated".to_owned())?;
            maths::render(&typst, &maths::document(&typst_maths, &hex))
        });
        cx.spawn(async move |this, cx| {
            let state = match drawing.await {
                Ok(svg) => match maths::svg_size(&svg) {
                    Some(size) => MathsState::Ready(
                        Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Svg, svg)),
                        size,
                    ),
                    None => MathsState::Failed,
                },
                Err(err) => {
                    tracing::debug!(%err, "display maths shown as its source");
                    MathsState::Failed
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.maths.insert(key, state);
                // a drawn formula is taller than its source
                crate::foot::follow(&this.scroll);
                cx.notify();
            });
        })
        .detach();
    }

    fn maths_view(&self, tex: &str, theme: &SpectrumTheme) -> markdown::MathsView {
        match self.maths.get(&format!("{}{tex}", hex_of(theme.text))) {
            Some(MathsState::Ready(image, size)) => {
                markdown::MathsView::Image(image.clone(), *size)
            }
            _ => markdown::MathsView::Source,
        }
    }
}

/// A colour as `#rrggbb`, for Typst.
pub(crate) fn hex_of(colour: gpui_kit::Hsla) -> String {
    let c = gpui_kit::Rgba::from(colour);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))
}

/// The provider the settings name for each role, keys from the keystore (both read off the UI
/// thread for every request, so a change in Settings counts at once).
pub fn provider_source(paths: Option<AppPaths>, locale: spectrum_ui::Locale) -> Source {
    Rc::new(move |role, request| {
        let paths = paths.clone();
        let (tx, rx) = futures::channel::mpsc::unbounded();
        let pump = crate::runtime::spawn_until_dropped(async move {
            let found = tokio::task::spawn_blocking(move || -> Result<_, String> {
                let paths = paths.ok_or_else(|| T::NoSettings.text(locale).to_owned())?;
                let settings = spectrum_core::settings::load_app_settings(&paths.settings_file())
                    .map_err(|e| e.notice().detail)?;
                let keys = spectrum_core::keystore::KeyStore::new(
                    spectrum_core::keystore::SystemSecretStore::new(&paths),
                );
                let config = spectrum_ai::role_config(&settings, role, &keys)
                    .map_err(|e| e.notice().detail)?;
                Ok(config)
            })
            .await;
            let config = match found {
                Ok(Ok(config)) => config,
                Ok(Err(message)) => {
                    let _ = tx.unbounded_send(StreamEvent::Error(LlmError::NoAnswer(message)));
                    return;
                }
                Err(_) => return,
            };
            let mut config = config;
            if let Some(model) = request.model.clone().filter(|m| !m.trim().is_empty()) {
                config.model = model;
            }
            let mut stream = spectrum_ai::LlmClient::new().stream(config, request);
            while let Some(event) = stream.next().await {
                if tx.unbounded_send(event).is_err() {
                    break;
                }
            }
        });
        // the pump runs while the stream is read; its own end is not an event
        futures::stream::select(rx.map(Some), futures::stream::once(pump).map(|_| None))
            .filter_map(futures::future::ready)
            .boxed()
    })
}
