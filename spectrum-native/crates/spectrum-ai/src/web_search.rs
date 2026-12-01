//! The model's own web search (2.8's `nativeWebSearch`): the provider runs the search itself and reports the
//! pages it read, so a result exists only for an address the provider attested. Each API's request is built here
//! and its reply read here; `spectrum-references` sends it through the proxy-aware client, because only it knows
//! what a search result is.

use serde_json::{Value, json};

use crate::LlmConfig;
use crate::client::{Resolved, api_for_url};
use crate::endpoint::{bad_key, missing_key};
use crate::error::LlmError;
use crate::presets::Api;
use crate::provider::{error_text, provider};

/// The Responses API's built-in web search tool, as 2.8.1 sends it: the model decides the query itself.
const RESPONSES_WEB_TOOL: &str = "web_search_preview";
/// Anthropic's server-side web search tool, as 2.8.1 sends it.
const ANTHROPIC_WEB_TOOL: &str = "web_search_20250305";
/// What one Claude reply may search; the provider bills each use.
const ANTHROPIC_MAX_USES: u32 = 3;
/// Room for the answer behind the sources (the searches themselves aren't counted here).
const ANTHROPIC_MAX_TOKENS: u32 = 4000;

/// A model API that runs no search of its own (2.8's words).
const NO_NATIVE_SEARCH: &str = "This model API has no verified built-in web search. Turn on OpenAlex (no key needed) or another connection in Settings › Search & Web.";
/// 2.8's words when the provider reported no page at all.
const NO_SOURCES: &str = "The model returned no verified web sources.";
/// A reply that stopped before the answer it was writing.
const CUT_OFF: &str = "The model’s web search was cut off. Try again.";
/// A search the provider was still running when the reply ended.
const NOT_FINISHED: &str = "The model’s web search didn’t finish. Try again.";

/// A page a model's search read, as the provider reported it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebSource {
    pub url: String,
    pub title: String,
}

/// The model's words and the pages behind them: the only results a search may keep.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebSearchReply {
    pub text: String,
    pub sources: Vec<WebSource>,
}

/// One native search ready to send: the format it speaks, where it goes, its headers and its JSON body.
#[derive(Debug, Clone)]
pub struct WebSearchRequest {
    pub api: Api,
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Value,
}

/// The request that asks a model's provider to search the web itself: the Responses API's own web tool, or the
/// Messages API's server-side `web_search`. A format with no verified search is an error, never an empty search.
pub fn request(config: &LlmConfig, prompt: &str) -> Result<WebSearchRequest, LlmError> {
    let Resolved {
        url,
        mut key,
        model,
        preset,
    } = config.resolve();
    if missing_key(&url, &key) {
        return Err(LlmError::NoKey);
    }
    // a local server takes no key, so a key typed for another server never goes there
    if preset.is_some_and(|p| p.local) {
        key.clear();
    }
    if bad_key(&key) {
        return Err(LlmError::BadKey);
    }
    // a server Spectrum has no preset for speaks the format its address names
    let api = preset.map_or_else(|| api_for_url(&url), |p| p.api);
    let body = match api {
        Api::Responses => json!({
            "model": model,
            "input": [{ "role": "user", "content": prompt }],
            "tools": [{ "type": RESPONSES_WEB_TOOL }],
            // the search must run: an answer from memory cites nothing
            "tool_choice": "required",
            // and the pages it read come back beside the citations
            "include": ["web_search_call.action.sources"],
            // stateless, like every request Spectrum sends (manuscripts aren't kept on a provider's servers)
            "store": false,
        }),
        Api::Anthropic => json!({
            "model": model,
            "max_tokens": ANTHROPIC_MAX_TOKENS,
            "messages": [{ "role": "user", "content": prompt }],
            "tools": [{ "type": ANTHROPIC_WEB_TOOL, "name": "web_search", "max_uses": ANTHROPIC_MAX_USES }],
        }),
        Api::Chat => return Err(LlmError::NoAnswer(NO_NATIVE_SEARCH.to_owned())),
    };
    let format = provider(api);
    Ok(WebSearchRequest {
        api,
        url: format.url(&url),
        headers: if key.is_empty() {
            Vec::new()
        } else {
            format.headers(&key)
        },
        body,
    })
}

/// What a native search's reply says: the model's words and the pages the provider reported. A reply that broke
/// off, failed, or reported no page is an error: a search with nothing behind it is not a search.
pub fn reply(api: Api, data: &Value) -> Result<WebSearchReply, LlmError> {
    match api {
        Api::Responses => responses_reply(data),
        Api::Anthropic => anthropic_reply(data),
        Api::Chat => Err(LlmError::NoAnswer(NO_NATIVE_SEARCH.to_owned())),
    }
}

fn said(error: &Value) -> Option<LlmError> {
    error_text(error).map(|message| LlmError::NoAnswer(message.trim().to_owned()))
}

/// A reply's text parts joined, as 2.8 joins them, and the pages behind them.
fn answered(text: String, raw: Vec<WebSource>) -> Result<WebSearchReply, LlmError> {
    let sources = verified(raw);
    if sources.is_empty() {
        return Err(LlmError::NoAnswer(NO_SOURCES.to_owned()));
    }
    Ok(WebSearchReply { text, sources })
}

/// An address a provider gave, once each, http and https only: only an attested page can become a result.
fn verified(raw: Vec<WebSource>) -> Vec<WebSource> {
    let mut out: Vec<WebSource> = Vec::new();
    for source in raw {
        if !is_web(&source.url) || out.iter().any(|seen| seen.url == source.url) {
            continue;
        }
        out.push(WebSource {
            title: source.title.trim().to_owned(),
            ..source
        });
    }
    out
}

fn is_web(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    url.starts_with("http://") || url.starts_with("https://")
}

/// `[{ url, title }, …]` as sources; anything that isn't that list gives none.
fn gather(into: &mut Vec<WebSource>, list: &Value) {
    for entry in list.as_array().into_iter().flatten() {
        into.push(WebSource {
            url: entry["url"].as_str().unwrap_or_default().to_owned(),
            title: entry["title"].as_str().unwrap_or_default().to_owned(),
        });
    }
}

/// `OpenAI`'s Responses API: `output` holds the web searches it ran and the message it wrote; the pages are in
/// each search's `action.sources` and in the message's `url_citation` annotations.
fn responses_reply(data: &Value) -> Result<WebSearchReply, LlmError> {
    if let Some(error) = said(&data["error"]) {
        return Err(error);
    }
    // a reply that stopped at the output limit has the sources it read but not the answer that used them
    if data["status"] == "incomplete" {
        return Err(LlmError::NoAnswer(CUT_OFF.to_owned()));
    }
    let output = data["output"].as_array().ok_or(LlmError::Unreadable)?;
    let mut text = String::new();
    let mut sources = Vec::new();
    for item in output {
        match item["type"].as_str().unwrap_or_default() {
            "web_search_call" => gather(&mut sources, &item["action"]["sources"]),
            "message" => {
                for part in item["content"].as_array().into_iter().flatten() {
                    text.push_str(
                        part["text"]
                            .as_str()
                            .or_else(|| part["refusal"].as_str())
                            .unwrap_or_default(),
                    );
                    gather(&mut sources, &part["annotations"]);
                }
            }
            _ => {}
        }
    }
    answered(text, sources)
}

/// Anthropic's Messages API: `content` holds the search it ran (`web_search_tool_result`) and the answer, whose
/// text blocks carry the citations it made.
fn anthropic_reply(data: &Value) -> Result<WebSearchReply, LlmError> {
    if let Some(error) = said(&data["error"]) {
        return Err(error);
    }
    let content = data["content"].as_array().ok_or(LlmError::Unreadable)?;
    // a search still running on the provider's side (pause_turn) or cut off has no answer to keep
    if matches!(
        data["stop_reason"].as_str(),
        Some("max_tokens" | "pause_turn")
    ) {
        return Err(LlmError::NoAnswer(NOT_FINISHED.to_owned()));
    }
    let mut text = String::new();
    let mut sources = Vec::new();
    for block in content {
        match block["type"].as_str().unwrap_or_default() {
            "web_search_tool_result" => {
                // a failed search reports `{ type: "web_search_tool_result_error", … }` here, not pages
                gather(&mut sources, &block["content"]);
            }
            "text" => {
                text.push_str(block["text"].as_str().unwrap_or_default());
                gather(&mut sources, &block["citations"]);
            }
            _ => {}
        }
    }
    answered(text, sources)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn openai() -> LlmConfig {
        LlmConfig {
            endpoint: "https://api.openai.com/v1/chat/completions".into(),
            api_key: "sk-test-123456".into(),
            model: "gpt-5".into(),
            provider: Some("openai".into()),
        }
    }

    fn claude() -> LlmConfig {
        LlmConfig {
            endpoint: "https://api.anthropic.com/v1/messages".into(),
            api_key: "sk-ant-123456".into(),
            model: "claude-opus-5-5".into(),
            provider: Some("anthropic".into()),
        }
    }

    #[test]
    fn the_responses_api_searches_with_its_own_web_tool() {
        let request = request(&openai(), "Search for attention").unwrap();
        assert_eq!(request.api, Api::Responses);
        assert_eq!(request.url, "https://api.openai.com/v1/responses");
        assert_eq!(
            request.headers,
            [("authorization", "Bearer sk-test-123456".to_owned())]
        );
        assert_eq!(request.body["model"], "gpt-5");
        assert_eq!(
            request.body["tools"],
            json!([{ "type": "web_search_preview" }])
        );
        // the search has to run, and its pages come back beside the citations
        assert_eq!(request.body["tool_choice"], "required");
        assert_eq!(
            request.body["include"],
            json!(["web_search_call.action.sources"])
        );
        assert_eq!(request.body["store"], false);
        assert_eq!(
            request.body["input"],
            json!([{ "role": "user", "content": "Search for attention" }])
        );
    }

    #[test]
    fn the_messages_api_searches_with_its_server_tool() {
        let request = request(&claude(), "Search for attention").unwrap();
        assert_eq!(request.api, Api::Anthropic);
        assert_eq!(request.url, "https://api.anthropic.com/v1/messages");
        assert_eq!(
            request.headers,
            [
                ("x-api-key", "sk-ant-123456".to_owned()),
                ("anthropic-version", "2023-06-01".to_owned())
            ]
        );
        assert_eq!(
            request.body["tools"],
            json!([{ "type": "web_search_20250305", "name": "web_search", "max_uses": 3 }])
        );
        assert_eq!(request.body["max_tokens"], 4000);
        assert_eq!(
            request.body["messages"],
            json!([{ "role": "user", "content": "Search for attention" }])
        );
    }

    #[test]
    fn a_server_with_no_preset_speaks_the_format_its_address_names() {
        let responses = LlmConfig {
            endpoint: "http://127.0.0.1:9999/v1/responses".into(),
            api_key: "sk-test-123456".into(),
            ..LlmConfig::default()
        };
        assert_eq!(request(&responses, "q").unwrap().api, Api::Responses);
        assert_eq!(request(&responses, "q").unwrap().url, responses.endpoint);
        let messages = LlmConfig {
            endpoint: "http://127.0.0.1:9999/v1/messages".into(),
            api_key: "sk-test-123456".into(),
            ..LlmConfig::default()
        };
        assert_eq!(request(&messages, "q").unwrap().api, Api::Anthropic);
        assert_eq!(request(&messages, "q").unwrap().url, messages.endpoint);
    }

    #[test]
    fn a_format_without_a_search_of_its_own_says_so() {
        let chat = LlmConfig {
            endpoint: "https://api.deepseek.com/v1/chat/completions".into(),
            api_key: "sk-test-123456".into(),
            model: "deepseek-chat".into(),
            provider: Some("deepseek".into()),
        };
        let error = request(&chat, "q").unwrap_err();
        assert!(
            error
                .to_string()
                .contains("no verified built-in web search")
        );
        assert!(matches!(
            reply(Api::Chat, &json!({})),
            Err(LlmError::NoAnswer(_))
        ));
    }

    #[test]
    fn a_search_needs_a_model_and_a_sendable_key() {
        let neither = LlmConfig::default();
        assert_eq!(request(&neither, "q").unwrap_err(), LlmError::NoKey);
        let no_key = LlmConfig {
            api_key: String::new(),
            ..openai()
        };
        assert_eq!(request(&no_key, "q").unwrap_err(), LlmError::NoKey);
        let bad_key = LlmConfig {
            api_key: "sk-ant 1234".into(),
            ..claude()
        };
        assert_eq!(request(&bad_key, "q").unwrap_err(), LlmError::BadKey);
        // a local server takes no key; it simply has no search of its own
        let local = LlmConfig {
            endpoint: "http://127.0.0.1:11434/v1/chat/completions".into(),
            provider: Some("ollama".into()),
            ..LlmConfig::default()
        };
        let error = request(&local, "q").unwrap_err();
        assert!(
            error
                .to_string()
                .contains("no verified built-in web search")
        );
    }

    #[test]
    fn responses_sources_and_citations_become_one_list() {
        let data = json!({
            "status": "completed",
            "output": [
                { "type": "web_search_call", "id": "ws_1", "status": "completed", "action": {
                    "type": "search", "query": "attention",
                    "sources": [
                        { "type": "url", "url": "https://arxiv.org/abs/1706.03762", "title": "Attention Is All You Need" },
                        { "type": "url", "url": "https://example.org/b", "title": "  A blog post  " }
                    ]
                } },
                { "type": "message", "role": "assistant", "content": [
                    { "type": "output_text", "text": "Attention is a mechanism.", "annotations": [
                        { "type": "url_citation", "start_index": 0, "end_index": 9,
                          "url": "https://arxiv.org/abs/1706.03762", "title": "Attention Is All You Need" },
                        { "type": "url_citation", "url": "javascript:alert(1)", "title": "not a page" },
                        { "type": "url_citation", "url": "/relative", "title": "neither" }
                    ] },
                    { "type": "refusal", "refusal": "Partly." }
                ] }
            ]
        });
        let reply = reply(Api::Responses, &data).unwrap();
        assert_eq!(reply.text, "Attention is a mechanism.Partly.");
        // the arxiv page is named by the search and cited again: one result; the two that aren't web pages go
        assert_eq!(
            reply.sources,
            [
                WebSource {
                    url: "https://arxiv.org/abs/1706.03762".into(),
                    title: "Attention Is All You Need".into()
                },
                WebSource {
                    url: "https://example.org/b".into(),
                    title: "A blog post".into()
                }
            ]
        );
    }

    #[test]
    fn a_responses_search_that_broke_off_keeps_nothing() {
        let cut_off = json!({ "status": "incomplete", "output": [] });
        assert!(
            reply(Api::Responses, &cut_off)
                .unwrap_err()
                .to_string()
                .contains("cut off")
        );
        let failed = json!({ "error": { "message": "The model is overloaded." }, "output": [] });
        assert!(
            reply(Api::Responses, &failed)
                .unwrap_err()
                .to_string()
                .contains("overloaded")
        );
    }

    #[test]
    fn messages_results_and_citations_become_one_list() {
        let data = json!({
            "type": "message", "role": "assistant", "stop_reason": "end_turn",
            "content": [
                { "type": "server_tool_use", "id": "srvtoolu_1", "name": "web_search",
                  "input": { "query": "attention" } },
                { "type": "web_search_tool_result", "tool_use_id": "srvtoolu_1", "content": [
                    { "type": "web_search_result", "url": "https://arxiv.org/abs/1706.03762",
                      "title": "Attention Is All You Need", "encrypted_content": "abc", "page_age": null },
                    { "type": "web_search_result", "url": "https://example.org/b", "title": "B" }
                ] },
                { "type": "text", "text": "Attention is a mechanism.", "citations": [
                    { "type": "web_search_result_location", "url": "https://example.org/b", "title": "B",
                      "cited_text": "Attention is a mechanism." },
                    { "type": "char_location", "cited_text": "Attention" }
                ] },
                { "type": "text", "text": " It reads the whole sequence." }
            ]
        });
        let reply = reply(Api::Anthropic, &data).unwrap();
        assert_eq!(
            reply.text,
            "Attention is a mechanism. It reads the whole sequence."
        );
        assert_eq!(
            reply
                .sources
                .iter()
                .map(|s| s.url.as_str())
                .collect::<Vec<_>>(),
            ["https://arxiv.org/abs/1706.03762", "https://example.org/b"]
        );
    }

    #[test]
    fn a_messages_search_that_did_not_finish_keeps_nothing() {
        let cut_off = json!({ "stop_reason": "max_tokens", "content": [] });
        assert!(
            reply(Api::Anthropic, &cut_off)
                .unwrap_err()
                .to_string()
                .contains("didn’t finish")
        );
        let paused = json!({ "stop_reason": "pause_turn", "content": [] });
        assert!(reply(Api::Anthropic, &paused).is_err());
        let failed = json!({ "type": "error", "error": { "type": "overloaded_error", "message": "Overloaded" } });
        assert!(
            reply(Api::Anthropic, &failed)
                .unwrap_err()
                .to_string()
                .contains("Overloaded")
        );
        // a failed search reports an error object where the pages would be
        let no_pages = json!({ "stop_reason": "end_turn", "content": [
            { "type": "web_search_tool_result", "tool_use_id": "srvtoolu_1",
              "content": { "type": "web_search_tool_result_error", "error_code": "max_uses_exceeded" } }
        ] });
        assert!(
            reply(Api::Anthropic, &no_pages)
                .unwrap_err()
                .to_string()
                .contains("no verified web sources")
        );
    }

    #[test]
    fn a_search_with_no_page_at_all_is_an_error() {
        let answers_only = json!({ "status": "completed", "output": [
            { "type": "message", "content": [{ "type": "output_text", "text": "Trust me." }] }
        ] });
        assert_eq!(
            reply(Api::Responses, &answers_only)
                .unwrap_err()
                .to_string(),
            NO_SOURCES
        );
    }

    #[test]
    fn a_reply_that_is_not_a_reply_cannot_be_read() {
        assert_eq!(
            reply(Api::Responses, &json!({ "status": "completed" })).unwrap_err(),
            LlmError::Unreadable
        );
        assert_eq!(
            reply(Api::Anthropic, &json!({ "type": "message" })).unwrap_err(),
            LlmError::Unreadable
        );
    }
}
