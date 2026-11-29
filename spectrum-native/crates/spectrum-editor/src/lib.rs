//! Code editor: the document core (buffer, selections, undo), the language layer (syntax
//! trees, highlighting, outline, folds, scope bars, to-dos) and the view that draws and edits a
//! document. See `DESIGN.md`.

mod buffer;
mod display;
mod document;
mod element;
mod history;
mod layout;
mod model;
mod scope;
mod selection;
mod style;
mod syntax;
mod todos;
mod view;

pub use buffer::{Bias, Buffer, Change, LineEnding, Point, PointUtf16};
pub use document::{Applied, Document, Edit, Transaction};
pub use history::{EditKind, GROUP_INTERVAL};
pub use model::{DocumentEvent, SharedDocument};
pub use scope::{MAX_SCOPE_DEPTH, Scope, ScopeMap};
pub use selection::{Selection, SelectionSet};
pub use syntax::{
    BACKGROUND_PARSE_BYTES, FOREGROUND_BUDGET, FoldRange, HIGHLIGHT_OVERSCAN, HighlightRole,
    HighlightSpan, Language, OutlineItem, OutlineKind, ParsedTree, Syntax,
};
pub use todos::{Todo, todos};
pub use view::{
    DiffHunk, EditorEvent, EditorView, GhostText, HunkKind, KEY_CONTEXT, LineMarker, MarkerKind,
    Motion, Squiggle, SquiggleKind, init,
};
