//! Checks the packaged app, not the source tree: the DMG mounted read-only, its app copied to a
//! temporary folder, then signature, architectures, linked paths, `--version` and a short launch
//! with an empty HOME whose log must show everything found inside the bundle.

use super::plan::{DOCUMENT_TYPES, ENGINES};
use crate::pdfium::{run, workspace};
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Files the app can't do without, in `Contents/Resources`.
const RESOURCES: [&str; 8] = [
    "icon.icns",
    "THIRD_PARTY_NOTICES.md",
    "assets/engines.json",
    "assets/checkers.lock.json",
    "assets/update-key.pub",
    "licences/texlab-GPL-3.0.txt",
    "xjyutping/xjyutping.sty",
    "fonts/cjk/NotoSerifTC-Regular.otf",
];

pub fn verify(dmg: &Path, archive: &Path, version: &str) -> Result<()> {
    let tmp = verification_dir()?;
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

    let checks: [(&str, Result<String>); 7] = [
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
        (
            "updater archive: bundle contents and signature",
            verify_archive(archive, &tmp.join("archive"), version),
        ),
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

fn verification_dir() -> Result<PathBuf> {
    let root = std::env::temp_dir().canonicalize()?;
    let dir = output(
        Command::new("/usr/bin/mktemp")
            .arg("-d")
            .arg(root.join("spectrum-verify.XXXXXXXX")),
    )?;
    Ok(PathBuf::from(dir.trim_end_matches('\n')))
}

fn verify_archive(archive: &Path, dest: &Path, version: &str) -> Result<String> {
    let app = extract_archive(archive, dest)?;
    let plist = archive_plist(&app, version)?;
    verify_bundle_resources(&app, &plist)?;
    signature(&app)
}

fn extract_archive(archive: &Path, dest: &Path) -> Result<PathBuf> {
    // Expose AppleDouble pseudo-files to the listing instead of letting libarchive
    // silently consume them as macOS metadata.
    let tar = || {
        let mut command = Command::new("/usr/bin/tar");
        command
            .env("COPYFILE_DISABLE", "1")
            .args(["--options", "tar:!mac-ext,tar:read_concatenated_archives"]);
        command
    };
    // Read names separately from the verbose, human-readable metadata. Reject escaped names
    // (including control characters), hard links and special file types.
    let names = output(tar().arg("-tf").arg(archive))?;
    let metadata = output(tar().arg("-tvf").arg(archive))?;
    ensure!(
        names.lines().count() == metadata.lines().count(),
        "ambiguous tar listing"
    );
    let mut seen = BTreeSet::new();
    for (name, details) in names.lines().zip(metadata.lines()) {
        let name = name.trim_end_matches('/');
        let path = Path::new(name);
        ensure!(
            !name.contains('\\')
                && path.starts_with("Spectrum.app")
                && name
                    .split('/')
                    .all(|part| !matches!(part, "" | "." | "..") && !part.starts_with("._")),
            "unsafe archive entry or AppleDouble file: {name:?}"
        );
        ensure!(seen.insert(name), "duplicate archive entry: {name:?}");
        ensure!(
            details.starts_with(['d', '-', 'l']),
            "unsupported archive entry: {details}"
        );
        if name == "Spectrum.app" {
            ensure!(details.starts_with('d'), "Spectrum.app must be a directory");
        }
    }
    ensure!(
        seen.contains("Spectrum.app"),
        "missing Spectrum.app archive root"
    );

    // BSD tar's default secure extraction rejects traversal and writes through symlink parents.
    // Keep those defaults and disable restored metadata, including quarantine attributes.
    fs::create_dir(dest)?;
    run(tar()
        .args([
            "--no-mac-metadata",
            "--no-xattrs",
            "--no-acls",
            "--no-fflags",
            "-xpf",
        ])
        .arg(archive)
        .arg("-C")
        .arg(dest))?;
    let app = dest.join("Spectrum.app").canonicalize()?;
    verify_tree(&app, &app)?;
    Ok(app)
}

fn verify_tree(root: &Path, dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        ensure!(
            !entry.file_name().to_string_lossy().starts_with("._"),
            "AppleDouble file: {}",
            path.display()
        );
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            let target = fs::read_link(&path)?;
            let mut depth = dir.strip_prefix(root)?.components().count();
            for component in target.components() {
                match component {
                    Component::Normal(_) => depth += 1,
                    Component::CurDir => {}
                    Component::ParentDir if depth > 0 => depth -= 1,
                    _ => bail!(
                        "escaping symlink: {} -> {}",
                        path.display(),
                        target.display()
                    ),
                }
            }
            let resolved = path
                .canonicalize()
                .with_context(|| format!("resolving {}", path.display()))?;
            ensure!(
                resolved.starts_with(root),
                "escaping symlink: {}",
                path.display()
            );
        } else if kind.is_dir() {
            verify_tree(root, &path)?;
        } else {
            ensure!(kind.is_file(), "unsupported entry: {}", path.display());
        }
    }
    Ok(())
}

fn archive_plist(app: &Path, version: &str) -> Result<serde_json::Value> {
    let plist = app.join("Contents/Info.plist");
    let json = output(
        Command::new("/usr/bin/plutil")
            .args(["-convert", "json", "-o", "-"])
            .arg(&plist),
    )?;
    let plist: serde_json::Value = serde_json::from_str(&json)?;
    let actual = plist["CFBundleShortVersionString"].as_str();
    ensure!(
        actual == Some(version),
        "Info.plist version is {actual:?}, expected {version:?}"
    );
    let exe = app.join("Contents/MacOS/spectrum");
    let metadata = exe
        .symlink_metadata()
        .context("missing Contents/MacOS/spectrum")?;
    ensure!(
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0,
        "Contents/MacOS/spectrum must be an executable file"
    );
    Ok(plist)
}

fn verify_bundle_resources(app: &Path, plist: &serde_json::Value) -> Result<()> {
    let types = plist["CFBundleDocumentTypes"]
        .as_array()
        .context("missing document types")?;
    ensure!(
        types.len() == DOCUMENT_TYPES.len(),
        "unexpected number of document types"
    );
    for (name, role, rank, expected) in DOCUMENT_TYPES {
        let entry = types
            .iter()
            .find(|entry| entry["CFBundleTypeName"] == name)
            .with_context(|| format!("missing document type {name}"))?;
        let extensions = entry["CFBundleTypeExtensions"]
            .as_array()
            .context("missing extensions")?;
        ensure!(
            entry["CFBundleTypeRole"] == role
                && entry["LSHandlerRank"] == rank
                && extensions.len() == expected.len()
                && expected
                    .iter()
                    .all(|ext| extensions.iter().any(|actual| actual == *ext)),
            "unexpected document association for {name}"
        );
    }
    ensure!(
        plist["CFBundleIconFile"] == "icon.icns",
        "unexpected bundle icon"
    );
    let resources = app.join("Contents/Resources");
    for name in RESOURCES {
        ensure!(
            resources.join(name).is_file(),
            "missing bundled resource {name}"
        );
    }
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
        contents.join("MacOS/spectrum-tools"),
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
        .env_remove("SPECTRUM_XJYUTPING")
        .env_remove("SPECTRUM_FONTS_DIR")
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
        format!("xjyutping=Some(\"{exe_dir}/../Resources/xjyutping\")"),
        format!("cjk_fonts=Some(\"{exe_dir}/../Resources/fonts/cjk\")"),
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
        "window open; PDFium, {}, dictionaries, templates, xjyutping and CJK fonts from the bundle",
        ENGINES.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package_mac::{make_archive, plan::info_plist};

    #[test]
    fn archive_requires_plist_and_matching_version_and_rejects_appledouble() {
        let tmp = verification_dir().unwrap();
        let app = tmp.join("Spectrum.app");
        let contents = app.join("Contents");
        fs::create_dir_all(contents.join("MacOS")).unwrap();
        let exe = contents.join("MacOS/spectrum");
        fs::copy("/usr/bin/true", &exe).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();

        let version = "3.0.0-beta.2";
        let archive = make_archive(&app, version, &tmp).unwrap();
        let extracted = extract_archive(&archive, &tmp.join("no-plist")).unwrap();
        assert!(archive_plist(&extracted, version).is_err());

        fs::write(contents.join("Info.plist"), info_plist(version)).unwrap();
        make_archive(&app, version, &tmp).unwrap();
        let extracted = extract_archive(&archive, &tmp.join("with-plist")).unwrap();
        assert!(archive_plist(&extracted, "3.0.0").is_err());
        assert!(archive_plist(&extracted, version).is_ok());

        // Rename an entry while writing the fixture so BSD tar does not skip it at creation.
        run(Command::new("/usr/bin/tar")
            .env("COPYFILE_DISABLE", "1")
            .args(["--no-mac-metadata", "--no-xattrs", "-czf"])
            .arg(&archive)
            .args(["-s", "|/Info.plist$|/._Info.plist|", "-C"])
            .arg(&tmp)
            .arg("Spectrum.app"))
        .unwrap();
        assert!(
            extract_archive(&archive, &tmp.join("appledouble"))
                .unwrap_err()
                .to_string()
                .contains("AppleDouble")
        );
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn archive_rejects_path_traversal_before_extracting() {
        let tmp = verification_dir().unwrap();
        let app = tmp.join("Spectrum.app");
        fs::create_dir_all(app.join("Contents")).unwrap();
        fs::write(app.join("Contents/file"), "example").unwrap();
        let archive = tmp.join("traversal.tar.gz");
        run(Command::new("/usr/bin/tar")
            .env("COPYFILE_DISABLE", "1")
            .args(["--no-mac-metadata", "--no-xattrs", "-czf"])
            .arg(&archive)
            .args(["-s", "|/file$|/../../escape|", "-C"])
            .arg(&tmp)
            .arg("Spectrum.app"))
        .unwrap();
        let dest = tmp.join("extracted");
        assert!(
            extract_archive(&archive, &dest)
                .unwrap_err()
                .to_string()
                .contains("unsafe archive entry")
        );
        assert!(!dest.exists());
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn signed_archive_preserves_signature_and_resource_checks() {
        let tmp = verification_dir().unwrap();
        let app = tmp.join("Spectrum.app");
        let contents = app.join("Contents");
        let resources = contents.join("Resources");
        fs::create_dir_all(contents.join("MacOS")).unwrap();
        fs::copy("/usr/bin/true", contents.join("MacOS/spectrum")).unwrap();
        for name in RESOURCES {
            fs::create_dir_all(resources.join(name).parent().unwrap()).unwrap();
            fs::write(resources.join(name), "fixture").unwrap();
        }
        let version = "3.0.0-beta.2";
        fs::write(contents.join("Info.plist"), info_plist(version)).unwrap();
        run(Command::new("codesign")
            .args(["--force", "--sign", "-"])
            .arg(&app))
        .unwrap();
        let archive = make_archive(&app, version, &tmp).unwrap();
        assert!(verify_archive(&archive, &tmp.join("signed"), version).is_ok());
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn archive_preserves_internal_symlinks_and_rejects_escaping_ones() {
        let tmp = verification_dir().unwrap();
        let app = tmp.join("Spectrum.app");
        let contents = app.join("Contents");
        fs::create_dir_all(&contents).unwrap();
        fs::write(contents.join("resource"), "example").unwrap();
        std::os::unix::fs::symlink("Contents/resource", app.join("link")).unwrap();
        let archive = make_archive(&app, "3.0.0", &tmp).unwrap();
        let extracted = extract_archive(&archive, &tmp.join("internal")).unwrap();
        assert_eq!(
            fs::read_link(extracted.join("link")).unwrap(),
            Path::new("Contents/resource")
        );

        std::os::unix::fs::symlink("../../outside", contents.join("escape")).unwrap();
        make_archive(&app, "3.0.0", &tmp).unwrap();
        assert!(
            extract_archive(&archive, &tmp.join("escaping"))
                .unwrap_err()
                .to_string()
                .contains("escaping symlink")
        );
        fs::remove_dir_all(tmp).unwrap();
    }
}
