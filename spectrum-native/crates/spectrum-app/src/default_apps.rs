//! Which app opens TeX, Typst and Markdown files (Settings › Projects › Opening files, 2.8's
//! `claim_defaults`). macOS: Spectrum takes LaTeX documents and bibliographies on its first start, each
//! kind has a switch, and switching one off gives the files back to the app that had them. Windows keeps
//! the choice with the user (Explorer protects it): Spectrum puts itself under "Open with" for the
//! current user and Settings says how to choose it. Every call here blocks: run them off the UI thread.

use std::path::Path;

/// A kind of file with a switch of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub name: &'static str,
    pub exts: &'static [&'static str],
}

/// 2.8's `FILE_GROUPS`; together they are `spectrum_core::project::OPENABLE`.
pub const KINDS: [Kind; 5] = [
    Kind {
        name: "LaTeX documents",
        exts: &["tex", "ltx"],
    },
    Kind {
        name: "bibliographies",
        exts: &["bib"],
    },
    Kind {
        name: "other TeX files",
        exts: &[
            "sty", "cls", "clo", "dtx", "ins", "bst", "bbx", "cbx", "lbx", "dbx",
        ],
    },
    Kind {
        name: "Typst documents",
        exts: &["typ"],
    },
    Kind {
        name: "Markdown documents",
        exts: &["md", "markdown"],
    },
];

/// Whether Spectrum opens every one of `exts` now, asked of the system each time so a change made in
/// Finder or Explorer shows; `None` when it can't tell.
pub fn opens(exts: &[&str]) -> Option<bool> {
    imp::opens(exts)
}

/// macOS: makes Spectrum the default for `exts`, noting the app each had in `data_dir` first. The
/// error is the user's copy.
pub fn claim(data_dir: &Path, exts: &[&str]) -> Result<(), String> {
    imp::claim(data_dir, exts)
}

/// macOS: gives `exts` back to the apps noted when Spectrum took them.
pub fn release(data_dir: &Path, exts: &[&str]) -> Result<(), String> {
    imp::release(data_dir, exts)
}

/// Whether this system lets Spectrum switch the default (macOS) or only the user can (Windows).
pub const SWITCHES: bool = cfg!(target_os = "macos");

/// What a first start does: on macOS, takes LaTeX documents and bibliographies once per Mac (a marker
/// in the data folder remembers it, so another app picked later stays picked); on Windows, puts
/// Spectrum under "Open with" for this user. Never in a debug build, which leaves this computer's
/// defaults alone.
pub fn on_start(data_dir: &Path) {
    if cfg!(debug_assertions) {
        return;
    }
    imp::on_start(data_dir);
}

#[cfg(target_os = "macos")]
mod imp {
    use crate::launch_services::LaunchServices;
    use spectrum_core::notices::checkers::Key as N;
    use spectrum_core::{notice_fill, notice_text};
    use spectrum_ui::i18n::settings::Key as S;
    use std::path::{Path, PathBuf};

    /// Marks that Spectrum has made itself the default once (2.8's file, so a Mac 2.8 claimed stays as
    /// the user left it).
    const CLAIMED: &str = "default-handler-claimed";
    /// The app that opened each extension before Spectrum took it (2.8's file).
    const PREVIOUS: &str = "default-apps-before.json";

    pub fn on_start(data_dir: &Path) {
        if data_dir.join(CLAIMED).exists() {
            return;
        }
        if let Err(message) = claim(data_dir, &["tex", "ltx", "bib"]) {
            tracing::warn!(%message, "couldn't make Spectrum the default for .tex and .bib files");
        }
    }

    pub fn opens(exts: &[&str]) -> Option<bool> {
        let ls = LaunchServices::new().ok()?;
        for ext in exts {
            if !ls.spectrum_opens(&*ls.content_type(ext).ok()?) {
                return Some(false);
            }
        }
        Some(true)
    }

    fn previous_apps(data_dir: &Path) -> serde_json::Map<String, serde_json::Value> {
        std::fs::read(data_dir.join(PREVIOUS))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn claim(data_dir: &Path, exts: &[&str]) -> Result<(), String> {
        if cfg!(debug_assertions) {
            return Err(notice_text(S::DefaultsDebugBuild).into());
        }
        let ls = LaunchServices::new()?;
        let mut previous = previous_apps(data_dir);
        let mut claims = Vec::new();
        for ext in exts {
            let content_type = ls.content_type(ext)?;
            if let Some(app) = ls
                .default_app(&content_type)
                .filter(|app| !ls.is_spectrum(app))
                .and_then(|app| LaunchServices::path(&app))
            {
                previous.insert((*ext).to_owned(), app.into());
            }
            claims.push((*ext, ls.app(), content_type));
        }
        // never take a type without knowing what to give it back to
        let json = serde_json::to_vec_pretty(&previous).map_err(|e| e.to_string())?;
        spectrum_core::write_atomic(&data_dir.join(PREVIOUS), &json)
            .map_err(|e| notice_fill(S::CouldntNoteApps, &[("why", &e)]))?;
        let failures = ls.set_defaults(&claims);
        // tried once, whatever came of it: a later start never takes back a type the user gave away
        let _ = std::fs::create_dir_all(data_dir)
            .and_then(|()| std::fs::write(data_dir.join(CLAIMED), ""));
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join(" "))
        }
    }

    pub fn release(data_dir: &Path, exts: &[&str]) -> Result<(), String> {
        if cfg!(debug_assertions) {
            return Err(notice_text(S::DefaultsDebugBuild).into());
        }
        let ls = LaunchServices::new()?;
        let previous = previous_apps(data_dir);
        let mut back = Vec::new();
        let mut unknown = Vec::new();
        for ext in exts {
            let content_type = ls.content_type(ext)?;
            if !ls.spectrum_opens(&content_type) {
                continue;
            }
            let before = previous
                .get(*ext)
                .and_then(|app| app.as_str())
                .map(PathBuf::from)
                .filter(|app| app.exists());
            match before {
                Some(app) => back.push((*ext, LaunchServices::file_url(&app), content_type)),
                None => unknown.push(format!(".{ext}")),
            }
        }
        let mut failures = ls.set_defaults(&back);
        if !unknown.is_empty() {
            let exts = unknown.join(notice_text(N::NameSeparator));
            failures.push(notice_fill(S::AppBeforeUnknown, &[("exts", &exts)]));
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join(" "))
        }
    }
}

#[cfg(windows)]
mod imp {
    use crate::win32::{associations_changed, reg_get, reg_set};
    use std::path::Path;

    const PROGID: &str = "Beyond3345.Spectrum.Document";
    const CLASSES: &str = r"Software\Classes";
    /// The `ProgID`'s value naming the kinds registered for it.
    const KINDS: &str = "SpectrumKinds";

    /// The command Explorer runs for this copy.
    fn command() -> Option<String> {
        let exe = std::env::current_exe().ok()?;
        Some(format!("\"{}\" \"%1\"", exe.display()))
    }

    /// Spectrum under "Open with" for every kind (a `ProgID` and each extension's `OpenWithProgids`),
    /// never taking a default: Windows keeps that choice with the user. Written again only when this
    /// copy's path or the kinds changed.
    pub fn on_start(_data_dir: &Path) {
        let Some(command) = command() else { return };
        let progid = format!(r"{CLASSES}\{PROGID}");
        let open = format!(r"{progid}\shell\open\command");
        // what the last start wrote, noted once all of it was: a later version's new kinds, or a start that
        // failed part-way, write it again
        let kinds = spectrum_core::project::OPENABLE.join(" ");
        if reg_get(&open, None).as_deref() == Some(command.as_str())
            && reg_get(&progid, Some(KINDS)).as_deref() == Some(kinds.as_str())
        {
            return;
        }
        let icon = std::env::current_exe()
            .ok()
            .map(|exe| format!("{},0", exe.display()));
        let mut written = reg_set(
            &format!(r"{CLASSES}\{PROGID}"),
            None,
            Some("Spectrum document"),
        )
        .and_then(|()| {
            reg_set(
                &format!(r"{CLASSES}\{PROGID}\DefaultIcon"),
                None,
                icon.as_deref(),
            )
        })
        .and_then(|()| reg_set(&open, None, Some(&command)));
        for ext in spectrum_core::project::OPENABLE {
            written = written.and_then(|()| {
                reg_set(
                    &format!(r"{CLASSES}\.{ext}\OpenWithProgids"),
                    Some(PROGID),
                    None,
                )
            });
        }
        if let Err(err) = written.and_then(|()| reg_set(&progid, Some(KINDS), Some(&kinds))) {
            tracing::warn!(%err, "couldn't put Spectrum under Open with");
        }
        associations_changed();
    }

    #[allow(clippy::unnecessary_wraps)] // one signature with the macOS side, which can fail
    pub fn opens(exts: &[&str]) -> Option<bool> {
        Some(exts.iter().all(|ext| {
            let choice = format!(
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{ext}\UserChoice"
            );
            match reg_get(&choice, Some("ProgId")) {
                Some(id) => id == PROGID,
                None => reg_get(&format!(r"{CLASSES}\.{ext}"), None).as_deref() == Some(PROGID),
            }
        }))
    }

    pub fn claim(_data_dir: &Path, _exts: &[&str]) -> Result<(), String> {
        Err("Windows leaves this choice to you.".into())
    }

    pub fn release(data_dir: &Path, exts: &[&str]) -> Result<(), String> {
        claim(data_dir, exts)
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    use std::path::Path;

    pub fn on_start(_data_dir: &Path) {}

    pub fn opens(_exts: &[&str]) -> Option<bool> {
        None
    }

    pub fn claim(_data_dir: &Path, _exts: &[&str]) -> Result<(), String> {
        Err("Linux leaves default file associations to your desktop environment.".into())
    }

    pub fn release(data_dir: &Path, exts: &[&str]) -> Result<(), String> {
        claim(data_dir, exts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_cover_every_extension_spectrum_opens() {
        let mut exts: Vec<&str> = KINDS.iter().flat_map(|k| k.exts.iter().copied()).collect();
        exts.sort_unstable();
        let mut openable = spectrum_core::project::OPENABLE.to_vec();
        openable.sort_unstable();
        assert_eq!(exts, openable);
    }
}
