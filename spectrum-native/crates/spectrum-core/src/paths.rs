//! Where Spectrum keeps its data, logs and projects. The folder names match 2.8 (Tauri's `app_data_dir` and
//! `app_log_dir` for `com.beyond3345.spectrum`), so 3.0 reads 2.8's settings, keys and project list as they are.

mod sync;

use std::path::{Path, PathBuf};

pub use sync::{SyncPlace, SyncProvider, SyncRoot, detect_sync_roots, place_of};

use crate::CoreError;

/// The bundle id, and the name of the data and log folders.
pub const BUNDLE_ID: &str = "com.beyond3345.spectrum";

/// The app's folders. Built from the system with [`AppPaths::system`], or from given roots in tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    /// macOS `~/Library/Application Support/com.beyond3345.spectrum`, Windows `%APPDATA%\com.beyond3345.spectrum`.
    pub data_dir: PathBuf,
    /// macOS `~/Library/Logs/com.beyond3345.spectrum`, Windows `%LOCALAPPDATA%\com.beyond3345.spectrum\logs`.
    pub log_dir: PathBuf,
    /// The default parent folder for new and imported projects ([`default_projects_dir`]).
    pub projects_dir: PathBuf,
}

impl AppPaths {
    pub fn new(data_dir: PathBuf, log_dir: PathBuf, projects_dir: PathBuf) -> Self {
        Self {
            data_dir,
            log_dir,
            projects_dir,
        }
    }

    /// The folders on this computer. Looks for the sync apps' folders once, to place the projects folder.
    pub fn system() -> Result<Self, CoreError> {
        let base = directories::BaseDirs::new().ok_or(CoreError::NoHome)?;
        let home = base.home_dir();
        let data_dir = base.data_dir().join(BUNDLE_ID);
        let log_dir = if cfg!(target_os = "macos") {
            home.join("Library").join("Logs").join(BUNDLE_ID)
        } else {
            base.data_local_dir().join(BUNDLE_ID).join("logs")
        };
        // Windows' known folder follows a redirected Documents (OneDrive's folder backup), as 2.8's Tauri side did
        let documents = directories::UserDirs::new()
            .and_then(|dirs| dirs.document_dir().map(Path::to_path_buf))
            .unwrap_or_else(|| home.join("Documents"));
        let projects_dir = default_projects_dir(home, &documents, &detect_sync_roots(home));
        Ok(Self::new(data_dir, log_dir, projects_dir))
    }

    /// The app's settings (`AppSettings`); 2.8 kept them in the window's storage, so this file is new in 3.0.
    pub fn settings_file(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }

    /// The project list, `{ version: 1, projects: [...] }`.
    pub fn registry_file(&self) -> PathBuf {
        self.data_dir.join("registry.json")
    }

    /// What the first starts decided: 2.8's settings brought over, the setup page's state.
    pub fn setup_file(&self) -> PathBuf {
        self.data_dir.join("setup.json")
    }

    /// 2.8's other window-storage keys as they were, for the parts of 3.0 that take them over.
    pub fn legacy_storage_file(&self) -> PathBuf {
        self.data_dir.join("legacy-storage.json")
    }

    /// The proxy typed in Settings › System & Network, `{ "proxy": "…" }`, as 2.8 kept it.
    pub fn network_file(&self) -> PathBuf {
        self.data_dir.join("network.json")
    }

    /// Windows' DPAPI-sealed API keys.
    pub fn keys_file(&self) -> PathBuf {
        self.data_dir.join("keys.dpapi")
    }

    /// This computer's own files for a project (SyncTeX, aux files, thumbnail), by the project's id.
    pub fn project_cache_dir(&self, project_id: &str) -> PathBuf {
        self.data_dir.join("cache").join(project_id)
    }
}

/// `<documents>/Spectrum`, or `<home>/Spectrum` when that is in a sync app's folder (`OneDrive`'s folder backup,
/// iCloud's Desktop & Documents, Dropbox and the like), where GitHub can't keep projects: a sync client
/// locking files inside `.git` corrupts repositories. As 2.8's `index.js` decides it at start.
pub fn default_projects_dir(home: &Path, documents: &Path, roots: &[SyncRoot]) -> PathBuf {
    let preferred = documents.join("Spectrum");
    if let Some(place) = place_of(&preferred, home, roots) {
        tracing::info!(
            provider = place.provider.label(),
            "Documents is in a sync app's folder; projects go in ~/Spectrum"
        );
        return home.join("Spectrum");
    }
    preferred
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_dir_moves_out_of_a_sync_folder() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let documents = home.join("Documents");
        std::fs::create_dir_all(&documents).unwrap();
        assert_eq!(
            default_projects_dir(home, &documents, &[]),
            documents.join("Spectrum")
        );
        let roots = [SyncRoot {
            path: documents.clone(),
            provider: SyncProvider::OneDrive,
        }];
        assert_eq!(
            default_projects_dir(home, &documents, &roots),
            home.join("Spectrum")
        );
    }

    #[test]
    fn files_sit_in_the_data_dir() {
        let paths = AppPaths::new("/d".into(), "/l".into(), "/p".into());
        assert_eq!(paths.keys_file(), Path::new("/d/keys.dpapi"));
        assert_eq!(paths.project_cache_dir("x"), Path::new("/d/cache/x"));
    }
}

/// `std::fs::canonicalize` without Windows' `\\?\` (or `\\?\UNC\`) prefix. Under that prefix `/` isn't a
/// separator and the path shares no root with an ordinary one, so a folder handed to another program (an
/// agent's working folder) or compared with paths it sends back must be in the ordinary form.
pub fn real_path(path: &Path) -> std::io::Result<PathBuf> {
    let real = std::fs::canonicalize(path)?;
    let text = real.to_string_lossy();
    Ok(if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        real
    })
}

/// A file or folder's identity on the disk: (device, inode) on macOS, (volume serial, file index) on Windows,
/// the numbers Node's `fs.stat` gives as `dev` and `ino` on each. It survives a rename and differs for a
/// different folder put in the same place, which a creation time doesn't (NTFS "tunnels" it to a
/// same-named replacement made within 15 seconds). `None` when the path can't be read.
#[cfg(unix)]
pub fn disk_identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.dev(), meta.ino()))
}

/// A file or folder's identity on the disk: (device, inode) on macOS, (volume serial, file index) on Windows,
/// the numbers Node's `fs.stat` gives as `dev` and `ino` on each. It survives a rename and differs for a
/// different folder put in the same place, which a creation time doesn't (NTFS "tunnels" it to a
/// same-named replacement made within 15 seconds). `None` when the path can't be read.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn disk_identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, GetFileInformationByHandle,
    };
    // no access rights needed to read the identity; backup semantics lets a folder be opened
    let handle = std::fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .ok()?;
    // SAFETY: an all-zero BY_HANDLE_FILE_INFORMATION is valid; the handle is open for the call.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(handle.as_raw_handle().cast(), &raw mut info) };
    (ok != 0).then(|| {
        (
            u64::from(info.dwVolumeSerialNumber),
            (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        )
    })
}

#[cfg(test)]
mod real_path_tests {
    #[test]
    fn real_path_is_absolute_and_never_verbatim() {
        let dir = tempfile::tempdir().unwrap();
        let real = super::real_path(dir.path()).unwrap();
        assert!(real.is_absolute());
        assert!(!real.to_string_lossy().starts_with(r"\\?\"));
        assert!(real.join("a/b.tex").starts_with(&real));
    }

    /// A rename keeps the identity; a different folder put in the same place, at once, has another.
    #[test]
    fn disk_identity_follows_the_folder_not_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::create_dir(&a).unwrap();
        let first = super::disk_identity(&a).unwrap();
        std::fs::rename(&a, &b).unwrap();
        assert_eq!(super::disk_identity(&b), Some(first));
        std::fs::create_dir(&a).unwrap();
        assert_ne!(super::disk_identity(&a), Some(first));
        assert_eq!(super::disk_identity(&dir.path().join("missing")), None);
    }
}
