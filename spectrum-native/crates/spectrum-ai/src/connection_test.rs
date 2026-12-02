//! Test connection in Settings › Providers (2.8's `modelCheck.js`): asks the provider for its model list with the
//! key as typed, never for a chat or a completion, so the test costs nothing. `OpenRouter` and Ollama Cloud list in
//! public, so the key is checked at their free key and balance requests.

use spectrum_core::notices::ai::Key as K;
use spectrum_core::{notice_fill, notice_text};
use std::time::Duration;

use serde_json::Value;

use crate::endpoint::{bad_key, normalize_chat_endpoint};
use crate::error::{provider_error, unreachable};
use crate::presets::{Api, preset, preset_for_endpoint};

const TIMEOUT: Duration = Duration::from_secs(15);
const BACKOFF_MS: [u64; 2] = [1000, 3000];

/// What Test connection says: whether it connected, one plain sentence, and the models the provider listed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectionTest {
    pub ok: bool,
    pub message: String,
    pub models: Vec<String>,
}

fn fail(message: impl Into<String>) -> ConnectionTest {
    ConnectionTest {
        ok: false,
        message: message.into(),
        models: Vec::new(),
    }
}

/// The model ids in a list answer: `data[].id` (`OpenAI`, Anthropic and most) or `models[].name` (Ollama).
fn ids_of(text: &str) -> Option<Vec<String>> {
    let body: Value = serde_json::from_str(text).ok()?;
    let list: Vec<&Value> = match body["data"].as_array() {
        Some(d) => d.iter().map(|m| &m["id"]).collect(),
        None => body["models"]
            .as_array()?
            .iter()
            .map(|m| {
                if m["name"].is_string() {
                    &m["name"]
                } else {
                    &m["model"]
                }
            })
            .collect(),
    };
    let mut ids: Vec<String> = Vec::new();
    for id in list
        .into_iter()
        .filter_map(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        // Gemini's compatible layer has named its models models/gemini-…
        let id = id.strip_prefix("models/").unwrap_or(id).to_owned();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Some(ids)
}

/// A GET with no redirects (the key never goes to another host), tried again twice when no answer came.
async fn get(
    client: &reqwest::Client,
    url: &str,
    headers: &[(&str, String)],
) -> Result<reqwest::Response, reqwest::Error> {
    let mut waits = BACKOFF_MS.iter();
    loop {
        let mut req = client.get(url).timeout(TIMEOUT);
        for (k, v) in headers {
            req = req.header(*k, v);
        }
        match req.send().await {
            Ok(res) => return Ok(res),
            Err(e) => {
                let kind = unreachable(&e, "").0;
                let wait = waits.next();
                match wait {
                    Some(ms)
                        if !e.is_timeout()
                            && !["refused", "certificate", "header"].contains(&kind) =>
                    {
                        tokio::time::sleep(Duration::from_millis(*ms)).await;
                    }
                    _ => return Err(e),
                }
            }
        }
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "2.8's one function, its cases in order"
)]
/// Tests a provider (`provider` is a preset id, empty for Other) at the endpoint and with the key as typed.
pub async fn test_connection(provider: &str, endpoint: &str, key: &str) -> ConnectionTest {
    let chosen = preset(provider);
    let typed = endpoint.trim();
    if chosen.is_none() && typed.is_empty() {
        return fail(notice_text(K::TestTypeEndpoint));
    }
    let url = normalize_chat_endpoint(if typed.is_empty() {
        chosen.map_or("", |p| p.endpoint)
    } else {
        typed
    });
    let Ok(parsed) = reqwest::Url::parse(&url) else {
        return fail(notice_text(K::TestNotAddress));
    };
    let p = preset_for_endpoint(&url).or(chosen);
    let lower = url.to_ascii_lowercase();
    let api = p.map_or_else(
        || {
            if lower.ends_with("/messages") {
                Api::Anthropic
            } else if lower.ends_with("/responses") {
                Api::Responses
            } else {
                Api::Chat
            }
        },
        |p| p.api,
    );
    let local = p.is_some_and(|p| p.local);
    let key = if local { "" } else { key.trim() };
    let host = match parsed.port() {
        Some(port) => format!("{}:{port}", parsed.host_str().unwrap_or("")),
        None => parsed.host_str().unwrap_or("").to_owned(),
    };
    if key.is_empty() && !local && !lower.starts_with("http:") {
        return fail(notice_text(K::TestPasteKey));
    }
    if bad_key(key) {
        return fail(notice_text(K::BadKey));
    }
    let auth: Vec<(&str, String)> = if key.is_empty() {
        Vec::new()
    } else if api == Api::Anthropic {
        vec![
            ("x-api-key", key.to_owned()),
            ("anthropic-version", "2023-06-01".to_owned()),
        ]
    } else {
        vec![("Authorization", format!("Bearer {key}"))]
    };
    // Ollama lists at /api/tags; the others beside their chat address, Anthropic's a page of up to 1000
    let list_url = if p.is_some_and(|p| p.live) {
        format!("{}/api/tags", crate::endpoint::ollama_base(&url))
    } else if let Some(base) = ["/chat/completions", "/responses", "/messages"]
        .iter()
        .find_map(|tail| {
            lower
                .ends_with(tail)
                .then(|| &url[..url.len() - tail.len()])
        })
    {
        format!(
            "{base}/models{}",
            if api == Api::Anthropic {
                "?limit=1000"
            } else {
                ""
            }
        )
    } else {
        format!("{}/v1/models", parsed.origin().ascii_serialization())
    };
    let origin = parsed.origin().ascii_serialization();
    let key_check = match p.map(|p| p.id) {
        Some("openrouter") if !key.is_empty() => Some(format!("{origin}/api/v1/key")),
        Some("ollama-cloud") if !key.is_empty() => Some(format!("{origin}/api/balance")),
        _ => None,
    };
    let refused = |status: u16| {
        let key = if p.is_some_and(|p| !p.regions.is_empty()) {
            K::TestKeyRefusedRegion
        } else {
            K::TestKeyRefused
        };
        fail(notice_fill(key, &[("host", &host), ("status", &status)]))
    };
    let client = spectrum_core::net::http_client()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap_or_default();
    let asked = async {
        let res = get(
            &client,
            &list_url,
            if key_check.is_some() { &[] } else { &auth },
        )
        .await?;
        let status = res.status().as_u16();
        let text = res.text().await.unwrap_or_default();
        let checked = match &key_check {
            Some(at) => Some(get(&client, at, &auth).await?.status().as_u16()),
            None => None,
        };
        Ok::<_, reqwest::Error>((status, text, checked))
    };
    let (status, text, checked) = match asked.await {
        Ok(got) => got,
        Err(e) if e.is_timeout() => {
            return fail(notice_fill(
                K::TestSlow,
                &[("host", &host), ("seconds", &TIMEOUT.as_secs())],
            ));
        }
        Err(e) => return fail(unreachable(&e, &host).1),
    };
    let ok = (200..300).contains(&status);
    let ids = if ok { ids_of(&text) } else { None };
    if let Some(c) = checked
        && (c == 401 || c == 403)
    {
        return ConnectionTest {
            models: ids.unwrap_or_default(),
            ..refused(c)
        };
    }
    if let Some(ids) = ids {
        // each answer as whole sentences: none, one or some models
        let pick = |none, one, some| match ids.len() {
            0 => none,
            1 => one,
            _ => some,
        };
        let unchecked = checked.filter(|c| !(200..300).contains(c));
        let key = match (key.is_empty(), unchecked, p) {
            (true, _, _) => pick(K::TestNoModels, K::TestModelOne, K::TestModels),
            (false, Some(_), _) => pick(
                K::TestUncheckedNoModels,
                K::TestUncheckedOne,
                K::TestUnchecked,
            ),
            (false, None, Some(_)) => {
                pick(K::TestAcceptedNoModels, K::TestAcceptedOne, K::TestAccepted)
            }
            (false, None, None) => pick(
                K::TestAcceptedPlainNoModels,
                K::TestAcceptedPlainOne,
                K::TestAcceptedPlain,
            ),
        };
        let message = notice_fill(
            key,
            &[
                ("host", &host),
                ("count", &ids.len()),
                ("status", &unchecked.unwrap_or_default()),
                ("provider", &p.map_or("", |p| p.name)),
            ],
        );
        return ConnectionTest {
            ok: true,
            message,
            models: ids,
        };
    }
    if status == 401 || status == 403 {
        return refused(status);
    }
    // Google has answered a bad key with a 400 that names it
    if status == 400 && (text.contains("API_KEY_INVALID") || text.contains("API key not valid")) {
        return refused(400);
    }
    if status == 429 {
        return fail(notice_fill(K::TestLimited, &[("host", &host)]));
    }
    if ok || [404, 405, 501].contains(&status) || (300..400).contains(&status) {
        let key = if ok { K::TestNoList } else { K::TestNoListHttp };
        return fail(notice_fill(key, &[("host", &host), ("status", &status)]));
    }
    let said = notice_fill(
        K::TestError,
        &[("host", &host), ("error", &provider_error(status, &text))],
    );
    fail(if key.len() >= 8 {
        said.replace(key, "[API key]")
    } else {
        said
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_lists_read_as_openai_ollama_and_gemini_give_them() {
        assert_eq!(
            ids_of(r#"{"data":[{"id":"gpt-5"},{"id":"gpt-5"},{"id":"o3"}]}"#),
            Some(vec!["gpt-5".into(), "o3".into()])
        );
        assert_eq!(
            ids_of(r#"{"models":[{"name":"llama3:8b"},{"model":"qwen3"}]}"#),
            Some(vec!["llama3:8b".into(), "qwen3".into()])
        );
        assert_eq!(
            ids_of(r#"{"data":[{"id":"models/gemini-2.5-pro"}]}"#),
            Some(vec!["gemini-2.5-pro".into()])
        );
        assert_eq!(ids_of("<html>"), None);
    }

    #[tokio::test]
    async fn nothing_is_asked_without_an_endpoint_or_a_key() {
        assert_eq!(
            test_connection("", "", "").await.message,
            "Type the endpoint first."
        );
        assert_eq!(
            test_connection("", "https://example.com/v1", "")
                .await
                .message,
            "Paste the API key first."
        );
        assert!(
            test_connection("", "https://example.com/v1", "a b")
                .await
                .message
                .contains("character")
        );
    }

    /// A local server: the list is read, the key and the count named, a refused key said plainly.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_server_is_asked_for_its_list_only() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let base = format!(
            "http://{}",
            listener.local_addr().unwrap_or_else(|e| panic!("{e}"))
        );
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let mut buf = vec![0u8; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let (status, body) = if !head.starts_with("GET /v1/models ") {
                    ("404 Not Found", "{}")
                } else if head.contains("Bearer good-key") {
                    ("200 OK", r#"{"data":[{"id":"a"},{"id":"b"}]}"#)
                } else {
                    ("401 Unauthorized", r#"{"error":"bad"}"#)
                };
                let reply = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(reply.as_bytes()).await;
            }
        });
        let good = test_connection("", &format!("{base}/v1"), "good-key").await;
        assert!(good.ok, "{good:?}");
        assert_eq!(good.models, ["a", "b"]);
        assert!(
            good.message
                .contains("accepted the key and offers 2 models"),
            "{}",
            good.message
        );
        let bad = test_connection("", &format!("{base}/v1"), "wrong-key").await;
        assert!(!bad.ok);
        assert!(
            bad.message.contains("refused the key (HTTP 401)"),
            "{}",
            bad.message
        );
    }
}
