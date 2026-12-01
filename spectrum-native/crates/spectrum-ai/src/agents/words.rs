//! The agent cards' copy (2.8's `AgentSettings.tsx`): each card's one line, the last Test as a sentence, the
//! one next step with at most one button, and where the program came from.

use super::discover::Source;
use super::state::{AgentEntry, State};

/// The button a next step offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Test,
    Install,
    Update,
    /// Copy existing login.
    Copy,
    /// Choose the program…
    Choose,
    /// Add a key.
    Key,
}

/// The one next step a card suggests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub text: String,
    /// A command to copy.
    pub code: Option<String>,
    pub action: Option<Action>,
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "each arm of next_step returns one"
)]
fn step(text: impl Into<String>, code: Option<String>, action: Option<Action>) -> Option<Step> {
    Some(Step {
        text: text.into(),
        code,
        action,
    })
}

/// Shown on a Node-based agent's card, in the Local agents tab and at its first start, on Windows only.
pub const UNCONFINED: &str = "On Windows this agent runs with your normal access, because Windows’ sandbox can’t give Node programs their own pipes without opening your files. Spectrum’s own agent and the compilers stay isolated.";

/// What local agents don't get on Windows, said where Isolated / Direct would be chosen and in Settings › Agents.
pub const WINDOWS_LIMITS: &str = "On Windows, local agents work on a copy of the project and you apply the changes you want: Direct editing and Spectrum’s tools (compile, outline, bibliography) are Mac-only.";

/// A session started with Direct where it isn't offered (Windows).
pub const DIRECT_FELL_BACK: &str = "Direct editing isn’t offered on Windows, so this session works on a copy. You apply the changes you want.";

const TERMINAL: &str = if cfg!(windows) {
    "PowerShell"
} else {
    "Terminal"
};

/// "just now", "5 minutes ago", "3 hours ago", "2 days ago" from an RFC 3339 time.
pub fn ago(at: &str) -> String {
    let Ok(then) = chrono::DateTime::parse_from_rfc3339(at) else {
        return "some time ago".into();
    };
    let secs = (chrono::Utc::now() - then.with_timezone(&chrono::Utc))
        .num_seconds()
        .max(0);
    let (n, unit) = match secs {
        0..60 => return "just now".into(),
        60..3600 => (secs / 60, "minute"),
        3600..86_400 => (secs / 3600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

fn capital(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

fn first_sentence(text: &str) -> String {
    text.find(". ")
        .map_or_else(|| text.to_owned(), |at| text[..=at].to_owned())
}

fn refused_words(a: &AgentEntry) -> String {
    if a.test.as_ref().and_then(|t| t.refused.as_deref()) == Some("key") {
        format!("the saved {}", a.profile.key_word())
    } else {
        "the copied login".into()
    }
}

/// What the last Test (or session) found, as a sentence.
pub fn test_sentence(a: &AgentEntry) -> String {
    let Some(t) = &a.test else {
        return String::new();
    };
    let found = match t.code.as_str() {
        "ready" => "it started in isolation and opened a session.".to_owned(),
        "sign-in" if t.refused.is_some() => format!("it refused {}.", refused_words(a)),
        "sign-in" if !t.methods.is_empty() => {
            format!(
                "it started and asked for a sign-in ({}).",
                t.methods.join(", ")
            )
        }
        "sign-in" => "it started and asked for a sign-in.".to_owned(),
        "error" => "it answered with an error.".to_owned(),
        "timeout" => "it did not answer within 30 seconds.".to_owned(),
        "exited" => "it stopped before it answered.".to_owned(),
        "not-acp" => "it did not answer as an ACP agent.".to_owned(),
        _ => "it failed.".to_owned(),
    };
    format!("Last Test, {}: {found}", ago(&t.at))
}

fn app_without_agent(a: &AgentEntry) -> String {
    format!(
        "{} is installed, but its agent mode needs the {} CLI.",
        a.profile.app.map_or(a.name(), |p| p.name),
        a.name()
    )
}

/// The closed card's one line.
pub fn status_line(a: &AgentEntry) -> String {
    let p = a.profile;
    if let Some(planned) = p.planned {
        return first_sentence(planned.trim_start_matches("Planned. "));
    }
    if let Some(why) = p.unavailable() {
        return first_sentence(why);
    }
    if !a.supported {
        return "Agent isolation is not available on this computer.".into();
    }
    if !a.command.is_empty() && a.found.is_none() {
        return "The program you chose was not found.".into();
    }
    let tested = format!(
        "tested {}",
        a.test.as_ref().map(|t| ago(&t.at)).unwrap_or_default()
    );
    match a.state {
        State::Missing => match &a.needs {
            Some(n) if !n.found() => format!("Needs {}, which was not found.", n.name),
            _ if a.app.is_some() && a.found.is_none() => app_without_agent(a),
            _ => "Not found on this computer.".into(),
        },
        State::Update => format!(
            "Installed {}, needs {}.",
            a.adapter_installed.clone().unwrap_or_default(),
            p.adapter.map(|x| x.version).unwrap_or_default()
        ),
        State::Adapter => format!("Install the ACP adapter to use {} here.", p.name),
        State::Ready => match a.test.as_ref().and_then(|t| t.version.as_deref()) {
            Some(v) => format!("Version {v}, {tested}"),
            None => capital(&tested),
        },
        State::Opened => format!("A session opened, {tested}. No key or login yet."),
        State::Failed => {
            let s = test_sentence(a);
            capital(s.split_once(": ").map_or(s.as_str(), |(_, rest)| rest))
        }
        State::Untested => "Set up, not tested yet.".into(),
        _ if a.test.as_ref().is_some_and(|t| t.refused.is_some()) => {
            format!("It refused {}.", refused_words(a))
        }
        _ if a.test.is_some() => "It asked for a sign-in.".into(),
        _ if a.can_import => "Found. Sign in, copy the login or add a key.".into(),
        _ => format!("Found. Add its {}.", p.key_word()),
    }
}

/// The one next step a card suggests, with at most one button.
#[allow(clippy::too_many_lines)]
pub fn next_step(a: &AgentEntry) -> Option<Step> {
    let p = a.profile;
    let name = p.name;
    let key = p.key_word();
    if p.planned.is_some() {
        return step(
            format!("{name} will connect through its official platform in a later release."),
            None,
            None,
        );
    }
    if p.unavailable().is_some() || !a.supported {
        return None;
    }
    // Windows isolation starts native programs only, and an npm shim as node.exe and its script
    if cfg!(windows)
        && let Some(found) = &a.found
        && found.source != Source::Spectrum
        && found
            .program
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
        && super::discover::windows_shim(&super::discover::Places::system(), &found.program)
            .is_none()
    {
        return step(
            "Windows isolation starts only native .exe programs. Choose the agent’s .exe, or install it with its Windows installer.",
            None,
            Some(Action::Choose),
        );
    }
    let command = |text: Option<&str>| {
        text.filter(|t| {
            ["npm ", "brew ", "curl ", "winget ", "irm "]
                .iter()
                .any(|c| t.starts_with(c))
        })
        .map(str::to_owned)
    };
    // an upgrade can move it; installing again wouldn't help
    if !a.command.is_empty() && a.found.is_none() {
        return step(
            format!(
                "{} was not found. Choose {name}’s program again, or press Find automatically.",
                a.command
            ),
            None,
            Some(Action::Choose),
        );
    }
    let test = a.test.as_ref();
    match a.state {
        State::Missing => {
            if let Some(n) = a.needs.as_ref().filter(|n| !n.found()) {
                let code = command(Some(n.install));
                return step(
                    format!(
                        "Install {} first{}.{}",
                        n.name,
                        if p.adapter.is_some() {
                            ", then install the adapter"
                        } else {
                            ""
                        },
                        if code.is_some() {
                            String::new()
                        } else {
                            format!(" {}", n.install)
                        }
                    ),
                    code,
                    None,
                );
            }
            if a.app.is_some() && a.found.is_none() {
                return step(
                    format!(
                        "{} Install it, then press Check again.",
                        app_without_agent(a)
                    ),
                    p.install.map(str::to_owned),
                    None,
                );
            }
            step(
                format!("Install {name}, then press Check again."),
                p.install.map(str::to_owned),
                None,
            )
        }
        State::Update => step(
            format!(
                "This version of Spectrum uses {name}’s adapter {}, and {} is installed. Update it to use {name} here. Spectrum tests it again afterwards.",
                p.adapter.map(|x| x.version).unwrap_or_default(),
                a.adapter_installed.clone().unwrap_or_default()
            ),
            None,
            Some(Action::Update),
        ),
        State::Adapter => step(
            format!("Install the ACP adapter to use {name} here."),
            None,
            Some(Action::Install),
        ),
        State::SignIn => {
            let refused = test.and_then(|t| t.refused.as_deref());
            if refused == Some("key") {
                return step(
                    format!(
                        "{name} refused the saved {key}. Paste a new one, then press Save key."
                    ),
                    None,
                    Some(Action::Key),
                );
            }
            if refused == Some("login") {
                return step(
                    format!(
                        "{name} refused the copied login: it may have expired or been signed out. {}, then press Copy existing login.",
                        if p.sign_in.is_some() {
                            format!("Run the sign-in command in {TERMINAL} again")
                        } else {
                            "Sign in again".to_owned()
                        }
                    ),
                    None,
                    Some(Action::Copy),
                );
            }
            if a.login_found && a.can_import && !a.login_copied {
                return step(
                    format!("A {name} login was found on this computer. Copy it into Spectrum."),
                    None,
                    Some(Action::Copy),
                );
            }
            if test.is_none() && a.can_import {
                return step(
                    "Sign in, copy the login or add a key, then press Test. Some agents work without one.",
                    None,
                    Some(Action::Test),
                );
            }
            if p.app_sign_in {
                return step(
                    format!("Sign in inside the {name} app, then press Copy existing login."),
                    None,
                    None,
                );
            }
            let has_keys = !a.key_envs.is_empty();
            if p.sign_in.is_some() && a.can_import {
                return step(
                    format!(
                        "Run the sign-in command in {TERMINAL}, then press Copy existing login{}.",
                        if has_keys {
                            format!(", or add your {key}")
                        } else {
                            String::new()
                        }
                    ),
                    None,
                    has_keys.then_some(Action::Key),
                );
            }
            step(
                format!("Add your {name} {key}, then press Save key."),
                None,
                has_keys.then_some(Action::Key),
            )
        }
        State::Opened => step(
            format!(
                "{name} started and opened a session, but Spectrum has no key or login for it, so a task may ask for a sign-in. Add your {key}{}.",
                if a.can_import {
                    " or copy its login"
                } else {
                    ""
                }
            ),
            None,
            if !a.key_envs.is_empty() {
                Some(Action::Key)
            } else if a.can_import {
                Some(Action::Copy)
            } else {
                None
            },
        ),
        State::Untested => step(
            format!("Press Test to check that {name} starts in isolation."),
            None,
            Some(Action::Test),
        ),
        State::Failed => match test.map(|t| t.code.as_str()) {
            Some("timeout") => step(
                format!(
                    "{name} did not answer within 30 seconds. Check that it starts in {TERMINAL}, then press Test again."
                ),
                None,
                Some(Action::Test),
            ),
            Some("exited") => step(
                format!(
                    "{name} stopped before it answered. See Details. If it needs another folder, add it under Advanced."
                ),
                None,
                None,
            ),
            Some("error") => {
                let detail = test
                    .and_then(|t| t.detail.clone())
                    .unwrap_or_else(|| "no message".into());
                let mut said = format!("{name} answered with an error: {detail}");
                if !said.ends_with('.') {
                    said.push('.');
                }
                step(said, None, Some(Action::Test))
            }
            _ => step(
                "This program did not answer as an ACP agent. Choose the right program or check the launcher arguments.",
                None,
                Some(Action::Choose),
            ),
        },
        State::Ready
            if p.id == "kimi"
                && test
                    .and_then(|t| t.version.as_deref())
                    .is_some_and(|v| v.starts_with("1.")) =>
        {
            step(
                "This is the archived Kimi CLI. Install Kimi Code, run kimi migrate, then press Test.",
                None,
                None,
            )
        }
        _ => None,
    }
}

/// Where the program came from, as the card says it.
pub fn source_text(a: &AgentEntry) -> String {
    let Some(found) = &a.found else {
        return "Not found".into();
    };
    match found.source {
        Source::Chosen => "Chosen by you".into(),
        Source::Spectrum => "Installed by Spectrum".into(),
        Source::App => format!(
            "Found in the {} app",
            a.profile.app.map_or(a.name(), |p| p.name)
        ),
        Source::Found => found.place.as_ref().map_or_else(
            || "Found automatically".into(),
            |d| format!("Found in {}", d.display()),
        ),
    }
}
