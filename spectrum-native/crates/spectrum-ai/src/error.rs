//! `LlmError`: every failure as the one plain sentence 2.8 showed, never a raw body.

use serde_json::Value;
use spectrum_core::notices::ai::Key as K;
use spectrum_core::{notice_fill, notice_text};

/// Why a call gave no answer. `Display` is the copy the assistant shows.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LlmError {
    #[error("No AI model is set up yet. Connect a provider in Settings › Providers.")]
    NoKey,
    #[error("The API key has a character that can’t be sent. Paste it again.")]
    BadKey,
    #[error("Stopped.")]
    Cancelled,
    /// A non-2xx answer, already put into words (with the key blanked out).
    #[error("{message}")]
    Status { status: u16, message: String },
    /// No answer came at all; `kind` is name, refused, reset, timeout, network, certificate or other.
    #[error("{message}")]
    Unreachable { kind: &'static str, message: String },
    #[error("{host} took too long to answer. Try again.")]
    Timeout { host: String },
    #[error("The connection to {host} was lost part-way through the answer. Try again.")]
    Broken { host: String },
    #[error("The model provider reported an error part-way through the answer: {0}.")]
    Provider(String),
    #[error("The model provider sent a reply that couldn’t be read.")]
    Unreadable,
    #[error("{0}")]
    NoAnswer(String),
    /// A tool call cut off part-way has half its arguments, so it must never run.
    #[error("The answer was cut off before it finished. Try a lower effort or a smaller request.")]
    CutOff,
    #[error(
        "Ollama needs you to sign in to use its cloud models. Sign in from the Ollama app, or run ollama signin."
    )]
    OllamaSignIn,
    #[error("{0}")]
    Ollama(String),
}

impl LlmError {
    /// The copy (Display) in the UI's language, for the window; Display stays English for the logs and
    /// anything a model reads.
    pub fn words(&self) -> String {
        let key = match self {
            Self::NoKey => K::NoModel,
            Self::BadKey => K::BadKey,
            Self::Cancelled => K::Stopped,
            Self::Timeout { host } => return notice_fill(K::Timeout, &[("host", host)]),
            Self::Broken { host } => return notice_fill(K::Broken, &[("host", host)]),
            Self::Provider(error) => return notice_fill(K::ProviderMidway, &[("error", error)]),
            Self::Unreadable => K::Unreadable,
            Self::CutOff => K::CutOff,
            Self::OllamaSignIn => K::OllamaSignIn,
            Self::Status { .. }
            | Self::Unreachable { .. }
            | Self::NoAnswer(_)
            | Self::Ollama(_) => {
                return self.to_string();
            }
        };
        notice_text(key).to_owned()
    }

    /// The error as the window shows it.
    pub fn notice(&self) -> spectrum_core::UserNotice {
        spectrum_core::UserNotice {
            title: notice_text(K::DidntAnswer).into(),
            detail: self.words(),
            action: None,
        }
    }
}

pub(crate) fn spent_quota(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    ["quota", "billing", "credit", "balance"]
        .iter()
        .any(|w| t.contains(w))
}

/// A provider's non-2xx answer as one plain sentence.
pub(crate) fn provider_error(status: u16, text: &str) -> String {
    match status {
        401 | 403 => return notice_text(K::KeyRejected).into(),
        404 => return notice_text(K::NotFound).into(),
        // a 429 is also how providers say the account has run out, which waiting never mends
        429 if spent_quota(text) => return notice_text(K::NoQuota).into(),
        429 => return notice_text(K::RateLimited).into(),
        _ => {}
    }
    let detail = serde_json::from_str::<Value>(text)
        .ok()
        .map(|parsed| {
            // Gemini wraps the error in an array
            let error = match &parsed {
                Value::Array(items) => items.first().map(|v| v["error"].clone()),
                other => Some(other["error"].clone()),
            }
            .unwrap_or(Value::Null);
            let text = error
                .as_str()
                .or_else(|| error["message"].as_str())
                .unwrap_or("");
            text.trim().trim_end_matches('.').to_owned()
        })
        .unwrap_or_default();
    if detail.is_empty() {
        notice_fill(K::ProviderHttp, &[("status", &status)])
    } else {
        notice_fill(
            K::ProviderHttpDetail,
            &[("status", &status), ("detail", &detail)],
        )
    }
}

/// Why a request got no answer, from reqwest's error chain. Only name, refused and other point at a mistake in
/// the endpoint, so only they say to check it.
pub(crate) fn unreachable(err: &reqwest::Error, host: &str) -> (&'static str, String) {
    use std::io::ErrorKind as E;
    let mut chain = String::new();
    let mut kind = None;
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(err);
    while let Some(e) = source {
        chain.push_str(&e.to_string().to_ascii_lowercase());
        chain.push(' ');
        if let Some(io) = e.downcast_ref::<std::io::Error>() {
            kind = kind.or(match io.kind() {
                E::ConnectionRefused => Some("refused"),
                E::ConnectionReset | E::ConnectionAborted | E::BrokenPipe | E::UnexpectedEof => {
                    Some("reset")
                }
                E::TimedOut => Some("timeout"),
                E::HostUnreachable | E::NetworkUnreachable | E::NetworkDown => Some("network"),
                _ => None,
            });
        }
        source = e.source();
    }
    let kind = kind.unwrap_or_else(|| {
        if chain.contains("dns error") || chain.contains("failed to lookup address") {
            "name"
        } else if chain.contains("certificate") || chain.contains("tls") {
            "certificate"
        } else if err.is_timeout() {
            "timeout"
        } else {
            "other"
        }
    });
    let key = match kind {
        "name" => K::NameNotFound,
        "refused" => K::Refused,
        "reset" => K::Reset,
        "timeout" => K::ConnectTimeout,
        "network" => K::NoRoute,
        "certificate" => K::Certificate,
        _ => K::CouldntReach,
    };
    (kind, notice_fill(key, &[("host", &host)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_become_sentences() {
        assert!(provider_error(401, "").contains("key was rejected"));
        assert!(provider_error(429, r#"{"error":"insufficient_quota"}"#).contains("no quota"));
        assert!(provider_error(429, "slow down").contains("limiting"));
        assert_eq!(
            provider_error(400, r#"[{"error":{"message":"Bad model."}}]"#),
            "The model provider returned an error (HTTP 400): Bad model."
        );
        assert_eq!(
            provider_error(500, "<html>"),
            "The model provider returned an error (HTTP 500)."
        );
    }
}
