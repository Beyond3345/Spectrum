//! Spectrum's Biber, downloaded when a Tectonic compile of a biblatex document needs it, as 2.8's `fetchBiber`:
//! what the download is doing goes to the status line, and a Stop doesn't wait for it (the download carries on for
//! the next compile).

use std::path::PathBuf;

use tokio::sync::mpsc;

use super::super::{CompileEvent, Job, LatexEngine};
use crate::{CancelToken, DownloadEvent, Downloader, EngineDownload};

/// One Biber download at a time in this process: a compile that asks while one runs waits for it and then finds
/// it installed.
static FETCHING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The status line while `received` of `total` bytes are in: the percentage, then the unpacking.
pub(crate) fn status_text(size_mb: Option<u64>, received: u64, total: Option<u64>) -> String {
    let doing = size_mb.map_or_else(
        || "Downloading Biber…".to_owned(),
        |mb| format!("Downloading Biber ({mb} MB)…"),
    );
    match total.filter(|&t| t > 0) {
        Some(total) if received >= total => "Setting up Biber…".to_owned(),
        Some(total) => format!("{doing} {}%", received * 100 / total),
        None => doing,
    }
}

/// The Biber a compile runs Tectonic with: Spectrum's own, which Tectonic runs for any biblatex document, so it is
/// downloaded first when it isn't there yet. `None` for another engine.
pub(super) async fn biber_for(
    job: &mut Job<'_>,
    engine: LatexEngine,
    tex: &str,
) -> Option<PathBuf> {
    if engine != LatexEngine::Tectonic {
        return None;
    }
    match job.tools.engines.tectonic_biber() {
        None if super::command::needs_biber(tex) => fetch(job).await,
        found => found,
    }
}

/// The Biber, downloaded now, or `None` when there's no manifest, it couldn't be downloaded (offline, say; the log
/// says why) or the compile was stopped meanwhile.
async fn fetch(job: &mut Job<'_>) -> Option<PathBuf> {
    let manifest = job.tools.manifest.clone()?;
    let version = manifest.biber.version.clone();
    let size = manifest.biber.asset().and_then(|a| a.size);
    // as 2.8 rounds it
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a download's size in whole megabytes"
    )]
    let size_mb = size.map(|s| (s as f64 / 1e6).round() as u64);
    let what = size_mb.map_or_else(String::new, |mb| format!(" ({mb} MB)"));
    job.note(&format!(
        "[spectrum note] This document’s bibliography uses biblatex, which the built-in Tectonic runs with Biber. Downloading Biber {version}{what} first, once."
    ));
    job.sink
        .event(CompileEvent::Status(status_text(size_mb, 0, None)));
    let (tx, mut rx) = mpsc::unbounded_channel::<DownloadEvent>();
    let engines = job.tools.engines.clone();
    let download = tokio::spawn(async move {
        let _one = FETCHING.lock().await;
        Downloader::new(engines, (*manifest).clone())
            .install(&EngineDownload::Biber, Some(tx), &CancelToken::new())
            .await
    });
    let mut shown = None;
    let result = {
        let mut download = std::pin::pin!(download);
        loop {
            tokio::select! {
                biased;
                () = job.cancel.cancelled() => break None,
                Some(event) = rx.recv() => {
                    let text = status_text(size_mb, event.received, event.total.or(size));
                    if shown.as_ref() != Some(&text) {
                        job.sink.event(CompileEvent::Status(text.clone()));
                        shown = Some(text);
                    }
                }
                joined = &mut download => break Some(joined),
            }
        }
    };
    job.sink.event(CompileEvent::Status(String::new()));
    match result? {
        Ok(Ok(biber)) => {
            job.note(&format!("[spectrum note] Downloaded Biber {version}."));
            Some(biber)
        }
        Ok(Err(error)) => {
            job.note(&format!("[spectrum] Couldn’t download Biber: {error}"));
            None
        }
        Err(error) => {
            tracing::warn!(%error, "the Biber download stopped");
            job.note("[spectrum] Couldn’t download Biber.");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_counts_up_then_sets_up() {
        assert_eq!(status_text(Some(12), 0, None), "Downloading Biber (12 MB)…");
        assert_eq!(
            status_text(Some(12), 40, Some(100)),
            "Downloading Biber (12 MB)… 40%"
        );
        assert_eq!(status_text(Some(12), 100, Some(100)), "Setting up Biber…");
        assert_eq!(status_text(None, 1, Some(4)), "Downloading Biber… 25%");
    }
}
