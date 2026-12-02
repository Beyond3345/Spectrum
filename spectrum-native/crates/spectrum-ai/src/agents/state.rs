//! Where an agent stands (2.8's `agentState` and `agentEntry`): one agent as Settings › Agents and the Local
//! agents tab see it. Keys never leave the key store.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::adapter::{self, Installed};
use super::config::{Network, Saved, TestResult, chosen_command, network_of};
use super::discover::{Found, NeedsFound, Places, agent_app, find_needed, find_program};
use super::profiles::Profile;

/// An agent's state, in the order it is decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Planned,
    Unavailable,
    /// Its program, or one it needs, isn't on this computer.
    Missing,
    /// Only an adapter of another version is installed.
    Update,
    /// An adapter is needed.
    Adapter,
    Ready,
    /// A Test opened a session, but Spectrum has no key or login for it.
    Opened,
    SignIn,
    Failed,
    /// Configured in Spectrum, not tested yet.
    Untested,
}

/// How a state's chip is coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Good,
    Warn,
    Bad,
}

impl State {
    /// Its chip's words in `locale` and tone.
    pub fn chip(self, locale: spectrum_i18n::Locale) -> (&'static str, Tone) {
        use spectrum_i18n::Message as _;
        use spectrum_i18n::agents::Key as T;
        let (key, tone) = match self {
            Self::Planned => (T::ChipPlanned, Tone::Plain),
            Self::Unavailable => (T::ChipUnavailable, Tone::Plain),
            Self::Missing => (T::ChipNotInstalled, Tone::Plain),
            Self::Update => (T::ChipUpdateNeeded, Tone::Warn),
            Self::Adapter => (T::ChipAdapterNeeded, Tone::Warn),
            Self::Ready => (T::ChipReady, Tone::Good),
            Self::Opened => (T::ChipSessionOpened, Tone::Warn),
            Self::SignIn => (T::ChipSignInNeeded, Tone::Warn),
            Self::Failed => (T::ChipTestFailed, Tone::Bad),
            Self::Untested => (T::ChipNotTested, Tone::Warn),
        };
        (key.text(locale), tone)
    }
}

/// What the state is decided from.
#[derive(Debug, Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Facts<'a> {
    pub planned: bool,
    pub unavailable: bool,
    pub found: bool,
    pub needs_missing: bool,
    pub adapter: bool,
    pub outdated: bool,
    pub test: Option<&'a TestResult>,
    pub credentials: bool,
    pub configured: bool,
}

/// The state, and whether the agent is set up (it appears in the workspace): ready, untested, or failed or
/// opened while configured, so a Test that timed out never hides an agent the user set up; a program that
/// isn't an ACP agent never is.
pub fn agent_state(f: &Facts<'_>) -> (State, bool) {
    let state = if f.planned {
        State::Planned
    } else if f.unavailable {
        State::Unavailable
    } else if f.needs_missing || (!f.found && !f.adapter) {
        State::Missing
    } else if !f.found {
        if f.outdated {
            State::Update
        } else {
            State::Adapter
        }
    } else if let Some(test) = f.test {
        if test.ok {
            if f.credentials {
                State::Ready
            } else {
                State::Opened
            }
        } else if test.code == "sign-in" {
            State::SignIn
        } else {
            State::Failed
        }
    } else if f.configured {
        State::Untested
    } else {
        State::SignIn
    };
    let set_up = matches!(state, State::Ready | State::Untested)
        || (matches!(state, State::Failed | State::Opened)
            && f.configured
            && f.test.is_none_or(|t| t.code != "not-acp"));
    (state, set_up)
}

/// One agent, listed.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct AgentEntry {
    pub profile: &'static Profile,
    pub state: State,
    pub set_up: bool,
    /// The program the user chose; empty for automatic.
    pub command: String,
    pub args: Vec<String>,
    pub runtime_paths: Vec<String>,
    pub key_env: String,
    /// The variables its key may go in.
    pub key_envs: Vec<String>,
    pub has_key: bool,
    /// It has login files Copy existing login copies.
    pub can_import: bool,
    /// Isolation is available and the agent isn't off here.
    pub supported: bool,
    pub found: Option<Found>,
    /// Its desktop app, where installed.
    pub app: Option<PathBuf>,
    pub needs: Option<NeedsFound>,
    /// A login is on this computer, and one was copied into its private home.
    pub login_found: bool,
    pub login_copied: bool,
    pub configured: bool,
    /// With a key and a copied login, the one it signs in with (`key` or `login`).
    pub sign_in_with: Option<String>,
    /// The version of Spectrum's adapter installed, and where the pinned one goes.
    pub adapter_installed: Option<String>,
    pub adapter_folder: Option<PathBuf>,
    pub test: Option<TestResult>,
    /// Its menus as last reported (`configOptions`, `modes`).
    pub options: Option<Value>,
    pub network: Network,
    /// Windows: a Node-based agent, which runs with the user's normal access ([`super::words::UNCONFINED`]).
    pub unconfined: bool,
}

impl AgentEntry {
    pub fn id(&self) -> &'static str {
        self.profile.id
    }

    pub fn name(&self) -> &'static str {
        self.profile.name
    }
}

fn any_file(root: &Path, files: &[&str]) -> bool {
    files.iter().any(|rel| root.join(rel).is_file())
}

/// The agent's private home.
pub fn home_of(agent_dir: &Path, id: &str) -> PathBuf {
    agent_dir.join("homes").join(id)
}

/// Builds an agent's listing. Blocking (it looks for files): background only.
pub fn entry(
    places: &Places,
    agent_dir: &Path,
    profile: &'static Profile,
    saved: &Saved,
    has_key: bool,
    isolated: bool,
) -> AgentEntry {
    let found = profile
        .planned
        .is_none()
        .then(|| find_program(places, profile, saved, agent_dir))
        .flatten();
    let managed: Option<Installed> = adapter::adapter_found(profile, agent_dir);
    let chosen = chosen_command(profile, saved);
    // the files alone could be ones the agent wrote itself during a Test
    let login_copied =
        saved.login_copied.is_some() && any_file(&home_of(agent_dir, profile.id), profile.login);
    let credentials = has_key || login_copied;
    // an adapter Spectrum installed is no sign-in: Claude Agent's card asks for its key first
    let configured = credentials || Path::new(&chosen).is_absolute();
    let program = found
        .as_ref()
        .map(|f| f.program.to_string_lossy().into_owned());
    let test = saved
        .test
        .clone()
        .filter(|t| program.is_some() && t.program == program);
    let key_env = if saved.key_env.is_empty() {
        profile.key().to_owned()
    } else {
        saved.key_env.clone()
    };
    let needs = found
        .as_ref()
        .and_then(|f| f.needs.clone())
        .or_else(|| profile.needs.map(|n| find_needed(places, &n)));
    let unavailable = profile.unavailable().is_some() || !isolated;
    let (state, set_up) = agent_state(&Facts {
        planned: profile.planned.is_some(),
        unavailable,
        found: found.is_some(),
        needs_missing: needs.as_ref().is_some_and(|n| !n.found()),
        adapter: profile.adapter.is_some(),
        outdated: managed.as_ref().is_some_and(|m| !m.current),
        test: test.as_ref(),
        credentials,
        configured,
    });
    let mut key_envs: Vec<String> = profile.keys.iter().map(|k| (*k).to_owned()).collect();
    if !key_env.is_empty() && !key_envs.contains(&key_env) {
        key_envs.push(key_env.clone());
    }
    AgentEntry {
        profile,
        state,
        set_up,
        command: chosen,
        args: saved
            .args
            .clone()
            .unwrap_or_else(|| profile.args.iter().map(|a| (*a).to_owned()).collect()),
        runtime_paths: saved.runtime_paths.clone(),
        key_env,
        key_envs,
        has_key,
        can_import: !profile.login.is_empty(),
        supported: isolated && profile.unavailable().is_none(),
        app: agent_app(places, profile),
        needs,
        login_found: any_file(&places.home, profile.login),
        login_copied,
        configured,
        sign_in_with: (profile.key_auth.is_some() && has_key && login_copied).then(|| {
            if saved.sign_in_with.as_deref() == Some("login") {
                "login"
            } else {
                "key"
            }
            .to_owned()
        }),
        adapter_installed: managed.map(|m| m.version),
        adapter_folder: profile
            .adapter
            .map(|a| adapter::adapters_dir(agent_dir, profile.id).join(a.version)),
        test,
        options: saved.options.clone(),
        network: network_of(profile, saved),
        unconfined: found
            .as_ref()
            .is_some_and(|f| super::launch::runs_unconfined(places, f)),
        found,
    }
}

/// Settings › Agents' groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    SetUp,
    Finish,
    Missing,
    Unavailable,
    Planned,
}

impl Group {
    pub const ORDER: [Self; 5] = [
        Self::SetUp,
        Self::Finish,
        Self::Missing,
        Self::Unavailable,
        Self::Planned,
    ];

    /// The group's heading in `locale`.
    pub fn title(self, locale: spectrum_i18n::Locale) -> &'static str {
        use spectrum_i18n::Message as _;
        use spectrum_i18n::agents::Key as T;
        match self {
            Self::SetUp => T::GroupSetUp,
            Self::Finish => T::GroupFinish,
            Self::Missing => T::ChipNotInstalled,
            Self::Unavailable if cfg!(windows) => T::GroupUnavailableWindows,
            Self::Unavailable => T::ChipUnavailable,
            Self::Planned => T::ChipPlanned,
        }
        .text(locale)
    }

    pub fn of(entry: &AgentEntry) -> Self {
        match entry.state {
            State::Planned => Self::Planned,
            State::Unavailable => Self::Unavailable,
            _ if entry.set_up => Self::SetUp,
            State::Missing => Self::Missing,
            _ => Self::Finish,
        }
    }
}

/// The agents the workspace lists: those set up, and the open session's agent. Never a planned one.
pub fn shown_agents<'a>(
    agents: &'a [AgentEntry],
    session_agent: Option<&str>,
) -> Vec<&'a AgentEntry> {
    agents
        .iter()
        .filter(|a| a.profile.planned.is_none() && (a.set_up || Some(a.id()) == session_agent))
        .collect()
}
