//! `WebView2`'s localStorage: a `LevelDB` folder (`EBWebView/Default/Local Storage/leveldb`). Every file is read
//! into memory and the database opened there, so 2.8's folder is never locked, recovered or compacted.
//! Chromium's layout: a key is `_` + origin + `\0` + the page's key, the page's key and every value start
//! with a byte saying how the text is held (0 UTF-16LE, 1 Latin-1).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;

use rusty_leveldb::{DB, LdbIterator, Options};

use super::StorageItems;
use crate::CoreError;

const DB_PATH: &str = "/leveldb";

pub(super) fn read(dir: &Path) -> Result<StorageItems, CoreError> {
    let unreadable = |why: String| CoreError::Legacy {
        path: dir.to_path_buf(),
        why,
    };
    let mut options = Options {
        create_if_missing: false,
        ..Options::default()
    };
    // in memory without the "fs" feature: Options::default's env is a MemEnv
    options.env = std::rc::Rc::new(Box::new(rusty_leveldb::MemEnv::new()));
    let read = fs::read_dir(dir).map_err(|e| CoreError::io("couldn't list", dir, e))?;
    for entry in read {
        let entry = entry.map_err(|e| CoreError::io("couldn't list", dir, e))?;
        let name = entry.file_name();
        // the lock is the running WebView2's; LOG files are LevelDB's own diary
        if name == "LOCK" || !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let bytes =
            fs::read(entry.path()).map_err(|e| CoreError::io("couldn't read", &entry.path(), e))?;
        let target = Path::new(DB_PATH).join(&name);
        options
            .env
            .open_writable_file(&target)
            .and_then(|mut f| f.write_all(&bytes).map_err(Into::into))
            .map_err(|e| unreadable(e.to_string()))?;
    }
    let mut db = DB::open(DB_PATH, options).map_err(|e| unreadable(e.to_string()))?;
    let mut iter = db.new_iter().map_err(|e| unreadable(e.to_string()))?;
    let mut origins: BTreeMap<String, StorageItems> = BTreeMap::new();
    while let Some((key, value)) = iter.next() {
        let Some(rest) = key.strip_prefix(b"_") else {
            continue;
        };
        let Some(split) = rest.iter().position(|&b| b == 0) else {
            continue;
        };
        let (Some(name), Some(text)) = (decode(&rest[split + 1..]), decode(&value)) else {
            continue;
        };
        let origin = String::from_utf8_lossy(&rest[..split]).into_owned();
        origins.entry(origin).or_default().insert(name, text);
    }
    // 2.8's page was http://127.0.0.1 on the first free port of 38787–38796: the lowest port that holds
    // Spectrum's settings is the one it used
    let mut origins: Vec<StorageItems> = origins.into_values().collect();
    let pick = origins
        .iter()
        .position(|items| items.contains_key(super::SETTINGS_KEY))
        .unwrap_or(0);
    Ok(if origins.is_empty() {
        StorageItems::new()
    } else {
        origins.swap_remove(pick)
    })
}

/// Chromium's localStorage text: a format byte, then UTF-16LE (0) or Latin-1 (1).
fn decode(bytes: &[u8]) -> Option<String> {
    let (&format, body) = bytes.split_first()?;
    match format {
        0 => super::utf16le(body),
        1 => Some(body.iter().map(|&b| char::from(b)).collect()),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rusty_leveldb::MemEnv;
    use rusty_leveldb::env::Env;
    use std::io::Read;
    use std::rc::Rc;

    pub(crate) fn utf16(text: &str) -> Vec<u8> {
        std::iter::once(0)
            .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
            .collect()
    }

    fn latin1(text: &str) -> Vec<u8> {
        std::iter::once(1).chain(text.bytes()).collect()
    }

    fn key(origin: &str, name: &str) -> Vec<u8> {
        [b"_", origin.as_bytes(), b"\0", &latin1(name)].concat()
    }

    /// A `LevelDB` folder laid out as `WebView2` writes one: some entries compacted into a Snappy table, the
    /// newest only in the write-ahead log. `items`: (origin, key, value).
    pub(crate) fn write_fixture(dir: &Path, items: &[(&str, &str, &str)]) {
        let env: Rc<Box<dyn Env>> = Rc::new(Box::new(MemEnv::new()));
        let options = Options {
            env: env.clone(),
            compressor: 1,
            ..Options::default()
        };
        let mut db = DB::open("/db", options).unwrap();
        db.put(b"VERSION", b"1").unwrap();
        let (older, newer) = items.split_at(items.len() / 2);
        for (origin, name, value) in older {
            db.put(&key(origin, name), &utf16(value)).unwrap();
        }
        db.put(b"META:http://127.0.0.1:38787", b"\x08\x01").unwrap();
        db.compact_range(b"\0", b"\xff").unwrap();
        db.flush().unwrap();
        for (origin, name, value) in newer {
            db.put(&key(origin, name), &latin1(value)).unwrap();
        }
        drop(db);
        fs::create_dir_all(dir).unwrap();
        for name in env.children(Path::new("/db")).unwrap() {
            let mut bytes = Vec::new();
            env.open_sequential_file(&Path::new("/db").join(&name))
                .unwrap()
                .read_to_end(&mut bytes)
                .unwrap();
            fs::write(dir.join(&name), bytes).unwrap();
        }
        // the running WebView2's lock, which must not stop the read
        fs::write(dir.join("LOCK"), b"").unwrap();
    }

    #[test]
    fn reads_tables_and_the_log_by_origin() {
        let dir = tempfile::tempdir().unwrap();
        let ours = "http://127.0.0.1:38787";
        write_fixture(
            dir.path(),
            &[
                ("http://127.0.0.1:38790", "other", "x"),
                (
                    ours,
                    "spectrum-settings-v1",
                    "{\"theme\":\"dark\",\"ünï\":\"€\"}",
                ),
                (ours, "spectrum-projects-view", "{\"grid\":true}"),
                (ours, "spectrum-first-run", "2026-01-02T00:00:00.000Z"),
            ],
        );
        assert!(
            fs::read_dir(dir.path()).unwrap().any(|e| e
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == "ldb")),
            "a compacted table as well as the log"
        );
        let before: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        let items = read(dir.path()).unwrap();
        assert_eq!(
            items["spectrum-settings-v1"],
            "{\"theme\":\"dark\",\"ünï\":\"€\"}"
        );
        assert_eq!(items["spectrum-projects-view"], "{\"grid\":true}");
        assert_eq!(items["spectrum-first-run"], "2026-01-02T00:00:00.000Z");
        assert!(!items.contains_key("other"));
        let after: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(before, after, "nothing written beside 2.8's files");
    }

    #[test]
    fn decodes_both_text_forms() {
        assert_eq!(decode(&utf16("€ok")).unwrap(), "€ok");
        assert_eq!(decode(&[1, 0xe9]).unwrap(), "é");
        assert_eq!(decode(&[0, 1]), None);
        assert_eq!(decode(&[]), None);
    }
}
