//! What the conversion tests run with: pandoc, the built-in Typst and a LaTeX engine, found as the
//! app finds them, or a reason the test is skipped. Include with `#[path = "support.rs"] mod support;`.
//!
//! - pandoc: `SPECTRUM_PANDOC`, else the one the 2.8/3.0 app downloaded (its data folder's
//!   `engines/pandoc`), else the PATH's; it must be at least the version the Typst writer needs.
//! - Typst and Tectonic ("built in"): `SPECTRUM_BUNDLED_DIR`, else `src-tauri/binaries` in this
//!   checkout or one above it (a worktree sits inside the main checkout), else the PATH's.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::missing_panics_doc,
    reason = "test helpers, each test file using some"
)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use spectrum_compile::{
    EngineManifest, Engines, LatexEngine, Toolchain, at_least, find_executable,
};
use spectrum_convert::ConvertOptions;
use spectrum_core::AppPaths;

/// A conversion's tools for one test, with the data folder they live in.
pub struct Tools {
    pub options: ConvertOptions,
    pub data: tempfile::TempDir,
}

impl Tools {
    /// Typst's package cache, where a test puts a stand-in package so it runs offline.
    pub fn packages(&self) -> PathBuf {
        self.options.toolchain.typst_packages.clone()
    }
}

/// The repository's root (the 2.8 sources, `templates/`).
pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// 2.8's house templates.
pub fn templates() -> PathBuf {
    repo().join("templates")
}

/// The converter's fixtures (2.8's `apps/backend/test/fixtures/convert`).
pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/convert")
}

fn search_path() -> OsString {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    for extra in ["/Library/TeX/texbin", "/opt/homebrew/bin", "/usr/local/bin"] {
        dirs.push(PathBuf::from(extra));
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

fn version(exe: &Path) -> Option<String> {
    let out = Command::new(exe).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace()
        .find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .map(str::to_owned)
}

fn pandoc(path: &OsString, minimum: &str) -> Result<PathBuf, String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = std::env::var_os("SPECTRUM_PANDOC") {
        candidates.push(PathBuf::from(p));
    }
    if let Ok(paths) = AppPaths::system() {
        let exe = if cfg!(windows) {
            "pandoc.exe"
        } else {
            "pandoc"
        };
        candidates.push(paths.data_dir.join("engines").join("pandoc").join(exe));
    }
    candidates.extend(find_executable("pandoc", path));
    candidates
        .into_iter()
        .filter(|p| p.is_file())
        .find(|p| version(p).is_some_and(|v| at_least(&v, minimum)))
        .ok_or_else(|| format!("needs pandoc {minimum} or later (set SPECTRUM_PANDOC)"))
}

fn binaries() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("SPECTRUM_BUNDLED_DIR") {
        return Some(PathBuf::from(dir));
    }
    repo()
        .ancestors()
        .map(|a| a.join("src-tauri/binaries"))
        .find(|d| {
            d.join(format!("typst-{}", spectrum_compile::TARGET))
                .is_file()
        })
}

fn link(from: &Path, to: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(from, to).unwrap();
    #[cfg(windows)]
    std::fs::copy(from, to).map(|_| ()).unwrap();
}

/// The tools, or why a test needing them is skipped.
pub fn tools() -> Result<Tools, String> {
    let manifest = EngineManifest::bundled().map_err(|e| e.to_string())?;
    let path = search_path();
    let pandoc = pandoc(&path, &manifest.pandoc.minimum.typst)?;
    let data = tempfile::tempdir().map_err(|e| e.to_string())?;
    let paths = AppPaths::new(
        data.path().join("data"),
        data.path().join("logs"),
        data.path().join("projects"),
    );
    let exe = if cfg!(windows) { ".exe" } else { "" };
    let engines_dir = paths.data_dir.join("engines").join("pandoc");
    std::fs::create_dir_all(&engines_dir).map_err(|e| e.to_string())?;
    link(&pandoc, &engines_dir.join(format!("pandoc{exe}")));
    // the "built-in" Typst and Tectonic: the repo's binaries, else the PATH's
    let bundled = data.path().join("bundled");
    std::fs::create_dir_all(&bundled).map_err(|e| e.to_string())?;
    let repo_bins = binaries();
    for name in ["typst", "tectonic"] {
        let from = repo_bins
            .as_ref()
            .map(|d| d.join(format!("{name}-{}{exe}", spectrum_compile::TARGET)))
            .filter(|p| p.is_file())
            .or_else(|| find_executable(name, &path));
        if let Some(from) = from {
            link(&from, &bundled.join(format!("{name}{exe}")));
        }
    }
    let engines = Engines::new(&paths, Some(bundled), path, &manifest);
    if engines.typst(None).is_none() {
        return Err("needs the built-in Typst (src-tauri/binaries or typst on the PATH)".into());
    }
    let toolchain = Toolchain::new(engines, &paths.data_dir);
    Ok(Tools {
        options: ConvertOptions {
            toolchain,
            engine: LatexEngine::Auto,
            typst_version: String::new(),
            font_dirs: Vec::new(),
            today: "2026-11-29".to_owned(),
        },
        data,
    })
}

/// The tools when a LaTeX engine with Biber is here too (the LaTeX made from Typst is checked by
/// compiling it, its references with Biber), or why a test is skipped.
pub fn latex_tools() -> Result<Tools, String> {
    let tools = tools()?;
    let engines = &tools.options.toolchain.engines;
    if engines.find("biber").is_none() && engines.tectonic_biber().is_none() {
        return Err(
            "needs a LaTeX engine with Biber (TeX Live, or Tectonic with Spectrum’s Biber)".into(),
        );
    }
    Ok(tools)
}

/// Prints why a test was skipped, the way 2.8's tests reported a skip.
pub fn skipped(reason: &str) {
    eprintln!("skipped: {reason}");
}

/// Copies a folder (a template or fixture) into a fresh one, so a test never changes the original.
pub fn copy_dir(from: &Path, to: &Path) {
    for entry in walk(from) {
        let rel = entry.strip_prefix(from).unwrap();
        let dest = to.join(rel);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(&entry, &dest).unwrap();
    }
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let p = entry.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}
