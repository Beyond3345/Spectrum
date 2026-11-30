//! File and folder names that work everywhere a project may travel: Windows, OneDrive and
//! SharePoint, Synology Drive, iCloud Drive, Dropbox. One check for the whole app, so a name that
//! breaks a sync (like the `.spectrum/aux` folder did: `AUX` is a Windows device name) can't be
//! introduced again.

/// Why a name can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    /// Empty, `.` or `..`.
    Empty,
    /// `CON`, `PRN`, `AUX`, `NUL`, `COM0`–`COM9`, `LPT0`–`LPT9`, with or without an extension.
    ReservedDevice,
    /// A name OneDrive or SharePoint refuses: `.lock`, `desktop.ini`, `~$…`, anything with `_vti_`.
    SyncReserved,
    /// One of `< > : " / \ | ? *` or a control character.
    BadCharacter,
    /// A leading or trailing space, or a trailing dot (Windows drops them).
    EdgeSpaceOrDot,
}

impl NameProblem {
    /// Copy for the user (Australian English).
    pub fn message(self) -> &'static str {
        match self {
            Self::Empty => "A name can't be empty.",
            Self::ReservedDevice => {
                "Windows keeps that name for a device (like CON, AUX or COM1). Choose another one."
            }
            Self::SyncReserved => {
                "OneDrive and SharePoint won't sync that name. Choose another one."
            }
            Self::BadCharacter => "A name can't contain < > : \" / \\ | ? * or control characters.",
            Self::EdgeSpaceOrDot => "A name can't start or end with a space, or end with a dot.",
        }
    }
}

/// `stem` (the part of a name before its first dot, any case) is a Windows device name.
pub fn is_reserved_device(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_lowercase();
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || (stem.len() == 4
            && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.as_bytes()[3].is_ascii_digit())
}

/// Whether one path segment (a file or folder name, not a path) is safe on every system and in
/// every sync app.
pub fn sync_safe(name: &str) -> Result<(), NameProblem> {
    if name.is_empty() || name == "." || name == ".." {
        return Err(NameProblem::Empty);
    }
    if name.chars().any(|c| {
        matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control()
    }) {
        return Err(NameProblem::BadCharacter);
    }
    if name.starts_with(' ') || name.ends_with([' ', '.']) {
        return Err(NameProblem::EdgeSpaceOrDot);
    }
    if is_reserved_device(name) {
        return Err(NameProblem::ReservedDevice);
    }
    let lower = name.to_ascii_lowercase();
    if lower == ".lock"
        || lower == "desktop.ini"
        || lower.starts_with("~$")
        || lower.contains("_vti_")
    {
        return Err(NameProblem::SyncReserved);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_in_any_case_and_with_extensions() {
        for name in [
            "aux", "AUX", "Aux.tex", "con", "prn.log", "nul", "com0", "COM9.txt", "lpt1", "LPT0",
        ] {
            assert_eq!(sync_safe(name), Err(NameProblem::ReservedDevice), "{name}");
        }
        for name in [
            "auxiliary",
            "aux-files",
            "tex-build",
            "com10",
            "console",
            "computer",
        ] {
            assert_eq!(sync_safe(name), Ok(()), "{name}");
        }
    }

    #[test]
    fn sync_reserved_characters_and_edges() {
        for name in [
            ".lock",
            "desktop.ini",
            "Desktop.INI",
            "~$draft.docx",
            "a_vti_b",
        ] {
            assert_eq!(sync_safe(name), Err(NameProblem::SyncReserved), "{name}");
        }
        for name in [
            "a:b", "a<b", "a>b", "a\"b", "a/b", "a\\b", "a|b", "a?b", "a*b", "a\u{1}b",
        ] {
            assert_eq!(sync_safe(name), Err(NameProblem::BadCharacter), "{name}");
        }
        for name in [" lead", "trail ", "dot."] {
            assert_eq!(sync_safe(name), Err(NameProblem::EdgeSpaceOrDot), "{name}");
        }
        for name in ["", ".", ".."] {
            assert_eq!(sync_safe(name), Err(NameProblem::Empty), "{name:?}");
        }
        for name in [
            ".spectrum",
            "main.tex",
            "refs.bib",
            "~notes",
            "Thesis 2026",
            "图.png",
        ] {
            assert_eq!(sync_safe(name), Ok(()), "{name}");
        }
    }

    /// Every folder and file name Spectrum itself creates inside a project is sync-safe. The list
    /// is gathered from the source of every crate (`.spectrum/…` literals and `APP_DIR` joins), so a
    /// new internal name is checked without anyone remembering to add it here.
    #[test]
    fn every_internal_project_path_is_sync_safe() {
        use std::path::Path;
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut segments = std::collections::BTreeSet::new();
        let mut stack = vec![crates];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if !path.ends_with("target") {
                        stack.push(path);
                    }
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    collect(&text, &mut segments);
                }
            }
        }
        // the names this module exists to keep out, and the ones the app uses today
        assert!(
            segments.contains("tex-build"),
            "the sweep's folder should be found"
        );
        assert!(segments.contains("history"), "{segments:?}");
        for segment in &segments {
            assert_eq!(sync_safe(segment), Ok(()), "internal name `{segment}`");
        }
        // the sweep's folder itself, by its function
        let dir = crate::project::aux_dir(Path::new("/p"));
        for part in dir.strip_prefix("/p").unwrap() {
            assert_eq!(sync_safe(&part.to_string_lossy()), Ok(()));
        }
    }

    /// Segments of `".spectrum/a/b"` literals and of `APP_DIR).join("a")` / `.join("a")` chains
    /// right after `APP_DIR`. Format placeholders (`{}`) and test-only made-up names are skipped.
    fn collect(text: &str, out: &mut std::collections::BTreeSet<String>) {
        for (i, _) in text.match_indices("\".spectrum/") {
            let rest = &text[i + 11..];
            let lit = &rest[..rest.find('"').unwrap_or(0)];
            for seg in lit.split('/').filter(|s| !s.is_empty() && !s.contains('{')) {
                out.insert(seg.to_owned());
            }
        }
        for (i, _) in text.match_indices("APP_DIR)") {
            let mut rest = &text[i + 8..];
            while let Some(r) = rest.trim_start().strip_prefix(".join(\"") {
                let end = r.find('"').unwrap_or(0);
                let seg = &r[..end];
                if !seg.contains('{') {
                    for part in seg.split('/').filter(|s| !s.is_empty()) {
                        out.insert(part.to_owned());
                    }
                }
                rest = &r[end + 1..];
                rest = rest.strip_prefix(')').unwrap_or(rest);
            }
        }
    }
}
