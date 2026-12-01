//! `package-mac`: the Apple silicon `Spectrum.app` in `target/bundle`, signed (Developer ID when
//! the keychain has one, else ad hoc), in a DMG and updater archive beside 2.8's in
//! `OpenPrism/builds`. Both artifacts are checked by `verify.rs`.

mod plan;
mod verify;

use crate::pdfium::{self, download, run, sha256_file, workspace};
use anyhow::{Context, Result, bail, ensure};
use plan::{ENGINES, ENTITLEMENTS, Source, TARGET};
use std::path::{Path, PathBuf};
use std::process::Command;

/// `cargo xtask package-mac [--version <v>] [--out <folder>]`.
pub fn run_cli(args: &[String]) -> Result<()> {
    let mut version = env!("CARGO_PKG_VERSION").to_owned();
    let mut out = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--version", Some(v)) => v.clone_into(&mut version),
            ("--out", Some(dir)) => out = Some(PathBuf::from(dir)),
            _ => bail!("usage: cargo xtask package-mac [--version 3.0.0-beta.1] [--out <folder>]"),
        }
    }
    plan::check_version(&version)?;
    ensure!(
        pdfium::host_target() == Some(TARGET),
        "package-mac runs on an Apple silicon Mac"
    );
    let out = match out {
        Some(dir) => dir,
        None => main_checkout()?.join("../builds"),
    };

    build(&version)?;
    let app = assemble(&version)?;
    let identity = developer_id();
    sign(&app, identity.as_deref())?;
    std::fs::create_dir_all(&out)?;
    let archive = make_archive(&app, &version, &out)?;
    let dmg = make_dmg(&app, &version, &out)?;
    verify::verify(&dmg, &archive, &version)?;
    write_checksum(&dmg)?;
    write_checksum(&archive)?;
    let manifest = crate::manifest::write_mac(&version, &archive)?;
    eprintln!("Manifest fragment: {}", manifest.display());
    match &identity {
        Some(id) => eprintln!("signed with Developer ID {id} (hardened runtime; not notarised)"),
        None => eprintln!("no Developer ID Application identity: signed ad hoc (hardened runtime)"),
    }
    Ok(())
}

/// The main checkout (the parent of the shared `.git`), so a worktree finds 2.8's ignored build
/// outputs and `OpenPrism/builds`.
fn main_checkout() -> Result<PathBuf> {
    let out = Command::new("git")
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .current_dir(workspace())
        .output()?;
    ensure!(out.status.success(), "git rev-parse failed");
    let git = PathBuf::from(String::from_utf8(out.stdout)?.trim());
    git.parent()
        .map(Path::to_path_buf)
        .context("the .git folder has no parent")
}

fn build(version: &str) -> Result<()> {
    run(Command::new(env!("CARGO"))
        .args([
            "build",
            "--release",
            "-p",
            "spectrum-app",
            "--bin",
            "spectrum",
            "--target",
            TARGET,
        ])
        .env("SPECTRUM_VERSION", version)
        .current_dir(workspace()))?;
    // the local agents' tools server, found beside the app (AG38)
    run(Command::new(env!("CARGO"))
        .args([
            "build",
            "--release",
            "-p",
            "spectrum-tools",
            "--target",
            TARGET,
        ])
        .current_dir(workspace()))
}

/// `target/bundle/Spectrum.app`, rebuilt from scratch by [`plan::layout`].
fn assemble(version: &str) -> Result<PathBuf> {
    let root = workspace();
    let repo = root.join("..");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("assets/engines.json"))?)?;
    let app = root.join("target/bundle/Spectrum.app");
    if app.exists() {
        std::fs::remove_dir_all(&app)?;
    }
    for item in plan::layout() {
        let dest = app.join("Contents").join(item.dest);
        std::fs::create_dir_all(dest.parent().context("no parent")?)?;
        match item.source {
            Source::App => {
                let exe = root.join("target").join(TARGET).join("release/spectrum");
                std::fs::copy(&exe, &dest)?;
                run(Command::new("install_name_tool")
                    .args(["-add_rpath", "@executable_path/../Frameworks"])
                    .arg(&dest))?;
            }
            Source::Tools => {
                let exe = root
                    .join("target")
                    .join(TARGET)
                    .join("release/spectrum-tools");
                std::fs::copy(&exe, &dest)?;
            }
            Source::InfoPlist => std::fs::write(&dest, plan::info_plist(version))?,
            Source::Pdfium => {
                std::fs::copy(pdfium::fetch(TARGET)?, &dest)?;
                run(Command::new("install_name_tool")
                    .args(["-id", "@executable_path/../Frameworks/libpdfium.dylib"])
                    .arg(&dest))?;
            }
            Source::Engine(name) => {
                std::fs::copy(engine(name, &manifest)?, &dest)?;
            }
            Source::Repo(rel) => ditto(&repo.join(rel), &dest)?,
            Source::CjkFonts => cjk_fonts(&repo, &dest)?,
        }
    }
    Ok(app)
}

fn ditto(from: &Path, to: &Path) -> Result<()> {
    ensure!(from.exists(), "{} is missing", from.display());
    run(Command::new("ditto").arg(from).arg(to))
}

/// An engine's executable for [`TARGET`], kept in `target/engines`: 2.8's sidecar build when it
/// reports the manifest's version, else the manifest's archive, checked against its SHA-256.
fn engine(name: &str, manifest: &serde_json::Value) -> Result<PathBuf> {
    let (version, asset) = if name == "typst" {
        let built_in = manifest["typst"]["builtIn"]
            .as_str()
            .context("typst.builtIn")?;
        let entry = manifest["typst"]["versions"]
            .as_array()
            .and_then(|all| all.iter().find(|v| v["version"] == built_in))
            .context("the built-in Typst isn't in versions")?;
        (built_in, &entry["assets"][TARGET])
    } else {
        let version = manifest[name]["version"].as_str().context("version")?;
        (version, &manifest[name]["assets"][TARGET])
    };
    let dir = workspace().join("target/engines").join(TARGET);
    let kept = dir.join(format!("{name}-{version}"));
    if kept.is_file() {
        return Ok(kept);
    }
    std::fs::create_dir_all(&dir)?;
    for checkout in [workspace().join(".."), main_checkout()?] {
        let sidecar = checkout
            .join("src-tauri/binaries")
            .join(format!("{name}-{TARGET}"));
        if sidecar.is_file() && reports_version(&sidecar, version) {
            eprintln!("{name} {version}: 2.8's {}", sidecar.display());
            std::fs::copy(&sidecar, &kept)?;
            return Ok(kept);
        }
    }
    let (Some(url), Some(sha256)) = (asset["url"].as_str(), asset["sha256"].as_str()) else {
        bail!("engines.json has no {name} for {TARGET}");
    };
    let archive = dir.join(format!("{name}-download"));
    download(url, sha256, &archive)?;
    let unpack = dir.join(format!("{name}-unpack"));
    let _ = std::fs::remove_dir_all(&unpack);
    std::fs::create_dir_all(&unpack)?;
    run(Command::new("tar")
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(&unpack))?;
    let found = find_file(&unpack, name).with_context(|| format!("no {name} in {url}"))?;
    std::fs::copy(found, &kept)?;
    std::fs::remove_dir_all(&unpack)?;
    std::fs::remove_file(&archive)?;
    ensure!(
        reports_version(&kept, version),
        "{name} from {url} isn't {version}"
    );
    Ok(kept)
}

fn reports_version(program: &Path, version: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains(version))
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        let kind = entry.file_type().ok()?;
        if kind.is_file() && entry.file_name() == name {
            return Some(path);
        }
        if kind.is_dir()
            && let Some(found) = find_file(&path, name)
        {
            return Some(found);
        }
    }
    None
}

/// The CJK fonts 2.8 bundled (its `fonts.json`), each checked against its SHA-256: from
/// `target/fonts`, 2.8's build cache, or downloaded; with each font's licence.
fn cjk_fonts(repo: &Path, dest: &Path) -> Result<()> {
    let fonts: serde_json::Value = serde_json::from_slice(&std::fs::read(
        repo.join("spectrum-native/assets/fonts.json"),
    )?)?;
    let kept = workspace().join("target/fonts");
    let old_cache = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Caches/spectrum-build/fonts"));
    std::fs::create_dir_all(&kept)?;
    std::fs::create_dir_all(dest)?;
    for font in fonts["cjk"].as_array().context("fonts.json cjk")? {
        for spec in [&font["regular"], &font["bold"]] {
            let Some([file, url, sha256, ..]) = spec.as_array().map(Vec::as_slice) else {
                continue;
            };
            let (Some(file), Some(url), Some(sha256)) =
                (file.as_str(), url.as_str(), sha256.as_str())
            else {
                bail!("fonts.json: a font entry isn't [file, url, sha256, size]");
            };
            let path = kept.join(file);
            let matches = |p: &Path| p.is_file() && sha256_file(p).is_ok_and(|s| s == sha256);
            if !matches(&path) {
                match old_cache
                    .as_ref()
                    .map(|c| c.join(file))
                    .filter(|p| matches(p))
                {
                    Some(found) => {
                        std::fs::copy(found, &path)?;
                    }
                    None => download(url, sha256, &path)?,
                }
            }
            std::fs::copy(&path, dest.join(file))?;
        }
        let licence = font["licence"].as_str().context("licence")?;
        std::fs::copy(
            repo.join("spectrum-native/assets/licences").join(licence),
            dest.join(licence),
        )?;
    }
    Ok(())
}

/// The first "Developer ID Application" identity's hash, if the keychain has one.
fn developer_id() -> Option<String> {
    let out = Command::new("security")
        .args(["find-identity", "-v", "-p", "codesigning"])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find(|line| line.contains("\"Developer ID Application"))
        .and_then(|line| line.split_whitespace().nth(1))
        .map(str::to_owned)
}

/// Signs inside out with the hardened runtime: PDFium, the engines, then the app (its executable
/// with [`ENTITLEMENTS`]). `identity` `None` signs ad hoc.
fn sign(app: &Path, identity: Option<&str>) -> Result<()> {
    let contents = app.join("Contents");
    let entitlements = app.with_file_name("Entitlements.plist");
    std::fs::write(&entitlements, ENTITLEMENTS)?;
    let codesign = |path: &Path, with_entitlements: bool| {
        let mut command = Command::new("codesign");
        command.args([
            "--force",
            "--options",
            "runtime",
            "--sign",
            identity.unwrap_or("-"),
        ]);
        if identity.is_some() {
            command.arg("--timestamp");
        }
        if with_entitlements {
            command.arg("--entitlements").arg(&entitlements);
        }
        run(command.arg(path))
    };
    codesign(&contents.join("Frameworks/libpdfium.dylib"), false)?;
    for name in ENGINES.iter().chain(&["spectrum-tools"]) {
        codesign(&contents.join("MacOS").join(name), false)?;
    }
    codesign(app, true)
}

/// Use BSD tar without the macOS metadata that would otherwise create `AppleDouble` entries.
fn make_archive(app: &Path, version: &str, out: &Path) -> Result<PathBuf> {
    let archive = out.join(format!("Spectrum_{version}_aarch64.app.tar.gz"));
    run(Command::new("/usr/bin/tar")
        .env("COPYFILE_DISABLE", "1")
        .args([
            "--no-mac-metadata",
            "--no-xattrs",
            "--no-acls",
            "--no-fflags",
            "-czf",
        ])
        .arg(&archive)
        .arg("-C")
        .arg(app.parent().context("missing bundle parent directory")?)
        .arg("Spectrum.app"))?;
    Ok(archive)
}

fn write_checksum(path: &Path) -> Result<()> {
    let sha = sha256_file(path)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("asset filename")?;
    std::fs::write(
        path.with_file_name(format!("{name}.sha256")),
        format!("{sha}  {name}\n"),
    )?;
    eprintln!("{}\nSHA-256: {sha}", path.display());
    Ok(())
}

/// The DMG: the app and an Applications link, compressed, replacing an earlier one.
fn make_dmg(app: &Path, version: &str, out: &Path) -> Result<PathBuf> {
    let staging = app.with_file_name("dmg");
    if staging.exists() {
        std::fs::remove_dir_all(&staging)?;
    }
    std::fs::create_dir_all(&staging)?;
    ditto(app, &staging.join("Spectrum.app"))?;
    std::os::unix::fs::symlink("/Applications", staging.join("Applications"))?;
    std::fs::create_dir_all(out)?;
    let dmg = out.join(plan::dmg_name(version));
    run(Command::new("hdiutil")
        .args([
            "create",
            "-volname",
            &plan::volume_name(version),
            "-fs",
            "HFS+",
        ])
        .arg("-srcfolder")
        .arg(&staging)
        .args(["-ov", "-format", "UDZO"])
        .arg(&dmg))?;
    std::fs::remove_dir_all(&staging)?;
    Ok(dmg.canonicalize()?)
}
