//! `WKWebView`'s localStorage: an SQLite file (`localstorage.sqlite3`, or `<origin>.localstorage` in older
//! `WebKit`) with `ItemTable(key TEXT, value BLOB)`, each value UTF-16LE. The file and its write-ahead log
//! are copied to a temporary folder and the copy is opened, so 2.8's files are never written, not even
//! the shared-memory index SQLite keeps beside a database in WAL mode.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};

use super::StorageItems;
use crate::{CoreError, random};

/// Removes the copy whichever way the read ends.
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn read(file: &Path) -> Result<StorageItems, CoreError> {
    let unreadable = |why: String| CoreError::Legacy {
        path: file.to_path_buf(),
        why,
    };
    let temp = TempDir(std::env::temp_dir().join(format!(
        "spectrum-legacy-{}",
        random::hex(&random::bytes::<8>()?)
    )));
    fs::create_dir_all(&temp.0).map_err(|e| CoreError::io("couldn't create", &temp.0, e))?;
    let copy = temp.0.join("localstorage.sqlite3");
    fs::copy(file, &copy).map_err(|e| CoreError::io("couldn't read", file, e))?;
    let mut wal = file.as_os_str().to_owned();
    wal.push("-wal");
    let wal = PathBuf::from(wal);
    if wal.is_file() {
        fs::copy(&wal, temp.0.join("localstorage.sqlite3-wal"))
            .map_err(|e| CoreError::io("couldn't read", &wal, e))?;
    }
    let db = Connection::open_with_flags(
        &copy,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| unreadable(e.to_string()))?;
    let mut query = db
        .prepare("SELECT key, value FROM ItemTable")
        .map_err(|e| unreadable(e.to_string()))?;
    let mut rows = query.query([]).map_err(|e| unreadable(e.to_string()))?;
    let mut items = StorageItems::new();
    while let Some(row) = rows.next().map_err(|e| unreadable(e.to_string()))? {
        let (Ok(key), Ok(value)) = (row.get::<_, String>(0), row.get_ref(1)) else {
            continue;
        };
        let text = match value {
            ValueRef::Blob(bytes) => super::utf16le(bytes),
            ValueRef::Text(bytes) => String::from_utf8(bytes.to_vec()).ok(),
            _ => None,
        };
        if let Some(text) = text {
            items.insert(key, text);
        }
    }
    Ok(items)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A `WebKit` localStorage file in WAL mode, its newest rows still only in the `-wal` file, as this Mac's
    /// 2.8.1 left one. Returns the database's path.
    pub(crate) fn write_fixture(dir: &Path, items: &[(&str, &str)]) -> PathBuf {
        fs::create_dir_all(dir).unwrap();
        let file = dir.join("localstorage.sqlite3");
        let db = Connection::open(&file).unwrap();
        db.pragma_update(None, "journal_mode", "WAL").unwrap();
        db.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
        db.execute_batch(
            "CREATE TABLE ItemTable (key TEXT UNIQUE ON CONFLICT REPLACE, value BLOB NOT NULL ON CONFLICT FAIL);",
        )
        .unwrap();
        for (key, value) in items {
            let blob: Vec<u8> = value.encode_utf16().flat_map(u16::to_le_bytes).collect();
            db.execute("INSERT INTO ItemTable VALUES (?1, ?2)", (key, blob))
                .unwrap();
        }
        // copied while the connection is open, so the rows are in the -wal file, not the database
        let keep = dir.join("kept");
        fs::create_dir_all(&keep).unwrap();
        for name in ["localstorage.sqlite3", "localstorage.sqlite3-wal"] {
            fs::copy(dir.join(name), keep.join(name)).unwrap();
        }
        drop(db);
        keep.join("localstorage.sqlite3")
    }

    #[test]
    fn reads_rows_still_in_the_write_ahead_log_without_writing() {
        let dir = tempfile::tempdir().unwrap();
        let file = write_fixture(
            dir.path(),
            &[
                ("spectrum-settings-v1", "{\"theme\":\"dark\",\"x\":\"€\"}"),
                ("spectrum-accent", ""),
            ],
        );
        let listing = |d: &Path| {
            let mut v: Vec<_> = fs::read_dir(d)
                .unwrap()
                .map(|e| {
                    let p = e.unwrap().path();
                    (p.clone(), fs::read(&p).unwrap())
                })
                .collect();
            v.sort();
            v
        };
        let folder = file.parent().unwrap();
        let before = listing(folder);
        let items = read(&file).unwrap();
        assert_eq!(
            items["spectrum-settings-v1"],
            "{\"theme\":\"dark\",\"x\":\"€\"}"
        );
        assert_eq!(items["spectrum-accent"], "");
        assert_eq!(
            listing(folder),
            before,
            "2.8's files untouched, no -shm made"
        );
    }
}
