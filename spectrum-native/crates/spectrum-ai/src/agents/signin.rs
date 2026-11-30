//! Reading what an agent said (2.8's `signInNeeded`, `runTest` and a turn's outcome): Sign-in needed, the
//! refused key or login named with the way back, "Ended without changes", a Test's result.

use regex::Regex;
use serde_json::Value;

use super::config::TestResult;
use super::launch::SignIn;
use super::profiles::Profile;
use crate::acp::{AUTH_REQUIRED, AcpError};

/// What the user reads when an agent asks for a sign-in (ACP's -32000), as a session opens or a task starts,
/// or a failure says the copied login was refused. `model_menu`: the agent has a model menu (`OpenCode`),
/// so with a key or login for another provider the model is what to change.
pub fn sign_in_needed(
    profile: &Profile,
    refused: Option<SignIn>,
    model_menu: bool,
    has_credentials: bool,
) -> String {
    let name = profile.name;
    if model_menu && has_credentials {
        return format!(
            "{name} needs a sign-in for this model’s provider. Add its API key in Settings › Agents, or choose a model whose provider has one."
        );
    }
    let key = profile.key_word();
    match refused {
        Some(SignIn::Key) => {
            format!("{name} refused the saved {key}. Replace it in Settings › Agents.")
        }
        Some(SignIn::Login) => format!(
            "{name} refused the copied login: it may have expired or been signed out. Sign in again{}, then copy the login again in Settings › Agents.",
            profile
                .sign_in
                .map(|s| format!(" with {s}"))
                .unwrap_or_default()
        ),
        None => {
            let how = match (profile.keys.is_empty(), profile.login.is_empty()) {
                (false, false) => format!("Add its {key}, or copy its login,"),
                (false, true) => format!("Add its {key}"),
                _ => "Copy its login".to_owned(),
            };
            format!("{name} needs a sign-in. {how} in Settings › Agents.")
        }
    }
}

/// How a Test's ACP exchange ended.
#[derive(Debug)]
pub enum TestEnd {
    /// `initialize` answered with this protocol version.
    Protocol(Value),
    /// `session/new` answered: its id, if any.
    Session(Option<String>),
    /// A request failed.
    Error(AcpError),
    /// The agent stopped before it answered; its last words.
    Exited(String),
}

/// A Test's result from how it ended: ready, sign-in (what was refused, the methods offered), error, timeout,
/// exited or not-acp. `secrets` are hidden from any detail.
pub fn test_result(
    end: &TestEnd,
    auth_methods: &Value,
    sign_in: Option<SignIn>,
    secrets: &[String],
) -> TestResult {
    let hide = |text: &str| {
        secrets
            .iter()
            .fold(text.to_owned(), |t, s| t.replace(s.as_str(), "[hidden]"))
    };
    let mut result = TestResult::default();
    match end {
        TestEnd::Session(Some(_)) => {
            result.ok = true;
            result.code = "ready".into();
        }
        TestEnd::Exited(words) => {
            result.code = "exited".into();
            let hidden = hide(words);
            let tail: String = hidden
                .chars()
                .skip(hidden.chars().count().saturating_sub(2000))
                .collect();
            result.detail = Some(tail);
        }
        TestEnd::Error(AcpError::Timeout(_)) => result.code = "timeout".into(),
        TestEnd::Error(AcpError::Disconnected) => result.code = "exited".into(),
        TestEnd::Error(e) if e.code() == Some(AUTH_REQUIRED) => {
            result.code = "sign-in".into();
            result.refused = sign_in.map(|s| s.as_str().to_owned());
            result.methods = auth_methods
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| m["name"].as_str().or_else(|| m["id"].as_str()))
                .map(str::to_owned)
                .collect();
        }
        TestEnd::Error(AcpError::Rpc(e)) => {
            result.code = "error".into();
            result.detail = Some(hide(&e.message).chars().take(2000).collect());
        }
        TestEnd::Protocol(_) | TestEnd::Session(None) | TestEnd::Error(_) => {
            result.code = "not-acp".into();
        }
    }
    result
}

// codex-acp's words for a ChatGPT login that chatgpt.com no longer takes
const LOGIN_REFUSED: [&str; 3] = [
    "workspace routing discovery unauthorized (401)",
    "selected workspace missing from routing discovery",
    "workspace routing requires a ChatGPT account id",
];

/// How a turn ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Completed(Option<String>),
    Interrupted(String),
    Failed(Option<String>),
    /// The agent wants a sign-in, or refused the key or login: its card says Sign-in needed.
    SignIn,
}

/// What a turn is judged on.
pub struct Turn<'a> {
    pub profile: &'a Profile,
    /// `session/prompt`'s answer.
    pub result: Result<&'a Value, &'a AcpError>,
    pub cancelled: bool,
    /// The turn changed a file the user hadn't seen.
    pub changed: bool,
    /// The turn's `session/update`s.
    pub updates: &'a [Value],
    pub sign_in: Option<SignIn>,
}

fn codex_error(update: &Value) -> Option<String> {
    if update["sessionUpdate"] != "session_info_update" {
        return None;
    }
    let error = &update["_meta"]["codex"]["error"];
    let message = error["message"].as_str()?;
    let more = error["additionalDetails"]
        .as_str()
        .map(|d| format!(" ({d})"))
        .unwrap_or_default();
    Some(format!("{message}{more}").chars().take(600).collect())
}

/// How the turn ended, as 2.8 read it: a stop reason, AIR's word that a turn failed, a turn that did nothing
/// after the adapter flagged an error ("Ended without changes"), Antigravity's refusal said as its reply.
pub fn turn_outcome(turn: &Turn<'_>) -> Outcome {
    let result = match turn.result {
        Err(_) if turn.cancelled => return Outcome::Interrupted("Stopped.".into()),
        Err(e) if e.code() == Some(AUTH_REQUIRED) => return Outcome::SignIn,
        Err(e) => return Outcome::Failed(Some(e.to_string())),
        Ok(result) => result,
    };
    let (status, words) = crate::acp::outcome_of(result, turn.cancelled);
    let mut outcome = match status {
        "interrupted" => Outcome::Interrupted(words.unwrap_or("Stopped.").to_owned()),
        "completed" => Outcome::Completed(None),
        _ => Outcome::Failed(words.map(str::to_owned)),
    };
    // AIR's word that the turn failed, on a turn that still ends as end_turn
    let failure = &result["_meta"]["jetbrains"]["air"]["sessionFailure"];
    if outcome == Outcome::Completed(None)
        && turn.profile.air.contains(&"sessionFailure")
        && failure["severity"] == "error"
    {
        let title: String = failure["title"]
            .as_str()
            .unwrap_or("The task failed.")
            .chars()
            .take(2000)
            .collect();
        outcome = if turn.sign_in == Some(SignIn::Login)
            && LOGIN_REFUSED.iter().any(|w| title.contains(w))
        {
            Outcome::SignIn
        } else {
            Outcome::Failed(Some(title))
        };
    }
    if outcome != Outcome::Completed(None) || turn.changed {
        return outcome;
    }
    let acted = turn
        .updates
        .iter()
        .any(|u| u["sessionUpdate"] == "tool_call");
    // codex-acp tells of a turn's fatal error only in its reply and ends the turn as end_turn: a turn that then
    // did nothing says so, rather than looking done
    if let Some(flagged) = turn.updates.iter().rev().find_map(codex_error)
        && !acted
    {
        return Outcome::Completed(Some(format!(
            "Ended without changes. {} reported a problem during this task: {flagged}",
            turn.profile.name
        )));
    }
    // agy acp ends a turn its model refused (a wrong key, an unreachable host) as end_turn, the error its reply
    if turn.profile.id == "antigravity" && !acted {
        let said: String = turn
            .updates
            .iter()
            .filter(|u| u["sessionUpdate"] == "agent_message_chunk")
            .filter_map(|u| u["content"]["text"].as_str())
            .collect();
        let agy = Regex::new(r"^\s*⚠\s*agent executor error:\s*([\s\S]+)$").ok();
        if let Some(error) = agy.and_then(|re| re.captures(&said).map(|c| c[1].trim().to_owned())) {
            if turn.sign_in == Some(SignIn::Key)
                && (error.contains("API_KEY_INVALID") || error.contains("API key not valid"))
            {
                return Outcome::SignIn;
            }
            let short = Regex::new(r"Error (\d+), Message: (.+?\.)(?:\s|$)")
                .ok()
                .and_then(|re| {
                    re.captures(&error)
                        .map(|c| (c[1].to_owned(), c[2].to_owned()))
                });
            return Outcome::Failed(Some(match short {
                Some((status, message)) => format!(
                    "Antigravity’s model refused the task ({status}): {message}{}",
                    if status == "429" {
                        " A free Gemini API key has no quota for the Pro models: choose a Flash model, or turn on billing for the key’s project."
                    } else {
                        ""
                    }
                ),
                None => error.chars().take(2000).collect(),
            }));
        }
    }
    outcome
}
