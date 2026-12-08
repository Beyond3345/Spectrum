//! The first starts on a computer: 2.8's settings brought over from its window storage once, and whether
//! the setup page is due (2.8's `firstRun.ts`). The state lives in `DATA_DIR/setup.json`, apart from
//! `settings.json`, which settings sync copies to other computers.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::legacy::{self, SETTINGS_KEY, StorageItems, StorageLocation};
use crate::project::now_iso;
use crate::settings::update_app_settings;
use crate::{AppPaths, AppSettings, CoreError, json};

/// 2.8's key for the setup page's state, and its value while the page is due.
const DONE_KEY: &str = "spectrum-first-run";
pub const SHOWN: &str = "shown";
/// What only use leaves in 2.8's storage (its `USED_KEYS`).
const USED_KEYS: [&str; 4] = [
    SETTINGS_KEY,
    "spectrum-projects-view",
    "spectrum-settings-sync",
    "spectrum-editor-layout",
];

/// `DATA_DIR/setup.json`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SetupState {
    /// When 2.8's window storage was looked at (found or not), so it is read once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub migrated_at: Option<String>,
    /// The store it was read from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub migrated_from: Option<PathBuf>,
    /// Spectrum was used on this computer before 3.0 (2.8's storage or data files say so).
    pub used_before: bool,
    /// [`SHOWN`] while the setup page is due, else when it was finished or skipped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_run: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl SetupState {
    /// Whether the window opens on the setup page: it is due, and no project is listed yet.
    pub fn first_run_due(&self, projects: usize) -> bool {
        projects == 0 && self.first_run.as_deref() == Some(SHOWN)
    }
}

fn read_state(file: &Path) -> Result<SetupState, CoreError> {
    Ok(json::read_object(file)?
        .map(json::lenient::<SetupState>)
        .unwrap_or_default())
}

/// Runs at each start, before the window opens. The first time, reads 2.8's window storage from
/// `locations` (newest first, [`legacy::system_locations`]): its settings become `settings.json` unless
/// that exists already, its other keys go to `legacy-storage.json`, and neither 2.8 file is changed. Then
/// settles the setup page: due on a fresh computer only, never for someone updating from 2.8.
///
/// A store that exists but can't be read counts as 2.8 having been used (no setup page), and is tried
/// again at the next start.
pub fn prepare_start(
    paths: &AppPaths,
    locations: &[StorageLocation],
) -> Result<SetupState, CoreError> {
    let file = paths.setup_file();
    let lock = json::lock_for(&file);
    let _held = lock.lock();
    let mut state = read_state(&file)?;
    let before = state.clone();
    let settings_existed = paths.settings_file().exists();
    if state.migrated_at.is_none() {
        match legacy::find_storage(locations) {
            Ok(found) => {
                if let Some((location, items)) = found {
                    migrate(paths, &items, settings_existed)?;
                    state.used_before |= USED_KEYS.iter().any(|k| items.contains_key(*k))
                        || items.get(DONE_KEY).is_some_and(|v| v != SHOWN);
                    if state.first_run.is_none() {
                        state.first_run = items.get(DONE_KEY).cloned();
                    }
                    state.migrated_from = Some(location.path);
                }
                state.migrated_at = Some(now_iso());
            }
            Err(err) => {
                tracing::warn!(%err, "2.8's settings weren't brought over; trying again next start");
                state.used_before = true;
            }
        }
    }
    // 2.8's data folder is this one: its project list or proxy file also means an update
    state.used_before |= paths.registry_file().exists() || paths.network_file().exists();
    if state.first_run.is_none() && !state.used_before && !settings_existed {
        state.first_run = Some(SHOWN.into());
    }
    if state != before {
        json::write_pretty(&file, &state)?;
    }
    Ok(state)
}

fn migrate(
    paths: &AppPaths,
    items: &StorageItems,
    settings_existed: bool,
) -> Result<(), CoreError> {
    if !settings_existed && let Some(raw) = items.get(SETTINGS_KEY) {
        if let Some(settings) = serde_json::from_str(raw)
            .ok()
            .and_then(AppSettings::from_value)
        {
            update_app_settings(&paths.settings_file(), |s| *s = settings)?;
            tracing::info!("2.8's settings brought over");
        } else {
            tracing::warn!("2.8's settings weren't JSON; starting from the defaults");
        }
    }
    let rest: BTreeMap<&String, &String> = items
        .iter()
        .filter(|(k, _)| k.starts_with("spectrum-") && k.as_str() != SETTINGS_KEY)
        .collect();
    let file = paths.legacy_storage_file();
    if !rest.is_empty() && !file.exists() {
        json::write_pretty(&file, &rest)?;
    }
    Ok(())
}

/// The setup page was finished or skipped (Continue, Skip, or a first project made or opened from it): it
/// doesn't open by itself again.
pub fn finish_first_run(paths: &AppPaths) -> Result<(), CoreError> {
    let file = paths.setup_file();
    let lock = json::lock_for(&file);
    let _held = lock.lock();
    let mut state = read_state(&file)?;
    state.first_run = Some(now_iso());
    json::write_pretty(&file, &state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Theme, load_app_settings};

    struct Machine {
        _dirs: [tempfile::TempDir; 3],
        paths: AppPaths,
        home: PathBuf,
        local: PathBuf,
    }

    fn machine() -> Machine {
        let dirs = [(); 3].map(|()| tempfile::tempdir().unwrap());
        let paths = AppPaths::new(
            dirs[0].path().join("data"),
            dirs[0].path().join("logs"),
            dirs[0].path().join("Spectrum"),
        );
        let (home, local) = (dirs[1].path().to_path_buf(), dirs[2].path().to_path_buf());
        Machine {
            _dirs: dirs,
            paths,
            home,
            local,
        }
    }

    impl Machine {
        fn start(&self) -> SetupState {
            prepare_start(
                &self.paths,
                &legacy::storage_locations(&self.home, &self.local),
            )
            .unwrap()
        }
    }

    #[test]
    fn a_fresh_computer_gets_the_setup_page_until_it_is_left() {
        let m = machine();
        let state = m.start();
        assert!(state.first_run_due(0));
        assert!(!state.first_run_due(1), "a listed project settles it");
        // quitting while it shows leaves it due
        assert!(m.start().first_run_due(0));
        finish_first_run(&m.paths).unwrap();
        assert!(!m.start().first_run_due(0));
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn an_update_from_2_8_brings_the_settings_over_once_and_skips_the_page() {
        let m = machine();
        legacy::fixture(
            &m.home,
            &m.local,
            &[
                (
                    SETTINGS_KEY,
                    r#"{"theme":"dark","editorFontSize":15,"futureField":{"kept":true}}"#,
                ),
                ("spectrum-projects-view", r#"{"grid":false}"#),
                ("spectrum-first-run", "2026-03-01T00:00:00.000Z"),
            ],
        );
        let state = m.start();
        assert!(state.used_before && !state.first_run_due(0));
        assert!(state.migrated_from.is_some());
        let settings = load_app_settings(&m.paths.settings_file()).unwrap();
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.editor_font_size, 15.0);
        assert_eq!(
            settings.extra["futureField"],
            serde_json::json!({"kept": true})
        );
        let rest: Value =
            serde_json::from_slice(&std::fs::read(m.paths.legacy_storage_file()).unwrap()).unwrap();
        assert_eq!(rest["spectrum-projects-view"], r#"{"grid":false}"#);
        assert!(rest.get(SETTINGS_KEY).is_none());

        // once: a later change in 3.0 isn't overwritten by 2.8's copy at the next start
        update_app_settings(&m.paths.settings_file(), |s| s.theme = Theme::Light).unwrap();
        m.start();
        let settings = load_app_settings(&m.paths.settings_file()).unwrap();
        assert_eq!(settings.theme, Theme::Light);
    }

    #[test]
    fn existing_settings_are_never_replaced() {
        let m = machine();
        update_app_settings(&m.paths.settings_file(), |s| s.theme = Theme::Light).unwrap();
        legacy::fixture(&m.home, &m.local, &[(SETTINGS_KEY, r#"{"theme":"dark"}"#)]);
        let state = m.start();
        assert!(!state.first_run_due(0));
        let settings = load_app_settings(&m.paths.settings_file()).unwrap();
        assert_eq!(settings.theme, Theme::Light);
    }

    #[test]
    fn quitting_2_8_on_its_setup_page_keeps_it_due() {
        let m = machine();
        legacy::fixture(&m.home, &m.local, &[(DONE_KEY, SHOWN)]);
        assert!(m.start().first_run_due(0));
    }

    #[test]
    fn a_2_8_data_folder_without_storage_is_an_update() {
        let m = machine();
        std::fs::create_dir_all(&m.paths.data_dir).unwrap();
        std::fs::write(m.paths.registry_file(), r#"{"version":1,"projects":[]}"#).unwrap();
        assert!(!m.start().first_run_due(0));
    }

    #[test]
    fn unreadable_storage_means_no_setup_page_and_a_retry() {
        let m = machine();
        let bad = StorageLocation {
            path: m.home.join("broken"),
            format: legacy::StorageFormat::WebView2,
        };
        std::fs::create_dir_all(&bad.path).unwrap();
        std::fs::write(bad.path.join("CURRENT"), "MANIFEST-000009\n").unwrap();
        let state = prepare_start(&m.paths, std::slice::from_ref(&bad)).unwrap();
        assert!(!state.first_run_due(0));
        assert!(state.migrated_at.is_none(), "tried again next start");
    }
}
