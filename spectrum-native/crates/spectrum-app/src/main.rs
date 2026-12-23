//! Spectrum: windows, menus, Tokio bridge and workspace. `spectrum --version` prints the version;
//! `spectrum <folder>` opens that project and `spectrum <file>` the file with its project, in the
//! copy already running if there is one.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use futures::StreamExt as _;
use gpui_kit::{
    AppContext, Bounds, WindowBackgroundAppearance, WindowBounds, WindowOptions, px, size,
};
use spectrum_app::instance::{self, Claim};
use spectrum_app::shell::ShellView;
use spectrum_app::{log_file, quit, window_state};
use spectrum_core::{AppPaths, legacy, net, project, setup};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

fn startup_phase(started: Instant, phase: &str) {
    tracing::debug!(
        elapsed_us = started.elapsed().as_micros(),
        phase,
        "startup phase"
    );
}

/// A `file://` URL from Finder's Open as a path.
fn file_path(url: &str) -> Option<PathBuf> {
    url::Url::parse(url).ok()?.to_file_path().ok()
}

// one start-up sequence, step by step
#[allow(clippy::too_many_lines)]
fn main() -> ExitCode {
    let started = Instant::now();
    if std::env::args_os().nth(1).is_some_and(|a| a == "--version") {
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), "Spectrum {}", spectrum_app::VERSION);
        return ExitCode::SUCCESS;
    }
    // the update helper (macOS): swaps the bundle once the app that started it has quit
    #[cfg(target_os = "macos")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == spectrum_core::update::macos::HELPER_FLAG)
    {
        let args: Vec<_> = std::env::args_os().skip(2).collect();
        return match spectrum_core::update::macos::run_helper(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    spectrum_core::keystore::open_system_store();
    // the window server connection and the GPU list, made on a spare thread while the platform starts
    spectrum_app::warm::display_and_gpu();
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(|| log_file::Writer),
        )
        .init();
    startup_phase(started, "logging ready");
    let paths = match AppPaths::system() {
        Ok(paths) => paths,
        Err(err) => {
            tracing::error!(%err, "can't find the app's folders");
            return ExitCode::FAILURE;
        }
    };

    // what Explorer or a terminal named, as full paths; a second copy hands them over and quits
    let cwd = std::env::current_dir().unwrap_or_default();
    let named: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(|arg| cwd.join(arg))
        .collect();
    let listener = match instance::claim(&paths.data_dir, &named) {
        Ok(Claim::Handed) => {
            tracing::info!("handed over to the Spectrum already running");
            return ExitCode::SUCCESS;
        }
        Ok(Claim::First(listener)) => Some(listener),
        Err(err) => {
            tracing::warn!(%err, "can't make sure this is the only Spectrum");
            None
        }
    };
    if let Err(err) = log_file::keep_in(&paths.log_dir) {
        tracing::warn!(%err, "can't keep a log");
    }
    startup_phase(started, "paths and single instance ready");
    if let Err(err) = spectrum_app::runtime::init() {
        tracing::error!(%err, "can't start");
        return ExitCode::FAILURE;
    }

    // 2.8's settings brought over once, and whether this is a fresh computer's first start
    let first_run = match setup::prepare_start(&paths, &legacy::system_locations()) {
        Ok(state) => {
            state.first_run_due(0)
                && project::load_registry(&paths.registry_file())
                    .map_or(true, |r| r.projects.is_empty())
        }
        Err(err) => {
            tracing::warn!(%err, "can't settle the first start");
            false
        }
    };
    startup_phase(started, "runtime and setup ready");

    // files from Finder, Explorer and later launches, opened in the window once it's there
    let (opened_tx, mut opened_rx) = futures::channel::mpsc::unbounded::<Vec<PathBuf>>();
    if let Some(listener) = listener {
        let tx = opened_tx.clone();
        listener.serve(move |paths| {
            let _ = tx.unbounded_send(paths);
        });
    }
    if !named.is_empty() {
        let _ = opened_tx.unbounded_send(named.clone());
    }
    let platform = gpui_kit::platform::current_platform(false);
    startup_phase(started, "GPUI platform created");
    let app = gpui_kit::Application::with_platform(platform).with_assets(spectrum_ui::Assets);
    spectrum_app::warm::skip_window_restoration();
    startup_phase(started, "GPUI application created");
    app.on_open_urls(move |urls| {
        let _ = opened_tx.unbounded_send(urls.iter().filter_map(|u| file_path(u)).collect());
    });
    app.run(move |cx| {
        startup_phase(started, "GPUI platform ready");
        // the appearance Settings keep, before the first frame
        let settings =
            spectrum_core::settings::load_app_settings(&paths.settings_file()).unwrap_or_default();
        startup_phase(started, "settings loaded");
        spectrum_app::init(
            spectrum_app::settings::apply::theme_mode(&settings),
            spectrum_app::settings::apply::colour_style(&settings),
            cx,
        );
        // the UI's language and its font, before the first frame
        spectrum_app::locale::apply(&settings, cx);
        startup_phase(
            started,
            "kit, bundled fonts, theme, bindings and language ready",
        );
        // Home's font families, loaded on a spare thread while the window is made (after the
        // bundled fonts: both take the text system's lock)
        spectrum_app::warm::fonts(cx.text_system().clone(), spectrum_ui::locale(cx));
        // the Dock's Quit and logging out: write what can be written
        cx.on_app_quit(quit::on_app_quit).detach();

        // where the window was last time, on the same display while it's still there
        let min = size(px(860.), px(520.));
        let saved = window_state::load(&paths.data_dir);
        let display = saved
            .as_ref()
            .and_then(|s| s.display.clone())
            .and_then(|uuid| {
                cx.displays()
                    .into_iter()
                    .find(|d| d.uuid().ok().map(|u| u.to_string()) == Some(uuid.clone()))
            })
            .or_else(|| cx.primary_display());
        let restored = saved
            .zip(display.clone())
            .and_then(|(s, d)| s.bounds(d.bounds(), min));
        let options = WindowOptions {
            window_bounds: Some(restored.unwrap_or_else(|| {
                WindowBounds::Windowed(Bounds::centered(None, size(px(1280.), px(800.)), cx))
            })),
            display_id: restored.and(display.map(|d| d.id())),
            titlebar: Some(spectrum_ui::titlebar_options("Spectrum")),
            // the title bar moves the window itself (spectrum_ui::TitleBar)
            app_owns_titlebar_drag: true,
            window_background: WindowBackgroundAppearance::Blurred,
            window_min_size: Some(min),
            app_id: Some("com.beyond3345.spectrum".into()),
            ..WindowOptions::default()
        };
        let waiting = !named.is_empty();
        let services = paths.clone();
        startup_phase(started, "window options ready");
        let opened = gpui_kit::open_window(options, cx, move |window, cx| {
            startup_phase(started, "native window created");
            // the close button quits, writing changed files first
            window.on_window_should_close(cx, |_, cx| {
                cx.defer(quit::quit);
                false
            });
            cx.new(|cx| {
                let mut shell = ShellView::with_settings(paths, &settings, window, cx);
                startup_phase(started, "Home shell constructed");
                if first_run && !waiting {
                    shell.show_first_run(window, cx);
                }
                shell
            })
        });
        cx.spawn(async move |cx| {
            let (handle, shell) = match opened.await {
                Ok(opened) => opened,
                Err(err) => {
                    tracing::error!(%err, "can't open the window");
                    cx.update(|cx| cx.quit());
                    return;
                }
            };
            cx.update(|cx| {
                // GPUI draws the initial frame before open_window's task is done.
                tracing::info!(elapsed_us = started.elapsed().as_micros(), "window open");
                // the menu bar, once Home is on screen
                spectrum_app::menus::show(cx);
                cx.defer(move |cx| {
                    let found = services.clone();
                    std::thread::spawn(move || {
                        net::use_proxy(net::discover(&found));
                        spectrum_app::log_resources(&found);
                        spectrum_app::default_apps::on_start(&found.data_dir);
                    });
                    spectrum_app::update::start(&services, cx);
                    let _ = handle.update(cx, |_, window, cx| {
                        spectrum_app::update::tell_failure(&services, window, cx);
                    });
                });
            });
            while let Some(paths) = opened_rx.next().await {
                let _ = handle.update(cx, |_, window, cx| {
                    shell.update(cx, |shell, cx| shell.open_paths(paths, window, cx));
                });
            }
        })
        .detach();
    });
    ExitCode::SUCCESS
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn finder_urls_become_paths() {
        assert_eq!(
            file_path("file:///Users/me/My%20Thesis/main.tex"),
            Some(PathBuf::from("/Users/me/My Thesis/main.tex"))
        );
        assert_eq!(file_path("https://example.com/a.tex"), None);
    }
}
