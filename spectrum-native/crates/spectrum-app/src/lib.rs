//! Spectrum's app shell. The binary (`main.rs`) opens the windows; this library holds the views
//! and what they share, starting with the Tokio bridge (`spectrum_app::runtime::spawn_tokio`).

pub mod actions;
pub mod agent;
pub mod assistant;
pub mod checkpoints;
pub mod convert;
pub mod default_apps;
pub mod editor_settings;
pub mod file_ops;
pub mod first_run;
mod foot;
pub mod github;
pub mod grammar;
pub mod home;
pub mod insert;
pub mod insights;
pub mod instance;
pub mod instructions;
pub mod jyutping_sheet;
pub mod languages;
#[cfg(target_os = "macos")]
mod launch_services;
pub mod locale;
pub mod log_file;
mod memo;
pub mod menus;
pub mod quit;
pub mod references;
pub mod research;
pub mod review;
mod rows;
pub mod runtime;
pub mod save_template;
mod saving;
pub mod settings;
pub mod shell;
pub mod switcher;
mod tags;
pub mod theme_preview;
pub mod todos;
pub mod update;
pub mod warm;
#[cfg(windows)]
mod win32;
pub mod window_state;
pub mod workspace;

/// Spectrum's version: `$SPECTRUM_VERSION` when the build sets it (`cargo xtask package-mac
/// --version 3.0.0-beta.1`), else the crate's.
pub const VERSION: &str = match option_env!("SPECTRUM_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

/// Logs where this run found what Spectrum ships (PDFium, the engines, dictionaries, templates, xjyutping, fonts),
/// so a packaged build can be checked from its log. File lookups only; call it off the UI thread.
pub fn log_resources(paths: &spectrum_core::AppPaths) {
    let dir = workspace::engines_dir();
    let engines = spectrum_compile::EngineManifest::bundled()
        .ok()
        .map(|manifest| {
            spectrum_compile::Engines::new(paths, dir.clone(), std::ffi::OsString::new(), &manifest)
        });
    let engine = |name| engines.as_ref().and_then(|e| e.built_in(name));
    tracing::info!(
        pdfium = ?spectrum_pdf::find_library(),
        tectonic = ?engine("tectonic"),
        typst = ?engine("typst"),
        texlab = ?engine("texlab"),
        dictionaries = ?workspace::dictionaries_dir(),
        templates = %home::templates_dir().display(),
        xjyutping = ?workspace::jyutping_compile::bundled_xjyutping(),
        cjk_fonts = ?workspace::jyutping_compile::bundled_cjk_fonts(),
        "bundled resources"
    );
}

/// Everything a window needs before it opens: the kit with Spectrum's fonts, the theme and the
/// key bindings.
pub fn init(
    mode: spectrum_theme::ThemeMode,
    style: spectrum_theme::ColourStyle,
    cx: &mut gpui_kit::App,
) {
    spectrum_theme::init(cx);
    spectrum_theme::SpectrumTheme::apply(mode, style, cx);
    actions::bind_keys(cx);
    insert::bind_keys(cx);
    spectrum_editor::init(cx);
    spectrum_pdf::bind_keys(cx);
    spectrum_diagram::bind_keys(cx);
    menus::init(cx);
}
