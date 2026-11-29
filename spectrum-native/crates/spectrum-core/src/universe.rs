//! Typst Universe (2.8's `universeService.js`): its package index, kept in the data folder for a day and
//! for working offline, the templates in it, and a new project from one, as `typst init` makes one.
//!
//! The async functions use `net::http_client()` and need a Tokio runtime (`spawn_tokio` from GPUI code).

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::{ProjectMeta, create_project, extract_arxiv};
use crate::template::{files::copy_dir, finish_project};
use crate::{AppPaths, CoreError, json, net, random};

/// Where Typst's preview packages and their index are.
const PREVIEW: &str = "https://packages.typst.org/preview";
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// What the gallery says of a template whose licence asks more of a project than MIT does. Spectrum never
/// refuses one.
pub const LICENCE_NOTE: &str = "This licence isn’t MIT-compatible. Read its terms before you share or publish a project made from this template.";

/// Licences that ask no more of a project than MIT does.
const PERMISSIVE: [&str; 11] = [
    "MIT",
    "MIT-0",
    "0BSD",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Unlicense",
    "CC0-1.0",
    "Zlib",
    "BSL-1.0",
];

static EMAIL: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\s*<[^>]*>").ok());

fn plain_name(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
}

fn plain_version(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// `a` is a later version than `b` (dotted numbers compared as numbers).
fn newer(a: &str, b: &str) -> bool {
    let key = |s: &str| -> Vec<u64> { s.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    key(a) > key(b)
}

/// Whether an SPDX licence expression lets a project made from it stay MIT: one of its OR choices made of
/// permissive licences only.
// ponytail: brackets are dropped, not parsed, as 2.8; fine for the index's expressions, which nest none
pub fn mit_compatible(expression: &str) -> bool {
    let flat = expression.replace(['(', ')'], " ");
    let words: Vec<&str> = flat.split_whitespace().collect();
    !words.is_empty()
        && words.split(|w| *w == "OR").any(|choice| {
            !choice.is_empty()
                && choice
                    .split(|w| *w == "AND")
                    .all(|ids| ids.len() == 1 && PERMISSIVE.contains(&ids[0]))
        })
}

/// A template in Typst Universe, as the gallery shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniverseTemplate {
    pub name: String,
    pub version: String,
    pub description: String,
    /// SPDX expression; empty when none is given ("No licence").
    pub license: String,
    /// When false, show [`LICENCE_NOTE`].
    pub mit_compatible: bool,
    /// Without their email addresses.
    pub authors: Vec<String>,
    /// Keywords, then categories.
    pub keywords: Vec<String>,
    pub repository: String,
    pub entrypoint: String,
}

impl UniverseTemplate {
    /// The gallery's search: every word of the query in the name, description, keywords or authors.
    pub fn matches(&self, query: &str) -> bool {
        let text = std::iter::once(&self.name)
            .chain([&self.description])
            .chain(&self.keywords)
            .chain(&self.authors)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        query
            .to_lowercase()
            .split_whitespace()
            .all(|w| text.contains(w))
    }
}

fn strings(value: &Value) -> impl Iterator<Item = String> + '_ {
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The templates in an index: the newest version of each that Typst `typst_version` can compile, by name.
pub fn universe_templates(packages: &[Value], typst_version: &str) -> Vec<UniverseTemplate> {
    let mut latest: std::collections::BTreeMap<String, &Value> = std::collections::BTreeMap::new();
    for p in packages {
        let (name, version) = (text(p, "name"), text(p, "version"));
        if !p.get("template").is_some_and(Value::is_object)
            || !plain_name(&name)
            || !plain_version(&version)
        {
            continue;
        }
        if p.get("compiler")
            .and_then(Value::as_str)
            .is_some_and(|c| !c.is_empty() && newer(c, typst_version))
        {
            continue;
        }
        if latest
            .get(&name)
            .is_none_or(|had| newer(&version, &text(had, "version")))
        {
            latest.insert(name, p);
        }
    }
    latest
        .into_iter()
        .map(|(name, p)| {
            let license = text(p, "license");
            let repository = match text(p, "repository") {
                r if r.is_empty() => text(p, "homepage"),
                r => r,
            };
            UniverseTemplate {
                version: text(p, "version"),
                description: text(p, "description"),
                mit_compatible: mit_compatible(&license),
                license,
                authors: strings(&p["authors"])
                    .map(|a| match EMAIL.as_ref() {
                        Some(re) => re.replace(&a, "").into_owned(),
                        None => a,
                    })
                    .collect(),
                keywords: strings(&p["keywords"])
                    .chain(strings(&p["categories"]))
                    .collect(),
                repository,
                entrypoint: text(&p["template"], "entrypoint"),
                name,
            }
        })
        .collect()
}

/// The package index and when it was fetched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UniverseIndex {
    /// Milliseconds since 1970, as JavaScript's `Date.now()`.
    pub fetched_at: u64,
    pub packages: Vec<Value>,
    /// The copy from before, as Universe couldn't be reached ("You're offline, so this is the list from…").
    #[serde(skip)]
    pub offline: bool,
}

impl UniverseIndex {
    /// [`universe_templates`] of this index.
    pub fn templates(&self, typst_version: &str) -> Vec<UniverseTemplate> {
        universe_templates(&self.packages, typst_version)
    }
}

fn now_ms() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

fn index_file(paths: &AppPaths) -> PathBuf {
    paths.data_dir.join("typst").join("universe-index.json")
}

/// Why a download failed: no answer, or an answer that isn't 2xx.
pub(crate) enum Fetch {
    Unreachable(String),
    Status(u16),
}

/// The body at `url`, telling `progress` the bytes so far and the total when the server gives one.
pub(crate) async fn fetch(
    url: &str,
    timeout: Duration,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, Fetch> {
    let why = |e: reqwest::Error| {
        Fetch::Unreachable(
            if e.is_timeout() {
                "timed out"
            } else {
                "no connection"
            }
            .to_owned(),
        )
    };
    let client = net::http_client()
        .timeout(timeout)
        .user_agent("Spectrum/1.0")
        .build()
        .map_err(why)?;
    let mut res = client.get(url).send().await.map_err(why)?;
    if !res.status().is_success() {
        return Err(Fetch::Status(res.status().as_u16()));
    }
    let total = res.content_length();
    let mut body = Vec::new();
    progress(0, total);
    while let Some(chunk) = res.chunk().await.map_err(why)? {
        body.extend_from_slice(&chunk);
        progress(body.len() as u64, total);
    }
    Ok(body)
}

/// File work after a download, on Tokio's blocking threads.
pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, CoreError> + Send + 'static,
) -> Result<T, CoreError> {
    tokio::task::spawn_blocking(f).await.map_err(|e| {
        CoreError::io(
            "couldn't finish",
            Path::new("project"),
            io::Error::other(e.to_string()),
        )
    })?
}

/// The package index: the copy in the data folder while it is less than a day old, else a fresh one, else
/// (offline) the old copy; `UniverseUnreachable` with none.
pub async fn universe_index(paths: &AppPaths) -> Result<UniverseIndex, CoreError> {
    index_from(paths, PREVIEW).await
}

// ponytail: the cache (a few MB) is read and written inline on the Tokio thread; spawn_blocking if it shows
async fn index_from(paths: &AppPaths, base: &str) -> Result<UniverseIndex, CoreError> {
    let file = index_file(paths);
    let cached: Option<UniverseIndex> = fs::read(&file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    if let Some(cached) = &cached
        && now_ms().saturating_sub(cached.fetched_at) < DAY_MS
    {
        return Ok(cached.clone());
    }
    let fresh = async {
        let body = fetch(
            &format!("{base}/index.json"),
            Duration::from_secs(30),
            |_, _| {},
        )
        .await
        .map_err(|e| match e {
            Fetch::Unreachable(why) => why,
            Fetch::Status(code) => format!("Typst Universe answered {code}"),
        })?;
        let packages: Vec<Value> = serde_json::from_slice(&body)
            .map_err(|_| "Typst Universe sent something that isn’t its package index".to_owned())?;
        Ok::<_, String>(UniverseIndex {
            fetched_at: now_ms(),
            packages,
            offline: false,
        })
    };
    match fresh.await {
        Ok(index) => {
            let bytes = serde_json::to_vec(&index).map_err(|source| CoreError::Json {
                path: file.clone(),
                source,
            })?;
            json::write_atomic(&file, &bytes)?;
            Ok(index)
        }
        Err(why) => match cached {
            Some(cached) => Ok(UniverseIndex {
                offline: true,
                ..cached
            }),
            None => Err(CoreError::UniverseUnreachable(why)),
        },
    }
}

/// A new project from a Universe template, as `typst init @preview/<template>:<version>` makes one: the
/// package is downloaded into Spectrum's Typst package cache (`DATA_DIR/typst/packages`, so its first
/// compile finds it) and its template folder copied into `<parent>/<name>` (the template's name when
/// `name` is empty); the template's entrypoint is the main file. The packages the document imports
/// download when it first compiles.
pub async fn create_universe_project(
    paths: &AppPaths,
    parent: &Path,
    name: &str,
    template: &str,
    version: &str,
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    universe_project_from(paths, PREVIEW, parent, name, template, version).await
}

async fn universe_project_from(
    paths: &AppPaths,
    base: &str,
    parent: &Path,
    name: &str,
    template: &str,
    version: &str,
) -> Result<(PathBuf, ProjectMeta), CoreError> {
    if !plain_name(template) || !plain_version(version) {
        return Err(CoreError::NotUniverseTemplate);
    }
    let missing = || CoreError::UniverseMissing {
        name: template.to_owned(),
        version: version.to_owned(),
    };
    let index = index_from(paths, base).await?;
    let entry = index
        .packages
        .iter()
        .find(|p| text(p, "name") == template && text(p, "version") == version)
        .filter(|p| p.get("template").is_some_and(Value::is_object))
        .ok_or_else(missing)?;
    let template_path = text(&entry["template"], "path");
    let entrypoint = text(&entry["template"], "entrypoint");
    let cache = paths
        .data_dir
        .join("typst")
        .join("packages")
        .join("preview")
        .join(template)
        .join(version);
    let data = if cache.join("typst.toml").is_file() {
        None
    } else {
        let url = format!("{base}/{template}-{version}.tar.gz");
        let data = fetch(&url, Duration::from_secs(120), |_, _| {})
            .await
            .map_err(|_| CoreError::UniverseDownload {
                name: template.to_owned(),
                version: version.to_owned(),
            })?;
        Some(data)
    };
    let registry = paths.registry_file();
    let parent = parent.to_path_buf();
    let name = if name.trim().is_empty() {
        template.to_owned()
    } else {
        name.to_owned()
    };
    let (template, version) = (template.to_owned(), version.to_owned());
    blocking(move || {
        if let Some(data) = data {
            unpack(&data, &cache)?;
        }
        let rel = if template_path.is_empty() {
            manifest_template_path(&cache)
        } else {
            Some(template_path)
        };
        let src = rel
            .filter(|rel| {
                Path::new(rel)
                    .components()
                    .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
            })
            .map(|rel| cache.join(rel))
            .filter(|src| src.is_dir())
            .ok_or(CoreError::UniverseMissing {
                name: template,
                version,
            })?;
        let (root, meta) = create_project(&registry, &parent, &name, |root| copy_dir(&src, root))?;
        if entrypoint.is_empty()
            || !root.join(&entrypoint).is_file()
            || meta.main_file.as_deref() == Some(entrypoint.as_str())
        {
            return Ok((root, meta));
        }
        finish_project(&registry, root, meta, |m| m.main_file = Some(entrypoint))
    })
    .await
}

/// Extracts a package's tarball into its cache folder, whole or not at all.
fn unpack(data: &[u8], cache: &Path) -> Result<(), CoreError> {
    let parent = cache.parent().unwrap_or(cache);
    fs::create_dir_all(parent).map_err(|e| CoreError::io("couldn't create", parent, e))?;
    let staged = parent.join(format!(".unpack-{}", random::uuid_v4()?));
    let done = extract_arxiv(data, &staged).and_then(|()| {
        if !staged.join("typst.toml").is_file() {
            return Err(CoreError::Archive("the package has no typst.toml".into()));
        }
        json::rename_over(&staged, cache).map_err(|e| CoreError::io("couldn't move", cache, e))
    });
    let _ = fs::remove_dir_all(&staged);
    // another download that got there first is as good
    if done.is_err() && cache.join("typst.toml").is_file() {
        return Ok(());
    }
    done
}

/// `[template] path` from a package's `typst.toml`, for an index entry without it.
fn manifest_template_path(package: &Path) -> Option<String> {
    let toml = fs::read_to_string(package.join("typst.toml")).ok()?;
    let section = toml.split("\n[").find(|s| s.starts_with("template]"))?;
    let re = Regex::new(r#"(?m)^\s*path\s*=\s*"([^"]*)""#).ok()?;
    Some(re.captures(section)?.get(1)?.as_str().to_owned())
}

#[cfg(test)]
pub(crate) mod tests;
