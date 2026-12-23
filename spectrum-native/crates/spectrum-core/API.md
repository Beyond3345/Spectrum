# spectrum-core API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-core


- `CoreError` (thiserror), `.notice()`; `UserNotice { title, detail, action }` (shared by every crate).
- `paths`: `BUNDLE_ID`; `AppPaths { data_dir, log_dir, projects_dir }` (`system()`, `new(..)` for tests,
  `settings_file`, `registry_file`, `keys_file`, `project_cache_dir`); `default_projects_dir`;
  `detect_sync_roots`, `place_of` → `SyncPlace { provider: SyncProvider, rel }`.
- `settings`: `typed_folder(typed, home)` (`~` and a path without a root are in the home folder), `AppSettings::projects_folder(&AppPaths)` (where
  new projects go), `AppSettings` (2.8 `settings.ts` fields, camelCase, `extra` keeps unknown keys, `from_value`; 3.0's `ui_language:
  UiLanguage` (`uiLanguage`, default Auto; `settings::UiLanguage` is spectrum-i18n's)),
  `load_app_settings`, `update_app_settings`; `ProjectSettings`, `read_project_settings`,
  `update_project_settings`, `project_settings_file`; choice enums (`Theme`, `PdfPageLight`, …);
  `Currency` (2.8's 14, `ALL`/`code`/`symbol`/`name`/`price`) and `AppSettings::currency` (3.0 keeps one
  for prices; 2.8 kept one on each price, adopted on load).
  Bad JSON file → `CoreError::Unreadable`, never overwritten. Writes are atomic, one lock per file.
- `project`: `ProjectMeta` (`read_meta`, `write_meta`, `meta_file`), `Registry`/`RegistryEntry`
  (`load_registry`, `update_registry`, `register`), `create_project`, `sanitise_folder_name`,
  `make_unique_folder`, `scan_tree` → `TreeEntry { rel, kind: EntryKind }`, `is_hidden_path`,
  `detect_main_file`, `conflict_copies`, `extract_zip`, `extract_arxiv`.
- `project::refs`: `plan_rewrite(root, old_rel, new_rel)` reads the pre-move tree and returns document edits
  addressed by their post-move paths. `apply_rewrite` checks the original text, then replaces each document atomically.
  LaTeX paths resolve from the project root. Typst and Markdown resolve from the containing document.
- `project::check_open_folder`: validate a Home picker selection against refused folders, registered projects,
  and legacy cloud-mirror records before adopting it in place.
- `project::mirror::{cloud_folder, check_cloud_copy}`: read 1.10's mirror records and refuse Home adoption of
  a cloud copy whose original is still listed and present. The record, cloud copy and merge base stay in place.
- `project::search::search(root, query, SearchOptions)`: blocking on-disk search with case, whole-word and regex
  options. Files are ordered by relative path and results hold the first UTF-8 byte range per matching line.
  The default cap is 100 matching lines. Previews are trimmed and limited to 300 UTF-16 units.
- `project::migrate_21::migrate`: migrate a legacy project's composer drawings, previews and images once,
  invoking the supplied checkpoint callback before moving files or rewriting references.
- `watcher`: `ProjectWatcher::new(root, debounce)` → `Receiver<FsEvent>` (`Changed`, `Removed`, `Error`).
- `legacy`: 2.8's localStorage, read-only from copies: `system_locations()`, `storage_locations(home, local)`,
  `find_storage`, `read_storage` → `StorageItems` (WebKit SQLite on macOS, WebView2 LevelDB in memory), `SETTINGS_KEY`.
- `setup`: `prepare_start(&paths, &locations) -> SetupState` (`DATA_DIR/setup.json`; settings.json from 2.8 once,
  other keys to `legacy-storage.json`), `.first_run_due(projects)`, `finish_first_run`.
- `net`: `http_client()` (every crate's reqwest builder; proxy in use), `SharedClient::new(fn(builder) -> builder).get()`
  (a crate's kept client, built again after `use_proxy`: LlmClient, PriceCache, MCP by URL, references' `Http`), `own_port(port) -> OwnPort` (a port Spectrum listens on, until dropped) and `own_ports()`
  (what no isolated program may reach), `client_builder(Option<&Proxy>)`, `discover(&paths)`
  (typed `network.json`, then `scutil --proxy`, then login shell; blocking), `use_proxy`, `current_proxy`,
  `parse_proxy`, `typed_proxy`, `save_typed_proxy`, `system_proxy`, `shell_proxy`, `bypasses`, `no_proxy_list`;
  `Proxy { server: ProxyServer, no_proxy, source: ProxySource }`. `net::gate`: `SCHOLARLY_HOSTS`, `TOOL_HOSTS`,
  `clean_host(s)`, `host_allowed`, `gate_env(port)`.
- `project::sweep_external_aux(root) -> SweepReport { moved, skipped: (rel, SkipReason) }` into `aux_dir(root)`
  (`.spectrum/tex-build`, migrating an old `.spectrum/aux`; a `.bbl` only in a project with a `.bib`, else it stays and a swept one comes back); `names::{sync_safe, is_reserved_device, NameProblem}`: the one check for file and folder names; `project::open_folder(registry, folder)` (a folder moved or renamed since it was listed keeps its id and name; a `project.json` that isn't JSON is set aside as `project.json.damaged` and written again from the list, as `relocate_project` does). `AppPaths::{setup_file, legacy_storage_file, network_file}`.
- `keystore`: `KeyStore<S: SecretStore>` (`store_keys`, `forget`, `with_keys`, `held_values`, `hold_values`),
  `SystemSecretStore::new(&AppPaths)` (Keychain / DPAPI), `key_ref`, `ref_id`.
- `write_atomic(path, bytes)`: a temp file in the same folder, then a rename, keeping the file's permissions. A link
  at `path` is replaced, never followed (a cloned project can bring a link to anything): the default for every write.
  `write_atomic_linked(path, bytes)` keeps a link and writes the file it names: only for text the person put into
  that open file themselves (the editor's save while `SharedDocument::all_own`). `rename_over(from, to)`: the rename
  alone, retried for a few seconds on Windows while a scanner or a sync client holds the target.
- `secret()`: 32 bytes from the system's random source as hex (fin-d: the outside agents' bearer secret).

## Home's data, templates, Universe, imports (session 1d)

- `folders`: `ProjectFolders { folders: Vec<ProjectFolder { id, name, parent, colour, symbol, emoji }>, placement }` in the
  settings' `projectFolders` as 2.8 keeps it: `clean(&Value)` (2.8's `cleanFolders`), `to_value`, `folder`, `place_of`,
  `children`, `add`, `rename`, `set_colour(Option<FolderColour>)`, `set_mark(FolderMark::{None, Symbol, Emoji})`,
  `path`, `is_within`, `place_project`, `move_items(&[Item::{Project, Folder}], to)`, `delete` (contents move up),
  `counts(ids)`, `project_location(base, at)`. `load_folders` / `update_folders(settings_file, f)`. `FolderColour` (7,
  `name()`), `FOLDER_SYMBOLS` (195 in 7 categories), `is_folder_symbol`, `is_folder_emoji`, `by_name` (2.8's sort),
  `TAG_COLOURS`, `tag_colour(tag, chosen)` (2.8's hash). View: `HomePrefs` (2.8's `spectrum-projects-view` shape:
  layout, sort, sidebar, closed folders, per-folder `home_view(at) -> (Layout, HomeSort)`, `icon_size`) in
  `DATA_DIR/projects-view.json`, first read from `legacy-storage.json`: `load_prefs(&paths)`, `save_prefs`.
- `project::{update_meta (keeps the registry's name/tags/archived in step), rename_project, set_tags, set_archived,
  remove_project, duplicate_project(&paths, root, name), relocate_project(registry, id, folder, refused),
  thumbnail_file(&paths, root, id), thumbnail_target, is_present}`. `CoreError::Refused { title, detail }`.
- `template::Templates::new(&paths, seed_dir)`: `seed`, `list -> TemplateList { templates: Vec<Template>, categories }`,
  `path`, `dir`, `new_project(id, parent, name)`, `edit(id) -> Draft { root, meta, existing }`, `save_draft(root)`,
  `save_as(root, label, category, description)`, `close_draft(root, discard)` (`UnsavedTemplate` until discarded),
  `restore(id)`, `delete(id)`, `upload(zip)`; `folder_hash`, `USER`. 2.8's `DATA_DIR/templates` and `template-drafts`.
  Lists must leave out projects whose `template_draft` is set. `sync_shared(machine_name)`: the user's own and edited
  templates followed through `DATA_DIR/settings-repo/templates/<id>/` (2.8's `syncTemplates`; call between
  `SettingsRepo::sync`'s pull and push); `delete`/`restore` leave a tombstone there when the repository is here.
- `universe` (async, Tokio): `universe_index(&paths) -> UniverseIndex { fetched_at, packages, offline }` (`.templates(typst)`),
  `create_universe_project(&paths, parent, name, template, version)`; `universe_templates`, `mit_compatible`, `LICENCE_NOTE`.
- `import`: `import_zip(&paths, parent, zip, name)` (blocks), `arxiv_id(input)`, async `import_arxiv(&paths, parent,
  input, name, FnMut(ArxivProgress::{Download { received, total }, Extract}))` (`.percent()`).

## To-dos and PDF notes (session 11c; `todos.rs`, `todos/{hues,links,order}.rs`)

- 2.8's formats: `read_todos(root)` / `save_todo` / `delete_todo` (`.spectrum/todos/<id>.json`), `read_notes` / `save_note` /
  `delete_note` (`.spectrum/notes/<id>.json`): oldest first, a conflict copy (not named `<id>.json`) or unreadable file skipped,
  ids checked (`valid_id`, 2.8's `[A-Za-z0-9_-]{1,64}`, and `names::sync_safe`), fields a later version adds kept (`extra`),
  whole numbers written as JavaScript does. `Todo { id, text, done, created_at, updated_at, link: Option<TodoLink>, note,
  group, hue, order, extra }` (`new`, `from_value`, `to_value`, `touched`), `TodoLink::{Line(LineLink { file, line, snippet,
  range: Option<Range { col, end_line, end_col, text }>, removed, extra }), Page { doc, page }, Key { key }, Other}`,
  `Note { id, doc, page (from 1), x, y, text, colour, .. }`. Groups in the project settings' `todoGroups`: `read_groups`,
  `groups_of`, `change_groups(root, {id: Some(group) | None})` (a later version's group fields kept), `TodoGroup { name, order,
  hue, extra }`, `Groups`. `follow_rename(root, from, to)`, `new_id()`, `now()`, `folder(root, TODOS | NOTES)`; limits
  `MAX_TEXT`, `MAX_NOTE`, `MAX_GROUP_NAME`, `MAX_GROUPS`, `MAX_HUE`.
- 2.8's `todos.ts`: `order_of`, `sort_todos`, `place_at`, `new_order(list, link, Placement::{Added, Line}, now_ms)`,
  `drop_index`, `drop_group`, `counts -> Counts { open, done, all }`, `matches`, `with_note`, `empty_text(total, Show, search)`,
  `ordered_groups`, `group_of`, `group_name`, `group_named`, `new_group`, `move_group`. Colours as wheel places (2.8's 11):
  `HUE_NAMES`, `PICKER_HUES` (no blue), `AUTO_HUES` (five), `STARTER_GROUPS`, `starter_hue`, `hue_distance` (wheel steps),
  `NEAR`, `pick_hue`, `group_hues`, `todo_hues`, `loose_hues`, `hue_of`. Links: `snippet_of`, `find_line`, `find_range`,
  `range_link`, `line_link`, `place_of` (UTF-16 columns, as 2.8 kept them), `quote_of`, `range_label`, `find_key`.

## Update notice and opening files (session 10a; `update.rs`, `project/open_file.rs`)

- `update`: `Version` (semver: `parse` (optional `v`, `-pre`, `+build` ignored), `Ord` by precedence, `is_beta`,
  `notifies(current)` (later; a beta only tells betas), `release_page()` → `…/releases/tag/vX.Y.Z`), `tag_version(location)`,
  `RELEASES`, `latest_url()`, `KEEP` (6 h), `RETRY` (30 min), `LATER` (24 h), `now_ms()`. `UpdateCheck { checked_at, version,
  failed_at, hidden, later_version, later_at }` in `check_file(&paths)` (`DATA_DIR/update-check.json`; 2.8's empty-version failure
  reads as no answer): `latest`, `due(now)` (a time from the future doesn't count), `notice(current)`, `banner(current, now)`;
  `load_check`, `update_check(file, f)` (locked read-modify-write), `hide`, `later`. Async (Tokio): `ask_latest(url)` (HEAD, no
  redirect, UA `Spectrum`, 10 s) → `Result<Version, UpdateError::{Unreachable, Answer(status), NoTag}>` (Display: user copy);
  `check(file, url, now, force) -> Outcome { check, error, asked }`.
- Session 10e (U8–U13), all async on Tokio unless marked blocking:
  `update::manifest`: `manifest_url(latest)` (`…/releases/latest/download/latest.json`), `fetch_release(url, current) ->
  Result<Release { version, published_at, notes, asset: Asset { url, sha256, size } }, ManifestError>` (404 → `Missing`),
  `verify(raw, sig_b64, current)` (Ed25519 `verify_strict` over the raw bytes with `assets/update-key.pub` before any JSON;
  then version `notifies`, `TARGET`'s asset on https github.com / objects.githubusercontent.com, 64-hex SHA-256, 0 < size ≤
  `MAX_ASSET`), `MAX_MANIFEST` 512 KiB. `update::download`: `download(&asset, &version, dir, &CancellationToken,
  progress(done, total)) -> Result<PathBuf, DownloadError>` (`staging-<ver>.part` resumed with Range/206, restarted on 200;
  SHA-256 before the rename to the URL's file name; mismatch or oversize deletes; Cancelled keeps the part), `updates_dir(&paths)`,
  `sha256_file`, `sweep(dir)` (older than `STALE` 24 h; blocking). `update::macos` (macOS only; blocking): `can_self_update(exe)
  -> Result<bundle, InstallError>` (not a bundle / AppTranslocation or read-only / folder not writable), `prepare(archive,
  target, updates_dir, version) -> Staged { target, app, stage }` (safe `extract_app`: no absolute, `..`, escaping links or paths
  through links; Info.plist version must match), `swap(&staged)` (rename aside, move in, roll back), `wait_for_exit(pid, timeout)`,
  `hand_off(&staged)` (this executable with `HELPER_FLAG` `--apply-update`, detached), `run_helper(args)` (main.rs).
  `update::windows`: `setup_args(pid)` (`--update --pid <pid> --silent`), `hand_off(setup)` (Windows; `CREATE_NO_WINDOW`),
  `take_failure(paths)` (why the last silent setup failed, once).
- `project::{OPENABLE, openable(path), open_file(registry, file, refused) -> (root, rel)}`: 2.8's `openFile` (deepest listed project;
  a carried `.spectrum/project.json` above; a chapter's document folder up to three up; `main.typ`/`main.md`; else its own folder;
  a lone Typst/Markdown file becomes the main file). Blocking.
- `EndingJob::holding(&child)` (Windows only): a program that ends when this is dropped, and with Spectrum however it ends (a job object).
