//! Each agent's setup in `DATA_DIR/agents/config.json`, 2.8's file: the program chosen, launcher arguments,
//! runtime folders, the key's variable, the copied login, the network rule, the last Test and the agent's
//! menus. Keys themselves live in the key store (held as `agent:<id>`); a 2.8 key in the file moves there.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::profiles::{PROVIDER_KEYS, Profile};
use crate::network::{TOOL_HOSTS, clean_host, clean_hosts};
use crate::store::StoreError;

/// What the last Test, or a session, found for a program.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    #[serde(default)]
    pub ok: bool,
    /// `ready`, `sign-in`, `error`, `timeout`, `exited` or `not-acp`.
    pub code: String,
    /// The credential it refused: `key` or `login`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    /// The sign-in methods it offered.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub methods: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    #[serde(default)]
    pub at: String,
}

/// Where an agent may connect, as saved: only what differs from the profile.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedNetwork {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosts: Vec<String>,
    /// `false` turns the local-port switch off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loopback: Option<bool>,
}

/// One agent's entry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    /// The program the user chose: a path, or another name; empty for the profile's own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(default)]
    pub runtime_paths: Vec<String>,
    /// 2.8 kept the key here; 3.0.0 moves it to the key store and leaves this empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub api_key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key_env: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login_copied: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<SavedNetwork>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in_with: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<TestResult>,
    /// The agent's menus as its last session or Test reported them (`configOptions`, `modes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub fn agent_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("agents")
}

fn config_file(data_dir: &Path) -> PathBuf {
    agent_dir(data_dir).join("config.json")
}

static LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

/// Every agent's entry; none before the first save.
pub fn load(data_dir: &Path) -> Result<BTreeMap<String, Saved>, StoreError> {
    match std::fs::read(config_file(data_dir)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| {
            StoreError::Refused(
                "Spectrum couldn’t read the agents’ settings (agents/config.json).".into(),
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(e.into()),
    }
}

/// Changes one agent's entry, one change at a time across the app, so a Test's result and a Settings save
/// never overwrite each other. Blocking.
pub fn update<T>(
    data_dir: &Path,
    id: &str,
    change: impl FnOnce(&mut Saved) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let _held = LOCK.lock();
    let mut all = load(data_dir)?;
    let entry = all.entry(id.to_owned()).or_default();
    let out = change(entry)?;
    let dir = agent_dir(data_dir);
    std::fs::create_dir_all(&dir)?;
    let file = config_file(data_dir);
    let bytes = serde_json::to_vec_pretty(&all).map_err(|e| StoreError::Refused(e.to_string()))?;
    spectrum_core::write_atomic(&file, &bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600));
    }
    Ok(out)
}

/// The program the user chose: a path, or a name other than the profile's own (2.0 saved the default name).
pub fn chosen_command(profile: &Profile, saved: &Saved) -> String {
    let command = saved.command.trim();
    if command.is_empty() || command == profile.command || profile.alt.contains(&command) {
        String::new()
    } else {
        command.to_owned()
    }
}

/// Where an agent may connect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    /// Held to its list (`true`), or any public HTTPS host.
    pub listed: bool,
    pub provider: Vec<String>,
    pub tools: Vec<String>,
    /// The hosts the user added.
    pub hosts: Vec<String>,
    /// Whether this platform can hold an agent to a list (macOS).
    pub enforced: bool,
    /// Its documentation says enough to expect it to work held to its list.
    pub sure: bool,
    /// For an agent with its own server: what it is, and the user's switch (on unless turned off).
    pub loopback: Option<(&'static str, bool)>,
}

impl Network {
    /// Every host an agent held to its list may reach.
    pub fn all_hosts(&self) -> Vec<String> {
        let mut all = self.provider.clone();
        all.extend(self.tools.iter().cloned());
        all.extend(self.hosts.iter().cloned());
        all
    }
}

/// The agent's network rule: the user's choice, else Any host (no profile starts on its list yet).
pub fn network_of(profile: &Profile, saved: &Saved) -> Network {
    let net = saved.network.clone().unwrap_or_default();
    Network {
        listed: net.mode.as_deref() == Some("hosts"),
        provider: profile.hosts.iter().map(|h| (*h).to_owned()).collect(),
        tools: TOOL_HOSTS.iter().map(|h| (*h).to_owned()).collect(),
        hosts: clean_hosts(&net.hosts),
        enforced: cfg!(target_os = "macos"),
        sure: profile.documented,
        loopback: profile
            .loopback
            .map(|server| (server, net.loopback != Some(false))),
    }
}

/// A change from Settings › Agents; `None` keeps what is saved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Setup {
    pub command: Option<String>,
    pub args: Option<Vec<String>>,
    pub runtime_paths: Option<Vec<String>>,
    pub key_env: Option<String>,
    /// A new key; `Some("")` removes the saved one.
    pub api_key: Option<String>,
    /// `hosts` or `any`.
    pub network_mode: Option<String>,
    pub network_hosts: Option<Vec<String>>,
    pub loopback: Option<bool>,
    /// `key` or `login`.
    pub sign_in_with: Option<String>,
}

fn refused<T>(message: impl Into<String>) -> Result<T, StoreError> {
    Err(StoreError::Refused(message.into()))
}

/// What a key change does to the stored key: nothing, store this one, or forget it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyChange {
    Keep,
    Store(String),
    Forget,
}

/// Checks a change and applies it to `old`. The key itself is the caller's to keep: the answer says what to
/// do with it. A change that touches what a Test found drops the Test.
pub fn apply_setup(
    profile: &Profile,
    old: &mut Saved,
    setup: &Setup,
    had_key: bool,
) -> Result<KeyChange, StoreError> {
    let command = setup.command.as_ref().map_or_else(
        || chosen_command(profile, old),
        |c| {
            chosen_command(
                profile,
                &Saved {
                    command: c.clone(),
                    ..Saved::default()
                },
            )
        },
    );
    let args = setup.args.clone().or_else(|| old.args.clone());
    let runtime_paths = setup
        .runtime_paths
        .clone()
        .unwrap_or_else(|| old.runtime_paths.clone());
    if command.contains('\0')
        || command.len() > 4096
        || args
            .as_ref()
            .is_some_and(|a| a.len() > 40 || a.iter().any(|x| x.contains('\0') || x.len() > 4096))
    {
        return refused("Invalid executable or arguments.");
    }
    let mac_app = Path::new(command.trim_end_matches('/'))
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("app"));
    if mac_app && !(cfg!(target_os = "macos") && profile.app.is_some_and(|a| a.bin.is_some())) {
        let name = Path::new(command.trim_end_matches('/'))
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return refused(format!(
            "{name} has no {} agent inside it. Choose the {} CLI ({}) instead.",
            profile.name, profile.name, profile.command
        ));
    }
    if runtime_paths.len() > 20 || runtime_paths.iter().any(|p| !Path::new(p).is_absolute()) {
        return refused("Runtime folders must be absolute paths.");
    }
    let old_env = if old.key_env.is_empty() {
        profile.key().to_owned()
    } else {
        old.key_env.clone()
    };
    let key_env = setup.key_env.clone().unwrap_or_else(|| old_env.clone());
    if !key_env.is_empty() && !PROVIDER_KEYS.contains(&key_env.as_str()) {
        return refused("Choose a supported provider credential variable.");
    }
    let key = match &setup.api_key {
        Some(k) if k.is_empty() => KeyChange::Forget,
        Some(k) if k.len() > 8192 || k.contains(['\r', '\n', '\0']) => {
            return refused("Invalid API key.");
        }
        Some(k) => KeyChange::Store(k.trim().to_owned()),
        // another provider's variable: the saved key goes
        None if key_env != old_env && had_key => KeyChange::Forget,
        None => KeyChange::Keep,
    };
    let was = network_of(profile, old);
    let mode = setup
        .network_mode
        .clone()
        .unwrap_or_else(|| if was.listed { "hosts" } else { "any" }.to_owned());
    let hosts = setup
        .network_hosts
        .clone()
        .unwrap_or_else(|| was.hosts.clone());
    let loopback = setup
        .loopback
        .unwrap_or_else(|| was.loopback.is_some_and(|(_, on)| on));
    if !matches!(mode.as_str(), "hosts" | "any")
        || hosts.len() > 100
        || (setup.loopback.is_some() && profile.loopback.is_none())
    {
        return refused("Invalid network settings.");
    }
    if let Some(bad) = hosts.iter().find(|h| clean_host(h).is_none()) {
        let shown: String = bad.chars().take(80).collect();
        return refused(format!(
            "“{shown}” is not a host name. Give a name such as api.example.com, or *.example.com for every host below one."
        ));
    }
    let sign_in_with = setup
        .sign_in_with
        .clone()
        .or_else(|| old.sign_in_with.clone());
    if sign_in_with
        .as_deref()
        .is_some_and(|s| !matches!(s, "key" | "login"))
    {
        return refused("Choose the API key or the copied login.");
    }
    let profile_args: Vec<String> = profile.args.iter().map(|a| (*a).to_owned()).collect();
    let args = args.filter(|a| *a != profile_args);
    // the profile's own choices aren't saved, so a later Spectrum's take their place
    let network = SavedNetwork {
        mode: (mode == "hosts").then(|| mode.clone()),
        hosts: clean_hosts(&hosts),
        loopback: (profile.loopback.is_some() && !loopback).then_some(false),
    };
    let network = (network != SavedNetwork::default()).then_some(network);
    let unchanged = command == chosen_command(profile, old)
        && args == old.args
        && runtime_paths == old.runtime_paths
        && key == KeyChange::Keep
        && key_env == old_env
        && mode == if was.listed { "hosts" } else { "any" }
        && sign_in_with == old.sign_in_with
        && loopback == was.loopback.is_some_and(|(_, on)| on);
    old.command = command;
    old.args = args;
    old.runtime_paths = runtime_paths;
    old.key_env = key_env;
    old.api_key.clear();
    old.network = network;
    old.sign_in_with = sign_in_with;
    if !unchanged {
        old.test = None;
    }
    Ok(key)
}

/// The fingerprint of a setup, so a result is recorded only against the setup it started with: the entry
/// without its Test, menus and added hosts (a host added changes nothing a Test found), and the key's.
pub fn setup_of(saved: &Saved, key: Option<&str>) -> String {
    use sha2::Digest as _;
    let mut copy = saved.clone();
    copy.test = None;
    copy.options = None;
    if let Some(net) = &mut copy.network {
        net.hosts.clear();
    }
    let key = key.map(|k| sha2::Sha256::digest(k.as_bytes()).to_vec());
    format!(
        "{}|{key:?}",
        serde_json::to_string(&copy).unwrap_or_default()
    )
}

/// Stores a Test's result, or a session's (`ready`, `sign-in`): dropped when the setup changed since launch;
/// a session's is kept only when it says something new, so its Test's time stays.
pub fn record_test(
    data_dir: &Path,
    id: &str,
    mut result: TestResult,
    setup: Option<(&str, Option<&str>)>,
    from_session: bool,
) -> Result<(), StoreError> {
    update(data_dir, id, |entry| {
        if let Some((setup, key)) = setup
            && setup_of(entry, key) != setup
        {
            return Ok(());
        }
        if from_session
            && let Some(old) = &entry.test
            && old.code == result.code
            && old.program == result.program
            && old.version == result.version
            && old.refused == result.refused
            && result.detail.is_none()
        {
            return Ok(());
        }
        result.at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        entry.test = Some(result);
        Ok(())
    })
}

/// The agent's menus as its session reported them, so the session bar shows them before a session starts.
pub fn remember_options(
    data_dir: &Path,
    id: &str,
    config_options: &Value,
    modes: &Value,
) -> Result<(), StoreError> {
    if !config_options.is_array() && modes.is_null() {
        return Ok(());
    }
    let selects: Vec<Value> = config_options
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| o["type"] == "select" || o["type"].is_null())
        .take(12)
        .cloned()
        .collect();
    let mut options = serde_json::json!({ "configOptions": selects });
    if !modes["availableModes"].is_null() {
        options["modes"] = modes.clone();
    }
    update(data_dir, id, |entry| {
        entry.options = Some(options);
        Ok(())
    })
}

/// Adds a host the user allows the agent; the host as saved.
pub fn allow_host(data_dir: &Path, id: &str, value: &str) -> Result<String, StoreError> {
    let Some(host) = clean_host(value) else {
        return refused("That is not a host name.");
    };
    let added = host.clone();
    update(data_dir, id, move |entry| {
        let net = entry.network.get_or_insert_with(SavedNetwork::default);
        net.hosts.push(added);
        net.hosts = clean_hosts(&net.hosts);
        Ok(())
    })?;
    Ok(host)
}
