//! The reference tools an agent calls (2.8's `mcp/tools.js` and `researchTools.js`): the bibliography of a
//! document listed and searched, scholarly search without API keys, and BibTeX for a DOI, an arXiv id or a
//! title, the title matched by code so a work the model made up never comes back as a real entry. Spectrum's
//! tools server for local agents and the in-app agent both answer with these.

use std::path::Path;

use serde::Serialize;
use sha1::{Digest, Sha1};
use spectrum_ai::agent::main_file;
use spectrum_ai::workspace::{agent_hidden, safe_join};

use crate::arxiv::{id_of_url, search_arxiv};
use crate::csl::{
    ArxivRef, Record, base_key, parse_name, same_author, summary_of, surname, to_bibtex,
};
use crate::detect::{ItemKind, detect_input};
use crate::entry::Style;
use crate::error::RefError;
use crate::research::sources::{ScholarHit, from_record, search_openalex, search_semantic_scholar};
use crate::resolve::Resolver;
use crate::review::{Level, compare, verify_entries};

fn empty(s: &str) -> bool {
    s.is_empty()
}

/// One `.bib` entry as an agent reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct BibBrief {
    pub key: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "empty")]
    pub title: String,
    #[serde(skip_serializing_if = "empty")]
    pub author: String,
    /// `year`, else `date`.
    #[serde(skip_serializing_if = "empty")]
    pub year: String,
    #[serde(skip_serializing_if = "empty")]
    pub doi: String,
    /// The `.bib` file, a project path.
    pub file: String,
}

/// Every entry of a document's bibliography (2.8's `listBibEntries`): `file` names the document by its main
/// file, else `main` (the project's main file) or the document found. The `.bib` files it loads, else every
/// `.bib`. Blocking.
pub fn bib_entries(
    root: &Path,
    file: Option<&str>,
    main: Option<&str>,
) -> Result<Vec<BibBrief>, RefError> {
    let file = file.map(str::trim).filter(|f| !f.is_empty());
    if let Some(f) = file
        && (agent_hidden(f) || !safe_join(root, f).is_ok_and(|p| p.is_file()))
    {
        return Err(RefError::NotFound(format!(
            "There is no document {f} in the project."
        )));
    }
    let doc = file
        .map(str::to_owned)
        .or_else(|| main_file(root, main))
        .unwrap_or_default();
    Ok(verify_entries(root, &doc)
        .entries
        .into_iter()
        .map(|(e, file, _)| BibBrief {
            title: e.get("title").to_owned(),
            author: e.get("author").to_owned(),
            year: if e.has("year") {
                e.get("year")
            } else {
                e.get("date")
            }
            .to_owned(),
            doi: e.get("doi").to_owned(),
            key: e.key,
            kind: e.kind,
            file,
        })
        .collect())
}

/// The entries whose key, title, authors, DOI or year hold every word of `query`, in any case.
pub fn search_bib(entries: Vec<BibBrief>, query: &str) -> Result<Vec<BibBrief>, RefError> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Err(RefError::Invalid("Give words to search for.".into()));
    }
    Ok(entries
        .into_iter()
        .filter(|e| {
            let fields = [&e.key, &e.title, &e.author, &e.doi, &e.year].map(|f| f.to_lowercase());
            words.iter().all(|w| fields.iter().any(|f| f.contains(w)))
        })
        .collect())
}

/// A paper as `literature_search` gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LiteraturePaper {
    pub title: String,
    /// The first 8.
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "empty")]
    pub year: String,
    #[serde(skip_serializing_if = "empty")]
    pub venue: String,
    #[serde(skip_serializing_if = "empty")]
    pub doi: String,
    #[serde(skip_serializing_if = "empty")]
    pub arxiv: String,
    #[serde(skip_serializing_if = "empty")]
    pub url: String,
    /// The abstract's first 400 characters.
    pub summary: String,
    /// `openalex`, `semanticscholar` or `arxiv`.
    pub source: String,
}

/// A paper found and the record its BibTeX is made from.
struct Hit {
    paper: LiteraturePaper,
    record: Record,
}

fn cut(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

fn scholar_hit(hit: &ScholarHit, source: &str) -> Hit {
    let r = from_record(hit, source);
    let mut record = hit.rec.clone();
    // an @article or @inproceedings without its journal or proceedings is a broken entry
    if record.container.is_empty()
        && matches!(
            record.kind.as_str(),
            "article-journal" | "paper-conference" | "chapter"
        )
    {
        record.kind = "misc".into();
    }
    let url = if r.url.is_empty() && !r.doi.is_empty() {
        format!("https://doi.org/{}", r.doi)
    } else {
        r.url
    };
    Hit {
        paper: LiteraturePaper {
            title: r.title,
            authors: r.authors.into_iter().take(8).collect(),
            year: r.year,
            venue: r.venue,
            doi: r.doi,
            arxiv: r.arxiv,
            url,
            summary: cut(&r.abstract_text, 400),
            source: source.into(),
        },
        record,
    }
}

/// OpenAlex, then Semantic Scholar, then arXiv when neither gives anything (2.8's `searchPapers`), no key.
async fn papers(resolver: &Resolver, query: &str, limit: usize) -> Result<Vec<Hit>, RefError> {
    let http = &resolver.http;
    if let Ok(found) = search_openalex(http, query, limit, "", "", (None, None), true).await
        && !found.is_empty()
    {
        return Ok(found.iter().map(|h| scholar_hit(h, "openalex")).collect());
    }
    if let Ok(found) = search_semantic_scholar(http, query, limit, "", (None, None)).await
        && !found.is_empty()
    {
        return Ok(found
            .iter()
            .map(|h| scholar_hit(h, "semanticscholar"))
            .collect());
    }
    Ok(search_arxiv(http, query, limit, None, None)
        .await?
        .into_iter()
        .map(|p| {
            let id = id_of_url(&p.url);
            let url = format!("https://arxiv.org/abs/{id}");
            Hit {
                record: Record {
                    kind: "article".into(),
                    title: p.title.clone(),
                    author: p.authors.iter().filter_map(|a| parse_name(a)).collect(),
                    issued: p.year.parse().map(|y| vec![y]).unwrap_or_default(),
                    url: url.clone(),
                    arxiv: Some(ArxivRef {
                        id: id.clone(),
                        primary_class: p.primary_class,
                    }),
                    ..Record::default()
                },
                paper: LiteraturePaper {
                    title: p.title,
                    authors: p.authors.into_iter().take(8).collect(),
                    year: p.year,
                    venue: p.journal_ref,
                    doi: p.doi,
                    arxiv: id,
                    url,
                    summary: cut(&p.abstract_text, 400),
                    source: "arxiv".into(),
                },
            }
        })
        .collect())
}

fn query_of(query: &str) -> Result<String, RefError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(RefError::Invalid("Give a search query.".into()));
    }
    Ok(cut(query, 500))
}

/// Up to `limit` (1 to 10) papers for a query: OpenAlex, then Semantic Scholar, then arXiv.
pub async fn literature_search(
    resolver: &Resolver,
    query: &str,
    limit: usize,
) -> Result<Vec<LiteraturePaper>, RefError> {
    let query = query_of(query)?;
    Ok(papers(resolver, &query, limit.clamp(1, 10))
        .await?
        .into_iter()
        .map(|h| h.paper)
        .collect())
}

/// How well the work found stands for the one asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchLevel {
    Exact,
    Close,
    Weak,
}

/// The work found, as `fetch_bibtex` says it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FoundWork {
    pub title: String,
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "empty")]
    pub year: String,
    #[serde(skip_serializing_if = "empty")]
    pub doi: String,
    #[serde(skip_serializing_if = "empty")]
    pub arxiv: String,
}

/// `fetch_bibtex`'s answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FetchedBibtex {
    pub bibtex: String,
    #[serde(rename = "match")]
    pub level: MatchLevel,
    pub found: FoundWork,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A search result's key, which never sees the project's `.bib`: `AuthorYear` and a title word, or a short hash
/// of the work when there is no author or no Latin word in the title (2.8's `toResult`).
fn result_key(rec: &Record) -> String {
    let word = base_key(&Record {
        title: rec.title.clone(),
        ..Record::default()
    });
    if !rec.author.is_empty() && word != "Ref" {
        return base_key(rec) + &word;
    }
    let basis = [&rec.doi, &rec.url, &rec.title]
        .into_iter()
        .find(|s| !s.is_empty())
        .map_or("", |s| s.as_str());
    let hash = Sha1::digest(basis.as_bytes());
    base_key(rec) + &format!("{:02x}{:02x}", hash[0], hash[1])
}

fn level_of(want: (&str, &str, &str), paper: &LiteraturePaper) -> MatchLevel {
    let first = surname(paper.authors.first().map_or("", String::as_str));
    let c = compare(want, (&paper.title, &first, &paper.year));
    if [Some(c.title), c.author, c.year].contains(&Some(Level::Differs)) {
        MatchLevel::Weak
    } else if c.title == Level::Same && c.year != Some(Level::Near) {
        MatchLevel::Exact
    } else {
        MatchLevel::Close
    }
}

/// "Vaswani, 2017": the first author and the year a paper has.
fn by(p: &LiteraturePaper) -> String {
    [p.authors.first().map_or("", String::as_str), &p.year]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// BibTeX for a DOI, an arXiv id or link, or else a title (2.8's `fetchBibtex`). A DOI or arXiv id is the work
/// itself (`exact`). A title is searched, and each of the first five hits scored against it, with the first
/// author's surname and the year when given: the best is `exact` or `close`, and a `weak` best is refused with
/// the nearest hits listed. A note says when the match is close or other works share the title.
pub async fn fetch_bibtex(
    resolver: &Resolver,
    id: &str,
    author: &str,
    year: &str,
) -> Result<FetchedBibtex, RefError> {
    let id = id.trim();
    if id.is_empty() {
        return Err(RefError::Invalid(
            "Give a DOI, an arXiv id or a title.".into(),
        ));
    }
    let item = detect_input(id);
    if matches!(item.kind, ItemKind::Doi | ItemKind::Arxiv) {
        let record = resolver.record_for(&item).await?;
        let meta = summary_of(&record);
        return Ok(FetchedBibtex {
            bibtex: to_bibtex(&record, &base_key(&record), Style::default()),
            level: MatchLevel::Exact,
            found: FoundWork {
                title: meta.title,
                authors: meta.authors.into_iter().take(8).collect(),
                year: meta.year,
                doi: meta.doi,
                arxiv: String::new(),
            },
            note: None,
        });
    }
    let want_author = surname(author);
    let want_year: String = year
        .as_bytes()
        .windows(4)
        .find(|w| w.iter().all(u8::is_ascii_digit))
        .map(|w| String::from_utf8_lossy(w).into_owned())
        .unwrap_or_default();
    let want = (id, want_author.as_str(), want_year.as_str());
    let mut scored: Vec<(Hit, MatchLevel)> = papers(resolver, &query_of(id)?, 5)
        .await?
        .into_iter()
        .map(|h| {
            let level = level_of(want, &h.paper);
            (h, level)
        })
        .collect();
    scored.sort_by_key(|(_, level)| *level);
    let Some((best, level)) = scored.first().filter(|(_, l)| *l != MatchLevel::Weak) else {
        let near: Vec<String> = scored
            .iter()
            .enumerate()
            .map(|(i, (h, _))| {
                let p = &h.paper;
                let at = if !p.doi.is_empty() {
                    format!(", doi {}", p.doi)
                } else if !p.arxiv.is_empty() {
                    format!(", arXiv {}", p.arxiv)
                } else {
                    String::new()
                };
                format!("{}. {} ({}{at})", i + 1, p.title, by(p))
            })
            .collect();
        let near = if near.is_empty() {
            String::new()
        } else {
            format!(
                " The nearest:\n{}\nIf one of these is the work, ask again with its DOI or arXiv id.",
                near.join("\n")
            )
        };
        return Err(RefError::NotFound(format!(
            "No work was found whose title{}{} match “{}”, so no BibTeX is given.{near} Never cite a work you cannot find.",
            if want_author.is_empty() {
                ""
            } else {
                ", first author"
            },
            if want_year.is_empty() {
                ""
            } else {
                " and year"
            },
            cut(id, 200)
        )));
    };
    // "Attention Is All You Need" is a 2017 paper and a 2025 book chapter: without an author and a year, say
    // there are others
    let first = |p: &LiteraturePaper| surname(p.authors.first().map_or("", String::as_str));
    let others: Vec<String> = scored[1..]
        .iter()
        .filter(|(h, l)| {
            l == level && same_author(&first(&h.paper), &first(&best.paper)) != Some(true)
        })
        .map(|(h, _)| by(&h.paper))
        .collect();
    let mut notes = Vec::new();
    if *level == MatchLevel::Close {
        notes.push("The work found differs a little from what you gave (a subtitle, a word, a year apart): check it is the one you mean before you cite it.".to_owned());
    }
    if !others.is_empty() && (want_author.is_empty() || want_year.is_empty()) {
        notes.push(format!(
            "{} works have this title; this one is {}. The others: {}. Give the author and year to be sure.",
            others.len() + 1,
            by(&best.paper),
            others.join("; ")
        ));
    }
    let p = &best.paper;
    Ok(FetchedBibtex {
        bibtex: to_bibtex(&best.record, &result_key(&best.record), Style::default()),
        level: *level,
        found: FoundWork {
            title: p.title.clone(),
            authors: p.authors.clone(),
            year: p.year.clone(),
            doi: p.doi.clone(),
            arxiv: p.arxiv.clone(),
        },
        note: (!notes.is_empty()).then(|| notes.join(" ")),
    })
}
