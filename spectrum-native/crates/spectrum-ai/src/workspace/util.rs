//! Hashes, atomic writes and ids for a run's folder.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest, Sha256};

/// SHA-256 of a file's bytes, as hex.
pub fn file_hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The hash of a file that may not be there.
pub(crate) fn hash_of(bytes: Option<&[u8]>) -> Option<String> {
    bytes.map(file_hash)
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// An id in the shape of a random UUID, as 2.8's `crypto.randomUUID()` named a run's folders and requests.
/// ponytail: unique (time, process, a counter), not secret; take spectrum-core's random source if an id ever
/// has to be unguessable
pub fn unique_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let seed = format!(
        "{nanos}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let mut b = [0u8; 16];
    b.copy_from_slice(&Sha256::digest(seed.as_bytes())[..16]);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex(&b);
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}

/// Whether `id` has that shape (`[a-f0-9-]{36}`), which a folder name read back from disk is checked against.
pub(crate) fn is_id(id: &str) -> bool {
    id.len() == 36
        && id
            .bytes()
            .all(|b| b == b'-' || b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Writes through a temp file and a rename, so a reader never sees half a file. Makes the folders above it.
pub(crate) fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut name = path.as_os_str().to_owned();
    name.push(format!(
        ".{}.{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let tmp = std::path::PathBuf::from(name);
    let written = std::fs::write(&tmp, data).and_then(|()| {
        std::fs::rename(&tmp, path).or_else(|e| {
            // Windows refuses to replace a file another program holds open (TeX keeps its main file open for a
            // whole compile): the bytes go into the file itself, the copy in tmp kept until that has finished
            if cfg!(windows) && e.kind() == std::io::ErrorKind::PermissionDenied {
                std::fs::write(path, data)
            } else {
                Err(e)
            }
        })
    });
    let _ = std::fs::remove_file(&tmp);
    written
}

pub(crate) fn write_json(path: &Path, value: &impl serde::Serialize) -> std::io::Result<()> {
    write_atomic(
        path,
        &serde_json::to_vec(value).map_err(std::io::Error::other)?,
    )
}

/// A folder only this account reads, with the folders above it.
pub(crate) fn private_dir(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}
