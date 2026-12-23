//! The project's to-dos, groups, PDF notes and the marks in its source, as one model the To-dos tab, the editor's
//! highlights, Insights and the PDF pane read. Changes show at once and are written on the background executor;
//! a failed write puts that item back and says why (2.8's `useTodos`).

use gpui_kit::{Context, EventEmitter, Task};
use spectrum_core::UserNotice;
use spectrum_core::todos::{
    self as core, Counts, Groups, Note, Placement, Todo, TodoGroup, TodoLink, group_of,
};
use spectrum_editor::{Buffer, Language};
use spectrum_i18n::research::Key as K;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A mark the source leaves for later (`\todo`, `% TODO`, `// TODO`, `<!-- TODO -->`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceTodo {
    pub file: PathBuf,
    /// From 1.
    pub line: u32,
    pub text: String,
    pub kind: &'static str,
}

pub enum StoreEvent {
    /// Anything shown changed.
    Changed,
    Failed(UserNotice),
}

pub struct TodoStore {
    root: PathBuf,
    pub(crate) mine: Vec<Todo>,
    pub(crate) groups: Groups,
    pub(crate) notes: Vec<Note>,
    pub(crate) source: Vec<SourceTodo>,
    /// Each source file's text as last scanned (the editor's for open files), to find links again.
    pub(crate) texts: Arc<HashMap<PathBuf, String>>,
    loaded: bool,
    /// Counts changes made here, so a load begun before one can't put back what it changed.
    changes: u64,
    load_task: Task<()>,
    scan_task: Task<()>,
    /// Where each link points in `texts`: asked for every row at every redraw, and each a search of the file.
    places: RefCell<HashMap<String, Place>>,
}

/// A link's line, its last line, and whether its words are still there.
type Place = (u32, Option<u32>, bool);

impl EventEmitter<StoreEvent> for TodoStore {}

/// The files a scan reads: project paths, with the editor's text for open ones.
pub type ScanFiles = Vec<(PathBuf, Option<String>)>;

fn scan_files(root: &Path, files: ScanFiles) -> (Vec<SourceTodo>, HashMap<PathBuf, String>) {
    let mut found = Vec::new();
    let mut texts = HashMap::new();
    for (rel, open) in files {
        let Some(language) = Language::from_path(&rel).filter(|l| *l != Language::Bibtex) else {
            continue;
        };
        let Some(text) = open.or_else(|| std::fs::read_to_string(root.join(&rel)).ok()) else {
            continue;
        };
        let buffer = Buffer::from_text(&text);
        for t in spectrum_editor::todos(language, &buffer) {
            found.push(SourceTodo {
                file: rel.clone(),
                line: u32::try_from(t.line + 1).unwrap_or(u32::MAX),
                text: t.text,
                kind: t.kind,
            });
        }
        texts.insert(rel, buffer.text());
    }
    (found, texts)
}

impl TodoStore {
    pub fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            root,
            mine: Vec::new(),
            groups: Groups::new(),
            notes: Vec::new(),
            source: Vec::new(),
            texts: Arc::default(),
            loaded: false,
            changes: 0,
            load_task: Task::ready(()),
            scan_task: Task::ready(()),
            places: RefCell::default(),
        };
        this.load(cx);
        this
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    pub fn mine(&self) -> &[Todo] {
        &self.mine
    }

    pub fn groups(&self) -> &Groups {
        &self.groups
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn source(&self) -> &[SourceTodo] {
        &self.source
    }

    pub fn counts(&self) -> Counts {
        core::counts(&self.mine, self.source.len())
    }

    /// Each to-do's colour on the wheel.
    pub fn hues(&self) -> HashMap<String, usize> {
        core::todo_hues(&self.mine, &self.groups)
    }

    /// Reads the to-dos, groups and notes again (on open, and after the files changed outside).
    pub fn load(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let changes = self.changes;
        self.load_task = cx.spawn(async move |this, cx| {
            let (mine, groups, notes) = cx
                .background_executor()
                .spawn(async move {
                    (
                        core::read_todos(&root),
                        core::read_groups(&root),
                        core::read_notes(&root),
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.loaded = true;
                if this.changes == changes {
                    this.mine = mine;
                    this.groups = groups;
                    this.notes = notes;
                }
                cx.emit(StoreEvent::Changed);
                cx.notify();
            });
        });
    }

    /// Finds the marks in the source again.
    pub fn scan(&mut self, files: ScanFiles, cx: &mut Context<Self>) {
        let (root, had) = (self.root.clone(), self.texts.clone());
        self.scan_task = cx.spawn(async move |this, cx| {
            let (source, texts, same) = cx
                .background_executor()
                .spawn(async move {
                    let (source, texts) = scan_files(&root, files);
                    let same = *had == texts;
                    (source, texts, same)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.source != source || !same {
                    this.source = source;
                    this.texts = Arc::new(texts);
                    this.places.borrow_mut().clear();
                    cx.emit(StoreEvent::Changed);
                    cx.notify();
                }
            });
        });
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.changes += 1;
        cx.emit(StoreEvent::Changed);
        cx.notify();
    }

    fn failed(cx: &mut Context<Self>, title: K, err: &spectrum_core::CoreError) {
        let mut notice = err.notice();
        spectrum_ui::tr(cx, title).clone_into(&mut notice.title);
        cx.emit(StoreEvent::Failed(notice));
    }

    /// Saves a new or changed to-do, showing it at once; a failed save puts that one back.
    pub fn save(&mut self, todo: Todo, cx: &mut Context<Self>) {
        let old = self
            .mine
            .iter()
            .position(|t| t.id == todo.id)
            .map(|i| self.mine.remove(i));
        self.mine.push(todo.clone());
        self.changed(cx);
        let id = todo.id.clone();
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let saved = cx
                .background_executor()
                .spawn(async move { core::save_todo(&root, &todo).map(|()| todo) })
                .await;
            if let Err(err) = saved {
                let _ = this.update(cx, |this, cx| {
                    // a new one has no earlier copy to put back: it goes
                    this.mine.retain(|t| t.id != id);
                    this.mine.extend(old);
                    Self::failed(cx, K::TodoCouldntSave, &err);
                    this.changed(cx);
                });
            }
        })
        .detach();
    }

    /// Deletes to-dos; returns them for an Undo (which saves them again). A failed delete puts that one back.
    pub fn remove(&mut self, ids: &[String], cx: &mut Context<Self>) -> Vec<Todo> {
        let (gone, kept): (Vec<Todo>, Vec<Todo>) = std::mem::take(&mut self.mine)
            .into_iter()
            .partition(|t| ids.contains(&t.id));
        self.mine = kept;
        self.changed(cx);
        let root = self.root.clone();
        let deleting = gone.clone();
        cx.spawn(async move |this, cx| {
            let failed: Vec<(Todo, spectrum_core::CoreError)> = cx
                .background_executor()
                .spawn(async move {
                    deleting
                        .into_iter()
                        .filter_map(|t| core::delete_todo(&root, &t.id).err().map(|e| (t, e)))
                        .collect()
                })
                .await;
            if let Some(notice) = failed.first().map(|(_, err)| err.notice()) {
                let _ = this.update(cx, |this, cx| {
                    let title = spectrum_ui::tr(cx, K::TodoCouldntDelete).into();
                    cx.emit(StoreEvent::Failed(UserNotice { title, ..notice }));
                    this.mine.extend(failed.into_iter().map(|(t, _)| t));
                    this.changed(cx);
                });
            }
        })
        .detach();
        gone
    }

    /// A new to-do at its place in its list (Settings › Editor › New to-dos go), optionally linked and grouped.
    pub fn add(
        &mut self,
        text: &str,
        link: Option<TodoLink>,
        group: Option<String>,
        placement: Placement,
        cx: &mut Context<Self>,
    ) -> Option<Todo> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let id = match core::new_id() {
            Ok(id) => id,
            Err(err) => {
                Self::failed(cx, K::TodoCouldntAdd, &err);
                return None;
            }
        };
        let group = group.filter(|g| self.groups.contains_key(g));
        let mut todo = Todo::new(id, text, link, group);
        let here = group_of(&todo, &self.groups).to_owned();
        let list: Vec<Todo> = self
            .mine
            .iter()
            .filter(|t| group_of(t, &self.groups) == here)
            .cloned()
            .collect();
        todo.order = Some(core::new_order(
            &list,
            todo.link.as_ref(),
            placement,
            core::now_ms(),
        ));
        self.save(todo.clone(), cx);
        Some(todo)
    }

    /// Adds, changes or deletes (`None`) groups, showing it at once; a failed change puts them back.
    pub fn change_groups(
        &mut self,
        changes: BTreeMap<String, Option<TodoGroup>>,
        cx: &mut Context<Self>,
    ) {
        let before = self.groups.clone();
        for (id, g) in &changes {
            match g {
                Some(g) => self.groups.insert(id.clone(), g.clone()),
                None => self.groups.remove(id),
            };
        }
        self.changed(cx);
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { core::change_groups(&root, &changes) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(groups) => this.groups = groups,
                    Err(err) => {
                        this.groups = before;
                        Self::failed(cx, K::TodoCouldntChangeGroups, &err);
                    }
                }
                this.changed(cx);
            });
        })
        .detach();
    }

    /// Saves a note; one that can't be saved goes and says so.
    pub fn save_note(&mut self, note: Note, cx: &mut Context<Self>) {
        self.notes.retain(|n| n.id != note.id);
        self.notes.push(note.clone());
        self.changed(cx);
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let id = note.id.clone();
            let saved = cx
                .background_executor()
                .spawn(async move { core::save_note(&root, &note) })
                .await;
            if let Err(err) = saved {
                let _ = this.update(cx, |this, cx| {
                    this.notes.retain(|n| n.id != id);
                    Self::failed(cx, K::TodoCouldntSaveNote, &err);
                    this.changed(cx);
                });
            }
        })
        .detach();
    }

    /// Deletes notes; returns them for an Undo.
    pub fn remove_notes(&mut self, ids: &[String], cx: &mut Context<Self>) -> Vec<Note> {
        let (gone, kept): (Vec<Note>, Vec<Note>) = std::mem::take(&mut self.notes)
            .into_iter()
            .partition(|n| ids.contains(&n.id));
        self.notes = kept;
        self.changed(cx);
        let root = self.root.clone();
        let deleting = gone.clone();
        cx.spawn(async move |this, cx| {
            let failed: Vec<(Note, spectrum_core::CoreError)> = cx
                .background_executor()
                .spawn(async move {
                    deleting
                        .into_iter()
                        .filter_map(|n| core::delete_note(&root, &n.id).err().map(|e| (n, e)))
                        .collect()
                })
                .await;
            if let Some(notice) = failed.first().map(|(_, err)| err.notice()) {
                let _ = this.update(cx, |this, cx| {
                    cx.emit(StoreEvent::Failed(UserNotice {
                        title: spectrum_ui::tr(cx, K::TodoCouldntDeleteNote).into(),
                        ..notice
                    }));
                    this.notes.extend(failed.into_iter().map(|(n, _)| n));
                    this.changed(cx);
                });
            }
        })
        .detach();
        gone
    }

    /// The line a line link is on now, found again by its snippet in the text as last scanned.
    pub fn line_of(&self, link: &core::LineLink) -> u32 {
        self.texts
            .get(Path::new(&link.file))
            .map_or(link.line, |text| {
                core::find_line(text, link.line, link.snippet.as_deref())
            })
    }

    /// Where a line link points now: its line, for a range its last line too, and whether its words are still
    /// there (the editor's highlights override this for open files, see `todos::live`).
    pub fn where_is(&self, link: &core::LineLink) -> (u32, Option<u32>, bool) {
        let key = format!("{link:?}");
        if let Some(place) = self.places.borrow().get(&key) {
            return *place;
        }
        let place = self.find(link);
        self.places.borrow_mut().insert(key, place);
        place
    }

    fn find(&self, link: &core::LineLink) -> Place {
        let Some(range) = &link.range else {
            return (self.line_of(link), None, true);
        };
        let Some(text) = self.texts.get(Path::new(&link.file)) else {
            return (link.line, Some(range.end_line), !link.removed);
        };
        match core::find_range(text, link.line, range) {
            Some(at) => {
                let place = core::place_of(text, at.start, at.end);
                (place.line, Some(place.end_line), true)
            }
            None => (self.line_of(link), None, false),
        }
    }
}
