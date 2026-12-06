//! Build the release manifest consumed by the native updater (Blueprint 14).

use crate::{pdfium::sha256_file, sign};
use anyhow::{Context, Result, ensure};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_REPO: &str = "Beyond3345/Spectrum";
const MAC: &str = "aarch64-apple-darwin";
const WIN: &str = "x86_64-pc-windows-msvc";
const LINUX: &str = "x86_64-unknown-linux-gnu";
pub(crate) const USAGE: &str = "make-manifest --version <v> [--notes <file>] [--mac <tar.gz>] [--win <setup.exe>] [--linux <tar.gz>] [--repo <owner/repo>] --out <latest.json> [--sign]";

pub(crate) fn run_cli(args: &[String]) -> Result<()> {
    let mut options = std::collections::HashMap::new();
    let mut sign = false;
    let mut args = args.iter().map(String::as_str);
    while let Some(flag) = args.next() {
        if flag == "--sign" && !sign {
            sign = true;
            continue;
        }
        ensure!(
            matches!(
                flag,
                "--version" | "--notes" | "--mac" | "--win" | "--linux" | "--repo" | "--out"
            ),
            "usage: cargo xtask {USAGE}"
        );
        let value = args
            .next()
            .filter(|value| !value.starts_with("--"))
            .with_context(|| format!("missing value for {flag}"))?;
        ensure!(options.insert(flag, value).is_none(), "duplicate {flag}");
    }
    let version = options.get("--version").context("--version is required")?;
    let out = Path::new(options.get("--out").context("--out is required")?);
    let notes = options
        .get("--notes")
        .map(fs::read_to_string)
        .transpose()
        .context("reading release notes")?;
    let repo = options.get("--repo").copied().unwrap_or(DEFAULT_REPO);
    let assets = [("--mac", MAC), ("--win", WIN), ("--linux", LINUX)]
        .into_iter()
        .filter_map(|(flag, target)| options.get(flag).map(|path| (target, Path::new(path))));
    let manifest = build(version, repo, notes.as_deref().unwrap_or_default(), assets)?;
    write(out, &manifest)?;
    if sign || sign::key_is_set() {
        sign::sign_manifest(out)?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub(crate) fn write_mac(version: &str, archive: &Path) -> Result<PathBuf> {
    let manifest = build(version, DEFAULT_REPO, "", [(MAC, archive)])?;
    let out = archive.with_file_name("latest.mac.json");
    write(&out, &manifest)?;
    Ok(out)
}

fn write(out: &Path, manifest: &Value) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(manifest)?;
    bytes.push(b'\n');
    fs::write(out, bytes).with_context(|| format!("writing {}", out.display()))
}

fn build<'a>(
    version: &str,
    repo: &str,
    notes: &str,
    assets: impl IntoIterator<Item = (&'static str, &'a Path)>,
) -> Result<Value> {
    check_version(version)?;
    let valid_segment = |s: &str| {
        !matches!(s, "" | "." | "..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    ensure!(
        repo.split_once('/')
            .is_some_and(|(owner, name)| valid_segment(owner) && valid_segment(name)),
        "repository must be a GitHub owner/repo"
    );
    let mut platforms = Map::new();
    for (target, path) in assets {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .context("invalid asset filename")?;
        ensure!(
            valid_segment(name),
            "invalid release asset filename {name:?}"
        );
        let info = path
            .metadata()
            .with_context(|| format!("reading {}", path.display()))?;
        ensure!(
            info.is_file() && (1..=512 * 1024 * 1024).contains(&info.len()),
            "{} must be a non-empty asset of at most 512 MiB",
            path.display()
        );
        platforms.insert(
            target.to_owned(),
            json!({
                "url": format!("https://github.com/{repo}/releases/download/v{version}/{name}"),
                "sha256": sha256_file(path)?,
                "size": info.len()
            }),
        );
    }
    ensure!(
        !platforms.is_empty(),
        "provide --mac, --win, and/or --linux"
    );
    Ok(json!({
        "version": version,
        "publishedAt": timestamp(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())?,
        "notes": bullet_lines(notes),
        "platforms": platforms,
    }))
}

fn bullet_lines(notes: &str) -> Vec<&str> {
    notes
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let text = ["- ", "* ", "+ ", "• "]
                .into_iter()
                .find_map(|bullet| line.strip_prefix(bullet))?
                .trim();
            (!text.is_empty()).then_some(text)
        })
        .collect()
}

pub(crate) fn check_version(version: &str) -> Result<()> {
    let (core, pre) = version.split_once('-').unwrap_or((version, ""));
    let valid = core.split('.').count() == 3
        && core.split('.').all(|n| {
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && n.parse::<u64>().is_ok()
        })
        && (!version.contains('-')
            || pre.split('.').all(|id| {
                !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }));
    ensure!(
        valid,
        "version {version:?} isn't like 3.0.0 or 3.0.0-beta.2"
    );
    Ok(())
}

// Convert the Unix clock to UTC without depending on a platform command or local time zone.
fn timestamp(seconds: u64) -> Result<String> {
    ensure!(
        seconds < 253_402_300_800,
        "publication date is outside RFC 3339 range"
    );
    let mut days = seconds / 86_400;
    let leap = |y: u64| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let mut year = 1970;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let mut month = 1;
    for length in [
        31,
        28 + u64::from(leap(year)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    let (day, hour, minute, second) = (
        days + 1,
        seconds / 3_600 % 24,
        seconds / 60 % 60,
        seconds % 60,
    );
    Ok(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_manifest_matches_the_updater_contract_and_signs() {
        // These bytes stand in for the release assets so this test also runs on Windows.
        let artifact = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let manifest = build(
            "3.1.0",
            DEFAULT_REPO,
            "Heading\r\n - New feature\r\n* Fix\n-  \n",
            [(MAC, artifact.as_path()), (WIN, artifact.as_path())],
        )
        .unwrap();
        let bytes = serde_json::to_vec(&manifest).unwrap();
        let key = ed25519_dalek::SigningKey::from_bytes(&[17; 32]);
        let public = key.verifying_key();
        let sig = sign::sign_bytes(&key, &public, &bytes).unwrap();
        assert!(sign::verify(&public, &bytes, &sig));
        let decoded: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            decoded,
            json!({
                "version": "3.1.0",
                "publishedAt": manifest["publishedAt"],
                "notes": ["New feature", "Fix"],
                "platforms": {
                    MAC: {
                        "url": "https://github.com/Beyond3345/Spectrum/releases/download/v3.1.0/Cargo.toml",
                        "sha256": sha256_file(&artifact).unwrap(),
                        "size": artifact.metadata().unwrap().len()
                    },
                    WIN: {
                        "url": "https://github.com/Beyond3345/Spectrum/releases/download/v3.1.0/Cargo.toml",
                        "sha256": sha256_file(&artifact).unwrap(),
                        "size": artifact.metadata().unwrap().len()
                    }
                }
            })
        );
    }

    #[test]
    fn publication_time_is_utc_with_leap_days() {
        assert_eq!(timestamp(0).unwrap(), "1970-01-01T00:00:00Z");
        assert_eq!(timestamp(951_827_696).unwrap(), "2000-02-29T12:34:56Z");
    }
}
