//! The workspace's to-dos (session 11c): the store and the sidebar's To-dos tab, the tab's badge, Add to-do here
//! from the editor's right-click menu and from a PDF page, sticky notes on the PDF, the highlights of the words a
//! to-do was added on (written back to the to-do once typing stops), and opening what a to-do links to.

use super::compile::slashed;
use super::{Jump, WorkspaceView};
use crate::actions::AddTodoHere;
use crate::insights::{ListedTodo, TodoList};
use crate::todos::{ScanFiles, StoreEvent, TodoStore, TodosEvent, TodosPanel};
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, IntoElement, ParentElement as _, Styled as _,
    Subscription, Task, Window, div, px,
};
use spectrum_core::settings::TodoPlacement;
use spectrum_core::todos::{
    self as core, LineLink, Note, Placement, TodoLink, find_range, line_link, range_link,
};
use spectrum_editor::{TodoGone, TodoMark};
use spectrum_i18n::research::Key as K;
use spectrum_pdf::{NoteMark, PdfPanelEvent, PdfTarget};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::input::{Input, InputEvent, InputState};
use spectrum_ui::{
    PillButton, Tone, confirm, sheet, sheet_actions, show_notice, show_undo, tr, tr_fill,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The source is scanned again this long after typing stops (2.8's 400 ms).
const SCAN_PAUSE: Duration = Duration::from_millis(400);

/// What a prompt's text becomes.
enum PromptFor {
    Todo(TodoLink),
    Note {
        doc: String,
        page: u32,
        x: f32,
        y: f32,
    },
}

/// "Add a to-do" / "Add a note": what it's on, and a field for the text.
struct Prompt {
    title: &'static str,
    detail: String,
    input: Entity<InputState>,
    what: PromptFor,
    _subscription: Subscription,
}

pub(super) struct Todos {
    pub store: Entity<TodoStore>,
    pub panel: Entity<TodosPanel>,
    prompt: Option<Prompt>,
    scan_task: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl Todos {
    pub fn new(root: &Path, window: &mut Window, cx: &mut Context<WorkspaceView>) -> Self {
        let store = cx.new(|cx| TodoStore::new(root.to_path_buf(), cx));
        let panel = cx.new(|cx| TodosPanel::new(store.clone(), window, cx));
        let subscriptions =
            vec![
                cx.subscribe_in(&store, window, |this, _, event: &StoreEvent, window, cx| {
                    match event {
                        StoreEvent::Changed => this.todos_changed(cx),
                        StoreEvent::Failed(notice) => show_notice(window, cx, notice, Tone::Error),
                    }
                }),
                cx.subscribe_in(&panel, window, |this, _, event: &TodosEvent, window, cx| {
                    match event {
                        TodosEvent::Open { id, link } => {
                            this.open_todo_link(id.as_deref(), link, window, cx);
                        }
                        TodosEvent::SendToAgent(id) => this.todo_to_agent(id, window, cx),
                    }
                }),
            ];
        Self {
            store,
            panel,
            prompt: None,
            scan_task: Task::ready(()),
            _subscriptions: subscriptions,
        }
    }
}

/// `main.tex, line 3` / `main.tex, lines 3 to 5`.
fn where_text(link: &LineLink, cx: &gpui_kit::App) -> String {
    let name = link.file.rsplit('/').next().unwrap_or(&link.file);
    match &link.range {
        Some(r) if r.end_line > link.line => tr_fill(
            cx,
            K::TodoWhereLines,
            &[("name", &name), ("start", &link.line), ("end", &r.end_line)],
        ),
        _ => tr_fill(
            cx,
            K::TodoWhereLine,
            &[("name", &name), ("line", &link.line)],
        ),
    }
}

impl WorkspaceView {
    pub fn todo_store(&self) -> &Entity<TodoStore> {
        &self.todos.store
    }

    pub fn todos_panel(&self) -> &Entity<TodosPanel> {
        &self.todos.panel
    }

    /// The To-dos tab's badge: your open to-dos and every mark in the source.
    pub(super) fn open_todos(&self, cx: &gpui_kit::App) -> usize {
        self.todos.store.read(cx).counts().open
    }

    /// Settings › Editor › New to-dos go, and the main file the rows name pages by.
    pub(super) fn todo_settings(&self, cx: &mut Context<Self>) {
        let placement = match self.settings.todo_placement {
            TodoPlacement::Line => Placement::Line,
            TodoPlacement::Added => Placement::Added,
        };
        let main = self.main_file.as_deref().map(slashed);
        self.todos.panel.update(cx, |p, _| {
            p.set_placement(placement);
            p.set_main_file(main);
        });
    }

    /// Scans the project's sources for `\todo` and `TODO` (the open files' text as it is).
    pub(super) fn scan_todos(&mut self, cx: &mut Context<Self>) {
        let files: ScanFiles = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .map(|i| {
                let open = self
                    .doc_index(&i.rel)
                    .map(|ix| self.docs[ix].document.read(cx).buffer().text());
                (i.rel.clone(), open)
            })
            .collect();
        self.todos.store.update(cx, |s, cx| s.scan(files, cx));
    }

    /// An edit: scan again once typing pauses.
    pub(super) fn todos_edited(&mut self, cx: &mut Context<Self>) {
        self.todos.scan_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SCAN_PAUSE).await;
            let _ = this.update(cx, Self::scan_todos);
        });
    }

    fn todos_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_todo_marks(cx);
        self.sync_pdf_notes(cx);
        self.feed_insights(cx);
        cx.notify();
    }

    /// Each open file's highlights from its open to-dos on words: one shown already stays where edits moved it,
    /// a new one is found by its words, a ticked or deleted one goes.
    pub(super) fn sync_todo_marks(&mut self, cx: &mut Context<Self>) {
        let (mine, hues) = {
            let s = self.todos.store.read(cx);
            (s.mine().to_vec(), s.hues())
        };
        for doc in &self.docs {
            let file = slashed(&doc.rel);
            let text = doc.document.read(cx).buffer().text();
            let had: Vec<TodoMark> = doc.editor.read(cx).todo_marks().to_vec();
            let mut marks = Vec::new();
            for t in mine.iter().filter(|t| !t.done) {
                let Some(TodoLink::Line(l)) = &t.link else {
                    continue;
                };
                let Some(range) = l.range.as_ref().filter(|_| l.file == file) else {
                    continue;
                };
                let hue = hues.get(&t.id).copied().unwrap_or(0);
                if let Some(old) = had.iter().find(|m| m.id == t.id) {
                    marks.push(TodoMark {
                        hue,
                        title: t.text.clone(),
                        ..old.clone()
                    });
                    continue;
                }
                marks.push(match find_range(&text, l.line, range) {
                    Some(at) => TodoMark {
                        id: t.id.clone(),
                        range: at,
                        hue,
                        title: t.text.clone(),
                        words: range.text.clone(),
                        gone: None,
                    },
                    None => TodoMark {
                        id: t.id.clone(),
                        range: 0..0,
                        hue,
                        title: t.text.clone(),
                        words: range.text.clone(),
                        gone: Some(TodoGone::Changed),
                    },
                });
            }
            if marks != had {
                doc.editor.update(cx, |e, cx| e.set_todo_marks(marks, cx));
            }
        }
    }

    /// After a file's autosave: the moved highlights are written back to their to-dos (words changed elsewhere
    /// keep the to-do as it was: the list says so, and they may come back).
    pub(super) fn write_back_marks(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(doc) = self.docs.get(ix) else { return };
        let file = slashed(&doc.rel);
        let text = doc.document.read(cx).buffer().text();
        let marks: Vec<TodoMark> = doc.editor.read(cx).todo_marks().to_vec();
        let mine = self.todos.store.read(cx).mine().to_vec();
        for m in marks.iter().filter(|m| m.gone != Some(TodoGone::Changed)) {
            let Some(todo) = mine.iter().find(|t| t.id == m.id) else {
                continue;
            };
            let Some(TodoLink::Line(old)) = &todo.link else {
                continue;
            };
            if old.file != file {
                continue;
            }
            let link = if m.gone.is_none() && m.range.end <= text.len() {
                LineLink {
                    extra: old.extra.clone(),
                    ..range_link(&text, &file, m.range.start, m.range.end)
                }
            } else {
                let at = line_link(&text, &file, m.range.start);
                LineLink {
                    line: at.line,
                    snippet: at.snippet,
                    removed: true,
                    ..old.clone()
                }
            };
            if &link != old {
                let mut next = todo.clone();
                next.link = Some(TodoLink::Line(link));
                self.todos
                    .store
                    .update(cx, |s, cx| s.save(next.touched(), cx));
            }
        }
    }

    /// The shown PDF's sticky notes on its pages.
    pub(super) fn sync_pdf_notes(&mut self, cx: &mut Context<Self>) {
        let doc = self.pdf_doc.as_deref().map(slashed);
        let notes: Vec<NoteMark> = self
            .todos
            .store
            .read(cx)
            .notes()
            .iter()
            .filter(|n| Some(&n.doc) == doc.as_ref())
            .map(|n| NoteMark {
                id: n.id.clone(),
                page: n.page as usize - 1,
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "PDF points, far inside f32"
                )]
                x: n.x as f32,
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "PDF points, far inside f32"
                )]
                y: n.y as f32,
                text: n.text.clone(),
            })
            .collect();
        self.pdf.update(cx, |p, cx| p.set_notes(notes, cx));
    }

    /// Opens what a to-do links to: words where they are now (the open editor's highlight first), else the line
    /// found again by its snippet; a PDF page; a reference's definition.
    pub(super) fn open_todo_link(
        &mut self,
        id: Option<&str>,
        link: &TodoLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match link {
            TodoLink::Page { doc, page, .. } => {
                self.show_pdf_of(PathBuf::from(doc), window, cx);
                let page = *page as usize - 1;
                self.pdf
                    .update(cx, |p, cx| p.go_to(PdfTarget { page, y: None }, cx));
            }
            TodoLink::Line(l) => {
                let rel = PathBuf::from(&l.file);
                if !self.items.iter().any(|i| i.rel == rel) {
                    let notice = spectrum_core::UserNotice::new(
                        tr(cx, K::TodoCouldntOpenLine),
                        tr_fill(cx, K::TodoNotProjectFile, &[("file", &l.file)]),
                    );
                    show_notice(window, cx, &notice, Tone::Error);
                    return;
                }
                let live = self.doc_index(&rel).and_then(|ix| {
                    let editor = self.docs[ix].editor.read(cx);
                    editor
                        .todo_marks()
                        .iter()
                        .find(|m| Some(m.id.as_str()) == id && m.gone.is_none())
                        .map(|m| m.range.clone())
                });
                let store = self.todos.store.read(cx);
                let text = self
                    .doc_index(&rel)
                    .map(|ix| self.docs[ix].document.read(cx).buffer().text())
                    .or_else(|| store.texts.get(&rel).cloned());
                let found = live.or_else(|| {
                    let (text, range) = (text.as_ref()?, l.range.as_ref()?);
                    find_range(text, l.line, range)
                });
                let jump = match found {
                    Some(range) => Jump::Range(range),
                    None => Jump::Line(store.line_of(l).saturating_sub(1) as usize),
                };
                self.jump_to(&rel, jump, window, cx);
            }
            TodoLink::Key { key, .. } => {
                let key = key.clone();
                let files: Vec<PathBuf> = self
                    .items
                    .iter()
                    .filter(|i| {
                        !i.is_dir()
                            && i.rel.extension().is_some_and(|e| {
                                e.eq_ignore_ascii_case("tex") || e.eq_ignore_ascii_case("bib")
                            })
                    })
                    .map(|i| i.rel.clone())
                    .collect();
                let root = self.root.clone();
                cx.spawn_in(window, async move |this, cx| {
                    let found = cx
                        .background_executor()
                        .spawn(async move {
                            let texts: Vec<(String, String)> = files
                                .iter()
                                .filter_map(|f| {
                                    Some((slashed(f), std::fs::read_to_string(root.join(f)).ok()?))
                                })
                                .collect();
                            let refs: Vec<(&str, &str)> = texts
                                .iter()
                                .map(|(p, t)| (p.as_str(), t.as_str()))
                                .collect();
                            core::find_key(&refs, &key).map(|(f, l)| (f.to_owned(), l))
                        })
                        .await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        if let Some((file, at)) = found {
                            this.jump_to(
                                Path::new(&file),
                                Jump::Line(at.saturating_sub(1) as usize),
                                window,
                                cx,
                            );
                        } else {
                            let notice = spectrum_core::UserNotice::new(
                                tr(cx, K::TodoCouldntFindReference),
                                tr(cx, K::TodoReferenceNotInProject),
                            );
                            show_notice(window, cx, &notice, Tone::Error);
                        }
                    });
                })
                .detach();
            }
            TodoLink::Other(_) => {}
        }
    }

    fn ask(
        &mut self,
        title: &'static str,
        detail: String,
        what: PromptFor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder = tr(
            cx,
            if matches!(what, PromptFor::Note { .. }) {
                K::TodoNotePlaceholder
            } else {
                K::TodoPlaceholder
            },
        );
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        input.update(cx, |i, cx| i.focus(window, cx));
        let subscription =
            cx.subscribe_in(&input, window, |this, _, e: &InputEvent, window, cx| {
                if matches!(e, InputEvent::PressEnter { .. }) {
                    this.finish_prompt(true, window, cx);
                }
            });
        self.todos.prompt = Some(Prompt {
            title,
            detail,
            input,
            what,
            _subscription: subscription,
        });
        cx.notify();
    }

    fn finish_prompt(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.todos.prompt.take() else {
            return;
        };
        cx.notify();
        let text = prompt.input.read(cx).value().trim().to_owned();
        if !keep || text.is_empty() {
            return;
        }
        match prompt.what {
            PromptFor::Todo(link) => {
                let placement = match self.settings.todo_placement {
                    TodoPlacement::Line => Placement::Line,
                    TodoPlacement::Added => Placement::Added,
                };
                let added = self
                    .todos
                    .store
                    .update(cx, |s, cx| s.add(&text, Some(link), None, placement, cx));
                if added.is_some() {
                    let notice = spectrum_core::UserNotice::new(
                        tr_fill(cx, K::TodoAdded, &[("text", &text)]),
                        "",
                    );
                    show_notice(window, cx, &notice, Tone::Success);
                }
            }
            PromptFor::Note { doc, page, x, y } => match core::new_id() {
                Ok(id) => {
                    let note = Note::new(id, doc, page, f64::from(x), f64::from(y), &text);
                    self.todos.store.update(cx, |s, cx| s.save_note(note, cx));
                }
                Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
            },
        }
    }

    /// Add to-do here (the editor's right-click menu): the selected words when there are some, else the line.
    pub(super) fn on_add_todo_here(
        &mut self,
        _: &AddTodoHere,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.active() else { return };
        let file = slashed(&doc.rel);
        let text = doc.document.read(cx).buffer().text();
        let selection = doc.editor.read(cx).selections().primary().range();
        let words = &text[selection.clone()];
        let link = if !words.trim().is_empty() && words.chars().count() <= core::MAX_RANGE_TEXT {
            range_link(&text, &file, selection.start, selection.end)
        } else {
            line_link(&text, &file, selection.start)
        };
        let detail = where_text(&link, cx);
        self.ask(
            tr(cx, K::TodoAddATodo),
            detail,
            PromptFor::Todo(TodoLink::Line(link)),
            window,
            cx,
        );
    }

    /// What the PDF pane's menu and Notes list ask for.
    pub(super) fn on_pdf_todo_event(
        &mut self,
        event: &PdfPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.pdf_doc.as_deref().map(slashed) else {
            return;
        };
        let pdf_name = Path::new(&doc).with_extension("pdf");
        let pdf_name = pdf_name
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match event {
            PdfPanelEvent::AddNote { page, x, y } => {
                let page = u32::try_from(page + 1).unwrap_or(1);
                self.ask(
                    tr(cx, K::TodoAddNote),
                    tr_fill(cx, K::TodoPage, &[("page", &page)]),
                    PromptFor::Note {
                        doc,
                        page,
                        x: *x,
                        y: *y,
                    },
                    window,
                    cx,
                );
            }
            PdfPanelEvent::AddTodo { page } => {
                let page = u32::try_from(page + 1).unwrap_or(1);
                let link = TodoLink::Page {
                    doc,
                    page,
                    extra: serde_json::Map::new(),
                };
                self.ask(
                    tr(cx, K::TodoAddATodo),
                    tr_fill(cx, K::TodoFilePage, &[("name", &pdf_name), ("page", &page)]),
                    PromptFor::Todo(link),
                    window,
                    cx,
                );
            }
            PdfPanelEvent::RemoveNotes(ids) => self.remove_notes(ids, window, cx),
            PdfPanelEvent::ClearNotes(ids) => {
                let ids = ids.clone();
                let this = cx.entity().downgrade();
                let n = ids.len();
                let question = if n == 1 {
                    tr(cx, K::TodoDeleteNotesOne).to_owned()
                } else {
                    tr_fill(cx, K::TodoDeleteNotesMany, &[("n", &n)])
                };
                let (detail, delete) = (tr(cx, K::TodoNotesRemoved), tr(cx, K::TodoDelete));
                confirm(
                    window,
                    cx,
                    question,
                    detail.into(),
                    delete.into(),
                    move |window, cx| {
                        let _ = this.update(cx, |this, cx| this.remove_notes(&ids, window, cx));
                    },
                );
            }
            _ => {}
        }
    }

    fn remove_notes(&mut self, ids: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let gone = self.todos.store.update(cx, |s, cx| s.remove_notes(ids, cx));
        if gone.is_empty() {
            return;
        }
        let message = if gone.len() == 1 {
            tr(cx, K::TodoDeletedNote).to_owned()
        } else {
            tr_fill(cx, K::TodoDeletedNotes, &[("n", &gone.len())])
        };
        let store = self.todos.store.downgrade();
        show_undo(window, cx, message, move |_, cx| {
            let _ = store.update(cx, |s, cx| {
                for n in &gone {
                    s.save_note(n.clone(), cx);
                }
            });
        });
    }

    pub(super) fn todo_prompt(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let prompt = self.todos.prompt.as_ref()?;
        let this = cx.entity().downgrade();
        let dismiss = move |window: &mut Window, cx: &mut gpui_kit::App| {
            let _ = this.update(cx, |this, cx| this.finish_prompt(false, window, cx));
        };
        let body = div()
            .child(
                div()
                    .px(px(20.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_secondary)
                            .child(prompt.detail.clone()),
                    )
                    .child(Input::new(&prompt.input)),
            )
            .child(sheet_actions([
                PillButton::secondary("todo-prompt-cancel", tr(cx, K::TodoCancel))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.finish_prompt(false, window, cx)),
                    )
                    .into_any_element(),
                PillButton::primary("todo-prompt-ok", tr(cx, K::TodoAdd))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.finish_prompt(true, window, cx)),
                    )
                    .into_any_element(),
            ]));
        Some(sheet("todo-prompt", theme, 380., prompt.title, dismiss, body).into_any_element())
    }

    /// Insights' to-do list from the store: your open ones in order, then the marks in the files.
    pub(super) fn feed_insights(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.insights().cloned() else {
            return;
        };
        let list = {
            let store = self.todos.store.read(cx);
            let hues = store.hues();
            let mut mine: Vec<_> = store.mine().iter().filter(|t| !t.done).cloned().collect();
            core::sort_todos(&mut mine);
            let name = |p: &str| p.rsplit('/').next().unwrap_or(p).to_owned();
            let main = self.main_file.as_deref().map(slashed);
            let mut items: Vec<ListedTodo> = mine
                .into_iter()
                .map(|t| ListedTodo {
                    tag: match &t.link {
                        Some(TodoLink::Line(l)) => {
                            Some(format!("{}:{}", name(&l.file), store.where_is(l).0))
                        }
                        Some(TodoLink::Page { doc, page, .. }) if main.as_ref() == Some(doc) => {
                            Some(tr_fill(cx, K::TodoPage, &[("page", page)]))
                        }
                        Some(TodoLink::Page { doc, page, .. }) => Some(tr_fill(
                            cx,
                            K::TodoFilePage,
                            &[("name", &name(doc)), ("page", page)],
                        )),
                        Some(TodoLink::Key { key, .. }) => Some(key.clone()),
                        _ => None,
                    },
                    hue: hues.get(&t.id).copied(),
                    link: t.link.clone(),
                    text: t.text,
                })
                .collect();
            items.extend(store.source().iter().map(|s| {
                let file = slashed(&s.file);
                ListedTodo {
                    text: s.text.clone(),
                    tag: Some(format!("{}:{}", name(&file), s.line)),
                    hue: None,
                    link: Some(TodoLink::Line(LineLink {
                        file,
                        line: s.line,
                        ..LineLink::default()
                    })),
                }
            }));
            TodoList {
                open: store.counts().open,
                items,
            }
        };
        panel.update(cx, |p, cx| p.set_todos(list, cx));
    }

    /// Notes' documents and to-dos' files follow a file or folder renamed in the sidebar.
    pub(super) fn todos_follow_rename(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        let (root, from, to) = (self.root.clone(), slashed(from), slashed(to));
        let store = self.todos.store.downgrade();
        cx.spawn(async move |_, cx| {
            let unmoved = cx
                .background_executor()
                .spawn(async move { core::follow_rename(&root, &from, &to) })
                .await;
            if unmoved > 0 {
                tracing::warn!(unmoved, "some to-dos or notes couldn't follow the rename");
            }
            let _ = store.update(cx, TodoStore::load);
        })
        .detach();
    }

    /// The To-dos tab's body.
    pub(super) fn todos_tab(&self) -> impl IntoElement + use<> {
        div().flex_1().min_h_0().child(self.todos.panel.clone())
    }
}
