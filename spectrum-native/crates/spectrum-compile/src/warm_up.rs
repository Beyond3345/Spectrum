//! The Tectonic warm-up, as 2.8's `tectonicWarmUp.js`. The built-in Tectonic downloads each TeX file a document
//! needs the first time one asks for it, one by one: a new install's first compile of a template took six minutes.
//! When Tectonic is the LaTeX Spectrum would use, this compiles a copy of each built-in LaTeX template once, in the
//! temp folder, so the files they need (packages, fonts, biblatex's styles) are in Tectonic's cache before the
//! user's first compile, and downloads Biber, which every one of them needs. It gives way whenever a compile of the
//! user's runs Tectonic, then carries on.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::{
    CancelToken, CompileRequest, CompileStatus, Downloader, EngineDownload, LatexEngine, Toolchain,
};

/// Any of these on the PATH is a TeX installation, which Auto prefers to the built-in Tectonic.
const TEX: [&str; 4] = ["pdflatex", "xelatex", "lualatex", "latexmk"];
/// Tectonic's bundle server: no answer for its name, and there's no connection to prepare anything with.
const RELAY: &str = "relay.fullyjustified.net";

/// What Settings › Engines › LaTeX shows of the warm-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WarmUpState {
    /// Not run, skipped, or it didn't finish (tried again at the next start).
    #[default]
    Idle,
    Preparing,
    /// Tectonic's cache has what the templates need.
    Ready,
}

static STATE: std::sync::Mutex<WarmUpState> = std::sync::Mutex::new(WarmUpState::Idle);

fn set_state(state: WarmUpState) -> WarmUpState {
    *STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = state;
    state
}

/// The warm-up's state now (`Preparing` while it runs).
pub fn warm_up_state() -> WarmUpState {
    *STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The user's Tectonic compiles running now, which the warm-up gives way to.
static TECTONIC_RUNS: LazyLock<watch::Sender<usize>> = LazyLock::new(|| watch::channel(0).0);

tokio::task_local! {
    /// Set around the warm-up's own compiles, which don't count as the user's.
    static WARMING_UP: ();
}

/// Counts one of the user's Tectonic compiles while it's held.
pub(crate) struct TectonicRun(bool);

/// A Tectonic compile starting (the warm-up's own isn't counted).
pub(crate) fn tectonic_run() -> TectonicRun {
    let counted = WARMING_UP.try_with(|()| ()).is_err();
    if counted {
        TECTONIC_RUNS.send_modify(|n| *n += 1);
    }
    TectonicRun(counted)
}

impl Drop for TectonicRun {
    fn drop(&mut self) {
        if self.0 {
            TECTONIC_RUNS.send_modify(|n| *n = n.saturating_sub(1));
        }
    }
}

/// What the last warm-up did, for this Tectonic and these templates.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Marker {
    tectonic: String,
    templates: String,
    #[serde(default)]
    at: u64,
}

/// Whether Tectonic's bundle server's name resolves: the online check the app passes.
pub async fn tectonic_online() -> bool {
    tokio::net::lookup_host((RELAY, 443))
        .await
        .is_ok_and(|mut found| found.next().is_some())
}

/// Warms up the built-in Tectonic's cache, once for each Tectonic version and set of templates (`marker`, a file in
/// the data folder, records it). `templates`: each template's folder and main file in it. Skips when there's no
/// built-in Tectonic, a TeX installation is on the PATH, or `online` says the bundle server can't be reached; a
/// warm-up that fails is tried again at the next start. Answers the state it left.
pub async fn warm_up_tectonic<F, Fut>(
    toolchain: &Toolchain,
    templates: Vec<(PathBuf, PathBuf)>,
    marker: PathBuf,
    online: F,
) -> WarmUpState
where
    F: Fn() -> Fut,
    Fut: Future<Output = bool>,
{
    let engines = &toolchain.engines;
    let Some(tectonic) = engines.built_in("tectonic") else {
        return warm_up_state();
    };
    if TEX.iter().any(|name| engines.find(name).is_some()) {
        return warm_up_state();
    }
    let mut hashed = Vec::new();
    for (root, main) in &templates {
        let id = root.file_name().unwrap_or_default().to_string_lossy();
        hashed.extend_from_slice(id.as_bytes());
        hashed.push(0);
        hashed.extend(std::fs::read(root.join(main)).unwrap_or_default());
        hashed.push(0);
    }
    let key = Marker {
        tectonic: crate::version_of(&tectonic).await.unwrap_or_default(),
        templates: crate::engines::sha256_hex(&hashed),
        at: 0,
    };
    let done = std::fs::read(&marker)
        .ok()
        .and_then(|b| serde_json::from_slice::<Marker>(&b).ok());
    if done.is_some_and(|d| d.tectonic == key.tectonic && d.templates == key.templates) {
        return set_state(WarmUpState::Ready);
    }
    if templates.is_empty() || !online().await {
        return warm_up_state();
    }
    set_state(WarmUpState::Preparing);
    let Ok(scratch) = crate::runner::new_dir(&std::env::temp_dir(), "spectrum-warm-up-") else {
        return set_state(WarmUpState::Idle);
    };
    let mut failed = 0;
    for (root, main) in &templates {
        // every template's bibliography is biblatex's, which Tectonic runs Biber for (without it, it stops before
        // the PDF and the fonts that go in it); asked for again before each, after a download that failed
        if engines.tectonic_biber().is_none()
            && let Some(manifest) = &toolchain.manifest
        {
            let downloader = Downloader::new(engines.clone(), (**manifest).clone());
            if let Err(error) = downloader
                .install(&EngineDownload::Biber, None, &CancelToken::new())
                .await
            {
                tracing::info!(%error, "the warm-up couldn't download Biber");
            }
        }
        let id = root.file_name().unwrap_or_default();
        let folder = scratch.join(id);
        if let Err(error) = copy_dir(root, &folder) {
            tracing::warn!(%error, template = %root.display(), "couldn't copy a template to warm up");
            failed += 1;
            continue;
        }
        let mut request = CompileRequest::new(folder, main.clone(), scratch.join("build"));
        request.engine = LatexEngine::Tectonic;
        // a PDF means TeX found every file it asked for
        if compile_quietly(toolchain, &request).await.is_none() {
            failed += 1;
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    if failed > 0 {
        return set_state(WarmUpState::Idle);
    }
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Err(error) = write_atomic(&marker, &Marker { at, ..key }) {
        tracing::warn!(%error, "couldn't write the warm-up's marker");
    }
    set_state(WarmUpState::Ready)
}

/// One template's compile (its PDF), stopped whenever a compile of the user's starts Tectonic and run again once
/// none is left.
async fn compile_quietly(toolchain: &Toolchain, request: &CompileRequest) -> Option<PathBuf> {
    let mut runs = TECTONIC_RUNS.subscribe();
    loop {
        if runs.wait_for(|n| *n == 0).await.is_err() {
            return None;
        }
        let cancel = CancelToken::new();
        let give_way = async {
            let _ = runs.wait_for(|n| *n > 0).await;
            cancel.cancel();
            std::future::pending::<()>().await;
        };
        let compile = WARMING_UP.scope((), crate::compile(toolchain, request, None, &cancel));
        let outcome = tokio::select! {
            outcome = compile => outcome,
            () = give_way => continue,
        };
        if outcome.status != CompileStatus::Stopped {
            return outcome.pdf;
        }
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn write_atomic(file: &Path, marker: &Marker) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(marker).unwrap_or_default())?;
    std::fs::rename(tmp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_user_s_tectonic_runs_are_counted_and_the_warm_up_s_aren_t() {
        let before = *TECTONIC_RUNS.borrow();
        let run = tectonic_run();
        assert_eq!(*TECTONIC_RUNS.borrow(), before + 1);
        let own = WARMING_UP.scope((), async { tectonic_run() }).await;
        assert_eq!(*TECTONIC_RUNS.borrow(), before + 1);
        drop((run, own));
        assert_eq!(*TECTONIC_RUNS.borrow(), before);
    }
}
