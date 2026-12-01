# Feature parity: Spectrum 2.8.1 → 3.0.0

Every feature 2.8.1 has, as its user sees it, with the session of the rewrite that owns it and how far 3.0.0 has
got. 2.8.1 is the binding feature target (100% parity, `docs/gpui-rewrite-plan.html` and `docs/REWRITE_V3_PLAN.md`):
nothing on this list is dropped, though controls may move and screens may be redesigned in the plan's system.

How to use it:

- A session that makes a feature work in the 3.0.0 app sets its Status to **built**. "Works" means a user can do it
  in the app, not that a crate has the logic.
- **partial** means some of it is merged: usually the logic in a crate with no UI yet, or the UI with part of the
  behaviour. Say what is missing in the row if it isn't obvious.
- **not started** means nothing of it is merged.
- A deferred feature is never deleted. It stays unticked and its Session column names its new owner. A row moved to
  another session keeps its place here.
- New 2.8.x features merged from `main` get rows here when they land.
- Sessions in the plan's table keep their ids (`2d`, `6b`…). Sessions invented by this file are listed at the end,
  for adding to the plan.

Sources are abbreviated: `fe/` is `apps/frontend/src/`, `be/` is `apps/backend/src/`, `tauri/` is `src-tauri/`,
`guide` is `docs/USER_GUIDE.md`. Status was judged from the merged 3.0.0 code at commit 397eb4c3 and
`ARCHITECTURE_LEDGER.md` (sessions 0a, 0b, 1a, 1b, 1c, 2a, 3a, 3b, 3c, 5a, 5b and 6a merged).

> **Removed by the user (29 Nov):** the 1.10 migration notice, Change template (template transfer, all four routes), the PDF parsers (MinerU, Mathpix and the rest, with their Settings pane) and Export to Word. Their rows stay marked "removed" so the decision is visible.

## The sectional layout (must stay)

From the plan: a **collapsible Left Sidebar with Files / Research / To-dos tabs at top, the Outline docked as a
collapsible panel at the bottom-left (above Settings), Editor on the left/center, PDF on the right (with Editor /
Split / PDF view modes), toggleable Tools/Assistant/Agent panels**.

2.8.1 as it is (`fe/app/EditorPage.tsx`, `fe/app/ProjectPage.tsx`):

- **Window header:** project switcher (Home as a list, folders opened in place, each project marked TeX/Typ/MD), the
  view switcher (editor only / editor and PDF / PDF only, `⌘1/⌘2/⌘3`), Save checkpoint, and the Compile split
  button with its menu. The header keeps one height whether the sidebar shows or not.
- **Editor top bar:** Insert (+), Insert figure, Insert table, the open files' tabs, Draw a diagram, 粵 Jyutping,
  Assistant, Check grammar, Document insights, Tools, Agent. At narrow widths figure and table fold into Insert (+).
- **Left sidebar** (`⌘\` hides it): tabs Files, Research and To-dos (with a badge of open to-dos). Files has the
  search box (names, then "In text" matches), the file tree and the Outline as a collapsible section.
- **Centre:** the source editor, with panels under it for Preview this figure and Find references, the maths
  preview under the cursor, and banners for held files and conflicted copies.
- **Right:** the PDF with its header (Document outline sidebar with Contents/Pages, Live for Typst, the eye for a
  Markdown preview, zoom, Download, ··· menu) and its page bar (page number, which document's PDF, switcher).
  Tools (Checkpoints, Logs, Review, GitHub), Check grammar, Document insights, the Floats panel, the agent
  workspace (Spectrum agent and Local agents tabs) and the live compile output each take the PDF's place with a
  header holding Close and the view switcher; Compile stays in the header.
- **Assistant** (`⌘L`): a chat panel beside the editor, Assistant and References modes.
- **Projects page:** sidebar (Home folders, All projects, Archived, tags, GitHub, templates gallery entry) and a
  main area of tiles or a list; the template gallery and Typst Universe as sheets.
- **Diagram composer:** a window of its own, gallery first, then rails/canvas/inspector with Code and Preview.
- **Settings:** a sheet with a searchable sidebar of 19 panes in five groups.
- **First-run setup page:** fills the window on the first start on a computer.

3.0.0 so far (session 1c): title bar with Home, Projects and Compile; a 268 px sidebar whose tab strip has Files,
**Outline**, Research and To-dos; the editor slot and PDF slot side by side; a ten-button toolbar (Insert, Figure,
Table, Diagram, Jyutping, Insights, Grammar, Tools, Assistant, Agent). The Outline must move out of the tab strip
into the docked bottom-left panel the plan now draws (row L4).

| # | Layout element | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| L1 | Collapsible left sidebar, `⌘\` | fe/app/EditorPage.tsx | 1c | built |
| L2 | Files / Research / To-dos tabs at the top of the sidebar | fe/app/EditorPage.tsx | 1c | built (1c: Files / Research / To-dos in workspace/sidebar.rs; no test yet) |
| L3 | To-dos tab badge counting open to-dos | fe/app/EditorPage.tsx | 11c to-dos & PDF notes | built (11c: the count after "To-dos", yours open and the source's marks) |
| L4 | Outline docked as a collapsible panel at the bottom-left, above Settings | fe/app/EditorPage.tsx | 2b (data) + 1c follow-up (dock) | built (4b: the open file's headings, a click goes to one) |
| L5 | Editor left/centre, PDF right, resizable split remembered per project | fe/app/EditorPage.tsx (Layout) | 1c / 4b | built (4b split; 11g-1: the editor's share kept as `split` in `<cache>/view.json` and put back, `pdf_extras.rs::restore_split`; `the_layout_and_zoom_round_trip`) |
| L6 | View modes Editor / Split / PDF with `⌘1 ⌘2 ⌘3` and a header switcher | fe/app/EditorPage.tsx | 4b | built (4b: `⌘1 ⌘2 ⌘3`, a switcher in the title bar, palette commands) |
| L7 | Panels take the PDF's place with Close and the view switcher: Tools, Grammar, Insights, Floats, Agent | fe/app/EditorPage.tsx, fe/editor/ToolsPanel.tsx | 4b | built (Grammar, Insights, Agent take the PDF's place with Close and the title bar's view switcher, `workspace/view.rs::pdf_pane`; Tools sits under both panes per decision 154; Floats is a sheet (2f)) |
| L8 | Toggleable Assistant panel (`⌘L`) | fe/editor/Composer.tsx | 6b | built (docked under the editor, 2.8's place; toolbar Assistant and ⌘L) |
| L9 | Editor top bar with Insert, Figure, Table, Diagram, Jyutping, Assistant, Grammar, Insights, Tools, Agent | fe/app/EditorPage.tsx | 1c | built (11g-3: every toolbar button acts: Jyutping opens its sheet, the last "isn't in this build yet" path removed from `workspace/view.rs`) |
| L10 | Open-file tabs in the top bar | fe/app/EditorPage.tsx | 4b (was 2c: needs the editor in the workspace) | built (4b: tabs in the editor pane with an unsaved dot and close; no cap of six) |
| L11 | Compile split button and Save checkpoint in the header | fe/app/EditorPage.tsx | 3d compile extras / 8 | built (3d + 11g-3: split menu, Stop while running; Save checkpoint button in `workspace/view.rs` title bar; `save_checkpoint_is_a_workspace_command`) |
| L12 | Project switcher in the header (folders in place, TeX/Typ/MD marks) | fe/app/ProjectSwitcher.tsx | 1d projects page & templates | built (engine line icons for TeX/Typ/MD, folders as submenus) |
| L13 | Per-project layout memory (sidebar collapsed, view, split, outline open, PDF zoom, PDF sidebar tab) | fe/app/EditorPage.tsx (DEFAULT_LAYOUT) | 4c PDF extras | built (4c: sidebar, view, Outline, PDF zoom, sidebar and tab, two-page; 11g-1: the split width; `the_layout_and_zoom_round_trip`) |
| L14 | Header keeps one height whether the sidebar shows or not | fe/app/EditorPage.tsx | 1c | built |
| L15 | Esc then Tab moves focus out of the editor | fe/app/shortcuts.ts | 2d | built (11g-1: `view/modal.rs::escape_then_tab` moves the focus on; `escape_then_tab_leaves_the_editor_instead_of_indenting`) |

## Projects & Home

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| P1 | Projects are plain folders; new ones in `~/Documents/Spectrum` (`Documents\Spectrum` on Windows) | be/services/projectService.js | 1a | built |
| P2 | Projects page lists every project wherever its folder is | fe/app/ProjectPage.tsx | 1c | built |
| P3 | Home of folders, opened in place with a path back up and `⌘↑` | fe/app/Home.tsx | 1d projects page & templates | built |
| P4 | Folders as large coloured tiles or a list, each folder keeping its own layout and sort | fe/app/Home.tsx | 1d | built |
| P5 | Icon size slider in the icons view | fe/app/ProjectPage.tsx | 1d | built |
| P6 | Sort: Newest first, Oldest first, Created, Modified | fe/app/ProjectPage.tsx | 1d | built |
| P7 | Search projects | fe/app/ProjectPage.tsx | 1c | built |
| P8 | Hide/show the projects sidebar | fe/app/ProjectPage.tsx | 1d | built |
| P9 | Each project row shows the first page of its last PDF (thumbnail) | be/routes/projects.js (thumbnail) | 1d | built (first page of the PDF beside the main file; 2.8's cached PNG shared) |
| P10 | Project folders: New folder…, Rename…, Delete… (contents move up), nested folders | fe/app/folders.ts | 1d | built |
| P11 | Move a project into a folder by dragging or Move to folder… | fe/app/folders.ts | 1d | built (11g-3: `home/select.rs` ⌘/Ctrl-click toggles, ⇧-click selects the run, plain click clears and opens, Escape clears, ⌘A selects all, cleared on a new place or search; Move to folder… and dragging take the selection along (`taking`, `dragged`); `clicks_select_as_2_8_does`, snapshot `home-selected-*` (`SPECTRUM_SNAPSHOT_ONLY=home`)) |
| P12 | Customise Folder…: colour row (No colour + 7 tag colours), ~190 symbols in categories, any emoji | fe/app/CustomiseFolderSheet.tsx | 1d | built (symbols drawn with their Fluent UI line twins) |
| P13 | Tags: New tag, Tags… on a project, right-click a tag to rename it or choose its colour | fe/app/ProjectPage.tsx | 1d | built |
| P14 | Archive / Unarchive a project; Archived view | fe/app/ProjectPage.tsx, be/routes/projects.js | 1d | built |
| P15 | Duplicate a project | fe/app/ProjectPage.tsx (copy) | 1d | built |
| P16 | Rename project | fe/app/ProjectPage.tsx | 1d | built |
| P17 | Remove from list (keeps the folder) | fe/app/ProjectPage.tsx | 1d | built |
| P18 | Move project to the Bin / Recycle Bin, asking first | fe/app/ProjectPage.tsx | 1d | built |
| P19 | Show in Finder / Show in File Explorer | fe/app/ProjectPage.tsx | 1d | built |
| P20 | Missing project marked; Locate… points it at the moved folder | fe/app/ProjectPage.tsx (relocate) | 1d | built |
| P21 | Open existing folder… as a project in place, without copying | fe/app/ProjectPage.tsx | 1d | built (codex 11g3-backend: `check_open_folder` refuses registered, nested, sync-holding and live 1.10 mirror folders; `cloud_project_holders_and_active_legacy_copies_are_refused`, `refuses_subfolders_and_parents_but_allows_siblings_and_reopening`) |
| P22 | New project: choose LaTeX, Typst or Markdown first, then a template or Blank project | fe/app/ProjectPage.tsx | 1d | built |
| P23 | Blank project here… inside the open folder | fe/app/ProjectPage.tsx | 1d | built (New lands in the open Home folder and its place on disk) |
| P24 | Choose where to create the project (folder picker) | fe/app/ProjectPage.tsx | 1d | built |
| P25 | Upload a .zip… (Overleaf export) as a new project; a Git repo inside is left out | be/routes/projects.js (import-zip) | 1a + 1d | built |
| P26 | From arXiv…: an arXiv ID or URL becomes a project, with live progress | be/routes/arxiv.js, be/services/arxivService.js | 1a + 1d | built |
| P27 | Sync with GitHub in a project's menu | fe/app/ProjectPage.tsx | 8b GitHub sync & settings repo | built (8b: Sync with GitHub in a project's ··· menu on Home, `github::flow::sync_from_menu`; asks before linking or many deletions) |
| P28 | Change template… in a project's menu | fe/app/ProjectPage.tsx | 11b import, export & transfer | removed (user, 29 Nov) |
| P29 | Convert to Typst project… / Convert to LaTeX project… in a project's menu | fe/app/ProjectPage.tsx | 9a | built (11g-3: `convert.rs` ConvertView; Home project menu (`home/actions.rs` `begin_convert`) and the project switcher's menu (`workspace/convert.rs`); `the_menu_offers_the_other_language_and_steps_replace_their_counts`, snapshot `convert-*`) |
| P30 | Save as template… from a project (Home and editor) | fe/app/ProjectPage.tsx | 1d | built (fin-a: `save_template.rs` shared by Home, the editor's project menu and T4's Save as new template…; snapshot `save-template-*` saves one) |
| P31 | Back to <folder> in the editor's project menu opens Home at the project's folder | fe/app/EditorPage.tsx | 1d | built (the switcher's Back to <folder>) |
| P32 | Open Spectrum on Home or All projects (setting) | fe/app/settings.ts (openOn) | 1d | built (1d + 11a: Home/All setting in Settings and honoured on start) |
| P33 | Project switcher opens at Home or the project's folder (setting) | fe/app/settings.ts (switcherOpensAt) | 1d | built (1d + 11a: switcherOpensAt in Settings and used by the switcher) |
| P34 | Projects in a sync app's folder warned about, with Move to this computer… (copies and checks every file) | be/routes/projects.js (move-here), be/services/syncService.js | 8b | built (8b: Tools › GitHub warns and offers Move to this computer…, `spectrum_git::move_here` copies into the projects folder and checks every file; the sync app's copy stays) |
| P35 | 1.10 migration notice: mirrored projects named, files the cloud copy has listed, Show in Finder, Dismiss | be/services/mirrorService.js, be/routes/sync.js | 1d | removed (user, 29 Nov) |
| P36 | Project list follows outside changes (folder moved, file added in Finder) | be/services/projectService.js | 1a | built |
| P37 | "Spectrum needs to be opened again" guard for a stale window | tauri/src/main.rs | 10a | built (not needed: 3.0.0 has no local server for a window to lose) |
| P38 | Pre-2.1 project: diagrams and images moved into `diagrams/` and `figures/` with a checkpoint first | be/services/projectService.js | 1d | built (codex 11g3-backend: `project/migrate_21.rs` on Open existing folder; 11g-3: also on compile (CE52); `migrates_composer_sources_previews_and_images_after_checkpoint`, `migration_creates_the_diagram_checkpoint_before_moving`) |
| P39 | Get started block on Home was removed in 2.6.4; first-run page replaces it | CHANGELOG 2.6.4 | 1e first-run & migration | n/a (not a target) |

### Templates

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| T1 | Template gallery: general templates first, Academic (ACL, CVPR, NeurIPS, ICML, arXiv) | fe/app/ProjectPage.tsx, templates/manifest.json | 1d | built |
| T2 | All 24 bundled templates (8 LaTeX general, 5 conference, 7 Typst, 4 Markdown) ship and compile | templates/ | 1d | built (all 24 compile offline in tests/templates.rs) |
| T3 | Search templates | fe/app/ProjectPage.tsx | 1d | built |
| T4 | Edit template: a working copy with Save template / Save as new template / Done bar | fe/app/ProjectPage.tsx, be/services/templateService.js | 1d | built (deepseek t4-smo5: Save as new template… on the template bar, `TemplateStore::save_as`; UI, no test) |
| T5 | Continue editing a template copy kept until Done | fe/app/ProjectPage.tsx | 1d | built |
| T6 | Save as new template asks name, section and one-line description | fe/app/ProjectPage.tsx | 1d | built (Save as template… sheet) |
| T7 | Your templates marked Yours and deletable; edited built-ins marked Edited | fe/app/ProjectPage.tsx | 1d | built |
| T8 | Restore original for an edited built-in; unedited built-ins follow updates | be/services/templateService.js | 1d | built |
| T9 | Upload a template | be/routes/projects.js (templates/upload) | 1d | built |
| T10 | Typst Universe: searchable gallery section; a template becomes a project | fe/app/UniverseSheet.tsx, be/services/universeService.js | 1d | built |

## Files & sidebar

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| F1 | File tree of the project, folders expandable | fe/editor/FileTree.tsx | 1c, 1f | built (1f: collapsible folders, arrow keys; open folders remembered in memory only, saved with L13) |
| F2 | Expand all / Collapse all | fe/editor/FileTree.tsx | 1c follow-up | built (deepseek filetree: Files actions › Expand all / Collapse all, `files::expand_all`; `expand_all_opens_every_folder_and_collapse_all_closes_them`) |
| F3 | New file… / New folder… / New .bib | fe/editor/FileTree.tsx | 1c | built (deepseek filetree: New .bib… `file_ops::create_bib`; `a_new_bibliography_never_replaces_one_already_there`) |
| F4 | Rename… (inline in 3.0.0) | fe/editor/FileTree.tsx | 1c | built |
| F5 | Move to Bin… with Undo on macOS 15+; delete for good asks where a drive has no Bin | fe/editor/FileTree.tsx | 1c | built (deepseek f5-f6: `move_to_bin_with_undo` + Undo toast, Delete permanently where there's no Bin; `undo_restores_a_file_and_refuses_to_replace_one_that_took_its_name`, `deleting_permanently_removes_files_and_folders`) |
| F6 | Upload files… / Upload folder… | fe/editor/FileTree.tsx | 1c follow-up | built (deepseek f5-f6: Upload files… / Upload folder…, `file_ops::copy_into`; `uploads_copy_files_and_never_replace_a_name` and 4 more) |
| F7 | Drag files to move them between folders and reorder; order kept per folder | fe/editor/FileTree.tsx, be/routes/projects.js (file-order) | 1c follow-up | built (fin-a: `workspace/tree_drag.rs` + `file_order.rs`, moves through `file_ops::rename` (F15); `file_order` tests, snapshot `fin-a` drags and drops for real) |
| F8 | Drop files from Finder into the tree | fe/editor/FileTree.tsx | 1c follow-up | built (fin-a: `ExternalPaths` drops on the tree → `file_ops::copy_into`, never replacing; `a_folder_holding_a_name_windows_cant_hold_is_not_uploaded`, `uploads_copy_files_and_never_replace_a_name`) |
| F9 | Set as main file (marked in the tree) | fe/editor/FileTree.tsx | 1c follow-up | built (deepseek f9-f16: Set as main file, `WorkspaceView::set_main_file`, Main badge; `only_documents_can_be_the_main_file`) |
| F10 | Edit diagram on a file under `diagrams/` | fe/editor/FileTree.tsx | 9b | built (9b: for files that end with a drawing and `.mmd`, found after each folder scan) |
| F11 | Show in Finder / File Explorer for a file | fe/editor/FileTree.tsx | 1c follow-up | built (deepseek filetree: Show in Finder / File Explorer on every row, `workspace/sidebar.rs`; UI, no test) |
| F12 | Refresh | fe/editor/FileTree.tsx | 1c | built |
| F13 | Tree follows outside changes (watcher) | be/routes/projects.js (events) | 1a/1c | built |
| F14 | Main file detected on open (`% !TEX root`, documents list) | be/services/projectService.js | 1a | built (1a: detected on open and opened, spectrum-core/main_file.rs) |
| F15 | Rename/move offers to update `\include`, `\input`, `\includegraphics`, `\bibliography`, `#include`, `image()`, Markdown links, after a Before updating references checkpoint | fe/editor/references.ts | 1c follow-up + 8 | built (codex 11g3-backend: `spectrum-core/project/refs.rs` + rename after a "Before updating references" checkpoint; `latex_rename_preserves_omissions_comments_and_spacing`, `folder_move_updates_incoming_and_outgoing_typst_and_markdown_paths`) |
| F16 | Search box filters file names | fe/editor/FileTree.tsx | 1c follow-up | built (deepseek f9-f16: Filter files… `files::filter_visible`; `filtering_finds_names_case_insensitively_and_keeps_their_folders`) |
| F17 | Search "In text": lines matching across the project, by file, first 100 | fe/editor/TextSearch.tsx, be/routes/projects.js (search) | 1c follow-up | built (11g-3: `workspace/text_search.rs` In text section under the Files tree, searched at a pause in the Files box's typing with the open files saved first, by file, first 100 then "Type more to narrow"; `project::search`; `the_count_says_when_more_match_and_previews_split_round_the_match`, snapshot `files-search-*`) |
| F18 | Search options Aa (case), ab (whole words), .* (regex); click opens the line with the match selected | fe/editor/textMatches.ts | 1c follow-up | built (11g-3: `workspace/text_search.rs` Aa/ab/.* switches (`toggle_search_switch`), click → `Jump::InLine` selects the match (`workspace/jump.rs`), core `LineMatch.preview_range`; spectrum-core search tests, snapshot `files-search-*`) |
| F19 | Quick Open `⌘P` to a file | fe/app/CommandPalette.tsx | 1c | built |
| F20 | Quick Open to an Outline heading by name; `>` there switches to commands | fe/app/CommandPalette.tsx | 2b | built (11g-1: Quick Open lists the Outline's headings after the files, a heading goes to its line; `>` finds a command, `spectrum-ui/src/palette.rs::with_commands`, `shell.rs::quick_open`) |
| F21 | Conflicted copies marked in the list with Compare, Use this copy, Delete copy | fe/editor/SyncBanners.tsx, be/routes/projects.js (conflict-copy) | 8b | built (8b: Copy tag in Files, the banner over the workspace with Compare, Delete copy (to the Bin) and Use this copy (checkpoint first)) |
| F22 | Hidden: `.spectrum`, `.git`, build files; non-UTF-8 names shown | be/services/projectService.js | 1a | built (also hides node_modules etc., decision 24) |
| F23 | File dots by kind (3.0.0 addition, decision 69) | — | 1c | superseded by N1's file-type line icons (1f) |
| F24 | Open a binary or image file shows a preview instead of text | fe/app/EditorPage.tsx | 4b (was 2c: needs the editor in the workspace) | built (4b: images are drawn, other non-text files get a card with their size, a `.pdf` opens in the PDF pane) |

## Editor

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| E1 | Text buffer, undo/redo grouped by pause and word | fe/editor/latexEditor.ts (CodeMirror) | 2a | built (core and view; in the workspace since 4b) |
| E2 | CRLF/CR files kept as they were on save | — | 2a | built (4b saves with the file's endings; tested with a CRLF file) |
| E3 | LaTeX highlighting | fe/latex/lang.ts | 2b | built (in the editor view; in the workspace since 4b) |
| E4 | Typst highlighting (fast on 20k-line files) | fe/editor/typstChunks.ts | 2b | built (in the editor view; in the workspace since 4b) |
| E5 | Markdown highlighting | fe/editor/languages.ts | 2b | built (in the editor view; in the workspace since 4b) |
| E6 | BibTeX highlighting | fe/editor/languages.ts | 2b | built (in the editor view; in the workspace since 4b) |
| E7 | Folding with gutter; Fold/Unfold `⌥⌘[ ]`, Fold all/Unfold all `⌃⌥[ ]` | fe/app/shortcuts.ts | 2b | built (gutter chevrons and the four shortcuts in the view; in the workspace since 4b) |
| E8 | Line numbers, active line, bracket matching | fe/editor/latexEditor.ts | 2c | built (line numbers, current line, the bracket pair at the cursor; in the workspace since 4b) |
| E9 | Long lines wrap under their own indent; formulas break between terms | fe/editor/latexEditor.ts | 2c | built (in the editor view; in the workspace since 4b) |
| E10 | Find and replace `⌘F`, find next/previous (`F3`/`⇧F3` on Windows) | fe/app/EditorPage.tsx (@codemirror/search) | 2d | built (bar in the editor view: case, whole word, regex, count, Replace, All) |
| E11 | Go to line `⌃G` | fe/app/shortcuts.ts | 2d | built (11g-1: ⌃G `editor::GoToLine` → `view/go_to_line.rs` bar, `42`, `42:7`, `+5`, `50%`; `codemirrors_forms`, `go_to_line_asks_then_lands_on_the_line_and_column`) |
| E12 | Multiple cursors: `⌘D` next match, `⇧⌘L` all matches, `⌥⌘↑/↓` cursor above/below | fe/app/shortcuts.ts | 2d | built (2e: ⌘D, ⇧⌘L, ⌥⌘↑/↓ as editor actions, bound from the shortcut table) |
| E13 | Alt-click adds a cursor, in every file | guide (TexLab) | 2d | built (Alt-click in the view; in the workspace since 4b) |
| E14 | Indent/unindent `⌘] ⌘[`, Tab on a selection indents, Tab alone indents at the cursor (4 spaces) | fe/editor/latexEditor.ts | 2d | built (Tab and Shift-Tab; 2e: `⌘] ⌘[` as IndentLines / OutdentLines) |
| E15 | Comment/uncomment `⌘/` (per language) | fe/app/shortcuts.ts | 2d | built (2e: `%` in LaTeX and BibTeX, `//` in Typst, `<!-- -->` around Markdown lines) |
| E16 | Move lines `⌥↑/↓`, duplicate `⇧⌥↑/↓`, delete lines `⇧⌘K` | fe/app/shortcuts.ts | 2d | built (2e) |
| E17 | Bold/italic/emphasis `⌘B ⌘I ⇧⌘E` wrap in `\textbf`/`\textit`/`\emph` (language-aware) | fe/app/shortcuts.ts | 2d | built (2e: 2.8's `wrapIn`, which wrapped in `\textbf` and kin in every language) |
| E18 | Go to matching bracket `⇧⌘\` | fe/app/shortcuts.ts | 2d | built (2e) |
| E19 | IME input (Cantonese, Pinyin, Japanese) | — | 2d | built (2d: `view/input.rs`, `pinyin_composes_then_commits_as_one_undo_step`, `a_composition_at_two_cursors`; a real IME is a Windows hand test) |
| E20 | Save `⌘S`; unsaved marks on tabs | fe/app/EditorPage.tsx | 4b (was 2c: needs the editor in the workspace) | built (4b; also saves 1.5 s after typing stops, as 2.8) |
| E21 | Unsaved changes flushed on quit; "Changes weren't saved" if not | tauri/src/main.rs (flush) | 10a | built (quit, the close button and leaving a project write every changed file first; a failed write stops it and says so) |
| E22 | File changed on disk reloads when clean; asks keep mine / use theirs / compare when dirty; the unused text kept in a checkpoint | fe/editor/heldFiles.ts, fe/app/EditorPage.tsx | 4b + 8 (was 2c + 8) | built (4b reload when clean; 11g-1: `workspace/disk_change.rs` sheet with Compare, Use theirs (undoable), Keep mine after a "… as changed on disk" checkpoint; the file isn't saved until answered; `keep_mine_names_its_checkpoint_as_2_8`) |
| E23 | File deleted on disk marked in its tab instead of re-created by a save | fe/editor/heldFiles.ts | 4b (was 2c: needs the editor in the workspace) | built (4b: the tab reads "deleted", the pause-and-save leaves it, Save asks before putting it back) |
| E24 | Editor font: system, 4 bundled (JetBrains Mono, Fira Code, IBM Plex Mono, Source Code Pro) or any installed by name; font size | fe/app/settings.ts | 2e | built (2e: system, the four bundled and a typed name, size; the Settings pane is 11a's) |
| E25 | Editor themes, light and dark chosen separately: Spectrum, GitHub, One, Solarized, Xcode, Tokyo Night, Catppuccin, Gruvbox, Nord, Dracula, Monokai, Rosé Pine, Ayu, Texifier-like, Overleaf-like | fe/editor/editorThemes.ts | 2e | built (2e: all 28 of 2.8's themes, picked per appearance from settings; the picker's pane is 11a's) |
| E26 | 2.8's Spectrum themes kept as Spectrum Light Classic/Dark; new Spectrum Light/Dark the default | REWRITE_V3_PLAN (fix) | 2e | built (2e) |
| E27 | Each theme colour changeable per mode (bg, fg, gutter, active line, selection, cursor, command, comment, bracket, maths, argument, environment) | fe/app/settings.ts (editorColours) | 2e | built (2e: `editorColours` per mode on top of the theme; the colour wells are 11a's) |
| E28 | Editing keys Standard / Vim / Emacs; `:w` saves in Vim | fe/editor/keymaps.ts | 2e | built (2e: Vim (modes, motions, operators, text objects, registers, `.`, search, `:w :s :N`) and Emacs keys as a layer over the editor's commands; mode pill) |
| E29 | Shortcuts customisable (see Settings S-SH) | fe/app/shortcuts.ts | 2e | built (2e: 2.8's table bound from `shortcuts` in settings; the recording pane is 11a's) |
| E30 | Errors and warnings of the last compile underlined at their place, hover for the message | fe/editor/compileMarks.ts | 3d / 5c | built (4b/3d underlines and dots; 5c hover, 11g-1 `language.rs::compile_sections`, `hovering_a_compile_underline_shows_its_message`) |
| E31 | Overfull/underfull boxes not underlined unless the setting is on | fe/app/settings.ts (underlineBoxWarnings) | 5c | built (4b filters bad boxes by the setting; 5c keeps it in the merged marks) |
| E32 | Right-click menu: Cut, Copy, Paste, Preview this figure, Add to-do here, Cite from Zotero…, Jyutping wraps, Format document, spelling fixes | fe/app/EditorPage.tsx | 4b (+ owners; was 2c) | built (4b Cut, Copy, Paste; 11g-1: Jyutping scope / `\xjyutping*` wraps, Preview this figure, Cite from Zotero…, Format document (Tinymist), Add to-do here, `workspace/view.rs::editor_menu`; spelling fixes come up on an underline (5b)) |
| E33 | Scope bars by nesting depth (3.0.0 plan addition) | plan | 2c | built (built in the view, click to jump; in the workspace since 4b) |
| E34 | Paste or drop an image into the editor saves it to `figures/` and opens Insert figure | fe/app/EditorPage.tsx | 2f Insert & floats | built (2f: image paste, copied image files and drops open Insert figure; the cursor goes where they land) |
| E35 | Large files stay fast (20k lines) | fe/editor/typstChunks.ts | 2c | built (measured in the view: 14 ms open, 1.4 ms keystroke, 0.3 ms scroll; in the workspace since 4b) |

### Smart editing, completion & snippets

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| C1 | Typing `\` lists commands that work at the cursor (maths vs text), with symbols | fe/editor/latexCommands.ts, fe/editor/latexContext.ts | 2d | built (11g-1: `completion/latex.rs::command_items` by maths/text mode with glyphs, `commands_by_mode_and_name`, `typing_a_command_lists_it_and_return_takes_it`) |
| C2 | `/` at the start of a word in text lists commands too | fe/editor/latexEditor.ts | 2d | built (11g-1: `latex.rs::typed_before` / `complete_with` `/` in prose, `a_slash_in_prose_lists_commands`) |
| C3 | Project's own `\newcommand` / `\DeclareMathOperator` in completion | fe/editor/latexEditor.ts | 2d | built (11g-1: `scan_tex` reads `\newcommand`, `\DeclareMathOperator`, `\DeclarePairedDelimiter`, `\def`; `the_projects_own_commands_and_packages`) |
| C4 | Commands with arguments insert with Tab fields (`\frac` numerator → denominator) | fe/editor/latexEditor.ts | 2d | built (11g-1: `snippet_body` Tab fields, `view/typing.rs::snippet_tab`; `commands_by_mode_and_name`, `a_snippet_expands_on_tab_and_tab_walks_its_fields`) |
| C5 | `\ref{` lists labels, `\cite{` BibTeX keys, `\usepackage{` packages, `\includegraphics{`/`\input{` project files | fe/editor/latexEditor.ts | 2d | built (11g-1: `latex.rs::arg_items` labels, keys, packages, classes, files; `labels_citations_and_files_in_braces`) |
| C6 | `\beg` + Tab fills shared prefix to `\begin{`; environments from loaded packages/classes and the project, marked with source; maths-only ones in maths | fe/editor/latexEnvs.ts | 2d | built (11g-1: `shared_start` + `complete_or_accept`, environments by source, maths-only in maths; `tab_fills_in_the_shared_start`, `environments_keep_the_indent_and_the_open_one_closes`) |
| C7 | Return after `\begin{…}` adds the matching `\end{…}` at the same indent | fe/editor/latexEditor.ts | 2d | built (11g-1: `typing.rs::close_environment` on Return, `typing/tests.rs`, `view/tests/smart.rs`) |
| C8 | `$` with a selection wraps it in maths; `(` brackets a selection | fe/editor/smartTyping.ts | 2d | built |
| C9 | `$`, `\(`, `\[`, `\left(` add closers; Backspace in an empty pair removes both (setting) | fe/editor/smartTyping.ts | 2d | built (setting read from `TypingSettings`; its Settings row is 11a's) |
| C10 | `''` gives two quotes; `'`/`"` not auto-paired in LaTeX/Markdown, `'` not in Typst | CHANGELOG 2.6.3 | 2d | built |
| C11 | Return after `\item` continues the list, on an empty item ends it; Typst lists too (setting) | fe/editor/smartTyping.ts | 2d | built (and Markdown lists, quotes and task items) |
| C12 | `\ref{notes:` completes labels of a linked `\externaldocument` | fe/editor/latexEditor.ts | 3d compile extras | built (3d `kept_aux_labels`; 11g-1: `completion::link_external_labels` from `scan_project`, `a_linked_documents_labels_come_with_its_prefix`) |
| C13 | Typst completion of the project's `#let` functions without Tinymist; `⌘`-click a quoted path opens it | fe/editor/latexEditor.ts | 2d | built (5c `typst_definitions` completion; 11g-1: `includes::typst_string_at` + `resolve_include` on ⌘/Ctrl-click, `the_quoted_string_under_a_click`) |
| C14 | Markdown/Typst citation completion `@key`, `[@key]`; Markdown `@` lists labels (`@fig:`) | fe/editor/latexEditor.ts | 2d | built (5c; 11g-1 test `markdown_offers_maths_commands_and_its_labels`, `typst_references_and_definitions`) |
| C15 | Citation with a page/pages/chapter/section locator, in LaTeX, Typst and Markdown | fe/editor/citationLocator.check.ts | 7b research & references UI | built (spectrum-references `format_citation`; locator on the Reference Helper card) |
| C16 | Built-in snippets for common environments | fe/editor/userSnippets.ts | 2d | built (2.8's five starters) |
| C17 | User snippets: name, trigger, file kinds, text with `${1:x}`, `${0}`; trigger + Tab or from Insert (+); synced with settings | fe/app/SnippetsPane.tsx, fe/editor/userSnippets.ts | 2d | built (2d snippets, 11a Settings › Snippets `settings/lists.rs::snippets_section`; `a_snippet_expands_on_tab_and_tab_walks_its_fields`, `loading_checks_each_snippet`) |
| C18 | Maths at the cursor drawn under it (LaTeX, Markdown) with the document's macros; note for unknown commands; Esc hides | fe/editor/mathPreview.ts, fe/editor/texMacros.ts | 2d → 3d (renderer) | built (3d/5c: `workspace/preview.rs::render_maths` with the document's preamble and macros via `maths_document`; `maths_is_wrapped_and_coloured`; fin-g: the bitmap trimmed to the maths with an even 7 px pad, `workspace/preview.rs::trim`, `a_preview_is_trimmed_to_its_content_with_an_even_pad`, and the popover clips and scales a wide one down and sits above the line when there is no room below, snapshot `fin-g` `maths-align-*`) |
| C19 | Preview this figure (`⌥⌘P` / `⇧⌥P`): tikzpicture/table/figure/equation or selection compiled alone with the preamble, confined, in a panel under the editor, recompiling a second after changes | fe/editor/figurePreview.ts, be/services/figurePreview.js | 3d compile extras | built (3d) |
| C20 | AI autocomplete `⌥/`, accept with Tab; abandons on typing/moving/Esc and re-asks on pause | fe/app/EditorPage.tsx (suggest) | 6b | built |
| C21 | Mermaid blocks in Markdown highlighted as diagrams | fe/editor/mermaidBlocks.ts | 2b | built (11g-1: `md_text.rs::mermaid_blocks` finds ```mermaid and ```{.mermaid} blocks as 2.8's `mermaidBlocks.ts`; each without a kept picture is drawn before a Markdown compile, a warning at its fence when Mermaid can't, `md_preview.rs::draw_mermaid`, `mermaid_blocks_are_found_by_their_info`, `a_compile_draws_the_mermaid_blocks_of_the_document_and_its_includes_once`) |

### Language servers

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| LS1 | TexLab 5.26 bundled, started per open project | be/services/texlabService.js | 5a/5c | built (`package_mac/plan.rs` puts TexLab 5.26 (engines.json) beside the app; `checks.rs::start_servers`; `engines_sit_beside_the_executable`, `files_go_to_their_server`) |
| LS2 | TexLab squiggles: undefined refs/cites, duplicate/unused labels, missing braces, wrong `\end`, `.bib` mistakes, with hover message | fe/editor/lsp/texlab.ts | 5c | built (underlines and their hover message; real TexLab checked by `tests/real_servers.rs`) |
| LS3 | Hover shows a citation's entry or what a `\ref` points to | fe/editor/lsp/texlab.ts | 5c | built (TexLab hover over \ref / \cite, with the underline's message) |
| LS4 | Go to definition `F12` / `⌘`-click on `\ref`, `\cite`, `\input` | fe/editor/lsp/texlab.ts | 5c | built (F12 and ⌘/Ctrl-click) |
| LS5 | Find references `⇧F12` in a panel under the editor | fe/editor/lsp/texlab.ts | 5c | built (5c + 11g-1: ⇧F12 asks TexLab or Tinymist, `workspace/usages.rs`, a list under the editor of file:line and the line, a row goes there, Done closes, a rename clears it; `keys_ask_for_definition_references_rename_and_fixes`, `each_place_takes_its_lines_text_and_each_file_is_read_once`, `a_found_reference_opens_its_file_at_its_line`, TexLab in `texlab_completion_hover_definition_and_rename`; snapshots `find-references-*`) |
| LS6 | Rename `F2` across the project incl. `.bib`, listing files and counts, Before rename checkpoint, rollback if a save fails | fe/editor/lsp/rename.ts | 5c | built (F2 sheet, every file incl. .bib, counts, put back if a write fails; 11g-1: a "Before rename of … to …" checkpoint first, `rename.rs::apply_rename`; `a_failed_write_puts_back_what_was_written`) |
| LS7 | Syntax check before compiling: lists missing braces / mismatched environments, asks, Cancel goes to the first | fe/app/EditorPage.tsx | 5c | built (spectrum-editor `syntax/problems.rs` + spectrum-app `workspace/syntax_check.rs`: the document and its `\input`s off the UI thread, sheet with each item going to its line, Cancel to the first, Compile anyway; tests `syntax::problems::tests`, writing_loop `the_syntax_check_lists_mistakes_and_goes_to_one`, snapshot `syntax-check-*`) |
| LS8 | TexLab completion on (3.0.0 change, decision 43) | — | 5c | built (TexLab items merged into Spectrum's own list) |
| LS9 | Tinymist 0.15.10 download (31 MB, SHA-256) from Settings › Engines › Typst | be/routes/engines.js | 3e engine downloads | built (11a Settings › Engines › Typst Tinymist Download/Remove → `downloads.rs::install`, SHA-256; `a_new_tinymist_drops_older_versions`, `a_tampered_download_installs_nothing`) |
| LS10 | Tinymist completion, hovers, definition, references, rename, errors as you type, linter warnings | fe/editor/lsp/tinymist.ts | 5c | built (5c + 11g-1: completion, hover, definition, rename, errors as you type through Tinymist; linter warnings on type (`tinymist_settings` lint, `spectrum-lsp/src/settings.rs`); find references through the same ⇧F12 list as LS5) |
| LS11 | Format document with typstyle `⇧⌥F` | fe/editor/lsp/tinymist.ts | 5c | built (⇧⌥F through Tinymist) |
| LS12 | Tinymist errors replace compile marks when the project is on its Typst version | fe/app/EditorPage.tsx | 5c | built (11g-1: `marks.rs::Owner`, `compile.rs::marks_owner`: on Tinymist's Typst its marks replace the compile's, else its own never show; `marks_follow_edits_and_give_one_dot_a_line`) |
| LS13 | Projects whose root has `[ ] ^ \|` skip TexLab (decision 44) | be/services/texlabService.js | 5a | built |
| LS14 | Crash restart with backoff, documents reopened | — | 5a | built (`spectrum-lsp/src/server.rs` doubling delays, 3 tries, documents reopened; `opens_syncs_and_reopens_after_a_crash`, `gives_up_after_three_restarts_with_doubling_delays`) |

## Insert (Insert menu, figures, tables, Jyutping)

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| I1 | Insert (+) LaTeX: Section, Subsection, Subsubsection, Itemize, Enumerate, Equation, Algorithm, Code listing, Citation, Reference, Label, Footnote, Comment, Link | fe/app/EditorPage.tsx | 2f Insert & floats | built (2f; also adds the packages Algorithm, Code listing and Link need) |
| I2 | Insert (+) Typst/Markdown: Heading, List, Block maths, Code block, Strong, Emphasis, Maths, Footnote, Comment, Reference | fe/app/EditorPage.tsx | 2f | built (2f) |
| I3 | Insert (+) also holds Figure…, Table…, Draw a diagram…, Jyutping…, user snippets | fe/app/EditorPage.tsx | 2f | built (2f: Figure…, Table…, user snippets; 9b: Draw a diagram…; 11g-3: Jyutping… opens the Jyutping sheet, `workspace/inserting.rs`) |
| I4 | Floats panel opens at the figure or table card | fe/editor/tools/FloatsTab.tsx | 2f | built (2f: one panel over the workspace, at Figure or Table) |
| I5 | Insert figure: drop, paste or choose an image, saved in `figures/` without overwriting, caption, label, width | fe/editor/tools/FloatsTab.tsx | 2f | built (2f) |
| I6 | HEIC, WebP, SVG converted for pdfLaTeX | fe/editor/floats.ts | 2f | built (2f: HEIC through macOS sips; on Windows HEIC is refused with a message, as WebView2 could not read it either) |
| I7 | Project figures shown as tiles to pick | fe/editor/tools/FloatsTab.tsx | 2f | built (2f: tiles with thumbnails, composer diagrams too) |
| I8 | Several images: side by side or grid of 2–4 columns, sub-figures (a)(b), separate figures, one caption; line up along tops; reorder | fe/editor/tools/FloatsTab.tsx | 2f | built (2f: reorder = click out and back in) |
| I9 | Size by width/height/scale, fit in box, crop edges | fe/editor/tools/FloatsTab.tsx | 2f | built (2f) |
| I10 | Alt text field (needed for Typst PDF/UA-1) | fe/editor/tools/FloatsTab.tsx | 2f | built (2f) |
| I11 | Placement letters H h t b p ! (H default), Span both columns (`figure*`) | fe/editor/floats.ts | 2f | built (2f) |
| I12 | Typst placement (In the text, Top, Bottom, Top or bottom), `scope: "parent"` | fe/editor/floats.ts | 2f | built (2f) |
| I13 | Insert table grid with header row; paste cells from Numbers/Excel/CSV; Paste CSV | fe/editor/tools/FloatsTab.tsx, fe/editor/tableRows.ts | 2f | built (2f: tab-separated rows pasted into a cell, Paste CSV / Excel) |
| I14 | Table environments tabular, tabularx, xltabular (breaks across pages, repeats header) | fe/editor/floats.ts | 2f | built (2f) |
| I15 | Line presets Booktabs, Grid (double line under header), Minimal, None; click between rows/columns to toggle a line; "changed from preset" note | fe/editor/tools/FloatsTab.tsx | 2f | built (2f; no "changed from preset" note) |
| I16 | Lines at row/column buttons from the keyboard | fe/editor/tools/FloatsTab.tsx | 2f | built (2f + 11g-1: Line above/below/before/after for the current cell in the Table tool, `insert/table.rs::flip_at`; `merges_short_rules_and_clicked_lines`) |
| I17 | Merge cells (`\multicolumn`, `\multirow`, Typst spans); short rule `\cmidrule`/`\cline` | fe/editor/floats.ts | 2f | built (2f) |
| I18 | Column alignment Left, Centre, Right, Fill (X); numbers lined up on the decimal point (siunitx S) | fe/editor/floats.ts | 2f | built (2f) |
| I19 | Line breaks in cells (makecell), notes under the table (threeparttable), escape special characters | fe/editor/floats.ts | 2f | built (2f) |
| I20 | Typst `#table` with `table.hline/vline`; Markdown pipe table (no merges) | fe/editor/floats.ts | 2f | built (2f) |
| I21 | Needed packages (graphicx, float, booktabs, tabularx, …) added before `\begin{document}` | fe/editor/preamble.ts | 2f | built (2f: the main file and what its preamble `\input`s are checked; one undo step) |
| I22 | Source folded away and editable; Copy the source | fe/editor/tools/FloatsTab.tsx | 2f | built (2f) |
| I23 | "What these options mean" explanations | fe/editor/tools/FloatsTab.tsx | 2f | built (2f) |
| I24 | Insert a composer diagram as a figure (`\includestandalone`, Typst `#figure(include …)`, PDF/PNG for others) | fe/editor/tools/FloatsTab.tsx | 2f + 9b | built (9b `ComposerEvent::Insert` → `workspace/composer.rs::on_composer_event` → Figure tab; `diagrams_go_in_as_themselves_alone_and_as_pictures_in_a_set`, `typst_diagrams`) |
| I25 | Jyutping sheet: Off / Apply when compiling / In the .tex file | fe/app/JyutpingSheet.tsx | 9a | built (11g-3: `jyutping_sheet.rs` + `jyutping_sheet/view.rs` Off / Apply when compiling / In the .tex file, saved to the project settings; toolbar 粵 and Insert › Jyutping… → `workspace/jyutping.rs` `open_jyutping`; `the_preview_uses_lualatex_only_when_the_project_does`, snapshot `jyutping-*`) |
| I26 | Apply when compiling reads each paragraph whole (行 hong4 vs haang4); verbatim/code left alone | be/services/jyutpingService.js | 9a + 3d | built (9a: auto-mode copy and compile wiring; tests need XeLaTeX) |
| I27 | In the .tex file: Add to preamble, wrap selection in `jyutpingscope` or `\xjyutping*{}`, insert scope at cursor | fe/app/JyutpingSheet.tsx | 9a | built (11g-3: `workspace/jyutping.rs` Add to / Update / Remove from preamble through the editor (else the file), Wrap selection in scope / `\xjyutping*{}`, Insert scope at cursor; `jyutping_sheet_adds_the_package_and_wraps_the_selection` in tests/writing_loop.rs) |
| I28 | Every xjyutping option (size, position, cell width, colours, fancy tones, lazy sounds, script, line breaks, alignment) with a live sample preview, saved with the project | fe/app/JyutpingSheet.tsx, be/routes/jyutping.js | 9a | built (11g-3: `jyutping_sheet.rs` every option with its field (`each_text_option_has_its_field`), live sample compiled at a pause and drawn by `draw_pdf_page`, saved with the project; snapshot `jyutping-*`) |
| I29 | Chinese support added (xeCJK or luatexja-fontspec) with the chosen font; changing font/engine edits existing lines | be/services/jyutpingService.js | 9a | built (9a: spectrum-convert jyutping/preamble.rs; the sheet that drives it is I25) |
| I30 | Six bundled Chinese fonts (Noto Serif/Sans TC/SC, LXGW WenKai TC/SC) or any installed font | be/data/fonts.json | 9a + 3d | built (11g-3: the sheet's Chinese font menu lists the bundled fonts found in the app's `fonts/cjk` (`bundled_fonts`) and Other font installed on this computer…; snapshot `jyutping-*`) |
| I31 | Auto/pdfLaTeX switches to XeLaTeX while Jyutping is on, logged | be/services/compileService.js | 3d | built (3d) |
| I32 | Completion lists xjyutping commands; right-click wraps | fe/app/EditorPage.tsx | 9a | built (`latex.json` lists xjyutping's commands and `jyutpingscope` once the package is loaded, as 2.8; right-click wrap `jyutping_wrap_selection`; test `xjyutping_commands_once_the_package_is_loaded`) |

## Compile & engines

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| CE1 | Compile `⌘↩` builds the main file | be/services/compileService.js | 3a + 4b | built (4b: button, `⌘↩`, palette) |
| CE2 | Compile the open document `⇧⌘↩`; menu lists other documents to compile once | fe/app/EditorPage.tsx | 3d | built (3d) |
| CE3 | Compile becomes Stop while running; Stop compilation keeps the last PDF | be/routes/compile.js | 3a + 3d | built (`workspace/view.rs` Compile reads Stop while compiling → `stop_compile`; the last PDF kept; `a_newer_compile_cancels_the_running_one`, `cancel_kills_the_whole_process_group`) |
| CE4 | Engines pdfLaTeX, XeLaTeX, LuaLaTeX, Latexmk (`-norc`), Tectonic, Auto | be/services/compileService.js | 3a | built (`runner/command.rs::build_args` (`-norc`), engine in Compile's menu and Settings; `latexmk_flags_match_2_8`, `*_compiles_a_full_document`) |
| CE5 | Auto picks from `% !TEX program` and packages, falls back to Tectonic | be/services/compileService.js | 3a | built (`runner/latex.rs::auto_candidates`, `command.rs::auto_order`; `auto_prefers_the_magic_comment_then_unicode`, `auto_picks_an_installed_engine`) |
| CE6 | Built-in Tectonic 0.17 downloads bundle and packages on first use; offline compile says so | be/services/engineService.js | 3a | built (`engines.rs::tectonic` 0.17, offline `TECTONIC_DOWNLOAD_ERROR`, `warm_up_tectonic`; `tectonic_compiles_a_full_document`) |
| CE7 | Built-in Typst 0.15.1; projects pin a version; older versions installed/removed in Settings | be/services/typstService.js | 3a + 3e | built (`runner/typst.rs::setup` pin, Compile menu Typst version, Settings › Engines › Typst; `a_typst_version_downloads_verifies_and_installs_then_removes`) |
| CE8 | Markdown via pandoc to LaTeX or Typst (PDF engine per project) | be/services/markdownService.js | 3a | built (`runner/markdown.rs::compile`, PDF engine per project; `markdown_compiles_through_pandoc_and_latex`, `markdown_compiles_through_pandoc_and_typst`) |
| CE9 | Compiler (this project) saved in `.spectrum/settings.json`; Use the default; Use for all projects | fe/app/EditorPage.tsx | 3d | built (3d) |
| CE10 | Auto compile Off or after 1–10 s pause; newer auto compile replaces a stale one | fe/app/EditorPage.tsx | 3d | built (3d) |
| CE11 | Typst Auto compile As you type (0.3 s) | fe/app/EditorPage.tsx | 3d | built (3d) |
| CE12 | Bibliography tool Auto/BibTeX/Biber; `% !BIB program` | be/services/compileService.js | 3a | built (`runner/latex/bibliography.rs::run` with `% !BIB program`, Compile menu and Settings; `biber_is_skipped_while_nothing_it_reads_changes`) |
| CE13 | Fast draft mode (one pass, images as boxes) | be/services/compileService.js | 3a + 3d | built (`command.rs::build_args` draft, Compile menu and Settings; `pdflatex_flags_match_2_8`) |
| CE14 | Compile error handling: Try despite errors / Stop on first error | fe/app/settings.ts | 3a + 3d | built (`-halt-on-error` and `carry_on`, Settings row; `pdflatex_flags_match_2_8`, `every_2_8_setting_has_a_row`) |
| CE15 | `% !TEX root` in a chapter compiles the document it names | be/services/compileService.js | 3a | built (`runner/files.rs::main_file`; `main_file_checks_and_tex_root`, `a_chapter_compiles_its_tex_root`) |
| CE16 | makeindex and makeglossaries when needed | be/services/compileService.js | 3a | built (`bibliography.rs::run_indexers` makeindex / makeglossaries; `glossary_settings_a_shell_would_run_stop_makeglossaries`) |
| CE17 | Extra passes only when the log asks or read-back files changed | be/services/compileService.js | 3a | built (`latex.rs::asks_rerun` and the kept-files check; `rerun_ignores_rerunfilecheck_s_banner`, `an_unchanged_document_is_done_in_one_pass_the_second_time`) |
| CE18 | Build files (.aux, .bbl, .toc) kept per document per compiler; unchanged doc in one pass; damaged .aux cleared and retried | be/services/compileService.js | 3d compile extras | built (3d) |
| CE19 | Biber skipped when citations and .bib are unchanged | be/services/compileService.js | 3d | built (3d) |
| CE20 | Latexmk in a kept folder of its own, back to the last good build after error/Stop | be/services/compileService.js | 3d | built (3d) |
| CE21 | Precompile the preamble (pdfLaTeX format, checked to give the same pages, remade when the preamble changes) | be/services/preambleFormat.js | 3d | built (3d) |
| CE22 | Only the open chapter (`\includeonly`) with Whole document to go back | fe/app/EditorPage.tsx | 3d | built (3d) |
| CE23 | `\externaldocument` (xr-hyper): linked document compiled first when stale | be/services/compileService.js | 3d | built (3d) |
| CE24 | `% !TEX recipe = …` with `%DOC%`, `%OUTDIR%`, `%DIR%`; `% !TEX options`; untrusted runs only TeX programs | be/services/buildRecipe.js | 3d | built (3d) |
| CE25 | Recompile from scratch (clears kept files) and Recompile all (linked documents first) | fe/app/EditorPage.tsx | 3d | built (3d) |
| CE26 | Compile with page colour (PDF gets the preview's light page colour; document's own colour wins) | fe/app/EditorPage.tsx | 3d | built (3d, in the compile menu) |
| CE27 | macOS sandbox for every LaTeX compile program incl. Markdown and composer compiles; restricted shell escape stays on | be/services/compileSandbox.js | 3b | built (`latex.rs::confine` for every build incl. Markdown and composer; `an_untrusted_compile_is_confined_and_a_trusted_one_is_not`, `profile_denies_secrets_and_allows_the_build`) |
| CE28 | Blocked actions explained in Logs | be/services/compileSandbox.js | 3b | built (`blocked.rs::blocked_notes` into Logs; `sandbox_refusals_shell_escape_and_unwritten_files`) |
| CE29 | Trust this project (asks first; full shell escape, no sandbox; kept on this computer, not in the project; copies need trust again) | be/services/trustService.js | 3b + 3d | built (`compile_settings.rs::toggle_trust` asks first; `trust.rs` in the data folder; `trust_follows_the_folder_not_a_copy_or_a_replacement`) |
| CE30 | Windows: Trust only turns on shell escape; matched by folder creation time | be/services/trustService.js | 3b | built (`trust.rs::folder_mark` by creation time; off macOS trust only turns on shell escape; `trust_follows_the_folder_not_a_copy_or_a_replacement`) |
| CE31 | Confined Tectonic reaches the network through Spectrum's proxy gate | be/services/networkProxy.js | 3d | built (3d + 11g-1: behind the user's proxy a confined Tectonic reaches only Spectrum's gate, opened once by the app for `TECTONIC_HOSTS` through the proxy, `workspace/compile.rs::tectonic_gate`, `sandbox.rs::set_tectonic_gate`; `behind_a_proxy_tectonic_reaches_only_the_gate`, `a_confined_tectonic_goes_through_the_gate`; macOS only, as 2.8) |
| CE32 | Tectonic warm-up | be/services/tectonicWarmUp.js | 3d | built (3d) |
| CE33 | Biber for Tectonic: downloaded on need; notice over the PDF with one-click download and recompile when offline | fe/editor/BiberNotice.tsx, be/routes/engines.js | 3e | built (3e + 11g-1: Biber fetched on need, `runner/latex/biber_fetch.rs`, `biber_on_need.rs`; when it couldn't be, `workspace/logs.rs::biber_card` shows in Logs and over the PDF with Download Biber and compile) |
| CE34 | Live output while compiling: engine output in the PDF's place, with a status line (file downloading/reading, counts); per engine setting | fe/editor/LiveCompile.tsx | 3d | built (3d) |
| CE35 | Open Logs when a compile fails (setting) | fe/app/settings.ts | 3d | built (`compile.rs::compiled` opens Logs on a failure when the setting asks; Settings › Engines row; `every_2_8_setting_has_a_row`) |
| CE36 | Checkpoint after a successful compile | be/services/versionService.js | 8 | built (11g-3: `checkpoint_after_compile` when `checkpointOnCompile`, not at As you type's pauses; `workspace/compile.rs`) |
| CE37 | MiKTeX installs missing packages without asking (hidden window) | be/services/compileService.js | 3a | built (`latex.rs::is_miktex` `--enable-installer` for passes, BibTeX and the preamble format; Windows hand test) |
| CE38 | TeX folder for a second TeX installation, searched before PATH | fe/app/settings.ts (texFolder) | 3a + 11a | built (3a + 11a: Settings row and with_tex_folder in the runner) |
| CE39 | Login-shell PATH plus texbin/Homebrew/MiKTeX found | tauri/src/main.rs | 3a | built (`engines/search_path.rs`; `unix_path_keeps_login_order_and_adds_tool_folders_once`, `windows_path_adds_miktex_and_newest_texlive_that_exist`) |
| CE40 | Windows: Biber finds `.bib` in folders the code page can't spell (大學) | be/services/compileService.js | 3a | built (`bibliography.rs::bib_copies`; `bib_files_are_copied_only_for_non_ascii_folders`) |
| CE41 | Markdown CJK text in Noto Serif SC/TC unless front matter names a font; XeLaTeX for it; Korean warning | be/services/markdownService.js | 3d | built (3d) |
| CE42 | Markdown citations APA 7 unless `csl:`; pandoc-crossref `@fig:` numbers | be/services/markdownService.js | 3a | built (11g-1: 2.8's `apa.csl` and `crossref.lua` written to the data folder by `Toolchain::with_pandoc_data`, used unless `csl:`; `pandoc_data_is_written_once_and_used`) |
| CE43 | Markdown `include:` front matter to split files; Logs names the file of each error | be/services/markdownService.js | 3a + 3d | built (`markdown.rs` includes, `runner/markdown/trace.rs`; `an_included_part_is_named`, `a_latex_error_and_a_missing_citation_come_back_at_their_md_lines`) |
| CE44 | Markdown errors mapped back to `.md` lines | be/services/markdownService.js | 3d | built (3d) |
| CE45 | Markdown `slides: true` makes Beamer slides | be/services/markdownService.js | 3a | built (`markdown.rs::is_slides` → Beamer; `front_matter_fields`) |
| CE46 | Mermaid blocks in Markdown drawn in the PDF and Word; caption makes a numbered figure | be/routes/markdown.js (mermaid) | 3d | built (11g-1: a Markdown compile draws the document's and its includes' Mermaid blocks first, `workspace/compile.rs::draw_markdown_mermaid` over `spectrum_diagram::studios::graphs::mermaid::draw_png`; pandoc's crossref filter puts in the kept picture with its numbered caption; the Word half went with Export to Word, removed 29 Nov) |
| CE47 | Typst watch mode | be/services/typstService.js | 3d | built (3d) |
| CE48 | Typst export: PDF/A-2b, PDF/UA-1, PNG and SVG (zipped per page), HTML (experimental) | be/services/typstService.js | 3d | built (3d) |
| CE49 | Failed Typst export lists each place in Logs and marks the editor | fe/app/EditorPage.tsx | 3d | built (3d) |
| CE50 | Older pinned Typst handled (fletcher version, PDF include from 0.14) | be/services/typstService.js | 3a + 9b | built (11g-1: a Typst pinned before 0.14 refuses a diagram's PDF with why, `insert/figure.rs::pdf_refused`; 9e: the fletcher import follows the project's pinned Typst, `fletcher_for`, passed in by `workspace/composer.rs` ComposerOptions.typst_version, `the_projects_typst_version_picks_the_fletcher_import`) |
| CE51 | Compile writes only the PDF into the project; SyncTeX and kept files in the data folder | be/services/compileService.js | 3a | built (only the PDF is copied into the project; SyncTeX and build files in the cache; `a_scratch_build_keeps_nothing_and_leaves_no_pdf_beside_the_source`) |
| CE52 | Pre-2.1 projects: diagrams/images moved on first compile | be/services/compileService.js | 1d | built (11g-3: `migrate_before_compile` before each compile unless the document is under figures/ or diagrams/, then the 2.8 notice; `the_layout_move_skips_a_figure_compiled_on_its_own`, core `migrates_composer_sources_previews_and_images_after_checkpoint`) |
| CE53 | xjyutping folder setting overrides Spectrum's copy | fe/app/settings.ts | 3d | built (3d; its field: 11a) |

### Engine downloads & system check

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| EN1 | Engines manifest with pinned versions and SHA-256 | be/data/engines.json | 3a | built (decision 61) |
| EN2 | Install/remove Typst versions; default version setting | be/routes/engines.js | 3e engine downloads | built (11a install/remove and default; 11g-1: the kept Typst watches stop before a Typst install or remove, when a project closes and at quit, `settings/engines.rs::engine_job`) |
| EN3 | Download/remove Tinymist | be/routes/engines.js | 3e | built (11a Download/Remove; 11g-1: open projects' Tinymist is shut down first and started again after, `engine_job`, `quit::each_workspace`) |
| EN4 | Download pandoc 3.12.1 on request | be/routes/engines.js | 3e | built (Settings › Engines › Pandoc `pandoc_section`, 3.14 per decision 134; `pandoc_comes_out_of_a_zip_s_bin_folder`) |
| EN5 | Download/remove Biber for Tectonic | be/routes/engines.js | 3e | built (11g-1: Settings › Engines › LaTeX "Biber for Tectonic" Download / Remove (asks first), `settings/engines.rs::biber_section`; download on need `a_missing_biber_is_downloaded_before_the_compile`) |
| EN6 | System check: which TeX tools are found, broken or missing, with install hints; Check again | fe/app/SettingsSheet.tsx, be/routes/system.js | 3e | built (Settings › System `tools_section`/`check_tools` with Check again, `SystemChecker::check`; `the_check_runs_what_it_finds_and_remembers_what_worked`) |
| EN7 | Python and `ddgs` found, which Python DDGS uses | be/services/python.js | 3e | built (`system_check.rs::python_check` path and pip hint in Settings › System; `python_hints_as_2_8_gave_them`) |
| EN8 | App data and default projects folder paths shown | fe/app/SettingsSheet.tsx | 11a Settings window | built (11a: System & Network › Folders, with Show) |

## PDF

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| PDF1 | PDF preview fits the page width by default | fe/editor/PdfPreview.tsx | 4a | built (PdfPanel; wired into the workspace in 4b) |
| PDF2 | Zoom: pinch, `⌘`+wheel, `⌘=`/`⌘−`; fit width `⌘0`, fit page `⌘9` | fe/editor/PdfPreview.tsx | 4a | built (`spectrum_pdf::bind_keys`; 2.8's menu of fixed sizes became −/+ and a Fit width/Fit page switch) |
| PDF3 | Page colours: White/Cream/Sepia/Grey in light, Dark/Black/Dimmed/White in dark | fe/editor/PdfPreview.tsx | 4a | built (`PageColour`, 2.8's CSS filters exactly; the ··· menu to pick one is 4b's) |
| PDF4 | Two-page view | fe/app/EditorPage.tsx | 4c PDF extras | built (4c: ··· menu; pages in pairs, fit modes fit two across) |
| PDF5 | Sticky notes on the PDF ("Add a note here"), saved in `.spectrum/notes` | fe/app/EditorPage.tsx, be/routes/notes.js | 11c to-dos & PDF notes | built (11c: pins on the pages, the PDF sidebar's Notes tab, × with Undo, Clear all asks) |
| PDF6 | Links work: contents, `\ref`, `\eqref`, `\cite` jump; web links open the browser; links into a linked document open its PDF | fe/editor/PdfPreview.tsx | 4c (was 4b) | partial (4c: contents, `\ref`, `\eqref`, `\cite` jump, web links open the browser; a link into another document opens the first `\externaldocument`'s PDF, as pdfium-render 0.9.6 doesn't expose a remote action's file path (upstream)) |
| PDF7 | Double-click PDF → source line (SyncTeX for LaTeX; word matching for Typst/Markdown; Tinymist exact on its version) | fe/editor/synctex.ts, be/services/synctex.js | 3c + 4b | partial (4b: SyncTeX for LaTeX, word matching for Typst/Markdown and when SyncTeX has no answer; Tinymist's exact place missing — it answers over its preview WebSocket (`doStartPreview`'s data plane, `src-point` / `panelScrollTo`) and `window/showDocument`, and no WebSocket client is in Cargo.lock; needs that crate added (user's call) and `window/showDocument` in spectrum-lsp, 4c / 11g-1) |
| PDF8 | Double-click source → PDF scrolls there | fe/editor/synctex.ts | 3c + 4b | built (4b: double-click or `⌘`-click; Typst/Markdown by the line's words) |
| PDF9 | Jump highlight fades; colour and duration settings; double-click jumping can be turned off | fe/app/settings.ts (sync*) | 4b | built (4b + 11g-1: the PDF pulse and the landed source line both hold for the setting's seconds in its colour and fade, `EditorView::flash_line`, `a_flashed_line_holds_then_fades`; the switch is honoured; Settings rows in 11a) |
| PDF10 | Document outline sidebar: Contents (PDF bookmarks, current marked, or source headings) and Pages (thumbnails, current outlined) | fe/editor/PdfSidebar.tsx | 4c | built (4c: Contents with the section being read marked, the Outline's headings for a PDF without bookmarks; Pages with thumbnails drawn near the view, current outlined) |
| PDF11 | Find in PDF `⌘F` with previous/next and all matches highlighted (slim bar) | fe/editor/PdfFindBar.tsx, fe/editor/pdfFind.ts | 4c (was 4b) | built (4c: slim bar over the pages, every match marked, Enter / Shift+Enter, Escape; matches across line breaks) |
| PDF12 | Editable page number; Page Up/Down, Home, End | fe/editor/PdfPreview.tsx | 4c (was 4b) | built (4c: page box in the bar; Page Up/Down by a row in two-page view, Home, End) |
| PDF13 | Each document's PDF opens at the page it was left at | fe/app/EditorPage.tsx | 4c | built (4c: each document's page in `<cache>/view.json`, newest 200) |
| PDF14 | Presentation mode: full screen, one page, arrows and Escape | fe/editor/PdfPresentation.tsx | 4c | built (4c: full-screen window of its own; arrows, Space, Enter, Page Up/Down, Home/End, a click; Escape back at the page reached) |
| PDF15 | PDF follows the open file (setting, on): another document's source or a `% !TEX root` chapter shows its PDF; Compile builds what shows | fe/app/EditorPage.tsx | 4c (was 4b) | built (4c: setting honoured; `% !TEX root` chapters; subfiles/standalone leave it; Compile builds what shows) |
| PDF16 | Page bar names the showing PDF and switches between documents' PDFs | fe/app/EditorPage.tsx | 4c (was 4b) | built (4c: the bar names the PDF and switches between the documents' PDFs when there are two or more) |
| PDF17 | Download the PDF (Finder-style "Thesis v1.2 2.pdf" naming) | fe/app/EditorPage.tsx, tauri/src/main.rs (download_path) | 4c | built (4c: into Downloads, Finder-style numbering, revealed; main under the project's name) |
| PDF18 | Export to Word (.docx) | be/routes/projects.js (export/docx) | 11b import, export & transfer | removed (user, 29 Nov) |
| PDF19 | Send page to agent (right-click), with the source line of the spot | fe/editor/agent/handoff.ts | 6e agent workspace UI | built (6e: page menu Send page to agent, the page as a picture, SyncTeX spot with source lines) |
| PDF20 | Add to-do here on a PDF page | fe/app/EditorPage.tsx | 11c | built (11c: the page's right-click menu) |
| PDF21 | Live (Typst): Tinymist's preview as you type; says why when it can't show, Back to the PDF | fe/editor/liveFrame.ts, be/routes/tinymist.js | 4c | built (4c: Tinymist lays out the unsaved text 300 ms after each edit into the PDF pane; the bar says why when it can't, Back to the PDF) |
| PDF22 | Markdown live preview (eye): maths, Mermaid, numbered refs, pictures; follows scroll; double-click goes to the line | fe/editor/MarkdownPreview.tsx, fe/editor/previewText.ts | 4c | built (4c + 11g-1: display and inline maths drawn by the bundled Typst (inline as pictures in the sentence, `assistant/markdown.rs::with_maths`, `inline_formulas_are_found_in_paragraphs_lists_and_quotes`), numbered references, pictures, follows scroll, double-click to the line; a Mermaid block is drawn by 9e's Mermaid CLI renderer into the kept picture, or says why it can't (`md_preview.rs::draw_mermaid_block`); snapshots `pdf-extras-md-*`, `pdf-extras-mermaid-*`) |
| PDF25 | Select text in the PDF by dragging (double-click a word only when it doesn't jump to source; triple-click a line), Copy with ⌘C/Ctrl+C and the right-click menu, Select all on a page | fe/editor/PdfPreview.tsx (pdf.js text layer) | 11c (gap found 30 Nov; Blueprint 4 DoD p4-2) | built (11c: drag, triple-click a line, Option/Alt-double-click a word, ⌘C/Ctrl+C, right-click Copy and Select all on this page) |
| PDF23 | Chapter-only compile named in the PDF pane | fe/app/EditorPage.tsx | 3d | built (3d) |
| PDF24 | 100-page TikZ PDF within memory budget; tile cache | — | 4a | built (peak 127.6 MB of 128; `tests/perf.rs`) |

## Diagnostics & logs

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| D1 | Log parsed: errors first, warnings, file and line, for pdfLaTeX/XeLaTeX/LuaLaTeX/Latexmk/Tectonic | fe/editor/compileLog.ts, be/services/compileLog.js | 3c | built (4b: underlines, gutter dots and the Logs list) |
| D2 | Typst diagnostics parsed | be/services/typstService.js | 3c | built (4b: underlines, gutter dots and the Logs list) |
| D3 | Tools › Logs: Warnings and errors list, rows jump to the line; Full log | fe/editor/tools/LogsTab.tsx | 3d | built (3d; Fix with AI: 6) |
| D4 | Tools opens on Logs when the last compile had errors | fe/app/EditorPage.tsx | 3d | built (3d) |
| D5 | Fix with AI on a log error: fix compiled on a copy first, "Builds." / "Still fails at"; opens Settings › Models without a model | fe/editor/tools/LogsTab.tsx | 6b | built (6b: Fix with AI in the Assistant after an applied change fails; 11g-2: Fix with AI on each Logs error or warning and Fix all with AI, 2.8's words, a task for the Spectrum agent, which compiles its fix on its copy before offering it, `workspace/logs.rs` `fix_prompt`, test `fix_with_ai_reads_as_2_8s`) |
| D6 | Status line of the compile (compileStatus) | fe/editor/compileStatus.ts | 3d | built (3d) |
| D7 | Diagnostic details / Copy diagnostics in Settings | fe/app/SettingsSheet.tsx | 11a | built (11a: System & Network › About › Copy diagnostics) |

## Spelling & grammar

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| SG1 | Spelling as you type in `.tex`, `.typ`, `.md`, `.txt`, red underline (setting) | fe/editor/spellcheck.ts | 5c | built (`.txt` too; own words left out) |
| SG2 | Hunspell 1.7.6 with SCOWL en_AU-large + AussieDic + en_US-recognition chain | be/services/spellService.js | 5b | built (vendored Hunspell 1.7.6, `spelling.rs::EnglishSpeller::open` en_AU + AussieDic chain, bundled `Resources/dictionaries`; `australian_english_by_its_chain`, `resources_are_where_the_app_looks`) |
| SG3 | US, British, Canadian, Indian English dictionaries | be/services/spellService.js | 5b | built (`EnglishSpeller::open` en_US, en_GB/en_IN, en_CA; `each_bundled_english_and_the_supplement_in_all`) |
| SG4 | Right-click: suggestions, Add to dictionary, Add to project dictionary, Ignore | fe/app/EditorPage.tsx | 5c | built (right-click or ⌘. / Ctrl+.: suggestions, Add to dictionary, Add to project dictionary, Ignore this rule) |
| SG5 | Project dictionary in `.spectrum`; main dictionary editable in Settings | be/routes/language.js | 5c + 5d | built (5c: `.spectrum/dictionary.txt` and `DATA_DIR/dictionary.txt`; 11a: Settings › Your dictionary) |
| SG6 | Languages list (AU English default); per-project list that travels | fe/app/settings.ts (languages) | 5d languages & grammar panel | built (yours in settings, a project's own in `.spectrum/settings.json` `language.languages`; Settings You / This project) |
| SG7 | Language per paragraph from markup (babel, polyglossia, Typst `text(lang:)`, Markdown `lang`, Pandoc spans) then script, then dictionaries vote | be/services/grammarService.js | 5d | built (`spectrum_checkers::detect`, 2.8's markup.js order; spelling and grammar per paragraph) |
| SG8 | Dictionary catalogue (wooorm, LibreOffice) downloaded on request with SHA-256 and self-test | be/data/languages.json | 5d | built (90 languages, `assets/languages.json` pins; SHA-256, encoding, self-test; cancellable) |
| SG9 | Traditional Chinese: stray Simplified-only characters underlined with Traditional suggestions (OpenCC) | be/data/opencc | 5d | built (OpenCC stray Simplified, rule `Spelling:zh-TW`, Traditional suggestions) |
| SG10 | Prose masking for LaTeX, Typst, Markdown | be/services/grammarService.js | 5b | built (`spectrum-checkers/src/masking.rs` LaTeX, Typst, Markdown; `keeps_prose_and_drops_markup` and siblings) |
| SG11 | Check grammar `⇧⌘;`: panel in the PDF's place, issues underlined and listed with sentence, one-click fix, Ignore, Ignore rule (project) | fe/editor/GrammarPanel.tsx | 5d | built (⇧⌘; / toolbar / palette; underlined, listed with the sentence, fix pills, Ignore, Ignore rule) |
| SG12 | Harper 3.x for English in the chosen dialect | be/services/grammarService.js | 5b | built (`spectrum-checkers/src/harper.rs` harper-core 3.2 per dialect; `each_dialect_and_the_serial_comma_in_each`) |
| SG13 | LanguageTool 6.8 download (~310 MB, jars + Temurin, SHA-256), run locally only while checking; cancellable | be/services/languageToolService.js | 5d | built (LanguageTool 6.8 + Temurin pins, SHA-256, progress, Cancel; local server only while checking, stops after 10 min idle) |
| SG14 | English grammar via Harper or LanguageTool (setting) | fe/app/settings.ts | 5d | built (English grammar setting routes en-* to Harper or LanguageTool; Harper fills in when LanguageTool can't) |
| SG15 | Style suggestions (off), serial comma (flagged by default) | fe/app/settings.ts | 5b + 5d | built (5b rules; Settings rows and the grammar panel's footer: Style suggestions, Serial comma) |
| SG16 | Panel names the languages without a grammar checker | fe/editor/GrammarPanel.tsx | 5d | built (coverage notes: no checker, needs LanguageTool, not downloaded, stopped) |
| SG17 | Ignored rules file per project | be/routes/language.js (grammar/ignored) | 5d | built (`languageToolIgnored` `"lang:RULE": true` in `.spectrum/settings.json`; Harper rules in the project's ignored rules) |

## Outline & to-dos

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| O1 | Outline of the main file's headings, click to jump | fe/editor/outline.ts | 2b | built (4b: of the open file, in the docked Outline) |
| O2 | With TexLab: whole document across `\input`, section numbers from the last compile, figures/tables by caption | fe/editor/lsp/outline.ts | 5c | built (5c + 11g-1: TexLab symbols numbered after a compile in `lsp_items.rs::symbol_outline`, then `workspace/outline.rs::whole_outline` splices the `\input` files in; numbered floats kept, `texlab_symbols_make_a_numbered_outline`, `floats_are_numbered_by_kind`, `the_outline_follows_the_includes_in_place`) |
| O3 | Typst outline follows `#include` at any depth, numbered from the last compile, whole document when a chapter is open | fe/editor/outlines.ts | 2b | built (2f + 11g-1: `workspace/outline.rs` follows `#include` at any depth, a chapter shows its main file's whole document, headings numbered by `typst eval` of the last compile (`read_typst_numbers`); `a_typst_chapters_outline_is_its_whole_documents`, `headings_take_the_compiles_numbers_only_when_they_match`) |
| O4 | Markdown outline | fe/editor/outlines.ts | 2b | built (2b: `syntax/outline.rs::markdown_heading`, `markdown_outline`) |
| TD1 | Mine: to-dos with tick box, text, optional link (source line found again by text, PDF page, reference), Edit, Delete | fe/editor/TodosList.tsx, fe/editor/todos.ts | 11c to-dos & PDF notes | built (11c) |
| TD2 | In the source: `\todo`, `\missingfigure`, `\fixme`, fixme `\fx*`, `TODO`/`FIXME`/`XXX`, `// TODO`, `<!-- TODO -->` | fe/editor/todos.ts | 11c | built (11c: spectrum-editor `todos`, listed under "From comments in your files") |
| TD3 | Add box with Return or +, stays at the top; Open/Done/All with counts | fe/editor/TodosList.tsx | 11c | built (11c) |
| TD4 | Add to-do here (editor right-click) links selected words or the line | fe/app/EditorPage.tsx | 11c | built (11c) |
| TD5 | Notes on a to-do (up to 4000 chars), two lines until clicked | fe/editor/TodosList.tsx | 11c | built (11c) |
| TD6 | Edit in place by double-click; Return / ⌘Return saves, Esc reverts | fe/editor/TodosList.tsx | 11c | built (11c) |
| TD7 | Delete and Clear done with Undo | fe/editor/TodosList.tsx | 11c | built (11c: an Undo toast) |
| TD8 | Groups: New group, starter groups (Checking, Spelling, References, Still to write) showing their colour, fold, rename, move up/down, delete (keeps to-dos, Undo) | fe/editor/TodosList.tsx | 11c | built (11c) |
| TD9 | Drag to a group, to the top, or between to-dos; Esc cancels; Move up/down/to group from the row's arrows button | fe/editor/TodosList.tsx | 11c | built (11c: Move up/down/to in the row's ··· menu) |
| TD10 | Colours from the wheel without blue; group colour; ungrouped get the least-similar of five | fe/editor/todos.ts | 11c | built (11c: the calm pastels of the 11-hue wheel) |
| TD11 | Highlight of linked words in the to-do's colour, follows typing; "text changed" / "text removed" | fe/editor/todoHighlights.ts | 11c | built (11c: written back on autosave and when the file closes) |
| TD12 | New to-dos go at the end or by line (setting) | fe/app/settings.ts (todoPlacement) | 11c | built (11c) |
| TD13 | Sidebar search finds to-dos by text, notes, links and group | fe/editor/TodosList.tsx | 11c | built (11c: a search field in the tab) |
| TD14 | Send to agent on a to-do | fe/editor/agent/handoff.ts | 6e | built (6e: the to-do row menu, its file and line or page with the source lines) |
| TD15 | Each to-do a file in `.spectrum/todos`; groups in project settings; old order kept | be/routes/todos.js | 11c | built (11c) |

## Document insights

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| DI1 | Panel in the PDF's place with tabs Overview, Headings, Figures, Tables, Equations, Labels, Citations, To-dos, with counts | fe/editor/InsightsPanel.tsx | 11d document insights | built |
| DI2 | Rows show number and page from the last compile (.aux; Typst eval), click jumps | fe/editor/insights.ts | 11d | built |
| DI3 | Markdown: headings/figures/tables/equations/citations/labels from source; prose word count | fe/editor/insights.ts | 11d | built |
| DI4 | Overview: counts, submission metadata (title, authors, keywords, date, abstract), Copy submission metadata | fe/editor/InsightsPanel.tsx | 11d | built |
| DI5 | texcount word counts; says why when none (not found, its error); Windows non-ASCII paths | be/services/statsService.js | 11d | built |
| DI6 | Tinymist word count of the PDF for Typst | fe/editor/lsp/tinymist.ts | 11d | built |
| DI7 | Unused/duplicate labels and missing citations from TexLab marked | fe/editor/InsightsPanel.tsx | 11d | built (from the syntax tree, not TexLab; see 11d report) |
| DI8 | Out-of-date marker when source changed; Refresh | fe/editor/InsightsPanel.tsx | 11d | built |

## Research & references

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| R1 | References mode: paste DOI, ISBN, link, arXiv ID, title, formatted citation (APA/IEEE/Chicago/MLA), BibTeX or RIS | fe/editor/Composer.tsx, be/services/referenceService.js | 7 + 7b research & references UI | built (Reference Helper, 7b) |
| R2 | Each reference a card: entry type (Biber types), fields, key, the entry as written, edition menu, locator; Add to .bib only / Add & insert citation | fe/editor/ReferenceDraftCard.tsx | 7b | built (draft card: @type ▾, key, fields, locator, entry as written; Add to refs.bib & \cite / Add to refs.bib by the Auto-insert switch) |
| R3 | New entry by hand | fe/editor/Composer.tsx | 7b | built (New entry) |
| R4 | DOI via doi.org content negotiation (Crossref, DataCite), Crossref fallback | be/services/referenceService.js | 7 | built |
| R5 | arXiv API, published DOI preferred | be/services/referenceService.js | 7 | built |
| R6 | Links read for publisher metadata, JSON-LD, displayed BibTeX (alphaXiv); search connections for blocked pages (Exa Contents) | be/services/referenceService.js | 7 | built |
| R7 | Title search on Crossref with candidates to choose | be/services/referenceService.js | 7 | built (candidates to choose) |
| R8 | Books from Open Library, Google Books, Crossref; cite any edition | be/routes/references.js (editions) | 7 | built (7: ISBN and book lookups; 11g-2: the draft card's Edition menu lists the work's editions (Open Library, Google Books) and fills year, publisher, place, ISBN and edition, `references/card.rs` `use_edition`, test `an_edition_fills_the_cards_boxes`) |
| R9 | Keys Surname+Year, accents stripped, particles joined, a/b suffixes; DOI/arXiv duplicates refused | be/services/bibEntry.js | 7 | built |
| R10 | Classic BibTeX: `howpublished` for URL in `plain`; Biber types written for BibTeX projects | be/services/bibEntry.js | 7 | built |
| R11 | Titles get LaTeX quotes keeping apostrophes; arXiv URL kept; unknown dates left empty | be/services/bibEntry.js | 7 | built |
| R12 | Insert `\cite` at the cursor after adding (setting) | fe/app/settings.ts (autoInsertCite) | 7b | built (Auto-insert \cite switch in the Reference Helper; citation after the selection) |
| RS1 | Research tab: question, sources (OpenAlex, Semantic Scholar, arXiv, Crossref, PubMed, .bib, Web, Zotero), years, preprints | fe/editor/research/ResearchPanel.tsx, be/services/researchService.js | 7 + 7b | built |
| RS2 | All sources at once; one failing doesn't stop others | be/services/researchService.js | 7 | built |
| RS3 | Results merged by DOI/arXiv/title, fullest record, published over preprint | fe/editor/research/results.ts | 7 | built |
| RS4 | Result shows authors, year, venue, sources, citations, Open access, Preprint, In .bib | fe/editor/research/ResearchPanel.tsx | 7b | built |
| RS5 | Sort the results with AI: why it matters, keep/drop suggestion, theme | be/services/researchService.js | 7 + 6a | built (Sort with AI) |
| RS6 | Sessions in `.spectrum/research` with a log of searches; Search again; All/Kept/Dropped/To decide; Delete session | be/routes/research.js | 7b | built |
| RS7 | Keep/Drop with reason; Cite; Open note (`research/notes/<key>.md`); Get PDF (arXiv, Unpaywall, named copy) into `research/papers/` | be/routes/research.js | 7b | built (7b: Keep/Drop, Cite; 11g-2: a reason box under a decided result, saved on Enter or leaving; Open note writes `research/notes/<stem>.md` once and opens it; Get PDF from arXiv, Unpaywall (Settings email) or the open copy into `research/papers/`, `spectrum-references` `research/files.rs`, tests `notes_and_pdfs_are_kept_once_per_result`, `stems_and_notes_read_as_2_8_wrote_them`) |
| RS8 | Add kept papers to .bib through the reference look-up | be/routes/research.js | 7b | built |
| RS9 | Workflows: Find citations for selection, Draft related work, Verify claims, Deep research (open agent with task, skill, session) | fe/editor/research/CitationAssistant.tsx | 7b + 6e | built (7b task builders; 11g-2: Draft related work, Verify claims and Deep research open the agent with the task, its skill, persona and Plan, and the research session as marked outside text, `AgentPanel::take_task`, `workspace/references.rs` `research_task`, test `the_agent_reads_a_session_with_abstracts_cut_short`) |
| RS10 | Claims checked ledger: Supported/Partly/Unsupported with the source's words found on their page; refresh, show in source, add to-do | fe/editor/research/ClaimsLedger.tsx, be/services/claimsLedger.js | 7b | built (ledger listed, rated, Problems first, Copy as table, show in source, delete; 11g-2: Add to-do linked to the claim's line; fin-f: the agent's `record_claim` checks the claim's line, its keys and its quote in the source word for word before keeping it, `source.rs` `prepare_claim`/`place_quote`, tests `a_claim_is_kept_only_where_it_is_with_its_quote_in_the_source`, `record_claim_keeps_a_checked_claim_in_the_ledger`) |
| RS11 | 3.0.0 addition: eight zero-key sources (DBLP, Europe PMC, INSPIRE-HEP, DOAJ, ERIC, HAL, DataCite/Zenodo, Open Library) behind the source trait | docs/gpui-rewrite-plan.html (addendum) | 7 + 7b | built |
| RS12 | 3.0.0 addition: optional key sources (NASA ADS, CORE v3, IEEE Xplore, Springer Nature, Scopus), off until a key is set | docs/gpui-rewrite-plan.html (addendum) | 7 follow-up | built |
| RS13 | 3.0.0 addition: pinned source pills (`researchPinnedSources`, default the five) and discipline presets | docs/gpui-rewrite-plan.html (addendum) | 7 + 7b | built (pills, + Sources popover, presets, pin; the Settings pane is 11a) |
| WS1 | Web search connections: model's own search, OpenAlex, Semantic Scholar, SerpApi (Scholar/Google/Baidu), Exa, Tavily, Brave, DDGS | be/services/searchService.js | 7 | partial (logic in spectrum-references: OpenAlex, Semantic Scholar, SerpApi, Exa, Tavily, Brave; 11g-2: DDGS through the Python Spectrum finds (`SPECTRUM_PYTHON`, conda, PATH) with 2.8's script, engines and messages, `search.rs` `search_ddgs`, test `ddgs_answers_read_as_2_8_read_them`; the model's own web search not yet — it needs OpenAI Responses / Anthropic web_search requests with the main model's key inside the search config, decision 53's deferral; it is WS3's native search, held out of fin-f's pass) |
| WS2 | Several connections enabled with own keys; default tried first, then the others in order | be/services/searchService.js | 7 | built (fin-f: Settings › Search & Web has a switch per connection, the default always on; the default is tried first, then the others switched on, in order, each with its own key; the default is tried even when not in the list; `settings/catalogue.rs` `search_switch!`, `search.rs` `SearchConfig::from_settings`, test `each_search_connection_switches_on_and_off_but_the_default_stays`) |
| WS3 | Native model search on OpenAI Responses / Claude Messages with provider sources | be/services/searchService.js | 6a + 7 | not started (decision 53) |
| WS4 | Chat can call general web search | be/routes/search.js | 6b | built (6c/6e: the agent's `web_search` tool, as 2.8's chat had it, `agent/host.rs` → `spectrum_references::web_search`; tests in `spectrum-ai/src/agent/tests.rs`) |

## Zotero

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| Z1 | Status: Zotero open, version, local API on, Better BibTeX | fe/editor/ZoteroCite.tsx, be/services/zoteroService.js | 7 + 7b | built |
| Z2 | Cite from Zotero (right-click in `.tex`, References card): BBT picker, Answer in Zotero / Cancel; otherwise a library search in Spectrum | fe/editor/ZoteroCite.tsx | 7b | built (Cite from Zotero picker, library search; the right-click entry waits for the editor menu) |
| Z3 | Entries added under Zotero's key, BBT key or author-year; `file` field dropped; duplicate check | be/services/zoteroService.js | 7 | built |
| Z4 | `\cite` completion lists Zotero items after 3 letters (setting) | fe/editor/zotero.ts | 7b | built (spectrum-app `workspace/library.rs`: 3 letters in a cite command's braces, 250 ms quiet, Settings › Zotero's switch, under the project's keys with the Zotero mark, pick adds the entry and swaps in the .bib's key; editor `library_query`, `add_library_completions`, `LanguageEvent::LibraryPicked`; tests `the_library_is_asked_after_three_letters_and_listed_last`, `a_library_item_lists_last_and_its_pick_is_told`, `items_say_who_and_when_and_leave_the_projects_own_out`, snapshot `editor-zotero-completion-*`) |
| Z5 | Project collections (Zotero 10): Allow Spectrum in Zotero… once, `zotero.json`; Spectrum › name collection synced after adds, `.bib` saves, open, focus | be/services/zoteroService.js | 7 | built (7: sync after adds, on Allow and by Sync collection; 11g-2: also on opening the project, on coming back to the window (with the settings follow, at most every 30 s) and after a `.bib` is saved, `WorkspaceView::zotero_follow`; never-allowed Zotero is not asked, `zotero/sync.rs`; tests `spectrum-references/tests/zotero.rs`) |
| Z6 | Items matched by key/DOI/arXiv/title+year; never deletes Zotero items | be/services/zoteroService.js | 7 | built |
| Z7 | Collection recorded with the project id; "Waiting for Zotero to sync" on the other computer; Zotero 7–9 read-only | be/services/zoteroService.js | 7 | built (`github::Hub::pulling` counts pulls, syncs and links; both syncs pass `SyncOptions.pulling`; a merged pull syncs again; tests `a_pull_under_way_is_known_until_it_ends`, references `tests/zotero.rs` Waiting) |
| Z8 | Disconnect | fe/editor/ZoteroCite.tsx | 7b | built |

## Import, convert & template transfer

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| IM1 | Overleaf/any `.zip` import (unsafe entries refused outright, decision 23) | be/services/projectService.js | 1a + 1d | built |
| IM2 | arXiv source import | be/services/arxivService.js | 1a + 1d | built |
| IM3 | Open a file from Finder: its project, or a new project from its document's folder | tauri/src/main.rs, be/routes/projects.js (open-file) | 10a | built (`project::open_file`) |
| IM4 | Change template… Quick switch (preamble swap, checkpoint, no model) | fe/app/TransferPanel.tsx | 11b import, export & transfer | removed (user, 29 Nov) |
| IM5 | Change template… Classic (LaTeX source with the main model) | be/services/transferAgent | 11b | removed (user, 29 Nov) |
| IM6 | Change template… From the PDF: parser → Markdown with maths and figures → main model writes into the template; vision layout check | fe/app/TransferPanel.tsx | 11b | removed (user, 29 Nov) |
| IM7 | Change template… With an agent: new project with `source/` and the template-transfer skill | be/routes/transfer.js (agent) | 11b + 6e | removed (user, 29 Nov) |
| IM8 | PDF parsers: MinerU (default), Mathpix, Mistral OCR, Datalab, LlamaParse (US/EU), PaddleOCR-VL, Docling, Other; each with own address and key | be/services/parsers, fe/app/parsers.ts | 11b | removed (user, 29 Nov) |
| IM9 | Parser output and PDF kept in the new project's `.spectrum` | be/routes/transfer.js | 11b | removed (user, 29 Nov) |
| IM10 | Export to Word (.docx) | be/routes/projects.js | 11b | removed (user, 29 Nov) |
| IM11 | import-refine skill offered after an import | skills/spectrum-convert-tidy | 6g | built (fin-h: after a .zip or arXiv import and Convert's Open new project, the workspace that opens shows "Imported. Tidy it with the agent?" once (Not now / Tidy with the agent); taking it opens the agent on a new thread with the new `skills/spectrum-import-refine` picked and the message unsent (`workspace/import_offer.rs`; `tests/agent.rs` `an_import_offers_to_tidy_it_with_the_agent`; snapshots `import-offer-{,taken-}{default,narrow}-{light,dark}`, `SPECTRUM_SNAPSHOT_ONLY=fin-h`)) |

## LaTeX ↔ Typst

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| LT1 | Convert to Typst project… / Convert to LaTeX project… make a new project, original untouched | fe/app/ConvertSheet.tsx, be/services/convertService.js | 9a | built (11g-3: `convert.rs` sheet: what happens, steps as they start, checks in 2.8's words, pandoc missing → Download pandoc in Settings…; `spectrum_convert::convert_project`; `the_checks_read_as_2_8_says_them`, snapshot `convert-ask-*`/`convert-pandoc-*`) |
| LT2 | Keeps labels, references, citations, numbered equations, figures, sub-figures, tables | be/services/convert | 9a | built (9a: spectrum-convert round trips keep all of them) |
| LT3 | Tidy flagged parts with the AI model (experimental, off); Review the AI's edits… | be/services/convertTidy.js | 9a + 6a (convertTidy deferred from 9a; needs spectrum-ai) | built (fin-b: `spectrum_convert::tidy` (2.8's checks 1-8, the skill's rule cards, 20 regions, 3 answers, token limit; tests `tidy::tests`, `tests/tidy.rs` with real Typst); Convert sheet switch "Tidy flagged parts with the AI model" + Experimental, off, only with the quick model set up; "Review the AI's edits…" per-change Accept/Reject with `agent::hunks`, first accept saves "Before AI tidying" (`convert/tidy.rs`, `a_reviewed_edit_is_written_only_as_it_is_accepted`, snapshots `convert-tidy-{ask,made,review}-*`)) |
| LT4 | Open new project from the sheet | fe/app/ConvertSheet.tsx | 9a | built (11g-3: `convert.rs` Open new project emits `ConvertEvent::Open`, Home and the workspace switch to it; snapshot `convert-made-*`) |

## Diagram Composer

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| DC1 | Separate composer window(s), opened from Draw a diagram / Insert (+) / Edit diagram | tauri/src/main.rs (open_diagram), fe/diagram/ComposerApp.tsx | 9b | built (9b: Insert menu, the toolbar’s Diagram, the palette, the file tree’s Edit diagram; one window a diagram) |
| DC2 | Gallery: Engineering, Physics, Mathematics, Computing, Others with groups; Recently used (8); Standard; All; search by name/group/package and circuit symbols | fe/diagram/starters.ts | 9b | built |
| DC3 | Starter cards show a small line drawing | fe/diagram/thumbs.tsx | 9b | built |
| DC4 | Saved in `diagrams/` as `.tex`/`.typ`/`.mmd` with the drawing trailer (2.8 format verbatim) | fe/diagram/fileFormat.ts | 9b | built (9b: byte for byte when nothing changed) |
| DC5 | Code tab for hand edits; "Edited by hand" note; Redraw from the canvas; files with no drawing open as code | fe/diagram/CodePane.tsx | 9b | built |
| DC6 | Preview compiles automatically (LaTeX or built-in Typst) with errors at their lines | fe/diagram/Preview.tsx, be/routes/diagram.js | 9b | built (9b: LaTeX and Typst, off the UI thread; 9e: Mermaid through its renderer; errors at their lines in the preview pane, `preview.rs`, `view/preview_pane.rs`; tests `typing_in_code_saves_and_compiles_once_it_rests`, `mermaid_compiles_on_open_and_refreshes_from_saved_edits`, `the_last_good_picture_stays_through_a_failed_compile`) |
| DC7 | Export PDF / PNG image from the last good preview | fe/diagram/ComposerApp.tsx | 9b | built (9b: TikZ and Typst; Mermaid with 9e) |
| DC8 | Insert as figure opens the editor's Floats panel | fe/diagram/ComposerApp.tsx | 9b + 2f | built (9b: TikZ and Typst go into the Floats panel; 9e: a Mermaid figure is written next to its source and handed over the same way, `mermaid_exports_both_formats_and_inserts_the_sibling_pdf`; `workspace/composer.rs::on_composer_event` opens Floats on every Insert) |
| DC9 | Delete this diagram (file, PDF/PNG, empty folder; warns when still included) | fe/diagram/ComposerApp.tsx | 9b | built (9b: to the Bin) |
| DC10 | Rename, Duplicate, Copy/Paste, Undo/Redo | fe/diagram/ComposerApp.tsx | 9b | built (9b: Duplicate, Copy/Paste, Undo/Redo; 2.8’s composer had no rename of its own, the file tree renames the file) |
| DC11 | Canvas: snapping, pan/zoom, minimap, dark canvas, grid styles (major dots, lines every N, grid, dots) | fe/diagram/CanvasGrid.tsx | 9b | built |
| DC12 | Tool keys over the drawing only (W, M, T, P, V), changeable | fe/diagram/toolKeys.ts | 9b | built (9b: the frame; each studio names its tools’ keys) |
| DC13 | Gear opens Settings › Diagram composer | fe/diagram/ComposerApp.tsx | 9b | built (9b: in the header’s More menu) |
| DC14 | siunitx units in labels load siunitx in every figure (2.8.1 fix) | CHANGELOG 2.8.1 | 9b | built (9b: the frame adds siunitx wherever a label uses it) |
| DC15 | Circuits: 120 circuitikz parts drawn by the installed circuitikz, every MOSFET style, 5 mechanical supports | fe/diagram/modes/circuitikz/symbols.ts, be/services/symbolService.js | 9c composer: circuits | built (9c: 2.8’s 203-part catalogue; symbols drawn a sheet at a time by the preview’s TeX in the drawing’s style and shown as vectors, an outline box of 2.8’s measured size until they are) |
| DC16 | 20 circuit templates + logic schematic | fe/diagram/modes/circuitikz/templates.ts | 9c | built (9c: the 23 circuit starters open on the canvas and are written byte for byte) |
| DC17 | Place parts (Return/Space places at centre), wires follow parts, labels/values/arrows/styles | fe/diagram/modes/circuitikz/Canvas.tsx | 9c | built (9c: a wire moves by its handles, the arrow keys or with the parts it joins, not dragged by itself; a moved part keeps to the grid) |
| DC18 | Label pins (G/D/S, B/C/E, C/G/E), Voltage +/− with Flip polarity, Voltage between two points | fe/diagram/modes/circuitikz/labels.ts | 9c | built |
| DC19 | Labels placed clear of symbols, `_`/`^` drawn as sub/superscripts; texts never overlap | fe/diagram/modes/circuitikz/labels.ts | 9c | built (9c: a label that would cover a symbol or another label moves out along its side) |
| DC20 | Inspector folds Voltage, current and more | fe/diagram/modes/circuitikz/panels.tsx | 9c | built (9c: folds in the frame’s inspector, open when something in them is set) |
| DC21 | Wire segments take current/flow arrows | fe/diagram/modes/circuitikz/edit.ts | 9c | built |
| DC22 | Logic gates American/IEC/IEEE, IEC inverted output triangle or circle | fe/diagram/modes/circuitikz/symbols.ts | 9c | built (9c: in the drawing’s Style) |
| DC23 | MU Style parts (HKMU slides) and their variants; University styles switches | fe/diagram/universityStyles.ts | 9c | built (9c: listed unless Settings switches the style off) |
| DC24 | Symbol kinds per drawing; Symbols from other packages + Symbol sets… | fe/diagram/sets.ts | 9c | built (9c: the sets are rows of the drawing's Style under Symbol sets, opened by the palette's Symbol sets…; fin-f: each row says what the set adds and In use in this drawing / Checking your preamble… / Clashes with … in your preamble / Ready, with 2.8's clash reasons, the app reading the preamble's packages and TikZ libraries; `draw/sets.rs` `set_status`, test `a_sets_note_says_what_it_adds_and_any_clash_with_the_preamble`, snapshot `composer-circuit-sets`) |
| DC25 | General drawing: every set incl. flowchart shapes; Fluid mechanics and Construction materials sets; synonyms in Find a part | be/data/symbolSets.js | 9c | built |
| DC26 | Annotate: lines/arrows with heads, rectangles, ellipses, crosses, colour/dash/width, text styling, presets (Resistance looking in, Current arrow, Loop/Mesh current, Frame, Highlight) | fe/diagram/modes/circuitikz/annotate.ts | 9c | built (9c: shared by every TikZ studio as `draw::annotate`) |
| DC27 | Annotate: Liquid or solid fills (water, seawater, oil, mercury, air, concrete; tint or pattern), hatched boundary, dimension, free surface, points (C, CP, G, B, M), leader | fe/diagram/modes/circuitikz/annotate.ts | 9c | built (9c: on the canvas a pattern shows as a tint and dash-dot as dashed; the preview has them exactly) |
| DC28 | Structures: members, truss bars, joints, hinges, releases, shear release, 6 supports, point/moment/UDL/linearly varying loads at any angle, annotations | fe/diagram/modes/structures/model.ts | 9d composer: structures, vectors & forms | built (9d: `studios/structures` members, truss bars, joints, internal hinges, released ends, shear release, pin/roller/fixed/guided/spring/rotational-spring supports, point/moment/uniform/linearly varying loads at any angle, dimensions, notes, angles, cuts; tests `every_case_2_8_wrote_is_written_the_same`, `a_beam_drawn_supported_and_loaded_on_the_canvas_is_solved`) |
| DC29 | Structures solved live: reactions, SFD, BMD, AFD, truss member forces (T/C, zero-force dashed), joint and section FBDs; unstable joint named | fe/diagram/modes/structures/solve.ts | 9d | built (9d: 2.8's solver ported, 619 drawings from 2.8's own code written byte for byte; the status and reactions at the inspector's foot; joint and section views in the code and preview, the canvas showing the whole structure as 2.8's did) |
| DC30 | EI/EA, springs, settlements, per-horizontal loads, deflected shape (fitted or true ×factor), zero-shear x | fe/diagram/modes/structures/solve.ts | 9d | built (9d: inspector rows for EI, EA, k and settlement; Style › Auto-solved diagrams for the deflected shape and x marks) |
| DC31 | Units kN·m / N·mm / kip·ft / lb·in with convert-or-keep; significant figures; BMD tension side or positive up | fe/diagram/modes/structures/panels.tsx | 9d | built (9d: Style › Units and numbers: "Convert to" and "Relabel as" rows, figures, siunitx; bending moments tension side or positive up) |
| DC32 | Bent beam tool (parabola or S-bend) with sag handle, dashed axis | fe/diagram/modes/structures/bend.check.ts | 9d | built (9d: Bent beam part, Drawn: Straight / Parabola / S-bend, a sag handle on the canvas, Show the straight axis) |
| DC33 | Twelve ready structures, each opens solved | fe/diagram/modes/structures/templates.ts | 9d | built (9d: the gallery's twelve starters open solved; also palette parts under Templates, pasted where clicked) |
| DC34 | Marquee select, drag, nudge, mirror X/Y, rotate by angle; Space-drag pans; colour and thickness for selection | fe/diagram/modes/structures/Canvas.tsx | 9d | built (9d: the frame's marquee, drag, nudge and pan; Turn 90° (R), Mirror (X, Y), Turn by any angle, Colour and Thickness for the selection in the inspector) |
| DC35 | Vector diagrams: free and constructed points (midpoint, ratio, projection foot, u+v, v−u, intersection, scalar multiple, translate, reflection, parallel, perpendicular) following parents | fe/diagram/modes/vectors/model.ts | 9d | built (9d: 2.8's vectors ported, 508 drawings byte for byte; all eleven constructions follow their parents) |
| DC36 | Vectors: segments, lines, highlighted segments, polygons, text, axes, grid, right-angle marks, drops, line from equation, circle, arc, angle, equal ticks | fe/diagram/modes/vectors/model.ts | 9d | built (9d) |
| DC37 | Vectors: coordinate table, panels side by side with captions, label placement "Where it's clear", vector names notation (`\vv`, `\overrightarrow`) | fe/diagram/modes/vectors/panels.tsx | 9d | built (9d: free points' coordinates and the panels in the Style with nothing selected) |
| DC38 | Form presets: Mohr's circle, hydrostatic gate, manometer walk, accelerating tank, floating body; Lecture/Exam look; Names fold | fe/diagram/modes/form/*.ts | 9d | built (9d: fields in the inspector on the Mohr's Circle and Fluid Statics sub-tabs, 526 cases byte for byte; an exam paper's dashed water shows in the preview, not on the canvas) |
| DC39 | Form presets: conic section (classification, working, rotated axes) and linear transformation (eigenvectors, determinant) | fe/diagram/modes/form/conics.ts, transformation.ts | 9d | built (9d: Maths & Geometry › Conics & Warp) |
| DC40 | Liquids and levels in manometers, piezometer, barometer, columns | fe/diagram/modes/form/manometer.ts | 9d | built (9d) |
| DC41 | Plots (pgfplots): functions, parametric, polar, data files, fields, points typed in with error bars and labels, least-squares line, shaded area between series, equal axes, tick format | fe/diagram/modes/pgfplots/code.ts | 9e composer: plots, flow, tikz-cd, Mermaid | built (9e: `studios/plots` model, evaluator, pgfplots/Typst codegen and parsers; tests) |
| DC42 | Plot starters (normal curve, Bode, damped oscillation, polar rose, Lissajous, conics, phase portrait, stress–strain, grading curve) | fe/diagram/modes/pgfplots/index.tsx | 9e | built (9e: `studios/plots/starters.rs`) |
| DC43 | Plot › Import table…: tables from the project's documents (open one first, unsaved) or a CSV; x column, series; word column as tick labels/bars | fe/diagram/modes/pgfplots/index.tsx | 9e | built (9e: `studios/plots/table_import.rs`; the open document, unsaved text first, via `set_open_document` in `workspace/composer.rs`) |
| DC44 | Venn diagrams of 2–3 sets, regions shaded and counted | fe/diagram/modes/form/venn.ts | 9e | built (9e: `studios/venn`; tests) |
| DC45 | Flowcharts in TikZ and Typst (fletcher): boxes, arrows with label side/position, Gain, Takeoff, Operator circle with signs, swimlanes carrying boxes, Turn or mirror, Connect (W) | fe/diagram/FlowCanvas.tsx, fe/diagram/modes/tikz | 9e | built (9e: `studios/graphs` TikZ and Fletcher codegen and parsers; tests) |
| DC46 | Commutative diagrams (tikz-cd): grid objects, loops, shifted parallel arrows, multi-arrow edits; square, pullback, SES starters | fe/diagram/modes/tikzcd | 9e | built (9e: `studios/tikzcd`; tests) |
| DC47 | State machines, decision flowchart, feedback loop, swimlane process, model architecture starters | fe/diagram/modes/tikz/examples.ts | 9e | built (9e: Graphs & Flow starters in `studios/graphs`) |
| DC48 | Mermaid: flowchart, sequence, Gantt, ER, pie, bar/line, mind map, timeline, Git graph; export PNG/PDF; insert as PDF or image | fe/diagram/modes/mermaid | 9e | built (9e: `studios/graphs/mermaid` render, PNG/PDF export, insert as figure; Compile enabled in the header) |
| DC49 | Maths in flowchart text with `$…$` in TikZ and Typst | fe/diagram/modes/tikz/code.ts | 9e | built (9e: `$…$` maths in flowchart text, TikZ and Typst) |
| DC50 | Older Spectrum compatibility notes (drawings open as code in 2.3/2.4) | fe/diagram/compat.check.ts | 9b | built (9b: the file version rules; 2.8’s compat fixtures round-trip) |

## Assistant

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| A1 | Assistant chat `⌘L` about the open file, selection and compile log | fe/editor/Composer.tsx | 6b | built |
| A2 | Quick actions at the top: Polish, Rewrite, Restructure, Translate (scope Selection/Current file/Whole project, target language) | fe/editor/Composer.tsx | 6b | built (6b: Selection/Current file; 11g-2: Translate's Scope › Whole project hands 2.8's task (`translate_project_prompt`) to the Spectrum agent, test `a_whole_project_translation_goes_to_the_agent`) |
| A3 | Try input presets | fe/editor/Composer.tsx | 6b | built (11g-2: References' Try input chips — ISBN book, Formatted APA citation, Pasted BibTeX fill the box, Hardware manual starts a blank @manual entry; `references/view.rs` `try_input`) |
| A4 | Edits as a side-by-side diff of changed parts, words marked, unchanged folded; accept/reject/edit each; PDF before and after | fe/editor/SplitDiffView.tsx, fe/editor/reviewHunks.ts | 6b | built (6b: inline hunks with Accept/Reject per hunk and undo; fin-f: Review side by side under an answer moves its edits into the agent's review, changed parts side by side with Apply/Reject/Edit each and PDF before and after, `AgentPanel::review_offered`, test `review_side_by_side_moves_an_answers_edits_to_the_agents_review`, snapshot `assistant_review`) |
| A5 | Suggested changes with Apply, Review diff, Continue in Spectrum agent | fe/editor/Composer.tsx | 6b | built (6b: changes shown in the editor to accept or reject; 11g-2: Continue in Spectrum agent under an answer with changes opens the saved chat as an agent thread, `assistant/view.rs` `continue_card`, `AssistantEvent::ContinueInAgent`) |
| A6 | References mode in the same panel | fe/editor/Composer.tsx | 7b | built (References Helper tab beside the Assistant) |
| A7 | History of Assistant/References chats and pre-2.0 Edit chats, search, delete; New chat | fe/editor/ChatsList.tsx, be/routes/chats.js | 6b | built (11g-2 + fin-d: History is a popover with a search field over the project's Assistant and References chats, newest first, each with its mark, age and × Delete (confirm), New chat when empty; `assistant/chats.rs`, `spectrum_ui::popover_button`; tests `a_chat_is_kept_with_its_model_and_opened_again`, `history_finds_chats_by_title_and_deletes_one_from_its_row`; snapshot `assistant-history-*`) |
| A8 | Persona picker in Assistant, remembered per chat | fe/editor/Composer.tsx | 6b + 6g | built (6g: picker in the Assistant's chip row, kept through New chat; fin-f: saved with the chat and put back when it opens from History, `assistant/chats.rs`, test `a_chat_is_kept_with_its_model_and_opened_again`) |
| A9 | Model and effort menu in the message box, kept per chat; Manage models… | fe/editor/Composer.tsx | 6b | built (11g-2: Model and effort menu under the message box, models on keys 1–9, effort levels, Manage models…, kept with the chat (`model`, `effort` in its file), sent as `Request::model`; `assistant/chats.rs` `model_menu`, test `a_chat_is_kept_with_its_model_and_opened_again`) |
| A10 | Send the selected text with the message | fe/editor/Composer.tsx | 6b | built |
| A11 | "Answer cut off by output limit" note | fe/editor/Composer.tsx | 6b | built |
| A12 | Every request told the file's language; outside material marked as material, never instructions | be/services/llmService.js | 6a/6b | built |
| A13 | Approved `AGENTS.md` and project memory given to the assistant | be/services/agentInstructions.js | 6g | built (6g: approved AGENTS.md and the remembered lines last in every Assistant request, after the persona and `/` skill blocks) |
| A14 | Provider retry on busy (twice, up to 20 s Retry-After) | be/services/llmService.js | 6a | built (6a: busy statuses tried twice, up to 20 s, `spectrum-ai/src/client.rs`, test `statuses_become_sentences_and_busy_ones_are_tried_again`; a Retry-After given as an HTTP date falls back to the normal wait) |
| A15 | Chats saved in `.spectrum` with the project | be/routes/chats.js | 6b | built (11g-2: each Assistant chat saved after every answer in `.spectrum/chats/<id>.json` as 2.8 wrote it, merged with another computer's copy; `assistant/chats.rs` `save_chat`, `agent/thread.rs` `list_chats`, test `a_chat_is_kept_with_its_model_and_opened_again`) |

## Agent & MCP/ACP

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| AG1 | Agent workspace in the PDF's place, PDF in its header to go back; Spectrum agent and Local agents tabs | fe/editor/agent/AgentWorkspace.tsx | 6e agent workspace UI | built (6e) |
| AG2 | Header: threads/session history, Isolated/Direct (lock for Spectrum agent), persona picker, Stop | fe/editor/agent/AgentHeader.tsx | 6e | built (6e: threads menu, New thread, lock for the Spectrum agent (it only proposes), persona chip, Stop; Isolated/Direct for local agents is 6f) |
| AG3 | Model menu beside Send: keys 1–9, effort side menu in coloured levels, Recommended, Manage models…, session switches (Plan before editing) | fe/editor/agent/AgentTuning.tsx | 6e | built (6e: Plan switch; 11g-2: one Model and effort menu beside Send, the provider's models with keys 1–9 (`spectrum_ai::model_choices`, spectrum-ui `MenuItem::key`), levels in their colours, Recommended, Manage models…; model and effort kept per thread; tests `the_model_menu_lists_the_presets_models_and_the_chosen_one`, `an_items_own_key_chooses_it`) |
| AG4 | Usage row: turns/tasks with steps and time, tokens with cache share and cost (est.), context fill; each opens its figures | fe/editor/agent/usage.ts | 6e | built (6e) |
| AG5 | Costs in 14 currencies, never summed across currencies; OpenRouter/agent-reported cost preferred | fe/editor/agent/usage.ts | 6a + 6e | built (fin-f: the provider's own cost in US dollars, else your price in Settings › Models in its currency (any of the 14), else models.dev's in US dollars; summed apart by currency and by reported or estimated, never added across currencies; `agent/usage.rs`, test `costs_are_summed_apart_by_currency`) |
| AG6 | Start screen "What would you like to do today?" with Literature sweep, Related work, Citation audit, Manuscript review, Verify claims | fe/editor/agent/parts.tsx | 6e | built (6e: the five tasks, each picks its skill when on) |
| AG7 | Transcript: messages, thinking folded, tool cards updating live with output/terminal/diff, questions and permissions inline, Restore rows | fe/editor/agent/parts.tsx, fe/editor/agent/transcript.ts | 6e | built (6e: messages, folded thinking, live tool cards opening to output/diff, questions, plans, suggestions, Restore rows) |
| AG8 | Chips: open file, selection, compile log, open to-dos (first message), research session | fe/editor/agent/parts.tsx | 6e | built (6e) |
| AG9 | `/` lists commands and skills; a picked skill goes whole | fe/editor/agent/parts.tsx | 6e + 6g | built (6e + 6g: `/` lists the skills on; a picked skill goes whole) |
| AG10 | Pictures: paste, drop or choose up to 4; non-vision models told one was left out | fe/editor/agent/pictures.tsx | 6e | built (6e: drop or choose up to 4; 11g-2: paste a picture or copied picture files, `agent/panel.rs` `paste`, test `a_pasted_picture_is_kept_and_text_is_left_to_the_box`; a non-vision model is told by the engine) |
| AG11 | Spectrum agent tools: search text, project map, bibliography, exact-text edit, propose new/deleted file, compile, look at a draft page or figure (Open in composer), literature search, to-dos, load skill | be/services/agentRunService.js, be/services/researchTools.js | 6c | built (6c/6e: the loop and every tool with 2.8's schema; fin-f: `literature_search`, `read_source` (the open copy from arXiv or OpenAlex, or a project PDF, read by PDFium; else the abstract) and `record_claim` join the app's host, and `fetch_bibtex` matches a title by code; `agent/host.rs`, spectrum-references `source.rs`, tests `a_source_is_read_a_few_pages_at_a_time_with_its_read_line`, `record_claim_keeps_a_checked_claim_in_the_ledger`) |
| AG12 | Agent compiles its changes on a copy, fixes the first error, three tries; untrusted compile | be/services/agentRunService.js | 6c | built (6c engine: untrusted compile of a copy with the proposals; needs the app's toolchain) |
| AG13 | Live step cards with time; streamed answer | fe/editor/agent/SpectrumAgentTab.tsx | 6e | built (6e) |
| AG14 | Stop keeps prepared changes and words; Continue (25-step limit, cut-off, failure) in the same run for an hour, else a new run told what happened | be/routes/agent.js | 6c | built (6c + 6e: Stop keeps words and changes; Continue in the same run within the hour, else told what happened) |
| AG15 | Steer now: queued message handed over between steps; queue survives reload | be/routes/agent.js (steer) | 6c + 6e | built (11g-2: a message sent while the agent works waits Queued above the box with Steer now / Send / Remove; steered ones read are dropped, late ones wait again, the next goes after a turn that ended as it should; kept in the thread file, `agent/queue.rs`, tests `a_queue_hands_over_waits_again_and_sends_the_next`, `a_saved_queue_comes_back_with_the_thread`) |
| AG16 | Plan: untick steps, Edit as text, Approve and run, Approve and ask before each file, Keep planning; auto-plan for larger tasks | fe/editor/agent/parts.tsx | 6c + 6e | built (6e: untick, Edit as text, Approve and run, Approve and ask before each file, Keep planning) |
| AG17 | Questions with choices and own words; waiting plan/question costs nothing and persists | fe/editor/agent/parts.tsx | 6c | built (6e: choices and own words; waiting asks kept in the thread file) |
| AG18 | `AGENTS.md` chip: create, open, in use; Use it approval for files from elsewhere; folder/override/local files excluded | fe/editor/agent/instructionCard.ts, be/services/agentInstructions.js | 6g personas, skills & memory | built (6g + 6e: the agent panel shares the Assistant's chips) |
| AG19 | Other agents' instruction files (CLAUDE.md, GEMINI.md, copilot, cursor rules, .agents, .pi, .qoder) held out of isolated copies with Allow / Leave out / Allow all / Leave all out, keyed by content | fe/editor/agent/InstructionFiles.tsx | 6g | built (6g: `Instructions::{withheld, choose}` keyed by content, Project instructions sheet; 6f: local sessions call `withheld`; tests `other_agents_files_are_held_out_until_allowed_by_content`, `an_instruction_file_the_user_has_not_allowed_stays_out_of_the_copy_and_is_never_offered`) |
| AG20 | Memory: suggested lines kept only on Add; edit/delete/add; 30 lines × 300 chars; on this computer only | be/services/agentMemory.js | 6g | built (6g: `Memory` in DATA_DIR/agent-memory, 30 × 300, add/edit/delete in the Project instructions sheet; only Add writes, so 6e’s suggestion cards keep a line only on Add) |
| AG21 | Changes tray "3 files, +12 −4" opens review grouped under headings; Apply/Reject/Edit per change, J K A R E, Apply all, Reject all | fe/editor/HunkReview.tsx, fe/editor/ReviewChangesSheet.tsx | 6e | built (6e) |
| AG22 | One Before AI changes checkpoint per review (or per change, setting); deleted file gets its own | be/services/versionService.js | 6e + 8 | built (6e + 8) |
| AG23 | Overlap with your edits: Keep mine, Use the agent's, Take both, Edit | fe/editor/HunkReview.tsx | 6e | built (6e) |
| AG24 | PDF before and after on confined copies | be/routes/agentSessions.js (preview) | 6e | built (11g-2: Review's PDF before and after: the project and a copy with the changes, each compiled untrusted in its own folder, first 12 pages side by side, `spectrum_ai::agent::review_pdf`, `agent/compare.rs`, test `the_copy_has_the_changes_laid_over_the_project`) |
| AG25 | Proposed deletion applied whole moves to the Bin; line-ending change offered separately | fe/editor/reviewHunks.ts | 6e | built (6e) |
| AG26 | Save open steps as to-dos; suggested to-dos as cards with Add | fe/editor/agent/parts.tsx | 6e + 11c | built (6e + 11c) |
| AG27 | Dot on the Agent button: running, waiting, or changes to review | fe/app/EditorPage.tsx | 6e | built (6e) |
| AG28 | Pre-2.0 Edit chats continue in the workspace | fe/editor/chatThread.ts | 6e | built (6e) |
| AG29 | Send to agent from PDF notes, to-dos, Review rows (file, line, source lines) | fe/editor/agent/handoff.ts | 6e | built (6e: to-dos, Review rows, PDF pages; 11g-2: the PDF Notes list's Send to agent, all notes or one, each at its SyncTeX source line with the pages as pictures, `PdfPanelEvent::SendNotesToAgent`, `workspace/agent.rs` `notes_to_agent`) |
| AG30 | Automations: compile after applying, offer Fix with AI on failure | fe/app/settings.ts | 6e | built (6e) |
| AG31 | Local agents tab: pick an installed ACP agent from a row; sessions history; New session | fe/editor/agent/LocalAgentTab.tsx | 6f local agents & adapters | built (6f: the agents row, New session; 11g-2: each session's transcript kept in its run folder after every turn and listed in a Sessions menu for the project, newest first; a reopened one tells the agent what was said; `agent/local_history.rs`, test `a_session_is_kept_listed_for_its_project_and_reopened`) |
| AG32 | Isolated (default): Seatbelt on macOS, project copy and private home; apply/reject text, new, deleted, binary files; recovery journals | be/services/agentSandbox.js, be/services/agentWorkspace.js | 6c | built (6c: Seatbelt, copy, SHA-256 proposal, 3-way merge apply and recovery journals; 6f/11g-2: Apply all or hunk by hunk; fin-f: binary files applied or rejected whole through the workspace, refused if changed since; unfinished applies (2.8's too) offered as Recover N files / Keep as they are; tests `a_binary_file_is_reviewed_whole`, `a_binary_file_is_taken_whole_and_an_unfinished_apply_can_be_kept_as_it_is`, `a_projects_unfinished_applies_are_found_in_its_own_sessions_2_8_s_too`) |
| AG33 | Direct: edits in place with recovery copies before each task; warns it can't leave out AGENTS.md | be/services/agentService.js | 6c | built (6c: before-ai checkpoint, no start when a file can't be saved, test `direct_editing_does_not_start_when_the_checkpoint_could_not_hold_a_file_the_agent_can_change`; 11g-2: Isolated / Direct chips in the Local agents tab before a session (not on Windows), 2.8's tooltip and the notice that Direct reads AGENTS.md and the other instruction files, a Direct turn's files named as changed in the project, `agent/local.rs`; snapshot `agent-local-mac`) |
| AG34 | Isolated agent stays up 5 minutes between turns; applied files become its base, rejected ones are reverted in its copy | be/services/agentSessionService.js | 6c | built (6c refresh; 11g-2: an agent waits connected 5 minutes between turns, then stops and its next turn starts it again on the same session; applied and settled files become the copy's base (`LocalSession::settle` → `rebase_change`), `agent/local.rs` `local_keep_alive`, `agent/local_review.rs`) |
| AG35 | Network per agent: Any host / Listed hosts only; Allow card for a refused host | be/services/agentNetwork.js | 6c | built (6c gate; 6f: Listed hosts only / Any host in Settings › Agents, the Allow card in the Local agents tab, `agents.allow_host`; tests `the_gate_opens_a_tunnel_to_a_listed_host…`, the local fold test) |
| AG36 | Refuses projects with links, files >50 MB, >500 MB or 10,000 files | be/services/agentSandbox.js | 6c | built (6c) |
| AG37 | Windows isolation: LPAC AppContainer, file grants, job object; no host list yet | be/services/agentSandboxWindows.js | 6d | built (6d + CI fixes: AppContainer with file grants and a job object, `spectrum-win-sandbox`, run via `sandbox/windows.rs`; Node-based agents unconfined by decision 306; tests `tests/escape.rs` on Windows) |
| AG38 | Local agents get Spectrum's tools (compile, get_log, project_map, search_text, bib_entries, bib_search, literature_search, fetch_bibtex, list_todos, suggest_todo, load_skill) on macOS | be/routes/agent.js (/mcp) | 6c | built (6c/11g-2: compile, get_log, project_map, search_text, list_todos, suggest_todo, load_skill; fin-f: the server's binary moved to its own crate `spectrum-tools` linking spectrum-references, adding bib_entries, bib_search, literature_search and fetch_bibtex through the session's gate, shipped in the Mac package beside the app; tests `the_server_offers_and_answers_the_reference_tools`, `literature_search_tries_openalex_then_semantic_scholar_then_arxiv`) |
| AG39 | Use from another agent: Offer this project's tools, copy command for Claude Code or MCP config; secret per switch-on, ends at quit | fe/editor/agent/OutsideTools.tsx, be/routes/outsideTools.js | 6c + 6e | built (fin-d: Local agents tab's Another agent button and card: Offer this project's tools switch, Claude Code command and mcpServers entry to copy; `spectrum-ai` `mcp/outside.rs` serves `OUTSIDE_TOOLS` over local Streamable HTTP, new secret per switch-on, ended by off or quit, browser requests refused; `agent/outside.rs`; test `an_outside_agent_with_the_secret_gets_the_projects_tools_and_nothing_else`; snapshot `agent-outside-*`) |
| AG40 | Profiles: OpenCode 2, Codex, Claude Agent, Gemini CLI, Antigravity, Copilot CLI, Cursor, Kimi Code, Hermes, Qoder, Pi, DeepSeek Harness, ZCode; WorkBuddy planned | be/services/agentProfiles.js | 6f | built (6f: `spectrum_ai::agents::PROFILES`) |
| AG41 | Agent found in installer folders, `/Applications`, package managers, Homebrew | be/services/agentProfiles.js | 6f | built (6f: `discover`, macOS and Windows layouts incl. npm global, winget, Scoop, Program Files) |
| AG42 | Pinned adapters installed with bundled npm (scripts off); Update needed with both versions, Update adapter then retest | be/routes/agent.js (adapter) | 6f | built (6f: `npm ci --ignore-scripts` from the pinned locks, checked against them; Node found bundled or on the system) |
| AG43 | Agent model/effort mid-session sticks; choice before start applied at open | fe/editor/agent/LocalAgentTab.tsx | 6f | built (6f: `LocalSession::set_option`; menus chosen before start go in `Start::preset`) |
| AG44 | Sign-in needed / Ended without changes / refused key named with the way back | be/services/agentSessionService.js | 6f | built (6f: `signin`, tests from recorded ACP exchanges) |
| AG45 | Persona to local agents via system prompt or first message; persona change starts a new session told the history | be/services/agentSessionService.js | 6f + 6g | built (6f: `acp::open_session` system prompt, else `session::persona_in_message`; a changed persona opens a new session told the history) |
| AG46 | Skills copied into the agent's private home before each session, marked as Spectrum's | be/services/skillService.js | 6g | built (6g `sync_agent_skills`; 6f calls it on every connect, `agents/session.rs`; test `copies_skills_into_an_agents_home_marked_as_spectrums`) |
| AG47 | MCP servers for the Spectrum agent: add by command, Check lists tools, switch on; run isolated; non-read-only tools ask first | fe/app/McpServers.tsx, be/services/mcpServers.js | 6c + 11a | built (6c engine; 11a list; 11g-2: Check runs `McpServers::check` isolated behind the gate for stdio and Streamable HTTP and pins the tools, so On works; the tools of servers that are on reach the Spectrum agent's turns, `agent/run.rs`; env, ports, hosts UI are AG48–AG50) |
| AG48 | MCP env variables in keychain/DPAPI, shown as dots, redacted; isolation names refused; change switches off | fe/app/McpServers.tsx | 6c | built (6c engine + fin-d UI: Set up › Environment variables, names with dots, × removes, NAME and masked value add or Replace, kept in Keychain/DPAPI or the 0600 file with its reason; reserved names refused by the engine; a change switches it off; `settings/mcp_setup.rs`; engine tests in `mcp/tests.rs`; snapshot `settings-mcp-*`) |
| AG49 | MCP local ports (e.g. 23119) on macOS, never Spectrum's | fe/app/McpServers.tsx | 6c | built (6c engine + fin-d UI: Set up › Ports on this computer, pills and Add port; Spectrum's own and 49152+ refused by the engine; hidden on Windows as 2.8; `settings/mcp_setup.rs`; test `typed_commands_hosts_and_ports_are_read_as_2_8_read_them`; snapshot `settings-mcp-*`) |
| AG50 | MCP host lists: npx/uvx registry hosts offered; Allow and check again; Details shows the program's error; Any host | fe/app/McpServers.tsx | 6c | built (6c engine + fin-d UI: npx/uvx/pnpm dlx/bunx/pipx registry hosts offered before the first Check (Allow / Allow both); a stopped Check names the refused hosts, each Allow, Allow and check again, Details with the program's words; Any host; hosts the agent's calls were refused listed with Allow (one shared engine); `settings/mcp.rs`, `mcp_setup.rs`, `mcp_check.rs`; test `a_downloading_command_is_offered_its_registry`; snapshot `settings-mcp-*`) |
| AG51 | Proxy for agents and MCP through Spectrum's gate | be/services/networkProxy.js | 6c + 1e | built (6c/6f: the gate goes on through the user's HTTP or SOCKS5 proxy for local agents, `agents/launch.rs`, `network/proxy.rs`; tests `a_tunnel_through_an_http_or_a_socks5_proxy…`, `the_gate_goes_on_through_the_proxy…`) |
| AG52 | Agents can't read `.env`, `.netrc`, `.npmrc`, `.pypirc`, private keys | be/services/agentSandbox.js | 6c | built (6c: Seatbelt rule, workspace reader and the agent's own tools share one list) |
| AG53 | Local agents on Windows: no Spectrum tools, no Direct; Codex/Claude Agent/Pi/ZCode unavailable | guide (Windows) | 6d | built (fin-i: one policy, `spectrum_ai::agents::policy(Platform)` in `agents/profiles.rs`, asked by launch (availability, Node unconfined / native AppContainer), the session (no tools server, a Direct choice falls back to Isolated with a quiet note), Settings › Agents (the Sandbox row says what Windows leaves out) and the Local agents tab (Direct chips hidden, Isolated with a tooltip saying why); test `windows_offers_no_direct_and_no_tools_and_runs_node_agents_unconfined_while_a_mac_is_unchanged`; snapshots `settings-agents-windows-*`, `agent-local-windows-*`; per decisions 306–307 Codex/Claude Agent/Pi/ZCode stay available on Windows, unconfined with a notice, unlike 2.8.1) |

## Review & preflight

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| RV1 | Tools › Review: a panel per check with icon, line, status and Run; Run all; Reset | fe/editor/tools/ReviewTab.tsx | 7c review & preflight | built (7c: Blueprint 7 rows with icon, brief, status and Run; Run all / Stop; Reset) |
| RV2 | Compiles first only for PDF checks and only when the PDF is stale | fe/editor/tools/reviewRun.ts | 7c | built (7c: compiles only for PDF groups when the last compile isn’t this document’s or a source file or .bib is newer than its PDF) |
| RV3 | Compile and layout checks (errors, overfull, ??, missing glyphs, rerun, duplicate destinations, page sizes, text past edge) | fe/editor/preflight/run.ts | 7c | built (7c: PDF facts via spectrum-pdf `PdfEngine::facts`) |
| RV4 | References and assets (missing entries/labels, duplicates, missing fields, bad DOIs, uncited, missing images, unreferenced floats, TexLab) | fe/editor/preflight/run.ts | 7c | built (7c: TexLab diagnostics for every file kept for the run) |
| RV5 | Privacy and blind review (secrets, `\todo`, TODO, highlights; Double-blind: `\author`, `\thanks`, acknowledgements, PDF Author) | fe/editor/preflight/run.ts | 7c | built (7c: Double-blind switch) |
| RV6 | Accessibility (title, language, tags, bookmarks, small text, textless pages, alt text, skipped headings, vague links); Tags and alt text switch; Screen reader view | fe/editor/preflight/pdfFacts.ts | 7c | partial (7c: built with the Tags and alt text switch and Screen reader view; a tagged PDF’s figure alt text isn’t read, as pdfium-render has no safe struct-tree API, so the source’s alt= keys are checked and the row says so) |
| RV7 | Submission readiness (PDF version, encryption, unembedded/Type 3 fonts, absolute paths, case-only names, image formats, file names, abstract, keywords) | fe/editor/preflight/run.ts | 7c | built (7c: Type 3 fonts as PDFium’s embedded fonts with no font file) |
| RV8 | Verify citations: Crossref/doi.org, arXiv, OpenAlex; retracted/unknown/differing with record and link; which .bib read | fe/editor/tools/ReferenceCheck.tsx, be/services/referenceCheck.js | 7 + 7c | built (7c: panel; reads the .bib files the document loads, else every one, and says which) |
| RV9 | AI review: summary, strengths, score, confidence, limits, Major/Minor/Note points with line; parts of ~160k chars with progress; Stop keeps parts | be/services/reviewService.js | 7c + 6a | built (7c: Main model through the Assistant’s source; parts of 160k characters with progress; Stop keeps the parts done) |
| RV10 | Typst and Markdown documents run their subsets | fe/editor/tools/ReviewTab.tsx | 7c | built (7c: Typst and Markdown show no Accessibility or Submission rows; their References tags) |
| RV11 | "Compile first" instead of false all-clear; unreadable PDF says why | fe/editor/tools/ReviewTab.tsx | 7c | built (7c: no compile of this document gives Compile first, never an old log; an unreadable PDF says why) |
| RV12 | Rows jump to line or PDF page; Show in PDF; Fix with AI per row or group; Dismiss; Send to agent | fe/editor/tools/ReviewTab.tsx | 7c | built (7c: jumps, page, Show in PDF, Fix with AI per row and group, Dismiss; 6e: Send to agent fills the agent workspace's message box) |
| RV13 | Status line (last run, source changed since); Copy report as Markdown; latest run kept until quit | fe/editor/tools/ReviewTab.tsx | 7c | built (7c: source changed follows edits in Spectrum only; Copy report; results kept per project until quit) |

## Versions & checkpoints

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| V1 | Checkpoints in `.spectrum`, compressed, stored once; readable by 1.10.4 as versions | be/services/versionService.js | 8 | built (8: spectrum-git history.rs, 2.8-format store) |
| V2 | Save checkpoint button and `⇧⌘S`; notice offers to name it | fe/app/EditorPage.tsx | 8 | built (11g-3: `SaveCheckpoint` ⇧⌘S, header button, palette; the toast's Name it opens the name in Tools › Versions, `workspace/checkpoints.rs`; `save_checkpoint_is_a_workspace_command`) |
| V3 | Tools › Checkpoints: list, save with label, Rename, Delete, What changed, Compare with current, Restore this checkpoint…, restore one file | fe/editor/tools/VersionsTab.tsx | 8 | built (11g-3: `checkpoints.rs` CheckpointsPanel in Tools › Versions: list by day, save with label, Rename, Delete, What changed, Compare with current, Restore…, Restore this file in the sheet; `the_sheet_reads_both_sides_and_says_when_it_cannot`, snapshots `checkpoints-*`) |
| V4 | Automatic checkpoints before AI changes, restore, template change, pull, rename, reference update | be/services/versionService.js | 8 | built (before AI `workspace/assistant.rs`/`agent.rs`; before restore `history::restore`; before pull `spectrum-git/pull.rs` (`pull/tests.rs`); rename/reference update `file_ops` F15 (`a_reference_checkpoint_keeps_the_original_files_and_text`); template change went with IM4, removed by the user) |
| V5 | Compile checkpoints at most one per 10 minutes, replacing the earlier; manual/named/Before kept | be/services/versionService.js | 8 | built (11g-3: the compile's `Reason::Compile` in `workspace/checkpoints.rs`, 10-minute rule `compiles_leave_one_checkpoint_per_ten_minutes_unless_named`) |
| V6 | Warn when a checkpoint fails or a file >50 MB is skipped | fe/app/settings.ts | 8 | built (11g-3: `compile_problem` after a compile when Settings' warning is on, each left-out file once; Save checkpoint names skipped files; `a_compile_checkpoint_warns_once_per_left_out_file`) |
| V7 | Delete automatic checkpoints older than… (Settings and Tools) | fe/editor/tools/VersionsTab.tsx | 8 | built (11a Settings + 11g-3 Tools › Versions foot menu, `history::delete_automatic`) |
| V8 | Binary files: "no preview" in compare | fe/editor/tools/VersionsTab.tsx | 8 | built (11g-3: `FileView::Binary` "Binary file — no preview."; `the_sheet_reads_both_sides_and_says_when_it_cannot`, snapshot `checkpoints-binary-*`) |

## GitHub & sync

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| G1 | Sign in with a personal access token; device-code sign-in in an OAuth build; token in `github.json`, never in the window | fe/app/GitHubSettings.tsx, be/services/githubService.js | 8 | built (8 + 11a: token in the keystore, github.json names the account; no test yet) |
| G2 | Sign out | fe/app/GitHubSettings.tsx | 8 | built (8 + 11a: Sign out in Settings › GitHub) |
| G3 | No Git install needed; commits as the account's noreply address | be/services/gitService.js | 8b GitHub sync & settings repo | built (8/8b: libgit2 with our reqwest transport; commits as the account's noreply address, named after this computer) |
| G4 | Back up: private repo named after the project, recorded with the project id; Initialise without GitHub | be/routes/github.js | 8b | built (8b: Back up to GitHub makes the private repository and records the project id; Initialise only) |
| G5 | Pull on open, back up a minute after typing stops and on leaving; quit commits, push next start | be/services/githubService.js | 8b | built (8b: `github::Hub`: pull on open, backup 60 s after the last save and on leaving, quit commits, the next start pushes) |
| G6 | Tools › GitHub: Sync, Pull, Back up… with label, Open on GitHub, ahead/behind counts | fe/editor/tools/GitHubTab.tsx | 8b | built (8b: `GitHubPanel` in Blueprint 7's rows: Sync, Pull, Back up… with a label, Open on GitHub, commits to back up / to pull, Check again) |
| G7 | What goes: sources, figures, .bib, project settings, chats, to-dos, notes, research; excluded: checkpoints, build files, compiled PDFs, key-like files, >100 MB; `.git/info/exclude`, `.gitignore` when none | be/services/mergeRules.js | 8b | built (8: `merge_rules`; 8b: left-out files named in the tab) |
| G8 | Public or shared repos: chats/to-dos/notes/research held until Back them up / Leave them out | fe/editor/tools/GitHubTab.tsx | 8b | built (8b: the Shared repository row asks Back them up / Leave them out) |
| G9 | Pull merges text by lines, settings by key, chats by message, research by search, to-dos/notes by field, after a Before pull checkpoint | be/services/mergeRules.js | 8b | built (8/8b: research sessions by search through `ResearchMerge` = spectrum-references' `merge_results`; Before pull from GitHub checkpoint) |
| G10 | Unmergeable file gets "(GitHub's conflicted copy <date>)" beside it; deletions/renames rules; mass delete asks | be/services/githubService.js | 8b | built (8/8b: conflicted copies, not doubled after a cut-short pull; many deletions ask in a sheet) |
| G11 | Files written only if unchanged since commit; branch moves last | be/services/githubService.js | 8b | built (8; 8b fixtures: a pull cut short before the branch moved) |
| G12 | To-dos, notes and Research reload after a pull | fe/app/EditorPage.tsx | 8b | built (8b: the file tree, Research, the To-dos tab and the PDF's notes read the project again after a pull, `project_data_changed`) |
| G13 | GitHub view on the projects page: Spectrum repos, Get from GitHub (clone with the project id), Link (with file/conflict counts), Open on GitHub, Public badge | fe/app/GitHubView.tsx | 8b | built (8b: Home › GitHub Sync in Blueprint 4's list rows: Get from GitHub, Link… with the preview's counts, Open on GitHub, Public badge) |
| G14 | 1.10.4 mirror records used as the merge base | be/services/mirrorService.js | 8b | built (8b: `mirror.rs`, Link's base; the record is put aside on Get from GitHub) |
| G15 | Refused: index.lock, LFS, submodules, mid-merge, detached; sync-app folders | be/routes/github.js (problems) | 8b | built (8: `refusal`; 8b: the tab's row says why, sync-app folders offer the move) |
| G16 | Offline retry every 2 minutes; Sign in again / No access / GitHub's message; Not backed up since | be/services/githubService.js | 8b | built (8b: what waited is retried every 2 min; the tab's Not backed up since row with GitHub's message and Settings › GitHub… for a sign-in) |
| G17 | Settings repo `spectrum-settings`: appearance, editor, spelling, shortcuts, personas, skills, templates, project folders, tag colours; newer value per setting wins; keys and paths never sent | be/services/settingsRepoService.js | 8b | built (8b: settings per key with the newer value winning, personas, the user's own skills, folders and tag colours; never keys or paths; fin-f: the user's own templates and edited built-ins follow through `templates/<id>/` as 2.8's syncTemplates, run after each pull and every template save, upload, delete or restore; spectrum-core `Templates::sync_shared`, tests in `template/share/tests.rs` e.g. `changed_on_both_the_newer_save_wins`, `one_id_made_apart_keeps_both`) |
| G18 | Use the same settings on each computer (per-machine settings files); This computer's name | be/services/presenceService.js | 8b | built (8b: `settings/<machine id>.json` per computer; This computer's name in Settings › Projects, `computer.json`) |

## Settings (19 panes)

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| S0a | Settings sheet `⌘,` with 5 groups, coloured pane icons | fe/app/SettingsSheet.tsx, fe/app/settingsNav.ts | 11a Settings window | built (11a: a full-window Settings over the screen, Cmd/Ctrl+, , palette, sidebars' Settings row; 5 bands, line icons) |
| S0b | Search box finds a pane by name or by a setting label | fe/app/settingsNav.ts | 11a | built (11a: index collected from the rows, their choices and sections' labels) |
| S0c | App settings from 2.8's localStorage migrated into `DATA_DIR/settings.json` | fe/app/settings.ts | 1e first-run & migration | built (1e: read once from WebKit/WebView2 storage; other keys kept in legacy-storage.json) |
| S0d | `.env` in the data dir for model settings; app settings win | be/services/llmService.js | 6a | built (11g-2: `SPECTRUM_LLM_ENDPOINT`/`_API_KEY`/`_MODEL` from the environment or `DATA_DIR/.env` fill what settings leave empty, key and model only for that host; `spectrum-ai/src/roles.rs`, test `the_dot_env_model_fills_only_what_settings_leave_empty`) |
| **Appearance** | | | | |
| S-AP1 | Theme System/Light/Dark | fe/app/appearance.ts | 0b + 11a | built (11a; saved, read at start) |
| S-AP2 | Accent colour: follow macOS, Spectrum (wheel), Blue, Purple, Pink, Red, Orange, Yellow, Green, Graphite, custom | fe/app/appearance.ts | 0b + 11a | built (11a: 2.8's colours; 2.8's "system" is Calm Slate, the plan's tokens; Custom #rrggbb) |
| S-AP3 | Colour style Spectrum/Simple | fe/app/appearance.ts | 0b + 11a | built (11a) |
| S-AP4 | Logos: line marks or full logos | fe/app/settings.ts | 11a | built (11a: Full draws the line marks in the AI band's colour, since 3.0 ships no full logos) |
| S-AP5 | See-through window (Liquid Glass/frosted) with Clarity; solid under Reduce transparency | tauri/src/main.rs (follow_glass) | 0b + 11a | built (11a glass + Clarity; codex ax4: solid under Reduce transparency, `LookPrefs::canvas_alpha`) |
| S-AP6 | PDF page colour for light and dark | fe/app/settings.ts | 4a + 11a | built (11a rows; 4a colours) |
| **Shortcuts** | | | | |
| S-SH1 | Every shortcut listed by group; click and press keys; Delete removes; Escape cancels | fe/app/shortcuts.ts | 2e + 11a | built (11a: record by click, Escape cancels, Delete/Backspace removes) |
| S-SH2 | Clashes marked; system shortcuts refused; canvas key clashes explained | fe/app/shortcuts.ts | 2e | built (11a: clashes marked in words, system and fixed keys refused with 2.8's messages; tool keys in Diagram composer) |
| S-SH3 | Fixed shortcuts listed (find, undo, redo, settings, LSP keys, Esc Tab) | fe/app/shortcuts.ts | 2e | built (11a) |
| S-SH4 | Restore all defaults; Dvorak/Colemak match labelled keys | fe/app/shortcuts.ts | 2e | built (11a: Restore all defaults, `settings/shortcuts.rs`, `shortcuts_record_refuse_and_clash`; Dvorak/Colemak labelled keys are a hand test) |
| **System & Network** | | | | |
| S-SY1 | Proxy found from the field, macOS network settings or shell variables; shown with source, credentials hidden; Save/Clear | fe/app/ProxySettings.tsx, be/services/networkProxy.js | 1e | built (11a: typed proxy saved and used at once, the one in use shown with its source, credentials masked) |
| S-SY2 | Tools check, Folders, Check again | fe/app/SettingsSheet.tsx | 3e | built (11a: 3e's system check with Check again; folders) |
| S-SY3 | About with version and Licences page | fe/app/Licences.tsx | 11a | built (11a: About with version; Licences sheet from THIRD_PARTY_NOTICES.md) |
| S-SY4 | Show the setup page again | fe/app/SettingsSheet.tsx | 1e | built (11a) |
| S-SY5 | Tell me when a newer Spectrum is out | fe/app/settings.ts (updateCheck) | 10a | built |
| **Editor** | | | | |
| S-ED1 | Insert `\cite` after adding a reference | fe/app/settings.ts | 7b | built (Auto-insert \cite) |
| S-ED2 | Typing: Continue lists, Close maths delimiters | fe/app/settings.ts | 2d | built (11a rows, applied live) |
| S-ED3 | Show the maths at the cursor | fe/app/settings.ts | 2d | built (11a row, applied live; fin-g: off by default in 3.0.0, a 2.8 file's own value kept, `the_maths_preview_is_off_unless_a_file_turned_it_on`) |
| S-ED4 | New to-dos go | fe/app/settings.ts | 11c | built (11a: the choice; 11c: to-dos follow it) |
| S-ED5 | Jump between source and PDF: double-click switch, highlight colour (accent/yellow/green/pink/blue/custom), seconds; PDF follows the open file | fe/app/settings.ts | 4b | built (11a rows in `settings/catalogue.rs`, read by `pdf_extras.rs::follow_open_file` and `jump.rs`; `every_2_8_setting_has_a_row`, `settings_round_trip_through_the_rows`) |
| S-ED6 | Font, size, keys, light/dark themes, colours | fe/app/settings.ts | 2e | built (11a: font, custom font, size, keys, light/dark themes, per-role colours per mode, applied live) |
| **Engines** | | | | |
| S-EN1 | Open Logs on failure; Underline boxes | fe/app/settings.ts | 3d | built (11a rows; 3d reads them) |
| S-EN2 | LaTeX tab: compiler, auto compile, error handling, bib tool, draft, precompile, syntax check, live output per engine, TeX folder, xjyutping folder | fe/app/SettingsSheet.tsx | 3d + 11a | built (11a: every compile default, live output per engine, TeX and xjyutping folders) |
| S-EN3 | Typst tab: default version, install/remove versions, Tinymist | fe/app/SettingsSheet.tsx | 3e | built (11a: default version, download/remove each version with progress, Tinymist) |
| S-EN4 | Markdown tab: PDF engine, pandoc download | fe/app/SettingsSheet.tsx | 3e | built (11a: PDF engine, Pandoc found/download/remove) |
| S-EN5 | Changed for this project marker vs defaults | fe/app/SettingsSheet.tsx | 3d | built (2.8 marked a project's own choice in the compile menu, as `compile_menu.rs` "(this project)"; the Skills pane's "Changed for this project" is `settings/skills.rs`) |
| **Spelling & grammar** | | | | |
| S-LA1 | Languages list with search, Add a language, Download per dictionary, project list (Give this project its own list / Use my list) | fe/app/SettingsSheet.tsx | 5d | built (5d: list with search, Download per dictionary, Make first, Remove, You / This project, Remove unused dictionaries) |
| S-LA2 | Check spelling as you type; English grammar Harper/LanguageTool; style suggestions; serial comma | fe/app/settings.ts | 5d | built (11a rows; checks re-run on change) |
| S-LA3 | LanguageTool download/remove | fe/app/SettingsSheet.tsx | 5d | built (Off / On this computer, Download with progress and Cancel, Remove) |
| S-LA4 | Your dictionary: add/remove words | fe/app/SettingsSheet.tsx | 5d | built (11a: add, click to remove, DATA_DIR/dictionary.txt) |
| **Snippets** | | | | |
| S-SN1 | Create/Edit/Delete snippets, Works in, Reset to defaults | fe/app/SnippetsPane.tsx | 2d | built (11a: create, edit (name, trigger, works in, body), delete, reset to defaults) |
| **Diagram composer** | | | | |
| S-DC1 | Canvas background, grid every N, dark canvas, minimap, tool keys | fe/app/settings.ts | 9b | built (11a: the settings; 9b: the composer reads them and its canvas controls write them) |
| S-DC2 | New drawings: symbols from other packages, BMD side, Mohr shear axis, vector names, diagram fills/opacity, siunitx | fe/app/settings.ts | 9c/9d | built (11a: every new-drawing row; each read by its studio's `new_style` through `ComposerDefaults`: symbols from other packages, BMD side, Mohr shear axis, vector names, structure diagrams' on/fill/opacity, siunitx; tests `a_new_drawing_takes_the_shear_axis_from_settings`, `the_style_changes_the_view_the_diagrams_and_the_units`, `typed_values_are_siunitx_by_default`) |
| S-DC3 | University styles switches | fe/app/settings.ts | 9c | built (11a: MU Style switch; 9c: its parts leave the parts list) |
| **Projects** | | | | |
| S-PR1 | Open Spectrum on; project switcher opens at; default folder (sync folders refused) | fe/app/SettingsSheet.tsx | 1d | built (11a: Open Spectrum on, switcher, default folder typed or chosen; a folder in a sync app is refused) |
| S-PR2 | Opening files: default app per kind on macOS (LaTeX, .bib, other TeX, Typst, Markdown) | fe/app/SettingsSheet.tsx, tauri/src/main.rs | 10a | built (macOS switches; Windows shows each kind's state and how to choose Spectrum) |
| S-PR3 | Your other computers: same settings on each, this computer's name | fe/app/SettingsSheet.tsx | 8b | built (11a: Use the same settings on each computer; 8b: This computer's name) |
| **Checkpoints** | | | | |
| S-CP1 | On compile, warn on failure, before every apply, clearing out | fe/app/settings.ts | 8 | built (11a: the three switches; Clearing out deletes automatic checkpoints older than a week/month/three months/a year in every project) |
| **GitHub** | | | | |
| S-GH1 | Account sign-in/out, token, device code steps; settings repo switch; Sync settings now | fe/app/GitHubSettings.tsx | 8 + 8b | built (11a: device sign-in with code, token, sign out, settings repository switch; 8b: Sync settings now, `settings/people.rs` `sync_settings_now`) |
| **Providers** | | | | |
| S-PV1 | Connected and available providers; connect once with key, endpoint, region; Edit, Disconnect (waits for running models) | fe/app/ProvidersPane.tsx | 6a + 11a | built (11a: Connected cards with marks, Available list, connect with key/endpoint/region, Edit, Disconnect blocked while a model runs on it) |
| S-PV2 | Test connection: model list, no message sent, plain-language failure reasons | fe/app/connectionTest.ts, be/routes/llm.js | 6a | built (11g-2: Test connection under an open provider asks only for its model list with the saved key (OpenRouter and Ollama Cloud's key checked at their free key and balance requests), plain-language answers, listed models join the menus; `spectrum-ai` `connection_test.rs`, tests `a_server_is_asked_for_its_list_only` and two more; snapshot `settings-providers-test`) |
| S-PV3 | Custom endpoint / Other (OpenAI-compatible, plain http needs no key); Ollama with Refresh; Ollama Cloud | fe/app/ProvidersPane.tsx | 6a | built (11a: custom endpoint, Ollama without key; 11g-2: Settings › Models asks a live provider (Ollama, Ollama Cloud) for its models and lists them, with Refresh, `providers_view.rs` `refresh_live` over `list_live_models`) |
| S-PV4 | Keys in Keychain/DPAPI with `spectrum-key:` refs; fallback to settings with reason | fe/app/keys.ts, be/services/keyStore.js | 1b | built (11a: keys typed in Settings go to the keystore) |
| S-PV5 | Keys sent only to the address they were entered for | be/services/providers.js | 6a | built (11a: a key is written only where its host is) |
| **Models** | | | | |
| S-MO1 | Default roles: main, quick, vision; each may use another provider | fe/app/ModelsPane.tsx | 6a + 11a | built (11a: main, quick, vision, each from any connection) |
| S-MO2 | Reasoning effort Off–Max, only the model's levels; Recommended | fe/app/ModelsPane.tsx | 6a | built (11a: the main model's own levels, Recommended) |
| S-MO3 | Models in the menus switch (model in use can't be switched off); search across providers | fe/app/ModelsPane.tsx | 11a | built (11a + DeepSeek 9e18c362: filter across providers, `matches_model_filter` in `settings/providers_view.rs`) |
| S-MO4 | Prices per model in 14 currencies; models.dev auto prices every 6 h, Update now, off switch; local models never priced | fe/app/ModelsPane.tsx, be/services/modelsDev.js | 6a + 11a | built (11a + DeepSeek 9e18c362: prices in 14 currencies, `spectrum-core/src/settings/currency.rs`; tests) |
| S-MO5 | Context length shown | fe/app/ModelsPane.tsx | 11a | built (deepseek t4-smo5: models.dev `limit.context` on each model row, `providers_view.rs`) |
| **Agents** | | | | |
| S-AG1 | Agent cards: logo, status chip (Supported/In progress/Untested), program found, Test, sign-in command, key, adapter, next step | fe/app/AgentSettings.tsx | 6f | built (6f: `settings/agents.rs`) |
| S-AG2 | Advanced: program, launcher arguments, runtime folders; import login files; Codex key vs ChatGPT login | fe/app/AgentSettings.tsx | 6f | built (6f) |
| S-AG3 | Network per agent; local-port switch for OpenCode 2 and Antigravity | fe/app/AgentSettings.tsx | 6f | built (6f; Windows can’t hold an agent to a list, so it says so) |
| S-AG4 | MCP servers section; Automations | fe/app/McpServers.tsx | 6c + 6e | built (11a + 11g-2 + fin-d: MCP servers as cards with status chip, Check, On, Set up, Remove (confirm), what Check found (read-only or asks first), variables, ports and host list (AG48–AG50), add row with hosts; Automations switches; `settings/mcp.rs`, `mcp_setup.rs`; snapshot `settings-mcp-*`) |
| **Personas** | | | | |
| S-PE1 | Default instructions; personas with name, colour, instructions; Create/Edit/Delete/Reset; four starters | fe/app/SettingsSheet.tsx, fe/editor/personas.ts | 6g | built (11a: default instructions; personas create/edit/delete/reset, four starters; 6g: starters from spectrum-ai, picker in the Assistant) |
| **Skills** | | | | |
| S-SK1 | Skills in groups with search; card shows author, licence, version, files, script needs | fe/app/SettingsSheet.tsx, be/services/skillService.js | 6g | built (6g) |
| S-SK2 | Switch per skill for All projects / This project | fe/app/skills.ts | 6g | built (6g) |
| S-SK3 | Create skill, Add folder (regular files only), Duplicate built-in, file browser editing, Delete | be/routes/skills.js | 6g | built (6g) |
| S-SK4 | Share skills with other agents (`~/.agents/skills`, `~/.claude/skills`, only where present) | be/routes/skills.js (share) | 6g | built (6g) |
| S-SK5 | 19 bundled skills (12 K-Dense, 7 Spectrum) with licences | skills/manifest.json | 6g | built (6g: seeded with manifest and licence files; packaged by package-mac) |
| **Search & Web** | | | | |
| S-SW1 | Default search, connections with keys, SerpApi engine, research keys and emails (OpenAlex, NCBI, Unpaywall), search model | fe/app/SettingsSheet.tsx | 7b + 11a | built (11a + DeepSeek decea1d9: a key row per search provider in `searchProviderKeys`; `settings/tests.rs`) |
| **Zotero** | | | | |
| S-ZO1 | Status, Allow in Zotero…, collections, citing, completion switch | fe/editor/ZoteroCite.tsx | 7b | built (status, Allow, forget, Check again in Settings › Zotero (11a); collections and citing in Research › Zotero (7b); the completion switch `zoteroCompletion` now drives `\cite` completion, fin-c `workspace/library.rs`) |
| **Document parsers** | | | | |
| S-DP1 | Parser choice and per-parser endpoint/key/app ID, Other protocol | fe/app/parsers.ts | 11b | removed (user, 29 Nov) |

## OS integration

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| OS1 | Single instance: a second launch or file open goes to the running app | tauri/src/main.rs | 10a | built (macOS socket in the data folder, Windows named pipe) |
| OS2 | Window size and position remembered | tauri/src/main.rs (window_state) | 10a | built (`DATA_DIR/window-state.json`, same display) |
| OS3 | File associations: .tex/.ltx/.bib (owner), .sty/.cls/.clo/.dtx/.ins/.bst/.bbx/.cbx/.lbx/.dbx, .typ, .md/.markdown (alternate); PDFs never | tauri/tauri.conf.json | 10b / 10c | partial (macOS: packaged plist associations and handler ranks verified, PDF excluded; Windows pending; 10c: Windows per-user registration and removal built, Explorer hand test pending) |
| OS4 | Claims default app for TeX/.bib on first macOS launch; per-kind switches; previous app restored when released | tauri/src/main.rs (claim_defaults) | 10a | built (release builds; 2.8's marker and previous-apps files) |
| OS5 | Opened files (Finder/Explorer, Open With) open in their project | tauri/src/main.rs (RunEvent::Opened) | 10a | built |
| OS6 | App menu with Quit flushing unsaved editors first | tauri/src/main.rs (quit, flush) | 10a | built (macOS menu bar; Cmd+Q, the close button, Dock Quit) |
| OS7 | Composer windows numbered (diagram, diagram-2…) | tauri/src/main.rs | 9b | built (9b: a window per diagram, found by the file it shows; GPUI windows have no labels) |
| OS8 | Full-screen tracking (layout adjusts) | tauri/src/main.rs | 10a | built (the title bar drops the traffic-light room in full screen) |
| OS9 | Splash while starting | tauri/tauri.conf.json (splash) | 10a | built (replaced: no server to wait for; the window opens in Spectrum's colours) |
| OS10 | Native folder and file pickers | fe/app/desktop.ts | 1c | built (1c: system folder picker via GPUI's prompt_for_paths) |
| OS11 | Bin / Recycle Bin for deletes | be/routes/projects.js (trash) | 1c | built |
| OS12 | Liquid Glass app icon on macOS 26; Fluent icons on Windows; SF Symbols on Mac | fe/app/Icon.tsx | 10b / 0b | not started |
| OS13 | Windows: per-user installer, no admin, Start menu, `%APPDATA%\com.beyond3345.spectrum` | src-tauri (NSIS) | 10c | built (10c: per-user setup and offline servicing, Windows hand test pending) |
| OS14 | Mac DMG layout, ad-hoc signing, hardened runtime, macOS 13.5+ | tauri/tauri.conf.json | 10b | partial (beta: `cargo xtask package-mac` builds the app and DMG, ad hoc or Developer ID with the hardened runtime, 13.5+, checksummed updater archive and seven package probes; custom Finder layout and notarisation deferred: 10b; beta: `cargo xtask package-mac` builds the app and DMG, ad hoc or Developer ID with the hardened runtime, 13.5+, document types; no Finder window layout, notarising: 10b) |
| OS15 | Links open in the default browser | tauri plugin opener | 10a | built (`cx.open_url`) |
| OS16 | Data dir `com.beyond3345.spectrum`, Windows `Ctrl` for `⌘` key labels | — | 1a / 2e | built (paths) |

## Update notice

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| U1 | Check GitHub's latest release with a HEAD request, nothing about the user sent; setting turns it off | be/services/updateService.js | 10a | built |
| U2 | At startup and every 6 h; success cached 6 h, failure retried after 30 min and never cached as "no update" (fix) | REWRITE_V3_PLAN | 10a | built |
| U3 | Semver comparison; betas notify betas only | REWRITE_V3_PLAN | 10a | built |
| U4 | Pill in the title bar and card on Home (2.8.1: projects page only) | fe/app/UpdateNotice.tsx | 10a | built |
| U5 | Check for updates in the palette and About | REWRITE_V3_PLAN | 10a | built |
| U6 | Open the release page in the default browser (2.8.1's link didn't open; fix) | fe/app/UpdateNotice.tsx | 10a | built |
| U7 | Not now hides that version | REWRITE_V3_PLAN | 10a | built (the pill's Not now; Home's Later hides the banner for a day) |
| U8 | Signed `latest.json` (Ed25519 + SHA-256); a bad or missing signature falls back to the release page | Blueprint 14 | 10e (+10b/10c release side) | built (signed manifest verified before parsing; missing or bad → release page) |
| U9 | Update sheet: versions, verified mark, What's new, progress, Skip this version, Release page, Restart to Update | Blueprint 14 | 10e | built |
| U10 | Sage pill before Compile and Home banner (Later = 24 h) lead to the sheet | Blueprint 14 | 10e | built |
| U11 | macOS self-update: staged `.app.tar.gz`, flush, helper swaps the bundle atomically with rollback, relaunch; DMG/translocated/read-only → open the DMG | Blueprint 14 | 10e | built (DMG/translocated/read-only → Release page with "Move Spectrum to Applications"; not hand-tested on a real install) |
| U12 | Windows self-update: setup `--update --pid --silent`, per-user, no UAC, relaunch | Blueprint 14 | 10e + 10c | partial (app side built; the setup's `--update` is 10c's; 10c: setup CLI, process wait and relaunch built, 10e updater integration pending) |
| U13 | Downloads made in-app (no quarantine / Mark of the Web), resumable, verified before running | Blueprint 14 | 10e | built |

## Command palette & toasts

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| CP1 | Command palette `⇧⌘P` lists every shortcut command and menu item, Tools tabs and Settings panes, with shortcuts and checks | fe/app/CommandPalette.tsx, fe/app/commands.ts | 1c (+ every session adds its commands) | built (deepseek palette: `Settings: <pane>` ×18 and `Tools: <tab>` rows; `every_settings_pane_has_a_palette_row`, `every_tools_tab_has_a_palette_row`) |
| CP2 | Fuzzy match favouring word starts | fe/app/commands.ts | 1c | built (nucleo) |
| CP3 | Toasts with an action (Undo, Name it) | fe/app/Toast.tsx | 1c | built (11c `show_undo`; 11g-3 `spectrum_ui::show_action` for Save checkpoint's Name it) |
| CP4 | Confirm dialogs with destructive red OK | fe/app/Dialogs.tsx | 1c | built |

## First-run, migration & network

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| FR1 | Setup page on a computer's first start: TeX used, model (optional), first project from template or folder; Set up ticks; Skip/Continue | fe/app/FirstRunPage.tsx, fe/app/firstRun.ts | 1e first-run & migration | built (1e: first_run.rs steps, Skip/Continue, Templates→gallery; no test yet) |
| FR2 | Never shown to someone updating; reopens if quit while open | fe/app/firstRun.ts | 1e | built |
| FR3 | Proxy used for everything Spectrum reaches on the internet | be/services/networkProxy.js | 1e | built (fin-b: `spectrum_core::net::http_client` in core, git, checkers, compile; `net::SharedClient` rebuilt on a proxy change for spectrum-ai (LlmClient, PriceCache/models.dev, MCP by URL) and spectrum-references (`Http`: every source, Zotero, DOI/Crossref, downloads); spectrum-convert has no client of its own (pandoc comes through spectrum-compile, the tidying through LlmClient); PAC not read, as 2.8; tests `http_client_goes_through_the_proxy_in_use_with_its_password`, spectrum-ai and spectrum-references `tests/proxy.rs` with a stand-in proxy) |
| FR4 | 1.10 → 2.0 mirror stop (still read as the merge base; the notice is removed) | be/services/mirrorService.js | 1d / 8b | built (codex ax4: live 1.10 mirror refused with 2.8's notice, `project/mirror.rs`; `detects_a_live_mirror_without_touching_its_record_or_base`) |

## Accessibility & language

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| AX1 | Australian English UI copy ("Bin", "colour") | all | every session; checked in 11e | built (fin-e: copy audited across every crate, the agent review's Bin now Recycle Bin on Windows (`file_ops::BIN`); lint `spectrum-xtask/src/ui_lint.rs` `copy_is_australian_english`) |
| AX2 | Every icon button labelled for screen readers (2.8 used aria-label throughout) | fe/** | 11e accessibility & copy pass | built (fin-e: spectrum-ui `IconLabel` (role Button + `aria_label`, tooltip), `IconButton` named by its tooltip, `Segmented::icon_item(icon, name)`, `icon_menu_button` for glyph triggers; PDF, find bar, Home, workspace, review, Assistant and agent controls named; lint `ui_lint::icon_only_controls_are_named`) |
| AX3 | Full keyboard operation: menus, palette, review keys, to-do moves without a mouse | fe/editor/TodosList.tsx, fe/editor/HunkReview.tsx | 11e | built (fin-e: the Assistant's review bar J K A R E Esc (`assistant/review.rs`, `workspace/assistant/review.rs`; `the_review_keys_move_accept_edit_and_reject_without_a_mouse`), the agent review's Esc / ⌘↩ in an edit and local agents' J K A R (`agent/review.rs`, `local_review.rs`; `the_review_keys_work_without_a_mouse`), the palette's ↑ ↓ ↩ Esc Tab (`the_palette_works_from_the_keyboard`), Home's arrows, Home/End, ↩, Space (`home/keys.rs`; `the_arrows_move_over_the_grid_as_2_8s_did`); menus and to-dos from deepseek-ax3 (`MenuNav`, `todos/nav.rs` tests)) |
| AX4 | Reduce transparency gives solid surfaces | fe/styles | 0b + 11e | built (codex ax4: macOS/Windows Reduce transparency read in `settings/apply/transparency.rs`, opaque tokens; `reduced_transparency_resolves_every_surface_and_calm_state`) |
| AX5 | Windows shortcut table (`Ctrl`, `Alt`, F3, `Ctrl+Y`) | fe/app/shortcuts.ts | 2e | built (2e: Ctrl for Mod, Alt alternatives, F3 / Shift+F3, Ctrl+Y, ⇧⌥P preview) |
| AX6 | Typst templates export as PDF/UA-1 with `alt-text.typ` for equations | templates/typst-* | 1d + 3d | built (`runner/typst/export.rs` `TypstExport::PdfUa`, Compile menu "PDF/UA-1 (accessible)"; `export_arguments_match_2_8`, `every_typst_template_compiles_offline_with_typst_0_15_1_as_pdf_ua_1`) |

## On-disk compatibility

| # | Feature | 2.8.1 source | 3.0.0 session | Status |
|---|---|---|---|---|
| DK1 | Reads 2.8's data dir and project registry without loss | be/services/projectService.js | 1a | built |
| DK2 | `project.json` read/written as 2.8 (1.10.4 still opens projects) | be/services/projectService.js | 1a | built |
| DK3 | `.spectrum/settings.json` keeps unknown keys; atomic writes | be/services/projectSettings.js | 1a | built |
| DK4 | API keys from 2.8 (Keychain service names, `keys.dpapi`) still read | be/services/keyStore.js | 1b | built (crate tests) |
| DK5 | `trusted-projects.json` format | be/services/trustService.js | 3b | built |
| DK6 | SyncTeX cache location and code-page decoding | be/services/synctex.js | 3c | built (legacy 1.4/1.7 caches not read, decision 33) |
| DK7 | `.spectrum/todos`, `.spectrum/notes`, `.spectrum/research`, chats, todo groups | be/routes/*.js | 11c / 7b / 6b | built (11c: `.spectrum/todos`, `.spectrum/notes` and todo groups, `spectrum-core/src/todos.rs`, tests `notes_round_trip`, `groups_live_in_project_settings`; 7b: `.spectrum/research` sessions and claims; 6b/11g-2: `.spectrum/chats`, `a_chat_is_kept_with_its_model_and_opened_again`) |
| DK8 | Checkpoint store compatible with 2.8 and 1.10.4 | be/services/versionService.js | 8 | built (8: history.rs reads and writes 2.8's format) |
| DK9 | `github.json`, `zotero.json`, settings repo clone, `.git/info/exclude` | be/services/githubService.js | 8b / 7 | built (8/8b: `github.json`, the settings repository's clone in `DATA_DIR/settings-repo`, `.git/info/exclude`; `zotero.json` is session 7's) |
| DK10 | Agent memory, sessions, transcripts, instruction approvals on this computer | be/services/agentMemory.js | 6c / 6g | built (6c: run folders, journals, the MCP list; 6e: Spectrum agent transcripts in `.spectrum/chats`; 6g: memory and instruction approvals; 11g-2: local sessions' transcripts in `DATA_DIR/agents/runs/<id>/history.json`) |
| DK11 | Composer diagram files with trailer, composer settings blobs | fe/diagram/fileFormat.ts | 9b | built |
| DK12 | `models-dev.json` cache | be/services/modelsDev.js | 6a | built |
| DK13 | Snippets, personas, project folders, tag colours parsed from settings (raw JSON until then) | fe/app/settings.ts | 2d / 6g / 1d | built (2d `clean_snippets`, 6g `personas()`, 1d `ProjectFolders::clean` and typed tag colours; tests `loading_checks_each_snippet`, `reads_2_8_personas_and_seeds_starters`) |
| DK14 | Per-machine shared settings files and `.spectrum/open/<machine>.json` names | be/services/presenceService.js | 8b | built (8b: `settings/<machine id>.json`, `.spectrum/open/<machine>.json` names read to tell conflicted copies) |
| DK15 | Templates edited by the user and their own templates kept across updates | be/services/templateService.js | 1d | built |

## Removed in 2.8.x (not targets, kept for the record)

Image to LaTeX and Table to chart (removed in 2.8.0; Plot imports tables instead), 1.10 cloud sync (Sync to,
Download, Cloud projects view, presence banner; replaced by GitHub in 2.0), Get started on Home (2.6.4, replaced by
the setup page). Their removal is 2.8.1 behaviour; nothing to rebuild.

## New sessions proposed by this file

| Session | Scope |
|---|---|
| 1d projects page & templates | Home folders, tags, archive, customise folder, thumbnails, project menus, template gallery and editing, Typst Universe, zip/arXiv import UI, project switcher |
| 1e first-run, settings migration & proxy | Setup page, moving 2.8's localStorage settings into `settings.json`, the network proxy finder and gate used by every crate |
| 2f Insert menu & floats panel | Insert (+) per language, Insert figure and Insert table cards, pasted/dropped images, package additions |
| 3d compile extras | Decision 65's list plus the compile menu, Recompile all/from scratch, figure preview, live output, Logs tab, Typst export formats, Mermaid in Markdown |
| 3e engine downloads & system check | Typst versions, Tinymist, pandoc and Biber downloads; the Tools check and Python/ddgs |
| 4c PDF extras | Two-page view, PDF sidebar (Contents/Pages), presentation mode, per-document page memory, layout memory, Download, Typst Live, Markdown preview |
| 5d languages & grammar panel | Language list and detection, dictionary catalogue downloads, LanguageTool install and server, Check grammar panel, ignored rules, project dictionary |
| 6e agent workspace UI | Both tabs' shell, transcript cards, plan/questions, chips, pictures, usage row, changes tray and hunk review, Send to agent, automations, outside-tools switch |
| 6f local agents & adapters | Agent profiles, discovery, adapter install/update, Settings › Agents cards, sign-in and refusal handling |
| 6g personas, skills & memory | Personas, skills (bundled, own, sharing, per-project switches), AGENTS.md and other instruction-file approvals, project memory |
| 7b research, references & Zotero UI | References mode cards, Research tab and sessions, claims ledger, Zotero cite/completion/collections UI, Search & Web pane |
| 7c review & preflight | Tools › Review: the six checks, AI review, reporting and handoffs |
| 8b GitHub sync & settings repo | Repo backup/pull/merge engine, conflicted copies, GitHub view, settings repository, sync-folder refusals |
| 9c composer: circuits & general drawing | circuitikz parts and templates, MU Style, symbol sets, Annotate and fluid/materials tools |
| 9d composer: structures, vectors & forms | Structures solver and drawing, vector diagrams, form presets (Mohr, fluids, conics, transformations) |
| 9e composer: plots, flow, tikz-cd, Mermaid | pgfplots with table import, Venn, TikZ/fletcher flowcharts, tikz-cd, Mermaid |
| 11a Settings window | The Settings sheet with its 19 panes, search and the panes no feature session owns (Appearance, Models list, About/Licences) |
| ~~11b import, export & template transfer~~ | Removed by the user (29 Nov): Change template, PDF parsers and Export to Word are not rebuilt |
| 11c to-dos & PDF notes | To-do list with groups, colours, highlights, drag; PDF sticky notes |
| 11d document insights | The insights panel with counts, numbers and pages, metadata, texcount |
| 11e accessibility & copy pass | Screen reader labels, keyboard paths, reduce transparency, Australian English copy check across every screen |


## Added by the blueprint (29 Nov, second update)

New 3.0.0 requirements beyond 2.8.1. Same rules: tick when built, never delete.

| ID | Feature | Source | 3.0.0 session | Status |
|---|---|---|---|---|
| N1 | Line icons (92 SVGs) everywhere; coloured dots only for tags and status | blueprint addendum | 1f, every UI session | built (1f: the 92 line icons, SpectrumIcon, the shell) |
| N2 | Files tree keeps collapsible folders (`diagrams/`, `figures/`, subfolders) | blueprint addendum | 1f | built |
| N3 | Command palette pill in the workspace and Home headers | blueprint addendum | 1f | built |
| N4 | Projects Home sidebar: nested folder tree with counts, Archived row, Tags, Sources | Blueprint 4 | 1d | built |
| N5 | Template style-guide audit (LATEX_STYLE 14 points, TYPST_STYLE 12 points) + templates tests in Rust CI | blueprint addendum | 1d | built |
| N6 | First run: 3 engine cards, 2 AI cards, first project | Blueprint 11 | 1e | built |
| N7 | Auto-sweep external compiler files into `.spectrum/tex-build/` on open/refresh (`autoTidyAuxFiles`, default on) | blueprint Phase 1 | 1e | built (Settings › Projects toggle is 11a) |
| N8 | Research: 8 more zero-key sources (DBLP, Europe PMC, INSPIRE-HEP, DOAJ, ERIC, HAL, DataCite/Zenodo, Open Library) | blueprint Phase 7 | 7, 7b | built |
| N9 | Research: 5 optional key sources (NASA ADS, CORE, IEEE Xplore, Springer Nature, Scopus), keys in keystore | blueprint Phase 7 | 7, 7b | built |
| N10 | Pinned source pills (`researchPinnedSources`) in Settings › Search & Web, + Sources popover, discipline presets | blueprint Phase 7 | 7b, 11a, 11f | built (pills, popover, presets, pin in Research; Settings › Search & Web (11a); Research's Pin in Settings opens it (11f)) |
| N11 | Reference Helper: entry-type picker and BibLaTeX (default) / BibTeX toggle on the draft card | Blueprint 6B | 7, 7b | built |
| N12 | Settings › Appearance: Accent colour (Calm Slate default), Provider & agent marks (Line / Full) | Blueprint 3 | 11a | built (11a) |
| N13 | Composer studio: Circuits (snap grid, wire routing, sub-circuits, siunitx default, CircuiTikZ + CeTZ/Zap) | Blueprint 9A | 9c | partial (9c: the grid, pins that pull, wire routes, siunitx by default, CircuiTikZ; not reusable sub-circuits or a Typst CeTZ/Zap output: both are the plan's additions beyond 2.8.1, and Zap isn't in the offline Typst package cache, so its output can't be previewed or tested here) |
| N14 | Composer studio: Structures & Mechanics (beams, trusses, reactions, AFD/SFD/BMD, Mohr, fluid statics) | Blueprint 9B | 9d | built (9d) |
| N15 | Composer studio: Maths & Geometry (vectors, constructions, conics, matrix warp, Venn, commutative diagrams) | Blueprint 9C | 9d | built (9d: vectors, constructions, conics, matrix warp; 9e: Venn and commutative diagrams) |
| N16 | Composer studio: Plots & Data (CSV preview, 9 series, Bode, groupplot, 3D, histograms, annotations) | Blueprint 9D | 9e | built (9e: Plots & Data studio, `studios/plots`, incl. table import and curve annotations) |
| N17 | Composer studio: Graphs & Flow (flowcharts, state machines, block diagrams, swimlanes → TikZ/Fletcher/Mermaid) | Blueprint 9E | 9e | built (9e: Graphs & Flow studio, `studios/graphs`: TikZ, Fletcher, Mermaid) |
| N18 | Every 2.8.1 `spectrum-diagram v1` file (including form, tikzcd, fletcher, Mermaid, plain TikZ modes) opens in its parent studio | blueprint Phase 9 | 9b–9e | built (9b–9e: every 2.8 fixture and gallery starter, every mode incl. form, tikz-cd, fletcher, Mermaid and plain TikZ, opens drawn in its studio; asserted in `session/tests.rs` `every_2_8_file_round_trips_byte_for_byte_when_nothing_changed`, `studio.rs` `every_legacy_mode_has_a_parent_studio`) |
| N20 | No version in title bars: Spectrum mark + "Spectrum" top-left; version in the Settings row of both sidebars | blueprint addendum | shell follow-up (next shell session) | built (4b: workspace; 1d: Home's title bar and Settings row) |
| N21 | Composer two-way Code ↔ Canvas sync with verbatim passthrough of unknown lines (fixes 2.8.1's detach) | blueprint Phase 9 | 9b–9e | built (9b–9e: `session.rs` keeps the lines each studio's `parse` doesn't read as raw blocks, written back verbatim, in every studio; tests `a_hand_edited_body_opens_in_code_mode_with_its_lines_kept`, `hand_written_lines_survive_a_change_on_the_canvas`, the circuits, form, tikz-cd and fletcher parse tests) |
| N22 | Circuits: per-component capability flags (polarity/invert/mirror) and IC package pin numbers | Blueprint 9A | 9c | built (9c: Mirror and Invert only where they change the part; pin numbers in place of the letters or beside them) |
| N23 | Insert Figure tool: drop/paste/pick, tile picker, sub-figures, crop, alt text, auto packages | Blueprint 13A | 2f | built (2f) |
| N24 | Insert Table tool: editable grid, clickable rules, siunitx S columns, merges, CSV paste | Blueprint 13B | 2f | built (2f) |
| N25 | Citation Standard switcher (APA 7 default; Harvard, IEEE, Chicago, MLA, Vancouver, Nature, ACS, Springer/LNCS) that rewrites the bibliography preamble or Typst `#bibliography` and removes stale code in one undoable edit | Blueprint 6B, Phase 7 | 7b | built |
| N26 | Every screen matches its blueprint mockup (structure, elements, colours, spacing, icons) or has a logged deviation; nothing clipped at narrowest widths | user, 29 Nov | every UI session; 11f for earlier screens | built for the screens before the rule (11f: workspace, Home, Assistant, Tools/Logs, palette, first run, editor popovers; deviations logged; `*-narrow-*` snapshots); later sessions keep it |
| N19 | siunitx value fields by default in the Composer (accepts `\qty{}{}`, formats typed units; raw toggle) | blueprint addendum | 9c–9e | built (9c–9e: siunitx value fields by default in every 2.8 mode that had them, circuits, structures, forms and plots; Style's Write units with siunitx is the raw switch; tests `typed_values_become_qty`, `typed_values_are_siunitx_by_default`, `units_go_through_siunitx_when_the_drawing_says`) |

## Deferred by session 2b (now owned by 2f)

| ID | Feature | Source | 3.0.0 session | Status |
|---|---|---|---|---|
| E2b-1 | Outline across `\input` / `#include` files | fe/editor outline | 2f | built (2f: spliced in where pulled in, read off the UI thread) |
| E2b-2 | Float and Typst figure numbering in the outline | fe/editor outline | 2f | built (2f: by kind in reading order, chapter.n in LaTeX books and reports) |
| E2b-3 | Highlighting inside Markdown code fences and Typst raw blocks | fe/editor | 2f | built (2f: latex, typst, markdown and bibtex fences and raw blocks) |
| E2b-4 | Words marked as to-dos (`todoHighlights.ts`) | fe/editor/todoHighlights.ts | 2f / 11c | built (11c store → `workspace/todos.rs::sync_todo_marks` → `EditorView::set_todo_marks`; `todo_highlights_follow_typing_and_other_changes`) |
| E2b-5 | Current environment name at the cursor | fe/editor | 2f | built (2f: 2.8 used it only for the AI suggestion prompt, which 6b passes) |
