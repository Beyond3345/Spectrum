//! The paths Git tracks, read straight from the repository's index (`.git/index`, versions 2 to 4), so
//! the sweep never needs libgit2 or a `git` on the PATH.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The tracked files under `root`, as '/'-paths from `root`. Empty when `root` is in no repository (or one
/// with nothing added yet); `None` when the index can't be read, so the caller treats every file as
/// tracked.
pub(super) fn tracked_under(root: &Path) -> Option<HashSet<String>> {
    let root = fs::canonicalize(root).ok()?;
    let Some((top, git_dir)) = root.ancestors().find_map(|dir| {
        let dot_git = dir.join(".git");
        git_dir_of(&dot_git).map(|git_dir| (dir.to_path_buf(), git_dir))
    }) else {
        return Some(HashSet::new());
    };
    let bytes = match fs::read(git_dir.join("index")) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Some(HashSet::new()),
        Err(_) => return None,
    };
    let prefix = super::slash_path(root.strip_prefix(&top).ok()?)?;
    let prefix = if prefix.is_empty() {
        prefix
    } else {
        format!("{prefix}/")
    };
    Some(
        parse(&bytes)?
            .into_iter()
            .filter_map(|p| p.strip_prefix(&prefix).map(str::to_owned))
            .collect(),
    )
}

/// A `.git` folder, or a worktree's or submodule's `.git` file naming one.
fn git_dir_of(dot_git: &Path) -> Option<PathBuf> {
    if dot_git.is_dir() {
        return Some(dot_git.to_path_buf());
    }
    let text = fs::read_to_string(dot_git).ok()?;
    let named = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
    Some(dot_git.parent()?.join(named))
}

/// Every path in an index. `None` for anything unexpected, including a split index (`link`), whose
/// entries live in another file.
fn parse(b: &[u8]) -> Option<Vec<String>> {
    // an entry's stat data and SHA-1 (a SHA-256 repository's entries don't parse: None), and its flags
    const FIXED: usize = 40 + 20 + 2;
    let u32_at = |at: usize| Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?));
    if b.get(..4)? != b"DIRC" {
        return None;
    }
    let version = u32_at(4)?;
    let count = usize::try_from(u32_at(8)?).ok()?;
    if !(2..=4).contains(&version) {
        return None;
    }
    let mut at = 12;
    let mut paths: Vec<String> = Vec::with_capacity(count.min(b.len() / FIXED));
    let mut previous: Vec<u8> = Vec::new();
    for _ in 0..count {
        let start = at;
        let flags = u16::from_be_bytes(b.get(at + 60..at + 62)?.try_into().ok()?);
        at += FIXED;
        if version >= 3 && flags & 0x4000 != 0 {
            at += 2;
        }
        let path = if version == 4 {
            // how much of the previous path to drop (git's offset varint), then the rest
            let mut c = *b.get(at)?;
            at += 1;
            let mut strip = usize::from(c & 0x7f);
            while c & 0x80 != 0 {
                c = *b.get(at)?;
                at += 1;
                strip = ((strip + 1) << 7) | usize::from(c & 0x7f);
            }
            let end = at + b.get(at..)?.iter().position(|&x| x == 0)?;
            let mut path = previous.get(..previous.len().checked_sub(strip)?)?.to_vec();
            path.extend_from_slice(&b[at..end]);
            at = end + 1;
            path
        } else {
            let end = at + b.get(at..)?.iter().position(|&x| x == 0)?;
            let path = b[at..end].to_vec();
            // entries are NUL-padded to a multiple of 8 bytes
            at = start + ((end - start + 8) & !7);
            path
        };
        paths.push(String::from_utf8(path.clone()).ok()?);
        previous = path;
    }
    // extensions, then the 20-byte checksum
    while at + 8 <= b.len().saturating_sub(20) {
        if b.get(at..at + 4)? == b"link" {
            return None;
        }
        at += 8 + usize::try_from(u32_at(at + 4)?).ok()?;
    }
    Some(paths)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An index of `version` listing `paths` (sorted, as Git keeps them), written to `git_dir/index`.
    pub(crate) fn write_index(git_dir: &Path, version: u32, paths: &[&str]) {
        let mut b = Vec::new();
        b.extend_from_slice(b"DIRC");
        b.extend_from_slice(&version.to_be_bytes());
        b.extend_from_slice(&u32::try_from(paths.len()).unwrap().to_be_bytes());
        let mut previous = "";
        for path in paths {
            let start = b.len();
            b.extend_from_slice(&[0; 60]);
            b.extend_from_slice(&u16::try_from(path.len()).unwrap().to_be_bytes());
            if version == 4 {
                let common = previous
                    .bytes()
                    .zip(path.bytes())
                    .take_while(|(a, c)| a == c)
                    .count();
                let strip = previous.len() - common;
                assert!(strip < 128, "one-byte varint in this helper");
                b.push(u8::try_from(strip).unwrap());
                b.extend_from_slice(&path.as_bytes()[common..]);
                b.push(0);
            } else {
                b.extend_from_slice(path.as_bytes());
                let len = b.len() - start;
                b.resize(start + ((len + 8) & !7), 0);
            }
            previous = path;
        }
        // a tree-cache extension, then the checksum
        b.extend_from_slice(b"TREE");
        b.extend_from_slice(&3u32.to_be_bytes());
        b.extend_from_slice(b"abc");
        b.extend_from_slice(&[0; 20]);
        fs::create_dir_all(git_dir).unwrap();
        fs::write(git_dir.join("index"), b).unwrap();
    }

    #[test]
    fn reads_every_version() {
        let paths = [
            "a.tex",
            "chapters/intro.aux",
            "chapters/intro.tex",
            "z/very/long/name.log",
        ];
        for version in [2, 3, 4] {
            let dir = tempfile::tempdir().unwrap();
            write_index(dir.path(), version, &paths);
            let bytes = fs::read(dir.path().join("index")).unwrap();
            assert_eq!(parse(&bytes).unwrap(), paths, "version {version}");
        }
    }

    #[test]
    fn a_split_index_or_garbage_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        write_index(dir.path(), 2, &["a"]);
        let mut bytes = fs::read(dir.path().join("index")).unwrap();
        let tree = bytes.windows(4).position(|w| w == b"TREE").unwrap();
        bytes[tree..tree + 4].copy_from_slice(b"link");
        assert_eq!(parse(&bytes), None);
        assert_eq!(parse(b"DIRC\0\0\0\x02\0\0\0\x05"), None);
        assert_eq!(parse(b"nope"), None);
    }

    #[test]
    fn a_worktree_points_at_its_git_folder() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("repo-git");
        write_index(&real, 2, &["main.aux"]);
        let root = dir.path().join("wt");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(".git"), "gitdir: ../repo-git\n").unwrap();
        assert!(tracked_under(&root).unwrap().contains("main.aux"));
    }
}
