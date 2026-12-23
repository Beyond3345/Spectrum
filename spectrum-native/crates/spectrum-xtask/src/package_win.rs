//! Build the x64 Windows release and append its checked payload to the setup stub.

use crate::pdfium::{self, download, run, sha256_file, workspace};
use anyhow::{Context as _, Result, bail, ensure};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const TARGET: &str = "x86_64-pc-windows-msvc";
const TEXLAB_VERSION: &str = "5.26.0";
const TEXLAB_SOURCE_SHA: &str = "47af7e71247fe186ddbaa62373ce5fbebc802ab8df9924958ac62788a644f84e";

pub(crate) fn run_cli(args: &[String]) -> Result<()> {
    let root = if cfg!(windows) {
        // The Windows SDK shader compiler needs ordinary absolute paths in Cargo's OUT_DIR.
        std::path::absolute(workspace())?
    } else {
        workspace().canonicalize()?
    };
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .map_or_else(|| Ok(root.join("target")), std::path::absolute)?;
    let release = target_dir.join(TARGET).join("release");
    let config = Options::parse(args, release.join("bundle"))?;
    let native = pdfium::host_target() == Some(TARGET);
    ensure!(
        native || pdfium::host_target() == Some("aarch64-apple-darwin"),
        "package-windows requires x64 Windows or Apple silicon macOS with cargo-xwin"
    );
    let runtime = visual_cpp_runtime()?;
    let pdfium = pdfium::fetch(TARGET)?;
    build(&root, &target_dir, &config.version, native)?;
    fs::create_dir_all(&config.out)?;
    let scratch = Stage::new(&config.out)?;
    let contents = scratch.0.join("payload");
    fs::create_dir(&contents)?;
    for name in [
        "spectrum.exe",
        "spectrum-tools.exe",
        "spectrum-win-sandbox.exe",
    ] {
        copy_file(&release.join(name), &contents.join(name))?;
    }
    copy_file(&pdfium, &contents.join("pdfium.dll"))?;
    copy_file(&runtime, &contents.join("vcruntime140.dll"))?;
    if let Some(redist_dir) = runtime.parent() {
        for dll in ["vcruntime140_1.dll", "msvcp140.dll"] {
            let sibling = redist_dir.join(dll);
            ensure!(
                sibling.is_file(),
                "{dll} is missing beside {} (required by the Windows release bundle)",
                runtime.display()
            );
            copy_file(&sibling, &contents.join(dll))?;
        }
    }
    fs::write(contents.join("spectrum-version.txt"), &config.version)?;
    let manifest: Value = read_json(&root.join("assets/engines.json"))?;
    let cache = target_dir.join("engines").join(TARGET);
    fs::create_dir_all(&cache)?;
    for name in ["tectonic", "typst", "texlab", "pandoc"] {
        let (version, asset) = engine_asset(&manifest, name)?;
        let filename = format!("{name}.exe");
        let archive = cache.join(format!("{name}-{version}.zip"));
        get(
            asset["url"].as_str().context("engine URL")?,
            asset["sha256"].as_str().context("engine SHA-256")?,
            &archive,
        )?;
        let unpack = scratch.0.join(name);
        fs::create_dir(&unpack)?;
        // A relative archive path also works with GNU tar on Windows, where a drive
        // letter before a colon can be interpreted as a remote hostname.
        fs::copy(&archive, unpack.join("engine.zip"))?;
        run(command("tar")
            .args(["-xf", "engine.zip"])
            .current_dir(&unpack))?;
        let binary = find_file(&unpack, &filename)?
            .with_context(|| format!("{filename} is missing from {}", archive.display()))?;
        copy_file(&binary, &contents.join(&filename))?;
    }
    let repo = root.parent().context("repository root")?;
    resources(repo, &target_dir, &contents)?;
    let texlab_version = manifest["texlab"]["version"]
        .as_str()
        .context("TexLab version")?;
    ensure!(
        texlab_version == TEXLAB_VERSION,
        "Update the verified TexLab source pin for {texlab_version}"
    );
    let source_name = format!("texlab-{texlab_version}-source.tar.gz");
    let source = cache.join(&source_name);
    let url =
        format!("https://github.com/latex-lsp/texlab/archive/refs/tags/v{texlab_version}.tar.gz");
    get(&url, TEXLAB_SOURCE_SHA, &source)?;

    let exe_name = format!("Spectrum_{}_x64-setup.exe", config.version);
    let stub = release.join("spectrum-win-setup.exe");
    let staged_exe = scratch.0.join(&exe_name);
    pack(&root, &target_dir, native, &stub, &contents, &staged_exe)?;
    let entry = format!("{}  {exe_name}\n", sha256_file(&staged_exe)?);
    copy_file(&source, &config.out.join(&source_name))?;
    let output = config.out.join(&exe_name);
    fs::rename(staged_exe, &output)?;
    fs::write(config.out.join(format!("{exe_name}.sha256")), &entry)?;
    update_sums(
        &config.out,
        &[entry, format!("{TEXLAB_SOURCE_SHA}  {source_name}\n")],
    )?;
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
                _ => bail!("Unknown or repeated package-windows option {flag}"),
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

/// GPUI's compiled shaders for the locked renderer: `fxc.exe`, which makes them, only runs on Windows.
fn shaders(root: &Path) -> Result<PathBuf> {
    let lock = fs::read_to_string(root.join("Cargo.lock"))?;
    let version = lock
        .split_once("name = \"gpui_renderer_d3d11\"\nversion = \"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .context("gpui_renderer_d3d11 is missing from Cargo.lock")?
        .0;
    let folder = root.join("assets/windows-shaders").join(version);
    ensure!(
        folder.join("quad_vs.cso").is_file(),
        "No compiled shaders for gpui_renderer_d3d11 {version}: run assets/windows-shaders/compile.sh"
    );
    Ok(folder)
}

fn build(root: &Path, target_dir: &Path, version: &str, native: bool) -> Result<()> {
    let cargo_build = || -> Result<Command> {
        let mut cargo = command(env!("CARGO"));
        if !native {
            cargo.arg("xwin").env("XWIN_ACCEPT_LICENSE", "1");
            if std::env::var_os("GPUI_SHADERS_DIR").is_none() {
                cargo.env("GPUI_SHADERS_DIR", shaders(root)?);
            }
            let llvm = Path::new("/opt/homebrew/opt/llvm/bin");
            if llvm.is_dir() {
                let old = std::env::var_os("PATH").unwrap_or_default();
                cargo.env(
                    "PATH",
                    std::env::join_paths(
                        std::iter::once(llvm.to_path_buf()).chain(std::env::split_paths(&old)),
                    )?,
                );
            }
        }
        cargo
            .args(["build", "--release", "--locked", "--target", TARGET])
            .env("SPECTRUM_VERSION", version)
            .env("CARGO_TARGET_DIR", target_dir)
            .current_dir(root);
        Ok(cargo)
    };
    run(cargo_build()?.args([
        "-p",
        "spectrum-app",
        "-p",
        "spectrum-tools",
        "-p",
        "spectrum-win-sandbox",
    ]))?;
    // This executable runs before the bundled Visual C++ runtime is installed.
    let mut setup = cargo_build()?;
    let inherited = std::env::var("CARGO_ENCODED_RUSTFLAGS")
        .ok()
        .unwrap_or_else(|| {
            std::env::var("RUSTFLAGS")
                .unwrap_or_default()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join("\x1f")
        });
    let flags = if inherited.is_empty() {
        "-Ctarget-feature=+crt-static".to_owned()
    } else {
        format!("{inherited}\x1f-Ctarget-feature=+crt-static")
    };
    run(setup
        .args(["-p", "spectrum-win-setup"])
        .env("CARGO_ENCODED_RUSTFLAGS", flags))
}

fn pack(
    root: &Path,
    target_dir: &Path,
    native: bool,
    stub: &Path,
    contents: &Path,
    output: &Path,
) -> Result<()> {
    if native {
        return run(command(stub)
            .arg("--pack-payload")
            .args([stub, contents, output]));
    }
    run(command(env!("CARGO"))
        .args([
            "run",
            "--quiet",
            "-p",
            "spectrum-win-setup",
            "--",
            "--pack-payload",
        ])
        .args([stub, contents, output])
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
    serde_json::from_slice(&fs::read(path).with_context(|| format!("reading {}", path.display()))?)
        .with_context(|| format!("parsing {}", path.display()))
}

fn copy_file(source: &Path, destination: &Path) -> Result<()> {
    fs::copy(source, destination)
        .with_context(|| format!("copying {} to {}", source.display(), destination.display()))?;
    Ok(())
}

fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    for item in fs::read_dir(source).with_context(|| format!("reading {}", source.display()))? {
        let item = item?;
        let kind = item.file_type()?;
        let next = destination.join(item.file_name());
        if kind.is_dir() {
            copy_tree(&item.path(), &next)?;
        } else {
            ensure!(kind.is_file(), "Cannot bundle {}", item.path().display());
            copy_file(&item.path(), &next)?;
        }
    }
    Ok(())
}

fn find_file(root: &Path, name: &str) -> Result<Option<PathBuf>> {
    for item in fs::read_dir(root)? {
        let item = item?;
        let kind = item.file_type()?;
        if kind.is_file() && item.file_name().eq_ignore_ascii_case(name) {
            return Ok(Some(item.path()));
        }
        if kind.is_dir()
            && let Some(path) = find_file(&item.path(), name)?
        {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

fn visual_cpp_runtime() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("SPECTRUM_VCRUNTIME140").map(PathBuf::from) {
        ensure!(
            path.is_file(),
            "SPECTRUM_VCRUNTIME140 does not point to a file"
        );
        return Ok(path);
    }
    #[cfg(windows)]
    if let Some(path) = find_visual_cpp_runtime()? {
        return Ok(path);
    }
    bail!(
        "Set SPECTRUM_VCRUNTIME140 to the redistributable x64 vcruntime140.dll from Visual Studio Build Tools"
    )
}

#[cfg(windows)]
fn find_visual_cpp_runtime() -> Result<Option<PathBuf>> {
    let vswhere = std::env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .map(|root| root.join("Microsoft Visual Studio/Installer/vswhere.exe"))
        .filter(|file| file.is_file())
        .unwrap_or_else(|| PathBuf::from("vswhere.exe"));
    let Ok(found) = command(vswhere)
        .args([
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-property",
            "installationPath",
            "-utf8",
        ])
        .output()
    else {
        return Ok(None);
    };
    if !found.status.success() || found.stdout.is_empty() {
        return Ok(None);
    }
    let install = String::from_utf8(found.stdout)?;
    let folders = Path::new(install.trim()).join("VC/Redist/MSVC");
    if !folders.is_dir() {
        return Ok(None);
    }
    let mut versions = fs::read_dir(folders)?.collect::<std::io::Result<Vec<_>>>()?;
    versions.sort_unstable_by_key(|entry| {
        entry
            .file_name()
            .to_string_lossy()
            .split('.')
            .map(|part| part.parse::<u32>().unwrap_or_default())
            .collect::<Vec<_>>()
    });
    for version in versions.iter().rev() {
        let x64 = version.path().join("x64");
        if x64.is_dir()
            && let Some(runtime) = find_file(&x64, "vcruntime140.dll")?
        {
            return Ok(Some(runtime));
        }
    }
    Ok(None)
}

fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(0x0800_0000);
    }
    // Both native and cross-target child cargo builds use bounded disk space.
    command.env("CARGO_INCREMENTAL", "0");
    command
}

struct Stage(PathBuf);

impl Stage {
    fn new(out: &Path) -> Result<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let directory = out.join(format!(".spectrum-stage-{}-{stamp}", std::process::id()));
        fs::create_dir(&directory)?;
        Ok(Self(directory))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn update_sums(directory: &Path, entries: &[String]) -> Result<()> {
    let path = directory.join("SHA256SUMS.txt");
    let old = match fs::read_to_string(&path) {
        Ok(old) => old,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };
    let mut sums = BTreeMap::new();
    for line in old
        .lines()
        .chain(entries.iter().map(|line| line.trim_end()))
    {
        if let Some((hash, name)) = line.split_once("  ") {
            sums.insert(name, hash);
        }
    }
    let mut output = String::new();
    for (name, hash) in sums {
        writeln!(output, "{hash}  {name}")?;
    }
    fs::write(path, output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_options_and_version_are_validated() {
        let default = PathBuf::from("bundle");
        let parse = |args: &[&str]| {
            Options::parse(
                &args.iter().map(ToString::to_string).collect::<Vec<_>>(),
                default.clone(),
            )
        };
        assert_eq!(parse(&[]).unwrap().out, default);
        assert_eq!(
            parse(&["--version", "3.0.0-beta.2", "--out", "."])
                .unwrap()
                .version,
            "3.0.0-beta.2"
        );
        assert!(parse(&["--version", "3.0.0/../other"]).is_err());
        assert!(parse(&["--out"]).is_err());
    }

    /// core-b-06: what the app reads is beside its executable, once.
    #[test]
    fn each_resource_goes_in_once() {
        let base =
            std::env::temp_dir().join(format!("spectrum-win-resources-{}", std::process::id()));
        let (repo, contents) = (base.join("repo"), base.join("contents"));
        let root = repo.join("spectrum-native");
        for file in [
            "dictionaries/en.dic",
            "templates/a.json",
            "skills/b.md",
            "vendor/xjyutping/xjyutping.sty",
            "spectrum-native/assets/update-key.pub",
            "spectrum-native/assets/fonts/code.ttf",
        ] {
            let file = repo.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "x").unwrap();
        }
        fs::write(root.join("assets/fonts.json"), r#"{"cjk":[]}"#).unwrap();
        fs::create_dir_all(&contents).unwrap();
        resources(&repo, &base.join("cache"), &contents).unwrap();
        let mut made: Vec<String> = fs::read_dir(&contents)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        made.sort();
        assert_eq!(
            made,
            ["dictionaries", "fonts", "skills", "templates", "xjyutping"]
        );
        assert!(contents.join("xjyutping/xjyutping.sty").is_file());
        assert!(contents.join("fonts/cjk").is_dir());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn uses_all_four_pinned_windows_archives() {
        let manifest: Value =
            serde_json::from_str(include_str!("../../../assets/engines.json")).unwrap();
        for name in ["tectonic", "typst", "texlab", "pandoc"] {
            let (_, asset) = engine_asset(&manifest, name).unwrap();
            assert!(
                Path::new(asset["url"].as_str().unwrap())
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
            );
            assert_eq!(asset["sha256"].as_str().unwrap().len(), 64);
        }
    }
}
