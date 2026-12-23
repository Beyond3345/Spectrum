//! What Settings › Spelling & grammar and the grammar panel share (session 5d): the local LanguageTool server,
//! and the downloads asked for (dictionaries, LanguageTool), each cancellable and followed while it runs. One
//! [`Languages`] global per app.

use crate::runtime::spawn_tokio;
use gpui_kit::{App, Global, Task};
use spectrum_checkers::LocalServer;
use spectrum_checkers::catalogue::Catalogue;
use spectrum_checkers::install::{self, LanguageToolPins, Progress};
use spectrum_compile::CancelToken;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// A download under way.
pub struct Running {
    pub cancel: CancelToken,
    pub progress: Arc<Progress>,
}

#[derive(Default)]
pub struct Languages {
    server: Option<Arc<LocalServer>>,
    pub languagetool: Option<Running>,
    pub languagetool_error: Option<String>,
    pub dictionaries: HashMap<String, Running>,
    /// Why a dictionary didn't install, until it's tried again.
    pub dictionary_errors: HashMap<String, String>,
    /// Bumped when a download ends, so views read the disk again.
    pub generation: u64,
    ticker: Option<Task<()>>,
}

impl Global for Languages {}

fn data_dir(cx: &App) -> Option<PathBuf> {
    cx.try_global::<crate::shell::Paths>()
        .map(|p| p.0.data_dir.clone())
}

fn state(cx: &mut App) -> &mut Languages {
    if !cx.has_global::<Languages>() {
        cx.set_global(Languages::default());
    }
    cx.global_mut::<Languages>()
}

/// The app's LanguageTool server (started by the first check that needs it).
pub fn server(cx: &mut App) -> Arc<LocalServer> {
    state(cx)
        .server
        .get_or_insert_with(LocalServer::new)
        .clone()
}

/// Spectrum is quitting: ends the LanguageTool server it started, if any, without waiting.
pub fn end_server(cx: &App) {
    if let Some(server) = cx.try_global::<Languages>().and_then(|s| s.server.as_ref()) {
        server.end_for_quit();
    }
}

/// While anything downloads, the windows are drawn again twice a second so progress shows.
fn tick(cx: &mut App) {
    let busy = {
        let s = state(cx);
        s.languagetool.is_some() || !s.dictionaries.is_empty()
    };
    if !busy {
        state(cx).ticker = None;
        return;
    }
    if state(cx).ticker.is_some() {
        return;
    }
    let task = cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            let still = cx.update(|cx| {
                cx.refresh_windows();
                let s = state(cx);
                s.languagetool.is_some() || !s.dictionaries.is_empty()
            });
            if !still {
                break;
            }
        }
        let () = cx.update(|cx| state(cx).ticker = None);
    });
    state(cx).ticker = Some(task);
}

/// Downloads LanguageTool and Java when asked (never on its own); a second ask while it runs does nothing.
pub fn download_languagetool(cx: &mut App) {
    let Some(data) = data_dir(cx) else { return };
    if state(cx).languagetool.is_some() {
        return;
    }
    let running = Running {
        cancel: CancelToken::new(),
        progress: Arc::new(Progress::default()),
    };
    let (cancel, progress) = (running.cancel.clone(), running.progress.clone());
    let server = server(cx);
    {
        let s = state(cx);
        s.languagetool = Some(running);
        s.languagetool_error = None;
    }
    tick(cx);
    cx.spawn(async move |cx| {
        let done = spawn_tokio(async move {
            server.stop().await;
            install::install_languagetool(&data, &LanguageToolPins::bundled(), progress, &cancel)
                .await
                .map_err(|e| e.words())
        })
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
        let () = cx.update(|cx| {
            let s = state(cx);
            s.languagetool = None;
            s.languagetool_error = done.err();
            s.generation += 1;
            cx.refresh_windows();
        });
    })
    .detach();
}

pub fn cancel_languagetool(cx: &mut App) {
    if let Some(r) = &state(cx).languagetool {
        r.cancel.cancel();
    }
}

/// Removes the downloaded LanguageTool and Java (stopping the server first).
pub fn remove_languagetool(cx: &mut App) {
    let Some(data) = data_dir(cx) else { return };
    let server = server(cx);
    cx.spawn(async move |cx| {
        let done = spawn_tokio(async move {
            server.stop().await;
            install::remove_languagetool(&data)
                .await
                .map_err(|e| e.to_string())
        })
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
        let () = cx.update(|cx| {
            let s = state(cx);
            s.languagetool_error = done.err();
            s.generation += 1;
            cx.refresh_windows();
        });
    })
    .detach();
}

/// Downloads a language's dictionary when asked; one download per language at a time.
pub fn download_dictionary(tag: &str, cx: &mut App) {
    let Some(data) = data_dir(cx) else { return };
    let Some(entry) = Catalogue::bundled().entry(tag).cloned() else {
        return;
    };
    if state(cx).dictionaries.contains_key(tag) {
        return;
    }
    let running = Running {
        cancel: CancelToken::new(),
        progress: Arc::new(Progress::default()),
    };
    running
        .progress
        .total
        .store(entry.download_bytes(), Ordering::Relaxed);
    let cancel = running.cancel.clone();
    {
        let s = state(cx);
        s.dictionaries.insert(tag.to_owned(), running);
        s.dictionary_errors.remove(tag);
    }
    tick(cx);
    let tag = tag.to_owned();
    cx.spawn(async move |cx| {
        let done = spawn_tokio(async move {
            install::install_dictionary(&data, &entry, &cancel)
                .await
                .map_err(|e| e.words())
        })
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
        let () = cx.update(|cx| {
            let s = state(cx);
            s.dictionaries.remove(&tag);
            if let Err(err) = done {
                s.dictionary_errors.insert(tag.clone(), err);
            }
            s.generation += 1;
            cx.refresh_windows();
        });
    })
    .detach();
}

/// The download's progress as "12 of 310 MB".
pub fn progress_text(progress: &Progress) -> String {
    let mb = |b: u64| b.div_ceil(1_000_000);
    format!(
        "{} of {} MB",
        progress.done.load(Ordering::Relaxed) / 1_000_000,
        mb(progress.total.load(Ordering::Relaxed))
    )
}

/// A size as Settings shows it: "1.2 MB".
pub fn size_text(bytes: u64) -> String {
    let tenths = bytes.div_ceil(100_000);
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_progress_read_in_megabytes() {
        assert_eq!(size_text(1_214_886), "1.3 MB");
        assert_eq!(size_text(4969), "0.1 MB");
        let p = Progress::default();
        p.done.store(12_500_000, Ordering::Relaxed);
        p.total.store(310_000_000, Ordering::Relaxed);
        assert_eq!(progress_text(&p), "12 of 310 MB");
    }
}
