//! The agent's paper search and BibTeX against a local stand-in for OpenAlex, Semantic Scholar, arXiv and
//! doi.org (2.8's `researchTools.js` tests). No network.

#![allow(clippy::pedantic)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use serde_json::{Value, json};
use spectrum_references::{
    Endpoints, Http, MatchLevel, RefError, Resolver, fetch_bibtex, literature_search,
};
use support::{Server, fixture, json as reply, text};

fn resolver(server: &Server) -> Resolver {
    Resolver::new(Http::new(Endpoints::local(&server.base)))
}

fn work(title: &str, author: &str, year: u32, doi: &str, kind: &str) -> Value {
    json!({
        "id": format!("https://openalex.org/W{year}"),
        "doi": format!("https://doi.org/{doi}"),
        "display_name": title,
        "publication_year": year,
        "type": kind,
        "authorships": [{ "author": { "display_name": author } }],
        "primary_location": { "raw_source_name": "Advances in Neural Information Processing Systems" },
        "abstract_inverted_index": { "Transformers": [0], "attend.": [1] },
    })
}

fn works(list: Vec<Value>) -> String {
    json!({ "results": list }).to_string()
}

#[tokio::test]
async fn literature_search_tries_openalex_then_semantic_scholar_then_arxiv() {
    let server = Server::start(|req| match req.path.as_str() {
        "/openalex/works" => reply(200, &fixture("research/openalex.json")),
        _ => text(404, "text/plain", "not found"),
    })
    .await;
    let papers = literature_search(&resolver(&server), "  attention  ", 3)
        .await
        .unwrap();
    assert_eq!(server.hits("/openalex/works")[0].q("search"), "attention");
    assert_eq!(server.hits("/openalex/works")[0].q("per_page"), "3");
    assert_eq!(papers.len(), 2);
    let a = &papers[0];
    assert_eq!(
        (
            a.title.as_str(),
            a.year.as_str(),
            a.doi.as_str(),
            a.source.as_str()
        ),
        (
            "Attention Is All You Need",
            "2017",
            "10.5555/attn",
            "openalex"
        )
    );
    assert_eq!(a.authors, ["Ashish Vaswani"]);
    let said = serde_json::to_value(a).unwrap();
    assert!(said.get("summary").is_some() && said.get("bibtex").is_none());

    // at most 10 asked for
    literature_search(&resolver(&server), "attention", 50)
        .await
        .unwrap();
    assert_eq!(server.hits("/openalex/works")[1].q("per_page"), "10");

    // OpenAlex down and Semantic Scholar busy: arXiv
    let server = Server::start(|req| match req.path.as_str() {
        "/openalex/works" => text(500, "text/plain", "down"),
        "/s2/graph/v1/paper/search" => reply(429, r#"{"message":"Too Many Requests"}"#),
        "/arxiv/api/query" => text(200, "application/atom+xml", &fixture("research/arxiv.xml")),
        _ => text(404, "text/plain", "not found"),
    })
    .await;
    let papers = literature_search(&resolver(&server), "attention", 5)
        .await
        .unwrap();
    assert_eq!(server.hits("/s2/graph/v1/paper/search").len(), 1);
    assert_eq!(papers[0].source, "arxiv");
    assert_eq!(papers[0].arxiv, "1706.03762");
    assert_eq!(papers[0].url, "https://arxiv.org/abs/1706.03762");
    assert!(papers.iter().all(|p| p.summary.chars().count() <= 400));

    // OpenAlex empty: Semantic Scholar
    let server = Server::start(|req| match req.path.as_str() {
        "/openalex/works" => reply(200, r#"{"results":[]}"#),
        "/s2/graph/v1/paper/search" => reply(200, r#"{"data":[{"title":"Attention is all you need","url":"https://www.semanticscholar.org/paper/1","year":2017,"venue":"NeurIPS","authors":[{"name":"Ashish Vaswani"}],"externalIds":{"ArXiv":"1706.03762"},"abstract":"Recurrent networks."}]}"#),
        _ => text(404, "text/plain", "not found"),
    })
    .await;
    let papers = literature_search(&resolver(&server), "attention", 5)
        .await
        .unwrap();
    assert_eq!(
        (papers[0].source.as_str(), papers[0].arxiv.as_str()),
        ("semanticscholar", "1706.03762")
    );

    assert!(matches!(
        literature_search(&resolver(&server), " ", 5).await,
        Err(RefError::Invalid(_))
    ));
}

#[tokio::test]
async fn fetch_bibtex_matches_a_title_by_code_and_never_gives_a_weak_one() {
    let server = Server::start(|req| match (req.path.as_str(), req.q("search")) {
        ("/openalex/works", "Attention is all you need") => reply(
            200,
            &works(vec![
                work("Attention Is All You Need", "Ashish Vaswani", 2017, "10.5555/attn", "article"),
                work("Attention Is All You Need", "Jane Smith", 2025, "10.5555/chapter", "book-chapter"),
            ]),
        ),
        ("/openalex/works", _) => reply(
            200,
            &works(vec![work("Graph networks for molecules", "Ada Lovelace", 2020, "10.5555/gnn", "article")]),
        ),
        ("/doi/10.5555/attn", _) => reply(
            200,
            r#"{"type":"article-journal","title":"Attention Is All You Need","author":[{"family":"Vaswani","given":"Ashish"}],"issued":{"date-parts":[[2017]]},"container-title":"NeurIPS","DOI":"10.5555/attn"}"#,
        ),
        _ => text(404, "text/plain", "not found"),
    })
    .await;
    let r = resolver(&server);

    // a DOI is the work itself
    let doi = fetch_bibtex(&r, "https://doi.org/10.5555/attn", "", "")
        .await
        .unwrap();
    assert_eq!(doi.level, MatchLevel::Exact);
    assert!(doi.bibtex.contains("Vaswani2017"), "{}", doi.bibtex);
    assert_eq!(doi.found.doi, "10.5555/attn");
    assert!(doi.note.is_none());

    // a title, with its author and year: exact, and the key never clashes with the .bib's
    let exact = fetch_bibtex(&r, "Attention is all you need", "Ashish Vaswani", "2017")
        .await
        .unwrap();
    assert_eq!(exact.level, MatchLevel::Exact);
    assert!(
        exact.bibtex.contains("{Vaswani2017Attention,"),
        "{}",
        exact.bibtex
    );
    assert_eq!(exact.found.authors, ["Ashish Vaswani"]);
    assert!(exact.note.is_none());
    let said = serde_json::to_value(&exact).unwrap();
    assert_eq!(said["match"], "exact");

    // a year apart: close, and said so
    let close = fetch_bibtex(&r, "Attention is all you need", "Vaswani", "2018")
        .await
        .unwrap();
    assert_eq!(close.level, MatchLevel::Close);
    assert!(close.note.unwrap().contains("differs a little"));

    // the title alone: the others with that title are named
    let alone = fetch_bibtex(&r, "Attention is all you need", "", "")
        .await
        .unwrap();
    assert_eq!(alone.found.year, "2017");
    let note = alone.note.unwrap();
    assert!(
        note.contains("2 works have this title; this one is Ashish Vaswani, 2017. The others: Jane Smith, 2025."),
        "{note}"
    );

    // another first author: refused, the nearest listed
    let Err(RefError::NotFound(why)) =
        fetch_bibtex(&r, "Attention is all you need", "Hinton", "").await
    else {
        panic!("a different author is refused");
    };
    assert!(why.starts_with("No work was found whose title, first author match"));
    assert!(why.contains("1. Attention Is All You Need (Ashish Vaswani, 2017, doi 10.5555/attn)"));
    assert!(why.ends_with("Never cite a work you cannot find."));

    // a made-up title
    let Err(RefError::NotFound(why)) =
        fetch_bibtex(&r, "Quantum widgets for everyone", "", "2021").await
    else {
        panic!("a weak match is refused");
    };
    assert!(why.contains("title and year match “Quantum widgets for everyone”"));
    assert!(why.contains("Graph networks for molecules"));

    assert!(matches!(
        fetch_bibtex(&r, "  ", "", "").await,
        Err(RefError::Invalid(_))
    ));
}
