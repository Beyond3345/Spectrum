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
| spectrum-ai | pure lib | core, compile, git, win-sandbox (rmcp, regex, sha2); never references, which depends on it |
| spectrum-references | pure lib | core, ai, compile (fancy-regex, quick-xml, reqwest, sha1, uuid) |
| spectrum-tools (bin `spectrum-tools`) | pure bin | ai, references: the agent's tools server, its own crate as it links both |

| spectrum-core | pure lib | — |
| spectrum-compile, -ai, -references, -git | pure lib | core |
| spectrum-convert | pure lib | core, compile, checks (typst-syntax, fancy-regex) |
| spectrum-lsp | pure lib | — (lsp-types, tokio, url) |
| spectrum-checkers | pure lib | core (harper-core, Hunspell C++ via cc, reqwest) |
| spectrum-i18n | pure lib | — (serde; objc2-foundation on macOS, windows-sys on Windows) |
| spectrum-theme | GPUI lib | i18n |
| spectrum-ui | GPUI lib | theme |
| spectrum-editor | GPUI lib | core, theme, ui (ropey, the official `gpui`; never gpui-kit, not even for tests) |

| spectrum-ui | GPUI lib | theme, core (UserNotice) |
| spectrum-editor | GPUI lib | core, theme, ui |
| spectrum-pdf | GPUI lib | core, compile, theme, ui (pdfium-render, crossbeam-channel, futures, image) |
| spectrum-diagram | GPUI lib | core, compile, theme, ui, editor, pdf |
| spectrum-app (bin `spectrum`) | GPUI bin | every lib |
| spectrum-win-setup | GPUI bin | theme, ui |
| spectrum-win-sandbox | Win32 bin + pure lib (the client) | — (windows-sys, serde, base64) |
| spectrum-xtask | build bin | — |

## Tooling

- `cargo xtask check`: the gate (fmt, clippy `-D warnings`, test). `cargo xtask fetch-pdfium`: PDFium for tests and dev builds. `cargo xtask package-mac --version <v>`: the Apple silicon app and DMG, checked from the DMG ([API.md](crates/spectrum-xtask/API.md)).
- `SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-app --test snapshot`: renders views offscreen to
  `target/snapshots/*.png` (Mac only; cases live in its `mod mac`). Add a case there for every new view.
  `SPECTRUM_SNAPSHOT_LOCALE=zh-TW` renders them in Traditional Chinese (`-zh-tw` file names); `SPECTRUM_SNAPSHOT=i18n`: the
  primitives gallery and Settings › Appearance.
- `cargo test --release -p spectrum-editor --test frames -- --ignored --nocapture`: the editor's frame times in an
  offscreen window (Mac only). A view's logic is tested headless with `#[gpui::test]` (see `spectrum-editor/src/view/tests.rs`).

## Public API

Each crate's API is in `crates/<crate>/API.md`; read only the ones your session uses.

- `spectrum-i18n` — [API.md](crates/spectrum-i18n/API.md) — the UI's languages (en-AU, zh-TW): one module per area with its own key and table files; terms and how to add a string in `GLOSSARY.md`. core (settings), theme (font), ui (`tr`, the locale global) depend on it
- `spectrum-theme` — [API.md](crates/spectrum-theme/API.md)
- `spectrum-ui` — [API.md](crates/spectrum-ui/API.md) — the only crate besides theme that imports `gpui_kit::component`
- `spectrum-app` — [API.md](crates/spectrum-app/API.md) — lib; the writing loop (open, save, compile, PDF, jumps, checks) is `workspace/`
- `spectrum-core` — [API.md](crates/spectrum-core/API.md)
- `spectrum-compile` — [API.md](crates/spectrum-compile/API.md) — depends on spectrum-core; tokio `process`; 3d: kept builds, links, recipes, formats, page colour, Typst watch and export, previews, status line, warm-up
- `spectrum-checkers` — [API.md](crates/spectrum-checkers/API.md) — 5b checkers; 5d languages (catalogue, detection, dictionary and LanguageTool downloads, the local LanguageTool server)
- `spectrum-lsp` — [API.md](crates/spectrum-lsp/API.md) — needs a Tokio runtime; the caller finds the binaries
- `spectrum-ai` — [API.md](crates/spectrum-ai/API.md) — session 6a: providers only
- `spectrum-editor` — [API.md](crates/spectrum-editor/API.md) — document core, language layer and the view; the decision and what 2d–4b do: `crates/spectrum-editor/DESIGN.md`
- `spectrum-pdf` — [API.md](crates/spectrum-pdf/API.md) — 4a: engine, cache, colours, panel; 4b: page text, double-click, SyncTeX pulse; 4c: bookmarks, links, Find, sidebar, two-page view, presentation window
- `spectrum-diagram` — [API.md](crates/spectrum-diagram/API.md) — 9b: the composer's frame (2.8's file format, `Studio` trait, code ↔ canvas `Session`, canvas, gallery, preview, `ComposerView`); 9c: shared drawing (`draw`: grid points, Annotate, TeX-drawn symbols, label text) and the Circuits studio; 9d–9e implement `Studio` per studio and register it in `studios::built_in()`
- `spectrum-win-sandbox` — [API.md](crates/spectrum-win-sandbox/API.md) — lib: Spectrum's side, every platform; bin `spectrum-win-sandbox.exe`: the worker
- `spectrum-git` — [API.md](crates/spectrum-git/API.md) — session 8; blocking calls go off the UI thread, async ones on the Tokio runtime
- `spectrum-tools` — bin only: `spectrum_ai::tools_main` with a `ToolHost` for spectrum-references' four agent tools (AG38)
- `spectrum-references` — [API.md](crates/spectrum-references/API.md) — session 7 logic, 7b key sources, citation standards, claims; UI in spectrum-app (`research`, `references`). Async network on Tokio; file IO blocking

### spectrum-ui (the only crate besides theme that imports `gpui_kit::component`)
- `IconButton::spectrum(id, IconName, ToolbarSlot, theme)` / `::plain(id, icon, theme)`; `.active .size .tooltip .on_click`.
- `SplitButton::primary(id, label, theme)` (prism pill, white bold shadowed label; `.on_click`, `.on_menu`); `prism_bar(theme)`.
- `Segmented::new(id).item(label).icon_item(icon).selected(ix).on_select(|&ix, w, cx|)`; `sidebar_tabs(id, SidebarTab, theme)`.
- `FileRow::new(id, label, dot).active().selected().on_click()`; `panel(theme)` (16 px), `card(theme)` (12 px), `pane_bar(theme)`.
- `show_notice(window, cx, &UserNotice, Tone)` toast; `confirm(window, cx, title, message, ok, on_ok)` (red OK).
- `PaletteView::new(Vec<PaletteItem>, PaletteText, window, cx)` → `PaletteEvent::{Confirmed(ix), Dismissed}`; `.listed()`.
  `fuzzy::rank(query, items, paths) -> Vec<FuzzyMatch { index, score, ranges }>` (nucleo, byte ranges).
- `shortcut_label(action, contexts, window)`, `icon(IconName, size, colour)`, `Assets` (every Lucide icon), `IconName`,
  `TitleBar`, `titlebar_options(title)`, `TITLE_BAR_HEIGHT`; re-exports `input::{Input, InputState, InputEvent}`,
  `menu::{ContextMenuExt, PopupMenu}`, `resizable::{h_resizable (no resting hairline), resizable_panel, ResizableState}`.

### spectrum-app (lib)
- `runtime::init()`, `runtime::spawn_tokio(fut).await -> Result<T, RuntimeError>` — every Tokio
  future from GPUI code goes through this.
- `init(mode, style, cx)`: kit, theme, key bindings. `shell::ShellView::new(AppPaths, window, cx)` is the window root:
  Home ↔ workspace ↔ theme preview, with the palette over them (`show_command_palette`, `quick_open`,
  `open_project(root)`, `palette()`); `shell::commands_for(ScreenKind)` lists the palette's commands.
- `home::HomeView` (`HomeEvent::Open(root)`), `home::{load_projects, new_project, time_ago, ProjectCard}`.
- `workspace::WorkspaceView` (`WorkspaceEvent::ShowProjects`; `open(rel)`, `refresh`, `quick_open_items`): title bar,
  268 px sidebar, editor slot, PDF slot. Sessions 2c and 4b replace `editor_pane` / `pdf_pane` in `workspace/view.rs`.
  Session 10a: update pill before Compile in `title_bar`, update card in Home (`// session 10a` comments).
- `file_ops::{create_file, create_folder, rename, move_to_bin, editable, unfit_name, BIN}` (blocking; background only).
- `theme_preview::ThemePreviewView` — reachable from the palette ("Show theme preview").
- `insights::InsightsPanel` (11d): Document insights in the PDF pane's place; `ToggleInsights`.
- `insert::FloatsPanel` (2f): Insert figure / Insert table over the workspace; the Insert (+) menu and package additions are
  `workspace/inserting.rs`; spectrum-editor's `insert` module holds the menu entries and the preamble edits.

### spectrum-core

- `CoreError` (thiserror), `.notice()`; `UserNotice { title, detail, action }` (shared by every crate).
- `paths`: `BUNDLE_ID`; `AppPaths { data_dir, log_dir, projects_dir }` (`system()`, `new(..)` for tests,
  `settings_file`, `registry_file`, `keys_file`, `project_cache_dir`); `default_projects_dir`;
  `detect_sync_roots`, `place_of` → `SyncPlace { provider: SyncProvider, rel }`.
- `settings`: `AppSettings` (2.8 `settings.ts` fields, camelCase, `extra` keeps unknown keys, `from_value`),
  `load_app_settings`, `update_app_settings`; `ProjectSettings`, `read_project_settings`,
  `update_project_settings`, `project_settings_file`; choice enums (`Theme`, `PdfPageLight`, …).
  Bad JSON file → `CoreError::Unreadable`, never overwritten. Writes are atomic, one lock per file.
- `project`: `ProjectMeta` (`read_meta`, `write_meta`, `meta_file`), `Registry`/`RegistryEntry`
  (`load_registry`, `update_registry`, `register`), `create_project`, `sanitise_folder_name`,
  `make_unique_folder`, `scan_tree` → `TreeEntry { rel, kind: EntryKind }`, `is_hidden_path`,
  `detect_main_file`, `conflict_copies`, `extract_zip`, `extract_arxiv`, read-only legacy mirror guard and project text search.
- `watcher`: `ProjectWatcher::new(root, debounce)` → `Receiver<FsEvent>` (`Changed`, `Removed`, `Error`).
- `keystore`: `KeyStore<S: SecretStore>` (`store_keys`, `with_keys`, `held_values`, `hold_values`),
  `SystemSecretStore::new(&AppPaths)` (Keychain / DPAPI), `key_ref`, `ref_id`.

### spectrum-compile (depends on spectrum-core; tokio `process`)

- Engines: `EngineManifest::bundled()` (`assets/engines.json`, 3.0.0 pins, `.asset()` for `TARGET`),
  `sha256_file`, `verify_sha256`. `system_search_path()` (login shell + texbin/Homebrew, or MiKTeX/TeX Live;
  up to 4 s, call once off the UI thread), `with_tex_folder`, `find_executable(name, path)`, `version_of`.
  `Engines::new(&AppPaths, bundled_dir(), search_path, &manifest)`: `.tectonic()`, `.typst(pin)` (never the
  PATH's), `.pandoc()`, `.tectonic_biber()`, `.find(name)`, `.with_search_path(..)`. Downloads aren't here yet.
- Compile: `Toolchain::new(engines, data_dir)` (+ `typst_fonts`, `csl`, `crossref_filter`, Mac `sandbox`);
  `CompileRequest::new(root, main_rel, out_dir)` (`engine: LatexEngine`, `markdown_engine`, `bib_tool`,
  `trust: Trust {Normal, Trusted, Untrusted}`, `halt_on_error`, `draft`, `typst_version`, `typst_inputs`).
  `Runner::compile(&toolchain, &request, Some(tx)).await -> CompileOutcome` cancels the running one (kills
  its process group) first; `Runner::cancel()`; or `compile(.., &CancelToken)`. Events: `CompileEvent::Engine`,
  `Output(line)`. Outcome: `status` (Succeeded/Failed/Stopped/TimedOut), `engine`, `diagnostics` (project
  paths), `pdf` (build folder), `pdf_copy` (beside the source), `synctex` (hand to `SynctexStore::keep`),
  `log` (200 kB), `error`, `biber_missing`. `out_dir` is emptied per compile; `<out_dir>-tmp`, `<out_dir>-md`.
- Trust and sandbox: `is_trusted(&paths, id, root)`, `set_trusted(..)` (`DATA_DIR/trusted-projects.json`,
  2.8's format). Mac: `CompileSandbox::new(data_dir, home)` (`confinement()`, sandbox-exec profile, thinned
  Biber and real python3 in `DATA_DIR/compile-cache`); `blocked_notes(log, pass_log, confined, failed)`.

- `parse_tex_log(log, root) -> Vec<Diagnostic>`: pdfLaTeX/XeLaTeX/LuaLaTeX/Latexmk/Tectonic logs,
  errors first. `last_pass(log) -> Vec<String>` (unwrapped lines of the last TeX pass, for Preflight).
  `project_file(file, main_file, files) -> String` (a log location as a project file).
- `parse_typst_diagnostics(log, project_root, cwd) -> Vec<Diagnostic>`: `--diagnostic-format short`
  and the default human format.
- `Diagnostic { path, line, column, severity: Severity, message, kind: DiagnosticKind, context }`;
  `DiagnosticKind`: General, BadBox, UndefinedReference, UndefinedCitation, MissingFile, Bibliography,
  Typst, App.
- `Synctex::read(path, ansi_code_page)`, `Synctex::parse(text)`, `.forward(&tags, line) -> Vec<SyncBox>`,
  `.inverse(page, x, y) -> Option<SyncHit>`, `.inputs()`, `.input(tag)`. Points from the page's top left.
- `SynctexStore::new(root, <cache>/synctex, ansi_code_page)`: `.keep(doc, built, cwd, copy)`,
  `.edit(doc, page, x, y) -> EditHit { file, line, column }`, `.view(doc, file, line) -> Vec<SyncBox>`;
  errors `SynctexError` (NotCompiled, NoSource, NotInPdf, OutsideProject, Io, Meta), Display is user copy.
- `decode_synctex(bytes, label)`, `windows_code_page_label(code_page)`.

### spectrum-checkers

- `Lint { range, message, suggestions: Vec<Fix>, fixable, source: LintSource, rule }`; `range` is a byte
  range in the source. `Fix::{Replace, Remove, InsertAfter}`. `LintSource::{Grammar, Spelling}`.
- `DocKind::{Latex, Typst, Markdown, Plain}` (`from_path`), `Dialect::{EnAu (default), EnUs, EnGb, EnCa, EnIn}`.
- `mask(source, kind) -> String` (same byte length, newlines kept), `prose_words(masked) -> Vec<Range>`.
- `SpellChecker::new(aff, dic)`: `check`, `suggest`, `add`, `add_dic`, `encoding`. Send, not Sync. The only
  `unsafe` (`hunspell_ffi.rs`); `build.rs` compiles `../native/hunspell/core`.
- `EnglishSpeller::open(dictionaries_dir, dialect)`: 2.8's dialect chains and self-tests; `check(source, kind)`
  (suggestions empty: ask `suggest(word)`), `is_correct`, `add_word`. Send, not Sync.
- `GrammarChecker::new(Some(dictionaries_dir))`: Send + Sync, allocates nothing until the first
  `check(source, kind, &GrammarOptions, own_words, &AtomicBool) -> GrammarReport { lints, parts, done, failure }`.
  Paragraph lint cache: a re-check after an edit re-lints one paragraph.
- `LanguageTool::new(server).check(..).await -> GrammarReport` (async reqwest; no server management).
- Perf: `cargo test --release -p spectrum-checkers --test perf -- --ignored --nocapture`.

### spectrum-lsp (needs a Tokio runtime; the caller finds the binaries)

- `LanguageServer::start(ServerConfig) -> (LanguageServer, UnboundedReceiver<LspEvent>)`; config from
  `ServerConfig::texlab(program, root)` / `::tinymist(..)` (pub fields `args`, `env`, `settings`,
  `request_timeout`, `restart_delay`; `with_env`). Settings: `texlab_settings(aux_dir)`, `tinymist_settings(fonts)`.
- Sync (plain fns; the handle keeps each document's text): `did_open(uri, lang, version, text)`,
  `did_change(uri, version, changes)` (UTF-16 ranges), `did_save`, `did_close`; `pin_main(path).await`.
- Requests: `completion`, `hover`, `definition`, `rename`, `document_symbol`, generic `request::<R>` and
  `notify::<N>`; a timeout or a dropped future sends `$/cancelRequest`. `capabilities()`, `kind()`, `shutdown().await`.
- `LspEvent::{Diagnostics, ShowMessage, Restarting{attempt, delay}, Restarted, Failed}`; `LspError` (thiserror).
- Crash: 3 restarts (delay doubles from 500 ms; count resets after 60 s up), documents re-opened, main re-pinned.
- `file_uri(path)`; `pub use lsp_types`. Test bin `spectrum-lsp-fake` (never shipped); `tests/real_servers.rs`
  runs TexLab/Tinymist when found (`SPECTRUM_TEXLAB`, `SPECTRUM_TINYMIST`, PATH, 2.8 binaries), else prints skipped.

### spectrum-ai (session 6a: providers only)

- `LlmClient::new()` (Clone): `.stream(LlmConfig, Request) -> EventStream` (Tokio; no GPUI executor),
  `.list_live_models(&Preset, endpoint) -> LiveModels`, `.reads_images(&LlmConfig)`. Retries busy statuses and
  dropped connections before anything is heard (`StreamEvent::Retrying`), drops rejected parameters.
- `LlmConfig { endpoint, api_key (the key itself), model, provider: Option<preset id> }`;
  `role_config(&AppSettings, ModelRole, &KeyStore)` / `role_config_refs`; `ModelRole::{Main, Fast, Vision,
  References}` (Fast and References share 2.8's `references*` quick model), `.effort(&settings)`.
- `Request { system, messages: Vec<Message>, tools: Vec<Tool>, effort: Effort, max_tokens, temperature,
  cache_key, cancel: CancellationToken }`; `Message::{User(Vec<Part>), Assistant(AssistantMessage), Tool}`;
  `Part::{Text, Image{url}}`, `Part::image(mime, bytes)`; `AssistantMessage { text, tool_calls, replay }` —
  send `replay` back unchanged on the next tool-loop turn (thinking signatures, encrypted reasoning).
- `StreamEvent::{TextDelta, ReasoningDelta, ToolCall, Usage, Retrying, Stop { reason, message }, Error}`;
  tool calls and usage come just before `Stop`. `Usage { input, output, cache_read, cache_write, cost }`,
  `StopReason::{EndTurn, ToolUse, MaxTokens, Refusal}`, `LlmError` (Display = user copy, `.notice()`).
- `LlmProvider` (one per format: `ChatCompletions`, `AnthropicMessages`, `OpenAiResponses`; `provider(Api)`)
  with `body(BodyParts)`, `parser() -> Box<dyn StreamParser>`.
- Presets: `presets()`, `preset(id)`, `preset_for_endpoint`, `Preset { models, regions, recommended, .. }`,
  `Model { levels, effort, vision }`, `EffortLevel` (7 wire levels; `colour_slot()` → eff_off..eff_max),
  `Effort::{Default, Fast, Level}` (`From<ReasoningEffort>`), `effort_for`, `ollama_model`.
- `PriceCache::new(data_dir).prices(refresh) -> PriceList` (`DATA_DIR/models-dev.json`, 6 h), `.price(model)`,
  `Price::cost(&Usage)`; `normalize_model_id`, `is_local_model`, `prices_of`.
- Tests: `tests/streams.rs` + `tests/bodies.rs` on a local server (`tests/support/server.rs`), fixtures in
  `tests/fixtures/*.sse`. No network.

### spectrum-convert

- LaTeX ↔ Typst conversion (`latex_to_typst`, `typst_to_latex`, `convert_project`), Jyutping
  (`jyutping::*`) and the figure/table writers (`floats::*`): [crates/spectrum-convert/API.md](crates/spectrum-convert/API.md).

### spectrum-editor (document core only so far; the decision and what 2b–2e do: `crates/spectrum-editor/DESIGN.md`)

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
- Perf: `cargo test --release -p spectrum-editor --test perf -- --ignored --nocapture`.

## Globals

- `SpectrumTheme` (spectrum-theme); the kit's `Theme` is driven from it, never edited directly.
  It carries `EditorPrefs` (editor theme per appearance, colours, font; 2e). spectrum-editor: `TypingSettings`, `KeyMode`
  (Standard/Vim/Emacs). `spectrum_app::editor_settings::apply(&settings, cx)` sets all three and binds the shortcut table.
- spectrum-app: `shell::Paths` (the app's folders), the workspace's engines (`workspace::set_toolchain`) and checkers, each
  found once per run off the UI thread.

## Events and actions

- `spectrum_app::actions` (namespace `spectrum`): ShowCommandPalette (Mod-Shift-P), QuickOpen (Mod-P), ShowProjects,
  ShowThemePreview, NewProject (Mod-N, Home), GoUpFolder (Mod-Up, Home), OpenProject, ToggleSidebar (Mod-\, also Home), NewFile (Mod-N), NewFolder
  (Mod-Shift-N), RenameFile (F2, FileTree), MoveFileToBin (Cmd-Backspace / Delete, FileTree), RefreshFiles,
  CompileProject (Mod-Enter), CompileOpenDocument (Mod-Shift-Enter), RecompileFromScratch, RecompileAll, StopCompile, SaveFile (Mod-S), CloseTab, ShowEditorOnly / ShowEditorAndPdf / ShowPdfOnly
  (Mod-1/2/3), ToggleTools, UseLight/Dark/SystemAppearance, UseSpectrum/SimpleColours. Key contexts: `Spectrum` >
  `Home` | `Workspace` > `FileTree` | `Editor` | `PdfPanel`; `Palette`.
- `HomeEvent::Open`, `WorkspaceEvent::{ShowProjects, Switch(SwitchTo)}`, `PaletteEvent::{Confirmed, Dismissed}`, `PdfPanelEvent::DoubleClicked`.
