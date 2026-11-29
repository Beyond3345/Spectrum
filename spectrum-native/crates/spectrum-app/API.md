# spectrum-app API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-app (lib)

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
