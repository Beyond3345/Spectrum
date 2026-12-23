//! The Update sheet's steps: the signed manifest once a newer version is noticed, the verified download
//! (progress, Cancel), staging, and Restart to Update (flush, hand over, quit).

use futures::StreamExt as _;
use gpui_kit::App;
#[cfg(target_os = "macos")]
use gpui_kit::AppContext as _; // background_spawn for the staging
use spectrum_core::update::{download, manifest};
use tokio_util::sync::CancellationToken;

use super::{Handoff, Stage, Updates, current, not_now};

fn with(cx: &mut App, f: impl FnOnce(&mut Updates)) {
    if cx.try_global::<Updates>().is_some() {
        f(cx.global_mut::<Updates>());
        cx.refresh_windows();
    }
}

fn stage(stage: Stage, cx: &mut App) {
    with(cx, |u| u.stage = stage);
}

/// The download ended without an update to start: a version that came out meanwhile takes its place.
fn stopped(ended: Stage, cx: &mut App) {
    stage(ended, cx);
    fetch_release(false, cx);
}

/// Fetches and verifies the noticed version's `latest.json`, once a run (or again with `retry`, when
/// the sheet opens without it). Without one, or with a bad signature, the sheet offers the release page.
pub(super) fn fetch_release(retry: bool, cx: &mut App) {
    let Some(u) = cx.try_global::<Updates>() else {
        return;
    };
    let Some(version) = u.check.notice(&current()) else {
        return;
    };
    let have = u.release.as_ref().is_some_and(|r| r.version == version);
    let asked = u.asked_for.as_ref() == Some(&version);
    // an older version's download, or its restart, is finished with first
    if have || (asked && !retry) || u.stage.is_under_way() {
        return;
    }
    let url = manifest::manifest_url(&u.url);
    with(cx, |u| {
        u.asked_for = Some(version.clone());
        u.stage = Stage::Checking;
        u.release = None;
    });
    cx.spawn(async move |cx| {
        let fetched =
            crate::runtime::spawn_tokio(
                async move { manifest::fetch_release(&url, &current()).await },
            )
            .await;
        cx.update(|cx| {
            let (release, why) = match fetched {
                Ok(Ok(release)) if release.version == version => (Some(release), None),
                Ok(Ok(release)) => (
                    None,
                    Some(spectrum_ui::tr_fill(
                        cx,
                        spectrum_i18n::shell::Key::SignedUpdateFor,
                        &[("signed", &release.version), ("version", &version)],
                    )),
                ),
                Ok(Err(err)) => {
                    tracing::warn!(%err, "the update manifest wasn't used");
                    (None, Some(err.words()))
                }
                Err(err) => (None, Some(err.to_string())),
            };
            with(cx, |u| {
                // a later version is asked for by now, or this one is in already
                if u.asked_for.as_ref() != Some(&version) || u.stage != Stage::Checking {
                    return;
                }
                u.stage = match &why {
                    None => Stage::Ready,
                    Some(why) => Stage::PageOnly(why.clone()),
                };
                u.release = release;
            });
        });
    })
    .detach();
}

/// Opens the Update sheet (the pill, Home's Update), fetching the manifest if it isn't here.
pub fn open_sheet(cx: &mut App) {
    with(cx, |u| u.open = true);
    fetch_release(true, cx);
}

/// Closes the sheet; a download carries on.
pub fn close_sheet(cx: &mut App) {
    with(cx, |u| u.open = false);
}

/// "Skip 3.1.0": hidden everywhere until a later version, and the sheet closes.
pub fn skip(cx: &mut App) {
    let Some((version, _, _)) = super::sheet_state(cx) else {
        return;
    };
    cancel_download(cx);
    not_now(&version, cx);
    close_sheet(cx);
}

/// Cancel: the download stops and keeps what it has for the next try.
pub fn cancel_download(cx: &mut App) {
    if let Some(cancel) = cx.try_global::<Updates>().and_then(|u| u.cancel.clone()) {
        cancel.cancel();
    }
}

/// "Download & Update": the verified download, then (macOS) unpacked beside the app, ready to restart.
pub fn download_and_update(cx: &mut App) {
    let Some((_, Some(release), Stage::Ready | Stage::Failed(_))) = super::sheet_state(cx) else {
        return;
    };
    #[cfg(target_os = "macos")]
    let target = match std::env::current_exe()
        .map_err(|e| e.to_string())
        .and_then(|exe| spectrum_core::update::macos::can_self_update(&exe).map_err(|e| e.words()))
    {
        Ok(target) => target,
        Err(why) => return stage(Stage::Ineligible(why), cx),
    };
    let dir = cx.global::<Updates>().dir.clone();
    let cancel = CancellationToken::new();
    let total = release.asset.size;
    with(cx, |u| {
        u.cancel = Some(cancel.clone());
        u.stage = Stage::Downloading { done: 0, total };
    });
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<(u64, u64)>();
    cx.spawn(async move |cx| {
        let fetched = {
            let (release, dir) = (release.clone(), dir.clone());
            crate::runtime::spawn_tokio(async move {
                download::download(&release.asset, &release.version, &dir, &cancel, |a, b| {
                    let _ = tx.unbounded_send((a, b));
                })
                .await
            })
        };
        let progress = {
            let cx = cx.clone();
            async move {
                let mut shown = None;
                while let Some((done, total)) = rx.next().await {
                    // one redraw a percent
                    let pc = done.saturating_mul(100) / total.max(1);
                    if shown != Some(pc) {
                        shown = Some(pc);
                        cx.update(|cx| {
                            with(cx, |u| {
                                if matches!(u.stage, Stage::Downloading { .. }) {
                                    u.stage = Stage::Downloading { done, total };
                                }
                            });
                        });
                    }
                }
            }
        };
        let (fetched, ()) = futures::join!(fetched, progress);
        let file = match fetched {
            Ok(Ok(file)) => file,
            Ok(Err(download::DownloadError::Cancelled)) => {
                cx.update(|cx| stopped(Stage::Ready, cx));
                return;
            }
            Ok(Err(err)) => {
                cx.update(|cx| stopped(Stage::Failed(err.words()), cx));
                return;
            }
            Err(err) => {
                cx.update(|cx| stopped(Stage::Failed(err.to_string()), cx));
                return;
            }
        };
        #[cfg(target_os = "macos")]
        let staged = cx
            .background_spawn(async move {
                spectrum_core::update::macos::prepare(&file, &target, &dir, &release.version)
                    .map(Handoff::Bundle)
                    .map_err(|e| e.words())
            })
            .await;
        #[cfg(not(target_os = "macos"))]
        let staged: Result<Handoff, String> = Ok(Handoff::Setup(file));
        cx.update(|cx| {
            with(cx, |u| u.cancel = None);
            match staged {
                Ok(handoff) => stage(Stage::Restart(handoff), cx),
                Err(why) => stopped(Stage::Failed(why), cx),
            }
        });
    })
    .detach();
}

/// Hands over to the macOS helper or the Windows setup.
fn hand_off(handoff: &Handoff) -> std::io::Result<()> {
    match handoff {
        #[cfg(target_os = "macos")]
        Handoff::Bundle(staged) => spectrum_core::update::macos::hand_off(staged),
        #[cfg(windows)]
        Handoff::Setup(setup) => spectrum_core::update::windows::hand_off(setup),
        #[cfg(not(windows))]
        Handoff::Setup(_) => Err(std::io::Error::other("the setup runs on Windows only")),
    }
}

/// "Restart to Update": every changed file is written first (as quitting does); if one can't be, it
/// says so and stays. Then the helper or setup starts and Spectrum quits. Call it deferred.
pub fn restart_to_update(cx: &mut App) {
    // Prevent a double-click on "Restart to Update" from spawning two setup processes.
    static LAUNCHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some((_, _, Stage::Restart(handoff))) = super::sheet_state(cx) else {
        return;
    };
    if LAUNCHING.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    let failed = crate::quit::flush_all(cx);
    if !failed.is_empty() {
        LAUNCHING.store(false, std::sync::atomic::Ordering::Release);
        tracing::error!(?failed, "update stopped: changes weren't saved");
        let detail = crate::quit::failure_text(
            &failed,
            spectrum_i18n::shell::Key::StillOpenUpdating,
            spectrum_ui::locale(cx),
        );
        let window = cx
            .active_window()
            .or_else(|| cx.windows().into_iter().next());
        if let Some(window) = window {
            let _ = window.update(cx, |_, window, cx| {
                crate::quit::not_saved_dialog(&detail, window, cx);
            });
        }
        return;
    }
    if let Err(err) = hand_off(&handoff) {
        LAUNCHING.store(false, std::sync::atomic::Ordering::Release);
        tracing::error!(%err, "can't start the update");
        stage(
            Stage::Failed(spectrum_ui::tr_fill(
                cx,
                spectrum_i18n::shell::Key::CouldntStartUpdate,
                &[("reason", &err)],
            )),
            cx,
        );
        return;
    }
    cx.quit();
}
