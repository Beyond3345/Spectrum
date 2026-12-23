use super::registry::UNINSTALL;
use super::*;
use std::ffi::OsString;

#[test]
fn silent_install_repairs_and_uninstalls_in_an_isolated_windows_profile() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("payload");
    fs::create_dir_all(source.join("assets")).unwrap();
    fs::write(source.join(PROGRAM), b"MZ test application").unwrap();
    fs::write(source.join("assets/data.txt"), b"resources").unwrap();
    let stub = root.path().join("stub.exe");
    fs::write(&stub, b"MZ setup stub").unwrap();
    let exe = root.path().join("test-setup.exe");
    payload::pack(&stub, &source, &exe).unwrap();

    let target = root.path().join("Spectrum");
    let profile = root.path().join("profile");
    let key_name = format!(r"Software\Spectrum.Setup.Tests.{}", std::process::id());
    let hkcu = registry::user_key();
    let run = |mode: Option<&str>| {
        let mut args = vec![
            OsString::from("--silent"),
            "--dir".into(),
            target.as_os_str().into(),
        ];
        args.extend(mode.map(OsString::from));
        let (key, _) = hkcu.create_subkey(&key_name).unwrap();
        let setup = Setup::with_environment(
            Options::parse(args).unwrap(),
            exe.clone(),
            shell::Folders {
                local: profile.clone(),
                roaming: profile.join("Roaming"),
                programs: profile.join("Start Menu"),
                desktop: profile.join("Desktop"),
                documents: profile.join("Documents"),
            },
            key,
        )
        .unwrap();
        setup.execute(|_, _| {}).unwrap();
    };
    fs::create_dir_all(profile.join("Documents/Spectrum")).unwrap();
    fs::write(profile.join("Documents/Spectrum/example.tex"), b"project").unwrap();
    fs::create_dir_all(profile.join("Roaming/com.beyond3345.spectrum")).unwrap();
    fs::write(
        profile.join("Roaming/com.beyond3345.spectrum/settings.json"),
        b"settings",
    )
    .unwrap();
    run(None);
    assert_eq!(
        fs::read(target.join(PROGRAM)).unwrap(),
        b"MZ test application"
    );
    assert!(target.join(SETUP).is_file());
    assert!(profile.join("Start Menu/Spectrum.lnk").is_file());
    let damaged = target.join("assets/data.txt");
    fs::write(&damaged, b"damaged").unwrap();
    run(Some("--repair"));
    assert_eq!(fs::read(damaged).unwrap(), b"resources");
    fs::create_dir(profile.join("Spectrum")).unwrap();
    fs::write(profile.join("Spectrum/keys.dpapi"), b"keep me").unwrap();
    let entry = format!(r"{key_name}\{UNINSTALL}\Spectrum");
    assert!(hkcu.open_subkey(&entry).is_ok());
    run(Some("--uninstall"));
    // it stayed once: Setup looked for it by the program it had just deleted
    assert!(hkcu.open_subkey(&entry).is_err());
    assert!(!target.exists());
    assert!(!profile.join("Start Menu/Spectrum.lnk").exists());
    assert!(profile.join("Spectrum/keys.dpapi").is_file());
    assert_eq!(
        fs::read(profile.join("Documents/Spectrum/example.tex")).unwrap(),
        b"project"
    );
    assert_eq!(
        fs::read(profile.join("Roaming/com.beyond3345.spectrum/settings.json")).unwrap(),
        b"settings"
    );
    assert!(registry::detect(&hkcu.open_subkey(&key_name).unwrap()).is_none());
    hkcu.delete_subkey_all(&key_name).unwrap();
}

/// A profile of its own: folders, and a key that stands for HKCU.
struct Profile {
    root: tempfile::TempDir,
    key: String,
}

impl Profile {
    fn new(name: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("payload");
        fs::create_dir(&source).unwrap();
        fs::write(source.join(PROGRAM), b"MZ test application").unwrap();
        fs::write(source.join("helper.dll"), b"MZ helper").unwrap();
        let stub = root.path().join("stub.exe");
        fs::write(&stub, b"MZ setup stub").unwrap();
        payload::pack(&stub, &source, &root.path().join("test-setup.exe")).unwrap();
        let key = format!(
            r"Software\Spectrum.Setup.Tests.{name}.{}",
            std::process::id()
        );
        Self { root, key }
    }

    fn local(&self) -> PathBuf {
        self.root.path().join("profile")
    }

    fn key(&self) -> RegKey {
        registry::user_key().create_subkey(&self.key).unwrap().0
    }

    fn setup(&self, args: &[&str]) -> Setup {
        let local = self.local();
        Setup::with_environment(
            Options::parse(args.iter().map(OsString::from)).unwrap(),
            self.root.path().join("test-setup.exe"),
            shell::Folders {
                roaming: local.join("Roaming"),
                programs: local.join("Start Menu"),
                desktop: local.join("Desktop"),
                documents: local.join("Documents"),
                local,
            },
            self.key(),
        )
        .unwrap()
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = registry::user_key().delete_subkey_all(&self.key);
    }
}

/// core-06: an uninstall with Spectrum open took what it could and left a broken app.
#[test]
fn an_uninstall_with_spectrum_open_touches_nothing() {
    use std::os::windows::fs::OpenOptionsExt as _;
    const SHARE_READ_AND_DELETE: u32 = 0x1 | 0x4;
    let profile = Profile::new("open");
    profile.setup(&["--silent"]).execute(|_, _| {}).unwrap();
    let target = profile.local().join("Programs/Spectrum");
    let before = fs::read_dir(&target).unwrap().count();
    // Windows holds a running program so: it can be read or renamed, not written
    let running = OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_AND_DELETE)
        .open(target.join(PROGRAM))
        .unwrap();
    let uninstall = || {
        profile
            .setup(&["--silent", "--uninstall"])
            .execute(|_, _| {})
    };
    assert!(
        matches!(uninstall(), Err(Error::Io(error)) if error.kind() == io::ErrorKind::TimedOut)
    );
    assert_eq!(fs::read_dir(&target).unwrap().count(), before);
    assert!(profile.local().join("Start Menu/Spectrum.lnk").is_file());
    drop(running);
    uninstall().unwrap();
    assert!(!target.exists());
}

/// core-13: another vendor's Spectrum, with the usual key, folder and shortcut.
#[test]
fn another_vendors_spectrum_is_left_alone() {
    let profile = Profile::new("other");
    let theirs = profile.local().join("Spectrum");
    fs::create_dir_all(&theirs).unwrap();
    for name in [PROGRAM, "uninstall.exe", "WebView2Loader.dll"] {
        fs::write(theirs.join(name), b"MZ theirs").unwrap();
    }
    let usual = format!(r"{UNINSTALL}\Spectrum");
    let (entry, _) = profile.key().create_subkey(&usual).unwrap();
    entry.set_value("DisplayName", &"Spectrum").unwrap();
    entry.set_value("Publisher", &"Spectrum Inc.").unwrap();
    entry
        .set_value("InstallLocation", &theirs.as_os_str())
        .unwrap();

    let setup = profile.setup(&["--silent"]);
    let ours = profile.local().join("Programs/Spectrum");
    assert!(same_path(&setup.directory, &ours));
    assert!(matches!(setup.action, Action::Install));
    setup.execute(|_, _| {}).unwrap();
    assert!(same_path(
        &registry::detect(&profile.key()).unwrap().directory,
        &ours
    ));
    profile
        .setup(&["--silent", "--uninstall"])
        .execute(|_, _| {})
        .unwrap();
    assert!(!ours.exists());
    assert!(registry::detect(&profile.key()).is_none());
    assert_eq!(fs::read(theirs.join(PROGRAM)).unwrap(), b"MZ theirs");
    let entry = profile.key().open_subkey(&usual).unwrap();
    assert_eq!(
        entry.get_value::<String, _>("Publisher").unwrap(),
        "Spectrum Inc."
    );

    let into_theirs = profile.setup(&["--silent", "--dir", theirs.to_str().unwrap()]);
    assert!(matches!(
        into_theirs.execute(|_, _| {}),
        Err(Error::Occupied(_))
    ));
}

/// B-338: 2.x's own files stayed after an upgrade. Its folder is `%LOCALAPPDATA%\Spectrum`, told by its files.
#[test]
fn an_upgrade_from_2_x_takes_its_files_and_a_failed_one_puts_them_back() {
    let profile = Profile::new("v2");
    let old = profile.local().join("Spectrum");
    for file in [
        PROGRAM,
        "uninstall.exe",
        "node.exe",
        "backend/server.mjs",
        "frontend/index.html",
        "dictionaries/en_AU.dic",
        "templates/manifest.json",
    ] {
        fs::create_dir_all(old.join(file).parent().unwrap()).unwrap();
        fs::write(old.join(file), b"2.8.1").unwrap();
    }
    fs::write(old.join("frontend/notes.txt"), b"mine").unwrap();
    let upgrade = || {
        let setup = profile.setup(&["--silent", "--no-relaunch"]);
        assert!(same_path(&setup.directory, &old));
        assert_eq!(setup.action, Action::Update);
        setup.execute(|_, _| {})
    };

    // the new helper.dll can't replace a folder, so nothing may change
    fs::create_dir(old.join("helper.dll")).unwrap();
    assert!(upgrade().is_err());
    for file in [PROGRAM, "uninstall.exe", "node.exe", "backend/server.mjs"] {
        assert_eq!(fs::read(old.join(file)).unwrap(), b"2.8.1", "{file}");
    }
    assert!(holds_spectrum(&old) && !old.join(INVENTORY).exists());

    fs::remove_dir(old.join("helper.dll")).unwrap();
    upgrade().unwrap();
    assert_eq!(fs::read(old.join(PROGRAM)).unwrap(), b"MZ test application");
    for gone in ["uninstall.exe", "node.exe", "backend"] {
        assert!(!old.join(gone).exists(), "{gone}");
    }
    // a file of the person's own keeps its folder, and 3.x's folders aren't 2.x's to take
    assert_eq!(fs::read(old.join("frontend/notes.txt")).unwrap(), b"mine");
    assert!(old.join("frontend/index.html").is_file());
    assert!(old.join("templates/manifest.json").is_file());

    // still told as ours with node.exe and backend gone: a repair, then an uninstall
    assert!(holds_spectrum(&old));
    let repair = profile.setup(&["--silent", "--repair"]);
    assert!(same_path(&repair.directory, &old));
    repair.execute(|_, _| {}).unwrap();
    let uninstall = profile.setup(&["--silent", "--uninstall"]);
    assert!(same_path(&uninstall.directory, &old));
    uninstall.execute(|_, _| {}).unwrap();
    assert!(!old.join(PROGRAM).exists());
    assert_eq!(fs::read(old.join("frontend/notes.txt")).unwrap(), b"mine");
}

#[test]
fn publish_restores_previous_files_when_a_later_replacement_fails() {
    let root = tempfile::tempdir().unwrap();
    let old = root.path().join("installed");
    let new = root.path().join("staged");
    fs::create_dir_all(old.join("z.dll")).unwrap();
    fs::create_dir(&new).unwrap();
    fs::write(old.join("a.dll"), b"old").unwrap();
    fs::write(new.join("a.dll"), b"new").unwrap();
    fs::write(new.join("z.dll"), b"new").unwrap();
    assert!(files::publish(&new, &old, &[PathBuf::from("a.dll")], root.path()).is_err());
    assert_eq!(fs::read(old.join("a.dll")).unwrap(), b"old");
    assert!(old.join("z.dll").is_dir());
    assert!(!old.join(INVENTORY).exists());
}
