//! Discovery, adapters, setup, sign-in reading and persona delivery.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use super::adapter::{adapter_found, adapters_dir, verify_install};
use super::config::{Saved, Setup};
use super::discover::{Places, Source, find_program, windows_shim};
use super::launch::{SignIn, Where, launch_options, runs_unconfined};
use super::session::{persona_in_message, test_over};
use super::signin::{Outcome, TestEnd, Turn, sign_in_needed, test_result, turn_outcome};
use super::state::{State, entry};
use super::{LocalAgents, profile, words};
use crate::acp::{AUTH_REQUIRED, AcpClient, AcpError, Connection, Persona, RpcError};
use crate::mcp::VariableStore;
use crate::sandbox::WindowsTier;

fn file(path: &Path, text: &str) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::canonicalize(path).unwrap()
}

fn mac(root: &Path) -> Places {
    let home = root.join("Users/me");
    std::fs::create_dir_all(&home).unwrap();
    Places {
        home,
        system_root: root.to_path_buf(),
        path: std::ffi::OsString::new(),
        vars: HashMap::new(),
        windows: false,
        bundled: None,
    }
}

fn windows(root: &Path) -> Places {
    let home = root.join("Users/me");
    let vars = HashMap::from([
        (
            "APPDATA".to_owned(),
            home.join("AppData/Roaming").to_string_lossy().into_owned(),
        ),
        (
            "LOCALAPPDATA".to_owned(),
            home.join("AppData/Local").to_string_lossy().into_owned(),
        ),
        (
            "ProgramFiles".to_owned(),
            root.join("Program Files").to_string_lossy().into_owned(),
        ),
    ]);
    std::fs::create_dir_all(&home).unwrap();
    Places {
        home,
        system_root: root.to_path_buf(),
        path: std::ffi::OsString::new(),
        vars,
        windows: true,
        bundled: None,
    }
}

const GEMINI_SHIM: &str = "@ECHO off\r\nSET dp0=%~dp0\r\n\"%_prog%\"  \"%dp0%\\node_modules\\@google\\gemini-cli\\dist\\index.js\" %*\r\n";

/// macOS layouts only: on a Windows runner a real install (Copilot) is found besides the fake tree.
#[cfg(target_os = "macos")]
#[test]
fn a_mac_finds_agents_in_homebrew_the_users_folders_and_the_one_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let places = mac(dir.path());
    let agents = dir.path().join("data/agents");
    let gemini = file(&dir.path().join("opt/homebrew/bin/gemini"), "#!/bin/sh\n");
    let cursor = file(&places.home.join(".local/bin/agent"), "#!/bin/sh\n");
    let p = profile("gemini").unwrap();
    let found = find_program(&places, p, &Saved::default(), &agents).unwrap();
    assert_eq!(
        (found.program.clone(), found.source),
        (gemini, Source::Found)
    );
    assert_eq!(found.place, Some(dir.path().join("opt/homebrew/bin")));
    // another of its names
    let found = find_program(
        &places,
        profile("cursor").unwrap(),
        &Saved::default(),
        &agents,
    )
    .unwrap();
    assert_eq!(found.program, cursor);
    // not installed
    assert!(
        find_program(
            &places,
            profile("copilot").unwrap(),
            &Saved::default(),
            &agents
        )
        .is_none()
    );
    // the program the user chose wins
    let mine = file(&dir.path().join("tools/my-gemini"), "#!/bin/sh\n");
    let saved = Saved {
        command: mine.to_string_lossy().into_owned(),
        ..Saved::default()
    };
    let found = find_program(&places, p, &saved, &agents).unwrap();
    assert_eq!((found.program, found.source), (mine, Source::Chosen));
    // a non-executable file is no program
    std::fs::create_dir_all(dir.path().join("usr/local/bin")).unwrap();
    std::fs::write(dir.path().join("usr/local/bin/copilot"), "x").unwrap();
    assert!(
        find_program(
            &places,
            profile("copilot").unwrap(),
            &Saved::default(),
            &agents
        )
        .is_none()
    );
}

#[test]
fn a_mac_finds_an_agent_inside_its_app_in_applications() {
    let dir = tempfile::tempdir().unwrap();
    let places = mac(dir.path());
    let p = profile("deepseek").unwrap();
    let bin = p.app.unwrap().bin.unwrap();
    let real = file(
        &dir.path()
            .join("Applications/DeepSeek Harness.app")
            .join(bin),
        "#!/bin/sh\n",
    );
    let found = find_program(&places, p, &Saved::default(), &dir.path().join("a")).unwrap();
    assert_eq!((found.program, found.source), (real, Source::App));
}

#[test]
fn windows_finds_npm_shims_native_programs_and_program_files_apps() {
    let dir = tempfile::tempdir().unwrap();
    let places = windows(dir.path());
    let agents = dir.path().join("data/agents");
    let npm = places.home.join("AppData/Roaming/npm");
    let shim = file(&npm.join("gemini.cmd"), GEMINI_SHIM);
    // npm's extensionless shell shim beside it is never the program
    file(&npm.join("gemini"), "#!/bin/sh\n");
    let script = file(
        &npm.join("node_modules/@google/gemini-cli/dist/index.js"),
        "",
    );
    let node = file(&npm.join("node.exe"), "");
    let p = profile("gemini").unwrap();
    let found = find_program(&places, p, &Saved::default(), &agents).unwrap();
    assert_eq!(found.program, shim);
    assert_eq!(windows_shim(&places, &found.command), Some((node, script)));
    assert!(runs_unconfined(&places, &found), "an npm shim is Node");
    // Antigravity's installer folder, and winget's links
    let agy = file(&places.home.join("AppData/Local/agy/bin/agy.exe"), "");
    let found = find_program(
        &places,
        profile("antigravity").unwrap(),
        &Saved::default(),
        &agents,
    )
    .unwrap();
    assert_eq!(found.program, agy);
    assert!(
        !runs_unconfined(&places, &found),
        "a native program stays isolated"
    );
    let copilot = file(
        &places
            .home
            .join("AppData/Local/Microsoft/WinGet/Links/copilot.exe"),
        "",
    );
    let found = find_program(
        &places,
        profile("copilot").unwrap(),
        &Saved::default(),
        &agents,
    )
    .unwrap();
    assert_eq!(found.program, copilot);
    // Scoop's shims under the home folder
    let kimi = file(&places.home.join("scoop/shims/kimi.exe"), "");
    let found = find_program(
        &places,
        profile("kimi").unwrap(),
        &Saved::default(),
        &agents,
    )
    .unwrap();
    assert_eq!(found.program, kimi);
    // a desktop app under Program Files
    std::fs::create_dir_all(dir.path().join("Program Files/Qoder")).unwrap();
    assert_eq!(
        places.app_found("Qoder"),
        Some(dir.path().join("Program Files/Qoder"))
    );
}

/// AG53, decisions 306–307: one Windows policy, tested on any computer.
#[test]
fn windows_offers_no_direct_and_no_tools_and_runs_node_agents_unconfined_while_a_mac_is_unchanged()
{
    use super::{PROFILES, Platform, policy};
    let (win, mac) = (policy(Platform::Windows), policy(Platform::Mac));
    assert!(!win.direct, "Direct is hidden on Windows");
    assert!(!win.tools, "no Spectrum tools for local agents on Windows");
    assert!(!win.unconfined(false), "a native program stays isolated");
    assert!(win.unconfined(true), "a Node program runs unconfined");
    assert!(mac.direct && mac.tools && !mac.unconfined(true) && !mac.unconfined(false));
    for p in PROFILES {
        assert_eq!(mac.unavailable(p), p.planned, "{}", p.id);
    }
    // the four Node-based agents stay available on Windows (unlike 2.8.1), unconfined with the notice
    for id in ["codex", "claude", "pi", "zcode"] {
        let p = profile(id).unwrap();
        assert!(p.adapter.is_some(), "{id} runs a Node adapter");
        assert_eq!(win.unavailable(p), None, "{id}");
    }
    // OpenCode 2's own server port is still unavailable on Windows; WorkBuddy is planned everywhere
    assert!(win.unavailable(profile("opencode").unwrap()).is_some());
    assert!(win.unavailable(profile("workbuddy").unwrap()).is_some());
}

fn launch_at<'a>(places: &'a Places, data: &'a Path, work: &Path) -> Where<'a> {
    Where {
        places,
        data_dir: data,
        workspace: work.to_path_buf(),
        home: work.join("home"),
        forbidden: Vec::new(),
        key: None,
        windows_worker: None,
        on_refused: None,
    }
}

#[test]
fn windows_starts_node_agents_with_normal_access_and_native_ones_isolated() {
    let dir = tempfile::tempdir().unwrap();
    let places = windows(dir.path());
    let data = dir.path().join("data");
    let npm = places.home.join("AppData/Roaming/npm");
    file(&npm.join("gemini.cmd"), GEMINI_SHIM);
    let script = file(
        &npm.join("node_modules/@google/gemini-cli/dist/index.js"),
        "",
    );
    let node = file(&npm.join("node.exe"), "");
    file(&places.home.join("AppData/Local/agy/bin/agy.exe"), "");
    let gemini = launch_options(
        profile("gemini").unwrap(),
        &Saved::default(),
        launch_at(&places, &data, dir.path()),
    )
    .unwrap();
    assert_eq!(gemini.spawn.windows_tier, WindowsTier::Unconfined);
    assert!(gemini.unconfined);
    assert_eq!(gemini.spawn.command, node.to_string_lossy());
    assert!(
        gemini
            .spawn
            .args
            .contains(&script.to_string_lossy().into_owned())
    );
    let agy = launch_options(
        profile("antigravity").unwrap(),
        &Saved::default(),
        launch_at(&places, &data, dir.path()),
    )
    .unwrap();
    assert_eq!(agy.spawn.windows_tier, WindowsTier::AppContainer);
    assert!(!agy.unconfined);
    // a Mac confines both
    let dir = tempfile::tempdir().unwrap();
    let places = mac(dir.path());
    file(&dir.path().join("opt/homebrew/bin/gemini"), "#!/bin/sh\n");
    let gemini = launch_options(
        profile("gemini").unwrap(),
        &Saved::default(),
        launch_at(&places, &data, dir.path()),
    )
    .unwrap();
    assert!(!gemini.unconfined);
    assert_ne!(gemini.spawn.windows_tier, WindowsTier::Unconfined);
}

/// Lays out an installed adapter as npm leaves it.
fn install_fake(agent_dir: &Path, id: &str, version: &str) {
    let a = profile(id).unwrap().adapter.unwrap();
    let package = adapters_dir(agent_dir, id)
        .join(version)
        .join("node_modules")
        .join(a.package);
    file(
        &package.join("package.json"),
        &json!({ "version": version }).to_string(),
    );
    file(&package.join(a.bin), "");
}

#[test]
fn an_older_adapter_says_update_needed_with_both_versions_and_the_pinned_one_is_used() {
    let dir = tempfile::tempdir().unwrap();
    let mut places = mac(dir.path());
    let node = file(&dir.path().join("node/bin/node"), "#!/bin/sh\n");
    places
        .vars
        .insert("SPECTRUM_NODE".into(), node.to_string_lossy().into_owned());
    let agents = dir.path().join("agents");
    let p = profile("codex").unwrap();
    let pinned = p.adapter.unwrap().version;
    // none: an adapter is needed
    let e = entry(&places, &agents, p, &Saved::default(), false, true);
    assert_eq!(e.state, State::Adapter);
    install_fake(&agents, "codex", "0.0.1");
    let old = adapter_found(p, &agents).unwrap();
    assert!(!old.current);
    let e = entry(&places, &agents, p, &Saved::default(), false, true);
    assert_eq!(e.state, State::Update);
    assert_eq!(e.state.chip(spectrum_i18n::Locale::EnAu).0, "Update needed");
    let line = words::status_line(&e, spectrum_i18n::Locale::EnAu);
    assert!(line.contains("0.0.1") && line.contains(pinned), "{line}");
    let why = super::launch::not_found(&places, p, &Saved::default(), &agents);
    assert!(
        why.contains("installed 0.0.1") && why.contains(pinned),
        "{why}"
    );
    assert_eq!(
        words::next_step(&e, spectrum_i18n::Locale::EnAu)
            .unwrap()
            .action,
        Some(words::Action::Update)
    );
    // the pinned one, run on the Node found
    install_fake(&agents, "codex", pinned);
    let found = find_program(&places, p, &Saved::default(), &agents).unwrap();
    assert_eq!(found.source, Source::Spectrum);
    assert_eq!(found.command, node);
    assert!(found.args[0].ends_with(p.adapter.unwrap().bin));
}

/// visual-16: a Node-based agent on Windows isn't isolated, and its card's next step mustn't say it is.
#[test]
fn an_agent_with_normal_access_is_not_said_to_start_in_isolation() {
    let dir = tempfile::tempdir().unwrap();
    let mut places = mac(dir.path());
    let node = file(&dir.path().join("node/bin/node"), "#!/bin/sh\n");
    places
        .vars
        .insert("SPECTRUM_NODE".into(), node.to_string_lossy().into_owned());
    let agents = dir.path().join("agents");
    let p = profile("codex").unwrap();
    install_fake(&agents, "codex", p.adapter.unwrap().version);
    let mut e = entry(&places, &agents, p, &Saved::default(), false, true);
    e.state = State::Untested;
    for locale in [
        spectrum_i18n::Locale::EnAu,
        spectrum_i18n::Locale::ZhTw,
        spectrum_i18n::Locale::ZhHk,
        spectrum_i18n::Locale::ZhCn,
    ] {
        e.unconfined = false;
        let isolated = words::next_step(&e, locale).unwrap().text;
        e.unconfined = true;
        let normal = words::next_step(&e, locale).unwrap().text;
        assert_ne!(isolated, normal, "{locale:?}");
        assert!(
            !["isolation", "隔離", "隔离"]
                .iter()
                .any(|w| normal.contains(w)),
            "{normal}"
        );
    }
}

#[test]
fn an_install_is_kept_only_when_every_package_matches_the_lock() {
    let a = profile("claude").unwrap().adapter.unwrap();
    let lock: Value = serde_json::from_str(a.lock).unwrap();
    let mut installed = json!({ "packages": {} });
    for (rel, want) in lock["packages"].as_object().unwrap() {
        if !rel.is_empty() {
            installed["packages"][rel] = want.clone();
        }
    }
    assert!(verify_install(&lock, &installed, &a));
    let top = format!("node_modules/{}", a.package);
    let mut tampered = installed.clone();
    tampered["packages"][&top]["integrity"] = json!("sha512-other");
    assert!(!verify_install(&lock, &tampered, &a));
    let mut extra = installed.clone();
    extra["packages"]["node_modules/left-pad"] = json!({ "version": "1.0.0" });
    assert!(
        !verify_install(&lock, &extra, &a),
        "a package the lock lacks"
    );
    let mut older = installed;
    older["packages"][&top]["version"] = json!("0.0.1");
    assert!(!verify_install(&lock, &older, &a));
}

#[derive(Default)]
struct Keys(Mutex<BTreeMap<String, BTreeMap<String, String>>>);

impl VariableStore for Keys {
    fn held(&self, name: &str) -> Result<BTreeMap<String, String>, String> {
        Ok(self.0.lock().get(name).cloned().unwrap_or_default())
    }

    fn hold(&self, name: &str, values: &BTreeMap<String, String>) -> Result<(), String> {
        self.0.lock().insert(name.to_owned(), values.clone());
        Ok(())
    }
}

#[test]
fn keys_go_to_the_key_store_and_an_old_plain_key_moves_there() {
    let dir = tempfile::tempdir().unwrap();
    let keys = Arc::new(Keys::default());
    let agents =
        LocalAgents::new(dir.path().to_path_buf(), keys.clone()).with_places(mac(dir.path()));
    // 2.8 kept the key in config.json
    file(
        &dir.path().join("agents/config.json"),
        &json!({ "gemini": { "apiKey": "old-key", "network": { "mode": "hosts" } } }).to_string(),
    );
    let listed = agents.list().unwrap();
    let gemini = listed.iter().find(|e| e.id() == "gemini").unwrap();
    assert!(gemini.has_key && gemini.network.listed);
    assert_eq!(keys.held("agent:gemini").unwrap()["apiKey"], "old-key");
    let text = std::fs::read_to_string(dir.path().join("agents/config.json")).unwrap();
    assert!(!text.contains("old-key"), "{text}");
    agents
        .save(
            "gemini",
            &Setup {
                api_key: Some("new-key".into()),
                ..Setup::default()
            },
        )
        .unwrap();
    assert_eq!(keys.held("agent:gemini").unwrap()["apiKey"], "new-key");
    agents
        .save(
            "gemini",
            &Setup {
                api_key: Some(String::new()),
                ..Setup::default()
            },
        )
        .unwrap();
    assert!(!agents.entry("gemini").unwrap().has_key);
    assert!(agents.save("nobody", &Setup::default()).is_err());
}

#[test]
fn login_files_are_copied_only_as_small_regular_files() {
    let dir = tempfile::tempdir().unwrap();
    let places = mac(dir.path());
    let agents = LocalAgents::new(dir.path().join("data"), Arc::new(Keys::default()))
        .with_places(places.clone());
    let p = profile("gemini").unwrap();
    assert!(
        agents.import_login("gemini").is_err(),
        "nothing to copy yet"
    );
    let rel = p.login[0];
    file(&places.home.join(rel), "{\"token\":1}");
    assert_eq!(agents.import_login("gemini").unwrap(), 1);
    let home = agents.home("gemini").unwrap();
    assert!(home.join(rel).is_file());
    std::fs::write(places.home.join(rel), vec![b'x'; 1024 * 1024 + 1]).unwrap();
    assert!(agents.import_login("gemini").is_err(), "over 1 MB");
}

/// An agent that answers each method from a recording.
async fn recorded(
    stream: tokio::io::DuplexStream,
    answers: HashMap<&'static str, Result<Value, (i64, &'static str)>>,
) {
    let (read, mut write) = tokio::io::split(stream);
    let mut lines = BufReader::new(read).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let message: Value = serde_json::from_str(&line).unwrap();
        let Some(method) = message["method"].as_str() else {
            continue;
        };
        let reply = match answers.get(method) {
            Some(Ok(result)) => json!({ "jsonrpc": "2.0", "id": message["id"], "result": result }),
            Some(Err((code, text))) => {
                json!({ "jsonrpc": "2.0", "id": message["id"], "error": { "code": code, "message": text } })
            }
            None => continue,
        };
        let _ = write.write_all(format!("{reply}\n").as_bytes()).await;
    }
}

struct Nobody;

impl AcpClient for Nobody {
    fn request(
        &self,
        _: String,
        _: Value,
    ) -> futures::future::BoxFuture<'static, Result<Value, RpcError>> {
        Box::pin(async { Err(RpcError::refused("no")) })
    }

    fn notify(&self, _: &str, _: Value) {}
}

async fn replay(
    answers: HashMap<&'static str, Result<Value, (i64, &'static str)>>,
    auth: Option<&str>,
) -> (TestEnd, Value) {
    let (ours, theirs) = tokio::io::duplex(1 << 16);
    tokio::spawn(recorded(theirs, answers));
    let (read, write) = tokio::io::split(ours);
    let connection = Connection::open(read, write, Arc::new(Nobody));
    let (end, methods, _) = test_over(
        &connection,
        Path::new("/tmp"),
        auth,
        &[],
        Duration::from_millis(500),
    )
    .await;
    (end, methods)
}

fn hello() -> Value {
    json!({ "protocolVersion": 1, "authMethods": [{ "id": "chatgpt", "name": "ChatGPT login" }, { "id": "openai-api-key" }] })
}

#[tokio::test]
async fn recorded_tests_read_as_ready_sign_in_refused_and_not_acp() {
    let ready = replay(
        HashMap::from([
            ("initialize", Ok(hello())),
            ("session/new", Ok(json!({ "sessionId": "s1" }))),
        ]),
        None,
    )
    .await;
    let r = test_result(&ready.0, &ready.1, None, &[]);
    assert!(r.ok && r.code == "ready");
    // asked for a sign-in, nothing given: the methods it offered are named
    let asked = replay(
        HashMap::from([
            ("initialize", Ok(hello())),
            (
                "session/new",
                Err((AUTH_REQUIRED, "Authentication required")),
            ),
        ]),
        None,
    )
    .await;
    let r = test_result(&asked.0, &asked.1, None, &[]);
    assert_eq!((r.code.as_str(), r.refused.as_deref()), ("sign-in", None));
    assert_eq!(r.methods, ["ChatGPT login", "openai-api-key"]);
    // the key it was given, refused
    let refused = replay(
        HashMap::from([
            ("initialize", Ok(hello())),
            ("authenticate", Err((AUTH_REQUIRED, "bad key sk-secret"))),
        ]),
        Some("openai-api-key"),
    )
    .await;
    let r = test_result(
        &refused.0,
        &refused.1,
        Some(SignIn::Key),
        &["sk-secret".into()],
    );
    assert_eq!(
        (r.code.as_str(), r.refused.as_deref()),
        ("sign-in", Some("key"))
    );
    // another error, the key hidden from its words
    let error = replay(
        HashMap::from([
            ("initialize", Ok(hello())),
            ("session/new", Err((-32603, "boom with sk-secret"))),
        ]),
        None,
    )
    .await;
    let r = test_result(&error.0, &error.1, None, &["sk-secret".into()]);
    assert_eq!(r.code, "error");
    assert_eq!(r.detail.as_deref(), Some("boom with [hidden]"));
    let old = replay(
        HashMap::from([("initialize", Ok(json!({ "protocolVersion": 0 })))]),
        None,
    )
    .await;
    assert_eq!(test_result(&old.0, &old.1, None, &[]).code, "not-acp");
    let silent = replay(HashMap::new(), None).await;
    assert_eq!(test_result(&silent.0, &silent.1, None, &[]).code, "timeout");
}

#[test]
fn a_refused_key_or_login_is_named_with_the_way_back() {
    let codex = profile("codex").unwrap();
    let key = sign_in_needed(codex, Some(SignIn::Key), false, true);
    assert!(
        key.contains("refused the saved API key") && key.contains("Settings › Agents"),
        "{key}"
    );
    let login = sign_in_needed(codex, Some(SignIn::Login), false, true);
    assert!(
        login.contains("refused the copied login") && login.contains("copy the login again"),
        "{login}"
    );
    let none = sign_in_needed(codex, None, false, false);
    assert!(none.contains("needs a sign-in"), "{none}");
    let model = sign_in_needed(profile("opencode").unwrap(), None, true, true);
    assert!(model.contains("choose a model"), "{model}");
}

#[test]
fn turns_end_as_sign_in_ended_without_changes_or_failed() {
    let codex = profile("codex").unwrap();
    let auth = AcpError::Rpc(RpcError {
        code: AUTH_REQUIRED,
        message: "auth".into(),
        data: None,
    });
    let turn = |result, updates: &[Value], changed| {
        turn_outcome(&Turn {
            profile: codex,
            result,
            cancelled: false,
            changed,
            updates,
            sign_in: Some(SignIn::Key),
        })
    };
    assert_eq!(turn(Err(&auth), &[], false), Outcome::SignIn);
    let done = json!({ "stopReason": "end_turn" });
    let flagged = [
        json!({ "sessionUpdate": "session_info_update", "_meta": { "codex": { "error": { "message": "Quota exceeded" } } } }),
    ];
    match turn(Ok(&done), &flagged, false) {
        Outcome::Completed(Some(words)) => {
            assert!(
                words.starts_with("Ended without changes.") && words.contains("Quota exceeded"),
                "{words}"
            );
        }
        other => panic!("{other:?}"),
    }
    // a turn that changed files ended well
    assert_eq!(turn(Ok(&done), &flagged, true), Outcome::Completed(None));
    assert_eq!(turn(Ok(&done), &[], false), Outcome::Completed(None));
    // Antigravity's refusal said as its reply
    let agy = profile("antigravity").unwrap();
    let said = [
        json!({ "sessionUpdate": "agent_message_chunk", "content": { "text": "⚠ agent executor error: API key not valid." } }),
    ];
    let out = turn_outcome(&Turn {
        profile: agy,
        result: Ok(&done),
        cancelled: false,
        changed: false,
        updates: &said,
        sign_in: Some(SignIn::Key),
    });
    assert_eq!(out, Outcome::SignIn);
}

#[test]
fn a_persona_goes_in_the_first_message_only_where_the_agent_takes_no_system_prompt() {
    let persona = Persona {
        name: "Referee".into(),
        prompt: "Be strict.".into(),
    };
    let none = json!({});
    let system = json!({ "sessionCapabilities": { "systemPrompt": true } });
    let first = persona_in_message(Some(&persona), true, &none).unwrap();
    assert!(first.contains("Referee") && first.contains("<persona>\nBe strict.\n</persona>"));
    assert_eq!(
        persona_in_message(Some(&persona), false, &none),
        None,
        "only a new session's first message"
    );
    assert_eq!(
        persona_in_message(Some(&persona), true, &system),
        None,
        "told in its system prompt instead"
    );
    assert_eq!(persona_in_message(None, true, &none), None);
}

/// ai-01: the app drops a session on its own thread, which has no Tokio runtime.
#[cfg(target_os = "macos")]
#[test]
fn a_connected_session_dropped_outside_the_runtime_ends_its_agent() {
    // answers initialize and session/new, then waits
    const AGENT: &str = r#"#!/bin/sh
while read -r line; do
  id=$(printf '%s' "$line" | /usr/bin/sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case "$line" in
    *'"initialize"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"authMethods":[]}}\n' "$id" ;;
    *'"session/new"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"s1"}}\n' "$id" ;;
  esac
done
"#;
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let program = file(&base.join("tools/gemini"), AGENT);
    let root = base.join("project");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tex"), "x").unwrap();
    file(
        &base.join("data/agents/config.json"),
        &json!({ "gemini": { "command": program } }).to_string(),
    );
    let agents =
        LocalAgents::new(base.join("data"), Arc::new(Keys::default())).with_places(mac(&base));
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let session = runtime
        .block_on(agents.start(super::session::Start {
            agent_id: "gemini".into(),
            root,
            run_dir: base.join("data/agents/runs/r1"),
            mode: crate::workspace::Mode::Isolated,
            persona: None,
            preset: BTreeMap::new(),
            skills: Vec::new(),
            withheld: Arc::new(|_| Vec::new()),
        }))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(session.is_connected());
    // New session in the panel, on the UI thread
    let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(session)));
    assert!(dropped.is_ok(), "dropping the session panicked");
}

/// `words::unavailable` gives `OpenCode`'s reason for any agent that is off on Windows, so there may be no other;
/// and the agents 2.8.1 called experimental still say why.
#[test]
fn a_card_says_why_an_agent_is_off_or_experimental() {
    use super::profiles::PROFILES;
    let ids = |on: fn(&super::profiles::Profile) -> bool| {
        PROFILES
            .iter()
            .filter(|p| on(p))
            .map(|p| p.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(|p| p.windows.is_some()), ["opencode"]);
    assert_eq!(ids(|p| p.experimental.is_some()), ["qoder", "pi", "zcode"]);
}

/// The planned agent's card is in the UI's language; the protocol's own refusal stays English.
#[test]
fn the_planned_agent_says_why_in_every_language() {
    use spectrum_i18n::Locale;
    let p = profile("workbuddy").unwrap();
    let english = words::unavailable(p, Locale::EnAu).unwrap();
    assert_eq!(p.planned.unwrap(), format!("Planned. {english}"));
    assert_eq!(
        super::profiles::PROFILES
            .iter()
            .filter(|p| p.planned.is_some())
            .count(),
        1
    );
    for locale in [Locale::ZhTw, Locale::ZhHk, Locale::ZhCn] {
        let why = words::unavailable(p, locale).unwrap();
        assert!(!why.contains("registered"), "{why}");
    }
}
