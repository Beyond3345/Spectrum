//! A result's note (`research/notes/<stem>.md`) and open-access PDF (`research/papers/<stem>.pdf`), as 2.8's
//! `openNote` / `fetchPdf` keep them: made once, at the path the session keeps for the result, or else the first
//! free one from its name (`AuthorYearWord`, then -2, -3, …); a paper in the `.bib` takes the file its key names.

use std::path::Path;
use std::time::Duration;

use super::merge::arxiv_of_doi;
use super::session::{LOCK, write_session};
use super::{ResearchResult, ResearchSession, get_session};
use crate::csl::{Record, base_key, parse_name};
use crate::error::RefError;
use crate::http::{Http, encode_component, encode_doi};

const MAX_PDF: usize = 50 * 1024 * 1024;
const PDF_TIMEOUT: Duration = Duration::from_secs(180);

/// A file kept for a result: its project path, and whether it was there already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptFile {
    pub path: String,
    pub existing: bool,
}

#[derive(Clone, Copy)]
enum Kind {
    Note,
    Pdf,
}

impl Kind {
    fn folder(self) -> (&'static str, &'static str) {
        match self {
            Self::Note => ("research/notes", ".md"),
            Self::Pdf => ("research/papers", ".pdf"),
        }
    }

    fn of(self, r: &ResearchResult) -> &str {
        match self {
            Self::Note => &r.note,
            Self::Pdf => &r.pdf,
        }
    }

    fn slot(self, r: &mut ResearchResult) -> &mut String {
        match self {
            Self::Note => &mut r.note,
            Self::Pdf => &mut r.pdf,
        }
    }
}

/// The file name's stem: the `.bib` key, or `AuthorYear` and the title's first word; never a Windows device name.
fn stem_of(r: &ResearchResult) -> String {
    let author = r.authors.first().and_then(|a| parse_name(a));
    let word = base_key(&Record {
        title: r.title.clone(),
        ..Record::default()
    });
    let stem = if r.in_bib.is_empty() {
        let rec = Record {
            title: r.title.clone(),
            author: author.clone().into_iter().collect(),
            issued: r.year.parse().map(|y| vec![y]).unwrap_or_default(),
            ..Record::default()
        };
        let extra = if author.is_some() && word != "Ref" {
            word.as_str()
        } else {
            ""
        };
        base_key(&rec) + extra
    } else {
        r.in_bib.clone()
    };
    let clean = file_stem(&stem);
    if clean.is_empty() {
        file_stem(&r.id)
    } else {
        clean
    }
}

/// A key as a file name: letters (of any script, so two authors' `王2020` and `李2020` stay apart) and digits,
/// the rest as `-`; never a Windows device name. Get PDF saves under it and the agent finds the paper by it.
pub(crate) fn file_stem(key: &str) -> String {
    let mut clean = String::new();
    for c in key.chars() {
        if c.is_alphanumeric() || c == '_' || c == '-' {
            clean.push(c);
        } else if !clean.ends_with('-') {
            clean.push('-');
        }
    }
    let clean = clean.trim_matches('-');
    let head = clean.split('.').next().unwrap_or("").to_lowercase();
    let device = ["con", "prn", "aux", "nul"].contains(&head.as_str())
        || ((head.starts_with("com") || head.starts_with("lpt"))
            && head.len() == 4
            && head.ends_with(|c: char| c.is_ascii_digit()));
    if device {
        format!("{}_{}", &clean[..3], &clean[3..])
    } else {
        clean.to_owned()
    }
}

fn find(session: &ResearchSession, rid: &str) -> Result<usize, RefError> {
    session
        .results
        .iter()
        .position(|r| r.id == rid)
        .ok_or_else(|| RefError::NotFound("That result isn’t in this session.".into()))
}

/// The result's file, made by `make(path, result, session)` (which writes only a file that isn't there, returning
/// false when one is) unless it's there already; the session keeps the path.
async fn keep_file(
    root: &Path,
    id: &str,
    rid: &str,
    kind: Kind,
    make: impl Fn(&Path, &ResearchResult, &ResearchSession) -> Result<bool, RefError>,
) -> Result<KeptFile, RefError> {
    let _held = LOCK.lock().await;
    let mut session = get_session(root, id)?;
    let ix = find(&session, rid)?;
    let (folder, ext) = kind.folder();
    let dir = root.join(folder);
    std::fs::create_dir_all(&dir).map_err(|e| RefError::io("create", &dir, e))?;
    let r = session.results[ix].clone();
    let kept = kind.of(&r).to_owned();
    if !kept.is_empty() {
        let wrote = make(&root.join(&kept), &r, &session)?;
        return Ok(KeptFile {
            path: kept,
            existing: !wrote,
        });
    }
    let stem = stem_of(&r);
    let keyed = format!("{folder}/{stem}{ext}");
    let taken_here = |rel: &str, s: &ResearchSession| {
        s.results
            .iter()
            .enumerate()
            .any(|(i, x)| i != ix && kind.of(x) == rel)
    };
    if !r.in_bib.is_empty() && !taken_here(&keyed, &session) && root.join(&keyed).exists() {
        kind.slot(&mut session.results[ix]).clone_from(&keyed);
        write_session(root, &session)?;
        return Ok(KeptFile {
            path: keyed,
            existing: true,
        });
    }
    for n in 1.. {
        let rel = if n > 1 {
            format!("{folder}/{stem}-{n}{ext}")
        } else {
            format!("{folder}/{stem}{ext}")
        };
        let at = root.join(&rel);
        if at.exists() || !make(&at, &r, &session)? {
            continue;
        }
        kind.slot(&mut session.results[ix]).clone_from(&rel);
        write_session(root, &session)?;
        return Ok(KeptFile {
            path: rel,
            existing: false,
        });
    }
    unreachable!("the names run out")
}

/// Writes `bytes` to `path` only when there's no file there; false when there is.
fn write_new(path: &Path, bytes: &[u8]) -> Result<bool, RefError> {
    use std::io::Write as _;
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut f) => f
            .write_all(bytes)
            .map(|()| true)
            .map_err(|e| RefError::io("save", path, e)),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(RefError::io("save", path, e)),
    }
}

/// The note's first text: title, authors, year and venue, links, the key, where it was found, the abstract.
pub fn note_text(r: &ResearchResult, session: &ResearchSession) -> String {
    let run = session
        .runs
        .iter()
        .find(|x| {
            r.sources
                .iter()
                .any(|s| x.per_source.get(s).is_some_and(|p| p.count > 0))
        })
        .or_else(|| session.runs.first());
    let byline: Vec<String> = [
        r.authors.join(", "),
        r.year.clone(),
        if r.venue.is_empty() {
            String::new()
        } else {
            format!("*{}*", r.venue)
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect();
    let mut lines = vec![
        format!("# {}", r.title),
        String::new(),
        format!("{}.", byline.join(". ")),
        String::new(),
    ];
    if !r.doi.is_empty() {
        lines.push(format!("- DOI: [{0}](https://doi.org/{0})", r.doi));
    }
    if !r.arxiv.is_empty() {
        lines.push(format!(
            "- arXiv: [{0}](https://arxiv.org/abs/{0})",
            r.arxiv
        ));
    }
    let url = r.url.to_lowercase();
    if (url.starts_with("http://") || url.starts_with("https://"))
        && !r.url.contains(char::is_whitespace)
        && !url.contains("doi.org/")
        && !url.contains("arxiv.org/abs/")
    {
        lines.push(format!("- Link: <{}>", r.url));
    }
    if !r.in_bib.is_empty() {
        lines.push(format!("- Citation key: `{}`", r.in_bib));
    }
    let names: Vec<&str> = r
        .sources
        .iter()
        .map(|s| super::sources::source(s).map_or(s.as_str(), |x| x.name()))
        .collect();
    let when = run
        .and_then(|run| day_of(&run.at))
        .map(|d| format!(", {d}"))
        .unwrap_or_default();
    lines.push(format!(
        "- Found through {} for “{}”{when}",
        names.join(", "),
        session.question
    ));
    lines.extend([String::new(), "## Abstract".into(), String::new()]);
    lines.push(if r.abstract_text.is_empty() {
        "No abstract was found.".into()
    } else {
        format!("> {}", r.abstract_text)
    });
    lines.extend([
        String::new(),
        "## Notes".into(),
        String::new(),
        String::new(),
    ]);
    lines.join("\n")
}

/// "4 March 2026" from an ISO time (en-AU, as 2.8 wrote it).
fn day_of(iso: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut parts = iso.get(..10)?.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    let month = MONTHS.get(m.parse::<usize>().ok()?.checked_sub(1)?)?;
    Some(format!("{} {month} {y}", d.parse::<u32>().ok()?))
}

/// The result's note, made when it isn't there yet.
pub async fn open_note(root: &Path, id: &str, rid: &str) -> Result<KeptFile, RefError> {
    keep_file(root, id, rid, Kind::Note, |path, r, s| {
        write_new(path, note_text(r, s).as_bytes())
    })
    .await
}

/// The PDF's bytes, or `None` when the link gives something else (a landing page, too large).
pub(crate) async fn download_pdf(http: &Http, url: &str) -> Result<Option<Vec<u8>>, RefError> {
    let (reply, _) = http
        .get_page(url, "application/pdf", Some(PDF_TIMEOUT), MAX_PDF + 1)
        .await?;
    Ok(
        (reply.ok() && reply.body.len() <= MAX_PDF && reply.body.starts_with(b"%PDF-"))
            .then_some(reply.body),
    )
}

/// Downloads the paper's open-access PDF into `research/papers/`, from arXiv, Unpaywall (with the user's email)
/// or the open copy a source named; one already there is kept and named.
pub async fn fetch_pdf(
    http: &Http,
    root: &Path,
    id: &str,
    rid: &str,
    email: &str,
) -> Result<KeptFile, RefError> {
    let session = get_session(root, id)?;
    let r = session.results[find(&session, rid)?].clone();
    if !r.pdf.is_empty() && root.join(&r.pdf).exists() {
        return Ok(KeptFile {
            path: r.pdf,
            existing: true,
        });
    }
    let own = if !r.doi.is_empty() && arxiv_of_doi(&r.doi).is_empty() {
        r.doi.as_str()
    } else {
        ""
    };
    let mut links = Vec::new();
    if !r.arxiv.is_empty() {
        links.push(format!("{}/pdf/{}", http.endpoints().arxiv, r.arxiv));
    }
    if !own.is_empty() && !email.is_empty() {
        let url = format!(
            "{}/v2/{}?email={}",
            http.endpoints().unpaywall,
            encode_doi(own),
            encode_component(email)
        );
        if let Ok(data) = http.get_json(&url, &[], None).await {
            let best = std::iter::once(&data["best_oa_location"])
                .chain(data["oa_locations"].as_array().into_iter().flatten());
            links.extend(best.filter_map(|l| l["url_for_pdf"].as_str().map(str::to_owned)));
        }
    }
    if !r.open_access.is_empty() {
        links.push(r.open_access.clone());
    }
    if links.is_empty() {
        return Err(RefError::NotFound(if !own.is_empty() && email.is_empty() {
            "No open-access copy is known for this paper. Add your email in Settings › Search & Web so Spectrum can ask Unpaywall.".into()
        } else {
            "No open-access PDF was found for this paper.".into()
        }));
    }
    let (mut not_pdf, mut failure) = (false, None);
    let mut seen = Vec::new();
    for link in links {
        if seen.contains(&link) {
            continue;
        }
        seen.push(link.clone());
        match download_pdf(http, &link).await {
            Ok(Some(bytes)) => {
                return keep_file(root, id, rid, Kind::Pdf, |path, _, _| {
                    write_new(path, &bytes)
                })
                .await;
            }
            Ok(None) => not_pdf = true,
            Err(e) => failure = Some(e),
        }
    }
    Err(match failure {
        Some(e) if !not_pdf => e,
        _ => RefError::NotFound(
            "The open-access copies found aren’t PDFs Spectrum can download. Open the paper’s page instead."
                .into(),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_and_notes_read_as_2_8_wrote_them() {
        let r = ResearchResult {
            id: "r1".into(),
            title: "Attention is all you need".into(),
            authors: vec!["Ashish Vaswani".into(), "Noam Shazeer".into()],
            year: "2017".into(),
            venue: "NeurIPS".into(),
            arxiv: "1706.03762".into(),
            sources: vec!["arxiv".into()],
            ..ResearchResult::default()
        };
        assert_eq!(stem_of(&r), "Vaswani2017Attention");
        let keyed = ResearchResult {
            in_bib: "con".into(),
            ..r.clone()
        };
        assert_eq!(stem_of(&keyed), "con_");
        let keyed = ResearchResult {
            in_bib: "王2020".into(),
            ..ResearchResult::default()
        };
        assert_eq!(stem_of(&keyed), "王2020");
        let session = ResearchSession {
            question: "transformers".into(),
            runs: vec![super::super::ResearchRun {
                at: "2026-03-04T10:00:00Z".into(),
                ..Default::default()
            }],
            ..ResearchSession::default()
        };
        let note = note_text(&r, &session);
        assert!(note.starts_with(
            "# Attention is all you need\n\nAshish Vaswani, Noam Shazeer. 2017. *NeurIPS*.\n"
        ));
        assert!(note.contains("- arXiv: [1706.03762](https://arxiv.org/abs/1706.03762)"));
        assert!(note.contains("for “transformers”, 4 March 2026"));
        assert!(note.ends_with("## Notes\n\n"));
    }
}
