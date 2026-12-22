//! Sending to the agent: a message, a start-screen task, steering while it runs, Stop and Continue; the
//! turn's events as they come and its result kept in the thread; the plan and question cards' answers.

use std::time::Instant;

use gpui_kit::{App, AppContext as _, Context, Window};
use spectrum_ai::CancellationToken;
use spectrum_ai::agent::{
    AgentEvent, HistoryMessage, OpenDraft, PlanEntry, ProposedKind, ToolContext, Turn,
};
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::input::TextareaState;
use spectrum_ui::tr_fill;

use super::panel::{AgentPanel, AgentPanelEvent, Next, PlanDraft, Running};
use super::run::{self, SteerQueue};
use super::thread::{
    self, ChatMessage, Meta, PlanItem, StoredAsk, StoredChange, StoredSaid, StoredStep, StoredUsage,
};
use super::transcript::{self, LiveRun};
use crate::assistant::told;

impl AgentPanel {
    pub(super) fn send_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(first) = told::slash_matches(&self.told).into_iter().next() {
            told::pick_skill(self, first.id, window, cx);
            return;
        }
        let text = self.input.read(cx).value().trim().to_owned();
        if self.running.is_some() {
            // it waits in the queue, for Steer now or the next turn (AG15)
            if !text.is_empty() {
                self.queue_message(text, cx);
                self.input.update(cx, |i, cx| i.set_value("", window, cx));
            }
            return;
        }
        let text = if text.is_empty() && self.told.skill.is_some() {
            "Follow the skill’s instructions for this project.".to_owned()
        } else {
            text
        };
        if text.is_empty() {
            return;
        }
        self.input.update(cx, |i, cx| i.set_value("", window, cx));
        self.send(text, &Next::default(), cx);
    }

    /// A start-screen task: its skill picked, its words sent.
    pub(super) fn start_task(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = super::view::TASKS.get(ix) else {
            return;
        };
        let has = self.told.skills.iter().any(|s| s.id == task.skill);
        self.set_message(task.prompt, window, cx);
        if has {
            told::pick_skill(self, task.skill.to_owned(), window, cx);
            self.input
                .update(cx, |i, cx| i.set_value(task.prompt.to_owned(), window, cx));
        }
    }

    /// Sends a message to the thread and runs a turn.
    #[allow(clippy::too_many_lines, reason = "the turn's switches, one by one")]
    pub(super) fn send(&mut self, text: String, next: &Next, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        self.open_task = gpui_kit::Task::ready(());
        let ctx = (self.context)(cx);
        let settings = cx
            .try_global::<crate::shell::Paths>()
            .and_then(|p| spectrum_core::settings::load_app_settings(&p.0.settings_file()).ok());
        let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
        let first = !self.thread.messages.iter().any(ChatMessage::user);
        thread::dismiss_ask(&mut self.thread.messages);
        let (approved, plan_open, each_file) = thread::plan_of(&self.thread.messages);
        let mut meta = Meta {
            pictures: self
                .pictures
                .iter()
                .filter(|p| p.data.len() < 300_000)
                .map(|p| format!("data:{};base64,{}", p.media_type, p.data))
                .collect(),
            ..Meta::default()
        };
        if let Some(plan) = &next.plan {
            meta.plan = Some(plan.clone());
            meta.each_file = next.each_file;
        }
        if !next.resume {
            self.thread
                .messages
                .push(ChatMessage::new(true, text.clone(), Some(meta)));
        }
        let conversation = self.kept.take();
        let history = if conversation.is_some() {
            Vec::new()
        } else {
            let said = thread::history(&self.thread.messages);
            let upto = said.len().saturating_sub(usize::from(!next.resume));
            said[..upto]
                .iter()
                .map(|(assistant, text)| HistoryMessage {
                    assistant: *assistant,
                    text: text.clone(),
                })
                .collect()
        };
        let resume_note = self
            .thread
            .messages
            .iter()
            .rev()
            .find(|m| !m.user())
            .map(|m| thread::resume_note(&m.meta()))
            .unwrap_or_default();
        let mut prompt = if next.resume && conversation.is_none() && !resume_note.is_empty() {
            resume_note
        } else {
            text
        };
        // a research session's papers are text from outside, marked as such
        if let Some(session) = self.research.take() {
            prompt.push_str("\n\n[Research session]\n");
            prompt.push_str(&spectrum_ai::agent::untrusted("research session", &session));
        }
        let plan: Vec<PlanEntry> = next
            .plan
            .clone()
            .or_else(|| plan_open.then_some(approved))
            .unwrap_or_default()
            .into_iter()
            .map(|p| PlanEntry {
                completed: p.status == "completed",
                content: p.content,
            })
            .collect();
        let skill_block = self
            .told
            .skill
            .take()
            .map(|(id, body)| spectrum_ai::personas::user_instructions("", Some((&id, &body))))
            .unwrap_or_default();
        let turn = Turn {
            project_root: Some(self.root.clone()),
            active_path: ctx.active_path.clone().filter(|_| self.chips.file),
            task: "custom".into(),
            prompt,
            selection: ctx
                .selection
                .clone()
                .filter(|_| self.chips.selection)
                .map(|(text, _)| text),
            compile_log: (self.chips.log && !ctx.compile_log.is_empty())
                .then(|| ctx.compile_log.clone()),
            effort: self.effort,
            history,
            instructions: spectrum_ai::personas::user_instructions(
                &told::persona_text(&self.told, settings.as_ref()),
                None,
            ),
            skill_block,
            drafts: thread::open_changes(&self.thread.messages)
                .into_iter()
                .map(|c| OpenDraft {
                    path: c.path,
                    original: c.original,
                    proposed: c.proposed,
                    deleted: c.deleted,
                })
                .collect(),
            context: ToolContext {
                main_file: ctx.main_file.clone(),
                engine: ctx.engine.clone(),
                todos: if self.chips.todos && first {
                    ctx.todos.clone()
                } else {
                    Vec::new()
                },
                ..ToolContext::default()
            },
            toolchain: self.toolchain.clone(),
            verify: true,
            plan_first: self.plan_first && next.plan.is_none(),
            plan,
            each_file: next.each_file || (each_file && next.plan.is_none()),
            resume: next.resume && conversation.is_some(),
            images: std::mem::take(&mut self.pictures),
            ..Turn::default()
        };
        let cancel = CancellationToken::new();
        let steer = SteerQueue::default();
        let link = self.told.project.as_ref().and_then(|f| f(cx));
        let (mut events, ended) = run::start(run::Start {
            turn,
            model: self.model.clone(),
            model_id: Some(self.model_now().to_owned()).filter(|m| *m != self.settings_model),
            paths,
            link,
            conversation,
            cancel: cancel.clone(),
            steer: steer.clone(),
            locale: spectrum_ui::locale(cx),
        });
        let task = cx.spawn(async move |this, cx| {
            // the turn starts when its future is first polled: both go at once
            let pump = async {
                while let Some(event) = events.recv().await {
                    if this.update(cx, |this, cx| this.heard(event, cx)).is_err() {
                        return;
                    }
                }
            };
            let ((), ended) = futures::future::join(pump, Box::pin(ended)).await;
            let _ = this.update(cx, |this, cx| this.finished(ended, cx));
        });
        self.fix_offer = false;
        self.plan = PlanDraft::default();
        self.running = Some(Running {
            live: LiveRun::new(spectrum_ui::locale(cx)),
            cancel,
            steer,
            began: Instant::now(),
            stopping: false,
            task,
        });
        self.save_thread(cx);
        self.scroll.scroll_to_bottom();
        cx.emit(AgentPanelEvent::Changed);
        cx.notify();
    }

    fn heard(&mut self, event: AgentEvent, cx: &mut Context<Self>) {
        if let AgentEvent::User {
            text,
            steered: true,
        } = &event
            && super::queue::heard(&mut self.queue, text)
        {
            self.save_queue(cx);
        }
        if let Some(running) = &mut self.running {
            running.live.add(event);
            self.scroll.scroll_to_bottom();
            cx.notify();
        }
    }

    /// Stop: what the turn prepared and said is kept (AG14).
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(running) = &mut self.running {
            running.cancel.cancel();
            running.stopping = true;
            cx.notify();
        }
    }

    /// The project closes: what runs is stopped, and the panel stays until each turn has ended, so what it
    /// did is in the thread (with Continue) or in the local session's transcript.
    pub(crate) fn leave(&mut self, cx: &mut Context<Self>) {
        self.stop(cx);
        let mut turns = self.local_leave(cx);
        if let Some(running) = &mut self.running {
            turns.push(std::mem::replace(
                &mut running.task,
                gpui_kit::Task::ready(()),
            ));
        }
        if turns.is_empty() {
            return;
        }
        let panel = cx.entity();
        cx.spawn(async move |_, _| {
            futures::future::join_all(turns).await;
            drop(panel);
        })
        .detach();
    }

    /// Continue a run that ended before its answer.
    pub(super) fn continue_run(&mut self, cx: &mut Context<Self>) {
        self.send(
            String::new(),
            &Next {
                resume: true,
                ..Next::default()
            },
            cx,
        );
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the turn's result kept field by field"
    )]
    fn finished(&mut self, ended: Result<run::Ended, String>, cx: &mut Context<Self>) {
        let Some(mut running) = self.running.take() else {
            return;
        };
        let mut next = None;
        running.live.end();
        let ms = u64::try_from(running.began.elapsed().as_millis()).unwrap_or(u64::MAX);
        let message = match ended {
            Err(err) => {
                // a failed request: what was handed over waits again
                for q in &mut self.queue {
                    q.steering = false;
                }
                ChatMessage::new(
                    false,
                    tr_fill(cx, T::RequestFailed, &[("error", &err)]),
                    Some(Meta {
                        error: true,
                        ms: Some(ms),
                        ..Meta::default()
                    }),
                )
            }
            Ok(run::Ended {
                result,
                conversation,
            }) => {
                self.kept.keep(conversation);
                let stopped = running.stopping
                    || result.incomplete == Some(spectrum_ai::agent::Incomplete::Stopped);
                let (text, error) = thread::turn_reply(
                    result.ok || result.incomplete.is_some(),
                    &result.reply,
                    stopped,
                    !result.changes.is_empty(),
                    spectrum_ui::locale(cx),
                );
                // messages steered too late wait again; after a turn that ended as it should, the next goes
                next = super::queue::after_turn(
                    &mut self.queue,
                    &result.unsent,
                    result.ok && result.incomplete.is_none() && result.ask.is_none() && !stopped,
                );
                let meta = Meta {
                    changes: result
                        .changes
                        .iter()
                        .map(|c| StoredChange {
                            file_path: c.path.clone(),
                            original: c.original.clone(),
                            proposed: Some(c.proposed.clone()),
                            deleted: c.kind == ProposedKind::Deleted,
                            ..StoredChange::default()
                        })
                        .collect(),
                    todos: result.todos.clone(),
                    steps: result
                        .steps
                        .iter()
                        .map(|s| StoredStep {
                            tool: s.tool.clone(),
                            about: s.about.clone(),
                            ok: s.ok,
                            ms: s.ms,
                            show: s.show.as_ref().and_then(|v| serde_json::to_value(v).ok()),
                            paused: s.paused,
                        })
                        .collect(),
                    says: result
                        .says
                        .iter()
                        .map(|s| StoredSaid {
                            before: s.before,
                            text: s.text.clone(),
                            user: s.user,
                        })
                        .collect(),
                    usage: result.usage.map(|u| StoredUsage {
                        input: u.input,
                        output: u.output,
                        cache_read: u.cache_read,
                        cache_write: u.cache_write,
                        context: u.context,
                        cost: u.cost,
                    }),
                    ms: Some(result.ms.max(1)),
                    error,
                    resume: result.incomplete.map(|i| {
                        use spectrum_ai::agent::Incomplete as I;
                        match i {
                            I::Failed => "failed",
                            I::Steps => "steps",
                            I::Budget => "budget",
                            I::Cut => "cut",
                            I::Stopped => "stopped",
                        }
                        .to_owned()
                    }),
                    ask: result.ask.as_ref().map(transcript::stored_ask),
                    plan: (!result.plan.is_empty()).then(|| transcript::plan_items(&result.plan)),
                    instructions: result.instructions.clone(),
                    ..Meta::default()
                };
                ChatMessage::new(false, text, Some(meta))
            }
        };
        self.thread.messages.push(message);
        super::queue::write(&mut self.thread, &self.queue);
        self.save_thread(cx);
        self.refresh_tray(cx);
        self.scroll.scroll_to_bottom();
        cx.emit(AgentPanelEvent::Changed);
        cx.notify();
        if let Some(text) = next {
            self.send(text, &Next::default(), cx);
        }
    }

    // ── plans and questions ──

    /// A question's choice or own words, or "Go on" to the next file.
    pub(super) fn answer_ask(&mut self, answer: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = thread::waiting_ask(&self.thread.messages) else {
            return;
        };
        let Some(text) = transcript::ask_answer(&ask, answer) else {
            return;
        };
        self.answer.update(cx, |i, cx| i.set_value("", window, cx));
        self.send(text, &Next::default(), cx);
    }

    /// The question's Cancel: it waits no more.
    pub(super) fn dismiss_ask(&mut self, cx: &mut Context<Self>) {
        thread::dismiss_ask(&mut self.thread.messages);
        self.save_thread(cx);
        cx.emit(AgentPanelEvent::Changed);
        cx.notify();
    }

    /// The plan's steps as the user left them: unticked ones out, or the edited text one step a line.
    pub(super) fn plan_steps(&self, steps: &[String], cx: &App) -> (Vec<String>, Vec<String>) {
        if let Some(editing) = &self.plan.editing {
            let edited: Vec<String> = editing
                .read(cx)
                .value()
                .lines()
                .map(|l| l.trim().trim_start_matches(['-', '*']).trim().to_owned())
                .filter(|l| !l.is_empty())
                .collect();
            return (edited, Vec::new());
        }
        let (kept, left): (Vec<_>, Vec<_>) = steps
            .iter()
            .enumerate()
            .partition(|(i, _)| !self.plan.unticked.contains(i));
        (
            kept.into_iter().map(|(_, s)| s.clone()).collect(),
            left.into_iter().map(|(_, s)| s.clone()).collect(),
        )
    }

    /// Approve and run, or approve and ask before each file (AG16).
    pub(super) fn approve_plan(&mut self, each_file: bool, cx: &mut Context<Self>) {
        let Some(StoredAsk::Plan { steps, .. }) = thread::waiting_ask(&self.thread.messages) else {
            return;
        };
        let (kept, left) = self.plan_steps(&steps, cx);
        if kept.is_empty() {
            return;
        }
        let changed = self.plan.editing.is_some() || !left.is_empty();
        let items = kept
            .into_iter()
            .map(|content| PlanItem {
                content,
                status: "pending".into(),
            })
            .collect();
        self.plan_first = false;
        self.send(
            thread::plan_prompt(&left, changed),
            &Next {
                plan: Some(items),
                each_file,
                resume: false,
            },
            cx,
        );
    }

    pub(super) fn edit_plan(
        &mut self,
        steps: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = steps
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.plan.unticked.contains(i))
            .map(|(_, s)| format!("- {s}"))
            .collect::<Vec<_>>()
            .join("\n");
        let editor = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 12));
        editor.update(cx, |e, cx| e.set_value(text, window, cx));
        self.plan.editing = Some(editor);
        cx.notify();
    }

    /// Save open steps as to-dos (AG26).
    pub(super) fn plan_to_todos(&mut self, cx: &mut Context<Self>) {
        let (plan, open, _) = thread::plan_of(&self.thread.messages);
        if open {
            cx.emit(AgentPanelEvent::AddTodos(
                plan.into_iter()
                    .filter(|p| p.status != "completed")
                    .map(|p| p.content)
                    .collect(),
            ));
        }
    }
}
