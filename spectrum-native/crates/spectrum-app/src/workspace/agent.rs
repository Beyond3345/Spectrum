//! The agent workspace in the workspace (session 6e): the panel in the PDF's place (the toolbar's Agent button,
//! with its dot, and the panel's PDF button go back and forth), the context a message is sent with, applying
//! the agent's changes (the open files' saves, the sitting's "Before AI changes" checkpoint, writes, deletions
//! to the Bin, then the compile and Fix with AI the settings ask for), Restore rows, suggested to-dos, and
//! every Send to agent: Review rows, a page of the PDF, a to-do.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement, Styled, Subscription, Task,
    Window, div, prelude::*, px,
};
use spectrum_ai::agent::{Model, Picture};
use spectrum_compile::CompileStatus;
use spectrum_core::todos::{Placement, TodoLink};
use spectrum_editor::insert::change_between;
use spectrum_editor::{EditKind, Transaction};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::{Tone, confirm, show_notice, tr, tr_fill};

use super::WorkspaceView;
use super::compile::slashed;
use crate::actions::ToggleAgent;
use crate::agent::handoff::{Located, located_prompt, page_prompt};
use crate::agent::thread::CheckpointMark;
use crate::agent::{AgentContext, AgentPanel, AgentPanelEvent, ApplyRequest, Dot, Write, hunks};

const CHECKPOINT_LABEL: &str = "Before AI changes";

pub(super) struct Agent {
    pub panel: Entity<AgentPanel>,
    pub open: bool,
    /// The compile after an apply, watched for Fix with AI.
    fix_watch: Option<Subscription>,
    /// The apply being written, and those waiting behind it.
    applying: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl WorkspaceView {
    pub fn agent(&self) -> Option<Entity<AgentPanel>> {
        self.agent.as_ref().map(|a| a.panel.clone())
    }

    pub fn agent_open(&self) -> bool {
        self.agent.as_ref().is_some_and(|a| a.open)
    }

    /// The Agent button's dot: running, waiting for an answer, or changes to review.
    pub fn agent_dot(&self, cx: &gpui_kit::App) -> Option<Dot> {
        self.agent.as_ref().and_then(|a| a.panel.read(cx).dot())
    }

    /// The dot's colour: the accent while running, amber while waiting, green with changes to review.
    pub(super) fn agent_dot_colour(
        &self,
        theme: &SpectrumTheme,
        cx: &gpui_kit::App,
    ) -> Option<gpui_kit::Hsla> {
        self.agent_dot(cx).map(|dot| match dot {
            Dot::Running => theme.accent,
            Dot::Waiting => theme.amber,
            Dot::Review => theme.green,
        })
    }

    /// The model agent turns run with (tests); the provider in Settings unless set first.
    pub fn set_agent_model(&mut self, model: Arc<dyn Model>, cx: &mut Context<Self>) {
        if let Some(a) = &self.agent {
            let m = model.clone();
            a.panel.update(cx, |p, _| p.set_model(m));
        }
        self.agent_model = Some(model);
    }

    /// What a message to the agent goes with: the open file, its selection, the log, the open to-dos.
    fn agent_context(&self, cx: &gpui_kit::App) -> AgentContext {
        let active = self.active();
        let selection = active.and_then(|doc| {
            let range = doc.editor.read(cx).selections().primary().range();
            if range.is_empty() {
                return None;
            }
            let buffer = doc.document.read(cx).buffer();
            let text = buffer.slice(range.clone()).to_string();
            let lines = buffer.offset_to_point(range.end.saturating_sub(1)).line
                - buffer.offset_to_point(range.start).line
                + 1;
            Some((
                text,
                tr_fill(
                    cx,
                    if lines == 1 {
                        T::SelectedLine
                    } else {
                        T::SelectedLines
                    },
                    &[("lines", &lines)],
                ),
            ))
        });
        let todos = self
            .todos
            .store
            .read(cx)
            .mine()
            .iter()
            .filter(|t| !t.done)
            .map(spectrum_core::todos::Todo::to_value)
            .collect();
        AgentContext {
            project_name: self.name.clone(),
            active_path: active.map(|d| slashed(&d.rel)),
            selection,
            compile_log: self.log.clone(),
            main_file: self.main_file.as_deref().map(slashed),
            engine: serde_json::to_value(self.engine())
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned)),
            todos,
            open_texts: self
                .docs
                .iter()
                .filter(|d| !d.deleted)
                .map(|d| (slashed(&d.rel), d.document.read(cx).buffer().text()))
                .collect(),
        }
    }

    fn ensure_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.agent.is_some() {
            return;
        }
        let weak = cx.entity().downgrade();
        let context = std::rc::Rc::new(move |cx: &gpui_kit::App| {
            weak.upgrade()
                .map(|w| w.read(cx).agent_context(cx))
                .unwrap_or_default()
        });
        let root = self.root.clone();
        let panel = cx.new(|cx| AgentPanel::new(root, context, window, cx));
        if let Some(model) = self.agent_model.clone() {
            panel.update(cx, |p, _| p.set_model(model));
        }
        let project = {
            let weak = cx.entity().downgrade();
            std::rc::Rc::new(move |cx: &gpui_kit::App| {
                weak.upgrade().map(|w| w.read(cx).project_link())
            })
        };
        panel.update(cx, |p, cx| p.set_project(project, cx));
        let toolchain = super::compile::toolchain(cx);
        let to = panel.downgrade();
        cx.spawn(async move |_, cx| {
            let found = toolchain.await;
            let _ = to.update(cx, |p, _| p.set_toolchain(found));
        })
        .detach();
        let subscription = cx.subscribe_in(&panel, window, Self::on_agent_event);
        self.agent = Some(Agent {
            panel,
            open: false,
            fix_watch: None,
            applying: Task::ready(()),
            _subscriptions: vec![subscription],
        });
    }

    /// Shows the agent workspace in the PDF's place (the PDF pane comes back if hidden), or the PDF again.
    pub fn set_agent_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure_agent(window, cx);
        if open {
            if self.grammar_open() {
                self.set_grammar_open(false, window, cx);
            }
            if self.insights_open() {
                self.set_insights_open(false, window, cx);
            }
            self.show_pdf_pane(cx);
        }
        if let Some(a) = &mut self.agent {
            a.open = open;
            if open {
                a.panel.update(cx, |p, cx| p.focus_input(window, cx));
            }
        }
        cx.notify();
    }

    pub(super) fn on_toggle_agent(
        &mut self,
        _: &ToggleAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = !self.agent_open();
        self.set_agent_open(open, window, cx);
    }

    /// Opens the agent with `text` in its message box (and pictures), for the user to read and send.
    pub fn send_to_agent(
        &mut self,
        text: &str,
        pictures: Vec<Picture>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_agent_open(true, window, cx);
        if let Some(a) = &self.agent {
            a.panel.update(cx, |p, cx| {
                p.set_message(text, window, cx);
                p.attach(pictures, cx);
            });
        }
    }

    fn on_agent_event(
        &mut self,
        _: &Entity<AgentPanel>,
        event: &AgentPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            AgentPanelEvent::ShowPdf => self.set_agent_open(false, window, cx),
            AgentPanelEvent::OpenFile(rel) => self.open(Path::new(rel), window, cx),
            AgentPanelEvent::ShowInstructions => self.show_instructions(window, cx),
            AgentPanelEvent::Apply(request) => self.apply_agent(request.clone(), window, cx),
            AgentPanelEvent::Restore(id) => Self::restore_checkpoint(*id, window, cx),
            AgentPanelEvent::AddTodos(texts) => {
                let n = texts.len();
                self.todos.store.update(cx, |s, cx| {
                    for t in texts {
                        s.add(t, None, None, Placement::Added, cx);
                    }
                });
                let notice = spectrum_core::UserNotice::new(
                    if n == 1 {
                        tr(cx, T::AddedTodo).to_owned()
                    } else {
                        tr_fill(cx, T::AddedTodos, &[("n", &n)])
                    },
                    "",
                );
                show_notice(window, cx, &notice, Tone::Success);
            }
            AgentPanelEvent::Changed => cx.notify(),
            AgentPanelEvent::Failed(notice) => show_notice(window, cx, notice, Tone::Error),
        }
    }

    /// Saves the open files, then the checkpoint asked for, then writes: open files change in their editor
    /// (one undo step) and are saved, others are written atomically, deletions go to the Bin. One apply at a
    /// time, in the order asked, as a second one may be worked out from the first one's text.
    fn apply_agent(&mut self, request: ApplyRequest, window: &mut Window, cx: &mut Context<Self>) {
        let Some(agent) = &mut self.agent else {
            return;
        };
        let before = std::mem::replace(&mut agent.applying, Task::ready(()));
        let (root, local) = (self.root.clone(), request.local);
        let apply = cx.spawn_in(window, async move |this, cx| {
            before.await;
            let Ok(saved) = this.update_in(cx, WorkspaceView::save_all) else {
                return;
            };
            saved.await;
            let mut mark = None;
            if request.checkpoint {
                let root = root.clone();
                let made = cx
                    .background_executor()
                    .spawn(async move {
                        spectrum_git::history::create(
                            &root,
                            CHECKPOINT_LABEL,
                            spectrum_git::history::Reason::BeforeAi,
                        )
                    })
                    .await;
                match made {
                    Ok(created) => {
                        mark = Some(CheckpointMark {
                            id: created.checkpoint.id,
                            number: created.checkpoint.number,
                            label: created.checkpoint.label,
                            created_at: created.checkpoint.created_at,
                        });
                    }
                    Err(err) => {
                        // 2.8 applied nothing without its checkpoint
                        let _ = this.update_in(cx, |this, window, cx| {
                            show_notice(window, cx, &err.notice(), Tone::Error);
                            this.agent_applied(local, Err(err.to_string()), cx);
                        });
                        return;
                    }
                }
            }
            let locale = cx
                .update(|_, cx| spectrum_ui::locale(cx))
                .unwrap_or_default();
            let Ok(open) = this.update_in(cx, |this, _, cx| this.write_open_docs(&request.writes, locale, cx))
            else {
                return;
            };
            let written = match open {
                Ok(disk) => {
                    cx.background_executor()
                        .spawn(async move { write_closed(&root, disk, request.bytes, locale) })
                        .await
                }
                Err(err) => Err(err),
            };
            if let Err(err) = written {
                let _ = this.update_in(cx, |this, window, cx| {
                    tracing::warn!(title = %err.title, detail = %err.detail, "agent change not written");
                    show_notice(window, cx, &err, Tone::Error);
                    this.agent_applied(local, Err(err.detail.clone()), cx);
                });
                return;
            }
            let Ok(flushed) = this.update_in(cx, WorkspaceView::save_all) else {
                return;
            };
            flushed.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.agent_applied(local, Ok(mark), cx);
                this.refresh(window, cx);
                if this.settings.compile_after_apply {
                    this.compile(true, window, cx);
                    if this.settings.offer_fix_after_apply {
                        this.watch_agent_fix(window, cx);
                    }
                }
            });
        });
        if let Some(agent) = &mut self.agent {
            agent.applying = apply;
        }
    }

    fn agent_applied(
        &mut self,
        local: bool,
        result: Result<Option<CheckpointMark>, String>,
        cx: &mut Context<Self>,
    ) {
        if let Some(a) = &self.agent {
            a.panel.update(cx, |p, cx| {
                if local {
                    p.local_applied(result.map(drop), cx);
                } else {
                    p.applied(result, cx);
                }
            });
        }
    }

    /// Writes into the open files' editors, each change moved onto the text as it is now; returns the rest
    /// for the disk. Nothing is written when an open file's change no longer fits.
    fn write_open_docs(
        &mut self,
        writes: &[Write],
        locale: spectrum_ui::Locale,
        cx: &mut Context<Self>,
    ) -> Result<Vec<Write>, spectrum_core::UserNotice> {
        let mut disk = Vec::new();
        let mut edits = Vec::new();
        for write in writes {
            let ix = self.doc_index(Path::new(&write.path));
            match ix.filter(|&ix| write.content.is_some() && !self.docs[ix].deleted) {
                Some(ix) => {
                    let now = self.docs[ix].document.read(cx).buffer().text();
                    let text = onto(write, Some(&now), locale)?.unwrap_or_default();
                    edits.push((ix, now, text));
                }
                None => disk.push(write.clone()),
            }
        }
        for (ix, now, text) in edits {
            if text == now {
                continue;
            }
            // only what differs is replaced, so marks and the cursor outside it stay
            let (range, insert) = change_between(&now, &text);
            self.docs[ix].editor.clone().update(cx, |editor, cx| {
                editor.edit(
                    Transaction::new(vec![spectrum_editor::Edit::new(range, &insert)])
                        .with_kind(EditKind::Other),
                    cx,
                );
            });
        }
        Ok(disk)
    }

    /// Offers Fix with AI in the agent if the compile just started fails (AG30).
    fn watch_agent_fix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.compile_id;
        let me = cx.entity();
        let subscription = cx.observe_in(&me, window, move |this, _, _, cx| {
            let done = !this.compiling && this.compile_id == id;
            if !(done || this.compile_id != id) {
                return;
            }
            let failed = done
                && this.last_compile.as_ref().is_some_and(|c| {
                    matches!(c.status, CompileStatus::Failed | CompileStatus::TimedOut)
                });
            if let Some(a) = &mut this.agent {
                a.fix_watch = None;
                if failed {
                    a.panel.update(cx, AgentPanel::offer_fix);
                }
            }
        });
        if let Some(a) = &mut self.agent {
            a.fix_watch = Some(subscription);
        }
    }

    /// A Restore row: the project back to the checkpoint, after asking (a safety checkpoint first).
    fn restore_checkpoint(id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.entity().downgrade();
        let (ask, detail, restore) = (
            tr(cx, T::RestoreAsk),
            tr(cx, T::RestoreDetail),
            tr(cx, T::Restore),
        );
        confirm(
            window,
            cx,
            ask.into(),
            detail.into(),
            restore.into(),
            move |window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    let saved = this.save_all(window, cx);
                    let root = this.root.clone();
                    cx.spawn_in(window, async move |this, cx| {
                        saved.await;
                        let done = cx
                            .background_executor()
                            .spawn(async move { spectrum_git::history::restore(&root, id, None) })
                            .await;
                        let _ = this.update_in(cx, |this, window, cx| {
                            match done {
                                Ok(_) => {
                                    let done = tr(cx, T::RestoredCheckpoint);
                                    show_notice(
                                        window,
                                        cx,
                                        &spectrum_core::UserNotice::new(done, ""),
                                        Tone::Success,
                                    );
                                }
                                Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
                            }
                            this.refresh(window, cx);
                            if let Some(a) = &this.agent {
                                a.panel.update(cx, AgentPanel::refresh_tray);
                            }
                        });
                    })
                    .detach();
                });
            },
        );
    }

    /// Review rows' Send to agent (RV12): the findings for the agent to work through.
    pub(super) fn review_to_agent(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt = format!(
            "{text}\n\nWork through this with me: look at the source, say what you would change and why, and propose changes I can review."
        );
        self.send_to_agent(&prompt, Vec::new(), window, cx);
    }

    /// A to-do's Send to agent (TD14): its words, where it points and the source lines there.
    pub(super) fn todo_to_agent(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(todo) = self
            .todos
            .store
            .read(cx)
            .mine()
            .iter()
            .find(|t| t.id == id)
            .cloned()
        else {
            return;
        };
        let mut item = Located {
            kind: "To-do".into(),
            text: match &todo.note {
                Some(note) if !note.trim().is_empty() => format!("{} ({})", todo.text, note.trim()),
                _ => todo.text.clone(),
            },
            ..Located::default()
        };
        match &todo.link {
            Some(TodoLink::Line(link)) => {
                item.file = Some(link.file.clone());
                item.line = Some(link.line as usize);
            }
            Some(TodoLink::Page { doc, page, .. }) => {
                item.doc = Some(doc.clone());
                item.page = Some(*page as usize);
            }
            _ => {}
        }
        let mut sources = HashMap::new();
        if let Some(file) = &item.file {
            let text = self
                .doc_index(Path::new(file))
                .map(|ix| self.docs[ix].document.read(cx).buffer().text())
                .or_else(|| std::fs::read_to_string(self.root.join(file)).ok());
            if let Some(text) = text {
                sources.insert(file.clone(), text);
            }
        }
        let prompt = located_prompt(&[item], &sources);
        self.send_to_agent(&prompt, Vec::new(), window, cx);
    }

    /// The PDF's Send page to agent (PDF19): the page as a picture, with the source line of the spot.
    pub(super) fn page_to_agent(
        &mut self,
        page: usize,
        x: f32,
        y: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.pdf_doc.clone() else {
            return;
        };
        let Some(pdf) = self.pdf.read(cx).path().map(Path::to_path_buf) else {
            return;
        };
        let frame = self.pdf.read(cx).page_frame(page);
        let name = slashed(&doc);
        let shown = name.clone();
        let store = self
            .synctex
            .clone()
            .filter(|_| super::jump::markup(&doc) == "latex");
        let root = self.root.clone();
        let open: HashMap<String, String> = self
            .docs
            .iter()
            .map(|d| (slashed(&d.rel), d.document.read(cx).buffer().text()))
            .collect();
        cx.spawn_in(window, async move |this, cx| {
            // the spot on the sheet TeX set, as SyncTeX counts
            let (x, y) = frame.await.map_or((x, y), |f| f.to_tex(x, y));
            let (spot, png) = cx
                .background_executor()
                .spawn(async move {
                    let spot = store.and_then(|s| {
                        let hit = s
                            .edit(
                                &name,
                                i64::try_from(page).unwrap_or(0) + 1,
                                f64::from(x),
                                f64::from(y),
                            )
                            .ok()?;
                        let line = usize::try_from(hit.line).ok()?;
                        let text = open
                            .get(&hit.file)
                            .cloned()
                            .or_else(|| std::fs::read_to_string(root.join(&hit.file)).ok())?;
                        Some((hit.file, line, text))
                    });
                    (spot, page_png_blocking(&pdf, page))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let prompt = page_prompt(
                    &shown,
                    page + 1,
                    spot.as_ref().map(|(f, l, t)| (f.as_str(), *l, t.as_str())),
                );
                let pictures = png
                    .map(|bytes| {
                        use base64::Engine as _;
                        vec![Picture {
                            media_type: "image/png".into(),
                            data: base64::engine::general_purpose::STANDARD.encode(bytes),
                            name: Some(format!("Page {}", page + 1)),
                        }]
                    })
                    .unwrap_or_default();
                this.send_to_agent(&prompt, pictures, window, cx);
            });
        })
        .detach();
    }
}

impl WorkspaceView {
    /// The PDF Notes list's Send to agent (AG29): each note at the source line its spot comes from
    /// (LaTeX, by SyncTeX) or its page, with the pages as pictures (four at most).
    pub(super) fn notes_to_agent(
        &mut self,
        mut notes: Vec<spectrum_pdf::NoteMark>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(doc), Some(pdf)) = (
            self.pdf_doc.clone(),
            self.pdf.read(cx).path().map(Path::to_path_buf),
        ) else {
            return;
        };
        let frames: Vec<_> = notes
            .iter()
            .map(|n| self.pdf.read(cx).page_frame(n.page))
            .collect();
        let name = slashed(&doc);
        let store = self
            .synctex
            .clone()
            .filter(|_| super::jump::markup(&doc) == "latex");
        let root = self.root.clone();
        let open: HashMap<String, String> = self
            .docs
            .iter()
            .map(|d| (slashed(&d.rel), d.document.read(cx).buffer().text()))
            .collect();
        cx.spawn_in(window, async move |this, cx| {
            // each spot on the sheet TeX set, as SyncTeX counts
            for (n, frame) in notes.iter_mut().zip(frames) {
                if let Some(frame) = frame.await {
                    (n.x, n.y) = frame.to_tex(n.x, n.y);
                }
            }
            let (prompt, pictures) = cx
                .background_executor()
                .spawn(async move {
                    let mut sources = HashMap::new();
                    let items: Vec<Located> = notes
                        .iter()
                        .map(|n| {
                            let spot = store.as_ref().and_then(|s| {
                                let hit = s
                                    .edit(
                                        &name,
                                        i64::try_from(n.page).unwrap_or(0) + 1,
                                        f64::from(n.x),
                                        f64::from(n.y),
                                    )
                                    .ok()?;
                                Some((hit.file, usize::try_from(hit.line).ok()?))
                            });
                            if let Some((file, _)) = &spot
                                && !sources.contains_key(file)
                                && let Some(text) = open
                                    .get(file)
                                    .cloned()
                                    .or_else(|| std::fs::read_to_string(root.join(file)).ok())
                            {
                                sources.insert(file.clone(), text);
                            }
                            Located {
                                kind: "Note".into(),
                                text: n.text.clone(),
                                doc: Some(name.clone()),
                                page: Some(n.page + 1),
                                file: spot.as_ref().map(|(f, _)| f.clone()),
                                line: spot.map(|(_, l)| l),
                            }
                        })
                        .collect();
                    let mut pages: Vec<usize> = notes.iter().map(|n| n.page).collect();
                    pages.dedup();
                    let pictures: Vec<Picture> = pages
                        .into_iter()
                        .take(4)
                        .filter_map(|page| {
                            use base64::Engine as _;
                            let bytes = page_png_blocking(&pdf, page)?;
                            Some(Picture {
                                media_type: "image/png".into(),
                                data: base64::engine::general_purpose::STANDARD.encode(bytes),
                                name: Some(format!("Page {}", page + 1)),
                            })
                        })
                        .collect();
                    (located_prompt(&items, &sources), pictures)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.send_to_agent(&prompt, pictures, window, cx);
            });
        })
        .detach();
    }
}

/// A toolbar button with the Agent button's dot at its corner (AG27).
pub(super) fn with_dot(
    button: impl IntoElement,
    dot: Option<gpui_kit::Hsla>,
    theme: &SpectrumTheme,
) -> gpui_kit::Div {
    div()
        .relative()
        .flex_none()
        .child(button)
        .when_some(dot, |d, colour| {
            d.child(
                div()
                    .absolute()
                    .top(px(1.))
                    .right(px(1.))
                    .size(px(7.))
                    .rounded_full()
                    .border_1()
                    .border_color(theme.bg_panel)
                    .bg(colour),
            )
        })
}

/// A page (from 0) of a PDF as a PNG at 110 ppi, on Tokio; `None` when it can't be drawn.
fn page_png_blocking(pdf: &Path, page: usize) -> Option<Vec<u8>> {
    let pdf = pdf.to_path_buf();
    let page = u32::try_from(page + 1).ok()?;
    let handle = crate::runtime::spawn_tokio(crate::agent::host::page_png(pdf, page, 110));
    futures::executor::block_on(handle).ok()?.ok()
}

/// What to write for `write` when the file holds `now` (`None`: no file): its content as it is while the file
/// is still the text the change was worked out from, else the change moved onto `now`. Refused where both
/// changed the same lines, and for a file to delete that has changed.
fn onto(
    write: &Write,
    now: Option<&str>,
    locale: spectrum_ui::Locale,
) -> Result<Option<String>, spectrum_core::UserNotice> {
    use spectrum_ui::Message as _;
    let now = now.unwrap_or_default();
    let (Some(base), content) = (&write.base, &write.content) else {
        return Ok(write.content.clone());
    };
    if base == now {
        return Ok(content.clone());
    }
    let moved = content.as_ref().and_then(|content| {
        let review = hunks::review(base, now, content);
        (review.hunks.iter().all(|h| h.base.is_none())).then(|| hunks::target(&review))
    });
    match moved {
        Some(text) => Ok(Some(text)),
        None => Err(spectrum_core::UserNotice::new(
            T::PartChanged.text(locale),
            write.path.clone(),
        )),
    }
}

/// Writes closed files atomically, each read first so its change lands on the text it holds now, and moves
/// deletions to the Bin; stops at the first failure.
fn write_closed(
    root: &Path,
    writes: Vec<Write>,
    bytes: Vec<(String, Vec<u8>)>,
    locale: spectrum_ui::Locale,
) -> Result<(), spectrum_core::UserNotice> {
    use spectrum_ui::Message as _;
    let changed =
        |path: &str| spectrum_core::UserNotice::new(T::PartChanged.text(locale), path.to_owned());
    let put = |path: &str, bytes: &[u8]| {
        let abs = crate::file_ops::editable(root, Path::new(path))?;
        if let Some(dir) = abs.parent() {
            std::fs::create_dir_all(dir).map_err(|e| {
                spectrum_core::UserNotice::new(
                    T::CouldNotWrite.fill(locale, &[("path", &path)]),
                    e.to_string(),
                )
            })?;
        }
        spectrum_core::write_atomic(&abs, bytes).map_err(|e| e.notice())
    };
    for write in writes {
        let abs = crate::file_ops::editable(root, Path::new(&write.path))?;
        let now = match std::fs::read(&abs).map(String::from_utf8) {
            Ok(Ok(text)) => Some(text),
            // no longer text: a change worked out from text leaves it as it is
            Ok(Err(_)) if write.base.is_some() => return Err(changed(&write.path)),
            _ => None,
        };
        match onto(&write, now.as_deref(), locale)? {
            Some(text) if now.as_deref() == Some(text.as_str()) => {}
            Some(text) => put(&write.path, text.as_bytes())?,
            None => crate::file_ops::move_to_bin(root, Path::new(&write.path))?,
        }
    }
    for (path, bytes) in bytes {
        put(&path, &bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_lands_on_the_file_as_it_is_now_or_not_at_all() {
        let locale = spectrum_ui::Locale::EnAu;
        let write = |content: Option<&str>, base: Option<&str>| Write {
            path: "a.tex".into(),
            content: content.map(str::to_owned),
            base: base.map(str::to_owned),
        };
        let change = write(Some("one\nTWO\n"), Some("one\ntwo\n"));
        let moved = |w: &Write, now| onto(w, now, locale).ok().flatten();
        assert_eq!(
            moved(&change, Some("one\ntwo\n")).as_deref(),
            Some("one\nTWO\n")
        );
        // typed elsewhere since: kept
        assert_eq!(
            moved(&change, Some("mine\none\ntwo\n")).as_deref(),
            Some("mine\none\nTWO\n")
        );
        // the same line changed since, or the file gone: nothing to write
        assert!(onto(&change, Some("one\nmine\n"), locale).is_err());
        assert!(onto(&change, None, locale).is_err());
        // a new file where one has appeared meanwhile
        assert!(onto(&write(Some("x\n"), Some("")), Some("theirs\n"), locale).is_err());
        assert_eq!(
            moved(&write(Some("x\n"), Some("")), None).as_deref(),
            Some("x\n")
        );
        // a deletion only of the file as it was shown
        assert_eq!(
            onto(&write(None, Some("old\n")), Some("old\n"), locale),
            Ok(None)
        );
        assert!(onto(&write(None, Some("old\n")), Some("old\nmore\n"), locale).is_err());
        // not compared
        assert_eq!(onto(&write(None, None), Some("any"), locale), Ok(None));
    }
}
