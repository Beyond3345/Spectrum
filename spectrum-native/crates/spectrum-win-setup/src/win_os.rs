//! Per-user Windows lifecycle and operating system integration.

mod files;
mod registry;
mod shell;

use crate::cli::{Mode, Options};
use crate::migrate::{INVENTORY, PROGRAM, VERSION_FILE, holds_spectrum};
use crate::{migrate, payload};
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::os::windows::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use winreg::RegKey;

const SETUP: &str = "spectrum-setup.exe";
/// Why the last update didn't apply: Spectrum shows it at its next start (`spectrum_core::update::windows`).
const FAILURE_FILE: &str = "update-failed.txt";
/// Spectrum's folder in `%LOCALAPPDATA%`.
const LOCAL_FOLDER: &str = "com.beyond3345.spectrum";
const DEFAULT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy)]
pub(crate) struct Integration {
    pub desktop: bool,
    pub start_menu: bool,
    pub associations: bool,
}

impl Default for Integration {
    fn default() -> Self {
        Self {
            desktop: false,
            start_menu: true,
            associations: true,
        }
    }
}

impl Integration {
    const NONE: Self = Self {
        desktop: false,
        start_menu: false,
        associations: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Install,
    Update,
    Repair,
    Uninstall,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Payload(#[from] payload::Error),
    #[error("Choose a dedicated Spectrum installation folder. {0} already contains other files.")]
    Occupied(PathBuf),
    #[error("Spectrum is already installed in {0}. Use that folder for servicing.")]
    WrongDirectory(PathBuf),
    #[error("A Spectrum installation was not found in {0}.")]
    Missing(PathBuf),
    #[error("The setup payload does not contain spectrum.exe.")]
    Incomplete,
    #[error("The setup payload contains a reserved installer file: {0}")]
    Reserved(&'static str),
    #[error(
        "Cannot remove app data from {0} because it contains a project or a redirected folder."
    )]
    ProtectedData(PathBuf),
    #[error("Another Spectrum Setup operation is in progress.")]
    Busy,
    #[error("Setup stopped unexpectedly")]
    Stopped,
}

pub(crate) struct Setup {
    pub directory: PathBuf,
    pub current_version: Option<String>,
    pub version: &'static str,
    pub integration: Integration,
    pub action: Action,
    pub options: Options,
    exe: PathBuf,
    folders: shell::Folders,
    registry: RegKey,
}

impl Setup {
    pub fn current(options: Options) -> Result<Self, Error> {
        Self::with_environment(
            options,
            std::env::current_exe()?,
            shell::Folders::current()?,
            registry::user_key(),
        )
    }

    fn with_environment(
        options: Options,
        exe: PathBuf,
        folders: shell::Folders,
        registry: RegKey,
    ) -> Result<Self, Error> {
        let installed = registry::detect(&registry);
        let default = folders.local.join("Programs/Spectrum");
        // Tauri 2.8.x NSIS installs per-user into %LOCALAPPDATA%\Spectrum by default.
        let legacy_default = folders.local.join("Spectrum");
        let legacy_installed = holds_spectrum(&legacy_default).then_some(legacy_default.as_path());
        let offline = exe.parent().filter(|path| path.join(INVENTORY).is_file());
        let directory = std::path::absolute(
            options
                .directory
                .as_deref()
                .or(offline)
                .or_else(|| installed.as_ref().map(|reg| reg.directory.as_path()))
                .or(legacy_installed)
                .unwrap_or(&default),
        )?;
        let registered = installed.filter(|reg| same_path(&reg.directory, &directory));
        let ours = registered.is_some() || holds_spectrum(&directory);
        let current_version = registered.and_then(|reg| reg.version).or_else(|| {
            fs::read_to_string(directory.join(VERSION_FILE))
                .ok()
                .map(|s| s.trim().into())
        });
        let version = option_env!("SPECTRUM_VERSION").unwrap_or(DEFAULT_VERSION);
        let action = match options.mode {
            Mode::Update => Action::Update,
            Mode::Repair => Action::Repair,
            Mode::Uninstall => Action::Uninstall,
            Mode::Auto if current_version.as_deref() == Some(version) => Action::Repair,
            Mode::Auto if ours => Action::Update,
            Mode::Auto => Action::Install,
        };
        let integration = registry::preferences(&registry).unwrap_or_default();
        Ok(Self {
            directory,
            current_version,
            version,
            integration,
            action,
            options,
            exe,
            folders,
            registry,
        })
    }

    pub fn execute(&self, progress: impl FnMut(u64, u64)) -> Result<(), Error> {
        let failure = self.folders.local.join(LOCAL_FOLDER).join(FAILURE_FILE);
        let _ = fs::remove_file(&failure);
        // first of all: until it has quit there is nothing to start again
        let quit = self.options.pid.map_or(Ok(()), shell::wait_for_exit);
        let still_open = quit.is_err();
        let done = quit
            .map_err(Error::from)
            .and_then(|()| self.change(progress));
        // nobody is watching a silent update: Spectrum says why at its next start
        if self.options.silent
            && self.options.pid.is_some()
            && let Err(error) = &done
        {
            let _ = fs::write(&failure, crate::ui::error_text(error));
        }
        if self.action != Action::Update {
            return done;
        }
        // another Setup at work here has Spectrum's files half replaced
        let busy = matches!(done, Err(Error::Busy));
        if self.options.starts_spectrum(done.is_ok())
            && !(still_open || busy)
            && self.directory.join(PROGRAM).is_file()
        {
            let started = shell::relaunch(&self.directory);
            if done.is_ok() {
                started?;
            }
        }
        done
    }

    fn change(&self, progress: impl FnMut(u64, u64)) -> Result<(), Error> {
        let _guard = self.lock()?;
        self.validate_directory()?;
        if self.action == Action::Uninstall {
            self.uninstall()
        } else {
            self.install(progress)
        }
    }

    fn lock(&self) -> Result<File, Error> {
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.folders.local.join("Spectrum.Setup.lock"))?;
        match lock.try_lock() {
            Ok(()) => Ok(lock),
            Err(std::fs::TryLockError::WouldBlock) => Err(Error::Busy),
            Err(std::fs::TryLockError::Error(error)) => Err(error.into()),
        }
    }

    fn validate_directory(&self) -> Result<(), Error> {
        let dir = &self.directory;
        let protected = [
            self.folders.documents.join("Spectrum"),
            self.folders.roaming.join("Spectrum"),
            self.folders.roaming.join("com.beyond3345.spectrum"),
            self.folders.local.join(LOCAL_FOLDER),
        ];
        if dir.ancestors().any(|ancestor| {
            protected.iter().any(|p| same_path(p, ancestor))
                || ancestor.join(".spectrum/project.json").is_file()
        }) {
            return Err(Error::Occupied(dir.clone()));
        }
        if dir.parent().is_none() || dir.file_name().is_none() {
            return Err(Error::Occupied(dir.clone()));
        }
        // Prevent operations from crossing into a reparse point or a drive root.
        for part in dir.ancestors() {
            match fs::symlink_metadata(part) {
                Ok(meta) if !meta.is_dir() || payload::is_link(&meta) => {
                    return Err(Error::Occupied(dir.clone()));
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        let registered =
            registry::detect(&self.registry).filter(|reg| reg.directory.join(PROGRAM).is_file());
        if let Some(reg) = &registered
            && !same_path(&reg.directory, dir)
        {
            return Err(Error::WrongDirectory(reg.directory.clone()));
        }
        let inventory = dir.join(INVENTORY).is_file();
        if self.action == Action::Uninstall && !inventory {
            return Err(Error::Missing(dir.clone()));
        }
        // a spectrum.exe in the folder may be another vendor's
        let legacy = registered.is_some() || holds_spectrum(dir);
        if !inventory && !legacy {
            match fs::read_dir(dir) {
                Ok(mut entries) => {
                    if entries.next().is_some() {
                        return Err(Error::Occupied(dir.clone()));
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
            if matches!(self.action, Action::Update | Action::Repair) {
                return Err(Error::Missing(dir.clone()));
            }
        }
        Ok(())
    }

    fn install(&self, progress: impl FnMut(u64, u64)) -> Result<(), Error> {
        let dir = &self.directory;
        let parent = dir.parent().ok_or_else(|| Error::Occupied(dir.clone()))?;
        payload::ensure_directory(parent)?;
        let staging = tempfile::tempdir_in(parent)?;
        let mut package = payload::open(&self.exe)?;
        package.extract(staging.path(), progress)?;
        for reserved in [SETUP, INVENTORY] {
            if staging.path().join(reserved).exists() {
                return Err(Error::Reserved(reserved));
            }
        }
        if !staging.path().join(PROGRAM).is_file() {
            return Err(Error::Incomplete);
        }
        if !same_path(&self.exe, &dir.join(SETUP)) {
            package.save_installer(&staging.path().join(SETUP))?;
        }
        let previous = read_inventory(dir)?;
        let legacy = (previous.is_empty() && dir.join(PROGRAM).is_file())
            .then(|| migrate::stage_legacy(dir, staging.path()))
            .transpose()?;
        if let Err(error) = files::publish(staging.path(), dir, &previous, parent) {
            if let Some(legacy) = legacy {
                legacy.restore()?;
            }
            return Err(error.into());
        }
        if let Some(left) = legacy.map(|legacy| legacy.left)
            && !left.is_empty()
        {
            log_error(&format!(
                "left in {} from the older Spectrum, as each holds something that isn't its own or is in use: {}",
                dir.display(),
                left.join(", ")
            ));
        }
        registry::register(&self.registry, dir, self.version, self.integration)?;
        registry::set_associations(&self.registry, dir, self.integration.associations)?;
        shell::set_shortcuts(&self.folders, dir, self.integration)?;
        Ok(())
    }

    fn uninstall(&self) -> Result<(), Error> {
        let dir = &self.directory;
        let running_from_install = same_path(&self.exe, &dir.join(SETUP));
        let installed = read_inventory(dir)?;
        let data_folders = [
            self.folders.roaming.join("Spectrum"),
            self.folders.roaming.join("com.beyond3345.spectrum"),
            self.folders.local.join(LOCAL_FOLDER),
        ];
        if self.options.remove_data {
            for path in &data_folders {
                check_data_path(path, &self.folders.documents)?;
            }
        }
        // before anything goes: Windows won't delete a program that is running, and half an app would be left
        if in_use(dir, &installed) {
            return Err(shell::still_open().into());
        }
        // shortcuts first, while Spectrum.exe still exists: telling ours from another app's compares
        // resolved paths, and a target already deleted can't be resolved (8.3 names like RUNNER~1)
        shell::set_shortcuts(&self.folders, dir, Integration::NONE)?;
        for file in installed.iter().rev() {
            if file == Path::new(SETUP) && running_from_install {
                continue;
            }
            remove_installed(dir, file)?;
        }
        registry::unregister(&self.registry, dir)?;
        if self.options.remove_data {
            for path in &data_folders {
                remove_data(path)?;
            }
        }
        registry::gone(fs::remove_file(dir.join(INVENTORY)))?;
        if running_from_install {
            shell::schedule_self_delete(&self.exe, dir)?;
        } else {
            remove_empty_directory(dir)?;
        }
        Ok(())
    }
}

fn read_inventory(dir: &Path) -> Result<Vec<PathBuf>, Error> {
    let path = dir.join(INVENTORY);
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() && !payload::is_link(&meta) => Ok(fs::read_to_string(path)?
            .lines()
            .map(|line| payload::relative_path(line.as_bytes()))
            .collect::<Result<_, _>>()?),
        Ok(_) => Err(Error::Occupied(dir.to_owned())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

/// Whether a program or library of the installation is running. Windows opens none for writing while it is, only
/// for reading or a rename; a scanner may hold one for a moment, so it is asked for two seconds.
fn in_use(dir: &Path, installed: &[PathBuf]) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    let running = |file: &PathBuf| {
        file.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("dll"))
            && file != Path::new(SETUP)
            && OpenOptions::new()
                .write(true)
                .open(dir.join(file))
                .is_err_and(|error| error.raw_os_error() == Some(SHARING_VIOLATION))
    };
    for _ in 0..10 {
        if !installed.iter().any(running) {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    installed.iter().any(running)
}

fn remove_installed(dir: &Path, relative: &Path) -> io::Result<()> {
    let file = dir.join(relative);
    check_installed_path(dir, &file)?;
    registry::gone(fs::remove_file(&file))?;
    prune_parents(dir, &file)
}

fn check_installed_path(dir: &Path, file: &Path) -> io::Result<()> {
    for part in file.ancestors().take_while(|parent| *parent != dir) {
        match fs::symlink_metadata(part) {
            Ok(meta)
                if payload::is_link(&meta)
                    || (meta.is_dir() && part.join(".spectrum/project.json").is_file()) =>
            {
                return Err(io::Error::other(format!(
                    "Unsafe installed path {}",
                    part.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn prune_parents(dir: &Path, file: &Path) -> io::Result<()> {
    for parent in file.ancestors().skip(1).take_while(|parent| *parent != dir) {
        remove_empty_directory(parent)?;
    }
    Ok(())
}

fn remove_empty_directory(dir: &Path) -> io::Result<()> {
    match fs::remove_dir(dir) {
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::DirectoryNotEmpty | io::ErrorKind::NotFound
            ) =>
        {
            Ok(())
        }
        result => result,
    }
}

fn check_data_path(path: &Path, documents: &Path) -> Result<(), Error> {
    match fs::symlink_metadata(path) {
        Ok(meta)
            if meta.is_dir()
                && !payload::is_link(&meta)
                && !same_path(path, &documents.join("Spectrum"))
                && !documents.ancestors().any(|dir| same_path(dir, path))
                && !migrate::contains_user_data(path, false)? =>
        {
            Ok(())
        }
        Ok(_) => Err(Error::ProtectedData(path.to_owned())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn remove_data(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !payload::is_link(&meta) => fs::remove_dir_all(path),
        Ok(_) => Err(io::Error::other(format!(
            "Unsafe app data folder {}",
            path.display()
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub(crate) fn log_error(error: &dyn std::fmt::Display) {
    eprintln!("Spectrum Setup: {error}");
    if let Ok(local) = shell::known_local_data() {
        let dir = local.join(LOCAL_FOLDER);
        if payload::ensure_directory(&dir).is_ok()
            && let Ok(mut log) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("update.log"))
        {
            let _ = writeln!(log, "Spectrum Setup: {error}");
        }
    }
}

pub(crate) fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

fn same_path(left: &Path, right: &Path) -> bool {
    let normal = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let (left, right) = (normal(left), normal(right));
    left == right
        || left
            .to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy())
}

pub(crate) use shell::browse_folder;

#[cfg(test)]
mod tests;
