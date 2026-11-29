# Architecture ledger

What exists, so no session duplicates it. Update at the end of every session. Keep under 150 lines: API detail goes in each crate's
`API.md`, not here.

## Crate graph

| Crate | Kind | Depends on |
|-------|------|------------|
| spectrum-core | pure lib | — (reqwest, rusqlite on macOS, rusty-leveldb) |
| spectrum-compile, -ai, -references, -convert | pure lib | core |
| spectrum-git | pure lib | core (git2 without https or ssh, similar, reqwest) |

| spectrum-compile, -git, -convert | pure lib | core |
| spectrum-ai (lib + bin `spectrum-tools`) | pure lib | core, compile, git, win-sandbox (rmcp, regex, sha2); never references, which depends on it |
| spectrum-references | pure lib | core, ai, compile (fancy-regex, quick-xml, reqwest, sha1, uuid) |
| spectrum-lsp | pure lib | — (lsp-types, tokio, url) |
| spectrum-checkers | pure lib | core (harper-core, Hunspell C++ via cc, reqwest) |
| spectrum-theme | GPUI lib | — |
| spectrum-ui | GPUI lib | theme |
| spectrum-editor | GPUI lib | core, theme, ui (ropey, gpui-pre as `gpui`; never gpui-kit, not even for tests) |

| spectrum-ui | GPUI lib | theme, core (UserNotice) |
| spectrum-editor | GPUI lib | core, theme, ui |
| spectrum-pdf | GPUI lib | core, compile, theme, ui (pdfium-render, crossbeam-channel, futures, image) |
| spectrum-diagram | GPUI lib | core, compile, theme, ui, editor, pdf |
| spectrum-app (bin `spectrum`) | GPUI bin | every lib |
| spectrum-win-setup | GPUI bin | theme, ui |
| spectrum-win-sandbox | Win32 bin + pure lib (the client) | — (windows-sys, serde, base64) |
| spectrum-xtask | build bin | — |

## Tooling

- `cargo xtask check`: the gate (fmt, clippy `-D warnings`, test). `cargo xtask fetch-pdfium`: PDFium for tests and dev builds.
- `SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-app --test snapshot`: renders views offscreen to
  `target/snapshots/*.png` (Mac only; cases live in its `mod mac`). Add a case there for every new view.
- `cargo test --release -p spectrum-editor --test frames -- --ignored --nocapture`: the editor's frame times in an
  offscreen window (Mac only). A view's logic is tested headless with `#[gpui::test]` (see `spectrum-editor/src/view/tests.rs`).

## Public API

Each crate's API is in `crates/<crate>/API.md`; read only the ones your session uses.

- `spectrum-theme` — [API.md](crates/spectrum-theme/API.md)
- `spectrum-ui` — [API.md](crates/spectrum-ui/API.md) — the only crate besides theme that imports `gpui_kit::component`
- `spectrum-app` — [API.md](crates/spectrum-app/API.md) — lib; the writing loop (open, save, compile, PDF, jumps, checks) is `workspace/`
- `spectrum-core` — [API.md](crates/spectrum-core/API.md)
- `spectrum-compile` — [API.md](crates/spectrum-compile/API.md) — depends on spectrum-core; tokio `process`
- `spectrum-checkers` — [API.md](crates/spectrum-checkers/API.md)
- `spectrum-lsp` — [API.md](crates/spectrum-lsp/API.md) — needs a Tokio runtime; the caller finds the binaries
- `spectrum-ai` — [API.md](crates/spectrum-ai/API.md) — session 6a: providers only
- `spectrum-editor` — [API.md](crates/spectrum-editor/API.md) — document core, language layer and the view; the decision and what 2d–4b do: `crates/spectrum-editor/DESIGN.md`
- `spectrum-pdf` — [API.md](crates/spectrum-pdf/API.md) — 4a: engine, cache, colours, panel; 4b: page text, double-click, SyncTeX pulse; 4c: selection, links, search, notes
- `spectrum-win-sandbox` — [API.md](crates/spectrum-win-sandbox/API.md) — lib: Spectrum's side, every platform; bin `spectrum-win-sandbox.exe`: the worker
- `spectrum-git` — [API.md](crates/spectrum-git/API.md) — session 8; blocking calls go off the UI thread, async ones on the Tokio runtime
- `spectrum-references` — [API.md](crates/spectrum-references/API.md) — session 7: logic only; 7b/7c build the UI. Async network on Tokio; file IO blocking

## Globals

- `SpectrumTheme` (spectrum-theme); the kit's `Theme` is driven from it, never edited directly.
- spectrum-app: `shell::Paths` (the app's folders), the workspace's engines (`workspace::set_toolchain`) and checkers, each
  found once per run off the UI thread.

## Events and actions

- `spectrum_app::actions` (namespace `spectrum`): ShowCommandPalette (Mod-Shift-P), QuickOpen (Mod-P), ShowProjects,
  ShowThemePreview, NewProject (Mod-N, Home), GoUpFolder (Mod-Up, Home), OpenProject, ToggleSidebar (Mod-\, also Home), NewFile (Mod-N), NewFolder
  (Mod-Shift-N), RenameFile (F2, FileTree), MoveFileToBin (Cmd-Backspace / Delete, FileTree), RefreshFiles,
  CompileProject (Mod-Enter), StopCompile, SaveFile (Mod-S), CloseTab, ShowEditorOnly / ShowEditorAndPdf / ShowPdfOnly
  (Mod-1/2/3), ToggleTools, UseLight/Dark/SystemAppearance, UseSpectrum/SimpleColours. Key contexts: `Spectrum` >
  `Home` | `Workspace` > `FileTree` | `Editor` | `PdfPanel`; `Palette`.
- `HomeEvent::Open`, `WorkspaceEvent::{ShowProjects, Switch(SwitchTo)}`, `PaletteEvent::{Confirmed, Dismissed}`, `PdfPanelEvent::DoubleClicked`.
