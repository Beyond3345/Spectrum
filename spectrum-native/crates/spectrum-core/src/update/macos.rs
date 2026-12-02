//! The macOS self-update (U11): the verified `Spectrum_<ver>_aarch64.app.tar.gz` is unpacked beside the
//! running bundle (or in the updates folder when that can't be written), checked, and swapped in by a
//! helper once the app has quit: the old bundle moves aside, the new one moves in, and on any failure
//! the old one comes back. The bundle replaced is the one running, wherever it is (decision 241).
//! Ad-hoc signed builds work: there is no Developer ID check.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::Version;

/// The app's first argument when it runs as the swap helper.
pub const HELPER_FLAG: &str = "--apply-update";
/// How long the helper waits for the app to quit.
pub const WAIT: Duration = Duration::from_secs(30);
const APP: &str = "Spectrum.app";

/// Why the update can't be put in place, or failed. Display is the user's copy.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InstallError {
    #[error(
        "Spectrum isn’t running from an app bundle, so it can’t replace itself. The release page has the new version."
    )]
    NotBundle,
    #[error(
        "Move Spectrum to Applications to update in place. This copy runs from a disk image or a quarantined folder that can’t be changed."
    )]
    ReadOnly,
    #[error(
        "Move Spectrum to Applications to update in place. You can’t change the folder this copy is in."
    )]
    NotWritable,
    #[error("The update’s archive holds a path outside the app ({0}), so it wasn’t used.")]
    Unsafe(String),
    #[error("The update’s archive isn’t a Spectrum {0} app.")]
    NotSpectrum(String),
    #[error("Spectrum didn’t quit in time, so the update wasn’t put in place.")]
    StillRunning,
    #[error("The update couldn’t be put in place: {0}. Your current Spectrum was kept.")]
    Io(String),
}

impl InstallError {
    /// The user's copy (Display) in the UI's language; Display stays English for the logs.
    pub fn words(&self) -> String {
        use crate::notices::Key as K;
        use crate::{notice_fill as fill, notice_text as t};
        let key = match self {
            Self::NotBundle => K::InstallNotBundle,
            Self::ReadOnly => K::InstallReadOnly,
            Self::NotWritable => K::InstallNotWritable,
            Self::Unsafe(path) => return fill(K::InstallUnsafe, &[("path", path)]),
            Self::NotSpectrum(version) => {
                return fill(K::InstallNotSpectrum, &[("version", version)]);
            }
            Self::StillRunning => K::InstallStillRunning,
            Self::Io(error) => return fill(K::InstallIo, &[("error", error)]),
        };
        t(key).to_owned()
    }
}

#[allow(clippy::needless_pass_by_value)] // map_err hands the error over
fn io_err(e: io::Error) -> InstallError {
    InstallError::Io(e.to_string())
}

/// `…/Spectrum.app/Contents/MacOS/spectrum` → `…/Spectrum.app`.
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && app.extension()? == "app")
        .then(|| app.to_path_buf())
}

/// The bundle this copy can replace, or why it can't: not a bundle (`cargo run`), a disk image or App
/// Translocation, or a folder the user can't write.
pub fn can_self_update(exe: &Path) -> Result<PathBuf, InstallError> {
    let app = bundle_of(exe).ok_or(InstallError::NotBundle)?;
    if app
        .components()
        .any(|c| c.as_os_str() == "AppTranslocation")
    {
        return Err(InstallError::ReadOnly);
    }
    let parent = app.parent().ok_or(InstallError::NotBundle)?;
    let probe = parent.join(format!(".spectrum-update-probe-{}", std::process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            Ok(app)
        }
        Err(e) if e.kind() == io::ErrorKind::ReadOnlyFilesystem => Err(InstallError::ReadOnly),
        Err(_) => Err(InstallError::NotWritable),
    }
}

/// An update unpacked and checked, waiting for the swap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    /// The bundle replaced.
    pub target: PathBuf,
    /// The new bundle.
    pub app: PathBuf,
    /// The folder holding it, removed after the swap.
    pub stage: PathBuf,
}

/// Unpacks `archive` for `target` (the running bundle): into `.Spectrum-update-<ver>` beside it, so the
/// swap is a rename, else into `updates_dir`. Blocking.
pub fn prepare(
    archive: &Path,
    target: &Path,
    updates_dir: &Path,
    version: &Version,
) -> Result<Staged, InstallError> {
    let beside = target
        .parent()
        .map(|p| p.join(format!(".Spectrum-update-{version}")));
    let fallback = updates_dir.join(format!("stage-{version}"));
    let stage = match beside {
        Some(dir) if fresh_dir(&dir).is_ok() => dir,
        _ => {
            fresh_dir(&fallback).map_err(io_err)?;
            fallback
        }
    };
    match extract_app(archive, &stage, version) {
        Ok(app) => Ok(Staged {
            target: target.to_path_buf(),
            app,
            stage,
        }),
        Err(e) => {
            let _ = fs::remove_dir_all(&stage);
            Err(e)
        }
    }
}

fn fresh_dir(dir: &Path) -> io::Result<()> {
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    fs::create_dir_all(dir)
}

/// A path inside the archive made only of plain names (`.` allowed), or `None`.
fn plain(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Normal(name) => out.push(name),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Whether a symlink at `entry` (plain, under `Spectrum.app`) pointing at `target` stays in the app.
fn link_stays_inside(entry: &Path, target: &Path) -> bool {
    let mut depth = entry.parent().map_or(0, |p| p.components().count());
    for c in target.components() {
        match c {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir if depth > 1 => depth -= 1,
            _ => return false,
        }
    }
    true
}

/// Whether `rel` under `root` passes through a link an earlier entry made (then a path's place on
/// disk isn't what it reads as, and the checks above can't hold).
fn through_link(root: &Path, rel: &Path) -> bool {
    let mut at = root.to_path_buf();
    for part in rel.components() {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Ok(meta) if meta.file_type().is_symlink() => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

/// Unpacks a `.app.tar.gz` into `into` and returns its `Spectrum.app`, refusing absolute paths, `..`,
/// links that leave the app and anything but files, folders and links; entries outside `Spectrum.app`
/// (such as macOS's `._` files) are skipped. The app must hold `Contents/MacOS/spectrum` and an
/// `Info.plist` naming `version`. Blocking.
pub fn extract_app(
    archive: &Path,
    into: &Path,
    version: &Version,
) -> Result<PathBuf, InstallError> {
    let file = fs::File::open(archive).map_err(io_err)?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    tar.set_preserve_permissions(true);
    fs::create_dir_all(into).map_err(io_err)?;
    for entry in tar.entries().map_err(io_err)? {
        let mut entry = entry.map_err(io_err)?;
        let raw = entry.path().map_err(io_err)?.into_owned();
        let shown = raw.display().to_string();
        let path = plain(&raw).ok_or_else(|| InstallError::Unsafe(shown.clone()))?;
        if path.components().next().map(Component::as_os_str) != Some(APP.as_ref()) {
            continue;
        }
        let kind = entry.header().entry_type();
        let link = entry
            .link_name()
            .map_err(io_err)?
            .map(std::borrow::Cow::into_owned);
        let safe = match (kind, &link) {
            (
                tar::EntryType::Regular | tar::EntryType::Continuous | tar::EntryType::Directory,
                _,
            ) => true,
            (tar::EntryType::Symlink, Some(target)) => link_stays_inside(&path, target),
            (tar::EntryType::Link, Some(target)) => plain(target).is_some_and(|t| {
                t.components().next().map(Component::as_os_str) == Some(APP.as_ref())
            }),
            _ => false,
        };
        let parent = path.parent().unwrap_or(Path::new(""));
        if !safe || through_link(into, parent) {
            return Err(InstallError::Unsafe(shown));
        }
        if !entry.unpack_in(into).map_err(io_err)? {
            return Err(InstallError::Unsafe(shown));
        }
    }
    let app = into.join(APP);
    let named = fs::read_to_string(app.join("Contents/Info.plist"))
        .ok()
        .and_then(|p| short_version(&p).and_then(Version::parse));
    if !app.join("Contents/MacOS/spectrum").is_file() || named.as_ref() != Some(version) {
        return Err(InstallError::NotSpectrum(version.to_string()));
    }
    Ok(app)
}

/// `CFBundleShortVersionString` in an XML `Info.plist`.
fn short_version(plist: &str) -> Option<&str> {
    let (_, after) = plist.split_once("<key>CFBundleShortVersionString</key>")?;
    let value = after.trim_start().strip_prefix("<string>")?;
    Some(value.split_once("</string>")?.0.trim())
}

/// `Spectrum.app` → `Spectrum.app.old`.
fn aside(target: &Path) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".old");
    target.with_file_name(name)
}

/// Moves `from` to `to`; across volumes, copies with `ditto` and removes `from`.
fn move_dir(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            let ok = Command::new("/usr/bin/ditto")
                .arg(from)
                .arg(to)
                .status()?
                .success();
            if !ok || !to.join("Contents/MacOS/spectrum").is_file() {
                return Err(io::Error::other("ditto couldn’t copy the app"));
            }
            let _ = fs::remove_dir_all(from);
            Ok(())
        }
        other => other,
    }
}

/// Swaps `staged.app` in for `staged.target`: the old bundle moves to `<target>.old`, the new one in;
/// if that fails the old one comes back. Then `.old` and the stage are removed.
pub fn swap(staged: &Staged) -> Result<(), InstallError> {
    let Staged { target, app, stage } = staged;
    if !app.join("Contents/MacOS/spectrum").is_file() {
        return Err(InstallError::NotSpectrum("new".into()));
    }
    let old = aside(target);
    if old.exists() {
        fs::remove_dir_all(&old).map_err(io_err)?;
    }
    fs::rename(target, &old).map_err(io_err)?;
    if let Err(e) = move_dir(app, target) {
        if target.exists() {
            let _ = fs::remove_dir_all(target);
        }
        fs::rename(&old, target).map_err(io_err)?;
        return Err(io_err(e));
    }
    for leftover in [&old, stage] {
        if let Err(err) = fs::remove_dir_all(leftover) {
            tracing::warn!(%err, path = %leftover.display(), "can't clear after the update");
        }
    }
    Ok(())
}

/// Whether process `pid` is still running.
#[allow(unsafe_code)]
fn alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 sends nothing; kill only says whether the process exists.
    let answer = unsafe { libc::kill(pid, 0) };
    answer == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Waits up to `timeout` for `pid` to exit; false if it's still running.
pub fn wait_for_exit(pid: u32, timeout: Duration) -> bool {
    let until = Instant::now() + timeout;
    while alive(pid) {
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// The helper's arguments after [`HELPER_FLAG`].
fn helper_args(pid: u32, staged: &Staged) -> Vec<OsString> {
    vec![
        pid.to_string().into(),
        staged.target.clone().into(),
        staged.app.clone().into(),
        staged.stage.clone().into(),
    ]
}

fn parse_helper_args(args: &[OsString]) -> Option<(u32, Staged)> {
    let [pid, target, app, stage] = args else {
        return None;
    };
    Some((
        pid.to_str()?.parse().ok()?,
        Staged {
            target: target.into(),
            app: app.into(),
            stage: stage.into(),
        },
    ))
}

/// Starts the helper (this executable with [`HELPER_FLAG`]) detached; the app quits next.
pub fn hand_off(staged: &Staged) -> io::Result<()> {
    use std::os::unix::process::CommandExt as _;
    Command::new(std::env::current_exe()?)
        .arg(HELPER_FLAG)
        .args(helper_args(std::process::id(), staged))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(drop)
}

/// The helper (`spectrum --apply-update <pid> <target> <app> <stage>`): waits for the app to quit,
/// swaps, and opens whichever app is in place. If the app never quits nothing changes.
pub fn run_helper(args: &[OsString]) -> Result<(), InstallError> {
    let (pid, staged) =
        parse_helper_args(args).ok_or_else(|| InstallError::Io("bad helper arguments".into()))?;
    if !wait_for_exit(pid, WAIT) {
        return Err(InstallError::StillRunning);
    }
    let swapped = swap(&staged);
    if let Err(err) = &swapped {
        tracing::error!(%err, "the update wasn't put in place");
    }
    let _ = Command::new("/usr/bin/open")
        .arg("-n")
        .arg(&staged.target)
        .status();
    swapped
}

#[cfg(test)]
mod tests;
