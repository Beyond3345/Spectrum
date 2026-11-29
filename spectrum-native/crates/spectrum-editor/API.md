# spectrum-editor API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-editor (document core, language layer and the view; the decision and what 2d–4b do: `crates/spectrum-editor/DESIGN.md`)


- Own editor on own core, not the kit's `Editor`. No GPUI in the core. Offsets are UTF-8 bytes.
- `Buffer` (read-only from outside): `from_text` (CRLF/CR → LF in memory, `line_ending()` kept, `file_text()`
  for saving), `version()`, `rope()` (clone = O(1) snapshot), `len`, `len_lines`, `len_utf16`, `text`,
  `slice`, `line`, `line_range`, `clip`, `clip_range`; conversions, all O(log n) and clamping:
  `offset_to_point` / `point_to_offset` (`Point`: line, byte column), `offset_to_point_utf16` /
  `point_utf16_to_offset` (`PointUtf16`), `offset_to_utf16` / `utf16_to_offset`, `range_to_utf16` /
  `range_from_utf16`, `offset_to_char` / `char_to_offset`.
- `Document::from_text`, `.buffer()`, `.version()`, `.apply(Transaction, &SelectionSet, Instant) -> Applied
  { changes, selections }`, `.undo()` / `.redo() -> Option<Applied>`, `can_undo`, `can_redo`,
  `break_undo_group`, `begin_undo_group` / `end_undo_group`, `mark_saved`, `is_dirty`, `set_line_ending`.
- `Transaction::new(Vec<Edit>)` (ranges from before the transaction), `Transaction::insert(&selections, text)`
  (typing), `.with_selections`, `.with_kind(EditKind::{Insert, DeleteBackward, DeleteForward, Other})`;
  `Edit::new(range, text)`. Typing groups into undo steps by `GROUP_INTERVAL` (400 ms) and word.
- `Change { start, removed, inserted, start_point, old_end_point, new_end_point, start_utf16, old_end_utf16 }`,
  `.old_end()`, `.new_end()`, `.map_offset(offset, Bias)`: what Tree-sitter and the LSP need per edit.
- `Selection { anchor, head }`, `SelectionSet` (sorted, merged, `primary()`; `new`, `cursor`, `add`,
  `collapse_to_primary`, `clip(&Buffer)`, `map(&[Change])`). Selections belong to a view, not the document.
- Language layer (2b, no GPUI): `Language::from_path` (LaTeX, Typst, Markdown, BibTeX; vendored
  tree-sitter-bibtex in `crates/spectrum-editor/vendor/`). `Syntax::new(lang, &buffer)`, `.parse(&buffer)`,
  `.edit(&buffer, &applied.changes)`, `.accept(ParsedTree, &buffer) -> bool`, `.tree()`, `.version()`;
  `ParsedTree::parse(lang, &rope, version)` on a background task for files over `BACKGROUND_PARSE_BYTES`
  (edits meanwhile are replayed). `.highlight(&buffer, lines) -> Vec<HighlightSpan { range, role: HighlightRole }>`
  (+`HIGHLIGHT_OVERSCAN` 40 lines, flat, roles not colours), `.outline(&buffer) -> Vec<OutlineItem { kind:
  OutlineKind::{Heading, Float, Entry}, level, title, detail, range, line }>`, `.folds(&buffer) ->
  Vec<FoldRange { start_line, end_line, hidden }>`. `ScopeMap::new(lang, &buffer)`, `.update(&buffer, &changes)`,
  `.depth(line) -> 0..=MAX_SCOPE_DEPTH`, `.innermost(line)`, `.scope(line, level) -> Option<Scope { level,
  open_line, close_line }>`. `todos(lang, &buffer) -> Vec<Todo { line, offset, kind, text }>`.
- `Syntax::edit` gives the tree up after `FOREGROUND_BUDGET` (3 ms); `.tree()` is then `None` until a background
  parse is accepted (`SharedDocument` does this). `ScopeMap::max_depth`, `.opens(line, level)`, `.closes(line, level)`.
- View (2c): `init(cx)` (default keys under `KEY_CONTEXT` "Editor"; warms the highlight queries). `SharedDocument::new(text,
  Option<Language>, cx)` is one open file shared by its views: `document()`, `buffer()`, `syntax()`, `scopes()`, `folds()`,
  `apply(tx, &selections, origin, cx)`, `undo`, `redo`, `break_undo_group`, `begin_undo_group` / `end_undo_group`,
  `mark_saved`; emits `DocumentEvent::{Edited { changes, origin }, Parsed, FoldsChanged}`.
- `EditorView::new(Entity<SharedDocument>, window, cx)` (Focusable; emits `EditorEvent::{Edited, SelectionsChanged}`):
  `document()`, `selections()`, `set_selections`, `go_to_line(line)`, `caret_bounds(offset)` (window rectangle, for
  popovers), `edit(Transaction)`, `type_text`, `move_cursors(Motion, extend, window, cx)`, `scroll_by(px)`,
  `toggle_fold(line)`, `fold_all`, `unfold_all`, `is_folded`. Layers set from outside, following edits until set again:
  `set_diff_hunks(Vec<DiffHunk { lines, kind: HunkKind }>)`, `set_search_matches(ranges, active)`,
  `set_squiggles(Vec<Squiggle { range, kind: SquiggleKind }>)`, `set_line_markers(Vec<LineMarker { line, kind: MarkerKind }>)`,
  `set_ghost_text(Option<GhostText { offset, text }>)` (may hold several lines).
- Actions (namespace `editor`): Move*/Select* (Left, Right, Up, Down, WordLeft, WordRight, ToLineStart, ToLineEnd, PageUp,
  PageDown, ToStart, ToEnd), SelectAll, Backspace, Delete, DeleteWordLeft/Right, Newline, Tab, Outdent, Undo, Redo, Copy, Cut,
  Paste, Fold, Unfold, FoldAll, UnfoldAll, Cancel. Not wired into the workspace yet (4b).
- Perf: `cargo test --release -p spectrum-editor --test perf -- --ignored --nocapture` (core, language layer); `--test frames` (view).
- Input, find, typing (2d). `EditorView` is a full `EntityInputHandler`: a composition is typed at every cursor (the
  platform's ranges are the primary's), is one undo step, is underlined, and the candidate window sits under it
  (`bounds_for_range`, window coordinates). The keyboard path pairs maths and brackets; `type_text` stays plain.
- `TypingSettings { continue_lists, close_maths, maths_preview, snippets: Rc<[UserSnippet]> }` is a GPUI global:
  `TypingSettings::from_settings(&AppSettings)` then `cx.set_global(..)` whenever settings change; `TypingSettings::get(cx)`
  falls back to everything on with the starters. Snippets: `UserSnippet { id, name, trigger, kinds: Vec<Language>, body }`,
  `clean_snippets(&Value)` (2.8's rules; not a list = `default_snippets()`), `expand(body, indent) -> Result<Expansion
  { text, fields }, SnippetError>`, `trigger_before(line_before, language, &snippets)`; `EditorView::insert_snippet(&snippet,
  range, cx)` for the Insert menu (Tab / Shift-Tab walk its fields, `${0}` last).
- Find: `SearchQuery { text, case_sensitive, whole_word, regex }`, `.matcher() -> Option<Result<Matcher, SearchError>>`,
  `Matcher::find_all(&str)`, `.replacement(text, range, with)` (`$&`, `$1`, `$$`). `EditorView::deploy_find(window, cx)`
  (⌘F / Ctrl+F; the bar sits over the editor's top right, outside its key context), `set_search_query`, `find_next(forward)`
  (⌘G ⇧⌘G / F3 ⇧F3), `replace_next(with)`, `replace_all(with) -> usize` (one undo step), `close_find`, `is_finding`.
  Matches are found on the background executor and follow edits. Actions: `Find`, `FindNext`, `FindPrevious`, `PreviewFigure`.
- Previews: `EditorView` also emits `PreviewEvent::{Maths(MathsSpan { range, tex, display }), MathsHidden, Figure(FigurePiece
  { piece, name })}`. Maths is asked for after the cursor rests `MATHS_PREVIEW_DELAY` (250 ms) in LaTeX or Markdown maths;
  answer with `set_maths_image(tex, impl Into<ImageSource>)` or `set_maths_note(tex, "No preview: …")`; Escape hides it
  until the cursor leaves. `preview_figure(cx)` (⌥⌘P / Shift+Alt+P) emits `Figure` with the piece 2.8's `figureAt` chose.
  Pure helpers: `maths_at(text, pos, start)`, `paragraph_start(text, pos)` (Markdown), `figure_at(text, selection)`.
- To-dos: `set_todo_marks(Vec<TodoMark { id, range, hue, title, words, gone: Option<TodoGone::{Removed, Changed}> }>)`
  and `todo_marks()` (ranges follow edits as 2.8's `todoHighlights.ts`: a view's edit is the person's, `origin: None` is a
  program's); `TODO` / `\todo` forms are washed on their own. `environment_at_cursor(cx)` (LaTeX) for the status line.
