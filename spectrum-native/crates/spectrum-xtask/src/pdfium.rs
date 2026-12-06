//! `fetch-pdfium`: the pinned pdfium-binaries release, checked against `assets/pdfium.json`'s
//! SHA-256, unpacked to `target/pdfium/<triple>/<library>`. The binary is never committed.

use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The triple this machine builds for, if Spectrum ships for it.
pub fn host_target() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        ("windows", "x86_64") => Some("x86_64-pc-windows-msvc"),
        ("linux", "x86_64") => Some("x86_64-unknown-linux-gnu"),
        _ => None,
    }
}

/// Downloads and unpacks PDFium for `target` unless the same archive is already unpacked.
/// Returns the library's path.
pub fn fetch(target: &str) -> Result<PathBuf> {
    let manifest: serde_json::Value = serde_json::from_slice(
        &std::fs::read(workspace().join("assets/pdfium.json")).context("reading pdfium.json")?,
    )?;
    let asset = &manifest["assets"][target];
    let (Some(url), Some(sha256), Some(inner)) = (
        asset["url"].as_str(),
        asset["sha256"].as_str(),
        asset["library"].as_str(),
    ) else {
        bail!("pdfium.json has no asset for {target}");
    };
    let inner = Path::new(inner);
    let dir = workspace().join("target/pdfium").join(target);
    let library = dir.join(inner.file_name().context("library name")?);
    let stamp = dir.join("sha256");
    if library.is_file() && std::fs::read_to_string(&stamp).is_ok_and(|s| s.trim() == sha256) {
        return Ok(library);
    }

    std::fs::create_dir_all(&dir)?;
    let archive = dir.join("download.tgz");
    download(url, sha256, &archive)?;

    // relative paths: GNU tar (Git Bash on Windows) reads `C:` as a remote host
    let unpack = dir.join("unpack");
    let _ = std::fs::remove_dir_all(&unpack);
    std::fs::create_dir_all(&unpack)?;
    run(Command::new("tar")
        .args(["-xzf", "../download.tgz"])
        .current_dir(&unpack))?;
    let found = unpack.join(inner);
    ensure!(found.is_file(), "{} not in the archive", inner.display());
    std::fs::copy(&found, &library)?;
    std::fs::remove_dir_all(&unpack)?;
    std::fs::remove_file(&archive)?;
    std::fs::write(&stamp, sha256)?;
    Ok(library)
}

/// Downloads `url` to `to` and checks it against `sha256` (hex); a file that doesn't match is removed.
pub(crate) fn download(url: &str, sha256: &str, to: &Path) -> Result<()> {
    eprintln!("downloading {url}");
    run(Command::new("curl")
        .args(["-fsSL", "--retry", "3", "-o"])
        .arg(to)
        .arg(url))?;
    let got = sha256_file(to)?;
    if !got.eq_ignore_ascii_case(sha256) {
        let _ = std::fs::remove_file(to);
        bail!("SHA-256 mismatch for {url}: expected {sha256}, got {got}");
    }
    Ok(())
}

/// A file's SHA-256 as lower-case hex.
pub(crate) fn sha256_file(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(hex(&Sha256::digest(bytes)))
}

pub(crate) fn run(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .with_context(|| format!("running {command:?}"))?;
    ensure!(status.success(), "{command:?} failed: {status}");
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}
