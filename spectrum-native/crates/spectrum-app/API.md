# spectrum-app API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-app (lib)

- `runtime::init()`, `runtime::spawn_tokio(fut).await -> Result<T, RuntimeError>` — every Tokio
  future from GPUI code goes through this. `spawn_until_dropped`: the same, but stopped when its caller is dropped (a
  sheet with Cancel, a question to a model).
- `saving::save_or_say(cx, save)` (crate only): a small choice saved in the background; one that couldn't be is said.
- `rows::RowKeys` (crate only): Up, Down, Home, End and Enter for a panel's rows (`begin`, `row` for each, `end`, `on_key`);
  Grammar (1 to 3 make a fix), Research (K, D, C on a result) and Insights use it.
- `VERSION` (`$SPECTRUM_VERSION` at build time, else the crate's; the sidebars' Settings rows, Settings, `spectrum --version`).
  `log_resources(&paths)`: one info line "bundled resources" with where PDFium, Tectonic, Typst, TexLab, the
  dictionaries and templates were found (main.rs calls it on a thread; `cargo xtask package-mac` checks it).
- `init(mode, style, cx)`: kit, theme, key bindings. `shell::ShellView::new(AppPaths, window, cx)` is the window root:
  Home ↔ workspace ↔ theme preview, with the palette over them (`show_command_palette`, `quick_open`,
  `open_project(root)`, `workspace()`, `palette()`); `shell::commands_for(ScreenKind)` lists the palette's commands
  (Stop compiling is left out while nothing compiles)
  (`Command { label, section, icon, tint: Tint, action, on }`). Workspace and Home title bars carry the palette pill.
- `home::HomeView` (`HomeEvent::Open(root)`), `home::{load_projects, new_project, time_ago, ProjectCard}` (see below).
  A card is `damaged` (and `missing`) when its folder is there without a readable `project.json`: opening it writes a new one (B-324).
- `log_file`: `keep_in(log_dir)` starts `Spectrum.log` (the last run's stays as `Spectrum.old.log`); `main` writes its tracing there too.
- `workspace::WorkspaceView` (`WorkspaceEvent::ShowProjects`; `open(rel, window, cx)` (opens the folders above it), `refresh`,
  `quick_open_items(theme)`, `set_compiling(bool)`, `set_expanded(rel, open)`, `is_expanded`, `visible_rows(cx)` (under the filter), `selected`,
  `open_file`, `set_sidebar_width(px)` (as a drag of its edge; the narrow sweep)). Files is a tree (the main file wears a "Main" tag) (`workspace/files.rs`: `file_items`, `visible`, `tree_key`; files before folders, all
  folders start closed, open folders kept per project in memory for the app's run; arrows/Home/End/Enter on rows): title bar, 268 px sidebar (Files / Research / To-dos tabs, Outline and
  Settings docked at its foot, the version in the Settings row), the editor pane (toolbar, tabs, editor or preview), the PDF pane, the Tools panel under both.
  Session 10a: update pill before Compile in `title_bar`, update card in Home (`// session 10a` comments).
- `file_ops::{create_file, create_folder, rename, move_to_bin, editable, unfit_name, BIN}` (blocking; background only).
  `bin_into(folder)`: tests' stand-in for the user's Bin; without it a unit test's move to the Bin fails.
- `theme_preview::ThemePreviewView` — reachable from the palette ("Show theme preview").
- `first_run::FirstRunView` (Blueprint 11, no version in its title bar; `FirstRunEvent::{Leave, Templates, Opened(root)}`, `set_status(EngineStatus)`, `reload(cx)`, `use_settings(&AppSettings)`),
  `first_run::{EngineStatus, tex_name}`; `ShellView::show_first_run`, `first_run()`; action `ShowSetupPage`.
  `shell::Paths(AppPaths)` global (set by ShellView). main.rs runs `setup::prepare_start` before the window and
  `net::discover` on a thread. The workspace runs `sweep_external_aux` off the UI thread on open and on RefreshFiles
  (not while compiling; setting `autoTidyAuxFiles`).

## The writing loop (session 4b; `workspace/{documents,compile,jump,checks,marks,tools}.rs`)

- Open files: one `SharedDocument` + `EditorView` per file, as tabs. `editor()`, `tabs()`, `is_dirty(rel, cx)`,
  `is_deleted(rel)`, `preview() -> Option<&Preview::{Image(path), Binary(bytes)}>`, `save_active`, `close_tab(rel)`,
  `outline() -> &[OutlineItem]`. A file saves atomically with its line endings 1.5 s after typing stops and before a
  compile; the watcher reloads a clean file, asks for a changed one, marks a deleted one. A `.pdf` opens in the PDF pane.
  A text file that isn't UTF-8 is read and saved in its own encoding (`spectrum_compile::OldEncoding`).
- Compile: `compile(auto, window, cx)` (saves, then `Runner` on Tokio; a new one stops the running one),
  `stop_compile`, `is_compiling`, `compile_target()` (main file, else the open document), `last_compile() ->
  Option<&LastCompile { status, engine, error }>`, `diagnostics()`, `compile_summary()`, `engine()` /
  `set_engine(CompileEngine)` (kept in the project's `.spectrum/settings.json`), `squiggles(rel)`.
  `workspace::set_toolchain(Toolchain, cx)` replaces the engines found at start (tests); the app looks beside the
  executable or in `$SPECTRUM_ENGINES`. Build folder: `<cache>/<project id>/build/<main>`; SyncTeX in `<cache>/<id>/synctex`.
- Jumps: `jump_to(rel, Jump::{Line(n), Range(bytes)})`, `show_in_pdf` (the cursor's line, pulsed in the PDF),
  `jump_from_pdf(page, x, y)` (what a double-click on the PDF does). LaTeX by `SynctexStore`; Typst/Markdown by words.
- Find references (⇧F12): the server's places listed under the editor, `show_usages(Vec<Usage { rel, line, column, text }>)`,
  `usages()`, `go_to_usage(i)`, `close_usages()` (also after a rename).
- Layout: `ViewMode::{Editor, Split, Pdf}` (`view_mode`, `set_view_mode`), `tools_open` / `set_tools_open`, `pdf() -> &Entity<PdfPanel>`.
- Checks: TexLab (`built_in("texlab")` or the PATH's) and Tinymist (`Engines::tinymist`) start per project when found;
  spelling and grammar run 350 ms after typing stops (dictionaries: `$SPECTRUM_DICTIONARIES`, `../Resources/dictionaries`,
  beside the executable, the repo's `dictionaries/`). All four feed `marks::Marks`, merged into the editor.
- Actions added: StopCompile, SaveFile (Mod-S), CloseTab, ShowEditorOnly / ShowEditorAndPdf / ShowPdfOnly (Mod-1/2/3),
  ToggleTools. `spectrum <folder>` opens that folder's project at start.
- Tests: `tests/writing_loop.rs` (headless, real engines, skips with a reason); snapshots `loop-{split,pulse,editor,pdf,error}-{light,dark}`.

## Projects Home (session 1d; `home.rs`, `home/*.rs`, `switcher.rs`)

- `home::HomeView`: `place() -> &Place::{Home(Option<folder>), All, Archived, Tag, GitHub}`, `go(place)`,
  `open_folder(Option<id>)`, `show_customise(folder)`, `show_gallery()`. Sidebar, tiles/list, menus, sheets (name,
  tags, Move to folder, New project, From arXiv, Save as template), `customise::CustomiseView`, `gallery::GalleryView`,
  `universe::UniverseView`. Thumbnails: `home/thumbs.rs` (PDFium via spectrum-pdf, PNG kept as 2.8 keeps it).
  `home::{Item, Kind, home_order, newest_in, new_project_in, templates(&paths)}` (bundled templates: `$SPECTRUM_TEMPLATES`,
  `../Resources/templates`, `templates` beside the exe, else the repo's).
- `switcher::{SwitcherData::load(&paths, root), menu(..), start, SwitchTo::{Project, Folder}, OnPick}`; the workspace
  header's project name opens it and emits `WorkspaceEvent::Switch(SwitchTo)`, which `ShellView` follows.
  `ShellView::home()`. The workspace shows the template working copy's Save template / Done bar.
- Actions: GoUpFolder (Mod-Up, Home), ToggleSidebar also in Home. Snapshots `projects-home-*`, `customise-folder-*`,
  `template-gallery-*`; `tests/templates.rs` checks and compiles every bundled template (skips with a reason).

## Compile extras (session 3d; `workspace/{compile,compile_menu,compile_settings,logs,preview,jyutping_compile}.rs`)

- `compile_with(CompileAsk { doc, auto, fresh, whole, checked, then }, window, cx)`; `compile(auto)` wraps it. A
  non-automatic LaTeX compile with the syntax check on goes to TexLab's first error and asks "Compile anyway?".
  `LastCompile` adds `doc`, `biber_missing`, `only`, `linked`. Compile is Stop while it runs.
- Menu: `toggle_compile_menu` (reads `MenuInfo { trusted, recipe, typst, typst_built_in }` off the UI
  thread), `set_compile_option(key, Option<Value>)`, `use_for_all_projects(key)`, `set_app_compile_switch(key, on)`,
  `project_compile()`, `set_engine`, `toggle_trust`, `set_chapter_only` / `chapter_only`, `toggle_page_colour` /
  `page_colour()` (the PDF pane stops tinting a coloured PDF), `documents()` (as of the last scan), `recompile_all`, `export_typst(TypstExport)`,
  `download_biber` / `is_downloading_biber`. Actions `CompileOpenDocument` (Mod-Shift-Enter), `RecompileFromScratch`,
  `RecompileAll` (also in the palette).
- Logs: `LogFilter::{All, Errors, Warnings, Boxes}` (`log_filter`, `set_log_filter`), `shows_raw_log` /
  `set_raw_log`, `compile_log()`, `compile_status_line()` (also over the live output). Groups: errors, warnings,
  overfull/underfull boxes; Biber's download card. Tools opens on Logs after a failed compile with errors.
- Previews: every editor's `PreviewEvent` is answered: maths (`maths_rendered`, `maths_pictures`) and the figure
  panel under the editor (`figure_preview`, `figure_drawn`, `close_figure_preview`), compiled with the compile
  target's preamble and drawn by PDFium as a crisp SVG; recompiled a second after an edit.
- Jyutping: every LaTeX compile gets the xjyutping folders (Settings' first) and the bundled CJK fonts
  (`$SPECTRUM_XJYUTPING` / `$SPECTRUM_FONTS_DIR`, `Resources/xjyutping`, `Resources/fonts/cjk`, else the repo's);
  xjyutping documents compile with XeLaTeX/LuaLaTeX, auto mode from a copy.
- The Tectonic warm-up starts when the engines are first found (marker `DATA_DIR/engines/tectonic-warm-up.json`).
- Tests: `tests/writing_loop.rs` `compile_extras_*`; snapshots `compile-menu-*`, `logs-raw-*`, `preview-figure-*`.

## Assistant (session 6b; `assistant.rs`, `assistant/*.rs`, `workspace/{assistant,suggest}.rs`)

- `assistant::AssistantPanel::new(ContextFn, SelectionFn, Source, window, cx)`: `send(Ask)`, `stop`, `new_chat`, `set_typst`,
  `note_edits`, `offer_fix`, `is_running`, `focus_input`, `set_root(project)` (its chats in `.spectrum/chats`, History, the
  Model and effort menu kept per chat); emits `AssistantEvent::{Asked, Edits { entry, path, blocks, selection }, Close,
  ShowReferences, AgentTask(prompt), ContinueInAgent(chat id), Failed(UserNotice)}` (`Failed`: the chat couldn't be saved, once a chat). `agent::thread::{list_chats, delete}` for the Assistant's chats.
- `WorkspaceView::zotero_follow(cx)`: the Zotero collection brought up to the `.bib` (open, focus, `.bib` save; Z5).
- `SettingsView::show_connection_test(at, ConnectionTest, cx)` (snapshots).
  Its header (Blueprint 5) carries the Assistant / References Helper tabs, the last request's effort and the chat's cost.
  `Source = Rc<dyn Fn(ModelRole, Request) -> EventStream>`; `provider_source(Option<AppPaths>)` reads settings and keys per
  request off the UI thread and pumps `LlmClient` on Tokio. Markdown (`assistant/markdown.rs`, pulldown-cmark) and display maths
  (`assistant/maths.rs`: LaTeX → Typst maths → SVG by the bundled Typst, cached; the source shows when it can't).
- Workspace: `set_assistant_source` (tests), `assistant()`, `assistant_open()`, `set_assistant_open`, `offered_in(rel)`,
  `suggestions_sent()`. The panel sits under the editor (340 px); edits become `HunkBlock`s; Accept saves a "Before AI changes"
  checkpoint first (once per answer, or every time with `checkpointEveryApply`), then compiles (`compileAfterApply`) and offers
  Fix with AI in the panel when that fails (`offerFixAfterApply`).
- Actions: `spectrum::ToggleAssistant` (Mod-L), `editor::SuggestCompletion` (Alt-/; Fast model, given up by typing, asked again
  after 600 ms of rest); both keys come from the editor's shortcut table (2e), so Settings can change them.
- `foot.rs` (crate-private): `follow(&ScrollHandle)` keeps a thread at its foot unless the user scrolled up, `latest(..)` the
  Latest button, `reveal(..)` brings the row a list's keys are on into view. `memo.rs`: `memo(&KEPT, key, make)`, what a panel
  works out to draw, kept between redraws (never for what is written to a file). `markdown::parsed(text)` is `parse` kept so;
  `markdown::render`'s last argument names the button that copies a code block (`None`: no button).
- Tests: `assistant/tests.rs`, `tests/assistant.rs` (scripted model); snapshots `assistant-{streaming,hunks}-{light,dark}`.

## Language servers and checks in the editor (session 5c; `workspace/{language,lsp_items,rename,words}.rs`)

- Each editor's `LanguageEvent` is answered: TexLab/Tinymist completions merged into Spectrum's own, hovers (the
  underline's message, the compile's, then the server's), Go to definition (opens the file, selects the place), Rename
  (sheet; open files one undo step each, closed files written atomically and put back if one write fails), Format (Typst),
  and the Outline from TexLab's symbols when they have as many headings (they carry section numbers).
- `marks::Marks` keeps each server and check mark's note (`Mark { squiggle, note: Note::{Message, Lint} }`); a compile
  mark the server also made is left out of the merged underlines.
- Quick fixes: spelling suggestions (Hunspell, off the UI thread), Add to your / this project's dictionary
  (`DATA_DIR/dictionary.txt`, `.spectrum/dictionary.txt`), grammar fixes and Ignore this rule (`.spectrum/grammar.json`),
  all 2.8's files. Own words filter spelling and reach Harper; ignored rules reach Harper. `.txt` files are checked too.
- Completions name the project's labels, Bib keys, files, packages and commands (`language::scan_project`, on open and save).
- Tests: `workspace/lsp_items/tests.rs` (fixtures, and `spectrum-lsp-fake` when built); snapshots
  `editor-{completion,hover,fixes}-{light,dark}`.

## Settings (session 11a; `settings.rs`, `settings/*.rs`)

- `settings::SettingsView::new(AppPaths, window, cx)`: Blueprint 3's window over whatever is showing (`ShellView::show_settings(Option<Pane>)`,
  `settings()`; action `ShowSettings` (Mod-,), the palette's "Settings…", both sidebars' Settings row; the `settings::OpenAt(Pane)` global
  picks the pane the next `ShowSettings` opens on). `show(pane)`, `pane()`, `search_for(query)`, `found()`, `settings()`, `change(f)` (here
  at once, then `update_app_settings`, in order); emits `SettingsEvent::{Changed(settings), Close, ShowSetupPage, EnginesChanged}`. Escape or Done closes.
- `settings::catalogue`: `Band` (5), `Pane` (18: `ALL`, `name`, `band`, `icon`), `fields(pane) -> Vec<Field { label, help, keys, kind:
  Kind::{Heading, Toggle, Choice, Text, LongText, Secret, Number, Section(Section)} }>`, `index(pane)` (labels, choices, each section's own
  labels), `search(query)` (2.8's `findSections`), `section_labels`, `NOT_ROWS`, `stored` / `parsed` (a choice's serde name). A row added
  here is searchable; `settings/tests.rs` fails when a 2.8 `settings.ts` key has no row.
- `settings::apply::{apply, apply_rest, theme_mode, colour_style, accent, LookPrefs}`: live apply (theme, accent, the see-through window
  through the `LookPrefs` global the shell's canvas reads, editor look/typing/keys). main.rs gives `init` the saved theme and colour style;
  the palette's appearance commands save them too. The OS Reduce Transparency preference is read during settings
  application and on window activation, and forces an opaque canvas and theme surfaces.
- Settings › Models (11g-3): a "Filter models…" field over the menus' models — `matches_model_filter`
  reads provider, label, id and note case-insensitively, and `"No model matches “…”"` says when none does.
  Settings › Prices: a `Currency` picker (all 14) formatting each price as it is typed, every model of every
  connection listed (not just the ones in use), models.dev's reference price in US dollars beside it, and
  `Update now`; `set_price` keeps 2.8's per-price `currency` (written only when not US dollars).
- Keys typed into Settings go to the keystore (`settings::rows::store_key`); settings keep `spectrum-key:` references.
  `WorkspaceView::use_settings(settings, window, cx)` applies a change to an open workspace (PDF paper, compile reads, checks re-run).
- Settings › Agents' cards (6f, `settings/agents.rs`): `Section::LocalAgents`, grouped by `Group`, each opening to its next
  step, program, adapter, login, key, network and Advanced; `SettingsView::set_agent_places(Places, open, cx)` for snapshots.
  `Section::NotYet` rows still read "Not in this build yet".
- MCP servers' Check (AG47, `settings/people.rs`, `settings/mcp_check.rs`): a row's Check (stdio or Streamable HTTP) runs
  spectrum-ai's `McpServers::check` off the UI thread (isolated, behind the gate; the tools are pinned, which On needs)
  and the row shows the tools' names or why it gave none. Turns of the Spectrum agent get the tools of the servers that
  are on (`agent/run.rs`, `McpServers::server_tools`); a server that fails or changed its tools is a notice.
- The Local agents tab (6f, `agent/local.rs`): `AgentPanel::set_local_places(Places, cx)` (shows the tab over fake install
  trees) and `show_local_events(task, Vec<AcpEvent>, cx)` (snapshots); Apply all goes out as `AgentPanelEvent::Apply`.
- Snapshots: `SPECTRUM_SNAPSHOT=settings cargo test -p spectrum-app --test snapshot` renders `settings-*` alone (also in the full run),
  including `settings-narrow-*` at the window's smallest size.

## Insert menu, Insert figure and Insert table (session 2f; `insert.rs`, `insert/*.rs`, `workspace/{inserting,outline}.rs`)

- `insert::FloatsPanel` (Blueprint 13; an overlay with Figure / Table, two columns from 900 px, stacked below): `new(FloatsTab,
  FloatsContext { language, root, files, main_dir }, window, cx)`, `set_tab`, `set_context`, `add_files(paths)`, `add_image(Image)`
  (read and converted off the UI thread: HEIC → JPEG via `sips` on macOS, GIF/WebP/BMP/TIFF → PNG, SVG → PNG at 2400 px by
  resvg, EXIF-turned JPEGs upright), `pick_project_file(rel, several)` (for the composer's Insert as figure), `set_figure_text`,
  `set_table(rows, align, caption)`, `source()`; emits `FloatsEvent::{Insert(InsertRequest { text, packages, first, diagrams,
  typst_subfigure, save, done }), Close}`. Key context `Floats`: Escape closes, Cmd/Ctrl-V takes an image (`insert::bind_keys`).
  Pure helpers in `insert::model` (file names, labels, packages, merges, pasted rows, JPEG turn; tested).
- Workspace: `open_floats(FloatsTab)`, `floats()`; the toolbar's Figure and Table open it, `+` is the Insert menu, actions
  `InsertFigure` / `InsertTable` (palette). An insert saves new images with `create_new` (never over a file), puts the source at
  the cursor on lines of its own, adds the Typst sub-figure rules to the open file, then adds missing packages to the main
  file's preamble (open: one editor edit; closed: atomic write) and says what it added. Images pasted or dropped on the editor
  open Insert figure.
- The Outline splices in the files a LaTeX or Typst file pulls in (read off the UI thread) and numbers floats; a click on an
  item from another file opens it there.
- Snapshots `insert-{figure,table}-{light,dark,narrow-light}` (`SPECTRUM_SNAPSHOT_ONLY=insert` renders only these).

## Research, Reference Helper, Zotero (session 7b; `research.rs`, `research/*.rs`, `references.rs`, `references/*.rs`, `workspace/references.rs`, `tags.rs`)

- `research::ResearchPanel::new(root, Option<AppPaths>, SelectionFn, window, cx)` (the sidebar's Research tab, Blueprint 6):
  `reload`, `set_tab(Tab::{Search, Claims, Zotero})`, `set_sources_open`, `search`, `open_session(Option<id>)`,
  `find_citations`, `zotero_sync(added)`; `research::pin_in_settings(window, cx)` (its "Pin in Settings": Settings › Search & Web); emits `ResearchEvent::{Cite(keys), BibWritten { added }, Jump { file, line },
  ZoteroSynced(SyncOutcome), Open(rel), Task(ResearchTask)}`; `WorkspaceEvent::Failed(UserNotice)` says a sync's fault once. `research::services::{load, zotero}` read settings and the keystore per lookup.
- `references::ReferenceHelper::new(root, Option<AppPaths>, window, cx)` (Blueprint 6B, beside the Assistant): `resolve`,
  `set_document(text, DocLanguage)` (setup and the ON STANDARD CHANGE preview), `note_switch`, `set_setup`,
  `set_standard_open`, `show_resolved(Resolved)`, `focus_input`; emits `ReferencesEvent::{Cite { keys, locator },
  BibWritten, SwitchStandard { standard, biblatex }, FindCitations, ShowAssistant, Close}`.
- Workspace: `research(window, cx)`, `show_research`, `reference_helper`, `show_reference_helper(bool)`,
  `reference_helper_open`, `insert_citation(keys, locator)` (after the selection, `\parencite`/`\citep`/`\cite` from the main
  file, Typst `@key`, pandoc `[@key]`), `switch_standard(standard, biblatex)` (one undoable edit on the main document, opened
  first when it isn't). Action `spectrum::ToggleReferences` (palette: "Show or hide the Reference Helper").
- `tags::{tag, Look, badge, hue}`: the plan's `.tag` pill. Snapshots `research-*`, `reference-helper-*`, `standard-menu-*` (also
  at 200/268 px and 280/900 px).

## Personas, skills, project instructions (session 6g; `instructions.rs`, `instructions/sheet.rs`, `assistant/told.rs`, `settings/skills.rs`, `workspace/told.rs`)

- `instructions::{skills_dir() ($SPECTRUM_SKILLS, Resources/skills, skills beside the exe, else the repo's), skill_store(&paths),
  ProjectLink { root, id, cache_dir, main_file }}` (`.instructions()`, `.memory(&paths)`); `instructions::sheet::InstructionsSheet`
  (AGENTS.md with Use it, the remembered lines, other agents' files with Allow / Leave out / Allow all / Leave all out) emits
  `InstructionsEvent::{Close, Open(rel), Changed}`; `sheet::agent_name(id)`.
- Assistant: `set_project(ProjectFn)` (the workspace sets it), `refresh_told` (deferred, off the UI thread), `set_persona`,
  `persona`, `set_message(text)` (as if typed; `/word` opens the skills menu), `pick_skill(id)`, `picked_skill`. Every request's
  `Context.instructions` = persona (or default) and `/` skill blocks, then the approved AGENTS.md and remembered lines. New events
  `AssistantEvent::{OpenFile(rel), ShowInstructions}` (the chip row's Memory chip).
- Workspace: `project_link()`, `show_instructions`, `instructions_sheet()`; a saved instruction file (any `read_by` path) is
  approved/allowed as the user's own (`Instructions::saved`).
- Settings: `SettingsView::set_project(Option<root>)` (the shell sets it from the open workspace; Skills' "This project" scope),
  `open_skill(id)`, `new_skill()`, `skills()`; `settings::tag_colour`. The Skills pane replaces 11a's placeholder.
- Snapshots: `SPECTRUM_SNAPSHOT=told` (also in the full run; cases in `tests/snapshot/told.rs`): `assistant-told-*`, `assistant-skill-*`,
  `instructions-sheet-*`, `settings-skills-*`, `settings-skill-files-*`, `settings-skill-new-*`, each also `-narrow-` at 860 × 520.
## Document insights (session 11d; `insights.rs`, `insights/*.rs`, `workspace/insights.rs`)

- `insights::InsightsPanel::new(root, cache_dir, cx)` (Blueprint 8, in the PDF pane's place): `refresh(Request { doc, files, open,
  dirty, tools: Option<Arc<Toolchain>>, typst_version }, cx)` (scan and counts on the background executor, one at a time with the latest request waiting; texcount and `typst eval` run again only when a file they read changed on disk, or on Refresh; 20 s each), `clear`, `set_tab(Tab)`,
  `tab`, `report() -> Option<&Report { doc, insights, texcount, compiled, stale }>`, `is_busy`, `set_typst_words(Option<TypstWords>)`;
  emits `InsightsEvent::{Jump { file, line (from 0) }, Refresh}`. Tabs: Overview (tiles, section word bars, words, problems,
  submission metadata with Copy, the first to-dos), Headings, Figures, Tables, Equations, Labels, Citations, To-dos.
- Pure: `insights::scan(doc, &files, &mut read) -> Insights` (LaTeX/Typst from the editor's tree and outline, the include chain in
  reading order; Markdown from the outline and its source; `.bib` keys from the BibTeX outline), `with_numbers`, `metadata_text`,
  `heading_numbers`, `read_minutes` (230 wpm), `parse_labels` / `parse_headings` (`.aux`), `parse_texcount`, `problems_sentence`,
  `grouped`. texcount runs from the toolchain's search path (20 s, stdin fallback for unreadable paths); Typst numbers by `typst eval`.
- Workspace: `insights_open`, `set_insights_open(bool)`, `insights()`; the toolbar's Insights button and `spectrum::ToggleInsights`
  (palette: "Show or hide Document Insights"). Read again on open, Refresh, each compile, and 600 ms after an edit while shown;
  Tinymist's `LspEvent::TypstWords` feeds the Typst word count.
- Tests: `insights/tests.rs`; snapshots `insights-{overview,headings,labels}-{240,430}-{light,dark}`, `insights-workspace-*`
  (`SPECTRUM_SNAPSHOT_ONLY=insights`).

## Languages and Check grammar (session 5d; `grammar.rs`, `grammar/*.rs`, `languages.rs`, `workspace/grammar.rs`, `workspace/checks/languages.rs`, `settings/languages.rs`)

- `grammar::GrammarPanel` (in the PDF pane's place, like Insights): `start(file, languages, document, State, cx)`, `finish(GrammarResult
  { issues, coverage }, changed)`, `fail`, `follow(&[Change])` (issues move with edits, go when their text does), `drop_issues`,
  `set_active`, `set_rules(style, oxford)`, `state()`, `issues()`, `coverage()`; emits `GrammarEvent` (jump, fix, Ignore, Ignore rule,
  Recheck, Close, Open Settings, Download LanguageTool). Pure: `coverage_notes` (what wasn't checked and why), `kind_label`,
  `rule_label`, `fix_label`.
- Workspace: `grammar_open`, `set_grammar_open(bool)`, `grammar()`, `effective_languages()` (the project's own list, else yours);
  `spectrum::CheckGrammar` (Shift-Mod-;), the toolbar's Grammar button, palette "Check grammar". `route`: English to Harper or
  LanguageTool per setting, other languages to LanguageTool, else none. The panel's issues are the `panel` marks layer. Ignore rule:
  Harper's in the project's ignored rules, LanguageTool's as 2.8's `languageToolIgnored` `"lang:RULE": true` in `.spectrum/settings.json`.
  `project_languages(root)` / `set_project_languages(root, Option<list>)`: 2.8's `language.languages`.
- Checks as you type: each paragraph spelled in its detected language (English dialects by `EnglishSpeller`, downloaded dictionaries,
  zh-TW stray Simplified as `Spelling:zh-TW` with Traditional suggestions); Harper per English dialect's runs.
- `languages` global: `server(cx)` (the one `LocalServer`), `download_languagetool`, `cancel_languagetool`, `remove_languagetool`,
  `download_dictionary(tag)`, `progress_text`, `size_text`; windows redraw twice a second while anything downloads.
- Settings › Spelling & grammar: `Section::Languages` (You / This project, each language's spelling and grammar line, Download, Make
  first, Remove, Add a language with search, Remove unused dictionaries) and `Section::LanguageTool` (Off / On this computer, Download
  with progress and Cancel, Remove).
- Snapshots: `SPECTRUM_SNAPSHOT=grammar` renders `grammar-workspace-{default,narrow}-*` and `settings-language-{default,narrow}-*`.

## Tools › Review (session 7c; `review.rs`, `review/{run,view}.rs`, `workspace/{review,tools}.rs`)

- `review::ReviewPanel::new(root, Source, cx)` (the Review tab's body, Blueprint 7's rows): `set_doc`, `set_ai_ready`, `run(Vec<Check>)`
  (emits `Run`), `stop`, `reset`, `set_open(check, bool)`, `dismiss(id)`, `restore_dismissed`, `set_anonymous`, `set_accessibility_tags`,
  `note_change`, `run_all_checks`, `results() -> &Results`, `last_run() -> Option<&LastRun { at, doc, changed }>`, `group_status`,
  `scroll_to_end`, `reader_sheet(cx)` (the screen reader view); the workspace feeds it with `set_step`, `set_group(group, result, done)`,
  `ran(doc)`. Emits `ReviewEvent::{Run(Vec<Check>), Stop, Jump { file, line }, ShowPage(page), ShowInPdf { file, line }, Fix { prompt,
  file, line }, SendToAgent(text)}`. `Check::{Group(Group), Verify, Ai}` (`ALL`, `label`, `brief`, `description`, `tags(doc, a11y)`),
  `checks_for(doc)` (Typst and Markdown: no Accessibility or Submission). Results are kept per project root until Spectrum quits.
  Verify citations and the AI review run in the panel (`review/run.rs`: `verify_entries` + `check_references` on Tokio; the AI review
  through the Assistant's `Source` with `ModelRole::Main`, a part at a time, Stop keeps the parts done).
- Workspace: `tools_tab()`, `set_tools_tab(ToolsTab, window, cx)` (Logs, Review and GitHub; Versions still says "not in this build"),
  `review_panel()`. A run saves, reads the source off the UI thread (TexLab's diagnostics for every file kept from `lsp_diagnostics`),
  shows the source half, then for the PDF groups compiles first unless the last compile is this document's and its PDF is newer than
  every file it reads and every `.bib` (polls the compile every 200 ms), and reads the PDF with `PdfEngine::facts`. No compile of this
  document: gaps say "Compile first", never an old log. `LastCompile.pdf` added. Fix with AI opens the file at the line and sends an
  `Ask::Chat` to the Assistant; Send to agent goes to the Assistant too (the agent workspace is 6e).
- Tests: `review/tests.rs`, `tests/review.rs`; snapshots `review-{,narrow-}{light,dark}{,-idle,-ai}` (`SPECTRUM_SNAPSHOT_ONLY=review`).

## Plan audit (session 11f)

- `SPECTRUM_SNAPSHOT_ONLY=audit` renders the audited screens (workspace, Home, Assistant, Tools/Logs, palette, first run, the
  editor's popovers) at the default size and at their narrowest (`*-narrow-*`: the 860 × 520 window, sidebar 200 px, editor
  pane 280 px), light and dark (`tests/snapshot/audit.rs`, also in the full run); `settings-from-research-*` checks Pin in Settings.

## PDF extras (session 4c; `workspace/{pdf_extras,md_preview,md_text}.rs`)

- Memory: `<cache>/<project id>/view.json` (this computer's) keeps the layout (sidebar collapsed, view, Outline open, PDF zoom,
  PDF sidebar and tab, two-page view) and each document's page (newest 200); written 0.5 s after a change, read on open.
- PDF follows the open file (setting `pdfFollowsFile`): another document, or a chapter whose `% !TEX root` names one, shows its
  PDF (beside it, else its build folder) at its page; `subfiles`/`standalone` files leave it. `compile_target()` then builds
  the document showing. The bar's document switcher (two or more documents), Download (into Downloads, Finder-style
  "Thesis v1.2 2.pdf", then revealed), Live (`.typ`) and the eye (`.md`) are the PdfPanel's accessory.
  `show_pdf_of(doc)`, `download_pdf`, `toggle_live`, `back_to_pdf`, `toggle_preview`, `live_shown()`, `preview_shown()`, `set_preview_typst(path)` (the Typst the preview draws formulas with).
- Typst Live: Tinymist's `tinymist.exportPdf` of the unsaved text into `<cache>/live/<name>.pdf` (its `outputPath`), 300 ms
  after each edit, shown in the PDF pane; a bar says what shows or why it can't, with Back to the PDF.
- `MarkdownPreview` (2.8's): pandoc Markdown read as 2.8's `previewText.ts` (`md_text::prepare`: front matter, numbered
  headings, `@fig:`/`@tbl:`/`@eq:`/`@sec:` references, `[@key]`, notes), drawn by the Assistant's Markdown renderer per
  top-level block, display maths by the bundled Typst, pictures from the project, Mermaid from `.spectrum/mermaid/<sha1>.png`;
  follows the editor's top line (`EditorView::top_line`); a double click goes to the line.
- Snapshots `pdf-extras-*` (`SPECTRUM_SNAPSHOT_ONLY=pdf` renders only these).

## Diagram Composer windows (session 9b; `workspace/composer.rs`)
- `WorkspaceView::open_composer(file: Option<String>, window, cx)`: a composer window of its own (`spectrum_diagram::
  ComposerView` under `gpui_kit::open_window`), or the window that already shows that diagram brought forward; `None` is
  the gallery. Opened by the Insert menu's "Draw a diagram…", the toolbar's Diagram and the palette (action `DrawDiagram`),
  and the file tree's "Edit diagram" (action `EditDiagram`, offered for files that end with a drawing and `.mmd`: found off
  the UI thread after each folder scan).
- The preview's compiler (`PreviewCompiler`): the diagram file as the document, through a `Runner` of the window's own on
  Tokio, in the project's cache (its PDF lands beside it), with the project's engine (latexmk → auto), trust and Typst
  version and Settings' TeX folder as they were when the window opened; Typst gets the input `spectrum-diagram=standalone`.
- A composer's events happen in the workspace: `Saved` rescans the folder, `Insert` opens Insert figure with the diagram
  picked (`pick_project_file`), `OpenSettings` opens Settings › Diagram composer, `Showing` sets the window's title.
  `use_settings` reaches the open composers. A composer writes what isn't saved when its window closes or the app quits.

## To-dos and PDF notes (session 11c; `todos.rs`, `todos/{store,view,row}.rs`, `workspace/todos.rs`)

- `todos::TodoStore::new(root, cx)`: the project's to-dos, groups, PDF notes and the marks in its source (`load`, `scan(files)`,
  `mine`, `groups`, `notes`, `source() -> &[SourceTodo { file, line, text, kind }]`, `counts`, `hues`, `save`, `remove(ids) ->
  removed` (for Undo), `add(text, link, group, Placement)`, `change_groups`, `save_note`, `remove_notes`, `line_of`, `where_is`);
  writes on the background executor, a failed one put back; emits `StoreEvent::{Changed, Failed(UserNotice)}`.
- `todos::TodosPanel::new(store, window, cx)` (the sidebar's To-dos tab, Blueprint 8's language): add field with + and the group
  menu, search, Open/Done/All with counts, rows (tick, colour dot, text edited by double-click (Return / Cmd-Return in the note
  saves, Escape puts back), note in two lines until clicked, link tag, ··· menu: Edit, Add a note, Move up/down/to, Delete), groups
  (fold, Rename, Move up/down, Colour, Delete group with Undo), starter chips, New group, Clear done with Undo, drag to a group, the
  top or between rows (Escape cancels), and the marks from the files. `set_show`, `set_search`, `submit`, `toggle_done`, `delete`,
  `move_to`, `begin_edit`, `finish_edit`, `name_group`, `move_group`, `colour_group`, `delete_group`; emits `TodosEvent::Open
  { id, link }`.
- Workspace: `todo_store()`, `todos_panel()`, `show_todos(cx)`; the To-dos tab's badge counts open ones (yours and the source's);
  action `spectrum::AddTodoHere` (the editor's right-click menu: the selected words, else the line) and the PDF page's Add to-do
  here / Add a note here ask in a sheet; highlights follow typing and are written back on autosave and when the file closes
  ("text changed" / "text removed"); notes and to-dos follow a rename in the sidebar; Insights gets the store
  (`InsightsPanel::set_todos(TodoList { open, items: Vec<ListedTodo> })`, `InsightsEvent::OpenTodo(link)`).
- Snapshots `todos-{,narrow-}{light,dark}` (`SPECTRUM_SNAPSHOT_ONLY=todos`); spectrum-pdf's `pdf-{selection-notes,notes-tab,
  message-narrow}-{light,dark}`.

## OS integration and the update notice (session 10a)

- `instance::{claim(data_dir, paths) -> Claim::{First(Listener), Handed}, Listener::serve(f)}`: one copy per user (macOS
  `DATA_DIR/instance.sock`, Windows pipe `com.beyond3345.spectrum.<user>` whose first instance is the lock); main.rs hands files
  from later launches, `Application::on_open_urls` (Finder) and the command line to `ShellView::open_paths(paths)` (folder →
  project; file → `project::open_file`, the open workspace reused when it's that project).
- `window_state::{WindowState { x, y, width, height, maximized, fullscreen, display (UUID) }, load, save, title_row(window)}`
  (`DATA_DIR/window-state.json`, written 0.5 s after the window rests and on quit; `title_row` drops the kit's traffic-light room in
  macOS full screen; Home and the workspace title bars use it).
- `quit::{quit (call deferred), flush_all, on_app_quit, failure_text}`; `WorkspaceView::flush_now(cx)` writes changed files on the UI
  thread. The shell flushes before leaving a project (Home, another project, the setup page, the theme preview) and stays when a
  write fails ("Changes weren’t saved"). Also reported as not saved (audit 3.1): a file deleted outside that has unsaved text, a
  file still asked about ("changed on disk") whose checkpoint couldn't be made (otherwise the checkpoint is saved and the file
  written), a skill's file with unsaved text in Settings, and an open diagram that could be neither written nor kept in a copy
  (`flush_now` asks the project's composer windows too, so every way of leaving and quitting hears of it). `ShellView::flush(window, cx)` first has Settings commit the field
  being typed in and write its changes (`SettingsView::{commit_typed, flush_now}`).
- `warm::{display_and_gpu, fonts, skip_window_restoration}`: start-up work off the first frame's path (`main` only): the window
  server connection and GPU list, the frameworks AppKit opens at launch (`LinkServices`, `WritingToolsUI`), Home's font families on spare threads; no AppKit window restoration (registration domain).
- `locale::{apply(settings, cx), resolve(UiLanguage), pin(Locale)}` (i18n-core): the UI's language from `uiLanguage` (Auto: the
  system's), applied in `main` before the first window and live from `settings::apply::apply_rest`: `spectrum_ui::set_locale`,
  then `menus::show` again once the menu bar is up. `pin` is the snapshot harness's `SPECTRUM_SNAPSHOT_LOCALE`.
  Settings › Appearance starts with Language (Auto, English (Australia), 繁體中文（台灣）); `catalogue::fields(pane, locale)`,
  `Pane::name(locale)`, `Band::name(locale)`, `Options = fn(Locale) -> …`, `search(query, locale)` (the locale's words and en-AU's).
  `tests/locale.rs`: switching changes the global, the menus, the kit font and a drawn label, no restart.
- `menus::init(cx)` (from `init`) and `menus::show(cx)` (`main`, after the first frame; again on a change of language; its words
  are `spectrum_i18n::shell`, the Window menu marked by place for macOS): the macOS menu bar (Spectrum, File, Edit (the editor's actions by name), View, Window) and the
  global actions `QuitSpectrum` (Cmd-Q), `ShowAbout` (Settings › System & Network), `CheckForUpdates`, `HideSpectrum`,
  `HideOtherApps`, `ShowAllApps`, `MinimizeWindow`, `ZoomWindow`, `ToggleFullScreen` (Ctrl-Cmd-F / F11).
- `default_apps::{KINDS, Kind, dotted, capitalised, opens(exts), claim, release, on_start(data_dir), SWITCHES}`: macOS LaunchServices
  (`launch_services.rs`; the first start takes .tex/.ltx/.bib once, 2.8's marker and `default-apps-before.json`), Windows "Open with"
  for the user (HKCU ProgID `Spectrum.Document`, `win32.rs`); release builds only. Settings › Projects › Opening files is
  `Section::OpeningFiles` (`settings/opening.rs`).
- `update::{start(&paths, cx), check_now(window, cx), notice, banner_version, open_release_page, not_now, later, pill(theme, cx),
  banner(theme, cx), current(), set_for_test}`: the `Updates` global; every 5 min it asks whether the kept answer is due (setting
  `updateCheck`); `$SPECTRUM_UPDATE_URL` stands in for GitHub (its `/download/latest.json` is the manifest). The sage pill sits
  before Compile; Home's banner (Later, Update; "Verified release (42 MB)" once the manifest is read) sits above the projects.
  Both open the Update sheet. "Check for updates" is in the palette (App), About and the app menu.
- Session 10e: `update::{open_sheet, close_sheet, skip, download_and_update, cancel_download, restart_to_update (deferred),
  sheet(theme, cx), sheet_state(cx) -> Option<(Version, Option<Release>, Stage)>, show_sheet_for_test}`; `Stage::{Checking,
  Ready, PageOnly(why), Ineligible(why), Downloading { done, total }, Restart(Handoff), Failed(why)}`, `Handoff::{Bundle(Staged)
  (macOS), Setup(path)}`. The manifest is fetched once a newer version is noticed (`update/flow.rs`); the shell draws the sheet
  over any screen. Restart flushes like quitting (`quit::flush_all`; stays with "Changes weren't saved"), hands off, quits.
  main.rs runs `spectrum --apply-update …` as the macOS swap helper before anything else.
- Snapshots `update-{pill,banner}-{default,narrow}-{light,dark}`, `update-sheet-{ready,downloading,restart,ineligible,fallback}-
  {default,narrow}-{light,dark}` (`SPECTRUM_SNAPSHOT_ONLY=update`).

## Agent workspace (session 6e; `agent.rs`, `agent/*.rs`, `workspace/agent.rs`)

- Pure: `agent::thread` (2.8's chats in `.spectrum/chats/<id>.json`, `agent: true`; `list`, `load`, `save` (merges a copy
  saved elsewhere), `open_changes`, `close_changes`, `plan_of`, `waiting_ask`, `resume_note`, `history`), `agent::hunks`
  (2.8's `reviewHunks`: `review(base, mine, theirs)`, `settle(&Review, &Choice)`, `both`, `edited_lines`, `sections`,
  `Sitting`), `agent::transcript` (`thread_items`, `LiveRun::add(AgentEvent)`), `agent::tray` (`TrayChange`, `label`,
  `ordered`, `renames`), `agent::usage::stats`, `agent::handoff` (`located_prompt`, `page_prompt`), `agent::host::AppHost`
  (the `ToolHost`: skills, bibliography, web search, BibTeX, reference checks, PDF pages; `page_png`).
- `agent::AgentPanel::new(root, AgentContextFn, window, cx)`: `set_project`, `set_model(Arc<dyn Model>)` (tests),
  `set_toolchain`, `send_message(text)`, `set_message(text)` (Send to agent: the box filled, not sent), `attach(pictures)`,
  `stop`, `open_thread(id)`, `new_thread`, `thread()`, `tray()`, `reviewing()`, `open_review`, `apply_hunk(file, hunk,
  lines)`, `reject_hunk`, `settle_all(apply)`, `applied(result)` and `local_applied(result)` (the workspace's answer to
  `Apply`, the second for a request with `local`), `refresh_tray` (deferred), `offer_fix`,
  `leave(cx)` stops the turn and keeps the panel until it has ended (the project closes), `dot() -> Option<Dot::{Running, Waiting, Review}>`. Emits `AgentPanelEvent::{ShowPdf, OpenFile, ShowInstructions,
  Apply(ApplyRequest { writes: Vec<Write { path, content, base }>, bytes, checkpoint, local }), Restore(id),
  AddTodos(texts), Changed, Failed(UserNotice)}` (`Failed`: the thread couldn't be saved, once a thread, or opened; the workspace shows it).
  `thread::save` sheds the texts of changes no longer open before it refuses a thread over `MAX_CHAT_BYTES`. `Write::base` is the file's text the content was worked out from. Turns run on Tokio (`agent/run.rs`); the conversation is kept an hour for Continue.
- Workspace: `agent()`, `agent_open()`, `set_agent_open`, `agent_dot`, `set_agent_model`, `send_to_agent(text, pictures)`;
  action `spectrum::ToggleAgent` (the toolbar's Agent button, with its dot). The panel shows in the PDF's place. Apply
  (one at a time, in the order asked): save all → "Before AI changes" checkpoint (one per sitting, or each with
  `checkpointEveryApply`) → open files edited in their editor (one undo step) and saved, others written atomically,
  deletions to the Bin → compile and Fix with AI per `compileAfterApply` / `offerFixAfterApply`. A file that is no
  longer its `Write::base` gets the change moved onto its text as it is (`workspace/agent.rs` `onto`); where both
  changed the same lines, or the file was to be deleted, nothing is written, a notice says so and the change stays. Send to agent: Review rows, the PDF page menu, a to-do's ··· menu
  (`TodosEvent::SendToAgent(id)`).
- Tests: `agent/*/tests.rs`, `agent/run.rs`, `tests/agent.rs` (scripted model); snapshots `agent-{start,thread,review}-
  {default,narrow}-{light,dark}` (`SPECTRUM_SNAPSHOT_ONLY=agent`).

## GitHub sync (session 8b; `github.rs`, `github/*.rs`, `workspace/github.rs`, `home/github.rs`)

- `github::hub(cx) -> Entity<Hub>`: every project's GitHub task, one at a time per project, on Tokio. `run(root, Job, cx) ->
  Task<Result<Done, GitError>>`; `Job::{BackUp { label, idle }, Pull, Sync, Link { target, preview, allow_deletions }, Initialise,
  Personal(bool), Status}`; `Done::{BackedUp, Pulled, Status(Standing), Ok}`. `opened(root, workspace)` pulls then pushes,
  `backup_soon(root)` backs up a minute after the last save (`set_idle_after`, `SPECTRUM_GITHUB_IDLE_MS`), `left(root)` backs up
  at once, quitting commits (`commit_now`), `resume(registry)` pushes that at the next start, what waited is retried every 2 min.
  `problem(root)`, `left_out(root)`, `running(root)`, `pulling(root)` (a pull, sync or link waits or runs: Zotero's sync
  waits for the other computer's collection, Z7), `repos(registry)`, `get(owner, repo, parent, registry)`. Emits
  `HubEvent::{Pulled { root, result }, Changed(root)}`. `set_engine(EngineFn, cx)` points it at a stand-in (tests);
  `engine_for(&AppPaths) -> Engine { sync: ProjectSync, signed_in }` is the real one (token from the keystore, never logged).
- `github::flow::{run(Project, Job, After, window, cx), move_here, sync_from_menu}`: a task with its questions (Link's preview,
  many deletions at once, an existing backup, a sync app's folder), from the tab, Home's menu or Home's GitHub view.
  `move_here` calls `after` with `Outcome::Moving` when the copy begins (not an end: `Moved` or `Stopped` follows); the workspace
  holds its saves and compiles until then and writes what was typed meanwhile into the new folder (`write_into`).
- `GitHubPanel` (Tools › GitHub): `standing()`, `set_standing`, `read`; emits `GitHubPanelEvent`. Workspace:
  `github_panel()`, `sync_with_github`, `back_up_to_github`, `github_run(Job)`, `move_here`, `conflict_copies()`, `compare_copy`,
  `ask_use_copy`, `use_copy`, `delete_copy` (Use this copy saves a checkpoint first; Delete copy goes to the Bin), the
  sheets `github_sheet_open` / `confirm_github_sheet` / `close_github_sheet`. To-dos, notes and Research reload after a pull.
- `github::{conflict_copies_in, CopyBanner, compare -> Vec<CompareLine>, use_copy, pull_summary}`.
- Home: `Place::GitHub` lists `RepoRow { repo, local, linked, ahead, behind }` (`load_github`, `set_github_rows`,
  `set_github_signed_out`); Get from GitHub, Link…, Open on GitHub, and Sync with GitHub in a project's ··· menu.
- `github::follow` (settings that follow): `follow(paths, theirs_first) -> Followed { settings, note }` syncs the settings
  repository, takes the newest `settings/<machine id>.json` in per setting (`follow_step`, `SHARED_KEYS`; never a key or path),
  shares this computer's, joins personas. The shell runs it at start, when the window comes forward (at most every 30 s) and
  2 s after a settings change (`ShellView::follow_settings`); `SettingsView::take_settings` shows what came in.
  State in `DATA_DIR/settings-follow.json`. Settings rows: This computer's name (`Section::ComputerName`), Sync settings now.
- Tests: `tests/github.rs` (a local repository stands in for GitHub); snapshots `github-{tab,compare}-*`, `home-github-*`,
  `settings-{projects,github}-8b-*` (`SPECTRUM_SNAPSHOT_ONLY=github`; `SettingsView::set_github_status` shows an account
  without the keystore: a snapshot must never open Settings › GitHub for a data folder that has a github.json).
- 11g-2 agent additions: `AgentPanel::take_task(prompt, skill, persona, plan, research, window, cx)` (Research's tasks);
  the queue (`agent/queue.rs`, thread extra `spectrumQueue`); review PDF before/after (`agent/compare.rs`: the unsaved text, and what Apply would write); local
  agents' forms (`local_form.rs`), hunk review (`local_review.rs`), sessions history (`local_history.rs`) and 5-minute
  keep-alive (`local.rs`). `ResearchEvent::AddTodo { text, file, line }`.

## Checkpoints (11g-3; `checkpoints.rs`, `checkpoints/{view,sheet}.rs`, `workspace/checkpoints.rs`)

- `CheckpointsPanel` (Tools › Versions): `new(root, window, cx)`, `checkpoints()`, `reload`, `set_busy`, `save`, `rename(&Checkpoint)` /
  `begin_rename(id)` / `finish_rename(keep)`, `delete(id)`, `delete_older(days, age)` (`AGES`), `restore(id)`, `show_diff(CompareKind::{Current,
  Changes}, id)`, `select_file(path)`, `reload_diff`, `close_diff`, `restore_file`, `diff()` → `Diff { files, selected, view: FileView }`,
  `diff_sheet(window, cx)` (drawn by the workspace). Emits `CheckpointsEvent::{Save(label), Restore { id, number, file }}` once the
  user has said yes; the workspace saves the open files, then runs it. Helpers: `summary_title`, `summary_counts`, `reason_label`,
  `day_label`, `by_day`, `kept_aside_note`, `can_restore`.
- Workspace: `checkpoints_panel()`, `save_checkpoint_as(label)` (nothing changed + a label: "Label checkpoint N instead?"; an
  unnamed one's toast offers Name it → `name_checkpoint(&Checkpoint)`), the compile's `Reason::Compile` checkpoint after a success
  (`checkpointOnCompile`, not at As you type's pauses; `checkpointNotice` warns once per left-out file), and the pre-2.1 layout move
  before each compile (`file_ops::migrate_project_layout` now returns how many moved). Snapshots `checkpoints-*`
  (`SPECTRUM_SNAPSHOT_ONLY=checkpoints`).

## Files text search and Convert (11g-3; `workspace/text_search.rs`, `convert.rs`, `workspace/convert.rs`)

- Workspace text search (F17/F18): the Files box's text is searched at a 250 ms pause (`project::search`, open files saved first).
  `search_options()`, `toggle_search_switch(SearchSwitch::{Case, Word, Regex})`, `text_matches()`, `open_text_match(rel, line,
  byte_range)` (→ `Jump::InLine`), `set_file_filter(text)` (tests). Core `LineMatch.preview_range` is the match inside `preview`.
- `ConvertView` (P29/LT1/LT4): `new(ConvertAsk { root, doc, to, engine, typst_version })`, `start`, `close`, `is_running`, `steps`,
  `error`, `made`, `show_result(steps, result)` (snapshots); emits `ConvertEvent::{Close, Open(root)}`. `target_for(main_file)` gives
  the menu label. Home: a project's menu → `Sheet::Convert`; workspace: switcher menu → `begin_convert`, `convert_view()`.
  Snapshots `files-search-*`, `convert-*` (`SPECTRUM_SNAPSHOT_ONLY=parity3`).

## Jyutping sheet (11g-3; `jyutping_sheet.rs`, `jyutping_sheet/view.rs`, `workspace/jyutping.rs`)

- `JyutpingSheet::new(JyutpingContext, window, cx)`: `mode`/`set_mode`, `options`/`set_choice`/`set_lazy`, `pick_font(Option<id>)`,
  `reset`, `preview_state`, `current`/`stored`, `preamble(remove)` → `preamble_done(loaded)`, `wrap(WrapAsk::{Scope, Star, Insert})`,
  `close`. Emits `JyutpingEvent::{Preamble { setting, remove }, Wrap(ask), Close}`.
- Workspace: `open_jyutping` (toolbar 粵, Insert › Jyutping…), `jyutping_sheet()`. `crate::workspace::draw_pdf_page(pdf, scale)` draws
  a PDF's first page on white. Snapshots `jyutping-*` (`SPECTRUM_SNAPSHOT_ONLY=parity3`).
- spectrum-ui `sheet`: the panel is now bounded by the window as well as 640 px; a body that should scroll is `flex_1().min_h_0()`.

## Home multi-select (11g-3; `home/select.rs`)

- `HomeView::select_click(&folders::Item, Modifiers) -> bool` (whether to open: a plain click), `selection()`; Escape and ⌘A on Home;
  Move to folder… and drags take the selection when they start in it. `projects::Item::key()` names a tile as a `folders::Item`.
  Snapshots `home-selected-*` (`SPECTRUM_SNAPSHOT_ONLY=home`).

## Files drag and drop, Save as template (fin-a; `workspace/{tree_drag,file_order}.rs`, `save_template.rs`)

- Files rows drag (`DraggedFile`): onto a folder moves into it, onto a file goes before it; the folder's order is kept in
  `project.json`'s `fileOrder` (2.8's shape; `file_order::{from_meta, after_move, record_move, read}`), saved-order names
  first, then files, then folders. Moves and the name field's renames go through `move_path` (save_all, `file_ops::rename`
  with its reference rewriting and checkpoint, then the order). `ExternalPaths` dropped on a row or the list are copied in
  with `file_ops::copy_into` (never replacing a name; nested unfit names refused). `WorkspaceView::copy_in`.
- `save_template::{SaveTemplateView::new(paths, root, name, from_template, ..), save, close, set_category,
  SaveTemplateEvent::{Saved, Closed}}`: the one Save as template sheet (Home's project menu, the editor's project menu, a
  working copy's Save as new template…; `WorkspaceView::{begin_save_as_template, save_template_view}`). It seeds the template
  store before listing sections. Snapshots `files-drag-*`, `files-dropped-*`, `save-template-*` (`SPECTRUM_SNAPSHOT_ONLY=fin-a`).

## Zotero completion and the syntax check (fin-c; `workspace/library.rs`, `workspace/syntax_check.rs`)

- `\cite{` completion from the Zotero library (Z4): on `LanguageEvent::Complete` in LaTeX with `zoteroCompletion` on and three
  letters typed, the library is searched 250 ms later (20 items, the project's keys left out) and handed to
  `add_library_completions`; `LibraryPicked` imports the item (`import_refs`) and swaps in the `.bib`'s key where it differs.
- Syntax check before compiling (LS7): a non-automatic LaTeX compile reads the document and the `.tex` files it pulls in (open
  ones as typed) off the UI thread with `document_problems(doc, files, read) -> Vec<SyntaxFinding { file, line, message }>`;
  mistakes open a sheet. `syntax_question() -> Option<(&Path, &[SyntaxFinding])>`, `syntax_go(ix)` (Cancel is `0`),
  `syntax_compile_anyway()`. Snapshots `editor-zotero-completion-*`, `syntax-check-*` (`SPECTRUM_SNAPSHOT_ONLY=fin-c`).

## Import offer (fin-h, IM11; `workspace/import_offer.rs`)

- `workspace::offer_import_tidy(root, cx)`: call after a successful import (Home's .zip and arXiv, Convert's Open new project);
  the workspace that opens `root` next shows the banner once. `WorkspaceView::{import_offered, take_import_offer,
  dismiss_import_offer}`; `workspace::IMPORT_SKILL` (`spectrum-import-refine`). `AgentPanel::{picked_skill, message(cx)}`.
  `told::pick_skill` now reads the project inside its task, so a workspace update may call it (Research's tasks, the offer).
- Audit fixes (app lane, 23 Dec 2026): an open file's writes take turns (`documents::write_in_turn`): never an older text after a
  newer one, and never over a text on disk that wasn't read or written here (the save asks, as for a watcher's change; `flush_now`
  asks before its checkpoint). `WorkspaceView::held`: no save of a file while it is renamed, moved or put in the Bin. `floats()` is
  the Insert panel while it shows; closed, it is kept until something is inserted. `save_template_draft`, `template_done`: a working
  copy's Save template and Done, which save the open files first. `settings::rows::forget_keys`: Forget and Disconnect take the key
  out of the keychain (`KeyStore::forget`).
