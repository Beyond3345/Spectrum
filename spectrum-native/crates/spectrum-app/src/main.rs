//! Spectrum: windows, menus, Tokio bridge and workspace. `spectrum --version` prints the version;
//! `spectrum <folder>` opens that project.

use gpui_kit::{
    AppContext, Bounds, WindowBackgroundAppearance, WindowBounds, WindowOptions, px, size,
};
use spectrum_app::shell::ShellView;
use spectrum_core::{AppPaths, legacy, net, project, setup};
use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    let started = Instant::now();
    if std::env::args_os().nth(1).is_some_and(|a| a == "--version") {
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), "Spectrum {}", spectrum_app::VERSION);
        return ExitCode::SUCCESS;
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();
    if let Err(err) = spectrum_app::runtime::init() {
        tracing::error!(%err, "can't start");
        return ExitCode::FAILURE;
    }
    let paths = match AppPaths::system() {
        Ok(paths) => paths,
        Err(err) => {
            tracing::error!(%err, "can't find the app's folders");
            return ExitCode::FAILURE;
        }
    };

    // 2.8's settings brought over once, and whether this is a fresh computer's first start
    let first_run = match setup::prepare_start(&paths, &legacy::system_locations()) {
        Ok(state) => {
            let listed =
                project::load_registry(&paths.registry_file()).map_or(0, |r| r.projects.len());
            state.first_run_due(listed)
        }
        Err(err) => {
            tracing::warn!(%err, "can't settle the first start");
            false
        }
    };
    // the proxy, off the main thread: scutil and the login shell take a moment
    let found = paths.clone();
    std::thread::spawn(move || {
        spectrum_app::log_resources(&found);
        net::use_proxy(net::discover(&found));
    });

    // `spectrum <folder>` opens that folder's project straight away
    let folder = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_dir());

    gpui_kit::application()
        .with_assets(spectrum_ui::Assets)
        .run(move |cx| {
            tracing::debug!(elapsed_ms = started.elapsed().as_millis(), "platform up");
            // the appearance Settings keep, before the first frame
            let settings = spectrum_core::settings::load_app_settings(&paths.settings_file())
                .unwrap_or_default();
            spectrum_app::init(
                spectrum_app::settings::apply::theme_mode(&settings),
                spectrum_app::settings::apply::colour_style(&settings),
                cx,
            );
            tracing::debug!(elapsed_ms = started.elapsed().as_millis(), "theme applied");

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1280.), px(800.)),
                    cx,
                ))),
                titlebar: Some(spectrum_ui::titlebar_options("Spectrum")),
                // the title bar moves the window itself (spectrum_ui::TitleBar)
                app_owns_titlebar_drag: true,
                window_background: WindowBackgroundAppearance::Blurred,
                window_min_size: Some(size(px(860.), px(520.))),
                app_id: Some("com.beyond3345.spectrum".into()),
                ..WindowOptions::default()
            };
            let opened = gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| {
                    let mut shell = ShellView::new(paths, window, cx);
                    if let Some(root) = folder {
                        shell.open_project(root, window, cx);
                    } else if first_run {
                        shell.show_first_run(window, cx);
                    }
                    shell
                })
            });
            match opened {
                Ok(_) => tracing::info!(elapsed_ms = started.elapsed().as_millis(), "window open"),
                Err(err) => {
                    tracing::error!(%err, "can't open the window");
                    cx.quit();
                }
            }
        });
    ExitCode::SUCCESS
}
