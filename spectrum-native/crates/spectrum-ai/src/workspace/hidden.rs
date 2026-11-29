//! The names no agent may read or write, and paths kept inside a folder (2.8's `pathUtils.js`).

use std::path::{Component, Path, PathBuf};

use super::WorkspaceError;

const SECRET_NAMES: [&str; 7] = [
    ".netrc",
    ".npmrc",
    ".pypirc",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
];
// the GitHub backup's list, and every .key file (Keynote's decks are .key too, and are kept from agents all the same)
const SECRET_EXTENSIONS: [&str; 7] = ["pem", "p12", "pfx", "keystore", "jks", "ppk", "key"];
const OWN_FOLDERS: [&str; 3] = [".spectrum", ".git", ".claude"];

/// A secret file by its lower-case name: an .env file, a file of credentials, a private key or a keystore.
fn secret(name: &str) -> bool {
    name == ".env"
        || name.starts_with(".env.")
        || SECRET_NAMES.contains(&name)
        || name
            .rsplit_once('.')
            .is_some_and(|(_, ext)| SECRET_EXTENSIONS.contains(&ext))
}

/// Whether a file or folder name is one no agent may read or write: Spectrum's, git's or Claude's folders, or a
/// secret file, also as a file system that ignores case takes it (APFS folds 'ſ' to 's' and the Kelvin sign to
/// 'k'), and on Windows an NTFS stream, a short 8.3 name or a name Windows trims, which may each be one of those.
pub fn agent_hidden_name(name: &str) -> bool {
    let folded = [name.to_lowercase(), name.to_uppercase().to_lowercase()];
    folded
        .iter()
        .any(|n| OWN_FOLDERS.contains(&n.as_str()) || secret(n))
        || (cfg!(windows) && windows_alias(name))
}

/// `a:stream`, `GIT~1` or `ENV~1.TXT`, and a name ending in a dot or a space. `.` and `..` aren't names:
/// a path that climbs out is refused as an invalid path by [`safe_join`], the same on every system.
pub(crate) fn windows_alias(name: &str) -> bool {
    name.contains(':')
        || (name.ends_with(['.', ' ']) && name != "." && name != "..")
        || name.match_indices('~').any(|(at, _)| {
            let rest = &name[at + 1..];
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            digits > 0 && matches!(rest[digits..].chars().next(), None | Some('.'))
        })
}

/// Whether a relative path is one no agent may read or write: any of its names is [`agent_hidden_name`]'s.
pub fn agent_hidden(rel: &str) -> bool {
    rel.split(['/', '\\']).any(agent_hidden_name)
}

/// `path` with its `.` and `..` worked out as text, as Node's `path.resolve` does.
pub(crate) fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// `rel` inside `root`. Links may point elsewhere inside root, but never out of it, and never nowhere: a dangling
/// link would let a write create its target.
pub fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, WorkspaceError> {
    let root = lexical(root);
    let resolved = lexical(&root.join(rel));
    if !resolved.starts_with(&root) {
        return Err(WorkspaceError::InvalidPath);
    }
    // nothing on disk yet to follow
    let Ok(real_root) = std::fs::canonicalize(&root) else {
        return Ok(resolved);
    };
    // the deepest part that exists decides where the path really goes
    let mut probe = resolved.as_path();
    while probe.starts_with(&root) {
        match std::fs::canonicalize(probe) {
            Ok(found) if found.starts_with(&real_root) => break,
            Ok(_) => return Err(WorkspaceError::LinkOutside),
            Err(_) => {
                if std::fs::symlink_metadata(probe).is_ok_and(|m| m.file_type().is_symlink()) {
                    return Err(WorkspaceError::DanglingLink);
                }
            }
        }
        let Some(parent) = probe.parent() else { break };
        probe = parent;
    }
    Ok(resolved)
}
