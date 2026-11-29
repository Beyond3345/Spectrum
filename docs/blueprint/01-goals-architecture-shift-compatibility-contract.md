## Goals, Architecture Shift & Compatibility Contract

Today's Spectrum runs three layers: a thin Tauri 2 Rust shell (`src-tauri/src/main.rs`, 1.8k LOC),
a React + CodeMirror 6 + PDF.js frontend (`apps/frontend`, 98.5k LOC), and a Node.js + Fastify + LangGraph backend
(`apps/backend`, 88.2k LOC) communicating over localhost HTTP/SSE with a session cookie.
The rewrite collapses all three into **one native Rust binary** with direct in-process calls, GPU-rendered UI via GPUI,
and zero embedded browser or Node runtime.

-

spectrum-app (GPUI Window, Menus, Focus, Keymaps, Workspace Shell)
macOS Metal + Vibrancy • Windows DirectX 12 / Blade • Single Instance • OS File Associations

spectrum-editor
Rope + Tree-sitter + IME + Vim

spectrum-pdf
PDFium Tiles + SyncTeX + Notes

spectrum-ui + theme
GPUI Kit Facade + 12-Hue Palette

spectrum-diagram
Code + Live SVG/PDF Preview

Pure-Rust Domain & Service Crates (Tokio Runtime • Zero GPUI Dependency • 100% Unit-Testable)
spectrum-core • spectrum-compile • spectrum-lsp • spectrum-checkers (Harper/Hunspell) • spectrum-ai • spectrum-references • spectrum-git • spectrum-convert

Bundled Engines & On-Disk Data: Tectonic • Typst • TexLab • Tinymist • Biber • Pandoc • PDFium • ~/Documents/Spectrum • dictionaries/ • templates/ • skills/

### Non-Negotiable Compatibility Contract

- **100% v2.8.1 Feature Parity (No Features Dropped):** Spectrum **v2.8.1** is the binding feature baseline (tracked row-by-row in `spectrum-native/FEATURE_PARITY.md`). Every capability in 2.8.1 must be present in 3.0.0 — including Projects/Home folders & tags, First-Run setup, Insert/Floats, Figure/Math preview, PDF Presentation & Sidebar & Typst Live & Markdown Preview, Document Insights, Claims Ledger & Web Search, To-dos & Sticky Notes, the consolidated 5-studio visual Diagram Composer (absorbing all 9 v2.8.1 modes), Checkpoints & GitHub Sync, Agents/MCP/ACP/Personas/Skills, and Accessibility/Australian English copy — except the four items explicitly removed by the user on 29 Nov (1.10 migration notice, Change template / template transfer, PDF parsers like MinerU/Mathpix, and Export to Word).

- **Preserved Core Sectional Layout:** Keep the familiar 2.8.1 spatial structure — collapsible Left Sidebar with **Files / Research / To-dos** tabs at top, the **Outline** docked as a collapsible panel at the **bottom-left** (above Settings), **Editor on the left/center**, and **PDF preview on the right** (with Editor / Split / PDF view modes). Reorganising individual buttons, toolbars, and menus for cleaner native UX is encouraged.

- **Projects stay ordinary folders:** Existing folders in `~/Documents/Spectrum` (LaTeX, Typst, Markdown) open in place without migration.

- **Reuse bundled assets verbatim:** Keep existing `templates/`, `dictionaries/` (SCOWL / AussieDic + licences), `skills/`, `engines.json` checksums, and bundled CJK/mono fonts.

- **Engine compatibility:** Reuse the exact same bundled `tectonic`, `typst`, `texlab`, and on-demand `tinymist`, `biber`, `pandoc` binaries + system TeX Live / MiKTeX detection.

- **Settings & secrets migration (2.x → 3.0.0):** Read existing Spectrum 2.8.0 settings JSON gracefully on first launch (non-destructively migrating to v3.0.0 schema); store API keys and GitHub OAuth tokens in the OS keychain (macOS Keychain / Windows Credential Manager) via `keyring`.

- **Version 3.0.0 across all metadata:** Set `version = "3.0.0"` in `[workspace.package]` and inherit via `version.workspace = true` in every crate, macOS `Info.plist` (`CFBundleShortVersionString` / `CFBundleVersion`), Windows branded setup metadata (`spectrum-win-setup`), and About/Update dialogs.

Section 02
