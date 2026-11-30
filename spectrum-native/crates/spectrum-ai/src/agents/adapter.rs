//! The pinned ACP adapters Spectrum installs (Codex, Claude Agent, Pi, `ZCode`): `npm ci` from Spectrum's own
//! lockfile into `DATA_DIR/agents/adapters/<id>/<version>`, from the npm registry only, install scripts off,
//! none of the user's npm settings, every package checked against the lock's checksum, staged so a failed
//! install leaves nothing behind. An adapter of another version is "Update needed".
//!
//! 3.0.0 ships no Node.js of its own, so the adapters install with the npm of the Node Spectrum finds (one
//! bundled beside the app when a release carries it, `SPECTRUM_NODE`, else the computer's) and run on it.

use std::collections::HashSet;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::discover::Places;
use super::profiles::{Adapter, Profile};
use crate::store::{StoreError, refused};

/// An adapter Spectrum installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub version: String,
    pub folder: PathBuf,
    /// Its script.
    pub bin: PathBuf,
    /// The version this Spectrum pins.
    pub current: bool,
}

pub fn adapters_dir(agent_dir: &Path, id: &str) -> PathBuf {
    agent_dir.join("adapters").join(id)
}

/// The pinned adapter Spectrum installed, or an older one (for "Update adapter").
pub fn adapter_found(profile: &Profile, agent_dir: &Path) -> Option<Installed> {
    let a = profile.adapter?;
    let base = adapters_dir(agent_dir, profile.id);
    let mut versions: Vec<String> = std::fs::read_dir(&base)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|v| !v.starts_with('.') && v != a.version)
        .collect();
    versions.sort();
    versions.insert(0, a.version.to_owned());
    versions.into_iter().find_map(|version| {
        let folder = base.join(&version);
        let package = folder.join("node_modules").join(a.package);
        let pkg: Value =
            serde_json::from_slice(&std::fs::read(package.join("package.json")).ok()?).ok()?;
        let bin = package.join(a.bin);
        (pkg["version"] == version.as_str() && bin.is_file()).then(|| Installed {
            current: version == a.version,
            version,
            folder,
            bin,
        })
    })
}

/// The Node.js Spectrum runs adapters on, and its npm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub node: PathBuf,
    pub npm_cli: Option<PathBuf>,
}

impl Node {
    /// Its installation, which isolation must let an adapter read.
    pub fn reads(&self, places: &Places) -> Vec<PathBuf> {
        let Some(bin) = self.node.parent() else {
            return Vec::new();
        };
        let root = if bin.file_name().is_some_and(|n| n == "bin") {
            bin.parent().unwrap_or(bin)
        } else {
            bin
        };
        let home = &places.home;
        let broad = root.parent().is_none() || root == home || home.starts_with(root);
        if broad {
            Vec::new()
        } else {
            vec![root.to_path_buf()]
        }
    }
}

fn npm_of(node: &Path) -> Option<PathBuf> {
    let bin = node.parent()?;
    [
        bin.parent()?.join("lib/node_modules/npm/bin/npm-cli.js"),
        bin.join("node_modules/npm/bin/npm-cli.js"),
    ]
    .into_iter()
    .find(|f| f.is_file())
}

/// The Node to use: `SPECTRUM_NODE`, one bundled beside the app (`node/` next to the executable, or the Mac
/// app's `Resources/node`), else the first `node` on the search folders.
pub fn node_runtime(places: &Places) -> Option<Node> {
    let exe = if places.windows { "node.exe" } else { "node" };
    let mut candidates: Vec<PathBuf> = places
        .vars
        .get("SPECTRUM_NODE")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if let Some(dir) = &places.bundled {
        candidates.push(dir.join("node").join(exe));
        candidates.push(dir.join("node").join("bin").join(exe));
        if let Some(contents) = dir.parent() {
            candidates.push(contents.join("Resources/node/bin").join(exe));
        }
    }
    let node = candidates
        .into_iter()
        .find(|c| c.is_file())
        .and_then(|c| std::fs::canonicalize(c).ok())
        .or_else(|| places.find(&["node"]).map(|(n, _)| n))?;
    Some(Node {
        npm_cli: npm_of(&node),
        node,
    })
}

static CHANGING: parking_lot::Mutex<Option<HashSet<String>>> = parking_lot::Mutex::new(None);

/// Whether an agent's adapter is being installed or removed now, which a Test or session waits out.
pub fn changing(id: &str) -> bool {
    CHANGING.lock().as_ref().is_some_and(|s| s.contains(id))
}

struct Changing(String);

impl Changing {
    fn take(profile: &Profile) -> Result<Self, StoreError> {
        let mut set = CHANGING.lock();
        let set = set.get_or_insert_with(HashSet::new);
        if !set.insert(profile.id.to_owned()) {
            return refused(format!(
                "{}’s adapter is already being changed.",
                profile.name
            ));
        }
        Ok(Self(profile.id.to_owned()))
    }
}

impl Drop for Changing {
    fn drop(&mut self) {
        if let Some(set) = CHANGING.lock().as_mut() {
            set.remove(&self.0);
        }
    }
}

fn adapter_of(profile: &Profile) -> Result<Adapter, StoreError> {
    let Some(a) = profile.adapter else {
        return refused("Spectrum installs only the Codex, Claude Agent, Pi and ZCode adapters.");
    };
    if let Some(why) = profile.unavailable() {
        return refused(why);
    }
    Ok(a)
}

/// Whether what npm installed (its `node_modules/.package-lock.json`) is exactly what the lock pins: every
/// package the lock's, with its checksum (one bundled inside another comes with that one's), and the adapter
/// itself at its version and checksum.
pub fn verify_install(lock: &Value, installed: &Value, adapter: &Adapter) -> bool {
    let Some(packages) = installed["packages"].as_object() else {
        return false;
    };
    let pinned = &lock["packages"];
    let top = &packages
        .get(&format!("node_modules/{}", adapter.package))
        .cloned()
        .unwrap_or(Value::Null);
    top["version"] == adapter.version
        && top["integrity"] == adapter.integrity
        && packages.iter().all(|(rel, entry)| {
            let want = &pinned[rel];
            !want.is_null()
                && entry["version"] == want["version"]
                && if want["inBundle"] == true {
                    entry["inBundle"] == true
                } else {
                    entry["integrity"] == want["integrity"]
                }
        })
}

/// Runs a program to its end, ten minutes at most; its stderr's last words on failure. On Windows it opens
/// no console window.
fn run(mut command: Command, limit: Duration) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut stderr = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(s) = stderr.as_mut() {
            let _ = s.read_to_string(&mut text);
        }
        text
    });
    let began = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break Some(status);
        }
        if began.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let text = reader.join().unwrap_or_default();
    let tail: String = {
        let t = text.trim();
        t.chars()
            .skip(t.chars().count().saturating_sub(600))
            .collect()
    };
    match status {
        Some(s) if s.success() => Ok(()),
        Some(_) => Err(tail),
        None => Err(format!("within {} minutes. {tail}", limit.as_secs() / 60)),
    }
}

/// The proxy npm goes through: the user's HTTP proxy. A SOCKS proxy npm can't use.
// ponytail: no relay for SOCKS proxies (2.8 had one); add it if a SOCKS user can't install an adapter
fn proxy_env() -> Vec<(String, String)> {
    let Some(proxy) = spectrum_core::net::current_proxy() else {
        return Vec::new();
    };
    let text = proxy.server.text();
    if !text.starts_with("http") {
        return Vec::new();
    }
    let mut env = vec![
        ("HTTPS_PROXY".to_owned(), text.clone()),
        ("HTTP_PROXY".to_owned(), text),
    ];
    if !proxy.no_proxy.is_empty() {
        env.push(("NO_PROXY".to_owned(), proxy.no_proxy.join(",")));
    }
    env
}

fn io(e: std::io::Error) -> StoreError {
    StoreError::Io(e)
}

/// Installs the profile's pinned adapter. Blocking (up to ten minutes): background only. `node` runs `npm`.
pub fn install_adapter(profile: &Profile, agent_dir: &Path, node: &Node) -> Result<(), StoreError> {
    let a = adapter_of(profile)?;
    let Some(npm) = &node.npm_cli else {
        return refused(format!(
            "npm wasn’t found beside Node.js ({}), so the adapter can’t be installed. Install Node.js 18 or later from nodejs.org, then try again.",
            node.node.display()
        ));
    };
    let lock: Value =
        serde_json::from_str(a.lock).map_err(|e| StoreError::Refused(e.to_string()))?;
    let _held = Changing::take(profile)?;
    let base = adapters_dir(agent_dir, profile.id);
    std::fs::create_dir_all(&base).map_err(io)?;
    let staging = base.join(format!(".staging-{}", crate::workspace::unique_id()));
    let result = (|| {
        std::fs::create_dir_all(staging.join(".home")).map_err(io)?;
        let root = &lock["packages"][""];
        let package = serde_json::json!({ "name": root["name"], "private": true, "dependencies": root["dependencies"] });
        std::fs::write(staging.join("package.json"), package.to_string()).map_err(io)?;
        std::fs::write(staging.join("package-lock.json"), a.lock).map_err(io)?;
        // two files, as npm refuses one loaded as both
        let (rc, global_rc) = (staging.join(".npmrc"), staging.join(".npmrc-global"));
        std::fs::write(&rc, "").map_err(io)?;
        std::fs::write(&global_rc, "").map_err(io)?;
        // as the disk has it: through a link, npm ci takes the folder for a package the lock doesn't have
        let real = std::fs::canonicalize(&staging).map_err(io)?;
        let mut command = Command::new(&node.node);
        command
            .arg(npm)
            .args(["ci", "--prefix"])
            .arg(&real)
            .args([
                "--ignore-scripts",
                "--no-audit",
                "--no-fund",
                "--registry=https://registry.npmjs.org/",
            ])
            .current_dir(&staging)
            .env_clear()
            .env(
                "PATH",
                std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin".into()),
            )
            .env("HOME", staging.join(".home"))
            .env("USERPROFILE", staging.join(".home"))
            .env("npm_config_cache", staging.join(".cache"))
            .env("npm_config_userconfig", &rc)
            .env("npm_config_globalconfig", &global_rc)
            .envs(proxy_env());
        for var in ["SystemRoot", "TEMP", "TMP"] {
            if let Some(v) = std::env::var_os(var) {
                command.env(var, v);
            }
        }
        run(command, Duration::from_mins(10)).map_err(|why| {
            StoreError::Refused(format!(
                "npm could not install {} {} {why}",
                a.package, a.version
            ))
        })?;
        let installed: Value = std::fs::read(staging.join("node_modules/.package-lock.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        if !verify_install(&lock, &installed, &a) {
            return refused(format!(
                "npm did not install {} {} with the checksums Spectrum expects, so nothing was installed.",
                a.package, a.version
            ));
        }
        if !staging
            .join("node_modules")
            .join(a.package)
            .join(a.bin)
            .is_file()
        {
            return refused(format!(
                "{} {} has no {}, so nothing was installed.",
                a.package, a.version, a.bin
            ));
        }
        for rel in [".home", ".cache", ".npmrc", ".npmrc-global"] {
            let p = staging.join(rel);
            let _ = std::fs::remove_dir_all(&p).or_else(|_| std::fs::remove_file(&p));
        }
        let target = base.join(a.version);
        if target.exists() {
            let aside = base.join(format!(".old-{}", crate::workspace::unique_id()));
            std::fs::rename(&target, &aside).map_err(io)?;
            let _ = std::fs::remove_dir_all(&aside);
        }
        std::fs::rename(&staging, &target).map_err(io)?;
        // older versions, and anything an earlier attempt left
        for entry in std::fs::read_dir(&base).map_err(io)?.flatten() {
            if entry.file_name() != a.version {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}

/// Removes every version of the agent's adapter. Blocking.
pub fn remove_adapter(profile: &Profile, agent_dir: &Path) -> Result<(), StoreError> {
    adapter_of(profile)?;
    let _held = Changing::take(profile)?;
    match std::fs::remove_dir_all(adapters_dir(agent_dir, profile.id)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
        _ => Ok(()),
    }
}
