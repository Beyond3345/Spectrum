# spectrum-editor: design

Session 2a, 28 Nov 2026. The decision the rest of Phase 2 builds on. Session 2b (29 Nov) added the
language layer, session 2c (29 Nov) the view and its element.

## Options

- **(a) Build on the kit's editor.** gpui-kit 0.11.0 ships a code editor (`gpui-base/src/input`,
  41,700 lines; styled wrapper in `gpui-component/src/input`). `spectrum-editor` would wrap its
  `EditorState` and add what is missing from outside.
- **(b) Our own document core and editor element**, taking kit pieces where they fit.
- **(c) Hybrid**: the kit's editor as the text surface, with our own document core beside it.

## Evidence

### Measured: the kit's editor is fast enough

A throwaway crate (not kept in the repo) opened the kit's `Editor` in an offscreen window with the
real Metal text system (`VisualTestAppContext`, as `spectrum-app/tests/snapshot.rs` does), loaded a
generated 20,000-line, 1.31 MB .tex (prose, maths, CJK, emoji) with soft wrap and a Tree-sitter
LaTeX grammar registered, and timed `window.draw`. Release build, M-series Mac, other builds
running at the time, so these are on the slow side. A screenshot confirmed real highlighted text.

| | 20k lines | 100k lines | Plan target |
|---|---|---|---|
| Open: `set_value` + first frame | 32–42 ms | 59 ms | < 30 ms |
| Idle frame | 0.8–0.9 ms | 1.9 ms | < 4 ms |
| Type a character: edit + frame, median (p95) | 1.8–2.4 ms (2.7) | 6.4 ms (7.0) | < 4 ms |
| Scroll, per frame | 0.8–1.0 ms | 2.7 ms | < 4 ms |

About 26 ms of the open is paid once per app run (a 2,000-line file takes 27 ms too), so the second
file would open well under 30 ms. The edit and the frame both grow with document size; the kit's
own doc comment says it "handles large text up to about 50K lines" and that it "aims at simple code
editing or display, not at being a full-featured code editor" (`base/state.rs`, `EditorState::new`).
A full Tree-sitter parse of the same file takes 117–131 ms, which the kit does on a background
thread after a 150 ms pause.

So speed does not rule the kit out at 20k lines. What it can be made to do decides it.

### Read: what the kit can and cannot do without a fork

| Must-have | Kit 0.11.0 |
|---|---|
| IME: marked text, UTF-16 ranges, `bounds_for_range` | Yes, complete and careful (`base/state.rs:4813–5420`). |
| Multi-cursor | Yes (Alt-click, add above/below, column select). But only the primary selection can be read from outside (`selections` is `pub(super)`), so our own commands cannot act on the others. |
| Ghost-text completion | Yes, through `CompletionProvider::inline_completion`. |
| Squiggles from byte ranges | Yes, `TextDecorationCollection`; ranges follow edits. |
| Git diff bar, fold chevrons, line numbers | Yes: `GutterDecoration`, `FoldIconRenderer`, `EditorLineNumberRenderer` (`#[doc(hidden)]`). |
| Nested scope bars, click to jump, diagnostic dots | No. The gutter strip is one column with one colour per line and no click. Only possible as a second element painted over the editor from `display_map()` and `scroll_offset()`. |
| Inline diff hunks with Accept / Reject | No. There are no view zones or block widgets: a line that is not in the buffer cannot be shown, so removed lines have nowhere to go. Range fills only. |
| Vim / Emacs | No modal input and no block cursor. Movement exists only as actions; transactions are private (`undo_manager.rs:120–144` are `pub(super)`), so a compound command (`:s`, `.`, a snippet) cannot be made one undo step. |
| Regex and whole-word find | No. `SearchMatcher::update_query(query, case_insensitive)` is the whole of it. |
| Snippets with tab stops | No. |
| Undo grouping by 400 ms / word | No. Grouping is by kind of edit only, with no setting. |
| LaTeX, Typst, BibTeX grammars | Not included, but `LanguageRegistry::register` takes ours. Markdown is built in. |
| Folds and outline from the AST | Folds yes. Outline needs the tree, which the editor's highlighter keeps to itself, so we would supply our own `InputHighlighter`. |
| A document without a window | No. The text lives inside `EditorState`, which needs a `Window` to be built. Two panes cannot share one buffer, and nothing can edit a file that is not on screen. |

## Decision

**(b): our own document core and our own editor element.**

The kit's editor is good and quick, but it is a closed widget: 14,000 lines of private state with a
handful of seams. Four things in the plan (inline diff hunks, Vim, regex find, snippets) need
changes inside it, which means forking 41,700 lines we did not write, five days after its release.
(c) is worse than either: two owners of the text, kept in step by events.

What we take from the kit, all without touching its internals:

- **The same `ropey` rope** (`=2.0.0-beta.1`, with the metrics the kit turns on), so a `Rope` can be
  handed to any kit API that wants one.
- **Its source as the reference** for the hard parts we now write ourselves: the IME handler
  (`gpui-base-0.11.0/src/input/base/state.rs:4813–5420`), wrapping
  (`editor/display_map/text_wrapper.rs`), hit testing and the caret (`base/element.rs`). It is
  Apache-2.0; note it in THIRD_PARTY_NOTICES if code is copied rather than read.
- **Its numbers as the bar**: our element must not be slower than 0.9 ms a frame and 2 ms for a
  keystroke with its frame at 20k lines.
- **Kit widgets through `spectrum-ui`** for the chrome around the text: popovers, lists, menus,
  scrollbar, tooltips, and its `Input` for the find bar.
- **The kit's `Input`, `Textarea` and `Editor`** for every other text field, as the plan says
  (search, chat composer, BibTeX fields, Settings, small read-only code views).

`spectrum-editor` does not import the kit, so the facade rule in CODING_STANDARD.md stands.

The cost is the one the plan already budgeted: sessions 2c and 2d write the element and the input
handler. The risk is the IME; 2d tests it by hand on both systems, as the plan already requires.

## The document core (built in 2a)

Pure logic, no GPUI. `src/buffer.rs`, `selection.rs`, `history.rs`, `document.rs`.

- **`Buffer`**: a rope of UTF-8 bytes with a `version` that goes up on every change, undo and redo
  included. It holds LF only: CRLF and lone CR are turned into LF on load and in every edit, the
  file's line ending is remembered, and `file_text()` puts it back for saving. So a line is exactly
  what `\n` separates and no cursor can land inside a CRLF.
- **Conversions** between byte offset, `Point` (line, byte column: Tree-sitter), `PointUtf16`
  (line, UTF-16 column: LSP), absolute UTF-16 offset (IME) and char index. All O(log n), all clamp
  rather than panic (past the end, inside a character, inside a surrogate pair, past a line's end).
- **`Document`** = buffer + history. Every change is a `Transaction` of `Edit`s in the coordinates
  from before it. `apply` returns the `Change`s in the order made, each carrying the points
  Tree-sitter's `InputEdit` and the LSP's incremental `didChange` need.
- **Undo** is a stack of transactions. Typing joins the step before it when it is the same kind of
  edit, the cursors have not moved, it is within 400 ms, and it is not the first white space after
  a word. `begin_undo_group` / `end_undo_group` make anything one step (IME composition, snippet,
  replace-all). `mark_saved` / `is_dirty` follow the saved step through undo and redo.
- **`SelectionSet`**: sorted, merged, with a primary. It belongs to a view, not the document, so
  two panes can share a document; a transaction takes the view's selections and returns the new
  ones, and `SelectionSet::map` moves another view's selections through the same changes.

Measured (`cargo test --release -p spectrum-editor --test perf -- --ignored --nocapture`), same
20,000-line file:

| | Median | p99 |
|---|---|---|
| Open (`Document::from_text`) | 0.87 ms | 0.97 ms |
| Open a CRLF file | 1.32 ms | 1.66 ms |
| Type one character (apply + undo record) | 0.96 µs | 1.46 µs |
| Offset ↔ UTF-16 point, UTF-16 offset, char index (all four) | 1.12 µs | 1.62 µs |
| Type one character at 100 cursors | 100 µs | 156 µs |
| Text for saving | 80 µs | 100 µs |

Undoing all of it (30,000 replacements in 1,668 steps) takes 29 ms.

## The language layer (built in 2b)

Pure logic on the buffer, no GPUI. `src/syntax.rs` (+ `syntax/`), `scope.rs`, `todos.rs`.

- **`Language::from_path`**: `.tex .ltx .latex .sty .cls .clo .dtx .ins .def .bbx .cbx .lbx .dbx`
  LaTeX, `.typ` Typst, `.md .markdown .mmd` Markdown, `.bib` BibTeX; anything else is plain text.
  Grammars: codebook-tree-sitter-latex, codebook-tree-sitter-typst, tree-sitter-md (block +
  inline), and tree-sitter-bibtex vendored in `vendor/` (built by `build.rs`; the crates.io crate
  wants tree-sitter 0.22).
- **`Syntax`** holds one tree. `Syntax::parse` parses now; for a file over
  `BACKGROUND_PARSE_BYTES` the view runs `ParsedTree::parse(language, &rope, version)` on the
  background executor and hands the result to `Syntax::accept`. Edits made meanwhile are kept and
  replayed onto the new tree, so typing during the 120 ms parse is not thrown away; `accept`
  refuses a result it cannot bring up to date. `Syntax::edit(&buffer, &applied.changes)` follows
  every transaction, undo and redo (tree edit + incremental reparse on the UI thread).
- **`Syntax::highlight(&buffer, lines)`** returns `HighlightSpan { range, role }` for the lines
  asked for plus 40 each way: sorted, never overlapping, innermost syntax wins. Roles, not colours
  (`HighlightRole`, 28 of them: command, keyword, environment, bracket, delimiter, operator, maths
  and its delimiters, string, number, constant, heading and its marker, label, reference,
  citation, emphasis, strong, strikethrough, code, link, field, variable, escape, list marker,
  quote, placeholder, comment). Fine-grained on purpose: 2e's calm themes merge them into a few
  soft colours. Queries are `syntax/queries/*.scm`; Markdown's inline grammar is parsed over the
  visible `inline` nodes on each call.
- **`Syntax::outline`**: LaTeX `\part`…`\subparagraph` (starred too; levels 0–6) with captioned
  figures, tables, algorithms and listings one level below; Typst `=` headings and captioned
  `#figure`s; Markdown ATX and setext headings; BibTeX entries (key, type in `detail`). Titles as
  2.8 showed them (`\texorpdfstring`, text styles, `…` for refs and cites, `~`). Each item's
  `range` is its whole section, so the heading at the cursor is a range test.
- **`Syntax::folds`**: LaTeX environments, sections, `\[…\]`, `\iffalse` blocks, and
  `\begingroup`/`\if…\fi` from the text; Typst sections, `{}`, `[]`, `()`, raw, maths, block
  comments; Markdown sections, fences, front matter, quotes, HTML; BibTeX entries.
  `FoldRange.hidden` keeps a closing `\end{…}`, `}` or fence in view.
- **`ScopeMap`**: per-line depth 0–8 for the scope bars, from the text (comments, strings, raw and
  maths skipped), so a half-typed `\begin{` does not make the bars jump. A bar runs from its
  `\begin` line to its `\end` line inclusive (2.8 drew only the lines between). `update` rescans
  the changed lines, shifts the ones below whose depth only moved, and stops at the first line
  whose starting state is unchanged. `innermost(line)` and `scope(line, level)` give the open and
  close lines for the active bar and for click-to-jump.
- **`todos(language, &buffer)`**: 2.8's `scanTodos` for one file: `\todo`, `\missingfigure`,
  `\fixme`, `\fx…` (not their definitions or commented-out uses) and `TODO`/`FIXME`/`XXX` in `%`
  comments; `// TODO` in Typst; `<!-- TODO -->` in Markdown.

Measured on the same 20,000-line file, release, M-series Mac with other builds running
(`cargo test --release -p spectrum-editor --test perf -- --ignored --nocapture`):

| | Median | p99 |
|---|---|---|
| First parse (background) | 118 ms | 190 ms |
| Incremental reparse after a keystroke | 0.70 ms | 0.94 ms |
| Highlight 60 lines (+40 overscan each way) | 0.47 ms | 0.55 ms |
| Scope map update after a keystroke (1 in 50 opens or closes an environment) | 5.6 µs | 20 µs |
| Scope map built from scratch | 5.0 ms | 5.2 ms |
| Outline, whole file | 4.3 ms | 5.4 ms |
| Folds, whole file | 13 ms | 14 ms |
| To-dos, whole file | 3.3 ms | 3.5 ms |

The plan's "typically < 0.3 ms" reparse is 0.7 ms with this grammar; still well inside a frame.
Compiling a highlight query costs ~30 ms once per language per run; `ParsedTree::parse` does it on
the background thread, a small file's first highlight pays it on the UI thread.

## The view and its element (built in 2c)

GPUI code: `src/model.rs`, `view.rs` (+ `view/`), `element.rs` (+ `element/gutter.rs`), `layout.rs`,
`display.rs`, `style.rs`. `spectrum-editor` still does not import the kit.

- **`SharedDocument`** (an entity) is one open file: the `Document`, its `Syntax`, `ScopeMap` and
  folds, kept current through every change. Views share it; each **`EditorView`** owns its
  selections, scroll position, closed folds and decorations. A change by one view reaches the
  others as `DocumentEvent::Edited`, and they move their selections and decorations through it.
- **Only the lines on screen are shaped.** Each line's row count sits in a running total
  (`RowIndex`); a line never shaped holds a guess from its length, and gets its true count when
  it is drawn. The scroll position is the top line plus an offset into it, so lines measured
  later, above or below, never move what is on screen. Scrolling walks line by line from that
  anchor; a jump of more than two screens goes by the guesses and is corrected as it lands.
- **A line is shaped once, whole**, then cut into rows. Wrap points come from GPUI's line wrapper
  (Unicode line breaking, grapheme-safe) with 2.8's hanging indent (the line's indent plus four
  columns) and 2.8's formula breaks (after `= + &` and a `,` outside a number, before `\cdot`,
  `\leq` and the like), which are fed to the wrapper as spaces in a copy of the text.
- **The shaped-line cache** is keyed (line, buffer version, wrap width) and capped at 2,000. A
  frame in which nothing changed reads no text and shapes nothing. After an edit every key has a
  new version, so a miss looks the line up by content (text, highlight spans, ghost text, width):
  a keystroke reshapes the line it changed, not the screen. Without that second key a keystroke
  cost 3.9 ms of reshaping; GPUI's own layout cache forgets a line two frames after it was last
  shaped.
- **Tabs** are widened to four-column stops in the shaped text, and **ghost text** is put into
  the shaped line where it stands: it pushes the rest of the line along, and each of its line
  breaks starts a row, so a suggestion of several lines moves the lines below it down without a
  separate block layer. Columns map both ways, so clicks and cursors never land inside either.
- **Paint order**: current line, diff tint, selections, search matches and the bracket pair,
  squiggles, text, cursors; then the gutter (scope bars, line numbers, dots, fold chevrons) and
  the scrollbar thumb.
- **Scope bars** are continuous rails, 2.5 px wide and 5 px apart, snapped to whole device pixels
  (2 px and 5 px at 100%). A rail is rounded and inset 3 px where its scope opens and closes; a
  line that closes one scope and opens the next (`} else {`) shows both ends. The innermost scope
  around the cursor is drawn at 0.9, the others at 0.5. A click on a rail goes to its scope's
  opening line, or to its closing line when the cursor is already on the opening one.
- **Folds are whole lines.** A closed fold hides the lines inside it; a closing `\end{…}` or `}`
  keeps its own line (CodeMirror joined it to the first). A cursor sent inside opens the fold.
- **A reparse has 3 ms** (`FOREGROUND_BUDGET`). A key that changes what the rest of a big file
  means (an unclosed `$` or `{` above 10,000 lines) took 50 ms to reparse; now the tree is given
  up, the old one (moved along with the edits) keeps colouring the text, and `SharedDocument`
  parses in the background. `init` compiles the four highlight queries in the background too.

Measured in an offscreen window with the Mac text system, same 20,000-line file, 900 px wide,
release, other builds running
(`cargo test --release -p spectrum-editor --test frames -- --ignored --nocapture`):

| | Median | p99 | Kit (2a) | Plan |
|---|---|---|---|---|
| Open in an open window: document, view, first frame | 14.1 ms | 15.8 ms | 32–42 ms | < 30 ms |
| Open in a new window | 18.5 ms | 27 ms | | |
| Idle frame | 0.43 ms | 0.55 ms | 0.8–0.9 ms | < 4 ms |
| Keystroke to frame (words, a command, Enter) | 1.44 ms | 1.61 ms | 1.8–2.4 ms | < 4 ms |
| Keystroke to frame, an unclosed `$` or `{` | 4.17 ms | 4.58 ms | | < 4 ms |
| Scroll frame | 0.26 ms | 0.65 ms | 0.8–1.0 ms | < 4 ms |
| Jump to a far line and draw | 1.9 ms | 2.2 ms | | |

A keystroke is about 1 ms of incremental reparse, 0.45 ms of highlighting and 0.25 ms of paint.
The unclosed `$` is the one number over the plan's 4 ms: its 3 ms budget and the frame. 2d's
bracket and `$` closing removes most of those keystrokes.

The view's own tests run headless on both systems (GPUI's test platform: `src/view/tests.rs`).

## Input, find and smart typing (built in 2d)

GPUI code in `src/view/{input,typing,find,find_bar,preview,todo_marks}.rs`; pure logic in `src/{tex_context,typing,
snippets,search,maths}.rs`, each with 2.8's `*.check.ts` cases as tests.

- **Input methods** go through `view/input.rs`. With several cursors the platform's range is the primary's and every
  cursor takes the same change relative to its own place (Zed's way), so a composition types at all of them. It opens
  an undo group (after breaking the typing before it), and a commit, `unmark_text` or an empty composition closes it.
  Smart typing never runs on composed text. Tested through GPUI's `ElementInputHandler` (`view/tests/ime.rs`): Pinyin,
  Jyutping with a selected candidate, U+282E2 (a surrogate pair), emoji, the accent popover, two cursors, cancel, and
  where the candidate window goes. The test platform cannot drive a real IME: hand tests remain (Windows checklist).
- **What typing keeps by position** (a composition, closers to step over, snippet fields) is moved through this view's
  own edits at once in `edited`: the document's event arrives only after the code that made the edit has set them anew,
  and mapping them again there moved them twice.
- **`tex_context`** is a hand-written scanner in place of 2.8's lookahead regex (the `regex` crate has none); it answers
  maths/text/definition and the open environments for `$`, Return, the maths preview and Preview this figure. It scans
  from the top of the file (a few ms at 20,000 lines), only on those keys and when the cursor rests.
- **Find** runs `regex` over a rope snapshot on the background executor; a result for an older version is dropped and
  the newer edit searches again. Next, Replace and All search at once on the UI thread if the text moved on.
- **The maths preview** asks rather than renders: `PreviewEvent::Maths` after 250 ms, and the popover shows what comes
  back. 2.8 used KaTeX in the WebView; 3.0.0 has no maths renderer yet, so the snapshot draws one with `latex` and
  `dvisvgm`. Preview this figure (C19) is the same: the editor picks the piece, 3d compiles it.

## What 2b–2e do differently from the plan

- **Bytes, not chars.** ropey 2 is byte-indexed; every offset in the crate's API is a UTF-8 byte.
  Convert at the edges only (LSP, IME).
- **2b (highlight, outline, folds, scope depths)** reads `Buffer::rope()` and follows
  `Applied::changes` (`start`, `old_end()`, `new_end()` and the three `Point`s are an `InputEdit`).
  Use Tree-sitter directly rather than the kit's `SyntaxHighlighter`: its hand-off from a background
  parse (`apply_background_tree`) is crate-private, and the first parse of a 20k-line .tex takes
  about 120 ms, so it must run off the UI thread on a rope snapshot (`rope().clone()` is O(1)) and
  be dropped if `version` moved. Incremental reparses stay on the UI thread. The kit's
  `highlighter.rs` shows the rope `TextProvider` and injections (Markdown needs them).
  Done as above; a background result is caught up rather than dropped.
- **For 2c**: per transaction call `syntax.edit` and `scopes.update` with `applied.changes`;
  highlight when the version changes or the viewport leaves the overscan. Run outline, folds and
  to-dos when edits settle (debounced), not per keystroke: folds take 13 ms at 20k lines, so if
  that shows as a dropped frame, give `Syntax` a `Send` snapshot (tree clone + rope clone, both
  O(1)) and compute them on the background executor. Bars take their hues from
  `SpectrumTheme::scope_bar_color(level - 1)`.
- **2c (element, gutter)** wraps `Document` in an entity shared by its views; each view owns a
  `SelectionSet`. The display map needs three layers from the start: wrap, fold, and **blocks**
  (rows that are not in the buffer) for diff hunks and their Accept / Reject row. The gutter is
  ours, so Snippet A applies as written.
  Done, except blocks: rows that are not in the buffer exist for ghost text only (they are rows
  of the line they belong to). A removed line of a diff hunk and its Accept / Reject row need a
  row count added per line in `RowIndex` and painted by the element; that is 6b's, and
  `set_diff_hunks` tints lines until then. Snippet A's bars are drawn as rails, not per line.
- **For 2d**: `view/input.rs` already is an `EntityInputHandler` (typing, one composition as one
  undo step, the caret's rectangle for the candidate window); 2d hand-tests it, and handles a
  composition at several cursors. Smart typing hooks in at `EditorView::type_text` and
  `newline`; find sets `set_search_matches`; completion and hover anchor on `caret_bounds`.
  Cursor moves and Backspace already step by grapheme. Still 2d's: `⌘D`, `⇧⌘L`, cursors above and
  below, comment, move and duplicate lines, `⌘]` `⌘[`, go to line's UI, go to matching bracket
  (`movement::matching_bracket` finds the pair), a timer for drag-scrolling past the edge.
- **For 2e**: add 2.8's themes as rows of `spectrum_theme::EDITOR_THEMES` and make
  `SpectrumTheme::editor()` read the two settings; the font and size are `view/frame.rs`'s
  `prepare`. Keys are bound in `view/actions.rs` under `KEY_CONTEXT`; Vim binds in the same
  context and needs a block cursor from `Frame::caret`.
- **For 4b**: `spectrum_editor::init(cx)` at startup; one `SharedDocument` per open file (decode
  it first), one `EditorView` per pane; `go_to_line` for SyncTeX and the outline; save with
  `buffer().file_text()` then `mark_saved`. Tabs, save, reload on disk change and the right-click
  menu are the workspace's.
- **2d (input, IME, search, snippets)** builds `EntityInputHandler` on `range_from_utf16` /
  `range_to_utf16` and wraps a composition in an undo group. Find is ours and uses `regex` on the
  rope. Backspace and cursor movement must step by grapheme cluster, which the core leaves to the
  commands. Completion, hover and the find bar are built from `spectrum-ui` widgets; the kit's own
  completion menu is `pub(crate)`.
- **2e (themes, shortcuts, Vim)** drives `Document` and `SelectionSet` through transactions; the
  block cursor is drawn by our element. Themes: all of 2.8's `editorThemes.ts` with exact colours,
  2.8's Spectrum pair kept as "Spectrum Classic Light / Dark" (`spectrum-classic-light`,
  `spectrum-classic-dark`), and a new default "Spectrum Light / Dark" (`spectrum-light`,
  `spectrum-dark`) from the plan's editor design, so the theme model is a table of named themes
  with the plan's pair as one entry, not derived from `SpectrumTheme` alone. See "Editor themes" in
  `docs/REWRITE_V3_PLAN.md`. Each theme is a table from `HighlightRole` to colour (2.8's 12 per-role
  overrides map onto groups of roles); the writing workspace stays soft and near-mono, so the new
  Spectrum pair gives most roles the text colour or a pastel and keeps vivid hues out.
- **Look.** 2.8's CSS is never the visual goal. Whatever the plan does not draw (completion list,
  hover and maths popovers, find bar, diff hunk chrome, fold placeholder) is designed in the plan's
  system: its tokens, 16/12/10 radii, area colours and tinted pills. 2.8 is for behaviour only.
- **File reading is not here.** Whoever opens files decodes them (BOM, non-UTF-8 via
  `encoding_rs`) and hands `Document::from_text` a `&str`.
