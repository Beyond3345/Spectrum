//! This computer (2.8's `syncService.js`): `DATA_DIR/computer.json`, `{ machineId, machineName }`, taken
//! from 1.10's `sync.json` the first time (which stays as it was). The name goes in commit messages and the
//! settings repository; the id names this computer's own files there. Blocking: the first read on macOS
//! asks `scutil` for the name.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::error::Result;
use crate::settings_repo::Machine;
use crate::util::{locked, write_json};

fn valid_id(id: &str) -> bool {
    id.len() >= 8 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

fn host_name() -> String {
    let name = if cfg!(windows) {
        std::env::var("COMPUTERNAME").unwrap_or_default()
    } else {
        std::process::Command::new("hostname")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default()
    };
    name.split('.').next().unwrap_or_default().to_owned()
}

/// What the user calls this computer: macOS's name for it in Sharing settings, elsewhere its network name.
pub fn default_machine_name() -> String {
    let mac = cfg!(target_os = "macos")
        .then(|| {
            std::process::Command::new("/usr/sbin/scutil")
                .args(["--get", "ComputerName"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        })
        .flatten()
        .filter(|n| !n.is_empty());
    mac.unwrap_or_else(host_name)
}

/// The names the system gives this computer, which OneDrive puts in its conflict copies' names; never the
/// one set in Settings.
pub fn system_names() -> Vec<String> {
    let mut names = vec![default_machine_name(), host_name()];
    names.retain(|n| !n.is_empty());
    names.dedup();
    names
}

/// The system's names for this computer and the user's others, for the conflict copies a sync app names
/// after them (2.8's `knownMachineNames`): this one's, and the ones the other computers wrote into the
/// settings repository (`settings/<machine id>.json`) and, from 1.10, into the project
/// (`.spectrum/open/<machine id>.json`). Never a name set in Settings ("Work"), which OneDrive doesn't use
/// and an ordinary file name could end in.
pub fn known_machine_names(root: &Path, data_dir: &Path) -> Vec<String> {
    let own = read_computer(data_dir).map(|m| m.id).unwrap_or_default();
    let mut names = system_names();
    let folders = [
        root.join(".spectrum").join("open"),
        data_dir.join("settings-repo").join("settings"),
    ];
    for dir in folders {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            let Some(id) = file.strip_suffix(".json").filter(|id| valid_id(id)) else {
                continue;
            };
            if id == own {
                continue;
            }
            let data = read(&entry.path());
            names.extend(
                data["systemNames"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned),
            );
        }
    }
    names.sort();
    names.dedup();
    names
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn read(file: &Path) -> Value {
    fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null)
}

/// This computer's id and name, with an id made (and kept) on first use.
pub fn read_computer(data_dir: &Path) -> Result<Machine> {
    let file = data_dir.join("computer.json");
    locked(&file, || {
        let data = read(&file);
        let own = data["machineId"].as_str().filter(|id| valid_id(id));
        let legacy = if own.is_some() {
            Value::Null
        } else {
            read(&data_dir.join("sync.json"))
        };
        let id = own
            .or_else(|| legacy["machineId"].as_str().filter(|id| valid_id(id)))
            .map_or_else(new_id, str::to_owned);
        let name = [&data, &legacy]
            .iter()
            .filter_map(|d| d["machineName"].as_str())
            .map(str::trim)
            .find(|n| !n.is_empty())
            .map_or_else(default_machine_name, str::to_owned);
        if own != Some(id.as_str()) {
            write_json(&file, &json!({ "machineId": id, "machineName": name }))?;
        }
        Ok(Machine { id, name })
    })
}

/// What the user calls this computer (60 characters at most); `""` goes back to the system's name for it.
pub fn set_machine_name(data_dir: &Path, name: &str) -> Result<Machine> {
    let id = read_computer(data_dir)?.id;
    let name: String = name.trim().chars().take(60).collect();
    let name = if name.is_empty() {
        default_machine_name()
    } else {
        name
    };
    let file = data_dir.join("computer.json");
    locked(&file, || {
        write_json(&file, &json!({ "machineId": id, "machineName": name }))
    })?;
    Ok(Machine { id, name })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_id_is_made_once_and_1_10s_is_taken_over() {
        let dir = tempfile::tempdir().unwrap();
        let first = read_computer(dir.path()).unwrap();
        assert!(valid_id(&first.id) && !first.name.is_empty());
        assert_eq!(read_computer(dir.path()).unwrap(), first);
        let named = set_machine_name(dir.path(), "  Work  ").unwrap();
        assert_eq!(
            (named.id.as_str(), named.name.as_str()),
            (first.id.as_str(), "Work")
        );
        assert_eq!(read_computer(dir.path()).unwrap().name, "Work");
        assert_eq!(
            set_machine_name(dir.path(), "").unwrap().name,
            default_machine_name()
        );

        let old = tempfile::tempdir().unwrap();
        fs::write(
            old.path().join("sync.json"),
            r#"{"machineId":"0f0e0d0c-1111-4222-a333-444455556666","machineName":"Study","locations":[]}"#,
        )
        .unwrap();
        let taken = read_computer(old.path()).unwrap();
        assert_eq!(taken.id, "0f0e0d0c-1111-4222-a333-444455556666");
        assert_eq!(taken.name, "Study");
        // 1.10's file stays as it was, for going back
        assert!(
            fs::read_to_string(old.path().join("sync.json"))
                .unwrap()
                .contains("locations")
        );
    }
}
