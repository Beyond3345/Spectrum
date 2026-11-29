# Architecture ledger

What exists, so no session duplicates it. Update at the end of every session. Keep under 150 lines.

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

### spectrum-theme
- `init(cx)` — call instead of `gpui_kit::init`; sets fonts first (skips a 120 ms font scan).
- `SpectrumTheme::apply(ThemeMode, ColourStyle, cx)` — installs the global and syncs the kit theme.
- `SpectrumTheme` derefs to `Colours` (plan tokens: `bg_canvas`, `bg_app`, `bg_panel`, `bg_subtle`,
  `bg_hover`, `bg_selected`, `bg_code`, `bg_code_border`, `text`, `text_secondary`, `text_tertiary`,
  `border`, `border_strong`, `accent`, `accent_soft`, `red/orange/amber/green/teal/purple/magenta`
  + `_soft`, `eff_off..eff_max`). Field `accent_muted` (Compile's Calm Slate fill). Methods:
  `area(AreaHue) -> AreaColour { text, band, soft }` (full strength: brand moments only),
  calm workspace chrome `toolbar(ToolbarSlot)` / `sidebar_tab(SidebarTab)` / `tools_tab(ToolsTab)
  -> Calm { fg (icon), text (label, 4.5:1), hover, active (12% tint) }` (neutral in Simple style),
  `scope_bar_color(level)`, `prism() -> [Hsla; 6]` (brand only), `syntax_comment()`, `is_dark()`.
- Editor themes: `EDITOR_THEMES: &[EditorTheme { id, name, dark, colours: [u32; 12] }]` in 2.8's order (background,
  foreground, gutter, active_line, selection, cursor, command, comment, bracket, math, argument, environment; `ROLES`
  names them), `EditorTheme::get(id)`, `default_for(dark)`, `.colours() -> EditorColours`; `SpectrumTheme::editor()`
  (Spectrum Light / Dark until 2e adds the picker). `editor_font_family()`, `cursor_blink_interval(cx)` (the kit's setting).
- `AreaHue` (12, `ALL`, `colours()`), `ToolbarSlot` (10), `SidebarTab` (3: Files, Research, To-dos),
  `ToolsTab` (4: Logs, Review, Versions, GitHub) — each with `ALL`, `name()`, `colours()` (the
  plan's pastels, tested against the plan HTML), `COMPILE`, `ThemeMode` {Light, Dark, System},
  `ColourStyle` {Spectrum, Simple}, `PRISM`, `SCOPE_BARS`, `RADIUS_PANEL/CARD/CONTROL`, `SIDEBAR_WIDTH`.

### spectrum-ui (the only crate besides theme that imports `gpui_kit::component`)
- Icons: `SpectrumIcon` (one variant per file of the 92 in `assets/icons/{ui,brands}`, `ALL`, `file()`, `path()`;
  a test checks it against the folder), `Icon::{Line, Lucide}` (`From` both; Lucide only where none of the 92 fits),
  `icon(impl Into<Icon>, size, colour)`. `Assets` serves the line icons at `icons/ui/<name>.svg` and
  `icons/brands/<name>.svg` (rust-embed; read from disk in debug) and every Lucide icon at `icons/<name>.svg`.
- `IconButton::pastel(id, impl Into<Icon>, ToolbarSlot, theme)` / `::plain(id, icon, theme)`; `.active .size .tooltip .on_click`.
- `SplitButton::primary(id, label, theme)` (solid Calm Slate pill, white semibold label; `.compiling(bool)`
  turns a ring in place of play, `.on_click`, `.on_menu`); `prism_bar(theme)` for brand moments.
- `Segmented::new(id).item(label).icon_item(icon).selected(ix).on_select(|&ix, w, cx|)`; `sidebar_tabs(id, SidebarTab, theme)`.
- `FileRow::new(id, name, glyph, tint).depth(n).folder(open).count(n).active().selected().on_click()` (tree row with
  chevron); `PalettePill::new(id, label).keys(Option<label>).on_click()` (header pill); `key_tag(theme, keys)`; `panel(theme)` (16 px), `card(theme)` (12 px), `pane_bar(theme)`.
- `show_notice(window, cx, &UserNotice, Tone)` toast; `confirm(window, cx, title, message, ok, on_ok)` (red OK).
- `PaletteView::new(Vec<PaletteItem { label, detail, shortcut, icon: Option<(Icon, Hsla)> }>, PaletteText, window, cx)` → `PaletteEvent::{Confirmed(ix), Dismissed}`; `.listed()`.
  `fuzzy::rank(query, items, paths) -> Vec<FuzzyMatch { index, score, ranges }>` (nucleo, byte ranges).
- `shortcut_label(action, contexts, window)`, `IconName` (Lucide),
  `TitleBar`, `titlebar_options(title)`, `TITLE_BAR_HEIGHT`; re-exports `input::{Input, InputState, InputEvent}`,
  `menu::{ContextMenuExt, PopupMenu}`, `resizable::{h_resizable (no resting hairline), resizable_panel, ResizableState}`.

### spectrum-app (lib)
- `runtime::init()`, `runtime::spawn_tokio(fut).await -> Result<T, RuntimeError>` — every Tokio
  future from GPUI code goes through this.
- `init(mode, style, cx)`: kit, theme, key bindings. `shell::ShellView::new(AppPaths, window, cx)` is the window root:
  Home ↔ workspace ↔ theme preview, with the palette over them (`show_command_palette`, `quick_open`,
  `open_project(root)`, `workspace()`, `palette()`); `shell::commands_for(ScreenKind)` lists the palette's commands
  (`Command { label, section, icon, tint: Tint, action, on }`). Workspace and Home title bars carry the palette pill.
- `home::HomeView` (`HomeEvent::Open(root)`), `home::{load_projects, new_project, time_ago, ProjectCard}`.
- `workspace::WorkspaceView` (`WorkspaceEvent::ShowProjects`; `open(rel)` (opens the folders above it), `refresh`,
  `quick_open_items(theme)`, `set_compiling(bool)`, `set_expanded(rel, open)`, `is_expanded`, `visible_rows`, `selected`,
  `open_file`). Files is a tree (`workspace/files.rs`: `file_items`, `visible`, `tree_key`; files before folders, all
  folders start closed, open folders kept per project in memory for the app's run; arrows/Home/End/Enter on rows): title bar, 268 px sidebar (Files / Research / To-dos tabs, Outline and
  Settings docked at its foot; session 2b fills the Outline in `workspace/sidebar.rs`), editor slot, PDF slot. Sessions 2c and 4b replace `editor_pane` / `pdf_pane` in `workspace/view.rs`.
  Session 10a: update pill before Compile in `title_bar`, update card in Home (`// session 10a` comments).
- `file_ops::{create_file, create_folder, rename, move_to_bin, editable, unfit_name, BIN}` (blocking; background only).
- `theme_preview::ThemePreviewView` — reachable from the palette ("Show theme preview").
- `first_run::FirstRunView` (Blueprint 11; `FirstRunEvent::{Leave, Templates, Opened(root)}`, `set_status(EngineStatus)`),
  `first_run::{EngineStatus, tex_name}`; `ShellView::show_first_run`, `first_run()`; action `ShowSetupPage`.
  `shell::Paths(AppPaths)` global (set by ShellView). main.rs runs `setup::prepare_start` before the window and
  `net::discover` on a thread. The workspace runs `sweep_external_aux` off the UI thread on open and on RefreshFiles
  (not while compiling; setting `autoTidyAuxFiles`).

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
  `detect_main_file`, `conflict_copies`, `extract_zip`, `extract_arxiv`.
- `watcher`: `ProjectWatcher::new(root, debounce)` → `Receiver<FsEvent>` (`Changed`, `Removed`, `Error`).
- `legacy`: 2.8's localStorage, read-only from copies: `system_locations()`, `storage_locations(home, local)`,
  `find_storage`, `read_storage` → `StorageItems` (WebKit SQLite on macOS, WebView2 LevelDB in memory), `SETTINGS_KEY`.
- `setup`: `prepare_start(&paths, &locations) -> SetupState` (`DATA_DIR/setup.json`; settings.json from 2.8 once,
  other keys to `legacy-storage.json`), `.first_run_due(projects)`, `finish_first_run`.
- `net`: `http_client()` (every crate's reqwest builder; proxy in use), `client_builder(Option<&Proxy>)`, `discover(&paths)`
  (typed `network.json`, then `scutil --proxy`, then login shell; blocking), `use_proxy`, `current_proxy`,
  `parse_proxy`, `typed_proxy`, `save_typed_proxy`, `system_proxy`, `shell_proxy`, `bypasses`, `no_proxy_list`;
  `Proxy { server: ProxyServer, no_proxy, source: ProxySource }`. `net::gate`: `SCHOLARLY_HOSTS`, `TOOL_HOSTS`,
  `clean_host(s)`, `host_allowed`, `gate_env(port)`.
- `project::sweep_external_aux(root) -> SweepReport { moved, skipped: (rel, SkipReason) }` into `aux_dir(root)`
  (`.spectrum/aux`); `project::open_folder(registry, folder)`. `AppPaths::{setup_file, legacy_storage_file, network_file}`.
- `keystore`: `KeyStore<S: SecretStore>` (`store_keys`, `with_keys`, `held_values`, `hold_values`),
  `SystemSecretStore::new(&AppPaths)` (Keychain / DPAPI), `key_ref`, `ref_id`.

### spectrum-compile (depends on spectrum-core; tokio `process`)

- Engines: `EngineManifest::bundled()` (`assets/engines.json`, 3.0.0 pins, `.asset()` for `TARGET`),
  `sha256_file`, `verify_sha256`. `system_search_path()` (login shell + texbin/Homebrew, or MiKTeX/TeX Live;
  up to 4 s, call once off the UI thread), `with_tex_folder`, `find_executable(name, path)`, `version_of`.
  `Engines::new(&AppPaths, bundled_dir(), search_path, &manifest)`: `.tectonic()`, `.typst(pin)` (never the
  PATH's), `.pandoc()`, `.tectonic_biber()`, `.tinymist()`, `.installed_typst()` (oldest first), `.find(name)`, `.with_search_path(..)`.
- Downloads (2.8's layout under `DATA_DIR/engines`: `typst/<v>/typst`, `pandoc/pandoc`, `biber/biber` + `cache`,
  `tinymist/<v>/tinymist`; staging in `engines/tmp`): `Downloader::new(engines, manifest)` (a client per download from
  `spectrum_core::net::http_client()`). `.install(&EngineDownload::{Typst(v), Pandoc, Biber, Tinymist}, Option<UnboundedSender<
  DownloadEvent { received, total }>>, &CancelToken).await -> Result<PathBuf, DownloadError>` (SHA-256 while streaming, system
  tar, Mac universal → arm64 slice, 0755, rename into place; Typst/Biber/Tinymist already there are reused; one at a time per
  engine), `.remove(&engine)`, `.list().await -> EngineList { typst, pandoc, biber, tinymist }`. Callers stop a running Typst
  watch / Tinymist before install or remove. `DownloadError` Display is 2.8's copy, `.notice()`.
- System check: `SystemChecker::new().check(&engines, &manifest, again).await -> SystemReport { tools: Vec<Check> (8, 2.8's
  order), tex_real, tex_name, tectonic_biber, python }`; `Check { name, status: CheckStatus {Ok, Missing, Broken}, path,
  version, detail, hint }`. Successful probes are cached per file size/mtime; `again` reruns. `parse_version`, `tex_name`.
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

### spectrum-ai agent engine (session 6c; no UI). Blocking calls (`workspace`) go off the UI thread, the rest on Tokio

- `workspace` (2.8's limits and invariants): `Limits::DEFAULT` (50 MB, 500 MB, 10,000 files), `workspace_files(root)`
  (refuses symlinks, hard links, reparse points, anything not a file or folder; leaves out hidden and secret names),
  `initialise(root, run_dir, Mode::{Isolated, Direct}, withheld_fn) -> Initialised` (baseline + `work/`; Direct saves a
  `before-ai` checkpoint and refuses when a file could not be saved), `capture_proposal(&Run)`, `changes(&Run) ->
  Vec<Change>` (SHA-256 checked), `apply_changes(run, selected, expected, own, checkpoint) -> Vec<Applied>` (3-way merge,
  `apply-<id>/journal.json`), `recoveries`, `recover_apply`, `rebase_change`, `refresh_draft`, `read_current`,
  `agent_hidden(rel)`, `agent_hidden_name`, `safe_join`, `file_hash`, `unique_id`. `WorkspaceError` (Display = user copy).
- `sandbox`: `spawn_agent_process(SpawnOptions { command, args, workspace, home, runtime_paths, forbidden_roots, env,
  offline, gate: Option<GateOptions>, local_ports, loopback, spectrum_ports, windows_worker, windows_tier }) ->
  AgentChild { stdin, stdout, stderr }` (`wait`, `kill`, `gate_env`, `gate_asked`; dropping it ends the process group).
  macOS: `sandbox_profile(&ProfileOptions)` under sandbox-exec with a watchdog; Windows: spectrum-win-sandbox's worker
  (restricted tier whenever there is a gate). `resolve_executable`, `isolation_available`, `agent_file(&FileHelper,
  FileOp, path, bytes)` (file ops inside isolation, by the `spectrum-tools file` helper), `SandboxError`.
- `network`: `open_gate(GateOptions { hosts, on_refused, proxy }) -> Gate` (`port`, `env`, `asked`, `close`): CONNECT to a
  listed host on 443 only, TLS hello must name it, this computer refused; goes on through `spectrum_core::net`'s proxy
  (`through_proxy`: HTTP CONNECT, SOCKS5). Re-exports core's `net::gate` lists and `clean_host`/`host_allowed`/`gate_env`.
- `agent`: `run_turn(&dyn Model, &dyn ToolHost, Turn, Option<&mut Conversation>, events, CancellationToken, steer) ->
  TurnResult` (Plan → ToolCall → Observe → Verify; `Budget { max_steps: 25, max_tokens }`). `ClientModel { client, config }`
  is the provider's `Model`. `AgentEvent::{Thinking, Text, Step, Retry, Usage, Todo, Plan, Question, Instruction, User,
  Notice}`; `TurnResult { reply, changes: Vec<ProposedChange>, steps, says, incomplete: Option<Incomplete>, ask:
  Option<Ask>, plan, build, usage, unsent, todos, instructions }`. `Turn` carries 2.8's switches (`read_only`, `verify`,
  `plan_first`, `each_file`, `resume`, `drafts`, `images`, `extra_tools`, `toolchain`, `context: ToolContext`).
  `ToolHost` (all optional): `offers(tool)`, `call(tool, input, root)` for `HOST_TOOLS` (web_search, bib_entries,
  bib_search, literature_search, fetch_bibtex, check_references, load_skill, read_skill_file, read_source, record_claim),
  `render_page(pdf, page, ppi)` (view_pdf_page, preview_figure), `todos()`, `skills()`, `project_notes()`. Registry:
  `agent_tools()`, `shared_tools()`, `ToolSpec { name, description, fields, read_only }` (`parameters()`, `checked_input`).
  Also `project_map`, `project_context`, `search_text`, `compile(CompileJob)`, `get_log`, `log_errors`, `replace_exact`,
  `apply_patch`, `untrusted`, `skill_text`, `DATA_RULE`, `SKILL_RULE`, `project_path`, `checked_images`.
- `mcp`: `McpServers::new(data_dir, Arc<dyn VariableStore>)` (`KeyStore` is one): `list`, `add(NewServer)`, `remove`,
  `set_on`, `set_network`, `set_variables`, `check(name) -> Vec<ToolInfo>` (pins the tools' hash), `server_tools() ->
  (Vec<ExtraTool>, notes)` for `Turn::extra_tools`, `refused_hosts`, `stop`, `stop_all`; `DATA_DIR/mcp-servers.json` in
  2.8's format plus `url` for Streamable HTTP. `ToolsServer` (Spectrum's tools over MCP; `serve_main`), run as
  `spectrum-tools --root <copy> --state <run folder> [--compile …]`; `tools_main(args)` is the binary.
- `acp`: `Connection::open(reader, writer, Arc<dyn AcpClient>)` (`request`, `notify`, `close`), `open_session(&conn,
  &SessionClient, &SessionOptions) -> Opened` (initialize, authenticate, load/resume or new, presets), `prompt`, `cancel`,
  `set_option`, `outcome_of`, `prompt_text`, `context_blocks`, `client_capabilities`. `SessionClient::new(workspace,
  Arc<dyn AgentFiles>, SpawnOptions, events)` answers the agent: updates → `AcpEvent`, permissions and forms
  (`answer(request_id, json)`, `end_turn`), `fs/*` through isolation, `terminal/*` confined. `AcpError::SignIn` is -32000.
- Tests: scripted `Model` (`agent/tests`), Seatbelt on this Mac (`tests/sandbox.rs`, `tests/mcp.rs`; print "skipped"
  inside another sandbox), gate and proxies on local sockets, a scripted ACP agent over a pipe. No network.

### spectrum-editor (document core, language layer and the view; the decision and what 2d–4b do: `crates/spectrum-editor/DESIGN.md`)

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

### spectrum-pdf (session 4a: engine, cache, colours, panel; 4b adds selection, links, search, SyncTeX pulse, notes)

- PDFium: `cargo xtask fetch-pdfium [--target <triple>]` → `target/pdfium/<triple>/` (pins and SHA-256 in
  `assets/pdfium.json`, chromium/8125). `find_library()` / `candidates()`: `$SPECTRUM_PDFIUM`, `../Frameworks`
  (macOS bundle), beside the exe, then that cache. Tests needing it print "skipped" without it; CI fetches it.
- `PdfEngine::shared()` (or `start(lib)`): one `pdfium` thread per process owns every document (crossbeam queue);
  clone the handle freely. `.open(path) -> Future<Result<PdfDoc { id: DocId, path, pages: Vec<PageSize> }>>` (reads
  the file into memory first: no lock on it), `.render(RenderRequest { doc, page, scale, colour, rects:
  Vec<PixelRect> }) -> Future<Result<Vec<Bitmap { rect, bgra }>>>` (one page load for all rects; dropping the
  future skips it), `.close(doc)`. Futures are runtime-free (oneshot): await in `cx.spawn` or `block_on`.
  A reload is a new `DocId`. `page_pixels(size, scale)`. `PdfError` (Display is user copy). No `unsafe` anywhere.
- `PageColour::{White, Cream, Sepia, Grey, Dark, Black, Dimmed}` (`From<PdfPageLight/PdfPageDark>`), `.paper()`;
  applied on the PDFium thread as 2.8's CSS (multiply / invert + hue-rotate / brightness) via a 9×256 LUT.
- `cache::TileCache<T>` (`DEFAULT_BUDGET` 128 MB): `insert(TileKey { doc, page, scale (‰), colour, tile }, v,
  bytes, Focus) -> evicted` (other doc/scale/colour first, then furthest page, then LRU), `get`, `page_tiles`,
  `retain`, `clear`, `bytes`, `peak`.
- `layout::{Layout, Zoom::{FitWidth, FitPage, Scale}, PAD, GAP, MIN_ZOOM, MAX_ZOOM, TILE (1024 px)}`: `Layout::new(
  sizes, zoom, viewport)`, `.visible`, `.page_at`, `.bucket(scale_factor)`, `.wanted(scroll, viewport, bucket)`
  (tiles in view ± half a view, nearest first); `Zoom::stepped(scale, n)` (×1.1, 2.8's).
- `PdfPanel::new(window, cx)`: `.open(path)` (also reloads, no flash), `.set_page_colour`, `.set_zoom`/`.zoom()`,
  `.page() -> Option<(page, count)>`, `.cache_bytes()`, `.release_textures(cx)` (call when hidden/minimised).
  `PdfPanelEvent::{Loaded { pages }, Failed(PdfError), ZoomChanged(Zoom)}`. Actions (`pdf`): ZoomIn, ZoomOut,
  FitWidth, FitPage; `bind_keys(cx)`: Mod-= / Mod-+ / Mod-- / Mod-0 / Mod-9 in context `PdfPanel`. Draws line
  icons `icons/ui/pdf-*.svg`: the app's asset source must serve `assets/icons` at `icons/` (session 1f).
- Snapshots: `SPECTRUM_SNAPSHOT=1 cargo test -p spectrum-pdf --test snapshot` → `target/snapshots/pdf-*.png`.
  Perf: `cargo test --release -p spectrum-pdf --test perf -- --ignored --nocapture` (`SPECTRUM_PDF_PERF=<pdf>`).

### spectrum-win-sandbox (lib: Spectrum's side, every platform; bin `spectrum-win-sandbox.exe`: the worker)

- `spawn(worker_exe, &Request) -> Result<Session, ClientError>`: blocking; off Windows `ClientError::Unsupported`.
  `Session { control, events }`: `control.write_stdin / close_stdin / kill` (dropping it kills), `events` iterates
  `Event`s to `Exit` or `Error`, `wait() -> Output { code, reason, stdout, stderr, warnings, network_enforced }`.
- `Request::new(tier, command, cwd)` + pub `args`, `env` (the whole environment), `grants: Vec<Grant { path,
  access: Access::{Write, Read, Runtime}, include_secrets }>`, `forbidden`, `network: Network::{None, Gate { port },
  Open}`, `limits: Limits { max_processes, timeout_ms, memory_bytes }`. `validate(&Request, &protected)`: the rules.
- `Tier::AppContainer` (native programs: reads and writes only its grants; network `None` or `Open`, never this
  computer's ports, so no gate) and `Tier::RestrictedLowIntegrity` (Node agents: writes only its grants, reads them
  and what every user of the PC may read; `Gate` or `Open`; the gate is proxy variables only: `network_enforced`
  is false). Both: a job object (kill on close, process limit, no breakaway) and no window.
- The caller's part: a native `.exe` (an npm shim becomes `node.exe` + script, with `--preserve-symlinks
  --preserve-symlinks-main`); real paths (`std::fs::canonicalize`); no grant on a drive, the profile or Windows'
  folder, none overlapping; `cwd` in a grant; `TEMP`, `USERPROFILE` and the like in `env`, set to a `Write` grant.
  `Write`/`Read` grants are revoked after the run and refuse links and hardlinks; `Runtime` grants (engines, TeX
  trees) stay. Scan a workspace for links again before Spectrum reads it back: the program may have made some.
- Wire format v1 (`protocol`): JSON lines on the worker's stdin/stdout. A `Request`, then `Control::{Stdin { data:
  base64 }, CloseStdin, Kill}`; back come `Event::{Started, Stdout, Stderr, Warning, Exit { code, reason },
  Error { kind, message }}`. The worker's stdin closing is a kill.
- `paths::{normalise, within, overlaps, is_secret_name}` (Windows path rules as text; 2.8's secret names). Test
  bin `spectrum-win-sandbox-probe` (never shipped); `tests/escape.rs` runs on Windows only.

### spectrum-git (session 8; blocking calls go off the UI thread, async ones on the Tokio runtime)

- `history`: checkpoints in 2.8's `.spectrum/history` (not git; 2.8 and 1.7.0 checkpoints list, 2.8 lists ours).
  `list`, `create(root, label, Reason) -> Created { checkpoint, unchanged, skipped }`, `restore(root, id, Option<rel>)
  -> Restored { safety, kept_aside }`, `rename`, `delete`, `delete_automatic(days)`, `changes(id)`, `compare(from, to)`,
  `compare_with_current(id)` → `Vec<FileChange { path, status, added, removed, binary }>`, `read_file`, `file_diff`.
  `Reason::{Manual, BeforeAi, BeforeRestore, BeforeTransfer, Compile}` (a compile's replaces the last within 10 min).
- `diff_text(old, new) -> TextChanges { hunks, added, removed }`, `diff_bytes -> FileDiff::{Text, Binary}`;
  `Hunk { kind: HunkKind::{Added, Removed, Changed}, old, new (byte ranges), old_lines, new_lines, words: Vec<WordChange> }`.
- `github`: `GitHubAuth::new(&AppPaths, &KeyStore)` (`token`, `status`, `author(machine)`, `sign_in_with_token`,
  `sign_out`, `set_settings_repo`; token held in the keystore as `github`, account in `DATA_DIR/github.json`);
  `start_device_sign_in(web)`, `poll_device`, `wait_for_device(web, code, &AtomicBool)`, `client_id()`;
  `GitHub::new(token)` / `with_bases(api, web, token)`: `user`, `repo`, `create_repo`, `repo_shared`, `repo_file`,
  `list_repo_projects`, `repo_url`.
- `ProjectSync { github, author, machine_name, home, sync_roots }`: `back_up(root, &BackupOptions)`, `pull`, `sync`,
  `link(root, Option<RepoRef>, preview, allow_deletions)`, `set_personal`, `initialise`, `status`, `get_from_github`
  → `PullResult { state: PullState::{Current, Merged, Confirm, Preview}, from_theirs, conflicts, changed_app, deleting, problems }`.
  The caller holds the project's file lock and waits for compiles/agents. `refusal(root)`.
- `SettingsRepo::new(data_dir, github, login, author, Machine)`: `sync(own_skills)`, `sync_personas(&[Value])`, `sync_skills`.
- `GitError` (Display = user copy, `.notice()`, `.is_waiting()`); https for libgit2 is our reqwest transport (`transport.rs`).

### spectrum-references (session 7: logic only; 7b/7c build the UI. Async network on Tokio; file IO blocking)

- `.bib`: `Bibliography::parse(text)` lossless (`to_string()` is byte-for-byte; `Item::{Text, Entry, Strings, Special}`;
  `Entry::{field, set, remove, set_key}` touch one field), `strings()`, `push(entry)`. 2.8's lenient reader `parse_bib_entries`
  → `BibEntry { kind, key, fields, at }`; `parsed_whole`, `line_of`.
- Entries: `Draft { kind, key, fields }`, `format_entry(&Draft, Style { biblatex, legacy_urls })`, `suggest_key`, `draft_problems`,
  `ENTRY_TYPES`, `Edition`/`edition_label`/`apply_edition`. Records: `Record` (CSL), `record_to_draft`, `to_bibtex`, `base_key`,
  `unique_key`, `parse_name`. Dedupe: `bib_identity`, `find_duplicate`, `build_bib_index`, `bib_records` (Review's, `duplicate_of`),
  `pick_bib_target`, `tex_includes_bib`. Input: `detect_input`, `split_lines`, `classify_line`, `parse_ris`, `parse_formatted`.
- Lookups: `Http::new(Endpoints)` (`Endpoints::local(base)` for tests; Crossref queue, retries, private-address guard),
  `Resolver { http, search }`: `record_from_doi/arxiv/url/isbn`, `find(&Lookup)`, `book_editions`. Adds (blocking IO inside, one
  lock): `resolve_references(.., model, preview)`, `resolve_items(.., style)`, `add_reference`, `new_entry`, `commit_reference(.., style)`,
  `append_entries`, `bib_context` → `Resolved { results: Vec<ItemResult>, bib_file, bib_included, style, keys }` (`added()` keys for Zotero).
- `SearchConfig::from_settings(&AppSettings, &KeyStore)`, `reference_records`, `web_search`. `Model { client, config }` for the
  model calls (split, triage).
- `research`: `sources::{Source, all_sources, source, Preset, pinned_sources, DEFAULT_PINNED}` (16 adapters), `search_research(root,
  &ResearchQuery, &ResearchKeys, Services)` → `ResearchSession` (`.spectrum/research/<id>.json`, 2.8's shape), `merge_results`,
  `mark_in_bib`, `get/list/update/delete_session`, `add_results`.
- `Zotero::new(http, data_dir)` (`zotero.json`, 2.8's file): `status`, `authorise`, `cancel_prompt`, `forget_key`, `search_library`,
  `import_refs`, `pick_citation`, `sync_collection(root, &SyncOptions) -> SyncOutcome`; `item_from_entry`, `clean_entry`.
- `review`: `ReviewInput::read(root, doc, log, failed, Option<PdfFacts>)` (+ `diagnostics`, `anonymous`, `accessibility_tags`),
  `run_review` → `Vec<Finding { group, severity, message, file, line, page, fixable }>`, `review_gaps`, `check_references`.
- Errors: `RefError` (Display = user copy, `.notice()`). Tests: `tests/{bib_roundtrip,resolve,research,zotero,review}.rs` on a local
  server (`tests/support`), fixtures in `tests/fixtures`.

## Globals

- `SpectrumTheme` (spectrum-theme); the kit's `Theme` is driven from it, never edited directly.

## Events and actions

- `spectrum_app::actions` (namespace `spectrum`): ShowCommandPalette (Mod-Shift-P), QuickOpen (Mod-P), ShowProjects,
  ShowThemePreview, NewProject (Mod-N, Home), OpenProject, ToggleSidebar (Mod-\), NewFile (Mod-N), NewFolder
  (Mod-Shift-N), RenameFile (F2, FileTree), MoveFileToBin (Cmd-Backspace / Delete, FileTree), RefreshFiles,
  CompileProject (Mod-Enter), UseLight/Dark/SystemAppearance, UseSpectrum/SimpleColours. Key contexts: `Spectrum` >
  `Home` | `Workspace` > `FileTree`; `Palette`.
- `HomeEvent::Open`, `WorkspaceEvent::ShowProjects`, `PaletteEvent::{Confirmed, Dismissed}`.
