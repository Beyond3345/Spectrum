### A. Opus 5.5 Workflow Guardrails (Preventing Drift Across Sessions)

1. One Crate / One Vertical Slice Per Session

Never ask Opus 5.5 to "implement Phases 2 and 3 at once." Scope each session to a single crate or sub-module (e.g., `spectrum-editor/src/buffer.rs` + tests), verify with `just check`, and commit before moving on.

2. Maintain a Live `ARCHITECTURE_LEDGER.md`

At the end of each phase, have Opus update a short (<150 lines) ledger listing public traits, global state types, and crate entrypoints. Start every new session by reading `CODING_STANDARD.md` + `ARCHITECTURE_LEDGER.md` so it never invents duplicate helpers or parallel state stores.

3. Refuse Stubs & Fake Fallbacks

Watch for AI shortcuts like `// TODO: wire real PDFium later` or returning empty vectors to make tests pass. Enforce `clippy::todo = "warn"` and inspect every Phase's Definition of Done manually by running the real app.

4. Keep Reference Code Read-Only Beside the Rewrite

Keep the original Tauri `spectrum/` repo in the workspace as a read-only reference for business logic (e.g., TeX log regexes, BibTeX formatting, `palette.json`, conversion rules, SyncTeX quirks) so Opus ports proven edge-case logic rather than reinventing it from scratch.
