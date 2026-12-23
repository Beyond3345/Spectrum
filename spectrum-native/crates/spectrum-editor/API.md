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
  (typing), `Transaction::replace(range, text)` (cursor after it), `.with_selections` (clipped to the new text), `.with_kind(EditKind::{Insert, DeleteBackward, DeleteForward, Other})`;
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
- View (2c): `init(cx)` (default keys under `KEY_CONTEXT` "Editor"; the first `EditorView` warms the highlight queries). `SharedDocument::new(text,
  Option<Language>, cx)` is one open file shared by its views: `document()`, `buffer()`, `syntax()`, `scopes()`, `folds()`,
  `apply(tx, &selections, origin, cx)`, `undo`, `redo`, `break_undo_group`, `begin_undo_group` / `end_undo_group`,
  `set_language(Option<Language>, cx)` (after a rename), `mark_saved`, `all_own()` (every change since the last save is the person's own: typed, pasted or picked in an
  editor; false after `apply`, `EditorView::edit`, `apply_hunk` or taken ghost text, so after any AI change); emits `DocumentEvent::{Edited { changes, origin }, Parsed, FoldsChanged}`.
- `EditorView::new(Entity<SharedDocument>, window, cx)` (Focusable; emits `EditorEvent::{Edited, SelectionsChanged}`):
  `document()`, `selections()`, `set_selections`, `go_to_line(line)`, `caret_bounds(offset)` (window rectangle, for
  popovers), `edit(Transaction)` (a change the app makes: not the person's own, see `all_own`), `type_text`, `move_cursors(Motion, extend, window, cx)`, `scroll_by(px)`,
  `top_line()` (4c), `toggle_fold(line)`, `fold_all`, `unfold_all`, `is_folded`, `flash_line(line, colour, hold)` (held, then a 600 ms fade). Layers set from outside, following edits until set again:
  `set_diff_hunks(Vec<DiffHunk { lines, kind: HunkKind }>)`, `set_search_matches(ranges, active)`,
  `set_squiggles(Vec<Squiggle { range, kind: SquiggleKind }>)`, `set_line_markers(Vec<LineMarker { line, kind: MarkerKind }>)`,
  `set_ghost_text(Option<GhostText { offset, text }>)` (may hold several lines).
- Actions (namespace `editor`): Move*/Select* (Left, Right, Up, Down, WordLeft, WordRight, ToLineStart, ToLineEnd, PageUp,
  PageDown, ToStart, ToEnd), SelectAll, Backspace, Delete, DeleteWordLeft/Right, DeleteToRowStart/RowEnd/LineEnd, SplitLine, Transpose, SelectLine (the Mac's Standard-mode keys, bound in `Editor && standard`), Newline, Tab, Outdent, Undo, Redo, Copy, Cut,
  Paste, Fold, Unfold, FoldAll, UnfoldAll, Cancel; 2e: IndentLines, OutdentLines, ToggleComment (`%`, `//`, `<!-- -->`),
  MoveLinesUp/Down, DuplicateLinesUp/Down, DeleteLines, Bold, Italic, Emphasis (2.8's `wrapIn`), SelectNextMatch,
  SelectAllMatches, AddCursorAbove/Below, GoToMatchingBracket.
- Perf: `cargo test --release -p spectrum-editor --test perf -- --ignored --nocapture` (core, language layer); `--test frames` (view).
- Input, find, typing (2d). `EditorView` is a full `EntityInputHandler`: a composition is typed at every cursor (the
  platform's ranges are the primary's), is one undo step, is underlined, and the candidate window sits under it
  (`bounds_for_range`, window coordinates). The keyboard path pairs maths and brackets; `type_text` stays plain.
- `TypingSettings { continue_lists, close_maths, maths_preview, snippets: Rc<[UserSnippet]> }` is a GPUI global:
  `TypingSettings::from_settings(&AppSettings)` then `cx.set_global(..)` whenever settings change; `TypingSettings::get(cx)`
  falls back to everything but `maths_preview` on, with the starters. Snippets: `UserSnippet { id, name, trigger, kinds: Vec<Language>, body }`,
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
- Shortcuts (2e), `keymap`: `SHORTCUTS: &[Shortcut { id, label, group: ShortcutGroup, mac, other, action: Option<&str>,
  contexts }]` is 2.8's table (ids, labels, groups, per-platform defaults in 2.8's notation); each row names its GPUI action
  and key contexts, so `bind_shortcuts(&settings.shortcuts, cx)` binds editor, PDF and app keys alike, replacing whatever was
  bound to those actions (call after the other bindings; `init` binds the defaults). Rows whose action isn't registered yet
  wait for it: `editor::SuggestCompletion`, `spectrum::SaveCheckpoint`, `spectrum::CompileOpenDocument`,
  `spectrum::ToggleAssistant`, `spectrum::CheckGrammar` (name a new action so and its key binds). Settings helpers (11a):
  `shortcut(id)`, `shortcut_key(overrides, id, mac)`, `canonical`, `format_shortcut` (⇧⌘K / Ctrl+Shift+K), `to_keystrokes`
  (GPUI), `from_keystroke` (recording), `shortcut_problem(binding, id, overrides, mac)` (2.8's messages), `fixed_shortcuts(mac)` (Ctrl+Tab and Ctrl+Shift+Tab among them).
- Vim and Emacs (2e): what Vim has and `src/vim.rs` has not is taken whole, changes nothing and says so on the pill; `KeyMode::{Standard, Vim, Emacs}` is a global (`KeyMode::from_settings`); every `EditorView` holds a
  keystroke interceptor that, when its editor is focused, turns keys into its own commands before the key bindings
  (`src/vim.rs` is a pure state machine answering ops; Emacs is a table in `view/modal.rs`). `vim_mode() -> Option<VimMode>`;
  Normal mode draws a block cursor and refuses text input (IME too); a calm pill bottom-right shows the mode, pending keys,
  the `:` line or Emacs' prefix. `:w` dispatches `spectrum::SaveFile`, `:q` `spectrum::CloseTab`, Emacs' `M-g g`
  `editor::GoToLine` (by name, so the editor needs no app types).
- Suggested edits (6b): `set_hunk_blocks(Vec<HunkBlock { id, range (whole lines; empty = lines put in), text }>)` tints the
  replaced lines (− in the gutter) and draws `text` in block rows under them (+) with Accept and Reject; ranges follow edits.
  A click emits `HunkEvent::{Accept(id), Reject(id)}` (Reject has already taken the block away; `press_hunk` does what a click
  does); the owner then calls `apply_hunk(id) -> bool` (one undo step) or `remove_hunk(id)`; `hunk_blocks()`.
- Ghost text: Tab takes it (`GhostEvent::Accepted`, then the edit), Escape drops it (`GhostEvent::Dismissed`); `ghost_text()`.
- Completion, hover, fixes (5c). Pure: `complete(&CompletionRequest { text, cursor, language, file, explicit, snippets },
  &ProjectWords) -> Vec<CompletionItem>` (2.8's LaTeX commands, environments with indented bodies, `\end{…}`, labels,
  citations, packages, classes, files, siunitx units, `/` commands in prose; Typst and Markdown `@` keys and labels; Typst
  `#let` definitions and built-ins; user snippets when `explicit`). Tables: `src/completion/latex.json` (made from 2.8's
  `latexCommands.ts`, `latexEnvs.ts`, `units.js`). `CompletionItem { label, filter, detail, documentation, kind:
  CompletionKind, insert: CompletionInsert::{Text, Snippet}, from, past, boost, server }`, `merge(own, server)` (same
  name once, Spectrum's first), `rank(items, text, cursor) -> Vec<RankedItem>` (nucleo, each item against its own `from`),
  `shared_start`. `ProjectWords { scans: Vec<TexScan>, bib: Vec<BibKey>, files, main_file, typst_labels, typst_defs }`,
  `scan_tex(file, src)`, `typst_labels`, `typst_definitions`.
- View: `set_completion_project(Arc<ProjectWords>, file)`, `show_completions(explicit)` (Ctrl-Space, `ShowCompletions`),
  `add_server_completions(offset, items)`, `is_completing`, `completion_labels`, `accept_completion(row)`. Typing opens and
  narrows the list (background executor); Up/Down/Page/Return/Tab (Tab fills in the shared start)/Escape drive it before
  any key binding or Vim. `show_hover(HoverInfo { range, sections: Vec<HoverSection { kind: HoverKind, text }> })`
  (accepted only while the pointer rests in `range`), `hover()`; `show_fixes(FixMenu { range, title, items: Vec<FixItem {
  label, kind: FixKind, action: FixAction::{Replace, Edit, Command} }> })`, `fixes()`, `choose_fix(ix)`.
  `EditorView` emits `LanguageEvent::{Complete { offset, explicit }, Hover { offset } (after HOVER_DELAY), Definition
  (F12, ⌘/Ctrl-click), References (⇧F12), Rename (F2), Fixes (right-click on an underline, ⌘. / Ctrl+.), FixCommand(String), Format (⇧⌥F)}`.
  Actions: `ShowCompletions`, `GoToDefinition`, `FindReferences`, `RenameSymbol`, `ShowFixes`, `FormatDocument`.
- Insert and the whole outline (2f). `insert::insert_entries(Option<Language>) -> Vec<InsertEntry::{Item(&InsertItem { label,
  icon: IconName, text, select, block, packages }), Figure, Table, Diagram, Separator}>` (2.8's Insert (+) per language; LaTeX
  adds Footnote, Comment, Link), `insert::layout_insert(doc, from, to, text, InsertLayout::{Inline, Block, Float})`,
  `insert::block_at` (2.8's `blockAt`), `insert::is_figure_file`, `FIGURE_EXTENSIONS`. Preamble (2.8's `preamble.ts`, bytes):
  `add_packages(src, &[..], first) -> PackageEdit { source, added, no_document }` (style-guide order, idempotent),
  `add_libraries`, `loaded_packages`, `loaded_libraries`, `preamble_of`, `preamble_inputs(main, files, libraries, read)` (what the
  main file and the files its preamble `\input`s load), `change_between(before, after) -> (Range, String)` (one undo step),
  `add_typst_subfigure(src) -> Option<String>`, `TYPST_SUBFIGURE`, `PACKAGE_ORDER`.
  `EditorView::insert_at_cursor(text, InsertLayout, select: Option<&str>, cx) -> Range` (one undo step). `ImageEvent::{Pasted(Image),
  Files(Vec<PathBuf>)}`: Paste with an image and no text, a copied image file, or image files dropped (the cursor goes where
  they land) go to the app instead of the text.
- `includes(Language, text) -> Vec<Include { offset, name }>` (`\input`, `\include`, `\subfile`, `\import`; Typst `#include`),
  `resolve_include(language, including, main, name, &files)`, `document_outline(root, own, includes, outline_of)` (spliced,
  each file once; items from other files carry `OutlineItem::file`), `number_floats(&mut items, language)` ("Figure 2: …",
  "3.1" per chapter in LaTeX; titles numbered already, as TexLab's, are kept and counted). Sub-figure environments aren't outline items. `Syntax::highlight` highlights fenced Markdown
  code and Typst raw blocks that name `latex`/`tex`, `typst`/`typ`, `markdown`/`md` or `bibtex`/`bib` in that language.
- 11g-1: `GoToLine` (⌃G) opens a go-to-line bar where the find bar sits (`EditorView::ask_for_line`; `42`, `42:7`, `+5`,
  `-5`, `50%` as `CodeMirror`'s). Escape then Tab / Shift-Tab moves the focus out of the editor (2.8's way out). Return at the
  end of `\begin{name}` adds the matching `\end` at the same indent unless the document already closes it.
  `typst_string_at(text, offset) -> Option<&str>` (the quoted path under a click, for `resolve_include`);
  `link_external_labels(&mut scans)` (a linked `\externaldocument[prefix]`'s labels under its prefix).
- fin-c: `CompletionItem::library` (a reference library's item key: ranked under the rest, drawn with the Zotero mark; a filter
  starting with the label still bolds the label's matches), `library_query(text, cursor) -> Option<(from, typed)>` (a cite
  command's key with `LIBRARY_LETTERS` = 3 letters), `EditorView::add_library_completions(offset, items)` (each answer replaces
  the last), `LanguageEvent::LibraryPicked { item_key, key, at }`. Syntax check: `latex_problems(text, code_envs) ->
  Vec<SyntaxProblem { kind: ProblemKind::{MissingBrace, UnexpectedBrace, MismatchedEnvironment}, offset, line, message }>`
  (the tree skips comments, `\iffalse` and code environments; braces and `\begin`/`\end` paired by depth, nothing after
  `\end{document}`), `code_environments(text)` (the project's `\lstnewenvironment`, tcolorbox, fancyvrb and minted ones).
- `set_bottom_corners(px)`: rounds the text's bottom corners when nothing is under it in its panel. `EditorView::replace_all` returns the count, and the find bar says "{n} replaced" until the next step. An anchored pattern (`^`, `$`) finds places: empty matches, one a line.
