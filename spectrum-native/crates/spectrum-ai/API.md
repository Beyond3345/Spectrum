# spectrum-ai API

The public API other crates and sessions use. Keep it current when you change
the crate; the ledger links here.

## spectrum-ai (session 6a: providers only)


- `LlmClient::new()` (Clone): `.stream(LlmConfig, Request) -> EventStream` (Tokio; no GPUI executor),
  `.list_live_models(&Preset, endpoint) -> LiveModels`, `.reads_images(&LlmConfig)`. Retries busy statuses and
  dropped connections before anything is heard (`StreamEvent::Retrying`), drops rejected parameters. `Request.model:
  Option<String>` names a model of the role's provider instead of the role's own (a chat's menu; the app's `provider_source`
  honours it).
- `test_connection(provider id or "", endpoint, key).await -> ConnectionTest { ok, message, models }` (S-PV2): the model
  list only, no redirects, 2.8's plain sentences; OpenRouter / Ollama Cloud keys checked at their key and balance requests.
- `LlmConfig { endpoint, api_key (the key itself), model, provider: Option<preset id> }`;
  `role_config(&AppSettings, ModelRole, &KeyStore)` / `role_config_refs` (empty main-model parts filled from
  `SPECTRUM_LLM_*` or `DATA_DIR/.env`, S0d); `model_choices(&AppSettings) -> Vec<(id, label)>` (the model menu); `ModelRole::{Main, Fast, Vision,
  References, Search}` (Fast and References share 2.8's `references*` quick model; Search is 2.8's `search*`, else the main model), `.effort(&settings)`.
- `Request { system, messages: Vec<Message>, tools: Vec<Tool>, effort: Effort, max_tokens, temperature,
  cache_key, cancel: CancellationToken }`; `Message::{User(Vec<Part>), Assistant(AssistantMessage), Tool}`;
  `Part::{Text, Image{url}}`, `Part::image(mime, bytes)`; `AssistantMessage { text, tool_calls, replay }` —
  send `replay` back unchanged on the next tool-loop turn (thinking signatures, encrypted reasoning).
- `StreamEvent::{TextDelta, ReasoningDelta, ToolCall, Usage, Retrying, Stop { reason, message }, Error}`;
  tool calls and usage come just before `Stop`. `Usage { input, output, cache_read, cache_write, cost }`,
  `StopReason::{EndTurn, ToolUse, MaxTokens, Refusal}`, `LlmError` (Display = user copy, `.notice()`).
- `LlmProvider` (one per format: `ChatCompletions`, `AnthropicMessages`, `OpenAiResponses`; `provider(Api)`)
  with `body(BodyParts)`, `parser() -> Box<dyn StreamParser>`.
- The model's own web search (WS1/WS3, 2.8's `nativeWebSearch`): `web_search::request(&LlmConfig, prompt) ->
  WebSearchRequest { api, url, headers, body }` — the Responses API's `web_search_preview` tool (with `tool_choice:
  "required"` and `include: ["web_search_call.action.sources"]`) or the Messages API's `web_search_20250305`
  (`max_uses: 3`); a format with no search of its own is `LlmError::NoAnswer`. `web_search::reply(api, &Value) ->
  WebSearchReply { text, sources: Vec<WebSource { url, title }> }` reads the message's text and the pages the provider
  reported (`action.sources` + `url_citation` annotations, `web_search_tool_result` + citations), each http(s) page
  once; a cut-off, failed or page-less reply is an error. `spectrum-references` sends it, through the proxy-aware `Http`.
- Presets: `presets()`, `preset(id)`, `preset_for_endpoint`, `Preset { models, regions, recommended, .. }`,
  `Model { levels, effort, vision }`, `EffortLevel` (7 wire levels; `colour_slot()` → eff_off..eff_max),
  `Effort::{Default, Fast, Level}` (`From<ReasoningEffort>`), `effort_for`, `ollama_model`.
- `PriceCache::new(data_dir).prices(refresh) -> PriceList` (`DATA_DIR/models-dev.json`, 6 h), `.price(model)`,
  `Price::cost(&Usage)`; `normalize_model_id`, `is_local_model`, `prices_of`.
- Proxy (FR3): the model calls, models.dev and MCP servers by URL go through `spectrum_core::net`'s proxy, a client
  made before it was found too (`tests/proxy.rs`).
- Tests: `tests/streams.rs` + `tests/bodies.rs` on a local server (`tests/support/server.rs`), fixtures in
  `tests/fixtures/*.sse`. No network.

## spectrum-ai agent engine (session 6c; no UI). Blocking calls (`workspace`) go off the UI thread, the rest on Tokio


- `workspace` (2.8's limits and invariants): `Limits::DEFAULT` (50 MB, 500 MB, 10,000 files), `workspace_files(root)`
  (refuses symlinks, hard links, reparse points, anything not a file or folder; leaves out hidden and secret names),
  `initialise(root, run_dir, Mode::{Isolated, Direct}, withheld_fn) -> Initialised` (baseline + `work/`; Direct saves a
  `before-ai` checkpoint and refuses when a file could not be saved), `capture_proposal(&Run)`, `changes(&Run) ->
  Vec<Change>` (SHA-256 checked; a file renamed by letter case only is one change under the project's name where its disk ignores case), `apply_changes(run, selected, expected, own, checkpoint) -> Vec<Applied>` (3-way merge,
  `apply-<id>/journal.json`), `recoveries`, `recover_apply`, `dismiss_recovery` (kept as it is), `proposed_file(run,
  change)` (a binary change's bytes, hash-checked, refused if the user changed the file), `rebase_change`, `refresh_draft`, `read_current`,
  `agent_hidden(rel)`, `agent_hidden_name`, `safe_join`, `file_hash`, `unique_id`. `WorkspaceError` (Display = user copy).
- `sandbox`: `spawn_agent_process(SpawnOptions { command, args, workspace, home, runtime_paths, forbidden_roots, env,
  offline, gate: Option<GateOptions>, local_ports, loopback, windows_worker, windows_tier }) ->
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
  `spectrum-tools --root <copy> --state <run folder> [--compile …]`; `tools_main(args, host)` is the binary (the
  `spectrum-tools` crate passes its reference tools as the `ToolHost`); the server goes through the gate its proxy variables name.
  fin-d (AG39): `OutsideTools::new()` → `offer(key, ToolsServer, ContextFn) -> Offer { url, token }` (a new secret,
  the listener on `127.0.0.1:0` started once; `Offer::{claude_command, json_config}`), `withdraw(key)`, `offered(key)`:
  Streamable HTTP at `/mcp`, stateless JSON, Bearer secret, browser requests (`Origin`, `Sec-Fetch-Site`, another
  `Host`) refused, only `OUTSIDE_TOOLS`; `context.json` written from `ContextFn` each request.
- `acp`: `Connection::open(reader, writer, Arc<dyn AcpClient>)` (`request`, `notify`, `close`), `open_session(&conn,
  &SessionClient, &SessionOptions) -> Opened` (initialize, authenticate, load/resume or new, presets), `prompt`, `cancel`,
  `set_option`, `outcome_of`, `prompt_text`, `context_blocks`, `client_capabilities`. `SessionClient::new(workspace,
  Arc<dyn AgentFiles>, SpawnOptions, events)` answers the agent: updates → `AcpEvent`, permissions and forms
  (`answer(request_id, json)`, `end_turn`), `fs/*` through isolation, `terminal/*` confined. `AcpError::SignIn` is -32000.
- Tests: scripted `Model` (`agent/tests`), Seatbelt on this Mac (`tests/sandbox.rs`, `tests/mcp.rs`; print "skipped"
  inside another sandbox), gate and proxies on local sockets, a scripted ACP agent over a pipe. No network.

## spectrum-ai assistant (session 6b; pure, no IO)

- `assistant::request(&Ask, &Context, &[Said], Effort) -> Request`: `Ask::{Chat(text), Quick { action: QuickAction::{Polish,
  Rewrite, Restructure, Translate(lang)}, note }, ExplainLog, FixLog}` (`.label(selection)` is the user's line, `.wants_edits()`);
  `Context { path, main_file, text, selection: Option<Range>, compile_log, instructions }`; `Said { user, text }` (last 8 sent).
  The file, selection and log go as `untrusted` material; `LANGUAGES` is Translate's list.
  `assistant::translate_project_prompt(path, to, note)`: Translate's Whole project task for the agent (A2).
- Edits are SEARCH/REPLACE blocks in the answer: `parse_answer(text) -> Answer { prose, blocks: Vec<SearchReplace>, open_block }`
  (works on a half-streamed answer); `place(text, &blocks, within) -> Placed { edits: Vec<ProposedEdit { range, text }>, unplaced, repeated }`
  (whole-line hunks, each block diffed by `spectrum_git::diff_text`; trailing spaces forgiven; the selection's copy first; `repeated` counts those put at the first of several places).
- Autocomplete: `autocomplete_request(&Context, cursor, heading, environment)` (Fast effort, 4000/400 chars around the cursor),
  `clean_completion(answer, before_cursor)`.

## spectrum-ai personas, skills, memory, instruction files (session 6g; blocking file IO, call off the UI thread)

- `personas`: `Persona { id, name, colour, prompt }` (the settings' `personas`, 2.8's shape), `starter_personas()` (the four),
  `personas(&Value)` (starters while never set), `reset_personas`, `resolve_instructions(&[Persona], default, Option<id>)`,
  `user_instructions(instructions, Option<(skill id, body)>)` → the marked `<user-instructions>` / `<skill>` blocks.
- `skills`: `SkillStore::new(data_dir, seed_dir, version)` (`.with_home(home)` for tests) over 2.8's folders
  (`DATA_DIR/skills/{bundled,own,state.json}`; bundled copied from the seed with `manifest.json` and the licence files when
  version or manifest change): `seed`, `list(Option<project>) -> Vec<Skill { id, name, description, author, licence, version,
  source: SkillSource, files, compatibility, enabled, project: Option<bool>, active }>` (`.group()`), `active(project) ->
  Vec<ActiveSkill { id, description, dir, stamp }>`, `set_enabled`, `create(&NewSkill)`, `import(folder)` (regular files only,
  hidden names left behind), `duplicate`, `delete`, `files`, `read_file`, `write_file` (own only, sync-safe names), `load ->
  LoadedSkill`, `picked(id, project) -> (id, body)` (a `/` skill, refused while off), `share_status -> ShareStatus`,
  `set_sharing(bool)` (links/junctions in `~/.agents/skills`, `~/.claude/skills` only where `~/.agents`/`~/.claude` exist).
  Free: `is_skill_id` (Agent Skills name + `sync_safe`), `skill_id(name)`, `SKILL_GROUPS`, `group_skills(&[Skill], query)`,
  `project_skills(&Value, id, Option<bool>)`, `set_project_skill(root, id, Option<bool>)` (`.spectrum/settings.json` `skills`),
  `read_front_matter -> FrontMatter { data, body }`, `skill_body`, `sync_agent_skills(home, &[ActiveSkill], folders, only_add)`
  (copies into a local agent's private home before a session, each marked `SKILL_MARK`; refuses a link on the way; 6f calls
  it), `agent_skill_folders(agent)`.
- `memory`: `Memory::new(data_dir, project_id)` (`DATA_DIR/agent-memory/<id>.json`): `lines`, `add` (once; the only writer, so a
  suggested line is kept only on Add), `edit`, `delete`, `block()`; `MAX_MEMORY_LINES` 30, `MAX_MEMORY_CHARS` 300.
- `instructions`: `Instructions::new(root, cache_dir)` (`<cache>/agent-instructions.json`, 2.8's `{ hash, files, left }`): `status
  -> InstructionsStatus { exists, approved, hash, chars, truncated }`, `approve(hash)`, `saved(rel, content)` (an editor save
  approves/allows), `block()`, `withheld(&Files)` (the `withheld` argument of `workspace::initialise`), `files() ->
  Vec<InstructionFile { path, hash, read_by, state: FileState::{Allowed, Left, Ask} }>`, `choose(Choice::{Allow, Leave}, &[(rel,
  hash)])`. `read_by(rel)`, `INSTRUCTIONS_FILE`, `MAX_INSTRUCTIONS`, `starter_instructions(main, language)`,
  `project_notes(root, cache_dir, data_dir, id)` (approved AGENTS.md, then memory).
- `StoreError::{Refused(user copy), Io, Core}` (`.notice()`).

## spectrum-ai local agents and adapters (session 6f; listing and saves block, call off the UI thread; Test and sessions on Tokio)

- `agents::LocalAgents::new(data_dir, Arc<dyn VariableStore>)` (`.with_places(Places)` for fake install trees): `list() ->
  Vec<AgentEntry>` (picker order; moves 2.8's plain `apiKey` into the key store, held as `agent:<id>`), `entry(id)`, `save(id,
  &Setup { command, args, runtime_paths, key_env, api_key (Some("") forgets), network_mode ("hosts"|"any"), network_hosts,
  loopback, sign_in_with ("key"|"login") })`, `allow_host(id, host)`, `import_login(id)` (on the user's click only: regular files
  under 1 MB, never a link), `install_adapter(id)` / `remove_adapter(id)` (pinned lock, `npm ci --ignore-scripts`, checked against
  the lock; up to 10 min), `home(id)`, `isolated()`, `run_dir(id)`; async `test(id) -> TestResult` and `start(Start { agent_id,
  root, run_dir, mode, persona, preset, skills, withheld }) -> LocalSession` (runs `sync_agent_skills` and leaves out what
  `Instructions::withheld` says).
- `LocalSession`: `take_events() -> UnboundedReceiver<AcpEvent>`, `prompt(Prompt { task, context, persona, earlier }) ->
  TurnEnd { outcome: Outcome::{Completed, Interrupted, Failed, SignIn}, words, changes, usage }`, `set_option(config_id | "__mode",
  value) -> { configOptions, modes }` (remembered for the next session), `menus()`, `control() -> Control` (`stop()`, `close()` cuts it off, `answer(id,
  &Value)` from another task while a turn runs), `stop()`. A persona goes in the agent's system prompt where it takes one, else
  the new session's first message (`session::persona_in_message`).
- `AgentEntry { profile, state: State, set_up, command, args, runtime_paths, key_env, key_envs, has_key, can_import, supported,
  found: Option<Found>, app, needs, login_found, login_copied, configured, sign_in_with, adapter_installed, adapter_folder, test,
  options, network: Network, unconfined }`; `State::chip(locale) -> (words, Tone)`, `Group::{ORDER, of, title(locale)}`, `Support::{label,
  meaning}(locale)`, `shown_agents(&[..], session_agent)` (the workspace row). `words::{status_line, unavailable(profile, locale) (why it can't be used, in the UI's language), next_step -> Step { text,
  code, action: Action }, test_sentence, source_text, ago, key_word}(…, locale)`: the cards' copy in a `spectrum_i18n::Locale`
  (agents area); `UNCONFINED`, `WINDOWS_LIMITS`, `DIRECT_FELL_BACK` stay English for the session's notices, `shown(text, locale)`
  / `unconfined(locale)` / `windows_limits(locale)` give a view their words.
- `PROFILES` / `profile(id)`, `discover::{Places, find_program, windows_shim}`, `adapter::{adapter_found, verify_install,
  node_runtime}` (Node: `SPECTRUM_NODE`, `node/` beside the app or `Resources/node`, else the system's), `signin::{sign_in_needed,
  test_result, turn_outcome}`, `launch::{launch_options, runs_unconfined}`.
- Windows: a Node-based agent (an npm shim, or an adapter Spectrum installed) runs with `sandbox::WindowsTier::Unconfined`, a
  direct child with no console window, ended with `taskkill /T`; native ones stay in the AppContainer (DECISIONS 306). Never
  used for Spectrum's own agent, its tools, MCP servers or the compilers.

### 11g-2 additions
- `agent::{review_pdf(toolchain, root, changes, Side, state, &ToolContext, &cancel) -> Built, write_copy, Side}`: the
  review's PDF before/after on a copy (AG24), each side with its own `changes`.
- `agents::LocalSession::{is_connected(), settle(rel, Option<Vec<u8>>)}`: keep-alive and applied/rejected files as the
  copy's base (AG34). `PriceCache::cached()`: prices on disk only (auto prices off).
- `model_choices(&AppSettings)`; `role_config_refs` fills empty main-model parts from `SPECTRUM_LLM_*` / `DATA_DIR/.env`.
