//! Everything a session or a Test starts an agent with (2.8's `launchOptions`): its program and arguments, the
//! key or copied login it signs in with, its private home's settings, its folders and its network rule.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::adapter;
use super::config::{self, Saved, chosen_command, network_of, setup_of};
use super::discover::{Places, agent_app, find_program, windows_shim};
use super::profiles::Profile;
use crate::network::{GateOptions, HostList, RefusedHook};
use crate::sandbox::{SpawnOptions, WindowsTier};
use crate::store::{StoreError, refused};

/// What the agent signs in with, which a refusal names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignIn {
    Key,
    Login,
}

impl SignIn {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Key => "key",
            Self::Login => "login",
        }
    }
}

/// What starts an agent.
pub struct Launch {
    pub spawn: SpawnOptions,
    /// The ACP authentication asked for before the first session.
    pub auth_method: Option<String>,
    pub sign_in: Option<SignIn>,
    pub air: Vec<String>,
    /// The setup it started with, so a result is recorded only against it.
    pub setup: String,
    /// The key's text, hidden from anything shown.
    pub secrets: Vec<String>,
    pub program: String,
    /// Its own server may use a port on this computer: told once a session.
    pub loopback: Option<&'static str>,
    pub listed: bool,
    /// Windows: it runs with the user's normal access ([`WindowsTier::Unconfined`]).
    pub unconfined: bool,
}

/// Where the session runs, and how a refused host is told.
pub struct Where<'a> {
    pub places: &'a Places,
    pub data_dir: &'a Path,
    pub workspace: PathBuf,
    pub home: PathBuf,
    pub forbidden: Vec<PathBuf>,
    pub key: Option<String>,
    pub windows_worker: Option<PathBuf>,
    pub on_refused: Option<RefusedHook>,
}

/// What the agent signs in with: with both, an agent with a key method uses the user's choice, else the key;
/// another gets both and picks itself, so neither is named.
pub fn sign_in_of(profile: &Profile, saved: &Saved, has_key: bool, home: &Path) -> Option<SignIn> {
    let login =
        saved.login_copied.is_some() && profile.login.iter().any(|rel| home.join(rel).is_file());
    if profile.key_auth.is_some() {
        return if has_key && !(login && saved.sign_in_with.as_deref() == Some("login")) {
            Some(SignIn::Key)
        } else if login {
            Some(SignIn::Login)
        } else {
            None
        };
    }
    match (has_key, login) {
        (true, false) => Some(SignIn::Key),
        (false, true) => Some(SignIn::Login),
        _ => None,
    }
}

/// Why an agent's program can't be started, in the user's words.
pub fn not_found(places: &Places, profile: &Profile, saved: &Saved, agent_dir: &Path) -> String {
    if chosen_command(profile, saved).is_empty()
        && let Some(old) = adapter::adapter_found(profile, agent_dir)
        && !old.current
    {
        return format!(
            "{}’s adapter is out of date: installed {}, needs {}. Update it in Settings › Agents.",
            profile.name,
            old.version,
            profile.adapter.map(|a| a.version).unwrap_or_default()
        );
    }
    if let (Some(_), Some(app)) = (agent_app(places, profile), profile.app) {
        return format!(
            "{} is installed, but its agent mode needs the {} CLI. Install it, then try again.",
            app.name, profile.name
        );
    }
    format!(
        "{} was not found. Install it, or choose its program in Settings › Agents.",
        profile.name
    )
}

/// Builds the launch. Blocking (it writes Codex's settings in the private home): background only.
#[allow(clippy::too_many_lines)]
#[cfg_attr(
    not(test),
    allow(clippy::needless_update, reason = "tests add a field")
)]
pub fn launch_options(
    profile: &'static Profile,
    saved: &Saved,
    at: Where<'_>,
) -> Result<Launch, StoreError> {
    if let Some(why) = profile.unavailable() {
        return refused(why);
    }
    let agent_dir = config::agent_dir(at.data_dir);
    let places = at.places;
    let Some(found) = find_program(places, profile, saved, &agent_dir) else {
        return refused(not_found(places, profile, saved, &agent_dir));
    };
    if let Some(needs) = found.needs.as_ref().filter(|n| !n.found()) {
        return refused(format!(
            "{} needs {}, which was not found. Install it, then try again.",
            profile.name, needs.name
        ));
    }
    let has_key = at.key.as_deref().is_some_and(|k| !k.is_empty());
    let key_env = if saved.key_env.is_empty() {
        profile.key().to_owned()
    } else {
        saved.key_env.clone()
    };
    let network = network_of(profile, saved);
    let listed = network.enforced && network.listed;
    let mut args = found.args.clone();
    args.extend(
        saved
            .args
            .clone()
            .unwrap_or_else(|| profile.args.iter().map(|a| (*a).to_owned()).collect()),
    );
    // Advanced can't take these away
    for (id, flag) in [
        ("claude", "--hide-claude-auth"),
        ("antigravity", "--disable-telemetry"),
    ] {
        if profile.id == id && !args.iter().any(|a| a == flag) {
            args.push(flag.to_owned());
        }
    }
    let sign_in = sign_in_of(profile, saved, has_key, &at.home);
    let mut forbidden = at.forbidden.clone();
    let mut env: Vec<(String, String)> = Vec::new();
    let home = |rel: &str| at.home.join(rel).to_string_lossy().into_owned();
    if profile.id == "codex" {
        // Codex keeps a login in CODEX_HOME/auth.json, which its key sign-in would overwrite: a key session has
        // a Codex home of its own, the key in memory only, and the copied login out of its reach. Held to its
        // list, no sync of OpenAI's plugin catalogue at start.
        let keyed = sign_in == Some(SignIn::Key);
        let codex_home = at.home.join(if keyed { ".codex-key" } else { ".codex" });
        std::fs::create_dir_all(&codex_home)?;
        let mut toml = Vec::new();
        if keyed {
            toml.push("cli_auth_credentials_store = \"ephemeral\"");
        }
        if listed {
            toml.push("[features]\nplugins = false");
        }
        std::fs::write(
            codex_home.join("config.toml"),
            format!("{}\n", toml.join("\n")),
        )?;
        if keyed {
            forbidden.push(at.home.join(".codex"));
            env.push(("CODEX_HOME".into(), home(".codex-key")));
        }
        // declared AIR, codex-acp would ask the model for a next message after every turn, never shown
        env.push(("CODEX_ACP_PROMPT_SUGGESTIONS".into(), "false".into()));
        // Codex's own command sandbox can't start inside Spectrum's isolation, which holds it instead
        env.push(("INITIAL_AGENT_MODE".into(), "agent-full-access".into()));
    }
    if let (Some(key), false) = (
        at.key
            .clone()
            .filter(|k| !k.is_empty() && !key_env.is_empty()),
        profile.key_auth.is_some() && sign_in == Some(SignIn::Login),
    ) {
        env.push((key_env.clone(), key));
    }
    match profile.id {
        "zcode" => env.push(("ZCODE_ACP_MODE".into(), "build".into())),
        // its self-updater would write beside a program isolation keeps read-only
        "antigravity" => env.push(("AGY_CLI_DISABLE_AUTO_UPDATE".into(), "true".into())),
        "claude" => {
            // Claude Code keeps its temporary files in /tmp/claude-<uid>, which isolation doesn't open
            env.push(("CLAUDE_CODE_TMPDIR".into(), home("tmp")));
            if listed {
                env.push((
                    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".into(),
                    "1".into(),
                ));
            }
        }
        _ => {}
    }
    if let Some(needs) = &found.needs
        && let Some(path) = &needs.path
    {
        env.push((needs.env.to_owned(), path.to_string_lossy().into_owned()));
    }
    let mut runtime_paths: Vec<PathBuf> = saved.runtime_paths.iter().map(PathBuf::from).collect();
    runtime_paths.extend(found.reads.iter().cloned());
    if let Some(needs) = &found.needs {
        runtime_paths.extend(needs.reads.iter().cloned());
    }
    let mut command = found.command.clone();
    let mut tier = WindowsTier::AppContainer;
    // an npm shim runs as node.exe and its script
    if places.windows
        && let Some((node, script)) = windows_shim(places, &found.command)
    {
        let mut shimmed = vec![
            "--preserve-symlinks".to_owned(),
            "--preserve-symlinks-main".to_owned(),
            script.to_string_lossy().into_owned(),
        ];
        shimmed.append(&mut args);
        args = shimmed;
        if let Some(dir) = script.parent() {
            runtime_paths.push(dir.to_path_buf());
        }
        command = node;
    }
    runtime_paths.dedup();
    let proxy = spectrum_core::net::current_proxy();
    let gate = (listed || proxy.is_some()).then(|| {
        let data_dir = at.data_dir.to_path_buf();
        let hosts: Option<HostList> = listed.then(|| {
            // the list as it is at each connection, so a host the user allows works without a restart
            Arc::new(move || {
                let saved = config::load(&data_dir)
                    .ok()
                    .and_then(|all| all.get(profile.id).cloned())
                    .unwrap_or_default();
                network_of(profile, &saved).all_hosts()
            }) as HostList
        });
        GateOptions {
            hosts,
            on_refused: at.on_refused.clone(),
            proxy: Some(Arc::new(spectrum_core::net::current_proxy)),
            ..GateOptions::default()
        }
    });
    if gate.is_some() {
        tier = WindowsTier::Restricted;
    }
    // Windows can't give Node its own pipes inside isolation without opening the user's files (DECISIONS 306)
    let unconfined = places.windows && is_node(&command);
    if unconfined {
        tier = WindowsTier::Unconfined;
    }
    let loopback = network.loopback.filter(|(_, on)| *on && network.enforced);
    let spawn = SpawnOptions {
        command: command.to_string_lossy().into_owned(),
        args,
        workspace: at.workspace,
        home: at.home.clone(),
        runtime_executable: Some(command),
        runtime_paths,
        forbidden_roots: forbidden,
        env,
        gate,
        loopback: loopback.is_some(),
        windows_worker: at.windows_worker,
        windows_tier: tier,
        ..SpawnOptions::default()
    };
    let auth_method = profile
        .auth
        .or(profile.key_auth.filter(|_| sign_in == Some(SignIn::Key)))
        .map(str::to_owned);
    Ok(Launch {
        spawn,
        auth_method,
        sign_in,
        air: profile.air.iter().map(|a| (*a).to_owned()).collect(),
        setup: setup_of(saved, at.key.as_deref()),
        secrets: at.key.into_iter().filter(|k| !k.is_empty()).collect(),
        program: found.program.to_string_lossy().into_owned(),
        loopback: loopback.map(|(server, _)| server),
        listed,
        unconfined,
    })
}

/// Whether a program is Node itself (`node`, `node.exe`).
pub fn is_node(program: &Path) -> bool {
    program
        .file_stem()
        .is_some_and(|s| s.eq_ignore_ascii_case("node"))
}

/// Whether the agent found would run with the user's normal access: on Windows, a Node-based one (an npm
/// shim, or an adapter Spectrum installed, which runs on Node).
pub fn runs_unconfined(places: &Places, found: &super::discover::Found) -> bool {
    places.windows && (is_node(&found.command) || windows_shim(places, &found.command).is_some())
}
