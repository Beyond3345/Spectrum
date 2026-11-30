//! Code editor: the document core (buffer, selections, undo), the language layer (syntax
//! trees, highlighting, outline, folds, scope bars, to-dos) and the view that draws and edits a
//! document. See `DESIGN.md`.

mod buffer;
mod completion;
mod display;
mod document;
mod element;
mod history;
mod includes;
pub mod insert;
pub mod keymap;
mod layout;
mod maths;
mod model;
mod scope;
mod search;
mod selection;
mod snippets;
mod style;
mod syntax;
mod tex_context;
mod todos;
mod typing;
mod view;
mod vim;

pub use buffer::{Bias, Buffer, Change, LineEnding, Point, PointUtf16};
pub use completion::{
    BibKey, CompletionInsert, CompletionItem, CompletionKind, CompletionRequest, LIBRARY_LETTERS,
    ProjectWords, RankedItem, TexScan, complete, library_query, link_external_labels, merge, rank,
    scan_tex, shared_start, typst_definitions, typst_labels,
};
pub use document::{Applied, Document, Edit, Transaction};
pub use history::{EditKind, GROUP_INTERVAL};
pub use includes::{
    Include, document_outline, includes, number_floats, resolve_include, typst_string_at,
};
pub use maths::{FigurePiece, MathsSpan, figure_at, maths_at, paragraph_start};
pub use model::{DocumentEvent, SharedDocument};
pub use scope::{MAX_SCOPE_DEPTH, Scope, ScopeMap};
pub use search::{Matcher, SearchError, SearchQuery};
pub use selection::{Selection, SelectionSet};
pub use snippets::{
    Expansion, SNIPPET_BODY_MAX, SNIPPET_NAME_MAX, SnippetError, UserSnippet, clean_snippets,
    default_snippets, expand, trigger_before,
};
pub use syntax::{
    BACKGROUND_PARSE_BYTES, FOREGROUND_BUDGET, FoldRange, HIGHLIGHT_OVERSCAN, HighlightRole,
    HighlightSpan, Language, OutlineItem, OutlineKind, ParsedTree, ProblemKind, Syntax,
    SyntaxProblem, code_environments, latex_problems,
};
pub use todos::{Todo, todos};
pub use view::{
    DiffHunk, EditorEvent, EditorView, FixAction, FixItem, FixKind, FixMenu, GhostEvent, GhostText,
    HOVER_DELAY, HoverInfo, HoverKind, HoverSection, HunkBlock, HunkEvent, HunkKind, ImageEvent,
    KEY_CONTEXT, KeyMode, LanguageEvent, LineMarker, MATHS_PREVIEW_DELAY, MarkerKind, Motion,
    PreviewEvent, Squiggle, SquiggleKind, TodoGone, TodoMark, TypingSettings, init,
};
pub use vim::VimMode;
