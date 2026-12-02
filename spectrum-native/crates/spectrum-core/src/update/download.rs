//! The update's download (U13): streamed by Spectrum itself into `<data_dir>/updates`, so it carries no
//! browser quarantine (macOS) or Mark of the Web (Windows). A stopped download resumes from its
//! `staging-<version>.part`; the whole file's SHA-256 must match the manifest's before it's renamed to
//! its own name and used. A mismatch deletes it.

use std::fs::{self, File, OpenOptions};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sha2::{Digest as _, Sha256};
use tokio_util::sync::CancellationToken;

use super::Version;
use super::manifest::{Asset, MAX_ASSET};
use crate::net;

/// Staging files older than this are cleared at start.
pub const STALE: Duration = Duration::from_hours(24);
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Why a download stopped. Display is the user's copy.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DownloadError {
    #[error("The download stopped: {0}. It picks up where it left off.")]
    Unreachable(String),
    #[error("GitHub answered oddly ({0}).")]
    Answer(u16),
    #[error("The download was larger than the release said, so it was deleted.")]
    TooLarge,
    #[error("The download didn’t match its SHA-256 checksum, so it was deleted.")]
    Mismatch,
    #[error("The download was paused. It picks up where it left off.")]
    Cancelled,
    #[error("Spectrum couldn’t save the download: {0}")]
    Io(String),
}

impl DownloadError {
    /// The user's copy (Display) in the UI's language; Display stays English for the logs.
    pub fn words(&self) -> String {
        use crate::notices::Key as K;
        use crate::{notice_fill as fill, notice_text as t};
        match self {
            Self::Unreachable(error) => fill(K::DownloadStopped, &[("error", error)]),
            Self::Answer(status) => fill(K::GithubAnswer, &[("status", status)]),
            Self::TooLarge => t(K::DownloadTooLarge).to_owned(),
            Self::Mismatch => t(K::DownloadMismatch).to_owned(),
            Self::Cancelled => t(K::DownloadPaused).to_owned(),
            Self::Io(error) => fill(K::DownloadNotSaved, &[("error", error)]),
        }
    }
}

#[allow(clippy::needless_pass_by_value)] // map_err hands the error over
fn io(e: std::io::Error) -> DownloadError {
    DownloadError::Io(e.to_string())
}

/// The updates folder: `<data_dir>/updates`.
pub fn updates_dir(paths: &crate::AppPaths) -> PathBuf {
    paths.data_dir.join("updates")
}

/// The download's own name: the URL's last part when it is a plain file name.
fn file_name(url: &str, version: &Version) -> String {
    url.rsplit('/')
        .next()
        .map(|n| n.split(['?', '#']).next().unwrap_or(""))
        .filter(|n| {
            !n.is_empty()
                && !n.starts_with('.')
                && n.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
        .map_or_else(|| format!("update-{version}"), str::to_owned)
}

/// The SHA-256 of `path`, lowercase hex.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .fold(String::with_capacity(64), |mut s, b| {
            use std::fmt::Write as _;
            let _ = write!(s, "{b:02x}");
            s
        }))
}

async fn hash_of(path: PathBuf) -> Result<String, DownloadError> {
    tokio::task::spawn_blocking(move || sha256_file(&path))
        .await
        .map_err(|e| DownloadError::Io(e.to_string()))?
        .map_err(io)
}

/// Downloads `asset` for `version` into `dir`, telling `progress(bytes so far, total)`, and returns
/// the verified file. Cancelled through `cancel`, it keeps what it has for the next try. Run on Tokio.
pub async fn download(
    asset: &Asset,
    version: &Version,
    dir: &Path,
    cancel: &CancellationToken,
    mut progress: impl FnMut(u64, u64),
) -> Result<PathBuf, DownloadError> {
    if asset.size == 0 || asset.size > MAX_ASSET {
        return Err(DownloadError::TooLarge);
    }
    fs::create_dir_all(dir).map_err(io)?;
    let ready = dir.join(file_name(&asset.url, version));
    if ready.is_file() {
        if hash_of(ready.clone()).await? == asset.sha256 {
            progress(asset.size, asset.size);
            return Ok(ready);
        }
        fs::remove_file(&ready).map_err(io)?;
    }
    let part = dir.join(format!("staging-{version}.part"));
    let mut have = fs::metadata(&part).map_or(0, |m| m.len());
    if have > asset.size {
        fs::remove_file(&part).map_err(io)?;
        have = 0;
    }
    if have < asset.size {
        have = fetch(asset, &part, have, cancel, &mut progress).await?;
    }
    if have != asset.size {
        return Err(DownloadError::Unreachable(
            "the connection closed early".into(),
        ));
    }
    if hash_of(part.clone()).await? != asset.sha256 {
        let _ = fs::remove_file(&part);
        return Err(DownloadError::Mismatch);
    }
    fs::rename(&part, &ready).map_err(io)?;
    progress(asset.size, asset.size);
    Ok(ready)
}

/// Streams the rest of `asset` into `part`, which holds `have` bytes; returns how many it holds now.
async fn fetch(
    asset: &Asset,
    part: &Path,
    have: u64,
    cancel: &CancellationToken,
    progress: &mut impl FnMut(u64, u64),
) -> Result<u64, DownloadError> {
    let unreachable = |e: reqwest::Error| DownloadError::Unreachable(e.to_string());
    let client = net::http_client()
        .connect_timeout(READ_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .user_agent("Spectrum")
        .build()
        .map_err(unreachable)?;
    let mut request = client.get(&asset.url);
    if have > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={have}-"));
    }
    let Some(sent) = cancel.run_until_cancelled(request.send()).await else {
        return Err(DownloadError::Cancelled);
    };
    let mut res = sent.map_err(unreachable)?;
    let resumed = have > 0 && res.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    if !resumed && res.status() != reqwest::StatusCode::OK {
        if res.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
            let _ = fs::remove_file(part);
        }
        return Err(DownloadError::Answer(res.status().as_u16()));
    }
    // 200 to a range: the server starts again from the first byte
    let mut got = if resumed { have } else { 0 };
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(resumed)
        .truncate(!resumed)
        .open(part)
        .map_err(io)?;
    progress(got, asset.size);
    loop {
        let Some(chunk) = cancel.run_until_cancelled(res.chunk()).await else {
            file.flush().map_err(io)?;
            return Err(DownloadError::Cancelled);
        };
        let Some(chunk) = chunk.map_err(unreachable)? else {
            break;
        };
        got += chunk.len() as u64;
        if got > asset.size {
            drop(file);
            let _ = fs::remove_file(part);
            return Err(DownloadError::TooLarge);
        }
        file.write_all(&chunk).map_err(io)?;
        progress(got, asset.size);
    }
    file.flush().map_err(io)?;
    Ok(got)
}

/// Clears what earlier updates left in `dir` more than [`STALE`] ago (start-up; blocking).
pub fn sweep(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > STALE);
        if !old {
            continue;
        }
        let path = entry.path();
        let removed = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        if let Err(err) = removed {
            tracing::warn!(%err, path = %path.display(), "can't clear an old update file");
        }
    }
}

#[cfg(test)]
mod tests;
