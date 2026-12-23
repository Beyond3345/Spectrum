//! The agent cards' copy (2.8's `AgentSettings.tsx`): each card's one line, the last Test as a sentence, the
//! one next step with at most one button, and where the program came from.

use spectrum_i18n::agents::Key as T;
use spectrum_i18n::{Locale, Message as _};

use super::discover::Source;
use super::profiles::Profile;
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

/// The words a view shows for [`UNCONFINED`], [`WINDOWS_LIMITS`] or [`DIRECT_FELL_BACK`] in `locale`;
/// other words as they are.
pub fn shown(text: &str, locale: Locale) -> String {
    match text {
        UNCONFINED => T::Unconfined.text(locale).to_owned(),
        WINDOWS_LIMITS => T::WindowsLimits.text(locale).to_owned(),
        DIRECT_FELL_BACK => T::DirectFellBack.text(locale).to_owned(),
        _ => text.to_owned(),
    }
}

/// [`UNCONFINED`] in `locale`.
pub fn unconfined(locale: Locale) -> &'static str {
    T::Unconfined.text(locale)
}

/// [`WINDOWS_LIMITS`] in `locale`.
pub fn windows_limits(locale: Locale) -> &'static str {
    T::WindowsLimits.text(locale)
}

/// Shown on a Node-based agent's card, in the Local agents tab and at its first start, on Windows only.
pub const UNCONFINED: &str = "On Windows this agent runs with your normal access, because Windows’ sandbox can’t give Node programs their own pipes without opening your files. Spectrum’s own agent and the compilers stay isolated.";

/// What local agents don't get on Windows, said where Isolated / Direct would be chosen and in Settings › Agents.
pub const WINDOWS_LIMITS: &str = "On Windows, local agents work on a copy of the project and you apply the changes you want: Direct editing and Spectrum’s tools (compile, outline, bibliography) are Mac-only.";

/// A session started with Direct where it isn't offered (Windows).
pub const DIRECT_FELL_BACK: &str = "Direct editing isn’t offered on Windows, so this session works on a copy. You apply the changes you want.";

/// Where a sign-in command is run: PowerShell, or macOS's Terminal in `locale`'s words.
fn terminal(locale: Locale) -> &'static str {
    if cfg!(windows) {
        "PowerShell"
    } else {
        T::TerminalApp.text(locale)
    }
}

/// "just now", "5 minutes ago", "3 hours ago", "2 days ago" from an RFC 3339 time.
pub fn ago(at: &str, locale: Locale) -> String {
    let Ok(then) = chrono::DateTime::parse_from_rfc3339(at) else {
        return T::AgoSomeTime.text(locale).into();
    };
    let secs = (chrono::Utc::now() - then.with_timezone(&chrono::Utc))
        .num_seconds()
        .max(0);
    let (n, one, many) = match secs {
        0..60 => return T::AgoJustNow.text(locale).into(),
        60..3600 => (secs / 60, T::AgoMinute, T::AgoMinutes),
        3600..86_400 => (secs / 3600, T::AgoHour, T::AgoHours),
        _ => (secs / 86_400, T::AgoDay, T::AgoDays),
    };
    if n == 1 { one } else { many }.fill(locale, &[("n", &n)])
}

/// "API key", or "personal access token" for an agent whose only variable is a token
/// ([`Profile::key_word`]), in `locale`.
pub fn key_word(p: &Profile, locale: Locale) -> &'static str {
    if p.key_word() == "API key" {
        T::KeyWordApiKey.text(locale)
    } else {
        T::KeyWordToken.text(locale)
    }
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

/// The login or key the agent refused, as the middle of a sentence ("the saved API key").
fn refused_key(a: &AgentEntry) -> bool {
    a.test.as_ref().and_then(|t| t.refused.as_deref()) == Some("key")
}

/// What the last Test found, as a clause ("it stopped before it answered."), lower case in English.
fn test_found(a: &AgentEntry, locale: Locale) -> Option<String> {
    let t = a.test.as_ref()?;
    let key = key_word(a.profile, locale);
    Some(match t.code.as_str() {
        "ready" => T::FoundReady.text(locale).to_owned(),
        "sign-in" if t.refused.is_some() && refused_key(a) => {
            T::FoundRefusedKey.fill(locale, &[("key", &key)])
        }
        "sign-in" if t.refused.is_some() => T::FoundRefusedLogin.text(locale).to_owned(),
        "sign-in" if !t.methods.is_empty() => T::FoundSignInMethods.fill(
            locale,
            &[("methods", &t.methods.join(T::ListSeparator.text(locale)))],
        ),
        "sign-in" => T::FoundSignIn.text(locale).to_owned(),
        "error" => T::FoundError.text(locale).to_owned(),
        "timeout" => T::FoundTimeout.text(locale).to_owned(),
        "exited" => T::FoundExited.text(locale).to_owned(),
        "not-acp" => T::FoundNotAcp.text(locale).to_owned(),
        _ => T::FoundFailed.text(locale).to_owned(),
    })
}

/// What the last Test (or session) found, as a sentence.
pub fn test_sentence(a: &AgentEntry, locale: Locale) -> String {
    let (Some(t), Some(found)) = (&a.test, test_found(a, locale)) else {
        return String::new();
    };
    T::LastTest.fill(locale, &[("ago", &ago(&t.at, locale)), ("found", &found)])
}

fn app_without_agent(a: &AgentEntry, locale: Locale) -> String {
    T::AppWithoutAgent.fill(
        locale,
        &[
            ("app", &a.profile.app.map_or(a.name(), |p| p.name)),
            ("name", &a.name()),
        ],
    )
}

/// Why this agent can't be used here, for its card.
pub fn unavailable(p: &Profile, locale: Locale) -> Option<String> {
    if p.planned.is_some() {
        // WorkBuddy is the one planned agent
        return Some(T::PlannedWorkBuddy.text(locale).to_owned());
    }
    // off on Windows: OpenCode 2 alone
    p.unavailable()
        .map(|_| T::WindowsOpenCode.text(locale).to_owned())
}

/// The closed card's one line.
#[allow(clippy::too_many_lines)]
pub fn status_line(a: &AgentEntry, locale: Locale) -> String {
    let p = a.profile;
    if let Some(why) = unavailable(p, locale) {
        return first_sentence(&why);
    }
    let t = |key: T| key.text(locale).to_owned();
    if !a.supported {
        return t(T::NoIsolation);
    }
    if !a.command.is_empty() && a.found.is_none() {
        return t(T::ChosenNotFound);
    }
    let ago_tested = a
        .test
        .as_ref()
        .map(|t| ago(&t.at, locale))
        .unwrap_or_default();
    match a.state {
        State::Missing => match &a.needs {
            Some(n) if !n.found() => T::NeedsNotFound.fill(locale, &[("name", &n.name)]),
            _ if a.app.is_some() && a.found.is_none() => app_without_agent(a, locale),
            _ => t(T::NotFoundHere),
        },
        State::Update => T::InstalledNeeds.fill(
            locale,
            &[
                (
                    "installed",
                    &a.adapter_installed.clone().unwrap_or_default(),
                ),
                ("needed", &p.adapter.map(|x| x.version).unwrap_or_default()),
            ],
        ),
        State::Adapter => T::InstallAdapterLine.fill(locale, &[("name", &p.name)]),
        State::Ready => match a.test.as_ref().and_then(|t| t.version.as_deref()) {
            Some(v) => T::VersionTested.fill(locale, &[("version", &v), ("ago", &ago_tested)]),
            None => T::TestedAgo.fill(locale, &[("ago", &ago_tested)]),
        },
        State::Opened => T::SessionOpenedTested.fill(locale, &[("ago", &ago_tested)]),
        State::Failed => capital(&test_found(a, locale).unwrap_or_default()),
        State::Untested => t(T::SetUpNotTested),
        _ if a.test.as_ref().is_some_and(|t| t.refused.is_some()) => {
            if refused_key(a) {
                T::RefusedKey.fill(locale, &[("key", &key_word(p, locale))])
            } else {
                t(T::RefusedLogin)
            }
        }
        _ if a.test.is_some() => t(T::AskedSignIn),
        _ if a.can_import => t(T::FoundSignInCopyOrKey),
        _ => T::FoundAddKey.fill(locale, &[("key", &key_word(p, locale))]),
    }
}

/// The one next step a card suggests, with at most one button.
#[allow(clippy::too_many_lines)]
pub fn next_step(a: &AgentEntry, locale: Locale) -> Option<Step> {
    let p = a.profile;
    let name = p.name;
    let key = key_word(p, locale);
    let terminal = terminal(locale);
    let with = |k: T, args: &[(&str, &dyn std::fmt::Display)]| k.fill(locale, args);
    if p.planned.is_some() {
        return step(with(T::StepPlanned, &[("name", &name)]), None, None);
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
        return step(T::StepNativeExe.text(locale), None, Some(Action::Choose));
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
            with(
                T::StepChosenGone,
                &[("command", &a.command), ("name", &name)],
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
                let first = with(
                    if p.adapter.is_some() {
                        T::StepInstallFirstThenAdapter
                    } else {
                        T::StepInstallFirst
                    },
                    &[("name", &n.name)],
                );
                return step(
                    if code.is_some() {
                        first
                    } else {
                        format!("{first} {}", n.install)
                    },
                    code,
                    None,
                );
            }
            if a.app.is_some() && a.found.is_none() {
                return step(
                    with(
                        T::StepAppInstallIt,
                        &[("line", &app_without_agent(a, locale))],
                    ),
                    p.install.map(str::to_owned),
                    None,
                );
            }
            step(
                with(T::StepInstallCheck, &[("name", &name)]),
                p.install.map(str::to_owned),
                None,
            )
        }
        State::Update => step(
            with(
                T::StepUpdateAdapter,
                &[
                    ("name", &name),
                    ("needed", &p.adapter.map(|x| x.version).unwrap_or_default()),
                    (
                        "installed",
                        &a.adapter_installed.clone().unwrap_or_default(),
                    ),
                ],
            ),
            None,
            Some(Action::Update),
        ),
        State::Adapter => step(
            with(T::InstallAdapterLine, &[("name", &name)]),
            None,
            Some(Action::Install),
        ),
        State::SignIn => {
            let refused = test.and_then(|t| t.refused.as_deref());
            if refused == Some("key") {
                return step(
                    with(T::StepRefusedKey, &[("name", &name), ("key", &key)]),
                    None,
                    Some(Action::Key),
                );
            }
            if refused == Some("login") {
                return step(
                    if p.sign_in.is_some() {
                        with(
                            T::StepRefusedLoginCommand,
                            &[("name", &name), ("terminal", &terminal)],
                        )
                    } else {
                        with(T::StepRefusedLogin, &[("name", &name)])
                    },
                    None,
                    Some(Action::Copy),
                );
            }
            if a.login_found && a.can_import && !a.login_copied {
                return step(
                    with(T::StepLoginFound, &[("name", &name)]),
                    None,
                    Some(Action::Copy),
                );
            }
            if test.is_none() && a.can_import {
                return step(T::StepSignInThenTest.text(locale), None, Some(Action::Test));
            }
            if p.app_sign_in {
                return step(with(T::StepSignInApp, &[("name", &name)]), None, None);
            }
            let has_keys = !a.key_envs.is_empty();
            if p.sign_in.is_some() && a.can_import {
                return step(
                    if has_keys {
                        with(
                            T::StepRunSignInOrKey,
                            &[("terminal", &terminal), ("key", &key)],
                        )
                    } else {
                        with(T::StepRunSignIn, &[("terminal", &terminal)])
                    },
                    None,
                    has_keys.then_some(Action::Key),
                );
            }
            step(
                with(T::StepAddKey, &[("name", &name), ("key", &key)]),
                None,
                has_keys.then_some(Action::Key),
            )
        }
        State::Opened => step(
            with(
                if a.can_import {
                    T::StepOpenedKeyOrLogin
                } else {
                    T::StepOpenedKey
                },
                &[("name", &name), ("key", &key)],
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
            // one that runs with the user's normal access isn't said to be isolated
            with(
                if a.unconfined {
                    T::StepPressTestStarts
                } else {
                    T::StepPressTest
                },
                &[("name", &name)],
            ),
            None,
            Some(Action::Test),
        ),
        State::Failed => match test.map(|t| t.code.as_str()) {
            Some("timeout") => step(
                with(T::StepTimeout, &[("name", &name), ("terminal", &terminal)]),
                None,
                Some(Action::Test),
            ),
            Some("exited") => step(with(T::StepExited, &[("name", &name)]), None, None),
            Some("error") => {
                let detail = test
                    .and_then(|t| t.detail.clone())
                    .unwrap_or_else(|| T::NoMessage.text(locale).into());
                let mut said = with(
                    T::StepAnsweredError,
                    &[("name", &name), ("detail", &detail)],
                );
                // the agent's own words, which may end without a stop
                if !said.ends_with(['.', '。']) {
                    said.push_str(T::FullStop.text(locale));
                }
                step(said, None, Some(Action::Test))
            }
            _ => step(T::StepNotAcp.text(locale), None, Some(Action::Choose)),
        },
        State::Ready
            if p.id == "kimi"
                && test
                    .and_then(|t| t.version.as_deref())
                    .is_some_and(|v| v.starts_with("1.")) =>
        {
            step(T::StepKimiArchived.text(locale), None, None)
        }
        _ => None,
    }
}

/// Where the program came from, as the card says it.
pub fn source_text(a: &AgentEntry, locale: Locale) -> String {
    let Some(found) = &a.found else {
        return T::SourceNotFound.text(locale).into();
    };
    match found.source {
        Source::Chosen => T::SourceChosen.text(locale).into(),
        Source::Spectrum => T::SourceSpectrum.text(locale).into(),
        Source::App => T::SourceApp.fill(
            locale,
            &[("app", &a.profile.app.map_or(a.name(), |p| p.name))],
        ),
        Source::Found => found.place.as_ref().map_or_else(
            || T::SourceFoundAuto.text(locale).into(),
            |d| T::SourceFoundIn.fill(locale, &[("place", &d.display())]),
        ),
    }
}
