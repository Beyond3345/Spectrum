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
    run(Some("--uninstall"));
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
