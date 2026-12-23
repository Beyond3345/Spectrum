//! On-demand engine downloads, as 2.8's `engineService.js`: older Typst versions, pandoc, Biber for the built-in
//! Tectonic and Tinymist, into the data folder's `engines` laid out as 2.8 laid it out (`typst/<version>/typst`,
//! `pandoc/pandoc`, `biber/biber`, `tinymist/<version>/tinymist`), so 2.8's downloads are found and reused.
//!
//! Each archive streams into `engines/tmp`, is checked against its SHA-256 before anything is unpacked, and only its
//! one executable moves into place, by a rename within `engines`. A failed, stopped or tampered download leaves
//! nothing behind, and what a crash left goes with the next download.

use spectrum_core::notices::compile::Key as K;
use spectrum_core::{notice_fill, notice_text};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use spectrum_core::UserNotice;
use tokio::io::AsyncWriteExt;
use tokio::sync::{Mutex, mpsc};

use super::{Asset, EXE, EngineManifest, Engines, TARGET, hex, is_version, version_of};
use crate::CancelToken;
use crate::process::no_window;

/// A download that sends nothing for this long is a failed one, as in 2.8.
const IDLE: Duration = Duration::from_secs(60);
const DOWNLOAD_FAILED: &str = "Check the internet connection and try again.";

/// One engine Spectrum downloads when asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineDownload {
    /// An older Typst version from the manifest (`0.14.2`).
    Typst(String),
    Pandoc,
    /// The Biber whose version matches the biblatex in Tectonic's bundle.
    Biber,
    Tinymist,
}

impl EngineDownload {
    /// Its name in user copy.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Typst(_) => "Typst",
            Self::Pandoc => "pandoc",
            Self::Biber => "Biber",
            Self::Tinymist => "Tinymist",
        }
    }

    fn program(&self) -> &'static str {
        match self {
            Self::Typst(_) => "typst",
            Self::Pandoc => "pandoc",
            Self::Biber => "biber",
            Self::Tinymist => "tinymist",
        }
    }

    fn lock(&self) -> usize {
        match self {
            Self::Typst(_) => 0,
            Self::Pandoc => 1,
            Self::Biber => 2,
            Self::Tinymist => 3,
        }
    }
}

/// Bytes of a download so far; `total` from the manifest, else the server's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadEvent {
    pub received: u64,
    pub total: Option<u64>,
}

/// Why a download or removal didn't happen. Display is the user copy 2.8 showed.
#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("{name} {version} isn’t available for this computer.")]
    Unavailable { name: &'static str, version: String },
    #[error("Choose a Typst version.")]
    BadVersion,
    #[error("The built-in Typst can’t be removed.")]
    BuiltIn,
    #[error("Couldn’t download {name} {version}. {DOWNLOAD_FAILED}")]
    Failed { name: &'static str, version: String },
    #[error("The download was stopped.")]
    Cancelled,
    #[error("The download didn’t match its checksum, so it wasn’t installed.")]
    Checksum,
    #[error("The {0} download couldn’t be read, so it wasn’t installed.")]
    Unreadable(&'static str),
    #[error("The {name} download didn’t hold {program}, so it wasn’t installed.")]
    NoProgram { name: &'static str, program: String },
    #[error("The {0} download has no build for this Mac, so it wasn’t installed.")]
    NoSlice(&'static str),
    #[error("{action} {path}: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

impl DownloadError {
    fn io(action: &'static str, path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            action,
            path: path.to_path_buf(),
            source,
        }
    }

    /// The error as the window shows it.
    pub fn notice(&self) -> UserNotice {
        match self {
            Self::Io { path, source, .. } => UserNotice::new(
                notice_text(K::EngineCouldntInstall),
                format!("{}: {source}", path.display()),
            ),
            other => UserNotice::new(notice_text(K::EngineNotInstalled), other.words()),
        }
    }

    /// The user's copy (Display) in the UI's language; Display stays English for the logs.
    pub fn words(&self) -> String {
        match self {
            Self::Unavailable { name, version } => {
                notice_fill(K::DlUnavailable, &[("name", name), ("version", version)])
            }
            Self::BadVersion => notice_text(K::DlBadVersion).to_owned(),
            Self::BuiltIn => notice_text(K::DlBuiltIn).to_owned(),
            Self::Failed { name, version } => {
                notice_fill(K::DlFailed, &[("name", name), ("version", version)])
            }
            Self::Cancelled => notice_text(K::DlCancelled).to_owned(),
            Self::Checksum => notice_text(K::DlChecksum).to_owned(),
            Self::Unreadable(name) => notice_fill(K::DlUnreadable, &[("name", name)]),
            Self::NoProgram { name, program } => {
                notice_fill(K::DlNoProgram, &[("name", name), ("program", program)])
            }
            Self::NoSlice(name) => notice_fill(K::DlNoSlice, &[("name", name)]),
            Self::Io { .. } => self.to_string(),
        }
    }
}

/// What Settings › Engines shows, as 2.8's `GET /api/engines` (less Tectonic, whose warm-up is deferred).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineList {
    pub typst: TypstList,
    pub pandoc: PandocList,
    pub biber: OnDemand,
    pub tinymist: OnDemand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypstList {
    /// `None` when this build carries no Typst (a development run without `src-tauri/binaries`).
    pub built_in: Option<String>,
    /// Downloaded versions, oldest first.
    pub installed: Vec<String>,
    /// Every manifest version but the built-in one.
    pub available: Vec<TypstAvailable>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypstAvailable {
    pub version: String,
    pub released: String,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PandocList {
    pub found: Option<PandocFound>,
    pub minimum_latex: String,
    pub minimum_typst: String,
    pub downloadable: String,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PandocFound {
    pub path: PathBuf,
    pub version: Option<String>,
    /// Spectrum's own download rather than one on the PATH.
    pub from_download: bool,
}

/// Biber or Tinymist: the version downloaded, if any, and the one on offer (`size` `None`: no build here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnDemand {
    pub installed: Option<String>,
    pub downloadable: String,
    pub size: Option<u64>,
}

/// Downloads and removes the on-demand engines, one at a time for each engine.
#[derive(Debug)]
pub struct Downloader {
    engines: Engines,
    manifest: EngineManifest,
}

/// One an engine, for every [`Downloader`]: Settings and a compile each have their own.
static LOCKS: [Mutex<()>; 4] = [const { Mutex::const_new(()) }; 4];

impl Downloader {
    pub fn new(engines: Engines, manifest: EngineManifest) -> Self {
        Self { engines, manifest }
    }

    /// The built-in and downloaded engines and what can be downloaded. Runs pandoc for its version.
    pub async fn list(&self) -> EngineList {
        let m = &self.manifest;
        let own_pandoc = self
            .engines
            .downloads
            .join("pandoc")
            .join(format!("pandoc{EXE}"));
        let found = match self.engines.pandoc() {
            Some(path) => Some(PandocFound {
                version: version_of(&path).await,
                from_download: path == own_pandoc,
                path,
            }),
            None => None,
        };
        EngineList {
            typst: TypstList {
                built_in: self.engines.typst(None).map(|_| m.typst.built_in.clone()),
                installed: self.engines.installed_typst(),
                available: m
                    .typst
                    .versions
                    .iter()
                    .filter(|r| r.version != m.typst.built_in)
                    .map(|r| TypstAvailable {
                        version: r.version.clone(),
                        released: r.released.clone(),
                        size: r.assets.get(TARGET).and_then(|a| a.size),
                    })
                    .collect(),
            },
            pandoc: PandocList {
                found,
                minimum_latex: m.pandoc.minimum.latex.clone(),
                minimum_typst: m.pandoc.minimum.typst.clone(),
                downloadable: m.pandoc.release.version.clone(),
                size: m.pandoc.release.asset().and_then(|a| a.size),
            },
            biber: OnDemand {
                installed: self
                    .engines
                    .tectonic_biber()
                    .map(|_| m.biber.version.clone()),
                downloadable: m.biber.version.clone(),
                size: m.biber.asset().and_then(|a| a.size),
            },
            tinymist: OnDemand {
                installed: self
                    .engines
                    .tinymist()
                    .map(|_| m.tinymist.release.version.clone()),
                downloadable: m.tinymist.release.version.clone(),
                size: m.tinymist.release.asset().and_then(|a| a.size),
            },
        }
    }

    /// Where an engine's executable goes.
    fn target(&self, engine: &EngineDownload) -> PathBuf {
        let dir = self.engines.downloads.join(engine.program());
        let dir = match engine {
            EngineDownload::Typst(v) => dir.join(v),
            EngineDownload::Tinymist => dir.join(&self.manifest.tinymist.release.version),
            EngineDownload::Pandoc | EngineDownload::Biber => dir,
        };
        dir.join(format!("{}{EXE}", engine.program()))
    }

    fn release(&self, engine: &EngineDownload) -> Result<(String, &Asset), DownloadError> {
        let m = &self.manifest;
        let (version, assets) = match engine {
            EngineDownload::Typst(v) => {
                if !is_version(v) {
                    return Err(DownloadError::BadVersion);
                }
                let assets = m
                    .typst
                    .versions
                    .iter()
                    .find(|r| &r.version == v)
                    .map(|r| &r.assets);
                (v.clone(), assets)
            }
            EngineDownload::Pandoc => (
                m.pandoc.release.version.clone(),
                Some(&m.pandoc.release.assets),
            ),
            EngineDownload::Biber => (m.biber.version.clone(), Some(&m.biber.assets)),
            EngineDownload::Tinymist => (
                m.tinymist.release.version.clone(),
                Some(&m.tinymist.release.assets),
            ),
        };
        match assets.and_then(|a| a.get(TARGET)) {
            Some(asset) => Ok((version, asset)),
            None => Err(DownloadError::Unavailable {
                name: engine.name(),
                version,
            }),
        }
    }

    /// Downloads, checks and installs an engine and answers its executable. A Typst version, Biber or Tinymist
    /// already there (2.8's download included) is kept as it is; pandoc downloads again, over 2.8's older one.
    /// Callers stop a running Typst watch or Tinymist first: Windows can't replace a program that runs.
    pub async fn install(
        &self,
        engine: &EngineDownload,
        events: Option<mpsc::UnboundedSender<DownloadEvent>>,
        cancel: &CancelToken,
    ) -> Result<PathBuf, DownloadError> {
        let (version, asset) = self.release(engine)?;
        let _held = LOCKS[engine.lock()].lock().await;
        let target = self.target(engine);
        if *engine != EngineDownload::Pandoc && target.is_file() {
            return Ok(target);
        }
        let name = engine.name();
        let tmp = self.engines.downloads.join("tmp");
        std::fs::create_dir_all(&tmp).map_err(|e| DownloadError::io("couldn't create", &tmp, e))?;
        clear_stopped(&tmp, |name| {
            Some(name.strip_suffix(".part").unwrap_or(name))
        });
        let id = format!("{}-{}", std::process::id(), unique());
        let leftovers = Leftovers {
            part: tmp.join(format!("{id}.part")),
            folder: tmp.join(&id),
            tmp,
        };
        let failed = || DownloadError::Failed {
            name,
            version: version.clone(),
        };
        fetch_asset(asset, &leftovers.part, events, cancel, failed).await?;
        if cancel.is_cancelled() {
            return Err(DownloadError::Cancelled);
        }
        std::fs::create_dir_all(&leftovers.folder)
            .map_err(|e| DownloadError::io("couldn't create", &leftovers.folder, e))?;
        extract_archive(&leftovers.part, &leftovers.folder)
            .await
            .ok_or(DownloadError::Unreadable(name))?;
        let program = format!("{}{EXE}", engine.program());
        let found = find_file(&leftovers.folder, &program).ok_or(DownloadError::NoProgram {
            name,
            program: program.clone(),
        })?;
        thin_in_place(&found, name)?;
        make_executable(&found)?;
        if cancel.is_cancelled() {
            return Err(DownloadError::Cancelled);
        }
        let dir = target.parent().unwrap_or(&self.engines.downloads);
        std::fs::create_dir_all(dir).map_err(|e| DownloadError::io("couldn't create", dir, e))?;
        rename_over(&found, &target).await?;
        drop(leftovers);
        self.after_install(engine, &target).await;
        Ok(target)
    }
}

/// Streams `asset` into `part`, hashing as it goes: stopped by `cancel` or 60 s without data, and an error unless
/// the file matches the asset's SHA-256. `failed` gives the error for a download that didn't arrive. Every
/// on-demand download goes through this (engines here, dictionaries and LanguageTool in spectrum-checkers).
pub async fn fetch_asset(
    asset: &Asset,
    part: &Path,
    events: Option<mpsc::UnboundedSender<DownloadEvent>>,
    cancel: &CancelToken,
    failed: impl Fn() -> DownloadError,
) -> Result<(), DownloadError> {
    let stopped = async {
        cancel.cancelled().await;
        Err(DownloadError::Cancelled)
    };
    let download = async {
        // built per download, so it goes through the proxy in use now; redirects are followed (GitHub and
        // `SourceForge` send them)
        let client = spectrum_core::net::http_client()
            .connect_timeout(IDLE)
            .build()
            .map_err(|_| failed())?;
        let response = tokio::time::timeout(IDLE, client.get(&asset.url).send())
            .await
            .ok()
            .and_then(Result::ok)
            .filter(|r| r.status().is_success())
            .ok_or_else(&failed)?;
        let total = asset.size.or(response.content_length());
        let mut response = response;
        let mut file = tokio::fs::File::create(part)
            .await
            .map_err(|e| DownloadError::io("couldn't create", part, e))?;
        let mut hash = Sha256::new();
        let mut received = 0u64;
        loop {
            let chunk = tokio::time::timeout(IDLE, response.chunk())
                .await
                .ok()
                .and_then(Result::ok)
                .ok_or_else(&failed)?;
            let Some(bytes) = chunk else { break };
            hash.update(&bytes);
            file.write_all(&bytes)
                .await
                .map_err(|e| DownloadError::io("couldn't write", part, e))?;
            received += bytes.len() as u64;
            // more than the file is: not it, and nothing to fill the disk with
            if asset.size.is_some_and(|size| received > size) {
                return Err(DownloadError::Checksum);
            }
            if let Some(events) = &events {
                let _ = events.send(DownloadEvent { received, total });
            }
        }
        file.flush()
            .await
            .map_err(|e| DownloadError::io("couldn't write", part, e))?;
        if hex(&hash.finalize()).eq_ignore_ascii_case(asset.sha256.trim()) {
            Ok(())
        } else {
            Err(DownloadError::Checksum)
        }
    };
    tokio::select! {
        biased;
        result = stopped => result,
        result = download => result,
    }
}

impl Downloader {
    /// 2.8's extra steps: Tinymist drops older versions, Biber unpacks itself now rather than in the first compile,
    /// and on Windows each Typst gets the Visual C++ runtime Spectrum carries.
    async fn after_install(&self, engine: &EngineDownload, target: &Path) {
        match engine {
            EngineDownload::Tinymist => {
                let dir = self.engines.downloads.join("tinymist");
                let keep = &self.manifest.tinymist.release.version;
                for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                    if entry.file_name().to_str() != Some(keep.as_str()) {
                        let _ = remove_all(&entry.path()).await;
                    }
                }
            }
            EngineDownload::Biber => {
                let cache = self.engines.biber_cache();
                let _ = std::fs::create_dir_all(&cache);
                let mut command = tokio::process::Command::new(target);
                command
                    .arg("--version")
                    .env("PAR_GLOBAL_TMPDIR", &cache)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .kill_on_drop(true);
                no_window(&mut command);
                // one that can't run says so in the compile's log
                let _ = tokio::time::timeout(Duration::from_secs(300), command.status()).await;
            }
            EngineDownload::Typst(_) if cfg!(windows) => {
                if let (Some(bundled), Some(dir)) = (&self.engines.bundled, target.parent()) {
                    let _ = std::fs::copy(
                        bundled.join("vcruntime140.dll"),
                        dir.join("vcruntime140.dll"),
                    );
                }
            }
            _ => {}
        }
    }

    /// Removes a downloaded engine (Biber with what it unpacked); the built-in Typst stays. Callers stop a
    /// running Typst watch or Tinymist first.
    pub async fn remove(&self, engine: &EngineDownload) -> Result<(), DownloadError> {
        if let EngineDownload::Typst(v) = engine {
            if *v == self.manifest.typst.built_in {
                return Err(DownloadError::BuiltIn);
            }
            if !is_version(v) {
                return Err(DownloadError::BadVersion);
            }
        }
        let _held = LOCKS[engine.lock()].lock().await;
        let dir = self.engines.downloads.join(engine.program());
        let dir = match engine {
            EngineDownload::Typst(v) => dir.join(v),
            _ => dir,
        };
        remove_all(&dir).await
    }
}

/// The download's temporary files, removed however the install ends (a dropped future included).
struct Leftovers {
    part: PathBuf,
    folder: PathBuf,
    tmp: PathBuf,
}

impl Drop for Leftovers {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.part);
        let _ = std::fs::remove_dir_all(&self.folder);
        // only when empty: another engine's download may be using it
        let _ = std::fs::remove_dir(&self.tmp);
    }
}

/// Removes from `dir` what a download stopped by a crash or a quit left there. `id_in` gives the id in the name of a
/// file or folder Spectrum makes, and only one that is an id of its own goes: `<process>-<number>` of another run, or
/// 2.8's random one. What this run is downloading stays.
pub fn clear_stopped(dir: &Path, id_in: impl Fn(&str) -> Option<&str>) {
    let hex = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit());
    let ours = std::process::id().to_string();
    let stopped = |id: &str| {
        let parts: Vec<&str> = id.split('-').collect();
        match parts.as_slice() {
            [process, number] => {
                process.bytes().all(|b| b.is_ascii_digit())
                    && !process.is_empty()
                    && *process != ours
                    && hex(number)
            }
            [_, _, _, _, _] => {
                parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(|p| hex(p))
            }
            _ => false,
        }
    };
    for item in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = item.file_name();
        if name.to_str().and_then(&id_in).is_some_and(stopped) {
            // a link isn't followed
            let _ = if item.file_type().is_ok_and(|kind| kind.is_dir()) {
                std::fs::remove_dir_all(item.path())
            } else {
                std::fs::remove_file(item.path())
            };
        }
    }
}

fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::from(d.subsec_nanos()) ^ d.as_secs());
    nanos ^ NEXT.fetch_add(1, Ordering::Relaxed)
}

/// The platform's tar, as 2.8: macOS's reads `.tar.xz`, Windows' own reads zips as well as tarballs. Both refuse
/// `..` and absolute names unless told otherwise.
pub async fn extract_archive(archive: &Path, into: &Path) -> Option<()> {
    let tar = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        PathBuf::from(root).join("System32").join("tar.exe")
    } else {
        PathBuf::from("tar")
    };
    let mut command = tokio::process::Command::new(tar);
    command
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    no_window(&mut command);
    let status = tokio::time::timeout(Duration::from_secs(300), command.status())
        .await
        .ok()?
        .ok()?;
    status.success().then_some(())
}

/// The first regular file called `name` (any case) under `dir`. Links aren't followed: one could point anywhere
/// on disk.
pub fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).ok()?.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(name)
            {
                return Some(entry.path());
            }
        }
    }
    None
}

/// A universal Mac program becomes this Mac's slice (Biber's tarball is universal), as 2.8's `thinned`: running the
/// `x86_64` slice makes macOS warn about a component that won't work.
fn thin_in_place(file: &Path, name: &'static str) -> Result<(), DownloadError> {
    if cfg!(windows) {
        return Ok(());
    }
    let data = std::fs::read(file).map_err(|e| DownloadError::io("couldn't read", file, e))?;
    if !data.starts_with(&[0xca, 0xfe, 0xba, 0xbe]) {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    let slice = crate::sandbox::thin(&data);
    #[cfg(not(target_os = "macos"))]
    let slice: Option<&[u8]> = None;
    let slice = slice.ok_or(DownloadError::NoSlice(name))?;
    std::fs::write(file, slice).map_err(|e| DownloadError::io("couldn't write", file, e))
}

#[cfg(unix)]
fn make_executable(file: &Path) -> Result<(), DownloadError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| DownloadError::io("couldn't make executable", file, e))
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)] // the same signature as the Unix one, which can fail
fn make_executable(_: &Path) -> Result<(), DownloadError> {
    Ok(())
}

/// Windows refuses for a moment a file an antivirus or a closing program still holds, so it tries again for about
/// 3 s, as 2.8's `renameOver`; it won't rename over a read-only file either.
pub async fn rename_over(from: &Path, to: &Path) -> Result<(), DownloadError> {
    if cfg!(windows)
        && let Ok(meta) = std::fs::metadata(to)
        && meta.permissions().readonly()
    {
        let mut permissions = meta.permissions();
        #[allow(clippy::permissions_set_readonly_false, reason = "Windows only")]
        permissions.set_readonly(false);
        let _ = std::fs::set_permissions(to, permissions);
    }
    retry(|| std::fs::rename(from, to))
        .await
        .map_err(|e| DownloadError::io("couldn't install", to, e))
}

pub async fn remove_all(dir: &Path) -> Result<(), DownloadError> {
    retry(|| match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    })
    .await
    .map_err(|e| DownloadError::io("couldn't remove", dir, e))
}

async fn retry(mut step: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let mut wait = 50;
    loop {
        match step() {
            Err(e) if cfg!(windows) && wait <= 1600 && e.kind() != std::io::ErrorKind::NotFound => {
                tokio::time::sleep(Duration::from_millis(wait)).await;
                wait *= 2;
            }
            other => return other,
        }
    }
}
