//! Finding an agent's program (2.8's `findProgram`): the one the user chose, the adapter Spectrum installed,
//! the program inside the agent's Mac app, then the profile's names on the search path and in the folders
//! installers, package managers and Homebrew use, which an app started from the Finder (or the Start menu)
//! doesn't have on its `PATH`. Nothing is started to find it.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::adapter::{self, Installed};
use super::config::{Saved, chosen_command};
use super::profiles::{Needs, Profile};
use crate::sandbox::SYSTEM_READS;

/// Where to look: the home folder, the system root (`/` on a Mac; a scratch folder in tests), the search
/// path, the environment variables that name install folders, and which platform's layout this is.
#[derive(Debug, Clone)]
pub struct Places {
    pub home: PathBuf,
    pub system_root: PathBuf,
    pub path: OsString,
    pub vars: HashMap<String, String>,
    pub windows: bool,
    /// The folder beside Spectrum's executable, where a release carries its own programs.
    pub bundled: Option<PathBuf>,
}

const VARS: [&str; 9] = [
    "npm_config_prefix",
    "NPM_CONFIG_PREFIX",
    "PNPM_HOME",
    "LOCALAPPDATA",
    "APPDATA",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "SCOOP",
    "SPECTRUM_NODE",
];

impl Places {
    /// Which platform's layout this is, for [`super::profiles::policy`].
    pub const fn platform(&self) -> super::profiles::Platform {
        if self.windows {
            super::profiles::Platform::Windows
        } else {
            super::profiles::Platform::Mac
        }
    }

    /// This computer's.
    pub fn system() -> Self {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_default();
        let vars = VARS
            .iter()
            .filter_map(|k| std::env::var(k).ok().map(|v| ((*k).to_owned(), v)))
            .collect();
        Self {
            home,
            system_root: PathBuf::from("/"),
            path: std::env::var_os("PATH").unwrap_or_default(),
            vars,
            windows: cfg!(windows),
            bundled: std::env::current_exe()
                .ok()
                .and_then(|e| e.parent().map(Path::to_path_buf)),
        }
    }

    /// A program of Spectrum's own, beside its executable.
    pub(crate) fn beside(&self, name: &str) -> Option<PathBuf> {
        self.bundled
            .as_ref()
            .map(|dir| dir.join(name))
            .filter(|p| p.is_file())
    }

    fn var(&self, name: &str) -> Option<PathBuf> {
        self.vars
            .get(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    }

    fn local_app_data(&self) -> PathBuf {
        self.var("LOCALAPPDATA")
            .unwrap_or_else(|| self.home.join("AppData").join("Local"))
    }

    /// The folders installers, package managers and Homebrew put programs in.
    pub fn known_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if self.windows {
            let local = self.local_app_data();
            // Antigravity's installer, whose PATH change an app started before it doesn't see
            dirs.push(local.join("agy").join("bin"));
            // npm's global folder, and the vendor scripts' per-user folders
            dirs.push(
                self.var("APPDATA")
                    .unwrap_or_else(|| self.home.join("AppData").join("Roaming"))
                    .join("npm"),
            );
            for d in [".local/bin", ".bun/bin", ".cargo/bin", ".opencode/bin"] {
                dirs.push(self.home.join(d));
            }
            dirs.extend(self.var("PNPM_HOME"));
            // winget's links and Scoop's shims
            dirs.push(local.join("Microsoft").join("WinGet").join("Links"));
            dirs.push(
                self.var("SCOOP")
                    .unwrap_or_else(|| self.home.join("scoop"))
                    .join("shims"),
            );
        } else {
            for d in [
                ".opencode/bin",
                ".local/bin",
                ".kimi-code/bin",
                ".qoder/local",
                ".pi/agent/bin",
                ".npm-global/bin",
                ".bun/bin",
                "Library/pnpm",
                ".yarn/bin",
                ".cargo/bin",
            ] {
                dirs.push(self.home.join(d));
            }
            for name in ["npm_config_prefix", "NPM_CONFIG_PREFIX"] {
                dirs.extend(self.var(name).map(|d| d.join("bin")));
            }
            dirs.extend(self.var("PNPM_HOME"));
            dirs.push(self.system_root.join("opt/homebrew/bin"));
            dirs.push(self.system_root.join("usr/local/bin"));
        }
        dirs
    }

    /// The search path, then the known folders.
    pub fn search_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = std::env::split_paths(&self.path)
            .filter(|d| !d.as_os_str().is_empty())
            .collect();
        dirs.extend(self.known_dirs());
        dirs
    }

    /// Where desktop apps are installed, for everyone and then for this user. On Windows, Program Files
    /// (both) and the per-user Programs folder.
    pub fn app_dirs(&self) -> Vec<PathBuf> {
        if self.windows {
            let mut dirs: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)"]
                .iter()
                .filter_map(|v| self.var(v))
                .collect();
            dirs.push(self.local_app_data().join("Programs"));
            dirs
        } else {
            vec![
                self.system_root.join("Applications"),
                self.home.join("Applications"),
            ]
        }
    }

    /// A program by name in `dir`: on Windows `.exe`, `.cmd` or `.bat` (never npm's extensionless shim);
    /// elsewhere an executable file. Its real path.
    pub fn program_in(&self, dir: &Path, name: &str) -> Option<PathBuf> {
        let suffixes: &[&str] = if self.windows && Path::new(name).extension().is_none() {
            &[".exe", ".cmd", ".bat"]
        } else {
            &[""]
        };
        suffixes.iter().find_map(|suffix| {
            let file = dir.join(format!("{name}{suffix}"));
            executable(&file, self.windows)
                .then(|| std::fs::canonicalize(&file).ok())
                .flatten()
        })
    }

    /// The first of `names` in the search folders.
    pub fn find(&self, names: &[&str]) -> Option<(PathBuf, PathBuf)> {
        let dirs = self.search_dirs();
        names.iter().find_map(|name| {
            dirs.iter()
                .find_map(|dir| self.program_in(dir, name).map(|real| (real, dir.clone())))
        })
    }

    /// A program the user named: a path, or a name on the search folders.
    pub fn resolve(&self, command: &str) -> Option<PathBuf> {
        let named = Path::new(command);
        if named.is_absolute() {
            let dir = named.parent()?;
            let name = named.file_name()?.to_string_lossy();
            return self.program_in(dir, &name);
        }
        self.find(&[command]).map(|(real, _)| real)
    }

    /// Where the desktop app called `name` is installed.
    pub fn app_found(&self, name: &str) -> Option<PathBuf> {
        self.app_dirs().into_iter().find_map(|dir| {
            let app = dir.join(if self.windows {
                name.to_owned()
            } else {
                format!("{name}.app")
            });
            app.exists().then_some(app)
        })
    }

    /// Isolation refuses a home folder or a system root, so neither is ever derived as a folder to read.
    fn readable(&self, dir: &Path) -> bool {
        dir.parent().is_some()
            && dir != Path::new("/Users")
            && dir != self.home
            && self.home.parent() != Some(dir)
            && !self.home.starts_with(dir)
            && !SYSTEM_READS.iter().any(|root| dir.starts_with(root))
    }
}

fn executable(path: &Path, windows: bool) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if windows {
        return meta.is_file();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    meta.is_file()
}

/// Where the program was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The user chose it.
    Chosen,
    /// The adapter Spectrum installed.
    Spectrum,
    /// Inside the agent's Mac app.
    App,
    /// On the search path or in a known folder.
    Found,
}

/// A program an adapter starts (Pi, the `ZCode` app), as found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeedsFound {
    pub name: &'static str,
    pub path: Option<PathBuf>,
    pub install: &'static str,
    pub env: &'static str,
    pub reads: Vec<PathBuf>,
}

impl NeedsFound {
    pub fn found(&self) -> bool {
        self.path.is_some()
    }
}

/// The program an agent starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The agent's program (for an adapter, its script).
    pub program: PathBuf,
    pub source: Source,
    /// The app or folder it was found in.
    pub place: Option<PathBuf>,
    /// What is started: the program, or Node for an adapter.
    pub command: PathBuf,
    /// Before the profile's own arguments.
    pub args: Vec<String>,
    /// Folders isolation must also let it read.
    pub reads: Vec<PathBuf>,
    pub needs: Option<NeedsFound>,
}

/// The folders an agent installed under the home folder needs besides its program's own: its package (the
/// nearest `node_modules` package, or Python environment, above it), the rest of its Mac app, and the
/// installation of the interpreter its first line names. None on Windows, where grants are per program.
pub fn program_reads(places: &Places, real: &Path) -> Vec<PathBuf> {
    if places.windows {
        return Vec::new();
    }
    let mut reads = Vec::new();
    let text = real.to_string_lossy();
    if let Some(at) = text.find(".app/") {
        reads.push(PathBuf::from(&text[..at + 4]));
    }
    let mut dir = real.parent();
    while let Some(d) = dir {
        if d.parent().is_none() {
            break;
        }
        if d.join("pyvenv.cfg").exists() {
            reads.push(d.to_path_buf());
            break;
        }
        let parent = d
            .parent()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned());
        let grand = d
            .parent()
            .and_then(Path::parent)
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned());
        let in_modules = parent.as_deref() == Some("node_modules")
            || (parent.as_deref().is_some_and(|p| p.starts_with('@'))
                && grand.as_deref() == Some("node_modules"));
        if in_modules && d.join("package.json").exists() {
            reads.push(d.to_path_buf());
            break;
        }
        dir = d.parent();
    }
    if let Some(interpreter) = shebang(real).and_then(|name| places.resolve(&name))
        && let Some(bin) = interpreter.parent()
    {
        reads.push(if bin.file_name().is_some_and(|n| n == "bin") {
            bin.parent().unwrap_or(bin).to_path_buf()
        } else {
            bin.to_path_buf()
        });
    }
    let mut seen = Vec::new();
    for r in reads {
        if places.readable(&r) && !seen.contains(&r) {
            seen.push(r);
        }
    }
    seen
}

/// The interpreter a script's first line names (`#!/usr/bin/env node` → `node`).
fn shebang(file: &Path) -> Option<String> {
    use std::io::Read as _;
    let mut head = [0u8; 256];
    let n = std::fs::File::open(file).ok()?.read(&mut head).ok()?;
    let text = String::from_utf8_lossy(&head[..n]);
    let line = text.strip_prefix("#!")?.lines().next()?.trim().to_owned();
    let words: Vec<&str> = line.split_whitespace().collect();
    let first = Path::new(words.first()?)
        .file_name()?
        .to_string_lossy()
        .into_owned();
    if first == "env" {
        words[1..]
            .iter()
            .find(|w| !w.starts_with('-'))
            .map(|w| (*w).to_owned())
    } else {
        Some((*words.first()?).to_owned())
    }
}

/// A program an adapter starts, on the search folders or as a desktop app.
pub fn find_needed(places: &Places, needs: &Needs) -> NeedsFound {
    if let Some(found) = places.resolve(needs.command) {
        let mut reads: Vec<PathBuf> = found.parent().map(Path::to_path_buf).into_iter().collect();
        reads.extend(program_reads(places, &found));
        return NeedsFound {
            name: needs.name,
            path: Some(found),
            install: needs.install,
            env: needs.env,
            reads,
        };
    }
    let app = needs.app.and_then(|a| places.app_found(a));
    NeedsFound {
        name: needs.name,
        reads: app.iter().filter(|a| places.readable(a)).cloned().collect(),
        path: app,
        install: needs.install,
        env: needs.env,
    }
}

/// The agent's desktop app, where installed; an app carrying the agent only on a Mac.
pub fn agent_app(places: &Places, profile: &Profile) -> Option<PathBuf> {
    let app = profile.app?;
    if places.windows && app.bin.is_some() {
        return None;
    }
    places.app_found(app.name)
}

/// The program an agent starts with, first match wins: the one the user chose (a program, or the agent's
/// Mac app), the adapter Spectrum installed (run on the Node Spectrum found), the program inside the agent's
/// app, then the profile's command and its other names on the search path and in the known folders.
pub fn find_program(
    places: &Places,
    profile: &Profile,
    saved: &Saved,
    agent_dir: &Path,
) -> Option<Found> {
    let needs = profile.needs.map(|n| find_needed(places, &n));
    let chosen = chosen_command(profile, saved);
    let bin = profile.app.and_then(|a| a.bin).filter(|_| !places.windows);
    let found = |real: PathBuf, source: Source, place: Option<PathBuf>| Found {
        reads: program_reads(places, &real),
        command: real.clone(),
        program: real,
        source,
        place,
        args: Vec::new(),
        needs: needs.clone(),
    };
    if !chosen.is_empty() {
        let target = match bin {
            Some(bin)
                if Path::new(chosen.trim_end_matches('/'))
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("app")) =>
            {
                Path::new(&chosen).join(bin).to_string_lossy().into_owned()
            }
            _ => chosen,
        };
        return places
            .resolve(&target)
            .map(|real| found(real, Source::Chosen, None));
    }
    if let Some(Installed {
        folder,
        bin,
        current: true,
        ..
    }) = adapter::adapter_found(profile, agent_dir)
        && let Some(node) = adapter::node_runtime(places)
    {
        let mut reads = vec![folder];
        reads.extend(node.reads(places));
        return Some(Found {
            program: bin.clone(),
            source: Source::Spectrum,
            place: None,
            command: node.node,
            args: vec![bin.to_string_lossy().into_owned()],
            reads,
            needs,
        });
    }
    if let Some(bin) = bin
        && let Some(app) = places.app_found(profile.app.map(|a| a.name).unwrap_or_default())
        && let Some(real) = places.resolve(&app.join(bin).to_string_lossy())
    {
        return Some(found(real, Source::App, Some(app)));
    }
    if profile.command.is_empty() {
        return None;
    }
    let mut names = vec![profile.command];
    names.extend(profile.alt);
    places
        .find(&names)
        .map(|(real, dir)| found(real, Source::Found, Some(dir)))
}

/// The script an npm `.cmd` shim runs (`"%dp0%\node_modules\pkg\cli.js"`), which Windows isolation starts as
/// `node.exe` and the script, since it runs native programs only.
pub fn shim_script(shim_text: &str, shim_dir: &Path) -> Option<PathBuf> {
    let at = shim_text.rfind("\"%dp0%\\")?;
    let rest = &shim_text[at + 7..];
    let rel = &rest[..rest.find('"')?];
    if rel.eq_ignore_ascii_case("node.exe") || !rel.to_ascii_lowercase().ends_with(".js") {
        return None;
    }
    let mut path = shim_dir.to_path_buf();
    for part in rel.split('\\').filter(|p| !p.is_empty()) {
        if part == ".." {
            path.pop();
        } else {
            path.push(part);
        }
    }
    Some(path)
}

/// A `.cmd` or `.bat` program as Windows isolation starts it: (`node.exe`, the script); the node beside the
/// shim (npm's own layout), else the first on the search folders. `None` for a program that is no npm shim.
pub fn windows_shim(places: &Places, program: &Path) -> Option<(PathBuf, PathBuf)> {
    let ext = program.extension()?.to_string_lossy().to_ascii_lowercase();
    if ext != "cmd" && ext != "bat" {
        return None;
    }
    let dir = program.parent()?;
    let text = std::fs::read_to_string(program).ok()?;
    let script = shim_script(&text, dir).filter(|s| s.is_file())?;
    let node = places
        .program_in(dir, "node.exe")
        .or_else(|| places.find(&["node"]).map(|(n, _)| n))?;
    Some((node, script))
}
