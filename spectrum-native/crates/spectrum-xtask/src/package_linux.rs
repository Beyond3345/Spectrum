//! Build the `x86_64` Linux release archive (`Spectrum_<version>_x86_64-linux.tar.gz`).

use crate::pdfium::{self, download, run, sha256_file, workspace};
use anyhow::{Context as _, Result, bail, ensure};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const TARGET: &str = "x86_64-unknown-linux-gnu";

pub(crate) fn run_cli(args: &[String]) -> Result<()> {
    let root = workspace().canonicalize()?;
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .map_or_else(|| Ok(root.join("target")), std::path::absolute)?;
    let release = target_dir.join(TARGET).join("release");
    let config = Options::parse(args, release.join("bundle"))?;
    ensure!(
        pdfium::host_target() == Some(TARGET),
        "package-linux runs on x86_64 Linux"
    );

    let pdfium_lib = pdfium::fetch(TARGET)?;
    build(&root, &target_dir, &config.version)?;

    fs::create_dir_all(&config.out)?;
    let scratch = Stage::new(&config.out)?;
    let folder_name = format!("Spectrum_{}_x86_64-linux", config.version);
    let contents = scratch.0.join(&folder_name);
    fs::create_dir(&contents)?;

    for name in ["spectrum", "spectrum-tools"] {
        let dst = contents.join(name);
        copy_file(&release.join(name), &dst)?;
        make_executable(&dst)?;
    }
    copy_file(&pdfium_lib, &contents.join("libpdfium.so"))?;
    let printed = Command::new(contents.join("spectrum"))
        .arg("--version")
        .output()?;
    let printed = String::from_utf8_lossy(&printed.stdout);
    ensure!(
        printed.trim() == format!("Spectrum {}", config.version),
        "the packaged app printed {printed:?}"
    );
    fs::write(contents.join("spectrum-version.txt"), &config.version)?;

    let manifest: Value = read_json(&root.join("assets/engines.json"))?;
    let cache = target_dir.join("engines").join(TARGET);
    fs::create_dir_all(&cache)?;
    for name in ["tectonic", "typst", "texlab", "pandoc"] {
        let (version, asset) = engine_asset(&manifest, name)?;
        let url = asset["url"].as_str().context("engine URL")?;
        let ext = if url.ends_with(".tar.xz") {
            "tar.xz"
        } else {
            "tar.gz"
        };
        let archive = cache.join(format!("{name}-{version}.{ext}"));
        get(
            url,
            asset["sha256"].as_str().context("engine SHA-256")?,
            &archive,
        )?;
        let unpack = scratch.0.join(name);
        fs::create_dir(&unpack)?;
        run(Command::new("tar")
            .args(["-xf"])
            .arg(&archive)
            .arg("-C")
            .arg(&unpack))?;
        let binary = find_file(&unpack, name)?
            .with_context(|| format!("{name} is missing from {}", archive.display()))?;
        let dst = contents.join(name);
        copy_file(&binary, &dst)?;
        make_executable(&dst)?;
    }

    let repo = root.parent().context("repository root")?;
    resources(repo, &target_dir, &contents)?;
    write_desktop_files(&contents)?;

    let archive_name = format!("{folder_name}.tar.gz");
    let staged_archive = scratch.0.join(&archive_name);
    run(Command::new("tar")
        .args(["-czf"])
        .arg(&staged_archive)
        .arg("-C")
        .arg(&scratch.0)
        .arg(&folder_name))?;

    let entry = format!("{}  {archive_name}\n", sha256_file(&staged_archive)?);
    let output = config.out.join(&archive_name);
    fs::rename(&staged_archive, &output)?;
    fs::write(config.out.join(format!("{archive_name}.sha256")), &entry)?;
    eprintln!("Packaged {}", output.display());
    Ok(())
}

struct Options {
    version: String,
    out: PathBuf,
}

impl Options {
    fn parse(args: &[String], default_out: PathBuf) -> Result<Self> {
        let mut version = None;
        let mut out = None;
        let mut args = args.iter();
        while let Some(flag) = args.next() {
            let value = args
                .next()
                .filter(|arg| !arg.starts_with("--") && !arg.is_empty())
                .with_context(|| format!("{flag} requires a value"))?;
            match flag.as_str() {
                "--version" if version.is_none() => version = Some(value.clone()),
                "--out" if out.is_none() => out = Some(std::path::absolute(value)?),
                _ => bail!("Unknown or repeated package-linux option {flag}"),
            }
        }
        let version = version.unwrap_or_else(|| env!("CARGO_PKG_VERSION").into());
        ensure!(
            version.starts_with(|ch: char| ch.is_ascii_digit())
                && version
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+')),
            "Invalid release version {version}"
        );
        Ok(Self {
            version,
            out: out.unwrap_or(default_out),
        })
    }
}

fn build(root: &Path, target_dir: &Path, version: &str) -> Result<()> {
    run(Command::new(env!("CARGO"))
        .args([
            "build",
            "--release",
            "--locked",
            "--target",
            TARGET,
            "-p",
            "spectrum-app",
            "-p",
            "spectrum-tools",
        ])
        // else a beta's app would say it is the version in Cargo.toml, and never hear of the next one
        .env("SPECTRUM_VERSION", version)
        .env("CARGO_TARGET_DIR", target_dir)
        .current_dir(root))
}

fn engine_asset<'a>(manifest: &'a Value, name: &str) -> Result<(&'a str, &'a Value)> {
    let engine = &manifest[name];
    let (version, release) = if name == "typst" {
        let version = engine["builtIn"]
            .as_str()
            .context("Typst built-in version")?;
        let release = engine["versions"]
            .as_array()
            .context("Typst versions")?
            .iter()
            .find(|entry| entry["version"] == version)
            .context("Typst built-in release")?;
        (version, release)
    } else {
        (
            engine["version"]
                .as_str()
                .with_context(|| format!("{name} version"))?,
            engine,
        )
    };
    Ok((version, &release["assets"][TARGET]))
}

/// What the app looks for beside its executable. The rest of `assets` is compiled into it.
fn resources(repo: &Path, cache: &Path, contents: &Path) -> Result<()> {
    for directory in ["dictionaries", "templates", "skills"] {
        copy_tree(&repo.join(directory), &contents.join(directory))?;
    }
    copy_tree(&repo.join("vendor/xjyutping"), &contents.join("xjyutping"))?;
    fonts(repo, &cache.join("fonts"), &contents.join("fonts/cjk"))
}

fn write_desktop_files(contents: &Path) -> Result<()> {
    let desktop = "\
[Desktop Entry]
Type=Application
Name=Spectrum
Comment=Native LaTeX, Typst, and Markdown writing studio
Exec=spectrum %F
Terminal=false
Categories=Office;Publishing;Education;
MimeType=text/x-tex;text/markdown;
";
    fs::write(contents.join("spectrum.desktop"), desktop)?;
    Ok(())
}

fn fonts(repo: &Path, cache: &Path, dest: &Path) -> Result<()> {
    let fonts = read_json(&repo.join("spectrum-native/assets/fonts.json"))?;
    fs::create_dir_all(cache)?;
    fs::create_dir_all(dest)?;
    for font in fonts["cjk"].as_array().context("CJK font manifest")? {
        for weight in ["regular", "bold"] {
            let Some(spec) = font[weight].as_array() else {
                continue;
            };
            let file = spec
                .first()
                .and_then(Value::as_str)
                .context("font filename")?;
            let url = spec.get(1).and_then(Value::as_str).context("font URL")?;
            let hash = spec
                .get(2)
                .and_then(Value::as_str)
                .context("font SHA-256")?;
            let cached = cache.join(file);
            get(url, hash, &cached)?;
            copy_file(&cached, &dest.join(file))?;
        }
        let license = font["licence"].as_str().context("font licence")?;
        copy_file(
            &repo.join("spectrum-native/assets/licences").join(license),
            &dest.join(license),
        )?;
    }
    Ok(())
}

fn get(url: &str, hash: &str, path: &Path) -> Result<()> {
    if path.is_file() && sha256_file(path).is_ok_and(|actual| actual.eq_ignore_ascii_case(hash)) {
        return Ok(());
    }
    download(url, hash, path)
}

fn read_json(path: &Path) -> Result<Value> {
    let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("parsing {}", path.display()))
}

fn find_file(root: &Path, name: &str) -> Result<Option<PathBuf>> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().is_some_and(|file| file == name) {
                return Ok(Some(path));
            }
        }
    }
    Ok(None)
}

fn copy_file(src: &Path, dst: &Path) -> Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(src, dst)
        .with_context(|| format!("copying {} to {}", src.display(), dst.display()))?;
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let path = entry?.path();
        let target = dst.join(path.file_name().context("entry name")?);
        if path.is_dir() {
            copy_tree(&path, &target)?;
        } else {
            copy_file(&path, &target)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

struct Stage(PathBuf);

impl Stage {
    fn new(parent: &Path) -> Result<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path = parent.join(format!(
            ".spectrum-linux-stage-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
