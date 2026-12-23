//! Find citations for selection (2.8's `citationService.js`): the passage turned into one to three search
//! queries by the quick model, candidates found through the search connections (OpenAlex without any that answers), and the
//! model's pick of those that support the passage. Without a model it is a plain, unranked search of the
//! passage's words, and a model that was asked and failed is said, not hidden.

use std::time::Duration;

use serde_json::{Value, json};

use crate::ai::{DATA_RULE, Model, extract_json, untrusted};
use crate::csl::{Record, summary_of};
use crate::error::RefError;
use crate::research::sources::search_openalex;
use crate::resolve::Resolver;
use crate::search::{SearchConfig, web_search};
use crate::text::latex_to_text;

/// A paper offered for the passage.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Suggestion {
    pub title: String,
    pub authors: Vec<String>,
    pub year: String,
    pub venue: String,
    pub doi: String,
    pub url: String,
    /// Why the model picked it; empty when unranked.
    pub reason: String,
}

impl Suggestion {
    /// What the resolver looks it up by: its DOI, else its link.
    pub fn lookup(&self) -> &str {
        if self.doi.is_empty() {
            &self.url
        } else {
            &self.doi
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Suggested {
    pub queries: Vec<String>,
    pub papers: Vec<Suggestion>,
    /// Said above the results when the model couldn't be asked.
    pub note: Option<String>,
}

const QUERY_PROMPT: &str = "You help researchers cite prior work. Read the passage, from a paper’s LaTeX, Typst or Markdown source, and write 1-3 short academic search queries (plain keywords, no markup) for the claims that need a citation. Return JSON only: {\"queries\":[\"...\"]}.";

fn from_record(rec: &Record, summary: &str) -> (Suggestion, String) {
    let s = summary_of(rec);
    (
        Suggestion {
            title: s.title,
            authors: s.authors,
            year: s.year,
            venue: rec.container.clone(),
            doi: s.doi,
            url: rec.url.clone(),
            reason: String::new(),
        },
        summary.chars().take(300).collect(),
    )
}

/// What the search connections find for a query, else what OpenAlex does (it needs no key), with the
/// connections' error.
async fn candidates(
    resolver: &Resolver,
    search: Option<&SearchConfig>,
    query: &str,
) -> Result<(Vec<(Suggestion, String)>, Option<RefError>), RefError> {
    let failed = match search {
        Some(config) => match web_search(resolver, config, query, 6).await {
            Ok(hits) => {
                let found = hits.iter().map(|h| from_record(&h.rec, &h.summary));
                return Ok((found.collect(), None));
            }
            Err(e) => Some(e),
        },
        None => None,
    };
    match search_openalex(&resolver.http, query, 6, "", "", (None, None), true).await {
        Ok(hits) => Ok((
            hits.iter()
                .map(|h| from_record(&h.rec, &h.summary))
                .collect(),
            failed,
        )),
        Err(e) => Err(failed.unwrap_or(e)),
    }
}

/// Papers that support `passage`, at most `max` (1 to 10).
pub async fn suggest_citations(
    resolver: &Resolver,
    search: Option<&SearchConfig>,
    model: Option<&Model>,
    passage: &str,
    max: usize,
) -> Result<Suggested, RefError> {
    let passage: String = passage.trim().chars().take(4000).collect();
    if passage.is_empty() {
        return Err(RefError::Invalid(
            "Select some text in the editor first.".into(),
        ));
    }
    let limit = max.clamp(1, 10);
    let model = model.filter(|m| m.configured());
    let mut failure = None;
    let mut queries: Vec<String> = Vec::new();
    if let Some(m) = model {
        match m
            .ask(
                &format!("{QUERY_PROMPT} {DATA_RULE}"),
                &untrusted("the passage", &passage),
                true,
                Duration::from_secs(60),
            )
            .await
        {
            Ok(answer) => {
                queries = extract_json(&answer)
                    .and_then(|v| v.get("queries").and_then(Value::as_array).cloned())
                    .unwrap_or_default()
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|q| !q.is_empty())
                    .take(3)
                    .map(str::to_owned)
                    .collect();
            }
            Err(e) => failure = Some(e),
        }
    }
    if queries.is_empty() {
        queries = vec![
            latex_to_text(&passage)
                .split_whitespace()
                .take(12)
                .collect::<Vec<_>>()
                .join(" "),
        ];
    }
    let mut found: Vec<(Suggestion, String)> = Vec::new();
    let mut last_error = None;
    let mut search_failure = None;
    let search = search.and_then(SearchConfig::usable);
    for q in &queries {
        match candidates(resolver, search.as_ref(), q).await {
            Ok((list, failed)) => {
                search_failure = search_failure.or(failed);
                for c in list {
                    let id = c.0.title.to_lowercase();
                    if !c.0.title.is_empty()
                        && !found.iter().any(|f| f.0.title.to_lowercase() == id)
                    {
                        found.push(c);
                    }
                }
            }
            Err(e) => last_error = Some(e),
        }
    }
    if found.is_empty()
        && let Some(e) = last_error
    {
        return Err(e);
    }
    let mut papers: Vec<Suggestion> = found.iter().take(limit).map(|c| c.0.clone()).collect();
    if let (Some(m), None, false) = (model, &failure, found.is_empty()) {
        let list: Vec<Value> = found
            .iter()
            .enumerate()
            .map(|(index, (p, summary))| json!({ "index": index, "title": p.title, "year": p.year, "abstract": summary }))
            .collect();
        let system = format!(
            "Pick up to {limit} papers that best support the passage. Skip unrelated ones. Return JSON only: {{\"picks\":[{{\"index\":0,\"reason\":\"one short sentence\"}}]}}. {DATA_RULE}"
        );
        let user = untrusted(
            "the passage and the papers found",
            &json!({ "passage": passage, "candidates": list }).to_string(),
        );
        match m.ask(&system, &user, false, Duration::from_secs(90)).await {
            Ok(answer) => {
                let picks: Vec<Suggestion> = extract_json(&answer)
                    .and_then(|v| v.get("picks").and_then(Value::as_array).cloned())
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|p| {
                        let i = usize::try_from(p.get("index")?.as_u64()?).ok()?;
                        let mut s = found.get(i)?.0.clone();
                        p.get("reason")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .clone_into(&mut s.reason);
                        Some(s)
                    })
                    .take(limit)
                    .collect();
                if !picks.is_empty() {
                    papers = picks;
                }
            }
            Err(e) => failure = Some(e),
        }
    }
    let notes: Vec<String> = [
        failure.map(|f| {
            format!(
                "The model couldn’t be asked, so these are a plain search of the passage’s words, unranked. {f}"
            )
        }),
        search_failure
            .map(|e| format!("Your search connections gave nothing, so OpenAlex was searched. {e}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    Ok(Suggested {
        queries,
        papers,
        note: (!notes.is_empty()).then(|| notes.join(" ")),
    })
}
