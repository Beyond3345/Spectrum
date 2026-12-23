//! Downloads asked for in Settings, through 3e's engine-download machinery (`spectrum_compile::fetch_asset`:
//! streamed, SHA-256 checked, stopped by a cancel token or 60 s of silence): a language's spelling dictionary
//! into `DATA_DIR/dictionaries/<tag>` and LanguageTool's jars and Java into
//! `DATA_DIR/engines/languagetool/<version>`, both laid out as 2.8 laid them out so its downloads are reused.
//! Everything lands in a `.part` folder first and moves into place only once every file passed its checks.

use spectrum_core::notices::checkers::Key as K;
use spectrum_core::{notice_fill, notice_text};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use futures::{StreamExt as _, TryStreamExt as _};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use spectrum_compile::{
    Asset, CancelToken, DownloadError, clear_stopped, extract_archive, fetch_asset, find_file,
    remove_all, rename_over,
};

use crate::catalogue::{LanguageEntry, aff_encoding, downloads_dir, source_json};
use crate::{DownloadedSpeller, SpellChecker};

/// Why a download wasn't installed. Display is the user copy.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("There is no dictionary to download for {0}.")]
    NoDictionary(String),
    #[error("The {tag} dictionary is in {set}, which Spectrum can’t read, so it wasn’t installed.")]
    Encoding { tag: String, set: String },
    #[error("The {0} dictionary didn’t pass its self-test, so it wasn’t installed.")]
    SelfTest(String),
    #[error("LanguageTool isn’t available for this computer.")]
    NoJava,
    #[error("The Java download didn’t hold java, so it wasn’t installed.")]
    JavaMissing,
    #[error("{0}")]
    Io(String),
}

impl InstallError {
    /// The user copy (Display) in the UI's language; Display stays English for the logs.
    pub fn words(&self) -> String {
        match self {
            Self::Download(error) => error.words(),
            Self::NoDictionary(tag) => notice_fill(K::NoDictionary, &[("tag", tag)]),
            Self::Encoding { tag, set } => {
                notice_fill(K::DictionaryEncoding, &[("tag", tag), ("set", set)])
            }
            Self::SelfTest(tag) => notice_fill(K::DictionarySelfTest, &[("tag", tag)]),
            Self::NoJava => notice_text(K::NoJava).to_owned(),
            Self::JavaMissing => notice_text(K::JavaMissing).to_owned(),
            Self::Io(error) => error.clone(),
        }
    }
}

fn io(what: &str, path: &Path, err: &std::io::Error) -> InstallError {
    InstallError::Io(format!("{what} {}: {err}", path.display()))
}

/// Lowercase hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn unique() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{}-{nanos:x}", std::process::id())
}

/// A `.part` folder, removed however the install ends.
struct Part(PathBuf);

impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Puts `part` at `target`, an older copy moving aside first (Windows can't rename a folder over another) and back
/// when `part` can't take its place.
async fn put_in_place(part: &Path, target: &Path) -> Result<(), InstallError> {
    // not with_extension, which takes the 8 off LanguageTool's 6.8
    let mut old = target.as_os_str().to_owned();
    old.push(format!(".old-{}", unique()));
    let old = PathBuf::from(old);
    let had = target.exists();
    if had {
        rename_over(target, &old).await?;
    }
    let put = rename_over(part, target).await;
    if had {
        if put.is_ok() {
            let _ = remove_all(&old).await;
        } else if let Err(err) = rename_over(&old, target).await {
            tracing::error!(%err, at = %old.display(), "the older copy couldn't be put back");
        }
    }
    put.map_err(Into::into)
}

/// Downloads `entry`'s dictionary, checks each file's SHA-256, its encoding and its self-test, and only then puts
/// it in place, replacing an older copy. Nothing is left behind when a step fails.
pub async fn install_dictionary(
    data_dir: &Path,
    entry: &LanguageEntry,
    cancel: &CancelToken,
) -> Result<(), InstallError> {
    let tag = entry.tag.clone();
    let d = entry
        .download()
        .ok_or_else(|| InstallError::NoDictionary(tag.clone()))?;
    let root = downloads_dir(data_dir);
    let part = Part(root.join(format!("{tag}.part-{}", unique())));
    std::fs::create_dir_all(&part.0).map_err(|e| io("Couldn’t create", &part.0, &e))?;
    for (pin, file) in [
        (&d.files.aff, "dictionary.aff"),
        (&d.files.dic, "dictionary.dic"),
        (&d.files.licence, "LICENSE"),
    ] {
        let asset = Asset {
            url: pin.url().to_owned(),
            sha256: pin.sha256().to_owned(),
            size: Some(pin.bytes()),
        };
        fetch_asset(&asset, &part.0.join(file), None, cancel, || {
            DownloadError::Failed {
                name: "dictionary",
                version: tag.clone(),
            }
        })
        .await?;
    }
    let aff = part.0.join("dictionary.aff");
    let bytes = std::fs::read(&aff).map_err(|e| io("Couldn’t read", &aff, &e))?;
    let set = aff_encoding(&bytes);
    if set != "UTF-8" && set != "ISO8859-1" {
        return Err(InstallError::Encoding { tag, set });
    }
    let (folder, words) = (part.0.clone(), d.self_test.clone());
    let passed = tokio::task::spawn_blocking(move || self_test(&folder, &words))
        .await
        .unwrap_or(false);
    if !passed {
        return Err(InstallError::SelfTest(tag));
    }
    let source = format!("{:#}\n", source_json(entry, d));
    let file = part.0.join("source.json");
    std::fs::write(&file, source).map_err(|e| io("Couldn’t write", &file, &e))?;
    put_in_place(&part.0, &root.join(&tag)).await
}

/// Whether the dictionary in `folder` opens and accepts every self-test word.
pub fn self_test(folder: &Path, words: &[String]) -> bool {
    SpellChecker::new(
        &folder.join("dictionary.aff"),
        &folder.join("dictionary.dic"),
    )
    .is_ok_and(|checker| words.iter().all(|w| checker.check(w)))
}

/// Opens a downloaded dictionary (`DATA_DIR/dictionaries/<tag>`), with the supplement in `bundled`, the bundled
/// dictionaries' folder.
pub fn open_dictionary(
    data_dir: &Path,
    tag: &str,
    bundled: Option<&Path>,
) -> Result<DownloadedSpeller, crate::CheckerError> {
    DownloadedSpeller::open(&downloads_dir(data_dir).join(tag), bundled)
}

/// Removes downloaded dictionaries of languages not in `keep`, and anything a stopped download left. The folders of
/// this run's own installs stay: they are still being written, and go when their install ends.
pub fn prune_dictionaries(data_dir: &Path, keep: &[String]) -> Vec<String> {
    let ours = [".part-", ".old-"].map(|kind| format!("{kind}{}-", std::process::id()));
    let mut removed = Vec::new();
    for item in std::fs::read_dir(downloads_dir(data_dir))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = item.file_name().to_string_lossy().into_owned();
        if !item.path().is_dir()
            || keep.contains(&name)
            || ours.iter().any(|own| name.contains(own.as_str()))
        {
            continue;
        }
        if std::fs::remove_dir_all(item.path()).is_ok()
            && !name.contains(".part-")
            && !name.contains(".old-")
        {
            removed.push(name);
        }
    }
    removed
}

// ─── LanguageTool ───

/// Removes what stopped downloads left in `root`, up to 310 MB each: `6.8.part-…` and `6.8.old-…`, `6.old-…` too, as
/// the older copy was once named.
fn clear_leftovers(root: &Path) {
    clear_stopped(root, |name| {
        let (version, id) = [".part-", ".old-"]
            .into_iter()
            .find_map(|kind| name.split_once(kind))?;
        let is_version = version
            .split('.')
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        is_version.then_some(id)
    });
}

/// LanguageTool's pins, as 2.8's `engines.json` has them (`assets/languagetool.json`).
#[derive(Debug, Clone, Deserialize)]
pub struct LanguageToolPins {
    pub version: String,
    pub base: String,
    /// `[path under base, SHA-256, bytes]` for each jar, kept as written for the pin digest.
    pub jars: serde_json::Value,
    /// By platform (`arm64`, `x64`, `win-x64`): `[url, SHA-256, bytes, Java version]`.
    pub java: serde_json::Map<String, serde_json::Value>,
}

impl LanguageToolPins {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../assets/languagetool.json")).unwrap_or_else(|err| {
            tracing::error!(%err, "the LanguageTool pins didn't parse");
            Self {
                version: String::new(),
                base: String::new(),
                jars: serde_json::Value::Array(Vec::new()),
                java: serde_json::Map::new(),
            }
        })
    }

    fn arch() -> &'static str {
        if cfg!(windows) {
            "win-x64"
        } else if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x64"
        }
    }

    fn java_pin(&self) -> Option<&serde_json::Value> {
        self.java.get(Self::arch())
    }

    fn jar_list(&self) -> Vec<(String, String, u64)> {
        serde_json::from_value(self.jars.clone()).unwrap_or_default()
    }

    /// The Java runtime's version (`21.0.13+9-LTS`), when there's one for this computer.
    pub fn java_version(&self) -> Option<String> {
        self.java_pin()?.get(3)?.as_str().map(str::to_owned)
    }

    pub fn java_bytes(&self) -> u64 {
        self.java_pin()
            .and_then(|p| p.get(2))
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0)
    }

    /// The whole download: the jars and Java.
    pub fn bytes(&self) -> u64 {
        self.jar_list().iter().map(|j| j.2).sum::<u64>() + self.java_bytes()
    }

    /// What an installed copy must have been made from, as 2.8's `pinDigest`: a repin downloads it again.
    fn digest(&self) -> String {
        let value = serde_json::json!([self.version, self.jars, self.java_pin()]);
        let mut hash = Sha256::new();
        hash.update(value.to_string().as_bytes());
        hex(&hash.finalize())
    }
}

/// `DATA_DIR/engines/languagetool`.
pub fn languagetool_root(data_dir: &Path) -> PathBuf {
    data_dir.join("engines").join("languagetool")
}

/// The folder an install of `pins` lives in.
pub fn languagetool_folder(data_dir: &Path, pins: &LanguageToolPins) -> PathBuf {
    languagetool_root(data_dir).join(&pins.version)
}

#[derive(Deserialize)]
struct Installed {
    java: String,
    pins: String,
}

/// The installed copy's Java, or None when there's none (or one made from other pins).
pub fn installed_java(data_dir: &Path, pins: &LanguageToolPins) -> Option<PathBuf> {
    let folder = languagetool_folder(data_dir, pins);
    let text = std::fs::read_to_string(folder.join("installed.json")).ok()?;
    let found: Installed = serde_json::from_str(&text).ok()?;
    let java = folder.join(&found.java);
    (found.pins == pins.digest() && java.is_file()).then_some(java)
}

/// How far a LanguageTool download has got, in bytes.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
}

/// Downloads LanguageTool's jars (six at a time) and Java, checks every file, unpacks Java and only then puts the
/// copy in place. Callers stop the running server first.
pub async fn install_languagetool(
    data_dir: &Path,
    pins: &LanguageToolPins,
    progress: Arc<Progress>,
    cancel: &CancelToken,
) -> Result<PathBuf, InstallError> {
    let java = pins.java_pin().ok_or(InstallError::NoJava)?;
    let (java_url, java_sha) = (
        java.get(0)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned(),
        java.get(1)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned(),
    );
    progress.total.store(pins.bytes(), Ordering::Relaxed);
    progress.done.store(0, Ordering::Relaxed);
    let root = languagetool_root(data_dir);
    clear_leftovers(&root);
    let part = Part(root.join(format!("{}.part-{}", pins.version, unique())));
    let jars_dir = part.0.join("jars");
    std::fs::create_dir_all(&jars_dir).map_err(|e| io("Couldn’t create", &jars_dir, &e))?;
    let failed = || DownloadError::Failed {
        name: "LanguageTool",
        version: pins.version.clone(),
    };
    // a few at a time: 172 small files one after another would take a while; the first that fails stops the rest
    futures::stream::iter(pins.jar_list())
        .map(|(rel, sha256, bytes)| {
            let (jars_dir, progress) = (&jars_dir, &progress);
            async move {
                let name = rel.rsplit('/').next().unwrap_or(&rel).to_owned();
                let asset = Asset {
                    url: format!("{}{rel}", pins.base),
                    sha256,
                    size: Some(bytes),
                };
                fetch_asset(&asset, &jars_dir.join(name), None, cancel, failed).await?;
                progress.done.fetch_add(bytes, Ordering::Relaxed);
                Ok::<(), InstallError>(())
            }
        })
        .buffer_unordered(6)
        .try_collect::<()>()
        .await?;
    let archive = part
        .0
        .join(if java_url.to_ascii_lowercase().ends_with(".zip") {
            "java.zip"
        } else {
            "java.tar.gz"
        });
    let asset = Asset {
        url: java_url,
        sha256: java_sha,
        size: Some(pins.java_bytes()),
    };
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<spectrum_compile::DownloadEvent>();
    let before = progress.done.load(Ordering::Relaxed);
    let follow = async {
        while let Some(event) = rx.recv().await {
            progress
                .done
                .store(before + event.received, Ordering::Relaxed);
        }
    };
    let (fetched, ()) = tokio::join!(
        fetch_asset(&asset, &archive, Some(tx), cancel, failed),
        follow
    );
    fetched?;
    let java_dir = part.0.join("java");
    std::fs::create_dir_all(&java_dir).map_err(|e| io("Couldn’t create", &java_dir, &e))?;
    extract_archive(&archive, &java_dir)
        .await
        .ok_or(DownloadError::Unreadable("Java"))?;
    let _ = std::fs::remove_file(&archive);
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    let found = find_file(&java_dir, exe)
        .filter(|p| {
            p.parent()
                .and_then(Path::file_name)
                .is_some_and(|n| n == "bin")
        })
        .ok_or(InstallError::JavaMissing)?;
    let rel = found
        .strip_prefix(&part.0)
        .unwrap_or(&found)
        .to_string_lossy()
        .into_owned();
    let installed =
        serde_json::json!({ "version": pins.version, "java": rel, "pins": pins.digest() });
    let file = part.0.join("installed.json");
    std::fs::write(&file, format!("{installed:#}\n"))
        .map_err(|e| io("Couldn’t write", &file, &e))?;
    let target = languagetool_folder(data_dir, pins);
    put_in_place(&part.0, &target).await?;
    Ok(target.join(rel))
}

/// Removes the downloaded LanguageTool and Java. Callers stop the server first.
pub async fn remove_languagetool(data_dir: &Path) -> Result<(), InstallError> {
    remove_all(&languagetool_root(data_dir)).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
