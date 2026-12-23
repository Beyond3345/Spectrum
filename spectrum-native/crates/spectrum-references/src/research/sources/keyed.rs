//! The five sources that need the user's own key (Blueprint 6's "+5 Optional Key"): NASA ADS, CORE (API v3),
//! IEEE Xplore, Springer Nature and Scopus. Each is off until its key is set; the key comes from the keystore
//! through [`ResearchKeys::source_keys`](super::super::ResearchKeys), never from a session.

use std::fmt::Write as _;

use futures::FutureExt;
use futures::future::BoxFuture;
use serde_json::Value;
use spectrum_core::notice_fill;
use spectrum_core::notices::references::Key as K;

use super::extra::{arr, display, doi, per, s};
use super::scholarly::plain;
use super::{SearchContext, Source, tidy};
use crate::csl::str_of;
use crate::error::RefError;
use crate::http::{Endpoints, query};
use crate::research::ResearchResult;

/// A request: the address and its headers (the key goes in one or the other, as the service wants).
type Request = (String, Vec<(&'static str, String)>);

/// A source that is one GET of JSON with the user's key.
pub(crate) struct KeyedSource {
    id: &'static str,
    label: &'static str,
    request: fn(&Endpoints, &str, &SearchContext<'_>, &str) -> Request,
    parse: fn(&Value) -> Vec<ResearchResult>,
}

impl Source for KeyedSource {
    fn id(&self) -> &'static str {
        self.id
    }
    fn label(&self) -> &'static str {
        self.label
    }
    fn needs_key(&self) -> bool {
        true
    }
    fn search<'a>(
        &'a self,
        question: &'a str,
        cx: &'a SearchContext<'a>,
    ) -> BoxFuture<'a, Result<Vec<ResearchResult>, RefError>> {
        async move {
            let key = cx.keys.source_key(self.id);
            if key.is_empty() {
                return Err(RefError::Invalid(notice_fill(
                    K::SourceNeedsKey,
                    &[("name", &self.label)],
                )));
            }
            let http = &cx.resolver.http;
            let (url, mut headers) = (self.request)(&http.endpoints, question, cx, key);
            headers.push(("Accept", "application/json".into()));
            let headers: Vec<(&str, &str)> =
                headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
            Ok((self.parse)(&http.get_json(&url, &headers, None).await?))
        }
        .boxed()
    }
}

fn bearer(key: &str) -> Vec<(&'static str, String)> {
    vec![("Authorization", format!("Bearer {key}"))]
}

fn first_of(v: &Value, paths: &[&str]) -> String {
    paths
        .iter()
        .map(|p| s(v, p))
        .find(|x| !x.is_empty())
        .unwrap_or_default()
}

fn year4(date: &str) -> String {
    date.chars().take(4).collect()
}

// ─── NASA ADS: astronomy and physics ───

pub(crate) static ADS: KeyedSource = KeyedSource {
    id: "ads",
    label: "NASA ADS",
    request: ads_request,
    parse: parse_ads,
};

fn ads_request(e: &Endpoints, q: &str, cx: &SearchContext<'_>, key: &str) -> Request {
    let mut term = q.to_owned();
    if cx.year_from.is_some() || cx.year_to.is_some() {
        let _ = write!(
            term,
            " year:{}-{}",
            cx.year_from.unwrap_or(1000),
            cx.year_to.unwrap_or(3000)
        );
    }
    if !cx.preprints {
        term.push_str(" -doctype:eprint");
    }
    let rows = per();
    let url = format!(
        "{}/search/query?{}",
        e.ads,
        query(&[
            ("q", term.as_str()),
            ("rows", rows.as_str()),
            (
                "fl",
                "title,author,year,pub,doi,identifier,bibcode,abstract,citation_count,doctype,esources"
            )
        ])
    );
    (url, bearer(key))
}

pub fn parse_ads(data: &Value) -> Vec<ResearchResult> {
    arr(data, "/response/docs")
        .map(|d| {
            let arxiv = arr(d, "/identifier")
                .map(str_of)
                .find_map(|i| i.strip_prefix("arXiv:").map(str::to_owned))
                .unwrap_or_default();
            let bibcode = s(d, "/bibcode");
            let open = arr(d, "/esources")
                .map(str_of)
                .any(|e| e.ends_with("_PDF") && (e.starts_with("EPRINT") || e.starts_with("PUB_")));
            tidy(ResearchResult {
                title: plain(&s(d, "/title/0")),
                authors: arr(d, "/author").map(|a| display(&str_of(a))).collect(),
                year: s(d, "/year"),
                venue: s(d, "/pub"),
                doi: doi(&s(d, "/doi/0")),
                url: format!("https://ui.adsabs.harvard.edu/abs/{bibcode}"),
                abstract_text: plain(&s(d, "/abstract")),
                citations: d.get("citation_count").and_then(Value::as_u64),
                open_access: if open && !arxiv.is_empty() {
                    format!("https://arxiv.org/pdf/{arxiv}")
                } else {
                    String::new()
                },
                preprint: Some(s(d, "/doctype") == "eprint"),
                arxiv,
                ..ResearchResult::from("ads")
            })
        })
        .collect()
}

// ─── CORE: open-access repositories' full texts (API v3) ───

pub(crate) static CORE: KeyedSource = KeyedSource {
    id: "core",
    label: "CORE",
    request: core_request,
    parse: parse_core,
};

fn core_request(e: &Endpoints, q: &str, cx: &SearchContext<'_>, key: &str) -> Request {
    let mut term = format!("({q})");
    if let Some(y) = cx.year_from {
        let _ = write!(term, " AND yearPublished>={y}");
    }
    if let Some(y) = cx.year_to {
        let _ = write!(term, " AND yearPublished<={y}");
    }
    let limit = per();
    let url = format!(
        "{}/search/works?{}",
        e.core,
        query(&[("q", term.as_str()), ("limit", limit.as_str())])
    );
    (url, bearer(key))
}

pub fn parse_core(data: &Value) -> Vec<ResearchResult> {
    arr(data, "/results")
        .map(|w| {
            let id = s(w, "/id");
            let download = s(w, "/downloadUrl");
            tidy(ResearchResult {
                title: plain(&s(w, "/title")),
                authors: arr(w, "/authors")
                    .map(|a| display(&s(a, "/name")))
                    .collect(),
                year: s(w, "/yearPublished"),
                venue: first_of(w, &["/journals/0/title", "/publisher"]),
                doi: doi(&s(w, "/doi")),
                arxiv: s(w, "/arxivId"),
                url: format!("https://core.ac.uk/works/{id}"),
                abstract_text: plain(&s(w, "/abstract")),
                citations: w.get("citationCount").and_then(Value::as_u64),
                open_access: download,
                ..ResearchResult::from("core")
            })
        })
        .collect()
}

// ─── IEEE Xplore: electrical and computer engineering ───

pub(crate) static IEEE: KeyedSource = KeyedSource {
    id: "ieee",
    label: "IEEE Xplore",
    request: ieee_request,
    parse: parse_ieee,
};

fn ieee_request(e: &Endpoints, q: &str, cx: &SearchContext<'_>, key: &str) -> Request {
    let max = per();
    let from = cx.year_from.map(|y| y.to_string());
    let to = cx.year_to.map(|y| y.to_string());
    let mut pairs = vec![
        ("querytext", q),
        ("apikey", key),
        ("max_records", max.as_str()),
        ("format", "json"),
    ];
    if let Some(y) = &from {
        pairs.push(("start_year", y));
    }
    if let Some(y) = &to {
        pairs.push(("end_year", y));
    }
    (
        format!("{}/search/articles?{}", e.ieee, query(&pairs)),
        Vec::new(),
    )
}

pub fn parse_ieee(data: &Value) -> Vec<ResearchResult> {
    arr(data, "/articles")
        .map(|a| {
            let open = s(a, "/access_type").eq_ignore_ascii_case("OPEN_ACCESS");
            tidy(ResearchResult {
                title: plain(&s(a, "/title")),
                authors: arr(a, "/authors/authors")
                    .map(|x| s(x, "/full_name"))
                    .collect(),
                year: s(a, "/publication_year"),
                venue: s(a, "/publication_title"),
                doi: doi(&s(a, "/doi")),
                url: first_of(a, &["/html_url", "/abstract_url"]),
                abstract_text: plain(&s(a, "/abstract")),
                citations: a.get("citing_paper_count").and_then(Value::as_u64),
                open_access: if open {
                    s(a, "/pdf_url")
                } else {
                    String::new()
                },
                preprint: Some(false),
                ..ResearchResult::from("ieee")
            })
        })
        .collect()
}

// ─── Springer Nature: STM journals and books (Meta API v2) ───

pub(crate) static SPRINGER: KeyedSource = KeyedSource {
    id: "springer",
    label: "Springer Nature",
    request: springer_request,
    parse: parse_springer,
};

fn springer_request(e: &Endpoints, q: &str, cx: &SearchContext<'_>, key: &str) -> Request {
    // the Meta API takes one year at a time; a range is checked on the results instead
    let term = match (cx.year_from, cx.year_to) {
        (Some(a), Some(b)) if a == b => format!("{q} year:{a}"),
        _ => q.to_owned(),
    };
    let p = per();
    let url = format!(
        "{}/meta/v2/json?{}",
        e.springer,
        query(&[("q", term.as_str()), ("api_key", key), ("p", p.as_str())])
    );
    (url, Vec::new())
}

pub fn parse_springer(data: &Value) -> Vec<ResearchResult> {
    arr(data, "/records")
        .map(|r| {
            let html = arr(r, "/url")
                .find(|u| s(u, "/format") == "html" || s(u, "/format").is_empty())
                .map(|u| s(u, "/value"))
                .unwrap_or_default();
            let open = s(r, "/openaccess") == "true";
            tidy(ResearchResult {
                title: plain(&s(r, "/title")),
                authors: arr(r, "/creators")
                    .map(|c| display(&s(c, "/creator")))
                    .collect(),
                year: year4(&first_of(r, &["/publicationDate", "/onlineDate"])),
                venue: s(r, "/publicationName"),
                doi: doi(&s(r, "/doi")),
                url: html.clone(),
                abstract_text: plain(&first_of(r, &["/abstract/p", "/abstract"])),
                open_access: if open { html } else { String::new() },
                preprint: Some(false),
                ..ResearchResult::from("springer")
            })
        })
        .collect()
}

// ─── Scopus: Elsevier's abstract and citation index (an institution's key) ───

pub(crate) static SCOPUS: KeyedSource = KeyedSource {
    id: "scopus",
    label: "Scopus",
    request: scopus_request,
    parse: parse_scopus,
};

fn scopus_request(e: &Endpoints, q: &str, cx: &SearchContext<'_>, key: &str) -> Request {
    // Scopus's own query language: quotes and parentheses in the question would end the term early
    let words: String = q
        .chars()
        .filter(|c| !matches!(c, '"' | '(' | ')'))
        .collect();
    let mut term = format!("TITLE-ABS-KEY({words})");
    if let Some(y) = cx.year_from {
        let _ = write!(term, " AND PUBYEAR > {}", y - 1);
    }
    if let Some(y) = cx.year_to {
        let _ = write!(term, " AND PUBYEAR < {}", y + 1);
    }
    let count = per();
    let url = format!(
        "{}/search/scopus?{}",
        e.scopus,
        query(&[("query", term.as_str()), ("count", count.as_str())])
    );
    (url, vec![("X-ELS-APIKey", key.to_owned())])
}

pub fn parse_scopus(data: &Value) -> Vec<ResearchResult> {
    arr(data, "/search-results/entry")
        // an empty search answers with one entry holding only an error
        .filter(|e| e.get("error").is_none())
        .map(|e| {
            let link = arr(e, "/link")
                .find(|l| s(l, "/@ref") == "scopus")
                .map(|l| s(l, "/@href"))
                .unwrap_or_default();
            let open = matches!(e.get("openaccessFlag"), Some(Value::Bool(true)))
                || s(e, "/openaccess") == "1";
            let doi_id = doi(&s(e, "/prism:doi"));
            tidy(ResearchResult {
                title: plain(&s(e, "/dc:title")),
                // the search lists the first author only
                authors: vec![s(e, "/dc:creator")],
                year: year4(&s(e, "/prism:coverDate")),
                venue: s(e, "/prism:publicationName"),
                url: link,
                citations: s(e, "/citedby-count").parse().ok(),
                open_access: if open && !doi_id.is_empty() {
                    format!("https://doi.org/{doi_id}")
                } else {
                    String::new()
                },
                preprint: Some(false),
                doi: doi_id,
                ..ResearchResult::from("scopus")
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
