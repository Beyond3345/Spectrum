## PHASE 2 High-FPS Native Code Editor (Rope + Tree-sitter + IME + Vim)
High-FPS Native Code Editor (Rope + Tree-sitter + IME + Vim)
Crate: spectrum-editor

Where to Use GPUI Kit vs. Custom Editor Canvas

Use **GPUI Kit's text inputs** for all form fields, settings, BibTeX fields, search bars, and the AI chat composer.
For the main LaTeX/Typst/Markdown code editor, build a dedicated `spectrum-editor` (or start from GPUI Kit's multi-line code input as a Phase 2 prototype and replace its rendering core with the Rope + Tree-sitter + virtualized canvas below) so 20k-line files, Vim/Emacs modes, inline AI diffs, and Jyutping IME hit 120Hz cleanly.

#### Exact Implementation Steps

- **Document & Rope Layer (`buffer.rs`):**

- Back text storage with `ropey::Rope`. Maintain a monotonically increasing `version: u64` for LSP synchronization and highlight cache invalidation.

- Implement a transaction-based undo/redo stack (grouping rapid keystrokes within 400ms or word boundaries) and multi-cursor / selection model (`Vec<Selection>` sorted and merged).

- Provide fast O(log N) conversions between byte offset, UTF-16 `(line, col)` (required by LSP & macOS IME), and char index.

- **Incremental Syntax Highlighting (`highlight.rs`):**

- Integrate `tree-sitter` with grammars for LaTeX, Typst, Markdown, and BibTeX. On edit, call `tree.edit(&InputEdit)` and reparse incrementally (typically <0.3ms).

- Run Tree-sitter highlight queries only for the **visible viewport line range + 40 lines overscan**, mapping captures directly to `SpectrumTheme` syntax colours (`command`, `bracket`, `comment`, `math`, `string`, `heading`).

- Extract document outline (`\section`, `\subsection`, Typst `= Heading`, Markdown `#`) and foldable ranges directly from the Tree-sitter AST.

- **GPU Viewport & Line Shaping (`view.rs`, `element.rs`):**

- Implement a custom GPUI `Element` for the editor canvas. Compute visible line range from scroll offset + line height; never lay out off-screen lines.

- Cache `ShapedLine` per `(line_idx, buffer_version, wrap_width)` in a bounded LRU cache so scrolling and cursor blinking do zero re-shaping.

- Render in strict Z-order: active line highlight → diff hunk background → selection rects → search match highlights → diagnostic/spell squiggles → shaped text runs → ghost-text AI completion → crisp cursor(s).

- Render synchronized gutter (`scope_gutter.rs`): line numbers, fold chevrons, **nested Spectrum Scope Gutter Bars** (`2px` rounded vertical bars, `2px` gap, up to 8 depths cycling the 6-colour scope palette for LaTeX environments, Typst blocks, and Markdown fences, with active-scope highlight), git diff bar, and diagnostic/todo markers.

- **Smart Academic Editing & Snippets (`smart_typing.rs`, `snippets.rs`, `math_preview.rs`):**

- Port Spectrum's smart-typing helpers from `apps/frontend/src/editor/smartTyping.ts`: auto-closing `$`, `\(`, `\[`, `\left(` (`closeMaths`); auto-continuing `\item` and Typst list items on Enter (`continueLists`).

- User snippets (`trigger + Tab` expansion with tab-stop placeholders) and inline `% TODO` / `// TODO` highlight tracking (`todos.ts` / `todoHighlights.ts`).

- **Inline Math & Figure Preview at Cursor (`math_preview.rs`, `figure_preview.rs`):** When the cursor sits inside `$...$` or `\[...\]`, debounce 250ms, render to SVG in the background, and show a crisp floating popover; support `Mod-Alt-p` (macOS) / `Shift-Alt-p` (Windows, avoiding AltGr) to compile just the `tikzpicture`, `table`, or `equation` at the cursor in isolation.

- **25 Built-In Editor Themes & Customizable Shortcuts (`shortcuts.ts`):** Port all 25 themes from `editorThemes.ts` (independent Light/Dark picks + 12 per-role overrides) and the full customizable shortcut table (`Mod-Enter` Compile, `Mod-b`/`Mod-i`/`Shift-Mod-e` LaTeX wrapping, `Mod-1/2/3` layout views, `Alt-Click` multi-cursor, `Mod-Click` Go to Definition).

- **Insert Menu, Floats Panel & Cross-File Outline (Session `2f` + `2b` follow-ups):**

- Language-aware **Insert (`+`)** menu, **Insert Figure** & **Insert Table** cards, pasted/dropped image import, and automatic preamble package insertion.

- Cross-file outline across `\input` / `#include` files, automatic figure numbering, highlighting inside Markdown/Typst code fences, words marked as to-dos, and `Esc` then `Tab` keyboard focus escape.

- **Keyboard, Clipboard, Search & IME (`input.rs`, `vim.rs`, `search.rs`):**

- Implement GPUI's `EntityInputHandler` trait completely (`text_for_range`, `selected_text_range`, `marked_text_range`, `replace_text_in_range`, `replace_and_mark_text_in_range`, `bounds_for_range`) — **critical for Chinese/Cantonese Jyutping IME** and macOS accent popovers.

- Implement Find & Replace bar (literal, case-sensitive, whole-word, regex via `regex` crate) with live match count and jump.

- Add optional Vim/Emacs keymap state machine as a thin action-translation layer over core editor commands (`MoveUp`, `DeleteWord`, `Yank`, etc.), never tangled into buffer logic.

#### Definition of Done

Opening a 20,000-line `.tex` file takes <30ms; typing and scrolling stay locked at 120fps (<4ms frame time).
Chinese/Jyutping IME composition, undo/redo, folding, bracket matching, and regex find/replace all work cleanly on macOS and Windows.
