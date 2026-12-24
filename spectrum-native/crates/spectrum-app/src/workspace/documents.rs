//! Open files: one `SharedDocument` and one editor per file, shown as tabs (2.8's model). Saving
//! (atomic, the file's line endings kept), the pause-and-save, and what happens when a file
//! changes or goes away outside the app. Images and other files that aren't text open as a
//! preview in the editor's place.

use super::files::{FileKind, after_move, kind_of};
use super::marks::Marks;
use super::{ViewMode, WorkspaceView};
use gpui_kit::{
    AppContext, Context, Entity, Focusable, ImgResourceLoader, Resource, Subscription, Task, Window,
};
use spectrum_compile::OldEncoding;
use spectrum_core::UserNotice;
use spectrum_core::watcher::FsEvent;
use spectrum_editor::{
    DocumentEvent, Edit, EditorView, Language, SelectionSet, SharedDocument, Transaction,
};
use spectrum_i18n::settings::Key as S;
use spectrum_i18n::shell::Key as K;
use spectrum_ui::{Tone, show_notice, tr, tr_fill};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// 2.8 saved a file this long after the last keystroke.
const AUTOSAVE: Duration = Duration::from_millis(1500);

pub(super) struct OpenDoc {
    pub rel: PathBuf,
    pub document: Entity<SharedDocument>,
    pub editor: Entity<EditorView>,
    /// The file's text as last read or written, hashed: tells our own saves from outside changes.
    pub disk: u64,
    /// The file's encoding when it isn't UTF-8: saves keep it.
    pub encoding: Option<OldEncoding>,
    /// The newest text written, and the turn its writes take: see `write_in_turn`.
    pub written: Arc<Mutex<Written>>,
    /// The file was removed outside the app: marked in its tab, and not put back by a save
    /// unless the user asks.
    pub deleted: bool,
    pub marks: Marks,
    /// The version the language server was last sent.
    pub lsp_version: i32,
    pub autosave: Task<()>,
    /// The spelling and grammar check waiting for typing to pause.
    pub check: Task<()>,
    pub _subscriptions: Vec<Subscription>,
}

/// What shows in the editor's place for a file that isn't text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    Image(PathBuf),
    /// A file Spectrum can't show, with its size in bytes.
    Binary(u64),
}

fn text_hash(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

fn name_of(rel: &Path) -> String {
    rel.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn extension(rel: &Path) -> String {
    rel.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// A save. Text that is all the person's own (`own`: `SharedDocument::all_own`) goes to the file a link
/// names, so a `.bib` shared between projects gets it. With anything else in it (an AI change, a rename) a
/// link is replaced by the file, as every write the app makes itself does: a cloned project can link to
/// any file.
fn write_saved(abs: &Path, bytes: &[u8], own: bool) -> Result<(), spectrum_core::CoreError> {
    if own {
        spectrum_core::write_atomic_linked(abs, bytes)
    } else {
        spectrum_core::write_atomic(abs, bytes)
    }
}

/// The newest text of an open file that was written: the document's version and the text's hash.
#[derive(Default)]
pub(super) struct Written {
    version: u64,
    hash: Option<u64>,
}

/// What became of a save.
enum Wrote {
    /// `utf_8`: the text has a character the file's old encoding hasn't, so the file is UTF-8 now.
    Yes { utf_8: bool },
    /// Not made: a newer text is written already.
    Newer,
    /// Not made: the file has this text, which nobody here read or wrote.
    Changed(DiskText),
}

/// A file's text and its encoding ([`OldEncoding::read`]).
type DiskText = (String, Option<OldEncoding>);

/// The text at `abs` when it is neither `text` nor one read or written here last (`known`, hashed). The
/// watcher tells of most changes, but not of another computer's on a network drive, nor when it couldn't start.
fn changed_outside(
    abs: &Path,
    text: &str,
    known: [Option<u64>; 2],
    encoding: Option<OldEncoding>,
) -> Option<DiskText> {
    let theirs = OldEncoding::read(std::fs::read(abs).ok()?, encoding)?;
    let hash = Some(text_hash(&theirs.0));
    (theirs.0 != text && !known.contains(&hash)).then_some(theirs)
}

/// One write of an open file at a time, and never an older text after a newer one: a save still
/// waiting for a slow disk when a later save or the quit's write is done isn't made at all. Quitting
/// so waits for a write under way. Nor is a text written over one that came from outside (`disk`:
/// `OpenDoc::disk` as the save began).
fn write_in_turn(
    turn: &Mutex<Written>,
    abs: &Path,
    text: &str,
    own: bool,
    version: u64,
    (disk, encoding): (u64, Option<OldEncoding>),
) -> Result<Wrote, spectrum_core::CoreError> {
    let mut last = turn.lock().unwrap_or_else(PoisonError::into_inner);
    if last.version > version {
        return Ok(Wrote::Newer);
    }
    if let Some(theirs) = changed_outside(abs, text, [Some(disk), last.hash], encoding) {
        return Ok(Wrote::Changed(theirs));
    }
    let (bytes, utf_8) = OldEncoding::write(encoding, text);
    write_saved(abs, &bytes, own)?;
    *last = Written {
        version,
        hash: Some(text_hash(text)),
    };
    Ok(Wrote::Yes { utf_8 })
}

/// The hash of the newest text written, for `OpenDoc::disk`: `ours` unless a newer write is done.
fn newest(turn: &Mutex<Written>, ours: u64) -> u64 {
    let last = turn.lock().unwrap_or_else(PoisonError::into_inner);
    last.hash.unwrap_or(ours)
}

/// Replaces a document's text with a file's, changing only what differs so the cursor and the
/// scroll stay where they can, and marks it saved.
pub(super) fn replace_text(document: &Entity<SharedDocument>, new: &str, cx: &mut gpui_kit::App) {
    let new = new.replace("\r\n", "\n").replace('\r', "\n");
    let old = document.read(cx).buffer().text();
    let mut prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(prefix) || !new.is_char_boundary(prefix) {
        prefix -= 1;
    }
    let mut suffix = old[prefix..]
        .bytes()
        .rev()
        .zip(new[prefix..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(old.len() - suffix) || !new.is_char_boundary(new.len() - suffix) {
        suffix -= 1;
    }
    let edit = Edit::new(prefix..old.len() - suffix, &new[prefix..new.len() - suffix]);
    document.update(cx, |d, cx| {
        d.apply(
            Transaction::new(vec![edit]),
            &SelectionSet::default(),
            None,
            cx,
        );
        d.mark_saved(cx);
    });
}

/// Whether a file is text by its name.
fn is_text_file(rel: &Path) -> bool {
    matches!(
        extension(rel).as_str(),
        "tex"
            | "ltx"
            | "sty"
            | "cls"
            | "bib"
            | "bst"
            | "def"
            | "typ"
            | "md"
            | "markdown"
            | "txt"
            | "csv"
    )
}

/// Whether GPUI can draw a picture with this extension.
fn drawable(ext: &str) -> bool {
    matches!(ext, "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "bmp")
}

impl WorkspaceView {
    pub(super) fn doc_index(&self, rel: &Path) -> Option<usize> {
        self.docs.iter().position(|d| d.rel == rel)
    }

    /// The file being edited, when the open file is text.
    pub(super) fn active(&self) -> Option<&OpenDoc> {
        let rel = self.open_file.as_deref()?;
        self.docs.iter().find(|d| d.rel == rel)
    }

    /// The open file's editor, when it is text.
    pub fn editor(&self) -> Option<Entity<EditorView>> {
        self.active().map(|d| d.editor.clone())
    }

    /// The open files, in tab order.
    pub fn tabs(&self) -> Vec<PathBuf> {
        self.docs.iter().map(|d| d.rel.clone()).collect()
    }

    /// Shows the tab `by` places along, round the ends; from a file with no tab, the first or the last.
    pub(super) fn step_tab(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.docs.len().cast_signed();
        if count == 0 {
            return;
        }
        let shown = self.open_file.as_deref().and_then(|f| self.doc_index(f));
        let next = match shown {
            Some(ix) => ix.cast_signed() + by,
            None if by > 0 => 0,
            None => -1,
        };
        let rel = self.docs[next.rem_euclid(count).cast_unsigned()]
            .rel
            .clone();
        self.open(&rel, window, cx);
    }

    /// Whether an open file has changes that aren't saved.
    pub fn is_dirty(&self, rel: &Path, cx: &gpui_kit::App) -> bool {
        self.doc_index(rel)
            .is_some_and(|ix| self.docs[ix].document.read(cx).document().is_dirty())
    }

    /// Whether an open file was removed outside the app.
    pub fn is_deleted(&self, rel: &Path) -> bool {
        self.doc_index(rel).is_some_and(|ix| self.docs[ix].deleted)
    }

    /// What shows instead of the editor, for an image or a file that isn't text.
    pub fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    /// Opens a file in the editor slot, opening the folders above it in the tree. While the project is
    /// still being read, once it is.
    pub fn open(&mut self, rel: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = Some(rel.to_path_buf());
        self.reveal(rel, cx);
        cx.notify();
        if !self.loaded {
            self.open_first = Some(rel.to_path_buf());
        }
        if self.items.iter().any(|i| i.rel == rel && !i.is_dir()) {
            self.show_file(rel, window, cx);
        }
    }

    pub(super) fn show_file(&mut self, rel: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let ext = extension(rel);
        if ext == "pdf" {
            // a PDF shows where PDFs show; from editor only, the PDF comes back beside it (2.8)
            if self.view == ViewMode::Editor {
                self.view = ViewMode::Split;
            }
            self.pdf_doc = self
                .main_file
                .clone()
                .filter(|main| main.with_extension("pdf") == rel);
            let abs = self.root.join(rel);
            self.pdf.update(cx, |pdf, cx| pdf.open(abs, cx));
            cx.notify();
            return;
        }
        self.open_file = Some(rel.to_path_buf());
        self.preview = None;
        if let Some(ix) = self.doc_index(rel) {
            let focus = self.docs[ix].editor.focus_handle(cx);
            focus.focus(window, cx);
            self.active_changed(window, cx);
            return;
        }
        let abs = self.root.join(rel);
        // an .eps or .tif gets the plain card
        if kind_of(rel) == FileKind::Image && drawable(&ext) {
            self.preview = Some(Preview::Image(abs));
            self.active_changed(window, cx);
            return;
        }
        let rel = rel.to_path_buf();
        cx.spawn_in(window, async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move { std::fs::read(&abs) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.file_read(rel, read, window, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn file_read(
        &mut self,
        rel: PathBuf,
        read: std::io::Result<Vec<u8>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // another file was opened while this one was read
        if self.open_file.as_ref() != Some(&rel) || self.doc_index(&rel).is_some() {
            return;
        }
        let bytes = match read {
            Ok(bytes) => bytes,
            Err(err) => {
                let notice = UserNotice::new(
                    tr_fill(cx, K::CouldntOpenFile, &[("name", &name_of(&rel))]),
                    err.to_string(),
                );
                show_notice(window, cx, &notice, Tone::Error);
                self.open_file = None;
                self.active_changed(window, cx);
                return;
            }
        };
        let size = bytes.len() as u64;
        // only what is text by its name is read in an old encoding: any bytes are text in some
        let old = is_text_file(&rel);
        match OldEncoding::read(bytes, None).filter(|(_, encoding)| old || encoding.is_none()) {
            Some((text, encoding)) => {
                if let Some(encoding) = encoding {
                    let notice = UserNotice::new(
                        tr_fill(cx, K::OldEncoding, &[("name", &name_of(&rel))]),
                        tr_fill(cx, K::OldEncodingDetail, &[("encoding", &encoding.name())]),
                    );
                    show_notice(window, cx, &notice, Tone::Info);
                }
                self.add_doc(rel, (&text, encoding), window, cx);
            }
            None => self.preview = Some(Preview::Binary(size)),
        }
        self.active_changed(window, cx);
    }

    fn add_doc(
        &mut self,
        rel: PathBuf,
        (text, encoding): (&str, Option<OldEncoding>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let document = cx.new(|cx| SharedDocument::new(text, Language::from_path(&rel), cx));
        let editor = cx.new(|cx| {
            let mut editor = EditorView::new(document.clone(), window, cx);
            editor.set_bottom_corners(gpui_kit::px(spectrum_ui::PANEL_CORNER));
            editor
        });
        let subscriptions = vec![
            cx.subscribe_in(&document, window, Self::on_document_event),
            // the maths and figure previews it asks for
            cx.subscribe_in(&editor, window, Self::on_preview_event),
            // the dirty mark on the tab
            cx.observe(&document, |_, _, cx| cx.notify()),
            cx.subscribe_in(&editor, window, Self::on_language_event),
            // Accept and Reject on the Assistant's changes in it
            cx.subscribe_in(&editor, window, Self::on_hunk_event),
            // a pasted or dropped image goes to Insert figure
            cx.subscribe_in(&editor, window, Self::on_image_event),
        ];
        editor.focus_handle(cx).focus(window, cx);
        // as read, line endings and all: a save compares the file with it before writing
        let disk = text_hash(text);
        self.docs.push(OpenDoc {
            rel,
            document,
            editor,
            disk,
            encoding,
            written: Arc::default(),
            deleted: false,
            marks: Marks::default(),
            lsp_version: 0,
            autosave: Task::ready(()),
            check: Task::ready(()),
            _subscriptions: subscriptions,
        });
        let ix = self.docs.len() - 1;
        self.doc_opened(ix, window, cx);
        self.sync_todo_marks(cx);
    }

    fn on_document_event(
        &mut self,
        document: &Entity<SharedDocument>,
        event: &DocumentEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.docs.iter().position(|d| d.document == *document) else {
            return;
        };
        match event {
            DocumentEvent::Edited { changes, .. } => {
                self.docs[ix].marks.follow(changes);
                self.doc_edited(ix, changes, window, cx);
                self.figure_edited(ix, window, cx);
                self.live_edited(ix, cx);
                let document = document.downgrade();
                self.docs[ix].autosave = cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(AUTOSAVE).await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        let ix = this
                            .docs
                            .iter()
                            .position(|d| d.document.downgrade() == document);
                        // a file deleted outside isn't put back by the pause
                        if let Some(ix) = ix.filter(|&ix| !this.docs[ix].deleted) {
                            this.write_back_marks(ix, cx);
                            this.save(ix, window, cx).detach();
                        }
                    });
                });
            }
            DocumentEvent::Parsed => {}
            DocumentEvent::FoldsChanged => return,
        }
        if self.active().is_some_and(|d| d.document == *document) {
            self.refresh_outline(window, cx);
        }
    }

    /// Writes an open file to disk if it has changes. Resolves to whether it is saved.
    pub(super) fn save(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let doc = &self.docs[ix];
        let state = doc.document.read(cx);
        if !state.document().is_dirty() && !doc.deleted {
            return Task::ready(true);
        }
        // held until the user says which text to keep, and while the project is copied to this
        // computer (its new folder gets the text then: `write_into`)
        if self.disk_ask.iter().any(|a| a.rel == doc.rel) || self.moving() {
            return Task::ready(false);
        }
        // being renamed or put in the Bin: saved once its tab has followed
        if self.held.iter().any(|(from, _)| doc.rel.starts_with(from)) {
            return Task::ready(false);
        }
        let (text, version) = (state.buffer().file_text(), state.document().version());
        let own = state.all_own();
        let (abs, hash) = (self.root.join(&doc.rel), text_hash(&text));
        // an instruction file saved as typed here is the user's own: approved (session 6g). Not one an
        // agent's change or anything else went into since the last save: that is asked about.
        let told = spectrum_ai::instructions::read_by(&super::compile::slashed(&doc.rel))
            .filter(|_| own)
            .map(|_| (super::compile::slashed(&doc.rel), text.clone()));
        let document = doc.document.downgrade();
        let (turn, disk) = (doc.written.clone(), (doc.disk, doc.encoding));
        cx.spawn_in(window, async move |this, cx| {
            let written = cx
                .background_executor()
                .spawn(async move { write_in_turn(&turn, &abs, &text, own, version, disk) })
                .await;
            this.update_in(cx, |this, window, cx| {
                let ix = this
                    .docs
                    .iter()
                    .position(|d| d.document.downgrade() == document);
                match (written, ix) {
                    // a newer text was written meanwhile: saved if nothing was typed since that
                    (Ok(Wrote::Newer), Some(ix)) => {
                        !this.docs[ix].document.read(cx).document().is_dirty()
                    }
                    // asked about, as when the watcher tells of it
                    (Ok(Wrote::Changed(theirs)), Some(ix)) => {
                        let rel = this.docs[ix].rel.clone();
                        this.disk_text(&rel, theirs, cx);
                        false
                    }
                    (Ok(Wrote::Changed(_)), None) => false,
                    (Ok(Wrote::Yes { utf_8 }), Some(ix)) => {
                        if utf_8 {
                            this.now_utf_8(ix, window, cx);
                        }
                        let doc = &mut this.docs[ix];
                        doc.disk = newest(&doc.written, hash);
                        doc.deleted = false;
                        // typed into while it was written: still unsaved
                        if doc.document.read(cx).document().version() == version {
                            doc.document.update(cx, SharedDocument::mark_saved);
                        }
                        this.doc_saved(ix, cx);
                        if let Some((rel, text)) = told {
                            this.instructions_saved(rel, text, cx);
                        }
                        cx.notify();
                        true
                    }
                    (Ok(_), None) => true,
                    (Err(err), _) => {
                        show_notice(window, cx, &err.notice(), Tone::Error);
                        false
                    }
                }
            })
            .unwrap_or(false)
        })
    }

    /// A save had to leave the file's old encoding: said, since a preamble may name it.
    fn now_utf_8(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let doc = &mut self.docs[ix];
        let Some(old) = doc.encoding.take() else {
            return;
        };
        let notice = UserNotice::new(
            tr_fill(cx, K::NowUtf8, &[("name", &name_of(&doc.rel))]),
            tr_fill(cx, K::NowUtf8Detail, &[("encoding", &old.name())]),
        );
        show_notice(window, cx, &notice, Tone::Info);
    }

    /// Cmd/Ctrl+S: saves the open file. One deleted outside the app is put back only on a yes.
    pub fn save_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.open_file.clone().and_then(|rel| self.doc_index(&rel)) else {
            return;
        };
        if !self.docs[ix].deleted {
            self.save(ix, window, cx).detach();
            return;
        }
        let name = name_of(&self.docs[ix].rel);
        let document = self.docs[ix].document.downgrade();
        let this = cx.entity().downgrade();
        let title = tr_fill(cx, K::DeletedOutside, &[("name", &name)]);
        let (detail, button) = (tr(cx, K::DeletedOutsideDetail), tr(cx, K::SaveAnyway));
        spectrum_ui::confirm(
            window,
            cx,
            title,
            detail.to_owned(),
            button.to_owned(),
            move |window, cx| {
                let _ = this.update(cx, |this, cx| {
                    let ix = this
                        .docs
                        .iter()
                        .position(|d| d.document.downgrade() == document);
                    if let Some(ix) = ix {
                        this.save(ix, window, cx).detach();
                    }
                });
            },
        );
    }

    /// Saves every changed file (not ones deleted outside), as a compile does first.
    pub(super) fn save_all(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        let mut saves = Vec::new();
        for ix in 0..self.docs.len() {
            if !self.docs[ix].deleted {
                saves.push(self.save(ix, window, cx));
            }
        }
        cx.background_executor().spawn(async move {
            for save in saves {
                save.await;
            }
        })
    }

    /// A quit that can't be stopped, so nobody can be asked: files deleted outside the app whose tabs
    /// have unsaved text are written with the rest by the [`Self::flush_now`] that follows.
    pub fn put_back_deleted(&mut self, cx: &gpui_kit::App) {
        for doc in &mut self.docs {
            if doc.document.read(cx).document().is_dirty() {
                doc.deleted = false;
            }
        }
    }

    /// Writes every changed open file now, on this thread (quitting, leaving the project: session
    /// 10a). Returns the files that aren't saved, with why: ones that couldn't be written, and ones
    /// deleted outside, which only Save or [`Self::put_back_deleted`] puts back. A file still asked about ("changed on disk") is
    /// written once a checkpoint has the text on disk.
    pub fn flush_now(&mut self, cx: &mut Context<Self>) -> Vec<(PathBuf, String)> {
        let mut failed = Vec::new();
        // a change the watcher didn't tell of is asked about first, so the checkpoint takes it too
        for ix in 0..self.docs.len() {
            let doc = &self.docs[ix];
            let state = doc.document.read(cx);
            if !state.document().is_dirty() || doc.deleted {
                continue;
            }
            let (abs, text) = (self.root.join(&doc.rel), state.buffer().file_text());
            let last = doc.written.lock().unwrap_or_else(PoisonError::into_inner);
            let theirs = changed_outside(&abs, &text, [Some(doc.disk), last.hash], doc.encoding);
            drop(last);
            if let Some((theirs, encoding)) = theirs {
                let rel = doc.rel.clone();
                self.docs[ix].disk = text_hash(&theirs);
                self.docs[ix].encoding = encoding;
                self.ask_disk_change(rel, theirs, cx);
            }
        }
        let no_checkpoint = self.checkpoint_asked(cx).err();
        let deleted = tr(cx, K::TabDeleted);
        for doc in &mut self.docs {
            let state = doc.document.read(cx);
            if !state.document().is_dirty() {
                continue;
            }
            if doc.deleted {
                failed.push((doc.rel.clone(), deleted.to_owned()));
                continue;
            }
            if let Some(why) = &no_checkpoint
                && self.disk_ask.iter().any(|a| a.rel == doc.rel)
            {
                failed.push((doc.rel.clone(), why.clone()));
                continue;
            }
            let (text, version) = (state.buffer().file_text(), state.document().version());
            let mut abs = self.root.join(&doc.rel);
            // being renamed or put in the Bin, and gone from here already: written under its new
            // name, or not at all
            let held = self.held.iter().find(|(from, _)| doc.rel.starts_with(from));
            if let Some((from, to)) = held.filter(|_| !abs.exists()) {
                let Some(now) = to.as_ref().and_then(|to| after_move(&doc.rel, from, to)) else {
                    continue;
                };
                abs = self.root.join(now);
            }
            match write_in_turn(
                &doc.written,
                &abs,
                &text,
                state.all_own(),
                version,
                (doc.disk, doc.encoding),
            ) {
                // it changed again this instant: not written over
                Ok(Wrote::Changed(_)) => {
                    let why = tr_fill(cx, K::ChangedOnDisk, &[("name", &name_of(&doc.rel))]);
                    failed.push((doc.rel.clone(), why));
                }
                Ok(wrote) => {
                    if matches!(wrote, Wrote::Yes { utf_8: true }) {
                        doc.encoding = None;
                    }
                    doc.disk = text_hash(&text);
                    doc.document.update(cx, SharedDocument::mark_saved);
                }
                Err(err) => failed.push((doc.rel.clone(), err.to_string())),
            }
        }
        failed.extend(self.flush_composers(cx));
        failed
    }

    /// The project was copied to `root` (Move to this computer) while saves were held: every open
    /// file whose text the copy doesn't have is written there. The editors stay as they are; this
    /// workspace is left for the new folder's next.
    pub(super) fn write_into(&self, root: &Path, window: &mut Window, cx: &mut Context<Self>) {
        for doc in self.docs.iter().filter(|d| !d.deleted) {
            let state = doc.document.read(cx);
            // also a save that landed in the old folder after its file was copied
            let copied = std::fs::read(root.join(&doc.rel)).ok();
            let copied = copied.and_then(|bytes| OldEncoding::read(bytes, doc.encoding));
            let same = copied.is_some_and(|(there, _)| text_hash(&there) == doc.disk);
            if !state.document().is_dirty() && same {
                continue;
            }
            let text = state.buffer().file_text();
            let (bytes, _) = OldEncoding::write(doc.encoding, &text);
            if let Err(err) = spectrum_core::write_atomic(&root.join(&doc.rel), &bytes) {
                show_notice(window, cx, &err.notice(), Tone::Error);
            }
        }
    }

    /// Closes a tab, saving the file first. A tab whose text couldn't be written stays open.
    pub fn close_tab(&mut self, rel: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.doc_index(rel) else {
            return;
        };
        let doc = &self.docs[ix];
        if !doc.document.read(cx).document().is_dirty() {
            self.drop_doc(ix, window, cx);
            return;
        }
        let document = doc.document.downgrade();
        if doc.deleted {
            // nothing on disk has its text: closing asks first (Save, which puts it back, is ⌘S)
            let this = cx.entity().downgrade();
            let title = tr_fill(cx, K::DeletedOutside, &[("name", &name_of(&doc.rel))]);
            let (detail, button) = (tr(cx, S::SkDiscardDetail), tr(cx, S::SkDiscard));
            spectrum_ui::confirm(
                window,
                cx,
                title,
                detail.to_owned(),
                button.to_owned(),
                move |window, cx| {
                    let _ = this.update(cx, |this, cx| {
                        let ix = this
                            .docs
                            .iter()
                            .position(|d| d.document.downgrade() == document);
                        if let Some(ix) = ix {
                            this.drop_doc(ix, window, cx);
                        }
                    });
                },
            );
            return;
        }
        let save = self.save(ix, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if !save.await {
                return;
            }
            let _ = this.update_in(cx, |this, window, cx| {
                // found again, as tabs may have moved; one typed into meanwhile stays
                let ix = this.docs.iter().position(|d| {
                    d.document.downgrade() == document && !d.document.read(cx).document().is_dirty()
                });
                if let Some(ix) = ix {
                    this.drop_doc(ix, window, cx);
                }
            });
        })
        .detach();
    }

    /// Takes a file out of the tabs without saving it (it was closed, or moved to the Bin).
    pub(super) fn drop_doc(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        // what the highlights moved is written as the file is left
        self.write_back_marks(ix, cx);
        self.doc_closed(ix);
        let closed = self.docs.remove(ix);
        self.offers_closed(&closed.rel, cx);
        if self.open_file.as_ref() == Some(&closed.rel) {
            let next = self.docs.get(ix.min(self.docs.len().saturating_sub(1)));
            if let Some(next) = next.map(|d| d.rel.clone()) {
                self.show_file(&next, window, cx);
            } else {
                self.open_file = None;
                self.active_changed(window, cx);
            }
        }
        cx.notify();
    }

    /// A file was renamed in the tree: its tab follows.
    pub(super) fn doc_renamed(
        &mut self,
        from: &Path,
        to: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for ix in 0..self.docs.len() {
            if let Some(now) = super::files::after_move(&self.docs[ix].rel, from, to) {
                self.doc_moved(ix, now, window, cx);
            }
        }
        self.offers_renamed(from, to);
    }

    /// A change the watcher saw. An open file that changed is read again; one that went, alone or
    /// with its folder, is marked in its tab.
    pub(super) fn on_fs_event(&mut self, event: &FsEvent, _: &mut Window, cx: &mut Context<Self>) {
        let (FsEvent::Changed(abs) | FsEvent::Removed(abs)) = event else {
            // changes were missed: any open file or picture may be stale
            self.forget_pictures(Path::new(""), cx);
            for rel in self.docs.iter().map(|d| d.rel.clone()).collect::<Vec<_>>() {
                self.reread(rel, cx);
            }
            return;
        };
        // the watcher may spell the root the long way (/private/var for /var)
        let rel = abs
            .strip_prefix(&self.root)
            .ok()
            .or_else(|| {
                let real = self.real_root.as_ref()?;
                abs.strip_prefix(real).ok()
            })
            .map(Path::to_path_buf);
        let Some(rel) = rel else {
            return;
        };
        self.forget_pictures(&rel, cx);
        // a folder renamed or deleted is reported alone, without the files in it
        let inside = self.docs.iter().filter(|d| d.rel.starts_with(&rel));
        for rel in inside.map(|d| d.rel.clone()).collect::<Vec<_>>() {
            self.reread(rel, cx);
        }
    }

    /// Drops the picture at `rel` (or those in it) from GPUI's cache, which otherwise keeps the first one read
    /// until the app quits; what shows it reads it again.
    fn forget_pictures(&self, rel: &Path, cx: &mut Context<Self>) {
        let listed = self.items.iter().filter(|i| !i.is_dir()).map(|i| &*i.rel);
        // one that has just come isn't in the list yet, but may have been asked for already
        let changed = listed.filter(|f| f.starts_with(rel) && *f != rel);
        for file in changed.chain([rel]).filter(|f| drawable(&extension(f))) {
            let source = Resource::Path(self.root.join(file).into());
            // its texture goes too: the new picture gets one of its own. (One that wasn't cached starts
            // loading here, which the removal stops.)
            if let Some(Ok(old)) = cx.fetch_asset::<ImgResourceLoader>(&source) {
                cx.drop_image(old, None);
            }
            cx.remove_asset::<ImgResourceLoader>(&source);
        }
        cx.notify();
    }

    /// Reads an open file again and takes what changed.
    fn reread(&self, rel: PathBuf, cx: &mut Context<Self>) {
        let abs = self.root.join(&rel);
        cx.spawn(async move |this, cx| {
            // read whatever the event said: a save through a rename reports the file gone, then back
            let read = cx
                .background_executor()
                .spawn(async move { std::fs::read(&abs) })
                .await;
            let _ = this.update(cx, |this, cx| this.disk_changed(&rel, read, cx));
        })
        .detach();
    }

    fn disk_changed(&mut self, rel: &Path, read: std::io::Result<Vec<u8>>, cx: &mut Context<Self>) {
        let Some(ix) = self.doc_index(rel) else {
            return;
        };
        let known = self.docs[ix].encoding;
        match read.map(|bytes| OldEncoding::read(bytes, known)) {
            Ok(Some((text, encoding))) if encoding.is_none() || is_text_file(rel) => {
                self.disk_text(rel, (text, encoding), cx);
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                self.docs[ix].deleted = true;
                cx.notify();
            }
            // unreadable for now, or no longer text: leave the editor's copy alone
            _ => {}
        }
    }

    /// An open file has this text on disk.
    fn disk_text(&mut self, rel: &Path, (text, encoding): DiskText, cx: &mut Context<Self>) {
        let Some(ix) = self.doc_index(rel) else {
            return;
        };
        let hash = text_hash(&text);
        let doc = &mut self.docs[ix];
        doc.deleted = false;
        doc.encoding = encoding;
        if hash == doc.disk {
            cx.notify();
            return;
        }
        // the editor's own text: a save whose task was dropped after its write (another compile or
        // search replaced it). It is saved, and there is nothing to ask.
        if doc.document.read(cx).buffer().file_text() == text {
            doc.disk = hash;
            doc.document.update(cx, SharedDocument::mark_saved);
            self.disk_ask.retain(|a| a.rel != rel || a.keeping);
            self.doc_saved(ix, cx);
            cx.notify();
            return;
        }
        doc.disk = hash;
        let document = doc.document.clone();
        if !document.read(cx).document().is_dirty() {
            replace_text(&document, &text, cx);
            return;
        }
        self.ask_disk_change(rel.to_path_buf(), text, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_tell_texts_apart() {
        assert_eq!(text_hash("a\r\nb"), text_hash("a\r\nb"));
        assert_ne!(text_hash("a\r\nb"), text_hash("a\nb"));
        assert_eq!(extension(Path::new("figures/Plot.PNG")), "png");
        assert_eq!(name_of(Path::new("chapters/one.tex")), "one.tex");
    }
}
