//! The Assistant in the workspace: its panel at the foot of the editor column (2.8's place), its
//! edits as hunks in the editor, Accept after a "Before AI changes" checkpoint (Settings: one per
//! answer, or one per Accept with `checkpointEveryApply`), a compile after (`compileAfterApply`) and
//! Fix with AI offered when that fails (`offerFixAfterApply`). Review side by side moves an answer's hunks to the
//! agent's review (A4). AI autocomplete is `suggest.rs`'s.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement, Styled,
    Subscription, Window, div, prelude::*, px,
};
use spectrum_ai::assistant::{Context as AskContext, SearchReplace, place};
use spectrum_compile::CompileStatus;
use spectrum_core::UserNotice;
use spectrum_editor::{EditorView, HunkBlock, HunkEvent, SelectionSet};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::{Tone, show_notice, tr, tr_fill};

use super::WorkspaceView;
use super::compile::slashed;
use super::files::after_move;
use crate::actions::{SuggestCompletion, ToggleAssistant};
use crate::assistant::{AssistantEvent, AssistantPanel, Source, provider_source};

mod review;

/// The panel's height under the editor.
const PANEL_HEIGHT: f32 = 340.;
const CHECKPOINT_LABEL: &str = "Before AI changes";

/// An edit offered in an editor.
struct Offered {
    rel: PathBuf,
    /// The text it replaces, as it was when offered: Accept refuses if that changed since.
    original: String,
    /// The answer it came from: its first Accept saves the checkpoint.
    answer: Answer,
}

/// An answer: its chat (the panel counts them as they start) and its message there. A new chat's
/// answers have the old one's numbers again.
type Answer = (u64, usize);

pub(super) struct Assistant {
    pub panel: Entity<AssistantPanel>,
    pub open: bool,
    offered: HashMap<u64, Offered>,
    next_id: u64,
    /// Answers whose checkpoint is saved.
    checkpointed: HashSet<Answer>,
    /// Accepts waiting for a checkpoint, in order: the first one's is being made.
    applying: VecDeque<(Entity<EditorView>, u64)>,
    /// Accepts from the review's E: the new text is selected to edit once it is in (AX3).
    edit_after: HashSet<u64>,
    /// The compile after an Accept, watched for Fix with AI.
    fix_watch: Option<(u64, Subscription)>,
    /// Where the user was in the editor when the last question was sent.
    asked_at: Option<EditingPlace>,
    pub(super) suggest: super::suggest::Suggest,
    _subscriptions: Vec<Subscription>,
}

/// The open file, its text's version and its selections.
type EditingPlace = (PathBuf, u64, SelectionSet);

impl Assistant {
    /// An offered edit taken away; once none of its answer's are left, the answer offers no review.
    fn settle(&mut self, id: u64, cx: &mut gpui_kit::App) {
        if let Some(o) = self.offered.remove(&id)
            && !self.offered.values().any(|x| x.answer == o.answer)
            // an earlier chat's answer is no longer in the panel
            && o.answer.0 == self.panel.read(cx).chat_no
        {
            self.panel
                .update(cx, |p, cx| p.edits_settled(o.answer.1, cx));
        }
    }

    fn waits(&self, id: u64) -> bool {
        self.applying.iter().any(|(_, waiting)| *waiting == id)
    }
}

/// `text` with `edits` made (ranges into `text`, not overlapping).
fn with_edits(text: &str, edits: &[HunkBlock]) -> String {
    let mut edits: Vec<&HunkBlock> = edits.iter().collect();
    edits.sort_by_key(|b| std::cmp::Reverse(b.range.start));
    let mut out = text.to_owned();
    for b in edits {
        out.replace_range(b.range.clone(), &b.text);
    }
    out
}

impl WorkspaceView {
    /// Where Assistant answers come from; the provider in Settings unless a test sets one first.
    pub fn set_assistant_source(&mut self, source: Source) {
        self.assistant_source = Some(source);
    }

    pub(super) fn source(&self, cx: &gpui_kit::App) -> Source {
        self.assistant_source.clone().unwrap_or_else(|| {
            provider_source(
                cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone()),
                spectrum_ui::locale(cx),
            )
        })
    }

    pub fn assistant(&self) -> Option<Entity<AssistantPanel>> {
        self.assistant.as_ref().map(|a| a.panel.clone())
    }

    pub fn assistant_open(&self) -> bool {
        self.assistant.as_ref().is_some_and(|a| a.open)
    }

    /// What a request is about: the open file, its selection, the compile log.
    fn ask_context(&self, cx: &gpui_kit::App) -> Option<AskContext> {
        let doc = self.active()?;
        let selection = doc.editor.read(cx).selections().primary().range();
        Some(AskContext {
            path: slashed(&doc.rel),
            main_file: self.main_file.as_deref().map(slashed),
            text: doc.document.read(cx).buffer().text(),
            selection: (!selection.is_empty()).then_some(selection),
            compile_log: self.log.clone(),
            instructions: String::new(),
        })
    }

    /// The selection chip's words: "main.tex · 3 lines selected".
    fn selection_label(&self, cx: &gpui_kit::App) -> Option<String> {
        let doc = self.active()?;
        let range = doc.editor.read(cx).selections().primary().range();
        if range.is_empty() {
            return None;
        }
        let buffer = doc.document.read(cx).buffer();
        let lines = buffer.offset_to_point(range.end.saturating_sub(1)).line
            - buffer.offset_to_point(range.start).line
            + 1;
        let name = doc.rel.file_name()?.to_string_lossy().into_owned();
        Some(tr_fill(
            cx,
            if lines == 1 {
                T::SelectedNameLine
            } else {
                T::SelectedNameLines
            },
            &[("name", &name), ("lines", &lines)],
        ))
    }

    fn ensure_assistant(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistant.is_some() {
            return;
        }
        let weak = cx.entity().downgrade();
        let context = {
            let weak = weak.clone();
            std::rc::Rc::new(move |cx: &gpui_kit::App| {
                weak.upgrade().and_then(|w| w.read(cx).ask_context(cx))
            })
        };
        let selection = std::rc::Rc::new(move |cx: &gpui_kit::App| {
            weak.upgrade().and_then(|w| w.read(cx).selection_label(cx))
        });
        let source = self.source(cx);
        let root = self.root.clone();
        let panel = cx.new(|cx| {
            let mut p = AssistantPanel::new(context, selection, source, window, cx);
            p.set_root(root, cx);
            p
        });
        // display maths is drawn by the bundled Typst
        let toolchain = super::compile::toolchain(cx);
        let to = panel.downgrade();
        cx.spawn(async move |_, cx| {
            if let Some(typst) = toolchain.await.and_then(|t| t.engines.typst(None)) {
                let _ = to.update(cx, |p, _| p.set_typst(Some(typst)));
            }
        })
        .detach();
        let project = {
            let weak = cx.entity().downgrade();
            std::rc::Rc::new(move |cx: &gpui_kit::App| {
                weak.upgrade().map(|w| w.read(cx).project_link())
            })
        };
        panel.update(cx, |p, cx| p.set_project(project, cx));
        let subscription = cx.subscribe_in(&panel, window, Self::on_assistant_event);
        self.assistant = Some(Assistant {
            panel,
            open: false,
            offered: HashMap::new(),
            next_id: 1,
            checkpointed: HashSet::new(),
            applying: VecDeque::new(),
            edit_after: HashSet::new(),
            asked_at: None,
            fix_watch: None,
            suggest: super::suggest::Suggest::default(),
            _subscriptions: vec![subscription],
        });
    }

    pub fn set_assistant_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure_assistant(window, cx);
        if let Some(a) = &mut self.assistant {
            a.open = open;
            if open {
                a.panel.update(cx, |p, cx| p.focus_input(window, cx));
            } else if let Some(editor) = self.editor() {
                window.focus(&editor.focus_handle(cx), cx);
            }
        }
        cx.notify();
    }

    pub(super) fn on_toggle_assistant(
        &mut self,
        _: &ToggleAssistant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = !self.assistant_open();
        self.set_assistant_open(open, window, cx);
    }

    pub(super) fn on_suggest(
        &mut self,
        _: &SuggestCompletion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ensure_assistant(window, cx);
        self.suggest(cx);
    }

    fn on_assistant_event(
        &mut self,
        _: &Entity<AssistantPanel>,
        event: &AssistantEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            AssistantEvent::Asked => {
                let place = self.editing_place(cx);
                if let Some(a) = &mut self.assistant {
                    a.asked_at = place;
                }
            }
            AssistantEvent::Close => self.set_assistant_open(false, window, cx),
            AssistantEvent::OpenFile(rel) => self.open(Path::new(rel), window, cx),
            AssistantEvent::ShowInstructions => self.show_instructions(window, cx),
            AssistantEvent::ShowReferences => self.show_reference_helper(true, window, cx),
            AssistantEvent::AgentTask(prompt) => {
                self.set_agent_open(true, window, cx);
                if let Some(agent) = &self.agent {
                    agent.panel.update(cx, |p, cx| {
                        p.take_task(prompt, "", None, false, None, window, cx);
                    });
                }
            }
            AssistantEvent::ContinueInAgent(id) => {
                self.set_assistant_open(false, window, cx);
                self.set_agent_open(true, window, cx);
                if let Some(agent) = &self.agent {
                    agent
                        .panel
                        .update(cx, |p, cx| p.open_thread(id.clone(), cx));
                }
            }
            AssistantEvent::Edits {
                entry,
                path,
                blocks,
                selection,
            } => self.offer_edits(*entry, path, blocks, selection.as_ref(), window, cx),
            AssistantEvent::Review(key) => self.assistant_review(*key, window, cx),
            AssistantEvent::ReviewEdits(entry) => self.review_assistant_edits(*entry, window, cx),
            AssistantEvent::Failed(notice) => show_notice(window, cx, notice, Tone::Error),
        }
    }

    /// Review side by side (A4, 2.8's Review diff): an answer's edits still offered leave the editor for the agent's
    /// review beside the PDF, where each is applied, rejected or edited as the agent's are, with the PDF before and
    /// after. A part changed since it was offered is dropped, as its Accept would refuse it.
    pub fn review_assistant_edits(
        &mut self,
        answer: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .agent
            .as_ref()
            .is_some_and(|a| a.panel.read(cx).is_running())
        {
            let notice = UserNotice::new(tr(cx, T::AgentIsWorking), tr(cx, T::ReviewWhenFinished));
            show_notice(window, cx, &notice, Tone::Info);
            return;
        }
        let Some(a) = &self.assistant else {
            return;
        };
        let answer = (a.panel.read(cx).chat_no, answer);
        let mut ids: BTreeMap<PathBuf, Vec<u64>> = BTreeMap::new();
        for (id, o) in &a.offered {
            if o.answer == answer && !a.waits(*id) {
                ids.entry(o.rel.clone()).or_default().push(*id);
            }
        }
        let mut changes = Vec::new();
        let mut moved = 0;
        for (rel, ids) in ids {
            let Some(ix) = self.doc_index(&rel) else {
                continue;
            };
            let editor = self.docs[ix].editor.clone();
            let text = self.docs[ix].document.read(cx).buffer().text();
            let fresh: Vec<HunkBlock> = editor
                .read(cx)
                .hunk_blocks()
                .iter()
                .filter(|b| {
                    ids.contains(&b.id)
                        && self.assistant.as_ref().is_some_and(|a| {
                            a.offered.get(&b.id).map(|o| o.original.as_str())
                                == text.get(b.range.clone())
                        })
                })
                .cloned()
                .collect();
            editor.update(cx, |e, cx| {
                let left: Vec<HunkBlock> = e
                    .hunk_blocks()
                    .iter()
                    .filter(|b| !ids.contains(&b.id))
                    .cloned()
                    .collect();
                e.set_hunk_blocks(left, cx);
            });
            if let Some(a) = &mut self.assistant {
                for id in &ids {
                    a.offered.remove(id);
                }
            }
            if !fresh.is_empty() {
                moved += fresh.len();
                let proposed = with_edits(&text, &fresh);
                changes.push((slashed(&rel), text, proposed));
            }
        }
        if let Some(a) = &self.assistant {
            a.panel
                .update(cx, |p, cx| p.edits_moved(answer.1, moved, cx));
        }
        if changes.is_empty() {
            return;
        }
        self.set_agent_open(true, window, cx);
        if let Some(agent) = &self.agent {
            agent
                .panel
                .update(cx, |p, cx| p.review_offered(changes, window, cx));
        }
    }

    fn editing_place(&self, cx: &gpui_kit::App) -> Option<EditingPlace> {
        let doc = self.active()?;
        let version = doc.document.read(cx).buffer().version();
        let selections = doc.editor.read(cx).selections().clone();
        Some((doc.rel.clone(), version, selections))
    }

    /// Places an answer's edits in its file as it is now and shows them in the editor. The editor goes to
    /// the first one only if the user has left it alone since the question; else the review bar leads there.
    fn offer_edits(
        &mut self,
        answer: usize,
        path: &str,
        blocks: &[SearchReplace],
        selection: Option<&std::ops::Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rel = PathBuf::from(path);
        let name = rel
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Some(ix) = self.doc_index(&rel) else {
            if let Some(a) = &self.assistant {
                a.panel.update(cx, |p, cx| {
                    p.note_edits(answer, 0, blocks.len(), 0, &name, cx);
                });
            }
            return;
        };
        let go = self.editing_place(cx) == self.assistant.as_ref().and_then(|a| a.asked_at.clone());
        if go && self.open_file.as_deref() != Some(rel.as_path()) {
            self.open(&rel, window, cx);
        }
        let (editor, text) = {
            let doc = &self.docs[ix];
            (doc.editor.clone(), doc.document.read(cx).buffer().text())
        };
        let placed = place(&text, blocks, selection);
        let Some(a) = &mut self.assistant else {
            return;
        };
        let mut shown = editor.read(cx).hunk_blocks().to_vec();
        let chat = a.panel.read(cx).chat_no;
        for edit in &placed.edits {
            let id = a.next_id;
            a.next_id += 1;
            a.offered.insert(
                id,
                Offered {
                    rel: rel.clone(),
                    original: text[edit.range.clone()].to_owned(),
                    answer: (chat, answer),
                },
            );
            shown.push(HunkBlock {
                id,
                range: edit.range.clone(),
                text: edit.text.clone(),
            });
        }
        shown.sort_by_key(|b| b.range.start);
        // the cursor just after the first hunk, so its lines and block rows show above it
        let first = placed.edits.first().map(|e| e.range.end);
        editor.update(cx, |e, cx| {
            e.set_hunk_blocks(shown, cx);
            if let Some(at) = first.filter(|_| go) {
                let line = e.document().read(cx).buffer().offset_to_point(at).line;
                e.go_to_line(line, cx);
            }
        });
        a.panel.update(cx, |p, cx| {
            p.note_edits(
                answer,
                placed.edits.len(),
                placed.unplaced,
                placed.repeated,
                &name,
                cx,
            );
        });
        self.sync_review_count(cx);
    }

    /// A tab closed: the changes offered in it went with its editor.
    pub(super) fn offers_closed(&mut self, rel: &Path, cx: &mut Context<Self>) {
        let Some(a) = &mut self.assistant else {
            return;
        };
        let gone: Vec<u64> = a
            .offered
            .iter()
            .filter(|(_, o)| o.rel == rel)
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            a.settle(id, cx);
        }
        self.sync_review_count(cx);
    }

    /// A file or folder was renamed: the changes offered in it are listed under its new name.
    pub(super) fn offers_renamed(&mut self, from: &Path, to: &Path) {
        for o in self
            .assistant
            .iter_mut()
            .flat_map(|a| a.offered.values_mut())
        {
            if let Some(now) = after_move(&o.rel, from, to) {
                o.rel = now;
            }
        }
    }

    pub(super) fn on_hunk_event(
        &mut self,
        editor: &Entity<EditorView>,
        event: &HunkEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hunk_event(editor, event, window, cx);
        self.sync_review_count(cx);
        // the last change settled from the review bar: the bar goes, and the text has focus again
        if self
            .assistant
            .as_ref()
            .is_some_and(|a| a.offered.is_empty() && a.panel.read(cx).review_has_focus(window))
        {
            window.focus(&editor.focus_handle(cx), cx);
        }
    }

    fn hunk_event(
        &mut self,
        editor: &Entity<EditorView>,
        event: &HunkEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(a) = &mut self.assistant else {
            return;
        };
        match *event {
            HunkEvent::Reject(id) => a.settle(id, cx),
            HunkEvent::Accept(id) => {
                if a.waits(id) {
                    return;
                }
                let Some(offered) = a.offered.get(&id) else {
                    return;
                };
                let block = editor
                    .read(cx)
                    .hunk_blocks()
                    .iter()
                    .find(|b| b.id == id)
                    .cloned();
                let current = block.map(|b| {
                    editor
                        .read(cx)
                        .document()
                        .read(cx)
                        .buffer()
                        .slice(b.range)
                        .to_string()
                });
                if current.as_deref() != Some(offered.original.as_str()) {
                    a.settle(id, cx);
                    editor.update(cx, |e, cx| e.remove_hunk(id, cx));
                    let notice = UserNotice::new(tr(cx, T::PartChanged), tr(cx, T::AskAgain));
                    show_notice(window, cx, &notice, Tone::Info);
                    return;
                }
                if !self.settings.checkpoint_every_apply && a.checkpointed.contains(&offered.answer)
                {
                    self.apply(editor, id, window, cx);
                    return;
                }
                // behind an Accept whose checkpoint is being made, it waits for that one
                a.applying.push_back((editor.clone(), id));
                if a.applying.len() == 1 {
                    self.checkpoint_then_apply(window, cx);
                }
            }
        }
    }

    /// For the first Accept that waits: saves the open files, then the checkpoint, then makes the
    /// edit, and goes on to the next. One whose answer has its checkpoint by now is made at once.
    fn checkpoint_then_apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let every = self.settings.checkpoint_every_apply;
        let (editor, id, answer) = loop {
            let Some(a) = &mut self.assistant else {
                return;
            };
            let Some((editor, id)) = a.applying.front().cloned() else {
                return;
            };
            match a.offered.get(&id).map(|o| o.answer) {
                Some(answer) if every || !a.checkpointed.contains(&answer) => {
                    break (editor, id, answer);
                }
                answer => {
                    a.applying.pop_front();
                    // rejected while it waited: nothing to make
                    if answer.is_some() {
                        self.apply(&editor, id, window, cx);
                    }
                }
            }
        };
        let saved = self.save_all(window, cx);
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            saved.await;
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
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(a) = &mut this.assistant else {
                    return;
                };
                if let Err(err) = made {
                    // 2.8 applied nothing without its checkpoint: every waiting edit stays offered
                    a.applying.clear();
                    show_notice(window, cx, &err.notice(), Tone::Error);
                    return;
                }
                a.applying.pop_front();
                a.checkpointed.insert(answer);
                this.apply(&editor, id, window, cx);
                this.checkpoint_then_apply(window, cx);
            });
        })
        .detach();
    }

    fn apply(
        &mut self,
        editor: &Entity<EditorView>,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let edit = self
            .assistant
            .as_mut()
            .is_some_and(|a| a.edit_after.remove(&id));
        let block = editor
            .read(cx)
            .hunk_blocks()
            .iter()
            .find(|b| b.id == id)
            .map(|b| (b.range.start, b.text.len()));
        let applied = editor.update(cx, |e, cx| e.apply_hunk(id, cx));
        if let Some(a) = &mut self.assistant {
            a.settle(id, cx);
        }
        self.sync_review_count(cx);
        if applied
            && edit
            && let Some((start, len)) = block
        {
            Self::select_applied(editor, start, len, window, cx);
        }
        if applied && self.settings.compile_after_apply {
            self.compile(true, window, cx);
            if self.settings.offer_fix_after_apply {
                self.watch_for_fix(window, cx);
            }
        }
    }

    /// Offers Fix with AI if the compile just started fails.
    fn watch_for_fix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.compile_id;
        let me = cx.entity();
        let subscription = cx.observe_in(&me, window, move |this, _, window, cx| {
            let done = !this.compiling && this.compile_id == id;
            let newer = this.compile_id != id;
            if !(done || newer) {
                return;
            }
            let failed = done
                && this.last_compile.as_ref().is_some_and(|c| {
                    matches!(c.status, CompileStatus::Failed | CompileStatus::TimedOut)
                });
            if let Some(a) = &mut this.assistant {
                a.fix_watch = None;
                if failed {
                    a.panel.update(cx, AssistantPanel::offer_fix);
                }
            }
            if failed && !this.assistant_open() {
                this.set_assistant_open(true, window, cx);
            }
        });
        if let Some(a) = &mut self.assistant {
            a.fix_watch = Some((id, subscription));
        }
    }

    /// The editor column: the editor pane, and the Assistant under it when open.
    pub(super) fn editor_column(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let panel = self.bottom_slot(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().flex_1().min_h_0().child(self.editor_pane(theme, cx)))
            .when_some(panel, |d, panel| {
                // at most 62% of the column, so a short window keeps lines of the editor
                d.child(
                    div()
                        .flex_none()
                        .h(px(PANEL_HEIGHT))
                        .max_h(gpui_kit::relative(0.62))
                        .child(panel),
                )
            })
    }

    /// Edits still offered in a file (for tests and the status line).
    pub fn offered_in(&self, rel: &Path) -> usize {
        self.assistant
            .as_ref()
            .map_or(0, |a| a.offered.values().filter(|o| o.rel == rel).count())
    }
}
