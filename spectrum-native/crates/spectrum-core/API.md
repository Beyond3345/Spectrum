# spectrum-core API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-core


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
  (`.spectrum/tex-build`, migrating an old `.spectrum/aux`); `names::{sync_safe, is_reserved_device, NameProblem}`: the one check for file and folder names; `project::open_folder(registry, folder)`. `AppPaths::{setup_file, legacy_storage_file, network_file}`.
- `keystore`: `KeyStore<S: SecretStore>` (`store_keys`, `with_keys`, `held_values`, `hold_values`),
  `SystemSecretStore::new(&AppPaths)` (Keychain / DPAPI), `key_ref`, `ref_id`.
- `write_atomic(path, bytes)`: a temp file in the same folder, then a rename, keeping the file's permissions (the
  editor's saves use it).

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
  Lists must leave out projects whose `template_draft` is set.
- `universe` (async, Tokio): `universe_index(&paths) -> UniverseIndex { fetched_at, packages, offline }` (`.templates(typst)`),
  `create_universe_project(&paths, parent, name, template, version)`; `universe_templates`, `mit_compatible`, `LICENCE_NOTE`.
- `import`: `import_zip(&paths, parent, zip, name)` (blocks), `arxiv_id(input)`, async `import_arxiv(&paths, parent,
  input, name, FnMut(ArxivProgress::{Download { received, total }, Extract}))` (`.percent()`).
