//! Research against recorded answers from every source on a local server: one search across them all, merged,
//! marked against the .bib, logged per source, filtered, saved and changed (2.8's research.test.js). No network.

#![allow(clippy::pedantic)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::collections::BTreeMap;

use spectrum_references::research::{
    ResearchKeys, ResearchQuery, Services, SessionChange, add_results, delete_session, get_session,
    list_sessions, search_research, update_session,
};
use spectrum_references::{Connection, Endpoints, Http, Resolver, SearchConfig, Status};
use support::{Server, fixture, json, text};

async fn mock(s2_busy: bool) -> Server {
    Server::start(move |req| match req.path.as_str() {
        "/openalex/works" => json(200, &fixture("research/openalex.json")),
        "/s2/graph/v1/paper/search" if s2_busy => json(429, r#"{"message":"Too Many Requests"}"#),
        "/s2/graph/v1/paper/search" => json(200, r#"{"data":[{"title":"Attention is all you need","url":"https://www.semanticscholar.org/paper/1","year":2017,"venue":"Neural Information Processing Systems","authors":[{"name":"Ashish Vaswani"},{"name":"Noam Shazeer"}],"externalIds":{"ArXiv":"1706.03762","DOI":"10.5555/attn"},"abstract":"The dominant sequence transduction models are based on complex recurrent networks.","citationCount":1000,"publicationTypes":["Conference"]}]}"#),
        "/arxiv/api/query" => text(200, "application/atom+xml", &fixture("research/arxiv.xml")),
        "/crossref/works" => json(200, &fixture("research/crossref.json")),
        "/pubmed/esearch.fcgi" => json(200, r#"{"esearchresult":{"idlist":["42"]}}"#),
        "/pubmed/efetch.fcgi" => text(200, "text/xml", &fixture("research/pubmed.xml")),
        "/brave/res/v1/web/search" => json(200, r#"{"web":{"results":[{"title":"Attention (machine learning) explained","url":"https://example.com/attention","description":"A blog post"}]}}"#),
        "/dblp/search/publ/api" => json(200, &fixture("research/dblp.json")),
        "/europepmc/search" => json(200, &fixture("research/europepmc.json")),
        "/inspire/api/literature" => json(200, &fixture("research/inspire.json")),
        _ => text(404, "text/plain", "not found"),
    })
    .await
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".spectrum")).unwrap();
    std::fs::write(
        dir.path().join(".spectrum/project.json"),
        r#"{"id":"research-1","name":"Search"}"#,
    )
    .unwrap();
    std::fs::write(dir.path().join("main.tex"), "\\documentclass{article}\n\\begin{document}\n\\bibliography{references}\n\\end{document}\n").unwrap();
    std::fs::write(
        dir.path().join("references.bib"),
        "@article{Hopper2024,\n  title = {A preprint on attention},\n  author = {Hopper, Grace},\n  year = {2024}\n}\n@book{Knuth1984,\n  title = {Literate programming with attention},\n  author = {Knuth, Donald E.},\n  year = {1984},\n  abstract = {Attention to {programs}.}\n}\n",
    )
    .unwrap();
    dir
}

fn keys() -> ResearchKeys {
    ResearchKeys {
        openalex_key: "oa-secret-key".into(),
        openalex_email: "me@example.com".into(),
        semantic_scholar_key: String::new(),
        ncbi_key: "ncbi-secret-key".into(),
        ..ResearchKeys::default()
    }
}

fn sources(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn one_search_runs_every_source_merges_marks_and_logs() {
    let server = mock(true).await;
    let resolver = Resolver::new(Http::new(Endpoints::local(&server.base)));
    let web = SearchConfig {
        provider: "brave".into(),
        connections: vec![Connection {
            provider: "brave".into(),
            api_key: "brave-secret-key".into(),
            engine: String::new(),
        }],
        ..SearchConfig::default()
    };
    let services = Services {
        resolver: &resolver,
        search: Some(&web),
        zotero: None,
        model: None,
    };
    let dir = project();
    let query = ResearchQuery {
        question: "attention".into(),
        sources: sources(&[
            "openalex",
            "semanticscholar",
            "arxiv",
            "crossref",
            "pubmed",
            "web",
            "bib",
        ]),
        preprints: true,
        ..ResearchQuery::default()
    };
    let session = search_research(dir.path(), &query, &keys(), services)
        .await
        .unwrap();

    let openalex = &server.hits("/openalex/works")[0];
    assert_eq!(
        (openalex.q("api_key"), openalex.q("mailto")),
        ("oa-secret-key", "me@example.com")
    );
    assert_eq!(
        server.hits("/pubmed/esearch.fcgi")[0].q("api_key"),
        "ncbi-secret-key"
    );
    assert_eq!(server.hits("/pubmed/esearch.fcgi")[0].q("tool"), "Spectrum");
    assert!(
        server.hits("/arxiv/api/query")[0]
            .target
            .contains("search_query=all:attention&")
    );

    let run = &session.runs[0];
    assert_eq!(run.queries, ["attention"]);
    let counts: BTreeMap<&str, usize> = run
        .per_source
        .iter()
        .map(|(k, v)| (k.as_str(), v.count))
        .collect();
    assert_eq!(
        counts,
        BTreeMap::from([
            ("arxiv", 2),
            ("bib", 2),
            ("crossref", 2),
            ("openalex", 2),
            ("pubmed", 1),
            ("semanticscholar", 0),
            ("web", 1)
        ])
    );
    assert!(
        run.per_source["semanticscholar"]
            .error
            .as_deref()
            .unwrap()
            .contains("limiting requests")
    );
    assert!(
        !serde_json::to_string(&session)
            .unwrap()
            .contains("secret-key")
    );

    let attention: Vec<_> = session
        .results
        .iter()
        .filter(|r| r.title.eq_ignore_ascii_case("attention is all you need"))
        .collect();
    assert_eq!(attention.len(), 1);
    let a = attention[0];
    assert_eq!(a.sources, ["openalex", "arxiv", "crossref"]);
    assert_eq!(
        (a.doi.as_str(), a.arxiv.as_str(), a.citations, a.preprint),
        ("10.5555/attn", "1706.03762", Some(950), Some(false))
    );
    assert_eq!(
        a.abstract_text,
        "The dominant sequence transduction models."
    );
    let preprint = session
        .results
        .iter()
        .find(|r| r.title == "A preprint on attention")
        .unwrap();
    assert_eq!(
        (preprint.in_bib.as_str(), preprint.preprint),
        ("Hopper2024", Some(true))
    );
    assert_eq!(preprint.sources, ["arxiv", "bib"]);
    assert_eq!(
        session
            .results
            .iter()
            .find(|r| r.title == "Literate programming with attention")
            .unwrap()
            .in_bib,
        "Knuth1984"
    );
    assert_eq!(
        session
            .results
            .iter()
            .find(|r| r.doi == "10.5555/sorting")
            .unwrap()
            .abstract_text,
        "Sorting fast."
    );
    assert_eq!(
        session
            .results
            .iter()
            .find(|r| r.sources.contains(&"web".to_owned()))
            .unwrap()
            .url,
        "https://example.com/attention"
    );
    let ids: std::collections::HashSet<&str> =
        session.results.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids.len(), session.results.len());

    // saved in the project, in 2.8's place and shape, and listed
    let saved: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            dir.path()
                .join(format!(".spectrum/research/{}.json", session.id)),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        saved["results"].as_array().unwrap().len(),
        session.results.len()
    );
    assert_eq!(saved["runs"][0]["perSource"]["openalex"]["count"], 2);
    let list = list_sessions(dir.path());
    assert_eq!(
        (
            list[0].id.as_str(),
            list[0].question.as_str(),
            list[0].count,
            list[0].kept
        ),
        (session.id.as_str(), "attention", session.results.len(), 0)
    );

    // a change merges field by field, and a search again keeps it
    let id = a.id.clone();
    let change = SessionChange {
        question: None,
        results: vec![(
            id.clone(),
            BTreeMap::from([
                ("decision".to_owned(), Some("keep".to_owned())),
                ("reason".to_owned(), Some("Key paper".to_owned())),
            ]),
        )],
    };
    update_session(dir.path(), &session.id, &change)
        .await
        .unwrap();
    let again = ResearchQuery {
        session_id: Some(session.id.clone()),
        ..query.clone()
    };
    let after = search_research(dir.path(), &again, &keys(), services)
        .await
        .unwrap();
    let kept = after.results.iter().find(|r| r.id == id).unwrap();
    assert_eq!(
        (
            kept.decision.as_str(),
            kept.reason.as_str(),
            after.runs.len()
        ),
        ("keep", "Key paper", 2)
    );
    let bad = SessionChange {
        question: None,
        results: vec![(
            id.clone(),
            BTreeMap::from([("decision".to_owned(), Some("maybe".to_owned()))]),
        )],
    };
    assert!(update_session(dir.path(), &session.id, &bad).await.is_err());

    // Add kept to .bib through the resolver: no registry here knows the DOI, and it says so
    let (added, _, _) = add_results(dir.path(), &session.id, None, "", services)
        .await
        .unwrap();
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].status, Status::NotFound);

    assert_eq!(
        get_session(dir.path(), &session.id).unwrap().question,
        "attention"
    );
    delete_session(dir.path(), &session.id).unwrap();
    assert!(get_session(dir.path(), &session.id).is_err());
    assert!(get_session(dir.path(), "../escape").is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn filters_reach_the_sources_and_the_new_ones_answer() {
    let server = mock(false).await;
    let resolver = Resolver::new(Http::new(Endpoints::local(&server.base)));
    let services = Services {
        resolver: &resolver,
        search: None,
        zotero: None,
        model: None,
    };
    let dir = project();
    let query = ResearchQuery {
        question: "attention in transformers".into(),
        sources: sources(&["openalex", "semanticscholar", "arxiv", "crossref", "pubmed"]),
        year_from: Some(2017),
        year_to: Some(2020),
        preprints: false,
        ..ResearchQuery::default()
    };
    let session = search_research(dir.path(), &query, &ResearchKeys::default(), services)
        .await
        .unwrap();
    let filter = server.hits("/openalex/works")[0].q("filter").to_owned();
    assert!(
        filter.contains("from_publication_date:2017-01-01,to_publication_date:2020-12-31")
            && !filter.contains("preprint"),
        "{filter}"
    );
    assert_eq!(server.hits("/s2/")[0].q("year"), "2017-2020");
    assert!(server.hits("/arxiv/")[0].target.contains("search_query=all:attention+AND+all:transformers+AND+submittedDate:%5B201701010000+TO+202012312359%5D&"));
    assert!(
        server.hits("/crossref/works")[0]
            .q("filter")
            .contains("from-pub-date:2017,until-pub-date:2020")
    );
    let es = &server.hits("/pubmed/esearch.fcgi")[0];
    assert_eq!(
        (es.q("mindate"), es.q("maxdate"), es.q("datetype")),
        ("2017", "2020", "pdat")
    );
    assert_eq!(
        session.runs[0].filters,
        Some(serde_json::json!({ "yearFrom": 2017, "yearTo": 2020, "preprints": false }))
    );
    assert!(
        !session
            .results
            .iter()
            .any(|r| r.title == "A preprint on attention")
    );
    assert!(!session.results.iter().any(|r| r.year == "2021"));

    // DBLP, Europe PMC and INSPIRE-HEP run beside the others
    let more = ResearchQuery {
        question: "attention".into(),
        sources: sources(&["dblp", "europepmc", "inspire", "nonesuch"]),
        preprints: true,
        ..ResearchQuery::default()
    };
    let s = search_research(dir.path(), &more, &ResearchKeys::default(), services)
        .await
        .unwrap();
    let run = &s.runs[0];
    assert_eq!(
        (
            run.per_source["dblp"].count,
            run.per_source["europepmc"].count,
            run.per_source["inspire"].count
        ),
        (2, 2, 2)
    );
    assert!(run.per_source["nonesuch"].error.is_some());
    let vaswani: Vec<_> = s
        .results
        .iter()
        .filter(|r| r.sources.contains(&"dblp".to_owned()))
        .collect();
    assert_eq!(
        vaswani.len(),
        1,
        "DBLP's paper and its CoRR copy are one work"
    );
}

/// The five key sources against their recorded answers: off without a key, the key where each service wants it,
/// never in the session's log.
#[tokio::test(flavor = "multi_thread")]
async fn key_sources_send_their_keys_and_stay_off_without_one() {
    use spectrum_references::research::sources::{all_sources, available};
    let server = Server::start(|req| match req.path.as_str() {
        "/ads/search/query" => json(200, &fixture("research/ads.json")),
        "/core/search/works" => json(200, &fixture("research/core.json")),
        "/ieee/search/articles" => json(200, &fixture("research/ieee.json")),
        "/springer/meta/v2/json" => json(200, &fixture("research/springer.json")),
        "/scopus/search/scopus" => json(
            401,
            r#"{"service-error":{"status":{"statusCode":"AUTHENTICATION_ERROR","statusText":"Invalid API Key scopus-secret-key"}}}"#,
        ),
        _ => text(404, "text/plain", "not found"),
    })
    .await;
    let resolver = Resolver::new(Http::new(Endpoints::local(&server.base)));
    let services = Services {
        resolver: &resolver,
        search: None,
        zotero: None,
        model: None,
    };
    let dir = project();
    let all = sources(&["ads", "core", "ieee", "springer", "scopus"]);
    let query = ResearchQuery {
        question: "cmos".into(),
        sources: all.clone(),
        year_from: Some(2015),
        preprints: true,
        ..ResearchQuery::default()
    };

    // no keys: nothing is asked, and each says what it needs
    let none = ResearchKeys::default();
    let s = search_research(dir.path(), &query, &none, services)
        .await
        .unwrap();
    assert!(server.requests.lock().is_empty());
    assert!(
        s.runs[0].per_source["ieee"]
            .error
            .as_deref()
            .unwrap()
            .contains("IEEE Xplore needs your API key")
    );
    let off: Vec<&str> = all_sources()
        .iter()
        .filter(|s| !available(**s, &none))
        .map(|s| s.id())
        .collect();
    assert_eq!(off, ["ads", "core", "ieee", "springer", "scopus"]);

    let mut keys = ResearchKeys::default();
    for id in &all {
        keys.source_keys
            .insert(id.clone(), format!("{id}-secret-key"));
    }
    let s = search_research(dir.path(), &query, &keys, services)
        .await
        .unwrap();
    let ads = &server.hits("/ads/")[0];
    assert_eq!(ads.headers["authorization"], "Bearer ads-secret-key");
    assert!(ads.q("q").contains("year:2015-3000"));
    let core = &server.hits("/core/")[0];
    assert_eq!(core.headers["authorization"], "Bearer core-secret-key");
    assert!(core.q("q").contains("yearPublished>=2015"));
    let ieee = &server.hits("/ieee/")[0];
    assert_eq!(
        (ieee.q("apikey"), ieee.q("start_year")),
        ("ieee-secret-key", "2015")
    );
    assert_eq!(
        server.hits("/springer/")[0].q("api_key"),
        "springer-secret-key"
    );
    let scopus = &server.hits("/scopus/")[0];
    assert_eq!(scopus.headers["x-els-apikey"], "scopus-secret-key");
    assert_eq!(scopus.q("query"), "TITLE-ABS-KEY(cmos) AND PUBYEAR > 2014");

    let run = &s.runs[0];
    assert_eq!(
        run.per_source["ads"].count, 1,
        "the 1996 paper is before 2015"
    );
    assert_eq!(run.per_source["core"].count, 2);
    assert_eq!(run.per_source["ieee"].count, 2);
    assert_eq!(run.per_source["springer"].count, 2);
    let refused = run.per_source["scopus"].error.as_deref().unwrap();
    assert!(!refused.contains("scopus-secret-key"), "{refused}");
    let saved = std::fs::read_to_string(
        dir.path()
            .join(".spectrum/research")
            .join(format!("{}.json", s.id)),
    )
    .unwrap();
    assert!(!saved.contains("secret-key"));
}

fn runs_on_another_thread<T: Send>(_: &T) {}

/// The app runs lookups on its Tokio runtime from the UI thread, so their futures must be Send (a RefCell held
/// across an await in `reference_records` once made them not).
#[test]
fn lookups_are_send() {
    let resolver = Resolver::new(Http::default());
    let root = std::path::Path::new(".");
    runs_on_another_thread(&spectrum_references::suggest_citations(
        &resolver, None, None, "x", 3,
    ));
    runs_on_another_thread(&spectrum_references::add_reference(
        &resolver, root, "10.1/x", "", true,
    ));
    runs_on_another_thread(&spectrum_references::resolve_references(
        &resolver, root, "x", "", None, true,
    ));
}

/// Find citations for selection without a model: the passage's own words searched on OpenAlex, unranked.
#[tokio::test(flavor = "multi_thread")]
async fn citations_for_a_passage_without_a_model() {
    let server = mock(false).await;
    let resolver = Resolver::new(Http::new(Endpoints::local(&server.base)));
    let out = spectrum_references::suggest_citations(
        &resolver,
        None,
        None,
        "Self-\\emph{attention} replaces recurrence \\cite{x} in sequence models.",
        3,
    )
    .await
    .unwrap();
    assert_eq!(out.queries.len(), 1);
    assert!(
        out.queries[0].starts_with("Self-attention replaces recurrence"),
        "{:?}",
        out.queries
    );
    assert!(!out.papers.is_empty() && out.papers.len() <= 3);
    assert!(out.papers.iter().all(|p| p.reason.is_empty()));
    assert!(out.note.is_none());
    assert!(!server.hits("/openalex/works").is_empty());
    assert!(
        spectrum_references::suggest_citations(&resolver, None, None, "  ", 3)
            .await
            .is_err()
    );
}

/// RS7: Open note writes research/notes/<stem>.md once; Get PDF takes arXiv's copy into research/papers/, a
/// landing page instead of a PDF is refused, and a second Get PDF names the copy already there.
#[tokio::test(flavor = "multi_thread")]
async fn notes_and_pdfs_are_kept_once_per_result() {
    use spectrum_references::research::{fetch_pdf, open_note};
    let server = Server::start(|req| match req.path.as_str() {
        "/arxiv/pdf/1706.03762" => text(200, "application/pdf", "%PDF-1.4 fake"),
        "/arxiv/pdf/2000.00001" => text(200, "text/html", "<html>landing</html>"),
        _ => text(404, "text/plain", "not found"),
    })
    .await;
    let http = Http::new(Endpoints::local(&server.base));
    let dir = project();
    let root = dir.path();
    std::fs::create_dir_all(root.join(".spectrum/research")).unwrap();
    std::fs::write(
        root.join(".spectrum/research/s1.json"),
        r#"{"id":"s1","question":"attention","sources":["arxiv"],"runs":[],"results":[
            {"id":"a","title":"Attention is all you need","authors":["Ashish Vaswani"],"year":"2017","arxiv":"1706.03762","sources":["arxiv"]},
            {"id":"b","title":"Attention again","authors":["Ashish Vaswani"],"year":"2017","arxiv":"2000.00001","sources":["arxiv"]}]}"#,
    )
    .unwrap();
    let note = open_note(root, "s1", "a").await.unwrap();
    assert_eq!(note.path, "research/notes/Vaswani2017Attention.md");
    assert!(!note.existing);
    let again = open_note(root, "s1", "a").await.unwrap();
    assert!(again.existing);
    // the second paper's stem is taken: it gets -2
    let other = open_note(root, "s1", "b").await.unwrap();
    assert_eq!(other.path, "research/notes/Vaswani2017Attention-2.md");

    let pdf = fetch_pdf(&http, root, "s1", "a", "").await.unwrap();
    assert_eq!(pdf.path, "research/papers/Vaswani2017Attention.pdf");
    assert_eq!(
        std::fs::read(root.join(&pdf.path)).unwrap(),
        b"%PDF-1.4 fake"
    );
    assert!(
        fetch_pdf(&http, root, "s1", "a", "")
            .await
            .unwrap()
            .existing
    );
    let refused = fetch_pdf(&http, root, "s1", "b", "").await.unwrap_err();
    assert!(refused.to_string().contains("aren’t PDFs"), "{refused}");
    let s = get_session(root, "s1").unwrap();
    assert_eq!(s.results[0].pdf, "research/papers/Vaswani2017Attention.pdf");
}

/// A session file comes with a shared project. A note or PDF path it keeps that isn't in the result's own
/// folder is not used: nothing is made outside the project, or in it where a note has no business.
#[tokio::test(flavor = "multi_thread")]
async fn a_kept_path_outside_its_own_folder_is_not_used() {
    use spectrum_references::research::open_note;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("project");
    std::fs::create_dir_all(root.join(".spectrum/research")).unwrap();
    std::fs::write(dir.path().join("paper.pdf"), "%PDF-1.4 someone else's").unwrap();
    let absolute = dir.path().join("absolute.md");
    let session = serde_json::json!({ "id": "s1", "question": "attention", "sources": ["arxiv"], "runs": [], "results": [
        { "id": "a", "title": "Attention is all you need", "authors": ["Ashish Vaswani"], "year": "2017", "note": "../outside.md", "pdf": "../paper.pdf" },
        { "id": "b", "title": "Bert", "authors": ["Jacob Devlin"], "year": "2019", "note": absolute },
        { "id": "c", "title": "Curl", "authors": ["A Hook"], "year": "2020", "note": ".git/hooks/pre-commit" },
        { "id": "d", "title": "Dropout", "authors": ["Nitish Srivastava"], "year": "2014", "note": "research/notes/../../../outside.md" },
        { "id": "e", "title": "Elmo", "authors": ["Matthew Peters"], "year": "2018", "note": "research/notes/mine.md", "pdf": "research/papers/mine.pdf" },
    ]});
    std::fs::write(root.join(".spectrum/research/s1.json"), session.to_string()).unwrap();
    for rid in ["a", "b", "c", "d"] {
        let note = open_note(&root, "s1", rid).await.unwrap();
        assert!(
            note.path.starts_with("research/notes/") && !note.path.contains(".."),
            "{rid}: {}",
            note.path
        );
        assert!(root.join(&note.path).is_file(), "{rid}");
    }
    assert!(!dir.path().join("outside.md").exists());
    assert!(!absolute.exists());
    assert!(!root.join(".git").exists());
    let s = get_session(&root, "s1").unwrap();
    assert_eq!(
        s.results[0].pdf, "",
        "a PDF outside the project is not the paper's"
    );
    // a path in its own folder is kept as it is
    assert_eq!(
        open_note(&root, "s1", "e").await.unwrap().path,
        "research/notes/mine.md"
    );
    assert_eq!(
        get_session(&root, "s1").unwrap().results[4].pdf,
        "research/papers/mine.pdf"
    );
}

/// references-23: a source that isn't told the years gave its ten best, and all of them could be too old.
#[tokio::test(flavor = "multi_thread")]
async fn the_years_reach_every_source() {
    // DOAJ, DBLP and ERIC take no years, so more is asked for: the old ones come first here
    let server = Server::start(|req| {
        let year = |i: usize| if i < 20 { 1990 } else { 2018 };
        let rows = |n: &str| 0..n.parse::<usize>().unwrap().min(40);
        let body = match req.path.as_str() {
            "/dblp/search/publ/api" => serde_json::json!({ "result": { "hits": { "hit": rows(req.q("h")).map(|i| serde_json::json!({ "info": { "title": format!("Dblp {i}"), "year": year(i).to_string() } })).collect::<Vec<_>>() } } }),
            "/eric/" => serde_json::json!({ "response": { "docs": rows(req.q("rows")).map(|i| serde_json::json!({ "id": i.to_string(), "title": format!("Eric {i}"), "publicationdateyear": year(i) })).collect::<Vec<_>>() } }),
            p if p.starts_with("/doaj/") => serde_json::json!({ "results": rows(req.q("pageSize")).map(|i| serde_json::json!({ "bibjson": { "title": format!("Doaj {i}"), "year": year(i).to_string() } })).collect::<Vec<_>>() }),
            _ => serde_json::json!({}),
        };
        json(200, &body.to_string())
    })
    .await;
    let resolver = Resolver::new(Http::new(Endpoints::local(&server.base)));
    let services = Services {
        resolver: &resolver,
        search: None,
        zotero: None,
        model: None,
    };
    let dir = project();
    let query = ResearchQuery {
        question: "attention".into(),
        sources: sources(&[
            "dblp",
            "eric",
            "doaj",
            "inspire",
            "hal",
            "datacite",
            "openlibrary",
        ]),
        year_from: Some(2017),
        year_to: Some(2020),
        preprints: true,
        ..ResearchQuery::default()
    };
    let session = search_research(dir.path(), &query, &ResearchKeys::default(), services)
        .await
        .unwrap();
    for id in ["dblp", "eric", "doaj"] {
        assert_eq!(session.runs[0].per_source[id].count, 10, "{id}");
    }
    assert_eq!(
        server.hits("/inspire/")[0].q("q"),
        "(attention) and date 2017->2020"
    );
    assert_eq!(
        server.hits("/hal/")[0].q("fq"),
        "producedDateY_i:[2017 TO 2020]"
    );
    assert_eq!(
        server.hits("/datacite/")[0].q("query"),
        "(attention) AND publicationYear:[2017 TO 2020]"
    );
    assert_eq!(
        server.hits("/openlibrary/")[0].q("q"),
        "attention first_publish_year:[2017 TO 2020]"
    );
}

/// references-20: the model is the default search connection, and without a key it can't search.
#[tokio::test(flavor = "multi_thread")]
async fn citations_are_found_when_the_search_connections_cant() {
    let server = mock(false).await;
    let resolver = Resolver::new(Http::new(Endpoints::local(&server.base)));
    let connection = |provider: &str| Connection {
        provider: provider.into(),
        ..Connection::default()
    };
    let suggest = async |connections: Vec<Connection>| {
        let config = SearchConfig {
            provider: "llm".into(),
            connections,
            ..SearchConfig::default()
        };
        spectrum_references::suggest_citations(&resolver, Some(&config), None, "attention", 3)
            .await
            .unwrap()
    };
    let out = suggest(vec![connection("llm")]).await;
    assert!(!out.papers.is_empty());
    assert_eq!(out.note, None);
    // a connection the user added that fails is said
    let out = suggest(vec![connection("llm"), connection("exa")]).await;
    assert!(!out.papers.is_empty());
    assert!(out.note.unwrap().contains("Exa needs an API key"));
    // nothing but OpenAlex was asked
    assert!(
        server
            .requests
            .lock()
            .iter()
            .all(|r| r.path == "/openalex/works")
    );
}
