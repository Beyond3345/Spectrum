//! `read_source` and `record_claim` for the Spectrum agent (2.8's `sourceReader.js` and `claimsLedger.js`): a
//! paper's open full text found only where a scholarly source says it is (arXiv for an arXiv id, OpenAlex's
//! open-access locations for a DOI, a PDF in the project), never at an address a model gives; without an open
//! copy, the abstract. A claim is kept only once the code has checked it is at its line, its keys are in the
//! bibliography and a quote backing its rating is in the source word for word. The PDF's text itself is the
//! caller's to read (PDFium is in spectrum-pdf), from the bytes or file [`locate_source`] gives.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::Value;
use spectrum_core::notices::references::Key as K;

use crate::bibtex::BibEntry;
use crate::claims::{ClaimRow, Rating, ReadIn};
use crate::dedupe::bib_identity;
use crate::detect::{ItemKind, clean_doi, detect_input};
use crate::error::RefError;
use crate::resolve::Resolver;
use crate::text::is_cjk;

/// What one `read_source` call gives at most: pages, and characters of them.
const MAX_PAGES: usize = 8;
const MAX_CHARS: usize = 40_000;
const MIN_QUOTE_WORDS: usize = 6;
const MIN_QUOTE_CJK: usize = 10;

/// Which source the agent asked for: one of a DOI, an arXiv id, a `.bib` key or a project PDF.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceAsk {
    pub doi: String,
    pub arxiv: String,
    pub key: String,
    pub path: String,
}

impl SourceAsk {
    /// From a tool's input (`{ doi | arxiv | key | path }`), or `record_claim`'s `source`.
    pub fn from_input(input: &Value) -> Self {
        let get = |k: &str| {
            input
                .get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        Self {
            doi: get("doi"),
            arxiv: get("arxiv"),
            key: get("key"),
            path: get("path"),
        }
    }

    fn is_empty(&self) -> bool {
        [&self.doi, &self.arxiv, &self.key, &self.path]
            .iter()
            .all(|s| s.is_empty())
    }
}

/// Where a source's text is to be read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Located {
    /// A PDF in the project: its file, and its project path (`place`).
    File { file: PathBuf, place: String },
    /// A PDF downloaded from `place`.
    Download {
        bytes: Vec<u8>,
        place: String,
        title: String,
        retracted: bool,
    },
    /// No open copy: OpenAlex's abstract.
    Abstract {
        place: String,
        title: String,
        retracted: bool,
        text: String,
        failures: Vec<String>,
    },
}

/// A source's text as read: its pages (full text), or its abstract alone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceText {
    pub full: bool,
    pub place: String,
    pub title: String,
    pub retracted: bool,
    pub pages: Vec<String>,
    pub abstract_text: String,
    pub failures: Vec<String>,
}

fn arxiv_of_url(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    let Some(at) = ["arxiv.org/abs/", "arxiv.org/pdf/"]
        .iter()
        .find_map(|m| lower.find(m).map(|i| i + m.len()))
    else {
        return String::new();
    };
    let id = url[at..].trim_end_matches('/');
    let id = id.strip_suffix(".pdf").unwrap_or(id);
    // without its version, as 2.8's pattern took it
    match id.rfind('v') {
        Some(v) if v > 0 && id[v + 1..].chars().all(|c| c.is_ascii_digit()) && v + 1 < id.len() => {
            id[..v].to_owned()
        }
        _ => id.to_owned(),
    }
}

fn arxiv_of_doi(doi: &str) -> String {
    let lower = doi.to_ascii_lowercase();
    lower
        .strip_prefix("10.48550/arxiv.")
        .map(|_| doi["10.48550/arxiv.".len()..].to_owned())
        .unwrap_or_default()
}

/// The file name Get PDF saves a key's paper under (`research/papers/<key>.pdf`).
fn saved_pdf(key: &str) -> String {
    format!("research/papers/{}.pdf", crate::research::file_stem(key))
}

/// Finds the source (2.8's `findSource`): a project PDF by path, a key's saved PDF or its DOI or arXiv id,
/// arXiv's PDF, else OpenAlex's open copies of a DOI, else its abstract. `entries`: the bibliography.
pub async fn locate_source(
    resolver: &Resolver,
    root: &Path,
    entries: &[(BibEntry, String, usize)],
    ask: &SourceAsk,
) -> Result<Located, RefError> {
    if !ask.path.is_empty() {
        return project_pdf(root, &ask.path);
    }
    if !ask.key.is_empty() {
        let Some((entry, file, _)) = entries.iter().find(|(e, _, _)| e.key == ask.key) else {
            return Err(RefError::NotFound(format!(
                "The bibliography has no entry {}. Look it up with bib_search.",
                ask.key
            )));
        };
        let saved = saved_pdf(&ask.key);
        if root.join(&saved).is_file() {
            return project_pdf(root, &saved);
        }
        let id = bib_identity(entry, file);
        if id.doi.is_empty() && id.arxiv.is_empty() {
            return Err(RefError::NotFound(format!(
                "{} has no DOI or arXiv id to find its text by. Add one, or save its PDF as {saved}.",
                ask.key
            )));
        }
        let by_id = SourceAsk {
            doi: id.doi,
            arxiv: id.arxiv,
            ..SourceAsk::default()
        };
        return Box::pin(locate_source(resolver, root, entries, &by_id)).await;
    }
    let http = &resolver.http;
    let arxiv = if ask.arxiv.is_empty() {
        arxiv_of_doi(&ask.doi)
    } else {
        let item = detect_input(&ask.arxiv);
        if item.kind == ItemKind::Arxiv {
            item.id
        } else {
            ask.arxiv.clone()
        }
    };
    if !arxiv.is_empty() {
        let link = format!("{}/pdf/{arxiv}", http.endpoints().arxiv);
        return match crate::research::download_pdf(http, &link).await? {
            Some(bytes) => Ok(Located::Download {
                bytes,
                place: format!("https://arxiv.org/pdf/{arxiv}"),
                title: String::new(),
                retracted: false,
            }),
            None => Err(RefError::NotFound(format!(
                "arXiv gave no PDF for {arxiv}."
            ))),
        };
    }
    if ask.doi.is_empty() {
        return Err(RefError::Invalid(
            "Give a doi, an arxiv id, the key of a .bib entry or the path of a PDF in the project."
                .into(),
        ));
    }
    open_copies(http, &clean_doi(&ask.doi)).await
}

/// A DOI's open copy (arXiv's PDF, then OpenAlex's open locations with a PDF), else its abstract.
async fn open_copies(http: &crate::http::Http, doi: &str) -> Result<Located, RefError> {
    let url = format!(
        "{}/works/doi:{}?select=id,display_name,is_retracted,best_oa_location,locations,abstract_inverted_index",
        http.endpoints().openalex,
        doi.split('/')
            .map(crate::http::encode_component)
            .collect::<Vec<_>>()
            .join("/")
    );
    let work = http.get_json(&url, &[], None).await.unwrap_or(Value::Null);
    let title = work["display_name"].as_str().unwrap_or("").to_owned();
    let retracted = work["is_retracted"] == Value::Bool(true);
    let locations: Vec<&Value> = std::iter::once(&work["best_oa_location"])
        .chain(work["locations"].as_array().into_iter().flatten())
        .filter(|l| l.is_object())
        .collect();
    let mut links: Vec<String> = Vec::new();
    if let Some(id) = locations.iter().find_map(|l| {
        [&l["landing_page_url"], &l["pdf_url"]]
            .iter()
            .map(|u| arxiv_of_url(u.as_str().unwrap_or("")))
            .find(|a| !a.is_empty())
    }) {
        links.push(format!("{}/pdf/{id}", http.endpoints().arxiv));
    }
    for l in &locations {
        if l["is_oa"] != Value::Bool(false)
            && let Some(pdf) = l["pdf_url"].as_str()
            && !links.iter().any(|x| x == pdf)
        {
            links.push(pdf.to_owned());
        }
    }
    let mut failures = Vec::new();
    for link in links {
        match crate::research::download_pdf(http, &link).await {
            Ok(Some(bytes)) => {
                return Ok(Located::Download {
                    bytes,
                    place: link,
                    title,
                    retracted,
                });
            }
            Ok(None) => failures.push(format!(
                "{} gave no PDF",
                url::Url::parse(&link)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_owned))
                    .unwrap_or(link)
            )),
            Err(e) => failures.push(e.notice().detail),
        }
    }
    let mut words: Vec<(u64, &str)> = Vec::new();
    if let Some(index) = work["abstract_inverted_index"].as_object() {
        for (word, at) in index {
            for i in at
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
            {
                words.push((i, word));
            }
        }
    }
    words.sort_unstable();
    let text = words.iter().map(|(_, w)| *w).collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        let why = if failures.is_empty() {
            String::new()
        } else {
            format!(" ({})", failures.join("; "))
        };
        return Err(RefError::NotFound(format!(
            "No open copy or abstract of {doi} was found{why}. Say you could not read it."
        )));
    }
    Ok(Located::Abstract {
        place: format!("https://doi.org/{doi}"),
        title,
        retracted,
        text,
        failures,
    })
}

fn project_pdf(root: &Path, path: &str) -> Result<Located, RefError> {
    if !path.to_ascii_lowercase().ends_with(".pdf") {
        return Err(RefError::Invalid(
            "read_source reads PDFs: for another file use read_file.".into(),
        ));
    }
    let rel = Path::new(path);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(RefError::Invalid(format!("There is no file {path}.")));
    }
    let file = root.join(rel);
    if !file.is_file() {
        return Err(RefError::NotFound(format!("There is no file {path}.")));
    }
    Ok(Located::File {
        file,
        place: path.to_owned(),
    })
}

/// "3", "3-5", "3–5" as pages `[from, to]` (from 1) within `total`; none asked: the first four.
fn page_range(asked: &str, total: usize) -> (usize, usize) {
    let total = total.max(1);
    let parts: Vec<&str> = asked
        .split(['-', '–', '—'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let nums: Option<Vec<usize>> = parts.iter().map(|p| p.parse().ok()).collect();
    let nums = nums.filter(|n| (1..=2).contains(&n.len()));
    let from = nums.as_ref().map_or(1, |n| n[0]).clamp(1, total);
    let wanted = match &nums {
        Some(n) if n.len() == 2 => n[1],
        Some(_) => from,
        None => from + 3,
    };
    let to = wanted.min(total).min(from + MAX_PAGES - 1).max(from);
    (from, to)
}

/// `read_source`'s answer (2.8's `readSource`): a header saying what was read and from where, the "Read:" line
/// a note copies, then the pages asked for under their numbers. `today`: "1 December 2026". Returns the text
/// for the model and the short line the transcript shows.
pub fn read_source_answer(src: &SourceText, pages: &str, today: &str) -> (String, String) {
    let warn = if src.retracted {
        "OpenAlex marks this work as retracted. Say so wherever you use it.\n"
    } else {
        ""
    };
    if !src.full {
        let failed = if src.failures.is_empty() {
            String::new()
        } else {
            format!(" ({})", src.failures.join("; "))
        };
        return (
            format!(
                "{warn}No open full text was found{failed}: this is the abstract alone, from OpenAlex. A claim checked against it was checked against the abstract only.\nRead: abstract, from {}, {today}\n\n{}",
                src.place, src.abstract_text
            ),
            format!("The abstract alone, from {}", src.place),
        );
    }
    let total = src.pages.len();
    let (from, to) = page_range(pages, total);
    let mut body = String::new();
    let mut last = from - 1;
    for n in from..=to {
        let text = src
            .pages
            .get(n - 1)
            .filter(|t| !t.trim().is_empty())
            .map_or(
                "(no text on this page: a figure, or a scan)",
                String::as_str,
            );
        let page = format!("--- Page {n} ---\n{text}\n\n");
        if !body.is_empty() && body.len() + page.len() > MAX_CHARS {
            break;
        }
        body.extend(page.chars().take(MAX_CHARS));
        last = n;
    }
    let read = if from == last {
        format!("page {from}")
    } else {
        format!("pages {from}–{last}")
    };
    let more = if last < total {
        format!(
            " Read on with pages: \"{}-{}\".",
            last + 1,
            total.min(last + 4)
        )
    } else {
        String::new()
    };
    let title = if src.title.is_empty() {
        String::new()
    } else {
        format!(" of “{}”", src.title)
    };
    let plural = if total == 1 { "page" } else { "pages" };
    let shown = {
        let mut c = read.chars();
        let first: String = c
            .next()
            .map(|f| f.to_uppercase().collect())
            .unwrap_or_default();
        format!("{first}{} of {total}, from {}", c.as_str(), src.place)
    };
    (
        format!(
            "{warn}Full text{title}, {total} {plural}, from {}. Below: {read}.{more}\nRead: full text, {read} of {total}, from {}, {today}\n\n{}",
            src.place,
            src.place,
            body.trim()
        ),
        shown,
    )
}

/// Letters and digits alone, lowercased: what a quote and a PDF's text agree on.
fn letters(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    text.nfkc()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// The words of four letters or more; Chinese and Japanese, which part no words, as each two characters running.
fn long_words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for run in text.to_lowercase().split(|c: char| !c.is_alphabetic()) {
        out.extend(
            run.split(is_cjk)
                .filter(|w| w.chars().count() >= 4)
                .map(str::to_owned),
        );
        let chars: Vec<char> = run.chars().collect();
        out.extend(
            chars
                .windows(2)
                .filter(|two| two.iter().all(|c| is_cjk(*c)))
                .map(String::from_iter),
        );
    }
    out
}

/// Whether most of the claim's longer words are on its line, the one before or the two after.
fn claim_at(text: &str, line: usize, claim: &str) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    if line < 1 || line > lines.len() {
        return false;
    }
    let near: HashSet<String> =
        long_words(&lines[line.saturating_sub(2)..(line + 2).min(lines.len())].join(" "))
            .into_iter()
            .collect();
    let want = long_words(claim);
    #[allow(clippy::cast_precision_loss, reason = "a share of a few words")]
    let share = want.iter().filter(|w| near.contains(*w)).count() as f64 / want.len().max(1) as f64;
    !want.is_empty() && share >= 0.6
}

/// Where the quote is in the source (2.8's `quoteIn`): the page asked first, then the rest, then running on
/// from one page to the next; or the abstract.
pub fn quote_in(src: &SourceText, quote: &str, page: usize) -> Option<ReadIn> {
    let want = letters(quote);
    if want.is_empty() {
        return None;
    }
    if !src.full {
        return letters(&src.abstract_text).contains(&want).then(|| ReadIn {
            kind: "abstract".into(),
            page: None,
            place: src.place.clone(),
        });
    }
    let n = src.pages.len();
    let mut order: Vec<usize> = Vec::new();
    for p in std::iter::once(page).chain(1..=n) {
        if (1..=n).contains(&p) && !order.contains(&p) {
            order.push(p);
        }
    }
    let page_letters: Vec<String> = src.pages.iter().map(|p| letters(p)).collect();
    let at = order
        .iter()
        .find(|p| page_letters[**p - 1].contains(&want))
        .or_else(|| {
            order.iter().find(|p| {
                **p < n && format!("{}{}", page_letters[**p - 1], page_letters[**p]).contains(&want)
            })
        })?;
    Some(ReadIn {
        kind: "full text".into(),
        page: u32::try_from(*at).ok(),
        place: src.place.clone(),
    })
}

fn short(input: &Value, key: &str, max: usize) -> String {
    input
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .chars()
        .take(max)
        .collect()
}

/// A claim as the agent gave it, checked before its source is read (2.8's `recordClaim`, first half): its
/// words, a rating, the file and line it is at (`file_text`: that file's text, `None` when there is none),
/// keys the bibliography has (`known`), and for a rating that says what the source says, a quote of six
/// words or more and the source it is from. Returns the row (without `read`) and the source to check.
pub fn prepare_claim<S: std::hash::BuildHasher>(
    input: &Value,
    file_text: Option<&str>,
    known: &HashSet<String, S>,
    id: String,
    now: String,
) -> Result<(ClaimRow, Option<SourceAsk>), RefError> {
    let bad = |m: String| Err(RefError::Invalid(m));
    let claim = short(input, "claim", 1000);
    if claim.is_empty() {
        return bad("Give the claim, as the text says it.".into());
    }
    let rating_word = input.get("rating").and_then(Value::as_str).unwrap_or("");
    let Ok(rating) = serde_json::from_value::<Rating>(Value::String(rating_word.to_owned())) else {
        return bad(
            "rating is one of supported, partly, unsupported, needs-source, not-checkable.".into(),
        );
    };
    let file = input
        .get("file")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let Some(text) = file_text else {
        return bad(format!("There is no file {file}."));
    };
    let line = input.get("line").and_then(Value::as_u64).unwrap_or(0);
    let at = usize::try_from(line).unwrap_or(0);
    if !claim_at(text, at, &claim) {
        return bad(format!(
            "The claim is not at {file}:{line}. Give the line read_file or search_text shows it on."
        ));
    }
    let mut keys: Vec<String> = Vec::new();
    for k in input
        .get("keys")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|k| !k.is_empty())
    {
        if !keys.iter().any(|x| x == k) && keys.len() < 20 {
            keys.push(k.to_owned());
        }
    }
    let missing: Vec<&str> = keys
        .iter()
        .filter(|k| !known.contains(*k))
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        return bad(format!("The bibliography has no {}.", missing.join(", ")));
    }
    let note = short(input, "note", 600);
    let mut row = ClaimRow {
        id,
        text: claim,
        file,
        line: u32::try_from(line).unwrap_or(0),
        keys,
        rating,
        quote: None,
        note: (!note.is_empty()).then_some(note),
        read: None,
        created_at: now,
    };
    if !matches!(
        rating,
        Rating::Supported | Rating::Partly | Rating::Unsupported
    ) {
        return Ok((row, None));
    }
    let quote = short(input, "quote", 600);
    // ten characters of Chinese or Japanese say about what six words do
    let characters = quote.chars().filter(|c| is_cjk(*c)).count();
    let words = characters * MIN_QUOTE_WORDS / MIN_QUOTE_CJK
        + quote
            .split(|c: char| !c.is_alphanumeric() || is_cjk(c))
            .filter(|w| !w.is_empty())
            .count();
    if words < MIN_QUOTE_WORDS {
        return bad(format!(
            "A claim rated {rating_word} needs the source’s own words in quote: at least {MIN_QUOTE_WORDS} words (or {MIN_QUOTE_CJK} Chinese or Japanese characters), copied from read_source’s text."
        ));
    }
    let ask = SourceAsk::from_input(input.get("source").unwrap_or(&Value::Null));
    if ask.is_empty() {
        return bad(
            "Name the source the quote is from: { key }, { doi }, { arxiv } or { path }.".into(),
        );
    }
    row.quote = Some(quote);
    Ok((row, Some(ask)))
}

/// The quote placed in its source (2.8's `recordClaim`, second half), or why the claim isn't kept.
pub fn place_quote(row: &mut ClaimRow, src: &SourceText, page: usize) -> Result<(), RefError> {
    let quote = row.quote.clone().unwrap_or_default();
    match quote_in(src, &quote, page) {
        Some(read) => {
            row.read = Some(read);
            Ok(())
        }
        None => Err(RefError::Invalid(format!(
            "The quote is not in the {} of {} word for word, so the claim was not recorded. Copy it from read_source’s text as it is{}.",
            if src.full { "full text" } else { "abstract" },
            src.place,
            if src.full {
                ""
            } else {
                " (only the abstract could be read: rate the claim not-checkable if the abstract does not cover it)"
            }
        ))),
    }
}

/// Keeps a checked claim in `.spectrum/research/claims/<id>.json`, one file a claim.
pub fn write_claim(root: &Path, row: &ClaimRow) -> Result<(), RefError> {
    let file = crate::claims::claim_file(root, &row.id);
    let text = serde_json::to_string_pretty(row)
        .map_err(|e| RefError::Invalid(format!("The claim couldn’t be written: {e}")))?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| RefError::io(K::CouldntCreateFile, dir, e))?;
    }
    Ok(spectrum_core::write_atomic(&file, text.as_bytes())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn paper() -> SourceText {
        SourceText {
            full: true,
            place: "research/papers/a.pdf".into(),
            title: "A paper".into(),
            pages: vec![
                "Intro words here.".into(),
                "The model reaches 91 per cent accuracy on the held-out".into(),
                "test set, as Table 2 shows.".into(),
                String::new(),
                "Five".into(),
                "Six".into(),
            ],
            ..SourceText::default()
        }
    }

    #[test]
    fn a_source_is_read_a_few_pages_at_a_time_with_its_read_line() {
        let (text, shown) = read_source_answer(&paper(), "", "1 December 2026");
        assert!(text.starts_with("Full text of “A paper”, 6 pages, from research/papers/a.pdf. Below: pages 1–4. Read on with pages: \"5-6\".\nRead: full text, pages 1–4 of 6, from research/papers/a.pdf, 1 December 2026\n\n--- Page 1 ---\nIntro"));
        assert!(text.contains("--- Page 4 ---\n(no text on this page: a figure, or a scan)"));
        assert_eq!(shown, "Pages 1–4 of 6, from research/papers/a.pdf");
        assert_eq!(page_range("3", 6), (3, 3));
        assert_eq!(page_range("2–40", 60), (2, 9));
        assert_eq!(page_range("x", 2), (1, 2));
        let abs = SourceText {
            place: "https://doi.org/10.1/x".into(),
            abstract_text: "We study things.".into(),
            retracted: true,
            ..SourceText::default()
        };
        let (text, _) = read_source_answer(&abs, "", "1 December 2026");
        assert!(text.starts_with("OpenAlex marks this work as retracted."));
        assert!(text.contains("Read: abstract, from https://doi.org/10.1/x, 1 December 2026"));
    }

    #[test]
    fn a_claim_is_kept_only_where_it_is_with_its_quote_in_the_source() {
        let doc = "Intro.\nThe model reaches high accuracy on held-out data \\cite{a}.\n\n\n\nEnding remarks here.\n";
        let known: HashSet<String> = ["a".to_owned()].into();
        let input = json!({
            "claim": "The model reaches high accuracy on held-out data", "file": "main.tex", "line": 2,
            "keys": ["a"], "rating": "supported",
            "quote": "reaches 91 per cent accuracy on the held-out test set", "source": { "key": "a" }, "page": 3
        });
        let (mut row, ask) =
            prepare_claim(&input, Some(doc), &known, "c1".into(), "now".into()).unwrap();
        assert_eq!(ask.unwrap().key, "a");
        place_quote(&mut row, &paper(), 3).unwrap();
        // it runs on from page 2 to page 3
        assert_eq!(row.read.as_ref().and_then(|r| r.page), Some(2));
        let wrong = |patch: Value| {
            let mut i = input.clone();
            for (k, v) in patch.as_object().unwrap() {
                i[k] = v.clone();
            }
            prepare_claim(&i, Some(doc), &known, "c".into(), "now".into())
                .err()
                .map(|e| e.notice().detail)
                .unwrap_or_default()
        };
        assert!(wrong(json!({ "line": 6 })).starts_with("The claim is not at main.tex:6."));
        assert_eq!(
            wrong(json!({ "keys": ["b"] })),
            "The bibliography has no b."
        );
        assert!(wrong(json!({ "quote": "too short" })).contains("at least 6 words"));
        assert!(wrong(json!({ "source": {} })).starts_with("Name the source"));
        assert!(wrong(json!({ "rating": "great" })).starts_with("rating is one of"));
        // no quote needed for a claim that needs a source
        let (row, ask) = prepare_claim(
            &json!({ "claim": "Ending remarks", "file": "main.tex", "line": 6, "rating": "needs-source" }),
            Some(doc),
            &known,
            "c2".into(),
            "now".into(),
        )
        .unwrap();
        assert!(ask.is_none() && row.quote.is_none());
        let mut made_up = prepare_claim(&input, Some(doc), &known, "c3".into(), "now".into())
            .unwrap()
            .0;
        made_up.quote = Some("words that are nowhere in this paper at all".into());
        assert!(place_quote(&mut made_up, &paper(), 0).is_err());
    }

    /// references-21
    #[test]
    fn a_chinese_claim_and_quote_are_measured_in_characters() {
        let doc = "引言。\n該模型在測試集上達到很高的準確率 \\cite{a}。\n";
        let known: HashSet<String> = ["a".to_owned()].into();
        let ask = |claim: &str, quote: &str| {
            let input = json!({
                "claim": claim, "file": "main.tex", "line": 2, "keys": ["a"],
                "rating": "supported", "quote": quote, "source": { "key": "a" }
            });
            prepare_claim(&input, Some(doc), &known, "c".into(), "now".into())
                .map(|_| ())
                .map_err(|e| e.notice().detail)
        };
        let quote = "模型在測試集上的準確率達到百分之九十一";
        assert_eq!(ask("該模型在測試集上達到很高的準確率", quote), Ok(()));
        // the claim as the agent shortens it, as an English one may be
        assert_eq!(ask("模型在測試集上達到高準確率", quote), Ok(()));
        assert!(
            ask("模型在測試集上達到高準確率", "準確率達到九成")
                .unwrap_err()
                .contains("10 Chinese")
        );
        assert!(
            ask("天氣晴朗適合郊遊", quote)
                .unwrap_err()
                .starts_with("The claim is not at")
        );
    }

    #[test]
    fn arxiv_ids_come_from_links_and_dois() {
        assert_eq!(
            arxiv_of_url("https://arxiv.org/abs/1706.03762v5"),
            "1706.03762"
        );
        assert_eq!(
            arxiv_of_url("https://arxiv.org/pdf/2101.00001.pdf"),
            "2101.00001"
        );
        assert_eq!(arxiv_of_doi("10.48550/arXiv.1706.03762"), "1706.03762");
        assert_eq!(
            saved_pdf("Smith 2020:x"),
            "research/papers/Smith-2020-x.pdf"
        );
        // references-22: another author's paper is never read for this one's
        assert_eq!(saved_pdf("王2020"), "research/papers/王2020.pdf");
        assert_eq!(saved_pdf("con"), "research/papers/con_.pdf");
    }
}
