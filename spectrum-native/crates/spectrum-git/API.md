# spectrum-git API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-git (session 8; blocking calls go off the UI thread, async ones on the Tokio runtime)


- `history`: checkpoints in 2.8's `.spectrum/history` (not git; 2.8 and 1.7.0 checkpoints list, 2.8 lists ours).
  `list`, `create(root, label, Reason) -> Created { checkpoint, unchanged, skipped }`, `restore(root, id, Option<rel>)
  -> Restored { safety, kept_aside }` (a link keeps its target only inside the project; a path through a folder that
  links out of it is left alone), `rename`, `delete`, `delete_automatic(days)`, `changes(id)`, `compare(from, to)`,
  `compare_with_current(id)` → `Vec<FileChange { path, status, added, removed, binary }>`, `read_file`, `file_diff`.
  `Reason::{Manual, BeforeAi, BeforeRestore, BeforeTransfer, Compile}` (a compile's replaces the last within 10 min).
- `diff_text(old, new) -> TextChanges { hunks, added, removed }`, `diff_bytes -> FileDiff::{Text, Binary}`;
  `Hunk { kind: HunkKind::{Added, Removed, Changed}, old, new (byte ranges), old_lines, new_lines, words: Vec<WordChange> }`.
- `github`: `GitHubAuth::new(&AppPaths, &KeyStore)` (`token`, `status`, `author(machine)`, `sign_in_with_token`,
  `sign_out`, `set_settings_repo`; token held in the keystore as `github`, account in `DATA_DIR/github.json`);
  `status()` is signed in only with an account in github.json, and doesn't ask the keystore without one (tests, snapshots);
  `start_device_sign_in(web)`, `poll_device`, `wait_for_device(web, code, &AtomicBool)`, `client_id()`;
  `GitHub::new(token)` / `with_bases(api, web, token)`: `user`, `repo`, `create_repo`, `repo_shared`, `repo_file`,
  `list_repo_projects`, `repo_url`.
- `ProjectSync { github, author, machine_name, home, sync_roots, data_dir, research_merge }`: `back_up(root, &BackupOptions
  { label, idle, quitting }) -> Backup { left, pulled }`, `commit_now` (quitting: no request), `pull`, `sync`,
  `link(root, Option<RepoRef>, preview, allow_deletions)`, `set_personal`, `initialise`, `status` / `status_with(root, check)
  -> ProjectStatus { repo, refusal, linked, link, copy_of, ahead, behind, last_backup, sync_folder, personal, ask_personal }`,
  `is_linked`, `unpushed`, `linked_repo -> (RepoRef, ahead, behind)` (no request), `get_from_github(owner, repo, parent, registry)`
  → `PullResult { state: PullState::{Current, Merged, Confirm, Preview}, from_theirs, conflicts, changed_app, deleting, problems }`.
  The caller holds the project's file lock and waits for compiles/agents. `refusal(root)`.
  `research_merge: Option<Arc<ResearchMerge>>` joins a research session's results changed on both computers (the app passes
  spectrum-references' `merge_results`; this crate can't depend on it). `data_dir`: 1.10.4's mirror record is Link's base.
- 8b: `read_computer(data_dir) -> Machine { id, name }` (`DATA_DIR/computer.json`), `set_machine_name` (empty: the system's),
  `default_machine_name`, `system_names`, `known_machine_names(root, data_dir)` (for telling conflicted copies);
  `move_here(..) -> Moved { root, files, left_in, left }` (a sync app's folder copied into the projects folder, every file checked).
- `SettingsRepo::new(data_dir, github, login, author, Machine)`: `sync(own_skills)`, `sync_personas(&[Value])`, `sync_skills`.
- `GitError` (Display = user copy, `.notice()`, `.is_waiting()`; `InSyncFolder`: a cloud app syncs the folder); https for libgit2 is our reqwest transport (`transport.rs`).
- `GitError::SettingsHalfDone { why, files }`: `HalfDone` for the settings repository, which has no checkpoint to name.
