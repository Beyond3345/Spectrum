//! The Tools check of Settings › System and the setup page, as 2.8's `GET /api/system/check`: which TeX programs
//! are found, which run, their versions, the Biber the built-in Tectonic needs, and the Python DDGS web search uses.
//! Each row has a status and, when something is wrong, a hint to put it right.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use crate::{EngineManifest, Engines, find_executable};

/// What 2.8 looked for, in its order.
const TOOLS: [&str; 8] = [
    "pdflatex", "xelatex", "lualatex", "latexmk", "tectonic", "bibtex", "biber", "texcount",
];
const MAC_TEX: &str = "brew install --cask mactex-no-gui";
const WINDOWS_TEX: &str = "Install TeX Live or MiKTeX";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Ok,
    Missing,
    /// Found, but it didn't run (TeX Live 2026's universal Biber under macOS 27, say).
    Broken,
}

/// One row of the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub status: CheckStatus,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    /// What went wrong, in user copy (`Installed but not working: …`).
    pub detail: Option<String>,
    /// How to put it right: a command or where in Settings.
    pub hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemReport {
    /// pdflatex, xelatex, lualatex, latexmk, tectonic, bibtex, biber, texcount, in that order.
    pub tools: Vec<Check>,
    /// Where the TeX found really is (`MacTeX`'s `/Library/TeX/texbin` links into `/usr/local/texlive/2026`).
    pub tex_real: Option<PathBuf>,
    /// `TeX Live 2026`, `MiKTeX`, `TeX Live`, `the TeX on this computer`, or `None` (the built-in Tectonic compiles).
    pub tex_name: Option<String>,
    /// The Biber Spectrum downloads for the built-in Tectonic.
    pub tectonic_biber: Check,
    /// Python with the `ddgs` module, for DDGS web search.
    pub python: Check,
}

/// Runs the check. Programs that worked aren't run again while their file is unchanged (Biber alone takes a
/// second); one that failed is tried each time, as the user may just have put it right.
#[derive(Debug, Default)]
pub struct SystemChecker {
    worked: Mutex<HashMap<String, Probe>>,
}

#[derive(Debug, Clone)]
struct Probe {
    ok: bool,
    /// No such program, or one that never answered, as against one that ran and failed.
    missing: bool,
    stdout: String,
    stderr: String,
}

impl SystemChecker {
    pub fn new() -> Self {
        Self::default()
    }

    /// `engines` with the search PATH a compile uses (the TeX folder first, [`crate::with_tex_folder`]); `again`
    /// (Check again) runs every program again.
    pub async fn check(
        &self,
        engines: &Engines,
        manifest: &EngineManifest,
        again: bool,
    ) -> SystemReport {
        let found: Vec<(&str, Option<PathBuf>)> = TOOLS
            .iter()
            .map(|&name| (name, engines.find(name)))
            .collect();
        let python = python_program(engines.search_path());
        let mut probes: Vec<Option<Probe>> = vec![None; found.len()];
        let mut runs = tokio::task::JoinSet::new();
        for (ix, (_, path)) in found.iter().enumerate() {
            let Some(path) = path.clone() else { continue };
            match self.cached(&path, "--version", again) {
                Ok(known) => probes[ix] = Some(known),
                Err(key) => {
                    runs.spawn(async move { (ix, key, probe(&path, &["--version"]).await) });
                }
            }
        }
        let ddgs = match self.cached(&python, "import ddgs", again) {
            Ok(known) => known,
            Err(key) => {
                let run = probe(&python, &["-c", "import ddgs"]).await;
                self.remember(key, run)
            }
        };
        while let Some(Ok((ix, key, run))) = runs.join_next().await {
            probes[ix] = Some(self.remember(key, run));
        }

        let tools: Vec<Check> = found
            .into_iter()
            .zip(probes)
            .map(|((name, path), run)| tool_check(name, path, run.as_ref()))
            .collect();
        let tex = ["pdflatex", "latexmk", "xelatex", "lualatex"]
            .iter()
            .find_map(|name| tools.iter().find(|t| t.name == *name)?.path.clone());
        let tex_real = tex.map(|t| std::fs::canonicalize(&t).unwrap_or(t));
        let path_biber = tools
            .iter()
            .find(|t| t.name == "biber")
            .and_then(|t| t.version.clone());
        SystemReport {
            tex_name: tex_real.as_deref().map(tex_name),
            tex_real,
            tectonic_biber: tectonic_biber(
                engines.tectonic_biber(),
                &manifest.biber.version,
                path_biber,
            ),
            python: python_check(&python, &ddgs),
            tools,
        }
    }

    /// The probe already known to work for this file as it is now, or `Err(key)` to run it and remember.
    fn cached(&self, file: &Path, args: &str, again: bool) -> Result<Probe, String> {
        let about = std::fs::metadata(file).ok();
        let key = format!(
            "{}\0{args}\0{:?}\0{:?}",
            file.display(),
            about.as_ref().map(std::fs::Metadata::len),
            about
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()),
        );
        let worked = self
            .worked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match worked.get(&key) {
            Some(probe) if !again => Ok(probe.clone()),
            _ => Err(key),
        }
    }

    fn remember(&self, key: String, run: Probe) -> Probe {
        let mut worked = self
            .worked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if run.ok {
            worked.insert(key, run.clone());
        } else {
            worked.remove(&key);
        }
        run
    }
}

/// Runs a program to its end, 20 s at most. Cached probes skip this: see [`SystemChecker::cached`].
async fn probe(file: &Path, args: &[&str]) -> Probe {
    let mut command = tokio::process::Command::new(file);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    crate::process::no_window(&mut command);
    match tokio::time::timeout(Duration::from_secs(20), command.output()).await {
        Ok(Ok(out)) => Probe {
            ok: out.status.success(),
            missing: false,
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        },
        Ok(Err(err)) => Probe {
            ok: false,
            missing: err.kind() == std::io::ErrorKind::NotFound,
            stdout: String::new(),
            stderr: err.to_string(),
        },
        Err(_) => Probe {
            ok: false,
            missing: true,
            stdout: String::new(),
            stderr: String::new(),
        },
    }
}

fn tool_check(name: &str, path: Option<PathBuf>, run: Option<&Probe>) -> Check {
    let mut check = Check {
        name: name.to_owned(),
        status: CheckStatus::Missing,
        path: None,
        version: None,
        detail: None,
        hint: None,
    };
    let (Some(path), Some(run)) = (path, run) else {
        check.hint = Some(install_hint(name).to_owned());
        return check;
    };
    check.path = Some(path);
    if run.ok {
        check.status = CheckStatus::Ok;
        check.version = parse_version(&run.stdout);
    } else {
        let first = [&run.stderr, &run.stdout]
            .iter()
            .map(|s| s.trim())
            .find(|s| !s.is_empty())
            .and_then(|s| s.lines().next())
            .map(|line| line.chars().take(160).collect::<String>());
        check.status = CheckStatus::Broken;
        check.detail = Some(match first {
            Some(line) => format!("Installed but not working: {line}"),
            None => "Installed but not working".to_owned(),
        });
    }
    check
}

fn install_hint(name: &str) -> &'static str {
    match (name, cfg!(windows)) {
        ("texcount", true) => "Included with TeX Live",
        ("texcount", false) => "Included with MacTeX (brew install --cask mactex-no-gui)",
        ("tectonic", true) => "Install it from tectonic-typesetting.github.io",
        ("tectonic", false) => "brew install tectonic",
        (_, true) => WINDOWS_TEX,
        (_, false) => MAC_TEX,
    }
}

fn tectonic_biber(own: Option<PathBuf>, wanted: &str, path_biber: Option<String>) -> Check {
    let mut check = Check {
        name: "Biber for Tectonic".to_owned(),
        status: CheckStatus::Ok,
        version: own.as_ref().map(|_| wanted.to_owned()),
        path: own,
        detail: None,
        hint: None,
    };
    if check.path.is_none() {
        check.status = CheckStatus::Missing;
        check.detail = Some(match path_biber.filter(|v| v != wanted) {
            Some(other) => format!(
                "Not downloaded. The Biber on this computer is {other}; the built-in Tectonic’s biblatex needs {wanted}."
            ),
            None => "Not downloaded".to_owned(),
        });
        check.hint = Some(format!(
            "Download Biber {wanted} in Settings › Engines › LaTeX, for biblatex documents compiled with the built-in Tectonic."
        ));
    }
    check
}

/// The Python Spectrum runs, as 2.8's `resolvePythonExecutable`: `SPECTRUM_PYTHON`, the active conda
/// environment's, or the one on the PATH (Windows has no `python3`).
pub fn python_program(search_path: &std::ffi::OsStr) -> PathBuf {
    let given = std::env::var_os("SPECTRUM_PYTHON").filter(|v| !v.is_empty());
    let conda = std::env::var_os("CONDA_PREFIX").filter(|v| !v.is_empty());
    let program: OsString = match (given, conda) {
        (Some(python), _) => python,
        (None, Some(conda)) if cfg!(windows) => PathBuf::from(conda).join("python.exe").into(),
        (None, Some(conda)) => PathBuf::from(conda).join("bin").join("python").into(),
        (None, None) if cfg!(windows) => "python".into(),
        (None, None) => "python3".into(),
    };
    let program = PathBuf::from(program);
    if program.is_absolute() {
        return program;
    }
    find_executable(&program.to_string_lossy(), search_path).unwrap_or(program)
}

fn python_check(python: &Path, run: &Probe) -> Check {
    let shown = python.display();
    Check {
        name: "python + ddgs".to_owned(),
        status: if run.ok {
            CheckStatus::Ok
        } else {
            CheckStatus::Missing
        },
        path: (!run.missing).then(|| python.to_path_buf()),
        version: None,
        detail: match (run.ok, run.missing) {
            (true, _) => None,
            (false, false) => Some(format!("ddgs isn’t installed for {shown}.")),
            (false, true) => Some("Python wasn’t found.".to_owned()),
        },
        hint: match (run.ok, run.missing) {
            (true, _) => None,
            (false, false) => Some(format!("{shown} -m pip install ddgs")),
            (false, true) => Some("Install Python 3, then: python3 -m pip install ddgs".to_owned()),
        },
    }
}

/// The version in a program's `--version`, from its first line: `Version 4.88` / `version: 2.22`, a TeX engine's
/// own after its TeX version (`3.141592653-2.6-1.40.29` → `1.40.29`), else the first dotted number.
pub fn parse_version(output: &str) -> Option<String> {
    let line = output.lines().map(str::trim).find(|l| !l.is_empty())?;
    let patterns = [
        r"(?i)\bversion:?\s+(\d+(?:\.[0-9A-Za-z]+)+)",
        r"\d+\.\d+-[\d.]+-(\d+(?:\.\d+)+)",
        r"(\d+(?:\.[0-9A-Za-z]+)+)",
    ];
    patterns.iter().find_map(|p| {
        crate::regex(p)
            .captures(line)?
            .get(1)
            .map(|m| m.as_str().to_owned())
    })
}

/// What the TeX at `real` is, as 2.8's `texName`.
pub fn tex_name(real: &Path) -> String {
    let text = real.to_string_lossy();
    if let Some(year) = crate::regex(r"(?i)texlive[\\/](\d{4})[\\/]")
        .captures(&text)
        .and_then(|c| c.get(1))
    {
        return format!("TeX Live {}", year.as_str());
    }
    let lower = text.to_lowercase();
    if lower.contains("miktex") {
        "MiKTeX".to_owned()
    } else if lower.contains("texbin") || lower.contains("texlive") {
        "TeX Live".to_owned()
    } else {
        "the TeX on this computer".to_owned()
    }
}

#[cfg(test)]
mod tests;
