//! Imports as new projects (2.8's `import-zip` and `import-arxiv-sse` routes): an Overleaf .zip, with a
//! Git repository inside left out, and an arXiv paper's source, by id or link.

use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::project::{ProjectMeta, create_project, extract_arxiv, extract_zip};
use crate::universe::{Fetch, blocking, fetch};
use crate::{AppPaths, CoreError};

/// A .zip (an Overleaf download) as a new project in `parent`, named `name`, else after the file. Blocks.
pub fn import_zip(
    paths: &AppPaths,
    parent: &Path,
    zip_file: &Path,
    name: &str,
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    let name = match name.trim() {
        "" => zip_file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Imported project".to_owned()),
        name => name.to_owned(),
    };
    let file = fs::File::open(zip_file).map_err(|e| CoreError::io("couldn't open", zip_file, e))?;
    create_project(&paths.registry_file(), parent, &name, |root| {
        extract_zip(BufReader::new(file), root).map_err(|err| match err {
            CoreError::Archive(_) => CoreError::NotZip,
            other => other,
        })
    })
}

/// The arXiv id in what was typed: an id (`2301.01234v2`, `hep-th/9901001`) or an abs, pdf or e-print
/// link, without its version. `None` when it can't be one.
pub fn arxiv_id(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let lower = trimmed.to_ascii_lowercase();
    let mut id = ["arxiv.org/abs/", "arxiv.org/pdf/", "arxiv.org/e-print/"]
        .iter()
        .find_map(|prefix| lower.find(prefix).map(|i| &trimmed[i + prefix.len()..]))
        .map_or(trimmed, |rest| {
            rest.split(['?', '#'])
                .next()
                .unwrap_or_default()
                .trim_end_matches('/')
        });
    if let Some((stem, end)) = id
        .len()
        .checked_sub(4)
        .and_then(|at| id.split_at_checked(at))
        && end.eq_ignore_ascii_case(".pdf")
    {
        id = stem;
    }
    let digits = id.bytes().rev().take_while(u8::is_ascii_digit).count();
    if digits > 0
        && id.len() > digits
        && matches!(id.as_bytes()[id.len() - digits - 1], b'v' | b'V')
    {
        id = &id[..id.len() - digits - 1];
    }
    let plain = !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'/'));
    plain.then(|| id.to_owned())
}

/// How an arXiv import is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArxivProgress {
    /// Bytes of the source so far, of `total` when arXiv says.
    Download {
        received: u64,
        total: Option<u64>,
    },
    Extract,
}

impl ArxivProgress {
    /// The download's percentage, when the total is known.
    pub fn percent(&self) -> Option<u8> {
        match *self {
            Self::Download {
                received,
                total: Some(total),
            } if total > 0 => u8::try_from(received.min(total) * 100 / total).ok(),
            _ => None,
        }
    }
}

/// An arXiv paper's source as a new project in `parent`, named `name`, else `arXiv <id>`. Async (Tokio);
/// dropping the future during the download stops it and makes nothing.
pub async fn import_arxiv(
    paths: &AppPaths,
    parent: &Path,
    input: &str,
    name: &str,
    progress: impl FnMut(ArxivProgress),
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    import_arxiv_from("https://arxiv.org", paths, parent, input, name, progress).await
}

async fn import_arxiv_from(
    base: &str,
    paths: &AppPaths,
    parent: &Path,
    input: &str,
    name: &str,
    mut progress: impl FnMut(ArxivProgress),
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    let id = arxiv_id(input).ok_or(CoreError::BadArxivId)?;
    let url = format!("{base}/e-print/{id}");
    let data = fetch(&url, Duration::from_secs(300), |received, total| {
        progress(ArxivProgress::Download { received, total });
    })
    .await
    .map_err(|err| match err {
        Fetch::Unreachable(_) => CoreError::ArxivUnreachable,
        Fetch::Status(404) => CoreError::ArxivNoSource,
        Fetch::Status(code) => CoreError::ArxivHttp(code),
    })?;
    progress(ArxivProgress::Extract);
    let name = match name.trim() {
        "" => format!("arXiv {id}"),
        name => name.to_owned(),
    };
    let registry = paths.registry_file();
    let parent = parent.to_path_buf();
    // ponytail: once the download is in, the project is made even if the caller stops waiting
    blocking(move || create_project(&registry, &parent, &name, |root| extract_arxiv(&data, root)))
        .await
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::universe::tests::{dead, run, serve};

    fn paths() -> (tempfile::TempDir, AppPaths) {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let paths = AppPaths::new(base.join("data"), base.join("logs"), base.join("Spectrum"));
        (tmp, paths)
    }

    #[test]
    fn ids_from_what_was_typed() {
        for (input, id) in [
            (" 2301.01234v2 ", Some("2301.01234")),
            (
                "https://arxiv.org/abs/2301.01234v3?context=cs",
                Some("2301.01234"),
            ),
            ("https://arxiv.org/pdf/2301.01234.pdf", Some("2301.01234")),
            ("arXiv.org/e-print/hep-th/9901001v1", Some("hep-th/9901001")),
            ("not an id", None),
            ("", None),
        ] {
            assert_eq!(arxiv_id(input).as_deref(), id, "{input}");
        }
    }

    #[test]
    fn a_zip_becomes_a_project_without_its_repository() {
        let (tmp, paths) = paths();
        let zip_file = tmp.path().join("Overleaf Paper.zip");
        let mut writer = zip::ZipWriter::new(fs::File::create(&zip_file).unwrap());
        for (name, text) in [
            ("paper/main.tex", "\\documentclass{article}"),
            ("paper/.git/HEAD", "x"),
        ] {
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
        let (root, meta) = import_zip(&paths, &paths.projects_dir, &zip_file, "").unwrap();
        assert_eq!(meta.name, "Overleaf Paper");
        assert!(root.join("main.tex").is_file() && !root.join(".git").exists());
        let bad = tmp.path().join("bad.zip");
        fs::write(&bad, "nope").unwrap();
        assert!(matches!(
            import_zip(&paths, &paths.projects_dir, &bad, "x"),
            Err(CoreError::NotZip)
        ));
        assert!(!paths.projects_dir.join("x").exists());
    }

    #[test]
    fn arxiv_sources_download_with_progress() {
        let (_tmp, paths) = paths();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(b"\\documentclass{article}\\begin{document}x\\end{document}")
            .unwrap();
        let base = serve(vec![
            ("/e-print/2301.01234", 200, gz.finish().unwrap()),
            ("/e-print/2301.00500", 503, Vec::new()),
        ]);
        let mut seen = Vec::new();
        let (root, meta) = run(import_arxiv_from(
            &base,
            &paths,
            &paths.projects_dir,
            "https://arxiv.org/abs/2301.01234v1",
            "",
            |p| seen.push(p),
        ))
        .unwrap();
        assert_eq!(meta.name, "arXiv 2301.01234");
        assert!(root.join("main.tex").is_file());
        assert_eq!(seen.last(), Some(&ArxivProgress::Extract));
        assert_eq!(seen[seen.len() - 2].percent(), Some(100));
        let fail = |base: &str, input: &str| {
            run(import_arxiv_from(
                base,
                &paths,
                &paths.projects_dir,
                input,
                "",
                |_| {},
            ))
            .unwrap_err()
        };
        assert!(matches!(
            fail(&base, "2301.09999"),
            CoreError::ArxivNoSource
        ));
        assert!(matches!(
            fail(&base, "2301.00500"),
            CoreError::ArxivHttp(503)
        ));
        assert!(matches!(
            fail(&dead(), "2301.01234"),
            CoreError::ArxivUnreachable
        ));
        assert!(matches!(fail(&base, "what?"), CoreError::BadArxivId));
    }

    /// core-02
    #[test]
    fn a_chinese_title_is_no_arxiv_id() {
        for typed in ["论文", "量子计算", "arxiv.org/abs/论文", "Le café"] {
            assert_eq!(arxiv_id(typed), None, "{typed}");
        }
    }
}
