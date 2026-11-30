use std::os::unix::fs::PermissionsExt as _;

use super::*;

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

/// A tar entry written byte by byte, so names `tar::Builder` would refuse can be tested.
enum E<'a> {
    Dir(&'a str),
    File(&'a str, &'a [u8]),
    Link(&'a str, &'a str),
    Hard(&'a str, &'a str),
}

fn archive(dir: &Path, entries: &[E]) -> PathBuf {
    let path = dir.join("update.app.tar.gz");
    let gz = flate2::write::GzEncoder::new(
        fs::File::create(&path).unwrap(),
        flate2::Compression::fast(),
    );
    let mut builder = tar::Builder::new(gz);
    for entry in entries {
        let mut header = tar::Header::new_old();
        let (name, kind, data, link): (&str, _, &[u8], &str) = match entry {
            E::Dir(n) => (n, tar::EntryType::Directory, b"", ""),
            E::File(n, d) => (n, tar::EntryType::Regular, d, ""),
            E::Link(n, l) => (n, tar::EntryType::Symlink, b"", l),
            E::Hard(n, l) => (n, tar::EntryType::Link, b"", l),
        };
        let old = header.as_old_mut();
        old.name[..name.len()].copy_from_slice(name.as_bytes());
        old.linkname[..link.len()].copy_from_slice(link.as_bytes());
        header.set_entry_type(kind);
        header.set_mode(
            if name.ends_with("MacOS/spectrum") || matches!(entry, E::Dir(_)) {
                0o755
            } else {
                0o644
            },
        );
        header.set_size(data.len() as u64);
        header.set_cksum();
        builder.append(&header, data).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap();
    path
}

fn plist(version: &str) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\"?>\n<plist version=\"1.0\">\n<dict>\n\t<key>CFBundleExecutable</key>\n\t<string>spectrum</string>\n\t<key>CFBundleShortVersionString</key>\n\t<string>{version}</string>\n</dict>\n</plist>\n"
    )
    .into_bytes()
}

fn good_app(version: &str) -> Vec<E<'static>> {
    let plist: &'static [u8] = Box::leak(plist(version).into_boxed_slice());
    vec![
        E::Dir("./Spectrum.app/"),
        E::Dir("Spectrum.app/Contents/"),
        E::File("Spectrum.app/Contents/Info.plist", plist),
        E::Dir("Spectrum.app/Contents/MacOS/"),
        E::File("Spectrum.app/Contents/MacOS/spectrum", b"new app"),
        E::Dir("Spectrum.app/Contents/Frameworks/Lib.framework/Versions/A/"),
        E::File(
            "Spectrum.app/Contents/Frameworks/Lib.framework/Versions/A/Lib",
            b"lib",
        ),
        E::Link(
            "Spectrum.app/Contents/Frameworks/Lib.framework/Versions/Current",
            "A",
        ),
        E::Link(
            "Spectrum.app/Contents/Frameworks/Lib.framework/Lib",
            "Versions/Current/Lib",
        ),
        E::Link("Spectrum.app/Contents/Resources", "../Contents/MacOS"),
        E::Hard(
            "Spectrum.app/Contents/MacOS/spectrum-copy",
            "Spectrum.app/Contents/MacOS/spectrum",
        ),
        E::File("._Spectrum.app", b"AppleDouble"),
    ]
}

#[test]
fn a_nested_app_bundle_unpacks_and_checks_its_version() {
    let tmp = tempfile::tempdir().unwrap();
    let tar = archive(tmp.path(), &good_app("3.1.0"));
    let into = tmp.path().join("stage");
    let app = extract_app(&tar, &into, &v("3.1.0")).unwrap();
    assert_eq!(app, into.join("Spectrum.app"));
    let exe = app.join("Contents/MacOS/spectrum");
    assert_eq!(fs::read(&exe).unwrap(), b"new app");
    assert_eq!(
        fs::metadata(&exe).unwrap().permissions().mode() & 0o111,
        0o111,
        "still runs"
    );
    assert_eq!(
        fs::read(app.join("Contents/Frameworks/Lib.framework/Lib")).unwrap(),
        b"lib",
        "links inside the app work"
    );
    assert!(
        !into.join("._Spectrum.app").exists(),
        "outside the app: skipped"
    );

    // a different version, or no executable, isn't the update
    let other = tmp.path().join("other");
    assert_eq!(
        extract_app(&tar, &other, &v("3.2.0")),
        Err(InstallError::NotSpectrum("3.2.0".into()))
    );
    let plist = plist("3.1.0");
    let no_exe = archive(
        tmp.path(),
        &[E::File("Spectrum.app/Contents/Info.plist", &plist)],
    );
    assert!(matches!(
        extract_app(&no_exe, &tmp.path().join("none"), &v("3.1.0")),
        Err(InstallError::NotSpectrum(_))
    ));
}

#[test]
fn escaping_entries_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let cases: Vec<Vec<E>> = vec![
        vec![E::File("Spectrum.app/../../escape", b"x")],
        vec![E::File("../escape", b"x")],
        vec![E::File("/tmp/spectrum-escape", b"x")],
        vec![E::Link("Spectrum.app/up", "../..")],
        vec![E::Link("Spectrum.app/Contents/up", "../../..")],
        vec![E::Link("Spectrum.app/etc", "/etc")],
        vec![E::Hard("Spectrum.app/passwd", "../../etc/passwd")],
        vec![E::Hard("Spectrum.app/passwd", "/etc/passwd")],
        // a link that stays inside, then a path through it to climb out
        vec![
            E::Dir("Spectrum.app/Contents/"),
            E::Link("Spectrum.app/Contents/x", ".."),
            E::Link("Spectrum.app/Contents/x/y", "../.."),
        ],
    ];
    for (i, entries) in cases.iter().enumerate() {
        let tar = archive(tmp.path(), entries);
        let into = tmp.path().join(format!("stage-{i}"));
        let out = extract_app(&tar, &into, &v("3.1.0"));
        assert!(
            matches!(out, Err(InstallError::Unsafe(_))),
            "case {i}: {out:?}"
        );
    }
    assert!(!tmp.path().join("escape").exists());
    assert!(!Path::new("/tmp/spectrum-escape").exists());
}

#[test]
fn only_a_writable_bundle_updates_in_place() {
    let tmp = tempfile::tempdir().unwrap();
    let apps = tmp.path().join("Applications");
    let exe = apps.join("Spectrum.app/Contents/MacOS/spectrum");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::write(&exe, b"old").unwrap();
    assert_eq!(can_self_update(&exe), Ok(apps.join("Spectrum.app")));
    assert_eq!(
        can_self_update(Path::new("/Users/me/spectrum/target/debug/spectrum")),
        Err(InstallError::NotBundle)
    );
    assert_eq!(
        can_self_update(Path::new(
            "/private/var/folders/x/T/AppTranslocation/ABC/d/Spectrum.app/Contents/MacOS/spectrum"
        )),
        Err(InstallError::ReadOnly)
    );
    fs::set_permissions(&apps, fs::Permissions::from_mode(0o555)).unwrap();
    let locked = can_self_update(&exe);
    fs::set_permissions(&apps, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(locked, Err(InstallError::NotWritable));
}

/// `Applications/Spectrum.app` (the old one) and a staged new one beside it.
fn installed(tmp: &Path) -> Staged {
    let target = tmp.join("Applications/Spectrum.app");
    fs::create_dir_all(target.join("Contents/MacOS")).unwrap();
    fs::write(target.join("Contents/MacOS/spectrum"), b"old app").unwrap();
    let tar = archive(tmp, &good_app("3.1.0"));
    prepare(&tar, &target, &tmp.join("updates"), &v("3.1.0")).unwrap()
}

#[test]
fn the_swap_replaces_the_bundle_and_clears_up() {
    let tmp = tempfile::tempdir().unwrap();
    let staged = installed(tmp.path());
    assert_eq!(
        staged.stage,
        tmp.path().join("Applications/.Spectrum-update-3.1.0"),
        "staged beside the app, so the swap is a rename"
    );
    // a stale .old from an earlier try is replaced
    fs::create_dir_all(tmp.path().join("Applications/Spectrum.app.old")).unwrap();
    swap(&staged).unwrap();
    assert_eq!(
        fs::read(staged.target.join("Contents/MacOS/spectrum")).unwrap(),
        b"new app"
    );
    assert!(!tmp.path().join("Applications/Spectrum.app.old").exists());
    assert!(!staged.stage.exists());
}

#[test]
fn a_failed_swap_puts_the_old_bundle_back() {
    let tmp = tempfile::tempdir().unwrap();
    let staged = installed(tmp.path());
    let old_exe = staged.target.join("Contents/MacOS/spectrum");
    // the new app can't be moved out of its stage
    fs::set_permissions(&staged.stage, fs::Permissions::from_mode(0o555)).unwrap();
    let out = swap(&staged);
    fs::set_permissions(&staged.stage, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(out, Err(InstallError::Io(_))), "{out:?}");
    assert_eq!(fs::read(&old_exe).unwrap(), b"old app");
    assert!(!tmp.path().join("Applications/Spectrum.app.old").exists());

    // the staged app went missing: nothing is touched
    fs::remove_dir_all(&staged.app).unwrap();
    assert!(matches!(swap(&staged), Err(InstallError::NotSpectrum(_))));
    assert_eq!(fs::read(&old_exe).unwrap(), b"old app");
}

#[test]
fn the_helper_waits_for_the_app_to_quit() {
    let mut child = Command::new("/bin/sleep").arg("0.3").spawn().unwrap();
    let pid = child.id();
    assert!(
        !wait_for_exit(pid, Duration::from_millis(50)),
        "still running"
    );
    // reaped, as launchd reaps the quit app
    let reaper = std::thread::spawn(move || child.wait());
    assert!(wait_for_exit(pid, Duration::from_secs(5)));
    reaper.join().unwrap().unwrap();

    // a helper whose app never quits leaves everything as it was
    let tmp = tempfile::tempdir().unwrap();
    let staged = installed(tmp.path());
    let args = helper_args(std::process::id(), &staged);
    assert_eq!(
        parse_helper_args(&args),
        Some((std::process::id(), staged.clone()))
    );
    assert_eq!(parse_helper_args(&args[1..]), None);
    let mut still = Command::new("/bin/sleep").arg("5").spawn().unwrap();
    let start = Instant::now();
    assert!(!wait_for_exit(still.id(), Duration::from_millis(300)));
    assert!(start.elapsed() < Duration::from_secs(2));
    still.kill().unwrap();
    still.wait().unwrap();
    assert_eq!(
        fs::read(staged.target.join("Contents/MacOS/spectrum")).unwrap(),
        b"old app"
    );
}

#[test]
fn the_bundle_comes_from_the_executable() {
    assert_eq!(
        bundle_of(Path::new(
            "/Applications/Spectrum.app/Contents/MacOS/spectrum"
        )),
        Some(PathBuf::from("/Applications/Spectrum.app"))
    );
    assert_eq!(bundle_of(Path::new("/usr/local/bin/spectrum")), None);
    assert_eq!(
        short_version("<key>CFBundleShortVersionString</key>\n\t<string> 3.1.0 </string>"),
        Some("3.1.0")
    );
}
