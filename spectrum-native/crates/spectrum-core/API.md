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
  (`.spectrum/aux`); `project::open_folder(registry, folder)`. `AppPaths::{setup_file, legacy_storage_file, network_file}`.
- `keystore`: `KeyStore<S: SecretStore>` (`store_keys`, `with_keys`, `held_values`, `hold_values`),
  `SystemSecretStore::new(&AppPaths)` (Keychain / DPAPI), `key_ref`, `ref_id`.
- `write_atomic(path, bytes)`: a temp file in the same folder, then a rename, keeping the file's permissions (the
  editor's saves use it).
