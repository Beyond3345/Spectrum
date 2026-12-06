//! Blueprint 14's signed manifest: a release's `latest.json` and `latest.json.sig` (the base64 Ed25519
//! signature `cargo xtask sign-manifest` writes). The signature is checked against the key compiled
//! in from `assets/update-key.pub` over the raw bytes, before any of the JSON is read or trusted.
//! A release without a manifest, or with one that doesn't verify, gets the release-page notice only.

use std::collections::BTreeMap;
use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;

use super::Version;
use crate::net;

/// The release key's public half (decision 240).
const PUBLIC_KEY: &str = include_str!("../../../../assets/update-key.pub");
/// The most a manifest may be.
pub const MAX_MANIFEST: usize = 512 * 1024;
/// The most an update download may be.
pub const MAX_ASSET: u64 = 512 * 1024 * 1024;
/// The only hosts a manifest may send the download to.
const HOSTS: [&str; 2] = ["github.com", "objects.githubusercontent.com"];
const TIMEOUT: Duration = Duration::from_secs(30);

/// This build's entry in a manifest's `platforms`.
pub const TARGET: &str = if cfg!(windows) {
    "x86_64-pc-windows-msvc"
} else if cfg!(target_os = "linux") {
    "x86_64-unknown-linux-gnu"
} else {
    "aarch64-apple-darwin"
};

/// `latest.json` beside the release that `latest` (normally [`super::latest_url`]) redirects to.
pub fn manifest_url(latest: &str) -> String {
    format!("{}/download/latest.json", latest.trim_end_matches('/'))
}

/// One platform's download, as the manifest gives it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Asset {
    pub url: String,
    /// 64 lowercase hex digits.
    pub sha256: String,
    /// Bytes.
    pub size: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    version: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    notes: Vec<String>,
    #[serde(default)]
    platforms: BTreeMap<String, Asset>,
}

/// A verified release this copy may install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub published_at: Option<String>,
    /// What's new, one line each.
    pub notes: Vec<String>,
    /// This computer's download.
    pub asset: Asset,
}

/// Why a manifest wasn't used. Display is the user's copy.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManifestError {
    #[error("Spectrum couldn’t reach GitHub.")]
    Unreachable(String),
    #[error("This release has no signed update, so it installs from its release page.")]
    Missing,
    #[error("GitHub answered oddly ({0}).")]
    Answer(u16),
    #[error("The update’s details are larger than any release’s.")]
    TooLarge,
    #[error("The update isn’t signed with Spectrum’s release key, so it wasn’t used.")]
    BadSignature,
    #[error("The update’s details can’t be read.")]
    Unreadable(String),
    #[error("The update is for a version this copy doesn’t take ({0}).")]
    NotOffered(String),
    #[error("The update has no download for this computer.")]
    NoAsset,
    #[error("The update’s download isn’t on GitHub, so it wasn’t used.")]
    BadUrl,
    #[error("The update’s checksum or size is missing.")]
    BadAsset,
}

impl ManifestError {
    /// The user's copy (Display) in the UI's language; Display stays English for the logs.
    pub fn words(&self) -> String {
        use crate::notices::Key as K;
        use crate::{notice_fill as fill, notice_text as t};
        let key = match self {
            Self::Unreachable(_) => K::UpdateGithubUnreachable,
            Self::Missing => K::UpdateUnsigned,
            Self::Answer(status) => return fill(K::GithubAnswer, &[("status", status)]),
            Self::TooLarge => K::UpdateDetailsTooLarge,
            Self::BadSignature => K::UpdateBadSignature,
            Self::Unreadable(_) => K::UpdateUnreadable,
            Self::NotOffered(why) => return fill(K::UpdateNotOffered, &[("why", why)]),
            Self::NoAsset => K::UpdateNoAsset,
            Self::BadUrl => K::UpdateBadUrl,
            Self::BadAsset => K::UpdateBadAsset,
        };
        t(key).to_owned()
    }
}

/// What a manifest is checked against: the release key, and in tests a stand-in server's address.
pub(crate) struct Trust {
    key: VerifyingKey,
    #[cfg(test)]
    test_base: Option<String>,
}

impl Trust {
    fn release() -> Result<Self, ManifestError> {
        let bytes: [u8; 32] = STANDARD
            .decode(PUBLIC_KEY.trim())
            .ok()
            .and_then(|b| b.try_into().ok())
            .ok_or(ManifestError::BadSignature)?;
        Ok(Self {
            key: VerifyingKey::from_bytes(&bytes).map_err(|_| ManifestError::BadSignature)?,
            #[cfg(test)]
            test_base: None,
        })
    }

    /// Tests: `key` signs, and downloads may come from `base` (a local server).
    #[cfg(test)]
    pub(crate) fn test(key: VerifyingKey, base: Option<String>) -> Self {
        Self {
            key,
            test_base: base,
        }
    }

    #[cfg_attr(not(test), allow(clippy::unused_self))] // a test's stand-in server is on self
    fn url_allowed(&self, url: &str) -> bool {
        #[cfg(test)]
        if self
            .test_base
            .as_deref()
            .is_some_and(|b| url.starts_with(b))
        {
            return true;
        }
        url::Url::parse(url).is_ok_and(|u| {
            u.scheme() == "https"
                && u.port().is_none()
                && u.username().is_empty()
                && u.password().is_none()
                && u.host_str().is_some_and(|h| HOSTS.contains(&h))
        })
    }
}

/// Checks `raw` (the manifest's bytes) against `sig_b64` with the release key, then reads it: a later
/// version than `current` (never a beta for a release), and this computer's download on GitHub with
/// its checksum and size.
pub fn verify(raw: &[u8], sig_b64: &str, current: &Version) -> Result<Release, ManifestError> {
    verify_with(raw, sig_b64, current, TARGET, &Trust::release()?)
}

pub(crate) fn verify_with(
    raw: &[u8],
    sig_b64: &str,
    current: &Version,
    target: &str,
    trust: &Trust,
) -> Result<Release, ManifestError> {
    if raw.len() > MAX_MANIFEST {
        return Err(ManifestError::TooLarge);
    }
    let sig: [u8; 64] = STANDARD
        .decode(sig_b64.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or(ManifestError::BadSignature)?;
    // the security invariant: nothing in the JSON is read before this passes
    trust
        .key
        .verify_strict(raw, &Signature::from_bytes(&sig))
        .map_err(|_| ManifestError::BadSignature)?;
    let manifest: Manifest =
        serde_json::from_slice(raw).map_err(|e| ManifestError::Unreadable(e.to_string()))?;
    let version = Version::parse(&manifest.version)
        .ok_or_else(|| ManifestError::NotOffered(manifest.version.clone()))?;
    if !version.notifies(current) {
        return Err(ManifestError::NotOffered(version.to_string()));
    }
    let mut asset = manifest
        .platforms
        .get(target)
        .cloned()
        .ok_or(ManifestError::NoAsset)?;
    if !trust.url_allowed(&asset.url) {
        return Err(ManifestError::BadUrl);
    }
    asset.sha256 = asset.sha256.to_ascii_lowercase();
    let hex = asset.sha256.len() == 64 && asset.sha256.bytes().all(|b| b.is_ascii_hexdigit());
    if !hex || asset.size == 0 || asset.size > MAX_ASSET {
        return Err(ManifestError::BadAsset);
    }
    Ok(Release {
        version,
        published_at: manifest.published_at,
        notes: manifest.notes,
        asset,
    })
}

/// Fetches `url` (see [`manifest_url`]) and `url.sig` and verifies them for a copy at `current`. A 404
/// is [`ManifestError::Missing`]: a release from before manifests.
pub async fn fetch_release(url: &str, current: &Version) -> Result<Release, ManifestError> {
    fetch_with(url, current, TARGET, &Trust::release()?).await
}

pub(crate) async fn fetch_with(
    url: &str,
    current: &Version,
    target: &str,
    trust: &Trust,
) -> Result<Release, ManifestError> {
    let client = net::http_client()
        .timeout(TIMEOUT)
        .user_agent("Spectrum")
        .build()
        .map_err(|e| ManifestError::Unreachable(e.to_string()))?;
    let raw = get_capped(&client, url, MAX_MANIFEST).await?;
    let sig = get_capped(&client, &format!("{url}.sig"), 1024)
        .await
        .map_err(|e| match e {
            ManifestError::Missing | ManifestError::TooLarge => ManifestError::BadSignature,
            e => e,
        })?;
    let sig = String::from_utf8(sig).map_err(|_| ManifestError::BadSignature)?;
    verify_with(&raw, &sig, current, target, trust)
}

async fn get_capped(
    client: &reqwest::Client,
    url: &str,
    cap: usize,
) -> Result<Vec<u8>, ManifestError> {
    let unreachable = |e: reqwest::Error| ManifestError::Unreachable(e.to_string());
    let mut res = client.get(url).send().await.map_err(unreachable)?;
    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(ManifestError::Missing);
    }
    if !res.status().is_success() {
        return Err(ManifestError::Answer(res.status().as_u16()));
    }
    if res
        .content_length()
        .is_some_and(|n| n > u64::try_from(cap).unwrap_or(u64::MAX))
    {
        return Err(ManifestError::TooLarge);
    }
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(unreachable)? {
        body.extend_from_slice(&chunk);
        if body.len() > cap {
            return Err(ManifestError::TooLarge);
        }
    }
    Ok(body)
}

#[cfg(test)]
mod tests;
