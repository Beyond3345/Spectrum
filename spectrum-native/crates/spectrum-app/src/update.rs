//! The update notice (U1–U7; Blueprint 14's entry points): asks GitHub at start and then every few
//! minutes whether the kept answer is due (`spectrum_core::update`: kept 6 h, a failure retried after
//! 30 min), and shows a newer version as a calm sage pill before Compile and a slim banner above Home's
//! projects. Both open the Update sheet (U9–U13, [`sheet`]): the release's signed manifest, What's new,
//! the verified download with its progress, Skip, Release page, and Restart to Update, which writes every
//! changed file and hands over to the macOS helper or the Windows setup before quitting. The banner's
//! "Later" hides it from Home for a day.

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::{
    AnyElement, App, AppContext as _, FontWeight, Global, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use spectrum_core::UserNotice;
use spectrum_core::update::manifest::Release;
use spectrum_core::update::{self, UpdateCheck, Version, download};
use spectrum_i18n::shell::Key as K;
use spectrum_theme::{SpectrumTheme, ToolbarSlot};
use spectrum_ui::{IconName, Tone, icon, show_notice, tip, tr, tr_fill};
use tokio_util::sync::CancellationToken;

mod flow;
mod sheet;

pub use flow::{
    cancel_download, close_sheet, download_and_update, open_sheet, restart_to_update, skip,
};
pub use sheet::sheet;

/// How often the kept answer is looked at; the network is asked only when it is due.
const TICK: Duration = Duration::from_mins(5);

/// What the app knows of the newest release, for the pill, the banner and the sheet.
pub struct Updates {
    check: UpdateCheck,
    file: PathBuf,
    url: String,
    settings_file: PathBuf,
    /// `<data_dir>/updates`, where downloads and stages go.
    dir: PathBuf,
    /// The verified manifest of the version noticed, once fetched.
    release: Option<Release>,
    /// The version whose manifest was last asked for this run.
    asked_for: Option<Version>,
    /// Whether the Update sheet is open, and where the update is.
    open: bool,
    stage: Stage,
    cancel: Option<CancellationToken>,
}

impl Updates {
    fn new(
        check: UpdateCheck,
        file: PathBuf,
        url: String,
        settings_file: PathBuf,
        dir: PathBuf,
    ) -> Self {
        Self {
            check,
            file,
            url,
            settings_file,
            dir,
            release: None,
            asked_for: None,
            open: false,
            stage: Stage::Checking,
            cancel: None,
        }
    }
}

/// Where the update is, as the sheet shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// Fetching the signed manifest.
    Checking,
    /// Verified, not downloaded yet.
    Ready,
    /// No usable manifest: the release page only (why).
    PageOnly(String),
    /// This copy can't replace itself (why: a disk image, a read-only folder).
    Ineligible(String),
    Downloading {
        done: u64,
        total: u64,
    },
    /// Downloaded, verified and staged.
    Restart(Handoff),
    Failed(String),
}

impl Stage {
    /// Downloading or staged: the sheet stays with the version it is about, though a later one is out.
    fn is_under_way(&self) -> bool {
        matches!(self, Self::Downloading { .. } | Self::Restart(_))
    }
}

/// What Restart to Update hands over to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handoff {
    /// The macOS helper swaps this bundle for the staged one.
    #[cfg(target_os = "macos")]
    Bundle(update::macos::Staged),
    /// The Windows setup, run with `--update --pid --silent`.
    Setup(PathBuf),
}

impl Global for Updates {}

/// This copy's version.
pub fn current() -> Version {
    Version::parse(crate::VERSION).unwrap_or(Version {
        major: 0,
        minor: 0,
        patch: 0,
        pre: Vec::new(),
    })
}

/// The address asked: `$SPECTRUM_UPDATE_URL` (a stand-in server), else GitHub's `releases/latest`.
fn latest_url() -> String {
    std::env::var("SPECTRUM_UPDATE_URL").unwrap_or_else(|_| update::latest_url())
}

/// Says why the last update didn't apply, once, when Setup had to leave the version there was (Windows: nobody sees
/// a silent setup).
pub fn tell_failure(paths: &spectrum_core::AppPaths, window: &mut gpui_kit::Window, cx: &mut App) {
    let Some(reason) = update::windows::take_failure(paths) else {
        return;
    };
    tracing::error!(%reason, "the last update wasn't installed");
    let title = spectrum_ui::tr(cx, spectrum_i18n::shell::Key::UpdateNotInstalled);
    let notice = spectrum_core::UserNotice::new(title, reason);
    spectrum_ui::show_notice(window, cx, &notice, spectrum_ui::Tone::Error);
}

/// Starts the checks: one now, then whenever the kept answer is due, while Settings › System &
/// Network › "Tell me when a newer Spectrum is out" is on (off: nothing is asked).
pub fn start(paths: &spectrum_core::AppPaths, cx: &mut App) {
    let file = update::check_file(paths);
    let dir = download::updates_dir(paths);
    cx.set_global(Updates::new(
        update::load_check(&file),
        file,
        latest_url(),
        paths.settings_file(),
        dir.clone(),
    ));
    // what an update more than a day ago left
    cx.background_spawn(async move { download::sweep(&dir) })
        .detach();
    cx.spawn(async move |cx| {
        loop {
            let (file, url, settings_file) = cx.update(|cx| {
                let u = cx.global::<Updates>();
                (u.file.clone(), u.url.clone(), u.settings_file.clone())
            });
            let on = cx
                .background_spawn(async move {
                    spectrum_core::settings::load_app_settings(&settings_file)
                        .map_or(true, |s| s.update_check)
                })
                .await;
            if on {
                let asked = crate::runtime::spawn_tokio(async move {
                    update::check(&file, &url, update::now_ms(), false).await
                })
                .await;
                match asked {
                    Ok(outcome) => {
                        if let Some(err) = &outcome.error {
                            tracing::info!(%err, "update check failed");
                        }
                        cx.update(|cx| {
                            set(outcome.check, cx);
                            flow::fetch_release(false, cx);
                        });
                    }
                    Err(err) => tracing::warn!(%err, "update check didn't run"),
                }
            }
            cx.background_executor().timer(TICK).await;
        }
    })
    .detach();
}

fn set(check: UpdateCheck, cx: &mut App) {
    match cx.try_global::<Updates>() {
        Some(u) if u.check != check => cx.global_mut::<Updates>().check = check,
        _ => return,
    }
    cx.refresh_windows();
}

/// The version the pill offers, if any.
pub fn notice(cx: &App) -> Option<Version> {
    cx.try_global::<Updates>()?.check.notice(&current())
}

/// The version Home's banner offers now, if any.
pub fn banner_version(cx: &App) -> Option<Version> {
    cx.try_global::<Updates>()?
        .check
        .banner(&current(), update::now_ms())
}

/// Opens `version`'s release page in the default browser (2.8.1's link didn't open).
pub fn open_release_page(version: &Version, cx: &mut App) {
    cx.open_url(&version.release_page());
}

/// "Not now": that version is hidden everywhere until a later one is out.
pub fn not_now(version: &Version, cx: &mut App) {
    keep(cx, {
        let version = version.clone();
        move |file| update::hide(file, &version)
    });
}

/// Home's "Later": the banner hides for a day; the pill stays.
pub fn later(version: &Version, cx: &mut App) {
    keep(cx, {
        let version = version.clone();
        move |file| update::later(file, &version, update::now_ms())
    });
}

fn keep(cx: &mut App, f: impl FnOnce(&std::path::Path) -> UpdateCheck + Send + 'static) {
    let Some(file) = cx.try_global::<Updates>().map(|u| u.file.clone()) else {
        return;
    };
    let task = cx.background_spawn(async move { f(&file) });
    cx.spawn(async move |cx| {
        let check = task.await;
        cx.update(|cx| set(check, cx));
    })
    .detach();
}

/// "Check for updates" (palette, About, the app menu): asks now, whatever the setting, and says what
/// it found.
pub fn check_now(window: &mut Window, cx: &mut App) {
    let Some((file, url)) = cx
        .try_global::<Updates>()
        .map(|u| (u.file.clone(), u.url.clone()))
    else {
        return;
    };
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let asked = crate::runtime::spawn_tokio(async move {
            update::check(&file, &url, update::now_ms(), true).await
        })
        .await;
        cx.update(|cx| {
            let (notice, tone) = match asked {
                Ok(mut outcome) => {
                    let newer = outcome.check.latest().filter(|v| v.notifies(&current()));
                    // asked for: a hidden version shows again
                    if newer.is_some() && outcome.check.hidden.take().is_some() {
                        keep(cx, |file| update::update_check(file, |c| c.hidden = None));
                    }
                    set(outcome.check, cx);
                    flow::fetch_release(false, cx);
                    match (newer, outcome.error) {
                        (Some(v), _) => (
                            UserNotice::new(
                                tr_fill(cx, K::UpdateOut, &[("version", &v)]),
                                tr_fill(
                                    cx,
                                    K::UpdateOutDetail,
                                    &[("current", &current()), ("version", &v)],
                                ),
                            ),
                            Tone::Success,
                        ),
                        (None, Some(err)) => (
                            UserNotice::new(tr(cx, K::CouldntCheckUpdates), err.words()),
                            Tone::Error,
                        ),
                        (None, None) => (
                            UserNotice::new(
                                tr(cx, K::UpToDate),
                                tr_fill(cx, K::UpToDateDetail, &[("version", &current())]),
                            ),
                            Tone::Info,
                        ),
                    }
                }
                Err(err) => (
                    UserNotice::new(tr(cx, K::CouldntCheckUpdates), err.to_string()),
                    Tone::Error,
                ),
            };
            let _ = handle.update(cx, |_, window, cx| show_notice(window, cx, &notice, tone));
        });
    })
    .detach();
}

/// The title bar's sage `↑ v3.1.0` pill (before Compile); it opens the Update sheet.
pub fn pill(theme: &SpectrumTheme, cx: &App) -> Option<AnyElement> {
    let version = notice(cx)?;
    let calm = theme.toolbar(ToolbarSlot::Diagram);
    let label = div()
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(22.))
        .px(px(9.))
        .rounded_full()
        .bg(calm.fg.opacity(0.16))
        .border_1()
        .border_color(calm.fg.opacity(0.35))
        .text_color(calm.text)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(icon(IconName::ArrowUp, 12., calm.text))
        .child(format!("v{version}"));
    Some(
        div()
            .id("update-pill-slot")
            .occlude()
            .flex_none()
            .cursor_pointer()
            .tooltip(tip(tr(cx, K::NewerSpectrumOut)))
            .on_click(|_, _, cx| open_sheet(cx))
            .child(label)
            .into_any_element(),
    )
}

/// Home's slim banner above the projects: "Spectrum 3.1.0 is ready", Later and Update.
pub fn banner(theme: &SpectrumTheme, cx: &App) -> Option<AnyElement> {
    let version = banner_version(cx)?;
    let calm = theme.toolbar(ToolbarSlot::Diagram);
    let later_v = version.clone();
    let have = match release_of(cx, &version) {
        Some(r) => tr_fill(
            cx,
            K::YouHaveVerified,
            &[
                ("current", &current()),
                ("size", &sheet::megabytes(r.asset.size)),
            ],
        ),
        None => tr_fill(cx, K::YouHaveReleasePage, &[("current", &current())]),
    };
    Some(
        div()
            .id("update-banner")
            .mx(px(16.))
            .mt(px(12.))
            .px(px(13.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(px(12.))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex_none()
                    .size(px(28.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(calm.fg.opacity(0.14))
                    .child(icon(IconName::ArrowUp, 15., calm.fg)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text)
                            .child(tr_fill(cx, K::UpdateReady, &[("version", &version)])),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_secondary)
                            .child(have),
                    ),
            )
            .child(
                crate::tags::tag(
                    "update-later",
                    tr(cx, K::Later),
                    crate::tags::Look::Plain,
                    theme,
                )
                .tooltip(tip(tr(cx, K::HideForADay)))
                .on_click(move |_, _, cx| later(&later_v, cx)),
            )
            .child(
                spectrum_ui::PillButton::primary("update-open", tr(cx, K::UpdateButton))
                    .on_click(|_, _, cx| open_sheet(cx)),
            )
            .into_any_element(),
    )
}

/// For tests and snapshots: what the app knows, as if a check had answered.
pub fn set_for_test(check: UpdateCheck, cx: &mut App) {
    if cx.try_global::<Updates>().is_none() {
        let tmp = std::env::temp_dir();
        cx.set_global(Updates::new(
            UpdateCheck::default(),
            tmp.join("spectrum-test-update-check.json"),
            String::new(),
            PathBuf::new(),
            tmp.join("spectrum-test-updates"),
        ));
    }
    set(check, cx);
}

/// For tests and snapshots: the sheet open on `release` at `stage` (no network).
pub fn show_sheet_for_test(release: Option<Release>, stage: Stage, cx: &mut App) {
    let mut check = cx
        .try_global::<Updates>()
        .map(|u| u.check.clone())
        .unwrap_or_default();
    if let Some(r) = &release {
        check.version = r.version.to_string();
    }
    set_for_test(check, cx);
    let u = cx.global_mut::<Updates>();
    u.asked_for = release.as_ref().map(|r| r.version.clone());
    u.release = release;
    u.stage = stage;
    u.open = true;
    cx.refresh_windows();
}

/// The verified release for `version`, when its manifest has been read.
fn release_of(cx: &App, version: &Version) -> Option<Release> {
    cx.try_global::<Updates>()?
        .release
        .clone()
        .filter(|r| &r.version == version)
}

/// The open sheet's version, its verified release (if read) and the stage; `None` while it's closed.
pub fn sheet_state(cx: &App) -> Option<(Version, Option<Release>, Stage)> {
    let u = cx.try_global::<Updates>()?;
    if !u.open {
        return None;
    }
    let held = u.release.as_ref().map(|r| r.version.clone());
    let version = if u.stage.is_under_way() {
        held.or_else(|| u.check.notice(&current()))
    } else {
        u.check.notice(&current()).or(held)
    }?;
    Some((version.clone(), release_of(cx, &version), u.stage.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui_kit::test]
    fn the_release_page_opens_at_the_exact_tag(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| open_release_page(&Version::parse("3.1.0").unwrap(), cx));
        assert_eq!(
            cx.opened_url().as_deref(),
            Some("https://github.com/Beyond3345/Spectrum/releases/tag/v3.1.0")
        );
    }

    #[gpui_kit::test]
    fn the_pill_shows_a_newer_version_until_hidden(cx: &mut gpui_kit::TestAppContext) {
        let newer = Version {
            minor: current().minor + 1,
            pre: Vec::new(),
            ..current()
        };
        cx.update(|cx| {
            assert_eq!(notice(cx), None);
            set_for_test(
                UpdateCheck {
                    checked_at: Some(update::now_ms()),
                    version: newer.to_string(),
                    ..UpdateCheck::default()
                },
                cx,
            );
            assert_eq!(notice(cx), Some(newer.clone()));
            assert_eq!(banner_version(cx), Some(newer.clone()));
            let mut hidden = cx.global::<Updates>().check.clone();
            hidden.hidden = Some(newer.to_string());
            set(hidden, cx);
            assert_eq!(notice(cx), None);
        });
    }

    #[gpui_kit::test]
    fn a_second_new_version_takes_the_first_ones_place(cx: &mut gpui_kit::TestAppContext) {
        cx.executor().allow_parking();
        crate::runtime::init().unwrap();
        let version = |patch| Version {
            minor: current().minor + 1,
            patch,
            pre: Vec::new(),
            ..current()
        };
        let first = Release {
            version: version(1),
            published_at: None,
            notes: Vec::new(),
            asset: spectrum_core::update::manifest::Asset {
                url: "https://github.com/x/a.tar.gz".into(),
                sha256: "ab".repeat(32),
                size: 1,
            },
        };
        let check = || UpdateCheck {
            version: version(2).to_string(),
            ..UpdateCheck::default()
        };
        for at in [Stage::Ready, Stage::Failed("no".into())] {
            cx.update(|cx| {
                show_sheet_for_test(Some(first.clone()), at, cx);
                set_for_test(check(), cx);
                flow::fetch_release(false, cx);
                assert_eq!(
                    sheet_state(cx),
                    Some((version(2), None, Stage::Checking)),
                    "the later version is asked for"
                );
            });
            // there is no address to fetch, so it ends at once; the test never ends before it
            for _ in 0..500 {
                cx.run_until_parked();
                if !cx.update(|cx| matches!(sheet_state(cx), Some((_, _, Stage::Checking)))) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let ended = cx.update(|cx| sheet_state(cx));
            assert!(matches!(ended, Some((_, None, Stage::PageOnly(_)))));
        }
        // one that is downloading is finished with first, under its own name
        let busy = Stage::Downloading { done: 0, total: 1 };
        cx.update(|cx| {
            show_sheet_for_test(Some(first.clone()), busy.clone(), cx);
            set_for_test(check(), cx);
            flow::fetch_release(true, cx);
            assert_eq!(
                sheet_state(cx),
                Some((version(1), Some(first.clone()), busy))
            );
        });
    }

    #[gpui_kit::test]
    fn skip_hides_the_version_and_closes_the_sheet(cx: &mut gpui_kit::TestAppContext) {
        let newer = Version {
            minor: current().minor + 1,
            pre: Vec::new(),
            ..current()
        };
        let release = Release {
            version: newer.clone(),
            published_at: None,
            notes: vec!["New".into()],
            asset: spectrum_core::update::manifest::Asset {
                url: "https://github.com/x/a.tar.gz".into(),
                sha256: "ab".repeat(32),
                size: 1,
            },
        };
        cx.update(|cx| {
            set_for_test(
                UpdateCheck {
                    version: newer.to_string(),
                    ..UpdateCheck::default()
                },
                cx,
            );
            assert_eq!(sheet_state(cx), None, "closed");
            show_sheet_for_test(Some(release.clone()), Stage::Ready, cx);
            assert_eq!(
                sheet_state(cx),
                Some((newer.clone(), Some(release), Stage::Ready))
            );
            // Restart does nothing before the update is staged
            restart_to_update(cx);
            assert!(sheet_state(cx).is_some());
            close_sheet(cx);
            assert_eq!(sheet_state(cx), None);
        });
    }
}
