//! The model's own web search, the `llm` connection (2.8's `nativeWebSearch` and `searchRecords`'s `llm`
//! branch): the main model's provider runs the search itself, and only the pages it reports can become results,
//! whatever rows the model writes about them. The request and the reply's reading are `spectrum_ai::web_search`'s;
//! sending it is here, through the proxy-aware client.

use std::time::Duration;

use serde_json::Value;
use spectrum_ai::LlmConfig;
use spectrum_ai::web_search::{self, WebSource};

use super::{WebHit, arr, page, s};
use crate::ai::extract_json;
use crate::csl::{parse_name, str_of};
use crate::detect::{ItemKind, detect_input};
use crate::error::RefError;
use crate::http::Http;

/// A model's own search runs a search and writes about what it read before it answers: longer than a search API.
const TIMEOUT: Duration = Duration::from_secs(40);

/// The longest request 2.8 sent (a pasted page's text isn't a search: it's cut rather than refused).
const MAX_QUERY: usize = 6000;

/// What the model is asked for: JSON rows it fills in from the pages it reads (2.8's words). The rows supply a
/// title, a summary and a date for a page; the pages themselves come from the provider, never from the model.
fn prompt(q: &str, references: bool) -> String {
    let purpose = if references {
        "Find original sources and their citation metadata: complete title, named authors, original publication date (ISO format), publisher and DOI. Leave unknown fields empty; do not infer a publication date from a URL or a copyright year."
    } else {
        "Return useful web results for the question, with concise summaries and source links. Search the general web without academic or bibliography restrictions."
    };
    let asked: String = q.chars().take(MAX_QUERY).collect();
    format!(
        "Search the live web for this request. Return JSON only: {{\"results\":[{{\"title\":\"\",\"url\":\"\",\"summary\":\"\",\"authors\":[],\"publishedDate\":\"\",\"doi\":\"\"}}]}} .\n{purpose}\nRequest: {asked}"
    )
}

/// The model's own search with the main model's provider, its key and its base address: a page and the words the
/// model wrote about it, for each page the provider reported, the best `limit` of them.
pub(crate) async fn search(
    http: &Http,
    model: &LlmConfig,
    q: &str,
    limit: usize,
    references: bool,
) -> Result<Vec<WebHit>, RefError> {
    let request = web_search::request(model, &prompt(q, references))
        .map_err(|e| RefError::Lookup(e.to_string()))?;
    let headers: Vec<(&str, &str)> = request
        .headers
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let data = http
        .post_json(&request.url, &headers, &request.body, TIMEOUT)
        .await?;
    let reply =
        web_search::reply(request.api, &data).map_err(|e| RefError::Lookup(e.to_string()))?;
    let rows = extract_json(&reply.text)
        .and_then(|answer| answer.get("results").and_then(Value::as_array).cloned())
        .unwrap_or_default();
    Ok(reply
        .sources
        .into_iter()
        .take(limit)
        .map(|source| hit(&source, &rows))
        .collect())
}

/// One provider-reported page with the model's row for it, when it wrote one. A row for an address the provider
/// never reported is dropped: a model that names a page it didn't read has searched nothing.
fn hit(source: &WebSource, rows: &[Value]) -> WebHit {
    let row = rows.iter().find(|row| s(row, "/url") == source.url);
    let field = |name: &str| row.map(|row| s(row, name)).unwrap_or_default();
    let title = [field("/title"), source.title.clone()]
        .into_iter()
        .find(|title| !title.is_empty())
        .unwrap_or_else(|| source.url.clone());
    let mut hit = page(
        &title,
        &source.url,
        &field("/summary"),
        &field("/publishedDate"),
    );
    let Some(row) = row else {
        return hit;
    };
    hit.rec.author = arr(row, "/authors")
        .into_iter()
        .filter_map(|author| parse_name(&str_of(author)))
        .collect();
    let doi = detect_input(&s(row, "/doi"));
    if doi.kind == ItemKind::Doi {
        hit.rec.doi = doi.id;
    }
    hit
}

#[cfg(test)]
mod tests;
