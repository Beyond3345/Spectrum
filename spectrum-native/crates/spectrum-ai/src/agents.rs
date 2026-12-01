//! Local agents and their adapters (session 6f; 2.8's `agentProfiles.js` and the agent half of
//! `agentSessionService.js`): every agent Spectrum knows ([`profiles`]), where each is set up
//! ([`config`], 2.8's `DATA_DIR/agents/config.json`), finding its program ([`discover`]), the pinned adapters
//! ([`adapter`]), where it stands ([`state`]), how it is started ([`launch`]), what its answers mean
//! ([`signin`]), and a Test or a session on a project ([`session`]). [`words`] is the cards' copy.
//!
//! [`LocalAgents`] is the one handle Settings › Agents and the Local agents tab use. Its listing, saves,
//! login copies and adapter changes block (background only); a Test and a session run on Tokio.

pub mod adapter;
pub mod config;
pub mod discover;
pub mod launch;
pub mod profiles;
pub mod session;
pub mod signin;
pub mod state;
#[cfg(test)]
mod tests;
pub mod words;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use config::{Saved, Setup, TestResult};
pub use discover::{Found, Places, Source};
pub use profiles::{PROFILES, Platform, Policy, Profile, Support, policy, profile};
pub use session::{Control, LocalSession, Prompt, Start, TurnEnd};
pub use signin::Outcome;
pub use state::{AgentEntry, Group, State, Tone, shown_agents};

use crate::mcp::VariableStore;
use crate::store::{StoreError, refused};

/// Spectrum's local agents: their listing, setup, Tests, adapters and sessions.
#[derive(Clone)]
pub struct LocalAgents {
    pub(crate) data_dir: PathBuf,
    pub(crate) places: Places,
    keys: Arc<dyn VariableStore>,
    pub(crate) windows_worker: Option<PathBuf>,
    /// `spectrum-tools`, which runs file operations inside isolation.
    pub(crate) tools: Option<PathBuf>,
}

fn held_name(id: &str) -> String {
    format!("agent:{id}")
}

impl LocalAgents {
    /// `keys`: where agents' keys are kept (the key store).
    pub fn new(data_dir: PathBuf, keys: Arc<dyn VariableStore>) -> Self {
        let places = Places::system();
        let beside = |name: &str| {
            places
                .bundled
                .as_ref()
                .map(|d| d.join(name))
                .filter(|p| p.is_file())
        };
        Self {
            windows_worker: beside("spectrum-win-sandbox.exe"),
            tools: beside(if cfg!(windows) {
                "spectrum-tools.exe"
            } else {
                "spectrum-tools"
            }),
            data_dir,
            places,
            keys,
        }
    }

    /// Looks in other places (tests: fake install trees).
    #[must_use]
    pub fn with_places(mut self, places: Places) -> Self {
        self.places = places;
        self
    }

    pub fn places(&self) -> &Places {
        &self.places
    }

    pub fn agent_dir(&self) -> PathBuf {
        config::agent_dir(&self.data_dir)
    }

    /// Whether agents can be isolated here.
    pub fn isolated(&self) -> bool {
        crate::sandbox::isolation_available(self.windows_worker.as_deref())
    }

    pub(crate) fn saved(&self, id: &str) -> Saved {
        config::load(&self.data_dir)
            .ok()
            .and_then(|all| all.get(id).cloned())
            .unwrap_or_default()
    }

    /// The agent's saved key.
    pub(crate) fn key(&self, id: &str) -> Option<String> {
        self.keys
            .held(&held_name(id))
            .ok()
            .and_then(|m| m.get("apiKey").cloned())
            .filter(|k| !k.is_empty())
    }

    fn set_key(&self, id: &str, key: Option<&str>) -> Result<(), StoreError> {
        let values: BTreeMap<String, String> = key
            .map(|k| BTreeMap::from([("apiKey".to_owned(), k.to_owned())]))
            .unwrap_or_default();
        self.keys
            .hold(&held_name(id), &values)
            .map_err(StoreError::Refused)
    }

    /// 2.8 kept keys in `config.json`: each moves to the key store once.
    fn move_old_keys(&self) -> Result<(), StoreError> {
        let all = config::load(&self.data_dir)?;
        for (id, saved) in all.iter().filter(|(_, s)| !s.api_key.is_empty()) {
            self.set_key(id, Some(&saved.api_key))?;
            config::update(&self.data_dir, id, |e| {
                e.api_key.clear();
                Ok(())
            })?;
        }
        Ok(())
    }

    /// The agent's private home, with the folders isolation gives it. Blocking.
    pub fn home(&self, id: &str) -> Result<PathBuf, StoreError> {
        if profile(id).is_none() {
            return refused("Unknown agent.");
        }
        let dir = state::home_of(&self.agent_dir(), id);
        for part in ["", "tmp", ".cache", ".config", ".local/share"] {
            std::fs::create_dir_all(dir.join(part))?;
        }
        Ok(std::fs::canonicalize(dir)?)
    }

    /// Every agent, in picker order. Blocking: background only.
    pub fn list(&self) -> Result<Vec<AgentEntry>, StoreError> {
        self.move_old_keys()?;
        let all = config::load(&self.data_dir)?;
        let isolated = self.isolated();
        let agent_dir = self.agent_dir();
        Ok(PROFILES
            .iter()
            .map(|p| {
                let saved = all.get(p.id).cloned().unwrap_or_default();
                state::entry(
                    &self.places,
                    &agent_dir,
                    p,
                    &saved,
                    self.key(p.id).is_some(),
                    isolated,
                )
            })
            .collect())
    }

    /// One agent's listing. Blocking.
    pub fn entry(&self, id: &str) -> Result<AgentEntry, StoreError> {
        let Some(p) = profile(id) else {
            return refused("Unknown agent.");
        };
        Ok(state::entry(
            &self.places,
            &self.agent_dir(),
            p,
            &self.saved(id),
            self.key(id).is_some(),
            self.isolated(),
        ))
    }

    /// Saves a change from Settings › Agents. Blocking.
    pub fn save(&self, id: &str, setup: &Setup) -> Result<(), StoreError> {
        let Some(p) = profile(id) else {
            return refused("Unknown agent.");
        };
        let had_key = self.key(id).is_some();
        let change = config::update(&self.data_dir, id, |old| {
            config::apply_setup(p, old, setup, had_key)
        })?;
        match change {
            config::KeyChange::Keep => Ok(()),
            config::KeyChange::Store(k) => self.set_key(id, Some(&k)),
            config::KeyChange::Forget => self.set_key(id, None),
        }
    }

    /// A host the agent was refused, allowed from now on. Blocking.
    pub fn allow_host(&self, id: &str, host: &str) -> Result<String, StoreError> {
        if profile(id).is_none() {
            return refused("Unknown agent.");
        }
        config::allow_host(&self.data_dir, id, host)
    }

    /// Copies the agent's login and configuration files into its private home, only on the user's click:
    /// regular files below 1 MB, never a link. How many were copied. Blocking.
    pub fn import_login(&self, id: &str) -> Result<usize, StoreError> {
        let Some(p) = profile(id) else {
            return refused("Unknown agent.");
        };
        if p.login.is_empty() {
            return refused("Login import is not supported for this agent. Use its API-key setup.");
        }
        let home = self.home(id)?;
        let mut count = 0;
        for rel in p.login {
            let source = self.places.home.join(rel);
            let meta = match std::fs::symlink_metadata(&source) {
                Ok(m) => m,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            if !meta.is_file() || meta.len() > 1024 * 1024 {
                return refused(format!(
                    "Cannot import {rel}: expected a regular configuration file below 1 MB."
                ));
            }
            let target = crate::workspace::safe_join(&home, rel)
                .map_err(|e| StoreError::Refused(e.to_string()))?;
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::copy(&source, &target)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600))?;
            }
            count += 1;
        }
        if count == 0 {
            return refused(
                "No supported login/configuration files were found. Sign in with the agent first, or use an API key.",
            );
        }
        config::update(&self.data_dir, id, |e| {
            e.test = None;
            e.login_copied =
                Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
            Ok(())
        })?;
        Ok(count)
    }

    /// Installs (or updates to) the agent's pinned adapter. Blocking, up to ten minutes.
    pub fn install_adapter(&self, id: &str) -> Result<(), StoreError> {
        let Some(p) = profile(id) else {
            return refused("Unknown agent.");
        };
        let Some(node) = adapter::node_runtime(&self.places) else {
            return refused(
                "Spectrum needs Node.js to install and run this adapter, and none was found. Install Node.js 18 or later from nodejs.org, then press Check again.",
            );
        };
        adapter::install_adapter(p, &self.agent_dir(), &node)?;
        config::update(&self.data_dir, id, |e| {
            e.test = None;
            Ok(())
        })
    }

    /// Removes the agent's adapter. Blocking.
    pub fn remove_adapter(&self, id: &str) -> Result<(), StoreError> {
        let Some(p) = profile(id) else {
            return refused("Unknown agent.");
        };
        adapter::remove_adapter(p, &self.agent_dir())?;
        config::update(&self.data_dir, id, |e| {
            e.test = None;
            Ok(())
        })
    }

    /// Where a session's own folder goes.
    pub fn run_dir(&self, run_id: &str) -> PathBuf {
        self.agent_dir().join("runs").join(run_id)
    }

    /// The data folder.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }
}
