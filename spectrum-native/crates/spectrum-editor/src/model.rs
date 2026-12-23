// the `_parse` and `_folds` tasks are held to keep them running; assigning another cancels one
#![allow(clippy::used_underscore_binding)]

//! One open file, shared by every view that shows it: the document with its syntax tree, scope
//! depths and folds, all kept current through each change.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AppContext as _, Context, EntityId, EventEmitter, Task};

use crate::{
    Applied, BACKGROUND_PARSE_BYTES, Buffer, Change, Document, FoldRange, Language, ParsedTree,
    ScopeMap, SelectionSet, Syntax, Transaction,
};

/// Folds are found again this long after the last change (they take 13 ms at 20,000 lines).
const FOLDS_DELAY: Duration = Duration::from_millis(300);

#[derive(Clone, Debug)]
pub enum DocumentEvent {
    /// The text changed. `changes` are in the order made; `origin` is the view that made them,
    /// which already has its new selections.
    Edited {
        changes: Rc<[Change]>,
        origin: Option<EntityId>,
    },
    /// The first syntax tree of a big file arrived: colours change though the text did not.
    Parsed,
    FoldsChanged,
}

pub struct SharedDocument {
    document: Document,
    syntax: Option<Syntax>,
    scopes: Option<ScopeMap>,
    folds: Rc<[FoldRange]>,
    /// Goes up when the tree changes without an edit, so views drop colours they cached.
    syntax_epoch: u64,
    /// A background parse is running; its result catches up with edits made meanwhile.
    parsing: bool,
    /// Text has gone in since the last save that the person didn't put there in an editor themselves.
    not_own: bool,
    _parse: Task<()>,
    _folds: Task<()>,
}

impl EventEmitter<DocumentEvent> for SharedDocument {}

impl SharedDocument {
    /// Takes a file's text (already decoded). `None` is plain text. A big file's first parse
    /// runs in the background; until it lands the text is uncoloured.
    pub fn new(text: &str, language: Option<Language>, cx: &mut Context<Self>) -> Self {
        let document = Document::from_text(text);
        let mut this = Self {
            syntax: language.map(|l| Syntax::new(l, document.buffer())),
            scopes: language.map(|l| ScopeMap::new(l, document.buffer())),
            document,
            folds: Rc::from([]),
            syntax_epoch: 0,
            parsing: false,
            not_own: false,
            _parse: Task::ready(()),
            _folds: Task::ready(()),
        };
        this.parse_first(cx);
        this
    }

    fn parse_first(&mut self, cx: &mut Context<Self>) {
        self.parsing = false;
        self._parse = Task::ready(());
        if self.document.buffer().len() < BACKGROUND_PARSE_BYTES {
            if let Some(syntax) = &mut self.syntax {
                syntax.parse(self.document.buffer());
            }
            self.refresh_folds(cx);
        } else {
            self.parse_in_background(cx);
        }
    }

    fn parse_in_background(&mut self, cx: &mut Context<Self>) {
        let Some(language) = self.language() else {
            return;
        };
        let (rope, version) = (self.buffer().rope().clone(), self.buffer().version());
        self.parsing = true;
        let parse = cx.background_spawn(async move { ParsedTree::parse(language, &rope, version) });
        self._parse = cx.spawn(async move |this, cx| {
            let parsed = parse.await;
            // the document may be gone by now; nothing to do then
            let _ = this.update(cx, |this, cx| {
                this.parsing = false;
                let Some(syntax) = &mut this.syntax else {
                    return;
                };
                if !syntax.accept(parsed, this.document.buffer()) {
                    // it missed an edit: parse what is here now, once, on this thread
                    syntax.parse(this.document.buffer());
                }
                this.syntax_epoch += 1;
                this.refresh_folds(cx);
                cx.emit(DocumentEvent::Parsed);
                cx.notify();
            });
        });
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn buffer(&self) -> &Buffer {
        self.document.buffer()
    }

    pub fn language(&self) -> Option<Language> {
        self.syntax.as_ref().map(Syntax::language)
    }

    /// The file is of another type now (it was renamed): the text is parsed and coloured again.
    pub fn set_language(&mut self, language: Option<Language>, cx: &mut Context<Self>) {
        if self.language() == language {
            return;
        }
        self.syntax = language.map(|l| Syntax::new(l, self.document.buffer()));
        self.scopes = language.map(|l| ScopeMap::new(l, self.document.buffer()));
        if self.syntax.is_none() && !self.folds.is_empty() {
            self.folds = Rc::from([]);
            cx.emit(DocumentEvent::FoldsChanged);
        }
        self.parse_first(cx);
        self.syntax_epoch += 1;
        cx.emit(DocumentEvent::Parsed);
        cx.notify();
    }

    pub fn syntax(&self) -> Option<&Syntax> {
        self.syntax.as_ref()
    }

    pub fn scopes(&self) -> Option<&ScopeMap> {
        self.scopes.as_ref()
    }

    /// The foldable ranges, as of the last time edits settled.
    pub fn folds(&self) -> &Rc<[FoldRange]> {
        &self.folds
    }

    pub(crate) fn syntax_epoch(&self) -> u64 {
        self.syntax_epoch
    }

    /// Makes a transaction for the view `origin`, whose selections `selections` are. For a change the app
    /// makes (an AI edit, a rename, a file's new text): [`Self::all_own`] is false until the next save.
    pub fn apply(
        &mut self,
        tx: Transaction,
        selections: &SelectionSet,
        origin: Option<EntityId>,
        cx: &mut Context<Self>,
    ) -> Applied {
        self.not_own = true;
        self.apply_own(tx, selections, origin, cx)
    }

    /// [`Self::apply`] for what the person does in an editor themselves.
    pub(crate) fn apply_own(
        &mut self,
        tx: Transaction,
        selections: &SelectionSet,
        origin: Option<EntityId>,
        cx: &mut Context<Self>,
    ) -> Applied {
        let applied = self.document.apply(tx, selections, Instant::now());
        self.changed(&applied, origin, cx);
        applied
    }

    pub fn undo(&mut self, origin: Option<EntityId>, cx: &mut Context<Self>) -> Option<Applied> {
        let applied = self.document.undo()?;
        self.changed(&applied, origin, cx);
        Some(applied)
    }

    pub fn redo(&mut self, origin: Option<EntityId>, cx: &mut Context<Self>) -> Option<Applied> {
        let applied = self.document.redo()?;
        self.changed(&applied, origin, cx);
        Some(applied)
    }

    /// The next change starts a new undo step, as after a click.
    pub fn break_undo_group(&mut self) {
        self.document.break_undo_group();
    }

    /// See [`Document::begin_undo_group`].
    pub fn begin_undo_group(&mut self) {
        self.document.begin_undo_group();
    }

    pub fn end_undo_group(&mut self) {
        self.document.end_undo_group();
    }

    /// Whether every change since the last save is the person's own: typed, pasted or picked in an editor.
    /// False once anything else has changed the text (an AI change accepted, a rename, a format), which a
    /// save must then never write through a link (`spectrum_core::write_atomic_linked`).
    pub fn all_own(&self) -> bool {
        !self.not_own
    }

    pub fn mark_saved(&mut self, cx: &mut Context<Self>) {
        self.document.mark_saved();
        self.not_own = false;
        cx.notify();
    }

    fn changed(&mut self, applied: &Applied, origin: Option<EntityId>, cx: &mut Context<Self>) {
        if applied.changes.is_empty() {
            return;
        }
        let buffer = self.document.buffer();
        if let Some(syntax) = &mut self.syntax {
            syntax.edit(buffer, &applied.changes);
        }
        if let Some(scopes) = &mut self.scopes {
            scopes.update(buffer, &applied.changes);
        }
        // the reparse ran out of time and gave the tree up: parse off the UI thread
        if !self.parsing && self.syntax.as_ref().is_some_and(|s| s.tree().is_none()) {
            self.parse_in_background(cx);
        }
        let settle = cx.background_executor().timer(FOLDS_DELAY);
        self._folds = cx.spawn(async move |this, cx| {
            settle.await;
            let _ = this.update(cx, Self::refresh_folds);
        });
        cx.emit(DocumentEvent::Edited {
            changes: applied.changes.as_slice().into(),
            origin,
        });
        cx.notify();
    }

    // ponytail: found on the UI thread once edits settle (13 ms at 20,000 lines); give Syntax a
    // Send snapshot and move this to the background executor if that frame is ever felt.
    fn refresh_folds(&mut self, cx: &mut Context<Self>) {
        let Some(syntax) = &self.syntax else {
            return;
        };
        let folds: Rc<[FoldRange]> = syntax.folds(self.document.buffer()).into();
        if folds != self.folds {
            self.folds = folds;
            cx.emit(DocumentEvent::FoldsChanged);
            cx.notify();
        }
    }
}
