//! 2.8's window storage: the localStorage of its `WebView`, where 2.8 kept the app's settings
//! (`spectrum-settings-v1`), the setup page's state and each page's view. Read only, never changed: 2.8
//! can still be opened afterwards and finds everything as it left it.
//!
//! - macOS (`WKWebView`): `~/Library/WebKit/com.beyond3345.spectrum/WebsiteData/Default/<salt>/<origin>/
//!   LocalStorage/localstorage.sqlite3` (newer `WebKit`), or `WebsiteData/LocalStorage/http_127.0.0.1_<port>
//!   .localstorage` (older `WebKit`), both SQLite.
//! - Windows (`WebView2`): `%LOCALAPPDATA%\com.beyond3345.spectrum\EBWebView\Default\Local Storage\leveldb`.

#[cfg(target_os = "macos")]
mod webkit;
mod webview2;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::CoreError;
use crate::paths::BUNDLE_ID;

/// 2.8's localStorage, key → text.
pub type StorageItems = BTreeMap<String, String>;

/// The key 2.8's `settings.ts` kept the app's settings under.
pub const SETTINGS_KEY: &str = "spectrum-settings-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageFormat {
    /// `WKWebView`'s SQLite file.
    WebKit,
    /// `WebView2`'s `LevelDB` folder.
    WebView2,
}

/// One place 2.8's `WebView` may have kept its storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageLocation {
    pub path: PathBuf,
    pub format: StorageFormat,
}

/// Where 2.8's `WebView` kept its storage on this computer, the most recently written first. `home` is the
/// user's home folder, `local_data` Windows' `%LOCALAPPDATA%`.
pub fn storage_locations(home: &Path, local_data: &Path) -> Vec<StorageLocation> {
    let mut found: Vec<(SystemTime, StorageLocation)> = Vec::new();
    let mut add = |path: PathBuf, format| {
        if let Some(at) = written_at(&path) {
            found.push((at, StorageLocation { path, format }));
        }
    };
    if cfg!(target_os = "macos") {
        let site = home
            .join("Library/WebKit")
            .join(BUNDLE_ID)
            .join("WebsiteData");
        for salt in children(&site.join("Default")) {
            for origin in children(&salt) {
                add(
                    origin.join("LocalStorage").join("localstorage.sqlite3"),
                    StorageFormat::WebKit,
                );
            }
        }
        for file in children(&site.join("LocalStorage")) {
            if file.extension().is_some_and(|e| e == "localstorage") {
                add(file, StorageFormat::WebKit);
            }
        }
    } else if cfg!(windows) {
        add(
            local_data
                .join(BUNDLE_ID)
                .join("EBWebView")
                .join("Default")
                .join("Local Storage")
                .join("leveldb"),
            StorageFormat::WebView2,
        );
    }
    found.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    found.into_iter().map(|(_, l)| l).collect()
}

/// Text as both web views store it: UTF-16, little-endian.
fn utf16le(bytes: &[u8]) -> Option<String> {
    let (pairs, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    let units: Vec<u16> = pairs.iter().map(|&p| u16::from_le_bytes(p)).collect();
    String::from_utf16(&units).ok()
}

/// [`storage_locations`] for this computer's user.
pub fn system_locations() -> Vec<StorageLocation> {
    directories::BaseDirs::new()
        .map(|b| storage_locations(b.home_dir(), b.data_local_dir()))
        .unwrap_or_default()
}

fn children(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default()
}

/// When the store was last written: its newest file (a database's `-wal` holds the latest writes).
fn written_at(path: &Path) -> Option<SystemTime> {
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if path.is_dir() {
        return children(path).iter().filter_map(|p| modified(p)).max();
    }
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    modified(path).max(modified(Path::new(&wal)))
}

/// The keys in one store.
pub fn read_storage(location: &StorageLocation) -> Result<StorageItems, CoreError> {
    match location.format {
        #[cfg(target_os = "macos")]
        StorageFormat::WebKit => webkit::read(&location.path),
        #[cfg(not(target_os = "macos"))]
        StorageFormat::WebKit => Err(CoreError::Legacy {
            path: location.path.clone(),
            why: "WebKit storage is read on macOS only".into(),
        }),
        StorageFormat::WebView2 => webview2::read(&location.path),
    }
}

/// 2.8's storage: the newest store holding any of Spectrum's keys. `Err` when one exists but none could
/// be read (the caller then can't tell whether 2.8 was used here).
pub fn find_storage(
    locations: &[StorageLocation],
) -> Result<Option<(StorageLocation, StorageItems)>, CoreError> {
    let mut failed = None;
    for location in locations {
        match read_storage(location) {
            Ok(items) if items.keys().any(|k| k.starts_with("spectrum-")) => {
                return Ok(Some((location.clone(), items)));
            }
            Ok(_) => {}
            Err(err) => {
                tracing::warn!(%err, "can't read 2.8's window storage");
                failed = Some(err);
            }
        }
    }
    failed.map_or(Ok(None), Err)
}

#[cfg(all(test, any(target_os = "macos", windows)))]
pub(crate) use tests::fixture;

#[cfg(test)]
mod tests {
    #[cfg(any(target_os = "macos", windows))]
    use super::*;

    /// 2.8's storage for this platform's format under `home` / `local_data`, holding `items`.
    #[cfg(any(target_os = "macos", windows))]
    pub(crate) fn fixture(home: &Path, local_data: &Path, items: &[(&str, &str)]) {
        // each platform uses one of the two folders
        let _ = (home, local_data);
        if cfg!(target_os = "macos") {
            #[cfg(target_os = "macos")]
            {
                let origin = home
                    .join("Library/WebKit")
                    .join(BUNDLE_ID)
                    .join("WebsiteData/Default/salt/origin/LocalStorage");
                let made = webkit::tests::write_fixture(&origin.join("made"), items);
                for name in ["localstorage.sqlite3", "localstorage.sqlite3-wal"] {
                    std::fs::copy(made.with_file_name(name), origin.join(name)).unwrap();
                }
                std::fs::remove_dir_all(origin.join("made")).unwrap();
            }
        } else {
            let dir = local_data
                .join(BUNDLE_ID)
                .join("EBWebView/Default/Local Storage/leveldb");
            let items: Vec<_> = items
                .iter()
                .map(|(k, v)| ("http://127.0.0.1:38787", *k, *v))
                .collect();
            webview2::tests::write_fixture(&dir, &items);
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn finds_and_reads_this_platforms_store() {
        let home = tempfile::tempdir().unwrap();
        let local = tempfile::tempdir().unwrap();
        assert_eq!(storage_locations(home.path(), local.path()), []);
        fixture(
            home.path(),
            local.path(),
            &[
                (SETTINGS_KEY, "{\"theme\":\"dark\"}"),
                ("spectrum-accent", "blue"),
            ],
        );
        let locations = storage_locations(home.path(), local.path());
        assert_eq!(locations.len(), 1);
        let (_, items) = find_storage(&locations).unwrap().unwrap();
        assert_eq!(items[SETTINGS_KEY], "{\"theme\":\"dark\"}");
    }
}
