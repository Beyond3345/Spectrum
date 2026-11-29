## PHASE 5 LSP Integration & In-Process Spelling/Grammar
LSP Integration & In-Process Spelling/Grammar
Crates: spectrum-lsp, spectrum-checkers

#### Exact Implementation Steps

- **`spectrum-lsp`:**

- Implement a lightweight async JSON-RPC 2.0 stdio transport (`Content-Length` framing) using `lsp-types` over Tokio child processes for `texlab` (LaTeX/BibTeX) and `tinymist` (Typst).

- Wire lifecycle: `initialize`, `textDocument/didOpen`, incremental `didChange`, `didSave`, `publishDiagnostics`, `completion`, `hover`, `definition`, `rename`, and `documentSymbol` (feeding the Outline panel).

- Auto-restart crashed language servers with exponential backoff (max 3 retries).

- **`spectrum-checkers` (Zero WASM / Zero N-API! — Upgraded for v3.0.0):**

- **Harper Grammar (port edge cases from `grammarService.js`):** Check for the latest `harper-core` release (upgrading from 2.8.0's `3.0.0` WASM build) and add it directly as a Rust crate dependency.

• **Lazy init:** Do not allocate Harper's dictionary (~150–200 MB) until the first grammar check runs (keeps idle RAM <90 MB!).

• **50k-char chunking & cancellation:** Process long theses in `50_000`-char parts checking an `AtomicBool` cancel token between parts.

• **Dialects & house rules:** Support all 5 dialects (`en-AU` default, `en-US`, `en-GB`, `en-CA`, `en-IN`), Oxford comma mode (`avoid | require | off`), style toggle, and per-project `ownWords`.

• **Markup & CJK safety:** Mask LaTeX/Typst markup at identical offsets (set `fixable = false` if a span overlaps markup) and blank non-Latin scripts (`OTHER_SCRIPT`) inside English prose runs so inline Chinese never triggers false errors.

- **Hunspell Spelling:** Check `hunspell/hunspell` for updates beyond `1.7.6`, refresh `native/hunspell/core/*.cxx` + `checkers.lock.json` hashes, compile via `build.rs` + `cc`, and expose a safe Rust wrapper (`SpellChecker::new(aff, dic)`) loading updated `dictionaries/` (SCOWL / AussieDic / user languages + personal word list).

- **LanguageTool (Optional):** Async HTTP client to configured local/remote LanguageTool server.

- Run checkers on a debounced background task (350ms after typing stops) and push squiggle ranges + quick-fix suggestions into `spectrum-editor`.

- **Languages, Dictionary Downloads & Grammar Panel UI (Session `5d`):**

- Multi-language list & paragraph auto-detection, dictionary catalogue downloads from `languages.json`, LanguageTool install & local server lifecycle, Check Grammar side panel, ignored rules, and per-project personal dictionary editor.

#### Definition of Done

TexLab & Tinymist provide completions, hover docs, Go to Definition, Rename, and live diagnostics in the editor.
In-process Harper + Hunspell check prose in <15ms on a 5,000-word paper with one-click quick-fix replacement.
