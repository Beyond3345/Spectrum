use super::{Integration, PROGRAM, SETUP, wide};
use crate::migrate::{PUBLISHER, is_ours};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use winreg::RegKey;
use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_NONE};

pub(super) const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
/// The entry's key, as Tauri's installer named 2.8's, and the one used where another vendor's Spectrum has it.
const KEY: &str = "Spectrum";
const SECOND_KEY: &str = "Beyond3345.Spectrum";
const CLASSES: &str = r"Software\Classes";
const PROG_ID: &str = "Beyond3345.Spectrum.Document";
const OLD_PROG_ID: &str = "Spectrum.Document";
const OWNED_EXTENSIONS: &[&str] = &[".tex", ".ltx", ".bib"];
const EXTENSIONS: &[&str] = &[
    ".tex",
    ".ltx",
    ".bib",
    ".sty",
    ".cls",
    ".clo",
    ".dtx",
    ".ins",
    ".bst",
    ".bbx",
    ".cbx",
    ".lbx",
    ".dbx",
    ".typ",
    ".md",
    ".markdown",
];

pub(super) struct Registration {
    pub directory: PathBuf,
    pub version: Option<String>,
}

pub(super) fn user_key() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

/// The entries of Settings › Apps that are this Spectrum's, the usual key first. Another vendor's program of the
/// same name can have any of them, the usual key too.
fn own_entries(user: &RegKey) -> Vec<(String, RegKey)> {
    let Ok(uninstall) = user.open_subkey(UNINSTALL) else {
        return Vec::new();
    };
    std::iter::once(KEY.to_owned())
        .chain(
            uninstall
                .enum_keys()
                .filter_map(Result::ok)
                .filter(|name| !name.eq_ignore_ascii_case(KEY)),
        )
        .filter_map(|name| uninstall.open_subkey(&name).ok().map(|key| (name, key)))
        .filter(|(_, key)| {
            let publisher = key.get_value::<String, _>("Publisher").ok();
            key.get_value::<String, _>("DisplayName")
                .is_ok_and(|name| name == "Spectrum")
                && is_ours(publisher.as_deref(), location(key).as_deref())
        })
        .collect()
}

pub(super) fn detect(user: &RegKey) -> Option<Registration> {
    own_entries(user).into_iter().find_map(|(_, key)| {
        Some(Registration {
            directory: location(&key).filter(|dir| dir.join(PROGRAM).is_file())?,
            version: key.get_value("DisplayVersion").ok(),
        })
    })
}

fn absolute_dir(path: PathBuf) -> Option<PathBuf> {
    (!path.as_os_str().is_empty() && path.is_absolute()).then_some(path)
}

fn exe_dir_from_command(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    let exe = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next()?
    } else if let Some(idx) = trimmed.to_ascii_lowercase().find(".exe") {
        &trimmed[..idx + 4]
    } else {
        trimmed.split_whitespace().next()?
    };
    let parent = Path::new(exe).parent()?.to_path_buf();
    absolute_dir(parent)
}

fn location(key: &RegKey) -> Option<PathBuf> {
    if let Ok(value) = key.get_value::<OsString, _>("InstallLocation")
        && let Some(dir) = absolute_dir(PathBuf::from(
            value.to_string_lossy().trim().trim_matches('"'),
        ))
    {
        return Some(dir);
    }
    if let Ok(display_icon) = key.get_value::<OsString, _>("DisplayIcon") {
        let icon = display_icon
            .to_string_lossy()
            .split(',')
            .next()
            .unwrap_or_default()
            .trim()
            .trim_matches('"')
            .to_owned();
        if let Some(dir) = Path::new(&icon)
            .parent()
            .and_then(|parent| absolute_dir(parent.to_path_buf()))
        {
            return Some(dir);
        }
    }
    for value_name in ["UninstallString", "QuietUninstallString"] {
        if let Ok(cmd) = key.get_value::<OsString, _>(value_name)
            && let Some(dir) = exe_dir_from_command(&cmd.to_string_lossy())
        {
            return Some(dir);
        }
    }
    None
}

pub(super) fn preferences(user: &RegKey) -> Option<Integration> {
    let (_, key) = own_entries(user).into_iter().next()?;
    Some(Integration {
        desktop: key.get_value::<u32, _>("SpectrumDesktop").ok()? != 0,
        start_menu: key.get_value::<u32, _>("SpectrumStartMenu").ok()? != 0,
        associations: key.get_value::<u32, _>("SpectrumAssociations").ok()? != 0,
    })
}

pub(super) fn register(
    user: &RegKey,
    directory: &Path,
    version: &str,
    integration: Integration,
) -> io::Result<()> {
    let (uninstall, _) = user.create_subkey(UNINSTALL)?;
    let name = own_entries(user).into_iter().next().map_or_else(
        || {
            // there, and not ours
            let taken = uninstall.open_subkey(KEY).is_ok();
            if taken { SECOND_KEY } else { KEY }.to_owned()
        },
        |(name, _)| name,
    );
    let (key, _) = uninstall.create_subkey(name)?;
    let mut icon = directory.join(PROGRAM).into_os_string();
    icon.push(",0");
    for (name, value) in [
        ("DisplayName", OsString::from("Spectrum")),
        ("DisplayVersion", OsString::from(version)),
        ("Publisher", OsString::from(PUBLISHER)),
        ("InstallLocation", directory.as_os_str().to_owned()),
        ("DisplayIcon", icon),
        (
            "UninstallString",
            command(&directory.join(SETUP), " --uninstall"),
        ),
        (
            "QuietUninstallString",
            command(&directory.join(SETUP), " --uninstall --silent"),
        ),
        ("ModifyPath", command(&directory.join(SETUP), " --repair")),
    ] {
        key.set_value(name, &value)?;
    }
    for (name, value) in [
        ("NoModify", 1),
        ("NoRepair", 0),
        ("SpectrumDesktop", u32::from(integration.desktop)),
        ("SpectrumStartMenu", u32::from(integration.start_menu)),
        ("SpectrumAssociations", u32::from(integration.associations)),
    ] {
        key.set_value(name, &value)?;
    }
    Ok(())
}

pub(super) fn unregister(user: &RegKey, directory: &Path) -> io::Result<()> {
    // its files are gone by now, the program too, so the folder alone tells
    let mut own = own_entries(user);
    own.retain(|(_, key)| location(key).is_some_and(|dir| super::same_path(&dir, directory)));
    if own.is_empty() {
        return Ok(());
    }
    set_associations(user, directory, false)?;
    let uninstall = user.open_subkey_with_flags(UNINSTALL, KEY_READ | KEY_WRITE)?;
    for (name, _) in own {
        gone(uninstall.delete_subkey_all(name))?;
    }
    Ok(())
}

pub(super) fn set_associations(user: &RegKey, directory: &Path, enabled: bool) -> io::Result<()> {
    if enabled {
        let (classes, _) = user.create_subkey(CLASSES)?;
        let (app, _) = classes.create_subkey(PROG_ID)?;
        app.set_value("", &"Spectrum document")?;
        app.create_subkey("DefaultIcon")?
            .0
            .set_value("", &command(&directory.join(PROGRAM), ",0"))?;
        app.create_subkey(r"shell\open\command")?
            .0
            .set_value("", &command(&directory.join(PROGRAM), " \"%1\""))?;
        for extension in EXTENSIONS {
            if OWNED_EXTENSIONS.contains(extension) {
                let (key, _) = classes.create_subkey(extension)?;
                let system_default = RegKey::predef(HKEY_CLASSES_ROOT)
                    .open_subkey(extension)
                    .and_then(|key| key.get_value::<String, _>(""))
                    .unwrap_or_default();
                let user_default = key.get_value::<String, _>("").unwrap_or_default();
                if system_default.is_empty() && user_default.is_empty() {
                    key.set_value("", &PROG_ID)?;
                }
            }
            let path = Path::new(extension).join("OpenWithProgids");
            let (key, _) = classes.create_subkey(path)?;
            key.set_raw_value(
                PROG_ID,
                &winreg::RegValue {
                    bytes: std::borrow::Cow::Borrowed(&[]),
                    vtype: REG_NONE,
                },
            )?;
        }
    } else {
        let classes = match user.open_subkey_with_flags(CLASSES, KEY_READ | KEY_WRITE) {
            Ok(key) => key,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        // up to 3.0.1's name for it, which another vendor's Spectrum may use too
        let old = classes
            .open_subkey(OLD_PROG_ID.to_owned() + r"\shell\open\command")
            .and_then(|key| key.get_value::<String, _>(""))
            .ok()
            .and_then(|open| exe_dir_from_command(&open))
            .is_some_and(|dir| super::same_path(&dir, directory));
        for extension in EXTENSIONS {
            if OWNED_EXTENSIONS.contains(extension)
                && let Ok(key) = classes.open_subkey_with_flags(extension, KEY_READ | KEY_WRITE)
                && key
                    .get_value::<String, _>("")
                    .is_ok_and(|value| value == PROG_ID)
            {
                gone(key.delete_value(""))?;
            }
            let path = Path::new(extension).join("OpenWithProgids");
            match classes.open_subkey_with_flags(path, KEY_WRITE) {
                Ok(key) => {
                    gone(key.delete_value(PROG_ID))?;
                    if old {
                        gone(key.delete_value(OLD_PROG_ID))?;
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        gone(classes.delete_subkey_all(PROG_ID))?;
        if old {
            gone(classes.delete_subkey_all(OLD_PROG_ID))?;
        }
    }
    // SAFETY: SHCNF_IDLIST allows null item pointers for a global association notification.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}

fn command(exe: &Path, arguments: &str) -> OsString {
    let mut command = OsString::from("\"");
    command.push(exe);
    command.push("\"");
    command.push(arguments);
    command
}

pub(super) fn gone(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

pub(super) fn notify_shell_path(path: &Path) {
    use windows::Win32::UI::Shell::{SHCNE_UPDATEITEM, SHCNF_PATHW};
    let path = wide(path.as_os_str());
    // SAFETY: the UTF-16 string lives for the duration of the call.
    unsafe {
        SHChangeNotify(
            SHCNE_UPDATEITEM,
            SHCNF_PATHW,
            Some(path.as_ptr().cast()),
            None,
        );
    };
}
