use super::{Integration, PROGRAM, SETUP, wide};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use winreg::RegKey;
use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_NONE};

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Spectrum";
const CLASSES: &str = r"Software\Classes";
const PROG_ID: &str = "Beyond3345.Spectrum.Document";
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

pub(super) fn detect(user: &RegKey) -> Option<Registration> {
    let key = user
        .open_subkey(UNINSTALL)
        .ok()
        .filter(|key| location(key).is_some_and(|dir| dir.join(PROGRAM).is_file()))
        .or_else(|| {
            // NSIS uses the product name in most builds. Only consider other entries
            // that identify themselves as Spectrum and point to its executable.
            let uninstall = user.open_subkey(Path::new(UNINSTALL).parent()?).ok()?;
            uninstall
                .enum_keys()
                .filter_map(Result::ok)
                .filter_map(|name| uninstall.open_subkey(name).ok())
                .find(|key| {
                    key.get_value::<String, _>("DisplayName")
                        .is_ok_and(|name| name == "Spectrum")
                        && location(key).is_some_and(|dir| dir.join(PROGRAM).is_file())
                })
        })?;
    Some(Registration {
        directory: location(&key)?,
        version: key.get_value("DisplayVersion").ok(),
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
    let key = user.open_subkey(UNINSTALL).ok()?;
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
    let (key, _) = user.create_subkey(UNINSTALL)?;
    let mut icon = directory.join(PROGRAM).into_os_string();
    icon.push(",0");
    for (name, value) in [
        ("DisplayName", OsString::from("Spectrum")),
        ("DisplayVersion", OsString::from(version)),
        ("Publisher", OsString::from("Beyond3345")),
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
    if detect(user).is_some_and(|reg| super::same_path(&reg.directory, directory)) {
        set_associations(user, directory, false)?;
        gone(user.delete_subkey_all(UNINSTALL))?;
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
                    gone(key.delete_value("Spectrum.Document"))?;
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        gone(classes.delete_subkey_all(PROG_ID))?;
        gone(classes.delete_subkey_all("Spectrum.Document"))?;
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
