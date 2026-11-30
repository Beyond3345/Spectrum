## PHASE 1 Core Domain, Project Folders & Reusable GPUI UI Kit
Core Domain, Project Folders & Reusable GPUI UI Kit
Crates: spectrum-core, spectrum-ui

#### Exact Implementation Steps

- **`spectrum-core`:**

- `paths.rs`: Platform-aware data dir matching 2.8.x bundle ID `com.beyond3345.spectrum` (`~/Library/Application Support/com.beyond3345.spectrum` on macOS, `%APPDATA%\com.beyond3345.spectrum` on Windows), default projects dir (`~/Documents/Spectrum`, auto-redirected to `~/Spectrum` if inside iCloud/OneDrive), and bundled engine binary locator.

- `project.rs` + `project/aux_sweep.rs`: Project metadata, recursive file-tree scanner (ignoring `.git`, `target`, aux TeX build junk), main-file detection (`main.tex`, `main.typ`, `README.md`), template instantiation, Overleaf `.zip` import (`zip` crate), arXiv tarball import (`flate2` + `tar`), and **`sweep_external_aux(root)`** — invoked only on project open and explicit/app folder refresh (never while a compile is running) to move newly generated external-compiler TeX working files (`.aux`, `.log`, `.bbl`, `.blg`, `.bcf`, `.run.xml`, `.fls`, `.fdb_latexmk`, `.out`, `.toc`, `.lof`, `.lot`, `.synctex.gz`, `.idx`/`.ind`/`.ilg`, `.glo`/`.gls`/`.glg`, `.nav`, `.snm`, `.vrb`, `.xdv`) into `<project>/.spectrum/tex-build/<rel-path>` (never `aux`, which is a Windows/OneDrive reserved device name; auto-migrate and delete any existing `.spectrum/aux/` folder), overwriting stale copies while skipping files modified <2 s ago, locked files, symlinks, and Git-tracked files (configurable via `autoTidyAuxFiles`, default `true`).

- `watcher.rs`: Debounced filesystem watcher (`notify-debouncer-mini`) emitting typed `FsEvent`s over a broadcast channel so external edits (e.g. Git or AI agents) immediately refresh the file tree and open buffers.

- `settings.rs`: Versioned `AppSettings` and per-project `ProjectSettings` structs serialized with `serde_json`, atomic write (write temp + rename) to prevent corruption on crash.

- **`spectrum-ui` (Spectrum Facade over GPUI Kit):**

- Start from **GPUI Kit**'s ready-made components instead of writing every primitive from scratch: leverage its `Button`, `TextInput`, `Dropdown`/`Select`, `Segmented`, `TabBar`, `Modal`/`Sheet`, `Popover`, `Notification` (toasts), `ResizablePanelGroup` (3-pane split), `Sidebar`, and `VirtualList`/`Table`.

- Wrap them in thin Spectrum-styled helpers inside `spectrum-ui` that inject `AreaHue` tinting, Spectrum's 6-hue Compile `SplitButton`, and consistent `16px/12px/10px` radii.

- Build only the few truly custom Spectrum chrome pieces on top: the fuzzy `CommandPalette` (`Cmd+Shift+P`) & `QuickOpen` (`Cmd+P`, backed by `nucleo-matcher`) and the Spectrum-gradient Compile split button.

- **Projects Home, Templates, First-Run & Proxy (Sessions `1d`, `1e`):**

- **`1d` Projects Page & Templates (+ Style-Guide Audit):** Projects sidebar with line-style icons for **Home**, **All Projects**, a **nested collapsible directory/folder tree** with per-folder project counts, dedicated **Archived** row, user **Tags** (coloured dots), and Sources (GitHub, Templates, Typst Universe). Full `CustomiseFolderSheet` (No colour + 7 colours, ~190 symbols, emoji), drag-to-folder, PDF first-page thumbnails, icon-size slider, sort, Duplicate/Rename/Remove/Trash/Relocate/Show in Finder, Template gallery & user template editing, Typst Universe browser, zip/arXiv import UI, and header Project Switcher. **Audit all 24 bundled templates** against the latest `docs/LATEX_STYLE.md` (14-point checklist + documented venue/Beamer exceptions) and `docs/TYPST_STYLE.md` (12-point checklist + `alt-text.typ` PDF/UA-1 + offline diagrams), fix any drift, and port `templates.test.js` into Rust CI tests.

- **`1e` First-Run, Migration & Network Proxy:** Guided First-Run setup page (`FirstRunPage`; never shown to updaters) with **3 equal engine cards** (**LaTeX**, **Typst**, **Markdown** with line icons), **2 equal optional AI cards** (**Models & Providers** and **Local Agents & MCP**), and First Project (Templates / Open folder); 2.8.1 `localStorage` → `settings.json` migration; global network proxy (`networkProxy`).

- **Workspace Shell in `spectrum-app`:** Build the Home/Projects view and the 3-pane Project Workspace skeleton (File Tree with **collapsible/hideable `diagrams/`, `figures/`, and subfolder nodes** + docked Bottom-Left Outline | Editor slot | PDF slot) with working file opening, creation, rename, delete (to OS Trash via `trash` crate), and Command Palette.

#### Definition of Done

Can open existing `~/Documents/Spectrum` projects, browse the file tree, create/rename/trash files, switch themes, and invoke actions from `Cmd+Shift+P` Command Palette & `Cmd+P` Quick Open.
All `spectrum-core` file, project, and settings modules have unit tests covering edge cases (non-UTF8 filenames, missing dirs, atomic saves).
