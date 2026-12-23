//! Engine discovery, compile runner and sandbox, log parser and SyncTeX.

mod blocked;
mod encoding;
mod engines;
mod error;
mod log_parser;
mod log_paths;
mod paths;
mod preview;
mod process;
mod runner;
#[cfg(target_os = "macos")]
mod sandbox;
mod status;
mod synctex;
mod system_check;
mod trust;
mod warm_up;

pub use blocked::blocked_notes;
pub use encoding::{OldEncoding, decode_named};
pub use engines::{
    Asset, DownloadError, DownloadEvent, Downloader, EngineDownload, EngineList, EngineManifest,
    Engines, OnDemand, PandocFound, PandocList, PandocMinimum, PandocRelease, Release, TARGET,
    TinymistRelease, TypstAvailable, TypstList, TypstRelease, TypstReleases, at_least, bundled_dir,
    clear_stopped, extract_archive, fetch_asset, find_executable, find_file, remove_all,
    rename_over, sha256_file, system_search_path, unix_search_path, verify_sha256, version_of,
    windows_search_path, with_tex_folder,
};
pub use error::CompileError;
pub use log_parser::{
    Diagnostic, DiagnosticKind, Severity, find_char_occurrences, format_char_context, joined_lines,
    last_pass, parse_tex_log, parse_typst_diagnostics, pinpoint_in_line, project_file,
};
pub use log_paths::copy_log_paths;
pub use preview::{
    MATHS_PREAMBLE, PREVIEW_MAX, Rgb, compile_preview, maths_document, preview_dir,
    preview_document,
};
pub use process::{CancelToken, kill_group, no_window};
pub use runner::{
    BibTool, CompileEvent, CompileOutcome, CompileRequest, CompileStatus, ExportOutcome,
    LatexEngine, MarkdownEngine, Runner, SourceCopy, Toolchain, Trust, TypstExport, compile,
    export_typst, external_documents, kept_aux_labels, page_colour_lines, stop_preamble_formats,
    stop_typst_watch, traditional_chinese,
};
#[cfg(target_os = "macos")]
pub use sandbox::{CompileSandbox, Confinement, TECTONIC_HOSTS, TectonicGate};
pub use status::compile_status;
pub use synctex::{
    EditHit, SyncBox, SyncHit, Synctex, SynctexError, SynctexStore, decode_synctex,
    windows_code_page_label,
};
pub use system_check::{
    Check, CheckStatus, SystemChecker, SystemReport, parse_version, python_program, tex_name,
};
pub use trust::{is_trusted, set_trusted};
pub use warm_up::{WarmUpState, tectonic_online, warm_up_state, warm_up_tectonic};

/// A pattern written in this crate. Every one is compiled by the tests, so a typo fails them.
#[allow(
    clippy::expect_used,
    reason = "constant patterns, each compiled by the tests"
)]
pub(crate) fn regex(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).expect("a constant pattern in spectrum-compile")
}
