//! Checks the packaged app, not the source tree: the DMG mounted read-only, its app copied to a
//! temporary folder, then signature, architectures, linked paths, `--version` and a short launch
//! with an empty HOME whose log must show everything found inside the bundle.

use super::plan::ENGINES;
use crate::pdfium::{run, workspace};
use anyhow::{Context, Result, bail, ensure};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub fn verify(dmg: &Path, version: &str) -> Result<()> {
    let tmp = std::env::temp_dir()
        .canonicalize()?
        .join(format!("spectrum-verify-{}", std::process::id()));
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp)?;
    }
    let mount = tmp.join("mount");
    std::fs::create_dir_all(&mount)?;
    run(Command::new("hdiutil")
        .args([
            "attach",
            "-readonly",
            "-nobrowse",
            "-noautoopen",
            "-mountpoint",
        ])
        .arg(&mount)
        .arg(dmg))?;
    let link = std::fs::read_link(mount.join("Applications"));
    let copied = run(Command::new("ditto")
        .arg(mount.join("Spectrum.app"))
        .arg(tmp.join("Spectrum.app")));
    run(Command::new("hdiutil").arg("detach").arg(&mount))?;
    copied?;
    let app = tmp.join("Spectrum.app");

    let checks: [(&str, Result<String>); 6] = [
        (
            "DMG has the Applications link",
            link.map_err(Into::into).and_then(|to| {
                ensure!(
                    to == Path::new("/Applications"),
                    "points to {}",
                    to.display()
                );
                Ok("-> /Applications".to_owned())
            }),
        ),
        ("codesign --verify --deep --strict", signature(&app)),
        ("lipo -archs: arm64 only", architectures(&app)),
        ("otool -L: no build-folder paths", linked_paths(&app)),
        ("--version", version_line(&app, version)),
        ("launch: window and bundled resources", launch(&app, &tmp)),
    ];
    let mut failed = 0;
    for (name, result) in checks {
        match result {
            Ok(detail) => eprintln!("PASS {name}: {detail}"),
            Err(err) => {
                failed += 1;
                eprintln!("FAIL {name}: {err:#}");
            }
        }
    }
    ensure!(
        failed == 0,
        "{failed} packaged-app check(s) failed; app left in {}",
        tmp.display()
    );
    std::fs::remove_dir_all(&tmp)?;
    Ok(())
}

fn output(command: &mut Command) -> Result<String> {
    let out = command
        .output()
        .with_context(|| format!("running {command:?}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    ensure!(out.status.success(), "{command:?} failed: {text}");
    Ok(text)
}

fn signature(app: &Path) -> Result<String> {
    output(
        Command::new("codesign")
            .args(["--verify", "--deep", "--strict", "--verbose=2"])
            .arg(app),
    )?;
    let info = output(Command::new("codesign").args(["-dv"]).arg(app))?;
    Ok(info
        .lines()
        .filter(|l| l.starts_with("Signature=") || l.starts_with("CodeDirectory"))
        .collect::<Vec<_>>()
        .join("; "))
}

fn binaries(app: &Path) -> Vec<std::path::PathBuf> {
    let contents = app.join("Contents");
    let mut all = vec![
        contents.join("MacOS/spectrum"),
        contents.join("Frameworks/libpdfium.dylib"),
    ];
    all.extend(ENGINES.iter().map(|name| contents.join("MacOS").join(name)));
    all
}

fn architectures(app: &Path) -> Result<String> {
    for file in binaries(app) {
        let archs = output(Command::new("lipo").arg("-archs").arg(&file))?;
        ensure!(
            archs.trim() == "arm64",
            "{}: {}",
            file.display(),
            archs.trim()
        );
    }
    Ok(format!("{} binaries", binaries(app).len()))
}

fn linked_paths(app: &Path) -> Result<String> {
    let build = workspace().canonicalize()?;
    let build = build.to_string_lossy();
    for file in binaries(app) {
        let linked = output(Command::new("otool").arg("-L").arg(&file))?;
        for line in linked.lines().skip(1) {
            let lib = line.trim();
            let system = lib.starts_with("/System/")
                || lib.starts_with("/usr/lib/")
                || lib.starts_with("@executable_path/")
                || lib.starts_with("@rpath/");
            ensure!(
                system && !lib.contains(&*build),
                "{} links {lib}",
                file.display()
            );
        }
    }
    let id = output(
        Command::new("otool")
            .arg("-D")
            .arg(app.join("Contents/Frameworks/libpdfium.dylib")),
    )?;
    let id = id.lines().nth(1).unwrap_or_default().trim().to_owned();
    ensure!(
        id == "@executable_path/../Frameworks/libpdfium.dylib",
        "PDFium's id is {id}"
    );
    Ok(format!("system libraries only; PDFium id {id}"))
}

fn version_line(app: &Path, version: &str) -> Result<String> {
    let line = output(Command::new(app.join("Contents/MacOS/spectrum")).arg("--version"))?;
    let line = line.trim().to_owned();
    ensure!(line == format!("Spectrum {version}"), "printed {line:?}");
    Ok(line)
}

/// Starts the app with an empty HOME for up to 30 s, until its log says the window opened.
fn launch(app: &Path, tmp: &Path) -> Result<String> {
    let home = tmp.join("home");
    std::fs::create_dir_all(&home)?;
    let log_path = tmp.join("launch.log");
    let mut child = Command::new(app.join("Contents/MacOS/spectrum"))
        .env("HOME", &home)
        .env("RUST_LOG", "info")
        .env("NO_COLOR", "1")
        .env_remove("SPECTRUM_PDFIUM")
        .env_remove("SPECTRUM_ENGINES")
        .env_remove("SPECTRUM_DICTIONARIES")
        .env_remove("SPECTRUM_TEMPLATES")
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log_path)?)
        .spawn()?;
    let started = Instant::now();
    let log = loop {
        let log = std::fs::read_to_string(&log_path).unwrap_or_default();
        let exited = child.try_wait()?;
        if log.contains("window open")
            || exited.is_some()
            || started.elapsed() > Duration::from_secs(30)
        {
            if exited.is_none() {
                // a moment more for the resource line, which a background thread writes
                std::thread::sleep(Duration::from_secs(2));
                let _ = child.kill();
            }
            let _ = child.wait();
            break std::fs::read_to_string(&log_path).unwrap_or_default();
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    if !log.contains("window open") {
        bail!("no \"window open\" in the log:\n{log}");
    }
    let line = log
        .lines()
        .find(|l| l.contains("bundled resources"))
        .context("no \"bundled resources\" line in the log")?;
    let exe_dir = app.join("Contents/MacOS");
    let exe_dir = exe_dir.to_string_lossy();
    let mut wanted = vec![
        format!("pdfium=Some(\"{exe_dir}/../Frameworks/libpdfium.dylib\")"),
        format!("dictionaries=Some(\"{exe_dir}/../Resources/dictionaries\")"),
        format!("templates={exe_dir}/../Resources/templates"),
    ];
    wanted.extend(
        ENGINES
            .iter()
            .map(|name| format!("{name}=Some(\"{exe_dir}/{name}\")")),
    );
    for want in &wanted {
        ensure!(line.contains(want.as_str()), "wanted {want} in: {line}");
    }
    Ok(format!(
        "window open; PDFium, {}, dictionaries and templates from the bundle",
        ENGINES.join(", ")
    ))
}
